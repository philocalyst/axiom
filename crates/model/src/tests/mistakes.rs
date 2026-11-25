//! The mistakes people actually make, each said with what was written, what the message underlines, and the fix or the
//! choices as the line they would make.

use axiom_syntax::Diagnostic;

use super::*;

fn accounts(base: &str) -> String {
    format!("base {base}\nuse std\n\nentity me : person\n  checking : deposit\nentity grocer #groceries\nentity landlord #rent\n")
}

/// The one error `line` makes in a book with a few accounts based in `base`, and the source it was read from.
fn mistake_in(base: &str, line: &str) -> (String, Diagnostic) {
    let source = format!("{}{line}\n", accounts(base));
    let found = errors_of(&book(&[("j.ax", &source)]));
    let [d] = &found[..] else { panic!("{line}: {found:#?}") };
    (source, d.clone())
}

fn errors_of(book: &Book) -> Vec<Diagnostic> {
    book.diagnostics.iter().filter(|d| d.severity == Severity::Error).cloned().collect()
}

/// Each help of `d` that edits the source, as (whether `axiom fix` may write it unasked, what it says, the line it makes).
fn mends(source: &str, d: &Diagnostic) -> Vec<(bool, String, String)> {
    let line = source[..d.primary().unwrap().span.start as usize].matches('\n').count();
    let mend = |help: &axiom_syntax::Help| {
        let mut edits: Vec<_> = help.edits.iter().collect();
        edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
        let mut mended = source.to_owned();
        for e in edits {
            mended.replace_range(e.span.range(), &e.text);
        }
        (help.sure, help.message.clone(), mended.lines().nth(line).unwrap().to_owned())
    };
    d.helps.iter().filter(|h| !h.edits.is_empty()).map(mend).collect()
}

/// Pins a mistake: `line` makes one error that says `message`, underlines `under`, and offers `helps`, each as (whether
/// `axiom fix` may write it unasked, what it says, the line it makes).
fn pins_in(base: &str, line: &str, message: &str, under: &str, helps: &[(bool, &str, &str)]) {
    let (source, d) = mistake_in(base, line);
    assert_eq!(d.message, message, "{d:#?}");
    assert_eq!(&source[d.primary().unwrap().span.range()], under, "{d:#?}");
    let expected: Vec<_> = helps.iter().map(|&(sure, said, made)| (sure, said.to_owned(), made.to_owned())).collect();
    assert_eq!(mends(&source, &d), expected, "{d:#?}");
}

fn pins(line: &str, message: &str, under: &str, helps: &[(bool, &str, &str)]) {
    pins_in("USD", line, message, under, helps);
}

// ─── Amounts ────────────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_number_run_into_its_commodity_is_two_words() {
    let fixed = [(true, "write `45.20 USD`", "2026-01-06 checking -> grocer 45.20 USD")];
    pins("2026-01-06 checking -> grocer 45.20USD", "`45.20USD` has no space between the number and its commodity", "45.20USD", &fixed);
    pins("2026-01-06 checking -> grocer -45.20USD", "`-45.20USD` has no space between the number and its commodity", "-45.20USD", &[(true, "write `-45.20 USD`", "2026-01-06 checking -> grocer -45.20 USD")]);
    pins("2026-01-06 checking -> grocer (45.20USD)", "`45.20USD` has no space between the number and its commodity", "45.20USD", &[(true, "write `45.20 USD`", "2026-01-06 checking -> grocer (45.20 USD)")]);
}

#[test]
fn a_commodity_before_its_number_goes_after_it() {
    let fixed = [(true, "write `45.20 USD`", "2026-01-06 checking -> grocer 45.20 USD")];
    pins("2026-01-06 checking -> grocer USD45.20", "`USD45.20` has its commodity before the number", "USD45.20", &fixed);
    pins("2026-01-06 checking -> grocer USD 45.20", "`USD 45.20` has its commodity before the number", "USD 45.20", &fixed);
}

