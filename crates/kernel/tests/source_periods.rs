use axiom_kernel::{
    query::{Cell, Query, View},
    *,
};

const BASE: &str = "use std\nbase USD\nentity me : person\nentity ann : org\nentity vendor : org\naccount checking : bank\npurpose tagged : spending\n  law observe\n    on flow\n    count value(amount, USD) as seen\nopening 2025-12-31\n  checking 1000 USD\n";
fn snapshot(text: &str, today: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("period.ax", text)], today.parse().unwrap())
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn balance(s: &Snapshot) -> Money {
    s.run().balance(
        s.book().names().get("checking").unwrap(),
        s.book().base(),
        s.at(),
    )
}
fn flow(s: &Snapshot, from: Option<&str>, until: Option<&str>) -> Money {
    let table = s.query(&Query {
        view: View::Flow,
        target: Some("tagged".into()),
        from: from.map(|day| day.parse().unwrap()),
        until: until.map(|day| day.parse().unwrap()),
        ..Default::default()
    });
    assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
    table
        .cells
        .iter()
        .filter_map(|cell| match cell {
            Cell::Amount { value, .. } => Some(*value),
            _ => None,
        })
        .sum()
}
fn payment(s: &Snapshot) -> &Event {
    s.book()
        .events()
        .iter()
        .find(|e| matches!(e.action, Action::Transfer))
        .unwrap()
}

#[test]
fn period_bounds_expand_without_changing_the_physical_occurrence() {
    for (period, amount, first, last, recognized) in [
        ("2026-01..2026-02", 59, "2026-01-01", "2026-02-28", 51),
        ("2026", 365, "2026-01-01", "2026-12-31", 51),
        ("2026-01-15..2026-02", 45, "2026-01-15", "2026-02-28", 37),
        ("2026-01-31", 28, "2026-01-31", "2026-01-31", 28),
    ] {
        let s = snapshot(
            &format!("{BASE}2026-02-03 checking -> vendor {amount} USD #tagged for {period}\n"),
            "2026-02-20",
        );
        clean(&s);
        assert_eq!(payment(&s).day, "2026-02-03".parse().unwrap());
        assert_eq!(
            payment(&s).covers,
            Some((first.parse().unwrap(), last.parse().unwrap()))
        );
        assert_eq!(balance(&s), Money::from(1000 - amount));
        assert_eq!(flow(&s, None, None), Money::from(-recognized));
    }
    let s = snapshot(
        &format!("{BASE}2026-02-03 checking -> vendor 730 USD #tagged for 2025..2026\n"),
        "2026-02-20",
    );
    clean(&s);
    assert_eq!(
        payment(&s).covers,
        Some(("2025-01-01".parse().unwrap(), "2026-12-31".parse().unwrap()))
    );
    assert_eq!(flow(&s, Some("2025-01-01"), None), Money::from(-416));
}

#[test]
fn coverage_cannot_make_a_future_payment_observed_before_its_written_day() {
    let source = format!("{BASE}2026-02-03 checking -> vendor 28 USD #tagged for 2026-02\n");
    let before = snapshot(&source, "2026-02-02");
    clean(&before);
    assert_eq!(balance(&before), Money::from(1000));
    assert_eq!(flow(&before, None, None), Money::ZERO);
    let observed = before.on("2026-02-03".parse().unwrap());
    clean(&observed);
    assert_eq!(balance(&observed), Money::from(972));
    assert_eq!(flow(&observed, None, None), Money::from(-3));
    let prefix = snapshot(
        &format!("{BASE}2026-02-01..2026-02-28 checking -> vendor 28 USD #tagged\n"),
        "2026-02-02",
    );
    clean(&prefix);
    assert_eq!(balance(&prefix), Money::from(972));
    assert_eq!(flow(&prefix, None, None), Money::from(-2));
}

#[test]
fn period_short_dates_use_lexical_context_instead_of_the_occurrence_year() {
    let source =
        format!("{BASE}2026\n2027-02-03 checking -> vendor 28 USD #tagged for 02-01..02-28\n");
    let s = snapshot(&source, "2027-02-20");
    clean(&s);
    assert_eq!(payment(&s).day, "2027-02-03".parse().unwrap());
    assert_eq!(
        payment(&s).covers,
        Some(("2026-02-01".parse().unwrap(), "2026-02-28".parse().unwrap()))
    );
    assert_eq!(
        flow(&s, Some("2026-02-01"), Some("2026-02-28")),
        Money::from(-28)
    );
    let sources = vec![Source::new(
        "journal/2026/02.ax",
        format!("{BASE}03 checking -> vendor 28 USD #tagged for 02-01..02-28\n"),
    )];
    let folder = Snapshot::new(sources, "2026-02-20".parse().unwrap());
    clean(&folder);
    assert_eq!(flow(&folder, None, None), Money::from(-20));
}

