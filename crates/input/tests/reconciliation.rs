use axiom_input::import_statement;
use axiom_kernel::{Money, Snapshot, Source};
const BASE: &str = "account checking : bank\naccount savings : bank\nentity client\nopening 2026-01-01\n  checking 100 USD\n  savings 100 USD\nformat observed\n  date date\n  amount amount\n  id id\n  pending pending\n  memo memo\n  currency unit\n  account account\n  party party\n";
const HEADER: &str = "date,amount,id,pending,memo,unit,account,party\n";
fn book(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{BASE}{source}"))],
        "2026-01-31".parse().unwrap(),
    )
}
fn input(rows: &str) -> String {
    format!("{HEADER}{rows}")
}
fn preview(snapshot: &Snapshot, rows: &str) -> axiom_input::Import {
    import_statement(snapshot, &input(rows), "observed", None).unwrap()
}
fn clean(snapshot: &Snapshot) {
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
}
fn amount(snapshot: &Snapshot, account: &str) -> Money {
    snapshot.run().balance(
        snapshot.book().names().get(account).unwrap(),
        snapshot.book().base(),
        snapshot.at(),
    )
}
#[test]
fn native_payments_reconcile_exactly_and_within_three_days_without_editing_sources() {
    let snapshot = book("2026-01-05 checking -> client 12 USD\n");
    let source = snapshot.book().sources()[0].text().to_owned();
    for day in ["2026-01-02", "2026-01-05", "2026-01-08"] {
        let result = preview(
            &snapshot,
            &format!("{day},-12,receipt,false,bank day,USD,checking,client\n"),
        );
        assert_eq!(
            (result.added, result.duplicates, result.records.len()),
            (0, 1, 1)
        );
        assert!(result.text.is_empty());
    }
    for day in ["2026-01-01", "2026-01-09"] {
        let result = preview(
            &snapshot,
            &format!("{day},-12,receipt,false,other day,USD,checking,client\n"),
        );
        assert_eq!((result.added, result.duplicates), (1, 0));
    }
    assert_eq!(snapshot.book().sources()[0].text(), source);
}
#[test]
fn exact_dates_reserve_their_motion_before_nearby_rows_in_either_input_order() {
    let snapshot = book("2026-01-02 checking -> client 4.50 USD\n");
    for rows in [
        "2026-01-03,-4.50,near,false,coffee,USD,checking,client\n2026-01-02,-4.50,exact,false,coffee,USD,checking,client\n",
        "2026-01-02,-4.50,exact,false,coffee,USD,checking,client\n2026-01-03,-4.50,near,false,coffee,USD,checking,client\n",
    ] {
        let result = preview(&snapshot, rows);
        assert_eq!((result.added, result.duplicates), (1, 1));
        assert!(
            result.text.starts_with("2026-01-03 checking"),
            "{}",
            result.text
        );
    }
}
#[test]
fn native_sides_are_consumed_once_and_repeated_bank_ids_do_not_consume_another_coffee() {
    let snapshot =
        book("2026-01-05 checking -> client 4.50 USD\n2026-01-05 checking -> client 4.50 USD\n");
    let rows = "2026-01-05,-4.50,a,false,coffee,USD,checking,client\n2026-01-05,-4.50,a,false,enriched,USD,checking,client\n2026-01-05,-4.50,b,false,coffee,USD,checking,client\n2026-01-05,-4.50,c,false,coffee,USD,checking,client\n";
    let result = preview(&snapshot, rows);
    assert_eq!(
        (result.added, result.duplicates, result.records.len()),
        (1, 3, 4)
    );
    let after = snapshot.preview("import.ax", &result.text);
    clean(&after);
    assert_eq!(amount(&after, "checking"), Money::new(865, 1));
    let again = preview(&after, rows);
    assert_eq!((again.added, again.duplicates), (0, 4));
}
#[test]
fn matching_keeps_account_direction_and_unit_distinct() {
    let snapshot = book("2026-01-05 checking -> client 12 USD\n");
    for rows in [
        "2026-01-05,12,a,false,receipt,USD,checking,client\n",
        "2026-01-05,-12,a,false,receipt,USD,savings,client\n",
        "2026-01-05,-12,a,false,receipt,EUR,checking,client\n",
    ] {
        let result = preview(&snapshot, rows);
        assert_eq!((result.added, result.duplicates), (1, 0));
    }
}
#[test]
fn a_native_coded_pending_payment_settles_once_and_reimports_as_written() {
    let snapshot = book("2026-01-05 checking -> client (12 USD) ^receipt\n");
    let rows = "2026-01-06,-12,a,false,cleared,USD,checking,client\n";
    let result = preview(&snapshot, rows);
    assert_eq!(result.text, "2026-01-06 ^receipt settled\n");
    let after = snapshot.preview("import.ax", &result.text);
    clean(&after);
    assert_eq!(amount(&after, "checking"), Money::from(88));
    let again = preview(&after, rows);
    assert_eq!((again.added, again.duplicates), (0, 1));
}
#[test]
fn unsafe_native_pending_controls_and_partial_receipts_require_reconciliation() {
    for source in [
        "2026-01-05 checking -> client (12 USD)\n",
        "2026-01-05 checking -> client (12 USD) ^batch\n2026-01-05 checking -> client (12 USD) ^batch\n",
    ] {
        let snapshot = book(source);
        let error = import_statement(
            &snapshot,
            &input("2026-01-06,-12,a,false,cleared,USD,checking,client\n"),
            "observed",
            None,
        )
        .err()
        .unwrap();
        assert!(format!("{error:#}").contains("settlement code unique"));
    }
    let snapshot = book(
        "2026-01-05 checking -> client (12 USD) ^receipt\n2026-01-06 ^receipt settled 3 USD\n",
    );
    for amount in [-3, -9, -12] {
        assert!(
            import_statement(
                &snapshot,
                &input(&format!(
                    "2026-01-07,{amount},a,false,partial,USD,checking,client\n"
                )),
                "observed",
                None
            )
            .is_err()
        );
    }
}
#[test]
fn both_account_observations_coalesce_with_both_bank_ids_in_either_order() {
    for rows in [
        "2026-01-05,-12,out,false,withdrawal,USD,checking,savings\n2026-01-05,12,in,false,deposit,USD,savings,checking\n",
        "2026-01-05,12,in,false,deposit,USD,savings,checking\n2026-01-05,-12,out,false,withdrawal,USD,checking,savings\n",
    ] {
        let snapshot = book("");
        let result = preview(&snapshot, rows);
        assert_eq!(
            (result.added, result.duplicates, result.records.len()),
            (1, 1, 2)
        );
        assert_eq!(result.text.lines().count(), 1);
        assert_eq!(result.text.matches("^bank/").count(), 2);
        let after = snapshot.preview("import.ax", &result.text);
        clean(&after);
        assert_eq!(
            (amount(&after, "checking"), amount(&after, "savings")),
            (Money::from(88), Money::from(112))
        );
        let again = preview(&after, rows);
        assert_eq!((again.added, again.duplicates), (0, 2));
    }
}
#[test]
fn equal_transfers_keep_their_cardinality_and_different_posted_days_are_explicit() {
    let snapshot = book("");
    let rows = "2026-01-05,-12,out1,false,withdrawal,USD,checking,savings\n2026-01-05,-12,out2,false,withdrawal,USD,checking,savings\n2026-01-05,12,in1,false,deposit,USD,savings,checking\n2026-01-05,12,in2,false,deposit,USD,savings,checking\n";
    let result = preview(&snapshot, rows);
    assert_eq!((result.added, result.duplicates), (2, 2));
    assert_eq!(result.text.matches("^bank/").count(), 4);
    let after = snapshot.preview("import.ax", &result.text);
    clean(&after);
    assert_eq!(amount(&after, "checking"), Money::from(76));
    let error=import_statement(&snapshot,&input("2026-01-05,-12,out,false,withdrawal,USD,checking,savings\n2026-01-06,12,in,false,deposit,USD,savings,checking\n"),"observed",None).err().unwrap();
    assert!(format!("{error:#}").contains("different bank dates"));
}
#[test]
fn pending_and_posted_transfer_observations_share_one_lifecycle_in_either_order() {
    for rows in [
        "2026-01-05,-12,out,true,authorized,USD,checking,savings\n2026-01-06,12,in,false,cleared,USD,savings,checking\n",
        "2026-01-06,12,in,false,cleared,USD,savings,checking\n2026-01-05,-12,out,true,authorized,USD,checking,savings\n",
    ] {
        let snapshot = book("");
        let result = preview(&snapshot, rows);
        assert_eq!(
            result.text.matches("^bank/").count(),
            if result.text.contains(" settled ") {
                3
            } else {
                2
            }
        );
        let after = snapshot.preview("import.ax", &result.text);
        clean(&after);
        assert_eq!(
            (amount(&after, "checking"), amount(&after, "savings")),
            (Money::from(88), Money::from(112))
        );
        let again = preview(&after, rows);
        assert_eq!((again.added, again.duplicates), (0, 2));
    }
}
#[test]
fn a_matched_native_id_keeps_its_own_bank_day_and_rejects_changed_money() {
    let snapshot = book("2026-01-05 checking -> client 12 USD\n");
    let result = preview(
        &snapshot,
        "2026-01-06,-12,a,false,bank,USD,checking,client\n2026-01-06,-12,a,false,enriched,USD,checking,client\n",
    );
    assert_eq!((result.added, result.duplicates), (0, 2));
    for second in [
        "2026-01-06,-13,a,false,changed,USD,checking,client\n",
        "2026-01-07,-12,a,false,changed,USD,checking,client\n",
    ] {
        assert!(
            import_statement(
                &snapshot,
                &input(&format!(
                    "2026-01-06,-12,a,false,bank,USD,checking,client\n{second}"
                )),
                "observed",
                None
            )
            .is_err()
        );
    }
}
#[test]
fn unknown_authored_money_remains_unreconciled_and_explicit_zero_is_retained() {
    let snapshot = book("2026-01-05 checking -> client ? USD\n2026-01-06 checking = 88 USD\n");
    clean(&snapshot);
    assert!(
        import_statement(
            &snapshot,
            &input("2026-01-05,-12,a,false,receipt,USD,checking,client\n"),
            "observed",
            None
        )
        .is_err()
    );
    assert!(snapshot.book().sources()[0].text().contains("? USD"));
    let zero = preview(
        &book(""),
        "2026-01-05,0,zero,false,zero,USD,checking,client\n",
    );
    assert_eq!(
        (
            zero.added,
            zero.duplicates,
            zero.records.get(0).unwrap().amount
        ),
        (1, 0, Money::ZERO)
    );
}

