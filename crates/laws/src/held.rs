//! What places hold on a day, what came into them and went out, and what restricted money is left: the stock a law reads
//! as `balance`, `total` and `remaining`.
//!
//! Balances are built once from the flow columns, before any law runs, as prefix sums by position ([`Positions`]); what
//! is left of restricted money is the model's (`Book::remaining`). A law then asks about a day and reads a binary
//! search, whatever the day, so `always` and `by` need no state that follows the flows.
//!
//! What came into a place and went out of it ([`Totals`]) is prefix sums too, per place and direction, over the flows
//! in the order of their days, so that `total(in, year)` is two binary searches whatever the year holds. Few laws ask,
//! and of few places (a required minimum distribution is asked of retirement accounts of owners past seventy-two), so a
//! place's sums are made when it is first asked about, by whichever walk asks, and kept for the rest of the run.

use std::sync::OnceLock;

use axiom_core::{Day, Qty, par};
use axiom_engine::{Admit, Modality, Place, Positions, Unit};
use axiom_model::Book;

use crate::value::Fault;

pub(crate) struct Held {
    positions: Positions<Qty>,
    /// By place, once asked about.
    totals: Vec<OnceLock<Totals>>,
}

/// What came into a place and what went out of it, from other places.
struct Totals {
    arrived: Sums,
    left: Sums,
}

/// The flows in one direction through a place, valued in the base currency each at its own day's price: running sums
/// by flow, with the flows that could not be valued set apart, so that a window of days has the sum of those that could
/// and the first fault of those that could not, as adding them one after another would.
struct Sums {
    days: Vec<Day>,
    /// The sum of the first `k` flows is `running[k]`: one more than there are flows, from nothing.
    running: Vec<Qty>,
    /// The flows with no price, by their place among these flows, and why.
    faults: Vec<(usize, Fault)>,
}

impl Sums {
    fn new(book: &Book, rows: &[usize], at: impl Fn(usize) -> bool) -> Sums {
        let f = &book.flows;
        let mut sums = Sums { days: Vec::new(), running: vec![Qty::ZERO], faults: Vec::new() };
        for &i in rows.iter().filter(|&&i| at(i)) {
            let before = sums.running[sums.days.len()];
            match valued(book, f.unit[i], f.amount[i], f.day[i]) {
                Ok(q) => sums.running.push(before + q),
                Err(fault) => {
                    sums.faults.push((sums.days.len(), fault));
                    sums.running.push(before);
                }
            }
            sums.days.push(f.day[i]);
        }
        sums
    }

    /// The sum of the flows dated `from ..= until`, or why one of them has none.
    fn between(&self, from: Day, until: Day) -> Result<Qty, Fault> {
        let (first, end) = (self.days.partition_point(|&d| d < from), self.days.partition_point(|&d| d <= until));
        if end <= first {
            return Ok(Qty::ZERO);
        }
        match self.faults.get(self.faults.partition_point(|&(k, _)| k < first)) {
            Some(&(k, fault)) if k < end => Err(fault),
            _ => Ok(self.running[end] - self.running[first]),
        }
    }
}

impl Held {
    pub fn new(book: &Book) -> Held {
        Held { positions: Positions::new(&book.flows, Admit::ACTUAL), totals: book.places.iter().map(|_| OnceLock::new()).collect() }
    }

    /// What arrived at `place` from other places, or left it for them, over the flows dated `from ..= until`, valued in
    /// the base currency each at its own day's price.
    pub fn total(&self, book: &Book, place: Place, arriving: bool, from: Day, until: Day) -> Result<Qty, Fault> {
        let totals = self.totals[place.0 as usize].get_or_init(|| Totals::of(book, place));
        if arriving { totals.arrived.between(from, until) } else { totals.left.between(from, until) }
    }

    /// Everything the place holds at the end of `day`, valued in the base currency at that day's prices, and read
    /// as people read it: what a card or a loan owes is positive.
    pub fn balance(&self, book: &Book, place: Place, day: Day) -> Result<Qty, Fault> {
        let keys = self.positions.keys();
        let first = keys.partition_point(|k| k.place < place);
        let units = keys[first..].iter().take_while(|k| k.place == place).map(|k| k.unit);
        let held = units.map(|unit| valued(book, unit, self.positions.balance(place, unit, day), day));
        let total = held.sum::<Result<Qty, Fault>>()?;
        Ok(Qty(total.0 * book.places[place.0 as usize].class.sign()))
    }
}

