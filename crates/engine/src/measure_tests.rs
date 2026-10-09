//! Measures are dated, non-moving facts that can fire purpose laws.

use axiom_model::{Amount, Cause};

use crate::source_tests::{day, with_run};

#[test]
fn purpose_laws_value_measure_quantities_at_the_measure_date_without_moving_money() {
    let source = r#"
base USD
commodity USD
  precision 2
commodity MI : measure
  precision 0

2025-01-01 MI = 0.70 USD
2025-01-15 MI = 0.725 USD

entity me
purpose business-mile
  law standard-mileage
    on flow
    count value(amount, USD) as business-expenses

2025-01-10 me used 10 MI #business-mile "January miles"
2025-02-10 me used 20 MI #business-mile "February miles"
"#;

    // The run's requested date precedes the second measure. Its journal fact
    // extends the horizon, and the second amount uses the latest price at its
    // own date.
    with_run(source, day(2025, 1, 20), |book, run| {
        assert_eq!(run.horizon, day(2025, 2, 10));
        assert!(run.records.diagnostics.is_empty(), "{:?}", run.records.diagnostics);
        assert!(run.holdings.is_empty(), "a measure records no money movement");
        let effects = &run.records.effects;
        assert_eq!(effects.len(), 2);
        assert_eq!(effects[0].amount, Amount::new(axiom_core::Qty(700), book.base));
        assert_eq!(effects[1].amount, Amount::new(axiom_core::Qty(1_450), book.base));
        assert_eq!(effects[0].day, day(2025, 1, 10));
        assert_eq!(effects[1].day, day(2025, 2, 10));
        assert_eq!(effects[0].cause, Cause::Measure(axiom_core::Id::new(0)));
        assert_eq!(effects[1].cause, Cause::Measure(axiom_core::Id::new(1)));
    });
}

#[test]
fn a_measure_purpose_law_reports_a_missing_price_at_its_dated_event() {
    let source = r#"
base USD
commodity USD
  precision 2
commodity MI : measure
  precision 0

entity me
purpose business-mile
  law standard-mileage
    on flow
    count value(amount, USD) as business-expenses

2025-01-10 me used 10 MI #business-mile "unpriced miles"
"#;

    with_run(source, day(2025, 1, 10), |_, run| {
        assert!(run.records.effects.is_empty(), "a failed value conversion must not count");
        assert_eq!(run.records.diagnostics.len(), 1, "{:?}", run.records.diagnostics);
        assert_eq!(run.records.diagnostics[0].code, "no-price");
    });
}
