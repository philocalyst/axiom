//! Stratum 1's result: tallies as filtered sums, with the flows that fed them.
//!
//! A tally is keyed by (owner, year, name). Every `count` lands as one [`Count`] carrying the law, the subject, the
//! flow or gain behind it and the day it was counted, so a tally's provenance is its list of counts: `why` is a filter,
//! not a replay. The dated list answers "what had been counted by April 15" for a closing law.
//!
//! While laws are being evaluated a count has a place in the order they would fire in, one after another ([`Pos`]), and
//! a law that reads a tally reads what had been counted before that place: by the laws of the strata below it, from a
//! [`Ledger`] of their counts, and by the laws it is evaluated with, from the running sums it keeps itself ([`Reads`]).

use std::collections::HashMap;

use axiom_core::{Day, Qty, Ratio, par};
use axiom_engine::Place;
use axiom_model::Book;

use crate::ir::{LawId, Origin, Portion, Resident, TallyId};
use crate::sourcing::Sourcing;

/// One effect of a `count`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Count {
    pub law: LawId,
    /// Whose law fired: the owner for a system's, the place for a kind's.
    pub subject: Place,
    pub owner: Place,
    /// The row of the book's flows that fed it.
    pub row: Option<u32>,
    /// The entry of the outcome's gains that fed it.
    pub gain: Option<u32>,
    /// The day it was counted: the flow's own day, or the closing day for a closing law.
    pub day: Day,
    /// The year it counts toward.
    pub year: i32,
    pub tally: TallyId,
    pub amount: Qty,
    /// Counted by a closing law, from other tallies, rather than from a flow.
    pub closing: bool,
}

pub(crate) type Key = (Place, i32, TallyId);

/// A tally of numbers keeps each as a whole number of millionths, in the `Qty` a tally of money keeps cents in, so that
/// both are summed alike and exactly. A number finer than that is not counted, never rounded.
pub(crate) const PLACES: u8 = 6;

/// The number `count` is, as it is kept in a tally; none if it is finer than a millionth or too large.
pub(crate) fn kept(number: Ratio) -> Option<Qty> {
    let whole = i128::from(number.num) * 10i128.pow(u32::from(PLACES));
    let (kept, rest) = (whole / i128::from(number.den), whole % i128::from(number.den));
    i64::try_from(kept).ok().filter(|kept| rest == 0 && kept.abs() <= Qty::LIMIT).map(Qty)
}

/// The number a tally of numbers holds when it holds `kept`.
pub(crate) fn number(kept: Qty) -> Ratio {
    Ratio::new(kept.0, 10i64.pow(u32::from(PLACES))).expect("a million is not zero")
}

/// A number counted, as it is shown: `2`, `1.5`, with no commodity.
pub fn count_text(kept: Qty) -> String {
    let text = kept.display(PLACES).to_string();
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

impl Count {
    pub(crate) fn key(&self) -> Key {
        (self.owner, self.year, self.tally)
    }
}

/// What a law needs to tell which of the year's counts are of a portion: the system that reads, who is home in it on
/// which days, and where each count's income is sourced.
#[derive(Clone, Copy)]
pub(crate) struct Side<'a> {
    pub book: &'a Book,
    pub resident: &'a Resident,
    pub sourcing: &'a Sourcing,
    pub system: Origin,
}

impl Side<'_> {
    fn has(&self, count: &Count, portion: Portion) -> bool {
        self.sourcing.is(self.book, self.resident, self.system, portion, count)
    }
}

/// What a law can see counted when it is asked.
pub(crate) trait Counted {
    /// What has been counted into `key`. With a day, what had been counted by then (and what closing laws have counted
    /// since); without, everything counted from flows so far.
    fn counted(&self, key: Key, asof: Option<Day>) -> Qty;

    /// What the flows counted into `key` that is of the `portion` for `side`, by `asof`; none where the portion cannot be
    /// told. The counts of a closing law are of the year, and are in no portion of it.
    fn counted_in(&self, _key: Key, _portion: Portion, _side: &Side<'_>, _asof: Option<Day>) -> Option<Qty> {
        None
    }
}

/// Where a fire stands in the order laws fire in when they are asked one after another: the occasion (a flow, the end of
/// a day, a sale), then which of the flow's slices, which law, and which of that fire's counts. Every count of a book has
/// its own, so the counts of laws evaluated apart can be put back in the order the laws would have made them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) struct Pos {
    when: u64,
    /// The slice (24 bits), the law's rank (24 bits) and the count's number in its fire (16 bits), most significant first.
    then: u64,
}

impl Pos {
    /// The place of a fire at occasion `when`, in slice `slice`, of the law of rank `rank`.
    pub fn new(when: u64, slice: u32, rank: u32) -> Pos {
        debug_assert!(slice < 1 << 24 && rank < 1 << 24, "a slice and a rank are numbers of 24 bits");
        Pos { when, then: u64::from(slice) << 40 | u64::from(rank) << 16 }
    }

