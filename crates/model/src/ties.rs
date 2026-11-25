//! Restricted money after it arrives: whose it is while it sits in an account, and what spending it uses up.
//!
//! A grant's money is the grant's until it is spent as the grant allows (DESIGN §2.5). It arrives in an account tied
//! to the grant, and from then on the money in that account has colours: the grant's, and whatever is untied. An
//! envelope is the same, with its money where its `via` says. Spending draws the money a flow may use, in this order:
//! its own tie's (`car-fund -> kwik-brakes`), then money whose tie permits the flow's purpose, then untied money, and
//! only then money tied to a party that does not permit it. So a payment from an account holding nothing but grant
//! money, for a purpose the grant does not allow, spends the grant's money: that is the spend a grant's laws are asked
//! about. Money moving between the owner's own places keeps its colours, unless the flow ties it (`for car-fund` sets
//! it aside) or releases it (`for me`, or out of an envelope's place).
//!
//! One pass over the actual flows, once the claims have settled, answers two questions that nothing else reads the
//! flows for: which spending flows drew whose money, and how much of each tie's money is left on any day.
//!
//! What a place holds of each tie is not a prefix sum of the flows that carry the tie, because a spend draws by relief
//! order from whatever the place holds, and a move between the owner's places carries what that drew. So the pass is a
//! walk. What the positions refined by tie (DESIGN §2.5) do say, exactly, is which commodities can hold restricted
//! money at all: money gets a tie only by arriving under one, and a tie moves with its money but never changes its
//! commodity. The walk is of those commodities alone.

use std::collections::{BTreeMap, HashMap};

use axiom_core::{Day, Qty, par};
use axiom_engine::{Admit, Flows, Modality, Place, Positions, Unit};

use crate::{Facts, Known, KnownSlot, ME, Value, Word};

/// A spending flow drew `amount` of one tie's money.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Draw {
    pub row: usize,
    pub tie: Place,
    pub amount: Qty,
}

/// A tie's money in one commodity: what was left of it after each day it changed.
type Steps = Vec<(Day, Qty)>;

#[derive(Default)]
pub(crate) struct Ties {
    left: BTreeMap<(Place, Unit), Steps>,
    /// By row, in the order drawn.
    draws: Vec<Draw>,
}

/// The colours of the money in one place: each tie's share of it, and what is untied under [`Place::NONE`].
type Pool = Vec<(Place, Qty)>;

/// Walks the actual flows in day order, each place's money coloured by the ties it arrived under.
///
/// Money of one commodity never turns into another, so each commodity is walked on its own, over its own rows, and
/// the walks share nothing but the facts and the columns they read. They are made side by side, on at most `workers`
/// threads, and joined in the order of the commodities, so the draws come out by row as one walk would make them.
pub(crate) fn walk(workers: usize, facts: &Facts, f: &Flows<Qty>) -> Ties {
    let mut ties = Ties::default();
    if f.tie.iter().all(|&tie| tie == Place::NONE) {
        return ties;
    }
    let tied = Positions::on(workers, f, Admit::ACTUAL, &|_| true).tied_units();
    let mut by_unit: BTreeMap<Unit, Vec<usize>> = BTreeMap::new();
    for i in (0..f.len()).filter(|&i| f.modality[i] == Modality::Actual && f.amount[i].0 > 0 && tied.binary_search(&f.unit[i]).is_ok()) {
        by_unit.entry(f.unit[i]).or_default().push(i);
    }
    let by_unit: Vec<(Unit, Vec<usize>)> = by_unit.into_iter().collect();
    for walked in par::map_on(workers.min(by_unit.len()), &by_unit, |(unit, rows)| walk_unit(facts, f, *unit, rows)) {
        ties.append(walked);
    }
    ties.draws.sort_by_key(|draw| draw.row);
    ties
}

