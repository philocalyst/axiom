//! Sparse incidence equations, only for explicitly unknown amounts. Normal books
//! never enter this module. Exact rational elimination cannot turn a cycle into
//! an invented balancing entry; a free variable remains a diagnostic.
use crate::ledger::{Controls, Payment, Selection};
use crate::linear::{Equation, add_term, rational};
use crate::{Action, Book, Code, Day, Diagnostic, Event, Gap, Keeps, Mode, Money, Quantity, Sym};
use crate::{PartId, QuantitySlot};
use num_bigint::BigInt;
use num_rational::BigRational as Rational;
use std::{collections::BTreeMap, ops::Range, sync::Arc};
/// A field address in the canonically sorted authored program, or its flat part arena.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Operand {
    Header(crate::EventId, crate::QuantitySlot),
    Part(crate::PartId),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SolvedOperand {
    pub operand: Operand,
    pub quantity: Quantity,
}
pub(crate) fn solution(values: &[SolvedOperand], operand: Operand) -> Option<Quantity> {
    values
        .binary_search_by_key(&operand, |v| v.operand)
        .ok()
        .map(|at| values[at].quantity)
}
/// Only solved monetary fields are retained. Header compatibility views own an
/// ephemeral clone; parts read the same immutable sparse block directly.
#[derive(Clone, Debug)]
pub struct ResolvedProgram<'a> {
    authored: Selection<'a>,
    pub(crate) solutions: Option<Arc<[SolvedOperand]>>,
}
impl<'a> ResolvedProgram<'a> {
    pub fn len(&self) -> usize {
        self.authored.len()
    }
    pub fn is_empty(&self) -> bool {
        self.authored.len() == 0
    }
    pub fn solved(&self) -> std::slice::Iter<'_, SolvedOperand> {
        self.solutions.as_deref().unwrap_or(&[]).iter()
    }
    pub fn get(&self, index: usize) -> Option<std::borrow::Cow<'a, Event>> {
        let (id, original) = self.authored.get(index)?;
        let mut event = std::borrow::Cow::Borrowed(original);
        for slot in [crate::QuantitySlot::Main, crate::QuantitySlot::Received] {
            if let Some(quantity) = solution(
                self.solutions.as_deref().unwrap_or(&[]),
                Operand::Header(id, slot),
            ) {
                let event = event.to_mut();
                match slot {
                    crate::QuantitySlot::Main => event.quantity = Some(quantity),
                    crate::QuantitySlot::Received => event.received = Some(quantity),
                }
                event.unknown.remove(slot);
            }
        }
        Some(event)
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = std::borrow::Cow<'a, Event>> + '_ {
        self.iter_range(0..self.len())
    }
    /// Start at the suffix without walking a historical prefix or cloning parts.
    pub fn iter_range(
        &self,
        range: Range<usize>,
    ) -> impl ExactSizeIterator<Item = std::borrow::Cow<'a, Event>> + '_ {
        range.map(|index| {
            self.get(index)
                .expect("event range belongs to this program")
        })
    }
    pub(crate) fn has_replacements(&self) -> bool {
        self.solutions.is_some()
    }
}
/// Compatibility adapter for callers that explicitly need an owned event array.
pub fn resolve(book: &Book, at: Day) -> Option<(Vec<Event>, Vec<Diagnostic>)> {
    resolve_program(book, at).map(|(program, diagnostics)| {
        (
            program.iter().map(std::borrow::Cow::into_owned).collect(),
            diagnostics,
        )
    })
}
pub fn resolve_program(book: &Book, at: Day) -> Option<(ResolvedProgram<'_>, Vec<Diagnostic>)> {
    let selected = Selection::all(book);
    let mut controls = Controls::new(selected.iter(), &[], false);
    controls.compounds(book, selected, &[]);
    resolve_with_controls(book, selected, at, &controls)
}
pub(crate) fn resolve_with_controls<'a>(
    book: &'a Book,
    selected: Selection<'a>,
    at: Day,
    controls: &Controls,
) -> Option<(ResolvedProgram<'a>, Vec<Diagnostic>)> {
    resolve_with_controls_controlled(book, selected, at, controls, axiom_syntax::Never)
}
pub(crate) fn resolve_with_controls_controlled<'a>(
    book: &'a Book,
    selected: Selection<'a>,
    at: Day,
    controls: &Controls,
    control: impl axiom_syntax::Control + Copy,
) -> Option<(ResolvedProgram<'a>, Vec<Diagnostic>)> {
    let mut units = BTreeMap::<Sym, Vec<Operand>>::new();
    for (id, event) in selected.indexed() {
        if control.cancelled() {
            return None;
        }
        if event.day > at || event.mode == Mode::Planned || controls.voids(event) {
            continue;
        }
        if matches!(event.action, Action::Transfer | Action::Exchange) {
            for (slot, q) in [
                (QuantitySlot::Main, event.quantity),
                (QuantitySlot::Received, event.received),
            ] {
                if event.unknown.contains(slot)
                    && let Some(q) = q
                {
                    units
                        .entry(q.unit)
                        .or_default()
                        .push(Operand::Header(id, slot));
                }
            }
        }
        if let Action::Compound(flow) = event.action {
            for index in book.flows[flow as usize].parts.clone() {
                let part = &book.parts[index];
                if let crate::flow::Amount::Hole(unit) = part.amount {
                    let source = crate::flow::Bound {
                        site: book.part_source(index),
                        part: Some(part),
                        quantity: Quantity::new(Money::ZERO, unit),
                        received: None,
                        from: part.from,
                        to: part.to,
                    }
                    .event(event, book);
                    if !controls.voids(&source) {
                        units.entry(unit).or_default().push(Operand::Part(
                            PartId::new(index)
                                .expect("compiled part index fits its checked identity"),
                        ));
                    }
                }
            }
        }
    }
    if units.is_empty() {
        return None;
    }
    let units: Vec<_> = units.into_iter().collect();
    let solved = crate::map(&units, |(unit, variables)| {
        solve_unit(book, selected, *unit, variables, at, controls, control)
    });
    if control.cancelled() {
        return None;
    }
    let mut solutions = Vec::new();
    let mut diagnostics = Vec::new();
    for ((unit, _), results) in units.iter().zip(solved) {
        for (operand, result) in results {
            match result.and_then(|value| {
                if value < Money::ZERO {
                    Err("an inferred payment cannot be negative; reverse its arrow explicitly")
                } else {
                    Ok(value)
                }
            }) {
                Ok(value) => solutions.push(SolvedOperand {
                    operand,
                    quantity: Quantity::new(value, *unit),
                }),
                Err(message) => {
                    let location = match operand {
                        Operand::Header(id, _) => book.events[id.index()].location,
                        Operand::Part(id) => book.parts[id.index()].location,
                    };
                    diagnostics.push(Diagnostic::error(Code::Inference, location, message));
                }
            }
        }
    }
    solutions.sort_unstable_by_key(|value| value.operand);
    let solutions = (!solutions.is_empty()).then(|| Arc::from(solutions));
    Some((
        ResolvedProgram {
            authored: selected,
            solutions,
        },
        diagnostics,
    ))
}

