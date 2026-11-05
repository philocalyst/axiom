use axiom::sync::{self, StatementFormat, read_statement};
use axiom_kernel::{Mode, Snapshot, Source};
use std::borrow::Cow;
const SGML: &str = include_str!("fixtures/statements/bank.ofx");
const XML: &str = include_str!("fixtures/statements/bank.xml");
const CAMT: &str = include_str!("fixtures/statements/camt053.xml");
fn book(extra: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!("account checking : bank\nentity client\ncommodity EUR\n{extra}"),
        )],
        "2026-01-31".parse().unwrap(),
    )
}
#[test]
fn ofx_one_and_two_have_identical_typed_records_and_journal() {
    let book = book("");
    let format = StatementFormat::named(&book, "ofx").unwrap();
    let old = read_statement(SGML, &format).unwrap();
    let new = read_statement(XML, &format).unwrap();
    assert_eq!(
        serde_json::to_value(&old).unwrap(),
        serde_json::to_value(&new).unwrap()
    );
    assert_eq!(old.account.as_deref(), Some("000123"));
    assert_eq!(old.unit.as_deref(), Some("USD"));
    assert_eq!(old.records.get(0).unwrap().memo, "B & C Lunch & tea");
    assert_eq!(old.records.get(0).unwrap().amount.to_string(), "-84.20");
    assert!(matches!(
        old.records.get(0).unwrap().id,
        Some(Cow::Borrowed("20260105-001"))
    ));
    let imported = sync::import_statement(&book, SGML, "ofx", Some("checking")).unwrap();
    assert_eq!(imported.added, 2);
    assert!(imported.text.contains("checking -> ? 84.20 USD"));
    let next = book.preview("bank.ax", &imported.text);
    assert_eq!(
        sync::import_statement(&next, XML, "ofx", Some("checking"))
            .unwrap()
            .duplicates,
        2
    );
}
#[test]
fn namespaced_camt_keeps_attribute_currency_sign_and_split_text() {
    let book = book("");
    let format = StatementFormat::named(&book, "camt053").unwrap();
    let statement = read_statement(CAMT, &format).unwrap();
    let record = &statement.records.get(0).unwrap();
    assert_eq!(statement.account.as_deref(), Some("DE89370400440532013000"));
    assert_eq!(record.amount.to_string(), "-12.34");
    assert_eq!(record.unit.as_deref(), Some("EUR"));
    assert_eq!(record.memo, "Card & cafe Invoice <2026> 1");
    assert_eq!(record.party.as_deref(), Some("B & C"));
    assert!(!record.pending);
    let imported = sync::import_statement(&book, CAMT, "camt053", Some("checking")).unwrap();
    assert!(imported.text.contains("12.34 EUR"));
    assert_eq!(
        imported.records.get(0).unwrap().id.as_deref(),
        Some("bank-1")
    );
}
#[test]
fn declarations_compile_inline_layouts_and_read_globs_once_for_a_batch() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("imports")).unwrap();
    std::fs::write(
        dir.path().join("imports/a.csv"),
        "Date,Debit,Credit,Memo,Ref\n01/05/2026,\"1,234.56\",,Rent,a\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("imports/b.csv"),
        "Date,Debit,Credit,Memo,Ref\n01/05/2026,\"1,234.56\",,Rent,a\n01/06/2026,,25.00,Client,b\n",
    )
    .unwrap();
    let book = book(
        "sync checking\n  read \"imports/*.csv\"\n  format csv\n    date \"Date\" \"MM/DD/YYYY\"\n    debit \"Debit\"\n    credit \"Credit\"\n    memo \"Memo\"\n    id \"Ref\"\n",
    );
    let imported = sync::import_source(&book, dir.path(), "checking", None).unwrap();
    assert_eq!((imported.added, imported.duplicates), (2, 1));
    assert_eq!(imported.records.len(), 3);
    assert!(imported.text.contains("1234.56 USD"));
}
#[test]
fn declared_tag_paths_share_the_normalizer_and_preserve_optional_facts() {
    let book = book(
        "format custom\n  records payment\n  date when \"DD/MM/YYYY\"\n  amount net flipped\n  memo title, note\n  balance closing\n  party merchant\n  pending status waiting\n  fee fee\n  category category\n  route account\n",
    );
    let text = "<statement><payment><when>05/01/2026</when><net>12.50</net><title>A</title><note>B</note><closing>87.50</closing><merchant>Client</merchant><status>waiting</status><fee>0.10</fee><category>food</category><account>checking</account></payment></statement>";
    let imported = sync::import_statement(&book, text, "custom", None).unwrap();
    assert_eq!(
        imported
            .records
            .get(0)
            .unwrap()
            .balance
            .unwrap()
            .to_string(),
        "87.50"
    );
    assert_eq!(
        imported.records.get(0).unwrap().fee.unwrap().to_string(),
        "0.10"
    );
    assert_eq!(
        imported.records.get(0).unwrap().category.as_deref(),
        Some("food")
    );
    assert!(imported.text.contains("checking -> client (12.40 USD)"));
    assert_eq!(
        book.preview("bank.ax", &imported.text).book().events()[0].mode,
        Mode::Pending
    );
}
#[test]
fn malformed_untrusted_or_truncated_statements_never_yield_partial_imports() {
    let book = book("");
    let format = StatementFormat::named(&book, "ofx").unwrap();
    for text in [
        XML.replace("</STMTTRN>", ""),
        XML.replace("</OFX>", ""),
        XML.replace("</NAME>", "</name>"),
        XML.replace("&amp;", "&mystery;"),
        XML.replace("&amp;", "&#xD800;"),
        XML.replace("-84.20", "-84.201"),
        XML.replace("20260106</DTPOSTED>", "20260230</DTPOSTED>"),
        format!("<!DOCTYPE OFX [<!ENTITY e SYSTEM 'file:///etc/passwd'>]>{XML}"),
        SGML.replace("</STMTTRN>", ""),
        SGML.replace("</OFX>", ""),
        SGML.replace("<MEMO>", "<MEMO"),
        XML.replace("000123</ACCTID>", "000123</ACCTID><ACCTID>other</ACCTID>"),
    ] {
        assert!(
            sync::import_statement(&book, &text, "ofx", Some("checking")).is_err(),
            "accepted {text}"
        );
    }
    assert!(
        read_statement("<OFX/>", &format)
            .unwrap()
            .records
            .is_empty()
    );
    assert!(read_statement("", &format).is_err());
}
#[test]
fn pending_identity_settles_once_when_the_posted_observation_arrives() {
    let book = book("format bankcsv\n  date date\n  amount amount\n  id id\n  pending pending\n");
    let pending = "date,amount,id,pending\n2026-01-05,-12.00,a,true\n";
    let posted = "date,amount,id,pending\n2026-01-06,-12.00,a,false\n";
    let imported = sync::import_statement(&book, pending, "bankcsv", Some("checking")).unwrap();
    let next = book.preview("bank.ax", &imported.text);
    let settled = sync::import_statement(&next, posted, "bankcsv", Some("checking")).unwrap();
    assert_eq!(settled.added, 1);
    assert!(settled.text.contains(" settled 12.00 USD"));
    let next = next.preview("posted.ax", &settled.text);
    assert!(!next.run().has_errors(), "{:?}", next.run().diagnostics);
    assert_eq!(
        sync::import_statement(&next, posted, "bankcsv", Some("checking"))
            .unwrap()
            .duplicates,
        1
    );
    assert!(
        sync::import_statement(
            &book.preview("bank.ax", &imported.text),
            &posted.replace("12.00", "15.00"),
            "bankcsv",
            Some("checking")
        )
        .is_err()
    );
}
#[test]
fn decimals_are_exact_and_bad_grouping_or_hidden_precision_is_rejected() {
    let book = book("");
    for amount in [
        "12,50",
        "1,23.00",
        "0.001",
        "1e3",
        "NaN",
        "9007199254740993.001",
        "(-12)",
        "-$-12",
    ] {
        let csv = format!("date,payee,amount,account\n2026-01-05,Unknown,\"{amount}\",checking\n");
        assert!(
            sync::import_csv(&book, csv.as_bytes()).is_err(),
            "accepted {amount}"
        );
    }
    let csv = "date,payee,amount,account\n2026-01-05,Unknown,9007199254740993.01,checking\n";
    let imported = sync::import_csv(&book, csv.as_bytes()).unwrap();
    assert!(imported.text.contains("9007199254740993.01 USD"));
    assert!(imported.text.contains("<- ?"));
}

