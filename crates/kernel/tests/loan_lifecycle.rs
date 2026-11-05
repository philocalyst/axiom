use axiom_kernel::*;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn snapshot(lines: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", lines)], day(at))
}
fn balance(s: &Snapshot, name: &str) -> Money {
    s.run().balance(
        if name == "loan" {
            s.book()
                .names()
                .get_in(Namespace::Contract, "home-loan")
                .unwrap()
        } else {
            s.book().names().get(name).unwrap()
        },
        s.book().base(),
        s.at(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:#?}", s.run().diagnostics);
}
const LOAN: &str = "account checking : bank\ncontract home-loan with lender\n  loan 300 USD on 2026-01-15 at 0% over 3m\n  monthly on 1 from checking\n  from 2026-02-01\n";
#[test]
fn funding_is_a_balanced_start_not_a_scheduled_installment() {
    let s = snapshot(&format!("{LOAN}2026-01-15 home-loan\n"), "2026-01-15");
    clean(&s);
    assert_eq!(balance(&s, "checking"), money("300"));
    assert_eq!(balance(&s, "loan"), money("-300"));
    assert!(s.run().kept.is_empty());
    assert_eq!(
        s.run().loans[&s
            .book()
            .names()
            .get_in(Namespace::Contract, "home-loan")
            .unwrap()]
            .payments,
        0
    );
    assert_eq!(s.run().postings.len(), 1);
    assert_eq!(
        s.run().postings[0].from.label(),
        s.book()
            .names()
            .get_in(Namespace::Contract, "home-loan")
            .unwrap()
    );
}
#[test]
fn funding_laws_see_the_whole_balanced_start() {
    // The identical fixture checks cleanly in the reference. Debt fields use
    // positive amounts owed; the retained inventory balance remains negative.
    let source = include_str!("fixtures/loan-funding.ax");
    let s = snapshot(source, "2026-01-01");
    clean(&s);
    assert_eq!(balance(&s, "checking"), money("300"));
    assert_eq!(balance(&s, "loan"), money("-300"));
    assert_eq!(s.run().net_worth(s.book(), s.at()), Ok(Money::ZERO));
}
#[test]
fn a_reconstructed_opening_is_invisible_to_earlier_laws() {
    let s = snapshot(
        &format!(
            "{LOAN}law early\n  by 2026-01-10\n  count me.balance as observed\n  require me.balance == 0 USD \"future debt leaked\"\nopening 2026-02-01\n  checking 1000 USD\n"
        ),
        "2026-02-01",
    );
    clean(&s);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::ZERO)
    );
    assert_eq!(balance(&s, "loan"), money("-300"));
    assert_eq!(
        s.run().balance(
            s.book()
                .names()
                .get_in(Namespace::Contract, "home-loan")
                .unwrap(),
            s.book().base(),
            day("2026-01-14")
        ),
        Money::ZERO
    );
    assert_eq!(balance(&s, "checking"), money("1000"));
    assert!(s.run().postings.is_empty());
    assert!(s.run().kept.is_empty());
}
#[test]
fn loans_begun_during_the_journal_need_a_written_start() {
    for first in ["2026-01-01", "2026-01-15"] {
        let s = snapshot(
            &format!("{LOAN}opening {first}\n  checking 1000 USD\n"),
            "2026-02-01",
        );
        clean(&s);
        assert_eq!(balance(&s, "loan"), Money::ZERO, "first fact {first}");
        assert!(s.run().loans.is_empty());
    }
}
#[test]
fn written_debt_opening_replaces_reconstruction_and_does_not_advance_cash() {
    let s = snapshot(
        &format!(
            "{LOAN}opening 2026-02-01\n  checking 1000 USD\n  home-loan 280 USD\n2026-02-01 home-loan\n2026-02-01 home-loan = 180 USD\n"
        ),
        "2026-02-01",
    );
    // The written opening controls posted debt. It does not rewrite the
    // independent schedule: its 200 USD disagrees with the 180 USD statement.
    let errors: Vec<_> = s
        .run()
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == Severity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, Code::LoanBalance);
    assert!(errors[0].message.contains("owes 200 USD"));
    assert_eq!(balance(&s, "loan"), money("-180"));
    assert_eq!(balance(&s, "checking"), money("900"));
    assert_eq!(s.run().kept.len(), 1);
    assert!(
        s.run().postings.iter().all(
            |post| post.to != ledger::Place::Account(s.book().names().get("checking").unwrap())
        )
    );
}
#[test]
fn reference_opening_fixture_keeps_its_twelfth_payment() {
    let s = snapshot(
        "account checking : bank\ncontract home-loan with lender\n  loan 120000 USD on 2025-01-15 at 6% over 3y\n  monthly on 1 from checking\n  from 2025-02-01\nopening 2026-01-01\n  checking 900000 USD\n2026-01-01 home-loan\n",
        "2026-01-15",
    );
    clean(&s);
    assert_eq!(balance(&s, "loan"), money("-82368.77"));
    assert_eq!(balance(&s, "checking"), money("896349.37"));
    let purposed = |name: &str| {
        s.run()
            .postings
            .iter()
            .filter(|post| s.book().text(post.attribution.purpose) == name)
            .map(|post| post.known_amount().value)
            .sum::<Money>()
    };
    assert_eq!(purposed("interest"), money("427.96"));
    assert_eq!(purposed("principal"), money("3222.67"));
}
#[test]
fn unpriced_funding_keeps_balanced_native_cash_and_debt() {
    let s = snapshot(
        "account checking : bank\ncontract home-loan with lender\n  loan 300 EUR on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n2026-01-01 home-loan\n",
        "2026-01-01",
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::MissingPrice)
    );
    let eur = s.book().names().get("EUR").unwrap();
    let loan = s
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    assert_eq!(
        s.run()
            .balance(s.book().names().get("checking").unwrap(), eur, s.at()),
        money("300")
    );
    assert_eq!(s.run().balance(loan, eur, s.at()), money("-300"));
    assert_eq!(s.run().loans.len(), 1);
    assert_eq!(s.run().postings.len(), 1);
    assert!(s.run().kept.is_empty());
}
#[test]
fn a_loan_only_book_opens_debt_without_funding_cash_or_keeping_a_payment() {
    let s = snapshot(LOAN, "2026-01-15");
    clean(&s);
    assert_eq!(balance(&s, "loan"), money("-300"));
    assert_eq!(balance(&s, "checking"), Money::ZERO);
    assert!(s.run().kept.is_empty());
    assert!(s.run().postings.is_empty());
}

