//! The laws of income and of the itemized deductions in `us`, each worked by hand against the figures it sources from the
//! Internal Revenue Code, the revenue procedures and the IRS's forms and publications: social security benefits
//! (Publication 915's own examples), interest of three kinds, the lines of Schedule A, the limit on itemized deductions of
//! 2026, the deductions of tips, overtime and car loan interest, refunds of state tax, student loan interest and the
//! educator's expenses.


use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

/// One person filing as `status`, with `more` written under the person, `top` declared at the top level and `journal` after
/// it, in a book that opens on 2024-01-01 with 100,000 USD in checking. The person has no birthday unless `more` says so.
fn book(status: &str, more: &str, top: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\nentity me : person\n  filing {status}\n{more}  lives us\n  checking : deposit\n  fidelity : brokerage\n\
         entity acme : employer\nentity bank-x : bank\nentity buyer : org\nentity county : government\n  purpose property-tax\nentity doctor-x : org\n  purpose medical\n\
         entity church #charity\nentity blue-shield : health-insurer\nentity lender : lender\nentity student-bank : student-lender\n\
         entity ftb : government\n  purpose state-tax\nentity broker-x : broker\n\
         commodity VTI : fund\n  precision 4\n{top}\nopening 2024-01-01\n  checking 100_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

/// A household of two filing jointly, born as given, with `more` written under each of the two, and `top` and `journal`.
fn pair(first: &str, second: &str, more: &str, top: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\nentity family : household\n  filing joint\n  lives us\n\
         entity me : person\n  born {first}\n{more}  member family\n\
         entity jordan : person\n  born {second}\n{more}  member family\n\
         entity acme : employer\nentity bank-x : bank\nentity doctor-x : org\n  purpose medical\nentity church #charity\n{top}\n\
         entity chase : bank\n  joint-checking : deposit\n    owner family\n\nopening 2024-01-01\n  joint-checking 100_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

/// The outcome of the book, through the closing of `year`, with no error among the laws' words.
fn outcome(book: &Book, year: i32) -> axiom_laws::Outcome {
    let (_, outcome) = run(book, &format!("{}-04-16", year + 1));
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect();
    assert!(faults.is_empty(), "{faults:?}");
    outcome
}

/// The tallies of `year` as text, each `name` with what is expected of it ("none" for a tally nothing counted).
fn expect(book: &Book, year: i32, figures: &[(&str, &str)]) {
    let outcome = outcome(book, year);
    for (name, want) in figures {
        assert_eq!(tally(book, &outcome, year, name), *want, "{name} of {year}");
    }
}

/// A line of the journal: `2025-03-01 checking <- acme 60_000 USD #wages`.
fn wages(day: &str, amount: &str) -> String {
    format!("{day} checking <- acme {amount} USD #wages\n")
}

fn benefits(day: &str, amount: &str) -> String {
    format!("{day} checking <- social-security-administration {amount} USD\n")
}

// ─── Social security benefits ───────────────────────────────────────────────

#[test]
fn publication_915_example_1_taxes_half_of_a_single_persons_benefits() {
    // 2025, single. Other income 28,990 USD (the pension, wages and interest of the example, here all wages), net benefits
    // 5,980 USD. Half the benefits 2,990, so 31,980 less nothing; over 25,000 by 6,980, under the 9,000 width: 50% is 3,490,
    // and the smaller of that and 2,990 is 2,990. The cap, 85% of the benefits, is 5,083. Taxable: 2,990. Publication 915
    // (2025), Example 1 prints the same.
    let journal = wages("2025-03-01", "28_990") + &benefits("2025-02-03", "5_980");
    expect(&book("single", "", "", &journal), 2025, &[("social-security-benefits", "5980.00"), ("taxable-social-security", "2990.00"), ("agi", "31980.00")]);
}

#[test]
fn publication_915_example_2_finds_nothing_taxable_after_an_ira_deduction() {
    // 2025, joint. Income 29,750 USD, benefits 5,600 USD: 2,800 + 29,750 = 32,550, less the 1,000 USD adjustment of the IRA
    // is 31,550, under the 32,000 USD base. Nothing is taxable (Example 2).
    let top = "law ira\n  each year closing 04-15\n  count 1_000 USD as adjustments\n";
    let journal = format!("{}{}", wages("2025-03-01", "29_750"), benefits("2025-02-03", "5_600"));
    expect(&book("joint", "", top, &journal), 2025, &[("social-security-benefits", "5600.00"), ("taxable-social-security", "none"), ("agi", "28750.00")]);
}

#[test]
fn publication_915_example_3_taxes_more_than_half_of_a_joint_couples_benefits() {
    // 2025, joint. Income 38,000 + 2,500 of interest = 40,500, benefits 10,000: 5,000 + 40,500 = 45,500. Over 32,000 by
    // 13,500: the width 12,000 gives 6,000 at 50% (the smaller of that and 5,000 is 5,000), and the 1,500 over the width
    // 85% is 1,275. 6,275 in all, under the cap of 8,500 (Example 3).
    let journal = format!("{}{}{}", wages("2025-03-01", "38_000"), "2025-06-30 checking <- bank-x 2_500 USD #interest\n", benefits("2025-02-03", "10_000"));
    expect(&book("joint", "", "", &journal), 2025, &[("taxable-social-security", "6275.00"), ("total-income", "40500.00"), ("agi", "46775.00")]);
}

#[test]
fn the_ira_deduction_is_figured_on_benefits_taxed_without_it_and_benefits_are_taxed_after_it() {
    // Example 2 again, with the 1,000 USD counted as the IRA deduction: before it, 2,800 + 29,750 = 32,550 is over the base
    // 32,000 by 550, 50% of it is 275 (the first pass); after it 31,550 is under the base, and nothing is taxable. Income:
    // 29,750 - 1,000 = 28,750.
    let top = "law ira\n  each year closing 04-15\n  count 1_000 USD as ira-deduction\n";
    let journal = format!("{}{}", wages("2025-03-01", "29_750"), benefits("2025-02-03", "5_600"));
    expect(&book("joint", "", top, &journal), 2025, &[("taxable-social-security-before-ira", "275.00"), ("taxable-social-security", "none"), ("agi", "28750.00")]);
}

#[test]
fn eighty_five_percent_of_the_benefits_is_the_most_that_is_taxed() {
    // Single, 60,000 USD of pay, 24,000 USD of benefits: 12,000 + 60,000 = 72,000, over 25,000 by 47,000: 50% of the width
    // 9,000 is 4,500 and 85% of the remaining 38,000 is 32,300, 36,800 together; the cap is 85% of 24,000 = 20,400.
    let journal = format!("{}{}", wages("2025-03-01", "60_000"), benefits("2025-02-03", "24_000"));
    expect(&book("single", "", "", &journal), 2025, &[("taxable-social-security", "20400.00"), ("agi", "80400.00")]);
}

#[test]
fn tax_exempt_interest_counts_toward_the_income_that_decides_it_and_is_no_income() {
    // Single, 20,000 USD of pay, 12,000 USD of benefits and 6,000 USD of interest on a municipal bond: 6,000 + 20,000 +
    // 6,000 = 32,000, over 25,000 by 7,000: 50% is 3,500, under half the benefits, 6,000. The interest is no income. Without
    // it, 26,000 is over by 1,000 and 500 is taxable.
    let top = "entity cityx : municipality\n  state ny\n";
    let pay = format!("{}{}", wages("2025-03-01", "20_000"), benefits("2025-02-03", "12_000"));
    let with = format!("{pay}2025-06-30 checking <- cityx 6_000 USD\n");
    expect(&book("single", "", top, &with), 2025, &[("tax-exempt-interest", "6000.00"), ("interest", "none"), ("total-income", "20000.00"), ("taxable-social-security", "3500.00"), ("agi", "23500.00")]);
    expect(&book("single", "", top, &pay), 2025, &[("taxable-social-security", "500.00")]);
}

#[test]
fn a_married_person_filing_separately_has_no_base_amount_unless_they_lived_apart() {
    // 10,000 USD of pay and 10,000 USD of benefits: 5,000 + 10,000 = 15,000. Living with the spouse there is no base, so
    // 85% of 15,000 = 12,750, and the cap 85% of 10,000 = 8,500 is taxed. Living apart the base is 25,000 and nothing is.
    let journal = format!("{}{}", wages("2025-03-01", "10_000"), benefits("2025-02-03", "10_000"));
    expect(&book("separate", "", "", &journal), 2025, &[("taxable-social-security", "8500.00")]);
    expect(&book("separate", "  lived-apart true\n", "", &journal), 2025, &[("taxable-social-security", "none")]);
}

#[test]
fn benefits_paid_back_come_off_the_benefits_and_more_repaid_than_received_is_none() {
    // 3,000 USD received and 4,000 USD repaid to the Administration: net benefits of -1,000 USD (SSA-1099, box 5), of which
    // nothing is taxable, however large the other income.
    let journal = format!("{}{}2025-06-01 checking -> social-security-administration 4_000 USD\n", wages("2025-03-01", "60_000"), benefits("2025-02-03", "3_000"));
    expect(&book("single", "", "", &journal), 2025, &[("social-security-benefits", "-1000.00"), ("taxable-social-security", "none"), ("agi", "60000.00")]);
}

#[test]
fn the_deduction_for_student_loan_interest_is_not_taken_from_the_income_benefits_are_taxed_on() {
    // Single, 30,000 USD of pay, 12,000 USD of benefits and 2,000 USD of student loan interest. The income for benefits is
    // 6,000 + 30,000 = 36,000, over 25,000 by 11,000: 4,500 for the width and 85% of 2,000 = 1,700, 6,200 in all (the
    // deduction would have taken it to 34,000 and 4,500 + 85% of 0). The deduction's income is 30,000 + 6,200, under the range
    // of 2025, so all 2,000: 36,200 - 2,000 = 34,200.
    let journal = format!("{}{}2025-05-05 checking -> student-bank 2_000 USD #interest\n", wages("2025-03-01", "30_000"), benefits("2025-02-03", "12_000"));
    expect(&book("single", "", "", &journal), 2025, &[("taxable-social-security", "6200.00"), ("student-loan-interest-deduction", "2000.00"), ("agi", "34200.00")]);
}

// ─── Interest of three kinds ────────────────────────────────────────────────

#[test]
fn interest_on_treasury_obligations_is_counted_apart_and_on_municipal_bonds_is_no_income() {
    // 300 USD from a bank, 500 USD from a Treasury note and 200 USD from a state's bond: 800 USD of interest and income, of
    // which 500 is on obligations of the United States, and 200 USD that is exempt.
    let top = "commodity UST : treasury\n  precision 2\ncommodity NYGO : municipal\n  precision 2\nentity cityx : municipality\n  state ny\n";
    let journal = "2025-03-01 checking <- bank-x 300 USD #interest\n2025-06-30 fidelity <- UST 500 USD\n2025-07-01 checking <- cityx 200 USD\n2025-12-31 fidelity <- NYGO 40 USD\n";
    expect(
        &book("single", "", top, journal),
        2025,
        &[("interest", "800.00"), ("us-obligation-interest", "500.00"), ("tax-exempt-interest", "240.00"), ("total-income", "800.00"), ("investment-income", "800.00"), ("agi", "800.00")],
    );
}

// ─── Schedule A: medical ────────────────────────────────────────────────────

#[test]
fn medical_expenses_are_deducted_over_seven_and_a_half_percent_of_income_from_money_that_was_taxed() {
    // 2025, 60,000 USD of pay. Paid from checking: 6,000 USD to a doctor and 1,200 USD of premiums to a health insurer.
    // Not counted: 800 USD of premiums taken before tax (#pretax-benefit) and 3,000 USD paid out of an FSA, which is
    // tax-deferred. The insurer paid back 700 USD: 6,000 + 1,200 - 700 = 6,500, less 7.5% of 60,000 = 4,500, is 2,000.
    let top = "kind health-fsa : tax-deferred\n  basis zero\n  pays medical\nentity fsa-house : employer\n  fsa : health-fsa\n    owner me\n";
    let journal = format!(
        "{}2025-04-01 checking -> doctor-x 6_000 USD\n2025-04-02 checking -> blue-shield 1_200 USD\n2025-04-03 checking -> blue-shield 800 USD #pretax-benefit\n\
         2025-05-01 fsa -> doctor-x 3_000 USD\n2025-06-01 checking <- blue-shield 700 USD #claim-payout\n",
        wages("2025-03-01", "60_000")
    );
    let with_fsa = format!("opening 2024-12-31\n  fsa 3_000 USD\n{journal}");
    expect(&book("single", "", top, &with_fsa), 2025, &[("medical-paid", "7200.00"), ("medical-reimbursed", "700.00"), ("medical-expenses", "2000.00"), ("itemized", "2000.00"), ("deductions", "15750.00")]);
}

#[test]
fn no_birthday_is_needed_unless_a_long_term_care_premium_is() {
    // The birthday of a filer is read only for the limit of a long-term care premium: 5,000 USD of care at 40,000 USD of pay
    // is 5,000 - 3,000 = 2,000 with no birthday and nothing said.
    let journal = format!("{}2025-04-01 checking -> doctor-x 5_000 USD\n", wages("2025-03-01", "40_000"));
    expect(&book("single", "", "", &journal), 2025, &[("medical-expenses", "2000.00")]);
}

#[test]
fn long_term_care_premiums_are_limited_by_the_age_at_the_end_of_the_year() {
    // Born 1970: 55 at the end of 2025 (more than 50, not more than 60: 1,800 USD, Rev. Proc. 2024-40 §3.28) and 56 at the end
    // of 2026 (1,860 USD, Rev. Proc. 2025-32 §4.27). 3,000 USD of premiums and 4,000 USD of other care, 40,000 USD of pay:
    // 4,000 + 1,800 = 5,800, less 3,000 (7.5%) = 2,800; and 4,000 + 1,860 = 5,860 - 3,000 = 2,860.
    let journal = format!(
        "{}{}2025-04-01 checking -> doctor-x 4_000 USD\n2025-04-02 checking -> blue-shield 3_000 USD #long-term-care\n\
         2026-04-01 checking -> doctor-x 4_000 USD\n2026-04-02 checking -> blue-shield 3_000 USD #long-term-care\n",
        wages("2025-03-01", "40_000"),
        wages("2026-03-01", "40_000")
    );
    let book = book("single", "  born 1970-06-01\n", "", &journal);
    expect(&book, 2025, &[("medical-expenses", "2800.00")]);
    expect(&book, 2026, &[("medical-expenses", "2860.00")]);
}

#[test]
fn the_long_term_care_limit_of_a_joint_return_is_the_sum_of_the_limits_of_its_filers() {
    // 2025, born 1950 (75: over 70, 6,020 USD) and 1990 (35: 40 or less, 480 USD): 6,500 USD of 10,000 USD of premiums.
    // 40,000 USD of pay: 6,500 - 3,000 = 3,500.
    let journal = "2025-03-01 joint-checking <- acme 40_000 USD #wages\n2025-04-02 joint-checking -> doctor-x 10_000 USD #long-term-care\n";
    expect(&pair("1950-03-04", "1990-02-01", "", "", journal), 2025, &[("long-term-care-premiums", "10000.00"), ("medical-expenses", "3500.00")]);
}

// ─── Schedule A: the interest of a home ─────────────────────────────────────

/// A mortgage of `owing` USD on 2024-12-31 with the principal `paid` USD each month of 2025 and `interest` USD of interest each month
/// (`incurred` written under it if it is not empty), for the home `house`.
fn mortgage(status: &str, incurred: &str, owing: u32, paid: u32, interest: u32) -> Book {
    let top = format!("commodity HOME : real-estate\n  precision 0\nasset house : home\n  holds HOME\nentity bank-y : lender\n  home-loan : mortgage\n    owner me\n{incurred}");
    let months: String = (1..=12)
        .map(|m| format!("2025-{m:02}-01 checking -> home-loan {paid} USD\n2025-{m:02}-01 checking -> bank-y {interest} USD #interest of house\n"))
        .collect();
    let journal = format!("opening 2024-12-31\n  home-loan {owing} USD\n{}{months}", wages("2025-03-01", "200_000"));
    book(status, "", &top, &journal)
}

#[test]
fn interest_on_debt_over_750000_is_deducted_in_proportion() {
    // 1,000,000 USD owed on 2024-12-31, 1,000 USD of principal each month, so 988,000 USD at the end of 2025 and an average of
    // 988,000 + 12,000 / 2 = 994,000 USD. The limit is 750,000: 750,000 / 994,000 = 0.7545, 0.755 to three places. Of 48,000 USD
    // of interest, 36,240 USD.
    expect(&mortgage("single", "", 1_000_000, 1_000, 4_000), 2025, &[("mortgage-balance", "994000.00"), ("home-interest-paid", "48000.00"), ("home-interest", "36240.00"), ("itemized", "36240.00")]);
}

#[test]
fn debt_taken_before_december_16_2017_has_the_limit_of_1000000() {
    // The same loan, written `incurred 2016-05-01`: the whole 994,000 USD is under the limit, so all 48,000 USD.
    expect(&mortgage("single", "    incurred 2016-05-01\n", 1_000_000, 1_000, 4_000), 2025, &[("older-mortgage-balance", "994000.00"), ("home-interest", "48000.00")]);
}

#[test]
fn the_limit_of_a_married_person_filing_separately_is_half() {
    // 500,000 USD owed, 500 USD of principal a month: 494,000 at the end and 497,000 on average; limit 375,000; 375,000 /
    // 497,000 = 0.7545, 0.755. Of 24,000 USD of interest, 18,120 USD.
    expect(&mortgage("separate", "", 500_000, 500, 2_000), 2025, &[("mortgage-balance", "497000.00"), ("home-interest", "18120.00")]);
}

#[test]
fn older_and_newer_debt_share_the_limit_as_the_worksheet_says() {
    // Publication 936, Table 1: 600,000 USD of debt taken in 2016 and 400,000 USD taken in 2020, neither paid down. Line 6 is
    // 600,000; line 9 the larger of that and 750,000; line 10 is 600,000 + 400,000, so the limit (line 11) is 750,000, of
    // 1,000,000 USD (line 12): 0.750. Of 60,000 USD of interest, 45,000.
    let top = "commodity HOME : real-estate\n  precision 0\nasset house : home\n  holds HOME\nentity bank-y : lender\n  old-loan : mortgage\n    owner me\n    incurred 2016-01-01\n  new-loan : mortgage\n    owner me\n    incurred 2020-01-01\n";
    let journal = format!("opening 2024-12-31\n  old-loan 600_000 USD\n  new-loan 400_000 USD\n{}2025-06-01 checking -> bank-y 60_000 USD #interest of house\n", wages("2025-03-01", "200_000"));
    expect(&book("single", "", top, &journal), 2025, &[("mortgage-balance", "1000000.00"), ("older-mortgage-balance", "600000.00"), ("home-interest", "45000.00")]);
}

#[test]
fn mortgage_insurance_premiums_are_interest_again_from_2026_and_fall_with_income() {
    // 10,000 USD of interest and 1,200 USD of mortgage insurance premiums, no mortgage of the book's own. 2026: 104,500 USD of
    // income is over 100,000 by 4,500, which is 5 steps of 1,000 USD counting a part as a whole: 50% of 1,200 is 600, so
    // 10,600. In 2025 the premiums are not interest. On a separate return the steps are of 500 USD from 50,000: 52,000 is
    // 4 steps, 60% of 1,200 = 720; and 113,000 is 13 steps, nothing.
    let top = "commodity HOME : real-estate\n  precision 0\nasset house : home\n  holds HOME\n";
    let home = |year: i32, pay: &str| format!("{}{year}-06-01 checking -> bank-x 10_000 USD #interest of house\n{year}-06-02 checking -> bank-x 1_200 USD #mortgage-insurance of house\n", wages(&format!("{year}-03-01"), pay));
    expect(&book("single", "", top, &home(2026, "104_500")), 2026, &[("mortgage-insurance-paid", "1200.00"), ("home-interest", "10600.00")]);
    expect(&book("single", "", top, &home(2025, "104_500")), 2025, &[("home-interest", "10000.00")]);
    expect(&book("single", "", top, &home(2026, "113_000")), 2026, &[("home-interest", "10000.00")]);
    expect(&book("separate", "", top, &home(2026, "52_000")), 2026, &[("home-interest", "10720.00")]);
    expect(&book("single", "", top, &home(2026, "100_000")), 2026, &[("home-interest", "11200.00")]);
}

// ─── Schedule A: investment interest ────────────────────────────────────────

#[test]
fn investment_interest_is_deducted_up_to_net_investment_income_and_the_rest_is_carried() {
    // 2025: 600 USD of interest and 1,000 USD of interest paid on a margin loan: 600 deducted, 400 carried. A long-term gain
    // is not investment income for this (it is taxed at its own rates): selling 100 VTI bought at 100 for 160, 6,000 USD
    // of gain, changes nothing. 2026: 1,000 USD of interest income and 500 paid; 500 + 400 = 900 is deducted.
    let journal = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2025-03-02 fidelity 100 VTI -> checking @ 160.00 USD\n\
                   2025-03-03 checking <- bank-x 600 USD #interest\n2025-04-01 checking -> broker-x 1_000 USD #investment-interest\n\
                   2026-03-03 checking <- bank-x 1_000 USD #interest\n2026-04-01 checking -> broker-x 500 USD #investment-interest\n";
    let b = book("single", "", "", journal);
    expect(&b, 2025, &[("investment-interest", "600.00"), ("investment-interest-carried", "400.00"), ("net-long-term-gains", "6000.00"), ("itemized", "600.00")]);
    expect(&b, 2026, &[("investment-interest", "900.00"), ("investment-interest-carried", "none")]);
}

// ─── Schedule A: gifts to charity ───────────────────────────────────────────

#[test]
fn gifts_of_money_are_deducted_up_to_60_percent_and_the_rest_is_carried_for_five_years() {
    // 2024: 100,000 USD of pay and 70,000 USD given: 60% is 60,000, and 10,000 is carried one year old. 2025: 5,000 given,
    // with 55,000 of room: 5,000 + the 10,000 carried = 15,000 and nothing left to carry.
    let journal = format!("{}2024-05-01 checking -> church 70_000 USD\n{}2025-05-01 checking -> church 5_000 USD\n", wages("2024-03-01", "100_000"), wages("2025-03-01", "100_000"));
    let b = book("single", "", "", &journal);
    expect(&b, 2024, &[("charity-cash", "70000.00"), ("charity-gifts", "60000.00"), ("charity-cash-carried-1", "10000.00"), ("itemized", "60000.00")]);
    expect(&b, 2025, &[("charity-gifts", "15000.00"), ("charity-cash-carried-1", "none"), ("charity-cash-carried-2", "none")]);
}

#[test]
fn carried_gifts_age_a_year_when_the_limit_leaves_no_room_and_the_floor_takes_500_in_2026() {
    // 2024: 10,000 carried (as above). 2025: 60,000 given with the 60,000 limit full: the carried 10,000 is two years old.
    // 2026: no gifts, 60,000 of room, so the 10,000 is deducted, less 0.5% of 100,000 = 500 under the floor of 2026: 9,500.
    // The floor takes away what a category not over its limit would carry: nothing is carried on.
    let journal = format!(
        "{}2024-05-01 checking -> church 70_000 USD\n{}2025-05-01 checking -> church 60_000 USD\n{}",
        wages("2024-03-01", "100_000"),
        wages("2025-03-01", "100_000"),
        wages("2026-03-01", "100_000")
    );
    let b = book("single", "", "", &journal);
    expect(&b, 2025, &[("charity-gifts", "60000.00"), ("charity-cash-carried-1", "none"), ("charity-cash-carried-2", "10000.00")]);
    expect(&b, 2026, &[("charity-gifts", "9500.00"), ("charity-cash-carried-2", "none"), ("charity-cash-carried-3", "none")]);
}

#[test]
fn property_held_over_a_year_is_deducted_at_its_value_up_to_30_percent_and_realizes_no_gain() {
    // 2025, 50,000 USD of pay. 4,000 USD of money and 200 VTI (cost 10,000, held since 2024-01-01) worth 100 USD each on the
    // day of the gift: 20,000 USD. Money: 4,000 (under 60% = 30,000). Property: the smaller of 30% of 50,000 = 15,000 and 50%
    // less the money, 25,000 - 4,000 = 21,000, is 15,000; 5,000 is carried. 19,000 in all. The gift is no sale: no gain.
    let journal = format!(
        "opening 2023-12-31\n  fidelity 200 VTI basis 10_000 USD\n2025-06-01 VTI = 100 USD\n{}2025-05-01 checking -> church 4_000 USD\n2025-06-01 church <- fidelity 200 VTI\n",
        wages("2025-03-01", "50_000")
    );
    expect(&book("single", "", "", &journal), 2025, &[("charity-property", "20000.00"), ("charity-gifts", "19000.00"), ("charity-property-carried-1", "5000.00"), ("long-term-gains", "none"), ("agi", "50000.00")]);
}

#[test]
fn from_2026_gifts_are_deducted_only_over_half_a_percent_of_income_the_property_first() {
    // 2026, 100,000 USD of pay: 3,000 USD of money and 120 VTI worth 100 each, 12,000 USD of property. The floor is 500: it takes
    // the property first (11,500), and the money stays whole (3,000): 14,500.
    let journal = format!(
        "opening 2023-12-31\n  fidelity 120 VTI basis 6_000 USD\n2026-06-01 VTI = 100 USD\n{}2026-05-01 checking -> church 3_000 USD\n2026-06-01 church <- fidelity 120 VTI\n",
        wages("2026-03-01", "100_000")
    );
    expect(&book("single", "", "", &journal), 2026, &[("charity-gifts", "14500.00")]);
    // Over the 60% limit (70,000 USD given of 100,000): 60,000 is allowed, the floor takes 500 of it, and the 10,000 over is
    // carried with the 500, which a category over its limit carries (IRC §170(d)(1)(C)): 59,500 deducted, 10,500 carried.
    let big = format!("{}2026-05-01 checking -> church 70_000 USD\n", wages("2026-03-01", "100_000"));
    expect(&book("single", "", "", &big), 2026, &[("charity-gifts", "59500.00"), ("charity-cash-carried-1", "10500.00")]);
}

#[test]
fn a_person_who_does_not_itemize_deducts_1000_of_gifts_from_2026_and_2000_if_joint() {
    // 2026, 60,000 USD of pay and 1,500 given: itemized is 1,500 - 300 (the floor) = 1,200, under the standard deduction
    // 16,100, so the standard deduction is taken and 1,000 USD of the gifts with it: 17,100. Joint, 100,000 USD of pay and 3,000
    // given: 32,200 + 2,000 = 34,200.
    let gift = |pay: &str, amount: &str| format!("{}2026-05-01 checking -> church {amount} USD\n", wages("2026-03-01", pay));
    expect(&book("single", "", "", &gift("60_000", "1_500")), 2026, &[("itemized", "1200.00"), ("charity-standard-deduction", "1000.00"), ("deductions", "17100.00")]);
    expect(&book("joint", "", "", &gift("100_000", "3_000")), 2026, &[("charity-standard-deduction", "2000.00"), ("deductions", "34200.00")]);
    // Itemizing by a little: 17,000 given is 16,700 over the floor, 600 more than the standard deduction. Standard plus 1,000 is
    // better by 400, which is added to make the larger total, 17,100. With 40,000 given (36,000 is the 60% limit; 35,700 over the
    // floor) itemizing is better by far and nothing is added.
    expect(&book("single", "", "", &gift("60_000", "17_000")), 2026, &[("itemized", "16700.00"), ("charity-standard-deduction", "400.00"), ("deductions", "17100.00")]);
    expect(&book("single", "", "", &gift("60_000", "40_000")), 2026, &[("itemized", "35700.00"), ("charity-standard-deduction", "none"), ("deductions", "35700.00")]);
    // 2025 has no such deduction.
    let before = format!("{}2025-05-01 checking -> church 1_500 USD\n", wages("2025-03-01", "60_000"));
    expect(&book("single", "", "", &before), 2025, &[("charity-standard-deduction", "none"), ("deductions", "15750.00")]);
}

// ─── The limit on itemized deductions ───────────────────────────────────────

#[test]
fn from_2026_itemized_deductions_lose_two_thirty_sevenths_of_what_the_income_over_the_37_percent_bracket_covers() {
    // 2026, single, 700,000 USD of pay. 100,000 USD given (less 0.5% of 700,000 = 3,500: 96,500) and 30,000 of property tax,
    // capped at the floor of 10,000: 106,500 USD of itemized deductions. The 37% bracket begins at 640,600: 59,400 is over,
    // the smaller of that and 106,500 is 59,400; 2/37 of it is 3,210.81. Itemized: 103,289.19.
    let journal = format!("{}2026-04-01 checking -> county 30_000 USD\n2026-05-01 checking -> church 100_000 USD\n", wages("2026-03-01", "700_000"));
    expect(&book("single", "", "", &journal), 2026, &[("charity-gifts", "96500.00"), ("itemized", "106500.00"), ("itemized-reduction", "3210.81"), ("deductions", "103289.19")]);
    // Under the start, no limit: 600,000 USD of pay, 100,000 given.
    let under = format!("{}2026-05-01 checking -> church 100_000 USD\n", wages("2026-03-01", "600_000"));
    expect(&book("single", "", "", &under), 2026, &[("itemized", "97000.00"), ("itemized-reduction", "none"), ("deductions", "97000.00")]);
}

// ─── Tips, overtime and car loan interest ───────────────────────────────────

#[test]
fn qualified_tips_are_deducted_up_to_25000_and_fall_by_100_for_each_1000_over_150000() {
    // 2025, single: 90,000 USD of pay and 10,000 of tips (wages), 15,750 + 10,000 = 25,750 of deductions.
    let tips = |pay: &str, tips: &str| format!("{}2025-03-02 checking <- acme {tips} USD #tips\n", wages("2025-03-01", pay));
    expect(&book("single", "", "", &tips("90_000", "10_000")), 2025, &[("tips-deduction", "10000.00"), ("deductions", "25750.00"), ("taxable-income", "74250.00")]);
    // The limit: 30,000 of tips is 25,000 deducted.
    expect(&book("single", "", "", &tips("70_000", "30_000")), 2025, &[("tips-deduction", "25000.00")]);
    // 155,500 USD of income is over 150,000 by 5,500: five whole thousands, 500 less: 9,500. A part of a thousand is not
    // counted (155,999.99 is five) and 156,000 is six.
    expect(&book("single", "", "", &tips("145_500", "10_000")), 2025, &[("tips-deduction", "9500.00")]);
    expect(&book("single", "", "", &tips("145_999.99", "10_000")), 2025, &[("tips-deduction", "9500.00")]);
    expect(&book("single", "", "", &tips("146_000", "10_000")), 2025, &[("tips-deduction", "9400.00")]);
    // Joint: 300,000 USD; 312,300 USD of income is over by 12,300: twelve thousands, 1,200 less: 11,100.
    expect(&book("joint", "", "", &tips("300_300", "12_000")), 2025, &[("tips-deduction", "10800.00")]);
    expect(&book("joint", "", "", &tips("300_300", "12_000")), 2025, &[("deductions", "42300.00")]);
    // A married person filing separately has none, and neither has 2024.
    expect(&book("separate", "", "", &tips("90_000", "10_000")), 2025, &[("tips-deduction", "none"), ("deductions", "15750.00")]);
    let early = format!("{}2024-03-02 checking <- acme 10_000 USD #tips\n", wages("2024-03-01", "90_000"));
    expect(&book("single", "", "", &early), 2024, &[("tips-deduction", "none"), ("deductions", "14600.00")]);
}

#[test]
fn qualified_overtime_is_deducted_up_to_12500_or_25000_joint_and_falls_like_tips() {
    // 2025: 20,000 USD of the premium part of overtime pay, single: 12,500. Joint: 20,000. Single with 160,300 USD of income:
    // over by 10,300, ten thousands, 1,000 less: 11,500.
    let overtime = |pay: &str, premium: &str| format!("{}2025-03-02 checking <- acme {premium} USD #overtime\n", wages("2025-03-01", pay));
    expect(&book("single", "", "", &overtime("80_000", "20_000")), 2025, &[("overtime-deduction", "12500.00"), ("deductions", "28250.00")]);
    expect(&book("joint", "", "", &overtime("80_000", "20_000")), 2025, &[("overtime-deduction", "20000.00"), ("deductions", "51500.00")]);
    expect(&book("single", "", "", &overtime("140_300", "20_000")), 2025, &[("overtime-deduction", "11500.00")]);
    // Tips and overtime together are two deductions, each to its own limit: 10,000 + 5,000.
    let both = format!("{}2025-03-02 checking <- acme 10_000 USD #tips\n2025-03-03 checking <- acme 5_000 USD #overtime\n", wages("2025-03-01", "85_000"));
    expect(&book("single", "", "", &both), 2025, &[("tips-deduction", "10000.00"), ("overtime-deduction", "5000.00"), ("deductions", "30750.00")]);
    // The deductions end after 2028: 2029 has none (2028 has them, with the latest figures).
    let late = |year: i32| format!("{}{year}-03-02 checking <- acme 5_000 USD #overtime\n", wages(&format!("{year}-03-01"), "85_000"));
    expect(&book("single", "", "", &late(2028)), 2028, &[("overtime-deduction", "5000.00")]);
    expect(&book("single", "", "", &late(2029)), 2029, &[("overtime-deduction", "none")]);
}

#[test]
fn car_loan_interest_on_a_new_american_vehicle_is_deducted_up_to_10000_and_falls_by_200_for_each_1000_or_part() {
    let car = "asset car : passenger-vehicle\n  new true\n  assembled-in-us true\n";
    let loan = |pay: &str, interest: &str| format!("{}2025-06-01 checking -> lender {interest} USD #interest of car\n", wages("2025-03-01", pay));
    // 100,000 USD of income, 8,000 USD of interest: all of it. 12,000: the limit 10,000.
    expect(&book("single", "", car, &loan("100_000", "8_000")), 2025, &[("vehicle-loan-interest", "8000.00"), ("vehicle-interest-deduction", "8000.00"), ("deductions", "23750.00")]);
    expect(&book("single", "", car, &loan("100_000", "12_000")), 2025, &[("vehicle-interest-deduction", "10000.00")]);
    // 110,500 USD is over 100,000 by 10,500, eleven thousands counting a part as a whole: 2,200 less: 7,800.
    expect(&book("single", "", car, &loan("110_500", "12_000")), 2025, &[("vehicle-interest-deduction", "7800.00")]);
    // Exactly 111,000 is eleven and no more: 7,800; 111,000.01 is twelve: 7,600.
    expect(&book("single", "", car, &loan("111_000", "12_000")), 2025, &[("vehicle-interest-deduction", "7800.00")]);
    expect(&book("single", "", car, &loan("111_000.01", "12_000")), 2025, &[("vehicle-interest-deduction", "7600.00")]);
    // Joint: from 200,000; 215,200 is sixteen: 3,200 less: 6,800. A married person filing separately has the single figures.
    expect(&book("joint", "", car, &loan("215_200", "12_000")), 2025, &[("vehicle-interest-deduction", "6800.00")]);
    expect(&book("separate", "", car, &loan("100_000", "12_000")), 2025, &[("vehicle-interest-deduction", "10000.00")]);
    // A vehicle that is not new, or was not assembled in the United States, has none.
    let used = "asset car : passenger-vehicle\n  assembled-in-us true\n";
    expect(&book("single", "", used, &loan("100_000", "8_000")), 2025, &[("vehicle-loan-interest", "none"), ("vehicle-interest-deduction", "none")]);
}

// ─── Refunds of state income tax ────────────────────────────────────────────

#[test]
fn a_refund_of_state_tax_is_income_up_to_the_benefit_the_tax_gave_the_year_before() {
    // 2025: 100,000 USD of pay, 12,000 USD of property tax and 10,000 USD given: 22,000 USD itemized against the standard
    // deduction 15,750: the benefit of itemizing was 6,250. 2026: a refund of 4,000 USD (of the 12,000 paid, no cap loss)
    // is all income; one of 8,000 USD is income up to 6,250.
    let prior = format!("{}2025-04-01 checking -> county 12_000 USD\n2025-05-01 checking -> church 10_000 USD\n", wages("2025-03-01", "100_000"));
    expect(&book("single", "", "", &format!("{prior}2026-04-20 checking <- ftb 4_000 USD\n")), 2026, &[("state-tax-refunds", "4000.00"), ("taxable-state-refunds", "4000.00"), ("total-income", "4000.00")]);
    expect(&book("single", "", "", &format!("{prior}2026-04-20 checking <- ftb 8_000 USD\n")), 2026, &[("taxable-state-refunds", "6250.00")]);
}

#[test]
fn a_refund_is_no_income_when_the_year_before_took_the_standard_deduction() {
    // 2025: 5,000 USD of property tax is 5,000 USD itemized, under the standard deduction: no benefit, so a refund of 3,000 USD in
    // 2026 is income of nothing.
    let prior = format!("{}2025-04-01 checking -> county 5_000 USD\n2026-04-20 checking <- ftb 3_000 USD\n", wages("2025-03-01", "100_000"));
    expect(&book("single", "", "", &prior), 2026, &[("state-tax-refunds", "3000.00"), ("taxable-state-refunds", "none"), ("total-income", "none")]);
}

#[test]
fn a_refund_of_tax_the_cap_would_not_let_the_year_before_deduct_is_no_income() {
    // 2025: 50,000 USD of property tax and a cap of 40,000 USD (income under the threshold) leave 10,000 USD of the tax
    // undeducted. A refund of 15,000 USD in 2026: the first 10,000 gave no benefit, the other 5,000 did (itemized 40,000 less the
    // standard deduction 15,750 is 24,250): 5,000 is income.
    let prior = format!("{}2025-04-01 checking -> county 50_000 USD\n2026-04-20 checking <- ftb 15_000 USD\n", wages("2025-03-01", "100_000"));
    expect(&book("single", "", "", &prior), 2026, &[("taxable-state-refunds", "5000.00")]);
}

// ─── Student loan interest and the educator's expenses ──────────────────────

#[test]
fn student_loan_interest_is_deducted_up_to_2500_and_falls_over_the_range_of_income() {
    let paid = |year: i32, pay: &str, interest: &str| format!("{}{year}-05-05 checking -> student-bank {interest} USD #interest\n", wages(&format!("{year}-03-01"), pay));
    // 2025, single, 90,000 USD of pay: 5,000 over the bottom 85,000 of a range of 15,000 is 0.333 to three places, so 2,500 of
    // 3,000 USD of interest is 2,500 USD at most, and 2,500 x (1 - 0.333) = 1,667.50. Income after it: 88,332.50.
    expect(&book("single", "", "", &paid(2025, "90_000", "3_000")), 2025, &[("student-loan-interest", "3000.00"), ("student-loan-interest-deduction", "1667.50"), ("agi", "88332.50")]);
    // 1,000 USD of interest in the same range: 1,000 x 0.667 = 667.00.
    expect(&book("single", "", "", &paid(2025, "90_000", "1_000")), 2025, &[("student-loan-interest-deduction", "667.00")]);
    // Under the bottom: all of it. At the top (100,000) and above: none.
    expect(&book("single", "", "", &paid(2025, "80_000", "1_000")), 2025, &[("student-loan-interest-deduction", "1000.00")]);
    expect(&book("single", "", "", &paid(2025, "100_000", "3_000")), 2025, &[("student-loan-interest-deduction", "none")]);
    // Joint 2025: the range is 170,000 to 200,000 (30,000 wide): 185,000 is halfway, 2,500 x 0.5 = 1,250. 2026: 175,000 to
    // 205,000; 190,000 is halfway.
    expect(&book("joint", "", "", &paid(2025, "185_000", "3_000")), 2025, &[("student-loan-interest-deduction", "1250.00")]);
    expect(&book("joint", "", "", &paid(2026, "190_000", "3_000")), 2026, &[("student-loan-interest-deduction", "1250.00")]);
    // A separate return has none.
    expect(&book("separate", "", "", &paid(2025, "60_000", "3_000")), 2025, &[("student-loan-interest", "3000.00"), ("student-loan-interest-deduction", "none")]);
}

#[test]
fn an_educator_deducts_the_classroom_up_to_the_limit_for_each_educator() {
    let spent = |year: i32, amount: &str| format!("{}{year}-09-01 checking -> buyer {amount} USD #classroom-expense\n", wages(&format!("{year}-03-01"), "50_000"));
    // 2025: 450 USD spent, 300 USD allowed. 2026: 400 USD spent, 350 allowed.
    expect(&book("single", "  educator true\n", "", &spent(2025, "450")), 2025, &[("educator-expenses", "450.00"), ("adjustments", "300.00"), ("agi", "49700.00")]);
    expect(&book("single", "  educator true\n", "", &spent(2026, "400")), 2026, &[("adjustments", "350.00")]);
    // Not an educator: none.
    expect(&book("single", "", "", &spent(2025, "450")), 2025, &[("adjustments", "none")]);
    // Two educators on a joint return: 600 allowed. 500 spent: 500; 700 spent: 600. One of them alone: 300.
    let joint = |spent: &str, more: &str| {
        let journal = format!("2025-03-01 joint-checking <- acme 80_000 USD #wages\n2025-09-01 joint-checking -> buyer {spent} USD #classroom-expense\n");
        pair("1980-01-01", "1981-01-01", more, "entity buyer : org\n", &journal)
    };
    expect(&joint("500", "  educator true\n"), 2025, &[("adjustments", "500.00")]);
    expect(&joint("700", "  educator true\n"), 2025, &[("adjustments", "600.00")]);
    expect(&joint("700", ""), 2025, &[("adjustments", "none")]);
}
