//! Alimony under an old instrument (IRC §71 and §215 as they read before Public Law 115-97 §11051; Schedule 1, lines 2a and 19a) and the
//! credit for child and dependent care before the tax limits it (Form 2441, line 9c), each worked by hand from the sources `us` cites.
//!
//! The resident is single, born in 1980, with 5,000,000 USD in checking, and her pay is her income unless a test says more. 2025
//! single: the standard deduction is 15,750 USD, and the brackets 10% to 11,925 USD, 12% to 48,475 USD, 22% to 103,350 USD.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

/// A book of one resident under `us`, filing as `status`, with whatever else is declared in `rest`, and the
/// journal after it.
fn build(status: &str, rest: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\n\
         entity me : person\n  born 1980-04-12\n  filing {status}\n  lives us\n  checking : deposit\n\
         entity acme : employer\nentity vendor : merchant\n\n{rest}\n\
         opening 2023-12-31\n  checking 5_000_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

fn year(book: &Book) -> Outcome {
    let (_, outcome) = run(book, "2027-04-16");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect();
    assert!(faults.is_empty(), "{faults:?}");
    outcome
}

/// The figures of a year, each the dollars as text.
fn figures(book: &Book, outcome: &Outcome, year: i32, expected: &[(&str, &str)]) {
    for (name, want) in expected {
        assert_eq!(tally(book, outcome, year, name), *want, "{name} in {year}");
    }
}

fn pay(year: i32, amount: u32) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

// ─── Alimony ────────────────────────────────────────────────────────────────

#[test]
fn alimony_received_under_an_instrument_of_2018_is_income_and_under_a_later_one_is_none() {
    let rest = "entity old : former-spouse\n  instrument 2018-06-01\nentity new : former-spouse\n  instrument 2019-02-01\n";
    let journal = format!("{}2025-02-01 checking <- old 6_000 USD #alimony\n2025-08-01 checking <- old 6_000 USD #alimony\n2025-02-01 checking <- new 9_000 USD #alimony\n", pay(2025, 60_000));
    let book = build("single", rest, &journal);
    let outcome = year(&book);
    // 12,000 USD of the old instrument is income; the 9,000 USD of the new one is not. Total income 72,000 USD, taxable 72,000 -
    // 15,750 = 56,250: 1,192.50 + 12% of 36,550 (4,386.00) + 22% of 7,775 (1,710.50) = 7,289.00.
    figures(&book, &outcome, 2025, &[("alimony-received", "12000.00"), ("total-income", "72000.00"), ("agi", "72000.00"), ("income-tax", "7289.00")]);
    // Joint, at the same income: 72,000 less 31,500 is 40,500, 10% of 23,850 (2,385.00) and 12% of 16,650 (1,998.00).
    let book = build("joint", rest, &journal);
    figures(&book, &year(&book), 2025, &[("alimony-received", "12000.00"), ("income-tax", "4383.00")]);
}

#[test]
fn alimony_paid_is_deducted_until_a_modification_adopts_the_new_treatment() {
    let rest = "entity ex : former-spouse\n  instrument 2018-06-01\n";
    // 2,000 USD in February is deducted; the modification of July 1 expressly adopts the repeal, so the 3,000 USD of August is not.
    let journal = format!("{}2025-02-01 checking -> ex 2_000 USD #alimony\n2025-07-01 ex now adopts-tcja true\n2025-08-01 checking -> ex 3_000 USD #alimony\n", pay(2025, 80_000));
    let book = build("single", rest, &journal);
    let outcome = year(&book);
    figures(&book, &outcome, 2025, &[("alimony-paid", "2000.00"), ("adjustments", "2000.00"), ("agi", "78000.00")]);
    // Under an instrument of 2019 nothing is deducted.
    let book = build("single", "entity ex : former-spouse\n  instrument 2019-01-01\n", &format!("{}2025-02-01 checking -> ex 2_000 USD #alimony\n", pay(2025, 80_000)));
    figures(&book, &year(&book), 2025, &[("agi", "80000.00")]);
}

// ─── Child and dependent care before the tax limits it ──────────────────────

#[test]
fn the_credit_for_child_care_is_counted_before_the_limit_of_the_tax() {
    let rest = "entity kid : person\n  born 2020-05-05\n  claimed-by me\n";
    for (wages, tentative, allowed) in [(20_000, "960.00", "425.00"), (60_000, "600.00", "600.00")] {
        let journal = format!("{}2025-04-01 checking -> vendor 3_000 USD #childcare\n", pay(2025, wages));
        let book = build("single", rest, &journal);
        let outcome = year(&book);
        // 3,000 USD of care for one child. At 20,000 USD of income the percentage is 35% less 3 points (the income is over 15,000
        // by 5,000, three steps of 2,000 USD): 32%, 960 USD; the tax is only 425.00 (taxable income 4,250), so 425.00 is allowed.
        // At 60,000 USD it is 20%: 600 USD, and the tax of 5,071.50 allows all of it.
        figures(&book, &outcome, 2025, &[("child-care-credit-before-limit", tentative), ("child-care-credit", allowed)]);
    }
}