#[derive(Default)]
struct Position {
    equation: Equation,
    opaque: bool,
}
fn incidence(
    book: &Book,
    positions: &mut BTreeMap<Sym, Position>,
    ends: (Sym, Sym),
    quantity: Quantity,
    unit: Sym,
    column: Option<usize>,
) {
    contribution(
        book,
        positions,
        ends,
        crate::ledger::Amount::Known(quantity),
        unit,
        column,
    );
}
/// An affine column is a symbolic term, never an observed zero quantity.
/// Unsupported partial allocations make only their actual endpoint opaque.
fn contribution(
    book: &Book,
    positions: &mut BTreeMap<Sym, Position>,
    ends: (Sym, Sym),
    amount: crate::ledger::Amount,
    unit: Sym,
    column: Option<usize>,
) {
    if amount.unit() != unit {
        return;
    }
    for (account, sign) in [(ends.0, -1), (ends.1, 1)] {
        let account = book.custody(account).unwrap_or(account);
        if !book.owned(account) {
            continue;
        }
        let position = positions.entry(account).or_default();
        let sign = rational(Money::from(sign));
        if let Some(column) = column {
            add_term(&mut position.equation.terms, column, sign);
        } else if let Some(quantity) = amount.known() {
            position.equation.value += rational(quantity.value) * sign;
        } else {
            position.opaque = true;
        }
    }
}
struct Payments<'a> {
    controls: &'a Controls,
    states: Vec<(Payment, [Option<usize>; 2])>,
}
impl Payments<'_> {
    fn record(
        &mut self,
        event: &Event,
        columns: [Option<usize>; 2],
        book: &Book,
    ) -> Result<(), &'static str> {
        if event.mode == Mode::Pending || self.controls.tracks(event) {
            let event = if event.mode == Mode::Posted {
                book.motion(event)
                    .map_err(|_| "an entity's via must name one physical account")?
                    .0
            } else {
                std::borrow::Cow::Borrowed(event)
            };
            let payment = Payment::new(event.into_owned(), |unit| book.precision(unit))
                .map_err(|_| "an unresolved pending amount needs a causal settlement constraint")?;
            self.states.push((payment, columns));
        }
        Ok(())
    }
}
#[allow(clippy::too_many_arguments)]
fn project(
    selected: Selection<'_>,
    event: &Event,
    positions: &mut BTreeMap<Sym, Position>,
    unit: Sym,
    mut payments: Option<&mut Payments<'_>>,
    before: crate::Anchor,
    columns: &BTreeMap<Operand, usize>,
    control: impl axiom_syntax::Control + Copy,
) -> Result<(), &'static str> {
    let book = selected.book();
    if event.mode != Mode::Posted {
        if let Some(payments) = payments {
            payments.record(event, [None; 2], book)?;
        }
        return Ok(());
    }
    if payments.as_ref().is_some_and(|p| p.controls.voids(event)) {
        return Ok(());
    }
    let mut header = event.clone();
    let program = match event.action {
        Action::Compound(id) => Some(id),
        Action::Keep => {
            let promise = book
                .promises
                .get(event.from)
                .ok_or("unknown contract in inference")?;
            if promise.loan.is_some() {
                return Err("unknown amounts across loan state need a causal constraint solution");
            }
            if !book.active_at(promise.name, event.day) {
                return Ok(());
            }
            let (stream_id, due) = match book.keeps(promise, event.day) {
                Keeps::Occurrence { stream, due } => (stream, due),
                Keeps::Outside => return Err("contract occurrence outside schedule"),
                Keeps::Ambiguous => return Err("ambiguous contract occurrence"),
            };
            let stream = book.stream(stream_id);
            header.action = Action::Transfer;
            header.from = if stream.header.incoming {
                promise.party
            } else {
                stream.header.holding
            };
            header.to = if stream.header.incoming {
                stream.header.holding
            } else {
                promise.party
            };
            header.quantity = Some(
                event
                    .quantity
                    .map_or_else(|| book.stream_amount(stream, due), Ok)
                    .map_err(|_| "contract amount overflow in inference")?,
            );
            stream.body.map(|id| id.index())
        }
        _ => None,
    };
    if let Some(id) = program {
        let valid = std::cell::Cell::new(true);
        let flow = &book.flows[id as usize];
        // A running-balance operand obstructs only the places it touches;
        // an observation at another owned endpoint may still identify a hole.
        for part in &book.parts[flow.parts.clone()] {
            let relevant = match part.amount {
                crate::flow::Amount::Target(q) => q.unit == unit,
                crate::flow::Amount::All(requested) => requested.is_none_or(|u| u == unit),
                _ => false,
            };
            if relevant {
                for end in [part.from, part.to] {
                    let end = book.custody(end).unwrap_or(end);
                    if book.owned(end) {
                        positions.entry(end).or_default().opaque = true;
                    }
                }
            }
        }
        let bound = flow.bind_operands(
            &header,
            book,
            |account, commodity| {
                let account = book
                    .custody(account)
                    .map_err(crate::flow::Error::Inventory)?;
                if commodity != unit
                    || positions
                        .get(&account)
                        .is_some_and(|position| !position.equation.terms.is_empty())
                {
                    valid.set(false);
                    return Err(crate::flow::Error::Inference(
                        "source inventory depends on an unresolved amount",
                    ));
                }
                // Flow's callback can only carry binding errors. The
                // administrative error remains on the sticky outer control;
                // Invalid only unwinds binding and is never diagnosed below.
                crate::ledger::inventory_before_controlled(
                    selected, before, account, commodity, event.day, control,
                )
                .unwrap_or(Err(crate::flow::Error::Invalid))
            },
            |_| {
                valid.set(false);
                None
            },
            |expression, _| {
                book.expression(expression)
                    .evaluate(&crate::expr::Constant(book))
                    .and_then(|value| value.quantity(book.base, book.precision(book.base) as u8))
                    .map_err(|_| {
                        crate::flow::Error::Inference("a computed operand reads live ledger state")
                    })
            },
            crate::flow::Operands {
                control,
                literal: |q, _| Ok(q),
                hole: |_, _| None,
            },
        );
        if control.cancelled() {
            return Ok(());
        }
        let bound = bound.map_err(|error| match error {
            crate::flow::Error::Inference(message) => message,
            _ => "a compound flow cannot be resolved independently of unknown balances",
        })?;
        if !valid.get() {
            return Err("a balance-dependent component reads an unresolved amount");
        }
        if let Some(total) = header.quantity.filter(|_| !header.unknown.contains(QuantitySlot::Main))
            && bound.holes.iter().any(|(_, part)| matches!(part.amount, crate::flow::Amount::Hole(unit) if unit != total.unit))
        {
            return Err("an unresolved foreign-currency leg needs independent exchange-side binding");
        }
        for (id, part) in &bound.holes {
            let crate::flow::Amount::Hole(commodity) = part.amount else {
                unreachable!()
            };
            let Some(&column) = columns.get(&Operand::Part(*id)) else {
                continue;
            };
            let source = crate::flow::Bound {
                site: book.part_source(id.index()),
                part: Some(part),
                quantity: Quantity::new(Money::ZERO, commodity),
                received: None,
                from: part.from,
                to: part.to,
            }
            .event(&header, book);
            if payments.as_ref().is_some_and(|p| p.controls.voids(&source)) {
                continue;
            }
            incidence(
                book,
                positions,
                (source.from, source.to),
                Quantity::new(Money::ZERO, commodity),
                unit,
                Some(column),
            );
            if let Some(payments) = payments.as_deref_mut() {
                payments.record(&source, [Some(column); 2], book)?;
            }
        }
        // The shared binder owns the residual's constant and endpoints. Its
        // affine terms subtract only the budget-consuming observed operands.
        if let Some(residual) = bound.residual {
            let event = residual.event(&header, book);
            project(
                selected, &event, positions, unit, None, before, columns, control,
            )?;
            for (id, part) in &bound.holes {
                if !matches!(
                    part.role,
                    crate::flow::Role::Leg { .. } | crate::flow::Role::Carve
                ) {
                    continue;
                }
                let crate::flow::Amount::Hole(commodity) = part.amount else {
                    unreachable!()
                };
                if let Some(&column) = columns.get(&Operand::Part(*id)) {
                    incidence(
                        book,
                        positions,
                        (event.to, event.from),
                        Quantity::new(Money::ZERO, commodity),
                        unit,
                        Some(column),
                    );
                }
            }
        }
        for value in bound.motions {
            let event = value.event(&header, book);
            project(
                selected,
                &event,
                positions,
                unit,
                payments.as_deref_mut(),
                before,
                columns,
                control,
            )?;
        }
        return Ok(());
    }
    let amounts = header
        .amounts(|commodity| book.precision(commodity))
        .map_err(|_| "exchange quantities are inconsistent in the balance constraints")?;
    contribution(
        book,
        positions,
        (header.from, Sym(0)),
        amounts.outgoing,
        unit,
        None,
    );
    contribution(
        book,
        positions,
        (Sym(0), header.to),
        amounts.incoming,
        unit,
        None,
    );
    if let Some(payments) = payments {
        payments.record(&header, [None; 2], book)?;
    }
    Ok(())
}
fn solve_unit(
    book: &Book,
    selected: Selection<'_>,
    unit: Sym,
    variables: &[Operand],
    at: Day,
    controls: &Controls,
    control: impl axiom_syntax::Control + Copy,
) -> Vec<(Operand, Result<Money, &'static str>)> {
    let columns: BTreeMap<Operand, usize> = variables
        .iter()
        .copied()
        .enumerate()
        .map(|(column, event)| (event, column))
        .collect();
    let mut positions = BTreeMap::<Sym, Position>::new();
    let mut rows = Vec::new();
    let mut payments = Payments {
        controls,
        states: Vec::new(),
    };
    for (id, event) in selected.indexed().filter(|(_, e)| e.day <= at) {
        if control.cancelled() {
            return Vec::new();
        }
        if event.mode == Mode::Planned || controls.voids(event) {
            continue;
        }
        if !book.computed_amounts(event.anchor).is_empty() {
            return variables
                .iter()
                .map(|&index| (index, Err("a computed operand reads live ledger state")))
                .collect();
        }
        if matches!(event.action, Action::Transfer | Action::Exchange)
            && event.mode == Mode::Pending
        {
            let main = columns
                .get(&Operand::Header(id, QuantitySlot::Main))
                .copied();
            let arrival = columns
                .get(&Operand::Header(id, QuantitySlot::Received))
                .copied();
            let ends = if event.action == Action::Transfer {
                [main; 2]
            } else {
                [main, arrival]
            };
            if let Err(error) = payments.record(event, ends, book) {
                return variables.iter().map(|&index| (index, Err(error))).collect();
            }
            continue;
        }
        match event.action {
            Action::Opening | Action::Acquire => {
                if let Some(q) = event.quantity.filter(|q| q.unit == unit) {
                    let sign = if book.is_debt(event.to) { -1 } else { 1 };
                    positions.entry(event.to).or_default().equation.value +=
                        rational(q.value) * Rational::from_integer(BigInt::from(sign));
                }
            }
            Action::Transfer | Action::Exchange if event.mode == Mode::Posted => {
                let main = columns
                    .get(&Operand::Header(id, QuantitySlot::Main))
                    .copied();
                let arrival = columns
                    .get(&Operand::Header(id, QuantitySlot::Received))
                    .copied();
                if main.is_some() || arrival.is_some() {
                    if event.price.is_some() {
                        return variables.iter().map(|&operand| (operand, Err("a priced exchange hole needs an explicit other-side amount"))).collect();
                    }
                    if let Some(q) = event.quantity {
                        if event.action == Action::Transfer {
                            incidence(book, &mut positions, (event.from, event.to), q, unit, main);
                        } else {
                            incidence(book, &mut positions, (event.from, Sym(0)), q, unit, main);
                            if let Some(q) = event.received {
                                incidence(
                                    book,
                                    &mut positions,
                                    (Sym(0), event.to),
                                    q,
                                    unit,
                                    arrival,
                                );
                            }
                        }
                    }
                    if let Err(error) = payments.record(
                        event,
                        if event.action == Action::Transfer {
                            [main; 2]
                        } else {
                            [main, arrival]
                        },
                        book,
                    ) {
                        return variables
                            .iter()
                            .map(|&operand| (operand, Err(error)))
                            .collect();
                    }
                } else if let Err(error) = project(
                    selected,
                    event,
                    &mut positions,
                    unit,
                    Some(&mut payments),
                    event.anchor,
                    &columns,
                    control,
                ) {
                    return variables
                        .iter()
                        .map(|&operand| (operand, Err(error)))
                        .collect();
                }
            }
            Action::Assert => {
                let Some(quantity) = event.quantity.filter(|q| q.unit == unit) else {
                    continue;
                };
                let position = positions.entry(event.from).or_default();
                let expected = if book.is_a(event.from, "debt") {
                    -quantity.value
                } else {
                    quantity.value
                };
                if event.gap == Gap::Refused
                    && !position.opaque
                    && !position.equation.terms.is_empty()
                {
                    rows.push(Equation {
                        terms: position.equation.terms.clone(),
                        value: rational(expected) - &position.equation.value,
                    });
                }
                // Every observation starts the next inference window. A known
                // mismatch is reconciled by the fold; it must not constrain an
                // unrelated hole or make all equations inconsistent. Accepted
                // gaps end a window without determining its unknown payments.
                position.opaque = false;
                position.equation.terms.clear();
                position.equation.value = rational(expected);
            }
            Action::Compound(_) | Action::Keep => {
                if let Err(error) = project(
                    selected,
                    event,
                    &mut positions,
                    unit,
                    Some(&mut payments),
                    event.anchor,
                    &columns,
                    control,
                ) {
                    return variables
                        .iter()
                        .map(|&operand| (operand, Err(error)))
                        .collect();
                }
            }
            Action::Settle | Action::Returned | Action::Void => {
                for (payment, columns) in &mut payments.states {
                    if !payment.targeted_by(event) {
                        continue;
                    }
                    let exact = payment.event().mode == Mode::Posted
                        || match event.action {
                            Action::Settle => {
                                payment.settled().is_zero()
                                    && event
                                        .quantity
                                        .map_or(payment.remaining(), |quantity| quantity.value)
                                        == payment.remaining()
                            }
                            Action::Returned => payment.remaining().is_zero(),
                            _ => false,
                        };
                    // Invalid controls remain fold diagnostics; they cannot poison unrelated holes.
                    let Ok(Some(movement)) = payment.apply(event, |unit| book.precision(unit))
                    else {
                        continue;
                    };
                    let columns = if movement.reversal {
                        [columns[1], columns[0]]
                    } else {
                        *columns
                    };
                    let amounts = movement
                        .amounts(|commodity| book.precision(commodity))
                        .map_err(
                            |_| "exchange quantities are inconsistent in the balance constraints",
                        );
                    let Ok(amounts) = amounts else {
                        return variables.iter().map(|&operand| (operand, Err("exchange quantities are inconsistent in the balance constraints"))).collect();
                    };
                    for (ends, amount, column) in [
                        ((movement.from, Sym(0)), amounts.outgoing, columns[0]),
                        ((Sym(0), movement.to), amounts.incoming, columns[1]),
                    ] {
                        if column.is_some() && !exact {
                            // Rounded fractional allocation does not identify an
                            // original missing total; preserve that ignorance.
                            contribution(
                                book,
                                &mut positions,
                                ends,
                                crate::ledger::Amount::Unknown(amount.unit()),
                                unit,
                                None,
                            );
                        } else {
                            contribution(book, &mut positions, ends, amount, unit, column);
                        }
                    }
                }
            }
            _ => {}
        }
    }
    variables
        .iter()
        .copied()
        .zip(crate::linear::solve_controlled(
            rows,
            variables.len(),
            book.precision(unit),
            control,
        ))
        .collect()
}

