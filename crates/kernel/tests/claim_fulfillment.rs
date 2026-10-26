use axiom_kernel::{Money, Snapshot, Source};

const BASE: &str = "use std\nbase USD\nentity me\nentity ann\nentity bob\nentity stripe\naccount checking : bank\n2026-01-02 ann owes me 500 USD due 2026-02-01 ^invoice\n";
fn make_snapshot(lines: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new("fulfillment.ax", format!("{BASE}{lines}"))],
        "2026-03-01".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}
fn remaining(snapshot: &Snapshot) -> Money {
    snapshot.run().claims[0].remaining(snapshot.run())
}

#[test]
fn a_split_without_a_receipt_preserves_the_claim_and_its_terms() {
    for payment in [
        "2026-01-20 ann -> bob 200 USD\n",
        "2026-01-20 ann -> 200 USD\n  bob 120 USD\n  stripe 80 USD\n",
        "2026-01-20 me <- ann 200 USD\n  -> bob 120 USD\n  -> stripe 80 USD\n",
        "2026-01-20 me <- ann 200 USD ^pay\n  -> bob 120 USD\n  -> stripe 80 USD\n2026-01-25 ^pay returned\n",
    ] {
        let snapshot = make_snapshot(payment);
        let run = snapshot.run();
        assert_eq!(remaining(&snapshot), Money::from(500), "{payment}");
        assert!(run.settlements.is_empty(), "{payment}");
        let claim = &run.claims[0];
        let terms = claim.terms(snapshot.book(), run).unwrap();
        assert_eq!(terms.due.unwrap().to_string(), "2026-02-01");
        assert_eq!(
            claim.source.attribution.owner,
            snapshot.book().names().get("me").unwrap()
        );
        assert_eq!(claim.acquired(run).to_string(), "2026-01-02");
    }
}

#[test]
fn a_real_receipt_qualifies_the_same_party_outside_legs_in_either_order() {
    for legs in [
        "  -> checking 80 USD\n  -> stripe 120 USD\n",
        "  -> stripe 120 USD\n  -> checking 80 USD\n",
    ] {
        let payment = format!("2026-01-20 me <- ann 200 USD ^pay\n{legs}");
        let snapshot = make_snapshot(&payment);
        let run = snapshot.run();
        assert_eq!(remaining(&snapshot), Money::from(300), "{payment}");
        assert_eq!(
            run.settlements.iter().map(|row| row.amount).sum::<Money>(),
            Money::from(200)
        );
        for row in &run.settlements {
            let posting = row.posting(run);
            assert_eq!(row.source(run), posting.source(run));
            assert!(
                run.source_template(snapshot.book(), posting.provenance)
                    .is_some()
            );
            assert_eq!(
                row.claim(run).source.attribution.owner,
                snapshot.book().names().get("me").unwrap()
            );
        }
        let returned = make_snapshot(&format!("{payment}2026-01-25 ^pay returned\n"));
        assert_eq!(remaining(&returned), Money::from(500));
        assert_eq!(
            returned
                .run()
                .settlements
                .iter()
                .map(|row| row.amount)
                .sum::<Money>(),
            Money::ZERO
        );
    }
}

#[test]
fn claim_receipts_do_not_qualify_an_outside_leg() {
    let snapshot = make_snapshot(
        "account owed : receivable\n2026-01-20 me <- ann 200 USD\n  -> owed 80 USD\n  -> stripe 120 USD\n",
    );
    assert_eq!(remaining(&snapshot), Money::from(500));
    assert!(snapshot.run().settlements.is_empty());
}

#[test]
fn actual_receipt_titles_partition_one_payers_payment() {
    for (legs, mine, theirs) in [
        (
            "  -> checking 80 USD\n  -> stripe 120 USD\n  -> other 100 USD\n",
            300,
            400,
        ),
        (
            "  -> other 100 USD\n  -> stripe 120 USD\n  -> checking 80 USD\n",
            420,
            280,
        ),
        (
            "  -> stripe 120 USD\n  -> other 100 USD\n  -> checking 80 USD\n",
            420,
            280,
        ),
    ] {
        let snapshot = make_snapshot(&format!(
            "entity jordan\naccount other : bank\n  owner jordan\n2026-01-02 ann owes jordan 500 USD ^theirs\n2026-01-20 me <- ann 300 USD\n{legs}"
        ));
        assert_eq!(remaining(&snapshot), Money::from(mine), "{legs}");
        assert_eq!(
            snapshot.run().claims[1].remaining(snapshot.run()),
            Money::from(theirs),
            "{legs}"
        );
    }
}

