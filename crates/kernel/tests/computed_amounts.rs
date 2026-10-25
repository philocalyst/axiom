use axiom_kernel::{Code, Money, Snapshot, Source};

const BASE: &str = "base USD\ncommodity EUR\n  precision 2\naccount checking\naccount savings\naccount wallet\nopening 2026-01-01\n  checking 100 USD\n";

fn book(lines: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", format!("{BASE}{lines}"))],
        "2026-01-31".parse().unwrap(),
    )
}

fn balance(snapshot: &Snapshot, account: &str, unit: &str) -> Money {
    snapshot.run().balance(
        snapshot.book().names().get(account).unwrap(),
        snapshot.book().names().get(unit).unwrap(),
        snapshot.at(),
    )
}

fn clean(snapshot: &Snapshot) {
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
}

#[test]
fn the_shared_browser_fixture_preserves_both_commodities_and_the_live_read() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "computed.ax",
            include_str!("fixtures/computed-amounts.ax"),
        )],
        "2026-01-31".parse().unwrap(),
    );
    clean(&snapshot);
    assert_eq!(balance(&snapshot, "checking", "USD"), Money::from(60));
    assert_eq!(balance(&snapshot, "savings", "USD"), Money::from(30));
    assert_eq!(balance(&snapshot, "wallet", "EUR"), Money::from(10));
}

#[test]
fn computed_assertions_check_the_evaluated_amount_without_changing_inventory() {
    for value in ["50% of 200 USD", "checking.balance"] {
        let snapshot = book(&format!("2026-01-31 checking = {value}\n"));
        clean(&snapshot);
        assert_eq!(balance(&snapshot, "checking", "USD"), Money::from(100));
    }
    let snapshot = book("2026-01-31 checking = 50% of 198 USD\n");
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Assertion)
    );
    assert_eq!(balance(&snapshot, "checking", "USD"), Money::from(100));
}

#[test]
fn each_exchange_side_keeps_its_quantity_in_both_arrow_directions() {
    for line in [
        "checking 10 USD -> wallet 50% of 20 EUR",
        "wallet 50% of 20 EUR <- checking 10 USD",
        "checking 10% of 100 USD -> wallet 10 EUR",
        "wallet 10 EUR <- checking 10% of 100 USD",
        "checking 10% of checking.balance -> wallet 10 EUR",
    ] {
        let snapshot = book(&format!("2026-01-02 {line}\n"));
        clean(&snapshot);
        assert_eq!(
            balance(&snapshot, "checking", "USD"),
            Money::from(90),
            "{line}"
        );
        assert_eq!(
            balance(&snapshot, "wallet", "EUR"),
            Money::from(10),
            "{line}"
        );
    }
}

#[test]
fn fractions_caps_and_deferred_amounts_share_the_quantity_evaluator() {
    for (lines, expected) in [
        ("2026-01-02 checking -> savings 1/3 of 30 USD\n", 90),
        (
            "2026-01-02 checking -> savings 50% of 200 USD up to 20 USD\n",
            80,
        ),
        (
            "2026-01-02 checking -> vendor (25% of 100 USD) ^p\n2026-01-03 ^p settled\n",
            75,
        ),
    ] {
        let snapshot = book(lines);
        clean(&snapshot);
        assert_eq!(balance(&snapshot, "checking", "USD"), Money::from(expected));
    }
}

#[test]
fn live_operands_read_the_ledger_at_their_own_landing() {
    let snapshot = book(
        "2026-01-02 checking -> vendor 10 USD\n2026-01-03 checking -> savings 25% of checking.balance\n",
    );
    clean(&snapshot);
    assert_eq!(
        balance(&snapshot, "checking", "USD"),
        "67.50".parse().unwrap()
    );
    assert_eq!(
        balance(&snapshot, "savings", "USD"),
        "22.50".parse().unwrap()
    );
}

#[test]
fn compound_operands_capture_one_pre_post_inventory() {
    let snapshot = book(
        "2026-01-02 checking -> 100 USD\n  -> savings 25% of checking.balance\n  -> wallet 25% of checking.balance\n  -> vendor ...\n",
    );
    clean(&snapshot);
    assert_eq!(balance(&snapshot, "checking", "USD"), Money::ZERO);
    assert_eq!(balance(&snapshot, "savings", "USD"), Money::from(25));
    assert_eq!(balance(&snapshot, "wallet", "USD"), Money::from(25));
}

#[test]
fn a_later_operand_failure_cannot_post_an_earlier_leg() {
    let snapshot = book(
        "2026-01-02 checking -> 100 USD\n  -> savings 25% of checking.balance\n  -> wallet 10% of absent.balance\n  -> vendor ...\n",
    );
    assert!(snapshot.run().has_errors());
    assert_eq!(balance(&snapshot, "checking", "USD"), Money::from(100));
    assert_eq!(balance(&snapshot, "savings", "USD"), Money::ZERO);
    assert!(snapshot.run().postings.is_empty());
}

#[test]
fn a_computed_amount_does_not_consume_its_object_clause() {
    let snapshot = book("asset machine\n2026-01-02 checking -> vendor 50% of 20 USD of machine\n");
    clean(&snapshot);
    let posted = snapshot.run().postings.iter().next().unwrap();
    assert_eq!(
        posted.attribution.object,
        snapshot.book().names().get("machine").unwrap()
    );
    assert_eq!(posted.known_amount().value, Money::from(10));
}

#[test]
fn a_source_amount_uses_the_same_scoped_parameter_lookup_as_laws() {
    let snapshot = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                format!("use fees\n{BASE}2026-01-02 checking -> vendor charge[year]\n"),
            ),
            Source::new(
                "systems/fees.ax",
                "system fees\nparam charge\n  2026 12 USD\n",
            ),
        ],
        "2026-01-31".parse().unwrap(),
    );
    clean(&snapshot);
    assert_eq!(balance(&snapshot, "checking", "USD"), Money::from(88));
}
