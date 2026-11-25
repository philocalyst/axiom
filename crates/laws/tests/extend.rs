//! `extend KIND`: a system adds laws to a kind another system declares. They govern the places of that kind, with the
//! extending system's params and tallies, on the days the system governs the return.

use axiom_model::Book;
use axiom_testkit::*;

/// Two systems of the project, each extending `person`, one with a param of its own.
const SYSTEMS: [(&str, &str); 2] = [
    (
        "a.ax",
        "system extra/a\nuse std\n\nparam bonus\n  2025 5 USD\n  2026 7 USD\n\nextend person\n  law counted-by-a\n    each year\n    count bonus[year] as from-a\n",
    ),
    ("b.ax", "system extra/b\nuse std\n\nextend person\n  law counted-by-b\n    each year\n    count 1 USD as from-b\n"),
];

fn book(lives: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse extra/a\nuse extra/b\n\nentity me : person\n  born 1980-01-01\n  filing single\n  {lives}\n  checking : deposit\nentity kid : person\n  born 2015-05-05\n  claimed-by me\nentity acme : employer\n"
    );
    inline(&[("book.ax", &head), SYSTEMS[0], SYSTEMS[1], ("journal.ax", "2025-03-01 checking <- acme 1_000 USD #wages\n2026-03-01 checking <- acme 1_000 USD #wages\n")])
}

/// The owners a law counted for, in a year, with what it counted.
fn counted(book: &Book, outcome: &axiom_laws::Outcome, law: &str, year: i32) -> Vec<(String, String)> {
    let mut owners: Vec<(String, String)> = outcome
        .counts
        .iter()
        .filter(|c| outcome.laws[c.law.0 as usize].0 == law && c.year == year)
        .map(|c| (book.place_name(c.owner).to_owned(), c.amount.display(2).to_string()))
        .collect();
    owners.sort();
    owners
}

#[test]
fn an_extensions_law_fires_for_the_places_of_the_kind_and_not_for_others() {
    let book = book("lives extra/a");
    let (_, outcome) = run(&book, "2026-12-31");
    // Every person, the two of them, and no one else: not the employer, not a bank, not an account.
    assert_eq!(counted(&book, &outcome, "counted-by-a", 2025), [("kid".to_owned(), "5.00".to_owned()), ("me".to_owned(), "5.00".to_owned())]);
    // With the param of the system that extends, read for the year.
    assert_eq!(counted(&book, &outcome, "counted-by-a", 2026), [("kid".to_owned(), "7.00".to_owned()), ("me".to_owned(), "7.00".to_owned())]);
}

#[test]
fn two_systems_may_extend_one_kind() {
    let book = book("lives extra/a");
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(counted(&book, &outcome, "counted-by-b", 2025).len(), 2, "the other system's law, on the same kind");
    assert_eq!(counted(&book, &outcome, "counted-by-a", 2025).len(), 2);
}

#[test]
fn an_extension_governs_on_the_days_its_system_governs_the_return() {
    // Under `extra/a` from 2026 only: the law of `extra/a` counts for 2026 and not for 2025. `extra/b` is rules the project
    // uses, which govern on the days of the nearest system they build on, the residence's, so the same days.
    let book = book("lives extra/a from 2026-01-01");
    let (_, outcome) = run(&book, "2026-12-31");
    assert!(counted(&book, &outcome, "counted-by-a", 2025).is_empty(), "{:?}", counted(&book, &outcome, "counted-by-a", 2025));
    assert_eq!(counted(&book, &outcome, "counted-by-a", 2026).len(), 2);
    assert!(counted(&book, &outcome, "counted-by-b", 2025).is_empty());
    assert_eq!(counted(&book, &outcome, "counted-by-b", 2026).len(), 2);
}
