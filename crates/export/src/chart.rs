//! The chart of accounts: where each of the owner's places, and each outside party's purpose, goes in a ledger.
//!
//! Axiom has places and purposes where a ledger has a tree of accounts. A place of the owner's is an asset or a debt
//! (`Assets:Chase:Checking`, `Liabilities:Bank:Mortgage`); the other end of a flow with a party is named by what it was
//! for (`Expenses:Food:Groceries`, `Income:Wages`). Every component is title-cased words joined by hyphens, which is
//! what beancount accepts of a name: `trip-fund` is `Trip-Fund`.

use std::collections::HashMap;
use std::fmt;

use axiom_core::Id;
use axiom_engine::{Place, Purpose};
use axiom_model::{Book, Class, ME};

use crate::Error;

/// The five roots every beancount account is under.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Root {
    Assets,
    Liabilities,
    Equity,
    Income,
    Expenses,
}

impl Root {
    pub const fn name(self) -> &'static str {
        match self {
            Root::Assets => "Assets",
            Root::Liabilities => "Liabilities",
            Root::Equity => "Equity",
            Root::Income => "Income",
            Root::Expenses => "Expenses",
        }
    }
}

/// An account by its path: `Assets:Chase:Checking`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Account {
    pub root: Root,
    pub path: Vec<String>,
}

impl Account {
    /// The account under `root` that `names` lead to, each made a component.
    pub fn under<'n>(root: Root, names: impl IntoIterator<Item = &'n str>) -> Result<Account, Error> {
        let path = names.into_iter().map(|name| component(name).ok_or_else(|| Error::Name { name: name.to_owned() })).collect::<Result<_, _>>()?;
        Ok(Account { root, path })
    }

    /// An account whose path is already written as components.
    fn fixed(root: Root, path: &[&str]) -> Account {
        Account { root, path: path.iter().map(|part| (*part).to_owned()).collect() }
    }

    /// Where the balances a book opens with come from.
    pub fn opening() -> Account {
        Account::fixed(Root::Equity, &["Opening-Balances"])
    }

    /// Where what the market gave or took goes: a revaluation, an accepted gap `via market`.
    pub fn market() -> Account {
        Account::fixed(Root::Income, &["Market"])
    }

    /// What arrived from, or went to, a party nobody named (`?`).
    pub fn unknown(root: Root) -> Account {
        Account::fixed(root, &["Unknown"])
    }

    /// Gains realized by selling lots, by how long they were held.
    pub fn gains(long: bool) -> Account {
        Account::fixed(Root::Income, &["Capital-Gains", if long { "Long-Term" } else { "Short-Term" }])
    }
}

impl fmt::Display for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.root.name())?;
        self.path.iter().try_for_each(|part| write!(f, ":{part}"))
    }
}

/// A name as an account component: its words, title-cased and joined by hyphens. None if it has no word to start with.
fn component(name: &str) -> Option<String> {
    let words: Vec<String> = name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let mut letters = word.chars();
            letters.next().map(|first| first.to_uppercase().chain(letters).collect()).unwrap_or_default()
        })
        .collect();
    let name = words.join("-");
    name.chars().next().is_some_and(|first| first.is_uppercase() || first.is_ascii_digit()).then_some(name)
}

/// Every place of the owner's, named.
pub struct Chart<'b> {
    book: &'b Book,
    places: HashMap<Place, Account>,
}

impl<'b> Chart<'b> {
    /// The accounts of a book's places: an asset or a debt by its class, under the entity it is held at (unless that is
    /// the owner) and then by its own name. Two places that come to one account are an error, never merged.
    pub fn new(book: &'b Book) -> Result<Chart<'b>, Error> {
        let mut places: HashMap<Place, Account> = HashMap::new();
        let mut named: HashMap<Account, Place> = HashMap::new();
        for (index, info) in book.places.iter().enumerate() {
            let root = match info.class {
                Class::Asset => Root::Assets,
                Class::Debt => Root::Liabilities,
                Class::Outside => continue,
            };
            let place = Place(index as u32);
            let holder = info.at.filter(|&at| at != ME).map(|at| book.place_name(at));
            let account = Account::under(root, holder.into_iter().chain([info.name.as_str()]))?;
            if let Some(&first) = named.get(&account) {
                return Err(Error::Clash { account: account.to_string(), places: [book.place_name(first).to_owned(), info.name.clone()] });
            }
            named.insert(account.clone(), place);
            places.insert(place, account);
        }
        Ok(Chart { book, places })
    }

    /// The account of a place of the owner's.
    pub fn own(&self, place: Place) -> &Account {
        self.places.get(&place).expect("only the owner's places have accounts, and every one is named")
    }

    /// The account for the party's end of a flow for a purpose: `Expenses:Food:Groceries` for `#groceries` under `food`,
    /// or `Expenses:Uncategorized` for none. Money arriving is income, money leaving is an expense.
    pub fn party(&self, purpose: Purpose, root: Root) -> Result<Account, Error> {
        let mut names: Vec<&str> = self.book.purposes.ancestry(Id::new(purpose.0)).filter(|p| p.raw() != 0).map(|p| self.book.purposes[p].name.as_str()).collect();
        if names.is_empty() {
            names.push("uncategorized");
        }
        Account::under(root, names.into_iter().rev())
    }
}
