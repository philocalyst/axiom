//! The family credits, the federal choices and the tax tables of Louisiana, North Carolina, Oklahoma, South Carolina and
//! West Virginia, each worked by hand from the figures of the state's own forms.

use axiom_model::Book;
use axiom_testkit::*;

/// A resident of `state` filing as `filing`, born 1988-04-12, with the `rest` of the book (dependents, laws, accounts) and
/// the `journal`.
fn resident(state: &str, filing: &str, rest: &str, journal: &str) -> Book {
    born("1988-04-12", state, filing, rest, journal)
}

/// The same, born `born`.
fn born(born: &str, state: &str, filing: &str, rest: &str, journal: &str) -> Book {
    let text = format!("base USD\nuse std\nuse us\nuse us/529\nuse us/{state}\n\nentity me : person\n  born {born}\n  filing {filing}\n  lives us/{state}\n  checking : deposit\n\nentity acme : employer\nentity daycare : org\nentity school : org\nentity clinic : org\n  purpose medical\n{rest}");
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  checking 200_000 USD\n{journal}"))])
}

/// A dependent of `me`.
fn kid(name: &str, born: &str) -> String {
    format!("entity {name} : person\n  born {born}\n  claimed-by me\n")
}

/// `count` dependents born 2015-05-05 (under 13 and under 17 in 2024, 2025 and 2026), claimed by `me`.
fn kids(count: u32) -> String {
    (1..=count).map(|n| kid(&format!("kid-{n}"), "2015-05-05")).collect()
}

fn pay(year: i32, amount: &str) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

/// The tallies of `year`, as text.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    // (the federal return's warnings of the estimated tax of a book that paid none are not what is asked here)
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != axiom_syntax::Severity::Note && !d.message.starts_with("estimated tax")).map(|d| d.message.as_str()).collect();
    assert!(said.is_empty(), "{said:?}");
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// The amount owed for `year` for the obligation `name`, as text (negative: a refund).
#[track_caller]
fn owed(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    outcome.owing(year, name).map(|q| q.display(2).to_string()).unwrap_or_else(|| "none".to_owned())
}

// --- Louisiana --------------------------------------------------------------------------------------------------------

#[test]
fn louisianas_tax_table_of_2024_is_the_tax_at_the_middle_of_each_250_row_at_the_exemptions() {
    // Rows of the 2024 IT-540 tax table (https://dam.ldr.la.gov/taxforms/IT540(2024)D13%20TT.pdf), by filing status, the
    // exemptions claimed (the filer, the spouse of a joint return, the dependents) and the income, which is the pay.
    // (status, dependents, pay, the row's printed tax)
    let rows = [
        ("single", 0, "9_100", "86"),              // 9,000 to 9,250, 1 exemption
        ("single", 4, "9_100", "12"),              // 5
        ("single", 5, "9_100", "none"),            // 6: 9,500 allowed, the row is under it: no tax
        ("single", 0, "20_100", "415"),            // 20,000 to 20,250: 1
        ("single", 1, "20_100", "396"),            // 2
        ("single", 3, "20_100", "359"),            // 4
        ("single", 7, "20_100", "285"),            // 8
        ("single", 8, "20_100", "250"),            // 9 exemptions: 1,000 off the income, 19,000 to 19,250 at 8: 250
        ("single", 2, "30_100", "728"),            // 30,000 to 30,250: 3
        ("single", 2, "50_100", "1429"),           // 50,000 to 50,250: 3
        ("head-of-household", 2, "30_100", "645"), // 30,000 to 30,250, 3 exemptions on the 9,000 amount
        ("head-of-household", 4, "30_100", "599"), // 5: the allowance goes over the first bracket, 12,500
        ("joint", 0, "40_100", "825"),             // 40,000 to 40,250: 2 exemptions, the least a joint return has
        ("joint", 3, "40_100", "770"),             // 5
    ];
    for (status, dependents, wages, want) in rows {
        let book = resident("la", status, &kids(dependents), &pay(2024, wages));
        let want = if want == "none" { want.to_owned() } else { format!("{want}.00") };
        assert_eq!(figures(&book, 2024, &["la-income-tax"]), [want], "{status} {dependents} {wages}");
    }
}

#[test]
fn louisianas_tax_over_the_end_of_the_table_is_the_formula_and_2025_and_after_round_three_percent_to_the_dollar() {
    // 2024, single, 61,000 USD (over 51,000): 1.85% of 12,500 (231.25) and 3.5% of 37,500 (1,312.50) and 4.25% of 11,000
    // (467.50), 2,011.25, less the same tax on the 4,500 USD deduction (83.25): 1,928.00.
    let book = resident("la", "single", "", &pay(2024, "61_000"));
    assert_eq!(figures(&book, 2024, &["la-income-tax"]), ["1928.00"]);
    // Joint, 110,000 USD: 462.50 + 2,625.00 + 425.00 = 3,512.50, less the tax on 9,000 (166.50): 3,346.00.
    let book = resident("la", "joint", "", &pay(2024, "110_000"));
    assert_eq!(figures(&book, 2024, &["la-income-tax"]), ["3346.00"]);
    // 2025: 3% of the income over the deduction (12,500 single, 25,000 joint), to the nearest dollar (line 11).
    for (status, wages, want) in [("single", "60_000", "1425"), ("single", "60_015", "1425"), ("single", "60_030", "1426"), ("joint", "80_000", "1650")] {
        let book = resident("la", status, &kids(1), &pay(2025, wages));
        assert_eq!(figures(&book, 2025, &["la-income-tax"]), [format!("{want}.00")], "{status} {wages}");
    }
    // 2026 (the deduction of the withholding tables, 12,875): 3% of 47,125 is 1,413.75: 1,414.
    let book = resident("la", "single", "", &pay(2026, "60_000"));
    assert_eq!(figures(&book, 2026, &["la-income-tax"]), ["1414.00"]);
}

#[test]
fn louisianas_return_that_itemized_federally_takes_the_medical_expenses_over_the_federal_standard_deduction() {
    // 2025, single, 100,000 USD of pay and 30,020 USD of medical expenses: over 7.5% of the income (7,500) 22,520 USD is the
    // federal deduction, more than the standard deduction (15,750), so the return itemizes; Louisiana takes the 22,520 less
    // the 15,750 (line 9D): 6,770; the income is 93,230, less the deduction 12,500, 80,730, at 3%: 2,421.90, 2,422.
    let journal = format!("{}2025-05-01 checking -> clinic 30_020 USD #medical\n", pay(2025, "100_000"));
    let book = resident("la", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "la-medical-deduction", "la-taxable-income", "la-income-tax"]), ["1", "6770.00", "80730.00", "2422.00"]);
    // 2024: the floor is 14,600 USD: 22,520 less it is 7,920; the income 92,080; the tax is over the table's end, 231.25 +
    // 1,312.50 + 4.25% of 42,080 (1,788.40) = 3,332.15, less the tax on 4,500 (83.25): 3,248.90, 3,249.
    let journal = format!("{}2024-05-01 checking -> clinic 30_020 USD #medical\n", pay(2024, "100_000"));
    let book = resident("la", "single", "", &journal);
    assert_eq!(figures(&book, 2024, &["la-medical-deduction", "la-income-tax"]), ["7920.00", "3249.00"]);
    // A filer who did not itemize has none of it: a filer born 1950 has the standard deduction and the additional amount
    // (15,750 and 2,000 in 2025 for a single filer, 17,750), so 16,000 USD of medical expenses over the floor (15,750) are
    // not itemized: no medical deduction, 3% of 87,500: 2,625.
    let journal = format!("{}2025-05-01 checking -> clinic 23_500 USD #medical\n", pay(2025, "100_000"));
    let book = born("1950-06-15", "la", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["medical-expenses", "itemizes", "la-medical-deduction", "la-income-tax"]), ["16000.00", "none", "none", "2625.00"]);
}