    /// The place of the `n`th count the fire makes.
    pub fn nth(self, n: u32) -> Pos {
        debug_assert!(n < 1 << 16, "a fire makes fewer than 65536 counts");
        Pos { then: self.then | u64::from(n), ..self }
    }
}

/// The counts of the book, as the dated lists closing laws read. Built once the laws that watch flows have been asked,
/// and added to by the closing laws.
#[derive(Default)]
pub(crate) struct Store {
    /// For each key, the counts flows made: the day, the amount and the count's place in `counts`, which says what it came
    /// from (a portion of the year is told by that).
    dated: HashMap<Key, Vec<(Day, Qty, u32)>>,
    closed: HashMap<Key, Qty>,
    pub counts: Vec<Count>,
}

impl Store {
    /// The store of `counts`, which are in the order they were made. Each worker groups a stretch of them by key, and the
    /// stretches' groups are joined in the order of the stretches, so a key's list is in the order its counts were made.
    pub fn from_counts(workers: usize, counts: Vec<Count>) -> Store {
        let stretches = par::split(counts.len(), workers);
        let groups = par::map_on(workers, &stretches, |stretch| {
            let mut groups: HashMap<Key, Vec<(Day, Qty, u32)>> = HashMap::new();
            for (at, count) in counts[stretch.clone()].iter().enumerate() {
                groups.entry(count.key()).or_default().push((count.day, count.amount, (stretch.start + at) as u32));
            }
            groups
        });
        let mut dated: HashMap<Key, Vec<(Day, Qty, u32)>> = HashMap::new();
        for (key, mut list) in groups.into_iter().flatten() {
            dated.entry(key).or_default().append(&mut list);
        }
        Store { dated, closed: HashMap::new(), counts }
    }

    pub fn add(&mut self, count: Count) {
        if count.closing {
            *self.closed.entry(count.key()).or_default() += count.amount;
        } else {
            self.dated.entry(count.key()).or_default().push((count.day, count.amount, self.counts.len() as u32));
        }
        self.counts.push(count);
    }

    /// What flows dated on or before `day` counted, and what closing laws have counted since.
    pub fn as_of(&self, key: Key, day: Day) -> Qty {
        let flows: Qty = self.dated.get(&key).map_or(Qty::ZERO, |v| v.iter().filter(|(d, ..)| *d <= day).map(|(_, q, _)| *q).sum());
        flows + self.closed.get(&key).copied().unwrap_or_default()
    }

    pub fn keys(&self) -> impl Iterator<Item = &Key> {
        self.dated.keys().chain(self.closed.keys().filter(|k| !self.dated.contains_key(*k)))
    }
}

impl Counted for Store {
    fn counted(&self, key: Key, asof: Option<Day>) -> Qty {
        match asof {
            Some(day) => self.as_of(key, day),
            None => self.dated.get(&key).map_or(Qty::ZERO, |v| v.iter().map(|(_, q, _)| *q).sum()),
        }
    }

    fn counted_in(&self, key: Key, portion: Portion, side: &Side<'_>, asof: Option<Day>) -> Option<Qty> {
        let counted = self.dated.get(&key).map_or(&[][..], Vec::as_slice);
        let of = counted.iter().filter(|&&(day, _, at)| asof.is_none_or(|asof| day <= asof) && side.has(&self.counts[at as usize], portion));
        Some(of.map(|&(_, amount, _)| amount).sum())
    }
}

/// The counts of the strata below, as a law at some place in the order of firing reads them: for each key, the places of
/// its counts in order and the running sum after each. Only the tallies some law of the stratum reads are kept.
#[derive(Default)]
pub(crate) struct Ledger {
    keys: HashMap<Key, Running>,
}

#[derive(Default)]
struct Running {
    at: Vec<Pos>,
    sum: Vec<Qty>,
}

impl Ledger {
    /// The ledger of `streams`, each of which is in order, keeping the counts of the tallies `wanted` names.
    pub fn new(streams: &[Vec<(Pos, Count)>], wanted: impl Fn(TallyId) -> bool) -> Ledger {
        let mut listed: HashMap<Key, Vec<(Pos, Qty)>> = HashMap::new();
        for (at, count) in streams.iter().flatten().filter(|(_, count)| wanted(count.tally)) {
            listed.entry(count.key()).or_default().push((*at, count.amount));
        }
        let keys = listed
            .into_iter()
            .map(|(key, mut list)| {
                list.sort_unstable_by_key(|&(at, _)| at);
                let mut total = Qty::ZERO;
                let sum = list
                    .iter()
                    .map(|&(_, amount)| {
                        total += amount;
                        total
                    })
                    .collect();
                (key, Running { sum, at: list.into_iter().map(|(at, _)| at).collect() })
            })
            .collect();
        Ledger { keys }
    }

