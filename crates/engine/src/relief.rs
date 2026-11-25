//! Which lots a disposal relieves, and what basis leaves with them (DESIGN §3).
//!
//! Under FIFO the k-th unit sold is the k-th unit bought, whatever came and went between. So a position's disposals
//! need no queue: disposal j takes the units in `[D(j−1), D(j))` of the acquisitions' cumulative quantity, where D is
//! the disposals' cumulative quantity. Which lots that range covers is a binary search over the acquisitions'
//! cumulative quantity, and the basis it relieves is a difference of the cumulative basis curve:
//!
//! ```text
//! B(x) = basis of every lot wholly before x  +  round(lot's basis × units of it before x / lot's units)
//! relieved basis of disposal j = B(D(j)) − B(D(j−1))
//! ```
//!
//! Rounding the curve, not the slices, makes the slices of a lot add up to its basis exactly
//! (`axiom_core::spread`), and makes every disposal O(log n) with no state carried from the last.
//!
//! That holds while a position is only bought into and sold from, first in first out. Lots that move between places,
//! split, are named by the day they were bought, or are relieved last in or dearest first depend on what is held when
//! the disposal comes, so a place that holds them is a [`Lots`]: its open lots kept in the order its policy relieves
//! them, the next to leave first, and a sale touches only the lots it takes.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use axiom_core::{Day, Qty, Ratio, spread};

/// A lot as it arrives: how many units, at what basis (in the base currency's quanta), acquired when, and since when
/// they count as held (a replacement for a sold loss is held as long as what it replaced was, IRC §1223(3)), and
/// whether it is such a replacement, which takes the loss of one sale only.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Lot {
    pub units: Qty,
    pub basis: Qty,
    pub acquired: Day,
    pub held_since: Day,
    pub replaced: bool,
}

impl Lot {
    /// A lot bought on `acquired`, held since then, and which replaces no loss.
    pub fn bought(units: Qty, basis: Qty, acquired: Day) -> Lot {
        Lot { units, basis, acquired, held_since: acquired, replaced: false }
    }
}

/// One lot's share of a disposal: which lot, how many of its units, and the basis they carry. A disposal of several
/// lots is several slices; each has its own holding period.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Slice {
    pub lot: u32,
    /// The day the lot it is part of was acquired.
    pub acquired: Day,
    /// The day its holding period counts from.
    pub held_since: Day,
    pub units: Qty,
    pub basis: Qty,
    /// Whether the lot replaced the loss of a sale.
    pub replaced: bool,
}

/// What can go wrong: a disposal of more than had arrived by then.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Short {
    /// Which disposal, by its order in the position.
    pub disposal: u32,
    /// How many units it wanted beyond what had arrived.
    pub missing: Qty,
}

/// The position's history as relief sees it: lots arriving and disposals leaving, in day order. `before[j]` is the
/// number of lots that had arrived before disposal `j`.
pub struct Position<'a> {
    pub lots: &'a [Lot],
    pub disposals: &'a [Qty],
    pub before: &'a [u32],
}

/// FIFO relief of every disposal, by rank query. Calls `slice(disposal, slice)` for each slice in order. A position
/// this serves is only bought into and sold from, so none of its lots has taken a loss, and no slice has.
pub fn relieve_fifo(position: Position<'_>, mut slice: impl FnMut(u32, Slice)) -> Result<(), Short> {
    let lots = position.lots;
    // The lots' cumulative units and cumulative basis: A(k) = units of lots 0..k, Bk(k) = their basis.
    let mut units = Vec::with_capacity(lots.len() + 1);
    let mut basis = Vec::with_capacity(lots.len() + 1);
    units.push(0i64);
    basis.push(Qty::ZERO);
    for lot in lots {
        units.push(units.last().unwrap() + lot.units.0);
        basis.push(*basis.last().unwrap() + lot.basis);
    }
    // B(x): the basis of the first x units bought.
    let curve = |x: i64| -> Qty {
        let k = units.partition_point(|&a| a <= x).saturating_sub(1).min(lots.len().saturating_sub(1));
        if k >= lots.len() {
            return basis[k];
        }
        let into = (x - units[k]).clamp(0, lots[k].units.0);
        basis[k] + spread::cumulative(lots[k].basis, into, lots[k].units.0.max(1))
    };
    let mut sold = 0i64;
    for (j, &quantity) in position.disposals.iter().enumerate() {
        let arrived = units[position.before[j] as usize];
        let (from, to) = (sold, sold + quantity.0);
        if to > arrived {
            return Err(Short { disposal: j as u32, missing: Qty(to - arrived) });
        }
        // The lots the range [from, to) covers.
        let mut k = units.partition_point(|&a| a <= from) - 1;
        let mut at = from;
        while at < to {
            let end = to.min(units[k + 1]);
            slice(j as u32, Slice { lot: k as u32, acquired: lots[k].acquired, held_since: lots[k].held_since, units: Qty(end - at), basis: curve(end) - curve(at), replaced: false });
            at = end;
            k += 1;
        }
        sold = to;
    }
    Ok(())
}

