use axiom_kernel::*;
#[test]
fn default_claim_kinds_have_standard_classes_and_real_kind_bindings() {
    for import in ["", "use std\n"] {
        let snapshot = Snapshot::new(
            vec![Source::new(
                "main.ax",
                format!(
                    "{import}base USD\nentity client\naccount owed : receivable\n  law counted\n    on flow\n    when to is receivable\n    count value(amount, USD) as accepted\naccount bill : payable\n2026-01-02 client -> owed 100 USD\n2026-01-03 bill -> client 40 USD\n"
                ),
            )],
            "2026-01-05".parse().unwrap(),
        );
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        let book = snapshot.book();
        let owed = book.names().get("owed").unwrap();
        let bill = book.names().get("bill").unwrap();
        for kind in ["receivable", "payable"] {
            let name = book.names().get_in(Namespace::Kind, kind).unwrap();
            assert_eq!(book.definitions()[&name].sort, Sort::Kind);
        }
        assert!(book.is_claim(owed));
        assert!(!book.is_debt(owed));
        assert!(book.is_claim(bill));
        assert!(book.is_debt(bill));
        assert_eq!(snapshot.run().claims.len(), 2);
        assert_eq!(
            snapshot
                .run()
                .counted(book.names().get("accepted").unwrap(), 2026),
            Some(Money::from(100))
        );
    }
}
#[test]
fn authored_kind_replaces_the_bootstrap_trait_instead_of_inheriting_it() {
    let book = compile(vec![Source::new(
        "main.ax",
        "kind receivable : bank\naccount owed : receivable\n",
    )]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    assert!(!book.is_claim(book.names().get("owed").unwrap()));
}
