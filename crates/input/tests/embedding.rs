use axiom_input::{
    StatementFormat, import_options, import_statement, preview_statements, read_statement,
};
use axiom_kernel::{Snapshot, Source};
#[test]
fn owned_observations_survive_input_buffers_and_feed_the_same_preview() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking : bank\naccount empty : bank\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    let format = StatementFormat::named(&snapshot, "csv").unwrap();
    let statement = {
        let text = String::from(
            "id,date,amount,account,memo\na,2026-01-05,-1.25,checking,first\nb,2026-01-06,2.50,checking,second\n",
        );
        read_statement(&text, &format).unwrap().into_owned()
    };
    let before = serde_json::to_value(&statement.records).unwrap();
    let imported = preview_statements(&snapshot, [statement], None).unwrap();
    assert_eq!(imported.added, 2);
    assert_eq!(serde_json::to_value(&imported.records).unwrap(), before);
    assert_eq!(import_options(&snapshot).accounts, ["checking", "empty"]);
}

#[test]
fn tagged_views_keep_input_and_decoded_text_after_detaching_the_owner() {
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", "account checking : bank\n")],
        "2026-01-31".parse().unwrap(),
    );
    let format = StatementFormat::named(&snapshot, "ofx").unwrap();
    let (statement, expected) = {
        let input = String::from(
            "<OFX><BANKTRANLIST><STMTTRN><DTPOSTED>20260105</DTPOSTED><TRNAMT>-12.50</TRNAMT><FITID>café-1</FITID><NAME>Café &amp; thé</NAME><MEMO>Quoted &quot;α&quot;</MEMO></STMTTRN></BANKTRANLIST></OFX>",
        );
        let statement = read_statement(&input, &format).unwrap();
        let expected = serde_json::to_value(&statement.records).unwrap();
        (statement.into_owned(), expected)
    };
    let moved = statement.clone();
    drop(statement);
    assert_eq!(serde_json::to_value(&moved.records).unwrap(), expected);
    let row = moved.records.get(0).unwrap();
    assert_eq!(row.id.as_deref(), Some("café-1"));
    assert_eq!(row.memo, "Café & thé Quoted \"α\"");
    let detached = row.into_owned();
    drop(moved);
    assert_eq!(detached.memo, "Café & thé Quoted \"α\"");
}
#[test]
fn options_merge_authored_adapter_names_without_duplicate_builtin_names() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "format csv\n  date day\n  amount amount\nformat custom\n  date day\n  amount amount\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    assert_eq!(
        import_options(&snapshot).formats,
        ["camt053", "csv", "custom", "ofx"]
    );
}

#[test]
fn imports_resolve_hierarchies_and_dated_addresses_before_hashing_identity() {
    let source = "use std\nkind pension : asset\n  has employer employer\nentity acme : employer\nentity bluefin : employer\naccount assets/bank/checking : bank\naccount me/acme/pension\n  closed 2026-01-14\naccount me/bluefin/pension\n  opened 2026-01-15\n";
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    let rows = "id,date,payee,amount,account\na,2026-01-05,Acme,1,checking\nb,2026-01-05,Acme,2,me/pension\nb,2026-01-15,Acme,2,me/pension\n";
    let imported = import_statement(&snapshot, rows, "csv", None).unwrap();
    assert_eq!(imported.added, 3);
    assert!(imported.text.contains("assets/bank/checking <- acme"));
    assert!(imported.text.contains("me/acme/pension <- acme"));
    assert!(imported.text.contains("me/bluefin/pension <- acme"));
    let canonical = rows
        .replace(",checking\n", ",assets/bank/checking\n")
        .replacen(",me/pension\n", ",me/acme/pension\n", 1)
        .replace(",me/pension\n", ",me/bluefin/pension\n");
    assert_eq!(
        imported.text,
        import_statement(&snapshot, &canonical, "csv", None)
            .unwrap()
            .text,
        "identity uses canonical accounts, independent of source spelling"
    );
    let ambiguous = Snapshot::new(
        vec![Source::new(
            "book.ax",
            source.replace("  closed 2026-01-14\n", ""),
        )],
        snapshot.at(),
    );
    let error = import_statement(&ambiguous, rows, "csv", None)
        .err()
        .expect("an overlapping partial address cannot choose a cash account");
    assert!(error.to_string().contains("AmbiguousName"));
}