/// The walk of one commodity's actual flows, `rows` of the columns in day order.
fn walk_unit(facts: &Facts, f: &Flows<Qty>, unit: Unit, rows: &[usize]) -> Ties {
    let mut ties = Ties::default();
    let mut pools: HashMap<Place, Pool> = HashMap::new();
    let grant = facts.known_slot(KnownSlot::GrantPurpose);
    for &i in rows {
        let (from, to, amount) = (f.from[i], f.to[i], f.amount[i]);
        // A tie to an entity the owner owns (`share 12% for studio`) says whose the flow is, and restricts nothing: its
        // money is the owner's. So does a tie to a person of the return (`for jordan`, `for riley`): it says who the pay
        // was for or whom the tuition was spent on. `for me` stays, which releases what it moves.
        let tie = Some(f.tie[i]).filter(|&tie| tie == Place::NONE || tie == ME || (facts.pocket(tie) != ME && !facts.is(tie, Known::Taxpayer))).unwrap_or(Place::NONE);
        let (day, purpose) = (f.day[i], f.purpose[i].0);
        if !facts.owned(from) && !facts.owned(to) {
            continue;
        }
        let taken = if facts.owned(from) { draw(facts, grant, pools.entry(from).or_default(), tie, purpose, amount) } else { Vec::new() };
        for &(color, part) in taken.iter().filter(|(color, _)| *color != Place::NONE) {
            ties.change(color, unit, day, -part);
            if !facts.owned(to) {
                ties.draws.push(Draw { row: i, tie: color, amount: part });
            }
        }
        if facts.owned(to) {
            for (color, part) in arriving(facts, from, to, tie, amount, taken) {
                add(pools.entry(to).or_default(), color, part);
                if color != Place::NONE {
                    ties.change(color, unit, day, part);
                }
            }
        }
    }
    ties
}

/// The colours of money arriving at the owned place `to`: from outside, the flow's tie; from another of the owner's
/// places, what left it, unless the flow's tie sets it aside there or releases it.
fn arriving(facts: &Facts, from: Place, to: Place, tie: Place, amount: Qty, taken: Pool) -> Pool {
    if !facts.owned(from) {
        // Money that comes in `for me` is the owner's own: nothing is kept for it (see `keeps`).
        return vec![(if tie == ME { Place::NONE } else { tie }, amount)];
    }
    if tie != Place::NONE {
        return vec![(if keeps(facts, tie, to) { tie } else { Place::NONE }, amount)];
    }
    let drawn: Qty = taken.iter().map(|&(_, part)| part).sum();
    let mut arriving = taken;
    add(&mut arriving, Place::NONE, amount - drawn);
    arriving
}

/// Whether money of `tie` stays its at `place`: an envelope's sits where it is `via`, and nothing is kept for the
/// owner (`for me`).
fn keeps(facts: &Facts, tie: Place, place: Place) -> bool {
    match facts.places[tie.0 as usize].via {
        Some(via) => via == place,
        None => tie != ME,
    }
}

fn add(pool: &mut Pool, color: Place, amount: Qty) {
    if amount.is_zero() {
        return;
    }
    match pool.iter_mut().find(|(c, _)| *c == color) {
        Some((_, q)) => *q += amount,
        None => pool.push((color, amount)),
    }
}

/// Takes `amount` out of a pool, by relief order: the flow's own tie's money, then money whose tie permits the
/// purpose, then untied money, then the rest. What was taken, by colour: a pool that holds less than asked gives what
/// it has. `grant` is the slot a tie names the purpose it allows in.
fn draw(facts: &Facts, grant: Option<Word>, pool: &mut Pool, own: Place, purpose: u32, amount: Qty) -> Pool {
    let rank = |color: Place| match color {
        Place::NONE => 2,
        tie if tie == own => 0,
        tie if permits(facts, grant, tie, purpose) => 1,
        _ => 3,
    };
    pool.sort_by_key(|&(color, _)| rank(color));
    let mut left = amount;
    let mut taken = Vec::new();
    for (color, held) in pool.iter_mut() {
        let part = (*held).min(left);
        if part.0 > 0 {
            *held -= part;
            left -= part;
            taken.push((*color, part));
        }
    }
    pool.retain(|(_, q)| q.0 > 0);
    taken
}

/// Whether a tie lets its money be spent for the purpose: the one it names or any under it, or any, if it names none.
/// An envelope's money is spent only by flows that are its own. `grant` is the slot that names the purpose.
fn permits(facts: &Facts, grant: Option<Word>, tie: Place, purpose: u32) -> bool {
    let allowed = grant.and_then(|slot| facts.slot(tie, slot)).and_then(|prop| match prop.value {
        Value::Purpose(allowed) => Some(allowed),
        _ => None,
    });
    facts.places[tie.0 as usize].via.is_none() && allowed.is_none_or(|allowed| facts.purpose_range(allowed).contains(&purpose))
}

impl Ties {
    /// Adds what the walk of another commodity made: its draws come after, and its ties are other ties' money.
    fn append(&mut self, mut other: Ties) {
        self.left.append(&mut other.left);
        self.draws.append(&mut other.draws);
    }

