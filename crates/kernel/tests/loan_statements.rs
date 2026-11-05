//! Ports of v5 engine loan_tests and model/tests/loans.rs cause controls.
//! Expected cents come from the reference's 120,000 USD, 6%, 36-payment loan.
use axiom_kernel::*;

const BOOK: &str = "use std\nbase USD\nentity bank\naccount checking\nasset condo : property\nopening 2026-01-01\n  checking 900_000 USD\ncontract home-loan with bank\n  loan 120_000 USD on 2026-01-15 at 6% over 3y for condo\n  monthly on 1 from checking\n  from 2026-02-01\n2026-01-15 home-loan\n";

fn snapshot(lines: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", format!("{BOOK}{lines}"))],
        "2026-04-01".parse().unwrap(),
    )
}
fn loans(s: &Snapshot) -> Vec<&Diagnostic> {
    s.run()
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::LoanBalance)
        .collect()
}
fn loan_balance(s: &Snapshot) -> Money {
    let name = s
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    s.run().balance(name, s.book().base(), s.at())
}

#[test]
fn a_statement_matching_posted_debt_still_reports_the_missing_scheduled_payment() {
    let s = snapshot("2026-02-01 home-loan\n2026-03-31 home-loan = 116_949.37 USD\n");
    let ds = loans(&s);
    assert_eq!(ds.len(), 1, "{:?}", s.run().diagnostics);
    assert!(ds[0].message.contains("113883.49 USD"));
    assert!(
        ds[0]
            .message
            .contains("a payment was missed: 2026-03-01 (3065.88 USD)")
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .all(|d| d.code != Code::Assertion)
    );
    assert_eq!(loan_balance(&s), -scalar::decimal("116949.37").unwrap());
    assert_eq!(ds[0].fixes.len(), 2);
    assert_eq!(ds[0].fixes[0].edits[0].edit.text, "2026-03-01 home-loan\n");
    let source = s.book().sources()[0].text();
    let fixed = axiom_syntax::apply(source, &[ds[0].fixes[0].edits[0].edit.clone()]).unwrap();
    // The lender statement must also change when its omitted payment is written.
    let fixed = fixed.replace("116_949.37 USD", "113_883.49 USD");
    let repaired = Snapshot::new(vec![Source::new("axiom.ax", fixed)], s.at());
    assert!(
        !repaired.run().has_errors(),
        "{:?}",
        repaired.run().diagnostics
    );
}

#[test]
fn an_unwritten_prepayment_has_one_specific_diagnostic_and_an_executable_fix() {
    let lines = "2026-02-01 home-loan\n2026-02-28 home-loan = 115_000 USD\n";
    let s = snapshot(lines);
    let ds = loans(&s);
    assert_eq!(ds.len(), 1);
    assert!(
        ds[0]
            .message
            .contains("a prepayment nobody wrote: 1949.37 USD")
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .all(|d| d.code != Code::Assertion)
    );
    assert_eq!(loan_balance(&s), -scalar::decimal("116949.37").unwrap());
    assert_eq!(
        ds[0].fixes[0].edits[0].edit.text,
        "2026-02-28 checking -> home-loan 1949.37 USD\n"
    );
    let fixed = axiom_syntax::apply(
        s.book().sources()[0].text(),
        &[ds[0].fixes[0].edits[0].edit.clone()],
    )
    .unwrap();
    let repaired = Snapshot::new(vec![Source::new("axiom.ax", fixed)], s.at());
    assert!(
        !repaired.run().has_errors(),
        "{:?}",
        repaired.run().diagnostics
    );
    assert_eq!(loan_balance(&repaired), -Money::from(115000));
}

#[test]
fn matching_accepted_foreign_and_pre_origination_statements_are_not_schedule_disagreements() {
    for lines in [
        "2026-02-01 home-loan\n2026-03-01 home-loan\n2026-03-31 home-loan = 113_883.49 USD\n",
        "2026-02-01 home-loan\n2026-02-28 home-loan = 115_000 USD !\n",
        "2026-02-01 home-loan\n2026-02-28 home-loan = 115_000 USD via checking\n",
        "2026-02-28 home-loan = 1_000 EUR\n",
        "2026-01-14 home-loan = 1 USD\n",
    ] {
        let s = snapshot(lines);
        assert!(loans(&s).is_empty(), "{lines}: {:?}", s.run().diagnostics);
    }
}

