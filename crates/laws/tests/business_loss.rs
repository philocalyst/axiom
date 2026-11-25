//! The limit on a business loss (IRC §461(l); Form 461) and the net operating loss it becomes (IRC §172), each figure worked by hand from
//! the sources `us` and `us/business` cite: the threshold of the year (Revenue Procedures 2023-34, 2024-40 and 2025-32), double for a
//! joint return, the excess added back to income, and the deduction of the loss in the years after, up to 80% of the taxable income
//! before it.
//!
//! The resident is born in 1980 and owns a studio that earns nothing and pays what a test says, so that its loss is the net profit.
//! Her pay is the only other income.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

fn build(status: &str, rest: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse us/business\n\n\
         entity me : person\n  born 1980-04-12\n  filing {status}\n  lives us\n  checking : deposit\n\
         entity acme : employer\nentity vendor : merchant\nentity studio : sole-proprietorship\n  owner me\n\n{rest}\n\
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

fn figures(book: &Book, outcome: &Outcome, year: i32, expected: &[(&str, &str)]) {
    for (name, want) in expected {
        assert_eq!(tally(book, outcome, year, name), *want, "{name} in {year}");
    }
}

fn pay(year: i32, amount: u32) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

/// A loss of `amount` USD in `year`: the studio paid that for what it uses.
fn loss(year: i32, amount: u32) -> String {
    format!("{year}-06-01 checking -> vendor {amount} USD #business-expense\n")
}

#[test]
fn a_business_loss_over_the_threshold_is_added_back_and_carried_as_a_net_operating_loss() {
    let book = build("single", "", &format!("{}{}", pay(2025, 100_000), loss(2025, 400_000)));
    let outcome = year(&book);
    // The loss is 400,000 USD; the threshold of 2025 is 313,000 USD (Form 461, line 15), so 87,000 USD is the excess business loss,
    // added to income (Schedule 1, line 8p): 100,000 - 400,000 + 87,000 = -213,000 USD. It is the net operating loss carried on.
    figures(&book, &outcome, 2025, &[("net-profit", "-400000.00"), ("excess-business-loss", "87000.00"), ("total-income", "-213000.00"), ("nol-carried", "87000.00"), ("nol-deduction", "none")]);
}

#[test]
fn a_loss_within_the_threshold_is_no_excess_and_the_threshold_depends_on_the_year_and_the_status() {
    // The threshold: 305,000 USD in 2024, 313,000 USD in 2025, 256,000 USD in 2026; double for a joint return.
    for (status, year_, loss_, excess) in [
        ("single", 2025, 300_000, "none"),
        ("single", 2025, 313_000, "none"),
        ("single", 2024, 400_000, "95000.00"),
        ("single", 2026, 300_000, "44000.00"),
        ("joint", 2025, 700_000, "74000.00"),
        ("joint", 2026, 600_000, "88000.00"),
        ("joint", 2024, 610_000, "none"),
        ("separate", 2025, 400_000, "87000.00"),
        ("head-of-household", 2026, 256_001, "1.00"),
    ] {
        let book = build(status, "", &loss(year_, loss_));
        assert_eq!(tally(&book, &year(&book), year_, "excess-business-loss"), excess, "{status} {year_} {loss_}");
    }
}

#[test]
fn the_loss_carried_is_deducted_up_to_80_percent_of_the_income_before_it_and_the_rest_is_carried_on() {
    let journal = format!("{}{}{}", pay(2025, 100_000), loss(2025, 400_000), pay(2026, 120_000));
    let book = build("single", "", &journal);
    let outcome = year(&book);
    // 2026: the pay of 120,000 USD less the standard deduction of 16,100 USD is 103,900 USD; 80% is 83,120 USD, less than the 87,000
    // USD carried. Adjusted gross income is 120,000 - 83,120 = 36,880 USD, and 3,880 USD are carried to 2027.
    figures(&book, &outcome, 2026, &[("nol-deduction", "83120.00"), ("agi", "36880.00"), ("nol-carried", "3880.00")]);
    // With 300,000 USD of pay, 80% of the 283,900 USD is 227,120: all 87,000 USD is deducted, and none is carried.
    let journal = format!("{}{}{}", pay(2025, 100_000), loss(2025, 400_000), pay(2026, 300_000));
    let book = build("single", "", &journal);
    figures(&book, &year(&book), 2026, &[("nol-deduction", "87000.00"), ("agi", "213000.00"), ("nol-carried", "none")]);
}

#[test]
fn a_loss_the_book_brings_from_before_is_deducted_the_same_way() {
    // A project law counts 50,000 USD carried from 2025 (a year the book has pay in): in 2026 80% of 60,000 - 16,100 = 43,900 USD is 35,120 USD; 14,880 USD remain.
    let rest = "law earlier-loss\n  each year closing 04-15\n  when year == 2025\n  count 50_000 USD as nol-carried\n";
    let book = build("single", rest, &format!("{}{}", pay(2025, 1_000), pay(2026, 60_000)));
    figures(&book, &year(&book), 2026, &[("nol-deduction", "35120.00"), ("agi", "24880.00"), ("nol-carried", "14880.00")]);
    // A joint return has the standard deduction of 32,200 USD: 80% of 60,000 - 32,200 = 27,800 is 22,240 USD.
    let book = build("joint", rest, &format!("{}{}", pay(2025, 1_000), pay(2026, 60_000)));
    figures(&book, &year(&book), 2026, &[("nol-deduction", "22240.00"), ("agi", "37760.00"), ("nol-carried", "27760.00")]);
}
