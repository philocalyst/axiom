use axiom_kernel::{ledger::EffectKind, *};
fn snapshot(steps: &str, lines: &str, at: &str) -> Snapshot {
    let source = format!(
        "base USD\naccount checking\nentity insurer\nentity treasury\npurpose future-premium : spending\n  law cap\n    on flow\n{steps}opening 2026-01-01\n  checking 1000 USD\n{lines}"
    );
    Snapshot::new(vec![Source::new("reach.ax", source)], at.parse().unwrap())
}
const FUTURE: &str = "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02\n";
const CHECK: &str = "    warn value(total(month), USD) <= 100 USD\n";
#[test]
fn future_kind_totals_share_literal_and_captured_binding_rules() {
    for kind in ["bank", "if true then chosen else cash"] {
        let source = format!(
            "base USD\nkind custom-bank : bank\naccount checking : custom-bank\n  law cap\n    on out\n    let bank = 1 USD\n    let chosen = self.kind\n    count bank as once\n    warn total(out, month, {kind}) <= 100 USD\nentity insurer\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> insurer 180 USD for 2026-02\n2026-01-06 checking -> insurer 1 USD for 2026-02\n"
        );
        let s = Snapshot::new(
            vec![Source::new("kinds.ax", source)],
            "2026-02-02".parse().unwrap(),
        );
        clean(&s);
        assert_eq!(warnings(&s), 1, "{kind}");
        assert_eq!(
            s.run().counted(s.book().names().get("once").unwrap(), 2026),
            Some(Money::from(2)),
            "future checks must not replay the actual Count"
        );
    }
}
fn warnings(s: &Snapshot) -> usize {
    s.run()
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::Law && d.severity == Severity::Warning)
        .count()
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
#[test]
fn initial_checks_read_the_full_current_requested_window() {
    let s = snapshot(
        CHECK,
        "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-01\n",
        "2026-01-05",
    );
    clean(&s);
    assert_eq!(warnings(&s), 1);
    let before = snapshot(CHECK, FUTURE, "2026-01-31");
    clean(&before);
    assert_eq!(warnings(&before), 0);
}
#[test]
fn known_future_support_reaches_once_without_replaying_surrounding_effects() {
    let steps = format!("    count 1 USD as before\n{CHECK}    count 2 USD as after\n");
    for at in ["2026-02-01", "2026-02-02"] {
        let s = snapshot(&steps, FUTURE, at);
        clean(&s);
        assert_eq!(warnings(&s), 1);
        let counts: Vec<_> = s
            .run()
            .effects
            .iter()
            .filter(|e| e.kind == EffectKind::Count)
            .map(|e| e.quantity.value)
            .collect();
        assert_eq!(counts, vec![Money::ONE, Money::from(2)]);
    }
}
#[test]
fn failed_initial_guards_and_frozen_aliases_do_not_create_subscriptions() {
    for steps in [
        format!("    when 1 > 2\n{CHECK}"),
        format!("    when date >= date(2026, 2, 1)\n{CHECK}"),
        "    let observed = total(month)\n    warn value(observed, USD) <= 100 USD\n".into(),
        "    let unused = total(month)\n    warn 1 USD <= 2 USD\n".into(),
        "    warn true or value(total(month), USD) <= 100 USD\n".into(),
    ] {
        let s = snapshot(&steps, FUTURE, "2026-02-02");
        clean(&s);
        assert_eq!(warnings(&s), 0, "{steps}");
    }
}
#[test]
fn captured_lets_are_frozen_and_guards_keep_their_original_ordered_prefix() {
    let steps = "    let gate = 1\n    when gate == 1\n    let gate = 2\n    let ceiling = if date < date(2026, 2, 1) then 100 USD else 200 USD\n    warn value(total(month), USD) <= ceiling\n";
    let s = snapshot(steps, FUTURE, "2026-02-01");
    clean(&s);
    assert_eq!(warnings(&s), 1);
}
#[test]
fn entered_guards_can_close_the_future_check_without_replaying_a_let() {
    let steps = format!("    when date < date(2026, 2, 1)\n    let ceiling = 100 USD\n{CHECK}");
    let s = snapshot(&steps, FUTURE, "2026-02-01");
    clean(&s);
    assert_eq!(warnings(&s), 0);
}
#[test]
fn a_failed_future_check_runs_only_its_reparation() {
    let steps = "    owe 2 USD to treasury as original\n    require value(total(month), USD) <= 100 USD else owe 1 USD to treasury as failed\n    count 3 USD as once\n";
    let s = snapshot(steps, FUTURE, "2026-02-02");
    clean(&s);
    let owed: Vec<_> = s
        .run()
        .effects
        .iter()
        .filter(|e| matches!(e.kind, EffectKind::Owe | EffectKind::Penalty))
        .map(|e| (e.occurred, e.quantity.value))
        .collect();
    assert_eq!(
        owed,
        vec![
            ("2026-01-05".parse().unwrap(), Money::from(2)),
            ("2026-02-01".parse().unwrap(), Money::ONE)
        ]
    );
    assert_eq!(
        s.run()
            .effects
            .iter()
            .filter(|e| e.kind == EffectKind::Count)
            .count(),
        1
    );
}
#[test]
fn an_explicit_purpose_can_reach_support_from_an_earlier_source() {
    let steps = "    warn value(total(#fee, month), USD) <= 100 USD\n";
    let lines = "purpose fee : spending\n2026-01-05 checking -> insurer 180 USD #fee for 2026-02\n2026-01-06 checking -> insurer 1 USD #future-premium\n";
    let s = snapshot(steps, lines, "2026-02-01");
    clean(&s);
    assert_eq!(warnings(&s), 1);
}

