//! The laws judged on a day rather than on a flow: `always`, `on spend`, `by`, `each month` and `each year`, and laws
//! written under a place.


use axiom_laws::Owner;
use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

const HEAD: &str = "base USD\nuse std\nuse us\nuse us/ira\n\n";

/// A book of the head, a resident named `me` born in `born`, and the accounts and parties `rest` declares.
fn book(born: &str, rest: &str, journal: &str) -> axiom_model::Book {
    let accounts = format!("{HEAD}entity me : person\n  born {born}\n  filing single\n  lives us\n{rest}\nentity acme : employer\nentity landlord : landlord\nentity theater\nentity state-u #education\n");
    inline(&[("book.ax", &accounts), ("journal.ax", journal)])
}

fn broken(outcome: &axiom_laws::Outcome, code: Code) -> Vec<&axiom_syntax::Diagnostic> {
    outcome.diagnostics.iter().filter(|d| d.code == code).collect()
}

#[test]
fn a_balance_below_zero_is_warned_once_for_each_time_it_breaks() {
    let journal = "opening 2026-01-01\n  checking 100 USD\n\
        2026-02-01 checking -> landlord 150 USD #rent\n\
        2026-02-05 checking <- acme 100 USD #wages\n\
        2026-03-01 checking -> landlord 200 USD #rent\n\
        2026-03-02 checking -> landlord 10 USD #rent\n";
    let book = book("1988-04-12", "  checking : deposit\n", journal);
    let (_, outcome) = run(&book, "2026-12-31");
    let warned = broken(&outcome, Code::Warn);
    assert_eq!(warned.len(), 2, "the second payment of March is the same overdraft: {:?}", warned.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert!(warned.iter().all(|d| d.severity == Severity::Warning));
    assert_eq!(warned[0].message, "bank balance below zero: -50.00 USD");
    assert_eq!(warned[1].message, "bank balance below zero: -150.00 USD");
    let primary = warned[1].primary().unwrap();
    assert!(book.text(axiom_model::At { file: primary.file, span: primary.span }).starts_with("2026-03-01"), "the payment that overdrew it");
    assert!(primary.text.contains("checking stood at -150.00 USD on 2026-03-01"), "{}", primary.text);
}

#[test]
fn a_law_written_under_a_place_governs_that_place_alone() {
    let rest = "  checking : deposit\n    law high-water\n      always\n      let v = value(balance, USD)\n      count max(v - value(tally(peak), USD), empty) as peak\n  savings : deposit\n";
    let journal = "opening 2026-01-01\n  checking 1_000 USD\n  savings 9_000 USD\n\
        2026-01-05 checking <- acme 500 USD #wages\n\
        2026-01-10 checking -> landlord 700 USD #rent\n";
    let book = book("1988-04-12", rest, journal);
    let (laws, outcome) = run(&book, "2026-12-31");
    let checking = book.place("checking").unwrap();
    assert!(laws.laws.iter().any(|l| l.name == "high-water" && l.owner == Owner::Place(checking)));
    assert_eq!(tally(&book, &outcome, 2026, "peak"), "1500.00", "the highest checking held, and savings is no business of the law");
    assert_eq!(outcome.why(2026, "peak").count(), 2, "counted when it opened and when it rose");
}

#[test]
fn a_law_of_gains_tells_what_an_account_paid_for_from_what_it_gave_up() {
    let rest = "  checking : deposit
  college : plan
kind plan : asset
  basis cost
  select prorata
  pays education
  law paid-for
    on gain
    when taking is paid
    count gain as paid-earnings
  law given-up
    on gain
    when taking is withdrawn
    count gain as given-up-earnings
";
    let journal = "opening 2026-01-01\n  college 1_500 USD basis 1_000 USD since 2024-01-01\n\
        2026-02-03 college -> state-u 300 USD #education\n\
        2026-02-04 college -> checking 600 USD\n";
    let book = book("1988-04-12", rest, journal);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "paid-earnings"), "100.00", "the tuition's fifth of the 500.00 earned");
    assert_eq!(tally(&book, &outcome, 2026, "given-up-earnings"), "200.00", "half of the 400.00 earned that is left");
}

