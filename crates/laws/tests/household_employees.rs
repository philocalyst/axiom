//! The taxes on household employees (Schedule H), each figure worked by hand from the sources `us` cites: social security tax of 12.4% and
//! Medicare tax of 2.9% (both shares) on the cash wages of each employee paid the threshold of the year or more, up to the wage base
//! for social security, and the federal unemployment tax of 0.6% on the first 7,000 USD of each employee's pay when 1,000 USD was paid in
//! a quarter of the year or the year before. The pay of a spouse, a child under 21 and a parent is left out, and the pay of someone under
//! 18 is left out of the first.
//!
//! The resident is single and born in 1980 with no income but what she pays: the taxes are the whole of her other taxes.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

fn build(rest: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\n\
         entity me : person\n  born 1980-04-12\n  filing single\n  lives us\n  checking : deposit\n\n{rest}\n\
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

const NANNY: &str = "entity nanny : household-employee\n  owner me\n";

/// `amount` USD to the nanny on the first of each month of the year, `months` of them.
fn monthly(year: i32, amount: u32, months: u32) -> String {
    (1..=months).map(|m| format!("{year}-{m:02}-01 checking -> nanny {amount} USD #household-wages\n")).collect()
}

#[test]
fn an_employee_paid_over_the_threshold_has_both_shares_of_social_security_and_medicare_and_the_unemployment_tax_on_7000() {
    let book = build(NANNY, &monthly(2025, 2_500, 12));
    let outcome = year(&book);
    // 30,000 USD: social security 12.4% is 3,720.00, Medicare 2.9% is 870.00, and 0.6% of the first 7,000 USD is 42.00: 4,632.00.
    figures(&book, &outcome, 2025, &[
        ("household-social-security-wages", "30000.00"),
        ("household-medicare-wages", "30000.00"),
        ("household-futa-wages", "7000.00"),
        ("household-employment-tax", "4632.00"),
        ("other-taxes", "4632.00"),
        ("total-tax", "4632.00"),
    ]);
}

#[test]
fn an_employee_paid_less_than_the_threshold_has_no_social_security_and_the_unemployment_tax_depends_on_the_quarter() {
    // 2,700 USD in three payments of 900 USD in three quarters: below 2,800 USD, and no quarter reached 1,000 USD: nothing.
    let book = build(NANNY, "2025-02-01 checking -> nanny 900 USD #household-wages\n2025-05-01 checking -> nanny 900 USD #household-wages\n2025-08-01 checking -> nanny 900 USD #household-wages\n");
    figures(&book, &year(&book), 2025, &[("household-social-security-wages", "none"), ("household-employment-tax", "none")]);
    // 2,700 USD with 1,500 USD in the first quarter: the unemployment tax is due on all of it, 0.6% of 2,700 USD, 16.20 USD.
    let book = build(NANNY, "2025-02-01 checking -> nanny 1_500 USD #household-wages\n2025-08-01 checking -> nanny 1_200 USD #household-wages\n");
    figures(&book, &year(&book), 2025, &[("household-social-security-wages", "none"), ("household-futa-wages", "2700.00"), ("household-employment-tax", "16.20")]);
    // 2,800 USD is the threshold of 2025: 12.4% is 347.20, 2.9% is 81.20, and 0.6% is 16.80: 445.20 USD.
    let book = build(NANNY, "2025-02-01 checking -> nanny 2_800 USD #household-wages\n");
    figures(&book, &year(&book), 2025, &[("household-social-security-wages", "2800.00"), ("household-employment-tax", "445.20")]);
    // A quarter of the year before counts for the unemployment tax too: 500 USD in 2025 after 1,200 USD in 2024 is 3.00 USD.
    let book = build(NANNY, "2024-05-01 checking -> nanny 1_200 USD #household-wages\n2025-05-01 checking -> nanny 500 USD #household-wages\n");
    figures(&book, &year(&book), 2025, &[("household-employment-tax", "3.00")]);
}

#[test]
fn the_threshold_is_the_coverage_threshold_of_the_year() {
    // 2,750 USD: over 2,700 USD in 2024 (341.00 + 79.75 + 16.50 = 437.25), under 2,800 USD in 2025 (16.50 only).
    let pay = |year: i32, amount: u32| format!("{year}-02-01 checking -> nanny {amount} USD #household-wages\n");
    let book = build(NANNY, &format!("{}{}", pay(2024, 2_750), pay(2025, 2_750)));
    let outcome = year(&book);
    figures(&book, &outcome, 2024, &[("household-employment-tax", "437.25")]);
    figures(&book, &outcome, 2025, &[("household-employment-tax", "16.50")]);
    // 2026: 3,000 USD is the threshold (372.00 + 87.00 + 18.00 = 477.00); 2,900 USD is under it (17.40).
    let book = build(NANNY, &pay(2026, 3_000));
    figures(&book, &year(&book), 2026, &[("household-employment-tax", "477.00")]);
    let book = build(NANNY, &pay(2026, 2_900));
    figures(&book, &year(&book), 2026, &[("household-employment-tax", "17.40")]);
}

#[test]
fn each_employee_is_judged_by_themself_and_the_wage_base_limits_social_security() {
    // 30,000 USD to one and 2,000 USD to another: social security and Medicare on the first alone, 4,590.00; the unemployment tax on
    // 7,000 + 2,000 USD, 54.00.
    let rest = format!("{NANNY}entity cook : household-employee\n  owner me\n");
    let book = build(&rest, &format!("{}2025-04-01 checking -> cook 2_000 USD #household-wages\n", monthly(2025, 2_500, 12)));
    figures(&book, &year(&book), 2025, &[("household-social-security-wages", "30000.00"), ("household-futa-wages", "9000.00"), ("household-employment-tax", "4644.00")]);
    // 200,000 USD: social security on the wage base of 2025, 176,100 USD (21,836.40), Medicare on all (5,800.00), and 42.00.
    let book = build(NANNY, "2025-02-01 checking -> nanny 200_000 USD #household-wages\n");
    figures(&book, &year(&book), 2025, &[("household-social-security-wages", "176100.00"), ("household-medicare-wages", "200000.00"), ("household-employment-tax", "27678.40")]);
}

#[test]
fn the_pay_of_family_and_of_someone_under_18_is_left_out_as_the_schedule_says() {
    let pay = "2025-03-01 checking -> nanny 10_000 USD #household-wages\n";
    // A spouse, a parent, and a child under 21 (born 2008): nothing at all. A child of 25 is an employee as any.
    for (slots, tax) in [
        ("  relation spouse\n", "none"),
        ("  relation parent\n", "none"),
        ("  relation child\n  born 2008-01-01\n", "none"),
        ("  relation child\n  born 2000-01-01\n", "1572.00"),
    ] {
        let book = build(&format!("entity nanny : household-employee\n  owner me\n{slots}"), pay);
        assert_eq!(tally(&book, &year(&book), 2025, "household-employment-tax"), tax, "{slots:?}");
    }
    // Someone under 18 at some time of the year (born 2010) has no social security or Medicare wages unless household work is their
    // principal occupation, but the unemployment tax is on their pay: 42.00. With the occupation: 1,240.00 + 290.00 + 42.00 = 1,572.00.
    let book = build("entity nanny : household-employee\n  owner me\n  born 2010-05-01\n", pay);
    figures(&book, &year(&book), 2025, &[("household-social-security-wages", "none"), ("household-employment-tax", "42.00")]);
    let book = build("entity nanny : household-employee\n  owner me\n  born 2010-05-01\n  principal-occupation true\n", pay);
    figures(&book, &year(&book), 2025, &[("household-employment-tax", "1572.00")]);
    // Someone who turned 18 on January 1, 2025 was not under 18 at any time of that year.
    let book = build("entity nanny : household-employee\n  owner me\n  born 2007-01-01\n", pay);
    figures(&book, &year(&book), 2025, &[("household-employment-tax", "1572.00")]);
}