#[test]
fn a_failed_payment_group_removes_future_subscriptions() {
    let source = "base USD\nentity client\nasset building\naccount checking\n  law cap\n    on in\n    warn total(in, month) <= 10 USD\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking <- client (40 USD) ^a ^batch for 2026-02\n2026-01-05 checking -> building (60 USD) ^b ^batch\n2026-01-06 ^batch settled\n";
    let s = Snapshot::new(
        vec![Source::new("failed.ax", source)],
        "2026-02-02".parse().unwrap(),
    );
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .filter(|d| d.severity == Severity::Error)
            .map(|d| d.code)
            .collect::<Vec<_>>(),
        vec![Code::WrongKind]
    );
    assert!(s.run().postings.is_empty());
    assert_eq!(warnings(&s), 0);
}

#[test]
fn future_checks_do_not_replay_an_earlier_derived_movement() {
    let steps = "    warn value(total(month), USD) <= 100 USD\n  law forward\n    on flow\n    derive checking -> treasury 1 USD\n";
    let before = snapshot(steps, FUTURE, "2026-01-31");
    let after = snapshot(steps, FUTURE, "2026-02-02");
    clean(&before);
    clean(&after);
    assert_eq!(before.run().postings.len(), 2);
    assert_eq!(after.run().postings.len(), 2);
    assert_eq!(before.run().effects.len(), after.run().effects.len());
}

#[test]
fn executed_property_reads_supply_the_check_clock_without_ast_name_guessing() {
    let source = "base USD\nentity merchant\naccount checking\n  observed total(out, month)\n  law cap\n    on out\n    warn value(self.observed, USD) <= 100 USD\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n";
    let s = Snapshot::new(
        vec![Source::new("property.ax", source)],
        "2026-02-01".parse().unwrap(),
    );
    clean(&s);
    assert_eq!(warnings(&s), 1);
    let table = s.query(&axiom_kernel::query::Query {
        view: axiom_kernel::query::View::Limits,
        ..Default::default()
    });
    assert!(
        table
            .cells
            .iter()
            .any(|cell| matches!(cell,axiom_kernel::query::Cell::Text(text) if text=="2026-02"))
    );
}