#[test]
fn exact_short_extra_and_unknown_causes_preserve_the_original_reference_numbers() {
    for (lines, cause) in [
        (
            "2026-02-01 home-loan 2_000 USD\n2026-02-02 home-loan = 118_600 USD\n",
            "a payment was short: 2026-02-01 (1650.63 USD)",
        ),
        (
            "2026-02-01 home-loan 2_000 USD\n2026-03-01 home-loan 4_650.63 USD\n2026-03-02 home-loan = 113_883.49 USD\n",
            "an extra was counted as principal: 2026-03-01 (1000.00 USD)",
        ),
        (
            "2026-02-01 home-loan 2_000 USD\n2026-03-01 home-loan 4_650.63 USD\n2026-03-02 home-loan = 115_534.12 USD\n",
            "no cause explains it",
        ),
        (
            "2026-02-01 home-loan\n2026-02-02 home-loan = 116_949.38 USD\n",
            "no cause explains it",
        ),
    ] {
        let s = snapshot(lines);
        let ds = loans(&s);
        assert_eq!(ds.len(), 1, "{lines}: {:?}", s.run().diagnostics);
        assert!(ds[0].message.contains(cause), "{}", ds[0].message);
    }
}

#[test]
fn two_exact_causes_are_reported_as_ambiguous_without_a_speculative_fix() {
    // 3,081.29 of excess principal makes the next principal exactly 3,081.29.
    let s = snapshot("2026-02-01 home-loan 6_731.92 USD\n2026-03-02 home-loan = 113_868.08 USD\n");
    let ds = loans(&s);
    assert_eq!(ds.len(), 1);
    assert!(
        ds[0].message.contains("no cause is named"),
        "{}",
        ds[0].message
    );
    assert!(
        ds[0]
            .message
            .contains("a payment was missed and an extra was counted as principal")
    );
    assert!(ds[0].fixes.is_empty());
}

#[test]
fn posted_and_scheduled_disagreements_are_both_kept_when_their_gaps_differ() {
    let s = snapshot("2026-02-01 home-loan\n2026-03-31 home-loan = 115_000 USD\n");
    assert_eq!(loans(&s).len(), 1);
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Assertion)
            .count(),
        1
    );
}

#[test]
fn cause_matching_does_not_count_payments_before_the_books_first_observation() {
    let source = BOOK
        .replace("2026-01-15", "2025-01-15")
        .replace("from 2026-02-01", "from 2025-02-01")
        .replace("2025-01-15 home-loan\n", "");
    let initial = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            format!("{source}2026-01-01 home-loan\n2026-03-01 home-loan\n"),
        )],
        "2026-03-02".parse().unwrap(),
    );
    let name = initial
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    let schedule = initial.book().loan_schedule(name).unwrap();
    let feb = schedule
        .payment("2026-02-01".parse().unwrap())
        .unwrap()
        .principal;
    let owed = schedule
        .entries()
        .iter()
        .take_while(|e| e.day <= initial.at())
        .last()
        .unwrap()
        .remaining;
    let stated = owed + feb;
    let s = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            format!(
                "{source}2026-01-01 home-loan\n2026-03-01 home-loan\n2026-03-02 home-loan = {stated} USD\n"
            ),
        )],
        initial.at(),
    );
    let ds = loans(&s);
    assert_eq!(ds.len(), 1);
    assert!(
        ds[0].message.contains("a payment was missed: 2026-02-01"),
        "{}",
        ds[0].message
    );
    assert!(!ds[0].message.contains("2025-12-01"));
}

#[test]
fn historical_views_keep_statement_diagnostics_and_fixes_on_the_authored_source() {
    let terms = BOOK.strip_suffix("2026-01-15 home-loan\n").unwrap();
    let journal =
        "2026-01-15 home-loan\n2026-02-01 home-loan\n2026-02-28 home-loan = 115_000 USD\n";
    let s = Snapshot::new(
        vec![
            Source::new("terms.ax", terms),
            Source::new("journal.ax", journal),
        ],
        "2026-04-01".parse().unwrap(),
    );
    let early = s.on("2026-02-27".parse().unwrap());
    assert!(loans(&early).is_empty());
    let ds = loans(&s);
    assert_eq!(ds.len(), 1);
    let diagnostic = ds[0];
    let journal_file = s
        .book()
        .sources()
        .iter()
        .position(|s| s.path() == "journal.ax")
        .unwrap() as u32;
    let terms_file = s
        .book()
        .sources()
        .iter()
        .position(|s| s.path() == "terms.ax")
        .unwrap() as u32;
    assert_eq!(diagnostic.location.file, journal_file);
    assert!(journal[diagnostic.location.span.range()].starts_with("2026-02-28 home-loan ="));
    assert_eq!(diagnostic.related.len(), 1);
    assert_eq!(diagnostic.related[0].file, terms_file);
    assert!(terms[diagnostic.related[0].span.range()].starts_with("contract home-loan"));
    let edit = &diagnostic.fixes[0].edits[0];
    assert_eq!(edit.file, journal_file);
    assert_eq!(edit.edit.span.start, diagnostic.location.span.start);
    assert_eq!(edit.edit.span.start, edit.edit.span.end);
    let again = s.on(s.at());
    assert_eq!(loans(&again), ds);
    assert!(loans(&early).is_empty());
}
