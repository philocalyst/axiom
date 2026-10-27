use axiom_kernel::{
    Code, Money, Snapshot, Source,
    forecast::{Forecast, GoalCoverage, GoalMetric, GoalRow, Spec, forecast},
    query::Query,
};
use std::sync::atomic::AtomicBool;

fn snapshot(text: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", text)], at.parse().unwrap())
}
fn project(snapshot: &Snapshot, until: &str, paths: u32, infer: bool) -> Forecast {
    forecast(
        snapshot,
        &Spec {
            until: until.parse().unwrap(),
            paths,
            infer,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    )
}
fn intent(name: &str, target: &str, due: &str, metric: &str) -> String {
    format!(
        "entity goals/{name} : forecast-goal\n  target {target}\n  due {due}\n  metric {metric}\n"
    )
}
fn row<'a>(result: &'a Forecast, name: &str) -> &'a GoalRow {
    result
        .goals
        .rows
        .iter()
        .find(|row| row.name == format!("goals/{name}"))
        .unwrap()
}
const CASH: &str = "use std\nuse planning\nbase USD\naccount checking : bank\nopening 2026-01-01\n  checking 700 USD\n";

#[test]
fn planning_is_optional_and_observation_changes_no_financial_output() {
    let ordinary = snapshot("base USD\naccount checking\n", "2026-01-31");
    assert!(
        !ordinary
            .book()
            .all_sources()
            .any(|source| source.path().contains("planning"))
    );
    let plain = project(&ordinary, "2026-03-31", 17, true);
    assert!(plain.goals.is_empty());
    assert!(serde_json::to_value(plain).unwrap().get("goals").is_none());

    let history = format!(
        "use planning\n{}",
        include_str!("fixtures/forecast-policy.ax")
    );
    let base = snapshot(&history, "2026-05-15");
    let with = snapshot(
        &format!(
            "{history}{}{}{}",
            intent("liquid", "900 USD", "2026-08-31", "liquid"),
            intent("worth", "900 USD", "2026-08-31", "worth"),
            intent("floor", "-1000 USD", "2026-08-31", "liquid")
        ),
        "2026-05-15",
    );
    let before = serde_json::to_value(with.query(&Query::default())).unwrap();
    let control = project(&base, "2026-08-31", 17, true);
    let observed = project(&with, "2026-08-31", 17, true);
    assert_eq!(
        serde_json::to_value(&control.bands).unwrap(),
        serde_json::to_value(&observed.bands).unwrap()
    );
    assert_eq!(control.diagnostics, observed.diagnostics);
    assert_eq!(control.paths, observed.paths);
    assert_eq!(
        before,
        serde_json::to_value(with.query(&Query::default())).unwrap()
    );
    let liquid = row(&observed, "liquid");
    let samples = liquid.samples.unwrap();
    assert_eq!(
        (samples.attained, samples.ever_observed, samples.evaluated),
        (0, 24, 24)
    );
    assert_eq!(liquid.first_observed.unwrap().to_string(), "2026-05-15");
    assert_eq!(liquid.attained, Some(true)); // The committed path is a different observation.
    assert_eq!(row(&observed, "worth").metric, GoalMetric::Worth);
    assert!(row(&observed, "worth").samples.is_none());
    let floor = row(&observed, "floor").samples.unwrap();
    assert_eq!(
        (floor.attained, floor.ever_observed, floor.evaluated),
        (24, 24, 24)
    );
}

#[test]
fn deadline_stock_can_fall_after_an_observed_crossing_and_signed_floors_are_valid() {
    let source = format!(
        "{CASH}2026-02-10 checking -> vendor 200 USD\n{}{}{}",
        intent("home", "600 USD", "2026-03-31", "liquid"),
        intent("floor", "-1000 USD", "2026-03-31", "worth"),
        intent("short", "500.01 USD", "2026-03-31", "liquid")
    );
    let result = project(&snapshot(&source, "2026-01-31"), "2026-03-31", 4096, false);
    assert!(result.goals.diagnostics.is_empty());
    let home = row(&result, "home");
    assert_eq!(home.first_observed.unwrap().to_string(), "2026-01-31");
    assert_eq!(home.coverage, GoalCoverage::Deadline);
    assert_eq!(home.observed.unwrap().value, Some(Money::from(500)));
    assert_eq!(home.attained, Some(false));
    assert!(home.samples.is_none()); // Requested paths are not evidence of active sampling.
    assert_eq!(row(&result, "floor").attained, Some(true));
    assert_eq!(row(&result, "short").attained, Some(false));
}

