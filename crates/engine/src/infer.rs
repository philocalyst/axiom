//! The solve pass: amounts written `? USD`.
//!
//! An assertion pins a place's balance at the end of a day. Between two
//! consecutive anchors (assertions, or a leg written `= AMOUNT`, and the start
//! of the book, when everything is zero) the balance moves by the sum of the
//! flows in between, so exactly one unknown amount there is the difference.
//! Zero unknowns is nothing to solve; two or more, or an amount only the fold
//! can know (`all`, the far end of a `=` leg) in the same stretch, is
//! reported with the flows that stand in the way.
//!
//! Each place is independent, so places are solved in parallel and merged in
//! place order, which keeps the result deterministic.

use axiom_core::{Arena, Diagnostic, Groups, Id, Map, Qty, par};
use axiom_model::{
    Assert, Book, Commodity, Cut, End, Expr, Flow, Gap, Infer, Mode, Part, Place, Quantity, RuntimeDetail, RuntimeFlow,
    ScheduleKind, Terms, Txn,
};

use crate::events::Events;
use crate::motion::Amounts;
use crate::sides::Sides;
use crate::timeline::{Fact, Moment, SourceFact, SourceOrder};
use crate::{Options, Plan, State};

/// What the solve pass found.
pub(crate) struct Solution {
    /// The quantities of the flows it solved.
    pub amounts: Map<Id<Flow>, Amounts>,
    /// The real flows it could not solve: the assertions that depend on them cannot be judged.
    pub unsolved: Vec<Id<Flow>>,
    /// A diagnostic for each of those flows.
    pub problems: Vec<Diagnostic>,
}

/// Solves every `?` amount it can.
#[cfg(test)]
pub(crate) fn solve(book: &Book, events: &Events, sides: &Sides) -> Solution {
    let unknown = unknown_flows(book, events);
    solve_with_occurrences(book, events, sides, &[], unknown)
}

pub(crate) fn solve_plan(plan: &Plan<'_, '_>) -> Solution {
    let unknown = unknown_flows(plan.book, &plan.events);
    if unknown.is_empty() {
        return empty_solution();
    }
    let occurrences = kept_occurrence_steps(plan);
    solve_with_occurrences(plan.book, &plan.events, &plan.sides, &occurrences, unknown)
}

fn empty_solution() -> Solution {
    Solution { amounts: Map::default(), unsolved: Vec::new(), problems: Vec::new() }
}

fn unknown_flows(book: &Book, events: &Events) -> Vec<Id<Flow>> {
    book.flows
        .iter()
        .filter(|(id, flow)| {
            flow.infer == Infer::Unknown && book.txns[flow.txn].occurrence.is_none() && is_real(events.state(*id, flow))
        })
        .map(|(id, _)| id)
        .collect()
}

fn solve_with_occurrences(
    book: &Book,
    events: &Events,
    sides: &Sides,
    occurrences: &[OccurrenceStep],
    unknown: Vec<Id<Flow>>,
) -> Solution {
    if unknown.is_empty() {
        return empty_solution();
    }
    let mut places: Vec<Id<Place>> = unknown.iter().flat_map(|&id| [book.flows[id].from, book.flows[id].to]).collect();
    places.sort_unstable();
    places.dedup();
    // A computed assertion is evaluated against the completed ledger at its
    // day. Its placeholder `amount` is not a numeric anchor for solving `?`.
    let anchors = Groups::build(
        book.places.len(),
        book.asserts
            .iter()
            .enumerate()
            .filter(|(_, assertion)| assertion.computed.is_none())
            .map(|(i, assertion)| (assertion.place, i as u32)),
    );

    let world = Stretches { book, events, sides, anchors: &anchors, occurrences };
    let results = par::map(&places, |&place| world.solve_place(place));

    let mut solved: Map<Id<Flow>, Amounts> = Map::default();
    let mut stuck: Map<Id<Flow>, Vec<Stuck>> = Map::default();
    for result in results {
        for Found { flow, end, qty } in result.solved {
            solved.entry(flow).or_insert_with(|| fill(&book.flows[flow], end, qty));
        }
        for reason in result.stuck {
            stuck.entry(reason.flow).or_default().push(reason);
        }
    }
    let unsolved: Vec<Id<Flow>> = unknown.into_iter().filter(|id| !solved.contains_key(id)).collect();
    let problems =
        unsolved.iter().map(|&id| cannot_infer(book, id, stuck.get(&id).map_or(&[][..], Vec::as_slice))).collect();
    Solution { amounts: solved, unsolved, problems }
}

