//! The credits of the families and the federal choices that Alabama, Arkansas, Georgia, Kentucky and Mississippi follow, each
//! worked by hand from the figures their systems cite: Arkansas's credit for child and dependent care (Form AR2441: 20% of the
//! credit of the federal law of 2013), Georgia's low income credit, credit for child and dependent care and child tax credit
//! with its itemizing that follows the federal return and its retirement income exclusion for rents, Kentucky's family size tax
//! credit (every row of the Schedule ITC's table of 2024, 2025 and 2026) and credit for child and dependent care, and
//! Mississippi's credit for dependent care; and that Alabama, Arkansas, Kentucky and Mississippi let the taxpayer choose
//! between the standard deduction and the itemized ones.
//!
//! The federal side is worked through `us`: a single filer's federal credit for care is the table's percentage (35% down to 20%
//! by one point for each 2,000 USD or part of it over 15,000 USD of income) of the 3,000 USD of the expenses that count for one
//! person, and the tax limits it (2025: 15,750 USD standard deduction, 10% to 11,925 USD, then 12%).

use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

/// Money to pay from, in the account the pay goes to.
const OPENING: &str = "opening 2023-12-31\n  checking 200_000 USD\n";

/// A person of `state` filing as `filing`, born `born`, with `under` lines under the person, `rest` after them (dependents,
/// laws) and the `journal`.
fn person(state: &str, filing: &str, born: &str, under: &str, rest: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us\nuse us/rental\nuse us/{state}\n\nentity me : person\n  born {born}\n  filing {filing}\n  lives us/{state}\n  checking : deposit\n{under}\
         entity acme : employer\nentity daycare : org\nentity charity-x #charity\nentity bank : bank\nentity tenant : org\nentity plumber : org\n{rest}"
    );
    inline(&[("book.ax", &text), ("journal.ax", &format!("{OPENING}{journal}"))])
}

/// A household of two filers of `state`, joint, the first born `first` and the second `second`, with `rest` after them and the
/// `journal`.
fn couple(state: &str, (first, second): (&str, &str), rest: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us\nuse us/rental\nuse us/{state}\n\nentity family : household\n  filing joint\n  lives us/{state}\nentity me : person\n  born {first}\n  member family\n\
         entity jordan : person\n  born {second}\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n\
         entity acme : employer\nentity daycare : org\nentity charity-x #charity\nentity tenant : org\nentity plumber : org\n{rest}"
    );
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 200_000 USD\n{journal}"))])
}

/// A dependent of `me`, born `born`.
fn kid(name: &str, born: &str) -> String {
    format!("entity {name} : person\n  born {born}\n  claimed-by me\n")
}

/// A dependent of the household.
fn child(name: &str, born: &str) -> String {
    format!("entity {name} : person\n  born {born}\n  claimed-by family\n")
}

/// `count` children of 2015, dependents of `me`.
fn kids(count: usize) -> String {
    (1..=count).map(|n| kid(&format!("kid-{n}"), "2015-05-05")).collect()
}

fn pay(year: i32, amount: &str) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

/// Pay of each of the two filers of a household, written `for` them (the lesser limits the credit for care).
fn pays(year: i32, mine: &str, theirs: &str) -> String {
    format!("{year}-03-01 joint-checking <- acme {mine} USD #wages for me\n{year}-03-01 joint-checking <- acme {theirs} USD #wages for jordan\n")
}

/// 4,000 USD paid to the day care for the care of the dependents of the return.
fn care(year: i32, amount: &str) -> String {
    format!("{year}-04-01 checking -> daycare {amount} USD #childcare\n")
}

/// The tallies of `year`, read once its return has closed, as text.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

#[track_caller]
fn one(book: &Book, year: i32, name: &str) -> String {
    figures(book, year, &[name]).remove(0)
}

/// What the laws said that is more than a note: nothing, when every row and every pay is told.
fn said(book: &Book) -> Vec<String> {
    let (_, outcome) = run(book, "2027-12-31");
    outcome.diagnostics.iter().filter(|d| d.severity != Severity::Note && !d.message.contains("installment short")).map(|d| d.message.clone()).collect()
}

// ─── Arkansas ───────────────────────────────────────────────────────────────

/// A single Arkansas filer with a child of 5 (born 2020) cared for by the day care, who paid 4,000 USD, and `wages` of pay.
fn ar_caring(year: i32, wages: &str) -> Book {
    person("ar", "single", "1988-04-12", "", &kid("kid", "2020-05-05"), &format!("{}{}", pay(year, wages), care(year, "4_000")))
}

