use axiom_kernel::*;

const SOURCE: &str = include_str!("fixtures/unit-selection/unit-lifo.ax");
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("unit-selection.ax", source)],
        "2026-01-31".parse().unwrap(),
    )
}
fn clean(snapshot: &Snapshot) {
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
}
fn sale(source: &str, basis: i64, gain: i64) {
    let snapshot = snapshot(source);
    clean(&snapshot);
    let run = snapshot.run();
    let posting = run.postings.last().unwrap();
    assert_eq!(posting.basis(run), Some(Money::from(basis)));
    assert_eq!(posting.gain(run), Some(Money::from(gain)));
    assert_eq!(run.realizations.len(), 1);
}

#[test]
fn commodity_lifo_inherits_through_the_unit_kind() {
    sale(SOURCE, 20, 10);
    sale(
        &SOURCE.replace(
            "commodity ABC : security\n  select lifo",
            "kind last-cost : security\n  select lifo\ncommodity ABC : last-cost",
        ),
        20,
        10,
    );
}

#[test]
fn commodity_hifo_ranks_cost_rather_than_acquisition_date() {
    sale(
        &SOURCE.replace("select lifo", "select hifo").replace(
            "2026-01-04 broker",
            "2026-01-04 checking -> broker 1 ABC @ 15 USD\n2026-01-05 broker",
        ),
        20,
        10,
    );
}

#[test]
fn account_policy_and_its_kind_override_the_commodity_policy() {
    sale(
        &SOURCE.replace(
            "account broker : asset",
            "account broker : asset\n  select fifo",
        ),
        10,
        20,
    );
    sale(
        &SOURCE.replace(
            "account broker : asset",
            "kind first-cost : asset\n  select fifo\naccount broker : first-cost",
        ),
        10,
        20,
    );
}

#[test]
fn explicit_flow_policy_precedes_both_account_and_commodity_policy() {
    sale(
        &SOURCE.replace("broker 1 ABC ->", "broker[fifo] 1 ABC ->"),
        10,
        20,
    );
    sale(
        &SOURCE
            .replace(
                "account broker : asset",
                "account broker : asset\n  select fifo",
            )
            .replace("broker 1 ABC ->", "broker[lifo] 1 ABC ->"),
        20,
        10,
    );
}

#[test]
fn absent_policy_and_invalid_account_policy_keep_the_native_fifo_default() {
    sale(&SOURCE.replace("  select lifo\n", ""), 10, 20);
    sale(
        &SOURCE.replace(
            "account broker : asset",
            "account broker : asset\n  select unrecognized",
        ),
        10,
        20,
    );
    let snapshot = snapshot(SOURCE);
    let book = snapshot.book();
    assert_eq!(
        book.relief(book.names().get("broker").unwrap()),
        Relief::Fifo
    );
    assert_eq!(book.relief(book.names().get("ABC").unwrap()), Relief::Lifo);
}

#[test]
fn claim_exact_default_precedes_unit_fifo_or_lifo() {
    for (policy, first, second, expected) in [("fifo", 5, 10, [5, 0]), ("lifo", 10, 5, [0, 5])] {
        let snapshot = snapshot(&format!(
            "base USD\ncommodity TOK : currency\n  select {policy}\naccount checking : bank\nentity client\n2026-01-01 TOK = 1 USD\n2026-01-02 client owes me {first} TOK ^first\n2026-01-03 client owes me {second} TOK ^second\n2026-01-04 checking <- client 10 TOK\n"
        ));
        clean(&snapshot);
        assert_eq!(
            snapshot
                .run()
                .claims
                .iter()
                .map(|claim| claim.remaining(snapshot.run()))
                .collect::<Vec<_>>(),
            expected.map(Money::from),
        );
    }
}

#[test]
fn inherited_hifo_rejects_unknown_basis_without_consuming_inventory() {
    let snapshot = snapshot(
        "base USD\ncommodity ABC : security\n  select hifo\naccount checking : bank\naccount broker : asset\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking ? USD -> broker 2 ABC\n2026-01-03 broker 1 ABC -> checking 30 USD\n",
    );
    let run = snapshot.run();
    assert!(
        run.diagnostics
            .iter()
            .any(|d| d.code == Code::Inference && d.message.contains("known parcel basis"))
    );
    assert_eq!(
        run.balance(
            snapshot.book().names().get("broker").unwrap(),
            snapshot.book().names().get("ABC").unwrap(),
            snapshot.at()
        ),
        Money::from(2)
    );
    assert!(run.realizations.is_empty());
    assert_eq!(run.postings.len(), 1);
}
