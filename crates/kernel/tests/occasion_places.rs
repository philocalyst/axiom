use axiom_kernel::*;
use std::collections::BTreeSet;

#[test]
fn project_laws_keep_each_watched_place_and_its_actual_owner() {
    for owner in ["me", "jordan"] {
        for (movement, incoming, outgoing) in [
            ("vendor -> checking 10 USD", owner, "me"),
            ("checking -> vendor 10 USD", "me", owner),
            ("checking -> savings 10 USD", "", ""),
        ] {
            for (trigger, expected) in [
                ("always", vec![incoming, outgoing]),
                ("on in", vec![incoming]),
                ("on out", vec![outgoing]),
            ] {
                let expected = if trigger == "always" && incoming.is_empty() {
                    vec![owner, owner]
                } else {
                    expected.into_iter().filter(|s| !s.is_empty()).collect()
                };
                let source = format!(
                    "base USD\nentity me : person\nentity jordan : person\nentity vendor\naccount checking\n  owner {owner}\naccount savings\n  owner {owner}\nlaw inspect\n  {trigger}\n  count 1 USD as observed\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 {movement}\n"
                );
                let s = Snapshot::new(
                    vec![Source::new("book.ax", source)],
                    "2026-12-31".parse().unwrap(),
                );
                assert!(
                    !s.run().has_errors(),
                    "{owner} {trigger} {movement}: {:?}",
                    s.run().diagnostics
                );
                let effects: Vec<_> = s
                    .run()
                    .effects
                    .iter()
                    .filter(|e| s.book().text(e.purpose) == "observed")
                    .collect();
                assert_eq!(
                    effects.len(),
                    expected.len(),
                    "{owner} {trigger} {movement}"
                );
                for person in ["me", "jordan"] {
                    let actual = effects
                        .iter()
                        .filter(|e| s.book().text(e.owner) == person)
                        .count();
                    assert_eq!(
                        actual,
                        expected.iter().filter(|&&p| p == person).count(),
                        "{owner} {trigger} {movement} for {person}"
                    );
                }
                assert!(effects.iter().all(|e| e.quantity.value == Money::ONE));
                let anchors: BTreeSet<_> = effects.iter().map(|e| e.anchor).collect();
                assert_eq!(
                    anchors.len(),
                    effects.len(),
                    "distinct watched places need distinct effect identities"
                );
            }
        }
    }
}
#[test]
fn entity_internal_filter_distinguishes_asset_places_from_debts() {
    for (kind, expected) in [("bank", 0), ("card", 1), ("receivable", 0), ("payable", 1)] {
        for trigger in ["on in", "on out"] {
            let source = format!(
                "use std\nbase USD\naccount checking\naccount other : {kind}\nlaw inspect\n  {trigger}\n  count 1 USD as observed\nopening 2026-01-01\n  checking 100 USD\n  other 100 USD\n2026-01-02 checking -> other 20 USD\n"
            );
            let s = Snapshot::new(
                vec![Source::new("book.ax", source)],
                "2026-12-31".parse().unwrap(),
            );
            assert!(
                !s.run().has_errors(),
                "{kind} {trigger}: {:?}",
                s.run().diagnostics
            );
            let observed = s.book().names().get("observed").unwrap();
            assert_eq!(
                s.run().counted(observed, 2026),
                Some(Money::from(expected)),
                "{kind} {trigger}"
            );
        }
    }
}
#[test]
fn parent_account_watch_keeps_subject_owner_and_each_child_place() {
    for (movement, internal) in [
        ("wallet/first -> wallet/second 10 USD", true),
        ("wallet/first -> vendor 10 USD", false),
        ("vendor -> wallet/first 10 USD", false),
    ] {
        for (trigger, expected) in [
            ("always", if internal { 2 } else { 1 }),
            (
                "on in",
                if !internal && movement.starts_with("vendor") {
                    1
                } else {
                    0
                },
            ),
            (
                "on out",
                if !internal && movement.starts_with("wallet") {
                    1
                } else {
                    0
                },
            ),
            ("on flow", if internal { 0 } else { 1 }),
            ("each year", 1),
        ] {
            let source = format!(
                "base USD\nentity me : person\nentity jordan : person\nentity vendor\naccount wallet\n  owner me\n  law inspect\n    {trigger}\n    count 1 USD as observed\naccount wallet/first\n  owner jordan\naccount wallet/second\n  owner jordan\nopening 2026-01-01\n  wallet/first 100 USD\n2026-01-02 {movement}\n"
            );
            let s = Snapshot::new(
                vec![Source::new("book.ax", source)],
                "2026-12-31".parse().unwrap(),
            );
            assert!(
                !s.run().has_errors(),
                "{trigger} {movement}: {:?}",
                s.run().diagnostics
            );
            let effects: Vec<_> = s
                .run()
                .effects
                .iter()
                .filter(|e| s.book().text(e.purpose) == "observed")
                .collect();
            assert_eq!(effects.len(), expected, "{trigger} {movement}");
            assert!(
                effects.iter().all(|e| s.book().text(e.owner) == "me"),
                "parent subject owns its law even when child has another owner"
            );
        }
    }
}
