//! What the southern and northeastern states take out of federal adjusted gross income and put in its place, each worked by
//! hand from the figures its system cites: the subtractions (Treasury interest, Social Security, a refund of state tax), the
//! exclusions of retirement income, the itemized deductions, and the tax tables, over two returns of 2025.
//!
//! The first return is a single resident born 1950-06-15 (75), the second a married couple filing jointly (the first born
//! 1950-03-04, the second born 1990-02-02 and blind). The books are written with the real purposes and payers the federal laws
//! count their tallies from: pay from an employer, interest of a Treasury note, benefits of the Social Security
//! Administration and money out of a 401(k). The single return has 60,000 USD of pay, 3,000 USD of Treasury interest, 15,000 USD
//! of benefits and 30,000 USD out of the 401(k); the couple's 90,000 USD of pay and the rest the same. The benefits are taxed
//! at 85% in both (12,750 USD), so federal adjusted gross income is 60,000 + 3,000 + 12,750 + 30,000 = 105,750 USD single and
//! 135,750 USD joint. The single return's federal deductions are 15,750 + 2,000 for age + 4,155 for seniors (6,000 less 6% of
//! the 30,750 over 75,000) = 21,905 USD and its federal tax 13,359.90 USD; the couple's are 31,500 + 3,200 for age and
//! blindness + 6,000 for the senior = 40,700 USD and 10,929 USD.

mod residents;

use residents::{alone, couple, couple_of_1990, figures, filed, income_of};

const SINGLE: &str = "1950-06-15";

fn single(system: &str, props: &str) -> axiom_model::Book {
    alone(system, SINGLE, props, &income_of(2025, "60_000", "30_000"))
}

fn married(system: &str, props: &str) -> axiom_model::Book {
    couple(system, props, &income_of(2025, "90_000", "30_000"))
}

#[test]
fn alabama_excludes_6000_of_retirement_income_at_65_and_taxes_by_its_table() {
    // Single: 105,750 less 3,000 of Treasury interest and 12,750 of benefits (15,750) and the exclusion of 6,000 (born 1950, the first
    // 6,000 of the 30,000 out of the 401(k)) is Alabama income 84,000. Its standard deduction is 2,500 (the minimum, over 35,500), its
    // federal tax 13,359.90 and the exemption 1,500: 84,000 - 2,500 - 13,359.90 - 1,500 = 66,640.10. The Tax Table's line 66,600 to
    // 66,700 is taxed at 66,650: 10 + 100 + 5% of 63,650 = 3,292.50, a half up: 3,293.
    // Joint: 135,750 - 15,750 - 6,000 (one filer 65: one cap) = 114,000; the standard deduction is 5,000, the federal tax 10,929 and
    // the exemption 3,000: 95,071. The line 95,000 to 95,100 is taxed at 95,050 on the joint schedule: 20 + 200 + 5% of 89,050 =
    // 4,672.50: 4,673 (the booklet prints 3,293 and 4,673 on these lines).
    let book = single("us/al", "");
    assert_eq!(figures(&book, 2025, &["al-subtractions", "al-retirement-exclusion", "al-taxable-income", "al-income-tax"]), ["15750.00", "6000.00", "66640.10", "3293.00"]);
    let book = married("us/al", "");
    assert_eq!(figures(&book, 2025, &["al-retirement-exclusion", "al-taxable-income", "al-income-tax"]), ["6000.00", "95071.00", "4673.00"]);
}

#[test]
fn arkansas_exempts_6000_of_retirement_income_and_gives_credits_for_age_and_blindness() {
    // Single: 105,750 - 15,750 - 6,000 (a filer 59 and a half) - the standard deduction 2,470 = 81,530. The Regular Income Tax Table
    // line 81,501 to 81,601 is taxed at 81,551: 2% of 5,600 + 3% of 4,800 + 3.4% of 10,400 + 3.9% of 55,152 = 2,760.53: 2,761, less the
    // personal credit 29 (the booklet prints 2,761 on the line); no credit for age on a return with the retirement exemption: 2,732.
    // Joint: 135,750 - 15,750 - 6,000 - 4,940 = 109,060. Over 100,000 the tax is the table's last line, 99,901 to 100,001 (taxed at
    // 99,951: 94 + 3.9% of 95,251 = 3,808.79: 3,809) plus 3.9% of the 9,060 over 100,000 (353.34): 4,162.34, less 58 for the spouses
    // and 29 for the filer who is blind: 4,075.34.
    let book = single("us/ar", "");
    assert_eq!(figures(&book, 2025, &["ar-subtractions", "ar-retirement-exemption", "ar-age-blind-credits", "ar-taxable-income", "ar-income-tax"]), ["15750.00", "6000.00", "none", "81530.00", "2732.00"]);
    let book = married("us/ar", "");
    assert_eq!(figures(&book, 2025, &["ar-retirement-exemption", "ar-age-blind-credits", "ar-taxable-income", "ar-income-tax"]), ["6000.00", "29.00", "109060.00", "4075.34"]);
}

#[test]
fn delaware_excludes_the_pension_takes_the_credit_for_60_and_taxes_by_its_table_under_60000() {
    // Single: 105,750 - 15,750 - the pension exclusion min(30,000 + 3,000 of interest, 12,500) = 12,500 = 77,500, less the standard
    // deduction 3,250 and 2,500 for age = 71,750. Over 60,000 the schedule: 2,943.50 + 6.6% of 11,750 = 3,719, less 110 and 110 for a
    // filer 60 or older: 3,499.
    // Joint: 135,750 - 15,750 - 12,500 (one filer 60 or older) = 107,500, less 6,500 + 2,500 + 2,500 = 96,000; 2,943.50 + 6.6% of 36,000
    // = 5,319.50, less 220 and 110: 4,989.50.
    let book = single("us/de", "");
    assert_eq!(figures(&book, 2025, &["de-subtractions", "de-pension-exclusion", "de-taxable-income", "de-income-tax"]), ["15750.00", "12500.00", "71750.00", "3499.00"]);
    let book = married("us/de", "");
    assert_eq!(figures(&book, 2025, &["de-pension-exclusion", "de-taxable-income", "de-income-tax"]), ["12500.00", "96000.00", "4989.50"]);
}

