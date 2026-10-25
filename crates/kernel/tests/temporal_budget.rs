use axiom_kernel::{
    query::{Cell, Query, View},
    *,
};

const SOURCE: &str = include_str!("fixtures/temporal-budget.ax");
fn snapshot(source: &str, at: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("temporal-budget.ax", source)],
        at.parse().unwrap(),
    )
}
fn amounts(table: &axiom_kernel::query::Table<'_>, row: usize) -> Vec<Money> {
    table
        .row(row)
        .unwrap()
        .iter()
        .filter_map(|cell| match cell {
            Cell::Amount { value, .. } => Some(*value),
            _ => None,
        })
        .collect()
}
#[test]
fn budget_parameters_and_qualified_funding_keep_their_source_bindings() {
    let text = "base USD\nentity employer\nentity merchant\naccount employer/checking : bank\naccount reserve : bank\npurpose meals : spending\nparam cap\n  2026 100 USD\nbudget meals (cap[year]) monthly funded from employer/checking into reserve\nopening 2026-01-01\n  employer/checking 100 USD\n2026-01-02 employer/checking -> merchant 10 USD #meals\n";
    let current = snapshot(text, "2026-01-31");
    assert!(
        !current.run().has_errors(),
        "{:?}",
        current.run().diagnostics
    );
    let start = (text.find("funded from employer/checking").unwrap()
        + "funded from employer/".len()) as u32;
    let location = Location {
        file: 0,
        span: Span { start, end: start },
    };
    let reference = current.book().reference_at(0, start).unwrap();
    assert_eq!(&text[reference.location.span.range()], "checking");
    assert_eq!(
        reference.binding(),
        Some(Binding::Global(
            current.book().names().get("employer/checking").unwrap()
        ))
    );
    let cap = current.book().names().get("cap").unwrap();
    assert_eq!(
        current
            .book()
            .references_to(Binding::Parameter(cap))
            .count(),
        2
    );
    let edits = current.rename(location, "wallet").unwrap();
    let next = axiom_syntax::apply(
        text,
        &edits.into_iter().map(|edit| edit.edit).collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(next.contains("funded from employer/wallet into reserve"));
    let renamed = snapshot(&next, "2026-01-31");
    assert!(
        !renamed.run().has_errors(),
        "{:?}",
        renamed.run().diagnostics
    );
    assert_eq!(
        amounts(
            &current.query(&Query {
                view: View::Budget,
                ..Default::default()
            }),
            0
        ),
        amounts(
            &renamed.query(&Query {
                view: View::Budget,
                ..Default::default()
            }),
            0
        )
    );
}
#[test]
fn temporary_allowances_restore_and_carry_actual_legal_owner_usage() {
    let snapshot = snapshot(SOURCE, "2026-03-31");
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let budget = &snapshot.book().budgets()[0];
    let Allowance::Amount(feb) = budget.at("2026-02-20".parse().unwrap()).unwrap().allowance else {
        panic!("literal allowance")
    };
    let Allowance::Amount(mar) = budget.at("2026-03-01".parse().unwrap()).unwrap().allowance else {
        panic!("literal allowance")
    };
    assert_eq!((feb.value, mar.value), (Money::from(200), Money::from(100)));
    for (owner, expected) in [
        (None, [420, 400, -20]),
        (Some("me"), [420, 400, -20]),
        (Some("jordan"), [0, 100, 100]),
    ] {
        let table = snapshot.query(&Query {
            view: View::Budget,
            owner: owner.map(str::to_owned),
            ..Default::default()
        });
        assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
        assert_eq!(table.rows.len(), 1);
        assert_eq!(amounts(&table, 0), expected.map(Money::from));
    }
    let limits = snapshot.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(amounts(&limits, 0), [420, 400, -20].map(Money::from));
    assert!(
        snapshot
            .query(&Query {
                view: View::Limits,
                owner: Some("jordan".into()),
                ..Default::default()
            })
            .rows
            .is_empty()
    );
}
#[test]
fn mixed_carry_year_counts_every_structural_segment_once() {
    let source = "base USD\naccount checking\nentity merchant\npurpose planned-meals : spending\nbudget planned-meals 100 USD monthly\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 120 USD #planned-meals\n2026-02-15 #planned-meals now budget 100 USD monthly carries until 2026-03-14\n2026-02-20 checking -> merchant 80 USD #planned-meals\n2026-03-05 checking -> merchant 110 USD #planned-meals\n2026-03-20 checking -> merchant 20 USD #planned-meals\n";
    let snapshot = snapshot(source, "2026-03-31");
    let table = snapshot.query(&Query {
        view: View::Budget,
        from: Some("2026-01-01".parse().unwrap()),
        until: Some("2026-12-31".parse().unwrap()),
        ..Default::default()
    });
    assert_eq!(amounts(&table, 0), [330, 500, 170].map(Money::from));
}
#[test]
fn current_budget_corrects_stale_evidence_without_replaying_the_law() {
    let source = "base USD\nentity me\n  books accrual\nentity merchant\npurpose planned-meals : spending\nbudget planned-meals 100 USD monthly\n2026-01-05 me owes merchant 120 USD #planned-meals ^bill\n2026-01-20 ^bill waived\n";
    let snapshot = snapshot(source, "2026-01-31");
    let budget = snapshot.query(&Query {
        view: View::Budget,
        ..Default::default()
    });
    assert_eq!(amounts(&budget, 0), [0, 100, 100].map(Money::from));
    let evidence = snapshot.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(amounts(&evidence, 0), [120, 100, -20].map(Money::from));
    assert_eq!(snapshot.run().limits.len(), 1);
}
#[test]
fn covered_budget_support_reaches_the_next_month_on_the_shared_agenda() {
    let source = "base USD\naccount checking\nentity merchant\npurpose planned-meals : spending\nbudget planned-meals 100 USD monthly\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD #planned-meals for 2026-01-01..2026-02-28\n";
    let snapshot = snapshot(source, "2026-02-14");
    let table = snapshot.query(&Query {
        view: View::Budget,
        ..Default::default()
    });
    assert_eq!(
        amounts(&table, 0),
        ["85.42", "100", "14.58"].map(|value| scalar::decimal(value).unwrap())
    );
    let evidence = snapshot.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(amounts(&evidence, 0), amounts(&table, 0));
    assert_eq!(snapshot.run().limits.len(), 2);
}
#[test]
fn budget_context_rejects_motion_inputs_even_when_unused() {
    let snapshot = snapshot(
        "base USD\npurpose planned-meals : spending\nbudget planned-meals (amount) monthly\n",
        "2026-01-31",
    );
    assert!(
        snapshot
            .book()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == Code::WrongKind)
    );
    assert!(snapshot.book().budgets().is_empty());
}
#[test]
fn comparison_windows_choose_finest_live_total_and_ignore_a_fixed_tally_year() {
    let source = "base USD\naccount checking\n  law mixed\n    on out\n    warn total(out, month) + total(out, year) <= 100 USD\nentity merchant\nentity client\nlaw receipts\n  on in\n  count amount as audit-tally\nlaw prior\n  on out\n  warn value(tally(audit-tally, 2025), USD) <= 100 USD\nopening 2025-01-01\n  checking 100 USD\n2025-01-05 checking <- client 20 USD\n2026-01-05 checking -> merchant 2 USD\n";
    let snapshot = snapshot(source, "2026-01-31");
    let table = snapshot.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(table.rows.len(), 2);
    let windows: Vec<_> = table
        .rows
        .iter()
        .map(|row| match &table.cells[row.cells.start as usize + 2] {
            Cell::Text(value) => value.as_ref(),
            _ => panic!("window"),
        })
        .collect();
    assert!(windows.contains(&"2026-01"));
    assert!(windows.contains(&"on 2026-01-05"));
}

