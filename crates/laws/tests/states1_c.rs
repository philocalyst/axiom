//! What Hawaii, Idaho and Montana add to the plain return: the exemptions for disability, the adjustments to federal
//! income that the book knows, the state itemized deductions, the refundable credits and the alternative tax on
//! gains, each worked by hand from the figures the systems cite. The federal tallies they read are counted by `us` from
//! the real flows: wages `#wages`, Treasury interest `#treasury-interest`, tax-exempt interest `#exempt-interest`, Social
//! Security paid by `social-security-administration` (of which the worksheet of IRC §86 taxes a part), the refund of a
//! state paid back by its authority (`hi-dotax`, `id-tax-commission`, `mt-dor`: `#state-tax`, income only as far as
//! itemizing saved tax the year before), `#medical`, `#charity` and `#property-tax` payments, interest `#interest of`
//! a house, the state income tax as a payment to the authority, the sales tax in the price at a store, and a sole
//! proprietorship's net profit for the deduction of qualified business income.


use axiom_model::Book;
use axiom_testkit::*;

/// The parties every book has: an employer, a clinic (it takes medical bills, gifts and property tax alike, the
/// purpose says which), a landlord, a house for the interest `of` it, and a store whose prices hold a sales tax of 10%.
const PARTIES: &str = "entity acme : employer\nentity clinic : org\nentity owner1 : landlord\nasset house : home\nkind local : store\n  sales-tax 10%\nentity shop : local\n";

/// A resident of `system` who files as `filing` (`born`, and `props` more lines under her), with the extra `places`
/// under her, `kids` children she claims and the `journal`.
fn lone_with(system: &str, filing: &str, born: &str, props: &str, places: &str, kids: u32, journal: &str) -> Book {
    let root = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity me : person\n  born {born}\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n{places}\n{PARTIES}"
    );
    inline(&[("book.ax", &with_kids(root, "me", kids)), ("journal.ax", journal)])
}

fn lone(system: &str, filing: &str, born: &str, props: &str, places: &str, journal: &str) -> Book {
    lone_with(system, filing, born, props, places, 0, journal)
}

/// The household of two, joint: the first born `first`, the second born `second` with the lines `second_props`
/// (`blind true`), the extra `places` and `kids` children the household claims.
fn pair_with(system: &str, first: &str, second: &str, second_props: &str, places: &str, kids: u32, journal: &str) -> Book {
    let root = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity family : household\n  filing joint\n  lives {system}\n\
         entity me : person\n  born {first}\n  member family\nentity jordan : person\n  born {second}\n{second_props}  member family\n\
         entity chase : bank\n  joint-checking : deposit\n    owner family\n{places}{PARTIES}"
    );
    inline(&[("book.ax", &with_kids(root, "family", kids)), ("journal.ax", journal)])
}

fn pair(system: &str, first: &str, second: &str, second_props: &str, places: &str, journal: &str) -> Book {
    pair_with(system, first, second, second_props, places, 0, journal)
}

