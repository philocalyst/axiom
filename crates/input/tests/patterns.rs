use axiom_input::{
    import_statement,
    recognize::{Recognizer, Scratch},
};
use axiom_kernel::{Snapshot, Source};
const BASE: &str = "base USD\naccount checking : bank\naccount savings : bank\nentity client\n2026-01-01 EUR = 1 USD\nopening 2026-01-01\n  checking 100 USD\n  checking 100 EUR\nformat observed\n  date 1 \"YYYY-MM-DD\"\n  amount 2\n  party 3\n  memo 4\n  id 5\n  pending 6\n  currency 7\n";
fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{BASE}{source}"))],
        "2026-01-31".parse().unwrap(),
    )
}
fn preview(s: &Snapshot, rows: &str) -> anyhow::Result<axiom_input::Import> {
    import_statement(s, rows, "observed", Some("checking"))
}
fn row(memo: &str) -> String {
    format!("2026-01-05,-12,,{memo},a,,USD\n")
}
#[test]
fn literals_names_unicode_and_specificity_have_the_reference_meaning() {
    for (rules, memo, party) in [
        (
            "entity vendor\n  known-as \"ACME PAY\"\n",
            "aCMe PAY 123",
            "vendor",
        ),
        (
            "entity vendor\n  known-as (\"a\" / \"ab\") \"c\"\n",
            "abc",
            "?",
        ),
        (
            "entity vendor\n  known-as (\"ab\" / \"a\") \"c\"\n",
            "abc",
            "vendor",
        ),
        ("entity vendor\n  known-as \"a\"+ \"a\"\n", "aaa", "?"),
        (
            "entity vendor\n  known-as \"店\" letter+ digit any\n",
            "店Éé2🙂",
            "vendor",
        ),
        ("entity vendor\n  known-as \"é\"\n", "É", "?"),
        (
            "entity broad\n  known-as \"PAY\" rest\nentity narrow\n  known-as \"PAYROLL\"\n",
            "PAYROLL 123",
            "narrow",
        ),
        (
            "entity organization/coffee-shop\n",
            "COFFEE SHOP",
            "organization/coffee-shop",
        ),
        ("entity shop\n", "workshop", "?"),
    ] {
        let s = snapshot(rules);
        let p = preview(&s, &row(memo)).unwrap();
        assert!(
            p.text.contains(&format!("-> {party} ")),
            "{rules} {memo}:{}",
            p.text
        );
    }
}
#[test]
fn index_prefix_cover_never_executes_a_program_twice_at_one_start() {
    let s = snapshot("entity vendor\n  known-as (\"PAYROLL\" / \"PAY\") code:digit+\n");
    let r = Recognizer::new(s.book()).unwrap();
    let reading = r.read("PAYROLL456 PAY123", &mut Scratch::default());
    assert_eq!(reading.codes, [7..10, 14..17]);
}
#[test]
fn repeated_code_scans_retain_order_and_zero_progress_terminates() {
    let s = snapshot("code invoice-* on checking\n  known-as code:(\"INV-\" digit+)\n");
    let r = Recognizer::new(s.book()).unwrap();
    let reading = r.read("INV-1 then INV-22", &mut Scratch::default());
    assert_eq!(reading.codes, [0..5, 11..17]);
    let s = snapshot("code anything\n  known-as code:start*\n");
    let r = Recognizer::new(s.book()).unwrap();
    assert_eq!(r.read("é", &mut Scratch::default()).codes, [0..0, 2..2]);
}
#[test]
fn intermediary_payee_and_structured_precedence_share_the_same_reader() {
    let s = snapshot(
        "entity intermediary\n  known-as \"PAYPAL \" payee:rest\nentity vendor\n  known-as \"COFFEE\"\n",
    );
    let p = preview(&s, &row("PAYPAL COFFEE")).unwrap();
    assert!(p.text.contains("-> vendor "));
    assert!(p.text.contains(" via intermediary"));
    let p = preview(&s, "2026-01-05,-12,client,PAYPAL COFFEE,a,,USD\n").unwrap();
    assert!(p.text.contains("-> client "));
    assert!(p.text.contains(" via vendor"));
}
#[test]
fn memo_ties_are_suppressed_by_native_money_or_a_structured_party_only() {
    let source = "entity first\n  known-as \"ACME\"\nentity second\n  known-as \"ACME\"\n";
    let s = snapshot(source);
    assert!(
        preview(&s, &row("ACME"))
            .err()
            .unwrap()
            .to_string()
            .contains("ambiguous")
    );
    let p = preview(&s, "2026-01-05,-12,client,ACME,a,,USD\n").unwrap();
    assert!(p.text.contains("-> client "));
    let s = snapshot(&format!("{source}2026-01-05 checking -> client 12 USD\n"));
    assert_eq!(preview(&s, &row("ACME")).unwrap().duplicates, 1);
    let s = snapshot("entity first\n  known-as \"ACME\"\nentity second\n  known-as \"ACME\"\n");
    assert!(preview(&s, "2026-01-05,-12,ACME,client,a,,USD\n").is_err());
}
#[test]
fn amount_and_date_are_adopted_before_native_matching_and_identity_hashing() {
    let s = snapshot(
        "entity vendor\n  known-as \"AMT \" amount:(digit+ \".\" digit+) \" DAY \" date:(digit+ \"-\" digit+ \"-\" digit+)\n2026-01-05 checking -> client 12 USD\n",
    );
    let p = preview(&s, "2026-01-10,-99,,AMT 12.00 DAY 2026-01-05,a,,USD\n").unwrap();
    assert_eq!((p.added, p.duplicates), (0, 1));
    assert_eq!(p.records.get(0).unwrap().amount.to_string(), "-12.00");
    assert_eq!(p.records.get(0).unwrap().date.to_string(), "2026-01-05");
    let s = snapshot("entity vendor\n  known-as \"AMT \" amount:rest\n");
    for memo in ["AMT abc", "AMT 0", "AMT 12.001"] {
        assert!(preview(&s, &row(memo)).is_err());
    }
}
const ORIGINAL: &str = "entity vendor\n  known-as \"ORIG \" original:(letter+ space digit+)\n";
#[test]
fn original_money_is_typed_and_matches_an_authored_motion_without_changing_it() {
    let s = snapshot(&format!("{ORIGINAL}2026-01-05 checking -> client 11 EUR\n"));
    let p = preview(&s, &row("ORIG EUR 11")).unwrap();
    assert_eq!((p.added, p.duplicates), (0, 1));
    let o = p.records.get(0).unwrap().original.unwrap();
    assert_eq!(o.unit, "EUR");
    assert_eq!(o.amount.to_string(), "-11");
    assert!(s.book().sources()[0].text().contains("client 11 EUR"));
}
#[test]
fn original_exact_beats_primary_near_but_primary_near_beats_original_nearer() {
    for (primary, original, target) in [
        ("2026-01-04", "2026-01-05", "original"),
        ("2026-01-02", "2026-01-04", "primary"),
    ] {
        let s = snapshot(&format!(
            "{ORIGINAL}{primary} checking -> client (12 USD) ^primary\n{original} checking -> client (11 EUR) ^original\n"
        ));
        let p = preview(&s, &row("ORIG EUR 11")).unwrap();
        assert_eq!(p.text, format!("2026-01-05 ^{target} settled\n"));
        let after = s.preview("import.ax", &p.text);
        assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
    }
}
#[test]
fn original_links_reject_changed_primary_or_explicit_original_and_allow_missing_optional_original()
{
    let s = snapshot(&format!("{ORIGINAL}2026-01-05 checking -> client 11 EUR\n"));
    let first = row("ORIG EUR 11");
    for changed in [
        "2026-01-05,-13,,ORIG EUR 11,a,,USD\n",
        "2026-01-05,-12,,ORIG EUR 10,a,,USD\n",
        "2026-01-05,-12,,ORIG GBP 11,a,,USD\n",
        "2026-01-05,-12,,ORIG EUR 11,a,,EUR\n",
    ] {
        assert!(
            preview(&s, &format!("{first}{changed}")).is_err(),
            "{changed}"
        );
        assert!(s.book().sources()[0].text().contains("client 11 EUR"));
    }
    let p = preview(&s, &format!("{first}2026-01-05,-12,,enriched,a,,USD\n")).unwrap();
    assert_eq!((p.added, p.duplicates), (0, 2));
}
#[test]
fn malformed_original_or_date_captures_do_not_propose_any_source() {
    for (rule, memo) in [
        ("original:rest", "ORIG EUR abc"),
        ("original:rest", "ORIG ZZZ 11"),
        ("original:rest", "ORIG EUR 11.001"),
        ("date:rest", "ORIG 2026-02-30"),
    ] {
        let s = snapshot(&format!("entity vendor\n  known-as \"ORIG \" {rule}\n"));
        assert!(preview(&s, &row(memo)).is_err());
    }
}
#[test]
fn code_captures_use_existing_run_claims_and_keep_all_applicable_codes() {
    let s = snapshot(
        "code invoice-* on checking\n  known-as code:(\"invoice-\" digit+)\n2026-01-02 client owes me 24 USD ^invoice-1\n2026-01-02 client owes me 24 USD ^invoice-2\n",
    );
    let p = preview(&s, "2026-01-05,24,,invoice-1 invoice-2,a,,USD\n").unwrap();
    assert!(p.text.contains("<- client "), "{}", p.text);
    assert!(p.text.contains(" ^invoice-1 ^invoice-2"));
}