#[test]
fn the_arkansas_credit_for_care_is_20_percent_of_the_table_of_the_form_by_the_income() {
    // AR2441 (the forms of 2024 and 2025): 4,000 USD of care of one person is 3,000 USD (line 3); the decimal of line 8 is .35
    // up to 15,000 USD of income and falls by .01 for each 2,000 USD, or part of it, over (".34" over 15,000 to 17,000, ".33"
    // over 17,000 to 19,000 ...), to .20 over 43,000; line 10 is the credit times .20.
    let cases = [
        (2025, "15_000", "210.00"), // .35: 3,000 x .35 x .20
        (2025, "17_000", "204.00"), // .34 (2,000 over is one step)
        (2025, "17_001", "198.00"), // .33
        (2025, "40_000", "132.00"), // 25,000 over is 13 steps: .22
        (2025, "43_000", "126.00"), // 14 steps: .21
        (2025, "43_001", "120.00"), // 15 steps: .20
        (2025, "90_000", "120.00"), // .20 and no less
        (2024, "25_000", "180.00"), // 5 steps: .30: the same table in 2024
        (2026, "40_000", "132.00"), // the statute's law of 2013 stands for 2026
    ];
    for (year, wages, want) in cases {
        assert_eq!(one(&ar_caring(year, wages), year, "ar-child-care-credit"), want, "{year} {wages}");
    }
    // It is 20% of the table of 2013 and not of the federal credit of the year: for 2026 the federal credit begins at 50%
    // (Public Law 119-21 §70405) and is 37% of 3,000 USD here, 1,110 USD, where the Arkansas credit is 132.
    assert_eq!(figures(&ar_caring(2026, "40_000"), 2026, &["child-care-credit", "ar-child-care-credit"]), ["1110.00", "132.00"]);
    assert!(said(&ar_caring(2026, "40_000")).is_empty(), "{:?}", said(&ar_caring(2026, "40_000")));
}

#[test]
fn the_arkansas_credit_for_care_comes_off_the_tax_with_the_personal_credits_and_is_not_paid_beyond_it() {
    // 2025, 40,000 USD of pay, one child: net income 40,000 - 2,470 = 37,530, the Regular Income Tax Table's line 37,500 to
    // 37,600 taxed at 37,550: 112.00 + 144.00 + 353.60 + 3.9% of 11,151 (434.889) = 1,044.489: 1,044. The personal credits are 29 for
    // the taxpayer and 29 for the child; the credit for care 132.00: 1,044 - 58 - 132 = 854.00.
    assert_eq!(figures(&ar_caring(2025, "40_000"), 2025, &["ar-taxable-income", "ar-credits", "ar-income-tax"]), ["37530.00", "190.00", "854.00"]);
    // 2024 (25,000 USD): net 25,000 - 2,410 = 22,590, the line taxed at 22,550: 2% of 5,400 (108.00) + 3% of 4,700 (141.00) + 3.4% of
    // 6,951 (236.334) = 485.334: 485; the credits 58 + 180 = 238: 247.00.
    assert_eq!(figures(&ar_caring(2024, "25_000"), 2024, &["ar-taxable-income", "ar-credits", "ar-income-tax"]), ["22590.00", "238.00", "247.00"]);
    // 2026: the first table at 3.7%: 112.00 + 144.00 + 353.60 + 3.7% of 11,151 (412.587) = 1,022.187: 1,022 - 58 - 132 = 832.00.
    assert_eq!(figures(&ar_caring(2026, "40_000"), 2026, &["ar-income-tax"]), ["832.00"]);
    // 17,000 USD: net 14,530, the line taxed at 14,550: 112.00 + 3% of 3,351 (100.53) = 212.53: 213. The credits, 58 and 204, are
    // more than the tax: it is none, and no refund comes of the rest ("the difference is not refundable").
    assert_eq!(figures(&ar_caring(2025, "17_000"), 2025, &["ar-child-care-credit", "ar-credits", "ar-income-tax"]), ["204.00", "262.00", "none"]);
}

#[test]
fn the_arkansas_credit_for_care_of_two_persons_counts_6000_and_is_limited_by_the_spouse_who_earned_less() {
    // Joint, 20,000 USD of pay each, two children cared for with 7,000 USD: 6,000 USD count (line 3); the income is 40,000 USD, 13 steps,
    // .22: 6,000 x .22 x .20 = 264.00. Net income 40,000 - 4,940 = 35,060, the line taxed at 35,050: 112.00 + 144.00 + 353.60 + 3.9% of
    // 8,651 (337.389) = 946.989: 947; the credits 29 x (2 + 2 dependents) = 116 and 264: 567.00.
    let rest = child("ada", "2018-03-03") + &child("ben", "2021-08-08");
    let journal = format!("{}2025-04-01 joint-checking -> daycare 7_000 USD #childcare\n", pays(2025, "20_000", "20_000"));
    let book = couple("ar", ("1988-02-10", "1987-06-21"), &rest, &journal);
    assert_eq!(figures(&book, 2025, &["care-persons", "ar-child-care-credit", "ar-taxable-income", "ar-income-tax"]), ["2", "264.00", "35060.00", "567.00"]);
    assert!(said(&book).is_empty(), "{:?}", said(&book));
    // 60,000 USD for one and 2,000 for the other, one child: the earned income of the one who earned less, 2,000 USD, is the
    // limit (line 6); the income is 62,000 USD, .20: 2,000 x .20 x .20 = 80.00.
    let journal = format!("{}2025-04-01 joint-checking -> daycare 4_000 USD #childcare\n", pays(2025, "60_000", "2_000"));
    let book = couple("ar", ("1988-02-10", "1987-06-21"), &child("ada", "2018-03-03"), &journal);
    assert_eq!(figures(&book, 2025, &["care-earned-income", "ar-child-care-credit"]), ["2000.00", "80.00"]);
}

#[test]
fn a_separate_arkansas_return_has_no_credit_for_care_unless_the_spouses_lived_apart() {
    let journal = format!("{}{}", pay(2025, "40_000"), care(2025, "4_000"));
    let book = person("ar", "separate", "1988-04-12", "", &kid("kid", "2020-05-05"), &journal);
    assert_eq!(one(&book, 2025, "ar-child-care-credit"), "none");
    let book = person("ar", "separate", "1988-04-12", "  lived-apart true\n", &kid("kid", "2020-05-05"), &journal);
    assert_eq!(one(&book, 2025, "ar-child-care-credit"), "132.00");
}

