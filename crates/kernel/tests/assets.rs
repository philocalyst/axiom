use axiom_kernel::*;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn snapshot(source: &str, at: &str) -> Snapshot {
    let snapshot = Snapshot::new(vec![Source::new("axiom.ax", source)], day(at));
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    snapshot
}

#[test]
fn an_improvement_adds_attributable_basis_and_never_another_physical_unit() {
    // Source and numerical expectations ported from reference source_tests::REBASED.
    let snapshot = snapshot(
        "base USD
commodity USD
  precision 2
kind property : thing
purpose improvement : capital
  of asset
account assets/checking
entity contractor
asset condo : property
opening 2025-01-01
  checking 5000 USD
  condo basis 1000 USD since 2024-01-01
2025-02-15 checking -> contractor 100 USD #improvement of condo
",
        "2025-06-01",
    );
    let asset = snapshot.book().names().get("condo").unwrap();
    let parts: Vec<_> = snapshot.run().parts(asset).collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(
        parts
            .iter()
            .map(|part| (part.cost.unwrap(), part.basis.unwrap()))
            .collect::<Vec<_>>(),
        [(money("1000"), money("1000")), (money("100"), money("100"))]
    );
    assert_eq!(
        snapshot.run().balance(asset, asset, snapshot.at()),
        Money::ONE
    );
    assert_eq!(
        snapshot.run().balance(
            snapshot.book().names().get("assets/checking").unwrap(),
            snapshot.book().base(),
            snapshot.at()
        ),
        money("4900")
    );
    let parcel = snapshot
        .run()
        .parcels
        .live()
        .find(|&index| {
            snapshot.run().positions[snapshot.run().parcels.position[index] as usize]
                .key
                .place
                == ledger::Place::Account(asset)
        })
        .unwrap();
    assert_eq!(snapshot.run().parcels.basis(parcel).unwrap(), money("1100"));
    assert_eq!(snapshot.run().parcels.acquired[parcel], day("2024-01-01"));
    assert_eq!(snapshot.run().postings.len(), 1);
}

#[test]
fn a_sale_relieves_the_single_asset_and_retains_one_cash_fact_and_one_realization() {
    let snapshot = snapshot(
        "account checking : bank
asset condo : thing
  law observed
    on gain
    require from == buyer
    require to == checking
    count gain as asset-gain
law gain
  on gain
  count gain as earned
opening 2025-01-01
  checking 2000 USD
2025-01-02 checking -> seller 1000 USD #purchase of condo
2025-02-15 checking <- buyer 1500 USD #sale of condo
",
        "2025-02-28",
    );
    let asset = snapshot.book().names().get("condo").unwrap();
    assert_eq!(
        snapshot.run().balance(asset, asset, snapshot.at()),
        Money::ZERO
    );
    assert_eq!(snapshot.run().postings.len(), 2);
    assert_eq!(snapshot.run().realizations.len(), 1);
    let gain = &snapshot.run().realizations[0];
    assert_eq!(
        (
            gain.basis.unwrap(),
            gain.proceeds.unwrap(),
            gain.gain.unwrap()
        ),
        (money("1000"), money("1500"), money("500"))
    );
    assert_eq!(gain.from, asset);
    assert_eq!(gain.to, snapshot.book().names().get("checking").unwrap());
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("asset-gain").unwrap(), 2025),
        Some(money("500"))
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("earned").unwrap(), 2025),
        Some(money("500"))
    );
    assert_eq!(
        snapshot
            .run()
            .postings
            .last()
            .unwrap()
            .gain(snapshot.run())
            .unwrap(),
        money("500")
    );
}

const DEPRECIATING: &str = "base USD
commodity USD
  precision 2
kind property : thing
  has in-service date
  law depreciation
    each month
    consume 10 USD
purpose purchase : capital
  of asset
purpose improvement : capital
  of asset
purpose sale : capital
  of asset
account assets/checking
entity seller
entity buyer
asset condo : property
  in-service 2025-01-01
opening 2025-01-01
  checking 2000 USD
2025-01-02 checking -> seller 1000 USD #purchase of condo
";

