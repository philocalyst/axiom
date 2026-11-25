use axiom_core::{Day, Qty};
use axiom_syntax::{Code, Diagnostic, Document};

use crate::*;

mod syncing;

fn day(s: &str) -> Day {
    Day::parse(s.as_bytes()).unwrap()
}

/// The formats a book declares, which must all be good.
fn declared(book: &str) -> Vec<Format> {
    let (formats, problems) = formats(&Document::parse(book), 0);
    assert!(problems.is_empty(), "{problems:#?}");
    formats
}

fn problems(book: &str) -> Vec<Diagnostic> {
    let (formats, problems) = formats(&Document::parse(book), 0);
    assert!(formats.is_empty(), "a format with problems is not returned");
    problems
}

const CHASE: &str = "format chase
  date \"Posting Date\" \"MM/DD/YYYY\"
  amount Amount
  payee Description
  balance Balance
  id \"Check or Slip #\"
";

const CHASE_CSV: &str = "Details,Posting Date,Description,Amount,Type,Balance,Check or Slip #
DEBIT,01/05/2026,STARBUCKS #123   SEATTLE WA,-4.50,DEBIT_CARD,1995.50,
CREDIT,01/03/2026,\"PAYROLL, ACME INC\",2000.00,ACH_CREDIT,2000.00,771
";

const BANK_DE: &str = "format sparkasse
  skip 1
  delimiter \";\"
  decimal \",\"
  date Buchungstag \"DD.MM.YYYY\"
  debit Soll
  credit Haben
  payee \"Empfänger\"
  memo Verwendungszweck, Zusatz
  balance Saldo
";

const BANK_DE_CSV: &str = "\u{feff}Konto: DE00 1234;;;;;;
Buchungstag;Empfänger;Verwendungszweck;Zusatz;Soll;Haben;Saldo
05.01.2026;Bäckerei Müller;Brötchen;Nr. 5;4,50;;1.995,50
03.01.2026;ACME GmbH;Gehalt;;;2.000,00;2.000,00
;;;;;;
31.12.2025;Vermieter;Miete;;1.234,56;;
";

#[test]
fn a_chase_export_reads_by_its_declaration() {
    let format = &declared(CHASE)[0];
    assert_eq!(format.name, "chase");
    let rows = read_csv(format, CHASE_CSV, 2).unwrap();
    assert_eq!(
        rows,
        [
            Observation {
                day: day("2026-01-05"),
                amount: Qty(-450),
                payee: "STARBUCKS #123 SEATTLE WA".into(),
                memo: String::new(),
                id: None,
                balance: Some(Qty(199_550)),
                line: 2,
            },
            Observation {
                day: day("2026-01-03"),
                amount: Qty(200_000),
                payee: "PAYROLL, ACME INC".into(),
                memo: String::new(),
                id: Some("771".into()),
                balance: Some(Qty(200_000)),
                line: 3,
            },
        ]
    );
}

#[test]
fn debit_credit_columns_decimal_commas_and_dotted_dates() {
    let format = &declared(BANK_DE)[0];
    assert_eq!((format.delimiter, format.decimal, format.skip), (b';', ',', 1));
    let rows = read_csv(format, BANK_DE_CSV, 2).unwrap();
    let seen: Vec<_> = rows.iter().map(|o| (o.day.to_string(), o.amount, o.line, o.balance)).collect();
    assert_eq!(
        seen,
        [
            ("2026-01-05".to_owned(), Qty(-450), 3, Some(Qty(199_550))),
            ("2026-01-03".to_owned(), Qty(200_000), 4, Some(Qty(200_000))),
            ("2025-12-31".to_owned(), Qty(-123_456), 6, None),
        ]
    );
    assert_eq!((rows[0].payee.as_str(), rows[0].memo.as_str()), ("Bäckerei Müller", "Brötchen Nr. 5"));
}