#[test]
fn the_district_takes_refunds_benefits_and_treasury_interest_out_of_income() {
    // Single: 105,750 - 15,750 = 90,000, less the standard deduction 15,000 and 2,000 for age: 73,000. Tax: 4% of 10,000 + 6% of
    // 30,000 + 6.5% of 20,000 + 8.5% of 13,000 = 400 + 1,800 + 1,300 + 1,105 = 4,605 on the schedule; the 2025 tax table's row 73,000 to
    // 73,049 is 4,606. Joint: 120,000 - (30,000 + 1,600 + 1,600) = 86,800; the row 86,800 to 86,849 is 5,779 (the schedule's 5,778).
    let book = single("us/dc", "");
    assert_eq!(figures(&book, 2025, &["dc-subtractions", "dc-taxable-income", "dc-income-tax"]), ["15750.00", "73000.00", "4606.00"]); // moved: 4605.00 before the printed table's row
    let book = married("us/dc", "");
    assert_eq!(figures(&book, 2025, &["dc-taxable-income", "dc-income-tax"]), ["86800.00", "5779.00"]); // moved: 5778.00 before the printed table's row
}

#[test]
fn georgia_excludes_retirement_income_by_age_and_subtracts_benefits_and_treasury_interest() {
    // Single, 75: 105,750 - 15,750 = 90,000. The exclusion is the smaller of 65,000 and the earned income up to 5,000 with the
    // retirement income (30,000 out of the 401(k); the Treasury interest is left out): 35,000. 90,000 - 35,000 - the standard
    // deduction 12,000 = 43,000; 5.19% = 2,231.70.
    // Joint: the incomes are shared between the spouses: each has 5,000 of earned income and 15,000 of retirement income: 20,000 for
    // the filer of 75 and nothing for the filer of 35: 120,000 - 20,000 - 24,000 = 76,000; 5.19% = 3,944.40.
    let book = single("us/ga", "");
    assert_eq!(figures(&book, 2025, &["ga-subtractions", "ga-retirement-exclusion", "ga-taxable-income", "ga-income-tax"]), ["15750.00", "35000.00", "43000.00", "2231.70"]);
    let book = married("us/ga", "");
    assert_eq!(figures(&book, 2025, &["ga-retirement-exclusion", "ga-taxable-income", "ga-income-tax"]), ["20000.00", "76000.00", "3944.40"]);
}

#[test]
fn kentucky_subtracts_the_pension_benefits_and_treasury_interest_before_the_standard_deduction() {
    // Single: 3,000 + 12,750 + the pension 30,000 (under the cap of 31,110) = 45,750; 105,750 - 45,750 - 3,270 = 56,730; 4% =
    // 2,269.20, less the credit of 40 for age: 2,229.20. Joint: 135,750 - 45,750 - 3,270 = 86,730; 3,469.20 less 80: 3,389.20.
    let book = single("us/ky", "");
    assert_eq!(figures(&book, 2025, &["ky-subtractions", "ky-taxable-income", "ky-income-tax"]), ["45750.00", "56730.00", "2229.20"]);
    let book = married("us/ky", "");
    assert_eq!(figures(&book, 2025, &["ky-subtractions", "ky-taxable-income", "ky-income-tax"]), ["45750.00", "86730.00", "3389.20"]);
}

#[test]
fn louisiana_excludes_treasury_interest_benefits_and_12000_of_retirement_income_at_65() {
    // Single: 105,750 - 15,750 - 12,000 = 78,000, less the deduction 12,500: 65,500; 3% = 1,965. Joint: 135,750 - 15,750 - 12,000
    // (one filer 65) = 108,000, less 25,000: 83,000; 3% = 2,490.
    let book = single("us/la", "");
    assert_eq!(figures(&book, 2025, &["la-subtractions", "la-retirement-exclusion", "la-taxable-income", "la-income-tax"]), ["15750.00", "12000.00", "65500.00", "1965.00"]);
    let book = married("us/la", "");
    assert_eq!(figures(&book, 2025, &["la-retirement-exclusion", "la-taxable-income", "la-income-tax"]), ["12000.00", "83000.00", "2490.00"]);
}

#[test]
fn mississippi_exempts_retirement_income_once_every_filer_is_59_and_a_half() {
    // Single: 105,750 - 15,750 - the whole 30,000 = 60,000, less the standard deduction 2,300 and the exemptions 6,000 + 1,500 for age:
    // 50,200; 4.4% of 40,200 = 1,768.80. Joint: the filer of 35 keeps the 30,000 taxable: 135,750 - 15,750 = 120,000 less 4,600 and
    // 12,000 + 1,500 + 1,500: 100,400; 4.4% of 90,400 = 3,977.60.
    let book = single("us/ms", "");
    assert_eq!(figures(&book, 2025, &["ms-subtractions", "ms-retirement-exemption", "ms-taxable-income", "ms-income-tax"]), ["15750.00", "30000.00", "50200.00", "1768.80"]);
    let book = married("us/ms", "");
    assert_eq!(figures(&book, 2025, &["ms-retirement-exemption", "ms-taxable-income", "ms-income-tax"]), ["none", "100400.00", "3977.60"]);
}

#[test]
fn north_carolina_deducts_treasury_interest_and_benefits() {
    // Single: 105,750 - 15,750 - 12,750 = 77,250; 4.25% = 3,283.125, half to even: 3,283.12. Joint: 135,750 - 15,750 - 25,500 = 94,500;
    // 4.25% = 4,016.25.
    let book = single("us/nc", "");
    assert_eq!(figures(&book, 2025, &["nc-subtractions", "nc-taxable-income", "nc-income-tax"]), ["15750.00", "77250.00", "3283.12"]);
    let book = married("us/nc", "");
    assert_eq!(figures(&book, 2025, &["nc-taxable-income", "nc-income-tax"]), ["94500.00", "4016.25"]);
}

