//! Native known legs remain financial facts while unresolved operands and costs
//! remain unavailable. Reference controls live in partial-exchange-design.
use axiom_kernel::{
    ledger::{Amount, PostId},
    *,
};
fn money(value: &str) -> Money {
    value.parse().unwrap()
}
fn make_snapshot(body: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "partial.ax",
            format!(
                "base USD\naccount checking\naccount euros\naccount vault\nentity counterparty\nopening 2026-01-01\n  checking 100 USD\n{body}"
            ),
        )],
        "2026-01-31".parse().unwrap(),
    )
}
fn balance(snapshot: &Snapshot, account: &str, unit: &str) -> Money {
    snapshot.run().balance(
        snapshot.book().names().get(account).unwrap(),
        snapshot.book().names().get(unit).unwrap(),
        snapshot.at(),
    )
}
#[test]
fn independently_known_ends_post_without_prices_or_invented_counterparts() {
    for (source, checking, euros, known_end) in [
        ("2026-01-05 checking 12 USD -> euros ? EUR", "88", "0", 0),
        ("2026-01-05 checking ? USD -> euros 10 EUR", "100", "10", 1),
    ] {
        let snapshot = make_snapshot(source);
        assert_eq!(balance(&snapshot, "checking", "USD"), money(checking));
        assert_eq!(balance(&snapshot, "euros", "EUR"), money(euros));
        assert_eq!(
            snapshot.run().postings.len(),
            1,
            "{:?}",
            snapshot.run().diagnostics
        );
        let motion = snapshot.run().motion(snapshot.book(), PostId(0));
        assert!(motion.amounts().complete().is_none());
        assert_eq!(motion.outgoing().known().is_some(), known_end == 0);
        assert_eq!(motion.incoming().known().is_some(), known_end == 1);
    }
}
#[test]
fn unavailable_acquisition_basis_survives_internal_relief_and_disposal() {
    let snapshot = make_snapshot(
        "2026-01-02 EUR = 2 USD\n2026-01-05 checking ? USD -> euros 10 EUR ^purchase\n2026-01-06 euros -> vault 3 EUR\n2026-01-07 vault 1 EUR -> checking 2 USD",
    );
    assert_eq!(balance(&snapshot, "euros", "EUR"), money("7"));
    assert_eq!(balance(&snapshot, "vault", "EUR"), money("2"));
    let run = snapshot.run();
    for index in run.parcels.live().filter(|&index| {
        run.positions[run.parcels.position[index] as usize].key.unit
            == snapshot.book().names().get("EUR").unwrap()
    }) {
        assert_eq!(run.parcels.basis(index), None);
    }
    assert_eq!(run.realizations.len(), 1, "{:?}", run.diagnostics);
    let realization = &run.realizations[0];
    assert_eq!(
        (realization.basis, realization.proceeds, realization.gain),
        (None, Some(money("2")), None)
    );
    assert_eq!(run.postings.last().unwrap().gain(run), None);
}
#[test]
fn explicit_zero_and_nonzero_basis_establish_cost_without_guessing_consideration() {
    for (basis, expected_gain) in [("0", "2"), ("25", "-0.5")] {
        let snapshot = make_snapshot(&format!(
            "2026-01-05 checking ? USD -> euros 10 EUR basis {basis} USD\n2026-01-07 euros 1 EUR -> checking 2 USD"
        ));
        assert_eq!(
            snapshot.run().realizations[0].gain,
            Some(money(expected_gain))
        );
        assert_eq!(
            snapshot.run().realizations[0].basis,
            Some(money(basis) / money("10"))
        );
    }
}
#[test]
fn partial_pending_budget_retains_its_real_unit_and_returns_reverse_known_end() {
    let pending = make_snapshot("2026-01-05 checking ? USD -> euros (10 EUR) ^fx");
    assert_eq!(
        pending.run().payments.len(),
        1,
        "{:?}",
        pending.run().diagnostics
    );
    let payment = &pending.run().payments[0];
    assert_eq!(
        payment.remaining_quantity().unwrap().unit,
        pending.book().names().get("EUR").unwrap()
    );
    assert_eq!(
        payment.pending_outgoing(|unit| pending.book().precision(unit)),
        Ok(Amount::Unknown(pending.book().base()))
    );
    let settled = make_snapshot(
        "2026-01-05 checking ? USD -> euros (10 EUR) ^fx\n2026-01-10 ^fx settled\n2026-01-15 ^fx returned",
    );
    assert_eq!(
        balance(&settled, "euros", "EUR"),
        Money::ZERO,
        "{:?}",
        settled.run().diagnostics
    );
    assert_eq!(balance(&settled, "checking", "USD"), money("100"));
    assert_eq!(settled.run().postings.len(), 2);
    let reversed = settled.run().postings[1].amounts(settled.run());
    assert!(reversed.outgoing.known().is_some());
    assert_eq!(reversed.incoming, Amount::Unknown(settled.book().base()));
}
#[test]
fn one_sided_law_amounts_preserve_units_and_constant_effects() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "partial.ax",
            "use std\nbase USD\naccount checking\n  law out\n    on out\n    let observed = amount\n    check observed.unit == USD\n    count 1 USD as count-out\n    count value(observed, USD) as amount-out\naccount euros\n  law in\n    on in\n    let observed = amount\n    check observed.unit == EUR\n    count 1 USD as count-in\n    count value(observed, USD) as amount-in\n2026-01-01 EUR = 2 USD\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> euros 10 EUR",
        )],
        "2026-01-31".parse().unwrap(),
    );
    let effects: Vec<_> = snapshot
        .run()
        .effects
        .iter()
        .map(|effect| (snapshot.book().text(effect.purpose), effect.quantity.value))
        .collect();
    assert!(
        effects.contains(&("count-out", money("1"))),
        "{effects:?} {:?}",
        snapshot.run().diagnostics
    );
    assert!(effects.contains(&("count-in", money("1"))));
    assert!(!effects.iter().any(|(name, _)| *name == "amount-out"));
    assert!(effects.contains(&("amount-in", money("20"))));
    assert_eq!(balance(&snapshot, "euros", "EUR"), money("10"));
}
#[test]
fn literal_and_inferred_zero_motions_keep_their_law_occasion() {
    for flow in [
        "2026-01-05 checking -> counterparty 0 USD",
        "2026-01-05 checking -> counterparty ? USD\n2026-01-06 checking = 100 USD",
    ] {
        let snapshot = Snapshot::new(
            vec![Source::new(
                "zero.ax",
                format!(
                    "use std\nbase USD\naccount checking\n  law out\n    on out\n    count 1 USD as count-out\nentity counterparty\nopening 2026-01-01\n  checking 100 USD\n{flow}"
                ),
            )],
            "2026-01-31".parse().unwrap(),
        );
        assert_eq!(
            snapshot.run().postings.len(),
            1,
            "{:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(snapshot.run().effects.len(), 1);
        assert_eq!(snapshot.run().effects[0].quantity.value, money("1"));
    }
}

#[test]
fn history_keeps_known_outgoing_observations_and_projects_the_unknown_arrival() {
    let snapshot = make_snapshot("2026-01-05 checking 12 USD -> euros ? EUR");
    let motions: Vec<_> = snapshot
        .run()
        .authored_motions(snapshot.book())
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(motions.len(), 1);
    assert_eq!(motions[0].quantity.value, money("12"));
    assert_eq!(
        motions[0].received,
        Amount::Unknown(snapshot.book().names().get("EUR").unwrap())
    );
    let projected = motions[0].projected_event(snapshot.book()).unwrap();
    assert_eq!(
        projected
            .amounts(|unit| snapshot.book().precision(unit))
            .unwrap(),
        motions[0].source.amounts()
    );
    let unknown_out = make_snapshot("2026-01-05 checking ? USD -> euros 10 EUR");
    assert_eq!(
        unknown_out
            .run()
            .authored_motions(unknown_out.book())
            .count(),
        0
    );
}

#[test]
fn cost_dependent_selection_diagnoses_unknown_basis_before_ranking_parcels() {
    let snapshot = make_snapshot(
        "2026-01-05 checking ? USD -> euros 10 EUR\n2026-01-06 euros[hifo] 1 EUR -> checking 2 USD",
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Inference
                && diagnostic.message.contains("known parcel basis"))
    );
    assert_eq!(balance(&snapshot, "euros", "EUR"), money("10"));
    assert!(snapshot.run().realizations.is_empty());
}