#[test]
fn nearest_date_ties_choose_the_earlier_day_then_the_earlier_written_source() {
    let snapshot = book(
        "2026-01-02 checking -> client (12 USD) ^early\n2026-01-06 checking -> client (12 USD) ^late\n",
    );
    let result = preview(
        &snapshot,
        "2026-01-04,-12,a,false,bank,USD,checking,client\n",
    );
    assert_eq!(result.text, "2026-01-04 ^early settled\n");
    let snapshot = book(
        "2026-01-05 checking -> client (12 USD) ^first\n2026-01-05 checking -> client (12 USD) ^second ^bank/000000000000000000000001\n",
    );
    let result = preview(
        &snapshot,
        "2026-01-06,-12,a,false,bank,USD,checking,client\n",
    );
    assert_eq!(result.text, "2026-01-06 ^first settled\n");
}

#[test]
fn explicitly_authored_transfers_reconcile_different_bank_days_without_losing_observations() {
    let snapshot = book("2026-01-05 checking -> savings 12 USD\n");
    let result = preview(
        &snapshot,
        "2026-01-05,-12,out,false,withdrawal,USD,checking,savings\n2026-01-06,12,in,false,deposit,USD,savings,checking\n",
    );
    assert_eq!(
        (result.added, result.duplicates, result.records.len()),
        (0, 2, 2)
    );
    assert!(result.text.is_empty());
}