#[cfg(test)]
mod controlled_inventory_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Quota {
        seen: AtomicUsize,
        stop: usize,
    }
    impl axiom_syntax::Control for Quota {
        fn cancelled(&self) -> bool {
            self.seen.fetch_add(1, Ordering::Relaxed) + 1 >= self.stop
        }
    }
    fn book(dynamic: bool, rows: usize) -> Book {
        let mut text = String::from(
            "base USD\naccount checking\naccount savings\naccount reserve\nentity client\nopening 2026-01-01\n  checking 10000 USD\n",
        );
        for _ in 0..rows {
            text.push_str("2026-01-02 client -> checking 1 USD\n");
        }
        text.push_str(&format!("2026-01-05 checking ->\n  -> reserve ? USD\n  -> savings {}5 USD\n2026-01-05 reserve = 7 USD\n",if dynamic{"= "}else{""}));
        crate::compile(vec![crate::Source::new("inventory-cancel.ax", text)])
    }
    fn resolve<'a>(
        book: &'a Book,
        control: impl axiom_syntax::Control + Copy,
    ) -> Option<(ResolvedProgram<'a>, Vec<Diagnostic>)> {
        let selected = Selection::all(book);
        let mut controls = Controls::new(selected.iter(), &[], false);
        controls.compounds(book, selected, &[]);
        resolve_with_controls_controlled(
            book,
            selected,
            "2026-01-31".parse().unwrap(),
            &controls,
            control,
        )
    }
    #[test]
    fn interruption_reaches_dynamic_inventory_scanning_and_its_nested_fold() {
        let rows = 600;
        let literal = book(false, rows);
        let dynamic = book(true, rows);
        let count = Quota {
            seen: AtomicUsize::new(0),
            stop: usize::MAX,
        };
        assert!(resolve(&literal, &count).unwrap().1.is_empty());
        let ordinary = count.seen.load(Ordering::Relaxed);
        let full = Quota {
            seen: AtomicUsize::new(0),
            stop: usize::MAX,
        };
        assert!(resolve(&dynamic, &full).unwrap().1.is_empty());
        assert!(full.seen.load(Ordering::Relaxed) > ordinary + 3 * rows);
        for stop in [ordinary + rows / 2, ordinary + 3 * rows] {
            let control = Quota {
                seen: AtomicUsize::new(0),
                stop,
            };
            assert!(
                resolve(&dynamic, &control).is_none(),
                "administrative cancellation must not become numeric solution diagnostics"
            );
            assert!(control.seen.load(Ordering::Relaxed) >= stop);
        }
    }
}