#[test]
fn a_sign_for_a_commodity_is_the_commodity_it_stands_for() {
    let message = |written: &str, commodity: &str| format!("an amount is written `{written} {commodity}`: the commodity after the number");
    for (written, sign, commodity) in [("$45.20", "45.20", "USD"), ("45.20$", "45.20", "USD"), ("€12", "12", "EUR"), ("12 €", "12", "EUR"), ("£3.50", "3.50", "GBP"), ("¥500", "500", "JPY")] {
        let made = format!("2026-01-05 checking -> grocer {sign} {commodity}");
        let said = format!("write `{sign} {commodity}`");
        pins(&format!("2026-01-05 checking -> grocer {written}"), &message(sign, commodity), written, &[(true, &said, &made)]);
    }
    pins("2026-01-05 checking -> grocer $45.20 USD", &message("45.20", "USD"), "$45.20", &[(true, "write `45.20 USD`", "2026-01-05 checking -> grocer 45.20 USD")]);
}

#[test]
fn a_sign_that_is_no_commodity_of_the_book_is_said_with_how_to_write_one() {
    let (source, d) = mistake_in("EUR", "2026-01-05 checking -> grocer ₹45.20");
    assert_eq!(d.message, "`₹45.20` names its commodity with a sign, and this book does not say which commodity `₹` is");
    assert_eq!(&source[d.primary().unwrap().span.range()], "₹45.20");
    assert_eq!(d.helps.iter().map(|h| (h.sure, h.message.as_str(), h.edits.len())).collect::<Vec<_>>(), [(false, "write the number and then the commodity's name, like `45.20 EUR`", 0)]);
}

