use axiom_kernel::*;
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn book(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", source)],
        "2026-01-31".parse().unwrap(),
    )
}
fn clean(book: &Snapshot) {
    assert!(!book.run().has_errors(), "{:#?}", book.run().diagnostics);
}

#[test]
fn inference_and_posting_share_partial_settlement_return_and_resettlement() {
    let book = book(
        "account checking : bank
opening 2026-01-01
  checking 100 USD
2026-01-02 checking -> shop ? USD
2026-01-03 checking -> vendor (30 USD) ^payment
2026-01-04 ^payment settled 10 USD
2026-01-05 checking = 70 USD
2026-01-06 ^payment returned
2026-01-07 checking = 80 USD
2026-01-08 ^payment settled 30 USD
2026-01-09 checking = 50 USD
",
    );
    clean(&book);
    assert_eq!(book.run().postings[0].known_amount().value, money("20"));
    assert_eq!(book.run().payments[0].remaining(), Money::ZERO);
    assert_eq!(book.run().payments[0].settled(), money("30"));
}

#[test]
fn partial_direct_exchange_settlements_conserve_both_commodity_quantities() {
    let book = book(
        "account checking : bank
account broker : brokerage
commodity ABC : security
  precision 2
opening 2026-01-01
  checking 100 USD
2026-01-02 checking 10 USD -> broker (3 ABC) ^trade
2026-01-03 ^trade settled 3 USD
2026-01-04 ^trade settled 3 USD
2026-01-05 ^trade settled
",
    );
    clean(&book);
    let run = book.run();
    assert_eq!(run.payments[0].remaining(), Money::ZERO);
    assert_eq!(run.payments[0].settled(), money("10"));
    let broker = book.book().names().get("broker").unwrap();
    let unit = book.book().names().get("ABC").unwrap();
    assert_eq!(run.balance(broker, unit, book.at()), money("3"));
    assert_eq!(
        run.parcels
            .live()
            .filter(|&at| run.positions[run.parcels.position[at] as usize]
                .key
                .place
                .label()
                == broker)
            .map(|at| run.parcels.basis(at).unwrap())
            .sum::<Money>(),
        money("10")
    );
}

#[test]
fn a_control_amount_must_use_the_pending_occurrences_unit() {
    let book = book(
        "account checking : bank
2026-01-02 checking -> vendor (30 USD) ^payment
2026-01-03 ^payment settled 10 EUR
",
    );
    assert!(
        book.run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::UnitMismatch)
    );
    assert!(book.run().postings.is_empty());
    assert_eq!(book.run().payments[0].remaining(), money("30"));
}

#[test]
fn planned_holes_do_not_make_actual_statements_unchecked() {
    let book = book(
        "account checking : bank
opening 2026-01-01
  checking 100 USD
2026-01-02 checking -> vendor ? USD planned
2026-01-03 checking = 90 USD
",
    );
    assert_eq!(
        book.run()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.severity == Severity::Error)
            .count(),
        1
    );
    assert!(
        book.run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Assertion)
    );
    assert!(
        !book
            .run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Inference)
    );
}