#[test]
fn authored_parcel_owner_does_not_replace_the_title_actually_paid() {
    for (header, leg) in [(" for jordan", ""), ("", " for jordan")] {
        let snapshot = make_snapshot(&format!(
            "entity jordan\naccount other : bank\n  owner jordan\n2026-01-02 ann owes jordan 500 USD ^theirs\n2026-01-20 me <- ann 200 USD{header}\n  -> checking 80 USD{leg}\n  -> stripe 120 USD\n"
        ));
        assert_eq!(remaining(&snapshot), Money::from(300));
        assert_eq!(
            snapshot.run().claims[1].remaining(snapshot.run()),
            Money::from(500)
        );
    }
}

#[test]
fn the_synthetic_onward_leg_does_not_settle_a_second_counterparty() {
    let snapshot = make_snapshot(
        "2026-01-03 me owes stripe 500 USD ^bill\n2026-01-20 me <- ann 200 USD\n  -> checking 80 USD\n  -> stripe 120 USD\n",
    );
    assert_eq!(remaining(&snapshot), Money::from(300));
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        Money::from(500)
    );
}

#[test]
fn deferred_outside_legs_use_the_actual_source_boundary_when_they_land() {
    for (receipt, expected) in [("bob", 500), ("checking", 300)] {
        let snapshot = make_snapshot(&format!(
            "2026-01-20 me <- ann 200 USD\n  -> {receipt} 80 USD\n  -> stripe (120 USD) ^fee\n2026-01-25 ^fee settled\n"
        ));
        assert_eq!(remaining(&snapshot), Money::from(expected), "{receipt}");
    }
}

#[test]
fn whole_matching_excludes_a_different_owners_receipt() {
    let snapshot = make_snapshot(
        "entity jordan\naccount other : bank\n  owner jordan\n2026-01-03 ann owes me 200 USD ^exact\n2026-01-03 ann owes jordan 500 USD ^theirs\n2026-01-20 me <- ann 300 USD\n  -> checking 80 USD\n  -> stripe 120 USD\n  -> other 100 USD\n",
    );
    assert_eq!(remaining(&snapshot), Money::from(500));
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        Money::ZERO
    );
    assert_eq!(
        snapshot.run().claims[2].remaining(snapshot.run()),
        Money::from(400)
    );
}

#[test]
fn a_failed_receipt_rolls_back_prior_outside_settlements_and_context() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "fulfillment.ax",
            format!(
                "{BASE}account savings : bank\n2026-01-15 checking ends\n2026-01-20 me <- ann 200 USD\n  -> stripe 120 USD\n  -> checking 80 USD\n2026-01-21 ann -> savings 50 USD\n"
            ),
        )],
        "2026-03-01".parse().unwrap(),
    );
    assert!(snapshot.run().has_errors());
    assert_eq!(remaining(&snapshot), Money::from(450));
    assert_eq!(snapshot.run().settlements.len(), 1);
    assert_eq!(snapshot.run().settlements[0].amount, Money::from(50));
    assert!(
        snapshot
            .run()
            .postings
            .iter()
            .all(|post| post.day.to_string() != "2026-01-20")
    );
}

#[test]
fn recipient_support_survives_pending_void_return_and_explicit_zero() {
    for lines in [
        "2026-01-20 me <- ann 200 USD\n  -> checking (80 USD)\n  -> stripe 120 USD\n",
        "2026-01-20 me <- ann 200 USD\n  -> checking (80 USD) ^receipt\n  -> stripe (120 USD) ^fee\n2026-01-22 ^receipt void\n2026-01-25 ^fee settled\n",
        "2026-01-20 me <- ann 200 USD\n  -> checking 80 USD ^receipt\n  -> stripe (120 USD) ^fee\n2026-01-22 ^receipt returned\n2026-01-25 ^fee settled\n",
        "2026-01-20 me <- ann 120 USD\n  -> checking 0 USD\n  -> stripe 120 USD\n",
        "2026-01-20 me <- ann 120 USD\n  -> checking 0 USD\n  -> stripe (120 USD) ^fee\n2026-01-25 ^fee settled\n",
    ] {
        let snapshot = make_snapshot(lines);
        assert_eq!(remaining(&snapshot), Money::from(380), "{lines}");
        assert_eq!(
            snapshot
                .run()
                .settlements
                .iter()
                .map(|row| row.amount)
                .sum::<Money>(),
            Money::from(120),
            "{lines}"
        );
    }
}

#[test]
fn an_ordinary_receipt_uses_the_same_physical_claim_title() {
    let snapshot = make_snapshot(
        "entity jordan\naccount other : bank\n  owner jordan\n2026-01-03 ann owes jordan 500 USD ^theirs\n2026-01-20 checking <- ann 200 USD for jordan\n",
    );
    assert_eq!(remaining(&snapshot), Money::from(300));
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        Money::from(500)
    );
}

