use axiom_kernel::{
    query::{Query, View},
    *,
};
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", source)],
        "2026-03-31".parse().unwrap(),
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
fn each_realized_slice_retains_its_cost_holding_period_and_rounding_quantum() {
    // Reference CLI output and fixture hash: docs/gain-reference.json.
    let snapshot = snapshot(include_str!("fixtures/realization.ax"));
    clean(&snapshot);
    let actual: Vec<_> = snapshot
        .run()
        .realizations
        .iter()
        .map(|slice| {
            (
                slice.acquired.to_string(),
                slice.quantity.value,
                slice.proceeds.unwrap(),
                slice.basis.unwrap(),
                slice.gain.unwrap(),
            )
        })
        .collect();
    assert_eq!(
        actual,
        [
            (
                "2024-01-01".into(),
                Money::ONE,
                money("3.33"),
                Money::ONE,
                money("2.33")
            ),
            (
                "2025-01-01".into(),
                Money::ONE,
                money("3.34"),
                Money::ONE,
                money("2.34")
            ),
            (
                "2026-01-01".into(),
                Money::ONE,
                money("3.33"),
                Money::ONE,
                money("2.33")
            ),
        ]
    );
    for (line, expected) in [
        ("fetched", "10"),
        ("cost", "3"),
        ("slices", "3"),
        ("long", "4.67"),
        ("short", "2.33"),
    ] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get(line).unwrap(), 2026),
            Some(money(expected)),
            "{line}"
        );
    }
    assert_eq!(
        snapshot
            .run()
            .postings
            .last()
            .unwrap()
            .gain(snapshot.run())
            .unwrap(),
        money("7")
    );
    assert_eq!(
        snapshot
            .query(&Query {
                view: View::Gains,
                ..Query::default()
            })
            .rows
            .len(),
        3
    );
}

#[test]
fn plain_cash_never_creates_a_realized_lot() {
    let snapshot = snapshot(
        "account checking : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> shop 40 USD\n",
    );
    clean(&snapshot);
    assert!(snapshot.run().realizations.is_empty());
}

#[test]
fn deferred_transfers_keep_identity_and_withdrawals_realize_only_the_untaxed_part() {
    let snapshot = snapshot(
        "kind retirement : bank
  deferred
  basis zero
account first : retirement
account second : retirement
account checking : bank
opening 2026-01-01
  first 100 USD basis 0 USD since 2020-01-01
2026-01-02 first -> second 60 USD
2026-01-03 second -> checking 40 USD
",
    );
    clean(&snapshot);
    assert_eq!(snapshot.run().realizations.len(), 1);
    let slice = &snapshot.run().realizations[0];
    assert_eq!(slice.proceeds.unwrap(), money("40"));
    assert_eq!(slice.basis.unwrap(), Money::ZERO);
    assert_eq!(slice.gain.unwrap(), money("40"));
    assert_eq!(slice.acquired.to_string(), "2020-01-01");
    assert_eq!(slice.held_since, slice.acquired);
}

#[test]
fn contributions_take_the_destination_basis_policy_unless_the_flow_states_its_cost() {
    let snapshot = snapshot(
        "kind retirement : bank
  deferred
  basis zero
account checking : bank
account retirement : retirement
opening 2026-01-01
  checking 100 USD
2026-01-02 checking -> retirement 30 USD
2026-01-03 checking -> retirement 70 USD basis 30 USD since 2025-01-01
",
    );
    clean(&snapshot);
    let run = snapshot.run();
    let retirement = snapshot.book().names().get("retirement").unwrap();
    let lots: Vec<_> = run
        .parcels
        .live()
        .filter(|&at| {
            run.positions[run.parcels.position[at] as usize]
                .key
                .place
                .label()
                == retirement
        })
        .collect();
    assert_eq!(lots.len(), 2);
    assert_eq!(
        lots.iter()
            .map(|&at| run.parcels.basis(at).unwrap())
            .sum::<Money>(),
        money("30")
    );
    assert!(
        lots.iter()
            .any(|&at| run.parcels.basis(at).unwrap() == money("30")
                && run.parcels.acquired[at].to_string() == "2025-01-01")
    );
    assert!(run.realizations.is_empty());
}

#[test]
fn holding_periods_compare_calendar_months_and_days_without_365_day_approximations() {
    let snapshot = snapshot(
        "account checking : bank
law dates
  on in
  require day - date(2024, 2, 29) > 1y
  require day >= date(2020, 1, 1) + 5y
2026-01-01 checking <- donor 1 USD
",
    );
    clean(&snapshot);
}