fn is_real(state: State) -> bool {
    matches!(state, State::Actual | State::Settled(_) | State::Returned(_))
}

/// Adds kept contract occurrences to the journal facts the balance solver
/// sees. The occurrence materializer is the same one the fold uses. We only
/// evaluate terms whose quantities are statically literal/share/residual;
/// anything that can read the evolving ledger remains opaque to inference.
fn kept_occurrence_steps(plan: &Plan<'_, '_>) -> Vec<OccurrenceStep> {
    let book = plan.book;
    let mut steps = Vec::new();
    // Materialization uses only this ledger's read-only world and reusable
    // evaluation scratch. It does not post flows or advance the timeline, so
    // one blank ledger serves every statically materializable occurrence.
    let mut ledger = None;
    let (mut flows, mut details, mut missing) = (Vec::new(), Arena::<RuntimeDetail>::new(), Vec::new());
    for (txn_id, txn) in book.txns.iter() {
        let Some(written_id) = txn.occurrence else { continue };
        let Some(occurrence) = book.written_occurrences.get(written_id) else { continue };
        let Some(contract_id) = txn.contract else { continue };
        let contract = &book.contracts[contract_id];
        let terms = match occurrence.schedule {
            ScheduleKind::Regular => contract.terms.as_ref(),
            ScheduleKind::Standing => contract.standing.as_ref(),
            ScheduleKind::DepositReturn => None,
        };
        let eligible = occurrence.schedule != ScheduleKind::DepositReturn
            && occurrence.amount.is_none_or(|amount| matches!(amount, Expr::Literal(_)))
            && occurrence.program.is_none()
            && occurrence.groups.iter().all(Option::is_none)
            && occurrence.tail.basis.is_none()
            && contract.buys.is_none()
            && contract.deposit.is_none()
            && contract.loan.is_none()
            && contract.laws.is_empty()
            && terms_are_static(terms);

        if eligible {
            let schedule = occurrence.schedule;
            let ordinal =
                book.promises.schedule(contract_id, schedule).and_then(|schedule| schedule.ordinal(occurrence.due));
            if let Some(ordinal) = ordinal
                && let Ok(output) = ledger
                    .get_or_insert_with(|| plan.start(Options { today: txn.day, relaxed: false }))
                    .instantiate_occurrence(
                        contract_id,
                        schedule,
                        occurrence.due,
                        ordinal,
                        Some(txn_id),
                        &mut flows,
                        &mut details,
                        &mut missing,
                    )
            {
                for runtime in output.flows(&flows).unwrap_or(&[]) {
                    append_occurrence_flow(&mut steps, txn_id, runtime);
                }
                flows.clear();
                details.truncate(0);
                missing.clear();
                continue;
            }
        }

        // A computed, pending, loan-derived, deposit-return, or failed
        // occurrence can change these balances, but its value depends on the
        // fold's world. Keep that fact in the stretch as an opaque movement.
        // The source occurrence can contain exchanges whose two ends use
        // different units; retain one opaque mark on every real endpoint.
        for (local, flow) in book.flows[book.txns[txn_id].flows].iter().enumerate() {
            let source_order = SourceOrder {
                txn: u32::try_from(txn_id.index()).unwrap_or(u32::MAX),
                flow: u32::try_from(local).unwrap_or(u32::MAX),
            };
            let moment = Moment { day: txn.day, fact: Fact::Source(source_order, SourceFact::Occurrence(txn_id)) };
            for (place, unit) in [(flow.from, flow.out.unit), (flow.to, flow.arrive.unit)] {
                steps.push(OccurrenceStep { place, unit, moment, step: Step::Opaque });
            }
        }
    }
    steps
}