#[test]
fn flipped_directed_and_headerless_amounts() {
    let card = declared("format card\n  date 1\n  amount 2 flipped\n  headerless\n");
    assert_eq!(read_csv(&card[0], "2026-02-01,12.00\n2026-02-02,-3.50\n", 2).unwrap().iter().map(|o| o.amount.0).collect::<Vec<_>>(), [-1200, 350]);

    let typed = declared("format typed\n  date Date\n  amount Amt sign Type \"Credit\"\n");
    let rows = read_csv(&typed[0], "Date,Amt,Type\n2026-02-01,12.00,Debit\n2026-02-02,3.50,CREDIT\n", 2).unwrap();
    assert_eq!(rows.iter().map(|o| o.amount.0).collect::<Vec<_>>(), [-1200, 350]);
}

#[test]
fn columns_are_found_ignoring_case_and_the_nearest_is_suggested() {
    let loud = declared("format f\n  date DATE\n  amount \"amount\"\n");
    assert_eq!(read_csv(&loud[0], "Date , Amount\n2026-02-01,1\n", 2).unwrap()[0].amount, Qty(100));

    let typo = declared("format f\n  date Date\n  amount Amunt\n");
    let e = read_csv(&typo[0], "Date,Amount,Memo\n2026-02-01,1,x\n", 2).unwrap_err();
    assert_eq!(e.row, 1);
    assert!(e.message.contains("no column is called \"Amunt\"; did you mean \"Amount\"?"), "{e}");
    assert!(e.message.contains("\"Date\", \"Amount\", \"Memo\""), "{e}");
}

#[test]
fn a_malformed_row_names_the_row_the_column_and_the_cell() {
    let format = &declared(CHASE)[0];
    let bad_amount = CHASE_CSV.replace("-4.50", "\"4,5x\"");
    let e = read_csv(format, &bad_amount, 2).unwrap_err();
    assert_eq!((e.row, e.column.as_str(), e.cell.as_str()), (2, "Amount", "4,5x"));
    assert!(e.message.starts_with("row 2, column \"Amount\": `4,5x` is not an amount; expected"), "{e}");

    // A comma where the format says point: never guessed at, and the likely fix is named.
    let e = read_csv(format, &CHASE_CSV.replace("-4.50", "\"-4,50\""), 2).unwrap_err();
    assert!(e.message.contains("`-4,50` is not an amount") && e.message.contains("add `decimal \",\"` to the format"), "{e}");

    // Finer than the quantum is an error, not a rounding.
    let e = read_csv(format, &CHASE_CSV.replace("-4.50", "-4.505"), 2).unwrap_err();
    assert!(e.message.contains("`-4.505` has more than the 2 decimal places"), "{e}");

    // A date the pattern cannot read, and the same date read the other way round.
    let e = read_csv(format, &CHASE_CSV.replace("01/03/2026", "13/01/2026"), 2).unwrap_err();
    assert_eq!((e.row, e.column.as_str()), (3, "Posting Date"));
    assert!(e.message.contains("`13/01/2026` is not a date; expected a date like 01/31/2026 (MM/DD/YYYY)"), "{e}");
    assert!(e.message.contains("day and month the other way round: if so, the pattern is \"DD/MM/YYYY\""), "{e}");

    // A short row, an empty required cell.
    let e = read_csv(format, "Details,Posting Date,Description,Amount,Type,Balance,Check or Slip #\nDEBIT,01/05/2026,X\n", 2).unwrap_err();
    assert!(e.message.contains("row 2, column \"Amount\": this row has 3 cells"), "{e}");
}

#[test]
fn exports_with_no_rows_or_blank_rows_read_as_nothing() {
    let format = &declared(CHASE)[0];
    assert_eq!(read_csv(format, "", 2).unwrap(), []);
    assert_eq!(read_csv(format, "Details,Posting Date,Description,Amount,Type,Balance,Check or Slip #\n,,,,,,\n", 2).unwrap(), []);
}

