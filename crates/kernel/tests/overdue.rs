use axiom_kernel::{
    ledger::EffectKind,
    query::{Cell, Query, View},
    *,
};
use std::sync::atomic::AtomicBool;

fn snapshot(text: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("claims.ax", text)], at.parse().unwrap())
}
fn overdue(s: &Snapshot) -> Vec<&Diagnostic> {
    s.run()
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::Overdue)
        .collect()
}
const INVOICE: &str = include_str!("fixtures/overdue/invoice.ax");

#[test]
fn due_day_warning_is_inclusive_but_claim_status_remains_strict() {
    for (at, count) in [("2026-01-31", 0), ("2026-02-01", 1), ("2026-02-02", 1)] {
        let s = snapshot(INVOICE, at);
        assert!(!s.run().has_errors());
        let warnings = overdue(&s);
        assert_eq!(warnings.len(), count, "{at}");
        if at == "2026-02-01" {
            assert_eq!(warnings[0].severity, Severity::Warning);
            assert_eq!(
                warnings[0].message,
                "ann still owes 300.00 USD, 0 days past its due day 2026-02-01"
            );
            assert_eq!(
                serde_json::to_value(warnings[0]).unwrap()["code"],
                "overdue"
            );
            let claims = s.query(&Query {
                view: View::Claims,
                ..Query::default()
            });
            assert!(
                claims
                    .cells
                    .iter()
                    .any(|cell| matches!(cell, Cell::Text(text) if text == "owed"))
            );
        }
    }
}

#[test]
fn relief_no_due_and_payables_use_the_actual_remaining_parcel() {
    for (text, expected) in [
        (
            include_str!("fixtures/overdue/partial.ax"),
            Some("200.00 USD"),
        ),
        (include_str!("fixtures/overdue/settled.ax"), None),
        (include_str!("fixtures/overdue/waived.ax"), None),
        (include_str!("fixtures/overdue/partial-waived.ax"), None),
        (include_str!("fixtures/overdue/no-due.ax"), None),
        (include_str!("fixtures/overdue/payable.ax"), None),
    ] {
        let s = snapshot(text, "2026-02-02");
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(overdue(&s).len(), usize::from(expected.is_some()));
        if let Some(expected) = expected {
            assert!(overdue(&s)[0].message.contains(expected));
        }
    }
}

#[test]
fn returning_one_acquisition_coalesces_but_siblings_and_invocations_stay_distinct() {
    for (text, amounts) in [
        (
            include_str!("fixtures/overdue/transfer.ax"),
            vec!["260.00 USD"],
        ),
        (
            include_str!("fixtures/overdue/return.ax"),
            vec!["300.00 USD"],
        ),
        (
            include_str!("fixtures/overdue/siblings.ax"),
            vec!["300.00 USD", "200.00 USD"],
        ),
        (
            include_str!("fixtures/overdue/identical-invocations.ax"),
            vec!["10.00 USD", "10.00 USD"],
        ),
        (
            include_str!("fixtures/overdue/clauses-positive.ax"),
            vec!["10.00 USD", "20.00 USD"],
        ),
        (
            include_str!("fixtures/overdue/clauses-codes.ax"),
            vec!["10.00 USD", "20.00 USD"],
        ),
        (
            include_str!("fixtures/overdue/clauses.ax"),
            vec!["20.00 USD"],
        ),
    ] {
        let s = snapshot(text, "2026-02-02");
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        let warnings = overdue(&s);
        assert_eq!(warnings.len(), amounts.len(), "{text}");
        for (warning, amount) in warnings.iter().zip(amounts) {
            assert!(warning.message.contains(amount), "{:?}", warnings);
            assert!(warning.message.ends_with("2026-02-01"));
        }
    }
}

