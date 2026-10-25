use axiom_kernel::*;
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-12-31".parse().unwrap(),
    )
}
fn counted(snapshot: &Snapshot, line: &str) -> Money {
    snapshot
        .book()
        .names()
        .get(line)
        .and_then(|line| snapshot.run().counted(line, 2026))
        .unwrap_or_default()
}
#[test]
fn context_values_match_actual_reference_dispatch() {
    for (source, line, expected) in [
        (
            include_str!("fixtures/context-values/context-month.ax"),
            "ctx-month",
            2,
        ),
        (
            include_str!("fixtures/context-values/context-payee.ax"),
            "ctx-payee",
            1,
        ),
        (
            include_str!("fixtures/context-values/context-payee-incoming.ax"),
            "ctx-payee",
            0,
        ),
        (
            include_str!("fixtures/context-values/context-payee-internal.ax"),
            "ctx-payee",
            0,
        ),
        (
            include_str!("fixtures/context-values/context-flow.ax"),
            "ctx-flow",
            1,
        ),
        (
            include_str!("fixtures/context-values/context-flow-code-missing.ax"),
            "ctx-flow",
            0,
        ),
        (
            include_str!("fixtures/context-values/context-description.ax"),
            "ctx-description",
            1,
        ),
    ] {
        let s = snapshot(source);
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(counted(&s, line), Money::from(expected), "{line}");
    }
}
#[test]
fn explicit_payee_and_custody_keep_the_declared_party() {
    let s = snapshot(
        "base USD\nentity vendor\n  via reserve\nentity intermediary\naccount checking\naccount reserve\n  law inspect\n    on in\n    when payee is intermediary\n    count 1 USD as read-payee\nopening 2026-01-01\n  checking 10 USD\n2026-02-03 checking -> vendor 1 USD via intermediary\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(counted(&s, "read-payee"), Money::ONE);
    assert_eq!(
        s.run().balance(
            s.book().names().get("reserve").unwrap(),
            s.book().base(),
            s.at()
        ),
        Money::ONE
    );
}
#[test]
fn a_local_flow_is_the_current_context_marker_and_text_never_uses_name_aliases() {
    let s = snapshot(
        "base USD\nentity vendor\naccount me/receipt-note\naccount checking\n  law inspect\n    on out\n    let current = flow\n    when current is ^receipt\n    when description == \"receipt-note\"\n    count 1 USD as matched\nopening 2026-01-01\n  checking 10 USD\n2026-02-03 checking -> vendor 1 USD ^receipt \"receipt-note\"\n2026-02-04 checking -> vendor 1 USD ^other \"receipt-note\"\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(counted(&s, "matched"), Money::ONE);
}
#[test]
fn contextual_availability_is_shared_with_source_binding() {
    for source in [
        include_str!("fixtures/context-values/context-flow-timed-invalid.ax"),
        include_str!("fixtures/context-values/context-payee-gain-invalid.ax"),
    ] {
        let s = snapshot(source);
        assert!(s.run().has_errors());
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("not available")),
            "{:?}",
            s.run().diagnostics
        );
    }
}

#[test]
fn checks_parse_description_text_before_the_optional_message() {
    let s = snapshot(
        "base USD\nentity vendor\naccount checking\n  law inspect\n    on in\n    require description == \"receipt-note\" \"unexpected description\"\n    count 1 USD as matched\n2026-01-02 vendor -> checking 1 USD \"receipt-note\"\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(counted(&s, "matched"), Money::ONE);
    let bad = snapshot(
        "base USD\naccount checking\n  law inspect\n    on in\n    require 1 == 1 ignored\n",
    );
    assert!(
        bad.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::Syntax)
    );
}
