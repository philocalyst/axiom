use axiom_kernel::{
    Code, Money, Snapshot, Source,
    query::{Cell, Query, Table, View},
};
fn project(text: &str, at: &str, owner: Option<&str>) -> Table<'static> {
    Snapshot::new(vec![Source::new("available.ax", text)], at.parse().unwrap())
        .query(&Query {
            view: View::Available,
            owner: owner.map(str::to_owned),
            ..Default::default()
        })
        .into_owned()
}
fn row<'a>(table: &'a Table<'_>, name: &str) -> &'a [Cell<'a>] {
    let index = table
        .rows
        .iter()
        .position(
            |row| matches!(&table.cells[row.cells.start as usize],Cell::Text(label)if label==name),
        )
        .unwrap_or_else(|| panic!("missing {name}: {:?}", table.cells));
    table.row(index).unwrap()
}
fn money(cell: &Cell<'_>) -> Option<Money> {
    if let Cell::Amount { value, .. } = cell {
        Some(*value)
    } else {
        None
    }
}
#[test]
fn year_end_cost_is_the_withdrawal_increment_before_closings() {
    let source = include_str!("fixtures/available-tax.ax");
    for at in ["2026-06-01", "2026-12-31"] {
        let table = project(source, at, None);
        assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
        let ira = row(&table, "ira");
        assert_eq!(
            (money(&ira[2]), money(&ira[3]), money(&ira[4])),
            (
                Some(Money::from(10000)),
                Some(Money::from(2000)),
                Some(Money::from(8000))
            )
        );
        assert_eq!(
            money(&row(&table, "Available to spend")[4]),
            Some(Money::from(1100))
        );
    }
}
#[test]
fn due_claims_reserve_only_the_payable_and_receivables_stay_separate() {
    let table = project(
        "base USD\nentity vendor\nentity ann\naccount checking\nopening 2026-01-01\n  checking 100 USD\n2026-01-01 me owes vendor 10 USD due 30d ^bill\n2026-01-01 ann owes me 20 USD due 5d ^invoice\n",
        "2026-01-15",
        None,
    );
    assert_eq!(
        money(&row(&table, "Available to spend")[4]),
        Some(Money::from(90))
    );
    assert_eq!(
        money(&row(&table, "Coming in: ann by 2026-01-06")[2]),
        Some(Money::from(20))
    );
}
#[test]
fn pending_reserve_uses_the_actual_outgoing_cumulative_remainder() {
    let source = "base USD\naccount checking\naccount euros\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking -> euros (2 EUR) @ 0.005 USD ^fx\n2026-01-10 ^fx settled 1 EUR\n";
    let table = project(source, "2026-01-31", None);
    assert_eq!(
        money(&row(&table, "Available to spend")[4]),
        Some("99.99".parse().unwrap())
    );
    assert_eq!(
        money(&row(&table, "Pending 2026-01-05 to euros")[2]),
        Some("-0.01".parse().unwrap())
    );
}
#[test]
fn unknown_pending_outgoing_does_not_subtract_the_known_incoming_currency() {
    let table = project(
        "base USD\naccount checking\naccount euros\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> euros (10 EUR) ^fx\n",
        "2026-01-31",
        None,
    );
    assert_eq!(money(&row(&table, "Available to spend")[4]), None);
    assert!(
        table
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Inference)
    );
    assert_eq!(
        money(&row(&table, "Money in hand")[2]),
        Some(Money::from(100))
    );
}

#[test]
fn unavailable_basis_does_not_become_zero_withdrawal_cost() {
    let table = project(
        include_str!("fixtures/available-unknown-basis.ax"),
        "2026-01-31",
        None,
    );
    let broker = row(&table, "broker (10 FUND)");
    assert_eq!(money(&broker[2]), Some(Money::from(20)));
    assert_eq!(money(&broker[3]), None);
    assert_eq!(money(&broker[4]), None);
    assert!(
        table
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Inference)
    );
    assert_eq!(
        money(&row(&table, "If everything were drawn today")[4]),
        None
    );
}

#[test]
fn unavailable_future_baseline_keeps_known_holdings_without_a_false_net() {
    let table = project(
        include_str!("fixtures/available-unknown-future-basis.ax"),
        "2026-01-31",
        None,
    );
    let broker = row(&table, "broker (10 FUND)");
    assert_eq!(money(&broker[2]), Some(Money::from(20)));
    assert_eq!(money(&broker[3]), None);
    assert_eq!(money(&broker[4]), None);
    assert!(
        table
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Inference)
    );
}

#[test]
fn payable_reservation_uses_the_first_clause_at_its_current_place() {
    let table = project(
        include_str!("fixtures/available-claim-first.ax"),
        "2026-01-15",
        None,
    );
    assert_eq!(
        money(&row(&table, "Available to spend")[4]),
        Some(Money::from(80))
    );
    assert_eq!(
        money(&row(&table, "vendor by 2026-02-01")[2]),
        Some(Money::from(-20))
    );
}