#[test]
fn arkansas_has_the_larger_of_the_standard_and_the_itemized_deduction_whatever_the_federal_return_took() {
    // 60,000 USD of pay and 5,000 USD given to charity: the federal return takes the standard deduction (15,750), but Arkansas takes the larger
    // of its own, 2,470, and 5,000: net income 55,000, the line taxed at 55,050: 112.00 + 144.00 + 353.60 + 3.9% of 28,651 (1,117.389) =
    // 1,726.989: 1,727, less the credit of 29: 1,698.00.
    let journal = format!("{}2025-06-01 checking -> charity-x 5_000 USD\n", pay(2025, "60_000"));
    let book = person("ar", "single", "1988-04-12", "", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "ar-itemized", "ar-taxable-income", "ar-income-tax"]), ["none", "5000.00", "55000.00", "1698.00"]);
}

// ─── Alabama ────────────────────────────────────────────────────────────────

#[test]
fn alabama_lets_the_taxpayer_choose_the_deduction_and_has_no_credit_for_a_family() {
    // "You have the option to either itemize your deductions or you may claim the optional Standard Deduction. You should compute
    // your deduction both ways": 60,000 USD of pay and 6,000 USD given to charity; the federal return takes the standard deduction
    // (15,750; its tax 5,071.50 on 44,250), Alabama's own is the minimum 2,500, and 6,000 is the larger: 60,000 - 6,000 - 5,071.50 -
    // 1,500 (the exemption) = 47,428.50. The Tax Table's line 47,400 to 47,500 is taxed at 47,450: 10.00 + 100.00 + 5% of 44,450
    // (2,222.50) = 2,332.50: 2,333.
    let journal = format!("{}2025-06-01 checking -> charity-x 6_000 USD\n", pay(2025, "60_000"));
    let book = person("al", "single", "1988-04-12", "", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "al-itemized", "al-taxable-income", "al-income-tax"]), ["none", "6000.00", "47428.50", "2333.00"]);
}

// ─── Mississippi ────────────────────────────────────────────────────────────

/// A single Mississippi filer with a child of 5, 4,000 USD of care and `wages` of pay.
fn ms_caring(year: i32, wages: &str) -> Book {
    person("ms", "single", "1988-04-12", "", &kid("kid", "2020-05-05"), &format!("{}{}", pay(year, wages), care(year, "4_000")))
}

#[test]
fn the_mississippi_credit_for_dependent_care_is_25_percent_of_the_federal_credit_up_to_50000_of_income() {
    // 40,000 USD of pay, one child, 4,000 USD of care: the federal credit is 22% of 3,000 USD (13 steps), 660.00 (the tax 2,671.50 limits
    // nothing); Mississippi's is 25%: 165.00. Taxable income 40,000 - 2,300 - (6,000 + 1,500) = 30,200; the first 10,000 at 0% and the
    // rest at 4.4% (2025): 888.80, less the credit: 723.80.
    assert_eq!(figures(&ms_caring(2025, "40_000"), 2025, &["child-care-credit", "ms-dependent-care-credit", "ms-taxable-income", "ms-income-tax"]), ["660.00", "165.00", "30200.00", "723.80"]);
    // 2024: 4.7%: 949.40 less 165.00: 784.40. 2026: the federal credit is 37% of 3,000 USD (Public Law 119-21 §70405), 1,110.00, 25% of it
    // 277.50 (the share has no row for 2026: that of 2025 applies), the rate 4%: 808.00 less 277.50: 530.50.
    assert_eq!(figures(&ms_caring(2024, "40_000"), 2024, &["ms-dependent-care-credit", "ms-income-tax"]), ["165.00", "784.40"]);
    assert_eq!(figures(&ms_caring(2026, "40_000"), 2026, &["child-care-credit", "ms-dependent-care-credit", "ms-income-tax"]), ["1110.00", "277.50", "530.50"]);
    // Every row that the credit reads is there, or is taken from the year before and said as a note: nothing is a fault.
    assert!(said(&ms_caring(2026, "40_000")).is_empty(), "{:?}", said(&ms_caring(2026, "40_000")));
}

#[test]
fn the_mississippi_credit_for_dependent_care_stops_over_50000_and_cannot_pass_the_tax() {
    // 50,000 USD: the federal credit is 20% of 3,000 USD (600.00), Mississippi's 150.00; taxable income 40,200, the tax 30,200 x 4.4% =
    // 1,328.80: 1,178.80. One dollar more and the federal adjusted gross income is over 50,000 USD: no credit, 30,201 x 4.4% = 1,328.844.
    assert_eq!(figures(&ms_caring(2025, "50_000"), 2025, &["ms-dependent-care-credit", "ms-income-tax"]), ["150.00", "1178.80"]);
    assert_eq!(figures(&ms_caring(2025, "50_001"), 2025, &["ms-dependent-care-credit", "ms-income-tax"]), ["none", "1328.84"]);
    // 22,000 USD: the federal tax is 625.00 (6,250 over the standard deduction) and limits the federal credit, 31% of 3,000 USD, to
    // 625.00; Mississippi's is 156.25, and its tax, 22,000 - 2,300 - 7,500 = 12,200, 2,200 x 4.4% = 96.80, is less: none is owed.
    assert_eq!(figures(&ms_caring(2025, "22_000"), 2025, &["child-care-credit", "ms-dependent-care-credit", "ms-income-tax"]), ["625.00", "156.25", "none"]);
}

