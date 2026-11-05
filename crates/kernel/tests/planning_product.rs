use axiom_kernel::{
    Money, Snapshot, Source,
    forecast::{Forecast, GoalCoverage, Spec, forecast},
    query::{Cell, Query, View},
};
use std::sync::atomic::AtomicBool;

const PLAN: &str = include_str!("fixtures/planning-product.ax");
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
fn project(snapshot: &Snapshot, text: Option<&str>, until: &str) -> Forecast {
    forecast(
        snapshot,
        &Spec {
            until: until.parse().unwrap(),
            infer: false,
            scenarios: text
                .into_iter()
                .map(|text| Source::new("book.ax", text))
                .collect(),
            ..Spec::default()
        },
        &AtomicBool::new(false),
    )
}
fn goal<'a>(result: &'a Forecast, name: &str) -> &'a axiom_kernel::forecast::GoalRow {
    result
        .goals
        .rows
        .iter()
        .find(|row| row.name == name)
        .unwrap()
}

#[test]
fn emergency_caps_exactly_and_residual_invests_native_cash_without_double_counting_securities() {
    let observed = snapshot(PLAN);
    let result = project(&observed, None, "2026-03-31");
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert!(
        result.goals.diagnostics.is_empty(),
        "{:?}",
        result.goals.diagnostics
    );
    assert_eq!(
        result
            .bands
            .iter()
            .map(|band| band.worth)
            .collect::<Vec<_>>(),
        [2900, 5000, 7100].map(Money::from)
    );
    let emergency = goal(&result, "goals/emergency");
    assert_eq!(emergency.observed.unwrap().value, Some(Money::from(1000)));
    assert_eq!(emergency.attained, Some(true));
    assert_eq!(emergency.first_observed.unwrap().to_string(), "2026-02-28");
    let fi = goal(&result, "goals/fi");
    assert_eq!(fi.planned_monthly, Some(Money::from(1000)));
    assert_eq!(fi.withdrawal, Some("0.04".parse().unwrap()));
    assert_eq!(fi.target, Money::from(300000));
    assert_eq!(fi.observed.unwrap().value, Some(Money::from(4900)));
    assert_eq!(fi.coverage, GoalCoverage::Deadline);
    assert!(fi.samples.is_none());
}

#[test]
fn spend_edits_recompute_cash_investments_and_fi_target_without_mutating_observation() {
    let observed = snapshot(PLAN);
    let revision = observed.revision().to_owned();
    let text = format!("{PLAN}\n2026-01-31 plans/living now monthly 900 USD\n");
    let changed = project(&observed, Some(&text), "2026-03-31");
    assert_eq!(changed.bands.last().unwrap().worth, Money::from(7300));
    assert_eq!(goal(&changed, "goals/fi").target, Money::from(270000));
    assert_eq!(
        goal(&changed, "goals/fi").observed.unwrap().value,
        Some(Money::from(5100))
    );
    assert_eq!(observed.revision(), revision);
    assert_eq!(observed.book().sources()[0].text(), PLAN);
    let late = format!(
        "{PLAN}\nentity plans/late : forecast-plan-line\n  lane spend\n  monthly 25 USD\ncontract plans/late/payment with merchant\n  (plans/late.monthly) monthly on 26 from checking\n  from 2026-02-01\n"
    );
    let added = project(&observed, Some(&late), "2026-03-31");
    assert!(added.diagnostics.is_empty(), "{:?}", added.diagnostics);
    assert_eq!(added.bands.last().unwrap().worth, Money::from(7050));
    assert_eq!(goal(&added, "goals/fi").target, Money::from(307500));
    assert_eq!(
        goal(&added, "goals/fi").observed.unwrap().value,
        Some(Money::from(4850))
    );
}

