use axiom_kernel::{Day, Money, Session, Source, session::EditError};

#[test]
fn reviewed_document_creation_is_versioned_and_undoes_as_one_change() {
    let at: Day = "2026-01-31".parse().unwrap();
    let mut session = Session::new(
        vec![Source::new(
            "book.ax",
            "account checking : bank\nopening 2026-01-01\n  checking 100 USD\n",
        )],
        at,
    );
    let original = session.snapshot();
    let change = session
        .replace_checked(
            original.revision(),
            "imports/bank.ax",
            "2026-01-02 checking -> vendor 10 USD\n",
        )
        .unwrap();
    let imported = session.snapshot();
    assert_eq!(imported.book().sources().len(), 2);
    assert_eq!(original.book().sources().len(), 1);
    let checking = imported.book().names().get("checking").unwrap();
    assert_eq!(
        imported.run().balance(checking, imported.book().base(), at),
        Money::from(90)
    );
    assert!(matches!(
        session.replace_checked(original.revision(), "imports/bank.ax", ""),
        Err(EditError::Stale { .. })
    ));
    assert_eq!(session.snapshot().revision(), change.after);
    assert!(session.undo());
    assert_eq!(session.snapshot().revision(), original.revision());
    assert_eq!(session.snapshot().book().sources().len(), 1);
    assert!(session.redo());
    assert_eq!(session.snapshot().revision(), change.after);
    assert_eq!(session.snapshot().book().sources().len(), 2);
}