#[test]
fn mississippi_has_the_larger_of_the_standard_and_the_itemized_deduction_whatever_the_federal_return_took() {
    // 60,000 USD of pay and 5,000 USD of gifts: the federal return takes its standard deduction, Mississippi takes the larger of 2,300 and
    // 5,000, and the exemption 6,000: 60,000 - 5,000 - 6,000 = 49,000, of which the first 10,000 are at 0% and 39,000 at 4.4%: 1,716.00.
    let journal = format!("{}2025-06-01 checking -> charity-x 5_000 USD\n", pay(2025, "60_000"));
    let book = person("ms", "single", "1988-04-12", "", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "ms-taxable-income", "ms-income-tax"]), ["none", "49000.00", "1716.00"]);
}

// ─── Georgia ────────────────────────────────────────────────────────────────

/// A single Georgia filer with a child of 5 (born 2020), 4,000 USD of care and `wages` of pay.
fn ga_caring(year: i32, wages: &str) -> Book {
    person("ga", "single", "1988-04-12", "", &kid("kid", "2020-05-05"), &format!("{}{}", pay(year, wages), care(year, "4_000")))
}

#[test]
fn the_georgia_credit_for_care_is_30_percent_of_the_federal_credit_for_2024_and_50_percent_from_2025() {
    // 40,000 USD of pay, one child, 4,000 USD of care: the federal credit is 22% of 3,000 USD, 660.00 (2024 and 2025; the tax limits
    // nothing). 2024: 30%: 198.00; taxable income 40,000 - 12,000 - 4,000 = 24,000, 5.39%: 1,293.60, less 198.00: 1,095.60.
    assert_eq!(figures(&ga_caring(2024, "40_000"), 2024, &["child-care-credit", "ga-child-care-credit", "ga-taxable-income", "ga-income-tax"]), ["660.00", "198.00", "24000.00", "1095.60"]);
    // 2025: 50%: 330.00; 24,000 x 5.19% = 1,245.60, less 330.00: 915.60.
    assert_eq!(figures(&ga_caring(2025, "40_000"), 2025, &["ga-child-care-credit", "ga-credits", "ga-income-tax"]), ["330.00", "330.00", "915.60"]);
    // 2026: the federal credit is 37% of 3,000 USD, 1,110.00, and half of it 555.00; the child (born 2020-05-05) is six by the end of the
    // year and has no child tax credit; taxable income 40,000 - 15,000 - 5,000 = 20,000, 4.99%: 998.00, less 555.00: 443.00.
    assert_eq!(figures(&ga_caring(2026, "40_000"), 2026, &["child-care-credit", "ga-child-care-credit", "ga-child-tax-credit", "ga-income-tax"]), ["1110.00", "555.00", "none", "443.00"]);
    assert!(said(&ga_caring(2026, "40_000")).is_empty(), "{:?}", said(&ga_caring(2026, "40_000")));
}

#[test]
fn the_georgia_child_tax_credit_is_250_for_each_child_not_yet_six_from_2026() {
    // 2026, 40,000 USD of pay: a child born 2021-01-01 is five at the end of the year, one born 2020-12-31 is six on the last day. One
    // credit, 250.00; taxable income 40,000 - 15,000 - 2 x 5,000 = 15,000, 4.99%: 748.50, less 250.00: 498.50.
    let two = kid("a", "2021-01-01") + &kid("b", "2020-12-31");
    let book = person("ga", "single", "1988-04-12", "", &two, &pay(2026, "40_000"));
    assert_eq!(figures(&book, 2026, &["ga-child-tax-credit", "ga-taxable-income", "ga-credits", "ga-income-tax"]), ["250.00", "15000.00", "250.00", "498.50"]);
    // Two children under six and a third of six: 500.00, which cannot pass the tax: taxable income 40,000 - 15,000 - 15,000 = 10,000,
    // 4.99%: 499.00, and the credits used are 499.00: none is owed.
    let three = kid("a", "2021-01-01") + &kid("b", "2024-06-01") + &kid("c", "2020-12-31");
    let book = person("ga", "single", "1988-04-12", "", &three, &pay(2026, "40_000"));
    assert_eq!(figures(&book, 2026, &["ga-child-tax-credit", "ga-credits", "ga-income-tax"]), ["500.00", "499.00", "none"]);
    // 2025 had none (the act applies to the years beginning on or after January 1, 2026): the same book of 2025 has a tax of
    // (40,000 - 12,000 - 3 x 4,000) x 5.19% = 830.40.
    let book = person("ga", "single", "1988-04-12", "", &three, &pay(2025, "40_000"));
    assert_eq!(figures(&book, 2025, &["ga-child-tax-credit", "ga-income-tax"]), ["none", "830.40"]);
    // A household: 90,000 USD, one child of 2023: taxable income 90,000 - 30,000 - 5,000 = 55,000, 4.99%: 2,744.50, less 250.00: 2,494.50.
    let book = couple("ga", ("1988-02-10", "1987-06-21"), &child("ada", "2023-03-03"), &pays(2026, "45_000", "45_000"));
    assert_eq!(figures(&book, 2026, &["ga-child-tax-credit", "ga-income-tax"]), ["250.00", "2494.50"]);
}

