use axiom_kernel::{
    Day, Money, Snapshot, Source, Trigger,
    query::{Cell, Query, View},
};

const SOURCE: &str = include_str!("fixtures/filed-limits.ax");
fn snapshot(source: &str, at: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("filed-limits.ax", source)],
        at.parse().unwrap(),
    )
}
fn limits(snapshot: &Snapshot, year: i32) -> axiom_kernel::query::Table<'_> {
    snapshot.query(&Query {
        view: View::Limits,
        from: Day::ymd(year, 1, 1),
        ..Default::default()
    })
}
fn values(table: &axiom_kernel::query::Table<'_>, row: usize) -> Vec<Money> {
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
fn filed_returns_persist_without_making_money_or_tax_effects() {
    let snapshot = snapshot(SOURCE, "2026-01-31");
    let book = snapshot.book();
    assert_eq!(book.filed().len(), 1);
    assert_eq!(book.events().len(), 2);
    let filed = &book.filed()[0];
    assert_eq!(filed.year, 2025);
    assert_eq!(book.text(filed.system), "@system/us");
    assert_eq!(book.text(filed.owner), "me");
    assert_eq!(filed.lines.len(), 2);
    assert_eq!(book.text(filed.lines[0].name), "wages");
    assert_eq!(filed.lines[0].quantity.value, Money::from(124200));
    assert!(filed.lines[0].location.span.start > filed.location.span.start);
    assert_eq!(snapshot.run().postings.len(), 1);
    assert!(snapshot.run().effects.is_empty());
    let why = snapshot.query(&Query {
        view: View::Why,
        target: Some("filed-limits.ax:13".into()),
        ..Default::default()
    });
    assert_eq!(why.rows.len(), 1);
    assert!(
        matches!(&why.row(0).unwrap()[1], Cell::Text(text) if text == "filed: 2025 for us by me")
    );
    assert_eq!(why.rows[0].location, Some(filed.location));
    let child = snapshot.query(&Query {
        view: View::Why,
        target: Some("filed-limits.ax:14".into()),
        ..Default::default()
    });
    assert!(child.rows.is_empty());
    let tax = snapshot.query(&Query {
        view: View::Tax,
        from: Day::ymd(2025, 1, 1),
        until: Day::ymd(2025, 12, 31),
        ..Default::default()
    });
    assert!(tax.rows.is_empty());
}
#[test]
fn budgets_and_law_caps_share_the_limits_table() {
    let snapshot = snapshot(SOURCE, "2026-01-31");
    let table = limits(&snapshot, 2026);
    assert_eq!(table.rows.len(), 2);
    for row in 0..2 {
        assert_eq!(
            values(&table, row),
            [Money::from(30), Money::from(20), Money::from(-10)]
        );
        assert!(matches!(&table.row(row).unwrap()[6], Cell::Text(text) if text == "150%"));
    }
    assert!(table.rows.iter().all(|row| row.location.is_some()));
}
#[test]
fn untouched_current_windows_replace_past_static_cap_readings() {
    let snapshot = snapshot(
        &SOURCE.replace("30 USD #supplies", "5 USD #supplies"),
        "2026-03-20",
    );
    let table = limits(&snapshot, 2026);
    assert_eq!(table.rows.len(), 2);
    for row in 0..2 {
        let cells = table.row(row).unwrap();
        if matches!(&cells[1], Cell::Text(name) if name.starts_with("supplies")) {
            assert_eq!(
                values(&table, row),
                [Money::from(5), Money::from(20), Money::from(15)]
            );
            assert!(matches!(&cells[2], Cell::Text(window) if window == "2026-01"));
        } else {
            assert_eq!(
                values(&table, row),
                [Money::ZERO, Money::from(20), Money::from(20)]
            );
            assert!(matches!(&cells[2], Cell::Text(window) if window == "2026-03"));
        }
    }
    assert!(limits(&snapshot, 2025).rows.is_empty());
}
#[test]
fn inapplicable_checks_never_make_a_limit_reading() {
    let source = SOURCE.replace("    warn total", "    when false\n    warn total");
    let snapshot = snapshot(&source, "2026-01-31");
    assert!(snapshot.run().limits.keys().all(|(step, _, _)| {
        snapshot
            .book()
            .text(snapshot.book().step(*step).unwrap().0.name)
            != "ceiling"
    }));
    assert_eq!(limits(&snapshot, 2026).rows.len(), 1);
}
#[test]
fn filed_amounts_are_literal_and_a_bad_body_is_atomic() {
    for amount in ["50% of 100 USD", "? USD", "unknown", "100"] {
        let source = format!(
            "use us\nbase USD\n2026-04-15 us filed 2025\n  wages 100 USD\n  withheld {amount}\n"
        );
        let snapshot = snapshot(&source, "2026-04-15");
        assert!(snapshot.run().has_errors(), "{amount}");
        assert!(snapshot.book().filed().is_empty(), "{amount}");
        assert!(snapshot.run().postings.is_empty());
    }
}
#[test]
fn unknown_on_tokens_do_not_create_post_rules() {
    for token in ["unknown", "post", "2026-01-11"] {
        let source = format!(
            "law invalid\n  on {token}\n  count 1 USD as fabricated\naccount checking\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> vendor 1 USD\n"
        );
        let snapshot = snapshot(&source, "2026-01-31");
        assert!(snapshot.run().has_errors());
        assert!(snapshot.book().rules().is_empty());
        assert!(snapshot.run().effects.is_empty());
    }
}
#[test]
fn all_five_on_trigger_spellings_retain_their_typed_trigger() {
    for (name, trigger) in [
        ("in", Trigger::In),
        ("out", Trigger::Out),
        ("gain", Trigger::Gain),
        ("spend", Trigger::Spend),
        ("flow", Trigger::Post),
    ] {
        let snapshot = snapshot(
            &format!("law valid\n  on {name}\n  count 1 USD as seen\n"),
            "2026-01-31",
        );
        assert_eq!(snapshot.book().rules()[0].trigger, trigger);
    }
}

#[test]
fn late_closing_reads_remain_in_the_year_they_judge() {
    let source = "base USD\naccount checking\nentity vendor\nlaw income\n  on in\n  count amount as gross\nlaw annual\n  each year closing 04-15\n  require value(tally(gross), USD) <= 20 USD\nopening 2025-01-01\n  checking 100 USD\n2025-01-02 vendor -> checking 30 USD\n";
    let snapshot = snapshot(source, "2026-04-15");
    let table = limits(&snapshot, 2025);
    assert_eq!(table.rows.len(), 1);
    assert_eq!(
        values(&table, 0),
        [Money::from(30), Money::from(20), Money::from(-10)]
    );
    assert!(matches!(&table.row(0).unwrap()[2], Cell::Text(text) if text == "2025"));
    assert!(limits(&snapshot, 2026).rows.is_empty());
}

#[test]
fn zero_floors_still_validate_without_retaining_unused_report_state() {
    let source = "base USD\naccount checking\n  law invariant\n    always\n    require balance >= empty\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> vendor 200 USD\n";
    let snapshot = snapshot(source, "2026-01-31");
    assert!(snapshot.run().has_errors());
    assert!(snapshot.run().limits.is_empty());
    assert!(limits(&snapshot, 2026).rows.is_empty());
}

#[test]
fn filed_notes_and_codes_are_accepted_without_new_tax_semantics() {
    let source = "use us\nbase USD\n2026-04-15 us filed 2025 ^return \"as sent\"\n  wages 124200 USD ^wages \"reported\"\n";
    let snapshot = snapshot(source, "2026-04-15");
    assert!(!snapshot.run().has_errors());
    assert_eq!(snapshot.book().filed().len(), 1);
    assert_eq!(
        snapshot.book().filed()[0].lines[0].quantity.value,
        Money::from(124200)
    );
    assert!(snapshot.run().effects.is_empty());
}

#[test]
fn limit_witnesses_keep_the_actual_same_day_comparison() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "limits-fx.ax",
            include_str!("fixtures/limits-fx.ax"),
        )],
        "2026-01-31".parse().unwrap(),
    );
    let book = snapshot.book();
    let usd = book.names().get("USD").unwrap();
    let eur = book.names().get("EUR").unwrap();
    assert_eq!(
        snapshot.run().convert(
            axiom_kernel::Quantity::new(Money::ONE, eur),
            usd,
            "2026-01-02".parse().unwrap()
        ),
        Some(Money::from(3))
    );
    let table = limits(&snapshot, 2026);
    assert_eq!(
        values(&table, 0),
        [Money::from(3), Money::ONE, Money::from(-2)]
    );
    assert!(matches!(&table.row(0).unwrap()[6], Cell::Text(share) if share == "300%"));
}
