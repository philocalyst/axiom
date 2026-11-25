//! Flows as columns (DESIGN §3).
//!
//! A flow moves an amount of one unit from one place to another on a day, for a purpose, in a modality. A book's
//! flows are kept as a structure of arrays sorted by `(day, written order)`: every stage after this reads only the
//! columns it needs, front to back, and a view's predicate over a million flows is a few vector compares a row.

use std::ops::Range;

use axiom_core::{Day, Knowledge, par};

/// A place value can be in: an account, a holding, a party's end, a tab of claims. Numbered by the model.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Place(pub u32);

impl Place {
    /// No place: an untied amount's tie.
    pub const NONE: Place = Place(u32::MAX);
}

/// A commodity: `USD`, `VTI`, `HOUSE`. Numbered by the model.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Unit(pub u16);

/// A purpose, by its number in the purpose tree's pre-order, so a subtree is a range (see `axiom_core::tree`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Purpose(pub u32);

/// How a flow is known (DESIGN §2.2). A view admits a set of modalities, as a mask, and sees only those flows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Modality {
    /// It happened.
    Actual = 1,
    /// It may yet happen, or may not: a check written and not cashed, a pending card charge.
    Maybe = 2,
    /// It is expected: an occurrence a promise falls due on past the frontier, a budget's allocation.
    Planned = 4,
    /// It is asked about: a withdrawal tried to see what it costs, a draft not yet written.
    Hypothetical = 8,
}

/// A set of modalities a view admits.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Admit(pub u8);

impl Admit {
    /// The books as they stand.
    pub const ACTUAL: Admit = Admit(Modality::Actual as u8);
    /// What may still move: the actual and the maybe.
    pub const COMMITTED: Admit = Admit(Modality::Actual as u8 | Modality::Maybe as u8);
    /// The books carried forward: the actual, the maybe and the planned.
    pub const FORECAST: Admit = Admit(Modality::Actual as u8 | Modality::Maybe as u8 | Modality::Planned as u8);
    /// Everything, the asked-about included.
    pub const TRIAL: Admit = Admit(0x0F);

    pub const fn admits(self, modality: Modality) -> bool {
        self.0 & modality as u8 != 0
    }
}

/// One flow, as it is written into the columns.
#[derive(Clone, Copy, Debug)]
pub struct Row<K> {
    pub day: Day,
    pub from: Place,
    pub to: Place,
    pub unit: Unit,
    pub purpose: Purpose,
    pub modality: Modality,
    pub amount: K,
    /// Whose money it is, when it is tied (`for trip-fund`): [`Place::NONE`] when it is anyone's.
    pub tie: Place,
    /// The source line it came from, for `why` and for diagnostics.
    pub source: u32,
}

/// Every flow of a book, sorted by day and then by the order written.
#[derive(Clone, Debug, Default)]
pub struct Flows<K> {
    pub day: Vec<Day>,
    pub from: Vec<Place>,
    pub to: Vec<Place>,
    pub unit: Vec<Unit>,
    pub purpose: Vec<Purpose>,
    pub modality: Vec<Modality>,
    pub amount: Vec<K>,
    pub tie: Vec<Place>,
    pub source: Vec<u32>,
}

/// A stretch of every column of [`Flows`], lent to the worker that fills it.
struct Part<'f, K> {
    day: &'f mut [Day],
    from: &'f mut [Place],
    to: &'f mut [Place],
    unit: &'f mut [Unit],
    purpose: &'f mut [Purpose],
    modality: &'f mut [Modality],
    amount: &'f mut [K],
    tie: &'f mut [Place],
    source: &'f mut [u32],
}

impl<K: Copy> Part<'_, K> {
    /// The rows of `rows` that `order` names, one after another, written into the part.
    fn gather(&mut self, rows: &[Row<K>], order: &[u32]) {
        for (i, &row) in order.iter().enumerate() {
            let row = &rows[row as usize];
            self.day[i] = row.day;
            self.from[i] = row.from;
            self.to[i] = row.to;
            self.unit[i] = row.unit;
            self.purpose[i] = row.purpose;
            self.modality[i] = row.modality;
            self.amount[i] = row.amount;
            self.tie[i] = row.tie;
            self.source[i] = row.source;
        }
    }
}

/// The first `len` elements of `rest`, which is left with the others.
fn cut<'f, T>(rest: &mut &'f mut [T], len: usize) -> &'f mut [T] {
    let (head, tail) = std::mem::take(rest).split_at_mut(len);
    *rest = tail;
    head
}