/// The money of a restricted party still unspent at the end of `day`, valued in the base currency.
pub(crate) fn remaining(book: &Book, tie: Place, day: Day) -> Result<Qty, Fault> {
    book.remaining(tie, day).map(|(unit, left)| valued(book, unit, left, day)).sum()
}

/// `amount` of a commodity in the base currency on `day`.
pub(crate) fn valued(book: &Book, unit: Unit, amount: Qty, day: Day) -> Result<Qty, Fault> {
    if amount.is_zero() {
        return Ok(Qty::ZERO);
    }
    book.value(amount, unit, day).ok_or(Fault::Price { unit, day })
}

impl Totals {
    /// The sums of the actual flows between `place` and other places: found by a scan of the columns that is cut among the
    /// workers, and valued in the order of the days.
    fn of(book: &Book, place: Place) -> Totals {
        let f = &book.flows;
        let workers = par::workers(f.len());
        let touching = |i: usize| f.modality[i] == Modality::Actual && f.from[i] != f.to[i] && (f.from[i] == place || f.to[i] == place);
        let rows: Vec<usize> = par::map_on(workers, &par::split(f.len(), workers), |stretch| stretch.clone().filter(|&i| touching(i)).collect::<Vec<_>>()).concat();
        Totals { arrived: Sums::new(book, &rows, |i| f.to[i] == place), left: Sums::new(book, &rows, |i| f.from[i] == place) }
    }
}

#[cfg(test)]
mod tests {
    use axiom_model::Source;

    use super::*;

    const BOOK: &str = "base USD\nuse std\n\ncommodity EUR : currency\n\nentity me : person\n  checking : deposit\n  euros : deposit\n    holds EUR\n  savings : deposit\n\
        entity acme : employer\n";
    const PRICES: &str = "2026-02-01 EUR = 1.10 USD\n";
    const JOURNAL: &str = "2025-12-20 euros <- acme 100 EUR\n2026-01-10 checking <- acme 1_000 USD\n2026-01-10 checking -> savings 300 USD\n2026-02-10 euros <- acme 50 EUR\n\
        2026-03-01 checking -> acme 200 USD\n2026-03-01 checking <- acme 75 USD\n2026-03-02 euros -> acme 20 EUR\n2026-07-04 savings -> checking 100 USD\n2027-01-03 checking <- acme 10 USD\n";

    /// What `total` was before it had sums: a scan of the window, adding each flow one after another.
    fn scanned(book: &Book, place: Place, arriving: bool, from: Day, until: Day) -> Result<Qty, Fault> {
        let f = &book.flows;
        let mut sum = Qty::ZERO;
        for i in f.window(from, until).filter(|&i| f.modality[i] == Modality::Actual) {
            let (here, there) = if arriving { (f.to[i], f.from[i]) } else { (f.from[i], f.to[i]) };
            if here == place && there != place {
                sum += valued(book, f.unit[i], f.amount[i], f.day[i])?;
            }
        }
        Ok(sum)
    }

    #[test]
    fn totals_by_sums_are_the_scans_of_the_windows_whatever_the_window_and_the_flows_with_no_price() {
        let book = Book::read(&[Source { path: "book.ax", text: BOOK }, Source { path: "prices.ax", text: PRICES }, Source { path: "journal.ax", text: JOURNAL }]);
        assert!(book.diagnostics.iter().all(|d| d.severity != axiom_syntax::Severity::Error), "{:?}", book.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
        let held = Held::new(&book);
        let (mut asked, mut faults) = (0, 0);
        for place in (0..book.places.len() as u32).map(Place) {
            for day in (20_440..20_900).step_by(7).map(Day) {
                let windows = [(day.month_start(), day), (day.year_start(), day), (Day::MIN, day), (day, day.add_days(-3))];
                for (from, until) in windows {
                    for arriving in [true, false] {
                        let want = scanned(&book, place, arriving, from, until);
                        assert_eq!(held.total(&book, place, arriving, from, until), want, "{} {} {from}..{until}", book.place_name(place), if arriving { "in" } else { "out" });
                        asked += 1;
                        faults += usize::from(want.is_err());
                    }
                }
            }
        }
        assert!(asked > 1_000 && faults > 0, "{asked} windows asked, {faults} of them reaching a euro with no price");
    }
}
