use axiom_kernel::*;
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-12-31".parse().unwrap(),
    )
}
#[test]
fn patterns_bypass_locals_but_expression_names_keep_lexical_precedence() {
    for (source, expected) in [
        (
            include_str!("fixtures/name-roles/is-known-kind-local.ax"),
            0,
        ),
        (include_str!("fixtures/name-roles/ordinary-local.ax"), 1),
        (
            include_str!("fixtures/name-roles/kind-entity-constant.ax"),
            1,
        ),
        (
            include_str!("fixtures/name-roles/bare-parameter-before-kind.ax"),
            3,
        ),
    ] {
        let s = snapshot(source);
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(
            s.run()
                .counted(s.book().names.get("meta").unwrap(), 2026)
                .unwrap_or_default(),
            Money::from(expected)
        );
        // The journal endpoint still selects the entity in the value namespace.
        if let Some(client) = s.book().names.get_in(Namespace::Value, "client") {
            assert_eq!(s.book().definitions[&client].sort, Sort::Entity);
        }
    }
    let s = snapshot(include_str!("fixtures/name-roles/is-unknown-local.ax"));
    assert!(
        s.run().has_errors(),
        "an is-pattern cannot capture a local-only name"
    );
}

#[test]
fn indexed_builtin_names_keep_parameter_argument_roles() {
    for (function, missing) in [("tally", "missing"), ("total", "in")] {
        let source = format!(
            "base USD\nentity donor-party\nparam {function}\n  2026 {missing} 3 USD\naccount checking\n  law inspect\n    on in\n    count {function}[{missing}] as observed\n2026-01-02 donor-party -> checking 1 USD\n"
        );
        let s = snapshot(&source);
        assert!(
            s.run().diagnostics.iter().any(|diagnostic| diagnostic
                .message
                .contains(&format!("unknown value `{missing}`"))),
            "{:?}",
            s.run().diagnostics
        );
    }
    let s = snapshot(
        "base USD\nentity donor-party\nparam rates\n  2026 choice 3 USD\nparam choice\n  2027 4 USD\naccount checking\n  law inspect\n    on in\n    count rates[year, choice] as observed\n2026-01-02 donor-party -> checking 1 USD\n",
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("choice[2026-01-02]")),
        "{:?}",
        s.run().diagnostics
    );
    assert_eq!(
        s.run()
            .counted(s.book().names.get("observed").unwrap(), 2026)
            .unwrap_or_default(),
        Money::ZERO
    );
    assert!(s.run().effects.is_empty());
}

#[test]
fn boolean_spellings_resolve_locals_while_empty_stays_a_literal() {
    for (name, expected) in [("false", 1), ("true", 1), ("empty", 0)] {
        let s = snapshot(&format!(
            "base USD\nentity donor-party\naccount checking\n  law inspect\n    on in\n    let {name} = 1 USD\n    count {name} as observed\n2026-01-02 donor-party -> checking 1 USD\n"
        ));
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(
            s.run()
                .counted(s.book().names.get("observed").unwrap(), 2026),
            Some(Money::from(expected))
        );
    }
}

#[test]
fn boolean_spellings_use_parameters_and_entities_but_patterns_bypass_locals() {
    for (declaration, condition, amount) in [
        ("param false\n  2026 3 USD", "count false as observed", 3),
        (
            "entity false",
            "when from is false\n    count 1 USD as observed",
            1,
        ),
    ] {
        let party = if declaration.starts_with("entity") {
            "false"
        } else {
            "donor-party"
        };
        let s = snapshot(&format!(
            "base USD\nentity donor-party\n{declaration}\naccount checking\n  law inspect\n    on in\n    {condition}\n2026-01-02 {party} -> checking 1 USD\n"
        ));
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(
            s.run()
                .counted(s.book().names.get("observed").unwrap(), 2026),
            Some(Money::from(amount))
        );
    }
    let s = snapshot(
        "base USD\nentity donor-party\naccount checking\n  law inspect\n    on in\n    let false = self\n    require self is false\n    count 1 USD as observed\n2026-01-02 donor-party -> checking 1 USD\n",
    );
    assert!(s.run().has_errors());
    // Static invalid-law rejection belongs to the compiler binding producer.
    // This test proves Pattern lookup cannot capture the local false binding.
}

#[test]
fn interning_alone_never_introduces_an_expression_or_property_binding() {
    for condition in ["water == water", "owner.saved == owner.saved"] {
        let mut book = compile(vec![Source::new(
            "book.ax",
            format!(
                "base USD\nentity donor-party\nentity me\n  saved water\naccount checking\n  law inspect\n    on in\n    require {condition}\n2026-01-02 donor-party -> checking 1 USD\n"
            ),
        )]);
        book.names.intern("water");
        let run = evaluate(&book, "2026-12-31".parse().unwrap());
        assert!(
            run.diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("unknown value `water`")),
            "{:?}",
            run.diagnostics
        );
    }
    let s = snapshot(
        "base USD\nentity donor-party\nentity me\n  saved water\naccount checking\n  law inspect\n    on in\n    let water = 1 USD\n    count owner.saved as observed\n2026-01-02 donor-party -> checking 1 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(
        s.run()
            .counted(s.book().names.get("observed").unwrap(), 2026),
        Some(Money::ONE)
    );
}