    /// The tie's money in `unit` changes by `delta` on `day`.
    fn change(&mut self, tie: Place, unit: Unit, day: Day, delta: Qty) {
        let steps = self.left.entry((tie, unit)).or_default();
        let now = steps.last().map_or(Qty::ZERO, |&(_, q)| q) + delta;
        match steps.last_mut() {
            Some((d, q)) if *d == day => *q = now,
            _ => steps.push((day, now)),
        }
    }

    /// The flow's draws, in the order made.
    pub fn draws(&self, row: usize) -> &[Draw] {
        let start = self.draws.partition_point(|d| d.row < row);
        let end = self.draws.partition_point(|d| d.row <= row);
        &self.draws[start..end]
    }

    /// What is left of the tie's money at the end of `day`, in each commodity that has any.
    pub fn remaining(&self, tie: Place, day: Day) -> impl Iterator<Item = (Unit, Qty)> + '_ {
        self.left.range((tie, Unit(0))..=(tie, Unit(u16::MAX))).map(move |(&(_, unit), steps)| (unit, at(steps, day)))
    }

    /// Every tie that held money in `unit` by the end of `day`, and what is left of it.
    pub fn held(&self, unit: Unit, day: Day) -> impl Iterator<Item = (Place, Qty)> + '_ {
        self.left.iter().filter(move |&(&(_, u), steps)| u == unit && steps.first().is_some_and(|&(first, _)| first <= day)).map(move |(&(tie, _), steps)| (tie, at(steps, day)))
    }
}

/// What the steps say at the end of `day`: the last step on or before it, none before the first.
fn at(steps: &Steps, day: Day) -> Qty {
    let seen = steps.partition_point(|&(d, _)| d <= day);
    seen.checked_sub(1).map_or(Qty::ZERO, |last| steps[last].1)
}

#[cfg(test)]
mod tests {
    use axiom_core::Qty;

    use super::*;
    use crate::{Book, Source};

    const GRANT: &str = "base USD
use std
commodity EUR : currency
purpose education
entity me : person
  checking : deposit
  euros : deposit
    holds EUR
entity foundation : grant
  grant-purpose education
entity school #education
entity cafe #dining
opening 2026-01-01
  checking 500 USD
2026-01-05 checking <- foundation 1_000 USD
2026-01-06 checking -> school 400 USD
2026-01-07 checking -> cafe 100 USD
2026-01-08 checking -> cafe 500 USD
";

    /// Flows in another commodity that nothing tied moves.
    const EUROS: &str = "opening 2026-01-01
  euros 300 EUR
2026-01-03 euros -> cafe 20 EUR
2026-01-07 euros <- cafe 5 EUR
";

    fn read(extra: &str) -> Book {
        let text = format!("{GRANT}{extra}");
        let book = Book::read(&[Source { path: "b.ax", text: &text }]);
        assert!(book.diagnostics.iter().all(|d| d.severity != axiom_syntax::Severity::Error), "{:?}", book.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
        book
    }

    /// The days and amounts of the grant's money that spends drew, and what was left on each day, by commodity.
    type Made = (Vec<(Day, Qty)>, Vec<Vec<(Unit, Qty)>>);

    /// What the walk made of the grant's money.
    fn made(book: &Book) -> Made {
        let foundation = book.place("foundation").unwrap();
        let draws = (0..book.flows.len()).flat_map(|row| book.draws(row).iter().map(move |draw| (book.flows.day[row], draw.amount))).collect();
        let left = (4..10).map(|d| book.remaining(foundation, Day::parse(format!("2026-01-0{d}").as_bytes()).unwrap()).collect()).collect();
        (draws, left)
    }

    #[test]
    fn a_commodity_no_tied_flow_moved_is_not_walked_and_changes_nothing_that_is() {
        let (alone, with_euros) = (read(""), read(EUROS));
        let tied = Positions::new(&with_euros.flows, Admit::ACTUAL).tied_units();
        assert_eq!(tied, [with_euros.base], "only the dollars were moved under a tie");
        assert_eq!(made(&alone).0.len(), 2, "the school and, once the untied money ran out, the cafe drew the grant's money");
        assert_eq!(made(&alone), made(&with_euros));
        let foundation = with_euros.place("foundation").unwrap();
        assert!(with_euros.remaining(foundation, Day::parse(b"2026-01-09").unwrap()).all(|(unit, _)| unit == with_euros.base));
    }
}