/// The tallies of the year's return, in the order asked, as text.
#[track_caller]
fn tallies(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What the return owes the state, and a refund as a negative amount.
#[track_caller]
fn owed(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    outcome.owing(year, name).expect("the return owes").display(book.units[book.base.0 as usize].scale).to_string()
}

const SOLO: &str = "  college : 529-plan\n";

// ─── Montana ────────────────────────────────────────────────────────────────

#[test]
fn montana_subtracts_5660_for_each_filer_65_or_older_in_2025_and_5500_in_2024() {
    // 2025, single, born 1950, pay 50,000: the federal deductions are 15,750 + 2,000 (age) + 6,000 (the deduction for
    // seniors) = 23,750; 50,000 - 23,750 = 26,250 less 5,660 = 20,590 taxed at 4.7% (under 21,100): 967.73, 968 to the dollar.
    let book = lone("us/mt", "single", "1950-06-15", "", "", "2025-02-01 checking <- acme 50_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["mt-aged-subtraction", "mt-taxable-income", "mt-income-tax"]), ["5660.00", "20590.00", "968.00"]);
    // 2024: 14,600 + 1,950 = 16,550; 50,000 - 16,550 = 33,450 less 5,500 = 27,950: 4.7% of 20,500 (963.50) and 5.9% of
    // 7,450 (439.55): 1,403.05, 1,403.
    let book = lone("us/mt", "single", "1950-06-15", "", "", "2024-02-01 checking <- acme 50_000 USD #wages\n");
    assert_eq!(tallies(&book, 2024, &["mt-aged-subtraction", "mt-taxable-income", "mt-income-tax"]), ["5500.00", "27950.00", "1403.00"]);
    // Joint, 2025, both born 1950, pay 80,000: 31,500 + 2 * 1,600 = 34,700 and 12,000 for the seniors: 46,700;
    // 80,000 - 46,700 = 33,300 less 11,320 = 21,980 at 4.7% (under 42,200): 1,033.06, 1,033.
    let book = pair("us/mt", "1950-03-04", "1950-08-09", "", "", "2025-02-01 joint-checking <- acme 80_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["mt-aged-subtraction", "mt-taxable-income", "mt-income-tax"]), ["11320.00", "21980.00", "1033.00"]);
    // One of two is 65: half the subtraction, and the 6,000 of seniors once: 31,500 + 1,600 = 33,100 + 6,000 = 39,100;
    // 80,000 - 39,100 = 40,900 less 5,660 = 35,240 at 4.7%: 1,656.28, 1,656.
    let book = pair("us/mt", "1950-03-04", "1990-08-09", "", "", "2025-02-01 joint-checking <- acme 80_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["mt-aged-subtraction", "mt-taxable-income", "mt-income-tax"]), ["5660.00", "35240.00", "1656.00"]);
}

#[test]
fn montana_adds_back_the_state_income_tax_the_itemized_deduction_took_as_far_as_it_is_over_the_standard_one() {
    // 2025, single, pay 100,000: state income tax 9,000 (paid to `mt-dor`), property tax 3,000, gifts 20,000: Schedule A has
    // 12,000 of taxes (the cap is 40,000) and 20,000: 32,000. The state income tax is 12,000 - 3,000 = 9,000, and the
    // itemized deduction is 16,250 over the standard 15,750: the 9,000 is added back (Worksheet B).
    // 100,000 - 32,000 + 9,000 = 77,000: 4.7% of 21,100 (991.70) and 5.9% of 55,900 (3,298.10): 4,289.80, 4,290.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-06-01 mt-dor <- checking 9_000 USD\n2025-06-02 clinic <- checking 3_000 USD #property-tax\n2025-06-03 clinic <- checking 20_000 USD #charity\n";
    let book = lone("us/mt", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["mt-additions", "mt-taxable-income", "mt-income-tax"]), ["9000.00", "77000.00", "4290.00"]);
    // Gifts of 8,000 instead (and no property tax): 17,000 itemized, 1,250 over the standard deduction, so only 1,250 comes back:
    // 100,000 - 17,000 + 1,250 = 84,250: 991.70 + 5.9% of 63,150 (3,725.85) = 4,717.55, 4,718.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-06-01 mt-dor <- checking 9_000 USD\n2025-06-03 clinic <- checking 8_000 USD #charity\n";
    let book = lone("us/mt", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["mt-additions", "mt-taxable-income", "mt-income-tax"]), ["1250.00", "84250.00", "4718.00"]);
    // The general sales tax in place of the income tax (more of it, 6,000 against 5,000) adds nothing back. A purchase of 66,000
    // at the shop, whose prices hold 10%, holds 66,000 - 66,000 / 1.1 = 6,000 of sales tax.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-06-01 mt-dor <- checking 5_000 USD\n2025-06-02 shop <- checking 66_000 USD #household\n2025-06-03 clinic <- checking 20_000 USD #charity\n";
    let book = lone("us/mt", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["sales-taxes", "mt-additions"]), ["6000.00", "none"]);
    // 2024: the cap was 10,000. Taxes 9,000 + 3,000 = 12,000 are cut to 10,000; the state income tax part is
    // 10,000 - 3,000 = 7,000; itemized 10,000 + 20,000 = 30,000, 15,400 over the standard 14,600: 7,000 comes back.
    // 100,000 - 30,000 + 7,000 = 77,000: 4.7% of 20,500 (963.50) and 5.9% of 56,500 (3,333.50): 4,297.00.
    let journal = "2024-02-01 checking <- acme 100_000 USD #wages\n2024-06-01 mt-dor <- checking 9_000 USD\n2024-06-02 clinic <- checking 3_000 USD #property-tax\n2024-06-03 clinic <- checking 20_000 USD #charity\n";
    let book = lone("us/mt", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2024, &["mt-additions", "mt-taxable-income", "mt-income-tax"]), ["7000.00", "77000.00", "4297.00"]);
}

#[test]
fn montana_does_not_allow_the_business_income_deduction() {
    // Pay 100,000 and a studio paid 40,000 (Schedule C net profit 40,000): self-employment earnings 40,000 x 92.35% =
    // 36,940, tax 12.4% (4,580.56) and 2.9% (1,071.26) = 5,651.82, half of it 2,825.91 off income: AGI 100,000 + 40,000 -
    // 2,825.91 = 137,174.09. The deduction for qualified business income is a fifth of the 37,174.09 of income
    // (7,434.82; a fifth of the taxable income before it, 121,424.09, is more): the federal taxable income is 121,424.09
    // - 7,434.82 = 113,989.27. Montana's is 137,174 - 15,750 = 121,424 (AGI to the dollar): 991.70 + 5.9% of 100,324
    // (5,919.116) = 6,910.816, 6,911.
    let root = format!("base USD\nuse std\nuse us\nuse us/mt\nuse us/business\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/mt\n  checking : deposit\n\n{PARTIES}purpose design : business-income\nentity studio : sole-proprietorship\n  owner me\nentity client1 : client\n  purpose design\n");
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-01 checking <- client1 40_000 USD #design\n";
    let book = inline(&[("book.ax", &root), ("journal.ax", journal)]);
    assert_eq!(tallies(&book, 2025, &["agi", "qbi-deduction", "taxable-income", "mt-taxable-income", "mt-income-tax"]), ["137174.09", "7434.82", "113989.27", "121424.00", "6911.00"]);
}

