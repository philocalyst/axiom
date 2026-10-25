use axiom_kernel::{
    query::{Cell, Query, Table, View},
    *,
};
fn m(s: &str) -> Money {
    scalar::decimal(s).unwrap()
}
fn d(s: &str) -> Day {
    s.parse().unwrap()
}
fn snap(s: &str) -> Snapshot {
    let s = Snapshot::new(vec![Source::new("axiom.ax", s)], d("2025-12-31"));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    s
}
fn table(s: &Snapshot, target: &str, from: Option<Day>) -> Table<'static> {
    s.query(&Query {
        view: View::Register,
        target: Some(target.into()),
        from,
        ..Default::default()
    })
    .into_owned()
}
fn amounts(t: &Table<'_>) -> Vec<(String, Money, String, Money)> {
    (0..t.rows.len())
        .map(|i| {
            let r = t.row(i).unwrap();
            let Cell::Date(day) = r[0] else { panic!() };
            let Cell::Amount { value, unit } = &r[3] else {
                panic!()
            };
            let Cell::Amount { value: balance, .. } = r[4] else {
                panic!()
            };
            assert!(t.rows[i].anchor.is_some());
            assert!(t.rows[i].location.is_some());
            (day.to_string(), *value, unit.to_string(), balance)
        })
        .collect()
}
const TRADES: &str = "base USD\ncommodity USD\n  precision 2\ncommodity VTI\n  precision 0\npurpose fees : spending\naccount assets/broker\naccount assets/checking\nopening 2024-01-01\n  checking 5000 USD\n  broker 10 VTI basis 1000 USD since 2020-01-01\n";
#[test]
fn purchase_register_matches_complete_reference_sides_openings_and_running_balances() {
    let s = snap(&format!(
        "{TRADES}2025-04-01 checking 2000 USD -> broker 7 VTI\n  5 USD #fees\n"
    ));
    assert_eq!(
        amounts(&table(&s, "assets/broker", None)),
        [
            ("2024-01-01".into(), m("10"), "VTI".into(), m("10")),
            ("2025-04-01".into(), m("7"), "VTI".into(), m("17")),
            ("2025-04-01".into(), m("5"), "USD".into(), m("5"))
        ]
    );
    assert_eq!(
        amounts(&table(&s, "assets/checking", None)),
        [
            ("2024-01-01".into(), m("5000"), "USD".into(), m("5000")),
            ("2025-04-01".into(), m("-2000"), "USD".into(), m("3000")),
            ("2025-04-01".into(), m("-5"), "USD".into(), m("2995"))
        ]
    );
    let t = table(&s, "assets/checking", Some(d("2025-01-01")));
    assert_eq!(t.rows.len(), 2);
    assert_eq!(amounts(&t)[0].3, m("3000"));
    let all = s.query(&Query {
        view: View::Register,
        ..Default::default()
    });
    assert_eq!(all.rows.len(), 6);
}
#[test]
fn sale_register_matches_reference_destination_currency_and_fee_reversal() {
    let s = snap(&format!(
        "{TRADES}2025-03-01 broker 10 VTI -> checking 1500 USD\n  - 10 USD #fees\n"
    ));
    assert_eq!(
        amounts(&table(&s, "assets/broker", None)),
        [
            ("2024-01-01".into(), m("10"), "VTI".into(), m("10")),
            ("2025-03-01".into(), m("-10"), "VTI".into(), m("0")),
            ("2025-03-01".into(), m("10"), "USD".into(), m("10"))
        ]
    );
    assert_eq!(
        amounts(&table(&s, "assets/checking", None)),
        [
            ("2024-01-01".into(), m("5000"), "USD".into(), m("5000")),
            ("2025-03-01".into(), m("1500"), "USD".into(), m("6500")),
            ("2025-03-01".into(), m("-10"), "USD".into(), m("6490"))
        ]
    );
}
#[test]
fn intraday_changes_survive_end_of_day_coalescing() {
    let s = snap(
        "account checking : bank\nopening 2025-01-01\n  checking 100 USD\n2025-01-01 checking -> one 10 USD\n2025-01-01 checking -> two 20 USD\n2025-01-01 checking <- client 5 USD\n",
    );
    let t = table(&s, "checking", None);
    assert_eq!(
        amounts(&t)
            .into_iter()
            .map(|(_, q, _, b)| (q, b))
            .collect::<Vec<_>>(),
        [
            (m("100"), m("100")),
            (m("-10"), m("90")),
            (m("-20"), m("70")),
            (m("5"), m("75"))
        ]
    );
    let p = s.run().index[&ledger::PositionKey {
        place: axiom_kernel::ledger::Place::Account(s.book().names().get("checking").unwrap()),
        unit: s.book().base(),
    }];
    assert_eq!(s.run().histories.at(p, d("2024-12-31")), m("0"));
    assert_eq!(s.run().histories.at(p, d("2025-01-01")), m("75"));
    assert_eq!(s.run().histories.at(usize::MAX, d("2025-01-01")), m("0"));
}
#[test]
fn debt_register_uses_owed_sign_and_canonical_payment_changes() {
    let s = snap(
        "account checking : bank\naccount visa : credit-card\nopening 2025-01-01\n  checking 1000 USD\n  visa 500 USD\n2025-01-02 checking -> visa 100 USD\n",
    );
    assert_eq!(
        amounts(&table(&s, "visa", None))
            .into_iter()
            .map(|(_, q, _, b)| (q, b))
            .collect::<Vec<_>>(),
        [(m("500"), m("500")), (m("-100"), m("400"))]
    );
}
#[test]
fn a_same_account_exchange_projects_each_canonical_commodity_once() {
    let s = snap(
        "commodity EUR : currency\naccount wallet : bank\nopening 2025-01-01\n  wallet 100 USD\n  wallet 10 EUR basis 11 USD\n2025-01-02 wallet 20 USD -> wallet 15 EUR\n",
    );
    let t = table(&s, "wallet", None);
    let rows = amounts(&t);
    assert_eq!(rows.len(), 4);
    assert_eq!(
        (rows[2].1, rows[2].2.as_str(), rows[2].3),
        (m("-20"), "USD", m("80"))
    );
    assert_eq!(
        (rows[3].1, rows[3].2.as_str(), rows[3].3),
        (m("15"), "EUR", m("25"))
    );
}

