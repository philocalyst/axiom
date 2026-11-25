//! What Nebraska, Ohio and Wisconsin add to the return beyond the standard deduction and the schedule: the subtractions
//! from federal AGI that the book can know, the state itemized deductions, and the credits that need neither the ages of
//! dependents nor the federal earned income credit. Each figure is worked by hand from the figures the systems cite and
//! from the tallies `us` counts itself out of the real purposes, kinds and payers: Treasury interest (`#treasury-interest`),
//! Social Security (paid by `social-security-administration`, of which only the part the worksheet of IRC section 86 taxes
//! is income), a state income tax refund (money from the state's authority, income only as far as itemizing saved in the
//! year before, so that year is a figured, itemizing return), medical expenses, gifts, home interest, state income tax
//! paid to the authority and sales tax in the price at a store. The returns are in whole dollars, as the laws round them.


use axiom_model::Book;
use axiom_testkit::*;

/// A person of `system` who files `filing`, born `born`, with the accounts a test may need under a broker: a Nebraska,
/// Ohio or Wisconsin plan (`plan`, of kind `plan_kind`) and an IRA, and a brokerage with a fund; a home, and a store whose
/// prices hold 8% of sales tax. `journal` follows.
fn person(system: &str, filing: &str, born: &str, plan_kind: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse us/529\nuse us/ira\nuse {system}\n\ncommodity VTI : fund\n  precision 4\n\n\
         entity me : person\n  born {born}\n  filing {filing}\n  lives {system}\n  checking : deposit\n  fidelity : brokerage\n\
         entity broker : broker\n  college : {plan_kind}\n    owner me\n    beneficiary me\n  retire : ira\n    owner me\n\
         entity acme : employer\nentity other : org\nasset house : home\nkind local : store\n  sales-tax 8%\nentity grocer : local\n\n\
         opening 2023-12-31\n  retire 60_000 USD\n  checking 100_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

/// A household of two that files jointly, both born 1988, with only a checking account.
fn household(system: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity family : household\n  filing joint\n  lives {system}\n\
         entity me : person\n  born 1988-04-12\n  member family\nentity jordan : person\n  born 1990-02-02\n  member family\n\
         entity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\nentity other : org\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

/// The tallies of the return of `year`, as text, in the order asked.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-04-16", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What is owed for the year under `name` (negative: refunded), as text.
#[track_caller]
fn owing(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-04-16", year + 1));
    outcome.owing(year, name).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

/// An itemizing return of `year`, for a refund of the year after to be income: pay 60,000, property tax 1,500, state income tax
/// 3,500 paid to the state's `authority` (the two taxes, 5,000, are within every cap: 5,000 on a separate return in 2024, 40,000
/// in 2025) and gifts 17,000: itemized 5,000 + 17,000 = 22,000, over the standard deduction (14,600 in 2024, 15,750 in 2025,
/// 17,750 for a filer 65 or older in 2025) by 7,400, 6,250 or 4,250, each more than the refunds of the tests, 3,000.
fn itemizing_year(year: i32, authority: &str) -> String {
    format!(
        "{year}-02-01 checking <- acme 60_000 USD #wages\n{year}-03-01 other <- checking 1_500 USD #property-tax\n\
         {year}-03-02 checking -> {authority} 3_500 USD\n{year}-03-03 other <- checking 17_000 USD #charity\n"
    )
}

/// The flows of the income that the subtractions read, in `year`: `wages` of pay, 1,000 of interest on Treasury obligations,
/// 12,000 of Social Security benefits (of which the worksheet taxes 85%, 10,200, at these incomes), 6,000 put into the plan
/// and, from 2025, a refund of 3,000 of the state's income tax from its `authority`, after the itemizing year before it. There is
/// no return of 2023 for a refund of 2024 to be tested against, so the books of 2024 have no refund.
fn income_and_plan(year: i32, wages: &str, authority: &str) -> String {
    let (prior, refund) = if year >= 2025 { (itemizing_year(year - 1, authority), format!("{year}-03-02 checking <- {authority} 3_000 USD\n")) } else { (String::new(), String::new()) };
    format!(
        "{prior}{year}-02-01 checking <- acme {wages} USD #wages\n{year}-03-01 checking <- other 1_000 USD #treasury-interest\n\
         {refund}{year}-03-03 checking <- social-security-administration 12_000 USD\n\
         {year}-04-01 college <- checking 6_000 USD\n"
    )
}

mod nebraska {
    use super::*;

    // Nebraska 2026: standard deduction 8,850 single; credit 176; slices 2.46% to 4,130, 3.51% to 24,760, 4.55% to 39,900 and
    // above (each slice rounded half away from zero to the cent, the sum to the dollar). Contributions to a Nebraska plan: up
    // to 10,000 USD, 5,000 USD on a separate return (Neb. Rev. Stat. 77-2716(8)(b)).

    #[test]
    fn schedule_i_subtracts_the_refund_treasury_interest_social_security_and_plan_contributions() {
        // 2026 single: wages 80,000, Treasury interest 1,000, a refund 3,000 (income: the year before, 2025, itemized 22,000,
        // 6,250 over its standard deduction), Social Security 12,000. Total income 80,000 + 1,000 + 3,000 = 84,000; with half
        // the benefits 90,000, which is 65,000 over the base 25,000: more than the 85% of the benefits, 10,200, which is
        // taxable. AGI 84,000 + 10,200 = 94,200. Standard deduction 8,850: Nebraska income 85,350. Subtractions: 3,000
        // + 1,000 + 10,200 + 6,000 = 20,200 (the plan takes 6,000 of its 10,000). Taxable 65,150.
        // 4,130 * 2.46% = 101.598 = 101.60; 20,630 * 3.51% = 724.113 = 724.11; 15,140 * 4.55% = 688.87;
        // 25,250 * 4.55% = 1,148.875 = 1,148.88: 2,663.46, 2,663 in whole dollars, less the credit 176: 2,487.
        let book = person("us/ne", "single", "1988-04-12", "ne-529-plan", &income_and_plan(2026, "80_000", "ne-dor"));
        assert_eq!(
            figures(&book, 2026, &["agi", "ne-subtractions", "ne-income-before-adjustments", "ne-taxable-income", "ne-income-tax"]),
            ["94200.00", "20200.00", "85350.00", "65150.00", "2487.00"]
        );
        // A plan of another state (an ordinary `529-plan`) is not deducted: only the 14,200 of the first three, taxable
        // 85,350 - 14,200 = 71,150.
        let book = person("us/ne", "single", "1988-04-12", "529-plan", &income_and_plan(2026, "80_000", "ne-dor"));
        assert_eq!(figures(&book, 2026, &["ne-subtractions", "ne-taxable-income"]), ["14200.00", "71150.00"]);
    }

    #[test]
    fn the_plan_deduction_stops_at_10000_and_at_5000_on_a_separate_return() {
        // 12,000 put into the plan: 10,000 for a single filer, 5,000 for a separate return.
        let journal = "2026-02-01 checking <- acme 60_000 USD #wages\n2026-04-01 college <- checking 12_000 USD\n";
        let book = person("us/ne", "single", "1988-04-12", "ne-529-plan", journal);
        assert_eq!(figures(&book, 2026, &["ne-subtractions"]), ["10000.00"]);
        // 2025, separate: standard 8,600; 60,000 - 8,600 - 5,000 = 46,400. 4,030 * 2.46% = 99.138 = 99.14; 20,090 * 3.51% = 705.159
        // = 705.16; 14,750 * 5.01% = 738.975 = 738.98; 7,530 * 5.20% = 391.56: 1,934.84, 1,935 in whole dollars, less the
        // credit 171: 1,764.
        let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-04-01 college <- checking 12_000 USD\n";
        let book = person("us/ne", "separate", "1988-04-12", "ne-529-plan", journal);
        assert_eq!(figures(&book, 2025, &["ne-subtractions", "ne-taxable-income", "ne-income-tax"]), ["5000.00", "46400.00", "1764.00"]);
    }

    #[test]
    fn a_return_that_itemized_takes_the_federal_itemized_less_the_state_income_taxes() {
        // 100,000 of pay, 20,500 of gifts (0.5% of the AGI, 500, is not deducted from 2026: 20,000), 10,000 of home interest,
        // 12,000 of state income tax: federal itemized 42,000 (the tax is under the 40,400 cap), over the federal standard
        // deduction 16,100. Nebraska: 42,000 - 12,000 = 30,000, over its standard 8,850. Taxable 70,000: 101.60 + 724.11 +
        // 688.87 + 30,100 * 4.55% = 1,369.55: 2,884.13, 2,884, less the credit 176: 2,708.
        let journal = "2026-02-01 checking <- acme 100_000 USD #wages\n2026-03-01 other <- checking 20_500 USD #charity\n\
                       2026-03-02 other <- checking 10_000 USD #interest of house\n2026-03-03 checking -> ne-dor 12_000 USD\n";
        let book = person("us/ne", "single", "1988-04-12", "ne-529-plan", journal);
        assert_eq!(figures(&book, 2026, &["itemized", "ne-itemized-deductions", "ne-taxable-income", "ne-income-tax"]), ["42000.00", "30000.00", "70000.00", "2708.00"]);
        // The sales tax in its place (4,000: 54,000 spent at a store whose price holds 8%, 54,000 - 54,000 / 1.08), no state
        // income tax: line 8 is nothing, so all 4,000 + 20,000 + 10,000 = 34,000 is deducted: taxable 66,000.
        // 101.60 + 724.11 + 688.87 + 26,100 * 4.55% = 1,187.55: 2,702.13, 2,702, less 176: 2,526.
        let journal = "2026-02-01 checking <- acme 100_000 USD #wages\n2026-03-01 other <- checking 20_500 USD #charity\n\
                       2026-03-02 other <- checking 10_000 USD #interest of house\n2026-03-03 checking -> grocer 54_000 USD #household\n";
        let book = person("us/ne", "single", "1988-04-12", "ne-529-plan", journal);
        assert_eq!(figures(&book, 2026, &["ne-itemized-deductions", "ne-taxable-income", "ne-income-tax"]), ["34000.00", "66000.00", "2526.00"]);
    }

    #[test]
    fn a_return_that_took_the_federal_standard_deduction_takes_the_nebraska_one() {
        // 10,500 of gifts (10,000 after the floor of 0.5% of the AGI) is under the federal standard deduction (16,100), so the
        // federal return did not itemize and Nebraska's standard 8,850 is the deduction, though 10,000 is more: taxable 91,150.
        // 101.60 + 724.11 + 688.87 + 51,250 * 4.55% = 2,331.875 = 2,331.88: 3,846.46, 3,846, less 176: 3,670.
        let journal = "2026-02-01 checking <- acme 100_000 USD #wages\n2026-03-01 other <- checking 10_500 USD #charity\n";
        let book = person("us/ne", "single", "1988-04-12", "ne-529-plan", journal);
        assert_eq!(figures(&book, 2026, &["ne-itemized-deductions", "ne-taxable-income", "ne-income-tax"]), ["10000.00", "91150.00", "3670.00"]);
    }
}

mod ohio {
    use super::*;

    // Ohio 2026 (the 2025 amounts per exemption are used, 2026's not being published): exemption 2,150 for an income of 40,000
    // to 80,000 USD; 332.00 plus 2.75% of the income over 26,050 USD. The credits: exemption credit 20 USD each when the income
    // less exemptions is under 30,000; senior citizen credit 50 USD and retirement income credit (Table 2) when under 100,000.

    /// 59,800 of pay, 1,000 of Treasury interest, 3,000 of refund (of a 2025 return that itemized 22,000: 4,250 over the standard
    /// deduction of a filer 65 or older, 17,750, which the tests of this mix have, and more for the one who is not), 12,000 of Social
    /// Security (10,200 taxable), 6,000 of IRA distribution (AGI 59,800 + 1,000 + 3,000 + 6,000 + 10,200 = 80,000), 6,000 put into
    /// a plan, and 9,000 of medical expenses.
    fn mix() -> String {
        format!(
            "{}2026-02-01 checking <- acme 59_800 USD #wages\n2026-03-01 checking <- other 1_000 USD #treasury-interest\n\
             2026-03-02 checking <- oh-department-of-taxation 3_000 USD\n2026-03-03 checking <- social-security-administration 12_000 USD\n\
             2026-04-01 college <- checking 6_000 USD\n2026-04-02 other <- checking 9_000 USD #medical\n2026-05-01 checking <- retire 6_000 USD\n",
            itemizing_year(2025, "oh-department-of-taxation")
        )
    }

    #[test]
    fn the_schedule_of_adjustments_deducts_what_the_book_knows() {
        // Total income 59,800 + 1,000 + 3,000 + 6,000 = 69,800; with half the benefits 75,800, 50,800 over the base: the 85% of the
        // benefits, 10,200, is taxable. AGI 80,000. Deductions: refund 3,000, Social Security 10,200, Treasury interest 1,000;
        // medical 9,000 - 7.5% of 80,000 (6,000) = 3,000; the plan 4,000 (of 6,000). 21,200: Ohio AGI 58,800. Exemption 2,150:
        // 56,650. 332 + 2.75% of 30,600 (841.50) = 1,173.50, 1,174 in whole dollars (half away from zero).
        // Credits: the retirement income (6,000 is over 5,000: 130) and the senior citizen 50 (born 1950): 180. Owed 994.00.
        let book = person("us/oh", "single", "1950-03-04", "529-plan", &mix());
        assert_eq!(
            figures(&book, 2026, &["agi", "oh-subtractions", "oh-adjusted-gross-income", "oh-exemptions", "oh-taxable-income", "oh-income-tax", "oh-credits", "oh-529-carried"]),
            ["80000.00", "21200.00", "58800.00", "2150.00", "56650.00", "1174.00", "180.00", "2000.00"]
        );
        assert_eq!(owing(&book, 2026, "oh-income-tax"), "994.00");
        // Born 1988: the same without the senior citizen credit.
        let book = person("us/oh", "single", "1988-04-12", "529-plan", &mix());
        assert_eq!(figures(&book, 2026, &["oh-income-tax", "oh-credits"]), ["1174.00", "130.00"]);
        assert_eq!(owing(&book, 2026, "oh-income-tax"), "1044.00");
    }

    #[test]
    fn the_retirement_income_credit_follows_table_2() {
        // 2026 single born 1988, 40,000 of pay and IRA distributions of 500 (nothing), 501 (25), 1,501 (50), 3,001 (80), 5,001 (130),
        // 8,001 (200). Income 40,501 or so is in the first band, and the income less the exemption of 2,400 is over 30,000 for
        // the larger amounts, so the exemption credit does not add. Only the retirement credit is checked.
        let credit = |distribution: &str| {
            let journal = format!("2026-02-01 checking <- acme 40_000 USD #wages\n2026-05-01 checking <- retire {distribution} USD\n");
            let book = person("us/oh", "single", "1988-04-12", "529-plan", &journal);
            figures(&book, 2026, &["oh-credits"]).remove(0)
        };
        assert_eq!(credit("500"), "none");
        assert_eq!(credit("501"), "25.00");
        assert_eq!(credit("1_500"), "25.00");
        assert_eq!(credit("1_501"), "50.00");
        assert_eq!(credit("3_001"), "80.00");
        assert_eq!(credit("5_001"), "130.00");
        assert_eq!(credit("8_000"), "130.00");
        assert_eq!(credit("8_001"), "200.00");
    }

    #[test]
    fn the_529_deduction_is_4000_and_the_rest_comes_off_in_later_years() {
        // 2025: 6,000 put in: 4,000 deducted, 2,000 carried. 2026: 1,000 more: 3,000 available, all deducted, nothing carried.
        let journal = "2025-02-01 checking <- acme 40_000 USD #wages\n2025-04-01 college <- checking 6_000 USD\n\
                       2026-02-01 checking <- acme 40_000 USD #wages\n2026-04-01 college <- checking 1_000 USD\n";
        let book = person("us/oh", "single", "1988-04-12", "529-plan", journal);
        assert_eq!(figures(&book, 2025, &["oh-subtractions", "oh-529-carried"]), ["4000.00", "2000.00"]);
        assert_eq!(figures(&book, 2026, &["oh-subtractions", "oh-529-carried"]), ["3000.00", "none"]);
    }

    #[test]
    fn the_exemption_credit_is_for_an_income_under_30000_less_exemptions_and_never_beyond_the_tax() {
        // Joint, 33,850 of pay: two exemptions of 2,400 = 4,800; 29,050 is under 30,000: credit 2 * 20 = 40. Tax 332 + 2.75% of
        // 3,000 = 414.50, 415 in whole dollars; owed 375.00.
        let book = household("us/oh", "2026-02-01 joint-checking <- acme 33_850 USD #wages\n");
        assert_eq!(figures(&book, 2026, &["oh-taxable-income", "oh-income-tax", "oh-credits"]), ["29050.00", "415.00", "40.00"]);
        assert_eq!(owing(&book, 2026, "oh-income-tax"), "375.00");
        // 34,800 leaves exactly 30,000: not "less than", no credit.
        let book = household("us/oh", "2026-02-01 joint-checking <- acme 34_800 USD #wages\n");
        assert_eq!(figures(&book, 2026, &["oh-credits"]), ["none"]);
        // A single filer with 20,000 owes nothing, so the credit has no tax to reduce.
        let book = person("us/oh", "single", "1988-04-12", "529-plan", "2026-02-01 checking <- acme 20_000 USD #wages\n");
        assert_eq!(figures(&book, 2026, &["oh-income-tax", "oh-credits"]), ["none", "none"]);
    }

    #[test]
    fn the_senior_citizen_credit_needs_an_income_under_100000_less_exemptions() {
        // Born 1950, 101,850 of pay: exemption 1,900; 99,950 is under 100,000: 50 USD. Tax 332 + 2.75% of 73,900 = 2,364.25, 2,364.
        let book = person("us/oh", "single", "1950-03-04", "529-plan", "2026-02-01 checking <- acme 101_850 USD #wages\n");
        assert_eq!(figures(&book, 2026, &["oh-taxable-income", "oh-income-tax", "oh-credits"]), ["99950.00", "2364.00", "50.00"]);
        assert_eq!(owing(&book, 2026, "oh-income-tax"), "2314.00");
        // 101,900 leaves exactly 100,000: no credit.
        let book = person("us/oh", "single", "1950-03-04", "529-plan", "2026-02-01 checking <- acme 101_900 USD #wages\n");
        assert_eq!(figures(&book, 2026, &["oh-credits"]), ["none"]);
    }
}

mod wisconsin {
    use super::*;

    // Wisconsin single. 2025: standard deduction 13,560 less 12% of the income over 19,550; slices 3.5% to 14,680, 4.4% to 50,480,
    // 5.3% above. 2026: 13,960 less 12% over 20,120; slices 3.5% to 15,110, 4.4% to 51,950, 5.3% to 332,720. Exemption 700. The
    // standard deduction is the Standard Deduction Table's (the formula at the middle of the 500 USD step of the income, rounded
    // to the dollar) and the tax the Tax Table's (the schedule at the middle of the 100 USD step of the taxable income, rounded).

    #[test]
    fn schedule_sb_subtracts_what_the_book_knows_and_the_sliding_deduction_reads_the_result() {
        // 2025: wages 60,000, Treasury interest 1,000, a refund 3,000 (the year before itemized 22,000, 7,400 over its standard
        // deduction), Social Security 12,000. Total income 64,000; with half the benefits 70,000, far over the base: the 85% of the
        // benefits, 10,200, is taxable. AGI 74,200. Subtractions: 3,000 + 1,000 + 10,200 = 14,200, and the Edvest contribution of
        // 6,000 up to the limit 5,130 (870 is carried over): 19,330. Wisconsin income 54,870. Standard deduction: the step
        // (54,500, 55,000], its middle 54,750 is 35,200 over 19,550: 13,560 - 12% of 35,200 (4,224.00) = 9,336. Taxable
        // 54,870 - 9,336 - 700 = 44,834. Tax Table: the step (44,800, 44,900], at 44,850: 14,680 * 3.5% = 513.80;
        // 30,170 * 4.4% = 1,327.48: 1,841.28, 1,841.
        let book = person("us/wi", "single", "1988-04-12", "wi-529-plan", &income_and_plan(2025, "60_000", "revenue-department"));
        assert_eq!(
            figures(&book, 2025, &["agi", "wi-subtractions", "wi-529-carried", "wi-income", "wi-standard-deduction", "wi-taxable-income", "wi-income-tax"]),
            ["74200.00", "19330.00", "870.00", "54870.00", "9336.00", "44834.00", "1841.00"]
        );
        // 2024: the limit is 5,000 and the carryover 1,000. A plan of another state is not subtracted. There is no refund (no
        // return of 2023): 1,000 + 10,200 (total income 61,000, 67,000 with half the benefits) = 11,200, and 5,000 more with the plan.
        let book = person("us/wi", "single", "1988-04-12", "wi-529-plan", &income_and_plan(2024, "60_000", "revenue-department"));
        assert_eq!(figures(&book, 2024, &["wi-subtractions", "wi-529-carried"]), ["16200.00", "1000.00"]);
        let book = person("us/wi", "single", "1988-04-12", "529-plan", &income_and_plan(2024, "60_000", "revenue-department"));
        assert_eq!(figures(&book, 2024, &["wi-subtractions"]), ["11200.00"]);
        // A separate return has half the limit, 2,560 in 2025: the carryover is 6,000 - 2,560. Subtractions 3,000 + 1,000 + 10,200
        // (no base amount on a separate return, so all of it that the cap allows is taxable) + 2,560 = 16,760.
        let book = person("us/wi", "separate", "1988-04-12", "wi-529-plan", &income_and_plan(2025, "60_000", "revenue-department"));
        assert_eq!(figures(&book, 2025, &["wi-subtractions", "wi-529-carried"]), ["16760.00", "3440.00"]);
    }

    #[test]
    fn the_carryover_of_a_plan_is_subtracted_the_next_year_within_the_limit() {
        // 2024: 6,000 put in, 5,000 subtracted, 1,000 carried. 2025: 2,000 more: min(2,000, 5,130) + 1,000 = 3,000.
        let journal = "2024-02-01 checking <- acme 40_000 USD #wages\n2024-04-01 college <- checking 6_000 USD\n\
                       2025-02-01 checking <- acme 40_000 USD #wages\n2025-04-01 college <- checking 2_000 USD\n";
        let book = person("us/wi", "single", "1988-04-12", "wi-529-plan", journal);
        assert_eq!(figures(&book, 2024, &["wi-subtractions", "wi-529-carried"]), ["5000.00", "1000.00"]);
        assert_eq!(figures(&book, 2025, &["wi-subtractions", "wi-529-carried"]), ["3000.00", "none"]);
    }

    #[test]
    fn thirty_percent_of_a_long_term_gain_is_subtracted() {
        // 2026: 30,000 of pay and 80,000 of long-term gain (100 VTI bought for 10,000 on 2024-02-01, sold for 90,000): AGI 110,000.
        // Subtraction 30% of 80,000 = 24,000: Wisconsin income 86,000. Standard: the step (86,000, 86,500], its middle 86,250 is
        // 66,130 over 20,120: 13,960 - 12% of 66,130 (7,935.60) = 6,024.40, 6,024. Taxable 86,000 - 6,024 - 700 = 79,276.
        // Tax Table: the step (79,200, 79,300], at 79,250: 528.85 + 36,840 * 4.4% (1,620.96) + 27,300 * 5.3% (1,446.90) = 3,596.71, 3,597.
        let journal = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2026-02-01 checking <- acme 30_000 USD #wages\n2026-03-02 fidelity 100 VTI -> checking @ 900.00 USD\n";
        let book = person("us/wi", "single", "1988-04-12", "wi-529-plan", journal);
        assert_eq!(
            figures(&book, 2026, &["agi", "wi-subtractions", "wi-income", "wi-standard-deduction", "wi-taxable-income", "wi-income-tax"]),
            ["110000.00", "24000.00", "86000.00", "6024.00", "79276.00", "3597.00"]
        );
    }

    #[test]
    fn a_filer_67_or_older_takes_the_retirement_subtraction_or_the_credits_whichever_is_less_tax() {
        // 2026, born 1950: 40,000 of pay and 30,000 of IRA distributions: AGI 70,000 (over 15,000, so no 5,000 subtraction).
        // With the 24,000 subtraction and no credits: income 46,000; standard: the step (46,000, 46,500], its middle 46,250 is
        // 26,130 over 20,120: 13,960 - 12% of 26,130 (3,135.60) = 10,824.40, 10,824; exemptions 700 + 250 = 950; taxable
        // 46,000 - 10,824 - 950 = 34,226. Tax Table: the step (34,200, 34,300], at 34,250: 528.85 + 19,140 * 4.4% (842.16)
        // = 1,371.01, 1,371.
        let pay = "2026-02-01 checking <- acme 40_000 USD #wages\n2026-05-01 checking <- retire 30_000 USD\n";
        let book = person("us/wi", "single", "1950-03-04", "wi-529-plan", pay);
        assert_eq!(
            figures(&book, 2026, &["agi", "wi-retirement-large", "wi-income", "wi-standard-deduction", "wi-exemptions", "wi-taxable-income", "wi-credits", "wi-income-tax"]),
            ["70000.00", "24000.00", "46000.00", "10824.00", "950.00", "34226.00", "none", "1371.00"]
        );
        // With 35,350 of gifts to charity (35,000 after the floor of 0.5% of the AGI, 350) the itemized deduction credit is better:
        // income 70,000; standard: the step (70,000, 70,500], its middle 70,250 is 50,130 over 20,120: 13,960 - 12% of 50,130
        // (6,015.60) = 7,944.40, 7,944; taxable 70,000 - 7,944 - 950 = 61,106; Tax Table: the step (61,100, 61,200), at 61,150:
        // 528.85 + 36,840 * 4.4% (1,620.96) + 9,200 * 5.3% (487.60) = 2,637.41, 2,637. The credit is 5% of (35,000 - 7,944) =
        // 1,352.80, 1,353: 1,284, less than 1,371, so the credits are kept.
        let gifts = format!("{pay}2026-06-01 other <- checking 35_350 USD #charity\n");
        let book = person("us/wi", "single", "1950-03-04", "wi-529-plan", &gifts);
        assert_eq!(
            figures(&book, 2026, &["wi-income", "wi-standard-deduction", "wi-taxable-income", "wi-credits", "wi-income-tax"]),
            ["70000.00", "7944.00", "61106.00", "1353.00", "1284.00"]
        );
        // 2024 has no 24,000 subtraction (Act 15 of 2025 begins with 2025): no tally of it.
        let book = person("us/wi", "single", "1950-03-04", "wi-529-plan", "2024-02-01 checking <- acme 40_000 USD #wages\n2024-05-01 checking <- retire 30_000 USD\n");
        assert_eq!(figures(&book, 2024, &["wi-retirement-large"]), ["none"]);
    }

    #[test]
    fn the_5000_subtraction_is_for_an_agi_under_15000_and_30000_joint() {
        // 2024, born 1950: 4,000 of pay and 10,000 of distributions: AGI 14,000 is under 15,000: 5,000. At 15,000 it is not.
        let book = person("us/wi", "single", "1950-03-04", "wi-529-plan", "2024-02-01 checking <- acme 4_000 USD #wages\n2024-05-01 checking <- retire 10_000 USD\n");
        assert_eq!(figures(&book, 2024, &["agi", "wi-retirement-small"]), ["14000.00", "5000.00"]);
        let book = person("us/wi", "single", "1950-03-04", "wi-529-plan", "2024-02-01 checking <- acme 5_000 USD #wages\n2024-05-01 checking <- retire 10_000 USD\n");
        assert_eq!(figures(&book, 2024, &["agi", "wi-retirement-small"]), ["15000.00", "none"]);
        // Born 1990: no filer is 65, nothing.
        let book = person("us/wi", "single", "1990-03-04", "wi-529-plan", "2024-02-01 checking <- acme 4_000 USD #wages\n2024-05-01 checking <- retire 10_000 USD\n");
        assert_eq!(figures(&book, 2024, &["wi-retirement-small"]), ["none"]);
    }
}
