use axiom_kernel::{
    Money, Snapshot, Source,
    forecast::{Spec, forecast},
};
use std::sync::atomic::AtomicBool;
fn project(text: &str, at: &str, until: &str, paths: u32) -> axiom_kernel::forecast::Forecast {
    let snapshot = Snapshot::new(vec![Source::new("policy.ax", text)], at.parse().unwrap());
    forecast(
        &snapshot,
        &Spec {
            until: until.parse().unwrap(),
            paths,
            ..Default::default()
        },
        &AtomicBool::new(false),
    )
}
#[test]
fn category_bootstrap_matches_all_actual_reference_rows() {
    let result = project(
        include_str!("fixtures/forecast-policy.ax"),
        "2026-05-15",
        "2026-08-31",
        8,
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(result.paths, 8);
    for (band, (day, low, median, high)) in result.bands.iter().zip([
        ("2026-05-15", "900", "900", "900"),
        ("2026-05-31", "879.35", "879.35", "889.68"),
        ("2026-06-30", "849.35", "859.35", "869.35"),
        ("2026-07-31", "809.68", "839.35", "859.35"),
        ("2026-08-31", "789.68", "819.35", "839.68"),
    ]) {
        assert_eq!(band.day.to_string(), day);
        assert_eq!(
            (band.low, band.median, band.high),
            (
                low.parse().unwrap(),
                median.parse().unwrap(),
                high.parse().unwrap()
            )
        );
        assert_eq!(
            (band.committed, band.worth),
            (Money::from(900), Money::from(900))
        );
    }
    assert_eq!(result.bands.len(), 5);
}
#[test]
fn growth_uses_completed_calendar_months_and_keeps_cash_separate() {
    let result = project(
        include_str!("fixtures/forecast-growth.ax"),
        "2026-01-31",
        "2027-01-31",
        1,
    );
    assert!(result.diagnostics.is_empty());
    assert_eq!(result.bands.len(), 13);
    assert!(result.bands.iter().all(|b| b.committed == Money::from(100)));
    assert_eq!(result.bands[1].worth, Money::from(200));
    assert_eq!(result.bands[2].worth, "201.67".parse::<Money>().unwrap());
    assert_eq!(
        result.bands.last().unwrap().worth,
        "210.47".parse::<Money>().unwrap()
    );
}
#[test]
fn statistical_spending_does_not_create_additional_law_effects() {
    let source = format!(
        "{}entity regulator\nlaw levy\n  on out\n  owe 1 USD to regulator by date(2026, 8, 31) as fee\n",
        include_str!("fixtures/forecast-policy.ax")
    );
    let result = project(&source, "2026-05-15", "2026-08-31", 8);
    assert_eq!(result.bands.last().unwrap().committed, Money::from(896));
    assert_eq!(result.bands.last().unwrap().worth, Money::from(900));
    assert_eq!(
        result.bands.last().unwrap().median,
        "815.35".parse::<Money>().unwrap()
    );
}

#[test]
fn pre_cancelled_forecast_has_no_projected_rows() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "policy.ax",
            include_str!("fixtures/forecast-policy.ax"),
        )],
        "2026-05-15".parse().unwrap(),
    );
    let result = forecast(
        &snapshot,
        &Spec {
            until: "2026-08-31".parse().unwrap(),
            paths: 4096,
            ..Default::default()
        },
        &AtomicBool::new(true),
    );
    assert!(result.cancelled);
    assert!(result.bands.is_empty());
    assert_eq!(result.paths, 0);
}

#[test]
fn category_history_includes_canonical_accrued_claim_pieces() {
    let source = include_str!("fixtures/forecast-policy.ax")
        .replace(
            "account checking\n",
            "entity me\n  books accrual\naccount checking\n",
        )
        .replace("checking -> shop-", "me owes shop-");
    let result = project(&source, "2026-05-15", "2026-08-31", 8);
    let band = result.bands.last().unwrap();
    assert_eq!(
        (band.low, band.median, band.high),
        (
            "789.68".parse().unwrap(),
            "819.35".parse().unwrap(),
            "839.68".parse().unwrap()
        )
    );
    assert_eq!(
        (band.committed, band.worth),
        (Money::from(900), Money::from(900))
    );
}

#[test]
fn generated_contract_claims_are_not_a_second_statistical_expense() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "policy.ax",
            "base USD\nentity me\n  books accrual\nentity vendor\npurpose consumables-z : spending\naccount checking\nopening 2026-01-01\n  checking 1000 USD\ncontract bill with vendor\n  10 USD monthly on 1 into checking #consumables-z\n  from 2026-01-01\n  due 5d\n",
        )],
        "2026-05-15".parse().unwrap(),
    );
    assert!(snapshot.run().claims.iter().any(|claim| matches!(claim.source.origin, axiom_kernel::ledger::ClaimOrigin::Generated { stream, .. } if snapshot.book().text(snapshot.book().stream(stream).contract)=="bill")));
    let result = forecast(
        &snapshot,
        &Spec {
            until: "2026-08-31".parse().unwrap(),
            paths: 8,
            ..Default::default()
        },
        &AtomicBool::new(false),
    );
    assert!(
        result
            .bands
            .iter()
            .all(|b| b.low == b.committed && b.median == b.committed && b.high == b.committed)
    );
}
