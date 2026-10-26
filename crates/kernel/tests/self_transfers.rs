use axiom_kernel::{
    query::{Query, View},
    *,
};

const BASE: &str = "use std\nbase USD\nentity me : person\nentity shop\naccount checking : bank\n  law watched-flow\n    on flow\n    count value(amount, USD) as seen-flow\n  law watched-in\n    on in\n    count value(amount, USD) as seen-in\n  law watched-out\n    on out\n    count value(amount, USD) as seen-out\npurpose selftest : spending\n  law watched-purpose\n    on flow\n    count value(amount, USD) as seen-purpose\n";
const OPEN: &str = "opening 2026-01-01\n  checking 1000 USD\n";
fn snapshot(tail: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("self.ax", format!("{BASE}{OPEN}{tail}"))],
        "2026-02-06".parse().unwrap(),
    )
}
fn tally(s: &Snapshot, line: &str) -> Money {
    s.run()
        .tallies
        .iter()
        .filter(|(key, _)| s.book().text(key.line) == line)
        .map(|(_, value)| *value)
        .sum()
}
fn balance(s: &Snapshot, unit: &str) -> Money {
    s.run().balance(
        s.book().names().get("checking").unwrap(),
        s.book().names().get(unit).unwrap(),
        s.at(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}

#[test]
fn a_self_transfer_posts_its_purpose_without_changing_inventory_or_account_occasions() {
    let before = snapshot("");
    let s = snapshot("2026-02-03 checking -> checking 10 USD #selftest\n");
    clean(&s);
    assert_eq!(balance(&s, "USD"), Money::from(1000));
    assert_eq!(
        serde_json::to_value(s.run().lots().collect::<Vec<_>>()).unwrap(),
        serde_json::to_value(before.run().lots().collect::<Vec<_>>()).unwrap()
    );
    assert_eq!(s.run().postings.len(), 1);
    assert_eq!(tally(&s, "seen-purpose"), Money::from(10));
    for line in ["seen-flow", "seen-in", "seen-out"] {
        assert_eq!(tally(&s, line), Money::ZERO);
    }
    let changes: Vec<_> = s
        .run()
        .histories
        .changes()
        .filter(|c| c.step.day == "2026-02-03".parse().unwrap())
        .collect();
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0].before, changes[0].step.value);
    let table = s.query(&Query {
        view: View::Register,
        target: Some("checking".into()),
        ..Default::default()
    });
    assert_eq!(table.rows.len(), 3);
}

#[test]
fn inherited_self_transfers_preserve_their_purpose_and_parent_direction() {
    for (effect, parent, direction) in [
        ("checking ->", "shop -> checking", "seen-in"),
        ("checking <-", "checking -> shop", "seen-out"),
    ] {
        let s = snapshot(&format!(
            "purpose source-tag : spending\n  law derive-self\n    on flow\n    derive {effect} 10% of amount #selftest\n2026-02-03 {parent} 100 USD #source-tag\n"
        ));
        clean(&s);
        assert_eq!(s.run().postings.len(), 2);
        assert_eq!(tally(&s, "seen-purpose"), Money::from(10));
        assert_eq!(tally(&s, "seen-flow"), Money::from(100));
        assert_eq!(tally(&s, direction), Money::from(100));
    }
    let s = snapshot(
        "purpose source-tag : spending\n  law derive-self\n    on flow\n    derive + 10% of amount #selftest\n2026-02-03 checking -> checking 10 USD #source-tag\n",
    );
    clean(&s);
    assert_eq!(s.run().postings.len(), 2);
    assert_eq!(tally(&s, "seen-purpose"), Money::ONE);
}

#[test]
fn purpose_guards_observe_the_self_transfer() {
    let s = snapshot(
        "purpose guarded : spending\n  law self-guard\n    on flow\n    when from == to\n    require 1 == 0 \"SELF_PURPOSE_GUARD\"\n2026-02-03 checking -> checking 10 USD #guarded\n",
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("SELF_PURPOSE_GUARD"))
    );
}

#[test]
fn self_transfers_do_not_create_a_low_balance_sample() {
    let s = snapshot(
        "2026-02-03 checking -> checking 10 USD #selftest\npurpose inspect : spending\n  law inspect-history\n    on flow\n    count value(low(checking.balance, month), USD) as lowest\n    count value(peak(checking.balance, month), USD) as highest\n2026-02-06 checking -> shop 1 USD #inspect\n",
    );
    clean(&s);
    assert_eq!(tally(&s, "lowest"), Money::from(999));
    assert_eq!(tally(&s, "highest"), Money::from(1000));
}

#[test]
fn controlled_self_transfers_can_be_returned() {
    let s = snapshot(
        "2026-02-03 checking -> checking 10 USD #selftest ^payment\n2026-02-05 ^payment returned\n",
    );
    clean(&s);
    assert_eq!(s.run().payments.len(), 1);
    assert_eq!(s.run().postings.len(), 2);
    assert!(s.run().postings[1].is_return());
    assert_eq!(tally(&s, "seen-purpose"), Money::from(20));
    assert_eq!(balance(&s, "USD"), Money::from(1000));
}

#[test]
fn self_exchange_operands_keep_existing_validation_and_ended_account_behavior() {
    let unequal = snapshot("2026-02-03 checking 10 USD -> checking 20 USD #selftest\n");
    assert!(unequal.run().has_errors());
    assert!(unequal.run().postings.is_empty());
    assert_eq!(balance(&unequal, "USD"), Money::from(1000));
    let exchange = snapshot("2026-02-03 checking 10 USD -> checking 5 EUR #selftest\n");
    clean(&exchange);
    assert_eq!(balance(&exchange, "USD"), Money::from(990));
    assert_eq!(balance(&exchange, "EUR"), Money::from(5));
    let ended =
        snapshot("2026-02-02 checking ends\n2026-02-03 checking -> checking 10 USD #selftest\n");
    clean(&ended);
    assert_eq!(tally(&ended, "seen-purpose"), Money::from(10));
}