#[test]
fn unknown_claim_cost_survives_settlement_and_reopening_the_same_parcel() {
    let snapshot = make_snapshot(
        "2026-01-02 counterparty owes me 10 EUR ^invoice\n2026-01-05 euros <- counterparty 10 EUR ^payment\n2026-01-10 ^payment returned",
    );
    let run = snapshot.run();
    assert_eq!(run.claims[0].remaining(run), money("10"));
    assert_eq!(run.parcels.basis(run.claims[0].parcel.index()), None);
    assert_eq!(run.settlements.len(), 2);
    assert!(
        run.settlements
            .iter()
            .all(|settlement| settlement.basis.is_none())
    );
}

#[test]
fn unpriced_physical_asset_cost_and_disposal_gain_remain_unavailable() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "asset.ax",
            "use std\nbase USD\nkind property : thing\npurpose acquisition : capital\n  of asset\npurpose sale : capital\n  of asset\nasset condo : property\naccount checking\n2026-01-05 checking ? USD -> seller 10 EUR #acquisition of condo\n2026-01-10 checking <- buyer 100 USD #sale of condo",
        )],
        "2026-01-31".parse().unwrap(),
    );
    let run = snapshot.run();
    assert_eq!(run.asset_parts.len(), 1, "{:?}", run.diagnostics);
    assert_eq!(
        (run.asset_parts[0].cost, run.asset_parts[0].basis),
        (None, None)
    );
    assert_eq!(run.realizations.len(), 1, "{:?}", run.diagnostics);
    assert_eq!(
        (
            run.realizations[0].basis,
            run.realizations[0].proceeds,
            run.realizations[0].gain
        ),
        (None, Some(money("100")), None)
    );
    assert_eq!(run.postings.last().unwrap().gain(run), None);
}