#[test]
fn a_loan_still_owed_at_its_maturity_is_said_on_that_day_and_not_before() {
    let rest = "  checking : deposit\n  student-loan : loan\n    maturity 2026-06-30\n";
    let journal = "2026-01-10 checking <- student-loan 1_000 USD\n2026-05-01 checking -> student-loan 400 USD\n";
    let book = book("1988-04-12", rest, journal);
    let (_, late) = run(&book, "2026-12-31");
    let owed = broken(&late, Code::Require);
    assert_eq!(owed.len(), 1, "{:?}", late.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert_eq!(owed[0].message, "balance still owed at maturity: 600.00 USD");
    assert!(owed[0].primary().unwrap().text.contains("checked for student-loan on 2026-06-30"), "{:?}", owed[0].labels);
    let (_, early) = run(&book, "2026-06-29");
    assert!(broken(&early, Code::Require).is_empty(), "the maturity has not come");
    let journal = "2026-01-10 checking <- student-loan 1_000 USD\n2026-05-01 checking -> student-loan 1_000 USD\n";
    let (_, paid) = run(&self::book("1988-04-12", rest, journal), "2026-12-31");
    assert!(broken(&paid, Code::Require).is_empty(), "a loan paid off owes nothing at maturity");
}

const GRANT: &str = "  checking : deposit\nentity scholarship : grant\n  grant-purpose education\n  until 2026-12-31\n";

#[test]
fn spending_takes_the_money_a_grant_allows_first_then_the_owners_own() {
    let journal = "opening 2026-01-01\n  checking 1_000 USD\n\
        2026-02-01 checking <- scholarship 1_200 USD\n\
        2026-03-01 checking -> theater 300 USD #fun\n\
        2026-03-05 checking -> state-u 400 USD #education\n";
    let book = book("1988-04-12", GRANT, journal);
    let (_, outcome) = run(&book, "2026-12-31");
    assert!(broken(&outcome, Code::Require).iter().all(|d| d.message.starts_with("grant money left unspent")), "the theatre was paid from the owner's own money");
    let deadline = broken(&outcome, Code::Require);
    assert_eq!(deadline.len(), 1);
    assert_eq!(deadline[0].message, "grant money left unspent at the deadline: 800.00 USD", "1,200 less the 400 of tuition");
    let (_, before) = run(&book, "2026-12-30");
    assert!(broken(&before, Code::Require).is_empty(), "the deadline has not come");
}

#[test]
fn money_of_a_grant_spent_outside_its_purpose_is_said_when_nothing_else_could_pay() {
    let journal = "opening 2026-01-01\n  checking 100 USD\n\
        2026-02-01 checking <- scholarship 1_200 USD\n\
        2026-03-01 checking -> theater 400 USD #fun\n\
        2026-04-05 checking -> state-u 900 USD #education\n";
    let book = book("1988-04-12", GRANT, journal);
    let (_, outcome) = run(&book, "2026-12-31");
    let said = broken(&outcome, Code::Require);
    assert_eq!(said.len(), 1, "{:?}", said.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert_eq!(said[0].message, "grant money spent outside its purpose on 2026-03-01");
    let primary = said[0].primary().unwrap();
    assert!(book.text(axiom_model::At { file: primary.file, span: primary.span }).starts_with("2026-03-01 checking -> theater"));
    assert!(primary.text.contains("this spent scholarship's money on #fun"), "{}", primary.text);
}

#[test]
fn a_law_set_for_a_day_runs_on_it_over_what_was_counted_by_then() {
    let law = "law month-end\n  each month\n  count 1 USD as months\n\
        law year-end\n  each year\n  count value(tally(wages), USD) as wages-at-year-end\n\
        law midyear\n  by 2026-06-30\n  count 5 USD as midyear-ran\n";
    let rest = format!("  checking : deposit\n{law}");
    let journal = "2026-03-01 checking <- acme 1_000 USD #wages\n2026-09-01 checking <- acme 2_000 USD #wages\n";
    let book = book("1988-04-12", &rest, journal);
    let (_, full) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &full, 2026, "months"), "10.00", "March to December");
    assert_eq!(tally(&book, &full, 2026, "wages-at-year-end"), "3000.00");
    assert_eq!(tally(&book, &full, 2026, "midyear-ran"), "5.00");
    let (_, part) = run(&book, "2026-06-15");
    assert_eq!(tally(&book, &part, 2026, "months"), "3.00", "the end of June has not come");
    assert_eq!(tally(&book, &part, 2026, "midyear-ran"), "none");
    assert_eq!(tally(&book, &part, 2026, "wages-at-year-end"), "none", "nor the end of the year");
}

