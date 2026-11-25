//! What is known of an amount: the algebra the engine is generic over (DESIGN §2.1).
//!
//! Every view of a book is a sum of flows, and every law reads sums. What differs between the ledger, a hole, a
//! range of assumptions and a forecast is not the sums but what one amount *is*:
//!
//! | instance      | an amount is                       | what it serves                                   |
//! |---------------|------------------------------------|--------------------------------------------------|
//! | [`Qty`]       | an exact count of quanta           | the books                                         |
//! | [`Maybe`]     | a count, or unknown (`?`)          | holes: unknown absorbs, so a sum it touches is unknown, never a guess |
//! | [`Interval`]  | the counts between two bounds      | assumptions (`growth 2%..4%`), worst and best cases |
//! | [`Lanes<N>`]  | one count on each of N paths       | forecasts and trials: every path through the same laws |
//!
//! The engine is written once over [`Knowledge`] and monomorphized for each. A forecast is not a second engine, and
//! a trial ("what if I drew this down") is not a rewindable copy of the first: it is one more lane.

use std::ops::{Add, Neg, Sub};

use crate::qty::{Qty, Ratio, div_half_even};

/// An abelian group of amounts with a scaling by exact ratios: everything a linear view needs.
pub trait Knowledge: Copy + PartialEq + Add<Output = Self> + Sub<Output = Self> + Neg<Output = Self> {
    const ZERO: Self;
    /// The same exact amount on every path, or as both bounds.
    fn exact(q: Qty) -> Self;
    /// `self × ratio`, half to even at the quantum, wherever it is known.
    fn times(self, ratio: Ratio) -> Self;
    /// The one exact amount, if this knowledge is one.
    fn known(self) -> Option<Qty>;
    /// Componentwise minimum and maximum, for peaks and floors.
    fn min(self, other: Self) -> Self;
    fn max(self, other: Self) -> Self;
}

fn times(q: i64, ratio: Ratio) -> i64 {
    div_half_even(q as i128 * ratio.num as i128, ratio.den as i128).expect("a ratio's denominator is positive") as i64
}

impl Knowledge for Qty {
    const ZERO: Qty = Qty(0);
    fn exact(q: Qty) -> Qty {
        q
    }
    fn times(self, ratio: Ratio) -> Qty {
        Qty(times(self.0, ratio))
    }
    fn known(self) -> Option<Qty> {
        Some(self)
    }
    fn min(self, other: Qty) -> Qty {
        Ord::min(self, other)
    }
    fn max(self, other: Qty) -> Qty {
        Ord::max(self, other)
    }
}

/// A count, or `?`. Unknown absorbs: `? + x = ?`, the Belnap "neither" that no arithmetic can turn into a guess.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Maybe(Option<Qty>);

impl Maybe {
    pub const UNKNOWN: Maybe = Maybe(None);
}

impl Add for Maybe {
    type Output = Maybe;
    fn add(self, o: Maybe) -> Maybe {
        Maybe(self.0.zip(o.0).map(|(a, b)| a + b))
    }
}

impl Sub for Maybe {
    type Output = Maybe;
    fn sub(self, o: Maybe) -> Maybe {
        Maybe(self.0.zip(o.0).map(|(a, b)| a - b))
    }
}

impl Neg for Maybe {
    type Output = Maybe;
    fn neg(self) -> Maybe {
        Maybe(self.0.map(|q| -q))
    }
}

impl Knowledge for Maybe {
    const ZERO: Maybe = Maybe(Some(Qty(0)));
    fn exact(q: Qty) -> Maybe {
        Maybe(Some(q))
    }
    fn times(self, ratio: Ratio) -> Maybe {
        Maybe(self.0.map(|q| Knowledge::times(q, ratio)))
    }
    fn known(self) -> Option<Qty> {
        self.0
    }
    fn min(self, o: Maybe) -> Maybe {
        Maybe(self.0.zip(o.0).map(|(a, b)| Ord::min(a, b)))
    }
    fn max(self, o: Maybe) -> Maybe {
        Maybe(self.0.zip(o.0).map(|(a, b)| Ord::max(a, b)))
    }
}

/// Every count from `lo` to `hi`. Sums add bounds; negation swaps them; a ratio scales both and reorders them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Interval {
    pub lo: Qty,
    pub hi: Qty,
}

impl Add for Interval {
    type Output = Interval;
    fn add(self, o: Interval) -> Interval {
        Interval { lo: self.lo + o.lo, hi: self.hi + o.hi }
    }
}

impl Sub for Interval {
    type Output = Interval;
    fn sub(self, o: Interval) -> Interval {
        Interval { lo: self.lo - o.hi, hi: self.hi - o.lo }
    }
}