#[test]
fn native_cli_previews_writes_and_reimports_the_same_declared_source() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("book.ax"),
        "account checking : bank\nsync checking\n  read \"*.ofx\"\n  format ofx\n",
    )
    .unwrap();
    std::fs::write(dir.path().join("bank.ofx"), SGML).unwrap();
    let invoke = |write: bool| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_axiom"));
        command.arg("-C").arg(dir.path()).args([
            "--today",
            "2026-01-31",
            "--json",
            "import",
            "--source",
            "checking",
        ]);
        if write {
            command.arg("--write").arg(dir.path().join("journal.ax"));
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let preview = invoke(false);
    assert_eq!(preview["added"], 2);
    assert!(!dir.path().join("journal.ax").exists());
    assert!(
        preview["inputs"][0]["path"]
            .as_str()
            .unwrap()
            .ends_with("bank.ofx")
    );
    assert_eq!(preview["inputs"][0]["records"]["end"], 2);
    assert_eq!(invoke(true)["added"], 2);
    let written = std::fs::read_to_string(dir.path().join("journal.ax")).unwrap();
    assert_eq!(invoke(true)["duplicates"], 2);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("journal.ax")).unwrap(),
        written
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_axiom"))
        .arg("-C")
        .arg(dir.path())
        .args(["--json", "import"])
        .arg(dir.path().join("bank.ofx"))
        .args(["--account", "checking"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let inferred: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(inferred["inputs"][0]["format"], "ofx");
    assert_eq!(inferred["duplicates"], 2);
}
#[test]
fn camt_selects_the_observed_other_party_by_credit_or_debit_direction() {
    let book = book("");
    let both = CAMT.replace(
        "</c:RltdPties>",
        "<c:Dbtr><c:Nm>Client</c:Nm></c:Dbtr></c:RltdPties>",
    );
    let format = StatementFormat::named(&book, "camt053").unwrap();
    assert_eq!(
        read_statement(&both, &format)
            .unwrap()
            .records
            .get(0)
            .unwrap()
            .party
            .as_deref(),
        Some("B & C")
    );
    let credit = both.replace(">DBIT<", ">CRDT<");
    assert_eq!(
        read_statement(&credit, &format)
            .unwrap()
            .records
            .get(0)
            .unwrap()
            .party
            .as_deref(),
        Some("Client")
    );
    assert!(
        sync::import_statement(&book, &credit, "camt053", Some("checking"))
            .unwrap()
            .text
            .contains("checking <- client 12.34 EUR")
    );
}

#[test]
fn camt_date_time_and_nested_pending_choices_are_read_as_observed() {
    let book = book("");
    let text = CAMT
        .replace(
            "<c:Dt>2026-01-05</c:Dt>",
            "<c:DtTm>2026-01-05T22:13:45+02:00</c:DtTm>",
        )
        .replace("<c:Sts>BOOK</c:Sts>", "<c:Sts><c:Cd>PDNG</c:Cd></c:Sts>");
    let format = StatementFormat::named(&book, "camt053").unwrap();
    let statement = read_statement(&text, &format).unwrap();
    assert_eq!(
        statement.records.get(0).unwrap().date.to_string(),
        "2026-01-05"
    );
    assert!(statement.records.get(0).unwrap().pending);
    assert!(
        sync::import_statement(&book, &text, "camt053", Some("checking"))
            .unwrap()
            .text
            .contains("(12.34 EUR)")
    );
}

#[test]
fn multi_detail_camt_rejects_the_whole_input_without_writing_any_entry() {
    let text = include_str!("fixtures/statements/camt053-batch.xml");
    let book = book("");
    let error = sync::import_statement(&book, text, "camt053", Some("checking"))
        .err()
        .unwrap();
    assert!(error.to_string().contains("multiple TxDtls"), "{error:#}");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("book.ax"),
        "account checking : bank\nentity client\ncommodity EUR\n",
    )
    .unwrap();
    let input = dir.path().join("statement.xml");
    std::fs::write(&input, text).unwrap();
    let journal = dir.path().join("journal.ax");
    let before = "2026-01-01 checking <- client 3 EUR\n";
    std::fs::write(&journal, before).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_axiom"))
        .arg("-C")
        .arg(dir.path())
        .arg("import")
        .arg(&input)
        .args(["--account", "checking", "--write"])
        .arg(&journal)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("multiple TxDtls"));
    assert!(output.stdout.is_empty());
    assert_eq!(std::fs::read_to_string(&journal).unwrap(), before);
}
#[test]
fn quoted_numeric_headers_are_distinct_from_headerless_numeric_positions() {
    let book = book("");
    let fields = [
        ("date".into(), "\"2\"".into()),
        ("amount".into(), "\"1\"".into()),
        ("memo".into(), "\"3\", \"4\"".into()),
    ]
    .into();
    let headers = StatementFormat::compile("headers", &fields).unwrap();
    let statement = read_statement("1,2,3,4\n4.25,2026-01-05,One,Two\n", &headers).unwrap();
    assert_eq!(
        statement.records.get(0).unwrap().date.to_string(),
        "2026-01-05"
    );
    assert_eq!(statement.records.get(0).unwrap().amount.to_string(), "4.25");
    assert_eq!(statement.records.get(0).unwrap().memo, "One Two");
    let positions = StatementFormat::compile(
        "positions",
        &[("date".into(), "2".into()), ("amount".into(), "1".into())].into(),
    )
    .unwrap();
    let positional = read_statement("4.25,2026-01-05\n", &positions).unwrap();
    assert_eq!(
        positional.records.get(0).unwrap().amount,
        statement.records.get(0).unwrap().amount
    );
    assert_eq!(
        positional.records.get(0).unwrap().date,
        statement.records.get(0).unwrap().date
    );
    let signed = StatementFormat::compile(
        "signed",
        &[
            ("date".into(), "\"date\"".into()),
            ("amount".into(), "\"amount\" sign \"2\" CRDT".into()),
        ]
        .into(),
    )
    .unwrap();
    assert_eq!(
        read_statement("date,amount,2\n2026-01-05,4.25,DBIT\n", &signed)
            .unwrap()
            .records
            .get(0)
            .unwrap()
            .amount
            .to_string(),
        "-4.25"
    );
    assert!(sync::preview_statements(&book, [statement], Some("checking")).is_ok());
}
#[test]
fn amount_direction_has_one_typed_modifier_and_rejects_both_conflict_orders() {
    for amount in [
        "Amt flipped sign Direction CRDT",
        "Amt sign Direction CRDT flipped",
        "Amt flipped flipped",
        "Amt sign Direction CRDT sign Direction CRDT",
    ] {
        let fields = [
            ("date".into(), "Day".into()),
            ("amount".into(), amount.into()),
        ]
        .into();
        assert!(
            StatementFormat::compile("invalid", &fields).is_err(),
            "accepted {amount}"
        );
    }
}
#[test]
fn authored_non_memo_fields_reject_extra_selectors_or_modifiers() {
    for (field, value) in [
        ("party", "A, B"),
        ("id", "A, B"),
        ("currency", "A, B"),
        ("account", "A B"),
        ("balance", "A B"),
        ("pending", "Status PDNG Other"),
        ("amount", "A, B"),
        ("date", "A, B"),
        ("date", "A \"YYYY-MM-DD\" \"MM/DD/YYYY\""),
    ] {
        let mut fields: std::collections::BTreeMap<_, _> = [
            ("date".into(), "Day".into()),
            ("amount".into(), "Amt".into()),
        ]
        .into();
        fields.insert(field.into(), value.into());
        assert!(
            StatementFormat::compile("invalid", &fields).is_err(),
            "accepted {field} {value}"
        );
    }
}
#[test]
fn repeated_selected_tag_values_are_errors_instead_of_silent_first_values() {
    let book = book("");
    let text = XML.replace(
        "<NAME>Client</NAME>",
        "<NAME>Client</NAME><NAME>Another Party</NAME>",
    );
    let error = sync::import_statement(&book, &text, "ofx", Some("checking"))
        .err()
        .unwrap();
    assert!(error.to_string().contains("multiple values"), "{error:#}");
}

