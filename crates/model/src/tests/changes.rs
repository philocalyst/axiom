//! What a place has from a day on: `DAY PLACE now SLOT VALUE` sets a slot, or a party's `sales-tax`, and the declared value
//! holds until then.

use axiom_syntax::{Diagnostic, Edit};

use super::*;
use crate::{At, Word};

const PERSON: &str = "base USD
use std
kind patient : person
  has coverage one of basic | plus | family
  has plan-day date optional
  has spare percent optional
  has aim purpose optional
  has partner person optional
  has dependants number
  dependants 0
entity me : patient
  born 1988-02-10
  blind false
  coverage basic
  checking : deposit
entity jordan : person
";

fn word(book: &Book, name: &str) -> Word {
    book.word(name).unwrap()
}

/// What `me` has for a slot on a day.
fn on(book: &Book, slot: &str, day: &str) -> Option<Value> {
    book.slot_on(ME, word(book, slot), super::day(day))
}

/// The text with the edit made.
fn made(text: &str, edit: &Edit) -> String {
    format!("{}{}{}", &text[..edit.span.start as usize], edit.text, &text[edit.span.end as usize..])
}

fn pointed_at<'b>(book: &'b Book, d: &Diagnostic) -> &'b str {
    book.text(At { file: d.labels[0].file, span: d.labels[0].span })
}