#[test]
fn the_georgia_low_income_credit_is_a_sum_for_each_exemption_by_the_federal_adjusted_gross_income() {
    // The Credit Table of the worksheet: under 6,000 USD 26; 6,000 to 7,999 20; 8,000 to 9,999 14; 10,000 to 14,999 8; 15,000 to
    // 19,999 5; none from 20,000. One exemption (the taxpayer).
    let cases = [
        ("5_999", "26.00"),
        ("6_000", "20.00"),
        ("7_999", "20.00"),
        ("8_000", "14.00"),
        ("9_999", "14.00"),
        ("10_000", "8.00"),
        ("14_999", "8.00"),
        ("15_000", "5.00"),
        ("19_999", "5.00"),
        ("20_000", "none"),
    ];
    for (wages, want) in cases {
        let book = person("ga", "single", "1988-04-12", "", "", &pay(2025, wages));
        assert_eq!(one(&book, 2025, "ga-low-income-credit"), want, "{wages}");
    }
    // The same table in 2024, and in 2026, which has no row of its own and takes that of 2025.
    assert_eq!(one(&person("ga", "single", "1988-04-12", "", "", &pay(2024, "8_000")), 2024, "ga-low-income-credit"), "14.00");
    assert_eq!(one(&person("ga", "single", "1988-04-12", "", "", &pay(2026, "9_000")), 2026, "ga-low-income-credit"), "14.00");
    // A filer 65 or older is one more exemption: 2 x 14.00. A joint return is two, and each child one: (2 + 2) x 8.00 = 32.00, and
    // there is no tax on 12,000 USD against the standard deduction 24,000, so none of it is used.
    assert_eq!(one(&person("ga", "single", "1950-06-15", "", "", &pay(2025, "9_000")), 2025, "ga-low-income-credit"), "28.00");
    let book = couple("ga", ("1988-02-10", "1987-06-21"), &(child("ada", "2015-05-05") + &child("ben", "2017-05-05")), &pays(2025, "6_000", "6_000"));
    assert_eq!(figures(&book, 2025, &["ga-low-income-credit", "ga-credits", "ga-income-tax"]), ["32.00", "none", "none"]);
    // It takes off the tax: 19,000 USD, taxable income 7,000 at 5.19% is 363.30, less 5.00; 15,000 USD, 3,000 at 5.19% is 155.70, less 5.00.
    let book = person("ga", "single", "1988-04-12", "", "", &pay(2025, "19_000"));
    assert_eq!(figures(&book, 2025, &["ga-credits", "ga-income-tax"]), ["5.00", "358.30"]);
    let book = person("ga", "single", "1988-04-12", "", "", &pay(2025, "15_000"));
    assert_eq!(figures(&book, 2025, &["ga-credits", "ga-income-tax"]), ["5.00", "150.70"]);
    // A separate return has none.
    let book = person("ga", "separate", "1988-04-12", "", "", &pay(2025, "9_000"));
    assert_eq!(one(&book, 2025, "ga-low-income-credit"), "none");
}

#[test]
fn georgia_takes_the_itemized_deductions_when_the_federal_return_does_and_the_standard_deduction_when_it_does_not() {
    // 60,000 USD of pay and 14,000 USD of gifts: the federal itemized deductions are less than the standard deduction (15,750),
    // so the federal return takes it and Georgia's 12,000 must be taken though the gifts are more: 60,000 - 12,000 = 48,000, 5.19%:
    // 2,491.20.
    let journal = format!("{}2025-06-01 checking -> charity-x 14_000 USD\n", pay(2025, "60_000"));
    let book = person("ga", "single", "1988-04-12", "", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "ga-itemized", "ga-taxable-income", "ga-income-tax"]), ["none", "14000.00", "48000.00", "2491.20"]);
    // 16,000 USD of gifts: the federal return itemizes, so Georgia's are the gifts: 60,000 - 16,000 = 44,000, 5.19%: 2,283.60.
    let journal = format!("{}2025-06-01 checking -> charity-x 16_000 USD\n", pay(2025, "60_000"));
    let book = person("ga", "single", "1988-04-12", "", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "ga-taxable-income", "ga-income-tax"]), ["1", "44000.00", "2283.60"]);
}

/// The purposes of a book that counts its rents and their costs without a rental property: `us/rental`'s Schedule E nets
/// them into `rental-net`.
const RENTS: &str = "purpose rent-received\n  law count-rent\n    on in\n    count amount as rental-income\n\
                     purpose rent-cost\n  law count-rent-cost\n    on out\n    count amount as rental-expenses\n";

