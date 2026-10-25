use axiom_kernel::*;

fn snapshot(text: &str, at: &str) -> Snapshot {
    let snapshot = Snapshot::new(vec![Source::new("terms.ax", text)], at.parse().unwrap());
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}

#[test]
fn zero_and_sibling_clauses_use_the_first_due_at_the_current_place() {
    for first in ["0", "10"] {
        let snapshot = snapshot(
            &format!(
                "use std\nbase USD\nentity client\n2026-01-02 client owes me ^invoice\n  {first} USD due 2026-02-01\n  20 USD due 2026-03-01\n"
            ),
            "2026-01-03",
        );
        for claim in &snapshot.run().claims {
            let terms = claim.terms(snapshot.book(), snapshot.run()).unwrap();
            assert_eq!(terms.due.unwrap().to_string(), "2026-02-01");
            assert_eq!(terms.payee, snapshot.book().names().get("client"));
        }
    }
}

#[test]
fn fully_carved_headers_keep_their_claim_clause() {
    let snapshot = snapshot(
        "base USD\nentity client\naccount owed : receivable\n2026-01-02 client -> owed 20 USD due 2026-02-01\n  20 USD due 2026-03-01\n",
        "2026-01-03",
    );
    let claim = &snapshot.run().claims[0];
    assert_eq!(
        claim
            .terms(snapshot.book(), snapshot.run())
            .unwrap()
            .due
            .unwrap()
            .to_string(),
        "2026-02-01"
    );
}

#[test]
fn moving_a_claim_preserves_acquisition_without_inventing_terms_at_the_new_place() {
    let snapshot = snapshot(
        "base USD\nentity client\naccount owed : receivable\naccount other : receivable\n2026-01-02 client -> owed 100 USD due 2026-02-01\n2026-01-03 owed -> other 40 USD due 2026-03-01\n",
        "2026-01-04",
    );
    let run = snapshot.run();
    assert_eq!(run.claims.len(), 2);
    assert_eq!(
        run.claims[0]
            .terms(snapshot.book(), run)
            .unwrap()
            .due
            .unwrap()
            .to_string(),
        "2026-02-01"
    );
    assert!(run.claims[1].terms(snapshot.book(), run).is_none());
    assert_eq!(run.claims[1].acquired(run).to_string(), "2026-01-02");
}

#[test]
fn debt_openings_have_a_declared_source_at_their_leaving_end() {
    let snapshot = snapshot(
        "base USD\naccount bills : payable\nopening 2026-01-01\n  bills 50 USD\n",
        "2026-01-02",
    );
    assert!(
        snapshot.run().claims[0]
            .terms(snapshot.book(), snapshot.run())
            .is_some()
    );
}

#[test]
fn monitor_claim_terms_keep_the_contract_party_and_original_due_day() {
    let snapshot = snapshot(
        "base USD\nentity client\naccount checking : bank\ncontract fee with client\n  10 USD monthly on 1 into checking\n  from 2026-01-01\n  due 5d\nopening 2026-01-01\n  checking 0 USD\n",
        "2026-01-31",
    );
    let claim = &snapshot.run().claims[0];
    let terms = claim.terms(snapshot.book(), snapshot.run()).unwrap();
    assert_eq!(terms.payee, snapshot.book().names().get("client"));
    assert_eq!(terms.due.unwrap().to_string(), "2026-01-01");
}

#[test]
fn funded_plain_cash_keeps_the_new_claim_transaction_and_due_day() {
    let snapshot = snapshot(
        "base USD\naccount checking : bank\naccount owed : receivable\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> owed 20 USD due 2026-02-01\n",
        "2026-01-03",
    );
    let claim = &snapshot.run().claims[0];
    assert_eq!(claim.acquired(snapshot.run()).to_string(), "2026-01-02");
    let terms = claim.terms(snapshot.book(), snapshot.run()).unwrap();
    assert_eq!(terms.payee, None);
    assert_eq!(terms.due.unwrap().to_string(), "2026-02-01");
}

#[test]
fn claims_and_agenda_use_the_same_first_clause_reading() {
    use query::{Cell, Query, View};
    let snapshot = snapshot(
        "base USD\nentity client\n2026-01-02 client owes me ^invoice\n  0 USD due 2026-02-01\n  20 USD due 2026-03-01\n",
        "2026-02-02",
    );
    for view in [View::Claims, View::Agenda] {
        let table = snapshot.query(&Query {
            view,
            ..Query::default()
        });
        assert!(
            table.cells.iter().any(
                |cell| matches!(cell, Cell::Date(day) if *day == "2026-02-01".parse().unwrap())
            )
        );
        assert!(
            !table.cells.iter().any(
                |cell| matches!(cell, Cell::Date(day) if *day == "2026-03-01".parse().unwrap())
            )
        );
        assert!(
            table
                .cells
                .iter()
                .any(|cell| matches!(cell, Cell::Text(text) if text == "overdue"))
        );
    }
}

#[test]
fn claim_reports_allocate_fractional_title_and_filter_other_owners() {
    use query::{Cell, Query, View};
    let snapshot = snapshot(include_str!("fixtures/claim-terms.ax"), "2026-02-02");
    for (owner, expected) in [("me", "0.60"), ("jordan", "0.40"), ("riley", "0")] {
        let table = snapshot.query(&Query {
            view: View::Claims,
            owner: Some(owner.into()),
            ..Query::default()
        });
        assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
        if owner == "riley" {
            assert!(table.rows.is_empty());
        } else {
            let Cell::Amount { value, .. } = table.row(0).unwrap()[4] else {
                panic!("remaining amount")
            };
            assert_eq!(value, expected.parse().unwrap());
        }
    }
}
