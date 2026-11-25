//! A book as double-entry sees it: transactions of balanced postings, statements as balance checks, and prices.
//!
//! This is what the projection makes and the writers read, and nothing in it is text: an amount is a number of quanta
//! of a commodity, an account is a path, a cost is a price and a day.

use std::collections::BTreeMap;

use axiom_core::{Day, Qty};
use axiom_engine::Unit;

use crate::Dialect;
use crate::chart::Account;
use crate::number::{Decimal, exact};

/// What a price or a cost is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Per {
    /// One unit, `285.70 USD`.
    Each,
    /// All the units of the posting, `1499.99 USD`: for units whose price a unit is not a decimal number.
    Total,
}

/// What units are worth in another commodity, `285.70 USD` each or `1499.99 USD` for all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rate {
    pub number: Decimal,
    pub per: Per,
    pub unit: Unit,
}

/// What a lot cost: `{285.70 USD, 2020-05-11}`. The day is the day it was bought.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Cost {
    pub rate: Rate,
    pub day: Day,
}

/// An amount of a commodity in an account, and what makes it worth something else: the cost of the lot it is a part of,
/// or the price it was traded at.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Posting {
    pub account: Account,
    pub amount: Qty,
    pub unit: Unit,
    pub cost: Option<Cost>,
    pub price: Option<Rate>,
}

impl Posting {
    /// An amount of money, or of anything else that is counted at its face.
    pub fn plain(account: Account, amount: Qty, unit: Unit) -> Posting {
        Posting { account, amount, unit, cost: None, price: None }
    }

    /// What the posting weighs, as beancount weighs it: its units at their cost, else at their price, else as they
    /// are. `scale` is how many places a commodity counts. The weight is exact, in one commodity, counted as [`exact`] does.
    pub fn weight(&self, scale: impl Fn(Unit) -> u8) -> (Unit, i128) {
        match self.cost.map(|cost| cost.rate).or(self.price) {
            Some(Rate { number, per: Per::Each, unit }) => (unit, exact(self.amount.0 as i128 * number.quanta.0 as i128, scale(self.unit) + number.scale)),
            Some(Rate { number, per: Per::Total, unit }) => (unit, exact(self.amount.0.signum() as i128 * number.quanta.0 as i128, number.scale)),
            None => (self.unit, exact(self.amount.0 as i128, scale(self.unit))),
        }
    }
}

/// What a line said that a posting cannot.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    /// What the line was for, `#groceries`.
    Purpose,
    /// The days its flows pay for, `covers the year`.
    Covers,
    /// Whose money it was, `for trip-fund` or `for studio`.
    Tie,
}

impl Key {
    pub const fn name(self) -> &'static str {
        match self {
            Key::Purpose => "purpose",
            Key::Covers => "covers",
            Key::Tie => "tie",
        }
    }
}

/// Structure a ledger has no place for, kept as `key: value` beside the transaction so that nothing said is lost.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Note {
    pub key: Key,
    pub value: String,
}

/// The rows one written line made, as a transaction.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Entry {
    pub day: Day,
    /// The party, the outside place the money went to or came from.
    pub payee: Option<String>,
    /// What the line says it was, or the line itself.
    pub narration: String,
    /// The line's `^code`.
    pub code: Option<String>,
    pub notes: Vec<Note>,
    pub postings: Vec<Posting>,
}

impl Entry {
    /// What the postings leave over in each commodity they weigh in, exactly: nothing, if the transaction balances.
    pub fn residual(&self, scale: impl Fn(Unit) -> u8 + Copy) -> Vec<(Unit, i128)> {
        let mut sums: BTreeMap<Unit, i128> = BTreeMap::new();
        for (unit, weight) in self.postings.iter().map(|posting| posting.weight(scale)) {
            *sums.entry(unit).or_default() += weight;
        }
        sums.into_iter().filter(|&(_, sum)| sum != 0).collect()
    }
}

/// What a statement says an account held, at the end of `day`, as the account counts it: a debt is negative.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Check {
    pub day: Day,
    pub account: Account,
    pub amount: Qty,
    pub unit: Unit,
    /// Whether the books agree. A statement they do not agree with is a mistake Axiom has said already, and a ledger
    /// that asserted it would not load.
    pub holds: bool,
}

impl Check {
    /// When the check is made, and so where it stands among the day's transactions. Beancount checks a balance at the
    /// start of its day, so it is dated the day after, before that day's transactions; the others check theirs where
    /// it is written, so it comes after the transactions of its own day.
    pub(crate) fn when(&self, dialect: Dialect) -> (Day, Order) {
        match dialect {
            Dialect::Beancount => (self.day.add_days(1), Order::Check),
            Dialect::Ledger | Dialect::Hledger => (self.day, Order::After),
        }
    }
}

/// Where among the things of one day something stands.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Order {
    /// A balance beancount checks as the day begins.
    Check,
    Quote,
    Entry,
    /// A balance the others check once the day's transactions are in.
    After,
}

/// `VTI` was worth `285.70 USD` on a day.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quote {
    pub day: Day,
    pub unit: Unit,
    pub rate: Rate,
}

/// What the projection leaves out, counted: money that did not move.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct LeftOut {
    pub planned: usize,
    pub maybe: usize,
    pub hypothetical: usize,
    /// Uses of a measure (miles driven, hours worked), which move no money.
    pub measures: usize,
}

/// Everything a book says, as double-entry.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Ledger {
    /// In day order, and in the order written within a day.
    pub entries: Vec<Entry>,
    pub checks: Vec<Check>,
    pub quotes: Vec<Quote>,
    pub left_out: LeftOut,
}
