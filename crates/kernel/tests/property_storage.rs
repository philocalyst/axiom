use axiom_kernel::{Money, Snapshot, Source, compile};

#[test]
fn a_late_precision_parent_preserves_split_quantities_and_fifo_basis() {
    for declarations in [
        "kind fractional : security\n  precision 7\ncommodity FOO : fractional\n",
        "commodity FOO : fractional\nkind fractional : security\n  precision 7\n",
    ] {
        let source = format!(
            "base USD\n{declarations}account broker : brokerage\naccount checking : bank\n\
             opening 2026-01-01\n  broker 3 FOO basis 30 USD since 2025-01-01\n\
             2026-01-01 FOO = 10 USD\n2026-01-10 FOO split 1 for 2\n\
             2026-01-10 FOO = 20 USD\n2026-01-12 broker 1 FOO -> checking @ 30 USD\n"
        );
        let snapshot = Snapshot::new(
            vec![Source::new("split.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        let run = snapshot.run();
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let foo = snapshot.book().names().get("FOO").unwrap();
        assert_eq!(snapshot.book().precision(foo), 7);
        let lot = run.lots().next().unwrap();
        assert_eq!(lot.quantity, "0.5".parse::<Money>().unwrap());
        assert_eq!(lot.basis(), Some("10".parse().unwrap()));
        let gain: Money = run.realizations.iter().map(|r| r.gain.unwrap()).sum();
        assert_eq!(gain, "10".parse().unwrap());
    }
}

#[test]
fn own_borrowed_records_preserve_root_merges_and_raw_source_forms() {
    let book = compile(vec![Source::new(
        "raw.ax",
        "purpose income\n  ceiling 1 USD\n  retained ((true))\n\
         purpose income\n  ceiling 2 USD\n\
         account vault : fixture\n  123 7 USD\n  \"quoted-key\" 9 USD\n\
         kind fixture : bank\n  inherited 3 USD\n",
    )]);
    let income = book
        .names()
        .get_in(axiom_kernel::Namespace::Purpose, "income")
        .unwrap();
    assert_eq!(book.property(income, "ceiling"), Some("2 USD"));
    assert_eq!(book.property(income, "retained"), Some("((true))"));
    let vault = book.names().get("vault").unwrap();
    let inherited = book.names().get("inherited").unwrap();
    assert!(book.own_property(vault, inherited).is_none());
    assert_eq!(book.property(vault, "inherited"), Some("3 USD"));
    assert_eq!(book.property(vault, "123"), Some("7 USD"));
    assert_eq!(book.property(vault, "\"quoted-key\""), Some("9 USD"));
    assert_eq!(book.properties(vault).len(), 2);
    let keys: Vec<_> = book.properties(vault).map(|(key, _)| key).collect();
    let reversed: Vec<_> = book.properties(vault).rev().map(|(key, _)| key).collect();
    assert_eq!(keys.iter().rev().copied().collect::<Vec<_>>(), reversed);
}

#[test]
fn duplicate_generated_owner_roles_keep_the_last_written_record() {
    let book = compile(vec![Source::new(
        "roles.ax",
        "entity alice : person\nentity acme : employer\n\
         kind box : bank\n  has owner employer optional\n\
         account alice/acme/box : box\n",
    )]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let account = book.names().get("alice/acme/box").unwrap();
    assert_eq!(book.property(account, "owner"), Some("acme"));
    let generated: Vec<_> = book
        .expressions()
        .map(|e| e.source())
        .filter(|s| matches!(*s, "alice" | "acme"))
        .collect();
    assert_eq!(generated, ["alice", "acme"]);
}