#[test]
fn a_single_camt_detail_does_not_replace_its_entry_amount_with_nested_amounts() {
    let text = include_str!("fixtures/statements/camt053-batch.xml");
    let start = text
        .find("          <TxDtls><Refs><EndToEndId>invoice-b")
        .unwrap();
    let end = text[start..].find("</TxDtls>").unwrap() + start + "</TxDtls>".len();
    let single = format!("{}{}", &text[..start], &text[end..])
        .replace("<NbOfTxs>2</NbOfTxs>", "<NbOfTxs>1</NbOfTxs>")
        .replace(">30.00<", ">10.00<");
    let book = book("");
    let imported = sync::import_statement(&book, &single, "camt053", Some("checking")).unwrap();
    assert_eq!(imported.records.len(), 2);
    assert_eq!(
        imported.records.get(1).unwrap().amount.to_string(),
        "-10.00"
    );
    assert_eq!(
        imported.records.get(1).unwrap().party.as_deref(),
        Some("First Supplier")
    );
    assert_eq!(
        imported.records.get(1).unwrap().memo,
        "Batch payment Invoice A"
    );
}

#[test]
fn one_camt_detail_keeps_repeated_ordered_memo_leaves_and_split_text() {
    let text = include_str!("fixtures/statements/camt053-memo-lines.xml");
    let book = book("");
    let imported = sync::import_statement(&book, text, "camt053", Some("checking")).unwrap();
    assert_eq!(imported.added, 1);
    assert_eq!(
        imported.records.get(0).unwrap().amount.to_string(),
        "-12.34"
    );
    assert_eq!(
        imported.records.get(0).unwrap().party.as_deref(),
        Some("Client")
    );
    assert_eq!(
        imported.records.get(0).unwrap().memo,
        "Card & cafe First <2026> 1 Second & tea"
    );
    assert!(
        imported
            .text
            .contains("checking -> client 12.34 EUR \"Card & cafe First <2026> 1 Second & tea\"")
    );
    // Scalar facts retain singleton semantics while memo fragments are ordered.
    assert!(
        sync::import_statement(
            &book,
            &text.replace("<Nm>Client</Nm>", "<Nm>Client</Nm><Nm>Other</Nm>"),
            "camt053",
            Some("checking")
        )
        .is_err()
    );
    let another_detail = text.replace(
        "</TxDtls>",
        "</TxDtls><TxDtls><RmtInf><Ustrd>Third</Ustrd></RmtInf></TxDtls>",
    );
    assert!(
        sync::import_statement(&book, &another_detail, "camt053", Some("checking"))
            .err()
            .unwrap()
            .to_string()
            .contains("multiple TxDtls")
    );
}

