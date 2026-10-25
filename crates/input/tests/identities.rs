use axiom_input::import_statement;
use axiom_kernel::{Snapshot, Source};
const BASE: &str = "account checking : bank\nentity client\nopening 2026-01-01\n  checking 100 USD\nformat identified\n  date date\n  amount amount\n  id id\n  pending pending\n  memo memo\n  currency unit\n";
fn book(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{BASE}{text}"))],
        "2026-01-31".parse().unwrap(),
    )
}
fn csv(ids: &[&str]) -> String {
    let mut text = "date,amount,id,pending,memo,unit\n".to_owned();
    for id in ids {
        text.push_str(&format!("2026-01-06,-12,{id},false,observed,USD\n"));
    }
    text
}
fn bank_id(id: &str) -> String {
    let imported =
        import_statement(&book(""), &csv(&[id]), "identified", Some("checking")).unwrap();
    imported.text.split_whitespace().last().unwrap().to_owned()
}
#[test]
fn a_nonbank_settlement_alias_updates_every_bank_spelling_of_one_motion() {
    let a = bank_id("a");
    let b = bank_id("b");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} {b} ^receipt\n2026-01-06 ^receipt settled\n"
    ));
    assert!(!snapshot.run().has_errors());
    let result =
        import_statement(&snapshot, &csv(&["a", "b"]), "identified", Some("checking")).unwrap();
    assert_eq!(
        (result.added, result.duplicates, result.records.len()),
        (0, 2, 2)
    );
    assert!(result.text.is_empty());
}
#[test]
fn two_bank_aliases_of_one_pending_source_propose_only_one_settlement() {
    let a = bank_id("a");
    let b = bank_id("b");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} {b} ^receipt\n"
    ));
    let result =
        import_statement(&snapshot, &csv(&["a", "b"]), "identified", Some("checking")).unwrap();
    assert_eq!(
        (result.added, result.duplicates, result.records.len()),
        (1, 1, 2)
    );
    assert_eq!(result.text.matches(" settled ").count(), 1);
    let after = snapshot.preview("import.ax", &result.text);
    assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
    let again =
        import_statement(&after, &csv(&["a", "b"]), "identified", Some("checking")).unwrap();
    assert_eq!((again.added, again.duplicates), (0, 2));
}
#[test]
fn void_return_and_partial_settlement_by_nonbank_alias_never_allow_another_post() {
    let id = bank_id("a");
    for control in [
        "2026-01-06 ^receipt void\n",
        "2026-01-06 ^receipt settled\n2026-01-07 ^receipt returned\n",
        "2026-01-06 ^receipt settled 3 USD\n",
    ] {
        let snapshot = book(&format!(
            "2026-01-05 checking -> client (12 USD) {id} ^receipt\n{control}"
        ));
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        let error = import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking"))
            .err()
            .unwrap();
        assert!(format!("{error:#}").contains("manual or unsupported lifecycle"));
    }
}
#[test]
fn a_full_settlement_alias_includes_a_known_untracked_pending_motion() {
    let id = bank_id("a");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {id} ^receipt\n2026-01-05 checking -> client (5 USD) ^receipt\n2026-01-06 ^receipt settled\n"
    ));
    assert!(!snapshot.run().has_errors());
    let result = import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking")).unwrap();
    assert_eq!((result.added, result.duplicates), (0, 1));
    assert!(result.text.is_empty());
}
#[test]
fn duplicate_bank_ids_across_sources_or_within_one_source_are_explicit_conflicts() {
    let id = bank_id("a");
    let flow = format!("2026-01-05 checking -> client (12 USD) {id}\n");
    let snapshot = Snapshot::new(
        vec![
            Source::new("book.ax", BASE),
            Source::new("a.ax", flow.clone()),
            Source::new("b.ax", flow),
        ],
        "2026-01-31".parse().unwrap(),
    );
    let error = import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking"))
        .err()
        .unwrap();
    assert!(format!("{error:#}").contains("duplicate or ambiguous authored bank-code ownership"));
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {id} {id}\n"
    ));
    assert!(import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking")).is_err());
}
#[test]
fn an_ambiguous_bank_code_invalidates_its_other_motion_aliases_too() {
    let a = bank_id("a");
    let b = bank_id("b");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} {b}\n2026-01-05 checking -> client (12 USD) {b}\n2026-01-06 {a} settled\n"
    ));
    for id in ["a", "b"] {
        assert!(import_statement(&snapshot, &csv(&[id]), "identified", Some("checking")).is_err());
    }
}

