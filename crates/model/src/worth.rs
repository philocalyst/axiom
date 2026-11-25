//! What the books are worth on a day: what the owner is worth, each part apart, and what a budget took, in the budget's
//! own commodity.
//!
//! Everything in another commodity is valued at its last price on the day and rounded once (half to even). The amounts
//! of one commodity are added before it is valued, so a commodity is valued once however many places hold it; one with
//! no price by the day is named and left out, never valued at nothing.

use std::collections::BTreeMap;

use axiom_core::{Day, Qty};
use axiom_engine::{Admit, Modality, Place, Positions, Unit};
use axiom_syntax::{Code, Diagnostic};

use crate::{Book, Budget, Facts, convert};

/// How a thing of the owner's is valued.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Valued {
    /// At its price: its commodity has one by the day.
    Price,
    /// At what it cost, the basis of its parts, before depreciation. This is what was paid, never a market value.
    Cost,
}

/// A thing of the owner's (`asset house : home`) on a day, and what it is counted at.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub place: Place,
    pub value: Qty,
    pub by: Valued,
}

/// What the owner is worth at the end of a day, in the base currency, each part apart.
#[derive(Clone, Debug)]
pub struct Worth {
    /// What the owner's places hold, each commodity valued once.
    pub held: Qty,
    /// What parties owe the owner less what the owner owes them: the claims still open, each commodity valued once.
    pub claims: Qty,
    /// The owner's things bought and not sold, by place.
    pub things: Vec<Thing>,
    /// The commodities with no price by the day, held or owed in: the worth leaves them out.
    pub unpriced: Vec<Unit>,
}

impl Worth {
    /// Everything together.
    pub fn total(&self) -> Qty {
        self.held + self.claims + self.things.iter().map(|thing| thing.value).sum::<Qty>()
    }
}

/// What a budget took in a period: each flow it counts, in the budget's commodity, and those it could not value.
#[derive(Clone, Debug)]
pub struct Taken {
    /// The row and what it takes: what arrives back for the budget (a refund, a roommate's share) takes some off.
    pub parts: Vec<(usize, Qty)>,
    /// The rows with no price in the budget's commodity by their day, which take nothing.
    pub unvalued: Vec<usize>,
}

impl Taken {
    pub fn total(&self) -> Qty {
        self.parts.iter().map(|(_, q)| *q).sum()
    }
}

impl Facts {
    /// The commodity a thing is priced in: the one it `holds` (`asset house : home` with `holds HOME`). A thing that
    /// says none, or several, has no price, and is counted at what it cost.
    pub fn commodity(&self, thing: Place) -> Option<Unit> {
        match self.places[thing.0 as usize].said.holds.as_ref()?.0[..] {
            [unit] => Some(unit),
            _ => None,
        }
    }
}

impl Book {
    /// What `units` of `unit` were worth in `quote` on a day, at its last price in it; rounded once.
    pub fn value_in(&self, units: Qty, unit: Unit, quote: Unit, on: Day) -> Option<Qty> {
        if unit == quote {
            return Some(units);
        }
        let per = self.price(unit, quote, on)?;
        Some(convert(units, self.scale(unit), per, self.scale(quote)))
    }

    /// What `holdings` come to in the base currency on a day, and the commodities with no price by then, which are left
    /// out. The amounts of one commodity are added first, so each commodity is valued, and rounded, once.
    pub fn valued(&self, holdings: impl IntoIterator<Item = (Unit, Qty)>, on: Day) -> (Qty, Vec<Unit>) {
        let mut sums: BTreeMap<Unit, Qty> = BTreeMap::new();
        for (unit, units) in holdings {
            *sums.entry(unit).or_default() += units;
        }
        let (mut worth, mut unpriced) = (Qty::ZERO, Vec::new());
        for (unit, units) in sums.into_iter().filter(|(_, units)| !units.is_zero()) {
            match self.value(units, unit, on) {
                Some(value) => worth += value,
                None => unpriced.push(unit),
            }
        }
        (worth, unpriced)
    }