#[test]
fn generated_claim_conversion_suppresses_missed_even_after_payment() {
    for at in [
        "2026-01-05",
        "2026-01-06",
        "2026-01-16",
        "2026-01-17",
        "2026-01-31",
    ] {
        let s = snapshot(include_str!("fixtures/overdue/generated.ax"), at);
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(overdue(&s).len(), usize::from(at >= "2026-01-17"));
        assert!(!s.run().diagnostics.iter().any(|d| d.code == Code::Missed));
        if at == "2026-01-17" {
            assert!(overdue(&s)[0].message.contains("16 days"));
            assert_eq!(s.run().claims[0].acquired(s.run()).to_string(), at);
        }
    }
    for text in [
        include_str!("fixtures/overdue/generated-kept.ax"),
        include_str!("fixtures/overdue/generated-paid.ax"),
    ] {
        let s = snapshot(text, "2026-01-31");
        assert!(s.run().diagnostics.is_empty(), "{:?}", s.run().diagnostics);
    }
}

#[test]
fn future_authored_payment_cannot_suppress_a_query_date_warning() {
    let s = snapshot(
        include_str!("fixtures/overdue/future-settlement.ax"),
        "2026-02-02",
    );
    assert_eq!(overdue(&s).len(), 1);
    assert!(overdue(&s)[0].message.contains("300.00 USD"));
    assert!(overdue(&s.on("2026-02-10".parse().unwrap())).is_empty());
}

#[test]
fn ordinary_law_diagnostics_and_settlement_are_preserved() {
    let s = snapshot(include_str!("fixtures/overdue/law.ax"), "2026-02-02");
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Law)
            .count(),
        1
    );
    assert_eq!(overdue(&s).len(), 1);
    assert!(overdue(&s)[0].message.contains("280.00 USD"));
    assert_eq!(
        s.run()
            .effects
            .iter()
            .filter(|effect| effect.kind == EffectKind::Count)
            .count(),
        0
    );
}

#[test]
fn a_known_claim_end_needs_neither_its_unknown_opposite_nor_an_fx_quote() {
    let s = snapshot(
        "base USD\naccount checking\naccount owed : receivable\n2026-01-02 checking ? USD -> owed 10 EUR due 2026-02-01\n",
        "2026-02-02",
    );
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .filter(|d| d.code != Code::Overdue)
            .map(|d| d.code)
            .collect::<Vec<_>>(),
        [Code::Inference]
    );
    assert_eq!(overdue(&s).len(), 1);
    assert!(overdue(&s)[0].message.contains("10.00 EUR"));
    assert_eq!(s.run().postings[0].outgoing(s.run()).known(), None);
    assert_eq!(s.run().claims[0].quantity(s.run()).value, Money::from(10));
}

#[test]
fn dated_views_and_normal_or_prepared_first_forecasts_do_not_retain_terminal_warnings() {
    let spec = forecast::Spec {
        until: "2026-03-31".parse().unwrap(),
        paths: 1,
        infer: false,
        ..forecast::Spec::default()
    };
    let cancel = AtomicBool::new(false);
    let mut forecasts = Vec::new();
    for normal_first in [true, false] {
        let s = snapshot(INVOICE, "2026-02-02");
        if normal_first {
            assert_eq!(overdue(&s).len(), 1);
        }
        let first = forecast::forecast(&s, &spec, &cancel);
        let second = forecast::forecast(&s, &spec, &cancel);
        assert_eq!(
            serde_json::to_value(&first).unwrap(),
            serde_json::to_value(second).unwrap()
        );
        assert!(!first.diagnostics.iter().any(|d| d.code == Code::Overdue));
        assert_eq!(overdue(&s).len(), 1);
        assert!(overdue(&s.on("2026-01-31".parse().unwrap())).is_empty());
        assert_eq!(overdue(&s.on("2026-02-02".parse().unwrap())).len(), 1);
        forecasts.push(serde_json::to_value(first).unwrap());
    }
    assert_eq!(forecasts[0], forecasts[1]);
}
