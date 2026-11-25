//! Laws as stratified views (DESIGN §2.7).
//!
//! A law in the books of the earlier variants was a trigger: it watched flows go by and counted, owed and checked,
//! in an order the flows set, and a machine of subscriptions decided when a check had to run again. Here a law is a
//! definition, in one of three strata:
//!
//! 1. A **tally** is a filtered sum of flows: `count amount as wages when purpose is #wages` is the sum, per owner and
//!    year, of the flows whose purpose lies in the `wages` subtree and which arrive at the owner. It is a linear view
//!    of the flows, so it is computed in one pass over the columns, it patches itself when flows are added, and the
//!    flows it counted (its *provenance*, what `why` lists) are exactly the ones its filter admits.
//! 2. A **limit** compares a tally's running total with a cap. It is broken at its first crossing, and the first
//!    crossing is among the days the running total changes, which are the days of the flows its filter admits.
//! 3. A **closing** reads tallies and computes (a tax on taxable income): arithmetic over stratum-1 results, in the
//!    order of what reads what, which the model fixes when it builds the book.

use axiom_core::{Day, Knowledge, Qty};

use crate::flows::{Admit, Flows, Place, Purpose};

/// Which flows a tally counts: a purpose subtree, arriving at or leaving the owner's places, in the admitted
/// modalities.
#[derive(Clone, Debug)]
pub struct Filter {
    /// The purpose subtree, as its pre-order range.
    pub purposes: std::ops::Range<u32>,
    /// Count arrivals (`on in`), or departures (`on out`).
    pub arriving: bool,
    pub admit: Admit,
}

impl Filter {
    fn admits<K: Knowledge>(&self, flows: &Flows<K>, i: usize, owned: &impl Fn(Place) -> bool) -> bool {
        self.admit.admits(flows.modality[i])
            && self.purposes.contains(&flows.purpose[i].0)
            && if self.arriving { owned(flows.to[i]) && !owned(flows.from[i]) } else { owned(flows.from[i]) && !owned(flows.to[i]) }
    }

    /// The tally's total over `from ..= until`.
    pub fn total<K: Knowledge>(&self, flows: &Flows<K>, from: Day, until: Day, owned: impl Fn(Place) -> bool) -> K {
        let mut sum = K::ZERO;
        for i in flows.window(from, until) {
            if self.admits(flows, i, &owned) {
                sum = sum + flows.amount[i];
            }
        }
        sum
    }

    /// The flows the tally counted over `from ..= until`, by row: its provenance, what `why` shows.
    pub fn why<'f, K: Knowledge>(
        &'f self,
        flows: &'f Flows<K>,
        from: Day,
        until: Day,
        owned: impl Fn(Place) -> bool + 'f,
    ) -> impl Iterator<Item = usize> + 'f {
        flows.window(from, until).filter(move |&i| self.admits(flows, i, &owned))
    }

    /// The first day in `from ..= until` the running tally exceeds `cap`, with the total then and the flow that
    /// crossed: a limit's first breach. The days that need judging are the days of the flows the filter admits; no
    /// other day can change the answer.
    pub fn first_over(
        &self,
        flows: &Flows<Qty>,
        cap: Qty,
        from: Day,
        until: Day,
        owned: impl Fn(Place) -> bool,
    ) -> Option<Breach> {
        let mut sum = Qty::ZERO;
        for i in flows.window(from, until) {
            if self.admits(flows, i, &owned) {
                sum += flows.amount[i];
                if sum > cap {
                    return Some(Breach { day: flows.day[i], total: sum, over: sum - cap, row: i });
                }
            }
        }
        None
    }
}

/// Where a limit was first broken, and by what.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Breach {
    pub day: Day,
    pub total: Qty,
    pub over: Qty,
    /// The flow that crossed: the line the diagnostic points at.
    pub row: usize,
}

/// A purpose that is a single node, as a one-element range.
pub fn only(purpose: Purpose) -> std::ops::Range<u32> {
    purpose.0..purpose.0 + 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::{Modality, Row, Unit};
    use crate::positions::Positions;
    use axiom_core::Lanes;

    fn day(s: &str) -> Day {
        Day::parse(s.as_bytes()).unwrap()
    }

    // Places: 0 employer, 1 checking, 2 the 401(k), 3 the market. Purposes in pre-order: 0 income, 1 wages,
    // 2 transfer, 3 pre-tax-deferral.
    fn paycheck(d: &str, to: u32, purpose: u32, amount: i64) -> Row<Qty> {
        Row {
            day: day(d),
            from: Place(0),
            to: Place(to),
            unit: Unit(0),
            purpose: Purpose(purpose),
            modality: Modality::Actual,
            amount: Qty(amount),
            tie: Place::NONE,
            source: 0,
        }
    }

    #[test]
    fn a_deferral_limit_is_a_tally_with_a_first_crossing() {
        let mut rows = Vec::new();
        for month in 1..=12 {
            let d = format!("2026-{month:02}-15");
            rows.push(paycheck(&d, 1, 1, 800_000));
            rows.push(paycheck(&d, 2, 3, 250_000)); // 2,500.00 a month deferred: 30,000.00 a year
        }
        let flows = Flows::new(rows);
        let owned = |p: Place| p == Place(1) || p == Place(2);
        let deferrals = Filter { purposes: only(Purpose(3)), arriving: true, admit: Admit::ACTUAL };
        let (start, end) = (day("2026-01-01"), day("2026-12-31"));
        assert_eq!(deferrals.total(&flows, start, end, owned), Qty(3_000_000));
        let breach = deferrals.first_over(&flows, Qty(2_450_000), start, end, owned).unwrap();
        assert_eq!((breach.day, breach.over), (day("2026-10-15"), Qty(50_000)), "24,500 USD is crossed in October");
        assert_eq!(deferrals.why(&flows, start, end, owned).count(), 12, "the provenance is the filter");
    }

    #[test]
    fn a_floor_is_judged_on_every_path() {
        // 1,000.00 in checking; rent 900.00 planned; spending drawn per path (64 lanes).
        let spend: [i64; 64] = std::array::from_fn(|lane| 5_000 + lane as i64 * 500);
        let row = |d: &str, from: u32, to: u32, amount: Lanes<64>, modality| Row {
            day: day(d),
            from: Place(from),
            to: Place(to),
            unit: Unit(0),
            purpose: Purpose(0),
            modality,
            amount,
            tie: Place::NONE,
            source: 0,
        };
        let flows = Flows::new(vec![
            row("2026-02-01", 0, 1, Lanes::exact(Qty(100_000)), Modality::Actual),
            row("2026-03-01", 1, 2, Lanes::exact(Qty(90_000)), Modality::Planned),
            row("2026-03-02", 1, 3, Lanes(spend), Modality::Planned),
        ]);
        let forecast = Positions::new(&flows, Admit::FORECAST);
        let mut overdrawn = 0u64;
        for (_, balance) in forecast.history(Place(1), Unit(0)) {
            overdrawn |= !Lanes::<64>::exact(Qty(0)).le_mask(balance);
        }
        // Spending of 50.00 + 5.00·lane leaves 100.00 − that; it goes below zero from lane 11 on.
        assert_eq!(overdrawn.count_ones(), 64 - 11, "53 of 64 paths overdraw in March");
        assert_eq!(overdrawn.trailing_zeros(), 11);
    }
}