    /// What the owner is worth at the end of `on`, part by part: what all their places hold; what parties owe them less
    /// what they owe, by the claims open that day; and each thing of theirs, bought and not sold, at its price if its
    /// commodity has one by then and else at what it cost.
    pub fn net_worth(&self, positions: &Positions<Qty>, on: Day) -> Worth {
        let held = positions.keys().iter().filter(|k| self.owned(k.place)).map(|k| (k.unit, positions.balance(k.place, k.unit, on)));
        let (held, mut unpriced) = self.valued(held, on);
        // A claim between the owner's own places, or between two parties, is neither owed to the owner nor by them.
        let owed = self.claims.iter().filter(|c| self.owned(c.debtor) != self.owned(c.creditor)).map(|c| {
            let open = c.open(on);
            (c.unit, if c.owed_to_owner(self) { open } else { -open })
        });
        let (claims, unpriced_claims) = self.valued(owed, on);
        unpriced.extend(unpriced_claims);
        unpriced.sort();
        unpriced.dedup();
        Worth { held, claims, things: self.things(on), unpriced }
    }

    /// The owner's things on a day: each with a part bought by then, until the day a receipt for it (`#sale of house`)
    /// comes in. A thing is counted at the price of the commodity it holds one of, else at the basis of its parts.
    fn things(&self, on: Day) -> Vec<Thing> {
        let sale = self.purpose("sale").map(|sale| self.purpose_range(sale));
        let f = &self.flows;
        let sold: Vec<Place> = f
            .window(Day::MIN, on)
            .filter(|&i| f.modality[i] == Modality::Actual && sale.as_ref().is_some_and(|sale| sale.contains(&f.purpose[i].0)) && !self.owned(f.from[i]) && self.owned(f.to[i]))
            .filter_map(|i| self.line(i).of)
            .collect();
        let mut things = Vec::new();
        for place in (0..self.places.len() as u32).map(Place).filter(|&p| self.is_asset(p) && !sold.contains(&p)) {
            let parts: Vec<Qty> = self.acquisitions.iter().filter(|a| a.place == place && a.day <= on).map(|a| a.basis).collect();
            if parts.is_empty() {
                continue;
            }
            let price = self.commodity(place).and_then(|unit| self.value(Qty(10i64.pow(u32::from(self.scale(unit)))), unit, on));
            things.push(match price {
                Some(value) => Thing { place, value, by: Valued::Price },
                None => Thing { place, value: parts.into_iter().sum(), by: Valued::Cost },
            });
        }
        things
    }

    /// The flows a budget counts: written or pending (a check counts the day it is written), in any commodity, for its
    /// purpose or under it, leaving the owner, or arriving back (a refund, a roommate's share) to take some off.
    pub fn counted(&self, b: &Budget) -> Vec<usize> {
        let range = self.purpose_range(b.purpose);
        let f = &self.flows;
        (0..f.len()).filter(|&i| Admit::COMMITTED.admits(f.modality[i]) && range.contains(&f.purpose[i].0) && self.owned(f.from[i]) != self.owned(f.to[i])).collect()
    }

    /// What each counted flow takes in a period, in the budget's commodity: all of it on its day, or its share of the
    /// days it covers, valued at the price of the flow's own day; what arrives back takes it off. A flow whose commodity
    /// has no price in the budget's by then is not valued, and is named.
    pub fn taken(&self, b: &Budget, rows: &[usize], from: Day, until: Day) -> Taken {
        let f = &self.flows;
        let mut taken = Taken { parts: Vec::new(), unvalued: Vec::new() };
        for &i in rows {
            let part = self.recognized(i, from, until);
            if part.is_zero() {
                continue;
            }
            match self.value_in(part, f.unit[i], b.unit, f.day[i]) {
                Some(value) => taken.parts.push((i, if self.owned(f.to[i]) { -value } else { value })),
                None => taken.unvalued.push(i),
            }
        }
        taken
    }

    /// The warning that a flow a budget counts has no price in the budget's commodity.
    pub(crate) fn unvalued(&self, b: &Budget, row: usize) -> Diagnostic {
        let (unit, quote, day, at) = (self.unit_name(self.flows.unit[row]), self.unit_name(b.unit), self.flows.day[row], self.line(row).at);
        Diagnostic::warning(Code::Price, format!("{unit} has no price in {quote} by {day}, so this flow is not counted in the {} budget", self.purpose_name(b.purpose)))
            .at(at.file, at.span, format!("an amount in {unit}"))
            .with(b.at.file, b.at.span, "the budget")
            .help(format!("price it on or before {day}: `{day} {unit} = PRICE {quote}`"))
    }
}

