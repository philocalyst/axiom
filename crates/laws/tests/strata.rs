//! Laws that read what other laws count are judged on the flows in the order the flows come, whatever the strata they
//! are evaluated in and whichever thread does it.
//!
//! The probe book has one resident and four paychecks of 400.00 USD, a month apart. Each test adds project laws that count
//! and read tallies, and looks at the flow the first requirement broken was written on.


use axiom_testkit::*;

const ROOT: &str = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us\n  checking : deposit\n\nentity acme : employer\n";
const PAY: &str = "2026-02-01 checking <- acme 400 USD #wages\n2026-03-01 checking <- acme 400 USD #wages\n2026-04-01 checking <- acme 400 USD #wages\n2026-05-01 checking <- acme 400 USD #wages\n";

/// A law over the paychecks: counts `count` into a tally, and requires `require` of what it reads.
fn law(name: &str, count: Option<(&str, &str)>, require: Option<&str>) -> String {
    let mut text = format!("law {name}\n  on in\n  when purpose is #wages\n");
    if let Some((amount, tally)) = count {
        text += &format!("  count {amount} as {tally}\n");
    }
    if let Some(cap) = require {
        text += &format!("  require {cap} \"{name} over\"\n");
    }
    text + "\n"
}

/// The days of the paychecks the requirements of the project laws were broken on, by law.
fn broken_on(laws: &[String]) -> Vec<(String, String)> {
    let book = inline(&[("book.ax", &format!("{ROOT}{}", laws.concat())), ("journal.ax", PAY)]);
    let (_, outcome) = run(&book, "2026-12-31");
    let mut broken: Vec<(String, String)> = outcome
        .diagnostics
        .iter()
        .filter(|d| d.code == axiom_syntax::Code::Require)
        .map(|d| {
            let line = d.primary().expect("a broken requirement is found on a line").span.start as usize;
            let day = &PAY[PAY[..line].rfind('\n').map_or(0, |n| n + 1)..][..10];
            (d.message.split(" over").next().unwrap_or_default().to_owned(), day.to_owned())
        })
        .collect();
    broken.sort();
    broken
}

#[test]
fn a_law_reads_what_the_laws_before_it_counted_on_the_same_flow() {
    let counter = law("counter", Some(("amount", "seen")), None);
    let watcher = law("watcher", None, Some("value(tally(seen), USD) <= 1_000 USD"));
    // The counter is asked first on every flow, so on the third the watcher sees 1,200.00 USD already.
    assert_eq!(broken_on(&[counter.clone(), watcher.clone()]), [("watcher".to_owned(), "2026-04-01".to_owned())]);
    // Asked before the counter, the watcher sees on a flow only what the flows before it counted.
    assert_eq!(broken_on(&[watcher, counter]), [("watcher".to_owned(), "2026-05-01".to_owned())]);
}

#[test]
fn laws_that_read_what_each_other_count_see_one_total() {
    // `many` counts twice what `few` does, into the same tally, and `few` is held to 1,500.00 USD of it.
    let few = law("few", Some(("amount", "pool")), Some("value(tally(pool), USD) <= 1_500 USD"));
    let many = law("many", Some(("amount * 2", "pool")), None);
    // After the first paycheck the pool holds 1,200.00 USD, so the second (400.00 more) takes it past the cap.
    assert_eq!(broken_on(&[few.clone(), many.clone()]), [("few".to_owned(), "2026-03-01".to_owned())]);
    // Counted alone, the cap is not reached until the fourth.
    assert_eq!(broken_on(&[few]), [("few".to_owned(), "2026-05-01".to_owned())]);
}