/// How a place chooses among the lots it holds when a disposal comes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Order {
    /// First in, first out.
    Fifo,
    /// Last in, first out.
    Lifo,
    /// Highest basis per unit first.
    Hifo,
}

/// A lot as a place holds it: the curve its basis is spread on, and how far along the curve the lot has been taken.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Open {
    /// Which acquisition the lot came from, as the caller numbers them: it survives moves and splits.
    pub origin: u32,
    pub acquired: Day,
    /// The day its holding period counts from: its own, or earlier when it replaced a loss.
    pub held_since: Day,
    units: i64,
    basis: Qty,
    taken: i64,
    /// Whether the lot took the loss of a sale: it is not a replacement for another.
    pub replaced: bool,
    /// How many lots had arrived at the place before this one: it tells apart two pieces of one lot.
    arrived: u32,
}

impl Open {
    /// Units not yet taken.
    pub fn left(&self) -> i64 {
        self.units - self.taken
    }

    /// Units a sale's loss may still be carried into: all that are left, unless the lot replaced a loss already.
    pub fn free(&self) -> i64 {
        if self.replaced { 0 } else { self.left() }
    }

    /// The basis the next `units` of the lot carry: the next stretch of its cumulative curve.
    pub fn basis_of(&self, units: i64) -> Qty {
        spread::between(self.basis, self.taken, self.taken + units, self.units)
    }

    /// Whether a unit of the lot costs what a unit of `other` does, compared exactly by cross-multiplication.
    pub fn costs_as_much_as(&self, other: &Open) -> bool {
        let (mine, theirs) = (self.basis_of(self.left()).0 as i128, other.basis_of(other.left()).0 as i128);
        mine * other.left() as i128 == theirs * self.left() as i128
    }
}

/// Where a lot stands in the order its place relieves: the policy's key, then age, then arrival.
#[derive(Clone, Copy, Debug)]
struct Key {
    order: Order,
    /// Basis and units of the lot as it arrived: what highest-basis-first ranks by.
    rate: (i64, i64),
    acquired: Day,
    origin: u32,
    arrived: u32,
}

impl Ord for Key {
    fn cmp(&self, other: &Key) -> Ordering {
        let age = (self.acquired, self.origin, self.arrived).cmp(&(other.acquired, other.origin, other.arrived));
        match self.order {
            Order::Fifo => age,
            Order::Lifo => age.reverse(),
            // Dearest per unit first, compared without dividing; of equal cost, the oldest.
            Order::Hifo => (other.rate.0 as i128 * self.rate.1 as i128).cmp(&(self.rate.0 as i128 * other.rate.1 as i128)).then(age),
        }
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Key) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Key {}

/// What one place holds of one unit: its open lots, in the order its policy relieves them.
pub struct Lots {
    order: Order,
    open: BTreeMap<Key, Open>,
    /// Units open in all the lots.
    held: i64,
    arrived: u32,
}

impl Lots {
    pub fn new(order: Order) -> Lots {
        Lots { order, open: BTreeMap::new(), held: 0, arrived: 0 }
    }

    /// Units open in all the lots.
    pub fn held(&self) -> Qty {
        Qty(self.held)
    }

    /// The open lots, in the order they would leave.
    pub fn open(&self) -> impl Iterator<Item = &Open> {
        self.open.values()
    }

    /// The open lots acquired on any of `days`, in the order they would leave.
    pub fn open_on<'s>(&'s self, days: &'s [Day]) -> impl Iterator<Item = &'s Open> {
        self.open.values().filter(|lot| days.contains(&lot.acquired))
    }

    /// A lot arriving: from an acquisition, or carried from another place with the basis it has left.
    pub fn arrive(&mut self, origin: u32, lot: Lot) {
        if lot.units.0 <= 0 {
            return;
        }
        self.held += lot.units.0;
        self.arrived += 1;
        self.insert(Open { origin, acquired: lot.acquired, held_since: lot.held_since, units: lot.units.0, basis: lot.basis, taken: 0, replaced: lot.replaced, arrived: self.arrived });
    }