#[test]
fn amounts_are_exact_in_every_way_a_bank_writes_them() {
    let f = &declared("format f\n  date 1\n  amount 2\n  headerless\n")[0];
    for (cell, want) in [("1,234.56", 123_456), ("(12.00)", -1200), ("$12", 1200), ("-$ 12.5", -1250), ("12.34-", -1234), ("+3", 300), ("\"1 234.50\"", 123_450), (".5", 50)] {
        let rows = read_csv(f, &format!("2026-01-01,{}\n", if cell.contains(',') && !cell.starts_with('"') { format!("\"{cell}\"") } else { cell.to_owned() }), 2).unwrap();
        assert_eq!(rows[0].amount, Qty(want), "{cell}");
    }
    let e = read_csv(f, "2026-01-01,\"1,23\"\n", 2).unwrap_err();
    assert!(e.message.contains("`1,23` is not an amount"), "{e}");
    let g = &declared("format f\n  decimal \",\"\n  date 1\n  amount 2\n  headerless\n")[0];
    assert_eq!(read_csv(g, "2026-01-01,\"1.234,5\"\n", 2).unwrap()[0].amount, Qty(123_450));
    let e = read_csv(g, "2026-01-01,12.50\n", 2).unwrap_err();
    assert!(e.message.contains("remove `decimal \",\"`"), "{e}");
}

#[test]
fn date_patterns() {
    for (pattern, text, want) in [
        ("MM/DD/YYYY", "01/05/2026", "2026-01-05"),
        ("M/D/YY", "1/5/26", "2026-01-05"),
        ("YYYYMMDD", "20260105", "2026-01-05"),
        ("DD.MM.YYYY", "05.01.2026", "2026-01-05"),
        ("YYYY-MM-DD", "2024-02-29", "2024-02-29"),
    ] {
        assert_eq!(DatePattern::parse(pattern).unwrap().read(text), Some(day(want)), "{pattern} {text}");
    }
    let us = DatePattern::parse("MM/DD/YYYY").unwrap();
    for bad in ["1/5/2026", "01/05/26", "01/05/2026 ", "02/30/2026", "2026-01-05"] {
        assert_eq!(us.read(bad), None, "{bad}");
    }
    assert_eq!(us.example(), "01/31/2026");
    assert_eq!(us.swapped().spelling(), "DD/MM/YYYY");
    for (bad, why) in [("YYYY-MM", "has no day"), ("YYYY-DD-DD-MM", "more than once"), ("YYYY-MMM-DD", "more than once"), ("YYYY-QQ-DD", "has `Q`"), ("MDYYYY", "guess")] {
        let e = DatePattern::parse(bad).unwrap_err();
        assert!(e.contains(why), "{bad}: {e}");
    }
    assert!(DatePattern::parse("yyyy-mm-dd").is_err());
}

#[test]
fn a_book_declares_formats_beside_everything_else() {
    let book = "base USD\n\naccount checking\n\nformat a\n  date 1\n  amount 2\n  headerless\n\nformat b\n  date Date\n  debit Out\n  credit In\n  memo Text\n";
    let all = declared(book);
    assert_eq!(all.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["a", "b"]);
    assert_eq!(all[0].pattern, DatePattern::iso());
    assert!(matches!(all[1].amount, Amount::Split { .. }));
    assert_eq!(all[1].memo, [Column::Name("Text".into())]);
}

#[test]
fn an_unknown_keyword_suggests_the_nearest() {
    let ds = problems("format f\n  date Date\n  ammount Amount\n");
    let d = &ds[0];
    assert_eq!(d.code, Code::FormatKeyword);
    assert_eq!(d.message, "`ammount` is not a line of a format");
    assert_eq!(d.helps[0].message, "did you mean `amount`?");
    assert_eq!(d.helps[0].edits[0].text, "amount");
    let at = d.primary().unwrap().span;
    assert_eq!(&"format f\n  date Date\n  ammount Amount\n"[at.range()], "ammount");
    // OFX is not a format here, and says why.
    let ds = problems("format ofx\n  records STMTTRN\n  date DTPOSTED\n  amount TRNAMT\n");
    assert!(ds[0].notes.iter().any(|n| n.contains("OFX needs no format")));
}

