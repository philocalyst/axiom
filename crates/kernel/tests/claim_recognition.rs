use axiom_kernel::ledger::EffectKind;
use axiom_kernel::{Day, Money, Snapshot, Source};

fn run(books: &str, lines: &str, at: &str) -> Snapshot {
    let source = format!(
        "use std\nbase USD\npurpose design : income\n  law receipts\n    on flow\n    count amount as receipts\n  law running\n    on flow\n    count total(ever) as running\npurpose retail : income\n  law retail\n    on flow\n    count amount as retail-receipts\npurpose fees : spending\n  law fees\n    on flow\n    count amount as fee-expenses\naccount checking : bank\nentity me\n  books {books}\nentity ann\nentity stripe\nopening 2026-01-01\n  checking 1_000 USD\n{lines}"
    );
    let snapshot = Snapshot::new(
        vec![Source::new("recognition.ax", source)],
        at.parse().unwrap(),
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .all(|d| d.severity != axiom_kernel::Severity::Error),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}
fn counted(snapshot: &Snapshot, name: &str) -> Vec<(Day, Money)> {
    snapshot
        .run()
        .effects
        .iter()
        .filter(|effect| {
            effect.kind == EffectKind::Count && snapshot.book().text(effect.purpose) == name
        })
        .map(|effect| (effect.day, effect.quantity.value))
        .collect()
}
fn expected(rows: &[(&str, &str)]) -> Vec<(Day, Money)> {
    rows.iter()
        .map(|(day, amount)| (day.parse().unwrap(), amount.parse().unwrap()))
        .collect()
}
fn purpose(snapshot: &Snapshot, name: &str) -> Money {
    snapshot
        .run()
        .purpose_pieces(snapshot.book())
        .map(Result::unwrap)
        .filter(|piece| snapshot.book().text(piece.purpose) == name)
        .map(|piece| {
            piece.measure.quantity.known().unwrap().value * Money::from(piece.sign(snapshot.book()))
        })
        .sum()
}
const INVOICE: &str = "2026-01-02 ann owes me 300 USD #design ^i1 due 2026-02-01\n";
#[test]
fn claim_payments_and_waivers_share_purpose_totals() {
    let lines = format!(
        "{INVOICE}2026-01-20 ann -> checking 100 USD ^i1\n2026-02-15 ^i1 waived \"not collected\"\n2026-03-01 ann -> checking 50 USD #design\n"
    );
    for (books, receipts, running) in [
        (
            "cash",
            expected(&[("2026-01-20", "100"), ("2026-03-01", "50")]),
            expected(&[("2026-01-20", "100"), ("2026-03-01", "150")]),
        ),
        (
            "accrual",
            expected(&[("2026-01-02", "300"), ("2026-03-01", "50")]),
            expected(&[("2026-01-02", "300"), ("2026-03-01", "150")]),
        ),
    ] {
        let snapshot = run(books, &lines, "2026-04-01");
        assert_eq!(counted(&snapshot, "receipts"), receipts);
        assert_eq!(counted(&snapshot, "running"), running);
        assert_eq!(
            purpose(&snapshot, "design"),
            "150".parse::<Money>().unwrap()
        );
        assert_eq!(
            snapshot.run().written_off[0].quantity.value,
            Money::from(200)
        );
        assert_eq!(
            snapshot.run().claims[0].remaining(snapshot.run()),
            Money::ZERO
        );
    }
}
#[test]
fn nested_claim_items_keep_their_own_purposes_codes_and_amounts() {
    let lines = "2026-01-02 ann owes me ^i1 due 2026-02-01\n  3_000 USD #design\n    800 USD #retail\n2026-01-20 checking <- ann 3_800 USD ^i1\n";
    for (books, day) in [("cash", "2026-01-20"), ("accrual", "2026-01-02")] {
        let snapshot = run(books, lines, "2026-04-01");
        assert_eq!(snapshot.run().claims.len(), 2);
        assert_eq!(snapshot.run().settlements.len(), 2);
        assert_eq!(counted(&snapshot, "receipts"), expected(&[(day, "3000")]));
        assert_eq!(
            counted(&snapshot, "retail-receipts"),
            expected(&[(day, "800")])
        );
        assert_eq!(
            snapshot
                .run()
                .claims
                .iter()
                .map(|c| c.remaining(snapshot.run()))
                .sum::<Money>(),
            Money::ZERO
        );
        assert!(
            snapshot
                .run()
                .claims
                .iter()
                .all(|c| c.source.codes.len() == 1)
        );
        assert_ne!(
            snapshot.run().claims[0].source.anchor,
            snapshot.run().claims[1].source.anchor
        );
    }
}
#[test]
fn returned_payment_restores_claim_before_future_recognition() {
    let lines = format!(
        "{INVOICE}2026-01-20 ann -> checking 100 USD ^pay\n2026-01-25 ^pay returned\n2026-02-01 ann -> checking 50 USD #design\n"
    );
    let snapshot = run("cash", &lines, "2026-04-01");
    assert_eq!(
        counted(&snapshot, "receipts"),
        expected(&[
            ("2026-01-20", "100"),
            ("2026-01-25", "100"),
            ("2026-02-01", "50")
        ])
    );
    assert_eq!(
        counted(&snapshot, "running"),
        expected(&[("2026-01-20", "100"), ("2026-02-01", "50")])
    );
    assert_eq!(purpose(&snapshot, "design"), Money::from(50));
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(250)
    );
}
#[test]
fn monitor_claims_recognize_logical_days_and_appear_in_reports() {
    let lines = "contract client-fee with ann\n  1_000 USD monthly on 1 into checking #design\n  from 2026-01-01\n  due 5d\n";
    let snapshot = run("accrual", lines, "2026-03-01");
    assert_eq!(
        counted(&snapshot, "receipts"),
        expected(&[("2026-01-01", "1000"), ("2026-02-01", "1000")])
    );
    assert_eq!(
        counted(&snapshot, "running"),
        expected(&[("2026-01-01", "1000"), ("2026-02-01", "2000")])
    );
    assert_eq!(purpose(&snapshot, "design"), Money::from(2000));
    let claim = &snapshot.run().claims[0];
    assert_eq!(claim.source.made.to_string(), "2026-01-17");
    let axiom_kernel::ledger::ClaimOrigin::Generated { stream, recognized } = claim.source.origin
    else {
        panic!("a missed contract must retain its typed origin");
    };
    assert_eq!(
        snapshot
            .book()
            .text(snapshot.book().stream(stream).contract),
        "client-fee"
    );
    assert_eq!(recognized.to_string(), "2026-01-01");
}
#[test]
fn opening_claim_recognition_does_not_fire_opening_laws() {
    let source = "use std\npurpose design : income\n  law receipts\n    on flow\n    count amount as receipts\nentity me\n  books accrual\nentity ann\naccount checking : bank\nopening 2026-01-01\n  checking 100 USD\n  ann owes me ^i1 due 2026-02-01\n    300 USD #design\n2026-02-10 ann -> checking 100 USD ^i1\n";
    let snapshot = Snapshot::new(
        vec![Source::new("recognition.ax", source)],
        "2026-03-01".parse().unwrap(),
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .all(|d| d.severity != axiom_kernel::Severity::Error),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(counted(&snapshot, "receipts"), []);
    assert_eq!(purpose(&snapshot, "design"), Money::from(300));
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(200)
    );
}

