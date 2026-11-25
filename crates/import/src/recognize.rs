//! Recognition: what a book can say about what a bank said, as pure functions of the book and the observations.
//!
//! A row the book holds already is left alone ([`fresh`]). Of the rest, each is read against the book:
//!
//! * **an occurrence**: a contract's planned occurrence on that account, for the same amount within three days, is
//!   written the way a hand-kept journal writes one (`2026-04-01 flat`), and the contract's terms say the rest;
//! * **a flow**: the party the memo names ([`Declared::who`]), the code a code rule reads in it ([`Declared::code_in`]),
//!   and, where the party gives the line no purpose, the memo kept beside it as its description.
//!
//! Where narrowing leaves several (two parties named equally, two occurrences that fit), the row is written without
//! the guess and the doubt is said, with the `known-as` line that would settle it. A row no party is named in goes
//! with the others of its memo prefix to a [`Group`], with the declaration that would recognize it.

use axiom_core::{Bits, Cascade, Day, Narrowed, Qty, Step};
use axiom_engine::{Modality, Place};
use axiom_model::{Book, TermId};
use axiom_syntax::nearest;

use crate::declared::{Carried, Declared, Who, memo_words, names_in};
use crate::journal::{GRACE, fresh, quotable};
use crate::Observation;

/// How a row is written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Written {
    /// `2026-04-01 flat`: the row keeps the contract's occurrence, and its terms say the rest.
    Occurrence { contract: String },
    /// `2026-04-03 checking -> trader-joes 84.20 USD ^code`; the party is `?` when none is named.
    Flow {
        party: Option<String>,
        code: Option<String>,
        /// Whether the memo is kept beside the line: when the line says neither who it was with nor, by the party's
        /// kind, what it was for, the memo is all it has to say.
        described: bool,
    },
}

/// Where narrowing left several, and so nothing was picked.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Doubt {
    /// The memo names these parties equally. A `known-as` that reads more of it, under the one it is, would settle it.
    Parties { names: Vec<String>, known_as: String },
    /// The memo carries these codes, equally long.
    Codes(Vec<String>),
    /// The row would keep any of these contracts' occurrences.
    Occurrences(Vec<String>),
}

/// A row the book lacks, and how it is written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Proposal {
    pub observation: Observation,
    pub written: Written,
    pub doubts: Vec<Doubt>,
}

/// What would recognize a group of memos.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Advice {
    /// A party of the book is near: `known-as "TRADER JOE'S"` under it.
    Under { party: String },
    /// None is: a new `entity`, with the `known-as` it needs when its name alone would not be read in the memo.
    Declare { name: String, spelled: bool },
}

/// Memos that begin alike and that no party is named in.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Group {
    /// The words the memos begin with: `TRADER JOE'S` for `TRADER JOE'S #552`.
    pub prefix: String,
    pub rows: usize,
    pub advice: Advice,
}

/// What recognition made of an export.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Outcome {
    /// The rows the book holds already.
    pub held: usize,
    pub proposals: Vec<Proposal>,
    pub groups: Vec<Group>,
}

/// A contract's occurrence the books have not kept, as it touches an account.
struct Planned {
    contract: String,
    party: Place,
    day: Day,
    /// Signed as observations are: positive arrives at the account.
    amount: Qty,
}

/// The occurrences planned on `account`, each one total of what its rows move at the account. A row is of the
/// occurrence of the term whose line it is, or whose `also` line it is: a loan's payment and its escrow are one
/// payment at the bank.
fn planned(book: &Book, account: Place) -> Vec<Planned> {
    let f = &book.flows;
    let mut found: Vec<(TermId, Planned)> = Vec::new();
    for i in (0..f.len()).filter(|&i| f.modality[i] == Modality::Planned && f.unit[i] == book.base && (f.from[i] == account) != (f.to[i] == account)) {
        let Some(term) = book.line(i).term else { continue };
        let signed = if f.to[i] == account { f.amount[i] } else { -f.amount[i] };
        match found.iter_mut().find(|(t, p)| *t == term && p.day == f.day[i]) {
            Some((_, p)) => p.amount += signed,
            None => {
                let contract = &book.contracts[term.contract];
                found.push((term, Planned { contract: contract.name.clone(), party: contract.party, day: f.day[i], amount: signed }));
            }
        }
    }
    found.into_iter().map(|(_, planned)| planned).collect()
}

/// What the book holds of `account`, signed as observations are: positive arrives.
fn recorded(book: &Book, account: Place) -> Vec<(Day, Qty)> {
    let f = &book.flows;
    (0..f.len())
        .filter(|&i| f.modality[i] != Modality::Planned && f.unit[i] == book.base && (f.from[i] == account) != (f.to[i] == account))
        .map(|i| (f.day[i], if f.to[i] == account { f.amount[i] } else { -f.amount[i] }))
        .collect()
}

/// The rows of an export of `account` that the book lacks, each read against the book, and the memos nobody is
/// named in. Rows keep the order they are given.
pub fn propose(book: &Book, declared: &Declared, account: Place, observations: Vec<Observation>) -> Outcome {
    let new = fresh(&observations, &recorded(book, account));
    let planned = planned(book, account);
    let mut taken = Bits::none(planned.len());
    let (mut held, mut proposals) = (0, Vec::new());
    for (observation, new) in observations.into_iter().zip(new) {
        if !new {
            held += 1;
            continue;
        }
        let proposal = row(book, declared, account, &planned, &mut taken, observation);
        proposals.push(proposal);
    }
    let groups = groups(book, declared, &proposals);
    Outcome { held, proposals, groups }
}