#[test]
fn louisianas_earned_income_credit_is_5_percent_of_the_federal_credit_to_the_dollar_and_is_paid_beyond_the_tax() {
    // 2024, single, no children, 7,000 USD of pay: the federal credit is 7.65% of the row's middle, 7,025: 537; 5% is 26.85: 27.
    let book = resident("la", "single", "", &pay(2024, "7_000"));
    assert_eq!(figures(&book, 2024, &["earned-income-credit", "la-earned-income-credit", "la-income-tax"]), ["537.00", "27.00", "49.00"]);
    // The tax is the table's row of 7,000 to 7,250 (the middle's 2,625 over the 4,500 at 1.85%: 48.56, 49), less the credit.
    assert_eq!(owed(&book, 2024, "la-income-tax"), "22.00");
    // One child, 20,000 USD, 2024: federal 4,213, 5% 210.65: 211; the tax (table, 2 exemptions) 396; owed 185.
    let book = resident("la", "single", &kids(1), &pay(2024, "20_000"));
    assert_eq!(figures(&book, 2024, &["earned-income-credit", "la-earned-income-credit", "la-income-tax"]), ["4213.00", "211.00", "396.00"]);
    assert_eq!(owed(&book, 2024, "la-income-tax"), "185.00");
    // 2025, one child, 20,000 USD: federal 4,328 (34% of 12,730), 5% is 216.40: 216; the tax is 3% of 7,500 (a standard
    // deduction only): 225; owed 9.
    let book = resident("la", "single", &kids(1), &pay(2025, "20_000"));
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "la-earned-income-credit", "la-income-tax"]), ["4328.00", "216.00", "225.00"]);
    assert_eq!(owed(&book, 2025, "la-income-tax"), "9.00");
    // Phased out, 2024, one child, 30,000: the federal credit is 4,213 less 15.98% of 7,305 (1,167.39), 3,046; 5% is 152.30: 152.
    let book = resident("la", "single", &kids(1), &pay(2024, "30_000"));
    assert_eq!(figures(&book, 2024, &["earned-income-credit", "la-earned-income-credit"]), ["3046.00", "152.00"]);
}

#[test]
fn louisianas_child_care_credit_is_half_the_federal_percentage_of_the_care_at_25000_or_less_and_a_share_of_the_federal_credit_above() {
    // 2024, single, one child under 13, 20,000 USD of pay and 4,000 of care: the expenses are counted to 3,000, the percentage
    // for an income of 19,000 to 21,000 is 32 (line 8), and half of 3,000 at 32% is 480 (line 10).
    let care = |year: i32, wages: &str, amount: &str| format!("{}{year}-04-01 checking -> daycare {amount} USD #childcare\n", pay(year, wages));
    let book = resident("la", "single", &kids(1), &care(2024, "20_000", "4_000"));
    assert_eq!(figures(&book, 2024, &["la-refundable-child-care", "la-child-care-credit"]), ["480.00", "none"]);
    // Two children, 8,000 of care (6,000 counted), 14,000 USD (35%, line 8's first row): 50% of 6,000 at 35% is 1,050.
    let book = resident("la", "single", &kids(2), &care(2024, "14_000", "8_000"));
    assert_eq!(figures(&book, 2024, &["la-refundable-child-care"]), ["1050.00"]);
    // The earned income limits it: 2,000 USD of pay: 50% of 2,000 at 35%: 350.
    let book = resident("la", "single", &kids(1), &care(2024, "2_000", "4_000"));
    assert_eq!(figures(&book, 2024, &["la-refundable-child-care"]), ["350.00"]);
    // 25,000 USD is the last income of the refundable credit: 10,000 USD over 15,000 is 5 steps, 30%: 50% of 3,000 at 30% is
    // 450; at 25,001 it is the nonrefundable credit.
    let book = resident("la", "single", &kids(1), &care(2024, "25_000", "4_000"));
    assert_eq!(figures(&book, 2024, &["la-refundable-child-care"]), ["450.00"]);
    let book = resident("la", "single", &kids(1), &care(2024, "25_001", "4_000"));
    assert_eq!(figures(&book, 2024, &["la-refundable-child-care"]), ["none"]);
    // 2026 (the federal credit begins at 50%): 20,000 USD: 3 steps, 47%: 50% of 3,000 at 47% is 705 (verify).
    let book = resident("la", "single", &kids(1), &care(2026, "20_000", "4_000"));
    assert_eq!(figures(&book, 2026, &["la-refundable-child-care"]), ["705.00"]);
}

#[test]
fn louisianas_child_care_credit_over_25000_is_a_share_of_the_federal_credit_limited_by_the_tax_the_refundable_credits_leave() {
    let care = |year: i32, wages: &str, amount: &str| format!("{}{year}-04-01 checking -> daycare {amount} USD #childcare\n", pay(year, wages));
    // 2024, single, one child, 30,000 USD of pay, 3,000 of care: the federal credit is 27% (8 steps over 15,000) of 3,000, 810;
    // Louisiana's is 30% of it: 243. The tax (table, 2 exemptions, the row of 30,000 to 30,250) is 746, the earned income credit
    // 152 (5% of the federal 3,046), so the room is 594 and the credit is whole; owed 746 - 152 - 243 = 351.
    let book = resident("la", "single", &kids(1), &care(2024, "30_000", "3_000"));
    assert_eq!(figures(&book, 2024, &["child-care-credit", "la-income-tax", "la-earned-income-credit", "la-child-care-credit"]), ["810.00", "746.00", "152.00", "243.00"]);
    assert_eq!(owed(&book, 2024, "la-income-tax"), "351.00");
    // Over 35,000 USD the share is 10%: 2025, 40,000 USD, the federal rate 22% (13 steps) of 3,000, 660; 10% is 66.
    let book = resident("la", "single", &kids(1), &care(2025, "40_000", "3_000"));
    assert_eq!(figures(&book, 2025, &["child-care-credit", "la-child-care-credit"]), ["660.00", "66.00"]);
    // Over 60,000 USD it is the lesser of 25 USD and 10%: 100,000 USD, the federal rate 20% of 3,000, 600: 10% is 60, 25.
    let book = resident("la", "single", &kids(1), &care(2025, "100_000", "3_000"));
    assert_eq!(figures(&book, 2025, &["child-care-credit", "la-child-care-credit"]), ["600.00", "25.00"]);
    // The tax the credits leave limits it: seven children, 33,000 USD, 6,000 of care: the federal credit is 26% of 6,000,
    // 1,560, and Louisiana's 30% is 468; the tax (the row of 33,000 to 33,250 with 8 exemptions) is 740, the earned income
    // credit 283 (5% of the federal 5,660), so 457 is taken, and 11 is carried a year.
    let book = resident("la", "single", &kids(7), &care(2024, "33_000", "6_000"));
    assert_eq!(figures(&book, 2024, &["la-income-tax", "la-earned-income-credit", "la-child-care-credit", "la-care-carried-1"]), ["740.00", "283.00", "457.00", "11.00"]);
    assert_eq!(owed(&book, 2024, "la-income-tax"), "none", "the tax is paid in full by the credits");
}