#[test]
fn a_comma_that_groups_thousands_is_read_and_a_decimal_comma_is_said() {
    let book = book(&[("j.ax", &format!("{}2026-01-07 checking -> grocer 1,234.50 USD\n", accounts("USD")))]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let usd = book.unit("USD").unwrap();
    assert_eq!(Positions::new(&book.flows, Admit::ACTUAL).balance(book.place("grocer").unwrap(), usd, day("2026-01-07")), Qty(123_450));

    let message = "`1,5` has a decimal comma";
    pins("2026-01-07 checking -> grocer 1,5 USD", message, "1,5", &[(false, "write `1.5 USD`", "2026-01-07 checking -> grocer 1.5 USD")]);
    pins("2026-01-07 checking -> grocer 1.234,50 USD", "`1.234,50` has a decimal comma", "1.234,50", &[(false, "write `1234.50 USD`", "2026-01-07 checking -> grocer 1234.50 USD")]);
    pins("2026-01-07 checking -> grocer 1,23,456 USD", "`1,23,456` groups its digits irregularly", "1,23,456", &[]);
}

#[test]
fn an_amount_finer_than_its_commodity_offers_both_roundings() {
    let message = "`12.345 USD` has more than the 2 decimal places its commodity counts";
    let helps = [
        (false, "write `12.34 USD`, dropping the extra places", "2026-01-13 checking -> grocer 12.34 USD"),
        (false, "write `12.35 USD`, rounding the last place up", "2026-01-13 checking -> grocer 12.35 USD"),
    ];
    pins("2026-01-13 checking -> grocer 12.345 USD", message, "12.345", &helps);
    let negative = [
        (false, "write `-0.01 USD`, dropping the extra places", "2026-01-13 checking -> grocer -0.01 USD"),
        (false, "write `-0.02 USD`, rounding the last place up", "2026-01-13 checking -> grocer -0.02 USD"),
    ];
    pins("2026-01-13 checking -> grocer -0.0149 USD", "`-0.0149 USD` has more than the 2 decimal places its commodity counts", "-0.0149", &negative);
    let book = book(&[("j.ax", &format!("{}2026-01-13 checking -> grocer 12.340 USD\n", accounts("USD")))]);
    assert_eq!(errors(&book), Vec::<String>::new(), "extra places that are zeros say nothing");
}

#[test]
fn an_amount_that_is_not_all_there_says_where_it_goes_and_how_to_leave_it_to_a_statement() {
    let (source, d) = mistake_in("USD", "2026-01-19 checking -> grocer");
    assert_eq!(d.message, "an amount is missing here");
    assert_eq!(d.primary().unwrap().span.start as usize, source.trim_end().len(), "the amount goes at the end of the line");
    assert_eq!(mends(&source, &d), [(false, "leave it for a statement to say: `? USD`".to_owned(), "2026-01-19 checking -> grocer ? USD".to_owned())]);

    let (source, d) = mistake_in("EUR", "2026-01-19 checking -> grocer   // forgot it");
    assert_eq!(mends(&source, &d), [(false, "leave it for a statement to say: `? EUR`".to_owned(), "2026-01-19 checking -> grocer ? EUR   // forgot it".to_owned())], "the amount goes before the comment, in the book's own commodity");

    pins("2026-01-19 checking -> grocer \"milk\"", "an amount is missing here", "\"milk\"", &[(false, "leave it for a statement to say: `? USD`", "2026-01-19 checking -> grocer ? USD \"milk\"")]);
    pins("2026-01-19 checking -> grocer 12", "`12` is missing its commodity", "12", &[(false, "write `12 USD`", "2026-01-19 checking -> grocer 12 USD")]);
}

// ─── Arrows and the pieces of a flow ────────────────────────────────────────────────────────────────────────────────

#[test]
fn an_arrow_written_another_way_is_the_arrow_it_looks_like() {
    for (written, arrow) in [("=>", "->"), ("==>", "->"), ("-->", "->"), ("->>", "->"), ("→", "->"), ("<=", "<-"), ("<==", "<-"), ("<--", "<-"), ("<<-", "<-"), ("←", "<-")] {
        pins(
            &format!("2026-01-12 checking {written} grocer 12 USD"),
            &format!("`{written}` looks like an arrow, and Axiom writes one `{arrow}`"),
            written,
            &[(true, &format!("write `{arrow}`"), &format!("2026-01-12 checking {arrow} grocer 12 USD"))],
        );
    }
}

#[test]
fn two_places_with_no_arrow_between_them_are_offered_both_ways() {
    pins(
        "2026-01-14 checking grocer 12 USD",
        "`checking` and `grocer` need an arrow between them",
        "checking grocer",
        &[(false, "write `checking -> grocer`: from checking to grocer", "2026-01-14 checking -> grocer 12 USD"), (false, "write `checking <- grocer`: into checking from grocer", "2026-01-14 checking <- grocer 12 USD")],
    );
    let (_, d) = mistake_in("USD", "2026-01-14 checking grocr 12 USD");
    assert_eq!(d.message, "what happened to `checking`?", "a word that is no place is not guessed to be one");
}

// ─── Days ───────────────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_day_written_year_first_with_other_marks_is_the_day_with_dashes() {
    let fixed = [(true, "write `2026-01-17`", "2026-01-17 checking -> grocer 12 USD")];
    pins("2026/01/17 checking -> grocer 12 USD", "`2026/01/17` is a day written with slashes; Axiom writes `2026-01-17`", "2026/01/17", &fixed);
    pins("2026.01.17 checking -> grocer 12 USD", "`2026.01.17` is a day written with dots; Axiom writes `2026-01-17`", "2026.01.17", &fixed);
    pins("2026/1/17 checking -> grocer 12 USD", "`2026/1/17` is a day written with slashes; Axiom writes `2026-01-17`", "2026/1/17", &fixed);
    let one_digit = [(true, "write `2026-01-05`", "2026-01-05 checking -> grocer 12 USD")];
    pins("2026-1-5 checking -> grocer 12 USD", "`2026-1-5` is a day written with one-digit months or days; Axiom writes `2026-01-05`", "2026-1-5", &one_digit);
}

#[test]
fn a_day_written_for_another_country_is_mended_when_one_reading_is_a_day() {
    pins("01/17/2026 checking -> grocer 12 USD", "`01/17/2026` is a day written month first; Axiom writes `2026-01-17`", "01/17/2026", &[(true, "write `2026-01-17`", "2026-01-17 checking -> grocer 12 USD")]);
    pins("17.01.2026 checking -> grocer 12 USD", "`17.01.2026` is a day written day first; Axiom writes `2026-01-17`", "17.01.2026", &[(true, "write `2026-01-17`", "2026-01-17 checking -> grocer 12 USD")]);
    pins("03/03/2026 checking -> grocer 12 USD", "`03/03/2026` is a day written month first; Axiom writes `2026-03-03`", "03/03/2026", &[(true, "write `2026-03-03`", "2026-03-03 checking -> grocer 12 USD")]);
}