#[test]
fn oklahoma_excludes_10000_of_retirement_income_for_each_filer_and_taxes_by_its_table() {
    // Single: 3,000 + 12,750 + 10,000 = 25,750; 105,750 - 25,750 - the standard deduction 6,350 - one exemption 1,000 = 72,650 (no
    // exemption for age: the income is over 15,000). The Income Tax Table's line 72,650 to 72,700 is taxed at 72,675: 2.50 + 11.25 +
    // 21.875 + 31.625 + 86.25 + 4.75% of 65,475 = 3,263.5625: 3,264 (printed).
    // Joint: 3,000 + 12,750 + 20,000 (two filers) = 35,750; 135,750 - 35,750 - 12,700 - 3,000 (two exemptions and 1,000 for the filer
    // who is blind) = 84,300; at 84,325: 5 + 22.50 + 43.75 + 63.25 + 172.50 + 4.75% of 69,925 = 3,628.4375: 3,628 (printed).
    let book = single("us/ok", "");
    assert_eq!(figures(&book, 2025, &["ok-subtractions", "ok-taxable-income", "ok-income-tax"]), ["25750.00", "72650.00", "3264.00"]);
    let book = married("us/ok", "");
    assert_eq!(figures(&book, 2025, &["ok-subtractions", "ok-age-blind-exemption", "ok-taxable-income", "ok-income-tax"]), ["35750.00", "1000.00", "84300.00", "3628.00"]);
}

#[test]
fn pennsylvania_leaves_the_interest_of_federal_obligations_out_of_its_classes() {
    // Single: 60,000 of compensation + 3,000 of interest - 3,000 on obligations of the United States = 60,000; 3.07% = 1,842. Joint:
    // 90,000; 2,763. What comes out of the 401(k) and the benefits are not income of a class.
    let book = single("us/pa", "");
    assert_eq!(figures(&book, 2025, &["pa-interest", "pa-taxable-income", "pa-income-tax"]), ["none", "60000.00", "1842.00"]);
    let book = married("us/pa", "");
    assert_eq!(figures(&book, 2025, &["pa-taxable-income", "pa-income-tax"]), ["90000.00", "2763.00"]);
}

#[test]
fn south_carolina_takes_the_age_and_retirement_deductions_with_benefits_and_treasury_interest() {
    // Single: federal taxable income 105,750 - 21,905 = 83,845, less 15,750 and the age deduction of 15,000 (65 or older: the
    // retirement deduction is for a filer under 65) = 53,095; 3% of 14,270 + 6% of 35,265 = 428.10 + 2,115.90 = 2,544.
    // Joint: 135,750 - 40,700 = 95,050, less 15,750, 15,000 for the filer of 75 and 3,000 of retirement income for the filer of 35 =
    // 61,300; 428.10 + 6% of 43,470 = 3,036.30; the tables: the row of 53,000 to 53,100 is taxed at 53,050 (6% less 642: 2,541), the row of 61,300 to 61,400 at 61,350 (3,039) (moved: 2,544 and 3,036.30 before the rows).
    let book = single("us/sc", "");
    assert_eq!(figures(&book, 2025, &["sc-age-deductions", "sc-taxable-income", "sc-income-tax"]), ["15000.00", "53095.00", "2541.00"]);
    let book = married("us/sc", "");
    assert_eq!(figures(&book, 2025, &["sc-age-deductions", "sc-taxable-income", "sc-income-tax"]), ["18000.00", "61300.00", "3039.00"]);
}

#[test]
fn virginia_takes_the_age_deduction_less_the_income_over_the_limit_and_subtracts_benefits_and_treasury_interest() {
    // Single: adjusted federal income less benefits 93,000 is over 50,000 by 43,000, so no age deduction of 12,000; 105,750 - 15,750
    // - the standard deduction 8,750 - exemptions 930 + 800 = 79,520; 60 + 60 + 600 + 5.75% of 62,520 = 4,314.90 (the tax of 79,520
    // less 17,000 is 62,520 over the bracket). Joint: 135,750 - 15,750 - 17,500 - (930 + 930 + 800 + 800) = 99,040; 720 + 5.75% of
    // 82,040 = 5,437.30.
    let book = single("us/va", "");
    assert_eq!(figures(&book, 2025, &["va-subtractions", "va-age-deduction", "va-taxable-income", "va-income-tax"]), ["15750.00", "none", "79520.00", "4314.90"]);
    let book = married("us/va", "");
    assert_eq!(figures(&book, 2025, &["va-taxable-income", "va-income-tax"]), ["99040.00", "5437.30"]);
}

#[test]
fn west_virginia_subtracts_part_of_the_benefits_and_the_senior_modification_and_taxes_by_its_table() {
    // Single: over 50,000 of income 65% of the benefits (2025) is subtracted: 8,287.50 + 3,000 = 11,287.50. The senior modification
    // (up to 8,000 less what is already subtracted) is nothing. 105,750 - 11,287.50 - 2,000 = 92,462.50; the Tax Table's line of 50
    // from 92,450 is taxed at 92,475: 222 + 444 + 499.50 + 888 + 4.82% of 32,475 = 3,618.80: 3,619.
    // Joint: the same subtractions shared between the spouses: the filer of 75 has 8,000 less half of 11,287.50 = 2,356.25 more.
    // 135,750 - 11,287.50 - 2,356.25 - 4,000 = 118,106.25. Over 100,000 the schedule: 2,053.50 + 4.82% of 58,106.25 = 4,854.22.
    let book = single("us/wv", "");
    assert_eq!(figures(&book, 2025, &["wv-subtractions", "wv-senior-modification", "wv-taxable-income", "wv-income-tax"]), ["11287.50", "none", "92462.50", "3619.00"]);
    let book = married("us/wv", "");
    assert_eq!(figures(&book, 2025, &["wv-senior-modification", "wv-taxable-income", "wv-income-tax"]), ["2356.25", "118106.25", "4854.22"]);
}

