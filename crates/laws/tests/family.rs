//! The credits for families and students, each worked by hand from the sourced figures of `us` at more than one income and
//! for the statuses where they differ: the child tax credit and the credit for other dependents with their phase-out and
//! the additional child tax credit, the earned income credit (checked against rows of the EIC Tables of the Instructions for
//! Form 1040), the credit for child and dependent care with the exclusion of dependent care benefits, the education
//! credits, the adoption credit, the credit for the elderly or the disabled, and the warnings about filing status.

use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

const HEAD: &str = "base USD\nuse std\nuse us\nuse us/529\n\n";

/// Money to pay from, in the account the pay goes to, and a 529 plan to pay tuition from.
const OPENING: &str = "opening 2023-12-31\n  checking 200_000 USD\n  college-fund 10_000 USD basis 10_000 USD since 2020-01-01\n";

/// A person filing as `status`, born `born`, with `under` lines under them, `rest` after the person (dependents, laws) and
/// the `journal`.
fn person(status: &str, born: &str, under: &str, rest: &str, journal: &str) -> Book {
    let text = format!(
        "{HEAD}entity me : person\n  born {born}\n  filing {status}\n  lives us\n  checking : deposit\n  college-fund : 529-plan\n    beneficiary me\n{under}\
         entity acme : employer\n  dcfsa : dependent-care-fsa\n    owner me\nentity daycare : org\nentity college : org\nentity agency : org\nentity bank : bank\n\
         {rest}"
    );
    inline(&[("book.ax", &text), ("journal.ax", &format!("{OPENING}{journal}"))])
}

/// A household of two filers, joint, with `under_me` lines under the first, `rest` after them and the `journal`.
fn household_of(under_me: &str, rest: &str, journal: &str) -> Book {
    let text = format!(
        "{HEAD}entity family : household\n  filing joint\n  lives us\nentity me : person\n  born 1988-02-10\n  member family\n{under_me}entity jordan : person\n  born 1987-06-21\n  member family\n\
         entity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\nentity daycare : org\nentity college : org\n{rest}"
    );
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 200_000 USD\n{journal}"))])
}

fn household(rest: &str, journal: &str) -> Book {
    household_of("", rest, journal)
}

/// A dependent of `me`, with `more` lines under them.
fn dependent(name: &str, born: &str, more: &str) -> String {
    format!("entity {name} : person\n  born {born}\n  claimed-by me\n{more}")
}

/// A dependent of the household.
fn child(name: &str, born: &str) -> String {
    format!("entity {name} : person\n  born {born}\n  claimed-by family\n")
}

fn pay(year: i32, amount: &str) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

/// The figures of `year` after it has closed, as text.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

#[track_caller]
fn one(book: &Book, year: i32, name: &str) -> String {
    figures(book, year, &[name]).remove(0)
}

// ─── The child tax credit and the credit for other dependents ───────────────────────────────────────────────────────

#[test]
fn the_child_tax_credit_falls_by_50_for_each_1000_or_part_over_200000_and_400000_joint() {
    let kid = dependent("kid", "2015-05-05", "");
    // (status, year, pay, the credit before the tax limits it): 2,200 USD in 2025 and 2026, 2,000 USD in 2024, less 50 USD
    // for each 1,000 USD, or part of it, that the adjusted gross income (the pay) is over 200,000 USD (Schedule 8812, lines 9 to 12).
    let cases = [
        ("single", 2025, "200_000", "2200.00"),
        ("single", 2025, "200_001", "2150.00"), // 1 USD over is one step: 50 USD
        ("single", 2025, "220_000", "1200.00"), // 20 steps: 1,000
        ("single", 2025, "243_000", "50.00"),   // 43 steps: 2,150
        ("single", 2025, "243_001", "none"),    // 44 steps: 2,200, all of it
        ("single", 2024, "210_000", "1500.00"), // 2,000 less 10 steps (500)
        ("single", 2024, "240_000", "none"),    // 40 steps: 2,000
        ("single", 2026, "201_500", "2100.00"), // 1,500 over is 2 steps: 100
        ("head-of-household", 2025, "230_000", "700.00"),
        ("surviving-spouse", 2025, "205_500", "1900.00"), // 5,500 over is 6 steps: 300
        ("separate", 2025, "230_000", "700.00"),
    ];
    for (status, year, wages, want) in cases {
        let book = person(status, "1988-04-12", "", &kid, &pay(year, wages));
        assert_eq!(one(&book, year, "child-credit-allowed"), want, "{status} {year} {wages}");
    }
    // A tax large enough takes it whole: 2025 single, 220,000 of pay, taxable 204,250: 42,423.00 USD of tax.
    let book = person("single", "1988-04-12", "", &kid, &pay(2025, "220_000"));
    assert_eq!(figures(&book, 2025, &["income-tax", "child-tax-credit", "additional-child-tax-credit"]), ["42423.00", "1200.00", "none"]);
    // Joint: 400,000 USD where the others have 200,000. Two children, 4,400 USD, and 20,500 over is 21 steps (1,050): 3,350 USD;
    // at 400,000 exactly nothing comes off.
    let kids = child("ada", "2015-05-05") + &child("ben", "2018-07-07");
    let book = household(&kids, "2025-03-01 joint-checking <- acme 420_500 USD #wages\n");
    assert_eq!(one(&book, 2025, "child-credit-allowed"), "3350.00");
    let book = household(&kids, "2025-03-01 joint-checking <- acme 400_000 USD #wages\n");
    assert_eq!(one(&book, 2025, "child-credit-allowed"), "4400.00");
}