impl Neg for Interval {
    type Output = Interval;
    fn neg(self) -> Interval {
        Interval { lo: -self.hi, hi: -self.lo }
    }
}

impl Knowledge for Interval {
    const ZERO: Interval = Interval { lo: Qty(0), hi: Qty(0) };
    fn exact(q: Qty) -> Interval {
        Interval { lo: q, hi: q }
    }
    fn times(self, ratio: Ratio) -> Interval {
        let (a, b) = (Knowledge::times(self.lo, ratio), Knowledge::times(self.hi, ratio));
        Interval { lo: Ord::min(a, b), hi: Ord::max(a, b) }
    }
    fn known(self) -> Option<Qty> {
        (self.lo == self.hi).then_some(self.lo)
    }
    fn min(self, o: Interval) -> Interval {
        Interval { lo: Ord::min(self.lo, o.lo), hi: Ord::min(self.hi, o.hi) }
    }
    fn max(self, o: Interval) -> Interval {
        Interval { lo: Ord::max(self.lo, o.lo), hi: Ord::max(self.hi, o.hi) }
    }
}

/// One count on each of `N` paths. Every operation is lane by lane over a fixed array, which the compiler turns
/// into vector instructions: eight lanes to a 512-bit register.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(C, align(64))]
pub struct Lanes<const N: usize>(pub [i64; N]);

impl<const N: usize> Lanes<N> {
    /// The lanes where `self ≤ other`, one bit a lane (N ≤ 64).
    pub fn le_mask(self, other: Lanes<N>) -> u64 {
        const { assert!(N <= 64, "a mask has 64 lanes") };
        let mut mask = 0u64;
        for i in 0..N {
            mask |= ((self.0[i] <= other.0[i]) as u64) << i;
        }
        mask
    }

    /// The value at quantile `q` (0 ≤ q ≤ 1) across the lanes, by nearest rank on a sorted copy.
    pub fn quantile(self, q: Ratio) -> Qty {
        let mut sorted = self.0;
        sorted.sort_unstable();
        let rank = div_half_even((N as i128 - 1) * q.num as i128, q.den as i128).unwrap_or(0) as usize;
        Qty(sorted[rank.min(N - 1)])
    }
}

impl<const N: usize> Add for Lanes<N> {
    type Output = Lanes<N>;
    fn add(self, o: Lanes<N>) -> Lanes<N> {
        Lanes(std::array::from_fn(|i| self.0[i] + o.0[i]))
    }
}

impl<const N: usize> Sub for Lanes<N> {
    type Output = Lanes<N>;
    fn sub(self, o: Lanes<N>) -> Lanes<N> {
        Lanes(std::array::from_fn(|i| self.0[i] - o.0[i]))
    }
}

impl<const N: usize> Neg for Lanes<N> {
    type Output = Lanes<N>;
    fn neg(self) -> Lanes<N> {
        Lanes(self.0.map(|x| -x))
    }
}

impl<const N: usize> Knowledge for Lanes<N> {
    const ZERO: Lanes<N> = Lanes([0; N]);
    fn exact(q: Qty) -> Lanes<N> {
        Lanes([q.0; N])
    }
    fn times(self, ratio: Ratio) -> Lanes<N> {
        Lanes(self.0.map(|x| times(x, ratio)))
    }
    fn known(self) -> Option<Qty> {
        self.0.iter().all(|&x| x == self.0[0]).then_some(Qty(self.0[0]))
    }
    fn min(self, o: Lanes<N>) -> Lanes<N> {
        Lanes(std::array::from_fn(|i| self.0[i].min(o.0[i])))
    }
    fn max(self, o: Lanes<N>) -> Lanes<N> {
        Lanes(std::array::from_fn(|i| self.0[i].max(o.0[i])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn total<K: Knowledge>(amounts: &[K]) -> K {
        amounts.iter().fold(K::ZERO, |sum, &a| sum + a)
    }

    #[test]
    fn one_sum_four_meanings() {
        assert_eq!(total(&[Qty(100), Qty(-30)]), Qty(70));
        assert_eq!(total(&[Maybe::exact(Qty(100)), Maybe::UNKNOWN]).known(), None, "a hole absorbs");
        let range = total(&[Interval::exact(Qty(100)), -Interval { lo: Qty(20), hi: Qty(40) }]);
        assert_eq!(range, Interval { lo: Qty(60), hi: Qty(80) });
        let paths = total(&[Lanes::<4>::exact(Qty(100)), -Lanes([10, 20, 30, 40])]);
        assert_eq!(paths, Lanes([90, 80, 70, 60]));
        assert_eq!(paths.le_mask(Lanes::exact(Qty(75))), 0b1100);
        assert_eq!(paths.quantile(Ratio::new(1, 2).unwrap()), Qty(80));
    }
}