#[test]
fn louisianas_carried_child_care_credit_is_used_oldest_first_before_the_year_and_lasts_five_years() {
    // A credit of 100 USD of age 5 and one of 50 USD of age 1 (the 2024 year's tallies of a project law) come to 2025, when a
    // separate filer has 14,500 USD of pay: the tax is 3% of 2,000 (60), no earned income credit, no care: 60 USD is taken, from
    // the oldest, and the 40 left of it is lost; the 50 USD of the other is carried, a year older.
    let seed = "law seed\n  each year closing 04-15\n  when year == 2024\n  count 100 USD as la-care-carried-5\n  count 50 USD as la-care-carried-1\n";
    let book = resident("la", "separate", seed, &format!("{}{}", pay(2024, "1_000"), pay(2025, "14_500")));
    assert_eq!(figures(&book, 2025, &["la-income-tax", "la-child-care-credit", "la-care-carried-1", "la-care-carried-2", "la-care-carried-5"]), ["60.00", "60.00", "none", "50.00", "none"]);
}

#[test]
fn louisianas_school_expense_deduction_is_the_tuition_and_half_of_the_other_expenses_up_to_6000_for_each_dependent() {
    let paid = |year: i32, wages: &str, flows: &str| format!("{}{flows}", pay(year, wages)).replace("YEAR", &year.to_string());
    // 2024, single, two dependents, 60,000 USD: the first's nonpublic tuition of 9,000 is limited to 6,000, the second's public
    // school expenses of 8,000 are half, 4,000: 10,000 off the income, 50,000, the table's row of 50,000 to 50,250 at 3
    // exemptions: 1,429.
    let flows = "YEAR-08-01 checking -> school 9_000 USD #k12-tuition for kid-1\nYEAR-08-02 checking -> school 8_000 USD #public-school for kid-2\n";
    let book = resident("la", "single", &kids(2), &paid(2024, "60_000", flows));
    assert_eq!(figures(&book, 2024, &["la-school-deduction", "la-income-tax"]), ["10000.00", "1429.00"]);
    // The dependent's expenses together are limited to 6,000: 9,000 of tuition and 1,500 of public school fees (the
    // department's example), one dependent: 6,000; the income 54,000, over the table: 231.25 + 1,312.50 + 170 = 1,713.75,
    // less the tax on 5,500 (101.75): 1,612.
    let flows = "YEAR-08-01 checking -> school 9_000 USD #k12-tuition for kid-1\nYEAR-08-02 checking -> school 1_500 USD #public-school for kid-1\n";
    let book = resident("la", "single", &kids(1), &paid(2024, "60_000", flows));
    assert_eq!(figures(&book, 2024, &["la-school-deduction", "la-income-tax"]), ["6000.00", "1612.00"]);
    // 2025: 4,000 of tuition and 3,000 of home school books for the one child: 4,000 + 1,500 = 5,500 (under the limit); the income
    // 54,500, less 12,500: 42,000 at 3%: 1,260.
    let flows = "YEAR-08-01 checking -> school 4_000 USD #k12-tuition for kid-1\nYEAR-08-02 checking -> school 3_000 USD #home-school for kid-1\n";
    let book = resident("la", "single", &kids(1), &paid(2025, "60_000", flows));
    assert_eq!(figures(&book, 2025, &["la-school-deduction", "la-income-tax"]), ["5500.00", "1260.00"]);
    // It is no more than the taxable income: 7,000 USD of pay, 2024, one dependent (5,500 allowed): 1,500 left; public school
    // expenses of 5,000 would be 2,500, so 1,500 is taken, the income is 5,500 and the tax is the row of 5,500 to 5,750 (2).
    let flows = "YEAR-08-02 checking -> school 5_000 USD #public-school for kid-1\n";
    let book = resident("la", "single", &kids(1), &paid(2024, "7_000", flows));
    assert_eq!(figures(&book, 2024, &["la-school-deduction", "la-income-tax"]), ["1500.00", "2.00"]);
    // Expenses written for nobody are a dependent's of no one: no deduction.
    let flows = "YEAR-08-01 checking -> school 4_000 USD #k12-tuition\n";
    let book = resident("la", "single", &kids(1), &paid(2025, "60_000", flows));
    assert_eq!(figures(&book, 2025, &["la-school-deduction"]), ["none"]);
}

// --- North Carolina ---------------------------------------------------------------------------------------------------

#[test]
fn north_carolinas_child_deduction_falls_by_500_at_each_income_limit_of_the_filing_status() {
    // The Child Deduction Table of the D-401 instructions (2024 and 2025): single 3,000 USD up to 20,000, then 2,500, 2,000, 1,500, 1,000,
    // 500 at each further 10,000, and none over 70,000; joint 3,000 up to 40,000 and a step of 20,000; head of household 3,000 up to
    // 30,000 and a step of 15,000. The taxable income is the income less the standard deduction (12,750 single, 25,500 joint,
    // 19,125 head of household) and the deduction for each child.
    // (year, status, children, pay, the deduction for each child, the taxable income)
    let cases = [
        (2025, "single", 1, "20_000", "3000", "4250"),   // 20,000 less 12,750 and 3,000
        (2025, "single", 1, "20_001", "2500", "4751"),   // a dollar over: one step
        (2025, "single", 2, "30_000", "2500", "12250"),  // 30,000 less 12,750 and 5,000
        (2025, "single", 1, "70_000", "500", "56750"),   // five steps
        (2025, "single", 1, "70_001", "0", "57251"),     // six: none
        (2025, "joint", 3, "100_000", "1500", "70000"),  // 100,000 less 25,500 and 4,500
        (2025, "joint", 3, "100_001", "1000", "71501"),
        (2024, "head-of-household", 2, "90_000", "1000", "68875"), // 90,000 less 19,125 and 2,000
        (2024, "head-of-household", 2, "90_001", "500", "69876"),
        (2024, "joint", 1, "40_000", "3000", "11500"),   // 40,000 less 25,500 and 3,000
    ];
    for (year, status, children, wages, each, taxable) in cases {
        let book = resident("nc", status, &kids(children), &pay(year, wages));
        let (want_each, want_children) = (each.parse::<u32>().unwrap(), children);
        let deduction = want_each * want_children;
        assert_eq!(figures(&book, year, &["qualifying-children", "nc-taxable-income"]), [want_children.to_string(), format!("{taxable}.00")], "{year} {status} {wages}: {deduction} of child deduction");
    }
    // The tax at the rate of the year: 2025 joint, 100,000 USD: 70,000 USD at 4.25% is 2,975; 2024, 4.5% of 68,875 is 3,099.375.
    let book = resident("nc", "joint", &kids(3), &pay(2025, "100_000"));
    assert_eq!(figures(&book, 2025, &["nc-income-tax"]), ["2975.00"]);
}

