use axiom_kernel::{Code, Day, Money, Snapshot, Source, ledger::HistorySubject};
fn d(text: &str) -> Day {
    text.parse().unwrap()
}
fn m(text: &str) -> Money {
    text.parse().unwrap()
}
fn snapshot(opening: &str, tail: &str, ratio: &str) -> Snapshot {
    let text = format!(
        "base USD\ncommodity ZZZ : security\n  precision 0\naccount broker : brokerage\naccount other : brokerage\naccount checking : bank\nopening 2026-01-01\n{opening}2026-01-01 ZZZ = 10 USD\n2026-01-10 ZZZ split {ratio}\n2026-01-10 ZZZ = 20 USD\n{tail}"
    );
    Snapshot::new(vec![Source::new("split.ax", text)], d("2026-01-31"))
}
fn broker(s: &Snapshot) -> usize {
    s.run()
        .positions
        .iter()
        .position(|p| {
            p.key.place
                == axiom_kernel::ledger::Place::Account(s.book().names().get("broker").unwrap())
        })
        .unwrap()
}
#[test]
fn parcel_quanta_determine_balance_not_the_rounded_aggregate() {
    let s = snapshot(
        "  broker 3 ZZZ basis 30 USD since 2025-01-01\n  broker 3 ZZZ basis 60 USD since 2025-02-01\n",
        "",
        "1 for 2",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let lots: Vec<_> = s.run().lots().collect();
    assert_eq!(
        lots.iter().map(|l| l.quantity).collect::<Vec<_>>(),
        [m("2"), m("2")]
    );
    assert_eq!(
        lots.iter().map(|l| l.basis().unwrap()).collect::<Vec<_>>(),
        [m("30"), m("60")]
    );
    assert_eq!(
        lots.iter().map(|l| l.acquired).collect::<Vec<_>>(),
        [d("2025-01-01"), d("2025-02-01")]
    );
    let p = broker(&s);
    assert_eq!(s.run().positions[p].balance, m("4"));
    assert_eq!(s.run().histories.at(p, d("2026-01-09")), m("6"));
    assert_eq!(s.run().histories.at(p, d("2026-01-10")), m("4"));
    assert!(s.run().histories.changes().any(
        |c| matches!(c.subject,HistorySubject::Position(i) if i==p)
            && c.step.day == d("2026-01-10")
            && c.step.value == m("4")
    ));
}
#[test]
fn partial_and_full_disposals_relieve_unchanged_fifo_basis() {
    for (sold, basis, gain, left) in [("2", "30", "20", "2"), ("4", "90", "10", "0")] {
        let s = snapshot(
            "  broker 3 ZZZ basis 30 USD since 2025-01-01\n  broker 3 ZZZ basis 60 USD since 2025-02-01\n",
            &format!("2026-01-12 broker {sold} ZZZ -> checking @ 25 USD\n"),
            "1 for 2",
        );
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(s.run().positions[broker(&s)].balance, m(left));
        assert_eq!(s.run().postings[0].basis(s.run()), Some(m(basis)));
        assert_eq!(
            s.run()
                .realizations
                .iter()
                .map(|r| r.gain.unwrap())
                .sum::<Money>(),
            m(gain)
        );
        assert!(
            s.run()
                .realizations
                .iter()
                .all(|r| r.acquired <= d("2025-02-01"))
        );
    }
}
#[test]
fn an_overflow_in_a_later_position_rolls_back_earlier_parcels_and_history() {
    let s = snapshot(
        &format!(
            "  broker 3 ZZZ basis 30 USD\n  other {} ZZZ basis 0 USD\n",
            Money::MAX
        ),
        "",
        "2 for 1",
    );
    assert_eq!(
        s.run()
            .diagnostics
            .iter()
            .filter(|x| x.code == Code::Overflow)
            .count(),
        1,
        "{:?}",
        s.run().diagnostics
    );
    assert_eq!(s.run().positions[broker(&s)].balance, m("3"));
    assert_eq!(s.run().lots().next().unwrap().quantity, m("3"));
    assert!(
        !s.run()
            .histories
            .changes()
            .any(|c| c.step.day == d("2026-01-10"))
    );
}
#[test]
fn tiny_parcels_are_not_erased_regardless_of_basis_knowledge() {
    for basis in [" basis 30 USD", " basis 0 USD"] {
        let s = snapshot(&format!("  broker 1 ZZZ{basis}\n"), "", "1 for 2");
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|x| x.code == Code::Unsupported),
            "{:?}",
            s.run().diagnostics
        );
        assert_eq!(s.run().positions[broker(&s)].balance, Money::ONE);
        assert_eq!(s.run().lots().next().unwrap().quantity, Money::ONE);
    }
    let s = Snapshot::new(
        vec![Source::new(
            "unknown.ax",
            "commodity ZZZ : security\n  precision 0\naccount broker : brokerage\nopening 2026-01-01\n  broker 1 ZZZ\n2026-01-10 ZZZ split 1 for 2\n",
        )],
        d("2026-01-31"),
    );
    assert_eq!(s.run().lots().next().unwrap().basis(), None);
    assert_eq!(s.run().positions[broker(&s)].balance, Money::ONE);
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|x| x.code == Code::Unsupported),
        "{:?}",
        s.run().diagnostics
    );
}
#[test]
fn tiny_scalar_cash_and_unrepresented_negative_openings_roll_back() {
    for source in [
        "base USD\naccount broker : bank\nopening 2026-01-01\n  broker 0.01 USD\n2026-01-10 USD split 1 for 2\n",
        "commodity ZZZ : security\n  precision 0\naccount broker : brokerage\n2025-12-31 ZZZ = 10 USD\nopening 2026-01-01\n  broker -1 ZZZ\n2026-01-10 ZZZ split 1 for 2\n",
    ] {
        let s = Snapshot::new(vec![Source::new("tiny.ax", source)], d("2026-01-31"));
        assert_eq!(s.run().diagnostics.len(), 1, "{:?}", s.run().diagnostics);
        assert_eq!(s.run().diagnostics[0].code, Code::Unsupported);
        assert_eq!(
            s.run().histories.at(broker(&s), d("2026-01-09")),
            s.run().positions[broker(&s)].balance
        );
    }
}
#[test]
fn unrepresented_negative_openings_and_plain_shortfalls_are_quantized() {
    let opening = snapshot("  broker -3 ZZZ\n", "", "1 for 2");
    assert!(
        !opening.run().has_errors(),
        "{:?}",
        opening.run().diagnostics
    );
    assert_eq!(opening.run().positions[broker(&opening)].balance, m("-2"));
    let shortfall = snapshot(
        "  broker 1 ZZZ basis 10 USD\n",
        "2026-01-05 broker 4 ZZZ -> checking @ 10 USD\n",
        "1 for 2",
    );
    assert_eq!(
        shortfall.run().positions[broker(&shortfall)].balance,
        m("-2")
    );
    assert_eq!(
        shortfall.run().diagnostics.len(),
        1,
        "{:?}",
        shortfall.run().diagnostics
    );
    assert_eq!(shortfall.run().diagnostics[0].code, Code::Insufficient);
}