#[test]
fn a_slot_is_what_it_was_declared_until_the_day_a_line_changes_it_and_what_the_line_says_after() {
    let text = format!("{PERSON}2026-03-01 me now blind true\n2026-09-15 me now blind false\n");
    let book = book(&[("b.ax", &text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let blind = |day| on(&book, "blind", day);
    assert_eq!(blind("2020-01-01"), Some(Value::Bool(false)), "declared");
    assert_eq!(blind("2026-02-28"), Some(Value::Bool(false)), "the day before");
    assert_eq!(blind("2026-03-01"), Some(Value::Bool(true)), "from its day");
    assert_eq!(blind("2026-09-14"), Some(Value::Bool(true)));
    assert_eq!(blind("2026-09-15"), Some(Value::Bool(false)), "the next change");
    assert_eq!(blind("2030-01-01"), Some(Value::Bool(false)));
    // The facts themselves are not touched: the declared value is still the one `Facts::slot` gives.
    assert_eq!(book.slot(ME, word(&book, "blind")).map(|prop| prop.value), Some(Value::Bool(false)));
    // Another place has its own run.
    let jordan = book.place("jordan").unwrap();
    assert_eq!(book.slot_on(jordan, word(&book, "blind"), super::day("2026-04-01")), Some(Value::Bool(false)), "a default of the kind");
}

#[test]
fn changes_are_found_by_binary_search_in_any_order_they_are_written_and_in_any_file() {
    // Written out of order, across two files; the slot of one place and another's, and two slots of one place.
    let first = format!("{PERSON}2026-06-01 me now coverage family\n2026-02-01 me now coverage plus\n2026-04-01 jordan now blind true\n");
    let second = "2026-12-01 me now coverage basic\n2026-03-01 me now blind true\n";
    let book = book(&[("a.ax", &first), ("b.ax", second)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let coverage = |day| on(&book, "coverage", day).map(|v| match v {
        Value::Choice(word) => book.word_name(word).to_owned(),
        other => panic!("{other:?}"),
    });
    let days = [("2026-01-31", "basic"), ("2026-02-01", "plus"), ("2026-05-31", "plus"), ("2026-06-01", "family"), ("2026-11-30", "family"), ("2026-12-01", "basic")];
    for (day, want) in days {
        assert_eq!(coverage(day).as_deref(), Some(want), "{day}");
    }
    assert_eq!(on(&book, "blind", "2026-03-01"), Some(Value::Bool(true)), "the other slot is its own run");
    let jordan = book.place("jordan").unwrap();
    assert_eq!(book.slot_on(jordan, word(&book, "blind"), super::day("2026-03-31")), Some(Value::Bool(false)));
    assert_eq!(book.slot_on(jordan, word(&book, "blind"), super::day("2026-04-01")), Some(Value::Bool(true)));
    assert_eq!(book.changes.slot(jordan, word(&book, "coverage"), super::day("2026-04-01")), None, "a run only where one is said");
}

#[test]
fn a_slot_nothing_declared_has_a_value_from_the_day_a_line_gives_it() {
    let book = book(&[("b.ax", &format!("{PERSON}2026-05-01 me now plan-day 2026-09-30\n"))]);
    assert_eq!(on(&book, "plan-day", "2026-04-30"), None, "an optional slot nobody wrote is unset");
    assert_eq!(on(&book, "plan-day", "2026-05-01"), Some(Value::Day(super::day("2026-09-30"))));
}

#[test]
fn each_type_is_read_as_its_slot_is_declared() {
    let line = |slot: &str, value: &str| book(&[("b.ax", &format!("{PERSON}entity kid : patient\n2026-05-01 me now {slot} {value}\n"))]);
    let value = |slot: &str, v: &str| {
        let book = line(slot, v);
        assert_eq!(errors(&book), Vec::<String>::new(), "{slot} {v}");
        on(&book, slot, "2026-05-01")
    };
    assert_eq!(value("blind", "true"), Some(Value::Bool(true)));
    assert_eq!(value("spare", "4.5%"), Some(Value::Percent(Ratio::parse("4.5%").unwrap())));
    assert_eq!(value("dependants", "3"), Some(Value::Number(Ratio::parse("3").unwrap())));
    assert_eq!(value("born", "1990-01-02"), Some(Value::Day(super::day("1990-01-02"))));
    let book = line("aim", "#wages");
    assert_eq!(on(&book, "aim", "2026-05-01"), Some(Value::Purpose(book.purpose("wages").unwrap())));
    let book = line("partner", "jordan");
    assert_eq!(on(&book, "partner", "2026-05-01"), Some(Value::Entity(book.place("jordan").unwrap())));
    let book = line("coverage", "plus");
    assert_eq!(on(&book, "coverage", "2026-05-01"), Some(Value::Choice(word(&book, "plus"))));
}

#[test]
fn a_value_that_is_not_of_the_slots_type_is_said_as_the_declaration_says_it() {
    let said = |slot: &str, value: &str| {
        let book = book(&[("b.ax", &format!("{PERSON}2026-05-01 me now {slot} {value}\n"))]);
        let d = book.diagnostics.iter().find(|d| d.code == Code::Slot).unwrap_or_else(|| panic!("{slot} {value}: {:?}", messages(&book))).clone();
        (book, d)
    };
    let (book, d) = said("blind", "maybe");
    assert_eq!(d.message, "`blind maybe`: write `true` or `false`");
    assert_eq!((d.labels[0].text.as_str(), pointed_at(&book, &d)), ("`blind` is `true` or `false`", "maybe"));
    assert_eq!(d.labels[1].text, "declared here", "and where the slot is declared");
    assert_eq!(on(&book, "blind", "2026-06-01"), Some(Value::Bool(false)), "nothing is kept");
    assert_eq!(said("born", "March").1.message, "`born March`: not a date: write it `2026-03-15`");
    assert_eq!(said("spare", "four").1.message, "`spare four`: not a percentage: write it `4.5%`");
    assert_eq!(said("aim", "#nothing").1.message, "`aim #nothing`: no purpose is called `#nothing`");
    assert_eq!(said("partner", "nobody").1.message, "`partner nobody`: no place is called `nobody`");
    assert_eq!(said("blind", "true true").1.message, "`blind true true`: `true` is not read after it");
}

#[test]
fn a_one_of_slot_offers_its_words_nearest_first_as_choices() {
    let text = format!("{PERSON}2026-05-01 me now coverage famly\n");
    let book = book(&[("b.ax", &text)]);
    let d = &book.diagnostics[0];
    assert_eq!(d.message, "`coverage famly`: it is one of `basic`, `plus`, `family`");
    let titles: Vec<&str> = d.helps.iter().map(|h| h.message.as_str()).collect();
    assert_eq!(titles, ["write `family`", "write `basic`", "write `plus`"], "the nearest, then the rest as declared");
    assert!(d.helps.iter().all(|h| !h.sure), "which word was meant is a choice");
    assert!(made(&text, &d.helps[0].edits[0]).ends_with("2026-05-01 me now coverage family\n"));
    // The declaration of a place says its words the same way.
    let declared = super::book(&[("b.ax", &PERSON.replace("coverage basic", "coverage basik"))]);
    let d = &declared.diagnostics[0];
    assert_eq!(d.helps[0].message, "write `basic`");
    assert!(made(&PERSON.replace("coverage basic", "coverage basik"), &d.helps[0].edits[0]).contains("  coverage basic\n"));
}

#[test]
fn a_line_that_names_no_slot_or_gives_no_value_is_said_with_what_the_place_has() {
    let said = |line: &str| {
        let book = book(&[("b.ax", &format!("{PERSON}{line}\n"))]);
        let d = book.diagnostics[0].clone();
        (book, d)
    };
    let (book, d) = said("2026-05-01 me now blnd true");
    assert_eq!((d.code, d.message.as_str()), (Code::Slot, "a patient has no `blnd`"));
    assert_eq!(pointed_at(&book, &d), "blnd");
    assert_eq!(d.helps[0].message, "did you mean `blind`?");
    let has = &d.helps.last().unwrap().message;
    assert!(has.starts_with("a patient has coverage, ") && ["born", "blind", "filing"].iter().all(|slot| has.contains(slot)), "its own and those it inherits: {has}");
    let (_, d) = said("2026-05-01 me now");
    assert_eq!(d.message, "`me` is now what?");
    assert!(d.helps[0].message.contains("2026-05-01 me now coverage VALUE"), "{:?}", d.helps);
    let (book, d) = said("2026-05-01 me now blind");
    assert_eq!(d.message, "`me now blind` what?");
    assert_eq!(pointed_at(&book, &d), "blind");
    // A place of no kind has no slot, and an account has no sales tax to change.
    let (_, d) = said("2026-05-01 checking now blind true");
    assert_eq!(d.message, "a deposit has no `blind`");
    let (_, d) = said("2026-05-01 checking now sales-tax 5%");
    assert_eq!(d.message, "a deposit has no `sales-tax`");
}

#[test]
fn two_lines_for_one_slot_on_one_day_are_an_error_with_either_to_remove() {
    let text = format!("{PERSON}2026-03-01 me now blind true\n2026-03-01 me now blind false\n2026-03-02 me now blind true\n");
    let book = book(&[("b.ax", &text)]);
    assert_eq!(messages(&book), ["`blind` of `me` is set twice on 2026-03-01"]);
    let d = &book.diagnostics[0];
    assert_eq!((d.code, d.labels[0].text.as_str(), d.labels[1].text.as_str()), (Code::Duplicate, "set again here", "first set here"));
    assert_eq!(pointed_at(&book, d), "2026-03-01 me now blind false");
    let kept = made(&text, &d.helps.iter().find(|h| h.message == "remove this line").unwrap().edits[0]);
    assert!(kept.ends_with("2026-03-01 me now blind true\n2026-03-02 me now blind true\n"), "{kept}");
    let other = made(&text, &d.helps.iter().find(|h| h.message == "remove the first line").unwrap().edits[0]);
    assert!(other.ends_with("2026-03-01 me now blind false\n2026-03-02 me now blind true\n"), "{other}");
    assert_eq!(on(&book, "blind", "2026-03-01"), Some(Value::Bool(true)), "the first line is kept");
    // Two files say it as well; two slots on one day, or one slot on two days, are no repeat.
    let across = super::book(&[("a.ax", &format!("{PERSON}2026-03-01 me now blind true\n")), ("b.ax", "2026-03-01 me now blind true\n")]);
    assert_eq!(messages(&across), ["`blind` of `me` is set twice on 2026-03-01"]);
    let fine = super::book(&[("b.ax", &format!("{PERSON}2026-03-01 me now blind true\n2026-03-01 me now coverage plus\n2026-03-02 me now blind true\n"))]);
    assert_eq!(messages(&fine), Vec::<&str>::new());
}

// ─── Sales tax ──────────────────────────────────────────────────────────────────────────────────────────────────────

const STORE: &str = "base USD
use std
kind local : store
  sales-tax 8.625%
entity me : person
  checking : deposit
entity best-buy : local
entity corner : store
entity trader-joes : grocer
";

#[test]
fn a_sales_tax_is_the_declared_rate_until_a_day_and_the_new_rate_from_it() {
    let text = format!("{STORE}2026-06-30 checking -> best-buy 1_086.25 USD\n2026-07-01 best-buy now sales-tax 9.125%\n2026-07-01 checking -> best-buy 1_091.25 USD\n2026-12-31 checking -> best-buy 1_091.25 USD\n");
    let book = book(&[("b.ax", &text)]);
    assert_eq!(errors(&book), Vec::<String>::new(), "no longer not-yet");
    let tax = |row: usize| book.sales_tax(row).map(|q| q.display(2).to_string());
    // 1,086.25 over 1.08625 is 1,000.00, so 86.25 is tax; 1,091.25 over 1.09125 is 1,000.00, so 91.25 is.
    assert_eq!([tax(0), tax(1), tax(2)], [Some("86.25".to_owned()), Some("91.25".to_owned()), Some("91.25".to_owned())]);
    let best = book.place("best-buy").unwrap();
    assert_eq!(book.sales_tax_on(best, day("2026-06-30")), Ratio::parse("8.625%"));
    assert_eq!(book.sales_tax_on(best, day("2026-07-01")), Ratio::parse("9.125%"));
    assert_eq!(book.sales_tax_rate(best), Ratio::parse("8.625%"), "the declared rate is the one the facts keep");
    assert_eq!(book.sales_tax_on(book.place("trader-joes").unwrap(), day("2026-07-01")), None);
}

#[test]
fn a_party_with_no_sales_tax_has_one_from_the_day_it_is_given_and_a_run_may_have_many() {
    let text = format!("{STORE}2026-01-10 checking -> corner 100 USD\n2026-02-01 corner now sales-tax 10%\n2026-02-10 checking -> corner 110 USD\n2026-03-01 corner now sales-tax 20%\n2026-03-10 checking -> corner 120 USD\n2026-03-11 checking -> best-buy 100 USD\n");
    let book = book(&[("b.ax", &text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let tax = |row: usize| book.sales_tax(row).map(|q| q.display(2).to_string());
    assert_eq!([tax(0), tax(1), tax(2), tax(3)], [None, Some("10.00".to_owned()), Some("20.00".to_owned()), Some("7.94".to_owned())]);
}

#[test]
fn a_rate_that_is_not_one_is_said_as_the_declaration_says_it() {
    let said = |rate: &str| {
        let book = book(&[("b.ax", &format!("{STORE}2026-07-01 best-buy now sales-tax {rate}\n"))]);
        (book.diagnostics[0].clone(), book)
    };
    let (d, book) = said("100%");
    assert_eq!((d.code, d.message.as_str()), (Code::SalesTax, "`sales-tax 100%`: a sales tax is below 100%, the whole of the price"));
    assert_eq!(pointed_at(&book, &d), "100%");
    assert_eq!(book.sales_tax_on(book.place("best-buy").unwrap(), day("2026-08-01")), Ratio::parse("8.625%"), "nothing is kept");
    assert_eq!(said("9").0.message, "`sales-tax 9`: a sales tax is a percentage");
    assert_eq!(said("").0.message, "`best-buy now sales-tax` what?");
    let twice = super::book(&[("b.ax", &format!("{STORE}2026-07-01 best-buy now sales-tax 9%\n2026-07-01 best-buy now sales-tax 10%\n"))]);
    assert_eq!(messages(&twice), ["the `sales-tax` of `best-buy` is set twice on 2026-07-01"]);
}
