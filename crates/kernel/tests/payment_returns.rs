use axiom_kernel::{Code, Day, Money, Snapshot, Source, compile, evaluate};

const BASE: &str = "use std\nbase USD\nentity client\nentity vendor\naccount checking\nopening 2026-01-01\n  checking 1000 USD\n";
fn snapshot(lines: &str, at: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("test.ax", format!("{BASE}{lines}"))],
        at.parse().unwrap(),
    )
}
fn balance(snapshot: &Snapshot, name: &str) -> Money {
    let book = snapshot.book();
    snapshot
        .run()
        .balance(book.names.get(name).unwrap(), book.base, snapshot.at())
}
#[test]
fn posted_returns_are_terminal_and_never_become_deferred_reserves() {
    for arrow in ["<- client", "-> vendor"] {
        let source =
            format!("2026-01-02 checking {arrow} 100 USD ^payment\n2026-01-05 ^payment returned\n");
        let run = snapshot(&source, "2026-01-31");
        assert!(!run.run().has_errors(), "{:?}", run.run().diagnostics);
        assert_eq!(balance(&run, "checking"), Money::from(1000));
        assert_eq!(run.run().payments[0].remaining(), Money::ZERO);
        assert_eq!(run.run().payments[0].settled(), Money::ZERO);
        let repeated = snapshot(
            &format!("{source}2026-01-06 ^payment returned\n"),
            "2026-01-31",
        );
        assert!(
            repeated
                .run()
                .diagnostics
                .iter()
                .any(|d| d.code == Code::Duplicate)
        );
        assert_eq!(balance(&repeated, "checking"), Money::from(1000));
        let settled = snapshot(
            &format!("{source}2026-01-06 ^payment settled\n"),
            "2026-01-31",
        );
        assert!(
            settled
                .run()
                .diagnostics
                .iter()
                .any(|d| d.code == Code::WrongKind)
        );
        assert_eq!(balance(&settled, "checking"), Money::from(1000));
    }
}
#[test]
fn returned_unknown_receipt_keeps_its_affine_column_between_observations() {
    let source = "2026-01-02 checking <- client ? USD ^payment\n2026-01-03 checking = 1100 USD\n2026-01-05 ^payment returned\n2026-01-06 checking = 1000 USD\n";
    for (at, expected) in [
        ("2026-01-03", 1100),
        ("2026-01-05", 1000),
        ("2026-01-31", 1000),
    ] {
        let run = snapshot(source, at);
        assert!(!run.run().has_errors(), "{:?}", run.run().diagnostics);
        assert_eq!(balance(&run, "checking"), Money::from(expected));
        assert_eq!(
            run.run().payments[0].event().quantity.unwrap().value,
            Money::from(100)
        );
    }
}
#[test]
fn same_day_or_early_return_voids_the_source_without_posting_it() {
    for returned in ["2026-01-02", "2026-01-05"] {
        let run = snapshot(
            &format!(
                "2026-01-05 checking <- client 100 USD ^payment\n{returned} ^payment returned\n"
            ),
            "2026-01-31",
        );
        assert!(!run.run().has_errors(), "{:?}", run.run().diagnostics);
        assert_eq!(balance(&run, "checking"), Money::from(1000));
        let client = run.book().names.get("client").unwrap();
        assert!(
            run.run()
                .postings
                .iter()
                .all(|p| p.from != client && p.to != client)
        );
    }
}
#[test]
fn a_return_reopens_exact_direct_and_split_claim_settlements() {
    for receipt in [
        "2026-01-20 checking <- client 100 USD ^payment\n",
        "2026-01-20 me <- client 100 USD ^payment\n  -> checking 60 USD\n  -> vendor 40 USD #fees\n",
    ] {
        let run = snapshot(
            &format!(
                "purpose fees : spending\n2026-01-02 client owes me 300 USD ^invoice\n{receipt}2026-01-25 ^payment returned\n"
            ),
            "2026-01-31",
        );
        assert!(!run.run().has_errors(), "{:?}", run.run().diagnostics);
        assert_eq!(balance(&run, "checking"), Money::from(1000));
        assert_eq!(run.run().claims[0].remaining, Money::from(300));
    }
}
#[test]
fn a_failed_original_motion_cannot_create_a_return() {
    let mut book = compile(vec![Source::new(
        "test.ax",
        format!(
            "{BASE}2026-01-02 checking <- client 100 USD ^payment\n2026-01-05 ^payment returned\n"
        ),
    )]);
    let source = book
        .events
        .iter_mut()
        .find(|e| !e.codes.is_empty())
        .unwrap();
    source.quantity.as_mut().unwrap().value = Money::MAX;
    let at: Day = "2026-01-31".parse().unwrap();
    let run = evaluate(&book, at);
    assert!(run.diagnostics.iter().any(|d| d.code == Code::Overflow));
    assert!(run.payments.is_empty());
    assert_eq!(
        run.balance(book.names.get("checking").unwrap(), book.base, at),
        Money::from(1000)
    );
}
#[test]
fn failure_on_a_later_return_leg_rolls_back_prior_legs_claims_and_states() {
    let run = snapshot(
        "purpose fees : spending\ncommodity ABC : security\nlaw guard\n  on flow\n  when from == vendor\n  derive checking -> vendor 1 ABC\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-20 me <- client 100 USD ^payment\n  -> checking 40 USD\n  -> vendor 60 USD #fees\n2026-01-25 ^payment returned\n",
        "2026-01-31",
    );
    let before = snapshot(
        "purpose fees : spending\ncommodity ABC : security\nlaw guard\n  on flow\n  when from == vendor\n  derive checking -> vendor 1 ABC\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-20 me <- client 100 USD ^payment\n  -> checking 40 USD\n  -> vendor 60 USD #fees\n2026-01-25 ^payment returned\n",
        "2026-01-20",
    );
    assert!(
        !before.run().has_errors(),
        "before: {:?}",
        before.run().diagnostics
    );
    assert_eq!(balance(&before, "checking"), Money::from(1040));
    assert!(
        run.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Insufficient),
        "{:?}",
        run.run().diagnostics
    );
    assert_eq!(
        balance(&run, "checking"),
        Money::from(1040),
        "{:?}",
        run.run().diagnostics
    );
    assert_eq!(run.run().claims[0].remaining, Money::from(200));
    assert!(
        run.run()
            .payments
            .iter()
            .all(|p| p.remaining().is_zero() && p.settled() > Money::ZERO)
    );
}
#[test]
fn law_offspring_is_not_owned_by_the_authored_payment_control() {
    let run = snapshot(
        "account savings : bank\nlaw extra\n  on flow\n  when to == checking\n  derive client -> savings 10 USD\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-03 checking <- client 100 USD ^payment\n2026-01-05 ^payment returned\n",
        "2026-01-31",
    );
    assert!(!run.run().has_errors(), "{:?}", run.run().diagnostics);
    assert_eq!(balance(&run, "checking"), Money::from(1000));
    assert_eq!(balance(&run, "savings"), Money::from(10));
    assert_eq!(run.run().payments.len(), 1);
    assert_eq!(run.run().claims[0].remaining, Money::from(290));
}