#[test]
fn the_georgia_retirement_exclusion_counts_the_net_of_rents_as_income_that_is_not_earned() {
    // Born 1955 (65 or older): at most 65,000 USD. 30,000 USD of pay (5,000 USD of it can be earned income), and 40,000 USD of rent
    // with 10,000 USD of costs, whose net 30,000 USD is in the adjusted gross income (60,000 USD) and is unearned: 5,000 + 30,000 =
    // 35,000 USD. Taxable income 60,000 - 35,000 - 12,000 = 13,000 USD, at 5.19%: 674.70.
    let journal = format!("{}2025-03-05 checking <- tenant 40_000 USD #rent-received\n2025-04-05 checking -> plumber 10_000 USD #rent-cost\n", pay(2025, "30_000"));
    let book = person("ga", "single", "1955-03-01", "", RENTS, &journal);
    assert_eq!(figures(&book, 2025, &["agi", "ga-retirement-exclusion", "ga-taxable-income", "ga-income-tax"]), ["60000.00", "35000.00", "13000.00", "674.70"]);
    // A loss of 15,000 USD (10,000 USD of rent and 25,000 USD of costs) lowers the unearned income of 20,000 USD of interest: 5,000 + 5,000.
    // The adjusted gross income is 30,000 + 20,000 - 15,000 = 35,000; taxable income 35,000 - 10,000 - 12,000 = 13,000: 674.70.
    let journal = format!("{}2025-02-01 checking <- bank 20_000 USD #interest\n2025-03-05 checking <- tenant 10_000 USD #rent-received\n2025-04-05 checking -> plumber 25_000 USD #rent-cost\n", pay(2025, "30_000"));
    let book = person("ga", "single", "1955-03-01", "", RENTS, &journal);
    assert_eq!(figures(&book, 2025, &["agi", "ga-retirement-exclusion", "ga-taxable-income", "ga-income-tax"]), ["35000.00", "10000.00", "13000.00", "674.70"]);
    // The same interest with no rental: 5,000 + 20,000 = 25,000 USD.
    let journal = format!("{}2025-02-01 checking <- bank 20_000 USD #interest\n", pay(2025, "30_000"));
    let book = person("ga", "single", "1955-03-01", "", RENTS, &journal);
    assert_eq!(one(&book, 2025, "ga-retirement-exclusion"), "25000.00");
    // Two filers of 65 and over, 40,000 USD of pay and a net rent of 30,000 USD, shared: each has 20,000 USD of pay (5,000 earned) and
    // 15,000 of rent, 20,000 USD each and 40,000 USD in all. 70,000 - 40,000 - 24,000 = 6,000 USD, at 5.19%: 311.40.
    let journal = format!("{}2025-03-05 joint-checking <- tenant 40_000 USD #rent-received\n2025-04-05 joint-checking -> plumber 10_000 USD #rent-cost\n", pays(2025, "20_000", "20_000"));
    let book = couple("ga", ("1955-03-01", "1960-06-21"), RENTS, &journal);
    assert_eq!(figures(&book, 2025, &["ga-retirement-exclusion", "ga-taxable-income", "ga-income-tax"]), ["40000.00", "6000.00", "311.40"]);
}

// ─── Kentucky ───────────────────────────────────────────────────────────────

/// The `Schedule ITC` tables: for each year, for each family size of one to four, the modified gross income each row is "not
/// over" (the rows of the credit percentages 100, 90, 80, 70, 60, 50, 40, 30, 20 and 10), as the Schedule ITC of 2024 and 2025
/// prints them and the handbook for electronic filers prints those of 2026.
const FAMILY_TABLES: [(i32, [[i64; 10]; 4]); 3] = [
    (
        2024,
        [
            [15_060, 15_662, 16_265, 16_867, 17_470, 18_072, 18_674, 19_126, 19_578, 20_030],
            [20_440, 21_258, 22_075, 22_893, 23_710, 24_528, 25_346, 25_959, 26_572, 27_185],
            [25_820, 26_853, 27_886, 28_918, 29_951, 30_984, 32_017, 32_791, 33_566, 34_341],
            [31_200, 32_448, 33_696, 34_944, 36_192, 37_440, 38_688, 39_624, 40_560, 41_496],
        ],
    ),
    (
        2025,
        [
            [15_650, 16_276, 16_902, 17_528, 18_154, 18_780, 19_406, 19_876, 20_345, 20_815],
            [21_150, 21_996, 22_842, 23_688, 24_534, 25_380, 26_226, 26_861, 27_495, 28_130],
            [26_650, 27_716, 28_782, 29_848, 30_914, 31_980, 33_046, 33_846, 34_645, 35_445],
            [32_150, 33_436, 34_722, 36_008, 37_294, 38_580, 39_866, 40_831, 41_795, 42_760],
        ],
    ),
    (
        2026,
        [
            [15_960, 16_598, 17_237, 17_875, 18_514, 19_152, 19_790, 20_269, 20_748, 21_227],
            [21_640, 22_506, 23_371, 24_237, 25_102, 25_968, 26_834, 27_483, 28_132, 28_781],
            [27_320, 28_413, 29_506, 30_598, 31_691, 32_784, 33_877, 34_696, 35_516, 36_336],
            [33_000, 34_320, 35_640, 36_960, 38_280, 39_600, 40_920, 41_910, 42_900, 43_890],
        ],
    ),
];

/// The family size credit that the table says of `wages` of pay (no other income, no deduction but the standard one): the share of the
/// tax of the year, which is 4% of what the standard deduction (3,160, 3,270 and 3,360 USD) leaves in 2024 and 2025 and 3.5% in 2026,
/// the tax figured to the cent and the credit to the cent. None where the tax or the credit is a half cent, the tie that is rounded
/// as the amounts of the engine are and not as a form would.
fn family_credit(year: i32, wages: i64, percent: i64) -> Option<String> {
    let (deduction, rate) = match year {
        2024 => (3_160, 40),
        2025 => (3_270, 40),
        _ => (3_360, 35),
    };
    let tenths = (wages - deduction) * rate; // tenths of a cent
    if tenths % 10 == 5 {
        return None;
    }
    let tax = (tenths + 5) / 10; // cents
    if tax * percent % 100 == 50 {
        return None;
    }
    let cents = (tax * percent + 50) / 100;
    Some(if cents == 0 { "none".to_owned() } else { format!("{}.{:02}", cents / 100, cents % 100) })
}

