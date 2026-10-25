use axiom_kernel::{
    ledger::{Carriage, Place},
    query::{Cell, Query, View},
    *,
};
fn money(text: &str) -> Money {
    text.parse().unwrap()
}
fn snapshot(text: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new("main.ax", format!("use std\nbase USD\n{text}"))],
        "2026-01-05".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
    snapshot
}
fn total(snapshot: &Snapshot, owner: Option<&str>) -> Money {
    let table = snapshot.query(&Query {
        view: View::Balance,
        owner: owner.map(str::to_owned),
        ..Query::default()
    });
    assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
    table
        .cells
        .iter()
        .filter_map(|cell| match cell {
            Cell::Amount { value, .. } => Some(*value),
            _ => None,
        })
        .sum()
}
const LENDING: &str = "account checking : bank\naccount owed : receivable\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 checking -> owed 100 USD ^loan\n";
#[test]
fn an_obligation_only_title_is_not_a_cash_holding() {
    let snapshot = snapshot(
        "entity me : person\nentity jordan : person\nentity client\nentity studio\n  owner me 60%, jordan 40%\n2026-01-02 client owes studio 100 USD ^bill\n2026-01-03 client -> studio 10 USD\n",
    );
    let book = snapshot.book();
    let run = snapshot.run();
    assert!(!book.owned(book.names().get("studio").unwrap()));
    assert_eq!(run.claims[0].remaining(run), money("100"));
    assert!(matches!(
        run.positions[0].key.place,
        Place::Claim { incoming: true, .. }
    ));
    assert_eq!(total(&snapshot, None), money("100"));
    assert_eq!(total(&snapshot, Some("me")), money("60"));
    assert_eq!(total(&snapshot, Some("jordan")), money("40"));
}
#[test]
fn selected_claim_relief_preserves_plain_debt_beside_the_unselected_parcel() {
    let snapshot = snapshot(&format!(
        "{LENDING}2026-01-03 owed[^loan] -> checking 40 USD\n"
    ));
    let run = snapshot.run();
    let claim = &run.claims[0];
    assert_eq!(claim.remaining(run), money("100"));
    let p = run.parcels.position[claim.parcel.index()] as usize;
    assert_eq!(run.positions[p].balance, money("60"));
    assert_eq!(run.plain_cash(p), money("-40"));
    assert_eq!(
        run.parcels.origin[claim.parcel.index()],
        claim.source.anchor
    );
    assert!(run.claim_codes(snapshot.book(), claim).is_empty());
    assert!(!claim.source.codes.is_empty());
    assert_eq!(total(&snapshot, None), money("1000"));
}
#[test]
fn unselected_relief_consumes_the_existing_claim_parcel() {
    let snapshot = snapshot(&format!("{LENDING}2026-01-03 owed -> checking 40 USD\n"));
    let run = snapshot.run();
    let claim = &run.claims[0];
    assert_eq!(claim.remaining(run), money("60"));
    assert_eq!(
        run.parcels.basis(claim.parcel.index()).unwrap(),
        money("60")
    );
    assert_eq!(run.settlements.len(), 1);
    assert_eq!(run.settlements[0].basis.unwrap(), money("40"));
    assert_eq!(total(&snapshot, None), money("1000"));
}
#[test]
fn funding_shortfall_keeps_the_carried_and_fresh_source_slices() {
    let snapshot = snapshot(&LENDING.replace("100 USD ^loan", "1001 USD ^loan"));
    let run = snapshot.run();
    assert_eq!(
        run.claims
            .iter()
            .map(|claim| claim.remaining(run))
            .collect::<Vec<_>>(),
        [money("1000"), money("1")]
    );
    let origins: Vec<_> = run
        .claims
        .iter()
        .map(|claim| run.parcels.origin[claim.parcel.index()])
        .collect();
    assert_eq!(origins[0], origins[1]);
    assert_eq!(
        run.parcels.metadata[run.claims[0].parcel.index()].carriage,
        Carriage::Plain
    );
    assert_eq!(
        run.parcels.metadata[run.claims[1].parcel.index()].carriage,
        Carriage::Fresh
    );
    assert!(
        run.claims
            .iter()
            .all(|claim| claim.part(snapshot.book(), run).is_none())
    );
    assert!(run.claim_codes(snapshot.book(), &run.claims[0]).is_empty());
    assert!(!run.claim_codes(snapshot.book(), &run.claims[1]).is_empty());
    assert_eq!(total(&snapshot, None), money("1000"));
}
#[test]
fn same_owner_foreign_funding_carries_actual_basis_and_acquisition() {
    let snapshot = snapshot(
        "account checking : bank\naccount owed : receivable\nopening 2026-01-01\n  checking 100 EUR basis 50 USD\n2026-01-02 EUR = 2 USD\n2026-01-03 checking -> owed 40 EUR ^loan\n",
    );
    let run = snapshot.run();
    let claim = &run.claims[0];
    let i = claim.parcel.index();
    assert_eq!(claim.remaining(run), money("40"));
    assert_eq!(run.parcels.basis(i).unwrap(), money("20"));
    assert_eq!(run.parcels.acquired[i].to_string(), "2026-01-01");
    assert!(run.realizations.is_empty());
}
#[test]
fn failed_derived_motion_rewinds_only_descendant_inventory() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "main.ax",
            "use std\nbase USD\nasset reserve-building : thing\naccount checking : bank\n  law limit\n    on out\n    move 1 USD from checking to reserve-building\naccount owed : receivable\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 checking -> owed 100 USD ^loan\n",
        )],
        "2026-01-05".parse().unwrap(),
    );
    let run = snapshot.run();
    assert!(run.has_errors());
    assert_eq!(run.claims.len(), 1);
    assert_eq!(run.postings.len(), 1);
    assert_eq!(run.positions.len(), 2);
    assert!(
        run.positions
            .iter()
            .all(|position| position.key.unit == snapshot.book().base())
    );
    assert_eq!(run.claims[0].remaining(run), money("100"));
    assert_eq!(
        run.balance(
            snapshot.book().names().get("checking").unwrap(),
            snapshot.book().base(),
            snapshot.at()
        ),
        money("900")
    );
    assert_eq!(total(&snapshot, None), money("1000"));
}
#[test]
fn a_debt_to_receivable_motion_keeps_both_canonical_original_sides() {
    let snapshot = snapshot(
        "account checking : bank\naccount owed : receivable\naccount bill : payable\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 bill -> owed 100 USD ^both\n",
    );
    let run = snapshot.run();
    assert_eq!(run.claims.len(), 2);
    assert!(!run.claims[0].is_receivable(snapshot.book(), run));
    assert!(run.claims[1].is_receivable(snapshot.book(), run));
    assert_eq!(run.claims[0].remaining(run), money("100"));
    assert_eq!(run.claims[1].remaining(run), money("100"));
    assert_eq!(
        run.parcels.basis(run.claims[0].parcel.index()).unwrap(),
        Money::ZERO
    );
    assert_eq!(
        run.parcels.basis(run.claims[1].parcel.index()).unwrap(),
        money("100")
    );
    assert_eq!(
        run.claims[0].source_ends(run),
        run.claims[1].source_ends(run)
    );
    assert_eq!(total(&snapshot, None), money("1000"));
}
#[test]
fn debt_repayment_uses_shared_relief_and_retains_plain_overpayment() {
    for (paid, remaining, credit) in [("40", "60", "0"), ("140", "0", "40")] {
        let snapshot = snapshot(&format!(
            "account checking : bank\naccount bill : payable\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 bill -> checking 100 USD ^borrow\n2026-01-03 checking -> bill {paid} USD\n"
        ));
        let run = snapshot.run();
        let claim = &run.claims[0];
        assert_eq!(claim.remaining(run), money(remaining));
        assert!(!claim.is_receivable(snapshot.book(), run));
        let p = run.parcels.position[claim.parcel.index()] as usize;
        assert_eq!(run.plain_cash(p), money(credit));
        assert_eq!(run.positions[p].balance, money(credit) - money(remaining));
        assert_eq!(run.settlements.len(), 1);
        assert_eq!(run.settlements[0].basis.unwrap(), Money::ZERO);
        assert_eq!(total(&snapshot, None), money("1000"));
    }
}
#[test]
fn implicit_payments_use_the_whole_runtime_invoice_for_exact_relief() {
    for (payment, expected) in [
        ("400", ["300", "0", "0", "300"]),
        ("150", ["150", "150", "250", "300"]),
    ] {
        let snapshot = snapshot(&format!(
            "account checking : bank\nentity client\n2026-01-01 client owes me 300 USD ^old\n2026-01-02 client owes me ^invoice\n  150 USD ^first\n  250 USD ^second\n2026-01-03 client owes me 300 USD ^new\n2026-01-04 checking <- client {payment} USD\n"
        ));
        assert_eq!(
            snapshot
                .run()
                .claims
                .iter()
                .map(|claim| claim.remaining(snapshot.run()))
                .collect::<Vec<_>>(),
            expected.map(money)
        );
        assert_eq!(total(&snapshot, None), money("1000"));
    }
}
#[test]
fn named_payment_codes_reach_actual_parcel_codes_before_exact_policy() {
    let snapshot = snapshot(
        "account checking : bank\nentity client\n2026-01-01 client owes me 300 USD ^old\n2026-01-02 client owes me 200 USD ^new\n2026-01-04 checking <- client 100 USD ^new\n",
    );
    assert_eq!(
        snapshot
            .run()
            .claims
            .iter()
            .map(|claim| claim.remaining(snapshot.run()))
            .collect::<Vec<_>>(),
        [money("300"), money("100")]
    );
}
#[test]
fn flow_policy_override_relaxes_the_date_or_code_constraint() {
    let snapshot = snapshot(
        "account checking : bank\naccount owed : receivable\nentity client\n2026-01-01 client -> owed 300 USD ^old\n2026-01-02 client -> owed 200 USD ^middle\n2026-01-03 client -> owed 300 USD ^new\n2026-01-04 owed[lifo] -> checking 100 USD\n",
    );
    assert_eq!(
        snapshot
            .run()
            .claims
            .iter()
            .map(|claim| claim.remaining(snapshot.run()))
            .collect::<Vec<_>>(),
        [money("300"), money("200"), money("200")]
    );
}
#[test]
fn returning_funding_uses_the_same_relief_and_plain_shortfall_path() {
    for (middle, cash, debt) in [
        ("", "1000", "0"),
        ("2026-01-03 owed -> checking 40 USD\n", "1040", "-40"),
    ] {
        let snapshot = snapshot(&format!("{LENDING}{middle}2026-01-04 ^loan returned\n"));
        let run = snapshot.run();
        assert_eq!(run.claims[0].remaining(run), Money::ZERO);
        let p = run.parcels.position[run.claims[0].parcel.index()] as usize;
        assert_eq!(run.positions[p].balance, money(debt));
        assert_eq!(run.plain_cash(p), money(debt));
        assert_eq!(
            run.balance(
                snapshot.book().names().get("checking").unwrap(),
                snapshot.book().base(),
                snapshot.at()
            ),
            money(cash)
        );
        assert_eq!(total(&snapshot, None), money("1000"));
        assert_eq!(run.payments.len(), 1);
        assert_eq!(
            run.payments[0].first_post(),
            Some(axiom_kernel::ledger::PostId(0))
        );
    }
}
#[test]
fn explicit_receivable_payment_return_lands_a_new_parcel_instead_of_restoring_the_old_one() {
    let snapshot = snapshot(
        "account checking : bank\naccount owed : receivable\nentity client\n2026-01-01 client -> owed 100 USD ^invoice\n2026-01-02 owed -> checking 40 USD ^payment\n2026-01-04 ^payment returned\n",
    );
    let run = snapshot.run();
    assert_eq!(run.claims.len(), 2);
    assert_eq!(run.claims[0].remaining(run), money("60"));
    assert_eq!(run.claims[1].remaining(run), money("40"));
    assert_eq!(run.claims[1].source.made.to_string(), "2026-01-04");
    assert!(run.postings.last().unwrap().is_return());
    assert!(!run.postings.last().unwrap().authored_source());
    assert_eq!(total(&snapshot, None), money("100"));
}
#[test]
fn explicit_payable_overpayment_return_restores_the_original_bill_and_retires_credit() {
    let snapshot = snapshot(
        "account checking : bank\naccount bill : payable\nentity client\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 bill -> client 100 USD ^bill\n2026-01-03 checking -> bill 140 USD ^payment\n2026-01-04 ^payment returned\n",
    );
    let run = snapshot.run();
    assert_eq!(run.claims.len(), 1);
    assert_eq!(run.claims[0].remaining(run), money("100"));
    let p = run.parcels.position[run.claims[0].parcel.index()] as usize;
    assert_eq!(run.positions[p].balance, money("-100"));
    assert_eq!(run.plain_cash(p), Money::ZERO);
    assert_eq!(
        run.balance(
            snapshot.book().names().get("checking").unwrap(),
            snapshot.book().base(),
            snapshot.at()
        ),
        money("1000")
    );
    assert_eq!(total(&snapshot, None), money("900"));
}
#[test]
fn unpriced_claim_keeps_native_quantity_and_an_explicit_missing_price_diagnostic() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "main.ax",
            "use std\nbase USD\nentity client\n2026-01-02 client owes me 100 EUR ^invoice\n",
        )],
        "2026-01-05".parse().unwrap(),
    );
    let run = snapshot.run();
    assert_eq!(run.claims.len(), 1);
    let claim = &run.claims[0];
    assert_eq!(claim.remaining(run), money("100"));
    assert_eq!(run.parcels.basis(claim.parcel.index()), None);
    assert!(
        run.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::MissingPrice)
    );
    assert_eq!(
        run.net_worth(snapshot.book(), snapshot.at()),
        Err(Code::MissingPrice)
    );
}
#[test]
fn foreign_selector_shortfall_keeps_the_restricted_lot_and_zero_basis_plain_debt() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "main.ax",
            "use std\nbase USD\naccount checking : bank\naccount owed : receivable\nopening 2026-01-01\n  checking 100 EUR basis 50 USD\n2026-01-02 EUR = 2 USD\n2026-01-03 checking -> owed 40 EUR ^loan\n2026-01-04 owed[^loan] -> checking 10 EUR\n",
        )],
        "2026-01-05".parse().unwrap(),
    );
    let run = snapshot.run();
    assert!(
        run.diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Insufficient)
    );
    let claim = &run.claims[0];
    let p = run.parcels.position[claim.parcel.index()] as usize;
    assert_eq!(claim.remaining(run), money("40"));
    assert_eq!(run.positions[p].balance, money("30"));
    assert_eq!(run.plain_cash(p), money("-10"));
    assert_eq!(
        run.parcels.basis(claim.parcel.index()).unwrap(),
        money("20")
    );
    assert_eq!(
        run.parcels
            .live()
            .map(|i| run.parcels.basis(i).unwrap())
            .sum::<Money>(),
        money("50")
    );
    assert_eq!(
        run.net_worth(snapshot.book(), snapshot.at()),
        Ok(money("200"))
    );
}
#[test]
fn claim_account_openings_use_the_common_basis_and_acquisition_path() {
    for (unit, basis) in [("USD", "80"), ("EUR", "50")] {
        let snapshot = snapshot(&format!(
            "account owed : receivable\naccount bill : payable\nopening 2026-01-01\n  owed 100 {unit} basis {basis} USD since 2025-01-01\n  bill 40 USD\n2026-01-01 EUR = 2 USD\n"
        ));
        let run = snapshot.run();
        assert_eq!(run.claims.len(), 2);
        let incoming = &run.claims[0];
        let outgoing = &run.claims[1];
        assert_eq!(incoming.remaining(run), money("100"));
        assert_eq!(
            run.parcels.basis(incoming.parcel.index()).unwrap(),
            money(basis)
        );
        assert_eq!(
            run.parcels.acquired[incoming.parcel.index()].to_string(),
            "2025-01-01"
        );
        assert!(incoming.is_receivable(snapshot.book(), run));
        assert!(!outgoing.is_receivable(snapshot.book(), run));
        assert_eq!(outgoing.remaining(run), money("40"));
        assert_eq!(
            run.parcels.basis(outgoing.parcel.index()).unwrap(),
            Money::ZERO
        );
        assert!(run.postings.is_empty());
    }
}
#[test]
fn retained_claim_metadata_borrows_acquisition_instead_of_current_issuance_aliases() {
    let snapshot = snapshot(
        "account checking : bank\naccount owed : receivable\naccount other : receivable\nentity client\npurpose work : income\npurpose moving : transfer\n2026-01-01 client -> owed 100 USD #work ^invoice due 2026-02-01\n2026-01-02 owed -> other 40 USD #moving ^moved\n",
    );
    let book = snapshot.book();
    let run = snapshot.run();
    let carried = &run.claims[1];
    assert_eq!(book.text(carried.source.attribution.purpose), "moving");
    let retained = carried.part(book, run).unwrap();
    assert_eq!(book.text(retained.attribution.purpose), "work");
    assert_eq!(
        run.parcels.metadata[carried.parcel.index()].carriage,
        Carriage::Part
    );
    assert_eq!(
        carried.retained_measure(book, run).quantity.value,
        money("40")
    );
    assert!(
        run.postings
            .iter()
            .all(|post| !matches!(post.provenance, provenance::SourceRef::Posting(_)))
    );
    assert_eq!(retained.due.unwrap().to_string(), "2026-02-01");
    assert!(
        retained
            .codes
            .iter()
            .any(|code| book.text(*code) == "^invoice")
    );
    assert!(
        !retained
            .codes
            .iter()
            .any(|code| book.text(*code) == "^moved")
    );
    assert_eq!(
        carried.retained_measure(book, run).occurred.to_string(),
        "2026-01-01"
    );
}

