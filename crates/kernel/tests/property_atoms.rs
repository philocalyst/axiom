use axiom_kernel::{expr::Value, *};
const HEAD: &str =
    "base USD\nkind fixture : bank\n  has enabled bool\n  has state one of active | inactive\n";
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn make(body: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{HEAD}{body}"))],
        day("2026-02-15"),
    )
}
fn property(book: &Book, name: &str, key: &str, at: &str) -> Value {
    match book
        .property_at(book.names().get(name).unwrap(), key, day(at))
        .unwrap()
    {
        PropertyRef::Value(value) => value,
        PropertyRef::Expression(id) => panic!("expected atom: {}", book.expression_text(id)),
    }
}
fn clean(snapshot: &Snapshot) {
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
}
#[test]
fn grouped_static_atoms_validate_and_inherit_without_changing_written_source() {
    let s = make("  enabled (( true ))\n  state (active)\naccount vault : fixture\n");
    clean(&s);
    let book = s.book();
    let vault = book.names().get("vault").unwrap();
    assert_eq!(book.property(vault, "enabled"), Some("(( true ))"));
    assert_eq!(
        property(book, "vault", "enabled", "2026-02-15"),
        Value::Bool(true)
    );
    assert_eq!(
        property(book, "vault", "state", "2026-02-15"),
        Value::Name(book.names().get("active").unwrap())
    );
    for word in ["true", "active"] {
        let source = book.sources()[0].text();
        let start = source.rfind(word).unwrap();
        let expected = axiom_syntax::Span::new(start, start + word.len());
        assert!(book.references().iter().any(|reference| {
            reference.kind() == ReferenceKind::Literal && reference.location.span == expected
        }));
    }
}
#[test]
fn grouped_dated_atoms_apply_and_expiry_reveals_the_original_defaults() {
    let s = make(
        "account vault : fixture\n  enabled false\n  state inactive\n2026-02-01 vault now enabled ((true)) until 1m\n2026-02-01 vault now state (active) until 1m\nentity vendor\n2026-02-10 vault <- vendor 1 USD\n",
    );
    clean(&s);
    let book = s.book();
    for (at, enabled, state) in [
        ("2026-01-31", false, "inactive"),
        ("2026-02-15", true, "active"),
        ("2026-03-02", false, "inactive"),
    ] {
        assert_eq!(property(book, "vault", "enabled", at), Value::Bool(enabled));
        assert_eq!(
            property(book, "vault", "state", at),
            Value::Name(book.names().get(state).unwrap())
        );
    }
}
#[test]
fn quotes_lists_and_arithmetic_prefixes_keep_their_rejection_and_dated_state() {
    for (enabled, state) in [
        ("\"true\"", "\"active\""),
        ("true, false", "active, inactive"),
        ("+true", "+active"),
        ("--true", "--active"),
    ] {
        let s = make(&format!(
            "account vault : fixture\n  enabled {enabled}\n  state {state}\n"
        ));
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .filter(|d| d.code == Code::WrongKind)
                .count()
                >= 2,
            "{enabled}/{state}: {:?}",
            s.book().diagnostics()
        );
        let s = make(&format!(
            "account vault : fixture\n  enabled false\n  state inactive\n2026-02-01 vault now enabled {enabled}\n2026-02-01 vault now state {state}\n"
        ));
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.code == Code::WrongKind),
            "{enabled}/{state}"
        );
        assert_eq!(
            property(s.book(), "vault", "enabled", "2026-02-15"),
            Value::Bool(false)
        );
        assert_eq!(
            property(s.book(), "vault", "state", "2026-02-15"),
            Value::Name(s.book().names().get("inactive").unwrap())
        );
    }
}
#[test]
fn the_same_parsed_source_still_reads_a_law_local_in_expression_context() {
    let s = make(
        "account vault : fixture\n  enabled (true)\n  state (active)\n  law lexical\n    on in\n    let active = 1 USD\n    let captured = (active)\n    warn captured == 1 USD\nentity vendor\n2026-02-10 vault <- vendor 1 USD\n",
    );
    clean(&s);
    assert!(s.run().diagnostics.iter().all(|d| d.code != Code::Law));
    let book = s.book();
    let state = book.names().get("state").unwrap();
    let vault = book.names().get("vault").unwrap();
    let field = book.definitions()[&vault].properties[&state].value;
    let local = book
        .steps()
        .iter()
        .find_map(|step| match step.kind {
            Instruction::Let { name, expression } if book.text(name) == "captured" => {
                Some(expression)
            }
            _ => None,
        })
        .unwrap();
    assert_eq!(
        field, local,
        "both uses share exactly one parsed expression"
    );
    assert_eq!(
        property(book, "vault", "state", "2026-02-15"),
        Value::Name(book.names().get("active").unwrap())
    );
}

#[test]
fn list_cardinality_and_quoted_commas_keep_their_existing_validation() {
    let head = "base USD\nkind sets : bank\n  has flags bool many\n  has states one of active | inactive many\naccount vault : sets\n";
    let valid = Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!("{head}  flags true, false\n  states active, inactive\n"),
        )],
        day("2026-02-15"),
    );
    clean(&valid);
    let quoted = Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!("{head}  flags true, false\n  states \"active,inactive\"\n"),
        )],
        day("2026-02-15"),
    );
    assert_eq!(
        quoted
            .book()
            .diagnostics()
            .iter()
            .filter(|diagnostic| diagnostic.code == Code::WrongKind)
            .count(),
        2
    );
}