#[test]
fn a_dependent_who_is_not_under_17_is_worth_500_and_income_excluded_abroad_is_added_back_to_the_income() {
    // One child under 17 (2,200 USD), a parent (500 USD) and a 17-year-old (born 2008-01-01, 17 on 2025-12-31: 500 USD), 60,000 USD of pay:
    // the credit is 3,200 USD and the tax, 60,000 - 15,750 = 44,250 taxable, 1,192.50 + 12% of 32,325 (3,879) = 5,071.50, takes it whole.
    let rest = format!("{}{}{}", dependent("kid", "2015-05-05", ""), dependent("mom", "1950-01-01", ""), dependent("teen", "2008-01-01", ""));
    let book = person("single", "1988-04-12", "", &rest, &pay(2025, "60_000"));
    assert_eq!(figures(&book, 2025, &["qualifying-children", "child-credit-allowed", "income-tax", "child-tax-credit"]), ["1", "3200.00", "5071.50", "3200.00"]);
    // Income excluded abroad (a project's, Schedule 1 line 8d) is no part of the adjusted gross income but is of the modified
    // one: 300,000 of pay and 100,000 excluded is an adjusted gross income of 200,000 and a modified one of 300,000. 100,000
    // over is 100 steps: 5,000 USD, more than the credit.
    let exclusion = "law exclusion\n  each year closing 04-15\n  count 100_000 USD as excluded-income\n";
    let book = person("single", "1988-04-12", "", &format!("{}{exclusion}", dependent("kid", "2015-05-05", "")), &pay(2025, "300_000"));
    assert_eq!(figures(&book, 2025, &["agi", "child-credit-allowed", "additional-child-tax-credit"]), ["200000.00", "none", "none"]);
}

#[test]
fn what_the_tax_cannot_use_of_the_child_tax_credit_is_paid_as_the_additional_credit_up_to_1700_and_15_percent_of_the_pay_over_2500() {
    let kid = dependent("kid", "2015-05-05", "");
    // (year, pay, tax, child tax credit, additional child tax credit). A single filer's tax is 10% of the taxable pay up to
    // 11,925 USD (11,600 in 2024) and 12% over.
    let cases = [
        (2025, "2_500", "none", "none", "none"),         // 15% of nothing
        (2025, "10_000", "none", "none", "1125.00"),     // no tax: 15% of 7,500
        (2025, "12_000", "none", "none", "1425.00"),     // 15% of 9,500
        (2025, "20_000", "425.00", "425.00", "1700.00"), // taxable 4,250: 425; the 1,775 left is more than 1,700 a child
        (2024, "12_000", "none", "none", "1425.00"),     // 2,000 USD, 15% of 9,500
        (2024, "20_000", "540.00", "540.00", "1460.00"), // taxable 20,000 - 14,600 = 5,400: 540; 2,000 - 540 = 1,460
        (2026, "12_000", "none", "none", "1425.00"),     // 2,200 USD, 1,700 a child
    ];
    for (year, wages, tax, credit, additional) in cases {
        let book = person("single", "1988-04-12", "", &kid, &pay(year, wages));
        assert_eq!(figures(&book, year, &["income-tax", "child-tax-credit", "additional-child-tax-credit"]), [tax, credit, additional], "{year} {wages}");
    }
}

#[test]
fn three_children_can_have_the_social_security_and_medicare_tax_in_place_of_the_15_percent() {
    // Single, 30,000 USD of pay, three children: taxable 14,250, tax 1,192.50 + 12% of 2,325 (279) = 1,471.50, the credit of
    // 6,600 USD takes it, and 5,128.50 is left. 15% of 27,500 is 4,125.00, and the most is 3 x 1,700 = 5,100.00: that is the
    // additional credit when the book does not know the payroll tax.
    let kids = format!("{}{}{}", dependent("ada", "2014-02-01", ""), dependent("ben", "2016-07-09", ""), dependent("cal", "2019-11-30", ""));
    let book = person("single", "1988-04-12", "", &kids, &pay(2025, "30_000"));
    assert_eq!(figures(&book, 2025, &["child-tax-credit", "additional-child-tax-credit"]), ["1471.50", "4125.00"]);
    // With 12,000 USD of payroll tax (a project's: the tax of the self-employed is as large as this next to their pay),
    // less the earned income credit of 6,640.00 (the printed row of the 2025 EIC Table), 5,360.00 is more than 4,125.00, and the
    // credit is the most, 5,100.00, the 1,700.00 a child.
    let payroll = "law payroll\n  each year closing 04-15\n  count 12_000 USD as payroll-taxes\n";
    let book = person("single", "1988-04-12", "", &format!("{kids}{payroll}"), &pay(2025, "30_000"));
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "additional-child-tax-credit"]), ["6640.00", "5100.00"]);
    // Two children do not read it: 4,400 less 1,471.50 is 2,928.50, and the limit is 3,400.00 (4,125.00 and 2 x 1,700).
    let two = format!("{}{}{payroll}", dependent("ada", "2014-02-01", ""), dependent("ben", "2016-07-09", ""));
    let book = person("single", "1988-04-12", "", &two, &pay(2025, "30_000"));
    assert_eq!(one(&book, 2025, "additional-child-tax-credit"), "2928.50");
}