#[test]
fn canonical_stock_split_changes_do_not_need_posting_replay() {
    let s = snap(
        "commodity VTI : security\n  precision 0\naccount broker : brokerage\nopening 2025-01-01\n  broker 10 VTI basis 100 USD\n2025-01-02 VTI split 2\n2025-01-02 VTI split 3\n",
    );
    assert_eq!(s.run().postings.len(), 0);
    assert_eq!(
        amounts(&table(&s, "broker", None))
            .into_iter()
            .map(|(_, q, _, b)| (q, b))
            .collect::<Vec<_>>(),
        [(m("10"), m("10")), (m("10"), m("20")), (m("40"), m("60"))]
    );
}
#[test]
fn same_day_claim_residual_changes_keep_all_before_and_after_values() {
    let s = snap(
        "account checking : bank\n2025-01-01 ann owes me 300 USD ^invoice\n2025-01-01 checking <- ann 100 USD ^invoice\n2025-01-01 ^invoice waived\n",
    );
    let rows: Vec<_> = s
        .run()
        .histories
        .changes()
        .filter_map(|c| {
            matches!(c.subject, ledger::HistorySubject::Claim(0))
                .then_some((c.before, c.step.value))
        })
        .collect();
    assert_eq!(
        rows,
        [(m("0"), m("300")), (m("300"), m("200")), (m("200"), m("0"))]
    );
    assert_eq!(s.run().histories.claim_at(0, d("2025-01-01")), m("0"));
}
#[test]
fn shared_loan_anchors_do_not_confuse_equal_interest_and_principal_amounts() {
    let s = snap(
        "account checking : bank\ncontract loan with lender\n  loan 100 USD on 2025-01-01 at 1200% over 1m\n  monthly on 1 from checking\nopening 2025-01-01\n  checking 1000 USD\n2025-01-01 loan\n2025-02-01 loan\n",
    );
    let t = table(&s, "checking", None);
    let details: Vec<_> = (0..t.rows.len())
        .filter_map(|i| {
            let row = t.row(i).unwrap();
            let Cell::Date(day) = row[0] else { panic!() };
            if day != d("2025-02-01") {
                return None;
            }
            let Cell::Name(to) = &row[2] else { panic!() };
            let Cell::Name(purpose) = &row[6] else {
                panic!()
            };
            Some((to.name.to_string(), purpose.name.to_string()))
        })
        .collect();
    assert_eq!(
        details,
        [
            ("lender".into(), "interest".into()),
            ("loan".into(), "principal".into())
        ]
    );
}