#[test]
fn montana_subtracts_refunds_treasury_interest_and_deposits_to_a_529_plan_of_any_state_up_to_the_limit() {
    // 2025, single, pay 50,000, treasury interest 2,000, a state refund of 1,500 the federal return taxed, a deposit of
    // 5,000 to a 529 plan (the limit is 4,500). The refund is income because 2024 itemized: pay 50,000, state income tax
    // 3,000, property tax 4,000 and gifts 10,000 are 7,000 + 10,000 = 17,000 against the standard 14,600, a benefit of 2,400
    // (the taxes are under the cap, 1,500 of them was refunded). AGI 53,500; 53,500 - 15,750 = 37,750; less 1,500 + 2,000 +
    // 4,500 = 8,000: 29,750: 991.70 + 5.9% of 8,650 (510.35) = 1,502.05, 1,502.
    let journal = "2024-02-01 checking <- acme 50_000 USD #wages\n2024-06-01 mt-dor <- checking 3_000 USD\n2024-06-02 clinic <- checking 4_000 USD #property-tax\n2024-06-03 clinic <- checking 10_000 USD #charity\n2025-02-01 checking <- acme 50_000 USD #wages\n2025-03-01 checking <- acme 2_000 USD #treasury-interest\n2025-03-02 checking <- mt-dor 1_500 USD\n2025-04-01 college <- checking 5_000 USD\n";
    let book = lone("us/mt", "single", "1988-04-12", "", SOLO, journal);
    assert_eq!(tallies(&book, 2025, &["taxable-state-refunds", "agi", "mt-subtractions", "mt-taxable-income", "mt-income-tax"]), ["1500.00", "53500.00", "8000.00", "29750.00", "1502.00"]);    // Joint: the limit is 9,000, so the deposit of 5,000 comes off whole; pay 120,000: 120,000 - 31,500 - 5,000 =
    // 83,500: 4.7% of 42,200 (1,983.40) and 5.9% of 41,300 (2,436.70): 4,420.10, 4,420.
    let places = "  college : 529-plan\n    owner family\n";
    let book = pair("us/mt", "1988-02-10", "1987-06-21", "", &format!("  chase2 : deposit\n{places}"), "2025-02-01 joint-checking <- acme 120_000 USD #wages\n2025-04-01 college <- joint-checking 5_000 USD\n");
    assert_eq!(tallies(&book, 2025, &["mt-subtractions", "mt-taxable-income", "mt-income-tax"]), ["5000.00", "83500.00", "4420.00"]);
    // 2024: 3,000 for a single filer: 50,000 - 14,600 - 3,000 = 32,400: 963.50 + 5.9% of 11,900 (702.10) = 1,665.60, 1,666.
    let journal = "2024-02-01 checking <- acme 50_000 USD #wages\n2024-04-01 college <- checking 5_000 USD\n";
    let book = lone("us/mt", "single", "1988-04-12", "", SOLO, journal);
    assert_eq!(tallies(&book, 2024, &["mt-subtractions", "mt-taxable-income", "mt-income-tax"]), ["3000.00", "32400.00", "1666.00"]);
    // A refund the year before's return did not need (the standard deduction was taken) is no income, so Montana subtracts
    // nothing for it: 2024 with the same 3,000 of tax and 4,000 of property tax but no gifts: 7,000 itemized, under 14,600.
    let journal = "2024-02-01 checking <- acme 50_000 USD #wages\n2024-06-01 mt-dor <- checking 3_000 USD\n2024-06-02 clinic <- checking 4_000 USD #property-tax\n2025-02-01 checking <- acme 50_000 USD #wages\n2025-03-02 checking <- mt-dor 1_500 USD\n";
    let book = lone("us/mt", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["state-tax-refunds", "taxable-state-refunds", "mt-subtractions", "mt-taxable-income"]), ["1500.00", "none", "none", "34250.00"]);
}

#[test]
fn montanas_elderly_credit_is_the_property_tax_and_a_share_of_the_rent_less_the_net_household_income() {
    // 2025, born 1955, pay 20,000, rent 9,000, no property tax. Gross income 20,000 (under 35,000: all of the credit).
    // 20,000 - 12,600 = 7,400, at 3.5% (7,000 and over): 259 of net household income. Rent 15% = 1,350;
    // 1,350 - 259 = 1,091 (under 1,150). The federal return has no tax and neither has Montana: -1,091 is owed.
    let journal = "2025-02-01 checking <- acme 20_000 USD #wages\n2025-05-01 owner1 <- checking 9_000 USD #rent\n";
    let book = lone("us/mt", "single", "1955-03-03", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["mt-rent", "mt-elderly-credit", "mt-income-tax"]), ["9000.00", "1091.00", "none"]);
    assert_eq!(owed(&book, 2025, "mt-income-tax"), "-1091.00");
    // Pay 32,000 and 6,000 of interest that is exempt: gross income 38,000, a share of 30% (37,501 to 40,000);
    // 38,000 - 12,600 = 25,400 at 5%: 1,270. Property tax 600 and 15% of the rent 1,350: 1,950 - 1,270 = 680, times 30%: 204.
    let journal = "2025-02-01 checking <- acme 32_000 USD #wages\n2025-03-01 checking <- acme 6_000 USD #exempt-interest\n2025-05-01 owner1 <- checking 9_000 USD #rent\n2025-06-01 clinic <- checking 600 USD #property-tax\n";
    let book = lone("us/mt", "single", "1955-03-03", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["tax-exempt-interest", "mt-elderly-credit"]), ["6000.00", "204.00"]);
    // Social Security counts in the gross income less the part of it the federal return taxed: pay 10,000 and 12,000 of
    // benefits (half of them 6,000 and the 10,000 make 16,000 of income, under the base 25,000: none taxed): gross income
    // 10,000 + 12,000 = 22,000; 22,000 - 12,600 = 9,400 at 4.2% (9,000 and over): 394.80, 395 to the dollar. Rent 1,350 less
    // 395 = 955, all of it (under 35,000).
    let journal = "2025-02-01 checking <- acme 10_000 USD #wages\n2025-03-01 checking <- social-security-administration 12_000 USD\n2025-05-01 owner1 <- checking 9_000 USD #rent\n";
    let book = lone("us/mt", "single", "1955-03-03", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["social-security-benefits", "taxable-social-security", "mt-elderly-credit"]), ["12000.00", "none", "955.00"]);
    // The credit is at most 1,150: rent 24,000 (3,600) and pay 5,000 (no net household income): 1,150.
    let journal = "2025-02-01 checking <- acme 5_000 USD #wages\n2025-05-01 owner1 <- checking 24_000 USD #rent\n";
    let book = lone("us/mt", "single", "1955-03-03", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["mt-elderly-credit"]), ["1150.00"]);
    // 45,000 of gross income: none. Under 62: none. One of two spouses 62 is enough on a joint return.
    let journal = "2025-02-01 checking <- acme 45_000 USD #wages\n2025-05-01 owner1 <- checking 9_000 USD #rent\n";
    let book = lone("us/mt", "single", "1955-03-03", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["mt-elderly-credit"]), ["none"]);
    let journal = "2025-02-01 checking <- acme 20_000 USD #wages\n2025-05-01 owner1 <- checking 9_000 USD #rent\n";
    let book = lone("us/mt", "single", "1970-03-03", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["mt-elderly-credit"]), ["none"]);
    // Joint, one born 1960 (65 in 2025: 62 since 2022), pay 20,000 and rent 9,000: the same 1,091.
    let book = pair("us/mt", "1960-03-04", "1990-08-09", "", "", "2025-02-01 joint-checking <- acme 20_000 USD #wages\n2025-05-01 owner1 <- joint-checking 9_000 USD #rent\n");
    assert_eq!(tallies(&book, 2025, &["mt-elderly-credit"]), ["1091.00"]);
    // Born 1964-01-01 is 62 on 2026-01-01, so not by the end of 2025 (the form says "reached age 62 by December 31, 2025
    // "); born 1963-12-31 is.
    let journal = "2025-02-01 checking <- acme 20_000 USD #wages\n2025-05-01 owner1 <- checking 9_000 USD #rent\n";
    let late = lone("us/mt", "single", "1964-01-01", "", "", journal);
    assert_eq!(tallies(&late, 2025, &["mt-elderly-credit"]), ["none"]);
    let early = lone("us/mt", "single", "1963-12-31", "", "", journal);
    assert_eq!(tallies(&early, 2025, &["mt-elderly-credit"]), ["1091.00"]);
}