#[test]
fn source_plan_table_is_exact_and_dated_and_allowances_do_not_post() {
    let observed = snapshot(PLAN);
    let query = Query {
        view: View::Planning,
        ..Query::default()
    };
    let table = observed.query(&query);
    assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
    assert_eq!(table.rows.len(), 13);
    let amount = |caption: &str| {
        table
            .rows
            .iter()
            .find_map(|row| {
                let cells = &table.cells[row.cells.start as usize..row.cells.end as usize];
                match (&cells[1], &cells[3]) {
                    (Cell::Text(text), Cell::Amount { value, .. }) if text == caption => {
                        Some(*value)
                    }
                    _ => None,
                }
            })
            .unwrap()
    };
    assert_eq!(amount("Unassigned before routing"), Money::from(875));
    assert_eq!(amount("External match"), Money::from(100));
    let authored = PLAN.split_once("entity plans/pay").unwrap().0;
    let only_allowance = snapshot(&format!("{authored}budget groceries 50000 USD monthly\n"));
    assert_eq!(
        project(&only_allowance, None, "2026-03-31")
            .bands
            .last()
            .unwrap()
            .worth,
        Money::from(2900)
    );
}

#[test]
fn stock_reads_exact_native_quantity_in_the_outgoing_inventory_phase() {
    let text = "use std\nbase USD\nentity merchant\ncommodity FUND : security\naccount checking : bank\n  law inspect\n    on out\n    count stock(checking, USD) as before-cash\n    count stock(checking, FUND) as before-units\nopening 2026-01-01\n  checking 100 USD\n  checking 5 FUND basis 50 USD\n2026-01-01 FUND = 10 USD\n2026-01-10 checking -> merchant 40 USD\n";
    let observed = snapshot(text);
    let run = observed.run();
    let name = observed.book().names();
    assert_eq!(
        run.counted(name.get("before-cash").unwrap(), 2026),
        Some(Money::from(100))
    );
    // The ordinary count instruction values the five units once, at 10 USD.
    assert_eq!(
        run.counted(name.get("before-units").unwrap(), 2026),
        Some(Money::from(50))
    );
}

#[test]
fn selected_goal_missing_prices_and_invalid_withdrawal_are_typed_unavailable() {
    let unpriced = PLAN.replace("2026-01-01 FUND = 10 USD\n", "");
    let observed = snapshot(&unpriced);
    let result = project(&observed, None, "2026-01-31");
    assert!(
        result.goals.diagnostics.is_empty(),
        "{:?}",
        result.goals.diagnostics
    );
    assert!(matches!(
        goal(&result, "goals/fi").coverage,
        GoalCoverage::Unavailable(_)
    ));
    assert!(goal(&result, "goals/fi").observed.unwrap().value.is_none());
    let invalid = snapshot(&PLAN.replace("withdrawal 4%", "withdrawal 0%"));
    let result = project(&invalid, None, "2026-03-31");
    assert!(result.goals.rows.iter().all(|row| row.name != "goals/fi"));
    assert!(
        result
            .goals
            .diagnostics
            .iter()
            .any(|error| error.diagnostic.message.contains("withdrawal fraction"))
    );
}

#[test]
fn selected_observers_do_not_change_finance_and_fi_uses_the_same_owner_allocation() {
    let observed = snapshot(PLAN);
    let plain = snapshot(PLAN.split_once("entity goals/emergency").unwrap().0);
    assert_eq!(
        serde_json::to_value(project(&observed, None, "2026-03-31").bands).unwrap(),
        serde_json::to_value(project(&plain, None, "2026-03-31").bands).unwrap()
    );
    let source = format!(
        "entity alex\nentity sam\n{}",
        PLAN.replace(
            "account checking : bank\n",
            "account checking : bank\n  owner alex 50%, sam 50%\n"
        )
        .replace(
            "account savings : bank\n",
            "account savings : bank\n  owner alex\n"
        )
        .replace(
            "account retirement : brokerage\n",
            "account retirement : brokerage\n  owner sam\n"
        )
    );
    let scoped = snapshot(&source);
    let result = forecast(
        &scoped,
        &Spec {
            until: scoped.at(),
            owner: Some("alex".into()),
            infer: false,
            ..Spec::default()
        },
        &AtomicBool::new(false),
    );
    let fi = goal(&result, "goals/fi");
    assert_eq!(fi.planned_monthly, Some(Money::from(500)));
    assert_eq!(fi.target, Money::from(150000));
    assert_eq!(fi.observed.unwrap().value, Some(Money::from(500)));
}
