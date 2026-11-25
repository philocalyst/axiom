//! Dividing an exact total without losing a quantum: a total is an integral over cumulative weight.
//!
//! A year's premium recognized day by day, a payment split among owners by their shares, a disposal relieving part of
//! a lot's basis, a depreciation schedule: each divides a whole number of quanta into parts that must add back to it
//! exactly, in any grouping. Rounding each part on its own does not do that (three thirds of a cent are not a cent).
//! Rounding the **cumulative** amount does: part `k` is `round(T·W(k)) − round(T·W(k−1))` where `W` is the cumulative
//! weight, so any run of adjacent parts telescopes to `round(T·W(end)) − round(T·W(start))`, and all of them to `T`.
//! Both earlier variants of Axiom found this independently (recognition, shares, depreciation); here it is once.

use crate::qty::{Qty, div_half_even};

/// The cumulative share of `total` after `done` of `whole` weight, rounded half to even: `round(total·done/whole)`.
pub fn cumulative(total: Qty, done: i64, whole: i64) -> Qty {
    debug_assert!(whole > 0 && (0..=whole).contains(&done));
    Qty(div_half_even(total.0 as i128 * done as i128, whole as i128).expect("a positive whole") as i64)
}

/// The part of `total` that falls between cumulative weights `from` and `to` of `whole`.
pub fn between(total: Qty, from: i64, to: i64, whole: i64) -> Qty {
    cumulative(total, to, whole) - cumulative(total, from, whole)
}

/// Takes successive parts of a total by weight: each `take(w)` is the next stretch of the cumulative curve, so the
/// parts taken for weights summing to the whole sum to the total exactly.
#[derive(Clone, Copy, Debug)]
pub struct Shares {
    total: Qty,
    whole: i64,
    done: i64,
}

impl Shares {
    pub fn new(total: Qty, whole: i64) -> Option<Shares> {
        (whole > 0).then_some(Shares { total, whole, done: 0 })
    }

    pub fn take(&mut self, weight: i64) -> Qty {
        let from = self.done;
        self.done = (self.done + weight).min(self.whole);
        between(self.total, from, self.done, self.whole)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_telescope_to_the_total() {
        // One cent of premium over three days, and 100.00 over 365.
        let parts: Vec<Qty> = (0..3).map(|d| between(Qty(1), d, d + 1, 3)).collect();
        assert_eq!(parts.iter().copied().sum::<Qty>(), Qty(1));
        let year: Qty = (0..365).map(|d| between(Qty(10_000), d, d + 1, 365)).sum();
        assert_eq!(year, Qty(10_000));
        // Any grouping of adjacent days agrees with the days.
        let january = between(Qty(10_000), 0, 31, 365);
        assert_eq!(january, (0..31).map(|d| between(Qty(10_000), d, d + 1, 365)).sum());
        let mut shares = Shares::new(Qty(-1_000), 3).unwrap();
        assert_eq!([shares.take(1), shares.take(1), shares.take(1)].into_iter().sum::<Qty>(), Qty(-1_000));
    }
}
