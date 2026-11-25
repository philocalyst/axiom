//! A household files one joint return from what its members count, and the days a residence covers decide which
//! systems govern.


use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

const FAMILY: &str = "base USD\nuse std\nuse us\nuse us/401k\n\n\
    entity family : household\n  filing joint\n  lives us\n\
    entity me : person\n  born 1988-02-10\n  member family\n\
    entity jordan : person\n  born 1987-06-21\n  member family\n\
    entity acme : employer\nentity bluefin : employer\n\
    entity chase : bank\n  joint-checking : deposit\n    owner family\n\
    entity fidelity : broker\n  alex-401k : 401k\n  jordan-401k : 401k\n    owner jordan\n";

fn tally_of(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, who: &str, name: &str) -> String {
    match outcome.tallies.get(book.place(who).unwrap(), 2026, name) {
        Some(q) => q.display(book.units[book.base.0 as usize].scale).to_string(),
        None => "none".to_owned(),
    }
}

#[test]
fn a_members_limit_is_theirs_and_the_households_return_counts_the_sum() {
    let journal = "2026-02-01 alex-401k <- acme 20_000 USD\n2026-02-01 jordan-401k <- bluefin 10_000 USD\n";
    let book = inline(&[("book.ax", FAMILY), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2026-12-31");
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != Severity::Note).map(|d| d.message.as_str()).collect();
    assert!(said.is_empty(), "each is under 24,500 whatever the two add up to, and no one is asked for a birthday the household lacks: {said:?}");
    assert_eq!(tally_of(&book, &outcome, "me", "elective-deferrals"), "20000.00");
    assert_eq!(tally_of(&book, &outcome, "jordan", "elective-deferrals"), "10000.00");
    assert_eq!(tally_of(&book, &outcome, "family", "elective-deferrals"), "30000.00", "the household's line is the members' together");
    assert_eq!(tally(&book, &outcome, 2026, "elective-deferrals"), "30000.00", "and it is the household's return that is read");
    assert_eq!(outcome.why(2026, "elective-deferrals").count(), 2, "each deposit is listed once, under the household");
}

#[test]
fn one_member_over_the_limit_is_over_it_whatever_the_other_has_left() {
    let journal = "2026-02-01 alex-401k <- acme 20_000 USD\n2026-02-01 jordan-401k <- bluefin 25_000 USD\n";
    let book = inline(&[("book.ax", FAMILY), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2026-12-31");
    let over: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::Warn).collect();
    assert_eq!(over.len(), 1);
    assert!(over[0].message.contains("25_000.00 USD of 24_500.00 USD in 2026, 500.00 USD over"), "{}", over[0].message);
    assert!(over[0].primary().unwrap().text.contains("jordan-401k's 2026 total"), "{}", over[0].primary().unwrap().text);
}

#[test]
fn a_closing_law_reads_each_filers_own_tallies_and_adds_the_filers_up() {
    // Alex deferred 20,000 USD and Jordan 10,000 USD: each is capped on their own at 15,000, which the household's 30,000
    // could not say, and one of the two is over it.
    let journal = "2026-02-01 alex-401k <- acme 20_000 USD #pre-tax-deferral\n2026-02-01 jordan-401k <- bluefin 10_000 USD #pre-tax-deferral\n";
    let law = "law probe-law\n  each year closing 04-15\n  count filers-total(min(tally(elective-deferrals), 15_000 USD)) as capped\n  count 1 USD * filers(tally(elective-deferrals) > 15_000 USD) as over\n  count 1 USD * filers(self.born < 1988-01-01) as older\n";
    let book = inline(&[("book.ax", &format!("{FAMILY}{law}")), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "capped"), "25000.00");
    assert_eq!(tally(&book, &outcome, 2026, "over"), "1.00");
    assert_eq!(tally(&book, &outcome, 2026, "older"), "1.00", "a condition on the person is still read as `self`: Jordan, born 1987");
}

#[test]
fn a_joint_return_is_figured_on_the_joint_brackets_from_both_members_pay() {
    let journal = "2026-02-01 joint-checking <- acme 50_000 USD #wages\n2026-02-01 joint-checking <- bluefin 50_000 USD #wages\n";
    let book = inline(&[("book.ax", FAMILY), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "100000.00");
    assert_eq!(tally(&book, &outcome, 2026, "deductions"), "32200.00", "the joint standard deduction");
    assert_eq!(tally(&book, &outcome, 2026, "taxable-income"), "67800.00");
    assert_eq!(tally(&book, &outcome, 2026, "income-tax"), "7640.00", "10% to 24,800 and 12% above it");
    assert_eq!(outcome.owing(2026, "federal-income-tax"), Some(usd(&book, "7640")));
}

/// A system the project writes, so that its laws can be told from `us`'s by the days they govern.
const TOY: &str = "system toy\n\nuse std\n\nlaw count-toy-pay\n  on in\n  when purpose is #wages\n  count amount as toy-pay\n\n\
    law close-toy\n  each year closing 04-15\n  count tally(toy-pay) as toy-closed\n";

fn lived(lives: &str) -> axiom_model::Book {
    let book = format!("base USD\nuse std\nuse us\nuse toy\n\nentity me : person\n  born 1990-01-01\n  filing single\n{lives}  checking : deposit\nentity acme : employer\n");
    let journal = "2026-03-01 checking <- acme 1_000 USD #wages\n2026-08-01 checking <- acme 2_000 USD #wages\n";
    inline(&[("toy.ax", TOY), ("book.ax", &book), ("journal.ax", journal)])
}

#[test]
fn a_system_governs_on_the_days_its_residence_covers() {
    let book = lived("  lives toy until 2026-06-30\n  lives us from 2026-07-01\n");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "toy-pay"), "1000.00", "the March pay, under the first residence");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "2000.00", "the August pay, under the second");
    assert_eq!(tally(&book, &outcome, 2026, "toy-closed"), "1000.00", "a residence that touched the year files for it");
}

#[test]
fn a_system_whose_residence_ended_before_the_year_does_not_file_for_it() {
    let book = lived("  lives toy until 2025-12-31\n  lives us from 2026-01-01\n");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "toy-pay"), "none");
    assert_eq!(tally(&book, &outcome, 2026, "toy-closed"), "none");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "3000.00");
}

#[test]
fn residences_that_overlap_govern_each_day_once() {
    let book = lived("  lives us\n  lives toy from 2026-07-01\n");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "3000.00", "`us` is named once by each residence and counts each paycheck once");
    assert_eq!(tally(&book, &outcome, 2026, "toy-pay"), "2000.00");
}
