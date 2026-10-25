use axiom_kernel::{Code, Money, Snapshot, Source};
const BASE: &str = "account checking : bank\nentity client\nentity vendor\nopening 2026-01-01\n  checking 100 USD\n";
fn book(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{BASE}{source}"))],
        "2026-01-31".parse().unwrap(),
    )
}
fn balance(snapshot: &Snapshot) -> Money {
    snapshot.run().balance(
        snapshot.book().names.get("checking").unwrap(),
        snapshot.book().base,
        snapshot.at(),
    )
}
#[test]
fn same_day_deferred_sources_precede_their_controls_in_either_source_order() {
    for action in ["settled", "void"] {
        for first in [true, false] {
            let source = "2026-01-05 checking -> client (12 USD) ^payment\n";
            let control = format!("2026-01-05 ^payment {action}\n");
            let lines = if first {
                format!("{source}{control}")
            } else {
                format!("{control}{source}")
            };
            let snapshot = book(&lines);
            assert!(
                !snapshot.run().has_errors(),
                "{:?}",
                snapshot.run().diagnostics
            );
            assert_eq!(
                balance(&snapshot),
                Money::from(if action == "settled" { 88 } else { 100 })
            );
            assert_eq!(snapshot.run().payments.len(), 1);
        }
    }
}

#[test]
fn same_day_settlement_uses_opening_inventory_and_still_precedes_ordinary_flows() {
    let source = "commodity ABC : security\naccount broker : brokerage\n\
2026-01-05 ^trade settled\n\
2026-01-05 broker 2 ABC -> checking (10 USD) ^trade\n\
opening 2026-01-05\n  broker 2 ABC basis 8 USD\n\
2026-01-05 checking -> client 105 USD\n";
    let snapshot = book(source);
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(balance(&snapshot), Money::from(5));
    let broker = snapshot.book().names.get("broker").unwrap();
    let unit = snapshot.book().names.get("ABC").unwrap();
    assert_eq!(
        snapshot.run().balance(broker, unit, snapshot.at()),
        Money::ZERO
    );
}