fn append_occurrence_flow(steps: &mut Vec<OccurrenceStep>, source: Id<Txn>, runtime: &RuntimeFlow) {
    let flow = &runtime.flow;
    let moment = Moment {
        day: flow.day,
        fact: Fact::Source(
            SourceOrder { txn: u32::try_from(source.index()).unwrap_or(u32::MAX), flow: runtime.ordinal },
            SourceFact::Occurrence(source),
        ),
    };
    for (place, unit, sign) in [(flow.from, flow.out.unit, -1), (flow.to, flow.arrive.unit, 1)] {
        let step = if flow.mode == Mode::Actual && flow.infer == Infer::Known {
            let qty = if flow.is_exchange() {
                if place == flow.from { flow.out.qty } else { flow.arrive.qty }
            } else {
                flow.out.qty
            };
            Step::Delta(Qty(sign * qty.0))
        } else {
            Step::Opaque
        };
        steps.push(OccurrenceStep { place, unit, moment, step });
    }
}

fn terms_are_static(terms: Option<&Terms>) -> bool {
    let Some(terms) = terms else { return false };
    terms.escalation.is_none()
        && terms.template.iter().all(|group| {
            static_quantity(group.header.out)
                && static_quantity(group.header.arrive)
                && group.legs.iter().all(|leg| match leg.part {
                    Part::Share(_) | Part::Rest => true,
                    Part::Of(quantity) => static_quantity(quantity),
                })
                && group.items.iter().all(|item| match item.amount {
                    Cut::Share(_) => true,
                    Cut::Of(Expr::Literal(_)) => true,
                    Cut::Of(Expr::Computed(_)) => false,
                })
        })
}

fn static_quantity(quantity: Quantity) -> bool {
    matches!(quantity, Quantity::Amount(Expr::Literal(_)))
}

/// The flow's quantities with `qty` at the solved end. A transfer has one
/// quantity, so it fills both.
fn fill(flow: &Flow, end: End, qty: Qty) -> Amounts {
    let mut amounts = Amounts::written(flow);
    if !flow.is_exchange() {
        return Amounts { out: qty, arrive: qty };
    }
    match end {
        End::From => amounts.out = qty,
        End::To => amounts.arrive = qty,
    }
    amounts
}

struct Found {
    flow: Id<Flow>,
    end: End,
    qty: Qty,
}

struct Stuck {
    flow: Id<Flow>,
    place: Id<Place>,
    why: Why,
}

enum Why {
    /// No anchor follows: nothing says what the balance became.
    NoAnchor,
    /// The assertion that follows accepts a gap (`!`), so it cannot pin an
    /// amount down.
    Accepted,
    /// Other unknown amounts share the stretch.
    Several(Vec<Id<Flow>>),
    /// A quantity only the fold knows shares the stretch.
    Opaque,
    /// The assertions demand a negative amount: the flow runs the other way.
    Negative(Qty),
    /// The flow lands and reverses inside one stretch, so it nets to nothing.
    Cancels,
}

#[derive(Default)]
struct PlaceResult {
    solved: Vec<Found>,
    stuck: Vec<Stuck>,
}

/// What a place's balance does at one moment, in one commodity.
#[derive(Clone, Copy)]
enum Step {
    Delta(Qty),
    /// `sign`: +1 if the unknown amount arrives here, -1 if it leaves.
    Unknown {
        flow: Id<Flow>,
        end: End,
        sign: i64,
    },
    /// Changes by an amount only the fold can compute.
    Opaque,
    /// The balance after this moment is known.
    Anchor(Qty),
    /// The balance after this moment is asserted with `!`: it starts the next
    /// stretch, but the gap it accepts means it cannot solve the last one.
    Accepted(Qty),
}

/// The read-only tables every place is solved against.
struct Stretches<'a> {
    book: &'a Book<'a>,
    events: &'a Events,
    sides: &'a Sides,
    anchors: &'a Groups<Place, u32>,
    occurrences: &'a [OccurrenceStep],
}

