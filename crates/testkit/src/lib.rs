//! What the tests of the laws share: books read from an example folder or from a few inline files, run through a day, and
//! their tallies as text. A crate of its own, so that what one test file does not use is no dead code in it.

use std::path::Path;

use axiom_core::{Day, Qty};
use axiom_laws::{Laws, Outcome, Quantity, count_text};
use axiom_model::{Book, Source};
use axiom_syntax::{Diagnostic, Severity};

/// An example folder, read as `axiom` reads a project.
pub fn example(dir: &str) -> Book {
    let files = axiom_model::project(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(dir)).unwrap();
    let sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
    Book::read(&sources)
}

/// An example that is one file, read as `axiom` reads it.
pub fn single(file: &str) -> Book {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(file)).unwrap();
    Book::read(&[Source { path: file, text: &text }])
}

/// A book of inline files: `(path, text)`.
pub fn inline(files: &[(&str, &str)]) -> Book {
    let sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
    Book::read(&sources)
}

pub fn day(s: &str) -> Day {
    Day::parse(s.as_bytes()).unwrap()
}

pub fn usd(book: &Book, text: &str) -> Qty {
    Qty::parse(text, book.units[book.base.0 as usize].scale).unwrap()
}

/// The book's laws, compiled, with no errors allowed.
pub fn compiled(book: &Book) -> Laws {
    let (laws, diagnostics) = axiom_laws::compile(book);
    let errors: Vec<&str> = diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect();
    assert!(errors.is_empty(), "the laws should compile: {errors:?}");
    laws
}

pub fn errors(diagnostics: &[Diagnostic]) -> Vec<&Diagnostic> {
    diagnostics.iter().filter(|d| d.severity == Severity::Error).collect()
}

/// Everything the example's laws figure, through `through`.
pub fn run(book: &Book, through: &str) -> (Laws, Outcome) {
    let laws = compiled(book);
    let outcome = axiom_laws::evaluate(book, &laws, day(through));
    (laws, outcome)
}

/// The book with `count` children declared after it: each a person born on 2015-05-05 (under 17 in every year the laws
/// have figures for, as the states that count only a child under an age ask) and claimed by `by`, the household or the
/// person whose return claims them.
pub fn with_kids(mut book: String, by: &str, count: u32) -> String {
    for n in 1..=count {
        book += &format!("entity kid-{n} : person\n  born 2015-05-05\n  claimed-by {by}\n");
    }
    book
}

/// A tally of the resident for a year, in dollars as text.
pub fn tally(book: &Book, outcome: &Outcome, year: i32, name: &str) -> String {
    let kind = outcome.tallies.id(name).map(|id| outcome.tallies.kinds[id.0 as usize]);
    match (outcome.tally(year, name), kind) {
        (Some(q), Some(Quantity::Number)) => count_text(q),
        (Some(q), _) => q.display(book.units[book.base.0 as usize].scale).to_string(),
        (None, _) => "none".to_owned(),
    }
}
