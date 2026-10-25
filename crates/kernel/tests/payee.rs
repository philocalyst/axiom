use axiom_kernel::*;

fn book(source: &str) -> Book {
    compile(vec![Source::new(
        "book.ax",
        format!(
            "base USD\nentity vendor\nentity intermediary\nentity processor\naccount checking\naccount reserve\npurpose fee : spending\n{source}"
        ),
    )])
}
#[test]
fn ordinary_payee_is_compiled_before_physical_routing_and_explicit_via_wins() {
    let book = book(
        "2026-01-02 checking -> vendor 12 USD via intermediary\n2026-01-03 vendor -> checking 12 USD\n2026-01-04 checking -> reserve 12 USD\n",
    );
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let actual: Vec<_> = book
        .events()
        .iter()
        .map(|e| book.text(e.attribution.payee))
        .collect();
    assert_eq!(actual, ["intermediary", "vendor", ""]);
}
#[test]
fn compound_components_inherit_via_and_can_override_it() {
    let book = book(
        "2026-01-02 checking -> vendor 12 USD via intermediary\n  10 USD #fee\n  2 USD #fee via processor\n",
    );
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let header = &book.events()[0];
    let Action::Compound(id) = header.action else {
        panic!("expected compound")
    };
    let parts = &book.parts()[book.flows()[id as usize].parts.clone()];
    assert_eq!(book.text(header.attribution.payee), "intermediary");
    assert_eq!(
        parts
            .iter()
            .map(|p| book.text(p.attribution.payee))
            .collect::<Vec<_>>(),
        ["intermediary", "processor"]
    );
}
#[test]
fn via_requires_an_entity_and_statement_via_keeps_its_gap_meaning() {
    let invalid = book("2026-01-02 checking -> vendor 12 USD via reserve\n");
    assert!(
        invalid
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::WrongKind)
    );
    let statement = book("2026-01-02 checking = 12 USD via vendor\n");
    assert!(
        statement.diagnostics().is_empty(),
        "{:?}",
        statement.diagnostics()
    );
    assert!(matches!(statement.events()[0].gap, Gap::Via(_)));
    assert_eq!(statement.events()[0].attribution.payee, Sym(0));
}
#[test]
fn rename_updates_explicit_and_inferred_payee_bindings() {
    let text = "base USD\nentity vendor\nentity intermediary\naccount checking\n2026-01-02 checking -> vendor 12 USD via intermediary\n";
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", text)],
        "2026-01-03".parse().unwrap(),
    );
    let start = text.find("intermediary").unwrap() as u32;
    let edits = snapshot
        .rename(
            Location {
                file: 0,
                span: Span { start, end: start },
            },
            "processor",
        )
        .unwrap();
    let rewritten = axiom_syntax::apply(
        text,
        &edits.iter().map(|e| e.edit.clone()).collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(rewritten.contains("via processor"));
    let renamed = compile(vec![Source::new("book.ax", rewritten)]);
    assert_eq!(
        renamed.text(renamed.events()[0].attribution.payee),
        "processor"
    );
}