// ─── The earned income credit ───────────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_earned_income_credit_is_what_the_eic_table_prints() {
    let kids = |n: usize| (0..n).map(|k| dependent(&format!("kid-{k}"), "2015-05-05", "")).collect::<String>();
    // Rows of the EIC Table of the Instructions for Form 1040 (2025: https://www.irs.gov/pub/irs-pdf/i1040gi.pdf; 2024:
    // https://www.irs.gov/pub/irs-prior/i1040gi--2024.pdf), single, head of household or qualifying surviving spouse:
    // (year, children, earned income = adjusted gross income, the credit printed).
    let single = [
        (2025, 0, "5_000", "384.00"),
        (2025, 0, "9_000", "649.00"), // the maximum, 7.65% of the earned income amount of 8,490
        (2025, 0, "20_000", "none"),  // over the completed phase-out of 19,104
        (2025, 1, "2_455", "842.00"), // the example of the table: 2,450 to 2,500 is 34% of 2,475
        (2025, 1, "20_000", "4328.00"),
        (2025, 1, "30_000", "3261.00"),
        (2025, 1, "35_000", "2462.00"),
        (2025, 1, "50_000", "65.00"),
        (2025, 1, "55_000", "none"),
        (2025, 2, "30_000", "5746.00"),
        (2025, 3, "35_000", "5587.00"),
        (2025, 3, "60_000", "322.00"),
        (2024, 1, "40_000", "1448.00"),
        (2024, 3, "55_000", "1027.00"),
    ];
    for (year, children, wages, want) in single {
        let book = person("single", "1988-04-12", "", &kids(children), &pay(year, wages));
        assert_eq!(one(&book, year, "earned-income-credit"), want, "{year}, {children} children, {wages}");
    }
    // Married filing jointly, the columns on the right of the same table: the threshold is higher.
    let family = |n: usize| (0..n).map(|k| child(&format!("kid-{k}"), "2015-05-05")).collect::<String>();
    let joint = [(2025, 0, "20_000", "473.00"), (2025, 2, "40_000", "5140.00"), (2025, 3, "55_000", "2875.00"), (2024, 3, "60_000", "1431.00")];
    for (year, children, wages, want) in joint {
        let book = household(&family(children), &format!("{year}-03-01 joint-checking <- acme {wages} USD #wages\n"));
        assert_eq!(one(&book, year, "earned-income-credit"), want, "joint {year}, {children} children, {wages}");
    }
    // 2026, where no table is printed, by the same rule: three children, 40,000 USD: 45% of 18,290 (8,230.50, 8,231) less
    // 21.06% of 40,025 - 23,890 (3,398.03) is 4,833; joint, none, 20,000: 7.65% of 8,680 (664) less 7.65% of 20,025 - 18,140
    // (144.20) is 520.
    let book = person("single", "1988-04-12", "", &kids(3), &pay(2026, "40_000"));
    assert_eq!(one(&book, 2026, "earned-income-credit"), "4833.00");
    let book = household("", "2026-03-01 joint-checking <- acme 20_000 USD #wages\n");
    assert_eq!(one(&book, 2026, "earned-income-credit"), "520.00");
}

#[test]
fn the_earned_income_credit_is_read_at_the_larger_income_and_is_none_over_the_investment_income_limit() {
    let kid = dependent("kid", "2015-05-05", "");
    // 30,000 USD of pay and 5,000 of interest: the adjusted gross income is 35,000, over the threshold of 23,350, so the credit is
    // the smaller of the rows of 30,000 (3,261) and of 35,000 (2,462).
    let interest = format!("{}2025-06-01 checking <- bank 5_000 USD #interest\n", pay(2025, "30_000"));
    let book = person("single", "1988-04-12", "", &kid, &interest);
    assert_eq!(figures(&book, 2025, &["agi", "earned-income-credit"]), ["35000.00", "2462.00"]);
    // Investment income over 11,950 USD (2025) is none: 12,730 of pay and 11,950 of interest are an income of 24,680, whose row
    // is 4,116 (4,328 less 15.98% of 24,675 - 23,350); 11,951 allows nothing.
    for (interest, want) in [("11_950", "4116.00"), ("11_951", "none")] {
        let journal = format!("{}2025-06-01 checking <- bank {interest} USD #interest\n", pay(2025, "12_730"));
        let book = person("single", "1988-04-12", "", &kid, &journal);
        assert_eq!(one(&book, 2025, "earned-income-credit"), want, "{interest} of interest");
    }
}

#[test]
fn a_filer_without_a_child_must_be_25_and_under_65_and_a_child_must_be_under_19_or_a_student_under_24_or_disabled() {
    // 8,000 USD of pay and no child: 7.65% of 8,025, 614 USD. Born on or before 2000-12-31 is 25 by the end of 2025 (born before
    // January 2, 2001), after 1960-12-31 is under 65 (the Instructions for Form 1040, Step 4).
    let cases = [
        ("2000-12-31", "614.00"),
        ("2001-01-01", "614.00"), // 25 on 2025-12-31, the day before the birthday
        ("2001-01-02", "none"),
        ("1961-01-01", "614.00"),
        ("1960-12-31", "none"),
    ];
    for (born, want) in cases {
        let book = person("single", born, "", "", &pay(2025, "8_000"));
        assert_eq!(one(&book, 2025, "earned-income-credit"), want, "born {born}");
    }
    // A child: under 19 is born after 2006-12-31, a student under 24 is born after 2001-12-31, a disabled child of any age.
    let children = [
        (dependent("a", "2006-06-01", ""), "none"), // 19 at the end of 2025, no student
        (dependent("a", "2007-01-01", ""), "4328.00"), // 18
        (dependent("a", "2002-06-01", "  student true\n"), "4328.00"), // 23 and a student
        (dependent("a", "2001-12-31", "  student true\n"), "none"), // 24
        (dependent("a", "1985-06-01", "  disabled true\n"), "4328.00"), // 40 and disabled
    ];
    for (kid, want) in children {
        let book = person("single", "1988-04-12", "", &kid, &pay(2025, "20_000"));
        assert_eq!(one(&book, 2025, "earned-income-credit"), want, "{kid}");
    }
}

#[test]
fn a_separate_return_has_the_credit_only_with_a_child_and_a_spouse_who_lived_apart() {
    let kid = dependent("kid", "2015-05-05", "");
    let book = person("separate", "1988-04-12", "", &kid, &pay(2025, "20_000"));
    assert_eq!(one(&book, 2025, "earned-income-credit"), "none");
    let book = person("separate", "1988-04-12", "  lived-apart true\n", &kid, &pay(2025, "20_000"));
    assert_eq!(one(&book, 2025, "earned-income-credit"), "4328.00", "the single table: IRC §32(d)(2)(B)");
    let book = person("separate", "1988-04-12", "  lived-apart true\n", "", &pay(2025, "8_000"));
    assert_eq!(one(&book, 2025, "earned-income-credit"), "none", "a separate return with no child has none, whoever it lived with");
}

