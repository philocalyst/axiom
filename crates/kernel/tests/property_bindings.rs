use axiom_kernel::*;
fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("use std\n{text}"))],
        "2026-01-31".parse().unwrap(),
    )
}
fn at(s: &Snapshot, needle: &str) -> Location {
    let start = s.book().sources()[0].text().find(needle).unwrap() as u32;
    Location {
        file: 0,
        span: Span { start, end: start },
    }
}
#[test]
fn overwritten_properties_keep_their_own_authored_name_spans() {
    let s = snapshot(
        "entity discarded : org\nentity replacement : org\naccount checking : bank\n  delegate discarded\n  delegate replacement\n  law inspect\n    on in\n    require self.delegate == replacement\n2026-01-02 checking <- buyer 1 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let offset = at(&s, "delegate discarded").span.start + 9;
    let reference = s.book().reference_at(0, offset).unwrap();
    assert_eq!(
        s.book().sources()[0]
            .text()
            .get(reference.location.span.range()),
        Some("discarded")
    );
    assert_eq!(
        reference.binding(),
        Some(Binding::Global(s.book().names().get("discarded").unwrap()))
    );
    assert!(s.rename(reference.location, "retired").is_ok());
    assert_eq!(
        s.book()
            .property(s.book().names().get("checking").unwrap(), "delegate"),
        Some("replacement")
    );
}
#[test]
fn properties_keep_late_caller_local_precedence() {
    let s = snapshot(
        "entity selected : org\naccount checking : bank\n  delegate selected\n  law inspect\n    on in\n    let selected = self\n    require self.delegate == selected\n2026-01-02 checking <- buyer 1 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let offset = at(&s, "delegate selected").span.start + 9;
    assert_eq!(
        s.book().reference_at(0, offset).unwrap().kind(),
        ReferenceKind::LateBound
    );
    assert!(s.rename(at(&s, "selected : org"), "retired").is_err());
    assert!(s.rename(at(&s, "selected = self"), "local").is_err());
}
#[test]
fn forward_commodity_precision_is_still_known_before_constant_folding() {
    let s = snapshot(
        "account checking : bank\n  fraction 1 TOKEN / 3\ncommodity TOKEN : commodity\n  precision 4\n2026-01-01 TOKEN = 1 USD\n2026-01-02 checking <- buyer checking.fraction\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let token = s.book().names().get("TOKEN").unwrap();
    assert_eq!(s.book().precision(token), 4);
    assert_eq!(
        s.run()
            .balance(s.book().names().get("checking").unwrap(), token, s.at()),
        Money::new(3333, 4)
    );
}

#[test]
fn unitless_contract_inputs_keep_their_own_binding_namespace() {
    let s = snapshot(
        "entity water : org\naccount checking : bank\nopening 2026-01-01\n  checking 100 USD\ncontract bill with vendor\n  (water) monthly on 1 from checking\n  input water\n  from 2026-01-01\n2026-01-01 bill\n  -> water = 5 USD\n2026-01-02 checking -> water 1 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let position = at(&s, "input water").span.start + 6;
    let reference = s.book().reference_at(0, position).unwrap();
    assert!(matches!(reference.binding(), Some(Binding::Input(_))));
    assert_eq!(
        s.book()
            .references()
            .iter()
            .filter(|r| r.location.span.start == position)
            .count(),
        1
    );
    assert_eq!(s.rename(reference.location, "meter").unwrap().len(), 3);
}

#[test]
fn residence_names_do_not_acquire_a_global_entity_binding() {
    let s = snapshot(
        "use us\nentity us : org\nentity dana : person\n  lives us\naccount checking : bank\n  owner dana\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let edits = s.rename(at(&s, "us : org"), "state").unwrap();
    let source = &s.book().sources()[0];
    let text = axiom_syntax::apply(
        source.text(),
        &edits.into_iter().map(|e| e.edit).collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(text.contains("lives us"));
    assert!(text.contains("entity state"));
}