#[test]
fn north_carolina_takes_the_larger_of_its_deductions_whatever_the_federal_return_took() {
    // 2025, single, 60,000 USD of pay and 15,000 USD of gifts to charity: the federal standard deduction (15,750) is more, so the
    // federal return does not itemize (`itemizes` is none); North Carolina's itemized deductions (15,000) are more than its standard one
    // (12,750), and "even if you did not claim itemized deductions on your federal return" it deducts them: 45,000.
    let journal = format!("{}2025-06-01 checking -> school 15_000 USD #charity\n", pay(2025, "60_000"));
    let book = resident("nc", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "nc-itemized", "nc-taxable-income"]), ["none", "15000.00", "45000.00"]);
}

// --- Oklahoma ---------------------------------------------------------------------------------------------------------

#[test]
fn oklahoma_follows_the_federal_choice_to_itemize_even_when_its_own_itemized_deductions_are_the_less() {
    // 2025, single, 60,000 USD of pay and 15,000 USD of gifts to charity: the federal return takes the standard deduction (15,750,
    // `itemizes` is none), so Oklahoma's standard deduction (6,350) is taken and not the itemized 15,000: 60,000 less 6,350 and the
    // exemption of 1,000: 52,650.
    let journal = format!("{}2025-06-01 checking -> school 15_000 USD #charity\n", pay(2025, "60_000"));
    let book = resident("ok", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "ok-itemized", "ok-taxable-income"]), ["none", "15000.00", "52650.00"]);
    // 400,000 USD of pay and 20,000 USD withheld by Oklahoma: the federal return itemizes (the state tax, 20,000, is over 15,750) and
    // Oklahoma's itemized deductions, which take the state income tax out, are nothing, and are taken: 400,000 less 1,000: 399,000, whose
    // tax is 4,562 and 4.75% of 299,000 (14,202.50): 18,764.50.
    let journal = format!("{}2025-06-01 checking -> ok-otc 20_000 USD for 2025\n", pay(2025, "400_000"));
    let book = resident("ok", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "ok-itemized", "ok-taxable-income", "ok-income-tax"]), ["1", "none", "399000.00", "18764.50"]);
}

#[test]
fn oklahomas_child_credit_is_the_greater_of_20_percent_of_the_care_credit_and_5_percent_of_the_child_tax_credit_up_to_100000() {
    // 2025, single, one child, 60,000 USD: the federal child tax credit is 2,200 (the tax, 5,071.50, takes it whole), 5% is 110. The tax:
    // 60,000 less 6,350 and two exemptions (2,000) is 51,650, the line is taxed at 51,675: 153.50 + 4.75% of 44,475 (2,112.5625) = 2,266.0625,
    // 2,266; the credit comes off: 2,156 owed.
    let book = resident("ok", "single", &kids(1), &pay(2025, "60_000"));
    assert_eq!(figures(&book, 2025, &["child-tax-credit", "ok-income-tax", "ok-child-credit"]), ["2200.00", "2266.00", "110.00"]);
    assert_eq!(owed(&book, 2025, "ok-income-tax"), "2156.00");
    // With 3,000 USD paid for the child's care, the federal credit is 20% (the lowest percentage) of 3,000, 600; 20% of it is 120, more than 110.
    let journal = format!("{}2025-04-01 checking -> daycare 3_000 USD #childcare\n", pay(2025, "60_000"));
    let book = resident("ok", "single", &kids(1), &journal);
    assert_eq!(figures(&book, 2025, &["child-care-credit", "ok-child-credit"]), ["600.00", "120.00"]);
    // Over 100,000 USD of federal adjusted gross income there is none: 100,001, and at 100,000 there is: one child, 2,200 less 50 for each 1,000
    // over 200,000 (none), 110.
    let book = resident("ok", "single", &kids(1), &pay(2025, "100_000"));
    assert_eq!(figures(&book, 2025, &["ok-child-credit"]), ["110.00"]);
    let book = resident("ok", "single", &kids(1), &pay(2025, "100_001"));
    assert_eq!(figures(&book, 2025, &["ok-child-credit"]), ["none"]);
    // Prorated by the ratio of Oklahoma adjusted gross income to federal: 10,000 USD of interest on United States obligations (a project
    // law counts it) is not Oklahoma income: 50,000 of 60,000, 5/6 of 110, 91.67: 92.
    let interest = "law treasury-interest\n  each year closing 04-15\n  count 10_000 USD as total-income\n  count 10_000 USD as us-obligation-interest\n";
    let book = resident("ok", "single", &format!("{}{interest}", kids(1)), &pay(2025, "50_000"));
    assert_eq!(figures(&book, 2025, &["agi", "ok-subtractions", "ok-child-credit"]), ["60000.00", "10000.00", "92.00"]);
    // 2024: the credit is 5% of 2,000: 100.
    let book = resident("ok", "single", &kids(1), &pay(2024, "60_000"));
    assert_eq!(figures(&book, 2024, &["child-tax-credit", "ok-child-credit"]), ["2000.00", "100.00"]);
}