#[test]
fn an_exchange_witnesses_a_recipient_without_contributing_its_amount() {
    for deferred in [false, true] {
        let (amount, control) = if deferred {
            ("(120 USD) ^fee", "2026-01-25 ^fee settled\n")
        } else {
            ("120 USD", "")
        };
        let snapshot = make_snapshot(&format!(
            "2026-01-01 EUR = 1 USD\n2026-01-20 ann -> 200 USD\n  -> checking 80 EUR\n  -> stripe {amount}\n{control}"
        ));
        assert_eq!(remaining(&snapshot), Money::from(380));
        assert_eq!(
            snapshot
                .run()
                .settlements
                .iter()
                .map(|row| row.amount)
                .sum::<Money>(),
            Money::from(120)
        );
    }
    let snapshot = make_snapshot(
        "entity jordan\naccount other : bank\n  owner jordan\n2026-01-01 EUR = 1 USD\n2026-01-03 ann owes jordan 500 USD ^theirs\n2026-01-20 ann -> 200 USD\n  -> other 80 EUR\n  -> checking 0 USD\n  -> stripe 120 USD\n",
    );
    assert_eq!(remaining(&snapshot), Money::from(500));
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        Money::from(380)
    );
}

#[test]
fn recipient_support_does_not_relabel_the_paid_commodity() {
    let snapshot = make_snapshot(
        "2026-01-01 EUR = 1 USD\n2026-01-03 ann owes me 500 EUR ^euro\n2026-01-20 ann -> 200 EUR\n  -> checking 80 USD\n  -> stripe 120 EUR\n",
    );
    assert_eq!(remaining(&snapshot), Money::from(500));
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        Money::from(380)
    );
}

#[test]
fn a_zero_first_recipient_keeps_its_title_beside_another_owners_receipt() {
    let snapshot = make_snapshot(
        "entity jordan\naccount other : bank\n  owner jordan\n2026-01-03 ann owes jordan 500 USD ^theirs\n2026-01-20 ann -> 200 USD\n  -> other 0 USD\n  -> checking 80 USD\n  -> stripe 120 USD\n",
    );
    assert_eq!(remaining(&snapshot), Money::from(420));
    assert_eq!(
        snapshot.run().claims[1].remaining(snapshot.run()),
        Money::from(380)
    );
}

#[test]
fn a_wide_exact_preference_does_not_reject_finite_physical_receipts() {
    let text = "base USD\nentity ann\naccount checking\naccount other\n2026-01-20 ann -> 79228162514264337593543950335 USD\n  -> other 79228162514264337593543950335 USD\n  -> checking ...\n  + 1 USD\n";
    let snapshot = Snapshot::new(
        vec![Source::new("wide.ax", text)],
        "2026-03-01".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(snapshot.run().postings.len(), 2);
    let book = snapshot.book();
    assert_eq!(
        snapshot.run().balance(
            book.names().get("checking").unwrap(),
            book.base(),
            snapshot.at()
        ),
        Money::ONE
    );
    assert_eq!(
        snapshot.run().balance(
            book.names().get("other").unwrap(),
            book.base(),
            snapshot.at()
        ),
        Money::MAX
    );
}

#[test]
fn nonsettling_controls_preserve_claims_and_partial_payment_cycles() {
    for (lines, remaining_amount, cash) in [
        (
            "2026-01-20 checking <- ann (100 USD) ^pay\n2026-01-25 ^pay void\n",
            500,
            0,
        ),
        (
            "2026-01-20 checking <- ann 100 USD ^pay\n2026-01-25 ^pay returned\n",
            500,
            0,
        ),
        (
            "2026-01-20 checking <- ann (100 USD) ^pay\n2026-01-21 ^pay settled 40 USD\n2026-01-22 ^pay returned\n2026-01-23 ^pay settled 20 USD\n",
            480,
            20,
        ),
        (
            "2026-01-20 me <- ann 100 USD ^pay\n  -> checking 40 USD\n  -> ann 60 USD\n2026-01-25 ^pay returned\n",
            500,
            0,
        ),
        (
            "2026-01-01 EUR = 1.2 USD\n2026-01-20 ann 100 EUR -> checking 120 USD ^pay\n2026-01-25 ^pay returned\n",
            500,
            0,
        ),
    ] {
        let snapshot = make_snapshot(lines);
        assert_eq!(
            remaining(&snapshot),
            Money::from(remaining_amount),
            "{lines}"
        );
        let book = snapshot.book();
        assert_eq!(
            snapshot.run().balance(
                book.names().get("checking").unwrap(),
                book.base(),
                snapshot.at()
            ),
            Money::from(cash),
            "{lines}"
        );
    }
}