#[test]
fn fee_split_matches_the_whole_payment_before_its_bank_leg() {
    let lines = "2026-01-02 ann owes me 3_100 USD #design ^i1 due 2026-02-01\n2026-01-03 ann owes me 3_009.80 USD #retail ^i2 due 2026-02-01\n2026-01-20 me <- ann 3_100 USD #design ^pay\n  -> checking 3_009.80 USD\n  -> stripe 90.20 USD #fees\n";
    let snapshot = run("cash", lines, "2026-04-01");
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::ZERO
    );
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        "3009.80".parse::<Money>().unwrap()
    );
    assert_eq!(purpose(&snapshot, "design"), Money::from(3100));
    assert_eq!(
        purpose(&snapshot, "fees"),
        "90.20".parse::<Money>().unwrap()
    );
    assert_eq!(counted(&snapshot, "retail-receipts"), []);
    assert_eq!(
        counted(&snapshot, "receipts"),
        expected(&[("2026-01-20", "3009.80"), ("2026-01-20", "90.20")])
    );
}
#[test]
fn claim_place_settlement_uses_the_same_claim_rows_and_leaves_no_cash_debt() {
    let lines = "account owed : receivable\n2026-01-02 owed <- ann 300 USD #design ^i1 due 2026-02-01\n2026-01-20 owed[^i1] -> checking 300 USD\n";
    for (books, day) in [("cash", "2026-01-20"), ("accrual", "2026-01-02")] {
        let snapshot = run(books, lines, "2026-04-01");
        assert_eq!(snapshot.run().claims.len(), 1);
        assert_eq!(
            snapshot.run().claims[0].remaining(snapshot.run()),
            Money::ZERO
        );
        assert_eq!(counted(&snapshot, "receipts"), expected(&[(day, "300")]));
        let checking = snapshot.book().names().get("checking").unwrap();
        let owed = snapshot.book().names().get("owed").unwrap();
        assert_eq!(
            snapshot
                .run()
                .balance(checking, snapshot.book().base(), snapshot.at()),
            Money::from(1300)
        );
        assert_eq!(
            snapshot
                .run()
                .balance(owed, snapshot.book().base(), snapshot.at()),
            Money::ZERO
        );
        assert_eq!(
            snapshot
                .run()
                .net_worth(snapshot.book(), snapshot.at())
                .unwrap(),
            Money::from(1300)
        );
    }
}

