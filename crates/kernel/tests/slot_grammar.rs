use axiom_kernel::*;

#[test]
fn malformed_slot_productions_report_the_offending_extent_and_keep_siblings() {
    for (line, offending) in [
        ("has", ""),
        ("has beneficiary", ""),
        ("has state one of", ""),
        ("has beneficiary person |", ""),
        ("has maturity date optional many", "many"),
        ("has maturity date some extra", "extra"),
        ("has beneficiary person by", ""),
        ("has beneficiary person by share extra", "extra"),
    ] {
        let text = format!(
            "base USD\nkind fixture : bank\n  {line}\n  has fine date optional\naccount vault : fixture\n  fine 2026-01-01\n"
        );
        let book = compile(vec![Source::new("book.ax", text.clone())]);
        let syntax = book
            .diagnostics()
            .iter()
            .find(|d| d.code == Code::Syntax)
            .unwrap_or_else(|| panic!("{line}: {:?}", book.diagnostics()));
        assert_eq!(&text[syntax.location.span.range()], offending, "{line}");
        let fixture = book.names().get("fixture").unwrap();
        let slots = &book.definitions()[&fixture].slots;
        assert_eq!(slots.len(), 1, "{line}");
        assert_eq!(book.text(slots[0].name), "fine");
        assert!(
            !book
                .diagnostics()
                .iter()
                .any(|d| d.code == Code::MissingRole),
            "{line}"
        );
    }
}

#[test]
fn modifiers_are_not_enum_values_and_expected_alternatives_retain_their_names() {
    let text = "base USD\nkind fixture : bank\n  has state one of active | inactive optional\n  has label one of optional | some | many | 123 optional\n  has roles entity some by share\nentity alice\naccount vault : fixture\n  state optional\n  label many\n  roles alice 100%\n";
    let book = compile(vec![Source::new("book.ax", text)]);
    let errors: Vec<_> = book
        .diagnostics()
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, Code::WrongKind);
    let fixture = book.names().get("fixture").unwrap();
    let state = book.definitions()[&fixture]
        .slots
        .iter()
        .find(|slot| book.text(slot.name) == "state")
        .unwrap();
    let schema::Range::Words(words) = &state.range else {
        panic!("not an enum")
    };
    assert_eq!(
        words
            .iter()
            .map(|&name| book.text(name))
            .collect::<Vec<_>>(),
        ["active", "inactive"]
    );
    assert_eq!((state.min(), state.max()), (0, Some(1)));
}

#[test]
fn text_lists_count_values_without_splitting_quoted_or_nested_commas() {
    let text = "base USD\nkind fixture : bank\n  has caption text\n  has labels text many\naccount vault : fixture\n  caption \"a,b\"\n  labels \"a,b\", \"c\"\n";
    let book = compile(vec![Source::new("book.ax", text)]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
}

#[test]
fn malformed_argument_sequences_cannot_fall_back_to_the_first_entity_name() {
    let book = compile(vec![Source::new(
        "book.ax",
        "base USD\nkind fixture : bank\n  has roles entity many\nentity alice\naccount vault : fixture\n  roles alice if true nope\n",
    )]);
    assert!(
        book.diagnostics().iter().any(|d| d.code == Code::WrongKind),
        "{:?}",
        book.diagnostics()
    );
}

#[test]
fn identical_sequences_share_storage_while_references_use_each_file_and_crlf_span() {
    let first = "base USD\nkind fixture : bank\n  has states one of active | inactive many\naccount first : fixture\n  states active, inactive\n";
    let second = "account second : fixture\r\n  states active, inactive\r\n";
    let book = compile(vec![
        Source::new("a.ax", first),
        Source::new("b.ax", second),
    ]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let key = book.names().get("states").unwrap();
    let ids: Vec<_> = ["first", "second"]
        .map(|name| {
            book.own_property(book.names().get(name).unwrap(), key)
                .unwrap()
                .value
        })
        .into_iter()
        .collect();
    assert_eq!(ids[0], ids[1]);
    assert_eq!(
        book.expression(ids[0]).program().unwrap_err().to_string(),
        expr::Program::compile("active, inactive")
            .unwrap_err()
            .to_string()
    );
    for (file, text) in [first, second].into_iter().enumerate() {
        for word in ["active", "inactive"] {
            let value_start = text.rfind("states ").unwrap() + "states ".len();
            let start = value_start + text[value_start..].find(word).unwrap();
            assert!(
                book.references()
                    .iter()
                    .any(|reference| reference.kind() == ReferenceKind::Literal
                        && reference.location.file == file as u32
                        && reference.location.span == Span::new(start, start + word.len())),
                "{file}: {word}"
            );
        }
    }
}