impl<K: Knowledge + Send + Sync> Flows<K> {
    /// The columns of `rows`, sorted by day and stable within a day: written order breaks ties, never anything else.
    /// The rows are spent; a caller that wants them again lends them to [`Flows::of`].
    pub fn new(rows: Vec<Row<K>>) -> Flows<K> {
        Flows::of(&rows)
    }

    /// The columns of `rows`, which stay the caller's, sorted by day and stable within a day.
    pub fn of(rows: &[Row<K>]) -> Flows<K> {
        Flows::of_on(par::workers(rows.len()), rows)
    }

    /// [`Flows::of`] on at most `workers` threads, as many as the rows repay: the columns are the same on any number.
    ///
    /// It is the numbers of the rows that are sorted ([`Flows::by_day_on`]), and each worker reads the rows once, in that
    /// order, into a stretch of the columns of its own: a row is half a kilobyte of paths, and a stable sort of the rows
    /// themselves moves each one many times over.
    pub fn of_on(workers: usize, rows: &[Row<K>]) -> Flows<K> {
        let workers = par::enough(workers, rows.len());
        let order = Flows::by_day_on(workers, rows);
        let stretches = par::split(rows.len(), workers);
        let mut flows = Flows::blank(rows.len());
        let mut parts = flows.parts(&stretches);
        par::each(&mut parts, |i, part| part.gather(rows, &order[stretches[i].clone()]));
        flows
    }

    /// The numbers of `rows` in the order of their days, and as written within a day.
    pub fn by_day(rows: &[Row<K>]) -> Vec<u32> {
        Flows::by_day_on(par::workers(rows.len()), rows)
    }

    /// [`Flows::by_day`] on at most `workers` threads, as many as the rows repay: the order is the same on any number.
    ///
    /// Days are small dense numbers, so the order is a parallel stable counting sort ([`par::counting_sort`]). That
    /// counts every day for every worker, which pays only where the days are not spread wider than the rows are many: a
    /// book of few rows, or of rows over centuries, is sorted by comparison instead, to the same order.
    pub fn by_day_on(workers: usize, rows: &[Row<K>]) -> Vec<u32> {
        let workers = par::enough(workers, rows.len());
        let chunks = par::split(rows.len(), workers);
        let days = |chunk: &Range<usize>| rows[chunk.clone()].iter().map(|row| row.day.0);
        let spans = if workers == 1 { Vec::new() } else { par::map_on(workers, &chunks, |chunk| days(chunk).min().zip(days(chunk).max())) };
        let first = spans.iter().flatten().map(|&(first, _)| first).min();
        let last = spans.iter().flatten().map(|&(_, last)| last).max();
        let radix = first.zip(last).map_or(usize::MAX, |(first, last)| (i64::from(last) - i64::from(first)) as usize + 1);
        if radix.saturating_mul(workers) > rows.len() {
            let mut order: Vec<u32> = (0..rows.len() as u32).collect();
            order.sort_by_key(|&row| rows[row as usize].day);
            return order;
        }
        let first = i64::from(first.unwrap_or_default());
        par::counting_sort(&chunks, radix, |chunk| chunk.map(|row| row as u32), |&row| (i64::from(rows[row as usize].day.0) - first) as usize)
    }

    /// Columns of `len` rows of nothing, for the parts to fill.
    fn blank(len: usize) -> Flows<K> {
        Flows {
            day: vec![Day(0); len],
            from: vec![Place(0); len],
            to: vec![Place(0); len],
            unit: vec![Unit(0); len],
            purpose: vec![Purpose(0); len],
            modality: vec![Modality::Actual; len],
            amount: vec![K::ZERO; len],
            tie: vec![Place(0); len],
            source: vec![0; len],
        }
    }

    /// The columns cut at the consecutive `stretches` that cover them, a part for each, so that each can be written by
    /// a worker of its own.
    fn parts(&mut self, stretches: &[Range<usize>]) -> Vec<Part<'_, K>> {
        let Flows { day, from, to, unit, purpose, modality, amount, tie, source } = self;
        let (mut day, mut from, mut to, mut unit, mut purpose) = (day.as_mut_slice(), from.as_mut_slice(), to.as_mut_slice(), unit.as_mut_slice(), purpose.as_mut_slice());
        let (mut modality, mut amount, mut tie, mut source) = (modality.as_mut_slice(), amount.as_mut_slice(), tie.as_mut_slice(), source.as_mut_slice());
        stretches
            .iter()
            .map(|stretch| {
                let len = stretch.len();
                Part {
                    day: cut(&mut day, len),
                    from: cut(&mut from, len),
                    to: cut(&mut to, len),
                    unit: cut(&mut unit, len),
                    purpose: cut(&mut purpose, len),
                    modality: cut(&mut modality, len),
                    amount: cut(&mut amount, len),
                    tie: cut(&mut tie, len),
                    source: cut(&mut source, len),
                }
            })
            .collect()
    }
}

