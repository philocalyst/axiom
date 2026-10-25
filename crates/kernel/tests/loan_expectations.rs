//! Independent expected numbers from the executed archived reference audit.
use axiom_kernel::*;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn money(value: i64) -> Money {
    Money::new(value, 2)
}
fn book(name: &str) -> Snapshot {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/loan-reference")
        .join(format!("{name}.ax"));
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            std::fs::read_to_string(path).unwrap(),
        )],
        day("2026-06-30"),
    )
}
fn raw(snapshot: &Snapshot, name: &str) -> Money {
    let symbol = if name == "home-loan" {
        snapshot
            .book()
            .names()
            .get_in(Namespace::Contract, name)
            .unwrap()
    } else {
        snapshot.book().names().get(name).unwrap()
    };
    snapshot
        .run()
        .positions
        .iter()
        .filter(|p| p.key.place.label() == symbol)
        .map(|p| p.balance)
        .sum()
}
#[test]
fn reference_support_is_independent_of_observed_debt_and_includes_direct_prepayment() {
    for (case, cash, debt, payments, missed) in [
        ("unpaid", 130000, -30000, 3, 3),
        ("principal-payoff-before-first-due", 100000, 0, 0, 0),
        ("kept-then-principal-payoff", 100000, 0, 1, 0),
        ("full-payoff-after-missing-first-due", 100000, 0, 1, 1),
        ("payoff-on-due-day", 100000, 0, 1, 1),
        ("partial-prepayment-no-keeps", 120000, -20000, 2, 2),
        ("direct-overpayment", 90000, 10000, 0, 0),
        ("payoff-then-new-draw", 110000, -10000, 0, 0),
        ("payoff-then-authored-opening", 100000, -10000, 0, 0),
        ("kept-all", 100000, 0, 3, 0),
        ("zero-authored-opening", 100000, 0, 3, 3),
        ("positive-authored-opening", 100000, -30000, 3, 3),
    ] {
        let snapshot = book(case);
        assert!(
            !snapshot.run().has_errors(),
            "{case}: {:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(raw(&snapshot, "checking"), money(cash), "{case}");
        assert_eq!(raw(&snapshot, "home-loan"), money(debt), "{case}");
        let loan = snapshot
            .book()
            .names()
            .get_in(Namespace::Contract, "home-loan")
            .unwrap();
        assert_eq!(
            snapshot
                .book()
                .loan_schedule(loan)
                .unwrap()
                .payments()
                .count(),
            payments,
            "{case}"
        );
        let warnings: Vec<_> = snapshot
            .run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Missed)
            .collect();
        if missed == 0 {
            assert!(warnings.is_empty(), "{case}: {warnings:?}");
        } else {
            assert_eq!(warnings.len(), 1, "{case}");
            assert!(
                warnings[0]
                    .message
                    .contains(&format!("{missed} missed occurrences")),
                "{case}: {warnings:?}"
            );
        }
    }
}
#[test]
fn expected_amounts_do_not_recast_from_a_zero_observed_opening() {
    let snapshot = book("zero-authored-opening");
    let loan = snapshot
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    let steps: Vec<_> = snapshot
        .book()
        .loan_schedule(loan)
        .unwrap()
        .payments()
        .map(|p| (p.day, p.interest, p.principal, p.remaining))
        .collect();
    assert_eq!(
        steps,
        vec![
            (day("2026-02-01"), Money::ZERO, money(10000), money(20000)),
            (day("2026-03-01"), Money::ZERO, money(10000), money(10000)),
            (day("2026-04-01"), Money::ZERO, money(10000), Money::ZERO)
        ]
    );
}

#[test]
fn agenda_uses_the_same_finite_support_and_amounts_as_the_reference_plan() {
    for (case, rows) in [
        ("zero-authored-opening", 3),
        ("principal-payoff-before-first-due", 0),
    ] {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/loan-reference")
            .join(format!("{case}.ax"));
        let snapshot = Snapshot::new(
            vec![Source::new(
                "book.ax",
                std::fs::read_to_string(path).unwrap(),
            )],
            day("2026-01-15"),
        );
        let table = snapshot.query(&query::Query {
            view: query::View::Agenda,
            until: Some(day("2026-06-30")),
            ..Default::default()
        });
        assert_eq!(table.rows.len(), rows, "{case}");
        for row in &table.rows {
            let query::Cell::Amount { value, unit } = &table.cells[row.cells.start as usize + 2]
            else {
                panic!("expected agenda amount")
            };
            assert_eq!(*value, money(10000));
            assert_eq!(unit, "USD");
        }
    }
}

#[test]
fn literal_compound_principal_is_collected_through_the_shared_binder() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/loan-reference/principal-payoff-before-first-due.ax");
    let text = std::fs::read_to_string(path).unwrap().replace(
        "checking -> home-loan 300 USD",
        "checking 300 USD ->\n  home-loan 300 USD",
    );
    let snapshot = Snapshot::new(vec![Source::new("book.ax", text)], day("2026-06-30"));
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(raw(&snapshot, "home-loan"), Money::ZERO);
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .all(|d| d.code != Code::Missed)
    );
}

#[test]
fn completed_contract_principal_cannot_be_learned_as_a_second_payment_habit() {
    let snapshot = book("kept-all");
    assert!(
        forecast::streams(snapshot.book(), snapshot.run())
            .unwrap()
            .is_empty()
    );
}