#[test]
fn a_claim_label_does_not_become_a_second_cash_lifecycle_owner() {
    let id = bank_id("a");
    let snapshot = book(&format!(
        "2026-01-02 me owes client 12 USD ^receipt\n2026-01-05 checking -> client (12 USD) {id} ^receipt\n2026-01-06 ^receipt settled\n"
    ));
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let result = import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking")).unwrap();
    assert_eq!((result.added, result.duplicates), (0, 1));
}

#[test]
fn opposite_account_observations_of_one_pending_transfer_settle_once() {
    let declarations = "  account account\naccount savings : bank\n";
    let input = "date,amount,id,pending,memo,unit,account\n2026-01-06,-12,out,false,transfer,USD,checking\n2026-01-06,12,in,false,transfer,USD,savings\n";
    let generated = import_statement(&book(declarations), input, "identified", None).unwrap();
    let codes: Vec<_> = generated
        .text
        .lines()
        .map(|line| line.split_whitespace().last().unwrap())
        .collect();
    let snapshot = book(&format!(
        "{declarations}2026-01-05 checking -> savings (12 USD) {} {}\n",
        codes[0], codes[1]
    ));
    let result = import_statement(&snapshot, input, "identified", None).unwrap();
    assert_eq!((result.added, result.duplicates), (1, 1));
    assert_eq!(result.text.matches(" settled ").count(), 1);
    let after = snapshot.preview("import.ax", &result.text);
    assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
}

#[test]
fn editing_a_known_zero_to_an_unresolved_receipt_cannot_become_a_duplicate_zero() {
    let input = "date,amount,id,pending,memo,unit\n2026-01-06,0,zero,false,observed,USD\n";
    let base = book("");
    let generated = import_statement(&base, input, "identified", Some("checking")).unwrap();
    let known = base.preview("bank.ax", &generated.text);
    let duplicate = import_statement(&known, input, "identified", Some("checking")).unwrap();
    assert_eq!((duplicate.added, duplicate.duplicates), (0, 1));
    let edited_text = generated.text.replace(" 0 USD ", " ? USD ");
    assert_ne!(edited_text, generated.text);
    let edited = known.preview("bank.ax", &edited_text);
    let code = generated.text.split_whitespace().last().unwrap();
    let receipt = edited
        .book()
        .events()
        .iter()
        .find(|event| event.codes.iter().any(|id| edited.book().text(*id) == code))
        .unwrap();
    assert!(!receipt.unknown.is_empty());
    assert!(receipt.quantity.unwrap().value.is_zero());
    let error = import_statement(&edited, input, "identified", Some("checking"))
        .err()
        .unwrap();
    assert!(format!("{error:#}").contains("manual or unsupported lifecycle"));
    assert_eq!(
        edited
            .book()
            .sources()
            .iter()
            .find(|source| source.path() == "bank.ax")
            .unwrap()
            .text(),
        edited_text
    );
}

#[test]
fn a_full_settlement_multicasts_to_distinct_bank_motions() {
    let a = bank_id("a");
    let b = bank_id("b");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-05 checking -> client (12 USD) {b} ^batch\n2026-01-06 ^batch settled\n"
    ));
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let result =
        import_statement(&snapshot, &csv(&["a", "b"]), "identified", Some("checking")).unwrap();
    assert_eq!(
        (result.added, result.duplicates, result.records.len()),
        (0, 2, 2)
    );
    assert!(result.text.is_empty());
}

#[test]
fn one_invalid_member_prevents_any_multicast_identity_from_appearing_settled() {
    let a = bank_id("a");
    let b = bank_id("b");
    for second in [
        // Parenthesized holes are rejected by the reference grammar. A known
        // incoming deferred budget with unknown outgoing consideration is valid.
        format!("2026-01-05 checking ? USD -> client (10 EUR) {b} ^batch\n"),
        "2026-01-05 checking ? USD -> client (10 EUR) ^batch\n".to_owned(),
    ] {
        let snapshot = book(&format!(
            "2026-01-05 checking -> client (12 USD) {a} ^batch\n{second}2026-01-06 ^batch settled\n"
        ));
        for id in ["a", "b"] {
            // An untracked second source intentionally has no b observation.
            if id == "b" && !second.contains(&b) {
                continue;
            }
            let error = import_statement(&snapshot, &csv(&[id]), "identified", Some("checking"))
                .err()
                .unwrap();
            assert!(format!("{error:#}").contains("manual or unsupported lifecycle"));
        }
    }
}

