use axiom_kernel::{
    query::{Cell, Query, View},
    *,
};
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn book(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", source)],
        "2026-02-28".parse().unwrap(),
    )
}
fn clean(book: &Snapshot) {
    assert!(!book.run().has_errors(), "{:#?}", book.run().diagnostics);
}

#[test]
fn forgiving_a_claim_uses_any_alias_and_only_what_remains_after_same_day_payments() {
    let book = book(
        "account checking : bank
  law receipts
    on in
    count amount as received
opening 2026-01-01
  checking 1000 USD
2026-01-02 ann owes me 300 USD due 2026-02-01 ^i1 ^invoice
2026-01-03 ann owes me 200 USD due 2026-02-01 ^i2
2026-01-20 ^invoice waived \"not collected\"
2026-01-20 checking <- ann 100 USD ^invoice
",
    );
    clean(&book);
    assert_eq!(
        book.run()
            .claims
            .iter()
            .map(|claim| claim.remaining)
            .collect::<Vec<_>>(),
        [Money::ZERO, money("200")]
    );
    assert_eq!(book.run().written_off.len(), 1);
    let off = &book.run().written_off[0];
    assert_eq!(off.quantity.value, money("200"));
    assert_eq!(off.made.to_string(), "2026-01-02");
    assert_eq!(book.book.text(off.description), "not collected");
    assert_eq!(
        book.run()
            .counted(book.book.names.get("received").unwrap(), 2026),
        Some(money("100"))
    );
    let checking = book.book.names.get("checking").unwrap();
    assert_eq!(
        book.run().balance(checking, book.book.base, book.at),
        money("1100")
    );
    let explanation = book.query(&Query {
        view: View::Why,
        target: Some("^invoice".into()),
        ..Query::default()
    });
    assert!(explanation.cells.iter().any(
        |cell| matches!(cell, Cell::Text(text) if text.contains("claim forgiven: not collected"))
    ));
    let earlier = book.query(&Query {
        view: View::Claims,
        at: Some("2026-01-15".parse().unwrap()),
        ..Query::default()
    });
    assert_eq!(earlier.rows.len(), 2);
    assert!(
        earlier
            .cells
            .iter()
            .any(|cell| matches!(cell, Cell::Amount { value, .. } if *value == money("300")))
    );
}

#[test]
fn repeating_a_write_off_reports_that_nothing_remains_without_moving_cash() {
    let book = book(
        "account checking : bank
2026-01-02 ann owes me 300 USD ^invoice
2026-01-03 ^invoice waived
2026-01-04 ^invoice waived
",
    );
    clean(&book);
    assert_eq!(book.run().written_off.len(), 1);
    assert!(book.run().postings.is_empty());
    assert!(
        book.run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Warning
                && diagnostic.message.contains("nothing remains"))
    );
}

#[test]
fn a_write_off_cannot_name_a_claim_that_does_not_yet_exist() {
    let book = book(
        "account checking : bank
2026-01-01 ^invoice waived
2026-01-02 ann owes me 300 USD ^invoice
",
    );
    assert!(
        book.run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::UnknownName)
    );
    assert!(book.run().written_off.is_empty());
    assert_eq!(book.run().claims[0].remaining, money("300"));
}