#[test]
fn the_earned_income_credit_is_refundable_and_owed_back_as_a_refund() {
    // 5,000 USD of pay, one child: the credit is 1,709 (the row of the table), the tax is none, and the additional child tax
    // credit is 15% of 2,500 = 375.00: 2,084.00 is paid.
    let book = person("single", "1988-04-12", "", &dependent("kid", "2015-05-05", ""), &pay(2025, "5_000"));
    let (_, outcome) = run(&book, "2026-12-31");
    let names = ["earned-income-credit", "additional-child-tax-credit", "refundable-credits", "total-tax"];
    assert_eq!(names.map(|name| tally(&book, &outcome, 2025, name)), ["1709.00", "375.00", "2084.00", "none"]);
    assert_eq!(outcome.owing(2025, "federal-income-tax"), Some(-usd(&book, "2084.00")));
}

// ─── The credit for child and dependent care ────────────────────────────────────────────────────────────────────────

/// A single filer born 1990 with a child of 5 whom `daycare` cares for, paid 4,000 USD in April.
fn caring(year: i32, wages: &str) -> Book {
    let journal = format!("{}{year}-04-01 checking -> daycare 4_000 USD #childcare\n", pay(year, wages));
    person("single", "1990-01-01", "", &dependent("kid", "2020-05-05", ""), &journal)
}

#[test]
fn the_credit_for_care_is_the_percentage_of_the_expenses_up_to_3000_that_the_income_leaves() {
    // 4,000 USD of care of one child: 3,000 USD count. The percentage is 35% down to 20% (IRC §21(a)(2)), by one point
    // for each 2,000 USD or part of it that the adjusted gross income is over 15,000 USD: Form 2441, line 8.
    let cases = [
        (2025, "25_000", "900.00"), // 5 steps: 30%
        (2025, "31_000", "810.00"), // 8 steps: 27%
        (2025, "43_000", "630.00"), // 14 steps: 21%
        (2025, "43_001", "600.00"), // 15 steps: 20%
        (2025, "80_000", "600.00"), // 20%
        (2024, "31_000", "810.00"), // the same table
        // 2026, Public Law 119-21 §70405: 50% down to 35% by the same steps, then down to 20% by one point for each 2,000 USD
        // over 75,000 USD: 40,000 is 13 steps, 37%; 90,000 is 38 steps, 35%, and 8 more steps, 27%; 100,000 is 43 steps, 35%, and
        // 13 more steps, 22%.
        (2026, "40_000", "1110.00"),
        (2026, "90_000", "810.00"),
        (2026, "100_000", "660.00"),
    ];
    for (year, wages, want) in cases {
        assert_eq!(one(&caring(year, wages), year, "child-care-credit"), want, "{year} {wages}");
    }
    // Two children: 6,000 USD of the 7,000 USD of care count, at 22% (40,000 USD in 2025: 13 steps): 1,320.00.
    let journal = format!("{}2025-04-01 checking -> daycare 7_000 USD #childcare\n", pay(2025, "40_000"));
    let two = format!("{}{}", dependent("a", "2020-05-05", ""), dependent("b", "2022-05-05", ""));
    let book = person("single", "1990-01-01", "", &two, &journal);
    assert_eq!(figures(&book, 2025, &["care-persons", "care-expenses", "child-care-credit"]), ["2", "7000.00", "1320.00"]);
    // The tax limits it: 18,000 USD of pay, tax 225.00 (taxable 2,250), and the credit would be 33% of 3,000 = 990.00.
    assert_eq!(figures(&caring(2025, "18_000"), 2025, &["income-tax", "child-care-credit", "credits"]), ["225.00", "225.00", "225.00"]);
    // The joint return's second fall is over 150,000 USD in steps of 4,000 USD (2026): 200,000 USD is 13 steps, 22% of 3,000: 660.00.
    let journal = "2026-03-01 joint-checking <- acme 100_000 USD #wages for me\n2026-03-01 joint-checking <- acme 100_000 USD #wages for jordan\n2026-04-01 joint-checking -> daycare 4_000 USD #childcare\n";
    assert_eq!(figures(&household(&child("kid", "2020-05-05"), journal), 2026, &["agi", "child-care-credit"]), ["200000.00", "660.00"]);
}

#[test]
fn care_is_for_a_child_on_the_days_before_the_thirteenth_birthday_and_for_a_disabled_dependent_of_any_age() {
    // Born 2012-06-15: 12 in March, 13 in September. Only March's care counts; the child was under 13 for part of the year,
    // so one person is cared for. 2,000 USD at 22% (40,000 USD): 440.00.
    let journal = format!("{}2025-03-01 checking -> daycare 2_000 USD #childcare for kid\n2025-09-01 checking -> daycare 2_000 USD #childcare for kid\n", pay(2025, "40_000"));
    let book = person("single", "1990-01-01", "", &dependent("kid", "2012-06-15", ""), &journal);
    assert_eq!(figures(&book, 2025, &["care-persons", "care-expenses", "child-care-credit"]), ["1", "2000.00", "440.00"]);
    // A dependent of 30 who cannot care for themselves, and care for nobody in particular.
    let journal = format!("{}2025-04-01 checking -> daycare 1_000 USD #childcare\n", pay(2025, "40_000"));
    let book = person("single", "1990-01-01", "", &dependent("dad", "1995-01-01", "  disabled true\n"), &journal);
    assert_eq!(figures(&book, 2025, &["care-persons", "child-care-credit"]), ["1", "220.00"]);
    // Care when there is nobody to be cared for is no expense.
    let book = person("single", "1990-01-01", "", &dependent("teen", "2005-05-05", ""), &journal);
    assert_eq!(figures(&book, 2025, &["care-expenses", "child-care-credit"]), ["none", "none"]);
}

