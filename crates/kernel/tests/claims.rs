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
            .map(|claim| claim.remaining(book.run()))
            .collect::<Vec<_>>(),
        [Money::ZERO, money("200")]
    );
    assert_eq!(book.run().written_off.len(), 1);
    let off = &book.run().written_off[0];
    assert_eq!(off.quantity.value, money("200"));
    assert_eq!(off.claim(book.run()).source.made.to_string(), "2026-01-02");
    assert_eq!(book.book().text(off.description), "not collected");
    assert_eq!(
        book.run()
            .counted(book.book().names().get("received").unwrap(), 2026),
        Some(money("100"))
    );
    let checking = book.book().names().get("checking").unwrap();
    assert_eq!(
        book.run().balance(checking, book.book().base(), book.at()),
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
    assert_eq!(book.run().postings.len(), 1);
    assert_eq!(book.run().claims[0].remaining(book.run()), Money::ZERO);
    assert_eq!(
        book.run().balance(
            book.book().names().get("checking").unwrap(),
            book.book().base(),
            book.at()
        ),
        Money::ZERO
    );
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
    assert_eq!(book.run().claims[0].remaining(book.run()), money("300"));
}

#[test]
fn residual_history_tracks_creation_payment_and_forgiveness() {
    let book = book(
        "account checking : bank
2026-01-02 ann owes me 300 USD ^invoice
2026-01-10 checking <- ann 100 USD ^invoice
2026-01-20 ^invoice waived
",
    );
    clean(&book);
    for (date, expected) in [
        ("2026-01-01", "0"),
        ("2026-01-02", "300"),
        ("2026-01-15", "200"),
        ("2026-01-31", "0"),
    ] {
        assert_eq!(
            book.run().claim_remaining(0, date.parse().unwrap()),
            money(expected)
        );
    }
    assert_eq!(
        book.run().histories.claim_at(usize::MAX, book.at()),
        Money::ZERO
    );
}

#[test]
fn economic_holdings_include_dated_receivables_and_bills_without_moving_cash() {
    let book = book(
        "account checking : bank
opening 2026-01-01
  checking 1000 USD
2026-01-02 ann owes me 300 USD ^invoice
2026-01-03 me owes vendor 50 USD ^bill
2026-01-10 checking <- ann 100 USD ^invoice
2026-01-20 ^invoice waived
",
    );
    clean(&book);
    for (date, expected) in [
        ("2026-01-01", "1000"),
        ("2026-01-05", "1250"),
        ("2026-01-15", "1250"),
        ("2026-01-31", "1050"),
    ] {
        let total: Money = book
            .run()
            .holdings_at(book.book(), date.parse().unwrap())
            .map(|holding| holding.quantity.value)
            .sum();
        assert_eq!(total, money(expected), "{date}");
    }
    let checking = book.book().names().get("checking").unwrap();
    assert_eq!(
        book.run().balance(checking, book.book().base(), book.at()),
        money("1100")
    );
    assert_eq!(
        book.run()
            .holdings(book.book())
            .map(|holding| holding.quantity.value)
            .sum::<Money>(),
        money("1050")
    );
}

#[test]
fn a_missed_receivable_exists_before_same_day_receipts_and_only_after_its_deadline() {
    let source = "account checking : bank
contract pay with acme
  100 USD monthly on 1 into checking
  from 2026-01-01
  until 2026-01-31
  due 5d
  grace 0d
opening 2026-01-01
  checking 0 USD
2026-01-07 checking <- acme 40 USD ^pay
";
    let at =
        |date: &str| Snapshot::new(vec![Source::new("axiom.ax", source)], date.parse().unwrap());
    assert!(at("2026-01-06").run().claims.is_empty());
    let after = at("2026-01-07");
    clean(&after);
    assert_eq!(after.run().claims.len(), 1);
    let claim = &after.run().claims[0];
    assert_eq!(claim.source.made.to_string(), "2026-01-07");
    assert_eq!(claim.source.due.unwrap().to_string(), "2026-01-01");
    assert_eq!(claim.remaining(after.run()), money("60"));
    assert_eq!(
        after
            .run()
            .holdings(after.book())
            .map(|holding| holding.quantity.value)
            .sum::<Money>(),
        money("100")
    );
}