#[test]
fn oklahomas_earned_income_credit_is_5_percent_of_the_federal_credit_and_is_paid_beyond_the_tax() {
    // 2025, single, one child, 20,000 USD: the federal credit is 4,328; 5% is 216.40: 216. The child tax credit is 425 against the tax and
    // 1,700 additional: 2,125, 5% is 106.25: 106. Oklahoma's tax: 20,000 less 6,350 and 2,000: 11,650, the line taxed at 11,675: 153.50 +
    // 4.75% of 4,475 (212.5625) = 366.0625: 366. Owed: 366 - 106 - 216 = 44.
    let book = resident("ok", "single", &kids(1), &pay(2025, "20_000"));
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "ok-earned-income-credit", "ok-income-tax", "ok-child-credit"]), ["4328.00", "216.00", "366.00", "106.00"]);
    assert_eq!(owed(&book, 2025, "ok-income-tax"), "44.00");
    // 2024: the federal credit at 20,000 USD with one child is 4,213; 5%: 210.65: 211.
    let book = resident("ok", "single", &kids(1), &pay(2024, "20_000"));
    assert_eq!(figures(&book, 2024, &["earned-income-credit", "ok-earned-income-credit"]), ["4213.00", "211.00"]);
    // When the credits are more than the tax the earned income credit is paid: 2025, single, no children, 7,000 USD of pay: the federal
    // credit is 7.65% of the middle of the row (7,025), 537; 5% is 26.85: 27. The tax is nothing (7,000 is less than the deduction and the
    // exemption), so 27 is refunded.
    let book = resident("ok", "single", "", &pay(2025, "7_000"));
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "ok-income-tax", "ok-earned-income-credit"]), ["537.00", "none", "27.00"]);
    assert_eq!(owed(&book, 2025, "ok-income-tax"), "-27.00");
}

/// A row of a printed table: at least, but less than, the tax.
type Row = (u64, u64, u64);

