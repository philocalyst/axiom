use axiom_kernel::{
    ledger::HoldingKind,
    query::{Cell, Query, View},
    *,
};

const DECLARATIONS: &str = "use std\nbase USD\nentity me : person\nentity jordan : person\nentity client\nentity studio\n  owner me 60%, jordan 40%\npurpose work : income\n";
fn snapshot(declarations: &str, events: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "main.ax",
            format!("{DECLARATIONS}{declarations}{events}"),
        )],
        "2026-01-04".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    snapshot
}
fn sum(snapshot: &Snapshot, owner: Option<&str>, day: &str) -> Money {
    let table = snapshot.query(&Query {
        view: View::Balance,
        owner: owner.map(str::to_owned),
        at: Some(day.parse().unwrap()),
        ..Query::default()
    });
    assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
    table
        .cells
        .iter()
        .filter_map(|cell| match cell {
            Cell::Amount { value, .. } => Some(*value),
            _ => None,
        })
        .sum()
}
#[test]
fn named_creditor_has_a_claim_title_without_a_cash_role() {
    let snapshot = snapshot(
        "",
        "2026-01-02 client owes studio 100 USD #work ^bill\n2026-01-03 client -> studio 10 USD #work\n",
    );
    let book = snapshot.book();
    let studio = book.names().get("studio").unwrap();
    assert!(!book.owned(studio));
    let claim = &snapshot.run().claims[0];
    assert_eq!(claim.source.attribution.owner, studio);
    assert!(claim.is_receivable(book, snapshot.run()));
    assert_eq!(claim.remaining(snapshot.run()), Money::from(100));
    assert!(
        snapshot
            .run()
            .holdings(book)
            .all(|holding| holding.kind != HoldingKind::Inventory)
    );
    for day in ["2026-01-02", "2026-01-04"] {
        assert_eq!(sum(&snapshot, None, day), Money::from(100));
        assert_eq!(sum(&snapshot, Some("me"), day), Money::from(60));
        assert_eq!(sum(&snapshot, Some("jordan"), day), Money::from(40));
    }
    let place = recognition::CountedAt::claim(snapshot.run(), claim);
    assert_eq!(place.title(), studio);
    assert!(matches!(
        place,
        recognition::CountedAt::Claim { incoming: true, .. }
    ));
}
#[test]
fn a_declared_holding_allows_receipts_to_settle_the_same_title() {
    let snapshot = snapshot(
        "account checking\n  owner studio\n",
        "2026-01-02 client owes studio 100 USD #work ^bill\n2026-01-03 client -> studio 10 USD #work\n",
    );
    let book = snapshot.book();
    let studio = book.names().get("studio").unwrap();
    assert!(book.owned(studio));
    assert_eq!(snapshot.run().claims[0].source.attribution.owner, studio);
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(90)
    );
    assert_eq!(
        snapshot.run().balance(studio, book.base(), snapshot.at()),
        Money::from(10)
    );
    assert_eq!(sum(&snapshot, None, "2026-01-04"), Money::from(100));
    assert_eq!(sum(&snapshot, Some("me"), "2026-01-04"), Money::from(60));
    assert_eq!(
        sum(&snapshot, Some("jordan"), "2026-01-04"),
        Money::from(40)
    );
}
#[test]
fn fallback_claims_do_not_change_the_role_of_later_opposite_obligations() {
    let snapshot = snapshot(
        "",
        "2026-01-02 client owes studio 100 USD #work ^bill\n2026-01-03 studio owes client 10 USD #work ^other\n",
    );
    let book = snapshot.book();
    assert_eq!(
        snapshot
            .run()
            .claims
            .iter()
            .map(|claim| book.text(claim.source.attribution.owner))
            .collect::<Vec<_>>(),
        ["studio", "client"]
    );
    assert!(
        snapshot
            .run()
            .claims
            .iter()
            .all(|claim| claim.is_receivable(book, snapshot.run()))
    );
    assert_eq!(sum(&snapshot, None, "2026-01-04"), Money::from(110));
    assert_eq!(
        sum(&snapshot, Some("client"), "2026-01-04"),
        Money::from(10)
    );
    assert_eq!(
        snapshot
            .run()
            .holdings(book)
            .filter(|holding| holding.kind == HoldingKind::Receivable)
            .count(),
        2
    );
}
#[test]
fn both_holding_endpoints_move_cash_into_the_creditors_single_legal_tab() {
    let snapshot = snapshot(
        "account jordan-cash\n  owner jordan\n",
        "2026-01-02 me owes jordan 100 USD #work ^bill\n",
    );
    let book = snapshot.book();
    let claim = &snapshot.run().claims[0];
    assert_eq!(book.text(claim.source.attribution.owner), "jordan");
    assert!(claim.is_receivable(book, snapshot.run()));
    assert_eq!(sum(&snapshot, None, "2026-01-04"), Money::ZERO);
    assert_eq!(sum(&snapshot, Some("me"), "2026-01-04"), Money::from(-100));
    assert_eq!(
        sum(&snapshot, Some("jordan"), "2026-01-04"),
        Money::from(100)
    );
}
#[test]
fn entity_title_registers_its_named_parent_not_a_transitive_cash_role() {
    let snapshot = snapshot(
        "entity wrapper\n  owner studio\n",
        "2026-01-02 client owes studio 100 USD #work ^bill\n",
    );
    let book = snapshot.book();
    assert!(book.owned(book.names().get("studio").unwrap()));
    assert!(!book.owned(book.names().get("wrapper").unwrap()));
}
#[test]
fn sole_financial_title_does_not_create_cash_or_settle_an_outside_receipt() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "main.ax",
            "use std\nbase USD\nentity me\nentity client\nentity studio\n  owner me\n2026-01-02 client owes studio 100 USD ^bill\n2026-01-03 client -> studio 10 USD\n",
        )],
        "2026-01-04".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let book = snapshot.book();
    assert!(!book.owned(book.names().get("studio").unwrap()));
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        Money::from(100)
    );
    assert_eq!(
        book.text(snapshot.run().claims[0].source.attribution.owner),
        "studio"
    );
    assert_eq!(sum(&snapshot, Some("me"), "2026-01-04"), Money::from(100));
}
