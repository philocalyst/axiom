//! Bank exports as evidence, and the journal lines they propose.
//!
//! A bank connector is a declaration in the book's own language, never a script: `format chase` says which column is
//! the date and how it is written, which is the amount and whether its sign is the book's, and this crate reads an
//! export by that declaration, ahead of time. What comes out is [`Observation`]s: the bank's say-so, exactly as
//! written, with exact amounts. Nothing here writes to the book. [`fresh`] says which observations the book does not
//! hold yet, [`propose`] reads each against the book (the party its memo names, the code it carries, the contract
//! occurrence it keeps) and [`render`] proposes journal text for them; a person (or a rule) decides what to keep.
//!
//! Where the exports come from is declared too: `sync checking` says which files, in which format, and `known-as`
//! says how memos spell a party or a code. [`Declared`] reads them from the book's documents, and [`check`] says
//! what is wrong with them. This crate does no input or output: the command line lists the folders, reads the
//! files and runs the commands, and hands the text here.
//!
//! Nothing reads the wall clock: a date is whatever the export says or the caller gives, and "recent" is never
//! assumed.

mod amount;
mod declared;
mod format;
mod glob;
mod journal;
mod ofx;
mod pattern;
mod recognize;
mod rows;
mod spelling;
mod sync;

#[cfg(test)]
mod tests;

use std::fmt;

use axiom_core::{Day, Qty};
use axiom_model::Book;
use axiom_syntax::Diagnostic;

pub use declared::{Carried, Declared, Who};
pub use format::{Amount, Column, Format, formats};
pub use glob::Glob;
pub use journal::{fresh, render};
pub use ofx::read_ofx;
pub use pattern::DatePattern;
pub use recognize::{Advice, Doubt, Group, Outcome, Proposal, Written, propose};
pub use rows::read_csv;
pub use spelling::Spelling;
pub use sync::{Builtin, Connector, Fill, Origin, Reader, Run, SourceLine, new_entries, since, units};

/// What is wrong with what the book declares for the importer: its formats, its sources, and its `known-as` lines.
pub fn check(book: &Book) -> Vec<Diagnostic> {
    Declared::of(book).diagnostics
}

/// One thing a bank says happened. Immutable evidence: a reader never repairs, merges or drops a row it can read.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Observation {
    pub day: Day,
    /// Signed from the account's side: positive arrives at the account, negative leaves it.
    pub amount: Qty,
    /// Who the bank says it was with, whitespace collapsed. May be empty when the export has only a memo.
    pub payee: String,
    pub memo: String,
    /// The bank's own identifier for the row (`FITID`), when the export has one.
    pub id: Option<String>,
    /// The balance the bank reports after this row.
    pub balance: Option<Qty>,
    /// The 1-based line of the source this came from, for pointing back at it.
    pub line: u32,
}

/// An export that could not be read, and exactly where and why.
///
/// The fields are the structured form of [`message`](ReadError::message), for a client that points at the cell.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ReadError {
    /// The 1-based source line, or 0 when the problem is about the whole text.
    pub row: u32,
    /// The column or tag, as the format or the file names it; empty when no single one is to blame.
    pub column: String,
    /// The text that could not be read, as written.
    pub cell: String,
    /// The whole sentence: where, what was found, what was expected, and the nearest likely fix.
    pub message: String,
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ReadError {}