#[test]
fn the_kentucky_family_size_credit_is_the_percentage_of_every_row_of_the_schedule_itc() {
    // For each year and family size (a single filer with up to three children of 2015), at each row's "not over" the percentage of the row, and
    // at one dollar over it the percentage of the next (none over the last).
    let percents = [100, 90, 80, 70, 60, 50, 40, 30, 20, 10, 0];
    for (year, table) in FAMILY_TABLES {
        for (size, bounds) in table.iter().enumerate() {
            for (row, bound) in bounds.iter().enumerate() {
                for (wages, percent) in [(*bound, percents[row]), (*bound + 1, percents[row + 1])] {
                    let Some(want) = family_credit(year, wages, percent) else { continue };
                    let book = person("ky", "single", "1988-04-12", "", &kids(size), &pay(year, &wages.to_string()));
                    assert_eq!(one(&book, year, "ky-family-size-credit"), want, "{year} family of {} at {wages}: {percent}%", size + 1);
                }
            }
        }
    }
}

#[test]
fn the_kentucky_family_is_the_taxpayer_the_spouse_and_the_children_to_four() {
    // A joint return of two with none, one or two children is the family of two, three and four: 36,000 USD is 70% of the tax of a family
    // of four (over 34,722 and up to 36,008: 2025); the tax is (36,000 - 3,270) x 4% = 1,309.20, the credit 916.44, and 392.76 is owed.
    let journal = pays(2025, "18_000", "18_000");
    let book = couple("ky", ("1988-02-10", "1987-06-21"), &(child("ada", "2015-05-05") + &child("ben", "2017-05-05")), &journal);
    assert_eq!(figures(&book, 2025, &["ky-tax", "ky-family-size-credit", "ky-income-tax"]), ["1309.20", "916.44", "392.76"]);
    // The family of three has the thresholds 26,650 and up (27,716, ... 29,848, 30,914): 36,000 is over 35,445, none.
    let book = couple("ky", ("1988-02-10", "1987-06-21"), &child("ada", "2015-05-05"), &journal);
    assert_eq!(one(&book, 2025, "ky-family-size-credit"), "none");
    // More than three children is no larger a family: four children are the same family of four as three, and a single filer's.
    let three = figures(&person("ky", "single", "1988-04-12", "", &kids(3), &pay(2025, "34_000")), 2025, &["ky-family-size-credit"]);
    let four = figures(&person("ky", "single", "1988-04-12", "", &kids(4), &pay(2025, "34_000")), 2025, &["ky-family-size-credit"]);
    // 34,000 is over 33,436 and up to 34,722: 80% of (34,000 - 3,270) x 4% = 1,229.20: 983.36.
    assert_eq!((three, four), (vec!["983.36".to_owned()], vec!["983.36".to_owned()]));
}

#[test]
fn a_kentucky_qualifying_child_is_under_19_or_under_24_and_a_student_or_disabled() {
    // 22,000 USD (2025): the credit of a single filer with no child is none (over 20,815); with a child, a family of two, 22,000 is over
    // 21,996 and up to 22,842: 80% of (22,000 - 3,270) x 4% = 749.20: 599.36.
    let want = "599.36";
    let wages = pay(2025, "22_000");
    // Born 2007-01-01: 18 on the last day of 2025. Born 2006-12-31: 19, not under 19.
    assert_eq!(one(&person("ky", "single", "1988-04-12", "", &kid("a", "2007-01-01"), &wages), 2025, "ky-family-size-credit"), want);
    assert_eq!(one(&person("ky", "single", "1988-04-12", "", &kid("a", "2006-12-31"), &wages), 2025, "ky-family-size-credit"), "none");
    // A student born 2002 is 23: a qualifying child; one who is not a student is not; a person of 45 who is disabled is one.
    assert_eq!(one(&person("ky", "single", "1988-04-12", "", &(kid("a", "2002-05-05") + "  student true\n"), &wages), 2025, "ky-family-size-credit"), want);
    assert_eq!(one(&person("ky", "single", "1988-04-12", "", &kid("a", "2002-05-05"), &wages), 2025, "ky-family-size-credit"), "none");
    assert_eq!(one(&person("ky", "single", "1988-04-12", "", &(kid("a", "1980-05-05") + "  disabled true\n"), &wages), 2025, "ky-family-size-credit"), want);
}

