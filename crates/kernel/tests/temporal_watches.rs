use axiom_kernel::*;
fn check(source: &str, expected: &[(&str, i64)]) {
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-12-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    for &(line, amount) in expected {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get(line).unwrap(), 2026)
                .unwrap_or(Money::ZERO),
            Money::from(amount),
            "{line}"
        );
    }
}
#[test]
fn extrema_keep_only_the_immediate_carry_across_months_and_years() {
    let source = include_str!("fixtures/frontier-extrema.ax");
    let lines = [
        "month-high",
        "month-low",
        "year-high",
        "year-low",
        "all-high",
        "all-low",
    ];
    for (at, year, expected) in [
        ("2026-12-31", 2026, [257, 220, 620, 215, 620, 0]),
        ("2027-01-31", 2027, [20, 17, 20, 17, 155, 0]),
    ] {
        let snapshot = Snapshot::new(vec![Source::new("book.ax", source)], at.parse().unwrap());
        assert!(!snapshot.run().has_errors());
        for (line, amount) in lines.into_iter().zip(expected) {
            assert_eq!(
                snapshot
                    .run()
                    .counted(snapshot.book().names().get(line).unwrap(), year)
                    .unwrap_or_default(),
                Money::from(amount),
                "{at}: {line}"
            );
        }
    }
}

#[test]
fn captured_let_values_are_combined_with_later_financial_states() {
    let source = include_str!("fixtures/temporal-watches/captured-local.ax");
    check(source, &[("observed", 250)]);
    check(
        &source.replace("peak(prior - self.balance", "low(prior - self.balance"),
        &[("observed", -600)],
    );
    check(
        &source.replace("peak(prior - self.balance", "peak(prior"),
        &[("observed", 600)],
    );
}
#[test]
fn intraday_extrema_include_unselected_potential_roots() {
    check(
        include_str!("fixtures/temporal-watches/unselected-potential.ax"),
        &[("observed", 120)],
    );
    check(
        include_str!("fixtures/temporal-watches/intraday.ax"),
        &[("observed", 200)],
    );
}
#[test]
fn nested_days_are_independent_of_unrelated_observers() {
    for source in [
        include_str!("fixtures/temporal-watches/nested-days.ax"),
        include_str!("fixtures/temporal-watches/nested-days-observer.ax"),
    ] {
        check(source, &[("observed", 31)]);
    }
}
#[test]
fn timeless_ever_is_bounded_by_the_actual_occasion() {
    check(
        include_str!("fixtures/temporal-watches/timeless-ever.ax"),
        &[("first-year", 2026), ("observed", 1)],
    );
}
#[test]
fn declaration_order_keeps_shadowed_locals_and_separate_call_roots() {
    check(
        include_str!("fixtures/temporal-watches/captured-order.ax"),
        &[("observed", 250), ("second", 850)],
    );
}
#[test]
fn window_carries_and_final_daily_states_cross_month_boundaries() {
    check(
        include_str!("fixtures/temporal-watches/month-boundary.ax"),
        &[("highest", 2300), ("lowest", 2050), ("observed", 334)],
    );
}
#[test]
fn outgoing_root_history_and_current_value_precede_inventory_relief() {
    check(
        include_str!("fixtures/temporal-watches/outgoing-low.ax"),
        &[("observed", 100)],
    );
}
#[test]
fn purpose_flow_watch_keeps_the_exact_owner_inside_a_household() {
    check(
        include_str!("fixtures/temporal-watches/owner-phases.ax"),
        &[("observed", 110)],
    );
}
#[test]
fn inherited_occurrence_header_codes_still_select_actual_watch_calls() {
    let source = include_str!("fixtures/inherited-header-code.ax")
        .replace("value(amount, USD)", "value(peak(self.balance, year), USD)");
    check(&source, &[("kept", 200)]);
}
#[test]
fn a_failed_group_rewinds_both_root_samples_and_evaluated_local_captures() {
    let source = "base USD\nentity client\nasset building\naccount checking\n  law inspect\n    on in\n    let prior = self.balance\n    count value(peak(self.balance, year), USD) as highest\n    count value(peak(prior - self.balance, year), USD) as observed\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking <- client (40 USD) ^a ^batch\n2026-01-05 checking -> building (60 USD) ^b ^batch\n2026-01-06 ^batch settled\n2026-01-07 client -> checking 5 USD\n";
    let s = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-12-31".parse().unwrap(),
    );
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>(),
        vec![Code::WrongKind]
    );
    for (name, expected) in [("highest", 105), ("observed", 0)] {
        assert_eq!(
            s.run()
                .counted(s.book().names().get(name).unwrap(), 2026)
                .unwrap_or_default(),
            Money::from(expected)
        );
    }
}

#[test]
fn asset_parts_keep_both_their_root_and_local_capture_identities() {
    check(
        include_str!("fixtures/temporal-watches/asset-parts.ax"),
        &[("highest", 180), ("observed", 180)],
    );
}
#[test]
fn dated_values_and_fx_quotes_are_sampled_without_a_flow_that_day() {
    check(
        include_str!("fixtures/temporal-watches/dated-property.ax"),
        &[("observed", 200)],
    );
    check(
        include_str!("fixtures/temporal-watches/fx-quotes.ax"),
        &[("observed", 200)],
    );
}
#[test]
fn empty_captures_keep_builtin_and_numeric_semantics_before_the_first_let() {
    check(
        include_str!("fixtures/temporal-watches/empty-min.ax"),
        &[("observed", 160)],
    );
    check(
        include_str!("fixtures/temporal-watches/empty-up-to.ax"),
        &[("observed", 160)],
    );

    check(
        include_str!("fixtures/temporal-watches/empty-abs.ax"),
        &[("observed", 360)],
    );
    check(
        include_str!("fixtures/temporal-watches/empty-value.ax"),
        &[("observed", 0)],
    );
}

#[test]
fn outgoing_inventory_capture_does_not_rewind_the_current_claim_phase() {
    check(
        include_str!("fixtures/temporal-watches/claims-current.ax"),
        &[("observed", 940)],
    );
}