#[cfg(test)]
mod tests {
    use axiom_syntax::Severity;

    use super::*;
    use crate::Source;

    const BOOK: &str = "base USD
use std

kind home : thing
commodity HOME : real-estate
  precision 0
entity me : person
entity chase : bank
  checking : deposit
  girokonto : deposit
    holds EUR
  wise : deposit
    holds GBP
entity jo : org
entity kroger : grocer
entity buyer : org
asset house : home
  holds HOME
asset shed : home
budget groceries 100 USD monthly

opening 2026-01-01
  checking 1_000 USD
  girokonto 500 EUR
  wise 50 GBP
  house basis 300_000 USD since 2020-05-01
  shed basis 5_000 USD since 2020-05-01
2026-01-02 HOME = 350_000 USD
2026-01-02 EUR = 1.10 USD
2026-01-12 checking -> jo 600 USD due 2026-04-01
2026-01-14 me owes kroger 200 USD ^bill due 2026-02-20
2026-01-15 checking -> kroger 30 USD #groceries
2026-01-16 girokonto -> kroger 40 EUR #groceries
2026-01-20 wise -> kroger 10 GBP #groceries
2026-02-01 checking <- buyer 360_000 USD #sale of house
";

    fn read() -> Book {
        Book::read(&[Source { path: "worth.ax", text: BOOK }])
    }

    fn day(text: &str) -> Day {
        Day::parse(text.as_bytes()).unwrap()
    }

    fn worth(book: &Book, on: &str) -> Worth {
        book.net_worth(&Positions::new(&book.flows, Admit::ACTUAL), day(on))
    }

    fn usd(book: &Book, text: &str) -> Qty {
        Qty::parse(text, book.scale(book.base)).unwrap()
    }

    #[test]
    fn what_the_owner_is_worth_is_what_they_hold_what_is_owed_and_their_things_each_apart() {
        let book = read();
        assert!(book.diagnostics.iter().all(|d| d.severity != Severity::Error), "{:?}", book.diagnostics);
        let w = worth(&book, "2026-01-31");
        // 370.00 left in checking and 460.00 EUR at 1.10 (506.00); the pounds nobody priced are left out.
        assert_eq!((w.held, w.claims), (usd(&book, "876"), usd(&book, "430")), "600.00 owed by jo, less 170.00 of the 200.00 bill the 30.00 paid on the 15th did not settle");
        assert_eq!(w.unpriced, [book.unit("GBP").unwrap()], "pounds with no price are named and left out");
        let things: Vec<_> = w.things.iter().map(|t| (book.place_name(t.place), t.value, t.by)).collect();
        assert_eq!(things, [("house", usd(&book, "350000"), Valued::Price), ("shed", usd(&book, "5000"), Valued::Cost)]);
        assert_eq!(w.total(), usd(&book, "356306"));
    }

    #[test]
    fn a_thing_is_counted_at_cost_until_its_commodity_has_a_price_and_is_gone_when_it_is_sold() {
        let book = read();
        let w = worth(&book, "2026-01-01");
        assert!(w.things.iter().all(|t| t.by == Valued::Cost), "the house has no price on the first of January");
        assert_eq!(w.things.iter().map(|t| t.value).sum::<Qty>(), usd(&book, "305000"));
        let w = worth(&book, "2026-02-01");
        assert_eq!(w.things.iter().map(|t| book.place_name(t.place)).collect::<Vec<_>>(), ["shed"], "the house was sold on the first of February");
        assert_eq!(w.held, usd(&book, "360370") + usd(&book, "506"), "and what it fetched is held");
    }

    #[test]
    fn a_budget_counts_every_currency_valued_at_the_day_and_names_what_it_cannot_value() {
        let book = read();
        let budget = &book.budgets[0];
        let taken = book.taken(budget, &book.counted(budget), day("2026-01-01"), day("2026-01-31"));
        assert_eq!(taken.total(), usd(&book, "74"), "30.00 USD and 40.00 EUR at 1.10");
        assert_eq!(taken.unvalued.len(), 1);
        let said: Vec<&str> = book.diagnostics.iter().filter(|d| d.code == Code::Price).map(|d| d.message.as_str()).collect();
        assert_eq!(said, ["GBP has no price in USD by 2026-01-20, so this flow is not counted in the groceries budget"]);
    }
}
