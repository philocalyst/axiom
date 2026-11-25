//! Income sourced to a system, and what a law reads of the part of the year: `here(x)`, `home(x)`,
//! `sourced(x, system)`, `days-home`, `months-home` and `days-in-year`, judged at the expression level against two
//! systems the project writes, so that the figures are those of the rules and not of any state's.

use axiom_laws::{Mode, Origin};
use axiom_model::Book;
use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

/// `toy` is where the resident lives for the first half of the year. It counts the pay it is asked about (`toy-pay`) and
/// closes the year by reading the portions of it.
const TOY: &str = "system toy\n\nuse std\n\n\
    law count-toy-pay\n  on in\n  when purpose is #wages\n  count amount as toy-pay\n\n\
    law close-toy\n  each year closing 04-15\n  count tally(toy-pay) as toy-all\n  count here(tally(toy-pay)) as toy-here\n  count home(tally(toy-pay)) as toy-home\n  count sourced(tally(toy-pay), far) as toy-from-far\n  count days-home as toy-days\n  count months-home as toy-months\n  count days-in-year as toy-year\n";

/// `far` is another state, where the resident never lives.
const FAR: &str = "system far\n\nuse std\n\n\
    law count-far-pay\n  on in\n  when purpose is #wages\n  count amount as far-pay\n\n\
    law close-far\n  each year closing 04-15\n  count here(tally(far-pay)) as far-here\n  count days-home as far-days\n";

/// A resident who lives in `toy` through June, and in `us` after, with these employers: `acme` works nowhere, `bluefin`
/// works in `toy`, `farco` in `far`. `pay` is the journal.
fn lived(lives: &str, pay: &str) -> Book {
    lived_in(TOY, lives, pay)
}

fn lived_in(toy: &str, lives: &str, pay: &str) -> Book {
    let book = format!(
        "base USD\nuse std\nuse us\nuse toy\n\nentity me : person\n  born 1990-01-01\n  filing single\n{lives}  checking : deposit\nentity acme : employer\nentity bluefin : employer\n  works-in toy\nentity farco : employer\n  works-in far\n"
    );
    inline(&[("toy.ax", toy), ("far.ax", FAR), ("book.ax", &book), ("journal.ax", pay)])
}

const MOVED: &str = "  lives toy from 2026-01-01 until 2026-06-30\n  lives us from 2026-07-01\n";

const PAY: &str = "2026-02-01 checking <- farco 700 USD #wages\n2026-03-01 checking <- acme 1_000 USD #wages\n2026-08-01 checking <- acme 2_000 USD #wages\n2026-09-01 checking <- bluefin 400 USD #wages\n";

fn figure(book: &Book, name: &str) -> String {
    let (_, outcome) = run(book, "2027-04-16");
    tally(book, &outcome, 2026, name)
}

#[test]
fn the_part_of_the_year_a_system_is_home_is_its_residence_and_the_income_sourced_to_it() {
    let book = lived(MOVED, PAY);
    assert_eq!(figure(&book, "toy-all"), "4100.00", "the whole year: `toy` governs all of it, for income is sourced to it");
    assert_eq!(figure(&book, "toy-home"), "1700.00", "what fell on the days of the residence: February and March");
    assert_eq!(figure(&book, "toy-here"), "2100.00", "those, and the September pay of an employer that works in `toy`");
    assert_eq!(figure(&book, "toy-from-far"), "700.00", "of the days at home, the pay of an employer that works in `far`");
}

#[test]
fn the_days_and_months_a_system_is_home_are_counted_from_its_stays() {
    let book = lived(MOVED, PAY);
    assert_eq!(figure(&book, "toy-days"), "181", "January to June of a year of 365 days");
    assert_eq!(figure(&book, "toy-months"), "6");
    assert_eq!(figure(&book, "toy-year"), "365");
    assert_eq!(figure(&book, "far-days"), "none", "`far` is nowhere the resident lives, and a count of none is not counted");
}

#[test]
fn a_stay_counts_a_month_when_it_covers_fifteen_days_of_it_and_overlapping_stays_count_each_day_once() {
    let book = lived("  lives toy from 2026-01-01 until 2026-07-14\n  lives toy from 2026-07-01 until 2026-08-15\n  lives us from 2026-08-16\n", PAY);
    assert_eq!(figure(&book, "toy-days"), "227", "January 1 to August 15, the stays that overlap in July counted once");
    assert_eq!(figure(&book, "toy-months"), "8", "January to July are covered, and August covers 15 days of its 31");
    let book = lived("  lives toy from 2026-01-01 until 2026-07-14\n  lives us from 2026-07-15\n", PAY);
    assert_eq!(figure(&book, "toy-months"), "6", "July has 14 days at home: not a month");
}