#[test]
fn a_required_distribution_is_asked_for_when_the_return_closes() {
    // Born 1950, so 76 in 2026: the divisor is 23.7 (Treas. Reg. §1.401(a)(9)-9(c)) and 100,000 / 23.7 = 4,219.41.
    let rest = "  checking : deposit\n  ira : traditional-ira\n";
    let journal = "opening 2025-12-31\n  ira 100_000 USD\n";
    let (_, missed) = run(&book("1950-04-12", rest, journal), "2027-04-16");
    let warned = broken(&missed, Code::Warn);
    assert_eq!(warned.len(), 1);
    assert!(warned[0].message.starts_with("no required minimum distribution taken for the year: 4_219.41 USD"), "{}", warned[0].message);
    let taken = format!("{journal}2026-05-01 ira -> checking 5_000 USD\n");
    let (_, outcome) = run(&book("1950-04-12", rest, &taken), "2027-04-16");
    assert!(broken(&outcome, Code::Warn).is_empty(), "5,000 USD came out of the account this year, more than 4,219.41");
    let (_, young) = run(&book("1980-04-12", rest, journal), "2027-04-16");
    assert!(broken(&young, Code::Warn).is_empty(), "the owner is not yet 73");
}

#[test]
fn a_minimum_not_reached_by_its_day_is_short_by_what_is_missing() {
    let law = "law first-installment\n  by 2026-04-15\n  warn value(tally(payments), USD) >= 2_300 USD \"estimated tax: first installment short\"\n";
    let rest = format!("  checking : deposit\n{law}");
    let journal = "opening 2026-01-01\n  checking 5_000 USD\n2026-03-01 checking -> irs 1_000 USD\n2026-04-20 checking -> irs 2_000 USD\n";
    let book = book("1988-04-12", &rest, journal);
    let (_, outcome) = run(&book, "2026-12-31");
    let said = broken(&outcome, Code::Warn);
    assert_eq!(said.len(), 1, "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert_eq!(said[0].message, "estimated tax: first installment short: 1_000.00 USD against a minimum of 2_300.00 USD in 2026, short by 1_300.00 USD");
    let reading = outcome.readings.iter().find(|r| r.year == 2026).unwrap();
    assert!(reading.floor && reading.room() == usd(&book, "-1300"), "{reading:?}");
    let table = axiom_laws::limits_report(&book, &outcome, 2026);
    assert!(table.contains("first-installment") && table.contains("-1_300.00 USD") && table.contains("a limit crossed"), "{table}");
}

#[test]
fn a_law_written_under_an_entity_watches_that_entitys_own_place() {
    let rest = "  law own-pay\n    on in\n    when purpose is #wages\n    count amount as own-pay\n  checking : deposit\n";
    let journal = "2026-02-01 me <- acme 1_000 USD #wages\n2026-02-02 checking <- acme 500 USD #wages\n";
    let book = book("1988-04-12", rest, journal);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(outcome.tally(2026, "own-pay"), Some(usd(&book, "1000")), "only the pay that arrived at `me` itself");
}
