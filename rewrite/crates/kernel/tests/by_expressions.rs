use axiom_kernel::*;
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    )
}
fn effect_days(snapshot: &Snapshot) -> Vec<String> {
    snapshot
        .run()
        .effects
        .iter()
        .filter(|e| snapshot.book().text(e.rule) == "auditlaw")
        .map(|e| e.day.to_string())
        .collect()
}
#[test]
fn computed_deadlines_match_actual_reference_effect_days() {
    for (source, expected) in [
        (
            include_str!("fixtures/by-expressions/by-date-expression.ax"),
            "2026-01-10",
        ),
        (
            include_str!("fixtures/by-expressions/by-date-plus-span.ax"),
            "2026-01-11",
        ),
    ] {
        let s = snapshot(source);
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(effect_days(&s), [expected]);
    }
}
#[test]
fn deadline_state_is_empty_and_later_inventory_cannot_reprice_its_date() {
    let source = include_str!("fixtures/by-expressions/by-date-expression.ax").replace(
        "date(2026, 1, 10)",
        "if self.balance == empty then 2026-01-10 else 2026-01-20",
    );
    let s = snapshot(&source);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(effect_days(&s), ["2026-01-10"]);
}
#[test]
fn deadline_terms_are_read_once_before_dated_property_amendments() {
    let source = "base USD\nentity vendor\nkind dated : bank\n  has maturity date\naccount checking : dated\n  maturity 2026-01-10\n  law auditlaw\n    by self.maturity\n    owe 1 USD to vendor as auditdeadline\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking -> vendor 20 USD\n2026-01-07 checking now maturity 2026-01-20\n";
    let s = snapshot(source);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(effect_days(&s), ["2026-01-10"]);
}
#[test]
fn an_invalid_deadline_cannot_fall_back_to_an_always_law() {
    let source = include_str!("fixtures/by-expressions/by-date-expression.ax")
        .replace("date(2026, 1, 10)", "date(");
    let s = snapshot(&source);
    assert!(s.run().has_errors());
    assert!(effect_days(&s).is_empty());
    let source = include_str!("fixtures/by-expressions/by-date-expression.ax")
        .replace("date(2026, 1, 10)", "date(year, 1, 10)");
    let s = snapshot(&source);
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("not available"))
    );
    assert!(effect_days(&s).is_empty());
}

#[test]
fn unset_deadline_fields_never_schedule_and_context_errors_are_static() {
    let s = snapshot(
        "base USD\nentity vendor\nkind dated : bank\n  has maturity date optional\naccount checking : dated\n  law auditlaw\n    by self.maturity\n    owe 1 USD to vendor as auditdeadline\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking -> vendor 20 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert!(effect_days(&s).is_empty());
    let source = include_str!("fixtures/by-expressions/by-date-expression.ax").replace(
        "date(2026, 1, 10)",
        "if 1 == 1 then 2026-01-10 else date(year, 1, 20)",
    );
    let s = snapshot(&source);
    assert!(s.run().has_errors());
    assert!(effect_days(&s).is_empty());
}
