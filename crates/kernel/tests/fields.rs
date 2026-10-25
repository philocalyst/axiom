use axiom_kernel::*;

fn snapshot(source: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", source)], at.parse().unwrap())
}

#[test]
fn fields_follow_aliases_and_chains_through_account_entity_unit_and_date_values() {
    // The identical fixture checks cleanly in the reference executable.
    let snapshot = snapshot(include_str!("fixtures/field-projections.ax"), "2026-02-03");
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(100)),
    );
}

#[test]
fn a_debt_invariant_reads_positive_owed_amount_while_inventory_remains_negative() {
    // Bare balance is an invariant input; the account's field has the same sign.
    let snapshot = snapshot(include_str!("fixtures/debt-fields.ax"), "2026-01-02");
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot.run().balance(
            snapshot.book().names().get("card").unwrap(),
            snapshot.book().base(),
            snapshot.at()
        ),
        Money::from(-80),
    );
}

#[test]
fn a_scalar_local_cannot_acquire_a_unit_by_shadowing_the_amount_input() {
    let snapshot = snapshot(
        "account checking : bank\nlaw inspect\n  on in\n  let amount = 1\n  count amount.unit as invalid\n2026-01-02 checking <- customer 100 USD\n",
        "2026-01-02",
    );
    assert_eq!(snapshot.run().diagnostics.len(), 1);
    assert!(
        snapshot.run().diagnostics[0]
            .message
            .contains("field is not available")
    );
}