#[test]
fn the_kentucky_modified_gross_income_adds_the_tax_exempt_interest_and_the_credit_comes_off_what_the_personal_credits_leave() {
    // 20,000 USD of pay, a single filer: 20% of the tax (19,876 to 20,345 USD): (20,000 - 3,270) x 4% = 669.20: 133.84. With 5,000 USD of
    // tax-exempt interest the modified gross income is 25,000, over 20,815: none.
    let book = person("ky", "single", "1988-04-12", "", "", &pay(2025, "20_000"));
    assert_eq!(figures(&book, 2025, &["ky-tax", "ky-family-size-credit", "ky-income-tax"]), ["669.20", "133.84", "535.36"]);
    let journal = format!("{}2025-03-02 checking <- acme 5_000 USD #exempt-interest\n", pay(2025, "20_000"));
    let book = person("ky", "single", "1988-04-12", "", "", &journal);
    assert_eq!(figures(&book, 2025, &["agi", "ky-family-size-credit", "ky-income-tax"]), ["20000.00", "none", "669.20"]);
    // A filer of 65 has the personal credit of 40 first, and the family size credit is of what is left: 14,000 USD is under 15,650: the whole
    // of it, (14,000 - 3,270) x 4% - 40 = 389.20, and none is owed; at 20,000 USD, 20% of 669.20 - 40 = 629.20: 125.84, and 503.36 is owed.
    let book = person("ky", "single", "1950-06-15", "", "", &pay(2025, "14_000"));
    assert_eq!(figures(&book, 2025, &["ky-family-size-credit", "ky-income-tax"]), ["389.20", "none"]);
    let book = person("ky", "single", "1950-06-15", "", "", &pay(2025, "20_000"));
    assert_eq!(figures(&book, 2025, &["ky-family-size-credit", "ky-income-tax"]), ["125.84", "503.36"]);
    // A separate return has none.
    let book = person("ky", "separate", "1988-04-12", "", "", &pay(2025, "14_000"));
    assert_eq!(one(&book, 2025, "ky-family-size-credit"), "none");
}

#[test]
fn the_kentucky_credit_for_care_is_20_percent_of_the_federal_credit_and_comes_off_what_the_family_size_credit_leaves() {
    // 23,000 USD, one child (a family of two, over 22,842 and up to 23,688: 70%), 3,000 USD of care: the federal credit is 31% of 3,000, 930.00,
    // and the federal tax, 7,250 x 10% = 725.00, limits it to 725.00 (Form 2441 line 11); Kentucky's is 20%: 145.00. The tax is (23,000 -
    // 3,270) x 4% = 789.20; the family size credit 70%, 552.44; owed 789.20 - 552.44 - 145.00 = 91.76.
    let book = person("ky", "single", "1988-04-12", "", &kid("kid", "2018-03-03"), &format!("{}{}", pay(2025, "23_000"), care(2025, "3_000")));
    assert_eq!(figures(&book, 2025, &["child-care-credit", "ky-child-care-credit", "ky-family-size-credit", "ky-income-tax"]), ["725.00", "145.00", "552.44", "91.76"]);
    // 40,000 USD, 4,000 USD of care: no family size credit (a family of two is over 28,130); the federal credit is 660.00, Kentucky's 132.00.
    // 2025: (40,000 - 3,270) x 4% = 1,469.20 - 132.00 = 1,337.20. 2024: (40,000 - 3,160) x 4% = 1,473.60 - 132.00 = 1,341.60. 2026: the
    // federal credit is 1,110.00, Kentucky's 222.00: (40,000 - 3,360) x 3.5% = 1,282.40 - 222.00 = 1,060.40.
    let caring = |year: i32| person("ky", "single", "1988-04-12", "", &kid("kid", "2018-03-03"), &format!("{}{}", pay(year, "40_000"), care(year, "4_000")));
    assert_eq!(figures(&caring(2025), 2025, &["ky-child-care-credit", "ky-family-size-credit", "ky-income-tax"]), ["132.00", "none", "1337.20"]);
    assert_eq!(figures(&caring(2024), 2024, &["ky-child-care-credit", "ky-income-tax"]), ["132.00", "1341.60"]);
    assert_eq!(figures(&caring(2026), 2026, &["child-care-credit", "ky-child-care-credit", "ky-income-tax"]), ["1110.00", "222.00", "1060.40"]);
    assert!(said(&caring(2026)).is_empty(), "{:?}", said(&caring(2026)));
}

#[test]
fn kentucky_has_the_larger_of_the_standard_and_the_itemized_deduction_whatever_the_federal_return_took() {
    // 60,000 USD of pay and 5,000 USD of gifts: the federal return takes the standard deduction, Kentucky "even if you do not itemize for federal
    // purposes" the larger of 3,270 and 5,000: (60,000 - 5,000) x 4% = 2,200.00.
    let journal = format!("{}2025-06-01 checking -> charity-x 5_000 USD\n", pay(2025, "60_000"));
    let book = person("ky", "single", "1988-04-12", "", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "ky-taxable-income", "ky-income-tax"]), ["none", "55000.00", "2200.00"]);
}

// ─── The states with no tax on wages ────────────────────────────────────────

#[test]
fn a_state_with_no_tax_on_wages_has_no_credit_for_a_family_either() {
    // A parent with a child and care has the federal credits and nothing of the state's: no laws of the state, and no tally of its.
    for state in ["fl", "tn", "tx"] {
        let journal = format!("{}{}", pay(2025, "40_000"), care(2025, "4_000"));
        let book = person(state, "single", "1988-04-12", "", &kid("kid", "2020-05-05"), &journal);
        let (_, outcome) = run(&book, "2026-12-31");
        assert!(!outcome.laws.iter().any(|(_, system)| system == &format!("us/{state}")), "{state} has no laws");
        assert_eq!(tally(&book, &outcome, 2025, "child-care-credit"), "660.00", "{state}: the federal credit");
        assert!(said(&book).is_empty(), "{state}: {:?}", said(&book));
    }
}