/// A row of a table that has a tax for each number of exemptions: at least, but less than, the taxes.
type Banded = (u64, u64, &'static [u64]);

/// The tax of `state` for `year` of a single filer with `kids` dependents who is paid `wages`, as text.
#[track_caller]
fn state_tax(state: &str, filing: &str, dependents: u32, year: i32, wages: u64) -> String {
    let book = resident(state, filing, &kids(dependents), &pay(year, &wages.to_string()));
    figures(&book, year, &[&format!("{state}-income-tax")]).remove(0)
}

fn dollars(tax: u64) -> String {
    if tax == 0 { "none".to_owned() } else { format!("{tax}.00") }
}

#[test]
fn south_carolinas_tables_are_the_tax_at_the_middle_of_each_row_to_the_dollar() {
    // Rows printed in the SC1040TT tables of 2024 (https://dor.sc.gov/forms-site/Forms/SC1040TT_2024.pdf) and 2025
    // (https://dor.sc.gov/sites/dor/files/forms/SC1040TT_2025.pdf): "at least, but less than, your tax", the rows 50 USD wide to 7,000 USD
    // and 100 USD wide from there. The pay is the federal standard deduction (14,600 and 15,750 USD, single) and an income 10 USD into the
    // row. Of the 1,009 rows of 3,000 USD and over of each table, the 2025 rows are all reproduced; of 2024's, 82 whose exact tax is a half
    // dollar (a row of the 6.2% rate the department prints a dollar under the rounded half) are not, and none of them is here.
    let tables: [(i32, u64, &[Row]); 2] = [
        (2024, 14_600, &[(3600, 3650, 5), (4200, 4250, 23), (6250, 6300, 84), (6950, 7000, 105), (7000, 7100, 108), (9600, 9700, 186), (13700, 13800, 309), (17800, 17900, 448), (17900, 18000, 454), (21900, 22000, 702), (26000, 26100, 956), (30100, 30200, 1210), (38300, 38400, 1719), (42400, 42500, 1973), (46500, 46600, 2227), (50600, 50700, 2481), (58800, 58900, 2990), (62900, 63000, 3244), (67000, 67100, 3498), (71100, 71200, 3752), (79300, 79400, 4261), (83400, 83500, 4515), (87500, 87600, 4769), (91600, 91700, 5023), (99800, 99900, 5532), (99900, 100000, 5538)]),
        (2025, 15_750, &[(3600, 3650, 2), (4200, 4250, 20), (6250, 6300, 81), (6950, 7000, 102), (7000, 7100, 105), (9600, 9700, 183), (13700, 13800, 306), (17800, 17900, 429), (17900, 18000, 435), (21900, 22000, 675), (26000, 26100, 921), (30100, 30200, 1167), (34200, 34300, 1413), (38300, 38400, 1659), (42400, 42500, 1905), (46500, 46600, 2151), (50600, 50700, 2397), (54700, 54800, 2643), (58800, 58900, 2889), (62900, 63000, 3135), (67000, 67100, 3381), (71100, 71200, 3627), (75200, 75300, 3873), (79300, 79400, 4119), (83400, 83500, 4365), (87500, 87600, 4611), (91600, 91700, 4857), (95700, 95800, 5103), (99800, 99900, 5349), (99900, 100000, 5355)]),
    ];
    for (year, standard, rows) in tables {
        for &(lo, hi, tax) in rows {
            assert_eq!(state_tax("sc", "single", 0, year, lo + 10 + standard), dollars(tax), "{year}: the row of {lo} to {hi}");
        }
    }
    // From 100,000 USD of income the tax rate schedule: 2024, "multiply by 6.2%, subtract $659": 100,000 USD is 5,541 and 150,000 USD 8,641;
    // 2025, "by 6%, subtract $642": 100,000 USD is 5,358 and 150,000 USD is 8,358.
    for (year, standard, income, tax) in [(2024, 14_600, 100_000, 5_541), (2024, 14_600, 150_000, 8_641), (2025, 15_750, 100_000, 5_358), (2025, 15_750, 150_000, 8_358)] {
        assert_eq!(state_tax("sc", "single", 0, year, income + standard), dollars(tax), "{year} {income}");
    }
}

#[test]
fn louisianas_tax_table_of_2024_is_reproduced_in_the_rows_of_each_filing_status() {
    // Rows printed in the 2024 IT-540 tax table (https://dam.ldr.la.gov/taxforms/IT540(2024)D13%20TT.pdf), a row in every 29, with the
    // tax at each number of exemptions (the filer, the spouse of a joint return, dependents) claimed: columns 1 to 8, or 2 to 8 for a joint
    // return. The pay is an income 10 USD into the row.
    let single: &[Banded] = &[(0, 4500, &[0, 0, 0, 0, 0, 0, 0, 0]), (11500, 11750, &[132, 113, 95, 76, 58, 39, 21, 2]), (19000, 19250, &[380, 361, 343, 324, 306, 287, 269, 250]), (26250, 26500, &[634, 615, 597, 578, 560, 541, 523, 504]), (33500, 33750, &[887, 869, 850, 832, 813, 795, 776, 758]), (40750, 41000, &[1141, 1123, 1104, 1086, 1067, 1049, 1030, 1012]), (48000, 48250, &[1395, 1376, 1358, 1339, 1321, 1302, 1284, 1265])];
    let head: &[Banded] = &[(0, 9000, &[0, 0, 0, 0, 0, 0, 0, 0]), (16000, 16250, &[192, 173, 155, 136, 109, 74, 39, 4]), (23250, 23500, &[445, 427, 408, 390, 363, 328, 293, 258]), (30500, 30750, &[699, 681, 662, 644, 617, 582, 547, 512]), (37750, 38000, &[953, 934, 916, 897, 871, 836, 801, 766]), (45000, 45250, &[1207, 1188, 1170, 1151, 1124, 1089, 1054, 1019])];
    let joint: &[Banded] = &[(0, 9000, &[0, 0, 0, 0, 0, 0, 0]), (16000, 16250, &[132, 113, 95, 76, 58, 39, 21]), (23250, 23500, &[266, 247, 229, 210, 192, 173, 155]), (30500, 30750, &[493, 474, 456, 437, 419, 400, 382]), (37750, 38000, &[747, 728, 710, 691, 673, 654, 636]), (45000, 45250, &[1000, 982, 963, 945, 926, 908, 889]), (52250, 52500, &[1254, 1236, 1217, 1199, 1180, 1162, 1143]), (59500, 59750, &[1508, 1489, 1471, 1452, 1434, 1415, 1397]), (66750, 67000, &[1762, 1743, 1725, 1706, 1688, 1669, 1651]), (74000, 74250, &[2015, 1997, 1978, 1960, 1941, 1923, 1904]), (81250, 81500, &[2269, 2251, 2232, 2214, 2195, 2177, 2158]), (88500, 88750, &[2523, 2504, 2486, 2467, 2449, 2430, 2412]), (95750, 96000, &[2777, 2758, 2740, 2721, 2703, 2684, 2666])];
    for (status, first, rows) in [("single", 1, single), ("head-of-household", 1, head), ("joint", 2, joint)] {
        for &(lo, hi, taxes) in rows {
            for (k, &tax) in taxes.iter().enumerate() {
                if status == "head-of-household" && k == 0 {
                    continue; // (a head of household with no dependent is warned of, by the federal return)
                }
                assert_eq!(state_tax("la", status, k as u32, 2024, lo + 10), dollars(tax), "{status}: the row of {lo} to {hi} at {} exemptions", k + first);
            }
        }
    }
}

// --- South Carolina ---------------------------------------------------------------------------------------------------

#[test]
fn south_carolinas_dependents_who_have_not_reached_six_have_the_exemption_again() {
    // 2025, single, 60,000 USD, one dependent born 2021-03-03: two exemptions of 4,930 (line w and line t): 60,000 less the federal
    // standard deduction (15,750) and 9,860 is 34,390, the row of 34,300 to 34,400 at 34,350: 6% less 642: 1,419.
    let book = resident("sc", "single", &kid("tot", "2021-03-03"), &pay(2025, "60_000"));
    assert_eq!(figures(&book, 2025, &["sc-taxable-income", "sc-income-tax"]), ["34390.00", "1419.00"]);
    // A dependent born on 2020-01-01 is 5 at the end of 2025 and has the second exemption; one born on 2019-12-31 is 6 and has not:
    // three exemptions, 14,790: 60,000 - 15,750 - 14,790 = 29,460, the row of 29,400 to 29,500 at 29,450: 1,125.
    let book = resident("sc", "single", &(kid("five", "2020-01-01") + &kid("six", "2019-12-31")), &pay(2025, "60_000"));
    assert_eq!(figures(&book, 2025, &["sc-taxable-income", "sc-income-tax"]), ["29460.00", "1125.00"]);
    // 2024 (4,790 each; standard deduction 14,600): a dependent born 2019-06-01 is 5 and another born 2018-12-31 is 6: 50,000 -
    // 14,600 - 14,370 = 21,030, the row of 21,000 to 21,100 at 21,050: 6.2% of it less 659: 646.10, 646.
    let book = resident("sc", "single", &(kid("five", "2019-06-01") + &kid("six", "2018-12-31")), &pay(2024, "50_000"));
    assert_eq!(figures(&book, 2024, &["sc-taxable-income", "sc-income-tax"]), ["21030.00", "646.00"]);
}

#[test]
fn south_carolinas_earned_income_credit_is_125_percent_of_the_federal_one_and_the_tax_limits_it_with_the_care_credit() {
    // 2025, single, one child, 49,000 USD: the federal credit is 4,328 less 15.98% of 25,675 over 23,350 (4,102.67), 225; South
    // Carolina's is 125%: 281.25. The tax: 49,000 less 15,750 and 4,930 is 28,320, the row of 28,300 to 28,400 at 28,350: 1,059.
    let book = resident("sc", "single", &kids(1), &pay(2025, "49_000"));
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "sc-earned-income-credit", "sc-income-tax"]), ["225.00", "281.25", "1059.00"]);
    assert_eq!(owed(&book, 2025, "sc-income-tax"), "777.75");
    // With 3,000 USD of care for the child the credit for child and dependent care is 7% of 3,000: 210; both come off the tax:
    // 1,059 - 281.25 - 210 = 567.75.
    let journal = format!("{}2025-04-01 checking -> daycare 3_000 USD #childcare\n", pay(2025, "49_000"));
    let book = resident("sc", "single", &kids(1), &journal);
    assert_eq!(figures(&book, 2025, &["sc-child-care-credit", "sc-earned-income-credit"]), ["210.00", "281.25"]);
    assert_eq!(owed(&book, 2025, "sc-income-tax"), "567.75");
    // Two children and 8,000 of care: 6,000 USD are counted, 420; and a married person filing separately has none.
    let journal = format!("{}2025-04-01 checking -> daycare 8_000 USD #childcare\n", pay(2025, "49_000"));
    let book = resident("sc", "single", &kids(2), &journal);
    assert_eq!(figures(&book, 2025, &["sc-child-care-credit"]), ["420.00"]);
    let book = resident("sc", "separate", &kids(2), &journal);
    assert_eq!(figures(&book, 2025, &["sc-child-care-credit"]), ["none"]);
    // The earned income of the filer limits the care counted: 2,000 USD of pay and 4,000 of care: 7% of 2,000 is 140 (no tax: the
    // credit is lost).
    let journal = format!("{}2025-04-01 checking -> daycare 4_000 USD #childcare\n", pay(2025, "2_000"));
    let book = resident("sc", "single", &kids(1), &journal);
    assert_eq!(figures(&book, 2025, &["sc-child-care-credit", "sc-income-tax"]), ["140.00", "none"]);
    assert_eq!(owed(&book, 2025, "sc-income-tax"), "none", "a nonrefundable credit is not paid");
    // 2026: at most 200 USD of the earned income credit (Act 110): the federal credit at 49,000 USD is 4,427 less 15.98% of 25,135
    // over 23,890, 410; 125% is 512.50, and 200 is allowed. The tax of 2026 is the adjusted gross income less the SCIAD (reduced by 2,450 at
    // 49,000: 12,550) and the exemption (4,930): 31,520, the row of 31,500 to 31,600 at 31,550: 5.21% of it less 966: 678 (verify).
    let book = resident("sc", "single", &kids(1), &pay(2026, "49_000"));
    assert_eq!(figures(&book, 2026, &["earned-income-credit", "sc-earned-income-credit", "sc-income-tax"]), ["410.00", "200.00", "678.00"]);
    assert_eq!(owed(&book, 2026, "sc-income-tax"), "478.00");
}

