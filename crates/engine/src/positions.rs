//! Balances as prefix sums (DESIGN §1, §3).
//!
//! A balance is the integral of the flows through a position: the running sum of what arrived less what left. So it
//! is not *kept* by a fold that walks the journal; it is *computed* once per edit: every admitted flow becomes two
//! deltas (minus at its source, plus at its target), the deltas are grouped by position, and each group is
//! prefix-summed into steps on days. A balance on a day is then a binary search, a balance history is a slice, and
//! there is no state to roll back for a trial: a trial is another admit mask, or another lane.
//!
//! Positions are independent, so the work is shaped to run on every core without a lock. Grouping is a stable
//! counting sort, twice (by unit, then by place: the keys are small dense numbers): each worker counts what its
//! stretch of the input holds of each key, the counts say where every worker's share of every key begins, and the
//! one buffer is cut there into disjoint `&mut` segments, a worker's own handed to it, so that each writes where it
//! likes and none can write where another does. Then every position's prefix sum is a value one worker returns.
//!
//! A position is refined by the tie its flows carry (DESIGN §2.5): the same deltas, grouped once more inside the
//! position, give the balance of the money tied to each party that held any. The key of a balance is then
//! `(place, unit, tie)`, and the position's own balance is the sum over its ties. A position no tied flow touched has
//! no refinement to keep: its one tie is the absence of one.

use std::ops::Range;

use axiom_core::{Day, Knowledge, par};

use crate::flows::{Admit, Flows, Place, Unit};

/// One place's holding of one unit.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Key {
    pub place: Place,
    pub unit: Unit,
}

/// Every position's balance, as steps: from `days[s]` on, the balance is `balances[s]`. Steps of one position are
/// sorted by day, one step a day: what a day ends with.
#[derive(Clone, Debug)]
pub struct Positions<K> {
    keys: Vec<Key>,
    steps: Vec<Steps<K>>,
    /// By position: the same balance in each tie its flows carried, sorted by tie, with [`Place::NONE`] last. Empty
    /// for a position none of whose flows was tied.
    tied: Vec<Vec<(Place, Steps<K>)>>,
}

#[derive(Clone, Debug)]
struct Steps<K> {
    days: Vec<Day>,
    balances: Vec<K>,
}

impl<K: Knowledge> Steps<K> {
    /// What the steps say at the end of `day`: the last step on or before it, nothing before the first.
    fn at(&self, day: Day) -> K {
        match self.days.partition_point(|&d| d <= day) {
            0 => K::ZERO,
            n => self.balances[n - 1],
        }
    }
}

/// A flow's departure from a position (`arrives` false) or arrival at it, by the row of the flow.
#[derive(Clone, Copy, Default)]
struct Delta {
    place: u32,
    unit: u16,
    arrives: bool,
    row: u32,
}

impl<K: Knowledge + Send + Sync> Positions<K> {
    pub fn new(flows: &Flows<K>, admit: Admit) -> Positions<K> {
        Positions::of(flows, admit, |_| true)
    }

    /// The positions `keep` names, and no others: a forecast asks about the money in hand and builds nothing else.
    pub fn of(flows: &Flows<K>, admit: Admit, keep: impl Fn(Key) -> bool + Sync) -> Positions<K> {
        Positions::on(par::workers(flows.len()), flows, admit, &keep)
    }