#[test]
fn a_timed_law_consumes_each_components_basis_without_changing_original_cost() {
    // Reference source_tests::timed_asset_law_consumes_each_service_clock_part.
    let snapshot = snapshot(
        &format!("{DEPRECIATING}2025-02-15 checking -> seller 120 USD #improvement of condo\n"),
        "2025-02-28",
    );
    let asset = snapshot.book().names().get("condo").unwrap();
    assert_eq!(
        snapshot
            .run()
            .parts(asset)
            .map(|part| (part.cost.unwrap(), part.basis.unwrap()))
            .collect::<Vec<_>>(),
        [(money("1000"), money("980")), (money("120"), money("110"))]
    );
    assert_eq!(snapshot.run().consumptions.len(), 3);
    let parcel = snapshot
        .run()
        .parcels
        .live()
        .find(|&index| {
            snapshot.run().positions[snapshot.run().parcels.position[index] as usize]
                .key
                .place
                == ledger::Place::Account(asset)
        })
        .unwrap();
    assert_eq!(snapshot.run().parcels.quantity[parcel], Money::ONE);
    assert_eq!(snapshot.run().parcels.basis(parcel).unwrap(), money("1090"));
}

#[test]
fn sale_closes_the_terminal_partial_period_before_its_one_aggregate_gain() {
    // Reference source_tests::sale_consumes_through_its_day_before_realizing_asset_gain.
    let snapshot = snapshot(
        &format!("{DEPRECIATING}2025-02-15 buyer -> checking 1500 USD #sale of condo\n"),
        "2025-02-28",
    );
    assert_eq!(snapshot.run().consumptions.len(), 2);
    assert_eq!(snapshot.run().realizations.len(), 1);
    let gain = &snapshot.run().realizations[0];
    assert_eq!(
        (
            gain.basis.unwrap(),
            gain.proceeds.unwrap(),
            gain.gain.unwrap()
        ),
        (money("980"), money("1500"), money("520"))
    );
}

#[test]
fn a_mid_month_sale_consumes_the_half_months_at_both_ends_before_gain() {
    // Reference source_tests::mid_month_straight_line_closes_half_of_sale_month_before_gain.
    let source = DEPRECIATING.replace("consume 10 USD", "let amount = straight-line(self.cost, 12m, self.in-service, month, mid-month)\n    consume amount\n    count amount as depreciation")
        .replace("1000 USD #purchase", "1200 USD #purchase");
    let snapshot = snapshot(
        &format!("{source}2025-02-15 checking <- buyer 1500 USD #sale of condo\n"),
        "2025-02-28",
    );
    assert_eq!(snapshot.run().consumptions.len(), 2);
    let gain = &snapshot.run().realizations[0];
    assert_eq!(
        (gain.basis.unwrap(), gain.gain.unwrap()),
        (money("1100"), money("400"))
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("depreciation").unwrap(), 2025),
        Some(money("100"))
    );
}

#[test]
fn an_asset_opening_starts_its_service_clock_and_a_program_reads_one_component_snapshot() {
    let source = DEPRECIATING
        .replace(
            "consume 10 USD",
            "count self.basis as before\n    consume 10 USD\n    count self.basis as after",
        )
        .replace(
            "2025-01-02 checking -> seller 1000 USD #purchase of condo",
            "  condo basis 1000 USD since 2024-01-01",
        );
    let snapshot = snapshot(
        &format!("{source}2025-02-15 checking -> seller 120 USD #improvement of condo\n"),
        "2025-02-28",
    );
    for line in ["before", "after"] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get(line).unwrap(), 2025),
            Some(money("2110"))
        );
    }
    assert_eq!(
        snapshot
            .run()
            .asset_parts
            .iter()
            .map(|part| part.basis.unwrap())
            .sum::<Money>(),
        money("1090")
    );
}