    /// What was counted into `key` before `at`.
    fn before(&self, key: Key, at: Pos) -> Qty {
        let Some(running) = self.keys.get(&key) else { return Qty::ZERO };
        match running.at.partition_point(|&counted| counted < at) {
            0 => Qty::ZERO,
            n => running.sum[n - 1],
        }
    }
}

/// What a law fired at one place in the order reads of the tallies: what the strata below counted before it, and what
/// the laws evaluated with it have counted so far. In this order every count so far is dated on or before the day of the
/// fire, so a law asked on a day and a law asked on a flow read the same.
pub(crate) struct Reads<'a> {
    pub ledger: &'a Ledger,
    pub own: &'a HashMap<Key, Qty>,
    pub at: Pos,
}

impl Counted for Reads<'_> {
    fn counted(&self, key: Key, _asof: Option<Day>) -> Qty {
        self.ledger.before(key, self.at) + self.own.get(&key).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn count(owner: u32, tally: u32, amount: i64) -> Count {
        Count { law: LawId(0), subject: Place(0), owner: Place(owner), row: None, gain: None, day: Day(0), year: 2026, tally: TallyId(tally), amount: Qty(amount), closing: false }
    }

    #[test]
    fn a_ledger_answers_with_what_was_counted_strictly_before_a_place() {
        // Two laws' streams, each in order, with the tally of the second also counted into by the first.
        let first = vec![(Pos::new(1, 0, 5), count(0, 7, 100)), (Pos::new(3, 0, 5), count(0, 7, 30)), (Pos::new(3, 0, 5).nth(1), count(1, 7, 1))];
        let second = vec![(Pos::new(2, 0, 9), count(0, 7, 10)), (Pos::new(3, 0, 9), count(0, 8, 99))];
        let ledger = Ledger::new(&[first, second], |tally| tally.0 == 7);
        let key = (Place(0), 2026, TallyId(7));
        assert_eq!(ledger.before(key, Pos::new(0, 9, 9)), Qty(0));
        assert_eq!(ledger.before(key, Pos::new(1, 0, 5)), Qty(0), "a fire does not see its own counts");
        assert_eq!(ledger.before(key, Pos::new(1, 1, 0)), Qty(100), "a later slice of the same flow does");
        assert_eq!(ledger.before(key, Pos::new(2, 0, 9)), Qty(100));
        assert_eq!(ledger.before(key, Pos::new(3, 0, 5)), Qty(110), "the other law's count of an earlier flow is between");
        assert_eq!(ledger.before(key, Pos::new(3, 0, 6)), Qty(140), "and a law of a lower rank has counted on the same flow");
        assert_eq!(ledger.before(key, Pos::new(9, 0, 0)), Qty(140));
        assert_eq!(ledger.before((Place(1), 2026, TallyId(7)), Pos::new(9, 0, 0)), Qty(1), "each owner has its own");
        assert_eq!(ledger.before((Place(0), 2026, TallyId(8)), Pos::new(9, 0, 0)), Qty(0), "only the tallies asked for are kept");
    }

    #[test]
    fn a_law_reads_the_strata_below_and_what_it_has_counted_itself() {
        let ledger = Ledger::new(&[vec![(Pos::new(1, 0, 5), count(0, 7, 100))]], |_| true);
        let key = (Place(0), 2026, TallyId(7));
        let own = HashMap::from([(key, Qty(5))]);
        let reads = |at| Reads { ledger: &ledger, own: &own, at }.counted(key, None);
        assert_eq!(reads(Pos::new(1, 0, 4)), Qty(5));
        assert_eq!(reads(Pos::new(2, 0, 0)), Qty(105));
    }

    #[test]
    fn a_store_groups_counts_by_key_in_the_order_they_were_made_on_any_number_of_workers() {
        let counts: Vec<Count> = (0..1_000).map(|n| Count { day: Day(n), ..count((n % 3) as u32, 1, i64::from(n)) }).collect();
        let key = |owner| (Place(owner), 2026, TallyId(1));
        for workers in [1, 2, 7] {
            let store = Store::from_counts(workers, counts.clone());
            assert_eq!(store.counts, counts);
            let want: Qty = (0..1_000).filter(|n| n % 3 == 1).map(|n| Qty(i64::from(n))).sum();
            assert_eq!(store.counted(key(1), None), want);
            assert_eq!(store.as_of(key(1), Day(99)), (0..100).filter(|n| n % 3 == 1).map(|n| Qty(i64::from(n))).sum());
            assert_eq!(store.keys().count(), 3);
        }
    }
}