    /// [`Positions::of`] on exactly `workers` threads: the positions are the same on any number.
    pub fn on(workers: usize, flows: &Flows<K>, admit: Admit, keep: &(impl Fn(Key) -> bool + Sync)) -> Positions<K> {
        // Positions are numbered by the model, from zero: the largest is a small number.
        let units = flows.unit.iter().map(|unit| usize::from(unit.0) + 1).max().unwrap_or(0);
        let places = flows.from.iter().chain(&flows.to).map(|place| place.0 as usize + 1).max().unwrap_or(0);
        let rows = par::split(flows.len(), workers);
        let by_unit = par::counting_sort(&rows, units, |rows| deltas(flows, admit, keep, rows), |delta| usize::from(delta.unit));
        let stretches = par::split(by_unit.len(), workers);
        let sorted = par::counting_sort(&stretches, places, |stretch| by_unit[stretch].iter().copied(), |delta| delta.place as usize);
        // A position begins where the key changes.
        let same = |j: usize| (sorted[j - 1].place, sorted[j - 1].unit) == (sorted[j].place, sorted[j].unit);
        let starts: Vec<usize> = par::map_on(workers, &par::split(sorted.len(), workers), |stretch| stretch.clone().filter(|&j| j == 0 || !same(j)).collect::<Vec<_>>()).concat();
        let ends = starts.iter().skip(1).copied().chain([sorted.len()]);
        let positions: Vec<Range<usize>> = starts.iter().copied().zip(ends).map(|(start, end)| start..end).collect();
        // Most books tie nothing, and then no position is refined.
        let tied = par::map_on(workers, &rows, |stretch| flows.tie[stretch.clone()].iter().any(|&tie| tie != Place::NONE)).contains(&true);
        let built = par::map_on(workers, &positions, |range| {
            let first = sorted[range.start];
            let deltas = &sorted[range.clone()];
            (Key { place: Place(first.place), unit: Unit(first.unit) }, prefix(flows, deltas), if tied { refine(flows, deltas) } else { Vec::new() })
        });
        let (mut keys, mut steps, mut refinements) = (Vec::with_capacity(built.len()), Vec::with_capacity(built.len()), Vec::with_capacity(built.len()));
        for (key, whole, refined) in built {
            keys.push(key);
            steps.push(whole);
            refinements.push(refined);
        }
        Positions { keys, steps, tied: refinements }
    }

    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    fn steps(&self, key: Key) -> Option<(&[Day], &[K])> {
        let steps = &self.steps[self.keys.binary_search(&key).ok()?];
        Some((&steps.days, &steps.balances))
    }

    /// What the position held at the end of `day`, whatever its ties.
    pub fn balance(&self, place: Place, unit: Unit, day: Day) -> K {
        self.keys.binary_search(&Key { place, unit }).map_or(K::ZERO, |at| self.steps[at].at(day))
    }

    /// What the position held at the end of `day` of the money tied to `tie`; [`Place::NONE`] asks for the untied.
    pub fn tied(&self, place: Place, unit: Unit, tie: Place, day: Day) -> K {
        let Ok(at) = self.keys.binary_search(&Key { place, unit }) else { return K::ZERO };
        match self.tied[at].binary_search_by_key(&tie, |&(held, _)| held) {
            Ok(found) => self.tied[at][found].1.at(day),
            // A position nothing tied touched is all untied; one that was refined holds no money of a tie it never saw.
            Err(_) if self.tied[at].is_empty() && tie == Place::NONE => self.steps[at].at(day),
            Err(_) => K::ZERO,
        }
    }

    /// The ties whose money the position held at some time, in order of the ties.
    pub fn ties(&self, place: Place, unit: Unit) -> impl Iterator<Item = Place> + '_ {
        let at = self.keys.binary_search(&Key { place, unit }).ok();
        at.into_iter().flat_map(|at| self.tied[at].iter().map(|&(tie, _)| tie).filter(|&tie| tie != Place::NONE))
    }

    /// The commodities some tied flow moved, in order: the only ones that can hold restricted money.
    pub fn tied_units(&self) -> Vec<Unit> {
        let mut units: Vec<Unit> = self.keys.iter().zip(&self.tied).filter(|(_, refined)| refined.iter().any(|&(tie, _)| tie != Place::NONE)).map(|(key, _)| key.unit).collect();
        units.sort();
        units.dedup();
        units
    }

    /// The days the position changed and what it held from each: its history.
    pub fn history(&self, place: Place, unit: Unit) -> impl Iterator<Item = (Day, K)> + '_ {
        self.steps(Key { place, unit }).into_iter().flat_map(|(days, balances)| days.iter().copied().zip(balances.iter().copied()))
    }

    /// The first day in `from ..= until` the position ends below `floor`, with what it held then: a constraint's
    /// first crossing (DESIGN §2.7), found among the days the position changed and nowhere else.
    pub fn first_below(&self, place: Place, unit: Unit, floor: K, from: Day, until: Day) -> Option<(Day, K)>
    where
        K: PartialOrd,
    {
        let opening = self.balance(place, unit, from.add_days(-1));
        if opening < floor {
            return Some((from, opening));
        }
        self.history(place, unit).filter(|&(d, _)| from <= d && d <= until).find(|&(_, b)| b < floor)
    }
}

