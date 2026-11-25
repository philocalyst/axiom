//! A book can always leave (DESIGN §2.10): every transaction Axiom reads has a lawful forgetful projection to balanced
//! double-entry postings, and this crate writes it as the text of beancount, ledger or hledger.
//!
//! The projection forgets what a ledger has no place for and keeps it beside the transaction, as `key: value`, so that
//! nothing said is lost:
//!
//! - **what moved**: only the flows that happened. What is planned, pending or asked about is not money that moved, and
//!   a measure (miles driven, hours worked) moves none, so none of them is exported, and the header says how many;
//! - **accounts**: the owner's places are `Assets:` and `Liabilities:` by their class; the party's end of a flow is
//!   `Expenses:` or `Income:` and the purpose's path (`Expenses:Food:Groceries`), with the party as the payee;
//! - **lots**: a purchase is a posting at its cost, a sale one posting a slice at its cost with the gain it realized, a
//!   move carries each lot with its cost and day, a split gives the same total cost more units;
//! - **statements** are balance checks, and **prices** are price directives.
//!
//! The way back is the contract: the tests write every example book in every dialect, read the text again with a reader
//! of their own, and hold it to the rules of double entry and to Axiom's own balances.
//!
//! Nothing here reads a clock. A commodity a dialect cannot write is an error, never a rename.

mod chart;
mod ledger;
mod number;
mod project;
mod write;

#[cfg(test)]
mod tests;

use std::fmt;

use axiom_model::Book;

pub use chart::{Account, Chart, Root};
pub use ledger::{Check, Cost, Entry, Key, Ledger, LeftOut, Note, Posting, Quote, Rate};
pub use number::Decimal;
pub use project::project;
pub use write::write;

/// The programs whose text a book can be written as.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dialect {
    Beancount,
    Ledger,
    Hledger,
}

impl Dialect {
    pub const ALL: [Dialect; 3] = [Dialect::Beancount, Dialect::Ledger, Dialect::Hledger];

    pub const fn name(self) -> &'static str {
        match self {
            Dialect::Beancount => "beancount",
            Dialect::Ledger => "ledger",
            Dialect::Hledger => "hledger",
        }
    }

    /// The dialect a word names: `beancount`, `ledger` or `hledger`.
    pub fn named(word: &str) -> Option<Dialect> {
        Dialect::ALL.into_iter().find(|dialect| dialect.name() == word)
    }

    /// Whether the dialect can write a commodity by this name. Beancount's are uppercase letters and digits, and may
    /// hold `'._-` between them, up to 24; the others take letters and digits, `_.'-`, and quote what is not all letters.
    pub fn writes(self, name: &str) -> bool {
        match self {
            Dialect::Beancount => {
                let (first, last) = (name.chars().next(), name.chars().last());
                (1..=24).contains(&name.len())
                    && first.is_some_and(|c| c.is_ascii_uppercase())
                    && last.is_some_and(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                    && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || "'._-".contains(c))
            }
            Dialect::Ledger | Dialect::Hledger => !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || "_.'-".contains(c)),
        }
    }
}

/// Why a book cannot be written as a ledger.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Error {
    /// A commodity the dialect cannot write by its name.
    Commodity { name: String, dialect: Dialect },
    /// A place or a purpose with no word to name an account by.
    Name { name: String },
    /// Two places that come to one account.
    Clash { account: String, places: [String; 2] },
    /// Units that no price makes worth what was booked for them: the line, or the price's own day.
    Price { at: String },
    /// A transaction that does not balance, and what is left over in each commodity.
    Unbalanced { at: String, left: Vec<String> },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Commodity { name, dialect } => write!(f, "`{name}` cannot be written as a {} commodity, and is not renamed", dialect.name()),
            Error::Name { name } => write!(f, "`{name}` has no letter or digit to name an account by"),
            Error::Clash { account, places: [first, second] } => write!(f, "`{first}` and `{second}` would both be the account {account}"),
            Error::Price { at } => write!(f, "{at}: no price makes its units worth what the line booked"),
            Error::Unbalanced { at, left } => write!(f, "{at}: the postings do not balance, {} left over", left.join(" and ")),
        }
    }
}

impl std::error::Error for Error {}

/// A book written as a dialect's text. Fails, naming the line or the commodity, if it cannot be written lawfully.
pub fn export(book: &Book, dialect: Dialect) -> Result<String, Error> {
    let ledger = project(book)?;
    let used = ledger.entries.iter().flat_map(|entry| &entry.postings).flat_map(|posting| [Some(posting.unit), posting.cost.map(|cost| cost.rate.unit), posting.price.map(|price| price.unit)]);
    let stated = ledger.checks.iter().map(|check| Some(check.unit));
    let quoted = ledger.quotes.iter().flat_map(|quote| [Some(quote.unit), Some(quote.rate.unit)]);
    let mut units: Vec<_> = used.chain(stated).chain(quoted).flatten().collect();
    units.sort();
    units.dedup();
    if let Some(unit) = units.into_iter().find(|&unit| !dialect.writes(book.unit_name(unit))) {
        return Err(Error::Commodity { name: book.unit_name(unit).to_owned(), dialect });
    }
    Ok(write(book, &ledger, dialect))
}