#[test]
fn quantized_claims_keep_the_original_claim_and_source_identity() {
    let source = "commodity ZZZ : security\n  precision 0\nentity ann\n2026-01-01 ZZZ = 10 USD\n2026-01-05 ann owes me 3 ZZZ ^invoice\n2026-01-10 ZZZ split 1 for 2\n";
    let before = Snapshot::new(vec![Source::new("claim.ax", source)], d("2026-01-09"));
    let after = Snapshot::new(vec![Source::new("claim.ax", source)], d("2026-01-31"));
    assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
    assert_eq!(before.run().claims.len(), 1);
    assert_eq!(after.run().claims.len(), 1);
    assert_eq!(
        serde_json::to_value(&before.run().claims).unwrap(),
        serde_json::to_value(&after.run().claims).unwrap()
    );
    assert_eq!(before.run().claims[0].remaining(before.run()), m("3"));
    assert_eq!(after.run().claims[0].remaining(after.run()), m("2"));
    let old = before.run().lots().next().unwrap();
    let new = after.run().lots().next().unwrap();
    assert_eq!(
        (
            old.basis(),
            old.acquired,
            old.held_since,
            old.origin,
            old.provenance,
            old.tie
        ),
        (
            new.basis(),
            new.acquired,
            new.held_since,
            new.origin,
            new.provenance,
            new.tie
        )
    );
}