#[test]
fn a_bad_date_pattern_says_what_is_wrong_and_fixes_the_case() {
    let ds = problems("format f\n  date Date \"yyyy-mm-dd\"\n  amount Amount\n");
    assert_eq!(ds[0].code, Code::DatePattern);
    assert!(ds[0].message.contains("the date pattern `yyyy-mm-dd` has `y`"), "{}", ds[0].message);
    assert_eq!(ds[0].helps[0].edits[0].text, "\"YYYY-MM-DD\"");
    let ds = problems("format f\n  date Date \"YYYY-MM\"\n  amount Amount\n");
    assert!(ds[0].message.contains("has no day"), "{}", ds[0].message);
}

#[test]
fn incomplete_and_conflicting_formats_are_refused() {
    let one = |book: &str| problems(book).into_iter().map(|d| d.message).collect::<Vec<_>>();
    assert_eq!(one("format f\n  amount Amount\n"), ["this format has no `date`"]);
    assert_eq!(one("format f\n  date Date\n"), ["this format has no `amount`"]);
    assert_eq!(one("format f\n  date Date\n  debit Out\n"), ["`debit` needs a `credit` beside it"]);
    assert_eq!(one("format f\n  date Date\n  amount A\n  credit C\n"), ["`amount` and `credit` both say where the amount is"]);
    assert_eq!(one("format f\n  date Date\n  amount A\n  amount B\n"), ["`amount` is said twice in this format"]);
    assert_eq!(one("format f\n  date Date\n  amount A extra\n"), ["`extra` is not read here"]);
    assert_eq!(one("format f\n  date Date\n  amount 0\n"), ["`0` is not a column"]);
    assert_eq!(one("format f\n  date Date\n  amount 2\n  delimiter \"ab\"\n"), ["`ab` is not a delimiter"]);
    assert_eq!(one("format f\n  date 1\n  amount Amount\n  headerless\n"), ["a headerless export has no header names"]);
    assert_eq!(one("format\n  date 1\n"), ["a format needs a name"]);
}

#[test]
fn two_formats_with_one_name_are_refused() {
    let (formats, ds) = formats(&Document::parse("format a\n  date 1\n  amount 2\nformat a\n  date 1\n  amount 3\n"), 4);
    assert_eq!(formats.len(), 1);
    assert_eq!(ds[0].message, "format `a` is declared twice");
    assert_eq!(ds[0].labels.len(), 2);
    assert_eq!(ds[0].labels[0].file, 4);
}

const OFX_SGML: &str = "OFXHEADER:100
DATA:OFXSGML
VERSION:102
ENCODING:USASCII
CHARSET:1252

<OFX>
<SIGNONMSGSRSV1><SONRS><STATUS><CODE>0<SEVERITY>INFO</STATUS><DTSERVER>20260106120000<LANGUAGE>ENG</SONRS></SIGNONMSGSRSV1>
<BANKMSGSRSV1><STMTTRNRS><TRNUID>1<STATUS><CODE>0<SEVERITY>INFO</STATUS>
<STMTRS><CURDEF>USD
<BANKACCTFROM><BANKID>123<ACCTID>456<ACCTTYPE>CHECKING</BANKACCTFROM>
<BANKTRANLIST><DTSTART>20260101<DTEND>20260106
<STMTTRN>
<TRNTYPE>DEBIT
<DTPOSTED>20260105120000[-5:EST]
<TRNAMT>-4.50
<FITID>2026010501
<NAME>STARBUCKS &amp; CO
<MEMO>CARD   1234
</STMTTRN>
<STMTTRN>
<TRNTYPE>CREDIT
<DTPOSTED>20260103
<TRNAMT>2000.00
<FITID>2026010302
<NAME>ACME INC
</STMTTRN>
</BANKTRANLIST>
<LEDGERBAL><BALAMT>1995.50<DTASOF>20260106</LEDGERBAL>
<AVAILBAL><BALAMT>1000.00<DTASOF>20260106</AVAILBAL>
</STMTRS></STMTTRNRS></BANKMSGSRSV1></OFX>
";