#[derive(Clone, Copy)]
struct OccurrenceStep {
    place: Id<Place>,
    unit: Id<Commodity>,
    moment: Moment,
    step: Step,
}

impl Stretches<'_> {
    fn solve_place(&self, place: Id<Place>) -> PlaceResult {
        let mut units: Vec<Id<Commodity>> = Vec::new();
        for &id in &self.book.touching[place] {
            let flow = &self.book.flows[id];
            if flow.infer == Infer::Unknown && is_real(self.events.state(id, flow)) {
                units.extend(ends(flow, place).map(|(_, unit, _)| unit));
            }
        }
        units.sort_unstable();
        units.dedup();
        let mut result = PlaceResult::default();
        for unit in units {
            self.solve_unit(place, unit, &mut result);
        }
        result
    }

    fn solve_unit(&self, place: Id<Place>, unit: Id<Commodity>, out: &mut PlaceResult) {
        let mut steps = self.steps(place, unit);
        steps.sort_unstable_by_key(|(moment, _)| *moment);
        let (mut before, mut stretch) = (Qty::ZERO, Stretch::default());
        for (_, step) in steps {
            match step {
                Step::Delta(qty) => stretch.known += qty,
                Step::Unknown { flow, end, sign } => stretch.add_unknown(flow, end, sign),
                Step::Opaque => stretch.opaque = true,
                Step::Anchor(after) | Step::Accepted(after) => {
                    let closing = if matches!(step, Step::Accepted(_)) {
                        Closing::Accepted
                    } else {
                        Closing::Exact(after - before)
                    };
                    stretch.close(place, closing, out);
                    (before, stretch) = (after, Stretch::default());
                }
            }
        }
        stretch.close(place, Closing::Open, out);
    }

    /// Every fact that moves or pins `place`'s balance of `unit`.
    fn steps(&self, place: Id<Place>, unit: Id<Commodity>) -> Vec<(Moment, Step)> {
        let mut steps = Vec::new();
        for &id in &self.book.touching[place] {
            let flow = &self.book.flows[id];
            if self.book.txns[flow.txn].occurrence.is_some() {
                continue;
            }
            for (moment, direction) in lands(self.book, id, flow, self.events.state(id, flow)).into_iter().flatten() {
                for (end, _, sign) in ends(flow, place).filter(|&(_, u, _)| u == unit) {
                    steps.push((moment, self.step_of(place, flow, id, end, sign * direction)));
                }
            }
        }
        steps.extend(
            self.occurrences
                .iter()
                .filter(|step| step.place == place && step.unit == unit)
                .map(|step| (step.moment, step.step)),
        );
        for &index in &self.anchors[place] {
            let Assert { day, amount, gap, .. } = self.book.asserts[index as usize];
            if amount.unit == unit {
                let balance = self.sides.display(place, amount.qty);
                let step = if matches!(gap, Gap::Refused) { Step::Anchor(balance) } else { Step::Accepted(balance) };
                steps.push((Moment { day, fact: Fact::Assert(index) }, step));
            }
        }
        steps
    }

    /// What one end of one flow does to the balance. `sign` is +1 for
    /// arriving here and -1 for leaving, negated on a reversal.
    fn step_of(&self, place: Id<Place>, flow: &Flow, id: Id<Flow>, end: End, sign: i64) -> Step {
        if self.computed_amount(id, end) {
            // A computed journal value is evaluated by the fold, not by this
            // balance-difference pass. Its zero placeholder must never be
            // mistaken for a known zero when solving a neighbouring `?`.
            return Step::Opaque;
        }
        let known = match end {
            End::From => flow.out.qty,
            End::To => flow.arrive.qty,
        };
        let forward = sign == if end == End::To { 1 } else { -1 };
        match flow.infer {
            Infer::Known => Step::Delta(Qty(sign * known.0)),
            // Of an exchange written `? USD -> 7 VTI`, only the side left
            // unwritten is unknown.
            Infer::Unknown if known.is_zero() => Step::Unknown { flow: id, end, sign },
            Infer::Unknown => Step::Delta(Qty(sign * known.0)),
            Infer::All if end == End::To && flow.is_exchange() => Step::Delta(Qty(sign * known.0)),
            // A `=` leg pins its own end's balance, written in display sign.
            Infer::Target { end: pinned, balance } if pinned == end && forward => {
                Step::Anchor(self.sides.display(place, balance))
            }
            Infer::All | Infer::Target { .. } => Step::Opaque,
        }
    }

    fn computed_amount(&self, id: Id<Flow>, end: End) -> bool {
        let flow = &self.book.flows[id];
        let txn = &self.book.txns[flow.txn];
        let Some(program_id) = txn.program else { return false };
        let Some(program) = self.book.journal_programs.get(program_id) else { return false };
        let offset = txn.offset(id);
        if offset.is_some_and(|offset| program.folded_at(offset)) {
            return true;
        }
        let Some(roots) = offset.and_then(|offset| program.roots_of(offset)) else {
            return false;
        };
        (roots.out.is_some() || roots.arrive.is_some()) && !flow.is_exchange()
            || match end {
                End::From => roots.out.is_some(),
                End::To => roots.arrive.is_some(),
            }
    }
}