#[test]
fn a_system_income_is_sourced_to_files_for_the_year_it_is_sourced_in_and_no_other() {
    let book = lived("  lives us\n", "2026-02-01 checking <- farco 700 USD #wages\n2027-02-01 checking <- acme 100 USD #wages\n");
    let (_, outcome) = run(&book, "2028-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "far-here"), "700.00", "the pay of an employer that works in `far`, though no residence is there");
    assert_eq!(tally(&book, &outcome, 2026, "far-days"), "none", "nowhere at home: the days are none");
    assert_eq!(tally(&book, &outcome, 2027, "far-here"), "none", "nothing was sourced to `far` in 2027, so its return does not run");
}

#[test]
fn a_system_governs_by_a_source_in_the_year_of_the_income_and_by_a_residence_on_its_days() {
    let book = lived(MOVED, PAY);
    let (laws, _) = run(&book, "2027-04-16");
    let resident = laws.resident.as_ref().unwrap();
    let system = |name: &str| Origin::System(book.system(name).unwrap());
    // Before the laws are run the modes are the residences'; the sources are found with the flows.
    assert!(resident.home(system("toy"), day("2026-06-30")) && !resident.home(system("toy"), day("2026-07-01")));
    assert!(!resident.lives_under(system("far")));
    let sourced = resident.clone().sourced([(system("far"), 2026)]);
    assert!(sourced.governs(system("far"), day("2026-12-31")) && !sourced.governs(system("far"), day("2027-01-01")));
    assert!(!sourced.home(system("far"), day("2026-12-31")), "governing by a source is not being home");
    assert!(sourced.governing.iter().find(|g| g.system == system("far")).unwrap().modes.contains(&Mode::Source(2026)));
}

#[test]
fn the_counts_of_a_closing_law_are_of_the_year_and_in_no_portion_of_it() {
    let systems = "system toy\n\nuse std\n\n\
        law count-pay\n  on in\n  when purpose is #wages\n  count amount as pay\n\n\
        law add-bonus\n  each year closing 04-15\n  count 500 USD as pay\n\n\
        law read\n  each year closing 04-15\n  count tally(pay) as all\n  count here(tally(pay)) as here\n";
    let text = "base USD\nuse std\nuse toy\n\nentity me : person\n  filing single\n  lives toy\n  checking : deposit\nentity acme : employer\n";
    let book = inline(&[("systems.ax", systems), ("book.ax", text), ("journal.ax", "2026-03-01 checking <- acme 1_000 USD #wages\n")]);
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "all"), "1500.00", "the year's tally has the closing law's bonus");
    assert_eq!(tally(&book, &outcome, 2026, "here"), "1000.00", "but the part of it counted on days has only the pay");
}

fn check(laws: &str) -> Vec<axiom_syntax::Diagnostic> {
    let text = "base USD\nuse std\nuse toy\n\nentity me : person\n  filing single\n  lives toy\n  checking : deposit\n";
    let book = inline(&[("systems.ax", laws), ("book.ax", text)]);
    axiom_laws::compile(&book).1.into_iter().filter(|d| d.severity == Severity::Error).collect()
}

#[test]
fn a_portion_of_a_tally_that_only_closing_laws_count_is_an_error_that_says_so() {
    let errors = check("system toy\n\nuse std\n\nlaw year\n  each year closing 04-15\n  count 5 USD as line\n\nlaw read\n  each year closing 04-15\n  count here(tally(line)) as copy\n");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, Code::Portion);
    assert!(errors[0].message.contains("counted only by laws that close a year"), "{}", errors[0].message);
}

#[test]
fn a_portion_of_a_tally_is_not_read_by_a_law_of_flows() {
    let errors = check("system toy\n\nuse std\n\nlaw pay\n  on in\n  when purpose is #wages\n  count amount as pay\n  count home(tally(pay)) as copy\n");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, Code::Portion);
    assert!(errors[0].message.contains("a law of flows cannot tell"), "{}", errors[0].message);
}