#[test]
fn a_loan_only_book_observes_installments_since_its_debt_opened() {
    let s = snapshot(LOAN, "2026-06-30");
    clean(&s);
    assert_eq!(balance(&s, "loan"), money("-300"));
    assert_eq!(balance(&s, "checking"), Money::ZERO);
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Missed)
            .count(),
        1
    );
    assert!(s.run().kept.is_empty());
}

#[test]
fn invalid_or_duplicate_funding_never_becomes_an_installment_or_a_reconstruction() {
    let invalid = snapshot(
        &format!("{LOAN}2026-01-15 home-loan 10 USD\n"),
        "2026-01-15",
    );
    assert!(
        invalid
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::InvalidAmount)
    );
    assert_eq!(balance(&invalid, "checking"), Money::ZERO);
    assert_eq!(balance(&invalid, "loan"), Money::ZERO);
    assert!(invalid.run().loans.is_empty());
    assert!(invalid.run().kept.is_empty());
    let duplicate = snapshot(
        &format!("{LOAN}2026-01-15 home-loan\n2026-01-15 home-loan\n"),
        "2026-01-15",
    );
    assert_eq!(
        duplicate
            .run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Duplicate)
            .count(),
        1
    );
    assert_eq!(balance(&duplicate, "checking"), money("300"));
    assert_eq!(balance(&duplicate, "loan"), money("-300"));
    assert_eq!(duplicate.run().postings.len(), 1);
    assert!(duplicate.run().kept.is_empty());
}
