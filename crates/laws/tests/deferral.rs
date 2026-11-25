//! A 401(k) deferral that crosses the yearly limit: the first crossing is the flow reported.


use axiom_model::{At, Book, Source};
use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

fn fixture(replace: Option<(&str, &str)>) -> Book {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/over-deferral");
    let mut accounts = std::fs::read_to_string(dir.join("accounts.ax")).unwrap();
    if let Some((from, to)) = replace {
        accounts = accounts.replace(from, to);
    }
    let journal = std::fs::read_to_string(dir.join("journal.ax")).unwrap();
    Book::read(&[Source { path: "accounts.ax", text: &accounts }, Source { path: "journal.ax", text: &journal }])
}

#[test]
fn the_tenth_deferral_crosses_the_limit_and_is_reported_once() {
    let book = fixture(None);
    let (_, outcome) = run(&book, "2026-12-31");
    let broken: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::Warn).collect();
    assert_eq!(broken.len(), 1, "one report for the year, not one for each deferral after the tenth: {broken:?}");
    let d = broken[0];
    assert_eq!(d.severity, Severity::Warning, "an excess deferral is income, not a broken book");
    assert!(d.message.starts_with("401(k) deferrals over the yearly limit"), "{}", d.message);
    assert!(d.message.contains("25_000.00 USD of 24_500.00 USD in 2026"), "the total at the crossing: {}", d.message);
    let primary = d.primary().unwrap();
    let line = book.text(At { file: primary.file, span: primary.span });
    assert!(line.starts_with("2026-10-15"), "the crossing flow: {line}");
    assert_eq!(book.path(primary.file), "journal.ax");
    assert!(primary.text.contains("retirement's 2026 total to 25_000.00 USD, over 24_500.00 USD"), "{}", primary.text);
    let law_label = d.labels.iter().find(|l| !l.primary).unwrap();
    assert_eq!(book.path(law_label.file), "<us/401k>");
    assert_eq!(book.text(At { file: law_label.file, span: law_label.span }), "deferral-limit");
    assert!(d.notes[0].starts_with("Elective deferrals are capped for each person and calendar year"), "{:?}", d.notes);
    assert!(d.helps[0].message.starts_with("To fix: ask payroll to lower the deferral"), "{:?}", d.helps);
    // The year's reading is where the year ended: 30,000.00 of 24,500.00.
    let reading = outcome.readings.iter().find(|r| r.year == 2026).unwrap();
    assert_eq!((reading.counted, reading.limit), (usd(&book, "30000"), usd(&book, "24500")));
    assert_eq!(tally(&book, &outcome, 2026, "elective-deferrals"), "30000.00");
    assert_eq!(tally(&book, &outcome, 2026, "pretax"), "30000.00", "the kind's own law counts the deferrals as pre-tax");
}

#[test]
fn a_run_that_stops_before_the_crossing_has_not_crossed() {
    let book = fixture(None);
    let (_, outcome) = run(&book, "2026-10-14");
    assert!(outcome.diagnostics.iter().all(|d| d.code != Code::Warn));
    let reading = outcome.readings.iter().find(|r| r.year == 2026).unwrap();
    assert_eq!(reading.counted, usd(&book, "22500"));
    let table = axiom_laws::limits_report(&book, &outcome, 2026);
    assert!(table.contains("22_500.00 USD") && table.contains("2_000.00 USD") && table.contains("91.84%"), "{table}");
}

#[test]
fn the_catch_up_after_fifty_raises_the_limit() {
    let book = fixture(Some(("1988-04-12", "1970-04-12")));
    let (_, outcome) = run(&book, "2026-12-31");
    assert!(outcome.diagnostics.iter().all(|d| d.code != Code::Warn), "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    let reading = outcome.readings.iter().find(|r| r.year == 2026).unwrap();
    assert_eq!(reading.limit, usd(&book, "32500"), "24,500 and the 8,000 catch-up for age 50 and over");
    let table = axiom_laws::limits_report(&book, &outcome, 2026);
    assert!(table.contains("deferral-limit") && !table.contains("crossed"), "{table}");
}

#[test]
fn the_limit_report_puts_a_crossed_limit_first() {
    let book = fixture(None);
    let (_, outcome) = run(&book, "2026-12-31");
    let table = axiom_laws::limits_report(&book, &outcome, 2026);
    assert!(table.contains("-5_500.00 USD") && table.contains("122.45%") && table.contains("a limit crossed"), "{table}");
}