#[test]
fn the_credit_is_limited_by_what_the_spouse_who_earned_less_earned() {
    let care = "2025-04-01 joint-checking -> daycare 4_000 USD #childcare\n";
    // 60,000 for `me` and 2,000 for `jordan`: the limit is 2,000, at 20% (62,000 USD of income: over 43,000): 400.00.
    let journal = format!("2025-03-01 joint-checking <- acme 60_000 USD #wages for me\n2025-03-01 joint-checking <- acme 2_000 USD #wages for jordan\n{care}");
    assert_eq!(figures(&household(&child("kid", "2020-05-05"), &journal), 2025, &["care-earned-income", "child-care-credit"]), ["2000.00", "400.00"]);
    // A spouse who earned nothing: no credit.
    let journal = format!("2025-03-01 joint-checking <- acme 60_000 USD #wages for me\n{care}");
    assert_eq!(figures(&household(&child("kid", "2020-05-05"), &journal), 2025, &["care-earned-income", "child-care-credit"]), ["none", "none"]);
    // A spouse who is a student is taken to earn 250 USD a month: 3,000 USD, and 600.00 at 20%.
    let book = inline(&[
        ("book.ax", &format!("{HEAD}entity family : household\n  filing joint\n  lives us\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  student true\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\nentity daycare : org\n{}", child("kid", "2020-05-05"))),
        ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 200_000 USD\n{journal}")),
    ]);
    assert_eq!(figures(&book, 2025, &["care-earned-income", "child-care-credit"]), ["3000.00", "600.00"]);
    // The pay of a joint return that is not told: the return's earned income is each one's, and the return says so.
    let book = household(&child("kid", "2020-05-05"), &format!("2025-03-01 joint-checking <- acme 62_000 USD #wages\n{care}"));
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2025, "child-care-credit"), "600.00", "3,000 at 20%: 62,000 USD of income");
    assert!(outcome.diagnostics.iter().any(|d| d.severity == Severity::Warning && d.message.contains("the pay of each filer is not told")));
}

#[test]
fn dependent_care_benefits_are_left_out_up_to_5000_and_7500_and_take_down_the_expenses_the_credit_counts() {
    // The pay set aside for the account is a benefit of a cafeteria plan: no income (the project's own law, as in examples/05-family).
    let fsa = "purpose fsa-pay : pretax-benefit\n  law fsa-pay\n    on flow\n    count amount as pretax\n    count -amount as total-income\n";
    let book = |year: i32, benefits: &str, expenses: &str, status: &str| {
        let journal = format!("{}{year}-03-05 checking -> dcfsa {benefits} USD #fsa-pay\n{year}-04-01 checking -> daycare {expenses} USD #childcare\n", pay(year, "60_000"));
        person(status, "1990-01-01", "", &format!("{}{fsa}", dependent("kid", "2020-05-05", "")), &journal)
    };
    let names = ["dependent-care-benefits", "dependent-care-exclusion", "taxable-dependent-care-benefits", "child-care-credit", "agi"];
    // 5,000 of benefits and 6,000 of care: all 5,000 are left out, and the 3,000 limit of the credit is gone: 3,000 - 5,000.
    assert_eq!(figures(&book(2025, "5_000", "6_000", "single"), 2025, &names), ["5000.00", "5000.00", "none", "none", "55000.00"]);
    // 2,000 of benefits: 2,000 left out; the credit counts 3,000 - 2,000 = 1,000 USD, at 20% (58,000 USD of income): 200.00.
    assert_eq!(figures(&book(2025, "2_000", "6_000", "single"), 2025, &names), ["2000.00", "2000.00", "none", "200.00", "58000.00"]);
    // 6,000 of benefits and 8,000 of care: 5,000 are left out, and 1,000 is pay: the income is 60,000 - 6,000 + 1,000.
    assert_eq!(figures(&book(2025, "6_000", "8_000", "single"), 2025, &names), ["6000.00", "5000.00", "1000.00", "none", "55000.00"]);
    // 5,000 of benefits and 3,000 of care: only the care is left out, 3,000, and 2,000 is pay.
    assert_eq!(figures(&book(2025, "5_000", "3_000", "single"), 2025, &names), ["5000.00", "3000.00", "2000.00", "none", "57000.00"]);
    // The limit is 7,500 from 2026 (Public Law 119-21 §70404), and half of it on a separate return: 3,750.
    assert_eq!(figures(&book(2026, "7_500", "9_000", "single"), 2026, &names)[1..3], ["7500.00", "none"]);
    assert_eq!(figures(&book(2026, "7_500", "9_000", "separate"), 2026, &names)[1..3], ["3750.00", "3750.00"]);
    // And the account says so when the pay put in goes over: it is a warning, not a fault of the book.
    let (_, outcome) = run(&book(2025, "6_000", "8_000", "single"), "2026-12-31");
    assert!(outcome.diagnostics.iter().any(|d| d.severity == Severity::Warning && d.message.contains("dependent-care FSA over the yearly cap")));
}

// ─── The education credits ──────────────────────────────────────────────────────────────────────────────────────────

/// Tuition paid from checking to `college`, `for` the student named.
fn tuition(year: i32, amount: &str, student: &str) -> String {
    format!("{year}-08-20 checking -> college {amount} USD #tuition for {student}\n")
}