#[test]
fn a_day_that_is_two_days_in_two_countries_is_a_choice() {
    pins(
        "03/04/2026 checking -> grocer 12 USD",
        "`03/04/2026` is `2026-03-04` read month first, and `2026-04-03` read day first",
        "03/04/2026",
        &[(false, "write `2026-03-04`: the month comes first", "2026-03-04 checking -> grocer 12 USD"), (false, "write `2026-04-03`: the day comes first", "2026-04-03 checking -> grocer 12 USD")],
    );
}

#[test]
fn a_two_digit_year_is_a_choice_with_the_help_that_a_year_is_written_in_full() {
    let (source, d) = mistake_in("USD", "26-01-16 checking -> grocer 12 USD");
    assert_eq!(d.message, "`26-01-16` has a two-digit year");
    assert_eq!(&source[d.primary().unwrap().span.range()], "26-01-16");
    assert_eq!(mends(&source, &d), [(false, "write `2026-01-16`".to_owned(), "2026-01-16 checking -> grocer 12 USD".to_owned())]);
    assert_eq!(d.helps.iter().filter(|h| h.edits.is_empty()).map(|h| h.message.as_str()).collect::<Vec<_>>(), ["a year is written in full, with four digits"]);
}

#[test]
fn a_day_written_another_way_that_is_no_day_in_any_reading_is_said_without_a_fix() {
    let (source, d) = mistake_in("USD", "2026/13/45 checking -> grocer 12 USD");
    assert_eq!(d.message, "`2026/13/45` is not a day");
    assert_eq!(&source[d.primary().unwrap().span.range()], "2026/13/45");
    assert_eq!(mends(&source, &d), []);
    assert_eq!(d.helps.iter().map(|h| h.message.as_str()).collect::<Vec<_>>(), ["a day is written year, month, day, with dashes: `2026-03-15`"]);
}

#[test]
fn a_time_of_day_is_removed_since_a_day_has_none() {
    let fixed = [(true, "remove `14:30`", "2026-01-05 checking -> grocer 5 USD")];
    pins("2026-01-05 14:30 checking -> grocer 5 USD", "`14:30` is a time of day, and a day in Axiom has none", "14:30", &fixed);
    pins("2026-01-05T14:30 checking -> grocer 5 USD", "`14:30` is a time of day, and a day in Axiom has none", "14:30", &fixed);
    pins("2026-01-05T14:30:00Z checking -> grocer 5 USD", "`14:30:00Z` is a time of day, and a day in Axiom has none", "14:30:00Z", &[(true, "remove `14:30:00Z`", "2026-01-05 checking -> grocer 5 USD")]);
    pins("2026-01-05T09:05:30.25+01:00 checking -> grocer 5 USD", "`09:05:30.25+01:00` is a time of day, and a day in Axiom has none", "09:05:30.25+01:00", &[(true, "remove `09:05:30.25+01:00`", "2026-01-05 checking -> grocer 5 USD")]);
}

// ─── Text and characters ────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_quote_never_closed_is_an_error_at_the_quote_closed_before_the_comment() {
    let quote = "2026-01-08 checking -> grocer 12 USD ";
    pins(&format!("{quote}\"unclosed"), "the quote opened here is never closed", "\"", &[(true, "close it at the end of the line", &format!("{quote}\"unclosed\""))]);
    pins(&format!("{quote}\"unclosed // later"), "the quote opened here is never closed", "\"", &[(true, "close it at the end of the line", &format!("{quote}\"unclosed\" // later"))]);
}

#[test]
fn a_character_that_means_nothing_is_said_and_not_dropped() {
    pins("2026-01-08 checking -> grocer 12 USD ~", "`~` means nothing here", "~", &[]);
}

#[test]
fn a_range_of_days_is_the_two_days_around_its_first_two_dots() {
    use crate::reader::days_between;
    assert_eq!(days_between("2025-11-03..2026-11-02"), Some(("2025-11-03", "2026-11-02")));
    assert_eq!(days_between("2026-11-02"), None);
    assert_eq!(days_between("2026.11.02"), None);
    assert_eq!(days_between("1..2..3"), Some(("1", "2..3")));
    assert_eq!(days_between("..."), Some(("", ".")));
    assert_eq!(days_between(".."), Some(("", "")));
    assert_eq!(days_between(""), None);
}
