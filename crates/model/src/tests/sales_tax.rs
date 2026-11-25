//! The sales tax a price includes: the rate a kind or an entity declares, and what the flows paid to one hold.

use axiom_syntax::{Code, Diagnostic};

use super::*;
use crate::At;

const STORES: &str = "base USD
use std
kind local : store
  sales-tax 8.625%
kind outlet : local
  sales-tax 6%
kind annex : outlet
entity me : person
  checking : deposit
entity best-buy : local
entity bargain : outlet
entity extension : annex
entity corner : local
  sales-tax 4.5%
entity trader-joes : grocer
";

/// What a diagnostic points at, as it is written.
fn pointed_at<'b>(book: &'b Book, d: &Diagnostic) -> &'b str {
    book.text(At { file: d.labels[0].file, span: d.labels[0].span })
}

/// The rate a party prices include, as written: `8.625%` is 69/800.
fn rate(book: &Book, name: &str) -> Option<Ratio> {
    book.sales_tax_rate(book.place(name).unwrap())
}

#[test]
fn a_sales_tax_is_a_kinds_or_an_entitys_own_else_the_nearest_kind_above() {
    let book = book(&[("b.ax", STORES)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let percent = |text: &str| Ratio::parse(text);
    assert_eq!(rate(&book, "best-buy"), percent("8.625%"), "its kind's");
    assert_eq!(rate(&book, "bargain"), percent("6%"), "a kind's own shadows the kind above it");
    assert_eq!(rate(&book, "extension"), percent("6%"), "inherited down two kinds");
    assert_eq!(rate(&book, "corner"), percent("4.5%"), "an entity's own shadows its kind's");
    assert_eq!(rate(&book, "trader-joes"), None, "a grocer says none");
    assert_eq!(rate(&book, "checking"), None);
    assert_eq!(book.kinds[book.kind("local").unwrap()].sales_tax, percent("8.625%"));
}

#[test]
fn a_rate_that_is_no_percentage_above_nothing_and_below_all_of_it_is_said_at_the_rate() {
    let said = |line: &str| book(&[("b.ax", &format!("base USD\nuse std\nkind local : store\n  {line}\nentity best-buy : local\n"))]);
    let wrong = |rate: &str, message: &str, label: &str| {
        let book = said(&format!("sales-tax {rate}"));
        assert_eq!(messages(&book), [message], "{rate}");
        let d = &book.diagnostics[0];
        assert_eq!((d.code, d.labels[0].text.as_str()), (Code::SalesTax, label), "{rate}");
        assert_eq!(pointed_at(&book, d), rate, "it points at the rate");
        assert_eq!(rate_of(&book), None, "nothing is kept");
    };
    wrong("8.625", "`sales-tax 8.625`: a sales tax is a percentage", "not a percentage");
    wrong("a%", "`sales-tax a%`: a sales tax is a percentage", "not a percentage");
    wrong("8% or so", "`sales-tax 8% or so`: a sales tax is a percentage", "not a percentage");
    wrong("0%", "`sales-tax 0%`: a sales tax is above nothing", "nothing or less");
    wrong("-5%", "`sales-tax -5%`: a sales tax is above nothing", "nothing or less");
    wrong("100%", "`sales-tax 100%`: a sales tax is below 100%, the whole of the price", "100% or more");
    wrong("250%", "`sales-tax 250%`: a sales tax is below 100%, the whole of the price", "100% or more");
    let missing = said("sales-tax");
    assert_eq!(messages(&missing), ["`sales-tax` what rate?"]);
    assert_eq!(missing.diagnostics[0].labels[0].text, "a rate goes after this");
    assert!(missing.diagnostics[0].helps[0].message.contains("sales-tax 8.625%"));
}

fn rate_of(book: &Book) -> Option<Ratio> {
    book.sales_tax_rate(book.place("best-buy").unwrap())
}

#[test]
fn an_entitys_rate_is_checked_the_same_and_kept_only_under_an_entity() {
    let text = "base USD\nuse std\nentity me : person\n  checking : deposit\n    sales-tax 5%\nentity best-buy : store\n  sales-tax 100%\n  sales-tax 5%\nentity corner : store\n  sales-tax 5%\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["a deposit has no `sales-tax`", "`sales-tax 100%`: a sales tax is below 100%, the whole of the price", "`sales-tax` is said twice"]);
    assert_eq!(rate(&book, "corner"), Ratio::parse("5%"));
    assert_eq!(pointed_at(&book, &book.diagnostics[1]), "100%");
    assert_eq!(rate(&book, "checking"), None);

    let vault = "base USD\nuse std\nkind vault : asset\n  sales-tax 5%\n";
    assert_eq!(messages(&super::book(&[("b.ax", vault)])), ["a vault has no `sales-tax`"]);
}

const PURCHASES: &str = "base USD
use std
kind local : store
  sales-tax 8.625%
entity me : person
  checking : deposit
  visa : card
entity best-buy : local
entity trader-joes : grocer
entity acme : employer

2026-01-24 visa -> best-buy 1_739.13 USD
2026-01-25 checking -> trader-joes 84.20 USD
2026-01-26 acme -> checking 3_200 USD
2026-01-27 checking -> visa 100 USD
2026-01-28 best-buy -> visa 20 USD
2026-01-29 checking -> best-buy 0.05 USD
";

#[test]
fn a_flow_from_the_owner_to_a_party_with_a_sales_tax_holds_the_tax_its_amount_includes() {
    let book = book(&[("b.ax", PURCHASES)]);
    let tax = |row: usize| book.sales_tax(row).map(|q| q.display(2).to_string());
    let rows: Vec<Option<String>> = (0..book.flows.len()).map(tax).collect();
    // The laptop's 1,739.13 holds 138.09, and a price of 1,601.04. The refund from the store, the grocer's price, the pay
    // and the card payment hold none, and nor does 0.05, whose tax is under a quantum.
    assert_eq!(rows, [Some("138.09".to_owned()), None, None, None, None, None], "{:?}", errors(&book));
    assert_eq!(book.flows.amount[0] - book.sales_tax(0).unwrap(), Qty(160_104));
}

#[test]
fn a_flow_that_covers_days_shares_its_tax_as_it_shares_its_amount() {
    let text = "base USD
use std
kind local : store
  sales-tax 10%
entity me : person
  checking : deposit
entity landlord : local
2025-12-30..2026-01-02 checking -> landlord 330 USD
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(book.sales_tax(0), Some(Qty(3_000)), "330.00 includes 30.00");
    let year = |year| (book.recognized(0, Day::from_ymd(year, 1, 1).unwrap(), Day::from_ymd(year, 12, 31).unwrap()), book.sales_tax_in(0, year));
    assert_eq!((year(2025), year(2026)), ((Qty(16_500), Some(Qty(1_500))), (Qty(16_500), Some(Qty(1_500)))), "half in each year");
    assert_eq!(book.sales_tax_in(0, 2027), Some(Qty(0)));
}