#[test]
fn the_american_opportunity_credit_is_100_percent_of_2000_and_25_percent_of_the_next_2000_and_40_percent_refundable() {
    let student = "  undergraduate true\n";
    // 4,000 USD of tuition `for me`, 50,000 USD of pay: 2,500.00; 40% (1,000.00) is refundable and the rest, 1,500.00, is a
    // credit of the tax (3,871.50).
    let book = person("single", "1990-01-01", student, "", &format!("{}{}", pay(2025, "50_000"), tuition(2025, "4_000", "me")));
    let names = ["education-expenses", "income-tax", "education-credit", "refundable-education-credit"];
    assert_eq!(figures(&book, 2025, &names), ["4000.00", "3871.50", "1500.00", "1000.00"]);
    // The credit falls to nothing over 90,000 USD (80,000 to 90,000): the share left at 85,000 is 5,000 of 10,000; at 89,000, 0.1;
    // and at 90,000 there is none.
    for (wages, credit, refundable) in [("85_000", "750.00", "500.00"), ("89_000", "150.00", "100.00"), ("90_000", "none", "none")] {
        let book = person("single", "1990-01-01", student, "", &format!("{}{}", pay(2025, wages), tuition(2025, "4_000", "me")));
        assert_eq!(figures(&book, 2025, &names[2..]), [credit, refundable], "{wages}");
    }
    // Joint, from 160,000 to 180,000 USD: 170,000 is half, 1,250.00 of the 2,500.00; 500.00 refundable, 750.00 not.
    let journal = format!("2025-03-01 joint-checking <- acme 170_000 USD #wages\n{}", "2025-08-20 joint-checking -> college 4_000 USD #tuition for me\n");
    let book = household_of(student, "", &journal);
    assert_eq!(figures(&book, 2025, &names[2..]), ["750.00", "500.00"]);
    // Tuition written for nobody is the return's, not a student's: the lifetime learning credit of a household, 20% of 4,000.
    let journal = "2025-03-01 joint-checking <- acme 100_000 USD #wages\n2025-08-20 joint-checking -> college 4_000 USD #tuition\n";
    let book = household_of(student, "", journal);
    assert_eq!(figures(&book, 2025, &names[2..]), ["800.00", "none"]);
}

#[test]
fn the_credit_is_figured_for_each_student_and_a_student_in_the_fifth_year_has_the_lifetime_learning_credit() {
    // Two students, dependents of `me`, both in their first four years: 6,000 USD paid for one (100% of 2,000 and 25% of
    // 2,000: 2,500.00) and 1,500 for the other (1,500.00): 4,000.00, not the 2,500.00 that 7,500 together would make. 60,000 USD
    // of pay: 1,600.00 refundable and 2,400.00 nonrefundable.
    let students = format!("{}{}", dependent("a", "2005-03-03", "  undergraduate true\n"), dependent("b", "2006-04-04", "  undergraduate true\n"));
    let journal = format!("{}{}{}", pay(2025, "60_000"), tuition(2025, "6_000", "a"), tuition(2025, "1_500", "b"));
    let book = person("single", "1975-01-01", "", &students, &journal);
    assert_eq!(figures(&book, 2025, &["education-expenses", "education-credit", "refundable-education-credit"]), ["7500.00", "2400.00", "1600.00"]);
    // The credit has been claimed for four years: the lifetime learning credit instead, 20% of 4,000 = 800.00; three years, and it is not.
    let paid = format!("{}{}", pay(2025, "50_000"), tuition(2025, "4_000", "me"));
    let book = person("single", "1990-01-01", "  undergraduate true\n  aotc-years 4\n", "", &paid);
    assert_eq!(figures(&book, 2025, &["education-credit", "refundable-education-credit"]), ["800.00", "none"]);
    let book = person("single", "1990-01-01", "  undergraduate true\n  aotc-years 3\n", "", &paid);
    assert_eq!(figures(&book, 2025, &["education-credit", "refundable-education-credit"]), ["1500.00", "1000.00"]);
    // Not an undergraduate: 20% of up to 10,000 USD of the return, 2,000.00 for 12,000, half of it at 85,000 USD of pay.
    let book = person("single", "1990-01-01", "", "", &format!("{}{}", pay(2025, "50_000"), tuition(2025, "12_000", "me")));
    assert_eq!(figures(&book, 2025, &["education-credit", "refundable-education-credit"]), ["2000.00", "none"]);
    let book = person("single", "1990-01-01", "", "", &format!("{}{}", pay(2025, "85_000"), tuition(2025, "12_000", "me")));
    assert_eq!(one(&book, 2025, "education-credit"), "1000.00");
}

#[test]
fn what_a_529_plan_paid_and_a_school_gave_back_are_not_expenses_and_a_young_student_has_no_refund() {
    let student = "  undergraduate true\n";
    // 4,000 USD of tuition, 3,000 from checking and 1,000 from the 529: the plan's 1,000 is tax-free assistance and comes off,
    // 3,000 left: 100% of 2,000 and 25% of 1,000 is 2,250.00; 900.00 refundable, 1,350.00 not.
    let journal = format!("{}2025-08-20 checking -> college 3_000 USD #tuition for me\n2025-08-21 college-fund -> college 1_000 USD #tuition for me\n", pay(2025, "50_000"));
    let book = person("single", "1990-01-01", student, "", &journal);
    assert_eq!(figures(&book, 2025, &["education-expenses", "education-assistance", "education-credit", "refundable-education-credit"]), ["4000.00", "1000.00", "1350.00", "900.00"]);
    // A refund of 500 comes off the 4,000: 3,500, which is 2,000 + 25% of 1,500 = 2,375.00; 950.00 refundable.
    let journal = format!("{}{}2025-10-01 checking <- college 500 USD #tuition for me\n", pay(2025, "50_000"), tuition(2025, "4_000", "me"));
    let book = person("single", "1990-01-01", student, "", &journal);
    assert_eq!(figures(&book, 2025, &["education-expenses", "refundable-education-credit"]), ["3500.00", "950.00"]);
    // A student of 20 who files alone has no refundable part (Form 8863, line 7): 2,500.00 of the credit, all of the tax
    // allows: 30,000 USD of pay is 1,471.50 of tax.
    let young = "  undergraduate true\n  student true\n";
    let book = person("single", "2005-06-01", young, "", &format!("{}{}", pay(2025, "30_000"), tuition(2025, "4_000", "me")));
    assert_eq!(figures(&book, 2025, &["education-credit", "refundable-education-credit"]), ["1471.50", "none"]);
    // A separate return has none.
    let book = person("separate", "1990-01-01", student, "", &format!("{}{}", pay(2025, "50_000"), tuition(2025, "4_000", "me")));
    assert_eq!(figures(&book, 2025, &["education-credit", "refundable-education-credit"]), ["none", "none"]);
}