#[test]
fn off_grid_and_horizon_coverage_never_claim_deadline_attainment() {
    let source = format!(
        "{CASH}{}{}",
        intent("off", "600 USD", "2026-02-15", "liquid"),
        intent("later", "600 USD", "2026-04-30", "liquid")
    );
    let result = project(&snapshot(&source, "2026-01-31"), "2026-03-31", 0, false);
    let off = row(&result, "off");
    assert_eq!(off.coverage, GoalCoverage::OffGrid);
    assert_eq!(off.observed.unwrap().day.to_string(), "2026-01-31");
    assert!(off.attained.is_none());
    let later = row(&result, "later");
    assert_eq!(later.coverage, GoalCoverage::Horizon);
    assert_eq!(later.observed.unwrap().day.to_string(), "2026-03-31");
    assert!(later.attained.is_none());
    assert_eq!(
        result
            .bands
            .iter()
            .map(|band| band.day.to_string())
            .collect::<Vec<_>>(),
        ["2026-01-31", "2026-02-28", "2026-03-31"]
    );
}

#[test]
fn origin_deadline_and_pre_cancelled_projection_have_explicit_coverage() {
    let source = format!("{CASH}{}", intent("now", "700 USD", "2026-01-31", "liquid"));
    let book = snapshot(&source, "2026-01-31");
    let result = project(&book, "2026-01-31", 8, false);
    assert_eq!(row(&result, "now").attained, Some(true));
    let cancelled = forecast(
        &book,
        &Spec {
            until: "2026-03-31".parse().unwrap(),
            ..Spec::default()
        },
        &AtomicBool::new(true),
    );
    assert!(cancelled.cancelled);
    assert!(cancelled.goals.is_empty()); // Pre-cancellation skips discovery and evaluation.
}

#[test]
fn typed_source_adapter_uses_effective_properties_and_reports_units_and_windows() {
    let source = format!(
        "{CASH}{}  name \"House deposit\"\n2026-01-15 goals/home now target 800 USD\n{}{}",
        intent("home", "600 USD", "2026-03-31", "liquid"),
        intent("eur", "600 EUR", "2026-03-31", "liquid"),
        intent("past", "600 USD", "2026-01-01", "liquid")
    );
    let result = project(&snapshot(&source, "2026-01-31"), "2026-03-31", 0, false);
    let goal = row(&result, "home");
    assert_eq!(goal.target, Money::from(800));
    assert_eq!(goal.caption.as_deref(), Some("House deposit"));
    assert_eq!(goal.attained, Some(false));
    assert_eq!(result.goals.rows.len(), 1);
    assert_eq!(
        result
            .goals
            .diagnostics
            .iter()
            .map(|diagnostic| diagnostic.diagnostic.code)
            .collect::<Vec<_>>(),
        [Code::UnitMismatch, Code::InvalidDate]
    );
    assert!(
        result
            .goals
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.path == "book.ax")
    );
}