#[test]
fn contract_report_reads_the_next_expected_amount_without_recasting_observed_debt() {
    use query::{Cell, Query, View};
    let source = Source::new(
        "book.ax",
        include_str!("fixtures/loan-reference/zero-authored-opening.ax"),
    );
    let early = Snapshot::new(vec![source.clone()], day("2026-01-15"));
    assert_eq!(raw(&early, "home-loan"), Money::ZERO);
    let table = early.query(&Query {
        view: View::Contracts,
        ..Query::default()
    });
    let row = table.row(0).unwrap();
    assert!(
        matches!(&row[2], Cell::Amount { value, unit } if *value == money(10000) && unit == "USD")
    );
    assert!(matches!(row[3], Cell::Date(due) if due == day("2026-02-01")));

    let late = Snapshot::new(vec![source], day("2026-05-01"));
    let table = late.query(&Query {
        view: View::Contracts,
        ..Query::default()
    });
    let row = table.row(0).unwrap();
    assert!(matches!(row[2], Cell::Empty));
    assert!(matches!(row[3], Cell::Empty));
}

#[test]
fn one_day_window_preserves_payment_before_prepayment_without_erasing_the_due() {
    let snapshot = book("payoff-on-due-day");
    let name = snapshot
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    let schedule = snapshot.book().loan_schedule(name).unwrap();
    let due = day("2026-02-01");
    let entries = schedule.entries_in(due..=due);
    assert_eq!(entries.len(), 2);
    assert!(matches!(entries[0].kind, ledger::LoanEntryKind::Pay(_)));
    assert!(matches!(entries[1].kind, ledger::LoanEntryKind::Prepay));
    assert_eq!(schedule.payment(due).unwrap().principal, money(10000));
}

#[test]
fn dated_rate_precedes_principal_prepayment_before_the_first_due() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/loan-reference/principal-payoff-before-first-due.ax");
    let text = std::fs::read_to_string(path).unwrap().replace(
        "2026-01-15 checking -> home-loan 300 USD",
        "2026-01-10 home-loan now at 12%\n2026-01-15 checking -> home-loan 100 USD",
    );
    let snapshot = Snapshot::new(vec![Source::new("book.ax", text)], day("2026-06-30"));
    let loan = snapshot
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    let steps: Vec<_> = snapshot
        .book()
        .loan_schedule(loan)
        .unwrap()
        .payments()
        .map(|p| (p.day, p.interest, p.principal, p.remaining))
        .collect();
    // Actual archived reference: principal100.01,99.99; interest2,1.
    assert_eq!(
        steps,
        vec![
            (day("2026-02-01"), money(200), money(10001), money(9999)),
            (day("2026-03-01"), money(100), money(9999), Money::ZERO)
        ]
    );
    assert_eq!(raw(&snapshot, "home-loan"), money(-20000));
}

#[test]
fn finite_payments_conserve_a_principal_smaller_than_the_normal_quantum_payment() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking : bank\ncontract home-loan with lender\n  loan 0.01 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n2026-01-01 home-loan\n2026-02-01 home-loan\n2026-03-01 home-loan\n2026-04-01 home-loan\n",
        )],
        day("2026-04-01"),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(raw(&snapshot, "home-loan"), Money::ZERO);
    assert_eq!(raw(&snapshot, "checking"), Money::ZERO);
    let loan = snapshot
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    assert_eq!(
        snapshot
            .book()
            .loan_schedule(loan)
            .unwrap()
            .payments()
            .map(|entry| entry.principal)
            .collect::<Vec<_>>(),
        vec![Money::ZERO, Money::ZERO, money(1)]
    );
}

#[test]
fn a_later_rate_change_preserves_a_prepayments_shortened_term() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/loan-reference/principal-payoff-before-first-due.ax");
    let text = std::fs::read_to_string(path).unwrap().replace(
        "2026-01-15 checking -> home-loan 300 USD",
        "2026-01-10 checking -> home-loan 100 USD\n2026-01-15 home-loan now at 12%",
    );
    let snapshot = Snapshot::new(vec![Source::new("book.ax", text)], day("2026-06-30"));
    let loan = snapshot
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    let steps: Vec<_> = snapshot
        .book()
        .loan_schedule(loan)
        .unwrap()
        .payments()
        .map(|p| (p.day, p.interest, p.principal, p.remaining))
        .collect();
    assert_eq!(
        steps,
        vec![
            (day("2026-02-01"), money(200), money(9950), money(10050)),
            (day("2026-03-01"), money(100), money(10050), Money::ZERO)
        ]
    );
}

#[test]
fn duplicate_contract_rows_do_not_replace_the_first_expected_loan_program() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking : bank\ncontract home-loan with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\ncontract home-loan with lender\n  loan 600 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n",
        )],
        day("2026-06-30"),
    );
    let name = snapshot
        .book()
        .names()
        .get_in(Namespace::Contract, "home-loan")
        .unwrap();
    assert!(
        snapshot
            .book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::Duplicate)
    );
    assert_eq!(
        snapshot
            .book()
            .loan_schedule(name)
            .unwrap()
            .payments()
            .map(|p| p.principal)
            .sum::<Money>(),
        Money::from(300)
    );
}