// ─── Idaho ──────────────────────────────────────────────────────────────────

const IDEAL: &str = "  college : id-529-plan\n";

#[test]
fn idaho_subtracts_what_the_book_knows_and_takes_the_larger_of_its_standard_and_its_itemized_deduction() {
    // 2025, single, born 1950: pay 60,000, treasury interest 2,000, a deposit of 7,000 to an IDeal account (the limit
    // is 6,000), state income tax 9,000, property tax 3,000, gifts 20,000. AGI 62,000, less 2,000 + 6,000 = 54,000.
    // Federal Schedule A: 12,000 + 20,000 = 32,000. Idaho takes off the 9,000 of income tax (12,000 less the property
    // tax): 23,000, over the standard deduction of 15,750 + 2,000 = 17,750. 54,000 - 23,000 = 31,000, and the
    // deduction for seniors of 6,000 (line 18): 25,000. (25,000 - 4,811) at 5.3% = 1,070.017, 1,070 to the dollar.
    let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-03-01 checking <- acme 2_000 USD #treasury-interest\n2025-04-01 college <- checking 7_000 USD\n2025-06-01 id-tax-commission <- checking 9_000 USD\n2025-06-02 clinic <- checking 3_000 USD #property-tax\n2025-06-03 clinic <- checking 20_000 USD #charity\n";
    let book = lone("us/id", "single", "1950-06-15", "", IDEAL, journal);
    assert_eq!(tallies(&book, 2025, &["id-subtractions", "id-itemized-deductions", "id-taxable-income", "id-income-tax"]), ["8000.00", "23000.00", "25000.00", "1070.00"]);
    // The standard deduction alone (nothing itemized): 60,000 - 17,750 = 42,250, less the 6,000 of seniors: 36,250.
    // (36,250 - 4,811) at 5.3% = 31,439 x 5.3% = 1,666.267, 1,666.
    let book = lone("us/id", "single", "1950-06-15", "", "", "2025-02-01 checking <- acme 60_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["id-subtractions", "id-taxable-income", "id-income-tax"]), ["none", "36250.00", "1666.00"]);
    // Itemized for the federal return (19,000, over 15,750) but not for Idaho: the 9,000 of state income tax comes off
    // 19,000 to 10,000, under the standard deduction, so Idaho takes 15,750: 60,000 - 15,750 = 44,250;
    // (44,250 - 4,811) at 5.3% = 2,090.267, 2,090. Born 1988.
    let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-06-01 id-tax-commission <- checking 9_000 USD\n2025-06-03 clinic <- checking 10_000 USD #charity\n";
    let book = lone("us/id", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["itemized", "id-itemized-deductions", "id-taxable-income", "id-income-tax"]), ["19000.00", "10000.00", "44250.00", "2090.00"]);
    // 2024: the cap was 10,000, so state income tax 9,000 and property tax 3,000 are cut to 10,000 and the part
    // for income tax is 10,000 - 3,000 = 7,000. With gifts of 20,000 the Schedule A is 30,000, Idaho's 23,000.
    // 60,000 - 23,000 = 37,000 less nothing else (born 1988, no seniors in 2024): (37,000 - 4,673) at 5.695% =
    // 32,327 x 5.695% = 1,841.02265, 1,841.
    let journal = "2024-02-01 checking <- acme 60_000 USD #wages\n2024-06-01 id-tax-commission <- checking 9_000 USD\n2024-06-02 clinic <- checking 3_000 USD #property-tax\n2024-06-03 clinic <- checking 20_000 USD #charity\n";
    let book = lone("us/id", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2024, &["id-itemized-deductions", "id-taxable-income", "id-income-tax"]), ["23000.00", "37000.00", "1841.00"]);
}

