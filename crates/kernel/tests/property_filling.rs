use axiom_kernel::{expr::Value, *};
const HEAD: &str = "use std\nbase USD\nkind firm : entity\n  has partners person many by share\n  has rents person many by rent USD\nentity alice : person\nentity bob : person\n";
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn make(tail: &str) -> Book {
    compile(vec![Source::new("book.ax", format!("{HEAD}{tail}"))])
}
fn clean(book: &Book) {
    assert!(
        book.diagnostics()
            .iter()
            .all(|d| d.severity != Severity::Error),
        "{:?}",
        book.diagnostics()
    );
}
fn fill(book: &Book, key: &str, at: &str) -> Vec<schema::FilledValue> {
    book.filling_at(book.names().get("acme").unwrap(), key, day(at))
        .unwrap()
        .unwrap()
        .map(Result::unwrap)
        .collect()
}
#[test]
fn weighted_pairs_accept_non_normalized_rates_and_matching_amounts() {
    let book = make(
        "entity acme : firm\n  partners alice 1/3, bob 2\n  rents alice 880 USD, bob 120 USD\n",
    );
    clean(&book);
    let partners = fill(&book, "partners", "2026-01-01");
    assert_eq!(partners.len(), 2);
    assert_eq!(
        partners[0].value,
        Value::Name(book.names().get("alice").unwrap())
    );
    assert_eq!(
        partners[0].weight,
        Some(Value::parse_scalar("1/3").unwrap())
    );
    assert_eq!(partners[1].weight, Some(Value::scalar(2)));
    assert!(
        matches!(fill(&book, "rents", "2026-01-01")[0].weight, Some(Value::Number(_, unit, _)) if book.text(unit) == "USD")
    );
    assert!(
        !book
            .ownership()
            .owners_of(book.names().get("acme").unwrap())
            .iter()
            .any(|share| book.text(share.owner) == "alice")
    );
}
#[test]
fn pairing_precedes_capacity_and_each_weight_has_its_own_type() {
    for (field, given) in [
        ("partners", "alice 60%, bob"),
        ("partners", "alice -1"),
        ("partners", "alice 5 USD"),
        ("partners", "alice true"),
        ("partners", "alice (1 + 2)"),
        ("rents", "alice 8"),
        ("rents", "alice -8 USD"),
        ("rents", "alice 8 EUR"),
    ] {
        let book = make(&format!("entity acme : firm\n  {field} {given}\n"));
        assert!(
            book.diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error),
            "{field} {given}"
        );
    }
    let book = compile(vec![Source::new(
        "book.ax",
        "use std\nkind one : entity\n  has partner person by share\n",
    )]);
    assert!(book.diagnostics().iter().any(|d| d.code == Code::WrongKind));
    let book = make("entity acme : firm\n  partners alice 60% bob\n");
    let errors: Vec<_> = book
        .diagnostics()
        .iter()
        .filter(|d| d.code == Code::WrongKind)
        .collect();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].message.contains("has no weight"));
}
#[test]
fn inherited_weights_may_be_added_but_not_dropped_or_changed() {
    let book = make(
        "kind narrower : firm\n  has partners person some by share\nentity acme : narrower\n  partners alice 3, bob 7\n",
    );
    clean(&book);
    for declaration in [
        "person many",
        "person many by stake",
        "person many by share USD",
    ] {
        let book = make(&format!(
            "kind narrower : firm\n  has partners {declaration}\nentity acme : narrower\n  partners alice 3\n"
        ));
        assert!(
            book.diagnostics()
                .iter()
                .any(|d| d.code == Code::WrongKind && d.message.contains("widens")),
            "{declaration}: {:?}",
            book.diagnostics()
        );
    }
}
#[test]
fn dated_pair_sets_replace_and_expire_to_inherited_defaults() {
    let book = make(
        "kind family : firm\n  partners alice 2\nentity acme : family\n2026-02-01 acme now partners bob 7, alice 1/3 until 2026-02-28\n",
    );
    clean(&book);
    assert_eq!(fill(&book, "partners", "2026-01-31").len(), 1);
    assert_eq!(fill(&book, "partners", "2026-02-15").len(), 2);
    assert_eq!(
        fill(&book, "partners", "2026-03-01")[0].value,
        Value::Name(book.names().get("alice").unwrap())
    );
    let bad = make("entity acme : firm\n  partners alice 2\n2026-02-01 acme now partners bob -1\n");
    assert!(bad.diagnostics().iter().any(|d| d.code == Code::WrongKind));
    assert_eq!(
        fill(&bad, "partners", "2026-02-15")[0].weight,
        Some(Value::scalar(2))
    );
}
#[test]
fn interned_roots_relocate_value_and_weight_uses_in_each_crlf_file() {
    let first = format!("{HEAD}entity acme : firm\n  rents alice 8 USD, bob 2 USD\n");
    let second = "entity other : firm\r\n  rents alice 8 USD, bob 2 USD\r\n";
    let book = compile(vec![
        Source::new("a.ax", first),
        Source::new("b.ax", second),
    ]);
    clean(&book);
    for (file, needle, word) in [
        (1, "alice 8", "alice"),
        (1, "USD,", "USD"),
        (1, "bob 2", "bob"),
    ] {
        let start = second.find(needle).unwrap();
        let reference = book.reference_at(file, start as u32).unwrap();
        assert_eq!(reference.location.file, file);
        assert_eq!(
            reference.location.span,
            Span::new(start, start + word.len())
        );
        assert_eq!(reference.symbol().map(|name| book.text(name)), Some(word));
    }
    let error_source = "entity other : firm\r\n  partners alice -1\r\n";
    let book = compile(vec![
        Source::new(
            "a.ax",
            format!("{HEAD}entity acme : firm\n  partners alice -1\n"),
        ),
        Source::new("b.ax", error_source),
    ]);
    let errors: Vec<_> = book
        .diagnostics()
        .iter()
        .filter(|d| d.code == Code::WrongKind)
        .collect();
    assert_eq!(errors.len(), 2);
    assert!(errors.iter().any(
        |error| error.location.file == 1 && &error_source[error.location.span.range()] == "-1"
    ));
}
#[test]
fn canonical_unweighted_sets_and_address_capacity_count_values() {
    let book = compile(vec![Source::new(
        "book.ax",
        "use std\nbase USD\nkind joint : bank\n  owner person\n  has sponsor person\n  has tags text many\nentity alice : person\nentity bob : person\naccount alice/joint\n  sponsor (bob)\n  tags \"a,b\" \"c\"\n",
    )]);
    clean(&book);
    let name = book.names().get("alice/joint").unwrap();
    let tags = book
        .filling_at(name, "tags", day("2026-01-01"))
        .unwrap()
        .unwrap();
    assert_eq!(tags.len(), 2);
    assert_eq!(book.owner(name), book.names().get("alice").unwrap());
    assert_eq!(book.resolve_name("bob/joint", None).unwrap(), Some(name));
}
#[test]
fn renaming_values_and_a_name_matching_a_weight_label_keeps_the_same_pairs() {
    let source = format!(
        "{HEAD}entity share : person\nentity acme : firm\n  rents alice 8 USD, bob 2 USD\n2026-02-01 acme now rents bob 4 USD\n"
    );
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", source.clone())],
        day("2026-02-15"),
    );
    for (needle, renamed) in [
        ("alice : person", "alicia"),
        ("bob : person", "robert"),
        ("share : person", "shareholder"),
    ] {
        let start = source.find(needle).unwrap();
        let edits = snapshot
            .rename(
                Location {
                    file: 0,
                    span: Span::new(start, start),
                },
                renamed,
            )
            .unwrap();
        let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
        let text = axiom_syntax::apply(&source, &edits).unwrap();
        let book = compile(vec![Source::new("book.ax", text)]);
        clean(&book);
        let values = fill(&book, "rents", "2026-02-15");
        assert_eq!(values.len(), 1);
        assert!(
            matches!(values[0].weight, Some(Value::Number(amount, _, _)) if amount == Money::from(4))
        );
    }
}
#[test]
fn cancellation_during_large_pair_sets_does_not_publish_a_partial_snapshot() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let source = format!(
        "{HEAD}entity acme : firm\n  partners {}\n",
        "alice 1, ".repeat(4095) + "bob 2"
    );
    let calls = AtomicUsize::new(0);
    assert!(
        Snapshot::try_new(
            vec![Source::new("book.ax", source.clone())],
            day("2026-01-01"),
            &|| { calls.fetch_add(1, Ordering::Relaxed) >= 256 }
        )
        .is_err()
    );
    let book = compile(vec![Source::new("book.ax", source)]);
    clean(&book);
    assert_eq!(fill(&book, "partners", "2026-01-01").len(), 4096);
}
#[test]
fn dated_kind_values_use_the_slot_namespace() {
    let book = compile(vec![Source::new(
        "book.ax",
        "use std\nkind settings : entity\n  has selection kind\nentity acme : settings\n  selection bank\n2026-02-01 acme now selection cash\n",
    )]);
    clean(&book);
    let value = fill(&book, "selection", "2026-02-15")[0].value;
    assert!(
        matches!(value, Value::Name(name) if name.namespace() == Namespace::Kind && book.text(name) == "cash")
    );
}
#[test]
fn cardinality_represents_only_the_four_authored_counts_and_narrowing_edges() {
    use schema::Cardinality::{Many, One, Optional, Some as AtLeastOne};
    for (count, expected) in [
        (One, [false, true, false]),
        (Optional, [true, true, false]),
        (AtLeastOne, [false, true, true]),
        (Many, [true, true, true]),
    ] {
        assert_eq!(
            [count.accepts(0), count.accepts(1), count.accepts(9)],
            expected
        );
    }
    for (parent, permitted) in [
        (One, vec![One]),
        (Optional, vec![One, Optional]),
        (AtLeastOne, vec![One, AtLeastOne]),
        (Many, vec![One, Optional, AtLeastOne, Many]),
    ] {
        for child in [One, Optional, AtLeastOne, Many] {
            assert_eq!(child.narrows(parent), permitted.contains(&child));
        }
    }
    assert_eq!(std::mem::size_of::<schema::Cardinality>(), 1);
    #[cfg(target_pointer_width = "64")]
    assert!(std::mem::size_of::<schema::Slot>() <= 72);
}
#[test]
fn renaming_a_weight_commodity_updates_its_declaration_and_each_amount_root() {
    let source = "use std\ncommodity RENT : currency\nkind firm : entity\n  has rents person many by rent RENT\nentity alice : person\nentity acme : firm\n  rents alice 8 RENT\n2026-02-01 acme now rents alice 4 RENT\n";
    let snapshot = Snapshot::new(vec![Source::new("book.ax", source)], day("2026-02-15"));
    let start = source.find("RENT : currency").unwrap();
    let edits = snapshot
        .rename(
            Location {
                file: 0,
                span: Span::new(start, start),
            },
            "LEASE",
        )
        .unwrap();
    let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
    let source = axiom_syntax::apply(source, &edits).unwrap();
    let book = compile(vec![Source::new("book.ax", source)]);
    clean(&book);
    assert!(
        matches!(fill(&book, "rents", "2026-02-15")[0].weight, Some(Value::Number(amount, unit, _)) if amount == Money::from(4) && book.text(unit) == "LEASE")
    );
}
#[test]
fn repeated_rows_keep_each_pair_and_scalar_slots_keep_their_last_write() {
    let book = make(
        "kind settings : firm\n  has enabled bool\nentity acme : settings\n  partners alice 1\n  partners bob 2\n  partners alice 1\n  enabled false\n  enabled true\n",
    );
    clean(&book);
    let values = fill(&book, "partners", "2026-01-01");
    assert_eq!(values.len(), 3);
    assert_eq!(values[0].value, values[2].value);
    assert_eq!(values[0].weight, values[2].weight);
    let acme = book.names().get("acme").unwrap();
    let rows: Vec<_> = book
        .properties(acme)
        .filter(|(key, _)| book.text(*key) == "partners")
        .collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(
        rows[0].1.value, rows[2].1.value,
        "exact-text roots stay interned across rows"
    );
    assert_eq!(book.property(acme, "partners"), None);
    assert!(
        book.property_at(acme, "partners", day("2026-01-01"))
            .is_none()
    );
    assert_eq!(book.property(acme, "enabled"), Some("true"));
    assert_eq!(
        fill(&book, "enabled", "2026-01-01")[0].value,
        Value::Bool(true)
    );
}
#[test]
fn dated_whole_run_replacement_expires_to_the_nearest_inherited_run() {
    let book = make(
        "kind family : firm\n  partners alice 1\n  partners bob 2\nentity acme : family\n2026-02-01 acme now partners bob 9 until 2026-02-28\n",
    );
    clean(&book);
    assert_eq!(fill(&book, "partners", "2026-01-31").len(), 2);
    let changed = fill(&book, "partners", "2026-02-15");
    assert_eq!(changed.len(), 1);
    assert_eq!(changed[0].weight, Some(Value::scalar(9)));
    assert_eq!(fill(&book, "partners", "2026-03-01").len(), 2);
    let book = make(
        "kind family : firm\n  partners alice 1\n  partners bob 2\nentity acme : family\n  partners alice 3\n  partners bob 4\n2026-02-01 acme now partners bob 9 until 2026-02-28\n",
    );
    clean(&book);
    assert_eq!(
        fill(&book, "partners", "2026-03-01")[0].weight,
        Some(Value::scalar(3))
    );
}
#[test]
fn repeated_interned_rows_and_comments_retain_each_actual_use_span() {
    let first = format!(
        "{HEAD}kind family : firm\n  rents alice 8 USD // alice 8 USD\n  rents alice 8 USD // alice 8 USD\n"
    );
    let second = "entity acme : family\r\n  rents alice 8 USD // alice 8 USD\r\n  rents alice 8 USD // alice 8 USD\r\n";
    let book = compile(vec![
        Source::new("a.ax", first),
        Source::new("b.ax", second),
    ]);
    clean(&book);
    let values = fill(&book, "rents", "2026-01-01");
    assert_eq!(
        values.len(),
        2,
        "own repeated run replaces the inherited whole run"
    );
    for value in values {
        assert_eq!(value.location.file, 1);
        assert_eq!(&second[value.location.span.range()], "alice");
        let line_start = second[..value.location.span.start as usize]
            .rfind('\n')
            .unwrap()
            + 1;
        assert_eq!(
            value.location.span.start as usize,
            line_start + "  rents ".len()
        );
    }
    let bad_a = format!("{HEAD}entity acme : firm\n  partners alice -1 // alice -1\n");
    let bad_b = "entity other : firm\r\n  partners alice -1 // alice -1\r\n2026-02-01 other now partners alice -1 // alice -1\r\n";
    let book = compile(vec![
        Source::new("a.ax", bad_a.clone()),
        Source::new("b.ax", bad_b),
    ]);
    let errors: Vec<_> = book
        .diagnostics()
        .iter()
        .filter(|error| error.code == Code::WrongKind)
        .collect();
    assert_eq!(errors.len(), 3, "{:?}", book.diagnostics());
    for error in errors {
        let source = if error.location.file == 0 {
            bad_a.as_str()
        } else {
            bad_b
        };
        assert_eq!(&source[error.location.span.range()], "-1");
        let line_start = source[..error.location.span.start as usize]
            .rfind('\n')
            .unwrap()
            + 1;
        let comment = source[line_start..].find("//").unwrap() + line_start;
        assert!((error.location.span.end as usize) < comment);
    }
}
#[test]
fn scalar_laws_reject_many_slots_even_when_the_written_set_has_one_member() {
    for (cardinality, given) in [
        ("many by share", "alice 60%, bob 40%"),
        ("many", "alice, bob"),
        ("many", "alice"),
    ] {
        let source = format!(
            "use std\nkind shared : bank\n  has beneficiaries person {cardinality}\nentity alice : person\nentity bob : person\naccount checking : shared\n  beneficiaries {given}\n  law inspect\n    on in\n    require self.beneficiaries == alice\n2026-01-01 checking <- bob 1 USD\n"
        );
        let snapshot = Snapshot::new(vec![Source::new("book.ax", source)], day("2026-01-31"));
        clean(snapshot.book());
        assert!(
            snapshot.run().diagnostics.iter().any(|error| error
                .message
                .contains("holds several values and is unavailable as a scalar")),
            "{cardinality} {given}: {:?}",
            snapshot.run().diagnostics
        );
    }
}
#[test]
fn dated_value_span_excludes_identical_header_and_interval_dates() {
    let source = "use std\nkind settings : entity\n  has start date\nentity acme : settings\n  start 2026-01-01\n2026-02-01 acme now start (2026-02-01) until 2026-02-01 // (2026-02-01)\n";
    let book = compile(vec![Source::new("book.ax", source)]);
    clean(&book);
    let value = fill(&book, "start", "2026-02-01")[0];
    let start = source.find("now start ").unwrap() + "now start ".len();
    assert_eq!(
        value.location.span,
        Span::new(start, start + "(2026-02-01)".len())
    );
    assert_eq!(value.value, Value::Date(day("2026-02-01")));
}
