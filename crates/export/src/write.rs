//! The writers: a ledger as the text of beancount, ledger or hledger.
//!
//! The three agree on the shape of a transaction (a dated header, then an account and an amount a line) and differ in
//! what they write around it, so there is one writer with a match where they differ:
//!
//! | | beancount | ledger | hledger |
//! |---|---|---|---|
//! | header | `2026-01-15 * "payee" "narration" ^code` | `2026-01-15 * (code) payee \| narration` | the same |
//! | note | `key: "value"` | `; key: value` | the same |
//! | a lot's cost | `{285.70 USD, 2020-05-11}` | `{285.70 USD} [2020-05-11]` | `@ 285.70 USD` |
//! | its total cost | `{{1499.99 USD, 2024-09-05}}` | `{{1499.99 USD}} [2024-09-05]` | `@@ 1499.99 USD` |
//! | a statement | `balance` directive, the day after | `= AMOUNT` on a zero posting, after the day | the same |
//! | a price | `price VTI 285.70 USD` | `P 2026-01-05 VTI 285.70 USD` | the same |
//!
//! The day a lot was bought is written when it is not the transaction's own. hledger has no lots, so a cost is the price
//! its units are priced at, and the price a lot was sold at is left out: the proceeds are in the other posting.

use std::collections::BTreeMap;

use axiom_core::{Day, Qty};
use axiom_engine::Unit;
use axiom_model::Book;

use crate::Dialect;
use crate::chart::Account;
use crate::ledger::{Check, Entry, Ledger, Order, Per, Posting, Quote, Rate};

/// The text of a ledger in a dialect.
pub fn write(book: &Book, ledger: &Ledger, dialect: Dialect) -> String {
    let writer = Writer { book, dialect };
    let mut out = writer.preamble(ledger);
    if dialect == Dialect::Beancount {
        out.push_str(&writer.opens(ledger));
    }
    let mut items: Vec<Item<'_>> = ledger.quotes.iter().map(Item::Quote).chain(ledger.entries.iter().map(Item::Entry)).chain(ledger.checks.iter().map(Item::Check)).collect();
    items.sort_by_key(|item| item.when(dialect));
    for item in items {
        match item {
            Item::Quote(quote) => out.push_str(&writer.quote(quote)),
            Item::Entry(entry) => out.push_str(&writer.entry(entry)),
            Item::Check(check) => out.push_str(&writer.check(check)),
        }
    }
    out
}

/// Something a ledger says on a day.
#[derive(Clone, Copy)]
enum Item<'l> {
    Quote(&'l Quote),
    Entry(&'l Entry),
    Check(&'l Check),
}

impl Item<'_> {
    /// The day it is written under, and its place among that day's things; a stable sort keeps the order written.
    fn when(&self, dialect: Dialect) -> (Day, Order) {
        match self {
            Item::Quote(quote) => (quote.day, Order::Quote),
            Item::Entry(entry) => (entry.day, Order::Entry),
            Item::Check(check) => check.when(dialect),
        }
    }
}

struct Writer<'b> {
    book: &'b Book,
    dialect: Dialect,
}