#[test]
fn goal_diagnostic_uses_the_actual_amendment_and_property_views_share_one_winner() {
    let source = format!(
        "{CASH}{}",
        intent("home", "600 USD", "2026-03-31", "liquid")
    );
    let change = "2026-01-15 goals/home now target 600 EUR until 2026-01-20\n";
    let book = Snapshot::new(
        vec![
            Source::new("book.ax", source),
            Source::new("plan-change.ax", change),
        ],
        "2026-01-18".parse().unwrap(),
    );
    let name = book.book().names().get("goals/home").unwrap();
    for (day, unit, file) in [
        ("2026-01-01", "USD", 0),
        ("2026-01-15", "EUR", 1),
        ("2026-01-21", "USD", 0),
    ] {
        let day = day.parse().unwrap();
        let located = book.book().property_at_source(name, "target", day).unwrap();
        let ordinary = book.book().property_at(name, "target", day).unwrap();
        assert_eq!(format!("{:?}", located.value), format!("{ordinary:?}"));
        let value = match located.value {
            axiom_kernel::PropertyRef::Value(value) => value,
            axiom_kernel::PropertyRef::Expression(id) => book
                .book()
                .expression(id)
                .evaluate(&axiom_kernel::expr::Constant(book.book()))
                .unwrap(),
        }
        .quantity(book.book().base(), 2)
        .unwrap();
        assert_eq!(value.value, Money::from(600));
        assert_eq!(book.book().text(value.unit), unit);
        assert_eq!(located.location.file, file);
    }
    let located = book
        .book()
        .property_at_source(name, "target", book.at())
        .unwrap();
    let result = project(&book, "2026-03-31", 0, false);
    let error = &result.goals.diagnostics[0];
    assert_eq!(error.path, "plan-change.ax");
    assert_eq!(error.diagnostic.location, located.location);
    assert_eq!(
        error.diagnostic.location.span,
        axiom_kernel::Span::new(0, change.len())
    );
    assert_eq!(error.diagnostic.code, Code::UnitMismatch);
    let runs: Vec<_> = book
        .book()
        .property_segments(
            name,
            "target",
            "2026-01-01".parse().unwrap(),
            "2026-01-31".parse().unwrap(),
        )
        .collect();
    assert_eq!(
        runs.iter()
            .map(|(from, until, _)| (from.to_string(), until.to_string()))
            .collect::<Vec<_>>(),
        [
            ("2026-01-01".into(), "2026-01-14".into()),
            ("2026-01-15".into(), "2026-01-20".into()),
            ("2026-01-21".into(), "2026-01-31".into())
        ]
    );
    for (from, _, value) in runs {
        assert_eq!(
            format!("{value:?}"),
            format!(
                "{:?}",
                book.book()
                    .property_at_source(name, "target", from)
                    .map(|view| view.value)
            )
        );
    }
}

#[test]
fn compiler_schema_errors_do_not_become_valid_goals_and_law_failures_do_not_censor_lanes() {
    let invalid = format!("{CASH}{}", intent("bare", "600", "2026-03-31", "liquid"));
    let result = project(&snapshot(&invalid, "2026-01-31"), "2026-03-31", 0, false);
    assert!(result.goals.rows.is_empty());
    assert_eq!(result.goals.diagnostics[0].diagnostic.code, Code::WrongKind);

    let source = format!(
        "use planning\n{}{}",
        include_str!("fixtures/forecast-policy.ax"),
        intent("liquid", "850 USD", "2026-08-31", "liquid")
    );
    let control = project(&snapshot(&source, "2026-05-15"), "2026-08-31", 17, true);
    let failed = format!("{source}law aspirational\n  by 2026-08-31\n  require false\n");
    let result = project(&snapshot(&failed, "2026-05-15"), "2026-08-31", 17, true);
    assert!(
        result
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Law)
    );
    assert!(result.goals.diagnostics.is_empty());
    assert_eq!(
        row(&control, "liquid").samples,
        row(&result, "liquid").samples
    );
    assert_eq!(row(&result, "liquid").samples.unwrap().evaluated, 24);
}

#[test]
fn quote_completeness_is_metric_specific_and_unknown_quantity_is_not_zero() {
    let unpriced = format!(
        "{CASH}account brokerage\ncommodity GEM\nopening 2026-01-01\n  brokerage 2 GEM\n{}{}",
        intent("liquid", "600 USD", "2026-01-31", "liquid"),
        intent("worth", "600 USD", "2026-01-31", "worth")
    );
    let result = project(&snapshot(&unpriced, "2026-01-31"), "2026-01-31", 0, false);
    assert_eq!(row(&result, "liquid").attained, Some(true));
    assert_eq!(
        row(&result, "worth").coverage,
        GoalCoverage::Unavailable(Code::MissingPrice)
    );
    assert!(row(&result, "worth").observed.unwrap().value.is_none());

    let partial = format!(
        "{CASH}account euros\n2026-01-01 EUR = 2 USD\n2026-01-02 checking ? USD -> euros 10 EUR\n{}{}",
        intent("liquid", "600 USD", "2026-01-31", "liquid"),
        intent("worth", "600 USD", "2026-01-31", "worth")
    );
    let book = snapshot(&partial, "2026-01-31");
    assert!(
        book.run()
            .postings
            .iter()
            .any(|posting| posting.outgoing(book.run()).known().is_none())
    );
    let result = project(&book, "2026-01-31", 0, false);
    for goal in &result.goals.rows {
        assert_eq!(goal.coverage, GoalCoverage::Unavailable(Code::Inference));
        assert!(goal.attained.is_none() && goal.observed.unwrap().value.is_none());
    }

    let only_investment_unknown = format!(
        "{CASH}account brokerage\ncommodity GEM\n2026-01-01 GEM = 2 USD\n2026-01-02 checking 100 USD -> brokerage ? GEM\n{}{}",
        intent("liquid", "600 USD", "2026-01-31", "liquid"),
        intent("worth", "600 USD", "2026-01-31", "worth")
    );
    let result = project(
        &snapshot(&only_investment_unknown, "2026-01-31"),
        "2026-01-31",
        0,
        false,
    );
    assert_eq!(row(&result, "liquid").attained, Some(true));
    assert_eq!(
        row(&result, "worth").coverage,
        GoalCoverage::Unavailable(Code::Inference)
    );
}