#[test]
fn mixed_unit_items_reuse_binding_without_adding_unlike_amounts() {
    let lines = "2026-01-01 EUR = 1.2 USD\n2026-01-02 ann owes me ^i1\n  300 USD #design\n  100 EUR #design\n2026-01-20 ann -> checking 300 USD ^i1\n2026-01-21 ann -> checking 100 EUR ^i1\n";
    let snapshot = run("accrual", lines, "2026-04-01");
    assert_eq!(snapshot.run().claims.len(), 2);
    assert_eq!(
        counted(&snapshot, "receipts"),
        expected(&[("2026-01-02", "300"), ("2026-01-02", "120")])
    );
    assert_eq!(
        snapshot
            .run()
            .claims
            .iter()
            .map(|claim| claim.remaining(snapshot.run()))
            .sum::<Money>(),
        Money::ZERO
    );
}
#[test]
fn anonymous_opening_claims_and_all_share_the_canonical_inventory() {
    let source = "use std\nbase USD\naccount checking : bank\naccount owed : receivable\npurpose design : income\nentity me\n  books accrual\nentity ann\nopening 2026-01-01\n  checking 1000 USD\n  owed 300 USD\n2026-01-02 owed <- ann 100 USD #design ^i1\n2026-01-20 owed -> checking 150 USD\n2026-01-21 owed all -> checking\n";
    let snapshot = Snapshot::new(
        vec![Source::new("recognition.ax", source)],
        "2026-03-01".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(snapshot.run().claims.len(), 2);
    assert!(
        snapshot
            .run()
            .claims
            .iter()
            .all(|claim| claim.remaining(snapshot.run()).is_zero())
    );
    let checking = snapshot.book().names().get("checking").unwrap();
    assert_eq!(
        snapshot
            .run()
            .balance(checking, snapshot.book().base(), snapshot.at()),
        Money::from(1400)
    );
    assert_eq!(
        snapshot
            .run()
            .net_worth(snapshot.book(), snapshot.at())
            .unwrap(),
        Money::from(1400)
    );
}

#[test]
fn partial_itemized_payment_uses_source_order_after_named_and_exact_choices() {
    let lines = "2026-01-02 ann owes me ^i1 due 2026-02-01\n  3_000 USD #design\n    800 USD #retail\n2026-01-20 checking <- ann 500 USD ^i1\n";
    let snapshot = run("cash", lines, "2026-04-01");
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(2500)
    );
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        Money::from(800)
    );
    assert_eq!(
        counted(&snapshot, "receipts"),
        expected(&[("2026-01-20", "500")])
    );
    assert_eq!(counted(&snapshot, "retail-receipts"), []);
}