#[test]
fn a_late_receipt_settles_the_earlier_receivable_without_creating_wealth_twice() {
    let source = "account checking : bank
contract pay with acme
  100 USD monthly on 1 into checking
  from 2026-01-01
  until 2026-01-31
  due 5d
  grace 0d
opening 2026-01-01
  checking 0 USD
2026-01-10 checking <- acme 100 USD ^pay
";
    let book = book(source);
    clean(&book);
    assert_eq!(book.run().claims.len(), 1);
    assert_eq!(book.run().claims[0].remaining(book.run()), Money::ZERO);
    for date in ["2026-01-08", "2026-01-11"] {
        assert_eq!(
            book.run()
                .holdings_at(book.book(), date.parse().unwrap())
                .map(|holding| holding.quantity.value)
                .sum::<Money>(),
            money("100")
        );
    }
}

#[test]
fn a_receivable_waits_for_both_the_deadline_and_the_schedule_reach() {
    let source = "account checking : bank
contract pay with acme
  100 USD monthly on 1 into checking
  from 2026-01-01
  until 2026-01-31
  due 5d
opening 2026-01-01
  checking 0 USD
";
    for (date, claims) in [("2026-01-16", 0), ("2026-01-17", 1)] {
        let snapshot = Snapshot::new(vec![Source::new("axiom.ax", source)], date.parse().unwrap());
        clean(&snapshot);
        assert_eq!(snapshot.run().claims.len(), claims, "{date}");
    }
}

#[test]
fn one_keep_adjudicates_one_due_and_closes_earlier_occurrences_even_with_long_grace() {
    // Numerical port of reference engine/monitor.rs's long-grace regression.
    let snapshot = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank
contract rent with landlord
  1000 USD monthly on 1 from checking
  from 2026-01-01
  grace 60d
opening 2026-01-01
  checking 10000 USD
2026-03-01 rent
",
        )],
        "2026-03-02".parse().unwrap(),
    );
    clean(&snapshot);
    assert_eq!(snapshot.run().kept.len(), 1);
    assert_eq!(snapshot.run().kept[0].due.to_string(), "2026-03-01");
    assert!(snapshot.run().diagnostics.iter().any(|diagnostic| {
        diagnostic.code == Code::Missed
            && diagnostic
                .message
                .contains("2 missed occurrences since 2026-01-01")
    }));
}

#[test]
fn outgoing_misses_and_incoming_promises_without_deadlines_are_not_claim_holdings() {
    for terms in [
        "100 USD monthly on 1 from checking\n  due 5d",
        "100 USD monthly on 1 into checking",
    ] {
        let book = book(&format!(
            "account checking : bank\ncontract agreement with acme\n  {terms}\n  from 2026-01-01\n  until 2026-01-31\nopening 2026-01-01\n  checking 1000 USD\n"
        ));
        clean(&book);
        assert!(book.run().claims.is_empty());
        assert_eq!(
            book.run()
                .holdings(book.book())
                .map(|holding| holding.quantity.value)
                .sum::<Money>(),
            money("1000")
        );
    }
}

#[test]
fn reports_laws_and_forecasts_share_economic_wealth_but_available_remains_cash() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "axiom.ax",
            "account checking : bank
law observe
  by 2026-01-11
  count me.balance as wealth
  count checking.balance as cash
opening 2026-01-01
  checking 1000 USD
