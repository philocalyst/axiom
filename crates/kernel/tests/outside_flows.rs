use axiom_kernel::{
    ledger::Place,
    provenance::SourceTemplate,
    query::{Cell, Query, View},
    *,
};
use std::sync::atomic::{AtomicUsize, Ordering};

const BASE: &str = "use std\nbase USD\nentity me : person\nentity ann : org\nentity vendor : org\nentity shop : org\naccount checking : bank\npurpose fee : spending\n  law fees\n    on flow\n    count value(amount, USD) as fees\npurpose source-tag : spending\n  law parents\n    on flow\n    count value(amount, USD) as parents\n";
const CLAIMS: &str =
    "2026-01-02 ann owes me 500 USD ^invoice\n2026-01-02 me owes vendor 50 USD ^bill\n";
fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("outside.ax", text)],
        "2026-02-06".parse().unwrap(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn tally(s: &Snapshot, line: &str) -> Money {
    s.run()
        .tallies
        .iter()
        .filter(|(key, _)| s.book().text(key.line) == line)
        .map(|(_, value)| *value)
        .sum()
}
fn remaining(s: &Snapshot, party: &str) -> Money {
    s.run()
        .claims
        .iter()
        .filter(|claim| {
            s.book().text(claim.source.debtor) == party
                || s.book().text(claim.source.creditor) == party
        })
        .map(|claim| claim.remaining(s.run()))
        .sum()
}
fn flow(s: &Snapshot, purpose: &str) -> Money {
    let table = s.query(&Query {
        view: View::Flow,
        target: Some(purpose.into()),
        ..Default::default()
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

#[test]
fn an_outside_part_is_one_source_fact_without_owned_cash_or_account_occasions() {
    let text = BASE.replace("entity me : person\n", "entity me : person\n  via checking\n  law touched\n    on flow\n    count value(amount, USD) as owner-touched\n").replace("account checking : bank\n", "account checking : bank\n  law arrived\n    on in\n    count value(amount, USD) as arrived\n  law left\n    on out\n    count value(amount, USD) as left\n");
    let s = snapshot(&format!(
        "{text}2026-02-03 me <- ann 100 USD #source-tag\n  -> vendor 100 USD\n"
    ));
    clean(&s);
    assert!(s.run().positions.is_empty());
    assert_eq!(s.run().postings.len(), 1);
    let post = &s.run().postings[0];
    assert_eq!(s.book().text(post.from.label()), "ann");
    assert_eq!(s.book().text(post.to.label()), "vendor");
    assert_eq!(tally(&s, "parents"), Money::from(100));
    for line in ["owner-touched", "arrived", "left"] {
        assert_eq!(tally(&s, line), Money::ZERO);
    }
    assert_eq!(flow(&s, "source-tag"), Money::from(-100));
}

#[test]
fn outside_derived_activity_counts_without_reusing_its_causes_claim_witness() {
    for (parts, expected) in [
        ("  -> checking 60 USD\n  -> vendor 40 USD\n", 400),
        ("  -> vendor 100 USD\n", 500),
    ] {
        let s = snapshot(&format!(
            "{BASE}  law extra\n    on flow\n    derive ann -> vendor 10% of amount #fee\n{CLAIMS}2026-02-03 me <- ann 100 USD #source-tag\n{parts}"
        ));
        clean(&s);
        assert_eq!(remaining(&s, "ann"), Money::from(expected));
        assert_eq!(remaining(&s, "vendor"), Money::from(50));
        assert_eq!(tally(&s, "parents"), Money::from(100));
        assert_eq!(tally(&s, "fees"), Money::from(10));
        assert_eq!(flow(&s, "fee"), Money::from(-10));
    }
}

#[test]
fn pending_outside_cash_does_not_discharge_a_claim_before_settlement_or_after_void() {
    let frozen = snapshot(include_str!("fixtures/outside-pending-void.ax"));
    clean(&frozen);
    assert_eq!(remaining(&frozen, "ann"), Money::from(500));
    for witness in [0, 60] {
        for action in ["void", "settled"] {
            let outside = 100 - witness;
            let s = snapshot(&format!(
                "{BASE}{CLAIMS}2026-02-03 me <- ann 100 USD #source-tag\n  -> checking {witness} USD\n  -> vendor ({outside} USD) ^pending\n2026-02-05 ^pending {action}\n"
            ));
            clean(&s);
            let expected = if action == "settled" {
                400
            } else {
                500 - witness
            };
            assert_eq!(remaining(&s, "ann"), Money::from(expected));
            assert_eq!(remaining(&s, "vendor"), Money::from(50));
            let before = s.on("2026-02-04".parse().unwrap());
            clean(&before);
            assert_eq!(remaining(&before, "ann"), Money::from(500 - witness));
            assert!(
                before
                    .run()
                    .postings
                    .iter()
                    .all(|p| before.book().text(p.to.label()) != "vendor"
                        || p.outgoing(before.run()).known().unwrap().value == Money::from(50))
            );
        }
    }
}

#[test]
fn each_partial_realization_and_return_keeps_the_actual_outside_quantity() {
    let source = format!(
        "{BASE}  law extra\n    on flow\n    derive ann -> vendor 10% of amount #fee\n{CLAIMS}2026-02-03 me <- ann 100 USD #source-tag\n  -> checking 0 USD\n  -> vendor (100 USD) ^pending\n2026-02-04 ^pending settled 40 USD\n2026-02-05 ^pending settled 60 USD\n"
    );
    let s = snapshot(&source);
    clean(&s);
    let chunks: Vec<_> = s
        .run()
        .postings
        .iter()
        .filter(|p| p.payment().is_some() && s.book().text(p.to.label()) == "vendor")
        .collect();
    assert_eq!(chunks.len(), 2);
    assert_eq!(chunks[0].provenance, chunks[1].provenance);
    assert_ne!(chunks[0].day, chunks[1].day);
    assert_eq!(
        chunks
            .iter()
            .map(|p| p.known_amount().value)
            .collect::<Vec<_>>(),
        [Money::from(40), Money::from(60)]
    );
    assert_eq!(remaining(&s, "ann"), Money::from(400));
    assert_eq!(tally(&s, "fees"), Money::from(10));
    let returned = snapshot(&format!("{source}2026-02-06 ^pending returned\n"));
    clean(&returned);
    assert_eq!(remaining(&returned, "ann"), Money::from(500));
    assert_eq!(remaining(&returned, "vendor"), Money::from(50));
    let fee = returned
        .book()
        .names()
        .get_in(Namespace::Purpose, "fee")
        .unwrap();
    let amounts: Vec<_> = returned
        .run()
        .postings
        .iter()
        .filter(|p| p.attribution.purpose == fee)
        .map(|p| p.known_amount().value)
        .collect();
    assert_eq!(amounts, [4, 6, 4, 6].map(Money::from));
    assert_eq!(flow(&returned, "fee"), Money::ZERO);
}

#[test]
fn equal_outside_parts_keep_distinct_sources_and_borrow_their_written_codes() {
    let s = snapshot(&format!(
        "{BASE}2026-02-03 me <- ann 100 USD #source-tag ^batch\n  -> vendor 50 USD ^left\n  -> vendor 50 USD ^right\n"
    ));
    clean(&s);
    assert_eq!(s.run().postings.len(), 2);
    assert_ne!(
        s.run().postings[0].provenance,
        s.run().postings[1].provenance
    );
    for (post, local) in s.run().postings.iter().zip(["left", "right"]) {
        assert!(matches!(
            s.run().source_template(s.book(), post.provenance),
            Some(SourceTemplate::Part { .. })
        ));
        let codes: Vec<_> = s
            .run()
            .source_codes(s.book(), post.provenance)
            .iter()
            .map(|code| s.book().text(*code).trim_start_matches('^'))
            .collect();
        assert!(codes.contains(&"batch"));
        assert!(codes.contains(&local));
        assert!(!codes.contains(&if local == "left" { "right" } else { "left" }));
    }
    assert_eq!(tally(&s, "parents"), Money::from(100));
}

#[test]
fn rooted_outside_totals_share_one_orientation_in_live_and_frozen_readers() {
    for (root, expected_total, expected_flow) in [
        ("income", -10, -10),
        ("spending", 10, -10),
        ("capital", 10, -10),
        ("transfer", 10, 10),
    ] {
        let text = format!(
            "{BASE}purpose chosen : {root}\n  law forward\n    on flow\n    when date == 2026-02-03\n    require total(month) == {expected_total} USD\n  law backward\n    on flow\n    when date == 2026-02-05\n    require total(month) == 0 USD\n2026-02-03 ann -> vendor 10 USD #chosen ^payment\n"
        );
        let s = snapshot(&text);
        clean(&s);
        assert!(s.run().positions.is_empty());
        assert_eq!(flow(&s, "chosen"), Money::from(expected_flow));
        let counted: Vec<_> = s
            .run()
            .counted_pieces(s.book(), |piece| s.book().text(piece.purpose) == "chosen")
            .collect();
        assert_eq!(counted.len(), 1);
        assert_eq!(
            counted[0].as_ref().unwrap().place,
            Place::Account(s.book().names().get("me").unwrap())
        );
        let returned = snapshot(&format!("{text}2026-02-05 ^payment returned\n"));
        clean(&returned);
        assert_eq!(flow(&returned, "chosen"), Money::ZERO);
    }
}

#[test]
fn one_failed_later_part_rolls_back_the_outside_fact_and_its_effects() {
    let opening = Money::MAX - Money::from(50);
    let s = snapshot(&format!(
        "{BASE}opening 2026-01-01\n  checking {opening} USD\n2026-02-03 me <- ann 100 USD #source-tag\n  -> vendor 40 USD\n  -> checking 60 USD\n"
    ));
    assert!(s.run().has_errors());
    assert!(s.run().postings.is_empty());
    assert_eq!(tally(&s, "parents"), Money::ZERO);
    let checking = s.book().names().get("checking").unwrap();
    assert_eq!(s.run().balance(checking, s.book().base(), s.at()), opening);
}

#[test]
fn cancellation_and_prepared_queries_preserve_the_same_outside_source_facts() {
    let text = format!(
        "{BASE}  law extra\n    on flow\n    derive ann -> vendor 10% of amount #fee\n{CLAIMS}2026-02-03 me <- ann 100 USD #source-tag\n  -> checking 60 USD\n  -> vendor 40 USD\n"
    );
    let baseline = snapshot(&text);
    let polls = AtomicUsize::new(0);
    baseline
        .try_run(&|| {
            polls.fetch_add(1, Ordering::Relaxed);
            false
        })
        .unwrap();
    let interrupted = snapshot(&text);
    let count = AtomicUsize::new(0);
    let cut = (polls.load(Ordering::Relaxed) / 2).max(1);
    assert!(
        interrupted
            .try_run(&|| count.fetch_add(1, Ordering::Relaxed) >= cut)
            .is_err()
    );
    for view in [View::Claims, View::Flow, View::Register] {
        let query = Query {
            view,
            target: if view == View::Register {
                Some("checking".into())
            } else {
                None
            },
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(interrupted.query(&query)).unwrap(),
            serde_json::to_value(baseline.query(&query)).unwrap()
        );
        let prepared = snapshot(&text);
        assert_eq!(
            serde_json::to_value(prepared.query(&query)).unwrap(),
            serde_json::to_value(baseline.query(&query)).unwrap()
        );
    }
}

#[test]
fn post_flow_purpose_laws_can_derive_outside_activity_after_a_contract_payment() {
    let s = snapshot(include_str!("fixtures/contract-post-flow-outside.ax"));
    clean(&s);
    assert_eq!(tally(&s, "paid-tax"), Money::ZERO);
    assert_eq!(tally(&s, "post-fees"), Money::from(10));
    let checking = s.book().names().get("checking").unwrap();
    assert_eq!(
        s.run().balance(checking, s.book().base(), s.at()),
        Money::from(1000)
    );
    assert_eq!(s.run().postings.len(), 2);
}

#[test]
fn outside_native_quantities_need_no_inventory_basis_price() {
    let text = "use std\nbase USD\nentity ann\nentity vendor\naccount checking : bank\npurpose fee : spending\n2026-02-03 ann -> vendor 1 EUR #fee\n";
    let s = snapshot(text);
    clean(&s);
    assert!(s.run().positions.is_empty());
    assert_eq!(
        s.run().postings[0].known_amount(),
        Quantity::new(Money::ONE, s.book().names().get("EUR").unwrap())
    );
    let valued = s.query(&Query {
        view: View::Flow,
        ..Default::default()
    });
    assert!(
        valued
            .diagnostics
            .iter()
            .any(|d| d.code == Code::MissingPrice)
    );
    assert!(!s.run().has_errors());
    let owned = snapshot(&text.replace("ann -> vendor", "ann -> checking"));
    assert!(
        owned
            .run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::MissingPrice)
    );
    let checking = owned.book().names().get("checking").unwrap();
    let eur = owned.book().names().get("EUR").unwrap();
    assert_eq!(owned.run().balance(checking, eur, owned.at()), Money::ONE);
}

#[test]
fn fulfillment_title_does_not_rewrite_explicit_or_implicit_attribution() {
    let other = "entity jordan : person\naccount other : bank\n  owner jordan\n2026-01-02 ann owes jordan 500 USD ^theirs\n";
    for (header, leg, owner) in [(" for jordan", "", "jordan"), ("", " for jordan", "me")] {
        let text = format!(
            "{BASE}{CLAIMS}{other}2026-02-03 me <- ann 200 USD #source-tag{header}\n  -> checking 80 USD{leg}\n  -> vendor 120 USD\n"
        );
        let s = snapshot(&text);
        clean(&s);
        let counted: Vec<_> = s
            .run()
            .tallies
            .iter()
            .filter(|(key, _)| s.book().text(key.line) == "parents")
            .map(|(key, amount)| (s.book().text(key.owner), *amount))
            .collect();
        let expected = if header.is_empty() {
            vec![("me", Money::from(120)), ("jordan", Money::from(80))]
        } else {
            vec![("jordan", Money::from(200))]
        };
        assert_eq!(counted, expected);
        let mine: Money = s
            .run()
            .claims
            .iter()
            .filter(|claim| s.book().text(claim.source.creditor) == "me")
            .map(|claim| claim.remaining(s.run()))
            .sum();
        let theirs: Money = s
            .run()
            .claims
            .iter()
            .filter(|claim| s.book().text(claim.source.creditor) == "jordan")
            .map(|claim| claim.remaining(s.run()))
            .sum();
        assert_eq!(mine, Money::from(300));
        assert_eq!(theirs, Money::from(500));
        for (scope, expected) in if owner == "jordan" {
            [("me", 80), ("jordan", -120)]
        } else {
            [("me", -40), ("jordan", 0)]
        } {
            let table = s.query(&Query {
                view: View::Flow,
                target: Some("source-tag".into()),
                owner: Some(scope.into()),
                ..Default::default()
            });
            let amount: Money = table
                .cells
                .iter()
                .filter_map(|cell| match cell {
                    Cell::Amount { value, .. } => Some(*value),
                    _ => None,
                })
                .sum();
            assert_eq!(amount, Money::from(expected), "{owner}: {scope}");
        }
    }
    let s = snapshot(&format!(
        "{BASE}{other}2026-02-03 me <- ann 300 USD #source-tag\n  -> checking 80 USD\n  -> vendor 120 USD\n  -> other 100 USD\n"
    ));
    clean(&s);
    for (owner, expected) in [("me", 200), ("jordan", 100)] {
        let amount: Money = s
            .run()
            .tallies
            .iter()
            .filter(|(key, _)| {
                s.book().text(key.line) == "parents" && s.book().text(key.owner) == owner
            })
            .map(|(_, amount)| *amount)
            .sum();
        assert_eq!(amount, Money::from(expected));
    }
    assert_eq!(tally(&s, "parents"), Money::from(300));
}