/// The deltas of the admitted flows among `rows`, a departure and then an arrival for each, of the positions `keep` names.
fn deltas<'f, K: Knowledge>(
    flows: &'f Flows<K>,
    admit: Admit,
    keep: &'f (impl Fn(Key) -> bool + Sync),
    rows: Range<usize>,
) -> impl Iterator<Item = Delta> + 'f {
    rows.filter(move |&row| admit.admits(flows.modality[row])).flat_map(move |row| {
        let unit = flows.unit[row];
        [(flows.from[row], false), (flows.to[row], true)]
            .into_iter()
            .filter(move |&(place, _)| keep(Key { place, unit }))
            .map(move |(place, arrives)| Delta { place: place.0, unit: unit.0, arrives, row: row as u32 })
    })
}

/// The steps of one position in each tie its deltas carry, when any is tied: its deltas of one tie are in the order of
/// the flows, so they are summed as the position's are.
fn refine<K: Knowledge>(flows: &Flows<K>, deltas: &[Delta]) -> Vec<(Place, Steps<K>)> {
    let tie = |delta: &Delta| flows.tie[delta.row as usize];
    if deltas.iter().all(|delta| tie(delta) == Place::NONE) {
        return Vec::new();
    }
    let mut ties: Vec<Place> = deltas.iter().map(tie).collect();
    ties.sort();
    ties.dedup();
    ties.into_iter().map(|held| (held, prefix(flows, &deltas.iter().filter(|delta| tie(delta) == held).copied().collect::<Vec<_>>()))).collect()
}