#[test]
fn component_reports_keep_improvement_service_separate_and_disposal_aggregates_once() {
    let snapshot = snapshot(include_str!("fixtures/asset-parts.ax"), "2025-03-31");
    assert_eq!(snapshot.run().consumptions.len(), 5);
    assert_eq!(
        snapshot
            .run()
            .asset_parts
            .iter()
            .map(|part| part.basis.unwrap())
            .collect::<Vec<_>>(),
        [money("1000"), money("110")]
    );
    assert_eq!(snapshot.run().realizations[0].gain.unwrap(), money("390"));
    let table = snapshot.query(&query::Query {
        view: query::View::Parts,
        ..query::Query::default()
    });
    assert_eq!(table.rows.len(), 2);
    let why = snapshot.query(&query::Query {
        view: query::View::Why,
        target: Some("condo".into()),
        ..query::Query::default()
    });
    assert_eq!(
        why.cells
            .iter()
            .filter(
                |cell| matches!(cell, query::Cell::Text(text) if text == "component basis consumed")
            )
            .count(),
        5
    );
}

#[test]
fn component_occasion_keeps_count_obligation_and_consumption_attribution_together() {
    let source = DEPRECIATING.replace(
        "consume 10 USD",
        "count self.basis as depreciable\n    consume 10 USD\n    owe 1 USD to authority",
    );
    let snapshot = snapshot(
        &format!("{source}2025-02-15 checking -> seller 120 USD #improvement of condo\n"),
        "2025-02-28",
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("depreciable").unwrap(), 2025),
        Some(money("2110"))
    );
    let causes: std::collections::BTreeSet<_> = snapshot
        .run()
        .consumptions
        .iter()
        .map(|c| c.cause)
        .collect();
    assert_eq!(causes.len(), 3);
    let mut ids = std::collections::BTreeSet::new();
    for cause in causes {
        let effects: Vec<_> = snapshot
            .run()
            .effects
            .iter()
            .filter(|e| e.cause == Some(cause))
            .collect();
        assert_eq!(effects.len(), 2);
        assert!(effects.iter().any(|e| e.kind == ledger::EffectKind::Count));
        assert!(
            effects
                .iter()
                .any(|e| e.kind == ledger::EffectKind::Owe && e.quantity.value == Money::ONE)
        );
        for effect in effects {
            assert!(
                ids.insert(effect.anchor),
                "different component effects need distinct identities"
            );
        }
    }
    assert_eq!(ids.len(), 6);
}

#[test]
fn direct_money_movements_cannot_create_unattributed_asset_inventory() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank
asset condo : thing
opening 2025-01-01
  checking 1000 USD
2025-01-02 checking -> condo 100 USD
",
        )],
        day("2025-01-31"),
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::WrongKind)
    );
    assert!(snapshot.run().asset_parts.is_empty());
    assert!(snapshot.run().postings.is_empty());
}

#[test]
fn capital_cost_changes_only_the_asset_whose_legal_owner_paid_or_received_it() {
    let snapshot = snapshot(
        "entity alice : person
entity bob : person
account a : bank
  owner alice
account b : bank
  owner bob
asset condo : thing
  owner alice
opening 2025-01-01
  b 2000 USD
  condo basis 1000 USD
2025-01-02 b -> seller 500 USD #purchase of condo
2025-01-03 b -> contractor 100 USD #improvement of condo
2025-01-04 b <- buyer 1500 USD #sale of condo
",
        "2025-01-31",
    );
    let asset = snapshot.book().names().get("condo").unwrap();
    assert_eq!(snapshot.run().parts(asset).count(), 1);
    assert_eq!(
        snapshot.run().balance(asset, asset, snapshot.at()),
        Money::ONE
    );
    assert_eq!(snapshot.run().postings.len(), 3);
    assert!(snapshot.run().realizations.is_empty());
    assert_eq!(
        snapshot.run().balance(
            snapshot.book().names().get("b").unwrap(),
            snapshot.book().base(),
            snapshot.at()
        ),
        money("2900")
    );
}

#[test]
fn later_capital_cost_is_an_improvement_even_when_its_purpose_is_called_purchase() {
    let source = "account checking : bank
asset condo : thing
opening 2025-01-01
  checking 2000 USD
2025-01-02 checking -> seller 1000 USD #purchase of condo
2025-01-03 checking -> seller 100 USD #purchase of condo
";
    let snapshot = snapshot(source, "2025-01-31");
    assert_eq!(snapshot.run().asset_parts.len(), 2);
    assert_eq!(
        snapshot.run().asset_parts[1].kind,
        ledger::PartKind::Improvement
    );
}