#[test]
fn south_carolina_adds_back_the_state_tax_of_a_return_that_itemized_federally() {
    // 2025, single, 100,000 USD of pay, 30,000 to charity and 5,000 withheld by South Carolina: the federal return itemizes (35,000 over
    // the standard deduction, 15,750) and South Carolina adds back the least of the excess over the standard deduction (19,250), the
    // state tax (5,000) and what the 40,000 cap leaves (35,000): 5,000. The federal taxable income is 65,000, South Carolina's 70,000, the
    // row of 70,000 to 70,100 at 70,050: 6% less 642: 3,561; owed 3,561 less 5,000 withheld.
    let journal = format!("{}2025-06-01 checking -> school 30_000 USD #charity\n2025-06-02 checking -> sc-dor 5_000 USD for 2025\n", pay(2025, "100_000"));
    let book = resident("sc", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "sc-addback", "taxable-income", "sc-taxable-income", "sc-income-tax"]), ["1", "5000.00", "65000.00", "70000.00", "3561.00"]);
    assert_eq!(owed(&book, 2025, "sc-income-tax"), "-1439.00");
    // The excess over the standard deduction is the less: 12,000 to charity and 6,000 of state tax is 18,000, 2,250 over 15,750: the
    // addback is 2,250 (not the 6,000); the taxable income is 82,000 and 84,250: the row of 84,200 to 84,300 at 84,250: 4,413.
    let journal = format!("{}2025-06-01 checking -> school 12_000 USD #charity\n2025-06-02 checking -> sc-dor 6_000 USD for 2025\n", pay(2025, "100_000"));
    let book = resident("sc", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["sc-addback", "sc-taxable-income", "sc-income-tax"]), ["2250.00", "84250.00", "4413.00"]);
    // A return that took the standard deduction adds nothing back, though state tax was paid: 5,000 withheld is under the standard
    // deduction (`itemizes` is none): 100,000 less 15,750 is 84,250.
    let journal = format!("{}2025-06-02 checking -> sc-dor 5_000 USD for 2025\n", pay(2025, "100_000"));
    let book = resident("sc", "single", "", &journal);
    assert_eq!(figures(&book, 2025, &["itemizes", "sc-addback", "sc-taxable-income"]), ["none", "none", "84250.00"]);
    // 2024 (the cap on the taxes was 10,000, the standard deduction 14,600): 20,000 to charity and 6,000 of state tax is 26,000, 11,400 over
    // the standard deduction; the addback is the 6,000; the federal taxable income is 74,000 and South Carolina's 80,000: the row of 80,000
    // to 80,100 at 80,050: 6.2% less 659: 4,304.10, 4,304.
    let journal = format!("{}2024-06-01 checking -> school 20_000 USD #charity\n2024-06-02 checking -> sc-dor 6_000 USD for 2024\n", pay(2024, "100_000"));
    let book = resident("sc", "single", "", &journal);
    assert_eq!(figures(&book, 2024, &["sc-addback", "sc-taxable-income", "sc-income-tax"]), ["6000.00", "80000.00", "4304.00"]);
    // 2026 begins at the adjusted gross income and adds nothing back.
    let journal = format!("{}2026-06-01 checking -> school 30_000 USD #charity\n2026-06-02 checking -> sc-dor 5_000 USD for 2026\n", pay(2026, "100_000"));
    let book = resident("sc", "single", "", &journal);
    assert_eq!(figures(&book, 2026, &["sc-addback"]), ["none"]);
}

// --- West Virginia ----------------------------------------------------------------------------------------------------

#[test]
fn west_virginias_low_income_earned_income_exclusion_is_the_least_of_the_income_the_earned_income_and_10000() {
    // 2025, single, 8,000 USD of pay: the least of 8,000, 8,000 and 10,000 is excluded: no taxable income. 10,000 USD: all of it.
    for wages in ["8_000", "10_000"] {
        let book = resident("wv", "single", "", &pay(2025, wages));
        assert_eq!(figures(&book, 2025, &["wv-earned-income-exclusion", "wv-taxable-income"]), [format!("{}.00", wages.replace('_', "")), "none".to_owned()]);
    }
    // A dollar over the limit has none: 10,001 less the exemption of 2,000 is 8,001, the row of 8,000 to 8,100 at 8,050: 2.22% of 8,050
    // is 178.71, 179 (2025).
    let book = resident("wv", "single", "", &pay(2025, "10_001"));
    assert_eq!(figures(&book, 2025, &["wv-earned-income-exclusion", "wv-taxable-income", "wv-income-tax"]), ["none", "8001.00", "179.00"]);
    // Earned income less than the income: 6,000 of pay and 3,500 of income that is not earned (a project law counts it into the income):
    // the least of 9,500, 6,000 and 10,000: 6,000; the taxable income 9,500 less 6,000 and 2,000: 1,500.
    let other = "law not-earned\n  each year closing 04-15\n  count 3_500 USD as total-income\n";
    let book = resident("wv", "single", other, &pay(2025, "6_000"));
    assert_eq!(figures(&book, 2025, &["agi", "wv-earned-income-exclusion", "wv-taxable-income"]), ["9500.00", "6000.00", "1500.00"]);
    // A married person filing separately: 5,000 USD is the limit and the most.
    let book = resident("wv", "separate", "", &pay(2025, "5_000"));
    assert_eq!(figures(&book, 2025, &["wv-earned-income-exclusion"]), ["5000.00"]);
    let book = resident("wv", "separate", "", &pay(2025, "5_001"));
    assert_eq!(figures(&book, 2025, &["wv-earned-income-exclusion"]), ["none"]);
}