/// When a flow's value moves, and in which direction: a real flow lands once,
/// a settled one when it settles, and a returned one lands and later reverses.
/// Pending, void and planned flows never move value.
fn lands(book: &Book, id: Id<Flow>, flow: &Flow, state: State) -> [Option<(Moment, i64)>; 2] {
    let on = |day, fact| Moment { day, fact };
    let txn = &book.txns[flow.txn];
    let source = SourceOrder {
        txn: u32::try_from(flow.txn.index()).unwrap_or(u32::MAX),
        flow: u32::try_from(id.index().saturating_sub(txn.flows.start().index())).unwrap_or(u32::MAX),
    };
    let source_fact = Fact::Source(source, SourceFact::Flow(id));
    match state {
        State::Actual => [Some((on(flow.day, source_fact), 1)), None],
        State::Settled(day) => [Some((on(day, Fact::Settle(id)), 1)), None],
        State::Returned(day) => [Some((on(flow.day, source_fact), 1)), Some((on(day, Fact::Settle(id)), -1))],
        State::Pending | State::Void | State::Planned => [None, None],
    }
}

/// The ends of `flow` at `place`: which end, in what commodity, and the sign
/// of its effect on the balance.
fn ends(flow: &Flow, place: Id<Place>) -> impl Iterator<Item = (End, Id<Commodity>, i64)> {
    let from = (flow.from == place).then_some((End::From, flow.out.unit, -1));
    let to = (flow.to == place).then_some((End::To, flow.arrive.unit, 1));
    from.into_iter().chain(to)
}

/// The moves between two anchors.
#[derive(Default)]
struct Stretch {
    known: Qty,
    /// Each unknown flow once, with the net sign of its ends here.
    unknowns: Vec<(Id<Flow>, End, i64)>,
    opaque: bool,
}

impl Stretch {
    fn add_unknown(&mut self, flow: Id<Flow>, end: End, sign: i64) {
        match self.unknowns.iter_mut().find(|(f, ..)| *f == flow) {
            Some((_, _, net)) => *net += sign,
            None => self.unknowns.push((flow, end, sign)),
        }
    }