#[test]
fn a_parenthesized_hole_is_invalid_while_a_known_incoming_pending_budget_is_valid() {
    let rejected =
        make_snapshot("2026-01-05 checking 12 USD -> euros (? EUR) ^fx\n2026-01-10 ^fx settled");
    assert!(
        rejected
            .book()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == Code::Syntax)
    );
    assert_eq!(balance(&rejected, "checking", "USD"), money("100"));
    assert!(rejected.run().postings.is_empty());
    let accepted =
        make_snapshot("2026-01-05 checking ? USD -> euros (10 EUR) ^fx\n2026-01-10 ^fx settled");
    assert!(
        accepted.book().diagnostics().is_empty(),
        "{:?}",
        accepted.book().diagnostics()
    );
    assert_eq!(balance(&accepted, "euros", "EUR"), money("10"));
}

#[test]
fn an_independent_source_edit_establishes_cost_and_recomputes_realization() {
    let before = make_snapshot(
        "2026-01-05 checking ? USD -> euros 10 EUR\n2026-01-07 euros 1 EUR -> checking 2 USD",
    );
    assert_eq!(before.run().realizations[0].gain, None);
    let after = before.preview("observed.ax", "2026-01-06 checking = 88 USD\n");
    assert_eq!(after.run().realizations[0].basis, Some(money("1.2")));
    assert_eq!(after.run().realizations[0].gain, Some(money("0.8")));
    assert_eq!(before.run().realizations[0].gain, None);
}

#[test]
fn priced_pending_reserve_is_the_cumulative_unallocated_outgoing_quantum() {
    let snapshot = make_snapshot(
        "2026-01-05 checking -> euros (2 EUR) @ 0.005 USD ^fx\n2026-01-10 ^fx settled 1 EUR",
    );
    let payment = &snapshot.run().payments[0];
    assert_eq!(
        payment.remaining_quantity().unwrap().unit,
        snapshot.book().names().get("EUR").unwrap()
    );
    let reserve = payment
        .pending_outgoing(|unit| snapshot.book().precision(unit))
        .unwrap()
        .known()
        .unwrap();
    assert_eq!(
        reserve,
        Quantity::new(money("0.01"), snapshot.book().base())
    );
    let posted = snapshot.run().postings[0]
        .outgoing(snapshot.run())
        .known()
        .unwrap();
    assert_eq!(posted.value, Money::ZERO);
    assert_eq!(posted.value + reserve.value, money("0.01"));
}