#[test]
fn heading_only_lines_complete_dates_and_never_swallow_monetary_rows() {
    for heading in ["2026", "2026-02"] {
        let s = snapshot(
            &format!("{BASE}{heading} checking -> vendor 28 USD #tagged\n"),
            "2026-02-20",
        );
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.code == Code::InvalidDate && d.message.contains("heading"))
        );
        assert!(
            s.book()
                .events()
                .iter()
                .all(|e| e.action != Action::Transfer)
        );
        assert_eq!(balance(&s), Money::from(1000));
    }
    let recovered = snapshot(
        &format!(
            "{BASE}2026-02\n2027 checking -> vendor 28 USD #tagged\n03 checking -> vendor 1 USD #tagged\n"
        ),
        "2026-02-20",
    );
    assert_eq!(payment(&recovered).day, "2026-02-03".parse().unwrap());
    assert_eq!(balance(&recovered), Money::from(999));
}

#[test]
fn invalid_periods_do_not_leave_a_partially_compiled_monetary_event() {
    for period in [
        "2026-02-28..2026-02-01",
        "2026-13",
        "2026-02..vendor",
        "0000",
    ] {
        let s = snapshot(
            &format!(
                "{BASE}2026-02-03 checking -> vendor 28 USD #tagged for {period}\n2026-02-04 checking -> vendor 1 USD #tagged\n"
            ),
            "2026-02-20",
        );
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.code == Code::InvalidDate),
            "{period}"
        );
        assert_eq!(s.run().postings.len(), 1, "{period}");
        assert_eq!(balance(&s), Money::from(999));
    }
}

#[test]
fn native_short_range_ends_and_literal_beneficiaries_keep_their_meaning() {
    let short = snapshot(
        &format!("{BASE}2026-02\n01..28 checking -> vendor 28 USD #tagged\n"),
        "2026-02-20",
    );
    clean(&short);
    assert_eq!(
        payment(&short).covers,
        Some(("2026-02-01".parse().unwrap(), "2026-02-28".parse().unwrap()))
    );
    assert_eq!(flow(&short, None, None), Money::from(-20));
    for beneficiary in ["week", "plan-01", "2026-W06"] {
        let s = snapshot(
            &format!("{BASE}2026-02-03 checking -> vendor 7 USD #tagged for {beneficiary}\n"),
            "2026-02-20",
        );
        clean(&s);
        assert_eq!(payment(&s).covers, None);
        assert_eq!(s.book().text(payment(&s).tie), beneficiary);
        assert_eq!(flow(&s, None, None), Money::from(-7));
    }
}

#[test]
fn the_first_and_last_supported_months_have_valid_inclusive_bounds() {
    for year in ["0001", "9999"] {
        let month = if year == "0001" { "01" } else { "12" };
        let s = snapshot(
            &format!(
                "use std\nbase USD\nentity vendor\naccount checking : bank\npurpose tagged : spending\nopening {year}-{month}-01\n  checking 1000 USD\n{year}-{month}-03 checking -> vendor 31 USD #tagged for {year}-{month}\n"
            ),
            &format!("{year}-{month}-15"),
        );
        clean(&s);
        assert_eq!(
            payment(&s).covers,
            Some((
                format!("{year}-{month}-01").parse().unwrap(),
                format!("{year}-{month}-31").parse().unwrap()
            ))
        );
        assert_eq!(flow(&s, None, None), Money::from(-15));
    }
}

#[test]
fn next_on_or_after_deadlines_remain_a_separate_policy() {
    let s = snapshot(
        "use std\nbase USD\nentity ann\naccount checking : bank\n  limit 100 USD\n  law inspect\n    on in\n    count self.limit as observed\n2026-12-15 checking now limit 200 USD until 02-01\n2027-01-31 ann -> checking 1 USD\n2027-02-02 ann -> checking 1 USD\n",
        "2027-02-02",
    );
    clean(&s);
    let counted: Money = s
        .run()
        .tallies
        .iter()
        .filter(|(key, _)| s.book().text(key.line) == "observed")
        .map(|(_, value)| *value)
        .sum();
    assert_eq!(counted, Money::from(300));
}

#[test]
fn shared_week_geometry_preserves_existing_native_week_totals() {
    let s = snapshot(
        "use std\nbase USD\nentity vendor\naccount checking : bank\n  law inspect\n    on out\n    count total(out, week) as observed\nopening 2025-12-01\n  checking 1000 USD\n2025-12-28 checking -> vendor 1 USD\n2025-12-29 checking -> vendor 2 USD\n2026-01-03 checking -> vendor 3 USD\n2026-01-04 checking -> vendor 4 USD\n2026-01-05 checking -> vendor 5 USD\n",
        "2026-01-05",
    );
    clean(&s);
    let counted: Money = s
        .run()
        .tallies
        .iter()
        .filter(|(key, _)| s.book().text(key.line) == "observed")
        .map(|(_, value)| *value)
        .sum();
    assert_eq!(counted, Money::from(22));
}

#[test]
fn deferred_written_contract_parts_keep_their_original_lexical_context() {
    let sources = vec![
        Source::new(
            "first.ax",
            format!(
                "{BASE}contract pay with ann\n  28 USD monthly on 3 into checking #tagged\n  from 2027-02-01\n2026\n2027-02-03 pay\n  -> checking 28 USD #tagged for 02-01..02-28\n"
            ),
        ),
        Source::new("last.ax", "2029-08\n"),
    ];
    let s = Snapshot::new(sources, "2027-02-20".parse().unwrap());
    clean(&s);
    assert!(
        s.run()
            .postings
            .iter()
            .any(|p| p.covers
                == Some(("2026-02-01".parse().unwrap(), "2026-02-28".parse().unwrap())))
    );
}