#[test]
fn returned_motion_swaps_actual_operands_and_fires_a_second_physical_law_occasion() {
    for (movement, expected_reverse, expected_counts) in [
        (
            "checking -> foreign 10 USD",
            "10",
            vec![money("10"), money("10")],
        ),
        (
            "checking 10 USD -> foreign 3 EUR",
            "3",
            vec![money("10"), money("12")],
        ),
    ] {
        let snapshot = snapshot(&format!(
            "account checking : bank\naccount foreign : bank\npurpose work-z : income\n  law observe-z\n    on flow\n    count value(amount, USD) as seen-z\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 {movement} #work-z ^trade\n2026-01-03 EUR = 4 USD\n2026-01-04 ^trade returned\n"
        ));
        let run = snapshot.run();
        let book = snapshot.book();
        assert_eq!(run.postings.len(), 2);
        let reverse = &run.postings[1];
        assert_eq!(reverse.known_amount().value, money(expected_reverse));
        assert_eq!(reverse.incoming(run).known().unwrap().value, money("10"));
        assert_eq!(reverse.incoming(run).known().unwrap().unit, book.base());
        assert_eq!(reverse.from, run.postings[0].to);
        assert_eq!(reverse.to, run.postings[0].from);
        assert_eq!(
            run.balance(
                book.names().get("checking").unwrap(),
                book.base(),
                snapshot.at()
            ),
            money("100")
        );
        let observed = book.names().get("seen-z").unwrap();
        assert_eq!(
            run.effects.iter()
                .filter(|count| count.kind == ledger::EffectKind::Count && count.purpose == observed)
                .map(|count| count.quantity.value)
                .collect::<Vec<_>>(),
            expected_counts
        );
    }
}