#[test]
fn future_windows_have_fresh_clocks_while_captured_values_keep_their_source_clock() {
    let lines =
        "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02-01..2026-03-31\n";
    let guarded = "    when month == 2\n    warn value(total(month), USD) <= 70 USD\n";
    let s = snapshot(guarded, lines, "2026-03-01");
    clean(&s);
    assert_eq!(warnings(&s), 1);
    let captured = "    let ceiling = if month == 2 then 70 USD else 200 USD\n    warn value(total(month), USD) <= ceiling\n";
    let s = snapshot(captured, lines, "2026-03-01");
    clean(&s);
    assert_eq!(warnings(&s), 2);
}

#[test]
fn timed_laws_keep_their_authored_agenda_instead_of_acquiring_an_extra_window_trigger() {
    let source = "base USD\naccount checking\nentity merchant\nlaw annual\n  each year\n  count 1 USD as once\n  warn total(out, year) <= 100 USD\nopening 2026-01-01\n  checking 1000 USD\n2026-12-31 checking -> merchant 180 USD for 2027\n";
    let s = Snapshot::new(
        vec![Source::new("annual.ax", source)],
        "2027-01-01".parse().unwrap(),
    );
    clean(&s);
    assert_eq!(warnings(&s), 0);
    assert_eq!(s.run().effects.len(), 1);
}

#[test]
fn equivalent_aggregate_checks_share_one_future_window() {
    let lines = "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02\n2026-01-06 checking -> insurer 1 USD #future-premium for 2026-02\n";
    for steps in [CHECK.to_owned(),format!("    let unused = amount\n{CHECK}"),"    let ceiling = 100 USD\n    when owner is me\n    warn value(total(month), USD) <= ceiling\n".into()] {
        let s=snapshot(&steps,lines,"2026-02-01");clean(&s);assert_eq!(warnings(&s),1,"{steps}");
    }
}

#[test]
fn a_shared_aggregate_constraint_has_one_fresh_reparation() {
    let lines = "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02\n2026-01-06 checking -> insurer 1 USD #future-premium for 2026-02\n";
    let s = snapshot(
        "    require value(total(month), USD) <= 100 USD else owe 1 USD to treasury as failed\n",
        lines,
        "2026-02-01",
    );
    clean(&s);
    assert_eq!(
        s.run()
            .effects
            .iter()
            .filter(|effect| effect.kind == EffectKind::Penalty)
            .count(),
        1
    );
}

#[test]
fn distinct_captured_ceilings_and_source_inputs_keep_separate_future_checks() {
    let lines = "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02\n2026-01-06 checking -> insurer 1 USD #future-premium for 2026-02\n";
    for steps in [
        "    let ceiling = value(amount, USD)\n    warn value(total(month), USD) <= ceiling\n",
        "    when value(amount, USD) > 0 USD\n    warn value(total(month), USD) <= 100 USD\n",
        "    when from is checking\n    warn value(total(month), USD) <= 100 USD\n",
    ] {
        let s = snapshot(steps, lines, "2026-02-01");
        clean(&s);
        assert_eq!(
            warnings(&s),
            if steps.contains("from is checking") {
                1
            } else {
                2
            },
            "{steps}"
        );
    }
}

#[test]
fn closure_values_keep_decimal_equality_and_source_order() {
    let equal = "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02\n2026-01-06 checking -> insurer 180.00 USD #future-premium for 2026-02\n";
    let s = snapshot(
        "    let ceiling = value(amount, USD)\n    warn value(total(month), USD) <= ceiling\n",
        equal,
        "2026-02-01",
    );
    clean(&s);
    assert_eq!(warnings(&s), 1);
    let unequal = equal.replace("180.00 USD", "1 USD");
    let s = snapshot(
        "    let fine = value(amount, USD)\n    require value(total(month), USD) <= 0 USD else owe fine to treasury as failed\n",
        &unequal,
        "2026-02-01",
    );
    clean(&s);
    assert_eq!(
        s.run()
            .effects
            .iter()
            .filter(|effect| effect.kind == EffectKind::Penalty)
            .map(|effect| effect.quantity.value)
            .collect::<Vec<_>>(),
        vec![Money::from(180), Money::ONE]
    );
}

