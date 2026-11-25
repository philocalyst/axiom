//! `axiom export beancount|ledger|hledger [--out FILE]`: the book as the text of another program (DESIGN §2.10).
//!
//! A book can always leave: what happened is written as balanced postings, with what a ledger has no place for kept as
//! notes. Without `--out` the text goes to the output (standard output, from the command line).

use std::io::Write;

use axiom_export::Dialect;
use axiom_model::Book;
use axiom_syntax::{Severity, Vocabulary, vocabulary};

use crate::error::Error;

vocabulary! {
    /// The flags of `axiom export`, which the command line leaves to it.
    enum Flag {
        Out = "--out",
    }
}

pub fn export(out: &mut impl Write, book: &Book, args: &[String]) -> Result<i32, Error> {
    let mut dialect = None;
    let mut target = None;
    let mut words = args.iter();
    while let Some(word) = words.next() {
        match Flag::of(word) {
            Some(Flag::Out) => target = Some(words.next().ok_or(Error::OutNeedsFile)?),
            None if dialect.is_none() => dialect = Some(Dialect::named(word).ok_or_else(|| Error::NotAProgram(word.clone()))?),
            None => return Err(Error::AfterProgram(word.clone())),
        }
    }
    let dialect = dialect.ok_or(Error::NoProgram)?;
    let text = axiom_export::export(book, dialect).map_err(|e| Error::Exporting(e.to_string()))?;
    match target {
        Some(file) => std::fs::write(file, text).map_err(Error::unwritable(file))?,
        None => write!(out, "{text}")?,
    }
    let errors = book.diagnostics.iter().filter(|d| d.severity == Severity::Error).count();
    if errors > 0 {
        eprintln!("axiom: the book has {errors} error{}; what could not be read is not in the export", crate::render::plural(errors));
    }
    Ok(if errors > 0 { 1 } else { 0 })
}
