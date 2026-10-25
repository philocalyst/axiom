//! Storage/order boundaries, with exact financial outputs also compared against
//! the previous correct schedule implementation by the isolated review driver.
use axiom_kernel::{ledger::LoanEntryKind, *};
fn snapshot(case: &str) -> Snapshot {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/loan-layout")
        .join(format!("{case}.ax"));
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            std::fs::read_to_string(path).unwrap(),
        )],
        "2026-06-30".parse().unwrap(),
    )
}
fn symbol(snapshot: &Snapshot, name: &str) -> Sym {
    snapshot
        .book()
        .names()
        .get_in(Namespace::Contract, name)
        .unwrap()
}
fn decimal(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
#[test]
fn same_day_rate_written_excess_and_authored_principal_keep_their_order() {
    let snapshot = snapshot("same-day");
    assert!(snapshot.book().diagnostics().is_empty());
    let loan = symbol(&snapshot, "home-loan");
    let rows = snapshot.book().loan_schedule(loan).unwrap().entries();
    assert!(matches!(rows[0].kind, LoanEntryKind::Rate));
    assert!(matches!(rows[1].kind, LoanEntryKind::Pay(0)));
    assert!(
        rows[2..5]
            .iter()
            .all(|e| matches!(e.kind, LoanEntryKind::Prepay))
    );
    assert_eq!(rows[1].interest, decimal("3"));
    assert_eq!(rows[1].principal, decimal("99.01"));
    assert_eq!(rows[2].principal, decimal("47.99"));
    assert_eq!(rows[3].principal, decimal("20"));
    assert_eq!(rows[4].principal, decimal("10"));
    // Keep a row borrowed from a temporary view and temporary Book getter.
    let payment = snapshot
        .book()
        .loan_schedule(loan)
        .unwrap()
        .payment("2026-03-01".parse().unwrap())
        .unwrap();
    assert_eq!(payment.remaining, decimal("22.22"));
}
#[test]
fn first_qualifying_written_amount_uses_resolved_due_day() {
    let snapshot = snapshot("early-late-written");
    assert!(snapshot.book().diagnostics().is_empty());
    let rows = snapshot
        .book()
        .loan_schedule(symbol(&snapshot, "home-loan"))
        .unwrap()
        .entries();
    assert_eq!(rows[1].principal, Money::from(50));
    assert!(matches!(rows[1].kind, LoanEntryKind::Prepay));
    assert_eq!(rows[1].day, "2026-02-01".parse().unwrap());
}
#[test]
fn one_compound_routes_distinct_inputs_to_both_contracts() {
    let snapshot = snapshot("known-multi-compound");
    assert!(snapshot.book().diagnostics().is_empty());
    for (name, prepaid, payments) in [("home-loan", 100, 2), ("second", 50, 3)] {
        let schedule = snapshot
            .book()
            .loan_schedule(symbol(&snapshot, name))
            .unwrap();
        assert_eq!(schedule.entries()[0].principal, Money::from(prepaid));
        assert!(matches!(schedule.entries()[0].kind, LoanEntryKind::Prepay));
        assert_eq!(schedule.payments().count(), payments);
    }
}
#[test]
fn a_dynamic_compound_does_not_contribute_its_constant_looking_part() {
    let snapshot = snapshot("partially-dynamic-compound");
    assert!(snapshot.book().diagnostics().is_empty());
    let schedule = snapshot
        .book()
        .loan_schedule(symbol(&snapshot, "home-loan"))
        .unwrap();
    assert_eq!(schedule.entries().len(), 3);
    assert!(
        schedule
            .entries()
            .iter()
            .all(|e| matches!(e.kind, LoanEntryKind::Pay(_)))
    );
}
#[test]
fn principal_uses_arrived_unit_and_oriented_destination_without_self_transfers() {
    for (case, prepaid) in [
        ("cross-unit", 50),
        ("signed-and-self", 100),
        ("modes-and-unknown", 50),
    ] {
        let snapshot = snapshot(case);
        assert!(snapshot.book().diagnostics().is_empty());
        let rows = snapshot
            .book()
            .loan_schedule(symbol(&snapshot, "home-loan"))
            .unwrap()
            .entries();
        let prepays: Vec<_> = rows
            .iter()
            .filter(|e| matches!(e.kind, LoanEntryKind::Prepay))
            .collect();
        assert_eq!(prepays.len(), 1, "{case}");
        assert_eq!(prepays[0].principal, Money::from(prepaid), "{case}");
    }
}
#[test]
fn failed_rows_are_discarded_without_corrupting_adjacent_contracts() {
    let snapshot = snapshot("interleaved-reprice-overflow");
    assert_eq!(snapshot.book().diagnostics().len(), 1);
    assert_eq!(snapshot.book().diagnostics()[0].code, Code::Overflow);
    assert!(
        snapshot
            .book()
            .loan_schedule(symbol(&snapshot, "fee"))
            .is_none()
    );
    assert!(
        snapshot
            .book()
            .loan_schedule(symbol(&snapshot, "failed"))
            .unwrap()
            .entries()
            .is_empty()
    );
    for (name, principal) in [("first", 300), ("last", 600)] {
        let schedule = snapshot
            .book()
            .loan_schedule(symbol(&snapshot, name))
            .unwrap();
        assert_eq!(schedule.payments().count(), 3);
        assert_eq!(
            schedule.payments().map(|p| p.principal).sum::<Money>(),
            Money::from(principal)
        );
    }
}
#[test]
fn a_duplicate_loan_cannot_turn_the_first_ordinary_contract_into_a_loan() {
    let snapshot = snapshot("duplicate-nonloan");
    assert_eq!(snapshot.book().diagnostics().len(), 1);
    assert_eq!(snapshot.book().diagnostics()[0].code, Code::Duplicate);
    assert!(
        snapshot
            .book()
            .loan_schedule(symbol(&snapshot, "home-loan"))
            .is_none()
    );
}

#[test]
fn an_out_of_capacity_scalar_rejects_the_change_and_preserves_the_prior_rate() {
    let snapshot = snapshot("interleaved-failed");
    assert_eq!(snapshot.book().diagnostics().len(), 1);
    let diagnostic = &snapshot.book().diagnostics()[0];
    assert_eq!(diagnostic.code, Code::Overflow);
    assert!(diagnostic.message.contains("exact scalar"));
    assert!(diagnostic.message.contains("64-bit"));
    let source = &snapshot.book().sources()[0];
    assert!(source.text()[diagnostic.location.span.range()].contains("now at"));
    for (name, principal) in [("first", 300), ("failed", 300), ("last", 600)] {
        let schedule = snapshot
            .book()
            .loan_schedule(symbol(&snapshot, name))
            .unwrap();
        assert_eq!(schedule.payments().count(), 3);
        assert_eq!(
            schedule.payments().map(|p| p.principal).sum::<Money>(),
            Money::from(principal)
        );
    }
}