// ─── The adoption credit ────────────────────────────────────────────────────────────────────────────────────────────

/// A child born 2008-01-02 (17 at the end of 2025: a credit for other dependents of 500 USD) whose adoption became final on
/// `final_day`, with `special` lines under them.
fn adopted(final_day: &str, special: &str) -> String {
    dependent("kid", "2008-01-02", &format!("  adoption-final {final_day}\n{special}"))
}

fn adoption(year: i32, paid: &str, day: &str) -> String {
    format!("{year}-{day} checking -> agency {paid} USD #adoption for kid\n")
}

#[test]
fn the_adoption_credit_is_the_expenses_up_to_the_limit_with_5000_refundable_from_2025() {
    let names = ["adoption-credit", "refundable-adoption-credit"];
    // 20,000 USD of expenses in 2025 for a child whose adoption became final in June: the limit, 17,280 USD (Rev. Proc. 2024-40
    // §2.04), 5,000 USD of it refundable, 12,280 USD the tax's. 100,000 USD of pay: the tax is 13,449.00, less 500 for the child.
    let book = person("single", "1975-01-01", "", &adopted("2025-06-01", ""), &format!("{}{}", pay(2025, "100_000"), adoption(2025, "20_000", "02-01")));
    assert_eq!(figures(&book, 2025, &["income-tax", "child-tax-credit", "adoption-credit", "refundable-adoption-credit", "adoption-carried-1"]), ["13449.00", "500.00", "12280.00", "5000.00", "none"]);
    // Over the range: 279,190 USD of pay is 20,000 over 259,190, half of 40,000: 8,640.00 for the child, 5,000.00 refundable.
    let book = person("single", "1975-01-01", "", &adopted("2025-06-01", ""), &format!("{}{}", pay(2025, "279_190"), adoption(2025, "20_000", "02-01")));
    assert_eq!(figures(&book, 2025, &names), ["3640.00", "5000.00"]);
    // 2024: 16,810 USD, and nothing refundable, 150,000 USD of pay (the tax is 25,538.50).
    let book = person("single", "1975-01-01", "", &adopted("2024-06-01", ""), &format!("{}{}", pay(2024, "150_000"), adoption(2024, "20_000", "02-01")));
    assert_eq!(figures(&book, 2024, &names), ["16810.00", "none"]);
    // 2026: 17,670 USD, 5,120.00 refundable, 12,550.00 not.
    let book = person("single", "1975-01-01", "", &adopted("2026-06-01", ""), &format!("{}{}", pay(2026, "150_000"), adoption(2026, "20_000", "02-01")));
    assert_eq!(figures(&book, 2026, &names), ["12550.00", "5120.00"]);
    // A child with special needs gets the limit with no expense, in the year the adoption is final.
    let book = person("single", "1975-01-01", "", &adopted("2025-09-01", "  special-needs true\n"), &pay(2025, "100_000"));
    assert_eq!(figures(&book, 2025, &names), ["12280.00", "5000.00"]);
    // A separate return has none.
    let book = person("separate", "1975-01-01", "", &adopted("2025-06-01", ""), &format!("{}{}", pay(2025, "100_000"), adoption(2025, "20_000", "02-01")));
    assert_eq!(figures(&book, 2025, &names), ["none", "none"]);
}

#[test]
fn expenses_before_the_year_the_adoption_is_final_are_the_next_years_and_what_the_tax_cannot_use_is_carried() {
    let names = ["adoption-credit", "refundable-adoption-credit"];
    // Paid in 2025 for an adoption that becomes final on 2026-02-01: nothing in 2025; in 2026 the 10,000 USD of 2025 are
    // the year's, 5,120.00 of them refundable and 4,880.00 not.
    let journal = format!("{}{}{}", pay(2025, "150_000"), pay(2026, "150_000"), adoption(2025, "10_000", "11-01"));
    let book = person("single", "1975-01-01", "", &adopted("2026-02-01", ""), &journal);
    assert_eq!(figures(&book, 2025, &names), ["none", "none"]);
    assert_eq!(figures(&book, 2026, &names), ["4880.00", "5120.00"]);
    // 30,000 USD of pay, the tax 1,471.50, 500 of it the child's: the adoption credit of 12,280.00 takes 971.50, and 11,308.50 is
    // carried. In 2026 (the tax 1,420.00 less the 500: 920.00) it is used first, and 10,388.50 is carried on.
    let journal = format!("{}{}{}", pay(2025, "30_000"), pay(2026, "30_000"), adoption(2025, "17_280", "02-01"));
    let book = person("single", "1975-01-01", "", &adopted("2025-06-01", ""), &journal);
    assert_eq!(figures(&book, 2025, &["adoption-credit", "child-tax-credit", "adoption-carried-1"]), ["971.50", "500.00", "11308.50"]);
    assert_eq!(figures(&book, 2026, &["adoption-credit", "adoption-carried-1", "adoption-carried-2"]), ["920.00", "none", "10388.50"]);
}

#[test]
fn a_child_under_17_is_kept_the_credit_the_additional_credit_needs_before_the_adoption_credit_takes_the_tax() {
    // Single, 40,000 USD of pay (the tax is 2,671.50), a child of 3, 17,280 USD of expenses, the adoption final in March.
    // The child tax credit is 2,200.00 and the most of the additional credit is 1,700.00, so 500.00 is the credit the
    // adoption credit must leave (Credit Limit Worksheet B): it takes 2,671.50 - 500.00 = 2,171.50, the child tax credit
    // takes the 500.00 left and the additional credit 1,700.00, and 12,280.00 - 2,171.50 = 10,108.50 is carried.
    let journal = format!("{}{}", pay(2025, "40_000"), adoption(2025, "17_280", "02-01"));
    let kid = dependent("kid", "2022-02-02", "  adoption-final 2025-03-01\n");
    let book = person("single", "1975-01-01", "", &kid, &journal);
    let names = ["child-credit-reserved", "adoption-credit", "child-tax-credit", "additional-child-tax-credit", "adoption-carried-1", "refundable-adoption-credit"];
    assert_eq!(figures(&book, 2025, &names), ["500.00", "2171.50", "500.00", "1700.00", "10108.50", "5000.00"]);
    assert_eq!(one(&book, 2025, "credits"), "2671.50", "together the nonrefundable credits are the tax");
}