#[test]
fn a_system_named_wrongly_is_said_with_the_nearest_names() {
    let errors = check("system toy\n\nuse std\n\nlaw pay\n  on in\n  when purpose is #wages\n  count amount as pay\n\nlaw read\n  each year closing 04-15\n  count sourced(tally(pay), us/nj) as copy\n  count sourced(tally(pay), us/n) as other\n");
    assert_eq!(errors.len(), 1, "us/nj is a system, us/n is not: {errors:?}");
    assert_eq!(errors[0].code, Code::UnknownName);
    assert!(errors[0].message.contains("no system is called `us/n`"), "{}", errors[0].message);
    assert!(errors[0].helps.iter().any(|h| h.edits.iter().any(|e| e.text.starts_with("us/n"))), "a did-you-mean among the systems");
}

#[test]
fn a_slot_that_names_a_system_is_typed_and_a_wrong_name_comes_with_the_nearest_systems() {
    let text = "base USD\nuse std\nentity acme : employer\n  works-in us/ny\nentity bad : employer\n  works-in us/nyy\n";
    let book = inline(&[("book.ax", text)]);
    let errors: Vec<_> = book.diagnostics.iter().filter(|d| d.severity == Severity::Error).collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "`works-in us/nyy`: no system is called `us/nyy`");
    assert!(errors[0].helps.iter().any(|h| h.message == "write `us/ny`"), "the nearest system is a choice: {:?}", errors[0].helps);
    let acme = book.place("acme").unwrap();
    let word = book.known_slot(axiom_model::KnownSlot::WorksIn).unwrap();
    assert_eq!(book.slot_on(acme, word, day("2026-01-01")), Some(axiom_model::Value::System(book.system("us/ny").unwrap())));
}

#[test]
fn a_system_that_only_a_slot_names_is_read() {
    let text = "base USD\nuse std\nuse us\nentity me : person\n  filing single\n  lives us\n  checking : deposit\nentity acme : employer\n  works-in us/ny\n";
    let book = inline(&[("book.ax", text)]);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    assert!(diagnostics.iter().all(|d| d.severity != Severity::Error), "{diagnostics:?}");
    let ny = Origin::System(book.system("us/ny").unwrap());
    assert!(laws.system(ny).file.is_some(), "the laws of New York are read though nothing says `use us/ny`");
}

#[test]
fn a_local_is_read_again_in_each_portion_it_is_used_in() {
    // The lines are written once, as a `let`, and read whole, at home, here and from `far`: the local is looked through, and what
    // it read of the tallies is read in the portion. The plain local is not the portion's.
    let toy = "system toy\n\nuse std\n\nlaw count-toy-pay\n  on in\n  when purpose is #wages\n  count amount as toy-pay\n\n\
        law close-toy\n  each year closing 04-15\n  let lines = value(tally(toy-pay), USD)\n  let twice = lines + lines\n  count lines as a-whole\n  count here(lines) as b-here\n  count home(lines) as c-home\n  count sourced(lines, far) as d-from-far\n  count here(twice) as e-twice\n  count here(lines) + lines as f-both\n";
    let book = lived_in(toy, MOVED, PAY);
    assert_eq!(figure(&book, "a-whole"), "4100.00");
    assert_eq!(figure(&book, "b-here"), "2100.00");
    assert_eq!(figure(&book, "c-home"), "1700.00");
    assert_eq!(figure(&book, "d-from-far"), "700.00");
    assert_eq!(figure(&book, "e-twice"), "4200.00", "a local made of a local is looked through");
    assert_eq!(figure(&book, "f-both"), "6200.00", "the portion and the whole in one expression");
}

#[test]
fn a_portion_inside_a_portion_is_an_error_that_says_which_and_so_is_the_old_form_and_an_expression_with_no_tally() {
    let law = |body: &str| format!("system toy\n\nuse std\n\nlaw pay\n  on in\n  when purpose is #wages\n  count amount as pay\n\nlaw read\n  each year closing 04-15\n{body}");
    let errors = check(&law("  count here(home(tally(pay))) as copy\n"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("`here(...)` reads inside `home(...)`: a portion of a portion"), "{}", errors[0].message);
    let errors = check(&law("  let own = home(tally(pay))\n  count sourced(own, us/ny) as copy\n"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("`sourced(...)` reads inside `home(...)`"), "through the local it uses: {}", errors[0].message);
    let errors = check(&law("  count tally(pay, here) as copy\n"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].code, Code::Portion);
    assert!(errors[0].helps.iter().any(|h| h.edits.iter().any(|e| e.text == "here(tally(pay))")), "the fix writes the portion round the tally");
    let errors = check(&law("  count here(5 USD) as copy\n"));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains("reads no tally"), "{}", errors[0].message);
}