#[test]
fn safe_quantization_keeps_existing_decimal_scale() {
    let s = Snapshot::new(
        vec![Source::new(
            "scale.ax",
            "commodity ZZZ : security\n  precision 1\naccount broker : brokerage\nopening 2026-01-01\n  broker 3 ZZZ basis 30 USD\n2026-01-10 ZZZ split 1 for 2\n",
        )],
        d("2026-01-31"),
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(s.run().lots().next().unwrap().quantity.to_string(), "1.50");
    let s = Snapshot::new(
        vec![Source::new(
            "cash.ax",
            include_str!("fixtures/fungible-cash-zero-scale-split.ax"),
        )],
        d("2026-01-31"),
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let checking = s.book().names().get("checking").unwrap();
    let p = s
        .run()
        .positions
        .iter()
        .find(|p| p.key.place == axiom_kernel::ledger::Place::Account(checking))
        .unwrap();
    assert_eq!(p.balance.to_string(), "1580.000");
}

#[test]
fn exact_recombination_preserves_extreme_identity_splits_and_cent_cancellation() {
    for opening in [
        format!(
            "  broker -{0} USD\n  broker {0} USD basis 0 USD\n  broker {0} USD basis 0 USD\n",
            Money::MAX
        ),
        format!(
            "  broker -{0} USD\n  broker {0} USD basis 0 USD\n  broker 0.01 USD basis 0 USD\n",
            Money::MAX
        ),
        format!(
            "  broker -{0} USD\n  broker 0.01 USD basis 0 USD\n  broker {0} USD basis 0 USD\n",
            Money::MAX
        ),
    ] {
        let source = format!(
            "base USD\naccount broker : bank\nopening 2026-01-01\n{opening}2026-01-10 USD split 1 for 1\n"
        );
        let before = Snapshot::new(
            vec![Source::new("cancel.ax", source.as_str())],
            d("2026-01-09"),
        );
        let after = Snapshot::new(
            vec![Source::new("cancel.ax", source.as_str())],
            d("2026-01-31"),
        );
        assert!(!before.run().has_errors(), "{:?}", before.run().diagnostics);
        assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
        let expected = before.run().positions[0].balance;
        assert_eq!(
            after.run().positions[0].balance.serialize(),
            expected.serialize()
        );
        assert_eq!(
            after
                .run()
                .lots()
                .map(|l| (l.quantity, l.basis(), l.provenance))
                .collect::<Vec<_>>(),
            before
                .run()
                .lots()
                .map(|l| (l.quantity, l.basis(), l.provenance))
                .collect::<Vec<_>>()
        );
    }
}
#[test]
fn scalar_cash_and_its_unrepresented_residual_round_independently() {
    let source = "base USD\ncommodity EUR\n  precision 0\naccount broker : bank\nentity vendor\n2025-12-31 EUR = 1 USD\nopening 2026-01-01\n  broker -3 EUR\n2026-01-02 broker -> vendor 2 EUR\n2026-01-10 EUR split 1 for 2\n";
    let s = Snapshot::new(vec![Source::new("scalar.ax", source)], d("2026-01-31"));
    assert_eq!(s.run().diagnostics.len(), 1, "{:?}", s.run().diagnostics);
    assert_eq!(s.run().diagnostics[0].code, Code::Insufficient);
    assert_eq!(s.run().positions[broker(&s)].balance, m("-3"));
    assert_eq!(s.run().plain_cash(broker(&s)), m("-1"));
    assert_eq!(s.run().histories.at(broker(&s), d("2026-01-09")), m("-5"));
}
fn gauge(quantity: Money, observed: Money, ratio: &str) -> Snapshot {
    let source = format!(
        "base USD\ncommodity USD\n  precision 0\naccount broker : gauge\nopening 2026-01-01\n  broker {quantity} USD\n2026-01-05 broker = {observed} USD\n2026-01-10 USD split {ratio}\n"
    );
    Snapshot::new(vec![Source::new("gauge.ax", source)], d("2026-01-31"))
}
#[test]
fn gauge_residual_is_not_narrowed_before_recombination() {
    let half = (Money::MAX - Money::ONE) / Money::from(2);
    for sign in [Money::ONE, -Money::ONE] {
        for (ratio, expected) in [("1 for 1", Money::MAX), ("1 for 2", half)] {
            let s = gauge(-Money::MAX * sign, Money::MAX * sign, ratio);
            assert!(
                !s.run().has_errors(),
                "{ratio}, sign {sign}: {:?}",
                s.run().diagnostics
            );
            assert_eq!(s.run().positions[broker(&s)].balance, expected * sign);
        }
        let s = gauge(m("3") * sign, Money::ONE * sign, "1 for 2");
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(s.run().positions[broker(&s)].balance, Money::ONE * sign);
        let s = gauge(m("3") * sign, Money::ONE * sign, "2 for 1");
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(s.run().positions[broker(&s)].balance, m("2") * sign);
    }
    let s = gauge(-Money::MAX, Money::MAX, "2 for 1");
    assert_eq!(s.run().diagnostics.len(), 1);
    assert_eq!(s.run().diagnostics[0].code, Code::Overflow);
    assert_eq!(s.run().positions[broker(&s)].balance, Money::MAX);
    assert_eq!(s.run().plain_cash(broker(&s)), -Money::MAX);
}
#[test]
fn split_claim_histories_keep_same_day_steps_and_roll_back_later_faults() {
    let source = "commodity ZZZ : security\n  precision 0\nentity ann\naccount checking : bank\n2026-01-01 ZZZ = 10 USD\n2026-01-05 ann owes me 3 ZZZ ^invoice\n2026-01-10 ZZZ split 2 for 1\n2026-01-10 ZZZ split 1 for 2\n2026-01-20 checking <- ann 1 ZZZ ^invoice\n";
    let s = Snapshot::new(vec![Source::new("claims.ax", source)], d("2026-01-31"));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    for (at, value) in [
        ("2026-01-04", "0"),
        ("2026-01-05", "3"),
        ("2026-01-09", "3"),
        ("2026-01-10", "3"),
        ("2026-01-19", "3"),
        ("2026-01-20", "2"),
        ("2026-01-31", "2"),
    ] {
        assert_eq!(s.run().claim_remaining(0, d(at)), m(value));
        assert_eq!(s.run().histories.claim_at(0, d(at)), m(value));
    }
    assert_eq!(s.run().claims[0].remaining(s.run()), m("2"));
    let changes: Vec<_> = s
        .run()
        .histories
        .changes()
        .filter_map(|c| {
            matches!(c.subject, HistorySubject::Claim(0)).then_some((c.step.day, c.step.value))
        })
        .collect();
    assert_eq!(
        changes,
        [
            (d("2026-01-05"), m("3")),
            (d("2026-01-10"), m("6")),
            (d("2026-01-10"), m("3")),
            (d("2026-01-20"), m("2"))
        ]
    );
    let source = format!(
        "commodity ZZZ : security\n  precision 0\nentity ann\naccount broker : brokerage\n2025-12-31 ZZZ = 1 USD\n2026-01-01 ann owes me 3 ZZZ ^invoice\nopening 2026-01-02\n  broker {} ZZZ basis 0 USD\n2026-01-10 ZZZ split 2 for 1\n",
        Money::MAX
    );
    let s = Snapshot::new(
        vec![Source::new("claim-rollback.ax", source)],
        d("2026-01-31"),
    );
    assert_eq!(s.run().diagnostics.len(), 1, "{:?}", s.run().diagnostics);
    assert_eq!(s.run().diagnostics[0].code, Code::Overflow);
    assert_eq!(s.run().claims[0].remaining(s.run()), m("3"));
    assert_eq!(s.run().claim_remaining(0, d("2026-01-31")), m("3"));
    assert!(
        !s.run()
            .histories
            .changes()
            .any(|c| c.step.day == d("2026-01-10"))
    );
}