#[test]
fn same_day_pending_settlement_participates_in_shared_inference_order() {
    let snapshot = book(
        "2026-01-04 checking -> client ? USD\n\
2026-01-05 ^payment settled\n\
2026-01-05 checking -> client (12 USD) ^payment\n\
2026-01-05 checking = 76 USD\n",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(balance(&snapshot), Money::from(76));
    assert_eq!(snapshot.run().payments[0].settled(), Money::from(12));
}

#[test]
fn a_settlement_skips_posted_members_without_retaining_their_payment_state() {
    for sources in [
        "2026-01-05 checking -> client 12 USD ^posted ^batch\n2026-01-05 checking -> client (12 USD) ^pending ^batch\n",
        "2026-01-05 checking -> client (12 USD) ^pending ^batch\n2026-01-05 checking -> client 12 USD ^posted ^batch\n",
    ] {
        let snapshot = book(&format!("{sources}2026-01-06 ^batch settled\n"));
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(balance(&snapshot), Money::from(76));
        assert_eq!(snapshot.run().payments.len(), 1);
        assert_eq!(snapshot.run().payments[0].settled(), Money::from(12));
    }
}
#[test]
fn posted_only_settlement_or_void_is_wrong_kind_and_unknown_codes_stay_unknown() {
    for action in ["settled", "void"] {
        let snapshot = book(&format!(
            "2026-01-05 checking -> client 12 USD ^posted\n2026-01-06 ^posted {action}\n"
        ));
        assert_eq!(balance(&snapshot), Money::from(88));
        assert!(snapshot.run().payments.is_empty());
        assert_eq!(snapshot.run().diagnostics[0].code, Code::WrongKind);
    }
    let snapshot = book("2026-01-06 ^missing settled\n");
    assert_eq!(snapshot.run().diagnostics[0].code, Code::UnknownName);
}
#[test]
fn a_fully_settled_member_reports_once_while_other_pending_members_still_settle() {
    for settled in ["a", "b"] {
        let snapshot = book(&format!(
            "2026-01-05 checking -> client (12 USD) ^a ^batch\n2026-01-05 checking -> client (12 USD) ^b ^batch\n2026-01-06 ^{settled} settled\n2026-01-07 ^batch settled\n"
        ));
        assert_eq!(balance(&snapshot), Money::from(76));
        assert_eq!(snapshot.run().diagnostics.len(), 1);
        assert_eq!(snapshot.run().diagnostics[0].code, Code::Duplicate);
        assert!(
            snapshot
                .run()
                .payments
                .iter()
                .all(|p| p.remaining().is_zero() && p.settled() == Money::from(12))
        );
    }
}
#[test]
fn repeating_the_complete_group_reports_one_duplicate_and_moves_no_more_money() {
    let snapshot = book(
        "2026-01-05 checking -> client (12 USD) ^a ^batch\n2026-01-05 checking -> client (12 USD) ^b ^batch\n2026-01-06 ^batch settled\n2026-01-07 ^batch settled\n",
    );
    assert_eq!(balance(&snapshot), Money::from(76));
    assert_eq!(snapshot.run().diagnostics.len(), 1);
    assert_eq!(snapshot.run().diagnostics[0].code, Code::Duplicate);
    assert!(
        snapshot
            .run()
            .payments
            .iter()
            .all(|p| p.remaining().is_zero() && p.settled() == Money::from(12))
    );
}
#[test]
fn a_per_source_quantity_error_does_not_abort_another_valid_source() {
    for sources in [
        "2026-01-05 checking -> client (12 USD) ^a ^batch\n2026-01-05 checking -> client (5 USD) ^b ^batch\n",
        "2026-01-05 checking -> client (5 USD) ^b ^batch\n2026-01-05 checking -> client (12 USD) ^a ^batch\n",
    ] {
        let snapshot = book(&format!("{sources}2026-01-06 ^batch settled 12 USD\n"));
        assert_eq!(balance(&snapshot), Money::from(88));
        assert_eq!(snapshot.run().diagnostics.len(), 1);
        assert_eq!(snapshot.run().diagnostics[0].code, Code::InvalidAmount);
        assert_eq!(
            snapshot
                .run()
                .payments
                .iter()
                .map(|p| p.remaining())
                .sum::<Money>(),
            Money::from(5)
        );
    }
}
#[test]
fn a_genuine_posting_fault_rewinds_prior_settlements_claims_and_payment_states() {
    let snapshot = book(
        "commodity ABC : security\nlaw guard\n  on flow\n  when from == vendor\n  derive checking -> vendor 1 ABC\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-05 checking <- client (40 USD) ^a ^batch\n2026-01-05 checking <- vendor (60 USD) ^b ^batch\n2026-01-06 ^batch settled\n",
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Insufficient),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(balance(&snapshot), Money::from(100));
    assert_eq!(snapshot.run().claims[0].remaining, Money::from(300));
    assert!(snapshot.run().settlements.is_empty());
    assert!(
        snapshot
            .run()
            .payments
            .iter()
            .all(|p| p.settled().is_zero())
    );
    assert_eq!(
        snapshot
            .run()
            .payments
            .iter()
            .map(|p| p.remaining())
            .sum::<Money>(),
        Money::from(100)
    );
}
#[test]
fn inference_skips_the_posted_member_and_keeps_its_affine_observation() {
    let snapshot = book(
        "2026-01-05 checking -> client ? USD ^posted ^batch\n2026-01-05 checking -> client (12 USD) ^pending ^batch\n2026-01-06 ^batch settled\n2026-01-07 checking = 76 USD\n",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(balance(&snapshot), Money::from(76));
    assert_eq!(snapshot.run().payments.len(), 1);
    let posted = snapshot
        .run()
        .postings
        .iter()
        .find(|p| p.day.to_string() == "2026-01-05")
        .unwrap();
    assert_eq!(posted.quantity.value, Money::from(12));
}

#[test]
fn an_invalid_early_return_retains_no_provisional_copy_of_the_future_source() {
    use axiom_kernel::{Action, Quantity, compile, evaluate};
    let mut compiled = compile(vec![Source::new(
        "book.ax",
        format!(
            "{BASE}2026-01-05 checking <- client 12 USD ^payment\n2026-01-02 ^payment returned\n2026-01-06 ^payment returned\n"
        ),
    )]);
    let control = compiled
        .events
        .iter_mut()
        .find(|e| e.action == Action::Returned)
        .unwrap();
    control.quantity = Some(Quantity::new(Money::from(-1), compiled.base));
    let at = "2026-01-31".parse().unwrap();
    let run = evaluate(&compiled, at);
    assert_eq!(
        run.balance(compiled.names.get("checking").unwrap(), compiled.base, at),
        Money::from(100)
    );
    assert_eq!(run.payments.len(), 1);
    assert_eq!(run.diagnostics.len(), 1);
    assert_eq!(run.diagnostics[0].code, Code::InvalidAmount);
    assert_eq!(
        run.payments[0].state(),
        axiom_kernel::ledger::PaymentState::Returned
    );
}

#[test]
fn a_posted_member_retained_for_a_later_return_is_still_skipped_by_settlement() {
    let snapshot = book(
        "2026-01-05 checking -> client 12 USD ^posted ^batch\n2026-01-05 checking -> client (12 USD) ^pending ^batch\n2026-01-06 ^batch settled\n2026-01-07 ^posted returned\n",
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(balance(&snapshot), Money::from(88));
    assert_eq!(snapshot.run().payments.len(), 2);
    assert_eq!(
        snapshot
            .run()
            .payments
            .iter()
            .filter(|p| p.state() == axiom_kernel::ledger::PaymentState::Returned)
            .count(),
        1
    );
}