impl Writer<'_> {
    /// What the file is, and what it leaves out: comments, and for beancount the options it needs.
    fn preamble(&self, ledger: &Ledger) -> String {
        let left = &ledger.left_out;
        let name = self.dialect.name();
        let mut lines = vec![
            format!("Exported by `axiom export {name}`: the flows of the book that happened, as balanced postings."),
            format!("Transactions: {}, statements: {}, prices: {}, through {}.", ledger.entries.len(), ledger.checks.len(), ledger.quotes.len(), self.book.frontier),
            format!("Left out, because no money moved: {} planned, {} pending and {} asked-about flows, and {} uses of a measure (miles, hours).", left.planned, left.maybe, left.hypothetical, left.measures),
            format!("Commodities are written as they are named: one {name} cannot read would be an error, never a rename."),
        ];
        let disagreeing = ledger.checks.iter().filter(|check| !check.holds).count();
        if disagreeing > 0 {
            lines.push(format!("Statements the books disagree with are written as comments, {disagreeing} of them: Axiom has said so, and a ledger asserting them would not load."));
        }
        lines.push(
            match self.dialect {
                Dialect::Beancount => "Axiom chose which lots each sale relieved and the file names them, so beancount is asked not to choose again (booking_method NONE).",
                Dialect::Ledger => "A lot is written with its cost a unit in braces, and the day it was bought in brackets when that is not the day of the transaction.",
                Dialect::Hledger => "hledger has no lots: the cost of a lot is written as the price of its units (`@`), and the price a lot was sold at is left out.",
            }
            .to_owned(),
        );
        let mut out: String = lines.iter().map(|line| format!("; {line}\n")).collect();
        if self.dialect == Dialect::Beancount {
            out.push_str(&format!("\noption \"operating_currency\" \"{}\"\noption \"booking_method\" \"NONE\"\n", self.book.unit_name(self.book.base)));
        }
        out.push('\n');
        out
    }

    /// An account is opened on the day of its first posting or statement.
    fn opens(&self, ledger: &Ledger) -> String {
        let mut first: BTreeMap<&Account, Day> = BTreeMap::new();
        let days = ledger.entries.iter().flat_map(|entry| entry.postings.iter().map(|posting| (&posting.account, entry.day))).chain(ledger.checks.iter().map(|check| (&check.account, check.day)));
        for (account, day) in days {
            first.entry(account).and_modify(|opened| *opened = (*opened).min(day)).or_insert(day);
        }
        let mut opens: Vec<(Day, &Account)> = first.into_iter().map(|(account, day)| (day, account)).collect();
        opens.sort();
        let mut out: String = opens.iter().map(|(day, account)| format!("{day} open {account}\n")).collect();
        out.push('\n');
        out
    }

    /// A commodity as the dialect writes it: beancount's currencies are bare, and the others quote a name that is not
    /// all letters.
    fn commodity(&self, unit: Unit) -> String {
        let name = self.book.unit_name(unit);
        if self.dialect == Dialect::Beancount || name.chars().all(char::is_alphabetic) { name.to_owned() } else { format!("\"{name}\"") }
    }

    fn amount(&self, amount: Qty, unit: Unit) -> String {
        format!("{} {}", amount.display(self.book.scale(unit)), self.commodity(unit))
    }

    fn rate(&self, rate: Rate) -> String {
        format!("{} {}", rate.number, self.commodity(rate.unit))
    }

    fn entry(&self, entry: &Entry) -> String {
        let beancount = self.dialect == Dialect::Beancount;
        let indent = if beancount { "  " } else { "    " };
        let mut out = self.header(entry);
        for note in &entry.notes {
            out.push_str(&if beancount { format!("{indent}{}: {}\n", note.key.name(), quoted(&note.value)) } else { format!("{indent}; {}: {}\n", note.key.name(), note.value) });
        }
        // Accounts down the left, and the amounts in a column, their units under each other.
        let lines: Vec<(String, String, String)> = entry.postings.iter().map(|posting| (posting.account.to_string(), self.amount(posting.amount, posting.unit), self.worth(posting, entry.day))).collect();
        let (accounts, amounts) = (lines.iter().map(|line| line.0.chars().count()).max().unwrap_or(0), lines.iter().map(|line| line.1.chars().count()).max().unwrap_or(0));
        for (account, amount, worth) in &lines {
            out.push_str(&format!("{indent}{account:<accounts$}  {amount:>amounts$}{worth}\n"));
        }
        out.push('\n');
        out
    }

    /// The line a transaction begins with: its day, cleared, who and what, and its `^code`.
    fn header(&self, entry: &Entry) -> String {
        let day = entry.day;
        match self.dialect {
            Dialect::Beancount => {
                let people = entry.payee.iter().map(|payee| quoted(payee)).chain([quoted(&entry.narration)]).collect::<Vec<_>>().join(" ");
                format!("{day} * {people}{}\n", entry.code.iter().map(|code| format!(" ^{code}")).collect::<String>())
            }
            Dialect::Ledger | Dialect::Hledger => {
                let described = match (&entry.payee, entry.narration.is_empty()) {
                    (Some(payee), false) => format!("{payee} | {}", entry.narration),
                    (Some(payee), true) => payee.clone(),
                    (None, _) => entry.narration.clone(),
                };
                format!("{day} * {}{described}\n", entry.code.iter().map(|code| format!("({code}) ")).collect::<String>())
            }
        }
    }

    /// What a posting's amount is worth, written after it: the cost of its lot, in braces (double for the cost of all the
    /// units), and the price it was traded at, after an `@` (two for the price of all the units).
    fn worth(&self, posting: &Posting, day: Day) -> String {
        let price = |rate: Rate| format!(" {} {}", if rate.per == Per::Each { "@" } else { "@@" }, self.rate(rate));
        let price_after = |text: String| format!("{text}{}", posting.price.map(price).unwrap_or_default());
        let Some(cost) = posting.cost else { return price_after(String::new()) };
        let (open, close) = if cost.rate.per == Per::Each { ("{", "}") } else { ("{{", "}}") };
        let (rate, bought) = (self.rate(cost.rate), (cost.day != day).then_some(cost.day));
        match self.dialect {
            Dialect::Beancount => price_after(format!(" {open}{rate}{}{close}", bought.map(|day| format!(", {day}")).unwrap_or_default())),
            Dialect::Ledger => price_after(format!(" {open}{rate}{close}{}", bought.map(|day| format!(" [{day}]")).unwrap_or_default())),
            Dialect::Hledger => price(cost.rate),
        }
    }

    /// A statement. A statement the books disagree with is a comment: it is a mistake already said.
    fn check(&self, check: &Check) -> String {
        let amount = self.amount(check.amount, check.unit);
        let (day, _) = check.when(self.dialect);
        match (self.dialect, check.holds) {
            (_, false) => format!("; the books disagree with this statement: {} {} = {amount}\n", check.day, check.account),
            (Dialect::Beancount, true) => format!("{day} balance {} {amount}\n", check.account),
            (Dialect::Ledger | Dialect::Hledger, true) => format!("{day} * statement\n    {}  {} = {amount}\n\n", check.account, self.amount(Qty::ZERO, check.unit)),
        }
    }

    fn quote(&self, quote: &Quote) -> String {
        let (day, unit, rate) = (quote.day, self.commodity(quote.unit), self.rate(quote.rate));
        match self.dialect {
            Dialect::Beancount => format!("{day} price {unit} {rate}\n"),
            Dialect::Ledger | Dialect::Hledger => format!("P {day} {unit} {rate}\n"),
        }
    }
}

/// A string in quotes, as beancount writes one.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}