#[test]
fn identity_map_keeps_memo_enrichment_but_rejects_conflicting_batch_money() {
    let book = book("account savings : bank\n");
    let header = "id,date,payee,amount,unit,account,memo\n";
    let first = "same,2026-01-05,Unknown,-12.00,USD,checking,first\n";
    let enriched = "same,2026-01-05,Unknown,-12,USD,checking,enriched memo\n";
    let imported =
        sync::import_csv(&book, format!("{header}{first}{enriched}").as_bytes()).unwrap();
    assert_eq!((imported.added, imported.duplicates), (1, 1));
    assert_eq!(imported.records.len(), 2);
    assert_eq!(imported.records.get(1).unwrap().memo, "enriched memo");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("book.ax"), book.book().sources()[0].text()).unwrap();
    let journal = dir.path().join("journal.ax");
    let input = dir.path().join("bank.csv");
    for changed in [
        "same,2026-01-05,Unknown,-13,USD,checking,changed\n",
        "same,2026-01-05,Unknown,12,USD,checking,changed\n",
        "same,2026-01-05,Unknown,-12,EUR,checking,changed\n",
        "same,2026-01-06,Unknown,-12,USD,checking,changed\n",
    ] {
        assert!(
            sync::import_csv(&book, format!("{header}{first}{changed}").as_bytes()).is_err(),
            "accepted {changed}"
        );
        let before = "// unchanged journal\n";
        std::fs::write(&journal, before).unwrap();
        std::fs::write(&input, format!("{header}{first}{changed}")).unwrap();
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_axiom"))
            .arg("-C")
            .arg(dir.path())
            .arg("import")
            .arg(&input)
            .arg("--write")
            .arg(&journal)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(&journal).unwrap(), before);
    }
    // A bank ID is scoped to its canonical Axiom account, not global across banks.
    let other_account = first.replace("checking", "savings");
    let scoped =
        sync::import_csv(&book, format!("{header}{first}{other_account}").as_bytes()).unwrap();
    assert_eq!((scoped.added, scoped.duplicates), (2, 0));
    let identities: Vec<_> = scoped
        .text
        .lines()
        .map(|line| line.split_whitespace().last().unwrap())
        .collect();
    assert_ne!(identities[0], identities[1]);
}
#[test]
fn conflicting_posted_identity_never_changes_an_existing_journal() {
    let declarations =
        "account checking : bank\naccount savings : bank\nentity client\ncommodity EUR\n";
    let book = book("account savings : bank\n");
    let header = "id,date,payee,amount,unit,account,memo\n";
    let original = "same,2026-01-05,Unknown,-12.00,USD,checking,original\n";
    let imported = sync::import_csv(&book, format!("{header}{original}").as_bytes()).unwrap();
    let next = book.preview("journal.ax", &imported.text);
    let identical = sync::import_csv(
        &next,
        format!(
            "{header}{}",
            original.replace("original", "richer description")
        )
        .as_bytes(),
    )
    .unwrap();
    assert_eq!((identical.added, identical.duplicates), (0, 1));
    assert_eq!(identical.records.get(0).unwrap().memo, "richer description");
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("book.ax"), declarations).unwrap();
    let journal = dir.path().join("journal.ax");
    let input = dir.path().join("bank.csv");
    for (journal_before, row) in [
        (imported.text.clone(), original.replace("-12.00", "-13.00")),
        (imported.text.clone(), original.replace("-12.00", "12.00")),
        (imported.text.clone(), original.replace("USD", "EUR")),
        (
            imported.text.clone(),
            original.replace("2026-01-05", "2026-01-06"),
        ),
        // Moving an authored flow while retaining its code must not hide a lost account fact.
        (
            imported.text.replace("checking", "savings"),
            original.to_owned(),
        ),
    ] {
        let snapshot = book.preview("journal.ax", &journal_before);
        assert!(sync::import_csv(&snapshot, format!("{header}{row}").as_bytes()).is_err());
        std::fs::write(&journal, &journal_before).unwrap();
        std::fs::write(&input, format!("{header}{row}")).unwrap();
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_axiom"))
            .arg("-C")
            .arg(dir.path())
            .arg("import")
            .arg(&input)
            .arg("--write")
            .arg(&journal)
            .output()
            .unwrap();
        assert!(!output.status.success(), "accepted conflicting row {row}");
        assert!(output.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(&journal).unwrap(), journal_before);
        assert!(String::from_utf8_lossy(&output.stderr).contains("identity"));
    }
}
#[test]
fn identity_phases_accept_proven_history_and_reject_invalid_pending_regressions() {
    let book = book(
        "format identified\n  date date\n  amount amount\n  id id\n  pending pending\n  memo memo\n",
    );
    let header = "date,amount,id,pending,memo\n";
    let pending = "2026-01-05,-12,a,true,pending\n";
    let posted = "2026-01-06,-12,a,false,posted\n";
    let batch = format!("{header}{pending}{posted}");
    let imported = sync::import_statement(&book, &batch, "identified", Some("checking")).unwrap();
    assert_eq!((imported.added, imported.duplicates), (2, 0));
    let next = book.preview("journal.ax", &imported.text);
    assert!(!next.run().has_errors());
    let duplicate = sync::import_statement(&next, &batch, "identified", Some("checking")).unwrap();
    assert_eq!(
        (
            duplicate.added,
            duplicate.duplicates,
            duplicate.records.len()
        ),
        (0, 2, 2)
    );
    // A strict earlier pending date is harmless history even when the posted row was read first.
    let reversed = sync::import_statement(
        &book,
        &format!("{header}{posted}{pending}"),
        "identified",
        Some("checking"),
    )
    .unwrap();
    assert_eq!((reversed.added, reversed.duplicates), (1, 1));
    for regression in [
        "2026-01-06,-12,a,true,unproven same-day pending\n",
        "2026-01-07,-12,a,true,new pending\n",
        "2026-01-05,-13,a,true,changed history\n",
    ] {
        assert!(
            sync::import_statement(
                &book,
                &format!("{header}{posted}{regression}"),
                "identified",
                Some("checking")
            )
            .is_err(),
            "accepted {regression}"
        );
    }
    // Recorded same-day pending origins can be reimported after their explicit settlement.
    let same_day = batch.replace("2026-01-06", "2026-01-05");
    let imported =
        sync::import_statement(&book, &same_day, "identified", Some("checking")).unwrap();
    let next = book.preview("journal.ax", &imported.text);
    assert_eq!(
        sync::import_statement(&next, &same_day, "identified", Some("checking"))
            .unwrap()
            .duplicates,
        2
    );
    let pending_only = sync::import_statement(
        &book,
        &format!("{header}{pending}"),
        "identified",
        Some("checking"),
    )
    .unwrap();
    let code = pending_only.text.split_whitespace().last().unwrap();
    let manual = book.preview(
        "journal.ax",
        &format!("{}2026-01-06 {code} settled 3 USD\n", pending_only.text),
    );
    assert!(
        sync::import_statement(
            &manual,
            &format!("{header}{posted}"),
            "identified",
            Some("checking")
        )
        .is_err()
    );
}