    /// `units` of an open lot that has not replaced a loss take `basis` more (the loss of a sale, carried) and are held
    /// since `since`. They become a lot of their own, at the lot's basis for those units on its cumulative curve and
    /// the carried part; what is left of the lot stays as it was, its own basis and day, free to replace another loss.
    pub fn carry(&mut self, lot: Open, units: i64, basis: Qty, since: Day) {
        let open = self.open.remove(&self.key(&lot)).expect("the lot was read from these lots");
        let (left, mine) = (open.left(), open.basis_of(units));
        if units < left {
            self.insert(Open { units: left - units, basis: open.basis_of(left) - mine, taken: 0, ..open });
        }
        self.arrived += 1;
        self.insert(Open { units, basis: mine + basis, taken: 0, held_since: since, replaced: true, arrived: self.arrived, ..open });
    }

    fn key(&self, lot: &Open) -> Key {
        Key { order: self.order, rate: (lot.basis.0, lot.units), acquired: lot.acquired, origin: lot.origin, arrived: lot.arrived }
    }

    fn insert(&mut self, lot: Open) {
        self.open.insert(self.key(&lot), lot);
    }

    /// Takes `units` as the policy says, oldest, newest or dearest lot first. Short, it takes nothing and says by how
    /// much.
    pub fn take(&mut self, units: Qty, mut slice: impl FnMut(Slice)) -> Result<(), Qty> {
        if units.0 > self.held {
            return Err(Qty(units.0 - self.held));
        }
        let mut left = units.0;
        while left > 0 {
            let key = *self.open.first_key_value().expect("the lots hold what is left").0;
            left -= self.relieve(key, left, &mut slice);
        }
        Ok(())
    }

    /// Takes `units` from only the lots acquired on one of `days`, in the policy's order. Short, it takes nothing and says
    /// by how much.
    pub fn take_among(&mut self, days: &[Day], units: Qty, mut slice: impl FnMut(Slice)) -> Result<(), Qty> {
        let keys: Vec<Key> = self.open.keys().filter(|key| days.contains(&key.acquired)).copied().collect();
        let reach: i64 = keys.iter().map(|key| self.open[key].left()).sum();
        if units.0 > reach {
            return Err(Qty(units.0 - reach));
        }
        let mut left = units.0;
        for key in keys {
            if left == 0 {
                break;
            }
            left -= self.relieve(key, left, &mut slice);
        }
        Ok(())
    }

    /// Takes up to `units` from the lot at `key`, and says how many.
    fn relieve(&mut self, key: Key, units: i64, slice: &mut impl FnMut(Slice)) -> i64 {
        let lot = self.open.get_mut(&key).expect("the key was read from the lots");
        let units = units.min(lot.left());
        slice(Slice { lot: lot.origin, acquired: lot.acquired, held_since: lot.held_since, units: Qty(units), basis: lot.basis_of(units), replaced: lot.replaced });
        lot.taken += units;
        if lot.left() == 0 {
            self.open.remove(&key);
        }
        self.held -= units;
        units
    }