#[test]
fn west_virginias_family_tax_credit_falls_by_10_points_for_each_300_over_the_limit_of_the_family_size() {
    // 2025, single, one dependent: a family of two, whose limit is 21,150 USD (the Family Tax Credit Table 1, size 2: 100% up to it, 90%
    // to 21,450, 80% to 21,750, ... 10% to 23,850 and none over). The tax is that of the pay less two exemptions (4,000): the row of
    // 17,100 to 17,200 at 17,150 is 222 + 2.96% of 7,150 (211.64) = 433.64, 434; the row of 17,400 to 17,500 at 17,450 is 222 + 2.96% of
    // 7,450 (220.52) = 442.52, 443; the row of 19,800 to 19,900 at 19,850 is 222 + 2.96% of 9,850 (291.56) = 513.56, 514.
    // (pay, the tax, the credit: that share of the tax)
    let cases = [
        ("21_150", "434.00", "434.00"),
        ("21_151", "434.00", "390.60"),
        ("21_450", "443.00", "398.70"),
        ("21_451", "443.00", "354.40"),
        ("23_850", "514.00", "51.40"),
        ("23_851", "514.00", "none"),
    ];
    for (wages, tax, credit) in cases {
        let book = resident("wv", "single", &kids(1), &pay(2025, wages));
        assert_eq!(figures(&book, 2025, &["wv-income-tax", "wv-family-credit"]), [tax, credit], "{wages}");
    }
    assert_eq!(owed(&resident("wv", "single", &kids(1), &pay(2025, "21_150")), 2025, "wv-income-tax"), "none", "the whole tax is the credit");
    assert_eq!(owed(&resident("wv", "single", &kids(1), &pay(2025, "21_151")), 2025, "wv-income-tax"), "43.40");
    // A joint return with two dependents, 2025: a family of 4, the limit 32,150 USD (Table 1). 33,000 USD of pay is 850 over: 3 bands, 70%.
    // The tax: 33,000 less four exemptions (8,000) is 25,000, the row of 25,000 to 25,060 at 25,030: 2.22% of 10,000 (222) + 2.96% of 15,000
    // (444) + 3.33% of 30 (0.999) = 666.999, 667; the credit is 70% of it: 466.90.
    let book = resident("wv", "joint", &kids(2), &pay(2025, "33_000"));
    assert_eq!(figures(&book, 2025, &["wv-taxable-income", "wv-income-tax", "wv-family-credit"]), ["25000.00", "667.00", "466.90"]);
    // A surviving spouse's extra exemption is no part of the family size (box d): one and a child, a family of 2, the limit 21,150; the
    // exemptions are three (the filer's, the one more and the child's: 6,000), so 21,150 USD of pay is 15,150 taxable, the row of 15,100
    // to 15,200 at 15,150: 222 + 2.96% of 5,150 (152.44) = 374.44, 374, and all of it is the credit.
    let book = resident("wv", "surviving-spouse", &kids(1), &pay(2025, "21_150"));
    assert_eq!(figures(&book, 2025, &["wv-taxable-income", "wv-income-tax", "wv-family-credit"]), ["15150.00", "374.00", "374.00"]);
    // A married person filing separately has the second table (Table 2, size 1: 7,825 USD, bands of 150): 8,000 USD is 175 over, 2 bands,
    // 80%. The tax is not the table's: 6,000 after the exemption at the separate schedule: 2.22% of 5,000 (111) + 2.96% of 1,000 (29.60) =
    // 140.60; the credit 112.48; owed 28.12.
    let book = resident("wv", "separate", "", &pay(2025, "8_000"));
    assert_eq!(figures(&book, 2025, &["wv-income-tax", "wv-family-credit"]), ["140.60", "112.48"]);
    assert_eq!(owed(&book, 2025, "wv-income-tax"), "28.12");
    // 2024 (limits 15,060 USD and 5,380 more for each person): single, 15,500 USD: 440 over, 2 bands, 80%: the tax of 13,500 (the row
    // of 13,500 to 13,600 at 13,550: 236 + 3.15% of 3,550 (111.825)) is 348, and the credit 278.40. 15,500 + 4,940 = 20,000 is 17 bands: none.
    let book = resident("wv", "single", "", &pay(2024, "15_500"));
    assert_eq!(figures(&book, 2024, &["wv-income-tax", "wv-family-credit"]), ["348.00", "278.40"]);
    let book = resident("wv", "single", "", &pay(2024, "20_000"));
    assert_eq!(figures(&book, 2024, &["wv-family-credit"]), ["none"]);
    // 2026 (the poverty guideline of 2026, 15,960 USD; verify): 16,000 USD is 40 over, 1 band, 90%. The tax: 14,000 taxable, the row
    // of 14,000 to 14,100 at 14,050 at the rates of 2026: 2.11% of 10,000 (211) + 2.81% of 4,050 (113.805, 113.80) = 324.80, 325; the
    // credit 292.50.
    let book = resident("wv", "single", "", &pay(2026, "16_000"));
    assert_eq!(figures(&book, 2026, &["wv-income-tax", "wv-family-credit"]), ["325.00", "292.50"]);
    // A return that pays the alternative minimum tax has none (a project law counts 100 USD of it).
    let minimum = "law minimum\n  each year closing 04-15\n  count 100 USD as alternative-minimum-tax\n";
    let book = resident("wv", "single", minimum, &pay(2025, "15_000"));
    assert_eq!(figures(&book, 2025, &["wv-family-credit"]), ["none"]);
}

#[test]
fn west_virginias_credit_for_child_and_dependent_care_is_half_the_federal_credit_and_the_tax_limits_it_with_the_family_credit() {
    let care = |year: i32, wages: &str, amount: &str| format!("{}{year}-04-01 checking -> daycare {amount} USD #childcare\n", pay(year, wages));
    // 2025, single, one child, 49,000 USD, 3,000 USD of care: the federal credit is 20% (the percentage has fallen to its floor) of
    // 3,000, 600; half is 300. The tax: 49,000 less two exemptions is 45,000, the row of 45,000 to 45,050 at 45,025: 222 + 2.96% of
    // 15,000 (444) + 3.33% of 15,000 (499.50) + 4.44% of 5,025 (223.11) = 1,388.61, 1,389; owed 1,389 - 300 = 1,089.
    let book = resident("wv", "single", &kids(1), &care(2025, "49_000", "3_000"));
    assert_eq!(figures(&book, 2025, &["child-care-credit", "wv-child-care-credit", "wv-income-tax", "wv-family-credit"]), ["600.00", "300.00", "1389.00", "none"]);
    assert_eq!(owed(&book, 2025, "wv-income-tax"), "1089.00");
    // Two children and 8,000 USD of care (6,000 counted): 20% of 6,000, 1,200; half, 600.
    let book = resident("wv", "single", &kids(2), &care(2025, "49_000", "8_000"));
    assert_eq!(figures(&book, 2025, &["wv-child-care-credit"]), ["600.00"]);
    // The credits are no more than the tax: 21,150 USD of pay is a family of two at the whole of the limit, so the family credit is the whole
    // tax (434) and the care credit (the federal percentage is 31 (4 bands of 2,000 over 15,000 USD): 620 of 2,000 USD of care, which the federal tax of
    // 540, 10% of 5,400, limits to 540; half is 270) is lost: nothing is owed or refunded for it.
    let book = resident("wv", "single", &kids(1), &care(2025, "21_150", "2_000"));
    assert_eq!(figures(&book, 2025, &["wv-income-tax", "wv-family-credit", "wv-child-care-credit"]), ["434.00", "434.00", "270.00"]);
    assert_eq!(owed(&book, 2025, "wv-income-tax"), "none");
    // 2024: the same share (the statute from 2024): 2,400 USD of care at 49,000 USD of pay: 20% of 2,400, 480; half, 240.
    let book = resident("wv", "single", &kids(1), &care(2024, "49_000", "2_400"));
    assert_eq!(figures(&book, 2024, &["child-care-credit", "wv-child-care-credit"]), ["480.00", "240.00"]);
}
