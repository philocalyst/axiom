//! What evaluating the laws leaves behind.

use std::collections::HashMap;

use axiom_core::{Day, Qty};
use axiom_engine::{Place, Unit};
use axiom_model::{Book, Gain, Unsold};
use axiom_syntax::Diagnostic;

use crate::assets::{Bought, Consumed, Part, Realization};
use crate::ir::{LawId, Laws, Origin, Quantity, TallyId};
use crate::tally::{Count, count_text};

/// A tally's total for a year.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TallyTotal {
    pub owner: Place,
    pub year: i32,
    pub tally: TallyId,
    pub total: Qty,
}

/// Every tally of the run, with the names they go by.
#[derive(Clone, Debug, Default)]
pub struct Tallies {
    pub names: Vec<String>,
    ids: HashMap<String, TallyId>,
    /// The system that defines each tally, by number: where a report lists it.
    pub homes: Vec<Origin>,
    /// How a report says each home, by tally number.
    pub home_names: Vec<String>,
    /// What each tally holds, by number.
    pub kinds: Vec<Quantity>,
    /// Sorted by year, then by the order the systems count them.
    pub entries: Vec<TallyTotal>,
}

impl Tallies {
    /// The tallies of `laws`, with the `entries` a run counted (sorted by year, then tally, then owner).
    pub(crate) fn of(laws: &Laws, entries: Vec<TallyTotal>) -> Tallies {
        Tallies {
            names: laws.tallies.clone(),
            ids: laws.tally_ids.clone(),
            homes: laws.tally_home.clone(),
            home_names: laws.tally_home.iter().map(|&home| laws.system_name(home).to_owned()).collect(),
            kinds: laws.quantities(),
            entries,
        }
    }

    /// The number a tally's name goes by.
    pub fn id(&self, name: &str) -> Option<TallyId> {
        self.ids.get(name).copied()
    }

    pub fn get(&self, owner: Place, year: i32, name: &str) -> Option<Qty> {
        let key = (year, self.id(name)?, owner);
        self.entries.binary_search_by_key(&key, |e| (e.year, e.tally, e.owner)).ok().map(|at| self.entries[at].total)
    }

    pub fn name(&self, id: TallyId) -> &str {
        &self.names[id.0 as usize]
    }

    /// An amount counted into a tally, as it is shown: money with its commodity, a count of people with none.
    pub fn show(&self, book: &Book, id: TallyId, amount: Qty) -> String {
        match self.kinds[id.0 as usize] {
            Quantity::Money => book.show(amount, book.base),
            Quantity::Number => count_text(amount),
        }
    }
}

/// What a `require` or `warn` compared: counted against the limit, as of the last flow that changed it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reading {
    pub law: LawId,
    /// The step of the law (counting from its first).
    pub step: u32,
    pub subject: Place,
    pub owner: Place,
    pub year: i32,
    pub counted: Qty,
    pub limit: Qty,
    /// The limit is a minimum to reach, not a cap to stay under.
    pub floor: bool,
    pub day: Day,
}

impl Reading {
    /// What is left under a cap, or over a minimum: negative once the limit is crossed.
    pub fn room(&self) -> Qty {
        if self.floor { self.counted - self.limit } else { self.limit - self.counted }
    }
}

/// An obligation: a tax owed, a penalty priced, a refund due (negative).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Owed {
    pub owner: Place,
    pub year: i32,
    pub law: LawId,
    pub name: String,
    pub to: Place,
    pub amount: Qty,
    pub due: Day,
    /// Owed instead of a law holding (`require ... else owe`), rather than computed as a tax.
    pub penalty: bool,
    /// The flow behind it, for a penalty.
    pub row: Option<u32>,
}

/// A year's return: the day it closes, and whether the run reached it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Closing {
    pub year: i32,
    pub day: Day,
    pub ran: bool,
}

pub struct Outcome {
    /// The day the run was taken to: no closing after it ran.
    pub through: Day,
    pub owner: Option<Place>,
    pub tallies: Tallies,
    /// Every count, in order: the provenance of every tally.
    pub counts: Vec<Count>,
    pub readings: Vec<Reading>,
    pub owed: Vec<Owed>,
    /// What each asset was bought in, part by part, by place: the purchase and each improvement by the horizon.
    pub assets: Vec<Bought>,
    /// The basis laws took from assets, in the order the days came.
    pub consumed: Vec<Consumed>,
    /// Every gain the laws were asked about, in the order they were asked: the book's, with those of the commodities a
    /// carry law walked again (`carried`) taken from that walk, each with its adjustment. A count's `gain` is its place here.
    pub gains: Vec<Gain>,
    /// The commodities walked again because a law carries a loss realized in them.
    pub carried: Vec<Unit>,
    /// What the places held of those commodities at the horizon, as that walk left them: the basis the carried losses
    /// were added to, and the days the lots count as held from.
    pub unsold: Vec<Unsold>,
    /// The assets sold, each with the basis it was sold at.
    pub sales: Vec<Realization>,
    pub closings: Vec<Closing>,
    /// Each law's name and system, by `LawId`, so a reading or a count can be named.
    pub laws: Vec<(String, String)>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Outcome {
    /// The resident's tally for a year.
    pub fn tally(&self, year: i32, name: &str) -> Option<Qty> {
        self.tallies.get(self.owner?, year, name)
    }

    /// An asset's parts in the order the laws count them, the purchase first; none for a place with no part bought by the
    /// day the run was taken to.
    pub fn parts(&self, asset: Place) -> &[Part] {
        self.assets.binary_search_by_key(&asset, |b| b.asset).map_or(&[], |i| &self.assets[i].parts)
    }

    /// The counts that make up the resident's tally, for `why`: a member's own, mirrored into the household's, are
    /// listed once, under the household.
    pub fn why<'a>(&'a self, year: i32, name: &'a str) -> impl Iterator<Item = &'a Count> + 'a {
        let id = self.tallies.id(name);
        self.counts.iter().filter(move |c| Some(c.tally) == id && c.year == year && Some(c.owner) == self.owner)
    }

    /// What is owed under a name for a year (negative: a refund).
    pub fn owing(&self, year: i32, name: &str) -> Option<Qty> {
        let mut found = self.owed.iter().filter(|o| o.year == year && o.name == name).peekable();
        found.peek()?;
        Some(found.map(|o| o.amount).sum())
    }
}