    /// Every open lot grows by `ratio` (`2 for 1` doubles them), keeping its day and what basis it has left. The new
    /// total is rounded once, and the lots take it on the cumulative curve of what they held, so they add up to it
    /// exactly. Says the new total, if it fits.
    pub fn split(&mut self, ratio: Ratio) -> Option<Qty> {
        let total = Qty(self.held).times(ratio)?;
        let lots = std::mem::take(&mut self.open);
        let before = self.held;
        self.held = total.0;
        let mut done = 0;
        for lot in lots.into_values() {
            let left = lot.left();
            let units = spread::between(total, done, done + left, before);
            done += left;
            if units > Qty::ZERO {
                self.insert(Open { units: units.0, basis: lot.basis - spread::cumulative(lot.basis, lot.taken, lot.units), taken: 0, ..lot });
            }
        }
        Some(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lot(units: i64, basis: i64) -> Lot {
        Lot::bought(Qty(units), Qty(basis), Day(0))
    }

    fn on(day: i32, units: i64, basis: i64) -> Lot {
        Lot::bought(Qty(units), Qty(basis), Day(day))
    }

    type Relieved = Result<Vec<(u32, Slice)>, Short>;

    /// The same position relieved by the rank query and by walking [`Lots`] first in, first out.
    fn both(position: Position<'_>) -> (Relieved, Relieved) {
        let mut fast = Vec::new();
        let ranked = relieve_fifo(Position { lots: position.lots, disposals: position.disposals, before: position.before }, |j, s| fast.push((j, s))).map(|()| fast);
        let mut walked = Vec::new();
        let mut held = Lots::new(Order::Fifo);
        let mut arrived = 0;
        let result = position.disposals.iter().enumerate().try_for_each(|(j, &quantity)| {
            while arrived < position.before[j] as usize {
                held.arrive(arrived as u32, position.lots[arrived]);
                arrived += 1;
            }
            held.take(quantity, |s| walked.push((j as u32, s))).map_err(|missing| Short { disposal: j as u32, missing })
        });
        (ranked, result.map(|()| walked))
    }

    #[test]
    fn a_disposal_spanning_lots_takes_each_lots_basis_exactly() {
        let lots = [lot(10, 20_000), lot(10, 30_000), lot(3, 1)];
        let disposals = [Qty(4), Qty(10), Qty(9)];
        let before = [1, 2, 3];
        let slices = both(Position { lots: &lots, disposals: &disposals, before: &before }).0.unwrap();
        let first_lot: Qty = slices.iter().filter(|(_, s)| s.lot == 0).map(|(_, s)| s.basis).sum();
        let last_lot: Qty = slices.iter().filter(|(_, s)| s.lot == 2).map(|(_, s)| s.basis).sum();
        assert_eq!((first_lot, last_lot), (Qty(20_000), Qty(1)), "every lot's slices sum to its basis");
        assert_eq!(slices[1], (1, Slice { lot: 0, acquired: Day(0), held_since: Day(0), units: Qty(6), basis: Qty(12_000), replaced: false }));
        assert_eq!(slices[2], (1, Slice { lot: 1, acquired: Day(0), held_since: Day(0), units: Qty(4), basis: Qty(12_000), replaced: false }));
    }

    #[test]
    fn selling_what_has_not_arrived_is_short() {
        let lots = [lot(5, 500), lot(5, 600)];
        let (ranked, walked) = both(Position { lots: &lots, disposals: &[Qty(7)], before: &[1] });
        assert_eq!(ranked, Err(Short { disposal: 0, missing: Qty(2) }));
        assert_eq!(walked, ranked);
    }

    #[test]
    fn the_rank_query_agrees_with_walking_the_lots() {
        // A deterministic pseudo-random sweep of positions: lots and disposals interleaved, odd sizes, odd bases.
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = |bound: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % bound
        };
        for _ in 0..2_000 {
            let n = 1 + next(12) as usize;
            let lots: Vec<Lot> = (0..n).map(|_| lot(1 + next(50) as i64, next(1_000_000) as i64)).collect();
            let mut disposals = Vec::new();
            let mut before = Vec::new();
            let (mut arrived, mut held) = (0usize, 0i64);
            while arrived < n || held > 0 {
                if arrived < n && (held == 0 || next(2) == 0) {
                    held += lots[arrived].units.0;
                    arrived += 1;
                } else {
                    let q = 1 + next(held as u64) as i64;
                    disposals.push(Qty(q));
                    before.push(arrived as u32);
                    held -= q;
                }
            }
            let (ranked, walked) = both(Position { lots: &lots, disposals: &disposals, before: &before });
            assert_eq!(ranked, walked);
        }
    }

    fn taken(held: &mut Lots, units: i64) -> Vec<(u32, i64, i64)> {
        let mut out = Vec::new();
        held.take(Qty(units), |s| out.push((s.lot, s.units.0, s.basis.0))).unwrap();
        out
    }

    #[test]
    fn last_in_first_out_and_dearest_first_take_the_lot_their_order_names() {
        let lots = [on(1, 10, 1_000), on(2, 10, 3_000), on(3, 10, 2_000)];
        let mut lifo = Lots::new(Order::Lifo);
        let mut hifo = Lots::new(Order::Hifo);
        for (origin, lot) in lots.into_iter().enumerate() {
            lifo.arrive(origin as u32, lot);
            hifo.arrive(origin as u32, lot);
        }
        assert_eq!(taken(&mut lifo, 12), [(2, 10, 2_000), (1, 2, 600)]);
        assert_eq!(taken(&mut hifo, 12), [(1, 10, 3_000), (2, 2, 400)]);
        assert_eq!(taken(&mut hifo, 8), [(2, 8, 1_600)], "the dearest lot's rest, then the next");
    }

    #[test]
    fn dearest_first_compares_exactly_and_the_older_lot_wins_a_tie() {
        // 1/3 and 333_333/999_999 are one rate; a division would round them apart.
        let mut hifo = Lots::new(Order::Hifo);
        hifo.arrive(0, on(5, 999_999, 333_333));
        hifo.arrive(1, on(4, 3, 1));
        hifo.arrive(2, on(6, 3, 2));
        let order: Vec<u32> = hifo.open().map(|l| l.origin).collect();
        assert_eq!(order, [2, 1, 0], "the dearest, then the two of one rate oldest first");
    }

    #[test]
    fn a_lots_slices_sum_to_its_basis_however_it_is_taken() {
        let mut held = Lots::new(Order::Fifo);
        held.arrive(0, lot(7, 100));
        let parts: Vec<i64> = (0..7).flat_map(|_| taken(&mut held, 1)).map(|(_, _, basis)| basis).collect();
        assert_eq!(parts.iter().sum::<i64>(), 100);
        assert_eq!(held.held(), Qty::ZERO);
    }

    #[test]
    fn named_days_choose_the_lots_and_the_policy_orders_them() {
        let mut held = Lots::new(Order::Hifo);
        held.arrive(0, on(1, 10, 100));
        held.arrive(1, on(2, 10, 300));
        held.arrive(2, on(3, 10, 200));
        let days = [Day(1), Day(3)];
        assert_eq!(held.open_on(&days).map(|l| l.origin).collect::<Vec<_>>(), [2, 0], "the dearer of the named lots first");
        let mut out = Vec::new();
        held.take_among(&days, Qty(15), |s| out.push((s.lot, s.units.0))).unwrap();
        assert_eq!(out, [(2, 10), (0, 5)], "the lot of day 2, dearer still, is not among them");
        assert_eq!(held.held(), Qty(15));
        assert_eq!(held.take_among(&days, Qty(6), |_| unreachable!("a short take relieves nothing")), Err(Qty(1)));
    }

    #[test]
    fn taking_more_than_is_held_takes_nothing() {
        let mut held = Lots::new(Order::Fifo);
        held.arrive(0, lot(5, 500));
        assert_eq!(held.take(Qty(6), |_| unreachable!("a short take relieves nothing")), Err(Qty(1)));
        assert_eq!(held.held(), Qty(5));
    }

    #[test]
    fn a_split_scales_the_lots_keeping_day_and_basis_and_the_total_is_rounded_once() {
        let mut held = Lots::new(Order::Fifo);
        held.arrive(0, on(1, 3, 100));
        held.arrive(1, on(2, 3, 200));
        taken(&mut held, 1);
        // 5 units held; two thirds of them is 3.33…, rounded once to 3, shared by the lots on the curve of what they held.
        assert_eq!(held.split(Ratio::new(2, 3).unwrap()), Some(Qty(3)));
        assert_eq!(held.held(), Qty(3));
        assert_eq!(held.open().map(Open::left).sum::<i64>(), 3);
        // The basis the lots have left is what they had, whatever the ratio: 100 less the third of it taken, and 200.
        assert_eq!(held.open().map(|l| l.basis_of(l.left()).0).sum::<i64>(), 67 + 200);
        assert_eq!(held.open().next().map(|l| l.acquired), Some(Day(1)));
    }

    #[test]
    fn units_that_take_a_loss_become_a_lot_of_their_own_and_the_rest_stays_as_it_was() {
        let mut held = Lots::new(Order::Hifo);
        held.arrive(0, on(10, 10, 1_000));
        held.arrive(1, on(11, 10, 1_050));
        assert_eq!(held.open().map(|l| l.origin).collect::<Vec<_>>(), [1, 0]);
        let lot = *held.open().last().unwrap();
        held.carry(lot, 4, Qty(300), Day(5));
        // The 4 units cost 400 of the lot's 1,000 and 300 more, so they are the dearest; the other 6 cost 100 a unit still.
        let pieces: Vec<_> = held.open().map(|l| (l.origin, l.left(), l.basis_of(l.left()).0, l.acquired, l.held_since, l.replaced, l.free())).collect();
        assert_eq!(pieces, [(0, 4, 700, Day(10), Day(5), true, 0), (1, 10, 1_050, Day(11), Day(11), false, 10), (0, 6, 600, Day(10), Day(10), false, 6)]);
        assert_eq!(held.held(), Qty(20));
        let mut out = Vec::new();
        held.take(Qty(6), |s| out.push((s.lot, s.units.0, s.basis.0, s.held_since, s.replaced))).unwrap();
        assert_eq!(out, [(0, 4, 700, Day(5), true), (1, 2, 210, Day(11), false)]);
    }
}