#[test]
fn different_captured_guards_remain_independent_at_later_boundaries() {
    let lines = "2026-01-05 checking -> insurer 118 USD #future-premium for 2026-02-01..2026-03-31\n2026-01-06 checking -> insurer 1 USD #future-premium for 2026-02-01..2026-03-31\n";
    let steps = "    let entered = value(amount, USD) > 100 USD\n    when entered or month == 2\n    warn value(total(month), USD) <= 50 USD\n";
    let s = snapshot(steps, lines, "2026-03-01");
    clean(&s);
    assert_eq!(warnings(&s), 3);
}

#[test]
fn checks_using_different_original_endpoints_are_not_merged() {
    let lines = "account savings\nopening 2026-01-01\n  savings 1000 USD\n2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02\n2026-01-06 savings -> insurer 1 USD #future-premium for 2026-02\n";
    let s = snapshot(
        "    when from is checking or from is savings\n    warn value(total(month), USD) <= 100 USD\n",
        lines,
        "2026-02-01",
    );
    clean(&s);
    assert_eq!(warnings(&s), 2);
}

#[test]
fn a_captured_flow_alias_retains_its_implicit_source_input() {
    let lines = "2026-01-05 checking -> insurer 180 USD #future-premium for 2026-02 ^alpha\n2026-01-06 checking -> insurer 1 USD #future-premium for 2026-02 ^beta\n";
    let steps = "    let observed = flow\n    when observed is ^alpha or observed is ^beta\n    warn value(total(month), USD) <= 100 USD\n";
    let s = snapshot(steps, lines, "2026-02-01");
    clean(&s);
    assert_eq!(warnings(&s), 2);
}

