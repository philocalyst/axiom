use axiom_kernel::*;

fn scoped(own: bool) -> Book {
    compile(vec![
        Source::new(
            "book.ax",
            format!(
                "use a\nuse b\nbase USD\n{}",
                if own { "param cap\n  2026 9 USD\n" } else { "" }
            ),
        ),
        Source::new("systems/a.ax", "system a\nparam cap\n  2026 10 USD\n"),
        Source::new("systems/b.ax", "system b\nparam cap\n  2026 20 USD\n"),
    ])
}
#[test]
fn optional_absence_and_requested_misses_have_distinct_contracts() {
    let book = scoped(true);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let scope = book.scopes()[0];
    for name in ["never-interned", "USD"] {
        assert!(book.find_parameter(scope, name).unwrap().is_none());
        assert_eq!(
            book.parameter_in(scope, name).unwrap_err(),
            expr::Error::Unknown(name.into())
        );
    }
    let borrowed = book.find_parameter(scope, "cap").unwrap().unwrap();
    assert!(std::ptr::eq(
        borrowed,
        book.parameter_in(scope, "cap").unwrap()
    ));
}
#[test]
fn scoped_optional_lookup_preserves_local_override_and_imported_ambiguity() {
    let book = scoped(false);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let expected = expr::Error::Type("parameter name is ambiguous between imported systems");
    assert_eq!(
        book.find_parameter(book.scopes()[0], "cap").unwrap_err(),
        expected
    );
    assert_eq!(
        book.parameter_in(book.scopes()[0], "cap").unwrap_err(),
        expected
    );
    let a = book
        .find_parameter(book.scopes()[1], "cap")
        .unwrap()
        .unwrap();
    let b = book
        .find_parameter(book.scopes()[2], "cap")
        .unwrap()
        .unwrap();
    assert_ne!(a.name, b.name);
    let own = scoped(true);
    let p = own.find_parameter(own.scopes()[0], "cap").unwrap().unwrap();
    assert_ne!(
        p.name,
        own.find_parameter(own.scopes()[1], "cap")
            .unwrap()
            .unwrap()
            .name
    );
}
#[test]
fn optional_resolution_preserves_local_property_tally_and_indexed_key_precedence() {
    let source = "use std\nbase USD\nentity client\nparam shared\n  2026 one 7 USD\nparam counted\n  2026 99 USD\nkind custom : bank\n  has shared USD\naccount checking : custom\n  shared 20 USD\n  law inspect\n    on in\n    count shared as before-local\n    let shared = 40 USD\n    count shared as local-read\n    count shared[year, one] as table-read\n    count self.shared as property-read\n    count 1 USD as counted\n    count counted as tally-read\n2026-01-05 client -> checking 10 USD\n";
    let s = Snapshot::new(
        vec![Source::new("precedence.ax", source)],
        "2026-02-01".parse().unwrap(),
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    for (line, value) in [
        ("before-local", 20),
        ("local-read", 40),
        ("table-read", 7),
        ("property-read", 20),
        ("tally-read", 1),
    ] {
        assert_eq!(
            s.run().counted(s.book().names().get(line).unwrap(), 2026),
            Some(Money::from(value)),
            "{line}"
        );
    }
}
