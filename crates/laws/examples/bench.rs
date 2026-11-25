//! `cargo run --release -p axiom-laws --example bench -- LINES [ROUNDS]`: time the laws over a synthetic book of about
//! LINES written lines (five a day, spread over 2024 to 2026), the best of ROUNDS runs, and print the figures it came to
//! so two builds can be compared, with a fingerprint of the counts in the order they were made. Not run by the tests;
//! the clock is read here and nowhere in the crate.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Instant;

use axiom_core::Day;
use axiom_model::{Book, Source};

const ACCOUNTS: &str = "base USD
use std
use us/401k
use us/529

entity me : person
  born 1988-04-12
  filing single
  lives us

entity chase : bank
  checking : deposit
  savings : deposit
  visa : card

entity fidelity : broker
  retirement : 401k
    employer acme
  college : 529-plan
    beneficiary me

entity acme : employer
entity trader-joes : grocer
";

/// Five lines a day: a paycheck with a deferral, groceries, interest, a transfer between the owner's own accounts and a
/// 529 contribution.
fn journal(lines: usize) -> String {
    let start = Day::from_ymd(2024, 1, 1).expect("a day");
    let days = lines.div_ceil(5);
    let mut text = String::with_capacity(lines * 40);
    for n in 0..days {
        let day = Day(start.0 + (n % 1096) as i32);
        text.push_str(&format!("{day} me <- acme 100 USD\n  -> retirement 10 USD\n  -> checking ...\n"));
        text.push_str(&format!("{day} visa -> trader-joes 12.34 USD\n"));
        text.push_str(&format!("{day} savings <- chase 0.07 USD #interest\n"));
        text.push_str(&format!("{day} checking -> savings 5 USD #transfer\n"));
        text.push_str(&format!("{day} checking -> college 3 USD #contribution\n"));
    }
    text
}

fn main() {
    let lines: usize = std::env::args().nth(1).map_or(100_000, |n| n.parse().expect("a number of lines"));
    let rounds: usize = std::env::args().nth(2).map_or(5, |n| n.parse().expect("a number of rounds"));
    let journal = journal(lines);
    let sources = [Source { path: "book.ax", text: ACCOUNTS }, Source { path: "journal.ax", text: &journal }];
    let read = Instant::now();
    let book = Book::read(&sources);
    println!("read {} flows in {:?}", book.flows.len(), read.elapsed());
    let (laws, diagnostics) = axiom_laws::compile(&book);
    assert!(diagnostics.iter().all(|d| d.severity != axiom_syntax::Severity::Error), "the laws should compile");
    let through = Day::from_ymd(2027, 12, 31).expect("a day");
    let mut best = std::time::Duration::MAX;
    let mut outcome = axiom_laws::evaluate(&book, &laws, through);
    for _ in 0..rounds {
        let run = Instant::now();
        outcome = axiom_laws::evaluate(&book, &laws, through);
        best = best.min(run.elapsed());
    }
    let mut fingerprint = DefaultHasher::new();
    format!("{:?}", outcome.counts).hash(&mut fingerprint);
    println!("evaluate: best of {rounds} {best:?}, {} counts, fingerprint {:016x}", outcome.counts.len(), fingerprint.finish());
    for year in 2024..=2026 {
        let figures: Vec<String> = ["wages", "total-income", "interest", "pretax", "agi"]
            .iter()
            .map(|name| format!("{name} {}", outcome.tally(year, name).map_or("none".to_owned(), |q| q.display(2).to_string())))
            .collect();
        println!("{year}: {}", figures.join(", "));
    }
}