// ─── The credit for the elderly or the disabled ─────────────────────────────────────────────────────────────────────

#[test]
fn the_credit_for_the_elderly_or_the_disabled_is_15_percent_of_the_initial_amount_less_half_the_income_over_the_threshold() {
    // The tax of a filer who takes the standard deduction is nothing at the incomes where this credit is, since it ends at 17,500 USD
    // of income, so a project adds 5,000 USD to the income tax, to see the credit before the tax limits it.
    let tax = "law some-tax\n  each year closing 04-15\n  count 5_000 USD as income-tax\n";
    let credit = |status: &str, born: &str, under: &str, rest: &str, journal: &str| {
        let book = person(status, born, under, &format!("{tax}{rest}"), journal);
        one(&book, 2025, "elderly-credit")
    };
    // Single, 66: 5,000 USD, and 12,000 USD of pay is 4,500 over 7,500, half is 2,250: 2,750.00 and 15% is 412.50.
    assert_eq!(credit("single", "1959-05-05", "", "", &pay(2025, "12_000")), "412.50");
    // With 2,000 USD of social security that is not taxed: 2,000 + 2,250 = 4,250 off, 750.00 and 112.50.
    assert_eq!(credit("single", "1959-05-05", "", "", &format!("{}2025-02-01 checking <- social-security-administration 2_000 USD\n", pay(2025, "12_000"))), "112.50");
    // Not 65: nothing, unless disabled; then no more than the taxable disability income (3,000 USD) and 8,500 of income is 1,000
    // over, 500 off... half of it: 3,000 - 500 = 2,500 and 375.00.
    let disability = "law disability\n  each year closing 04-15\n  count 3_000 USD as disability-income\n";
    assert_eq!(credit("single", "1970-01-01", "", "", &pay(2025, "8_500")), "none");
    assert_eq!(credit("single", "1970-01-01", "  disabled true\n", disability, &pay(2025, "8_500")), "375.00");
    // A separate return of spouses who lived apart: 3,750 USD, and 6,000 is 1,000 over 5,000, 500 off: 3,250 and 487.50.
    assert_eq!(credit("separate", "1959-05-05", "  lived-apart true\n", "", &pay(2025, "6_000")), "487.50");
    assert_eq!(credit("separate", "1959-05-05", "", "", &pay(2025, "6_000")), "none");
    // The tax limits it: a filer whose tax is none has no credit.
    let book = person("single", "1959-05-05", "", "", &pay(2025, "12_000"));
    assert_eq!(one(&book, 2025, "elderly-credit"), "none");
}

#[test]
fn a_joint_return_has_7500_when_both_spouses_are_65_and_5000_when_one_is() {
    let tax = "law some-tax\n  each year closing 04-15\n  count 5_000 USD as income-tax\n";
    let credit = |me: &str, jordan: &str| {
        let text = format!(
            "{HEAD}entity family : household\n  filing joint\n  lives us\nentity me : person\n  born {me}\n  member family\nentity jordan : person\n  born {jordan}\n  member family\n\
             entity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n{tax}"
        );
        let journal = "opening 2023-12-31\n  joint-checking 100_000 USD\n2025-03-01 joint-checking <- acme 15_000 USD #wages\n";
        one(&inline(&[("book.ax", &text), ("journal.ax", journal)]), 2025, "elderly-credit")
    };
    // 15,000 USD is 5,000 over 10,000, 2,500 off: 7,500 less it is 5,000 and 750.00; 5,000 less it is 2,500 and 375.00.
    assert_eq!(credit("1955-05-05", "1956-06-06"), "750.00");
    assert_eq!(credit("1955-05-05", "1990-06-06"), "375.00");
    assert_eq!(credit("1985-05-05", "1990-06-06"), "none");
}

// ─── Filing status ──────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_head_of_household_or_a_surviving_spouse_who_claims_no_one_is_told_the_rule() {
    let said = |book: &Book| -> Vec<String> {
        let (_, outcome) = run(book, "2026-12-31");
        outcome.diagnostics.iter().filter(|d| d.severity == Severity::Warning && (d.message.contains("head of household") || d.message.contains("surviving spouse"))).map(|d| d.message.clone()).collect()
    };
    let book = person("head-of-household", "1988-04-12", "", "", &pay(2025, "40_000"));
    assert_eq!(said(&book), ["a return filed as head of household claims no one on 2026-04-15"]);
    let book = person("head-of-household", "1988-04-12", "", &dependent("mom", "1950-01-01", ""), &pay(2025, "40_000"));
    assert!(said(&book).is_empty());
    let book = person("surviving-spouse", "1988-04-12", "", "", &pay(2025, "40_000"));
    assert_eq!(said(&book), ["a return filed as a qualifying surviving spouse claims no child on 2026-04-15"]);
    let book = person("surviving-spouse", "1988-04-12", "", &dependent("kid", "2015-05-05", ""), &pay(2025, "40_000"));
    assert!(said(&book).is_empty());
    // And the note and the help name the statute and the fix.
    let book = person("head-of-household", "1988-04-12", "", "", &pay(2025, "40_000"));
    let (_, outcome) = run(&book, "2026-12-31");
    let d = outcome.diagnostics.iter().find(|d| d.message.contains("head of household")).unwrap();
    assert!(d.notes[0].contains("IRC §2(b)") && d.helps[0].message.starts_with("To fix: file `single`"), "{:?} {:?}", d.notes, d.helps);
}