fn account_case(properties: &str, extra: &str, steps: &str, at: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "closures.ax",
            format!(
                "base USD\nentity merchant\naccount checking\n{properties}  law cap\n    on out\n{steps}opening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n2026-01-06 checking -> merchant 1 USD for 2026-02\n{extra}"
            ),
        )],
        at.parse().unwrap(),
    )
}
#[test]
fn ordinary_property_and_datetime_closures_coalesce() {
    for properties in [
        "  observed total(out, month)\n  ceiling 100 USD\n",
        "  observed total(out, month)\n  ceiling if month == 2 then 100 USD else 90 USD\n",
    ] {
        let s = account_case(
            properties,
            "",
            "    warn value(self.observed, USD) <= self.ceiling\n",
            "2026-02-01",
        );
        clean(&s);
        assert_eq!(warnings(&s), 1);
    }
}
#[test]
fn property_dependencies_retain_used_actual_locals_and_source_fields() {
    for (property, steps, want) in [
        (
            "  ceiling captured\n",
            "    let captured = value(amount, USD)\n    warn value(total(out, month), USD) <= self.ceiling\n",
            2,
        ),
        (
            "  ceiling value(amount, USD)\n",
            "    warn value(total(out, month), USD) <= self.ceiling\n",
            2,
        ),
        (
            "  ceiling captured\n",
            "    let captured = 100 USD\n    warn value(total(out, month), USD) <= self.ceiling\n",
            1,
        ),
    ] {
        let s = account_case(property, "", steps, "2026-02-01");
        clean(&s);
        assert_eq!(warnings(&s), want);
    }
}
#[test]
fn parameter_rows_use_the_actual_scope_and_reachable_source_inputs() {
    for (row, want) in [("100 USD", 1), ("value(amount, USD)", 2)] {
        let sources = vec![
            Source::new(
                "book.ax",
                "use low\nbase USD\nentity merchant\naccount checking\n  law cap\n    on out\n    warn value(total(out, month), USD) <= ceiling[year]\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n2026-01-06 checking -> merchant 1 USD for 2026-02\n",
            ),
            Source::new(
                "systems/low.ax",
                format!(
                    "system low\nparam ceiling\n  2026 0 USD + nested[year]\nparam nested\n  2026 0 USD + {row}\n"
                ),
            ),
            Source::new(
                "systems/unused.ax",
                "system unused\nparam ceiling\n  2026 value(amount, USD)\n",
            ),
        ];
        let s = Snapshot::new(sources, "2026-02-01".parse().unwrap());
        clean(&s);
        assert_eq!(warnings(&s), want);
    }
}
#[test]
fn a_property_cut_between_financial_events_rechecks_without_effect_replay() {
    let s = account_case(
        "  observed total(out, month)\n  ceiling 200 USD\n",
        "2026-02-15 checking now ceiling 100 USD\n",
        "    count 1 USD as once\n    warn value(self.observed, USD) <= self.ceiling\n",
        "2026-02-15",
    );
    clean(&s);
    assert_eq!(warnings(&s), 1);
    assert_eq!(
        s.run().counted(s.book().names().get("once").unwrap(), 2026),
        Some(Money::from(2))
    );
}
#[test]
fn unknown_covered_quantity_keeps_future_support_until_its_read_fails() {
    let source = include_str!("fixtures/future-checks/unknown-covered-motion.ax");
    let jan = Snapshot::new(
        vec![Source::new("unknown.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    let out = jan
        .book()
        .rules()
        .iter()
        .find(|rule| jan.book().text(rule.name) == "out-cap")
        .unwrap();
    assert!(
        !jan.run()
            .diagnostics
            .iter()
            .any(|d| d.location == out.location)
    );
    assert_eq!(jan.run().limits.len(), 2);
    let feb = Snapshot::new(
        vec![Source::new("unknown.ax", source)],
        "2026-02-01".parse().unwrap(),
    );
    assert_eq!(
        feb.run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Inference && d.location == out.location)
            .count(),
        1
    );
    assert!(
        feb.run()
            .limits
            .values()
            .any(|l| l.comparison.counted.value == Money::from(20))
    );
}
#[test]
fn parameter_and_property_only_cuts_do_not_need_a_later_financial_event() {
    let table = Snapshot::new(
        vec![Source::new(
            "parameter-cut.ax",
            "base USD\nentity merchant\nparam ceiling\n  2026 200 USD\n  2026-02-15 100 USD\naccount checking\n  law cap\n    on out\n    count 1 USD as once\n    warn value(total(out, month), USD) <= ceiling[date]\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n",
        )],
        "2026-02-15".parse().unwrap(),
    );
    clean(&table);
    assert_eq!(warnings(&table), 1);
    assert_eq!(
        table
            .run()
            .counted(table.book().names().get("once").unwrap(), 2026),
        Some(Money::from(1))
    );
    let property = account_case(
        "  ceiling 200 USD\n",
        "2026-02-15 checking now ceiling 100 USD\n",
        "    count 1 USD as once\n    warn self.ceiling >= 150 USD\n",
        "2026-02-15",
    );
    clean(&property);
    assert_eq!(warnings(&property), 1);
    assert_eq!(
        property
            .run()
            .counted(property.book().names().get("once").unwrap(), 2026),
        Some(Money::from(2))
    );
}
#[test]
fn residence_cuts_use_the_captured_receiver_without_replaying_a_let() {
    let sources = vec![
        Source::new(
            "residence.ax",
            "use loc\nbase USD\nentity me\n  lives loc from 2026-02-15 until 2026-02-16\nentity merchant\naccount me/checking\n  law cap\n    on out\n    let resident = owner\n    count 1 USD as once\n    warn not (resident.lives is loc)\nopening 2026-01-01\n  me/checking 1000 USD\n2026-01-05 me/checking -> merchant 180 USD\n2026-01-06 me/checking -> merchant 1 USD\n",
        ),
        Source::new("systems/loc.ax", "system loc\n"),
    ];
    let s = Snapshot::new(sources, "2026-02-15".parse().unwrap());
    clean(&s);
    assert_eq!(warnings(&s), 1);
    assert_eq!(
        s.run().counted(s.book().names().get("once").unwrap(), 2026),
        Some(Money::from(2))
    );
}
#[test]
fn future_property_branches_keep_actual_locals_not_initially_read() {
    let s = account_case(
        "  ceiling if month == 2 then captured else 200 USD\n",
        "",
        "    let captured = value(amount, USD)\n    warn value(total(out, month), USD) <= self.ceiling\n",
        "2026-02-01",
    );
    clean(&s);
    assert_eq!(warnings(&s), 2);
}
#[test]
fn recursive_unselected_parameter_rows_have_a_finite_dependency_union() {
    let source = "base USD\nentity merchant\nparam ceiling\n  2026 100 USD\n  2027 0 USD + ceiling[year]\naccount checking\n  law cap\n    on out\n    warn value(total(out, month), USD) <= ceiling[year]\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n2026-01-06 checking -> merchant 1 USD for 2026-02\n";
    let s = Snapshot::new(
        vec![Source::new("cycle.ax", source)],
        "2026-02-01".parse().unwrap(),
    );
    clean(&s);
    assert_eq!(warnings(&s), 1);
}
#[test]
fn resumed_supplied_reads_keep_the_real_original_posting_range() {
    let source = "base USD\nentity acme\nentity donor\naccount checking\naccount retirement\npurpose wages : income\ncontract pay with acme\n  1000 USD monthly on 15 into checking #wages\n  from 2026-01-01\n  -> retirement 200 USD\n  law cap\n    on flow\n    count 1 USD as once\n    warn [retirement] == 200 USD and value(total(#wages, month), USD) >= 0 USD\n2026-01-15 pay for 2026-02\n2026-01-20 donor -> retirement 500 USD\n";
    let s = Snapshot::new(
        vec![Source::new("supplied.ax", source)],
        "2026-02-01".parse().unwrap(),
    );
    clean(&s);
    assert_eq!(warnings(&s), 0);
    assert_eq!(
        s.run().counted(s.book().names().get("once").unwrap(), 2026),
        Some(Money::from(1))
    );
}
#[test]
fn selected_event_ids_preserve_actual_local_and_source_operands() {
    let source = "base USD\nentity merchant\naccount checking\n  law cap\n    on out\n    let actual = value(amount, USD)\n    warn value(total(out, month), USD) <= actual and value(amount, USD) == 1 USD\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n2026-01-06 checking -> merchant 1 USD for 2026-02\n";
    let book = compile(vec![Source::new("selected.ax", source)]);
    let ids = ledger::EventSelection::all(&book)
        .indexed()
        .filter(|(_, event)| event.day.to_string() != "2026-01-05")
        .map(|(id, _)| id)
        .collect::<Vec<_>>();
    let run = ledger::EventSelection::from_ids(&book, &ids).evaluate("2026-02-01".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert!(!run.diagnostics.iter().any(|d| d.code == Code::Law));
    assert_eq!(run.postings.len(), 1);
}
#[test]
fn resumed_constraints_report_and_repair_once_per_finest_window() {
    for predicate in [
        "value(total(out, month), USD)",
        "value(total(out, month), USD) + value(total(out, year), USD)",
    ] {
        let high = if predicate.contains("year") { 600 } else { 200 };
        let low = if predicate.contains("year") { 500 } else { 100 };
        for repaired in [false, true] {
            let check = if repaired {
                format!(
                    "    require {predicate} <= self.ceiling else owe 1 USD to treasury as failure\n"
                )
            } else {
                format!("    warn {predicate} <= self.ceiling\n")
            };
            let source = format!(
                "base USD\nentity merchant\nentity treasury\naccount checking\n  ceiling {high} USD\n  law cap\n    on out\n    count 1 USD as once\n{check}opening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 360 USD for 2026-02-01..2026-03-31\n2026-02-10 checking now ceiling {low} USD\n2026-02-12 checking now ceiling {high} USD\n2026-02-15 checking now ceiling {low} USD\n"
            );
            for (at, want) in [("2026-02-20", 1), ("2026-03-01", 2)] {
                let s = Snapshot::new(
                    vec![Source::new("report-window.ax", source.clone())],
                    at.parse().unwrap(),
                );
                clean(&s);
                let observed = if repaired {
                    s.run()
                        .effects
                        .iter()
                        .filter(|effect| effect.kind == EffectKind::Penalty)
                        .count()
                } else {
                    warnings(&s)
                };
                assert_eq!(observed, want, "{predicate}/{repaired}/{at}");
                assert_eq!(
                    s.run().counted(s.book().names().get("once").unwrap(), 2026),
                    Some(Money::from(1))
                );
            }
        }
    }
}
#[test]
fn repeated_cuts_keep_distinct_closures_and_actual_source_checks() {
    let source = "base USD\nentity merchant\naccount checking\n  law cap\n    on out\n    let captured = value(amount, USD)\n    warn value(total(out, month), USD) <= captured and date < date(2026, 2, 15)\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n2026-01-06 checking -> merchant 1 USD for 2026-02\n2026-02-16 checking -> merchant 1 USD\n";
    let s = Snapshot::new(
        vec![Source::new("distinct-cuts.ax", source)],
        "2026-02-17".parse().unwrap(),
    );
    clean(&s);
    assert_eq!(
        warnings(&s),
        3,
        "one failure per captured future closure, plus the later actual source check"
    );
}

#[test]
fn canonical_capture_ids_resume_nonzero_rule_ranges_with_ordered_guards_and_relative_reparations() {
    let steps = "    let gate = 1\n    when gate == 1\n    let gate = 2\n    let ceiling = 100 USD\n    require value(total(month), USD) <= ceiling else owe 5 USD to treasury as failed\n    count 7 USD as actual-only\n";
    let original = snapshot(steps, FUTURE, "2026-02-02");
    let source = original.book().sources()[0].text().replace("purpose future-premium", "law prefix\n  on in\n  let unused = 1 USD\n  count unused as prefix-line\npurpose future-premium");
    let s = Snapshot::new(
        vec![Source::new("offset-capture.ax", source)],
        "2026-02-02".parse().unwrap(),
    );
    clean(&s);
    let law = s
        .book()
        .rules()
        .iter()
        .find(|law| s.book().text(law.name) == "cap")
        .unwrap();
    assert_eq!(law.step_id(4).unwrap().index(), 6);
    let repairs: Vec<_> = s
        .run()
        .effects
        .iter()
        .filter(|effect| effect.kind == EffectKind::Penalty)
        .collect();
    assert_eq!(repairs.len(), 1);
    assert_eq!(repairs[0].occurred, "2026-02-01".parse().unwrap());
    assert_eq!(repairs[0].quantity.value, Money::from(5));
    assert_eq!(repairs[0].step, 5);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("actual-only").unwrap(), 2026),
        Some(Money::from(7))
    );
}

#[test]
fn a_local_shadowing_a_table_key_remains_a_captured_check_dependency() {
    for (rows, call) in [
        ("  retail 100 USD\n  wholesale 200 USD\n", "ceiling[retail]"),
        (
            "  2026 retail 100 USD\n  2026 wholesale 200 USD\n",
            "ceiling[year, retail]",
        ),
    ] {
        let source = format!(
            "base USD\nparam ceiling USD\n{rows}account checking\nentity insurer\npurpose future-premium : spending\n  law cap\n    on flow\n    let retail = if value(amount, USD) > 100 USD then \"retail\" else \"wholesale\"\n    warn value(total(month), USD) <= {call}\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> insurer 1 USD #future-premium for 2026-02\n2026-01-06 checking -> insurer 180 USD #future-premium for 2026-02\n"
        );
        let s = Snapshot::new(
            vec![Source::new("keys.ax", source)],
            "2026-02-02".parse().unwrap(),
        );
        clean(&s);
        assert_eq!(warnings(&s), 1, "{call}");
    }
}