    /// Solves the stretch, or says why it cannot be solved.
    fn close(self, place: Id<Place>, closing: Closing, out: &mut PlaceResult) {
        let stick = |why: &dyn Fn(Id<Flow>) -> Why, out: &mut PlaceResult| {
            out.stuck.extend(self.unknowns.iter().map(|&(flow, ..)| Stuck { flow, place, why: why(flow) }));
        };
        match (closing, self.unknowns.as_slice()) {
            (_, []) => {}
            (Closing::Open, _) => stick(&|_| Why::NoAnchor, out),
            (Closing::Accepted, _) => stick(&|_| Why::Accepted, out),
            (Closing::Exact(_), _) if self.opaque => stick(&|_| Why::Opaque, out),
            (Closing::Exact(_), unknowns @ [_, _, ..]) => stick(
                &|me| Why::Several(unknowns.iter().map(|&(flow, ..)| flow).filter(|&other| other != me).collect()),
                out,
            ),
            (Closing::Exact(moved), &[(flow, end, net)]) => match Qty(net * (moved - self.known).0) {
                _ if net == 0 => out.stuck.push(Stuck { flow, place, why: Why::Cancels }),
                qty if qty.is_negative() => out.stuck.push(Stuck { flow, place, why: Why::Negative(qty) }),
                qty => out.solved.push(Found { flow, end, qty }),
            },
        }
    }
}

/// What ends a stretch.
enum Closing {
    /// An assertion or `=` leg: the balance moved by this much across it.
    Exact(Qty),
    /// A `!` assertion.
    Accepted,
    /// The end of the book.
    Open,
}

fn cannot_infer(book: &Book, id: Id<Flow>, reasons: &[Stuck]) -> Diagnostic {
    let flow = &book.flows[id];
    let mut d = Diagnostic::error("cannot-infer", "cannot infer the amount of this flow")
        .label(flow.loc, "this amount is unknown");
    for reason in reasons {
        let place = crate::show::place(book, reason.place);
        d = match &reason.why {
            Why::NoAnchor => d.help(format!(
                "assert {place}'s balance after {} so the amount can be solved: `DATE {place} = AMOUNT`",
                flow.day
            )),
            Why::Accepted => d.note(format!(
                "the next assertion on {place} accepts a gap with `!`, so it cannot pin this amount down"
            )),
            Why::Several(others) => {
                for &other in others {
                    d = d.context(book.flows[other].loc, "also unknown");
                }
                d.note(format!("more than one amount is unknown between two assertions on {place}; one equation cannot solve them all"))
            }
            Why::Opaque => d.note(format!(
                "an amount that depends on the running balance (`all` or `=`) shares the stretch on {place}"
            )),
            Why::Negative(qty) => {
                let shown = book.show(axiom_model::Amount::new(*qty, flow.out.unit));
                d.note(format!("the assertions on {place} imply {shown}, which runs this flow backwards; check the assertions or the direction"))
            }
            Why::Cancels => d.note(format!(
                "this flow lands and reverses between the same assertions on {place}, so it changes nothing there"
            )),
        };
    }
    d
}

#[cfg(test)]
mod tests {
    use axiom_core::Day;

    use super::*;
    use crate::fixture::Fixture;

    #[test]
    fn one_unknown_between_assertions_is_the_difference() {
        let mut f = Fixture::new();
        f.flow(1, f.equity, f.checking, 100_000);
        f.assert(2, f.checking, 100_000);
        let atm = f.unknown(3, f.checking, f.cash);
        f.flow(4, f.checking, f.food, 2_000);
        f.assert(5, f.checking, 70_000);
        let book = f.book();
        let Solution { amounts: solved, problems, .. } = solve(&book, &Events::default(), &Sides::of(&book));
        assert!(problems.is_empty());
        assert_eq!(solved[&atm], Amounts { out: Qty(28_000), arrive: Qty(28_000) });
        let _ = Day(0);
    }

    #[test]
    fn two_unknowns_in_one_stretch_are_reported_together() {
        let mut f = Fixture::new();
        f.flow(1, f.equity, f.checking, 50_000);
        let a = f.unknown(2, f.checking, f.cash);
        let b = f.unknown(3, f.checking, f.food);
        f.assert(4, f.checking, 10_000);
        let book = f.book();
        let Solution { amounts: solved, problems, .. } = solve(&book, &Events::default(), &Sides::of(&book));
        assert!(solved.is_empty());
        assert_eq!(problems.len(), 2);
        assert!(problems[0].labels.iter().any(|l| l.loc == book.flows[b].loc && l.text == "also unknown"));
        assert!(problems[1].labels.iter().any(|l| l.loc == book.flows[a].loc));
    }
}
