use axiom_kernel::*;

#[test]
fn outgoing_guards_and_checks_share_the_before_inventory_read() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            include_str!("fixtures/inventory-before/guard.ax"),
        )],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("observed").unwrap(), 2026),
        Some(Money::ONE)
    );
}

#[test]
fn purpose_flow_self_is_the_moving_owner_before_household_aggregation() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            include_str!("fixtures/inventory-before/purpose-flow-self.ax"),
        )],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("observed").unwrap(), 2026),
        Some(Money::ONE)
    );
}
fn check(source: &str, expected: &[(&str, i64)]) {
    let s = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-12-31".parse().unwrap(),
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    for &(line, amount) in expected {
        let line = s.book().names().get(line).unwrap();
        assert_eq!(
            s.run().counted(line, 2026),
            Some(Money::from(amount)),
            "{}",
            s.book().text(line)
        );
    }
}
#[test]
fn outgoing_cash_reads_inventory_before_relief() {
    check(
        include_str!("fixtures/inventory-before/account-rule.ax"),
        &[
            ("account-in-balance", 110),
            ("account-out-balance", 110),
            ("account-in-amount", 10),
            ("account-out-amount", 20),
        ],
    );
}
#[test]
fn outgoing_transfer_reads_both_ends_before_the_atomic_movement() {
    check(
        include_str!("fixtures/inventory-before/atomic-transfer.ax"),
        &[("out-source", 100), ("out-target", 50), ("out-basis", 100)],
    );
}
#[test]
fn outgoing_tracked_balance_and_basis_precede_hifo_relief() {
    check(
        include_str!("fixtures/inventory-before/tracked-basis.ax"),
        &[("out-value", 300), ("out-basis", 150)],
    );
}
#[test]
fn inventory_before_does_not_rewind_settled_claims() {
    check(
        include_str!("fixtures/inventory-before/claims-stay-current.ax"),
        &[("cash-before", 1000), ("unpaid-now", 60)],
    );
}