/// The steps of one position from its deltas, which are in the order of the flows: the running balance after each
/// day's last delta.
fn prefix<K: Knowledge>(flows: &Flows<K>, deltas: &[Delta]) -> Steps<K> {
    let day = |delta: &Delta| flows.day[delta.row as usize];
    let ends = |k: usize| deltas.get(k + 1).is_none_or(|next| day(next) != day(&deltas[k]));
    let steps = (0..deltas.len()).filter(|&k| ends(k)).count();
    let mut out = Steps { days: Vec::with_capacity(steps), balances: Vec::with_capacity(steps) };
    let mut running = K::ZERO;
    for (k, delta) in deltas.iter().enumerate() {
        let amount = flows.amount[delta.row as usize];
        running = if delta.arrives { running + amount } else { running - amount };
        if ends(k) {
            out.days.push(day(delta));
            out.balances.push(running);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::{Modality, Purpose, Row};
    use axiom_core::Qty;

    fn day(s: &str) -> Day {
        Day::parse(s.as_bytes()).unwrap()
    }

    fn row(d: &str, from: u32, to: u32, amount: i64, modality: Modality) -> Row<Qty> {
        Row {
            day: day(d),
            from: Place(from),
            to: Place(to),
            unit: Unit(0),
            purpose: Purpose(0),
            modality,
            amount: Qty(amount),
            tie: Place::NONE,
            source: 0,
        }
    }

    #[test]
    fn balances_are_integrals_and_a_check_is_a_maybe() {
        // 0 = outside, 1 = checking, 2 = landlord
        let flows = Flows::new(vec![
            row("2026-01-01", 0, 1, 100_000, Modality::Actual),
            row("2026-01-05", 1, 2, 150_000, Modality::Maybe),
            row("2026-01-03", 1, 2, 20_000, Modality::Actual),
            row("2026-01-03", 1, 2, 5_000, Modality::Actual),
        ]);
        let actual = Positions::new(&flows, Admit::ACTUAL);
        let committed = Positions::new(&flows, Admit::COMMITTED);
        let checking = Place(1);
        assert_eq!(actual.balance(checking, Unit(0), day("2026-01-02")), Qty(100_000));
        assert_eq!(actual.balance(checking, Unit(0), day("2026-01-03")), Qty(75_000));
        assert_eq!(actual.history(checking, Unit(0)).count(), 2, "one step a day");
        assert_eq!(committed.balance(checking, Unit(0), day("2026-01-31")), Qty(-75_000));
        assert_eq!(
            committed.first_below(checking, Unit(0), Qty(0), day("2026-01-01"), day("2026-01-31")),
            Some((day("2026-01-05"), Qty(-75_000))),
            "the uncashed check overdraws the account once it clears"
        );
        assert_eq!(actual.first_below(checking, Unit(0), Qty(0), day("2026-01-01"), day("2026-01-31")), None);
    }

    /// Rows from a fixed stream of numbers: eighteen places, three units, every modality, a few days to a month, and
    /// about a third of them tied to one of two parties.
    fn scattered(rows: usize) -> Flows<Qty> {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move |n: u64| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % n
        };
        let modalities = [Modality::Actual, Modality::Maybe, Modality::Planned, Modality::Hypothetical];
        let rows = (0..rows)
            .map(|_| Row {
                day: Day(20_000 + next(40) as i32),
                from: Place(next(18) as u32),
                to: Place(next(18) as u32),
                unit: Unit(next(3) as u16),
                purpose: Purpose(0),
                modality: modalities[next(4) as usize],
                amount: Qty(next(100_000) as i64 - 30_000),
                tie: match next(6) {
                    0 => Place(40),
                    1 => Place(41),
                    _ => Place::NONE,
                },
                source: 0,
            })
            .collect();
        Flows::new(rows)
    }

    /// What the positions are by definition: every admitted delta sorted by position and row, and summed.
    fn by_definition(flows: &Flows<Qty>, admit: Admit) -> Vec<(Key, Vec<(Day, Qty)>)> {
        let mut deltas: Vec<(Key, usize, Qty)> = Vec::new();
        for i in (0..flows.len()).filter(|&i| admit.admits(flows.modality[i])) {
            deltas.push((Key { place: flows.from[i], unit: flows.unit[i] }, i, -flows.amount[i]));
            deltas.push((Key { place: flows.to[i], unit: flows.unit[i] }, i, flows.amount[i]));
        }
        deltas.sort_by_key(|&(key, row, _)| (key, row));
        let mut found: Vec<(Key, Vec<(Day, Qty)>)> = Vec::new();
        for &(key, row, change) in &deltas {
            if found.last().is_none_or(|(last, _)| *last != key) {
                found.push((key, Vec::new()));
            }
            let steps = &mut found.last_mut().expect("a position was just pushed").1;
            let before = steps.last().map_or(Qty(0), |&(_, balance)| balance);
            match steps.last_mut() {
                Some((day, balance)) if *day == flows.day[row] => *balance += change,
                _ => steps.push((flows.day[row], before + change)),
            }
        }
        found
    }

    fn histories(positions: &Positions<Qty>) -> Vec<(Key, Vec<(Day, Qty)>)> {
        positions.keys().iter().map(|&key| (key, positions.history(key.place, key.unit).collect())).collect()
    }

    #[test]
    fn positions_are_the_sorted_prefix_sums_on_any_number_of_workers() {
        for rows in [0, 1, 2, 50, 5_000] {
            let flows = scattered(rows);
            for admit in [Admit::ACTUAL, Admit::COMMITTED, Admit::TRIAL] {
                let want = by_definition(&flows, admit);
                for workers in [1, 2, 3, 8, 64] {
                    let got = Positions::on(workers, &flows, admit, &|_| true);
                    assert_eq!(histories(&got), want, "{rows} rows, {admit:?}, {workers} workers");
                }
            }
        }
    }

    /// What a position held of one tie's money by definition: the admitted deltas of that tie dated on or before `day`.
    fn held_by_definition(flows: &Flows<Qty>, admit: Admit, key: Key, tie: Place, day: Day) -> Qty {
        let admitted = (0..flows.len()).filter(|&i| admit.admits(flows.modality[i]) && flows.tie[i] == tie && flows.unit[i] == key.unit && flows.day[i] <= day);
        let arrived: Qty = admitted.clone().filter(|&i| flows.to[i] == key.place).map(|i| flows.amount[i]).sum();
        let left: Qty = admitted.filter(|&i| flows.from[i] == key.place).map(|i| flows.amount[i]).sum();
        arrived - left
    }

    #[test]
    fn a_position_is_refined_by_its_ties_on_any_number_of_workers() {
        for rows in [0, 1, 50, 3_000] {
            let flows = scattered(rows);
            for admit in [Admit::ACTUAL, Admit::TRIAL] {
                let whole = Positions::on(1, &flows, admit, &|_| true);
                for workers in [1, 2, 3, 8, 64] {
                    let got = Positions::on(workers, &flows, admit, &|_| true);
                    for &key in got.keys() {
                        for day in (19_990..20_045).step_by(3).map(Day) {
                            let mut sum = Qty(0);
                            for tie in [Place::NONE, Place(40), Place(41)] {
                                let held = got.tied(key.place, key.unit, tie, day);
                                assert_eq!(held, held_by_definition(&flows, admit, key, tie, day), "{key:?} in {tie:?}, {rows} rows, {admit:?}, {workers} workers");
                                sum += held;
                            }
                            assert_eq!(sum, got.balance(key.place, key.unit, day), "the ties add up to the position");
                            assert_eq!(got.balance(key.place, key.unit, day), whole.balance(key.place, key.unit, day));
                        }
                    }
                }
            }
        }
        let flows = scattered(3_000);
        let positions = Positions::new(&flows, Admit::ACTUAL);
        assert_eq!(positions.tied_units(), [Unit(0), Unit(1), Unit(2)]);
        let key = positions.keys()[0];
        assert!(positions.ties(key.place, key.unit).all(|tie| tie == Place(40) || tie == Place(41)));
        assert_eq!(Positions::new(&Flows::new(Vec::<Row<Qty>>::new()), Admit::ACTUAL).tied_units(), []);
    }

    #[test]
    fn money_nothing_tied_is_all_untied() {
        let flows = Flows::new(vec![row("2026-01-01", 0, 1, 100_000, Modality::Actual)]);
        let positions = Positions::new(&flows, Admit::ACTUAL);
        let end = day("2026-01-31");
        assert_eq!(positions.tied(Place(1), Unit(0), Place::NONE, end), Qty(100_000));
        assert_eq!(positions.tied(Place(1), Unit(0), Place(40), end), Qty(0));
        assert!(positions.tied_units().is_empty() && positions.ties(Place(1), Unit(0)).next().is_none());
    }

    #[test]
    fn only_the_positions_asked_for_are_built() {
        let flows = scattered(2_000);
        let kept = |key: Key| key.unit == Unit(1) && key.place.0.is_multiple_of(2);
        let got = Positions::on(4, &flows, Admit::FORECAST, &kept);
        let want: Vec<_> = by_definition(&flows, Admit::FORECAST).into_iter().filter(|&(key, _)| kept(key)).collect();
        assert!(!want.is_empty());
        assert_eq!(histories(&got), want);
        assert_eq!(Positions::of(&flows, Admit::FORECAST, kept).keys(), got.keys());
    }
}