#[test]
fn partial_or_repeated_multicast_controls_require_group_reconciliation() {
    let a = bank_id("a");
    let b = bank_id("b");
    for controls in [
        "2026-01-06 ^batch settled 3 USD\n",
        "2026-01-06 ^batch settled\n2026-01-07 ^batch settled\n",
    ] {
        let snapshot = book(&format!(
            "2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-05 checking -> client (12 USD) {b} ^batch\n{controls}"
        ));
        for id in ["a", "b"] {
            assert!(
                import_statement(&snapshot, &csv(&[id]), "identified", Some("checking")).is_err()
            );
        }
    }
}

#[test]
fn an_invalid_multicast_cannot_hide_behind_one_valid_member_or_a_later_control() {
    let a = bank_id("a");
    let b = bank_id("b");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-05 checking -> client (12 USD) {b} ^batch\n2026-01-06 {b} settled\n2026-01-07 ^batch settled\n2026-01-08 {a} settled\n"
    ));
    for id in ["a", "b"] {
        assert!(import_statement(&snapshot, &csv(&[id]), "identified", Some("checking")).is_err());
    }
}

#[test]
fn full_multicast_uses_each_sources_own_amount_and_rejects_one_partial_member() {
    let a = bank_id("a");
    let b = bank_id("b");
    let sources = format!(
        "2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-05 checking -> client (5 USD) {b} ^batch\n"
    );
    let input = "date,amount,id,pending,memo,unit\n2026-01-06,-12,a,false,observed,USD\n2026-01-06,-5,b,false,observed,USD\n";
    let snapshot = book(&format!("{sources}2026-01-06 ^batch settled\n"));
    assert!(!snapshot.run().has_errors());
    let result = import_statement(&snapshot, input, "identified", Some("checking")).unwrap();
    assert_eq!((result.added, result.duplicates), (0, 2));
    // Twelve is full for a but exceeds b: the complete group is unsupported.
    let invalid = book(&format!("{sources}2026-01-06 ^batch settled 12 USD\n"));
    assert!(import_statement(&invalid, &csv(&["a"]), "identified", Some("checking")).is_err());
}

#[test]
fn multicast_membership_does_not_make_duplicate_bank_ownership_valid() {
    let a = bank_id("a");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-06 ^batch settled\n"
    ));
    let error = import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking"))
        .err()
        .unwrap();
    assert!(format!("{error:#}").contains("duplicate or ambiguous authored bank-code ownership"));
}

#[test]
fn a_clean_mixed_group_skips_posted_members_and_settles_only_pending_members() {
    let a = bank_id("a");
    let b = bank_id("b");
    let pending = format!("2026-01-05 checking -> client (12 USD) {a} ^batch\n");
    let posted = format!("2026-01-05 checking -> client 12 USD {b} ^batch\n");
    let inputs = [
        "date,amount,id,pending,memo,unit\n2026-01-06,-12,a,false,observed,USD\n2026-01-05,-12,b,false,observed,USD\n",
        "date,amount,id,pending,memo,unit\n2026-01-05,-12,b,false,observed,USD\n2026-01-06,-12,a,false,observed,USD\n",
    ];
    for sources in [format!("{pending}{posted}"), format!("{posted}{pending}")] {
        let snapshot = book(&format!("{sources}2026-01-06 ^batch settled\n"));
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        for input in inputs {
            let result =
                import_statement(&snapshot, input, "identified", Some("checking")).unwrap();
            assert_eq!(
                (result.added, result.duplicates, result.records.len()),
                (0, 2, 2)
            );
            assert!(result.text.is_empty());
        }
    }
}

#[test]
fn known_untracked_posted_members_do_not_invalidate_an_eligible_pending_target() {
    let a = bank_id("a");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-05 checking -> client 5 USD ^batch\n2026-01-06 ^batch settled\n"
    ));
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let result = import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking")).unwrap();
    assert_eq!((result.added, result.duplicates), (0, 1));
}

#[test]
fn a_posted_only_group_does_not_turn_an_inapplicable_control_into_a_duplicate() {
    let a = bank_id("a");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client 12 USD {a} ^batch\n2026-01-06 ^batch settled\n"
    ));
    let input = "date,amount,id,pending,memo,unit\n2026-01-05,-12,a,false,observed,USD\n";
    let error = import_statement(&snapshot, input, "identified", Some("checking"))
        .err()
        .unwrap();
    assert!(format!("{error:#}").contains("manual or unsupported lifecycle"));
}

#[test]
fn an_unresolved_posted_member_is_not_a_known_neutral_group_member() {
    let a = bank_id("a");
    let snapshot = book(&format!(
        "2026-01-05 checking -> client (12 USD) {a} ^batch\n2026-01-05 checking -> client ? USD ^batch\n2026-01-06 ^batch settled\n"
    ));
    assert!(import_statement(&snapshot, &csv(&["a"]), "identified", Some("checking")).is_err());
}