#[test]
fn new_york_subtracts_benefits_treasury_interest_and_20000_of_pension_and_taxes_by_the_table_or_the_schedule() {
    // Single, 75: 105,750 - 15,750 (3,000 + 12,750) - the pension and annuity exclusion min(30,000, 20,000) = 70,000 of New York
    // adjusted gross income; less the standard deduction 8,000: 62,000. The line of 62,000 to 62,050 is taxed at 62,025: 600 + 5.5%
    // of 48,125 = 3,246.875: 3,247. No household credit over 28,000 USD of federal income.
    let book = single("us/ny", "");
    assert_eq!(figures(&book, 2025, &["ny-subtractions", "ny-pension-exclusion", "ny-agi", "ny-taxable-income", "ny-income-tax", "ny-household-credit"]), ["15750.00", "20000.00", "70000.00", "62000.00", "3247.00", "none"]);
    // Joint, one filer 59 and a half: 135,750 - 15,750 - 20,000 = 100,000, less 16,050: 83,950, over 65,000 the schedule: 1,202 +
    // 5.5% of 56,050 = 4,284.75: 4,285.
    let book = married("us/ny", "");
    assert_eq!(figures(&book, 2025, &["ny-pension-exclusion", "ny-agi", "ny-taxable-income", "ny-income-tax"]), ["20000.00", "100000.00", "83950.00", "4285.00"]);
}

#[test]
fn new_york_takes_back_the_benefit_of_its_lower_brackets_as_new_york_adjusted_gross_income_passes_107650() {
    // Single, pay 140,000 and no other income: taxable income 132,000. The schedule's tax (line 4): 4,271 + 6% of 51,350 = 7,352; at
    // the flat 6% it is 7,920 (line 3); the difference 568 is phased in over 50,000 USD of income over 107,650: (140,000 - 107,650)
    // / 50,000 = 0.6470, so 568 x 0.6470 = 367.496, to the dollar 367 (line 8 is whole dollars): 7,352 + 367 = 7,719 (worksheet 7).
    let book = filed("us/ny", "single", "1990-01-01", "", "2025-02-01 checking <- acme 140_000 USD #wages\n");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["132000.00", "7719.00"]);
    // Single, pay 400,000: taxable income 392,000, over the 215,400 of the second step (worksheet 8): the schedule's 12,356 + 6.85% of
    // 176,600 = 24,453, the recapture base 568 and the benefit 1,831 in full (the income is 184,600 over 215,400): 26,852.
    let book = filed("us/ny", "single", "1990-01-01", "", "2025-02-01 checking <- acme 400_000 USD #wages\n");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["392000.00", "26852.00"]);
    // Joint, pay 200,000: taxable income 183,950, over 161,550 (worksheet 2): the schedule's 8,553 + 6% of 22,400 = 9,897, the base
    // 333 and the benefit 807 x (200,000 - 161,550) / 50,000 = 807 x 0.7690 = 620.58, to the dollar 621: 9,897 + 333 + 621 = 10,851.
    let book = couple_of_1990("us/ny", "2025-02-01 checking <- acme 200_000 USD #wages\n");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["183950.00", "10851.00"]);
}

#[test]
fn new_york_itemizes_what_the_federal_return_does_without_the_income_tax_and_the_federal_cap() {
    // Single, pay 90,000, 3,000 paid to New York, 6,000 of property tax and 20,000 of gifts to charity: the total of Form IT-196 is
    // 29,000; the state income tax of 3,000 comes off at line 41 (the federal income is under 340,700, so in full): 26,000, which
    // New York adjusted gross income of 90,000 (not over 100,000) leaves whole. 90,000 - 26,000 = 64,000, the line of 64,000 to
    // 64,050 is taxed at 64,025: 600 + 5.5% of 50,125 = 3,356.875: 3,357.
    let lines = "2025-02-01 checking <- acme 90_000 USD #wages\n2025-03-01 checking -> dtf 3_000 USD\n2025-04-01 checking -> county 6_000 USD\n2025-05-01 checking -> church 20_000 USD\n";
    let book = filed("us/ny", "single", "1990-01-01", "", lines);
    assert_eq!(figures(&book, 2025, &["ny-itemized", "ny-taxable-income", "ny-income-tax"]), ["26000.00", "64000.00", "3357.00"]);
    // The same, with New York adjusted gross income of 150,000 USD (pay 150,000): between 100,000 and 475,000 USD a quarter of the
    // deduction goes in proportion to the 50,000 USD over 100,000, all of it from 150,000: 25% of 26,000 = 6,500, so 19,500.
    let lines = lines.replace("90_000", "150_000");
    let book = filed("us/ny", "single", "1990-01-01", "", &lines);
    assert_eq!(figures(&book, 2025, &["ny-itemized"]), ["19500.00"]);
    // And over 1,000,000 USD only half of the gifts are allowed.
    let lines = lines.replace("150_000", "1_200_000");
    let book = filed("us/ny", "single", "1990-01-01", "", &lines);
    assert_eq!(figures(&book, 2025, &["ny-itemized"]), ["10000.00"]);
}