#[test]
fn later_optional_original_evidence_links_the_same_bank_identity_without_double_posting() {
    let s = snapshot(&format!("{ORIGINAL}2026-01-05 checking -> client 11 EUR\n"));
    let rows = "2026-01-05,-12,,enriched,a,,USD\n2026-01-05,-12,,ORIG EUR 11,a,,USD\n";
    let result = preview(&s, rows).unwrap();
    assert_eq!((result.added, result.duplicates), (0, 2));
    assert!(result.text.is_empty());
    let changed = rows.replace("2026-01-05,-12,,enriched", "2026-01-05,-13,,enriched");
    assert!(preview(&s, &changed).is_err());
}

#[test]
fn captured_default_dates_accept_exact_compact_days_and_reject_datetimes() {
    let s = snapshot(
        "entity vendor\n  known-as \"DAY \" date:rest\nformat plain\n  date 1\n  amount 2\n  memo 3\n2026-01-05 checking -> client 12 USD\n",
    );
    let good = axiom_input::import_statement(
        &s,
        "2026-01-10,-12,DAY 20260105\n",
        "plain",
        Some("checking"),
    )
    .unwrap();
    assert_eq!((good.added, good.duplicates), (0, 1));
    assert!(
        axiom_input::import_statement(
            &s,
            "2026-01-10,-12,DAY 2026-01-05T12:00\n",
            "plain",
            Some("checking")
        )
        .is_err()
    );
}
#[test]
fn structured_claim_codes_ignore_ascii_case_without_inventing_a_prefix() {
    let s = snapshot(
        "entity vendor\n2026-01-02 client owes me 12 USD ^invoice-1\nformat coded\n  date 1\n  amount 2\n  party 3\n  code 4\n",
    );
    let p = axiom_input::import_statement(
        &s,
        "2026-01-05,12,vendor,^INVOICE-1\n",
        "coded",
        Some("checking"),
    )
    .unwrap();
    assert!(p.text.contains("<- client "), "{}", p.text);
    assert_eq!(p.text.matches(" ^invoice-1").count(), 1);
    let p =
        axiom_input::import_statement(&s, "2026-01-05,12,vendor,1\n", "coded", Some("checking"))
            .unwrap();
    assert!(p.text.contains("<- vendor "));
    assert!(!p.text.contains("^invoice-1"));
}