#[test]
fn unavailable_consideration_cannot_make_an_invalid_authored_price_executable() {
    for price in ["0 USD", "-1 USD", "2 GBP"] {
        let snapshot = make_snapshot(&format!(
            "2026-01-05 checking ? USD -> euros 10 EUR @ {price}"
        ));
        assert!(snapshot.run().has_errors());
        assert!(
            snapshot.run().postings.is_empty(),
            "{price}: {:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(balance(&snapshot, "checking", "USD"), money("100"));
    }
}

#[test]
fn matching_known_side_statements_remain_unchecked_until_the_motion_is_complete() {
    for flow in [
        "2026-01-05 checking 12 USD -> euros ? EUR\n2026-01-06 checking = 88 USD",
        "2026-01-05 checking ? USD -> euros 10 EUR\n2026-01-06 euros = 10 EUR",
    ] {
        let snapshot = make_snapshot(flow);
        assert_eq!(snapshot.run().statements.len(), 1);
        assert_eq!(
            snapshot.run().statements[0].disposition,
            ledger::Disposition::Unchecked
        );
    }
}

#[test]
fn partial_settlements_allocate_explicit_basis_once_and_a_return_clears_the_forward_override() {
    let source = "2026-01-05 checking ? USD -> euros (10 EUR) basis 25 USD ^fx\n2026-01-10 ^fx settled 5 EUR\n2026-01-11 ^fx settled 5 EUR";
    let snapshot = make_snapshot(source);
    let basis = snapshot
        .run()
        .parcels
        .live()
        .map(|index| snapshot.run().parcels.basis(index))
        .collect::<Option<Vec<_>>>()
        .unwrap()
        .into_iter()
        .sum::<Money>();
    assert_eq!(basis, money("25"));
    let returned = make_snapshot(&format!(
        "{source}\n2026-01-15 ^fx returned\n2026-01-20 ^fx settled"
    ));
    let basis = returned
        .run()
        .parcels
        .live()
        .map(|index| returned.run().parcels.basis(index))
        .collect::<Option<Vec<_>>>()
        .unwrap()
        .into_iter()
        .sum::<Money>();
    assert_eq!(basis, money("25"));
    assert_eq!(balance(&returned, "euros", "EUR"), money("10"));
}

#[test]
fn known_outgoing_parentheses_are_deferred_and_full_settlement_can_solve_the_arrival() {
    let pending = make_snapshot("2026-01-05 checking (12 USD) -> euros ? EUR ^fx");
    assert_eq!(pending.book().events().last().unwrap().mode, Mode::Pending);
    assert_eq!(balance(&pending, "checking", "USD"), money("100"));
    assert_eq!(
        pending.run().payments[0]
            .pending_outgoing(|unit| pending.book().precision(unit))
            .unwrap()
            .known()
            .unwrap(),
        Quantity::new(money("12"), pending.book().base())
    );
    let solved = make_snapshot(
        "2026-01-05 checking (12 USD) -> euros ? EUR ^fx\n2026-01-10 ^fx settled\n2026-01-11 euros = 10 EUR",
    );
    assert_eq!(balance(&solved, "checking", "USD"), money("88"));
    assert_eq!(balance(&solved, "euros", "EUR"), money("10"));
    assert!(!solved.run().has_errors(), "{:?}", solved.run().diagnostics);
}

#[test]
fn solving_outgoing_consideration_does_not_relabel_the_deferred_incoming_budget() {
    let solved = make_snapshot(
        "2026-01-05 checking ? USD -> euros (10 EUR) ^fx\n2026-01-10 ^fx settled 10 EUR\n2026-01-11 checking = 88 USD",
    );
    assert!(!solved.run().has_errors(), "{:?}", solved.run().diagnostics);
    assert_eq!(balance(&solved, "euros", "EUR"), money("10"));
    assert_eq!(
        solved.run().payments[0].remaining_quantity().unwrap().unit,
        solved.book().names().get("EUR").unwrap()
    );
    assert_eq!(
        solved.run().postings[0]
            .outgoing(solved.run())
            .known()
            .unwrap()
            .value,
        money("12")
    );
}

#[test]
fn fractional_settlement_does_not_guess_a_missing_total_from_a_rounded_observation() {
    let unresolved = make_snapshot(
        "2026-01-05 checking ? USD -> euros (10 EUR) ^fx\n2026-01-10 ^fx settled 5 EUR\n2026-01-11 checking = 94 USD",
    );
    assert_eq!(balance(&unresolved, "checking", "USD"), money("100"));
    assert_eq!(balance(&unresolved, "euros", "EUR"), money("5"));
    assert_eq!(
        unresolved.run().postings[0].outgoing(unresolved.run()),
        Amount::Unknown(unresolved.book().base())
    );
    assert_eq!(
        unresolved.run().statements[0].disposition,
        ledger::Disposition::Unchecked
    );
}

#[test]
fn a_return_reverses_the_correct_unknown_exchange_operand_without_solving_it_as_zero() {
    let returned = make_snapshot(
        "2026-01-05 checking 12 USD -> euros ? EUR ^fx\n2026-01-10 ^fx returned\n2026-01-11 euros = 0 EUR",
    );
    assert_eq!(balance(&returned, "checking", "USD"), money("100"));
    assert_eq!(returned.run().postings.len(), 2);
    assert_eq!(
        returned.run().postings[0].incoming(returned.run()),
        Amount::Unknown(returned.book().names().get("EUR").unwrap())
    );
    assert_eq!(
        returned.run().postings[1].outgoing(returned.run()),
        Amount::Unknown(returned.book().names().get("EUR").unwrap())
    );
}
