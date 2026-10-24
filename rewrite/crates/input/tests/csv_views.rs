use axiom_input::{StatementFormat, read_statement};
use std::collections::BTreeMap;
fn adapter(fields: &[(&str, &str)]) -> StatementFormat {
    StatementFormat::compile(
        "trim",
        &fields
            .iter()
            .map(|&(k, v)| (k.to_owned(), v.to_owned()))
            .collect::<BTreeMap<_, _>>(),
    )
    .unwrap()
}
#[test]
fn headers_and_selected_fields_trim_unicode_without_changing_quoted_internal_text() {
    let format = adapter(&[
        ("date", "date"),
        ("amount", "amount"),
        ("memo", "memo, extra"),
        ("party", "party"),
        ("id", "id"),
        ("currency", "unit"),
        ("account", "account"),
        ("code", "code"),
        ("balance", "balance"),
        ("pending", "pending"),
        ("gross", "gross"),
        ("fee", "fee"),
        ("category", "category"),
        ("object", "object"),
        ("route", "route"),
    ]);
    let input = "\u{3000}DATE\t, amount , memo , extra, party, id, unit, account, code, balance, pending, gross, fee, category, object, route,unused\n\u{a0}2026-01-05\u{2003}, -12.00 ,\"  \"\"quoted\"\"\n inner\t \" , \u{2003}extra\u{3000}, CLIENT\t, ID-a\u{3000}, USD ,checking, ^INV-1 , 88.00 , false , 15.00 , 3.00 , food , note , checking ,\"unselected\n  text \"\n";
    let statement = read_statement(input, &format).unwrap();
    assert_eq!(statement.records.len(), 1);
    let row = &statement.records.get(0).unwrap();
    assert_eq!(row.date.to_string(), "2026-01-05");
    assert_eq!(row.amount.to_string(), "-12.00");
    assert_eq!(row.memo, "\"quoted\"\n inner extra");
    assert_eq!(row.party.as_deref(), Some("CLIENT"));
    assert_eq!(row.id.as_deref(), Some("ID-a"));
    assert_eq!(row.unit.as_deref(), Some("USD"));
    assert_eq!(row.account.as_deref(), Some("checking"));
    assert_eq!(row.code.as_deref(), Some("^INV-1"));
    assert_eq!(row.balance.unwrap().to_string(), "88.00");
    assert!(!row.pending);
    assert_eq!(row.gross.unwrap().to_string(), "15.00");
    assert_eq!(row.fee.unwrap().to_string(), "3.00");
    assert_eq!(row.category.as_deref(), Some("food"));
    assert_eq!(row.object.as_deref(), Some("note"));
    assert_eq!(row.route.as_deref(), Some("checking"));
}
#[test]
fn physical_empty_lines_skip_but_whitespace_records_and_missing_selected_dates_remain_errors() {
    let format = adapter(&[("date", "1"), ("amount", "2"), ("memo", "3")]);
    let rows = read_statement(
        "\n\r\n2026-01-05,-12,One\n\n2026-01-06,-13,Two\n\r\n",
        &format,
    )
    .unwrap();
    assert_eq!(rows.records.len(), 2);
    assert_eq!(rows.records.get(0).unwrap().row, 1);
    assert_eq!(rows.records.get(1).unwrap().row, 2);
    for input in [
        " \t \n2026-01-05,-12,One\n",
        "2026-01-05,-12,One\n \t \n",
        "2026-01-05,-12,One\n \t,\u{3000},\t \n",
    ] {
        assert!(read_statement(input, &format).is_err(), "{input:?}");
    }
    let format = adapter(&[("date", "date"), ("amount", "amount"), ("memo", "memo")]);
    assert!(read_statement("date,amount,memo,unused\n , , ,present\n", &format).is_err());
}
#[test]
fn duplicate_trimmed_headers_and_literal_numeric_headers_preserve_binding() {
    let named = adapter(&[("date", "date"), ("amount", "amount"), ("memo", "memo")]);
    assert!(
        read_statement(
            " date,\u{3000}DATE,amount,memo\n2026-01-05,2026-01-05,12,a\n",
            &named
        )
        .is_err()
    );
    let numeric = adapter(&[
        ("date", "\"2\""),
        ("amount", "\"amount\""),
        ("memo", "\"memo\""),
    ]);
    let read = read_statement(
        " amount, \u{3000}2\t,memo\n12, 2026-01-05 ,\u{200b} Memo \u{200b}\n",
        &numeric,
    )
    .unwrap();
    assert_eq!(read.records.get(0).unwrap().memo, "\u{200b} Memo \u{200b}");
    assert_eq!(read.records.get(0).unwrap().date.to_string(), "2026-01-05");
}