#[test]
fn idaho_subtracts_social_security_and_a_refund_and_the_ideal_limit_doubles_on_a_joint_return() {
    // 2025, single, born 1950: pay 30,000, Social Security 20,000, a state refund of 1,200 (2024 itemized: state income
    // tax 4,000, property tax 6,000 and gifts 10,000 are 10,000 of taxes, at the cap, and 20,000 against the standard
    // 14,600 + 1,950 = 16,550: a benefit of 3,450, so the whole refund is income). Total income 31,200; the worksheet of
    // IRC §86: 31,200 + half the benefits 10,000 = 41,200, 16,200 over the base of 25,000, of which 9,000 are in the first
    // tier (50%, 4,500, and half the benefits is 10,000) and 7,200 in the second (85%, 6,120): 10,620 taxable. AGI 41,820,
    // less 1,200 + 10,620 = 11,820 is 30,000. Standard 17,750; seniors 6,000 (phase-out starts at 75,000):
    // 30,000 - 17,750 = 12,250 - 6,000 = 6,250; (6,250 - 4,811) at 5.3% = 76.267, 76.
    let journal = "2024-02-01 checking <- acme 30_000 USD #wages\n2024-06-01 id-tax-commission <- checking 4_000 USD\n2024-06-02 clinic <- checking 6_000 USD #property-tax\n2024-06-03 clinic <- checking 10_000 USD #charity\n2025-02-01 checking <- acme 30_000 USD #wages\n2025-03-01 checking <- social-security-administration 20_000 USD\n2025-03-02 checking <- id-tax-commission 1_200 USD\n";
    let book = lone("us/id", "single", "1950-06-15", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["taxable-state-refunds", "taxable-social-security", "agi", "id-subtractions", "id-taxable-income", "id-income-tax"]), ["1200.00", "10620.00", "41820.00", "11820.00", "6250.00", "76.00"]);
    // Joint: a deposit of 11,000 to an IDeal account of the household counts to 12,000; pay 100,000:
    // 100,000 - 11,000 = 89,000 - 31,500 = 57,500; (57,500 - 9,622) at 5.3% = 2,537.534, 2,538.
    let places = "  college : id-529-plan\n    owner family\n";
    let book = pair("us/id", "1988-02-10", "1987-06-21", "", &format!("  chase2 : deposit\n{places}"), "2025-02-01 joint-checking <- acme 100_000 USD #wages\n2025-04-01 college <- joint-checking 11_000 USD\n");
    assert_eq!(tallies(&book, 2025, &["id-subtractions", "id-taxable-income", "id-income-tax"]), ["11000.00", "57500.00", "2538.00"]);
    // A 529 plan of another state is not deducted by Idaho: the same deposit to a `529-plan`.
    let places = "  college : 529-plan\n    owner family\n";
    let book = pair("us/id", "1988-02-10", "1987-06-21", "", &format!("  chase2 : deposit\n{places}"), "2025-02-01 joint-checking <- acme 100_000 USD #wages\n2025-04-01 college <- joint-checking 11_000 USD\n");
    assert_eq!(tallies(&book, 2025, &["id-subtractions"]), ["none"]);
}