/// One row read against the book.
fn row(book: &Book, declared: &Declared, account: Place, planned: &[Planned], taken: &mut Bits, observation: Observation) -> Proposal {
    let texts: Vec<&str> = [observation.payee.as_str(), observation.memo.as_str()].into_iter().filter(|t| !t.is_empty()).collect();
    let who = texts.iter().map(|t| declared.who(t)).find(|w| *w != Who::Nobody).unwrap_or(Who::Nobody);
    let mut doubts = Vec::new();
    let gap = |j: usize| observation.day.days_since(planned[j].day).abs();
    let near = Bits::from_fn(planned.len(), |j| !taken.contains(j) && planned[j].amount == observation.amount && gap(j) <= GRACE);
    let theirs = Bits::from_fn(planned.len(), |j| matches!(who, Who::One(party) if party == planned[j].party));
    let least = near.iter().map(gap).min();
    let closest = Bits::from_fn(planned.len(), |j| Some(gap(j)) == least);
    match Cascade::new(near).run([Some(Step::Prefer(&theirs)), Some(Step::Prefer(&closest))]) {
        Narrowed::One { candidate, .. } => {
            taken.insert(candidate);
            return Proposal { observation, written: Written::Occurrence { contract: planned[candidate].contract.clone() }, doubts };
        }
        Narrowed::Many(left) => doubts.push(Doubt::Occurrences(left.iter().map(|j| planned[j].contract.clone()).collect())),
        Narrowed::None { .. } => {}
    }
    let description = if observation.payee.is_empty() { &observation.memo } else { &observation.payee };
    let party = match &who {
        Who::One(place) => Some(book.place_name(*place).to_owned()),
        Who::Either(places) => {
            let names = places.iter().map(|p| book.place_name(*p).to_owned()).collect();
            doubts.push(Doubt::Parties { names, known_as: prefix(description) });
            None
        }
        Who::Nobody => None,
    };
    let code = match declared.code_in(&texts) {
        Carried::One(code) => Some(code),
        Carried::Either(codes) => {
            doubts.push(Doubt::Codes(codes));
            None
        }
        Carried::None => None,
    };
    // A party whose kind says what dealing with it is for gives the line its purpose: nothing is written that the
    // book would infer anyway.
    let described = match who {
        Who::One(place) => {
            let (from, to) = if observation.amount > Qty::ZERO { (place, account) } else { (account, place) };
            book.purpose_name(book.inferred_purpose(from, to)).is_empty()
        }
        _ => true,
    };
    Proposal { observation, written: Written::Flow { party, code, described }, doubts }
}

/// The leading words of a memo, up to the first that holds a digit or a `#`: `TRADER JOE'S #552` is `TRADER JOE'S`.
/// A memo that begins with a number is its own prefix.
fn prefix(description: &str) -> String {
    let leading: Vec<&str> = description.split_whitespace().take_while(|w| !w.contains(|c: char| c.is_ascii_digit() || c == '#')).collect();
    quotable(&if leading.is_empty() { description.to_owned() } else { leading.join(" ") })
}

/// The letters and digits of a name, lower case, run together: `TRADER JOE'S` and `trader-joes` are the same.
fn squeezed(name: &str) -> String {
    name.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// The unrecognized rows of the proposals, by the words their memos begin with, in the order they first appear.
fn groups(book: &Book, declared: &Declared, proposals: &[Proposal]) -> Vec<Group> {
    let mut found: Vec<(String, Group)> = Vec::new();
    let unnamed = proposals.iter().filter(|p| matches!(p.written, Written::Flow { party: None, .. }) && !p.doubts.iter().any(|d| matches!(d, Doubt::Parties { .. })));
    for proposal in unnamed {
        let o = &proposal.observation;
        let prefix = prefix(if o.payee.is_empty() { &o.memo } else { &o.payee });
        match found.iter_mut().find(|(key, _)| *key == prefix.to_lowercase()) {
            Some((_, group)) => group.rows += 1,
            None => found.push((prefix.to_lowercase(), Group { advice: advice(book, declared, &prefix), prefix, rows: 1 })),
        }
    }
    found.into_iter().map(|(_, group)| group).collect()
}

/// The declaration that would recognize memos that begin with `prefix`.
fn advice(book: &Book, declared: &Declared, prefix: &str) -> Advice {
    let wanted = squeezed(prefix);
    let parties: Vec<(String, &str)> = declared.party_places().map(|p| (squeezed(book.place_name(p)), book.place_name(p))).collect();
    let near = (wanted.len() >= 3).then(|| nearest(&wanted, parties.iter().map(|(s, _)| s.as_str()))).and_then(|n| n.first().copied());
    if let Some((_, name)) = near.and_then(|n| parties.iter().find(|(s, _)| s == n)) {
        return Advice::Under { party: (*name).to_owned() };
    }
    let name = prefix.split_whitespace().map(|w| w.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    let spelled = !names_in(&memo_words(prefix), &memo_words(&name));
    Advice::Declare { name, spelled }
}