#[test]
fn new_york_takes_a_refund_of_state_tax_out_of_income_once_it_gave_a_benefit() {
    // 2024: pay 80,000, 4,000 paid to New York and 20,000 of gifts: itemizing (24,000) beat the standard deduction (14,600) by 9,400.
    // 2025: a refund of 600 from the State: taxable up to the benefit, so all of it, and New York subtracts it.
    let lines = "2024-02-01 checking <- acme 80_000 USD #wages\n2024-03-01 checking -> dtf 4_000 USD\n2024-05-01 checking -> church 20_000 USD\n2025-02-01 checking <- acme 80_000 USD #wages\n2025-03-01 checking <- dtf 600 USD\n";
    let book = filed("us/ny", "single", "1990-01-01", "", lines);
    assert_eq!(figures(&book, 2025, &["taxable-state-refunds", "ny-subtractions", "ny-agi"]), ["600.00", "600.00", "80000.00"]);
}

#[test]
fn new_york_city_taxes_the_state_taxable_income_and_gives_the_school_tax_credit() {
    // Single, 75: the state's taxable income 62,000; the city's line of 62,000 to 62,050 is taxed at 62,025: 1,813 + 3.876% of 12,025 =
    // 2,279.10: 2,279. The school tax credit: 63 and the rate reduction amount 21 + 0.228% of the 50,000 over 12,000 = 135: 198.
    let book = single("us/ny/nyc", "");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "nyc-income-tax", "nyc-household-credit", "nyc-school-tax-credit"]), ["62000.00", "2279.00", "none", "198.00"]);
    // A low income: pay 10,000: the state's taxable income 2,000, the city tax at 2,025 is 62.30: 62; the household credit of the city: 15
    // USD at 10,000 USD of federal income or less; the school credit 63 + 0.171% of 2,000 = 66.42.
    let book = filed("us/ny/nyc", "single", "1990-01-01", "", "2025-02-01 checking <- acme 10_000 USD #wages\n");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "nyc-income-tax", "nyc-household-credit", "nyc-school-tax-credit"]), ["2000.00", "62.00", "15.00", "66.42"]);
}

// ─── The tax tables, at lines the booklets print ───
//
// Each case is a resident born in 1990 whose pay is chosen so that taxable income falls on a printed line (the pay is the taxable
// income and the deductions and exemptions of the state), and the tax is the one printed for the line. Each table was also checked
// against every line of the booklet it cites: 1,004 lines for Alabama, 941 for Arkansas, 2,000 for Oklahoma, 1,162 for Delaware,
// 1,702 for West Virginia, 2,000 for New Jersey, 1,302 each for New York State and City.

/// A resident of `system` filing as `status`, born in 1990, paid `wages` USD in 2025.
fn paid(system: &str, status: &str, wages: &str) -> axiom_model::Book {
    filed(system, status, "1990-01-01", "", &format!("2025-02-01 checking <- acme {wages} USD #wages\n"))
}

fn joint(system: &str, wages: &str) -> axiom_model::Book {
    couple_of_1990(system, &format!("2025-02-01 checking <- acme {wages} USD #wages\n"))
}

#[test]
fn alabama_taxes_the_middle_of_the_line_to_the_dollar_and_the_worksheet_over_100000() {
    // 2025 Form 40 booklet, Tax Table: the line 33,300 to 33,400 is 1,628 (single), the line 4,800 to 4,900 is 203. Pay 40,000 less the
    // standard deduction 2,500, the federal tax 2,671.50 and the exemption 1,500 is 33,328.50: 10 + 100 + 5% of 30,350 = 1,627.50, a half up:
    // 1,628. Over 100,000: the worksheet is 4,958 + 5% of the excess (4,918 joint).
    let book = paid("us/al", "single", "40_000");
    assert_eq!(figures(&book, 2025, &["al-taxable-income", "al-income-tax"]), ["33328.50", "1628.00"]);
}

#[test]
fn arkansas_taxes_the_middle_of_the_line_and_the_notes_last_line_over_100000() {
    // 2025 booklet, Regular Income Tax Table: 21,000 to 21,100 is 428; 94,701 to 94,801 is 3,296; the last line 99,901 to 100,001 is 3,809,
    // and for 100,001 and over "your tax is $3,809 + 3.9% of the excess over $100,000". The standard deduction is 2,470 and the personal
    // credit 29 comes off the tax (the tally is after the credit).
    // 23,550 - 2,470 = 21,080: 428 - 29. 97,220 - 2,470 = 94,750: 3,296 - 29. 102,420 - 2,470 = 99,950: 3,809 - 29. 102,970 - 2,470 =
    // 100,500: 3,809 + 3.9% of 500 = 3,828.50, less 29.
    let book = paid("us/ar", "single", "23_550");
    assert_eq!(figures(&book, 2025, &["ar-taxable-income", "ar-income-tax"]), ["21080.00", "399.00"]);
    let book = paid("us/ar", "single", "97_220");
    assert_eq!(figures(&book, 2025, &["ar-taxable-income", "ar-income-tax"]), ["94750.00", "3267.00"]);
    let book = paid("us/ar", "single", "102_420");
    assert_eq!(figures(&book, 2025, &["ar-taxable-income", "ar-income-tax"]), ["99950.00", "3780.00"]);
    let book = paid("us/ar", "single", "102_970");
    assert_eq!(figures(&book, 2025, &["ar-taxable-income", "ar-income-tax"]), ["100500.00", "3799.50"]);
}

#[test]
fn delaware_taxes_the_middle_of_the_line_under_60000() {
    // 2025 tax table: the line 59,950 to 60,000 is 2,942 and 10,000 to 10,050 is 262; the personal credit of 110 comes off. Pay 63,225 -
    // the standard deduction 3,250 = 59,975: 2,942 - 110 = 2,832. 13,275 - 3,250 = 10,025: 262 - 110 = 152, less the earned income credit
    // (the federal credit of 13,275 USD of pay is 649 - 7.65% of the 2,655 over 10,620 = 446; the nonrefundable 20% of it, 89.20, is
    // the better, as 4.5% is under the tax): 62.80.
    let book = paid("us/de", "single", "63_225");
    assert_eq!(figures(&book, 2025, &["de-taxable-income", "de-income-tax"]), ["59975.00", "2832.00"]);
    let book = paid("us/de", "single", "13_275");
    assert_eq!(figures(&book, 2025, &["de-taxable-income", "de-income-tax"]), ["10025.00", "62.80"]); // moved: 152.00 before the earned income credit
}