#[test]
fn invalid_early_return_payloads_preserve_the_source() {
    for amount in ["10 EUR", "-10 USD", "0 USD", "10 USD"] {
        let run = snapshot(
            &format!(
                "2026-01-05 checking <- client 100 USD ^payment\n2026-01-02 ^payment returned {amount}\n"
            ),
            "2026-01-31",
        );
        assert_eq!(
            balance(&run, "checking"),
            Money::from(1100),
            "{amount}: {:?}",
            run.run().diagnostics
        );
        assert!(run.run().diagnostics.iter().any(|d| matches!(
            d.code,
            Code::Syntax | Code::InvalidAmount | Code::UnitMismatch
        )));
        assert!(run.run().payments.iter().all(|p| !p.voided()));
    }
    let split = snapshot(
        "2026-01-05 me <- client 100 USD ^payment\n  -> checking 60 USD\n  -> vendor 40 USD\n2026-01-05 ^payment returned 10 EUR\n",
        "2026-01-31",
    );
    assert_eq!(balance(&split, "checking"), Money::from(1060));
    assert!(split.run().payments.iter().all(|p| !p.voided()));
}
#[test]
fn one_code_can_return_posted_sources_and_void_future_sources() {
    let run = snapshot(
        "2026-01-02 checking <- client 100 USD ^payment\n2026-01-04 checking <- client 200 USD ^payment\n2026-01-03 ^payment returned\n",
        "2026-01-31",
    );
    assert!(!run.run().has_errors(), "{:?}", run.run().diagnostics);
    assert_eq!(balance(&run, "checking"), Money::from(1000));
    assert_eq!(run.run().payments.len(), 2);
    assert!(
        run.run()
            .payments
            .iter()
            .all(|p| p.remaining().is_zero() && p.settled().is_zero())
    );
}
#[test]
fn failed_group_return_cannot_void_a_future_source_with_the_same_code() {
    let run = snapshot(
        "purpose fees : spending\ncommodity ABC : security\nlaw guard\n  on flow\n  when from == vendor\n  derive checking -> vendor 1 ABC\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-20 me <- client 100 USD ^payment\n  -> checking 40 USD\n  -> vendor 60 USD #fees\n2026-01-25 ^payment returned\n2026-02-01 checking <- client 200 USD ^payment\n",
        "2026-02-02",
    );
    assert!(
        run.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Insufficient)
    );
    assert_eq!(balance(&run, "checking"), Money::from(1240));
    assert_eq!(run.run().claims[0].remaining, Money::ZERO);
    assert!(run.run().payments.iter().all(|p| !p.voided()));
}

#[test]
fn invalid_core_return_quantities_cannot_commit_source_suppression() {
    for wrong_unit in [false, true] {
        let mut book = compile(vec![Source::new(
            "test.ax",
            format!(
                "{BASE}commodity ABC : security\n2026-01-05 checking <- client 100 USD ^payment\n2026-01-02 ^payment returned\n"
            ),
        )]);
        let unit = if wrong_unit {
            book.names.get("ABC").unwrap()
        } else {
            book.base
        };
        let control = book
            .events
            .iter_mut()
            .find(|e| e.action == axiom_kernel::Action::Returned)
            .unwrap();
        control.quantity = Some(axiom_kernel::Quantity::new(Money::from(-10), unit));
        let at = "2026-01-31".parse().unwrap();
        let run = evaluate(&book, at);
        assert_eq!(
            run.balance(book.names.get("checking").unwrap(), book.base, at),
            Money::from(1100)
        );
        assert!(run.diagnostics.iter().any(|d| d.code
            == if wrong_unit {
                Code::UnitMismatch
            } else {
                Code::InvalidAmount
            }));
        assert!(run.payments.iter().all(|p| !p.voided()));
    }
}