#[test]
fn negative_stock_is_compared_to_a_signed_floor_without_progress_ratio_policy() {
    let source = format!(
        "{}{}{}",
        CASH.replace("700 USD", "-1100 USD"),
        intent("above", "-1000 USD", "2026-01-31", "worth"),
        intent("below", "-1200 USD", "2026-01-31", "worth")
    );
    let result = project(&snapshot(&source, "2026-01-31"), "2026-01-31", 0, false);
    assert!(result.goals.diagnostics.is_empty());
    assert_eq!(row(&result, "above").attained, Some(false));
    assert_eq!(row(&result, "below").attained, Some(true));
}

#[test]
fn archived_intents_follow_generic_active_state_at_the_forecast_origin() {
    let source = format!(
        "{CASH}{}  active false\n{}  active false\n2026-01-15 goals/reactivated now active true\n",
        intent("archived", "600 USD", "2026-01-01", "liquid"),
        intent("reactivated", "600 USD", "2026-03-31", "liquid")
    );
    let earlier = project(&snapshot(&source, "2026-01-01"), "2026-03-31", 0, false);
    assert!(earlier.goals.is_empty()); // A later activation does not create a new episode mid-projection.
    let later = project(&snapshot(&source, "2026-01-31"), "2026-03-31", 0, false);
    assert!(later.goals.diagnostics.is_empty()); // The archived expired deadline is not current intent.
    assert_eq!(later.goals.rows.len(), 1);
    assert_eq!(row(&later, "reactivated").attained, Some(true));
}

#[test]
fn scope_and_scenario_source_identity_remain_explicit() {
    let source = "use std\nuse planning\nbase USD\nentity alex\nentity sam\naccount checking\n  owner alex 50%, sam 50%\nopening 2026-01-01\n  checking 1000 USD\n";
    let book = snapshot(source, "2026-01-31");
    let scenario = Source::new(
        "plans/goal.ax",
        intent("shared", "600 USD", "2026-01-31", "liquid"),
    );
    let result = forecast(
        &book,
        &Spec {
            until: book.at(),
            owner: Some("alex".into()),
            scenarios: vec![scenario],
            infer: false,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    let goal = row(&result, "shared");
    assert_eq!(goal.path, "plans/goal.ax");
    assert_eq!(goal.observed.unwrap().value, Some(Money::from(500)));
    assert_eq!(goal.attained, Some(false));
    assert!(
        serde_json::to_string(&result)
            .unwrap()
            .contains("goals/shared")
    );
    assert_eq!(book.book().sources().len(), 1);
}

#[cfg(feature = "parallel")]
#[test]
fn independent_sampling_and_goal_reductions_do_not_depend_on_worker_schedule() {
    let source = format!(
        "use planning\n{}{}",
        include_str!("fixtures/forecast-policy.ax"),
        intent("liquid", "850 USD", "2026-08-31", "liquid")
    );
    let book = snapshot(&source, "2026-05-15");
    let run = |threads| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| serde_json::to_value(project(&book, "2026-08-31", 4096, true)).unwrap())
    };
    assert_eq!(run(1), run(4));
}