#[test]
fn new_jersey_taxes_the_middle_of_the_line_on_table_a_and_table_b() {
    // 2025 NJ-1040 Tax Table: 39,850 to 39,900 is 713 (single) and 628 (joint: the instructions' own example), 39,950 to 40,000 is 717 and
    // 630, 4,000 to 4,050 is 56. Single: pay less the exemption 1,000; joint: less 2,000.
    let book = paid("us/nj", "single", "40_875");
    assert_eq!(figures(&book, 2025, &["nj-taxable-income", "nj-income-tax"]), ["39875.00", "713.00"]);
    let book = paid("us/nj", "single", "40_975");
    assert_eq!(figures(&book, 2025, &["nj-taxable-income", "nj-income-tax"]), ["39975.00", "717.00"]);
    let book = paid("us/nj", "single", "5_025");
    assert_eq!(figures(&book, 2025, &["nj-taxable-income", "nj-income-tax"]), ["4025.00", "56.00"]);
    let book = joint("us/nj", "41_875");
    assert_eq!(figures(&book, 2025, &["nj-taxable-income", "nj-income-tax"]), ["39875.00", "628.00"]);
}

#[test]
fn new_york_taxes_the_middle_of_the_line_of_its_tax_table_from_the_base_amount_of_the_bracket() {
    // 2025 tax table of the IT-201-I: single 14,000 to 14,050 is 607, 40,000 to 40,050 is 2,037; joint 23,600 to 23,650 is 978, 58,000 to
    // 58,050 is 2,859; head of household 17,650 to 17,700 is 731, 64,950 to 65,000 is 3,325. Taxable income is pay less the standard
    // deduction (8,000, 16,050, 11,200). The schedule's base amounts are the tax at the start of a bracket to the dollar: 600 at 13,900
    // single, so 600 + 5.5% of 125 = 606.875: 607 (the exact tax, 606.375, would be 606).
    let book = paid("us/ny", "single", "22_025");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["14025.00", "607.00"]);
    let book = paid("us/ny", "single", "48_025");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["40025.00", "2037.00"]);
    let book = joint("us/ny", "39_675");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["23625.00", "978.00"]);
    let book = joint("us/ny", "74_075");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["58025.00", "2859.00"]);
    let book = paid("us/ny", "head-of-household", "28_875");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["17675.00", "731.00"]);
    let book = paid("us/ny", "head-of-household", "76_175");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "ny-income-tax"]), ["64975.00", "3325.00"]);
}

#[test]
fn new_york_city_taxes_the_middle_of_the_line_of_its_tax_table_from_the_base_amount_of_the_bracket() {
    // 2025 New York City tax table: single 14,000 to 14,050 is 445, 40,000 to 40,050 is 1,432; joint 23,600 to 23,650 is 741, 58,000 to
    // 58,050 is 2,042; head of household 17,650 to 17,700 is 566. The city taxes the state's taxable income.
    let book = paid("us/ny/nyc", "single", "22_025");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "nyc-income-tax"]), ["14025.00", "445.00"]);
    let book = paid("us/ny/nyc", "single", "48_025");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "nyc-income-tax"]), ["40025.00", "1432.00"]);
    let book = joint("us/ny/nyc", "39_675");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "nyc-income-tax"]), ["23625.00", "741.00"]);
    let book = joint("us/ny/nyc", "74_075");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "nyc-income-tax"]), ["58025.00", "2042.00"]);
    let book = paid("us/ny/nyc", "head-of-household", "28_875");
    assert_eq!(figures(&book, 2025, &["ny-taxable-income", "nyc-income-tax"]), ["17675.00", "566.00"]);
}

#[test]
fn oklahoma_taxes_the_middle_of_the_line_and_the_computation_over_100000() {
    // 2025 Schedule 511-H: 16,950 to 17,000 is 618 (single), 14,750 to 14,800 is 325 for a joint return (the instructions' example,
    // taxable income 14,793). Single: pay less the standard deduction 6,350 and one exemption 1,000; joint: 12,700 and 2,000. Over
    // 100,000: "$4,562 plus 0.0475 over $100,000".
    let book = paid("us/ok", "single", "24_325");
    assert_eq!(figures(&book, 2025, &["ok-taxable-income", "ok-income-tax"]), ["16975.00", "618.00"]);
    let book = joint("us/ok", "29_493");
    assert_eq!(figures(&book, 2025, &["ok-taxable-income", "ok-income-tax"]), ["14793.00", "325.00"]);
    let book = paid("us/ok", "single", "107_850");
    assert_eq!(figures(&book, 2025, &["ok-taxable-income", "ok-income-tax"]), ["100500.00", "4585.75"]);
}

#[test]
fn west_virginia_taxes_the_middle_of_its_lines_which_are_25_100_60_and_50_wide() {
    // 2025 Tax Table: 8,000 to 8,100 is 179, 12,500 to 12,600 is 297, 25,000 to 25,060 is 667, 99,950 to 100,000 is 3,980. Pay less the
    // exemption 2,000. (Pay of 10,000 or less is taken whole by the low-income earned income exclusion, so the first row is the one of
    // 8,000 USD of taxable income: moved: the row of 5,900 to 6,000, 132, with 7,950 of pay, before the exclusion was modeled.)
    let book = paid("us/wv", "single", "10_050");
    assert_eq!(figures(&book, 2025, &["wv-taxable-income", "wv-income-tax"]), ["8050.00", "179.00"]);
    let book = paid("us/wv", "single", "14_550");
    assert_eq!(figures(&book, 2025, &["wv-taxable-income", "wv-income-tax"]), ["12550.00", "297.00"]);
    let book = paid("us/wv", "single", "27_030");
    assert_eq!(figures(&book, 2025, &["wv-taxable-income", "wv-income-tax"]), ["25030.00", "667.00"]);
    let book = paid("us/wv", "single", "101_975");
    assert_eq!(figures(&book, 2025, &["wv-taxable-income", "wv-income-tax"]), ["99975.00", "3980.00"]);
}