#[test]
fn equal_owner_specificity_preserves_short_prefix_search_order_for_monetary_captures() {
    for lines in [
        "  known-as \"PAY1\" amount:digit+\n  known-as \"PAY\" amount:(\"1\" digit+)\n",
        "  known-as \"PAY\" amount:(\"1\" digit+)\n  known-as \"PAY1\" amount:digit+\n",
    ] {
        let s = snapshot(&format!("entity vendor\n{lines}"));
        let p = preview(&s, &row("PAY123")).unwrap();
        assert_eq!(p.records.get(0).unwrap().amount.to_string(), "-123");
    }
}

#[test]
fn explicit_zero_keeps_its_existing_structured_counterparty_and_does_not_make_a_tie_fatal() {
    let s = snapshot("entity first\n  known-as \"ACME\"\nentity second\n  known-as \"ACME\"\n");
    let p = preview(&s, "2026-01-05,0,client,ACME,a,,USD\n").unwrap();
    assert!(p.text.contains("<- client 0 USD"));
    let p = preview(&s, "2026-01-05,0,,ACME,a,,USD\n").unwrap();
    assert_eq!((p.added, p.duplicates), (1, 0));
}

#[test]
fn externally_compiled_adapters_carry_their_capture_date_layout_into_the_pure_preview() {
    let s = snapshot(
        "entity vendor\n  known-as \"DAY \" date:rest\n2026-01-05 checking -> client 12 USD\n",
    );
    let fields = std::collections::BTreeMap::from([
        ("date".to_owned(), "1 \"DD/MM/YYYY\"".to_owned()),
        ("amount".to_owned(), "2".to_owned()),
        ("memo".to_owned(), "3".to_owned()),
    ]);
    let format = axiom_input::StatementFormat::compile("external", &fields).unwrap();
    let statement = axiom_input::read_statement("10/01/2026,-12,DAY 05/01/2026\n", &format)
        .unwrap()
        .into_owned();
    drop(format);
    let result = axiom_input::preview_statements(&s, [statement], Some("checking")).unwrap();
    assert_eq!((result.added, result.duplicates), (0, 1));
    assert_eq!(
        result.records.get(0).unwrap().date.to_string(),
        "2026-01-05"
    );
}

