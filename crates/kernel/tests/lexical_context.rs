use axiom_kernel::*;
#[test]
fn rejected_trigger_and_deadline_restore_the_sibling_contract_context() {
    for trigger in ["on impossible", "by amount", "on flow"] {
        let text = format!(
            "base USD\naccount checking\nentity vendor\ncontract example with vendor\n  (leaked) monthly on 1 from checking\n  from 2026-01-01\n  law broken\n    let leaked = 5 USD\n    {trigger}\n"
        );
        let header = text.find("(leaked)").unwrap() as u32 + 1;
        let declaration = text.find("leaked =").unwrap() as u32;
        let book = compile(vec![Source::new("book.ax", text)]);
        assert!(
            matches!(
                book.reference_at(0, header).unwrap().target,
                ReferenceTarget::Unresolved(_)
            ),
            "{trigger}: {:?}",
            book.reference_at(0, header)
        );
        let declared = book.reference_at(0, declaration).unwrap();
        println!(
            "{trigger}: header={:?} declaration={declared:?}",
            book.reference_at(0, header)
        );
        assert_eq!(
            declared.binding(),
            Some(Binding::Local(LocalOrigin {
                file: 0,
                declaration
            }))
        );
        assert_eq!(declared.location.span.start, declaration);
    }
}