#[test]
fn physical_asset_quantity_changes_borrow_their_cash_transaction_provenance() {
    let s = snap(
        "account checking : bank\nasset house : thing\nopening 2025-01-01\n  checking 1000 USD\n2025-01-02 checking -> seller 100 USD #purchase of house\n2025-02-01 checking <- buyer 150 USD #sale of house\n",
    );
    let t = table(&s, "house", None);
    assert_eq!(
        amounts(&t)
            .into_iter()
            .map(|(_, q, _, b)| (q, b))
            .collect::<Vec<_>>(),
        [(m("1"), m("1")), (m("-1"), m("0"))]
    );
    assert!(matches!(t.row(1).unwrap()[7],Cell::Amount{value,..}if value==m("50")));
    let origins: Vec<_> = s
        .run()
        .histories
        .changes()
        .filter_map(|change| {
            let ledger::HistorySubject::Position(index) = change.subject else {
                return None;
            };
            (s.book().text(s.run().positions[index].key.place.label()) == "house")
                .then_some(change.step.origin)
        })
        .collect();
    assert_eq!(
        origins,
        [
            ledger::HistoryOrigin::Posting(0),
            ledger::HistoryOrigin::Posting(1)
        ]
    );
}

#[test]
fn equal_amount_postings_with_one_anchor_have_distinct_typed_history_origins() {
    let s = snap(
        "account checking : bank\ncontract loan with lender\n  loan 100 USD on 2025-01-01 at 1200% over 1m\n  monthly on 1 from checking\nopening 2025-01-01\n  checking 1000 USD\n2025-01-01 loan\n2025-02-01 loan\n",
    );
    let run = s.run();
    assert_eq!(run.postings[1].anchor, run.postings[2].anchor);
    assert_eq!(
        run.postings[1].known_amount(),
        run.postings[2].known_amount()
    );
    let checking = s.book().names().get("checking").unwrap();
    let origins: Vec<_> = run
        .histories
        .changes()
        .filter_map(|change| {
            let ledger::HistorySubject::Position(index) = change.subject else {
                return None;
            };
            (run.positions[index].key.place.label() == checking
                && change.step.day == d("2025-02-01"))
            .then_some(change.step.origin)
        })
        .collect();
    assert_eq!(
        origins,
        [
            ledger::HistoryOrigin::Posting(1),
            ledger::HistoryOrigin::Posting(2)
        ]
    );
}

#[test]
fn derived_changes_link_to_their_actual_posting_and_keep_source_provenance() {
    let s = snap(
        "kind generous : bank\n  law extra\n    on flow\n    derive donor -> self 1 USD\nentity donor\naccount checking : generous\n2025-01-01 checking <- donor 10 USD\n",
    );
    let origins: Vec<_> = s
        .run()
        .histories
        .changes()
        .map(|change| change.step.origin)
        .collect();
    assert_eq!(
        origins,
        [
            ledger::HistoryOrigin::Posting(0),
            ledger::HistoryOrigin::Posting(1)
        ]
    );
    for change in s.run().histories.changes() {
        let ledger::HistoryOrigin::Posting(index) = change.step.origin else {
            panic!()
        };
        assert_eq!(
            s.run().history_anchor(change.step.origin),
            Some(s.run().postings[index].anchor)
        );
    }
}

#[test]
fn register_borrows_the_effective_posted_note_through_settlement() {
    let s = snap(
        "account checking : bank\nopening 2025-01-01\n  checking 100 USD\n2025-01-02 checking -> vendor 10 USD \"invoice\"\n2025-01-03 checking -> vendor (5 USD) \"card pending\" ^payment\n2025-01-04 ^payment settled\n",
    );
    let report = s.query(&Query {
        view: View::Register,
        target: Some("checking".into()),
        ..Default::default()
    });
    assert_eq!(report.columns.last().unwrap(), "Note");
    assert_eq!(report.rows.len(), 3);
    for (row, note) in [(1, "invoice"), (2, "card pending")] {
        assert!(
            matches!(&report.row(row).unwrap()[8], Cell::Text(std::borrow::Cow::Borrowed(value)) if *value == note)
        );
    }
    assert_eq!(
        s.book().text(s.run().postings[1].attribution.description),
        "card pending"
    );
}