#[test]
fn the_states_that_allow_it_itemize_the_federal_deductions_by_their_own_rules() {
    // A single resident born in 1990 with pay of 90,000, 12,000 paid to a doctor, 6,000 of property tax and 20,000 of gifts to charity.
    // Federal: medical over 7.5% of 90,000 (6,750) is 5,250; salt 6,000; gifts 20,000: 31,250.
    let lines = "2025-02-01 checking <- acme 90_000 USD #wages\n2025-04-01 checking -> doctor-x 12_000 USD\n2025-05-01 checking -> county 6_000 USD\n2025-06-01 checking -> church 20_000 USD\n";
    let itemized = |system: &str, tally: &str| {
        let props = if system == "us/md" { "  md-county montgomery\n" } else { "" };
        figures(&filed(system, "single", "1990-01-01", props, lines), 2025, &[tally]).remove(0)
    };
    // Alabama: medical over 4% of 90,000 (3,600) is 8,400, the property tax within the federal cap 6,000, gifts 20,000: 34,400.
    assert_eq!(itemized("us/al", "al-itemized"), "34400.00");
    // Arkansas: medical over 10% (9,000) is 3,000; 3,000 + 6,000 + 20,000 = 29,000. Virginia, medical over 10% too: 29,000.
    assert_eq!(itemized("us/ar", "ar-itemized"), "29000.00");
    assert_eq!(itemized("us/va", "va-itemized"), "29000.00");
    // New York: medical over 10% is 3,000, no state income tax paid: 3,000 + 6,000 + 20,000 = 29,000.
    assert_eq!(itemized("us/ny", "ny-itemized"), "29000.00");
    // Delaware, the District, Georgia, Maryland, Mississippi, North Carolina, Oklahoma and Maine follow the federal 7.5%: 5,250 +
    // 6,000 + 20,000 = 31,250 (Maine within its ceiling of 36,300 apart from the medical expenses; North Carolina's mortgage
    // interest and property tax within 20,000; Oklahoma's others within 17,000 apart from medical expenses and gifts).
    for (system, tally) in [("us/de", "de-itemized"), ("us/dc", "dc-itemized"), ("us/ga", "ga-itemized"), ("us/md", "md-itemized"), ("us/me", "me-itemized"), ("us/ms", "ms-itemized"), ("us/nc", "nc-itemized"), ("us/ok", "ok-itemized")] {
        assert_eq!(itemized(system, tally), "31250.00", "{system}");
    }
    // Kentucky's Schedule A has no medical expenses and no taxes: the gifts, 20,000.
    assert_eq!(itemized("us/ky", "ky-itemized"), "20000.00");
}

#[test]
fn oklahoma_limits_its_other_itemized_deductions_to_17000_and_takes_the_income_tax_out() {
    // 30,000 of property tax and 3,000 paid to Oklahoma, pay 90,000: federal itemized = salt 33,000 (under the cap of 40,000);
    // Oklahoma takes the income tax out (3,000): 30,000 of others, limited to 17,000.
    let lines = "2025-02-01 checking <- acme 90_000 USD #wages\n2025-03-01 checking -> ok-otc 3_000 USD\n2025-05-01 checking -> county 30_000 USD\n";
    let book = filed("us/ok", "single", "1990-01-01", "", lines);
    assert_eq!(figures(&book, 2025, &["ok-itemized"]), ["17000.00"]);
}

#[test]
fn maryland_excludes_a_pension_less_benefits_and_subtracts_treasury_interest_and_benefits() {
    // Single, 75, in Montgomery County: 105,750 - 15,750 = 90,000, less the pension exclusion min(30,000, 41,200 - 15,000 of
    // benefits = 26,200) = 26,200: Maryland income 63,800. The standard deduction 3,350 and the exemptions 1,600 (the 3,200 halved
    // at a federal income, less the 3,000 of Treasury interest, of 102,750) + 1,000 for age: 57,850. State tax: 2% of 1,000 + 3% of
    // 1,000 + 4% of 1,000 + 4.75% of 54,850 = 2,695.38 on the schedule, and 2,697 on the table's row 57,850 to 57,900 (at 57,875); Montgomery's 3.2%:
    // 1,851.20: 4,548.20.
    let book = alone("us/md", "1950-06-15", "  md-county montgomery\n", &income_of(2025, "60_000", "30_000"));
    assert_eq!(figures(&book, 2025, &["md-subtractions", "md-pension-exclusion", "md-taxable-income", "md-income-tax"]), ["15750.00", "26200.00", "57850.00", "4548.20"]); // moved: 4546.58 before the printed table's row
    // Joint: the benefits shared: 41,200 - 7,500 = 33,700 for the filer of 75, so the whole 30,000; 135,750 - 15,750 - 30,000 = 90,000,
    // less the standard deduction 6,700 and 6,400 + 2,000 of exemptions (age and blindness): 74,900.
    let book = couple("us/md", "  md-county montgomery\n", &income_of(2025, "90_000", "30_000"));
    assert_eq!(figures(&book, 2025, &["md-pension-exclusion", "md-taxable-income"]), ["30000.00", "74900.00"]);
}