impl<K: Knowledge> Flows<K> {

    pub fn len(&self) -> usize {
        self.day.len()
    }

    pub fn is_empty(&self) -> bool {
        self.day.is_empty()
    }

    /// The rows dated `from ..= until`: a range of the columns, found by two binary searches.
    pub fn window(&self, from: Day, until: Day) -> std::ops::Range<usize> {
        self.day.partition_point(|&d| d < from)..self.day.partition_point(|&d| d <= until)
    }

    /// The sum of the admitted flows dated `from ..= until` whose purpose is in `purposes` (a subtree's pre-order
    /// range), as the flows' signed effect on the owner: arrivals at `owned` places count positive, departures negative.
    /// One pass over the window's columns with no branches but the predicate.
    pub fn purpose_total(
        &self,
        from: Day,
        until: Day,
        purposes: std::ops::Range<u32>,
        admit: Admit,
        owned: impl Fn(Place) -> bool,
    ) -> K {
        let mut sum = K::ZERO;
        for i in self.window(from, until) {
            if !admit.admits(self.modality[i]) || !purposes.contains(&self.purpose[i].0) {
                continue;
            }
            match (owned(self.from[i]), owned(self.to[i])) {
                (true, false) => sum = sum - self.amount[i],
                (false, true) => sum = sum + self.amount[i],
                _ => {}
            }
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axiom_core::Qty;

    /// `len` rows over `days` days from `first`, in an order that is not the order of their days.
    fn rows(len: usize, first: i32, days: u64) -> Vec<Row<Qty>> {
        let mut state = 0x9e37_79b9_7f4a_7c15_u64;
        let mut next = || {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            state >> 33
        };
        (0..len)
            .map(|i| Row {
                day: Day(first + (next() % days) as i32),
                from: Place((next() % 50) as u32),
                to: Place((next() % 50) as u32),
                unit: Unit((next() % 3) as u16),
                purpose: Purpose((next() % 9) as u32),
                modality: if next() % 4 == 0 { Modality::Planned } else { Modality::Actual },
                amount: Qty(next() as i64 % 10_000),
                tie: Place::NONE,
                source: i as u32,
            })
            .collect()
    }

    /// What sorting the rows themselves, stably, makes of them.
    fn sorted(rows: &[Row<Qty>]) -> Vec<Row<Qty>> {
        let mut sorted = rows.to_vec();
        sorted.sort_by_key(|row| row.day);
        sorted
    }

    fn same(flows: &Flows<Qty>, want: &[Row<Qty>]) {
        assert_eq!(flows.len(), want.len());
        for (i, row) in want.iter().enumerate() {
            let got = (flows.day[i], flows.from[i], flows.to[i], flows.unit[i], flows.purpose[i], flows.modality[i], flows.amount[i], flows.tie[i], flows.source[i]);
            assert_eq!(got, (row.day, row.from, row.to, row.unit, row.purpose, row.modality, row.amount, row.tie, row.source), "row {i}");
        }
    }

    #[test]
    fn the_columns_are_the_rows_stably_sorted_by_day_on_any_number_of_workers() {
        // Rows enough, over days few enough, for every worker to have a share of every day, and so for the counting sort;
        // and the same rows over so many days that counting them would cost more than comparing them.
        for (first, days) in [(19_000, 400), (-40_000, 2_000_000)] {
            let rows = rows(5 * par::LIGHT, first, days);
            let want = sorted(&rows);
            for workers in [1, 2, 3, 5, 11, 64] {
                same(&Flows::of_on(workers, &rows), &want);
            }
            same(&Flows::new(rows), &want);
        }
    }

    #[test]
    fn the_order_is_the_numbers_of_the_rows_as_the_sort_of_the_rows_has_them() {
        for len in [0, 1, 2, 100, 3 * par::LIGHT] {
            let rows = rows(len, 19_000, 90);
            let want: Vec<u32> = sorted(&rows).iter().map(|row| row.source).collect();
            for workers in [1, 2, 7] {
                assert_eq!(Flows::by_day_on(workers, &rows), want, "{len} rows on {workers} workers");
            }
        }
    }
}