#[test]
fn uncoded_occurrence_hashes_keep_original_input_order_after_native_matching() {
    let snapshot = book("2026-01-05 checking -> client 4.50 USD\n");
    let rows = "2026-01-05,-4.50,,false,coffee,USD,checking,client\n2026-01-05,-4.50,,false,coffee,USD,checking,client\n";
    let result = preview(&snapshot, rows);
    assert_eq!((result.added, result.duplicates), (1, 1));
    let after = snapshot.preview("import.ax", &result.text);
    let again = preview(&after, rows);
    assert_eq!((again.added, again.duplicates), (0, 2));
}

#[test]
fn a_partial_motions_known_side_requires_reconciliation_instead_of_a_duplicate_payment() {
    for (source, amount, unit, account) in [
        (
            "2026-01-05 checking 12 USD -> savings ? EUR\n",
            "-12",
            "USD",
            "checking",
        ),
        (
            "2026-01-05 checking ? USD -> savings 10 EUR\n",
            "10",
            "EUR",
            "savings",
        ),
    ] {
        let snapshot = book(source);
        let error = import_statement(
            &snapshot,
            &input(&format!(
                "2026-01-05,{amount},known,false,observed,{unit},{account},client\n"
            )),
            "observed",
            None,
        )
        .err()
        .expect("a known partial side is not another payment");
        assert!(
            format!("{error:#}").contains("reconcile it explicitly"),
            "{error:#}"
        );
    }
}