const OFX_XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>
<?OFX OFXHEADER=\"200\" VERSION=\"211\" SECURITY=\"NONE\"?>
<OFX>
  <CREDITCARDMSGSRSV1><CCSTMTTRNRS><CCSTMTRS>
    <BANKTRANLIST>
      <STMTTRN><DTPOSTED>20260110</DTPOSTED><TRNAMT>-1,50</TRNAMT><FITID>a1</FITID><NAME>Kiosk</NAME></STMTTRN>
      <STMTTRN><DTPOSTED>2026-01-12</DTPOSTED><TRNAMT>20.00</TRNAMT><FITID>a2</FITID><MEMO>Refund</MEMO></STMTTRN>
    </BANKTRANLIST>
    <LEDGERBAL><BALAMT>-1234.50</BALAMT><DTASOF>20260115</DTASOF></LEDGERBAL>
  </CCSTMTRS></CCSTMTTRNRS></CREDITCARDMSGSRSV1>
</OFX>
";

#[test]
fn ofx_sgml_with_unclosed_tags() {
    let rows = read_ofx(OFX_SGML, 2).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        rows[0],
        Observation {
            day: day("2026-01-05"),
            amount: Qty(-450),
            payee: "STARBUCKS & CO".into(),
            memo: "CARD 1234".into(),
            id: Some("2026010501".into()),
            balance: Some(Qty(199_550)),
            line: 13,
        }
    );
    assert_eq!((rows[1].day, rows[1].amount, rows[1].balance, rows[1].line), (day("2026-01-03"), Qty(200_000), None, 21));
}

#[test]
fn ofx_xml_with_closed_tags_and_a_card_balance() {
    let rows = read_ofx(OFX_XML, 2).unwrap();
    assert_eq!(rows.iter().map(|o| (o.day.to_string(), o.amount.0, o.id.as_deref().unwrap())).collect::<Vec<_>>(), [("2026-01-10".into(), -150, "a1"), ("2026-01-12".into(), 2000, "a2")]);
    assert_eq!((rows[1].payee.as_str(), rows[1].memo.as_str(), rows[1].balance, rows[1].line), ("", "Refund", Some(Qty(-123_450)), 7));
    assert_eq!(rows[0].balance, None);
}

#[test]
fn ofx_that_is_not_a_statement_says_so() {
    let e = read_ofx("Date,Amount\n", 2).unwrap_err();
    assert!(e.message.contains("there is no <OFX> element"), "{e}");
    let e = read_ofx("<OFX><STMTTRN><DTPOSTED>20260105<FITID>1</STMTTRN></OFX>", 2).unwrap_err();
    assert_eq!((e.row, e.column.as_str()), (1, "TRNAMT"));
    let e = read_ofx("<OFX><STMTTRN><DTPOSTED>soon<TRNAMT>1</STMTTRN></OFX>", 2).unwrap_err();
    assert!(e.message.contains("`soon` is not a date; expected YYYYMMDD"), "{e}");
}

fn seen(day_: &str, cents: i64) -> Observation {
    Observation { day: day(day_), amount: Qty(cents), payee: String::new(), memo: String::new(), id: None, balance: None, line: 0 }
}