#[test]
fn idahos_food_credit_is_for_each_person_on_the_return_and_2024_gave_more_for_age() {
    // 2025: 155 each for the filer; for a joint return with two children, four persons: 620.
    let book = lone("us/id", "single", "1988-04-12", "", "", "2025-02-01 checking <- acme 30_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["id-food-credit"]), ["155.00"]);
    let book = pair_with("us/id", "1988-02-10", "1987-06-21", "", "", 2, "2025-02-01 joint-checking <- acme 30_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["id-food-credit"]), ["620.00"]);
    // 2024: 120 each, and 20 more for each of the filer and the spouse who is 65 or older. The household: one
    // born 1950, one born 1990, one child: 3 persons, 360 + 20 = 380. Alone, born 1950: 140.
    let book = pair_with("us/id", "1950-03-04", "1990-08-09", "", "", 1, "2024-02-01 joint-checking <- acme 30_000 USD #wages\n");
    assert_eq!(tallies(&book, 2024, &["id-food-credit"]), ["380.00"]);
    let book = lone("us/id", "single", "1950-06-15", "", "", "2024-02-01 checking <- acme 30_000 USD #wages\n");
    assert_eq!(tallies(&book, 2024, &["id-food-credit"]), ["140.00"]);
    // The credit is refundable: pay of 3,000, no tax, and 155 comes back.
    let book = lone("us/id", "single", "1988-04-12", "", "", "2025-02-01 checking <- acme 3_000 USD #wages\n");
    assert_eq!(owed(&book, 2025, "id-income-tax"), "-155.00");
}

// ─── Hawaii ─────────────────────────────────────────────────────────────────

#[test]
fn hawaiis_disability_exemption_is_7000_in_place_of_the_regular_one_and_the_additions_for_age_and_dependents() {
    // 2025, single, blind (and 65): 50,000 - 4,400 - 7,000 = 38,600. The Tax Table pays the schedule at the middle of the
    // step of 50 USD, 38,625: 134.40 + 153.60 + 264.00 + 307.20 on the first 24,000, 816.00 on 12,000 at 6.8% and 189.00 on
    // 2,625 at 7.2%: 1,864.20, 1,864.
    let book = lone("us/hi", "single", "1950-06-15", "  blind true\n", "", "2025-02-01 checking <- acme 50_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["hi-exemptions", "hi-taxable-income", "hi-income-tax"]), ["7000.00", "38600.00", "1864.00"]);
    // `disabled` does the same as `blind`.
    let book = lone("us/hi", "single", "1988-04-12", "  disabled true\n", "", "2025-02-01 checking <- acme 50_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["hi-exemptions", "hi-taxable-income"]), ["7000.00", "38600.00"]);
    // The instructions' amounts for a taxpayer and spouse: 8,144 (spouse not disabled, under 65), 9,288 (spouse 65 or
    // over), 14,000 (both disabled). A dependent adds nothing when the disability exemption is claimed.
    // Joint, 80,000 and 9,288: 61,912, the step of 61,900 to 61,950, the schedule at 61,925: 268.80 + 307.20 + 528.00 +
    // 614.40 on the first 48,000 and 6.8% of 13,925 (946.90) = 2,665.30, 2,665.
    let journal = "2025-02-01 joint-checking <- acme 80_000 USD #wages\n";
    let book = pair("us/hi", "1988-02-10", "1990-08-09", "  disabled true\n", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-exemptions", "hi-taxable-income"]), ["8144.00", "63056.00"]);
    let book = pair("us/hi", "1950-03-04", "1990-08-09", "  disabled true\n", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-exemptions", "hi-taxable-income", "hi-income-tax"]), ["9288.00", "61912.00", "2665.00"]);
    let book = pair_with("us/hi", "1950-03-04", "1990-08-09", "  disabled true\n", "", 1, journal);
    assert_eq!(tallies(&book, 2025, &["hi-exemptions"]), ["9288.00"], "the child adds nothing");
    // Blind does as disabled does, for the one who is 65 as for the other. Both disabled (the first is blind, the second
    // disabled): 14,000.
    let book = pair("us/hi", "1950-03-04", "1990-08-09", "  blind true\n", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-exemptions"]), ["9288.00"]);
    let book = pair("us/hi", "1950-03-04", "1990-08-09", "  disabled true\n", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-exemptions"]), ["9288.00"]);
    let both = format!("base USD\nuse std\nuse us\nuse us/hi\n\nentity family : household\n  filing joint\n  lives us/hi\nentity me : person\n  born 1950-03-04\n  blind true\n  member family\nentity jordan : person\n  born 1990-08-09\n  disabled true\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n{PARTIES}");
    let book = inline(&[("book.ax", &both), ("journal.ax", journal)]);
    assert_eq!(tallies(&book, 2025, &["hi-exemptions", "hi-taxable-income"]), ["14000.00", "57200.00"]);
}

#[test]
fn hawaii_itemizes_by_the_rules_of_2017_and_cuts_the_deduction_over_166800() {
    // 2025, single, pay 120,000: medical 12,000 (over 7.5% of 120,000 = 9,000: 3,000), property tax 5,000, home
    // interest 10,000, gifts 3,000, and a state income tax of 8,000 (paid to `hi-dotax`) that is not allowed (federal AGI is
    // over 100,000). The deduction is 3,000 + 18,000 = 21,000 (no cut: under 166,800). 120,000 - 21,000 - 1,144 = 97,856.
    // The Tax Table pays the schedule at 97,875: 2,539.20 on the first 48,000 and 7.6% of 49,875 = 3,790.50: 6,329.70, 6,330.
    let journal = "2025-02-01 checking <- acme 120_000 USD #wages\n2025-06-01 clinic <- checking 12_000 USD #medical\n2025-06-02 clinic <- checking 5_000 USD #property-tax\n2025-06-03 clinic <- checking 10_000 USD #interest of house\n2025-06-04 clinic <- checking 3_000 USD #charity\n2025-06-05 hi-dotax <- checking 8_000 USD\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-itemized-deductions", "hi-deduction", "hi-taxable-income", "hi-income-tax"]), ["21000.00", "21000.00", "97856.00", "6330.00"]);
    // Pay 200,000, medical 20,000 (5,000 over 15,000): 5,000 + 18,000; cut by the smaller of 80% of 18,000 (14,400) and 3% of
    // 33,200 over 166,800 (996): 22,004. 200,000 - 22,004 - 1,144 = 176,852. Tax: 2,539.20 + 77,000 at 7.6% (5,852.00) +
    // 50,000 at 7.9% (3,950.00) + 1,852 at 8.25% (152.79) = 12,493.99, 12,494.
    let journal = "2025-02-01 checking <- acme 200_000 USD #wages\n2025-06-01 clinic <- checking 20_000 USD #medical\n2025-06-02 clinic <- checking 5_000 USD #property-tax\n2025-06-03 clinic <- checking 10_000 USD #interest of house\n2025-06-04 clinic <- checking 3_000 USD #charity\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-itemized-deductions", "hi-taxable-income", "hi-income-tax"]), ["22004.00", "176852.00", "12494.00"]);
    // Pay 60,000, state income tax 3,000 and sales tax 4,000 (the larger is deducted), property tax 2,000: 6,000, over the
    // standard 4,400. 60,000 - 6,000 - 1,144 = 52,856. The sales tax is in a purchase of 44,000 at the shop (10% in the
    // price: 44,000 - 44,000 / 1.1 = 4,000).
    let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-06-01 hi-dotax <- checking 3_000 USD\n2025-06-02 shop <- checking 44_000 USD #household\n2025-06-03 clinic <- checking 2_000 USD #property-tax\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["sales-taxes", "hi-itemized-deductions", "hi-taxable-income"]), ["4000.00", "6000.00", "52856.00"]);
    // Only 2,000 of gifts: the standard deduction of 4,400 is the larger.
    let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-06-03 clinic <- checking 2_000 USD #charity\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-itemized-deductions", "hi-deduction", "hi-taxable-income"]), ["2000.00", "4400.00", "54456.00"]);
    // Separate returns are cut over 83,400: pay 100,000, gifts 40,000 and property tax 4,000: the cut is the smaller of
    // 80% of 44,000 (35,200) and 3% of 16,600 (498): 43,502.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-06-02 clinic <- checking 4_000 USD #property-tax\n2025-06-03 clinic <- checking 40_000 USD #charity\n";
    let book = lone("us/hi", "separate", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-itemized-deductions"]), ["43502.00"]);
}

#[test]
fn hawaii_subtracts_social_security_treasury_interest_and_the_part_of_a_refund_that_gave_it_no_benefit() {
    // 2025, pay 20,000, Social Security 10,000, treasury interest 1,000: total income 21,000; the worksheet of IRC §86:
    // 21,000 + half the benefits 5,000 = 26,000, 1,000 over the base of 25,000, in the first tier: 50% of it, 500, is taxed.
    // AGI 21,500, Hawaii subtracts 500 + 1,000 = 1,500 (it is 20,000 as before). 20,000 - 4,400 - 1,144 = 14,456.
    let journal = "2025-02-01 checking <- acme 20_000 USD #wages\n2025-03-01 checking <- social-security-administration 10_000 USD\n2025-03-02 checking <- acme 1_000 USD #treasury-interest\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["taxable-social-security", "agi", "hi-subtractions", "hi-taxable-income"]), ["500.00", "21500.00", "1500.00", "14456.00"]);
    // A refund of 1,500 in 2026 of tax paid for 2025. Pay 28,000, medical 9,000 (over 7.5%: 9,000 - 2,100 = 6,900), state
    // income tax 3,000, property tax 2,000 and gifts 6,000: the federal itemized deductions are 6,900 + 5,000 + 6,000 =
    // 17,900, 2,150 over the standard 15,750, so the whole refund is income (and the 5,000 of taxes are under the cap).
    // Hawaii's are the same, 3,000 of income tax being allowed under 100,000 of income: 17,900, 13,500 over its standard
    // 4,400, more than the refund: it is all taxed and nothing is subtracted.
    let journal = "2025-02-01 checking <- acme 28_000 USD #wages\n2025-06-01 clinic <- checking 9_000 USD #medical\n2025-06-02 hi-dotax <- checking 3_000 USD\n2025-06-03 clinic <- checking 2_000 USD #property-tax\n2025-06-04 clinic <- checking 6_000 USD #charity\n2026-02-01 checking <- acme 28_000 USD #wages\n2026-03-02 checking <- hi-dotax 1_500 USD\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["itemized", "hi-itemized-benefit"]), ["17900.00", "13500.00"]);
    assert_eq!(tallies(&book, 2026, &["taxable-state-refunds", "hi-subtractions"]), ["1500.00", "none"]);
    // Income over 100,000 allows no state income tax in Hawaii. Pay 120,000, income tax 12,050, property tax 1,200 and
    // gifts 4,000: 13,250 of taxes and 4,000 are 17,250 federally, 1,500 over the standard deduction, so the refund of
    // 1,500 is income; Hawaii's deduction is 1,200 + 4,000 = 5,200 only, 800 over its 4,400: only that much of the
    // refund is taxed and 700 is subtracted.
    let journal = "2025-02-01 checking <- acme 120_000 USD #wages\n2025-06-01 hi-dotax <- checking 12_050 USD\n2025-06-02 clinic <- checking 1_200 USD #property-tax\n2025-06-03 clinic <- checking 4_000 USD #charity\n2026-02-01 checking <- acme 120_000 USD #wages\n2026-03-02 checking <- hi-dotax 1_500 USD\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["itemized", "hi-itemized-benefit"]), ["17250.00", "800.00"]);
    assert_eq!(tallies(&book, 2026, &["taxable-state-refunds", "hi-subtractions"]), ["1500.00", "700.00"]);
    // Hawaii's standard deduction in 2025 (its itemized deductions are the property tax 2,000 and gifts 2,000, under 4,400)
    // while the federal return itemized (income tax 14,000, property tax 2,000 and gifts 2,000: 18,000, 2,250 over the
    // standard deduction): the refund is income federally and Hawaii's year gave it no benefit, so all 1,500 is subtracted.
    let journal = "2025-02-01 checking <- acme 120_000 USD #wages\n2025-06-01 hi-dotax <- checking 14_000 USD\n2025-06-02 clinic <- checking 2_000 USD #property-tax\n2025-06-03 clinic <- checking 2_000 USD #charity\n2026-02-01 checking <- acme 120_000 USD #wages\n2026-03-02 checking <- hi-dotax 1_500 USD\n";
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["itemized", "hi-itemized-benefit"]), ["18000.00", "none"]);
    assert_eq!(tallies(&book, 2026, &["taxable-state-refunds", "hi-subtractions"]), ["1500.00", "1500.00"]);
}

#[test]
fn hawaii_taxes_a_net_capital_gain_at_725_percent_when_that_is_less() {
    let root = "  fidelity : brokerage\n\ncommodity VTI : fund\n  precision 4\n";
    // 2025, single, pay 80,000 and a long-term gain of 100,000 (1,000 shares bought at 100 and sold at 200): AGI 180,000,
    // 180,000 - 4,400 - 1,144 = 174,456. The tax on 74,456 is that of the table at 74,475 (2,539.20 on 48,000 and 7.6% of
    // 26,475 = 2,012.10), 4,551.30, 4,551; and 7.25% of 100,000 is 7,250: 11,801; on the schedule 174,456 pays 2,539.20 +
    // 5,852.00 + 7.9% of 49,456 (3,907.02) = 12,298.22, 12,298.
    let journal = "2022-03-01 checking -> fidelity 1_000 VTI @ 100 USD\n2025-02-01 checking <- acme 80_000 USD #wages\n2025-06-02 fidelity 1_000 VTI -> checking @ 200 USD\n";
    let book = lone("us/hi", "single", "1988-04-12", "", root, journal);
    assert_eq!(tallies(&book, 2025, &["net-long-term-gains", "hi-taxable-income", "hi-income-tax"]), ["100000.00", "174456.00", "11801.00"]);
    // A gain of 20,000 on pay of 30,000: AGI 50,000, taxable 50,000 - 4,400 - 1,144 = 44,456; the base is 44,456 - 20,000 =
    // 24,456 (over the 24,000 of a single filer). The table at 24,475: 859.20 + 6.8% of 475 (32.30) = 891.50, 892, and 7.25%
    // of 20,000 = 1,450: 2,342. On the schedule: the table at 44,475 pays 859.20 on the first 24,000 + 816.00 on 12,000 +
    // 7.2% of 8,475 (610.20) = 2,285.40, 2,285, which is less, so it is the tax.
    let journal = "2022-03-01 checking -> fidelity 1_000 VTI @ 100 USD\n2025-02-01 checking <- acme 30_000 USD #wages\n2025-06-02 fidelity 1_000 VTI -> checking @ 120 USD\n";
    let book = lone("us/hi", "single", "1988-04-12", "", root, journal);
    assert_eq!(tallies(&book, 2025, &["net-long-term-gains", "hi-taxable-income", "hi-income-tax"]), ["20000.00", "44456.00", "2285.00"]);
}

#[test]
fn hawaiis_refundable_credits_are_by_exemption_and_by_income() {
    // Food/excise credit, 2025, single, by federal AGI: 14,000 pays 220, 15,000 pays 200, 24,999 pays 170,
    // 29,999 pays 140, 39,999 pays 110, 40,000 pays nothing.
    for (wages, credit) in [("14_000", "220.00"), ("15_000", "200.00"), ("24_999", "170.00"), ("29_999", "140.00"), ("39_999", "110.00"), ("40_000", "none")] {
        let book = lone("us/hi", "single", "1988-04-12", "", "", &format!("2025-02-01 checking <- acme {wages} USD #wages\n"));
        assert_eq!(tallies(&book, 2025, &["hi-food-credit"]), [credit], "pay {wages}");
    }
    // Joint, two children: four persons. 45,000: 90 each; 55,000: 70 each; 60,000: none. 2024's table is the same.
    for (year, wages, credit) in [(2025, "45_000", "360.00"), (2025, "55_000", "280.00"), (2025, "60_000", "none"), (2024, "55_000", "280.00")] {
        let book = pair_with("us/hi", "1988-02-10", "1987-06-21", "", "", 2, &format!("{year}-02-01 joint-checking <- acme {wages} USD #wages\n"));
        assert_eq!(tallies(&book, year, &["hi-food-credit"]), [credit], "{year} pay {wages}");
    }
    // Other statuses than single go to 60,000: head of household with a child at 50,000 (two persons at 70).
    let book = lone_with("us/hi", "head-of-household", "1988-04-12", "", "", 1, "2025-02-01 checking <- acme 50_000 USD #wages\n");
    assert_eq!(tallies(&book, 2025, &["hi-food-credit"]), ["140.00"]);
    // Renters: 50 USD for each qualified exemption, with the one for age 65, on Hawaii income under 30,000 and rent over 1,000.
    // Pay 20,000, rent 6,000, born 1950: 100.
    let journal = "2025-02-01 checking <- acme 20_000 USD #wages\n2025-05-01 owner1 <- checking 6_000 USD #rent\n";
    let book = lone("us/hi", "single", "1950-06-15", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-rent", "hi-renter-credit"]), ["6000.00", "100.00"]);
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(tallies(&book, 2025, &["hi-renter-credit"]), ["50.00"]);
    // Rent of 1,000 is not more than 1,000; income of 30,000 is not under 30,000. A joint return with a child: 3 * 50.
    let book = lone("us/hi", "single", "1988-04-12", "", "", "2025-02-01 checking <- acme 20_000 USD #wages\n2025-05-01 owner1 <- checking 1_000 USD #rent\n");
    assert_eq!(tallies(&book, 2025, &["hi-renter-credit"]), ["none"]);
    let book = lone("us/hi", "single", "1988-04-12", "", "", "2025-02-01 checking <- acme 30_000 USD #wages\n2025-05-01 owner1 <- checking 6_000 USD #rent\n");
    assert_eq!(tallies(&book, 2025, &["hi-renter-credit"]), ["none"]);
    let book = pair_with("us/hi", "1988-02-10", "1987-06-21", "", "", 1, "2025-02-01 joint-checking <- acme 20_000 USD #wages\n2025-05-01 owner1 <- joint-checking 6_000 USD #rent\n");
    assert_eq!(tallies(&book, 2025, &["hi-renter-credit"]), ["150.00"]);
    // Both credits are refundable. Pay 20,000, rent 6,000, born 1988: 20,000 - 4,400 - 1,144 = 14,456, taxed by the table at
    // 14,475: 134.40 + 153.60 + 75 at 5.5% (4.125) = 292.125, 292; the food/excise credit is 170 (20,000 is "20,000 and over
    // but under 25,000") and the renters' credit 50: 292 - 220 = 72.
    let book = lone("us/hi", "single", "1988-04-12", "", "", journal);
    assert_eq!(owed(&book, 2025, "hi-income-tax"), "72.00");
    // With no tax at all they are paid out: pay 3,000 is under the deductions, and 220 + 50 = 270 comes back, with the
    // earned income credit, which is refundable too: the federal credit of a filer with no child on 3,000 is the table row
    // 3,000 to 3,050's middle, 3,025 x 7.65% = 231.4 -> 231, and Hawaii's 40% of it is 92.4 -> 92: 270 + 92 = 362.
    let book = lone("us/hi", "single", "1988-04-12", "", "", "2025-02-01 checking <- acme 3_000 USD #wages\n2025-05-01 owner1 <- checking 6_000 USD #rent\n");
    assert_eq!(owed(&book, 2025, "hi-income-tax"), "-362.00");
}