2026-01-02 ann owes me 300 USD ^invoice
2026-01-03 me owes vendor 50 USD ^bill
2026-01-10 checking <- ann 100 USD ^invoice
",
        )],
        "2026-01-15".parse().unwrap(),
    );
    clean(&snapshot);
    let run = snapshot.run();
    assert_eq!(
        run.net_worth(snapshot.book(), snapshot.at()),
        Ok(money("1250"))
    );
    for (line, value) in [("wealth", "1250"), ("cash", "1100")] {
        assert_eq!(
            run.counted(snapshot.book().names().get(line).unwrap(), 2026),
            Some(money(value))
        );
    }
    let balances = snapshot.query(&Query::default());
    assert_eq!(balances.rows.len(), 3);
    let available = snapshot.query(&Query {
        view: View::Available,
        ..Query::default()
    });
    let spendable = available.rows.iter().position(|row| matches!(&available.cells[row.cells.start as usize], Cell::Text(label) if label == "Available to spend")).unwrap();
    assert!(
        matches!(&available.row(spendable).unwrap()[4], Cell::Amount {value,..} if *value == money("1100"))
    );
    let timeline = snapshot.query(&Query {
        view: View::Timeline,
        from: Some(snapshot.at()),
        ..Query::default()
    });
    assert!(
        matches!(&timeline.row(0).unwrap()[2], Cell::Amount { value, .. } if *value == money("1250"))
    );
    let forecast = forecast::forecast(
        &snapshot,
        &forecast::Spec {
            until: "2026-02-01".parse().unwrap(),
            infer: false,
            paths: 4,
            ..forecast::Spec::default()
        },
        &std::sync::atomic::AtomicBool::new(false),
    );
    assert!(
        forecast
            .bands
            .iter()
            .all(|band| band.worth == money("1250") && band.committed == money("1050"))
    );
}

#[test]
fn counterparty_tabs_keep_legal_owners_and_mutual_obligations_distinct() {
    let snapshot = book(
        "entity alice : person
entity bob : person
account a : bank
  owner alice
account b : bank
  owner bob
2026-01-01 vendor owes alice 100 USD ^one
2026-01-02 vendor owes alice 50 USD ^two
2026-01-03 alice owes vendor 20 USD ^bill
2026-01-04 vendor owes bob 80 USD ^other
2026-01-05 alice owes bob 40 USD ^between
",
    );
    clean(&snapshot);
    for (owner, expected, rows) in [("alice", "90", 3), ("bob", "120", 2)] {
        let table = snapshot.query(&Query {
            owner: Some(owner.into()),
            ..Query::default()
        });
        assert_eq!(table.rows.len(), rows);
        assert_eq!(
            table
                .rows
                .iter()
                .enumerate()
                .map(|(index, _)| match table.row(index).unwrap()[1] {
                    Cell::Amount { value, .. } => value,
                    _ => panic!("an economic position must have an amount"),
                })
                .sum::<Money>(),
            money(expected)
        );
        assert!(table.rows.iter().enumerate().all(
            |(index, _)| matches!(&table.row(index).unwrap()[2], Cell::Name(name) if name.name == owner)
        ));
    }
    assert_eq!(
        snapshot.run().net_worth(snapshot.book(), snapshot.at()),
        Ok(money("210"))
    );
}

#[test]
fn a_cash_transfer_between_two_holders_does_not_settle_the_creditors_tab() {
    let snapshot = book(
        "entity alice : person
entity bob : person
account a : bank
  owner alice
account b : bank
  owner bob
opening 2026-01-01
  a 100 USD
  b 0 USD
2026-01-02 alice owes bob 40 USD ^loan
2026-01-10 a -> b 40 USD ^loan
",
    );
    clean(&snapshot);
    assert_eq!(
        snapshot.run().claims[0].remaining(snapshot.run()),
        money("40")
    );
    assert!(snapshot.run().settlements.is_empty());
    for (date, alice, bob) in [("2026-01-05", "60", "40"), ("2026-01-15", "20", "80")] {
        let day = date.parse().unwrap();
        for (owner, expected) in [("alice", alice), ("bob", bob)] {
            let owner = snapshot.book().names().get(owner).unwrap();
            let holdings = snapshot
                .run()
                .holdings_at(snapshot.book(), day)
                .filter(|holding| holding.owner == owner);
            assert_eq!(
                snapshot
                    .run()
                    .value_holdings(snapshot.book(), day, holdings),
                Ok(money(expected))
            );
        }
    }
}
