//! A complete explicit plan is source, not another financial simulator.
use axiom_kernel::{
    Money, Snapshot, Source,
    forecast::{Forecast, Spec, forecast},
};
use std::sync::atomic::AtomicBool;

const PLAN: &str = include_str!("fixtures/planned-cashflow.ax");

fn snapshot(text: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", text)],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}

fn project(snapshot: &Snapshot, scenarios: Vec<Source>) -> Forecast {
    let result = forecast(
        snapshot,
        &Spec {
            until: "2026-03-31".parse().unwrap(),
            // A complete explicit plan must not add an inferred spending model.
            infer: false,
            scenarios,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert!(!result.cancelled);
    result
}

fn bands(result: &Forecast) -> serde_json::Value {
    serde_json::to_value(&result.bands).unwrap()
}

#[test]
fn complete_plan_uses_the_same_financial_path_as_explicit_events() {
    let (facts, _) = PLAN.split_once("contract plan-salary").unwrap();
    let mut events = facts.to_owned();
    for month in ["02", "03"] {
        events.push_str(&format!(
            "2026-{month}-01 employer -> checking 3000 USD\n\
             2026-{month}-01 employer -> retirement 100 USD\n\
             2026-{month}-15 checking -> merchant 1000 USD #living\n\
             2026-{month}-20 checking -> savings 500 USD\n"
        ));
    }
    let planned = project(&snapshot(PLAN), Vec::new());
    let authored = project(&snapshot(&events), Vec::new());
    assert_eq!(bands(&planned), bands(&authored));
    assert_eq!(
        planned
            .bands
            .iter()
            .map(|band| band.worth)
            .collect::<Vec<_>>(),
        [1000, 3100, 5200].map(Money::from)
    );
}

#[test]
fn an_allowance_does_not_opt_into_consumption() {
    let (facts, _) = PLAN.split_once("contract plan-salary").unwrap();
    let result = project(&snapshot(facts), Vec::new());
    assert!(
        result
            .bands
            .iter()
            .all(|band| band.worth == Money::from(1000))
    );
}

#[test]
fn scenario_edits_share_the_source_boundary_and_preserve_the_observed_book() {
    let observed = snapshot(PLAN);
    let revision = observed.revision().to_owned();
    let before = format!("{:?}", observed.run());
    let ordinary = project(&observed, Vec::new());
    let overlay = |text: String| project(&observed, vec![Source::new("book.ax", text)]);

    // Moving more cash between owned holdings changes neither stock nor spending.
    assert_eq!(
        bands(&ordinary),
        bands(&overlay(PLAN.replace("2026 500 USD", "2026 1500 USD")))
    );
    let more_consumption = overlay(PLAN.replacen("2026 1000 USD", "2026 2000 USD", 1));
    assert_eq!(
        more_consumption.bands.last().unwrap().worth,
        Money::from(3200)
    );
    let no_match = overlay(PLAN.replace("2026 100 USD", "2026 0 USD"));
    assert_eq!(no_match.bands.last().unwrap().worth, Money::from(5000));

    assert_eq!(observed.revision(), revision);
    assert_eq!(observed.book().sources()[0].text(), PLAN);
    assert_eq!(format!("{:?}", observed.run()), before);
    assert_eq!(bands(&project(&observed, Vec::new())), bands(&ordinary));
}
