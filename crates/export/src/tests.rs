use axiom_core::{Qty, Ratio};
use axiom_model::{Book, Source};

use crate::number::{Decimal, price_of};
use crate::{Account, Dialect, Error, Root, export, project};

fn book(text: &str) -> Book {
    Book::read(&[Source { path: "book.ax", text }])
}

/// The text of a book in a dialect, its runs of spaces made one: the columns are the writer's to align.
fn written(text: &str, dialect: Dialect) -> String {
    let text = export(&book(text), dialect).expect("the book can leave");
    text.lines().map(|line| line.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n")
}

const ACCOUNTS: &str = "base USD
use std

commodity VTI : fund
  precision 0

entity me : person
entity fidelity : broker
  brokerage : brokerage
  checking : deposit
entity grocer : grocer
";

/// An old lot, a purchase, and a sale that takes the old lot whole and a little of the new.
fn trades() -> String {
    format!(
        "{ACCOUNTS}
opening 2025-01-01
  checking 5_000.00 USD
  brokerage 10 VTI basis 2_000.00 USD since 2020-05-11

2025-02-03 checking -> brokerage 5 VTI @ 300 USD ^buy-1
2025-02-10 brokerage 12 VTI -> checking @ 310 USD \"trim\"
2025-02-28 brokerage = 3 VTI
2025-02-28 checking = 7_220.00 USD
"
    )
}

#[test]
fn a_name_becomes_title_cased_words_and_two_places_may_not_share_one() {
    let account = Account::under(Root::Assets, ["chase", "trip-fund"]).expect("words name an account");
    assert_eq!(account.to_string(), "Assets:Chase:Trip-Fund");
    assert_eq!(Account::under(Root::Assets, ["401k"]).expect("a digit starts a name").to_string(), "Assets:401k");
    assert_eq!(Account::under(Root::Assets, ["--"]), Err(Error::Name { name: "--".into() }));
    let clash = book("base USD\nuse std\nentity me : person\n  trip-fund : deposit\n  trip_fund : deposit\n");
    assert!(matches!(project(&clash), Err(Error::Clash { account, .. }) if account == "Assets:Trip-Fund"));
}

#[test]
fn a_price_is_the_one_that_makes_the_units_worth_exactly_what_was_booked() {
    let places = |ratio: Ratio, least| Decimal::of(ratio, least).map(|d| d.to_string());
    assert_eq!(places(Ratio::new(26_857, 100).expect("a ratio"), 2).as_deref(), Some("268.57"));
    assert_eq!(places(Ratio::new(63_500, 1).expect("a ratio"), 2).as_deref(), Some("63500.00"));
    assert_eq!(places(Ratio::new(1, 3).expect("a ratio"), 2).as_deref(), Some("0.3333333333"));
    let price = |total, units, scale, prefer: &[Ratio]| price_of(Qty(total), Qty(units), scale, 2, prefer.iter().copied()).map(|d| d.to_string());
    assert_eq!(price(200_000, 10, 0, &[]).as_deref(), Some("200.00"), "ten units for 2,000.00");
    assert_eq!(price(120_000, 4, 0, &[Ratio::new(300, 1).expect("a ratio")]).as_deref(), Some("300.00"), "the price the book has, when it is exact");
    // 5.5851 units at 268.57 each are 1,499.9903: no price of ten places makes them 1,499.99 exactly.
    assert_eq!(price(149_999, 55_851, 4, &[Ratio::new(26_857, 100).expect("a ratio")]), None);
    assert_eq!(price(100, 0, 0, &[]), None, "no units, no price");
}

#[test]
fn a_cost_that_is_no_decimal_is_written_as_a_total_and_each_dialect_has_its_way() {
    let text = format!("{}\n2026-01-05 checking -> brokerage 5.5851 VTI @ 268.57 USD\n", trades().replace("precision 0", "precision 4"));
    let beancount = written(&text, Dialect::Beancount);
    assert!(beancount.contains("5.5851 VTI {{1499.99 USD}}"), "{beancount}");
    assert!(written(&text, Dialect::Ledger).contains("5.5851 VTI {{1499.99 USD}}"));
    assert!(written(&text, Dialect::Hledger).contains("5.5851 VTI @@ 1499.99 USD"));
}

#[test]
fn lots_leave_with_their_cost_and_day_and_a_sale_with_the_gain_it_realized() {
    let beancount = written(&trades(), Dialect::Beancount);
    for line in [
        "2025-01-01 open Assets:Fidelity:Brokerage",
        "Assets:Fidelity:Brokerage 10 VTI {200.00 USD, 2020-05-11}",
        "Assets:Fidelity:Brokerage 5 VTI {300.00 USD}",
        "-10 VTI {200.00 USD, 2020-05-11} @ 310.00 USD",
        "-2 VTI {300.00 USD, 2025-02-03} @ 310.00 USD",
        "Income:Capital-Gains:Long-Term -1100.00 USD",
        "Income:Capital-Gains:Short-Term -20.00 USD",
        "2025-03-01 balance Assets:Fidelity:Brokerage 3 VTI",
        "2025-03-01 balance Assets:Fidelity:Checking 7220.00 USD",
    ] {
        assert!(beancount.contains(line), "`{line}` is not in\n{beancount}");
    }
    assert!(beancount.contains("^buy-1") && beancount.contains("\"trim\""), "a code is a link and a description is the narration");
}

#[test]
fn ledger_names_the_day_a_lot_was_bought_in_brackets_and_hledger_has_no_lots() {
    let ledger = written(&trades(), Dialect::Ledger);
    assert!(ledger.contains("-10 VTI {200.00 USD} [2020-05-11] @ 310.00 USD"), "{ledger}");
    assert!(ledger.contains("(buy-1)"), "a code is the transaction's own");
    let after = ledger.find("2025-02-28 * statement").expect("a statement is a zero posting");
    assert!(ledger.find("trim").expect("the sale") < after, "a check comes after the day's transactions");
    assert!(ledger.contains("0.00 USD = 7220.00 USD"));
    let hledger = written(&trades(), Dialect::Hledger);
    assert!(!hledger.contains('{') && hledger.contains("-10 VTI @ 200.00 USD"), "{hledger}");
}

#[test]
fn a_dialect_that_cannot_write_a_commodity_says_so_and_does_not_rename_it() {
    let text = "base USD\nuse std\ncommodity oz-gold : currency\n  precision 2\nentity me : person\n  vault : deposit\n\nopening 2026-01-01\n  vault 2.00 oz-gold\n";
    assert_eq!(export(&book(text), Dialect::Beancount), Err(Error::Commodity { name: "oz-gold".into(), dialect: Dialect::Beancount }));
    assert!(written(text, Dialect::Ledger).contains("2.00 \"oz-gold\""), "the others quote what is not all letters");
}

#[test]
fn what_did_not_happen_is_left_out_and_counted() {
    let text = format!("{ACCOUNTS}\nentity plumber #repair\n\nopening 2026-01-01\n  checking 1_000.00 USD\n2026-01-05 checking -> plumber (350.00 USD) ^check-1\n2026-01-06 checking -> grocer 20.00 USD\n");
    let ledger = project(&book(&text)).expect("the book projects");
    assert_eq!((ledger.left_out.maybe, ledger.entries.len()), (1, 2), "the opening and the groceries; the check in the mail is not money that moved");
}

#[test]
fn a_statement_the_books_disagree_with_is_a_comment() {
    let text = format!("{ACCOUNTS}\nopening 2026-01-01\n  checking 1_000.00 USD\n2026-01-06 checking -> grocer 20.00 USD\n2026-01-31 checking = 990.00 USD\n");
    let beancount = written(&text, Dialect::Beancount);
    assert!(beancount.contains("; the books disagree with this statement: 2026-01-31 Assets:Fidelity:Checking = 990.00 USD"), "{beancount}");
    assert!(!beancount.contains("balance Assets"));
}
