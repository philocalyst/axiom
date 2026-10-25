use axiom_kernel::*;

#[test]
fn long_authored_expression_keeps_navigation_and_rename_without_stack_overflow() {
    let sum = std::iter::repeat_n("checking.balance", 10_000)
        .collect::<Vec<_>>()
        .join(" + ");
    let text = format!(
        "account checking : bank\n  law inspect\n    on in\n    count {sum} as observed\n2026-01-02 checking <- market 1 USD\n"
    );
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", text)],
        "2026-01-31".parse().unwrap(),
    );
    let book = snapshot.book();
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let name = book.names().get_in(Namespace::Value, "checking").unwrap();
    assert_eq!(book.references_to(Binding::Global(name)).count(), 10_002);
    let last = book.sources()[0].text().rfind("checking.balance").unwrap() as u32;
    assert_eq!(
        book.reference_at(0, last).and_then(Reference::binding),
        Some(Binding::Global(name))
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("nesting limit"))
    );
    let edits = snapshot
        .rename(
            Location {
                file: 0,
                span: Span {
                    start: last,
                    end: last,
                },
            },
            "wallet",
        )
        .unwrap();
    assert_eq!(edits.len(), 10_002);
}

fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("use std\n{text}"))],
        "2026-03-01".parse().unwrap(),
    )
}
fn at(s: &Snapshot, word: &str) -> Location {
    let start = s.book().sources()[0].text().find(word).unwrap() as u32;
    Location {
        file: 0,
        span: Span { start, end: start },
    }
}
#[test]
fn implicit_default_party_requires_explicit_with_only_for_related_renames() {
    let s = snapshot(
        "account checking : bank\naccount reserve : bank\ncontract quill\n  1 USD monthly from checking\n  from 2026-01-01\n",
    );
    assert_eq!(size_of::<Reference>(), 20);
    assert_eq!(size_of::<ReferenceTarget>(), 8);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert!(
        s.rename(at(&s, "quill"), "ink")
            .unwrap_err()
            .to_string()
            .contains("explicit `with`")
    );
    let edits = s.rename(at(&s, "reserve"), "savings").unwrap();
    let source = &s.book().sources()[0];
    let text = axiom_syntax::apply(
        source.text(),
        &edits.into_iter().map(|e| e.edit).collect::<Vec<_>>(),
    )
    .unwrap();
    let n = Snapshot::new(vec![source.with_text(text)], s.at());
    assert!(!n.run().has_errors(), "{:?}", n.run().diagnostics);
    assert_eq!(s.run().postings.len(), n.run().postings.len());
    assert_eq!(s.run().claims.len(), n.run().claims.len());
}
#[test]
fn parsed_boolean_words_keep_scope_and_fixed_argument_roles() {
    let s = snapshot(
        "kind pocket : asset\n  has flag bool\naccount checking : pocket\n  flag true\n  law inspect\n    on in\n    let false = 2 USD\n    let true = 3 USD\n    count 1 USD as false\n    require tally(false) == 1 USD\n    require self.flag\n    count false + true as observed\n2026-01-02 checking <- buyer 1 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(5))
    );
    let origin = s
        .book()
        .reference_at(0, at(&s, "false =").span.start)
        .unwrap()
        .binding()
        .unwrap();
    assert!(matches!(origin, Binding::Local(_)));
    assert_eq!(s.book().references_to(origin).count(), 2);
    assert!(s.rename(at(&s, "false ="), "falsity").is_ok());
}
#[test]
fn an_unbound_pattern_drops_the_law_before_a_following_effect() {
    let s = snapshot(
        "account checking : bank\n  law inspect\n    on in\n    let false = self\n    require self is false\n    count 1 USD as observed\n2026-01-02 checking <- buyer 1 USD\n",
    );
    assert!(
        s.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::UnknownName)
    );
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::ZERO)
    );
    assert!(
        !s.book()
            .rules()
            .iter()
            .any(|rule| s.book().text(rule.name) == "inspect")
    );
}

#[test]
fn qualified_contract_use_selects_its_leaf() {
    let s = snapshot(
        "account checking : bank\ncontract service/dues with vendor\n  1 USD monthly from checking\n  from 2026-01-01\n2026-01-01 service/dues\n",
    );
    let offset = s.book().sources()[0].text().rfind("dues").unwrap() as u32;
    let reference = s.book().reference_at(0, offset).unwrap();
    assert_eq!(
        s.book().sources()[0]
            .text()
            .get(reference.location.span.range()),
        Some("dues")
    );
    assert!(
        matches!(reference.binding(),Some(Binding::Global(name)) if name.namespace() == Namespace::Contract)
    );
}