#[test]
fn the_root_owner_is_not_a_memo_counterparty_even_with_an_explicit_known_as() {
    let s = snapshot("entity me : person\n  known-as \"SELF\"\n");
    let reader = Recognizer::new(s.book()).unwrap();
    assert_eq!(
        reader
            .read("SELF", &mut Scratch::default())
            .who
            .unwrap()
            .who,
        None
    );
}

#[test]
fn captured_dates_keep_literal_percent_and_explicit_native_layouts_after_format_drop() {
    for (layout, bank_date, captured) in [
        ("%YYYY%MM%DD%", "%2026%01%10%", "%2026%01%05%"),
        ("YYYY🦀MM、DD", "2026🦀01、10", "2026🦀01、05"),
        ("strptime:%Y-%j", "2026-010", "2026-005"),
        ("M/D/YY", "1/10/26", "1/5/26"),
        ("YY%M%D", "26%1%10", "26%1%5"),
    ] {
        let s = snapshot(
            "entity vendor\n  known-as \"DAY \" date:rest\n2026-01-05 checking -> client 12 USD\n",
        );
        let fields = std::collections::BTreeMap::from([
            (
                "date".into(),
                format!("1 {}", serde_json::to_string(layout).unwrap()),
            ),
            ("amount".into(), "2".into()),
            ("memo".into(), "3".into()),
        ]);
        let format = axiom_input::StatementFormat::compile("external", &fields).unwrap();
        let csv = format!("{bank_date},-12,DAY {captured}\n");
        let statement = axiom_input::read_statement(&csv, &format)
            .unwrap()
            .into_owned();
        drop(format);
        let imported = axiom_input::preview_statements(&s, [statement], Some("checking")).unwrap();
        assert_eq!((imported.added, imported.duplicates), (0, 1), "{layout}");
        assert_eq!(
            imported.records.get(0).unwrap().date.to_string(),
            "2026-01-05"
        );
    }
}

#[test]
fn an_implicit_compact_capture_does_not_suggest_an_authored_date_layout() {
    let s = snapshot(
        "entity vendor\n  known-as \"DAY \" date:rest\nformat plain\n  date 1\n  amount 2\n  memo 3\n",
    );
    let format = axiom_input::StatementFormat::named(&s, "plain").unwrap();
    let statement = axiom_input::read_statement("2026-01-10,-12,DAY 20261903\n", &format).unwrap();
    let message = format!(
        "{:#}",
        axiom_input::preview_statements(&s, [statement], Some("checking"))
            .err()
            .expect("the invalid captured day must fail")
    );
    assert!(message.contains("invalid captured day"), "{message}");
    assert!(!message.contains("alternative layout"), "{message}");
}