#[test]
fn component_checks_preserve_the_last_reading_without_invented_aggregation() {
    let snapshot = snapshot(include_str!("fixtures/limit-components.ax"), "2025-02-28");
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let table = snapshot.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(table.rows.len(), 1);
    assert_eq!(amounts(&table, 0), [100, 2000, 1900].map(Money::from));
}

#[test]
fn a_dated_only_bounded_allowance_reveals_zero_after_expiry() {
    let snapshot = snapshot(include_str!("fixtures/budget-expiry.ax"), "2026-01-31");
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let table = snapshot.query(&Query {
        view: View::Budget,
        ..Default::default()
    });
    assert_eq!(amounts(&table, 0), [10, 0, -10].map(Money::from));
}

#[test]
fn a_budget_warns_once_per_window_and_keeps_reading_after_recovery() {
    let snapshot = snapshot(include_str!("fixtures/budget-warning.ax"), "2026-01-31");
    let warnings: Vec<_> = snapshot
        .run()
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == Code::OverBudget)
        .collect();
    assert_eq!(warnings.len(), 1);
    let source = snapshot.book().sources()[0].text();
    assert!(
        source[warnings[0].location.span.range()]
            .trim_start()
            .starts_with("2026-01-05")
    );
    let table = snapshot.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(amounts(&table, 0), [11, 10, -1].map(Money::from));
    assert!(snapshot.run().limits.values().next().unwrap().reported);
}

#[test]
fn computed_budget_totals_round_each_source_occasion_before_summing() {
    let snapshot = snapshot(include_str!("fixtures/budget-quantum.ax"), "2026-01-31");
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let table = snapshot.query(&Query {
        view: View::Budget,
        ..Default::default()
    });
    assert_eq!(
        amounts(&table, 0),
        ["0.01", "0.02", "0.01"].map(|value| scalar::decimal(value).unwrap())
    );
}

#[test]
fn a_quote_before_the_journal_does_not_seed_an_untouched_cap() {
    let source = "base USD\naccount checking\n  law cap\n    on out\n    warn total(out, month) <= 100 USD\n2025-01-01 EUR = 1 USD\nopening 2026-01-01\n  checking 100 USD\n";
    let snapshot = snapshot(source, "2026-01-31");
    assert!(
        snapshot
            .query(&Query {
                view: View::Limits,
                from: Some("2025-01-01".parse().unwrap()),
                ..Default::default()
            })
            .rows
            .is_empty()
    );
}

#[test]
fn future_support_is_checked_on_posting_and_reached_at_the_next_boundary() {
    let source = include_str!("fixtures/budget-future-support.ax");
    let january = snapshot(source, "2026-01-31");
    assert!(
        !january
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::OverBudget)
    );
    let limits = january.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(amounts(&limits, 0), [0, 100, 100].map(Money::from));
    let february = snapshot(source, "2026-02-01");
    assert_eq!(
        february
            .run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::OverBudget)
            .count(),
        1
    );
    let limits = february.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(amounts(&limits, 0), [180, 100, -80].map(Money::from));
    assert_eq!(february.run().limits.len(), 2);
}

#[test]
fn an_exchange_quote_refreshes_the_same_day_legal_window() {
    let snapshot = snapshot(
        include_str!("fixtures/budget-exchange-price.ax"),
        "2026-01-31",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let limits = snapshot.query(&Query {
        view: View::Limits,
        ..Default::default()
    });
    assert_eq!(amounts(&limits, 0), [22, 100, 78].map(Money::from));
    let budget = snapshot.query(&Query {
        view: View::Budget,
        ..Default::default()
    });
    assert_eq!(amounts(&budget, 0), amounts(&limits, 0));
}