#[test]
fn an_exchange_receipt_is_not_a_same_commodity_claim_payment() {
    let lines = "2026-01-02 ann owes me 120 USD #design ^i1\n2026-01-20 ann 200 EUR -> checking 240 USD #retail\n";
    let snapshot = run("cash", lines, "2026-04-01");
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(120)
    );
    assert!(snapshot.run().settlements.is_empty());
    assert_eq!(counted(&snapshot, "receipts"), []);
    assert_eq!(
        counted(&snapshot, "retail-receipts"),
        expected(&[("2026-01-20", "240")])
    );
}
#[test]
fn claim_statements_observe_residuals_and_adjust_through_existing_settlement() {
    let lines = "account owed : receivable\n2026-01-02 owed <- ann 300 USD #design ^i1\n2026-01-15 owed = 300 USD\n2026-01-20 owed = 150 USD !\n";
    let snapshot = run("accrual", lines, "2026-04-01");
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(150)
    );
    assert_eq!(snapshot.run().statements[0].actual, Money::from(300));
    assert_eq!(snapshot.run().statements[1].actual, Money::from(300));
    assert_eq!(purpose(&snapshot, "design"), Money::from(300));
    assert_eq!(
        snapshot
            .run()
            .net_worth(snapshot.book(), snapshot.at())
            .unwrap(),
        Money::from(1150)
    );
}

#[test]
fn shared_native_and_wasm_fixture_projects_income_expenses_and_budget() {
    use axiom_kernel::query::{Cell, Query, View};
    let snapshot = Snapshot::new(
        vec![Source::new(
            "claim-recognition.ax",
            include_str!("fixtures/claim-recognition.ax"),
        )],
        "2026-04-01".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(purpose(&snapshot, "design"), Money::from(150));
    assert_eq!(purpose(&snapshot, "retail"), Money::ZERO);
    assert_eq!(purpose(&snapshot, "fees"), Money::from(30));
    assert_eq!(
        snapshot
            .run()
            .net_worth(snapshot.book(), snapshot.at())
            .unwrap(),
        Money::from(1120)
    );
    assert_eq!(
        counted(&snapshot, "receipts"),
        expected(&[("2026-01-02", "300"), ("2026-03-01", "50")])
    );
    let budget = snapshot.query(&Query {
        view: View::Budget,
        ..Default::default()
    });
    assert!(matches!(&budget.row(0).unwrap()[3],Cell::Amount{value,..}if *value==Money::from(30)));
}
#[test]
fn owner_inflow_totals_include_the_claim_motion_without_purpose_double_counting() {
    let lines = format!(
        "law owner-in\n  on in\n  count value(total(in), USD) as owner-ins\n{INVOICE}2026-01-20 ann -> checking 300 USD ^i1\n"
    );
    let snapshot = run("cash", &lines, "2026-04-01");
    assert_eq!(
        counted(&snapshot, "owner-ins"),
        expected(&[("2026-01-02", "300"), ("2026-01-20", "600")])
    );
    assert_eq!(purpose(&snapshot, "design"), Money::from(300));
}

#[test]
fn invalid_itemized_claim_preserves_existing_claims() {
    let source = "use std\nbase USD\naccount checking : bank\nentity ann\npurpose design : income\n2026-01-01 ann owes me 100 USD #design\n2026-01-02 ann owes me 50 USD #design\n  40 USD\n  20 USD\n";
    let snapshot = Snapshot::new(
        vec![Source::new("recognition.ax", source)],
        "2026-02-01".parse().unwrap(),
    );
    assert!(snapshot.run().has_errors());
    assert_eq!(snapshot.run().claims.len(), 1);
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(100)
    );
    assert_eq!(snapshot.run().histories.changes().count(), 2);
    assert_eq!(snapshot.run().postings.len(), 1);
}