#[test]
fn maine_subtracts_the_pension_with_benefits_and_adds_the_deduction_for_age() {
    // Single, 75: 3,000 + 12,750 + the pension min(30,000, 48,216 - 15,000) = 45,750; 105,750 - 45,750 = 60,000, less the standard
    // deduction 15,000 and 2,000 for age and the exemption 5,150 (no phase-out under 100,000): 37,850. 5.8% of 26,800 + 6.75% of
    // 11,050 = 1,554.40 + 745.88 = 2,300.28. Joint: 135,750 - 45,750 = 90,000 less 30,000 + 3,200 and 10,300: 46,500; 5.8% = 2,697.
    let book = alone("us/me", "1950-06-15", "", &income_of(2025, "60_000", "30_000"));
    assert_eq!(figures(&book, 2025, &["me-subtractions", "me-additional-deduction", "me-taxable-income", "me-income-tax"]), ["45750.00", "2000.00", "37850.00", "2300.28"]);
    let book = couple("us/me", "", &income_of(2025, "90_000", "30_000"));
    assert_eq!(figures(&book, 2025, &["me-additional-deduction", "me-taxable-income", "me-income-tax"]), ["3200.00", "46500.00", "2697.00"]);
}

#[test]
fn maine_cuts_the_deduction_by_the_fraction_of_the_worksheet_to_four_decimals() {
    // Single, pay 150,000, 2025: the deduction 15,000 is cut by (150,000 - 100,000) / 75,000 = 0.6667 (0.66666... to four decimals):
    // 15,000 x 0.6667 = 10,000.50, so 15,000 - 10,000.50 = 4,999.50 stays; the exemption 5,150, no cut under 333,450: taxable
    // 150,000 - 4,999.50 - 5,150 = 139,850.50.
    let book = filed("us/me", "single", "1990-01-01", "", "2025-02-01 checking <- acme 150_000 USD #wages\n");
    assert_eq!(figures(&book, 2025, &["me-taxable-income"]), ["139850.50"]);
}

#[test]
fn new_jersey_excludes_a_pension_at_62_by_income_and_taxes_by_its_table() {
    // Single, 75: total income 60,000 + 3,000 + 30,000 = 93,000 (benefits are not in it) less 3,000 of Treasury interest = 90,000; at
    // 100,000 or less the whole pension up to 75,000: 30,000; 60,000 less the exemptions 1,000 + 1,000 for age: 58,000. Table A at
    // 58,025: 280 + 262.50 + 175 + 5.525% of 18,025 = 1,713.40: 1,713.
    let book = alone("us/nj", "1950-06-15", "", &income_of(2025, "60_000", "30_000"));
    assert_eq!(figures(&book, 2025, &["nj-subtractions", "nj-pension-exclusion", "nj-taxable-income", "nj-income-tax"]), ["3000.00", "30000.00", "58000.00", "1713.00"]);
    // Joint, one filer 75 and the other blind: income 120,000 is over 100,000: half of the pension, 15,000; 105,000 less 2,000 + 1,000 +
    // 1,000: 101,000, over 100,000 the schedule of Table B: 280 + 525 + 490 + 350 + 5.525% of 21,000 = 2,805.25.
    let book = couple("us/nj", "", &income_of(2025, "90_000", "30_000"));
    assert_eq!(figures(&book, 2025, &["nj-pension-exclusion", "nj-taxable-income", "nj-income-tax"]), ["15000.00", "101000.00", "2805.25"]);
}

#[test]
fn new_jersey_taxes_what_the_federal_return_kept_out_of_pay_for_a_health_savings_account() {
    // New Jersey has not followed the federal treatment of health savings accounts (see the law `nj-adjustments`): 2,000 USD of pay
    // paid to the account is no federal income, and is New Jersey's. The laws of the savings (`us/hsa`) count it into `hsa-excluded`.
    let lines = "2025-02-01 checking <- acme 50_000 USD #wages\n2025-03-01 hsa <- acme 2_000 USD #wages\n";
    let book = filed("us/nj", "single", "1990-01-01", "  hsa : hsa\n    coverage self-only\n", lines);
    // Federal total income 50,000; New Jersey adds back 2,000: 52,000 less the exemption 1,000: 51,000.
    assert_eq!(figures(&book, 2025, &["total-income", "nj-additions", "nj-taxable-income"]), ["50000.00", "2000.00", "51000.00"]);
}


#[test]
fn connecticut_subtracts_treasury_interest_benefits_and_pensions_by_the_income_limits() {
    // Single, 75, 105,750 of federal income (over 75,000): the benefits are taxed 12,750; the income over the federal worksheet's base
    // is 100,500 - 25,000 = 75,500, so 25% of the smaller of the benefits 15,000 and it: 3,750 comes off the taxable 12,750: 9,000; the
    // pension phase-out is gone at 75,000 + 25,000 = 100,000 and over: nothing; 3,000 of Treasury interest: 12,000.
    let book = single("us/ct", "");
    assert_eq!(figures(&book, 2025, &["ct-subtractions"]), ["12000.00"]);
    // Single, 75, 30,000 of pay, 20,000 out of the 401(k) and 15,000 of benefits (12,750 taxed): federal income 62,750 is under 75,000,
    // so all the taxable benefits and the whole pension come off: 32,750.
    let lines = "2025-02-01 checking <- acme 30_000 USD #wages\n2025-04-01 checking <- social-security-administration 15_000 USD\n2025-06-01 retirement -> checking 20_000 USD\n";
    let book = alone("us/ct", "1950-06-15", "", lines);
    assert_eq!(figures(&book, 2025, &["agi", "ct-subtractions"]), ["62750.00", "32750.00"]);
    // 35,000 of pay, 30,000 of pension and the benefits (12,750 taxed): federal income 77,750 is 2,750 over 75,000, the table's second
    // step (.70 of the pension: 21,000), and the benefits less 25% of the smaller of 15,000 and 72,500 - 25,000: 12,750 - 3,750 = 9,000.
    let lines = "2025-02-01 checking <- acme 35_000 USD #wages\n2025-04-01 checking <- social-security-administration 15_000 USD\n2025-06-01 retirement -> checking 30_000 USD\n";
    let book = alone("us/ct", "1950-06-15", "", lines);
    assert_eq!(figures(&book, 2025, &["agi", "ct-subtractions"]), ["77750.00", "30000.00"]);
}