#[test]
fn inline_processor_mapping_and_cli_write_use_the_same_pure_financial_source() {
    let dir = tempfile::tempdir().unwrap();
    let source = "base USD\naccount checking : bank\nentity client\npurpose sales : income\nsync checking\n  read \"feed.csv\"\n  format csv\n    date date\n    amount net\n    gross gross\n    fee fee\n    category category\n    category \"Sales\" is #sales\n    object object\n    party party\n    id id\n    balance balance\n";
    std::fs::write(dir.path().join("book.ax"), source).unwrap();
    std::fs::write(dir.path().join("feed.csv"), "date,net,gross,fee,category,object,party,id,balance\n2026-01-05,96.80,100,3.20,Sales,invoice,client,payout,96.80\n").unwrap();
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    let pure = sync::import_source(&snapshot, dir.path(), "checking", None).unwrap();
    assert!(
        pure.text
            .contains("checking <- client 100 USD #sales of invoice")
    );
    assert!(pure.text.contains("\n  - 3.20 USD #fees\n"));
    let run = |write: bool| {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_axiom"));
        command.current_dir(dir.path());
        command.args([
            "-C",
            dir.path().to_str().unwrap(),
            "--today",
            "2026-01-31",
            "--json",
            "import",
            "--source",
            "checking",
        ]);
        if write {
            command.args(["--write", "import.ax"]);
        }
        let result = command.output().unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&result.stdout).unwrap()
    };
    let preview = run(false);
    assert_eq!(preview["text"], pure.text);
    assert_eq!(run(true)["text"], pure.text);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("import.ax")).unwrap(),
        pure.text
    );
    let again = run(false);
    assert_eq!(again["added"], 0);
    assert_eq!(again["duplicates"], 1);
    assert_eq!(again["text"], "");
}