#[test]
fn fresh_matches_amount_within_three_days_once_each_closest_first() {
    let observed = [seen("2026-01-05", -450), seen("2026-01-06", -450), seen("2026-01-10", -450), seen("2026-01-05", 450), seen("2026-01-20", -999)];
    let recorded = [(day("2026-01-07"), Qty(-450)), (day("2026-01-03"), Qty(-450)), (day("2026-01-20"), Qty(-1000))];
    // The Jan 7 flow is closest to the Jan 6 row (1 day), the Jan 3 flow to the Jan 5 row (2); the Jan 10 row is
    // three days from Jan 7 but that flow is taken. A refund of the same size is another event; so is a near amount.
    assert_eq!(fresh(&observed, &recorded), [false, false, true, true, true]);
    assert_eq!(fresh(&observed, &[]), [true; 5]);
    assert_eq!(fresh(&[], &recorded), []);
    // Four days is too far.
    assert_eq!(fresh(&[seen("2026-01-05", 100)], &[(day("2026-01-09"), Qty(100))]), [true]);
    assert_eq!(fresh(&[seen("2026-01-05", 100)], &[(day("2026-01-08"), Qty(100))]), [false]);
}

/// A proposal that names `party` and asks for the memo to be kept when it is not named.
fn proposal(observation: Observation, party: Option<&str>) -> Proposal {
    let described = party.is_none();
    Proposal { observation, written: Written::Flow { party: party.map(str::to_owned), code: None, described }, doubts: Vec::new() }
}

#[test]
fn render_proposes_journal_lines() {
    let mut a = seen("2026-01-05", -450);
    (a.payee, a.balance) = ("STARBUCKS #123".into(), Some(Qty(199_550)));
    let mut b = seen("2026-01-03", 200_000);
    (b.payee, b.balance) = ("PAYROLL   ACME \"INC\"".into(), Some(Qty(200_000)));
    let mut c = seen("2026-01-04", -123_456);
    c.memo = "RENT".into();
    let mut d = seen("2026-01-06", 380_000);
    d.memo = "HALCYON INV-2026-01".into();
    let invoice = Proposal { written: Written::Flow { party: Some("halcyon".into()), code: Some("inv-2026-01".into()), described: false }, ..proposal(d, None) };
    let rent = Proposal { observation: seen("2026-01-07", -290_000), written: Written::Occurrence { contract: "flat".into() }, doubts: Vec::new() };
    assert_eq!(
        render(&[proposal(a.clone(), Some("starbucks")), proposal(b, None), proposal(c, None), invoice, rent], "checking", "USD", 2),
        "2026-01-05 checking -> starbucks 4.50 USD
2026-01-03 checking <- ? 2_000.00 USD \"PAYROLL ACME 'INC'\"
2026-01-04 checking -> ? 1_234.56 USD \"RENT\"
2026-01-06 checking <- halcyon 3_800.00 USD ^inv-2026-01
2026-01-07 flat
2026-01-05 checking = 1_995.50 USD
"
    );
    assert_eq!(render(&[], "checking", "USD", 2), "");
    // No balance, no statement line; whole units and negative balances group too.
    let mut d = seen("2026-02-01", 1_234_567);
    d.balance = Some(Qty(-1_000_000));
    assert_eq!(render(&[proposal(d, None)], "brokerage", "JPY", 0), "2026-02-01 brokerage <- ? 1_234_567 JPY\n2026-02-01 brokerage = -1_000_000 JPY\n");
}

#[test]
fn what_is_rendered_is_what_the_book_can_read_back() {
    // The proposal is journal text; its amounts and dates survive the trip through the reader.
    let rows = read_csv(&declared(CHASE)[0], CHASE_CSV, 2).unwrap();
    let proposals: Vec<Proposal> = rows.into_iter().map(|o| proposal(o, None)).collect();
    let text = render(&proposals, "checking", "USD", 2);
    let doc = Document::parse(&text);
    assert!(doc.problems.is_empty());
    assert_eq!(doc.lines.len(), 3);
}
