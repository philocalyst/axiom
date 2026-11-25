//! What Oregon, Utah and Washington add to the returns the other tests work: the subtractions and additions of the
//! forms, the itemized deductions, the credits, each worked by hand from the figures the systems cite. The tallies of
//! `us` that the laws read are counted from the real flows: Treasury interest `#treasury-interest`, Social Security
//! paid by `social-security-administration` (taxed in part by the worksheet of IRC §86), the refund of a state tax paid
//! back by the state's authority (income only as far as itemizing saved tax the year before, so the book figures the
//! year before with an itemized return), the parts of Schedule A (`#medical`, `#charity`, `#property-tax`, interest
//! `#interest of` a house, the state income tax as a payment to an authority, the sales tax in the price at a store);
//! the federal tax is worked beside, from the figures `us` cites (Rev. Proc. 2024-40 for 2025, Rev. Proc. 2023-34 for
//! 2024, Rev. Proc. 2025-32 for 2026).


use axiom_model::Book;
use axiom_laws::Outcome;
use axiom_testkit::*;

/// A traditional pension account of 50,000 USD, the source of the distributions.
const PENSION: &str = "kind pension : tax-deferred\n  basis zero\n\nopening 2024-01-01\n  retirement 50_000 USD\n\n";

/// The parties of every book besides the resident's employer and bank: a clinic (it takes bills, gifts and property tax
/// alike, the purpose says which), another state's tax authority, a house for the interest `of` it, and a store whose
/// prices hold a sales tax of 20%.
const PARTIES: &str = "entity acme : employer\nentity bank : bank\nentity clinic : org\nentity ca-ftb : government\n  purpose state-tax\nasset house : home\nkind local : store\n  sales-tax 20%\nentity shop : local\n";

/// A resident of `state`: `lines` more under her (`blind true`, an account), `born`, `filing`, and the `journal`.
fn single(state: &str, filing: &str, born: &str, lines: &str, journal: &str) -> Book {
    let root = format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n\n{PENSION}entity me : person\n  born {born}\n  filing {filing}\n{lines}  lives us/{state}\n  checking : deposit\n  retirement : pension\n{PARTIES}"
    );
    inline(&[("book.ax", &root), ("journal.ax", journal)])
}

/// The household of two, joint: the first born `first`, the second born `second` (and blind if `blind`), with a pension
/// account and a plan account (`college`) of the state's kind that are the family's.
fn pair(state: &str, first: &str, second: &str, blind: bool, journal: &str) -> Book {
    let blind = if blind { "  blind true\n" } else { "" };
    let plan = if state == "wa" { String::new() } else { format!("  college : {state}-529-plan\n    owner family\n    beneficiary me\n") };
    let root = format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n\n{PENSION}entity family : household\n  filing joint\n  lives us/{state}\nentity me : person\n  born {first}\n  member family\nentity jordan : person\n  born {second}\n{blind}  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n  retirement : pension\n    owner family\n{plan}{PARTIES}"
    );
    inline(&[("book.ax", &root), ("journal.ax", journal)])
}

/// The tallies of the year, as text, in the order asked, and the outcome (for what is owed).
#[track_caller]
fn tallies(book: &Book, year: i32, names: &[&str]) -> (Vec<String>, Outcome) {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    (names.iter().map(|name| tally(book, &outcome, year, name)).collect(), outcome)
}

#[track_caller]
fn expect(book: &Book, year: i32, wanted: &[(&str, &str)]) {
    let names: Vec<&str> = wanted.iter().map(|(n, _)| *n).collect();
    let (got, _) = tallies(book, year, &names);
    let wanted: Vec<&str> = wanted.iter().map(|(_, v)| *v).collect();
    assert_eq!(got, wanted, "{names:?}");
}

// ─── Oregon ─────────────────────────────────────────────────────────────────

/// Pay of `wages` on `year`-02-01 with `withheld` sent to Oregon, then the extra `more`.
fn pay(year: i32, wages: &str, withheld: &str, more: &str) -> String {
    if withheld == "0" {
        return format!("{year}-02-01 checking <- acme {wages} USD #wages\n{more}");
    }
    format!("{year}-02-01 me <- acme {wages} USD\n  -> or-dor {withheld} USD\n  -> checking ...\n{more}")
}

#[test]
fn oregon_subtracts_treasury_interest_social_security_and_the_oregon_refund() {
    // 2025 single: 40,000 pay, 1,000 Treasury interest, 10,000 of Social Security, 500 refund of Oregon tax. The refund is
    // income because 2024 itemized: pay 40,000, 800 withheld by Oregon, property tax 4,000 and gifts 12,000 are 4,800 of
    // taxes (under the cap) and 12,000, 16,800 against the standard 14,600: a benefit of 2,200, more than the refund.
    // Total income 40,000 + 1,000 + 500 = 41,500. Social Security (IRC §86): 41,500 + half the benefits 5,000 = 46,500, 21,500
    // over the base of 25,000: 9,000 in the first tier (50%: 4,500, as half the benefits is 5,000) and 12,500 in the second
    // (85%: 10,625), 15,125, but not over 85% of the benefits: 8,500 taxable. AGI 50,000.
    // Federal: 50,000 - 15,750 = 34,250; 10% of 11,925 = 1,192.50, 12% of 22,325 = 2,679: 3,871.50 (under the 8,500 limit).
    // Oregon: 50,000 - 3,871.50 - (1,000 + 8,500 + 500) - 2,835 = 33,293.50, taxed by the Tax Table at 33,250: 4.75% of
    // 4,400 = 209; 6.75% of 6,700 = 452.25, 452; 8.75% of 22,150 = 1,938.125, 1,938: 2,599; less 256: 2,343.
    // The kicker is 9.863% of the 2024 tax before credits: 2024 federal 40,000 - 16,800 = 23,200 taxed 1,160 + 12% of
    // 11,600 (1,392) = 2,552; Oregon 40,000 - 2,552 - 16,000 (the Oregon itemized deductions: 4,000 of property tax and
    // 12,000 of gifts, the 800 is Oregon's own) = 21,448, at 21,450: 204 + 435 + 936 = 1,575; times 9.863% = 155.34.
    // Owed: 2,343 less the 800 withheld and the kicker: 1,387.66.
    let prior = pay(2024, "40_000", "800", "2024-06-02 clinic <- checking 4_000 USD #property-tax\n2024-06-03 clinic <- checking 12_000 USD #charity\n");
    let more = "2025-06-30 checking <- bank 1_000 USD #treasury-interest\n2025-07-01 checking <- social-security-administration 10_000 USD\n2025-08-01 checking <- or-dor 500 USD\n";
    let book = single("or", "single", "1988-04-12", "", &format!("{prior}{}", pay(2025, "40_000", "800", more)));
    expect(&book, 2025, &[("taxable-state-refunds", "500.00"), ("taxable-social-security", "8500.00"), ("agi", "50000.00"), ("or-us-interest-subtraction", "1000.00"), ("or-social-security-subtraction", "8500.00"), ("or-refund-subtraction", "500.00"), ("or-taxable-income", "33293.50"), ("or-tax-before-credits", "2599.00"), ("or-income-tax", "2343.00"), ("or-kicker", "155.34")]);
    let (_, outcome) = tallies(&book, 2025, &[]);
    assert_eq!(outcome.owing(2025, "or-income-tax"), Some(usd(&book, "1387.66")), "2,343 less the 800 withheld and the kicker 155.34");
    // 2024 (the refund of 2024 would need the return of 2023): 40,000 pay, 1,000 Treasury interest, 10,000 of Social
    // Security: 41,000 + 5,000 = 46,000, 21,000 over the base: 4,500 + 85% of 12,000 = 14,700, held to 8,500. AGI 49,500.
    // The federal standard deduction is 14,600: 34,900 taxed 1,160 + 12% of 23,300 (2,796) = 3,956.
    // Oregon: 49,500 - 3,956 - (1,000 + 8,500) - 2,745 = 33,299, at 33,250; 4.75% of 4,300 = 204.25, 204; 6.75% of 6,450 =
    // 435.375, 435; 8.75% of 22,500 = 1,968.75, 1,969: 2,608; less 249: 2,359.
    let more = "2024-06-30 checking <- bank 1_000 USD #treasury-interest\n2024-07-01 checking <- social-security-administration 10_000 USD\n";
    let book = single("or", "single", "1988-04-12", "", &pay(2024, "40_000", "800", more));
    expect(&book, 2024, &[("taxable-social-security", "8500.00"), ("or-refund-subtraction", "none"), ("or-taxable-income", "33299.00"), ("or-tax-before-credits", "2608.00"), ("or-income-tax", "2359.00")]);
}

#[test]
fn oregon_itemizes_when_its_schedule_is_more_than_the_standard_deduction() {
    // 2025 single, 80,000 pay with 5,000 withheld by Oregon. Medical 9,000 less 7.5% of 80,000 (6,000) = 3,000. State income
    // taxes counted 8,000 (the 5,000 to Oregon and 3,000 to another state, `ca-ftb`) less the Oregon 5,000 = 3,000; property
    // tax 4,000: 7,000 under the 40,000 cap. Mortgage interest 6,000, gifts 2,000: 3,000 + 7,000 + 6,000 + 2,000 = 18,000.
    // Federal: itemized 3,000 + 12,000 (8,000 + 4,000 of state and local taxes) + 6,000 + 2,000 = 23,000; 80,000 - 23,000 =
    // 57,000 taxed 1,192.50 + 12% of 36,550 (4,386) + 22% of 8,525 (1,875.50) = 7,454, under the 8,500 limit.
    // Oregon: 80,000 - 7,454 - 18,000 = 54,546 (over 50,000: the chart, not the table).
    // Tax: 209 + 452 + 8.75% of 43,446 (3,801.525, 3,802) = 4,463; less 256 = 4,207; less the 5,000 withheld: -793.
    let more = "2025-03-01 clinic <- checking 9_000 USD #medical\n2025-03-02 ca-ftb <- checking 3_000 USD\n2025-03-03 clinic <- checking 4_000 USD #property-tax\n2025-03-04 clinic <- checking 6_000 USD #interest of house\n2025-03-05 clinic <- checking 2_000 USD #charity\n";
    let book = single("or", "single", "1988-04-12", "", &pay(2025, "80_000", "5_000", more));
    expect(&book, 2025, &[("medical-expenses", "3000.00"), ("state-income-taxes", "8000.00"), ("or-itemized-deductions", "18000.00"), ("or-standard-deduction", "2835.00"), ("or-deduction", "18000.00"), ("income-tax", "7454.00"), ("or-taxable-income", "54546.00"), ("or-income-tax", "4207.00")]);
    let (_, outcome) = tallies(&book, 2025, &[]);
    assert_eq!(outcome.owing(2025, "or-income-tax"), Some(usd(&book, "-793.00")));
    // Property tax of 45,000 instead: the taxes are 3,000 + 45,000 held to 40,000; 3,000 + 40,000 + 6,000 + 2,000 = 51,000.
    let more = more.replace("4_000 USD #property-tax", "45_000 USD #property-tax");
    let book = single("or", "single", "1988-04-12", "", &pay(2025, "80_000", "5_000", &more));
    expect(&book, 2025, &[("or-itemized-deductions", "51000.00")]);
    // The cap of 2024 is 10,000 (and the limit of the federal tax subtraction 8,250): 3,000 + 10,000 + 6,000 + 2,000 = 21,000.
    let book = single("or", "single", "1988-04-12", "", &pay(2024, "80_000", "5_000", &more.replace("2025-", "2024-")));
    expect(&book, 2024, &[("or-itemized-deductions", "21000.00")]);
    // On a separate return the cap is half: 20,000 in 2025: 3,000 + 20,000 + 6,000 + 2,000 = 31,000.
    let book = single("or", "separate", "1988-04-12", "", &pay(2025, "80_000", "5_000", &more));
    expect(&book, 2025, &[("or-itemized-deductions", "31000.00")]);
}

#[test]
fn oregon_takes_the_standard_deduction_with_its_age_and_blind_amounts_unless_the_schedule_is_more() {
    // 2025 single born 1950, 30,000 pay, gifts of 500: itemized 500 against 2,835 + 1,200 (age) = 4,035.
    let book = single("or", "single", "1950-06-15", "", &pay(2025, "30_000", "0", "2025-03-05 clinic <- checking 500 USD #charity\n"));
    expect(&book, 2025, &[("or-itemized-deductions", "500.00"), ("or-standard-deduction", "4035.00"), ("or-deduction", "4035.00")]);
    // Gifts of 6,000 instead: itemized 6,000 is more, and the 1,200 is no part of it.
    let book = single("or", "single", "1950-06-15", "", &pay(2025, "30_000", "0", "2025-03-05 clinic <- checking 6_000 USD #charity\n"));
    expect(&book, 2025, &[("or-standard-deduction", "4035.00"), ("or-deduction", "6000.00")]);
}

#[test]
fn oregons_special_medical_subtraction_is_for_a_filer_66_and_by_the_income_tier() {
    // 2025 single born 1958, 30,000 pay, 2,000 of medical expenses (under the 7.5% of 30,000 the federal return deducts
    // nothing, so the standard deduction is taken): the tier from 25,000 to 50,000 USD is 1,400, and the 2,000 is more.
    let more = "2025-03-01 clinic <- checking 2_000 USD #medical\n";
    let book = single("or", "single", "1958-05-05", "", &pay(2025, "30_000", "0", more));
    expect(&book, 2025, &[("or-medical-subtraction", "1400.00")]);
    // 1,000 of expenses is under the tier: 1,000. Under 25,000 USD of income the tier is 1,800: 20,000 pay and 1,500 of expenses.
    let book = single("or", "single", "1958-05-05", "", &pay(2025, "30_000", "0", "2025-03-01 clinic <- checking 1_000 USD #medical\n"));
    expect(&book, 2025, &[("or-medical-subtraction", "1000.00")]);
    let book = single("or", "single", "1958-05-05", "", &pay(2025, "20_000", "0", "2025-03-01 clinic <- checking 1_500 USD #medical\n"));
    expect(&book, 2025, &[("or-medical-subtraction", "1500.00")]);
    // Born 1960-01-01 turns 66 on 2026-01-01, so is 66 at the end of 2025; born 1960-01-02 is not.
    let book = single("or", "single", "1960-01-01", "", &pay(2025, "30_000", "0", more));
    expect(&book, 2025, &[("or-medical-subtraction", "1400.00")]);
    let book = single("or", "single", "1960-01-02", "", &pay(2025, "30_000", "0", more));
    expect(&book, 2025, &[("or-medical-subtraction", "none")]);
    // A single filer over 100,000 USD of income has none; 100,000 itself has 1,000 (the tier is "to 100,001").
    let book = single("or", "single", "1958-05-05", "", &pay(2025, "100_000", "0", more));
    expect(&book, 2025, &[("or-medical-subtraction", "1000.00")]);
    let book = single("or", "single", "1958-05-05", "", &pay(2025, "100_001", "0", more));
    expect(&book, 2025, &[("or-medical-subtraction", "none")]);
    // A joint household, the first born 1958 and the second 1990, 45,000 pay, 3,000 of expenses split between them: 1,500
    // for the one old enough, under the 1,800 of the tier below 50,000 USD.
    let book = pair("or", "1958-03-04", "1990-02-02", false, "2025-02-01 joint-checking <- acme 45_000 USD #wages\n2025-03-01 clinic <- joint-checking 3_000 USD #medical\n");
    expect(&book, 2025, &[("or-medical-subtraction", "1500.00")]);
    // An itemizer, single, 80,000 pay and the Schedule A of the test above (9,000 of medical expenses, 6,000 under the
    // floor of 7.5%, and 15,000 of mortgage interest): the 6,000 not deducted, up to the 1,000 of the tier from 50,000 to
    // 100,000 USD. Itemized 3,000 + 15,000 = 18,000, over the standard deduction 2,835 + 1,200 (the age of a filer 65 or older).
    let more = "2025-03-01 clinic <- checking 9_000 USD #medical\n2025-03-04 clinic <- checking 15_000 USD #interest of house\n";
    let book = single("or", "single", "1958-05-05", "", &pay(2025, "80_000", "0", more));
    expect(&book, 2025, &[("or-itemized-deductions", "18000.00"), ("or-medical-subtraction", "1000.00")]);
    // 2024 has the same tiers.
    let book = single("or", "single", "1957-05-05", "", &pay(2024, "30_000", "0", "2024-03-01 clinic <- checking 2_000 USD #medical\n"));
    expect(&book, 2024, &[("or-medical-subtraction", "1400.00")]);
}

#[test]
fn oregon_gives_an_exemption_credit_for_each_severe_disability_under_100000() {
    // 2025 single and blind, 50,000 pay: the regular credit of 256 and the severe disability credit of 256.
    let book = single("or", "single", "1988-04-12", "  blind true\n", &pay(2025, "50_000", "0", ""));
    expect(&book, 2025, &[("or-exemption-credit", "512.00")]);
    // Disabled and not blind: the same.
    let book = single("or", "single", "1988-04-12", "  disabled true\n", &pay(2025, "50_000", "0", ""));
    expect(&book, 2025, &[("or-exemption-credit", "512.00")]);
    // 110,000 USD: no credit at all for a single filer (the limit is 100,000 USD).
    let book = single("or", "single", "1988-04-12", "  blind true\n", &pay(2025, "110_000", "0", ""));
    expect(&book, 2025, &[("or-exemption-credit", "none")]);
    // A joint household, the second blind, 90,000 USD: two regular credits and one severe disability credit: 768. At 150,000
    // USD the regular credits stay (the limit is 200,000) and the severe disability credit goes: 512.
    let pay_joint = |wages: &str| format!("2025-02-01 joint-checking <- acme {wages} USD #wages\n");
    let book = pair("or", "1958-03-04", "1990-02-02", false, &pay_joint("90_000"));
    expect(&book, 2025, &[("or-exemption-credit", "512.00")]);
    let blind = pair("or", "1958-03-04", "1990-02-02", true, &pay_joint("90_000"));
    expect(&blind, 2025, &[("or-exemption-credit", "768.00")]);
    let blind = pair("or", "1958-03-04", "1990-02-02", true, &pay_joint("150_000"));
    expect(&blind, 2025, &[("or-exemption-credit", "512.00")]);
}

#[test]
fn oregons_retirement_income_credit_is_9_percent_of_the_pension_the_social_security_and_income_leave_room_for() {
    // 2025 single born 1962-06-01 (62 by the end of 2025), 10,000 pay and 6,000 withdrawn from the pension: AGI 16,000.
    // Household income 16,000; room = 7,500 - 0 - (16,000 - 15,000) = 6,500; the pension 6,000 is less: 9% = 540.
    // Federal: 16,000 - 15,750 = 250 taxed 25. Oregon: 16,000 - 25 - 2,835 = 13,140, at 13,150 in the Tax Table: 209 + 452
    // + 8.75% of 2,050 (179.375, 179) = 840; less the exemption credit 256 and the retirement credit 540: 44.
    let more = "2025-03-01 checking <- retirement 6_000 USD\n";
    let book = single("or", "single", "1962-06-01", "", &pay(2025, "10_000", "0", more));
    expect(&book, 2025, &[("distributions", "6000.00"), ("or-retirement-credit", "540.00"), ("or-income-tax", "44.00")]);
    // A pension of 10,000 and 6,000 of pay: the room, 6,500, is the limit: 585.
    let more = "2025-03-01 checking <- retirement 10_000 USD\n";
    let book = single("or", "single", "1962-06-01", "", &pay(2025, "6_000", "0", more));
    expect(&book, 2025, &[("or-retirement-credit", "585.00")]);
    // 61 at the end of the year (born 1964-01-02): none.
    let book = single("or", "single", "1964-01-02", "", &pay(2025, "6_000", "0", more));
    expect(&book, 2025, &[("or-retirement-credit", "none")]);
    // Social Security of 3,000 takes 3,000 from the room. Pay 5,000, pension 10,000, benefits 3,000: the income of the
    // worksheet of IRC §86 is 15,000 + half the benefits 1,500 = 16,500, under the base of 25,000: none of it is taxed, so
    // AGI and household income are 15,000; room = 7,500 - 3,000 - 0 = 4,500 (the household income is not over 15,000): 405.
    let more = "2025-03-01 checking <- retirement 10_000 USD\n2025-07-01 checking <- social-security-administration 3_000 USD\n";
    let book = single("or", "single", "1960-04-12", "", &pay(2025, "5_000", "0", more));
    expect(&book, 2025, &[("social-security-benefits", "3000.00"), ("taxable-social-security", "none"), ("or-retirement-credit", "405.00")]);
    // Household income over the base of 15,000 takes dollar for dollar: pay 20,000 and a pension of 10,000: AGI 30,000;
    // room = 7,500 - 15,000 < 0: none. A joint return has 15,000 and 30,000: the household of 1958 and 1990 with 28,000
    // of pay and 10,000 of pension: AGI 38,000, 8,000 over the base of 30,000; room = 15,000 - 0 - 8,000 = 7,000; the
    // pension 10,000 is more: 9% of 7,000 = 630.
    let book = single("or", "single", "1962-06-01", "", &pay(2025, "20_000", "0", "2025-03-01 checking <- retirement 10_000 USD\n"));
    expect(&book, 2025, &[("or-retirement-credit", "none")]);
    let book = pair("or", "1958-03-04", "1990-02-02", false, "2025-02-01 joint-checking <- acme 28_000 USD #wages\n2025-03-01 joint-checking <- retirement 10_000 USD\n");
    expect(&book, 2025, &[("or-retirement-credit", "630.00")]);
}

#[test]
fn oregons_savings_plan_credit_and_the_kicker_are_paid_like_a_withholding() {
    // 2024 single, 50,000 pay: federal 14,600 deduction, 35,400 taxed 1,160 + 2,856 = 4,016; Oregon 50,000 - 4,016 - 2,745
    // = 43,239, at 43,250 in the Tax Table: 204 + 435 + 8.75% of 32,500 (2,843.75, 2,844) = 3,483 before credits. 2025: the
    // same pay; federal 34,250 taxed 1,192.50 + 12% of 22,325 (2,679) = 3,871.50; Oregon 50,000 - 3,871.50 - 2,835 =
    // 43,293.50, at 43,250: 209 + 452 + 8.75% of 32,150 (2,813.125, 2,813) = 3,474 before credits; less 256: 3,218. A kicker of
    // 9.863% of the 3,483 of 2024: 343.53. The contribution of 1,000 to the plan at 50,000 USD of income earns half,
    // 500, and the limit of 180 is less. 3,218 less 3,000 withheld, 180 and 343.53: -305.53.
    let journal = format!("{}{}\n2025-03-01 college <- checking 1_000 USD\n", pay(2024, "50_000", "3_000", ""), pay(2025, "50_000", "3_000", ""));
    let book = single("or", "single", "1988-04-12", "  college : or-529-plan\n    beneficiary me\n", &journal);
    expect(&book, 2024, &[("or-tax-before-credits", "3483.00"), ("or-kicker", "none"), ("or-529-credit", "none")]);
    expect(&book, 2025, &[("or-tax-before-credits", "3474.00"), ("or-kicker", "343.53"), ("or-529-contributions", "1000.00"), ("or-529-credit", "180.00"), ("or-income-tax", "3218.00")]);
    let (_, outcome) = tallies(&book, 2025, &[]);
    assert_eq!(outcome.owing(2025, "or-income-tax"), Some(usd(&book, "-305.53")));
    // At 25,000 USD of income the share is all of it: a contribution of 100 earns 100. On a joint return the limit is 360.
    let book = single("or", "single", "1988-04-12", "  college : or-529-plan\n    beneficiary me\n", &format!("{}2025-03-01 college <- checking 100 USD\n", pay(2025, "25_000", "0", "")));
    expect(&book, 2025, &[("or-529-credit", "100.00")]);
    let book = pair("or", "1958-03-04", "1990-02-02", false, "2025-02-01 joint-checking <- acme 40_000 USD #wages\n2025-03-01 college <- joint-checking 1_000 USD\n");
    expect(&book, 2025, &[("or-529-credit", "360.00")]);
}

// ─── Utah ───────────────────────────────────────────────────────────────────

fn utah(filing: &str, born: &str, lines: &str, journal: &str) -> Book {
    single("ut", filing, born, lines, journal)
}

/// The pay of `year` with 800 sent to Utah, 1,000 of Treasury interest, and a refund of 500 of Utah tax if `refund`.
fn pay_ut(year: i32, refund: bool) -> String {
    let refund = if refund { format!("{year}-08-01 checking <- ut-tax-commission 500 USD\n") } else { String::new() };
    format!("{year}-02-01 me <- acme 40_000 USD\n  -> ut-tax-commission 800 USD\n  -> checking ...\n{year}-06-30 checking <- bank 1_000 USD #treasury-interest\n{refund}")
}

/// A year that itemized, so that the refund of the next is income: the 800 withheld and 4,000 of property tax are 4,800 of
/// taxes, and gifts of `gifts` USD.
fn itemized(year: i32, gifts: &str) -> String {
    format!("{year}-02-01 me <- acme 40_000 USD\n  -> ut-tax-commission 800 USD\n  -> checking ...\n{year}-06-02 clinic <- checking 4_000 USD #property-tax\n{year}-06-03 clinic <- checking {gifts} USD #charity\n")
}

#[test]
fn utah_subtracts_the_state_refund_and_treasury_interest_before_the_flat_tax_and_the_taxpayer_credit() {
    // 2025 single, 40,000 pay, 1,000 Treasury interest, 500 refund: AGI 41,500, Utah taxable income 40,000, tax 4.5% = 1,800.
    // The refund is income because 2024 itemized (4,800 of taxes and 12,000 of gifts, 16,800 against 14,600: a benefit of
    // 2,200); 2025 takes the standard deduction (the 800 withheld and the refund are 1,300 of taxes).
    // Federal deduction 15,750: credit 6% = 945 less 1.3% of (40,000 - 18,213) = 283.23, 283: 662. Tax 1,138.
    let book = utah("single", "1988-04-12", "", &format!("{}{}", itemized(2024, "12_000"), pay_ut(2025, true)));
    expect(&book, 2025, &[("taxable-state-refunds", "500.00"), ("agi", "41500.00"), ("ut-refund-subtraction", "500.00"), ("ut-us-interest-subtraction", "1000.00"), ("ut-taxable-income", "40000.00"), ("ut-taxpayer-credit", "662.00"), ("ut-income-tax", "1138.00")]);
    let (_, outcome) = tallies(&book, 2025, &[]);
    assert_eq!(outcome.owing(2025, "ut-income-tax"), Some(usd(&book, "338.00")));
    // 2024 (the refund of 2024 would need the return of 2023): tax 4.55% of 40,000 = 1,820; deduction 14,600: 876 less 1.3% of
    // (40,000 - 17,652) = 290.52, 291: 585; tax 1,235.
    let book = utah("single", "1988-04-12", "", &pay_ut(2024, false));
    expect(&book, 2024, &[("ut-refund-subtraction", "none"), ("ut-us-interest-subtraction", "1000.00"), ("ut-taxable-income", "40000.00"), ("ut-taxpayer-credit", "585.00"), ("ut-income-tax", "1235.00")]);
    // 2026: refund of tax of 2025, which itemized (gifts of 13,000: 17,800 against 15,750); tax 4.45% = 1,780; deduction
    // 16,100: 966 less 1.3% of (40,000 - 18,696) = 276.95, 277: 689; tax 1,091.
    let book = utah("single", "1988-04-12", "", &format!("{}{}", itemized(2025, "13_000"), pay_ut(2026, true)));
    expect(&book, 2026, &[("taxable-state-refunds", "500.00"), ("ut-refund-subtraction", "500.00"), ("ut-taxable-income", "40000.00"), ("ut-taxpayer-credit", "689.00"), ("ut-income-tax", "1091.00")]);
}

#[test]
fn utahs_credit_is_figured_on_the_federal_deduction_less_the_state_income_tax_the_itemized_deduction_holds() {
    // 2025 single, 100,000 pay: state income taxes 8,000, property taxes 6,000 (14,000 under the cap), mortgage interest
    // 10,000 and gifts 3,000: itemized 27,000, more than 15,750. Line 14 is 14,000 - 6,000 = 8,000: the credit is
    // 6% of 19,000 = 1,140 less 1.3% of (100,000 - 18,213) = 1,063.23, 1,063: 77. Tax 4,500 - 77 = 4,423.
    let items = "2025-03-01 ut-tax-commission <- checking 8_000 USD\n2025-03-03 clinic <- checking 6_000 USD #property-tax\n2025-03-04 clinic <- checking 10_000 USD #interest of house\n2025-03-05 clinic <- checking 3_000 USD #charity\n";
    let book = utah("single", "1988-04-12", "", &format!("2025-02-01 checking <- acme 100_000 USD #wages\n{items}"));
    expect(&book, 2025, &[("itemized", "27000.00"), ("ut-federal-deduction", "27000.00"), ("ut-state-income-tax-included", "8000.00"), ("ut-taxpayer-credit", "77.00"), ("ut-income-tax", "4423.00")]);
    // A cap that binds: state income taxes 38,000 and property taxes 6,000 are 44,000, held to 40,000 in the itemized
    // deduction (53,000 with the rest), and line 14 is 40,000 - 6,000 = 34,000: the credit is the same 77.
    let items = items.replace("8_000 USD\n", "38_000 USD\n");
    let book = utah("single", "1988-04-12", "", &format!("2025-02-01 checking <- acme 100_000 USD #wages\n{items}"));
    expect(&book, 2025, &[("itemized", "53000.00"), ("ut-state-income-tax-included", "34000.00"), ("ut-taxpayer-credit", "77.00")]);
    // Sales tax of 9,000 deducted in place of the 8,000 of income taxes (the larger is the return's choice; it is in a
    // purchase of 54,000 at the shop, whose prices hold 20%: 54,000 - 54,000 / 1.2 = 9,000): line 14 is blank. Itemized
    // 9,000 + 6,000 + 10,000 + 3,000 = 28,000, the credit 6% of 28,000 = 1,680 less 1,063: 617; tax 4,500 - 617 = 3,883.
    let items = "2025-03-01 ut-tax-commission <- checking 8_000 USD\n2025-03-02 shop <- checking 54_000 USD #household\n2025-03-03 clinic <- checking 6_000 USD #property-tax\n2025-03-04 clinic <- checking 10_000 USD #interest of house\n2025-03-05 clinic <- checking 3_000 USD #charity\n";
    let book = utah("single", "1988-04-12", "", &format!("2025-02-01 checking <- acme 100_000 USD #wages\n{items}"));
    expect(&book, 2025, &[("sales-taxes", "9000.00"), ("itemized", "28000.00"), ("ut-state-income-tax-included", "none"), ("ut-taxpayer-credit", "617.00"), ("ut-income-tax", "3883.00")]);
    // The standard deduction with the additional amount for a filer 65 or older, and not the senior deduction: 15,750 + 2,000.
    let book = utah("single", "1950-03-04", "", "2025-02-01 checking <- acme 40_000 USD #wages\n");
    expect(&book, 2025, &[("ut-federal-deduction", "17750.00")]);
}

#[test]
fn utah_gives_the_larger_of_the_social_security_credit_and_the_retirement_credit() {
    // 2025 single born 1950: 30,000 pay and 20,000 of Social Security. The worksheet of IRC §86: 30,000 + half the benefits
    // 10,000 = 40,000, 15,000 over the base of 25,000: 9,000 in the first tier (4,500) and 6,000 in the second (85%: 5,100),
    // 9,600 taxable. AGI 39,600, taxable 39,600, tax 4.5% = 1,782.
    // Deduction 15,750 + 2,000 = 17,750: 1,065 less 1.3% of 21,387 (278.03, 278) = 787. Social Security: 4.5% of 9,600 =
    // 432, with no reduction under the 54,000 base; the retirement credit 450 - 2.5% of (39,600 - 25,000) = 85. 432 is the
    // larger: 1,782 - 787 - 432 = 563.
    let book = utah("single", "1950-03-04", "", "2025-02-01 checking <- acme 30_000 USD #wages\n2025-07-01 checking <- social-security-administration 20_000 USD\n");
    expect(&book, 2025, &[("taxable-social-security", "9600.00"), ("ut-benefit-credit", "432.00"), ("ut-taxpayer-credit", "787.00"), ("ut-income-tax", "563.00")]);
    // 30,000 pay and no benefits: the retirement credit 450 - 2.5% of 5,000 = 325; tax 1,350 - 912 = 438; 113.
    let book = utah("single", "1950-03-04", "", "2025-02-01 checking <- acme 30_000 USD #wages\n");
    expect(&book, 2025, &[("ut-benefit-credit", "325.00"), ("ut-income-tax", "113.00")]);
    // Born 1953 has no retirement credit, and no benefits no Social Security credit.
    let book = utah("single", "1953-03-04", "", "2025-02-01 checking <- acme 30_000 USD #wages\n");
    expect(&book, 2025, &[("ut-benefit-credit", "none")]);
    // Social Security 10,000 and pay 50,000: 50,000 + 5,000 = 55,000, 30,000 over the base: 4,500 + 85% of 21,000 = 22,350,
    // held to 85% of the benefits, 8,500 taxable; AGI 58,500, modified income 58,500; 4.5% of 8,500 = 382.50 less 2.5% of
    // 4,500 = 112.50: 270; the retirement credit 450 - 2.5% of 33,500 is less than nothing.
    let book = utah("single", "1950-03-04", "", "2025-02-01 checking <- acme 50_000 USD #wages\n2025-07-01 checking <- social-security-administration 10_000 USD\n");
    expect(&book, 2025, &[("taxable-social-security", "8500.00"), ("ut-benefit-credit", "270.00")]);
    // Tax-exempt interest adds to the modified income: 5,000 more takes 125 more from the credit: 145 (the benefits taxed
    // are 8,500 still, held to 85%).
    let book = utah("single", "1950-03-04", "", "2025-02-01 checking <- acme 50_000 USD #wages\n2025-07-01 checking <- social-security-administration 10_000 USD\n2025-07-02 checking <- bank 5_000 USD #exempt-interest\n");
    expect(&book, 2025, &[("tax-exempt-interest", "5000.00"), ("ut-benefit-credit", "145.00")]);
    // 2024: the Social Security credit is 4.55% and its base for a single filer 45,000: 20,000 of benefits and 40,000 of pay:
    // 40,000 + 10,000 = 50,000, 25,000 over the base: 4,500 + 85% of 16,000 = 18,100, held to 17,000; AGI 57,000;
    // 773.50 - 2.5% of 12,000 (300) = 473.50; the retirement credit 450 - 2.5% of 32,000 is nothing.
    let book = utah("single", "1950-03-04", "", "2024-02-01 checking <- acme 40_000 USD #wages\n2024-07-01 checking <- social-security-administration 20_000 USD\n");
    expect(&book, 2024, &[("taxable-social-security", "17000.00"), ("ut-benefit-credit", "473.50")]);
    // A joint household, both born by 1952 (1950 and 1951; the second is made by the line): 60,000 of pay, no benefits: the
    // retirement credit 900 - 2.5% of (60,000 - 32,000) = 200. Deduction 31,500 + 2 x 1,600 = 34,700: 2,082 less 1.3% of
    // (60,000 - 36,426) = 306.46, 306: 1,776; tax 2,700 - 1,776 - 200 = 724.
    let book = pair("ut", "1950-03-04", "1951-05-05", false, "2025-02-01 joint-checking <- acme 60_000 USD #wages\n");
    expect(&book, 2025, &[("ut-benefit-credit", "200.00"), ("ut-income-tax", "724.00")]);
}

#[test]
fn utahs_my529_credit_is_the_rate_on_the_contributions_up_to_the_limit_of_the_status() {
    let account = "  college : ut-529-plan\n    beneficiary me\n";
    // 2026 single: 3,000 contributed, the limit 2,560: 4.45% = 113.92.
    let book = utah("single", "1988-04-12", account, "2026-02-01 checking <- acme 40_000 USD #wages\n2026-03-01 college <- checking 3_000 USD\n");
    expect(&book, 2026, &[("ut-529-contributions", "3000.00"), ("ut-529-credit", "113.92")]);
    // 2025 joint: 6,000 contributed, the limit 4,980: 4.5% = 224.10. 2024 single: 2,410 at 4.55% = 109.66.
    let book = pair("ut", "1980-03-04", "1990-02-02", false, "2025-02-01 joint-checking <- acme 80_000 USD #wages\n2025-03-01 college <- joint-checking 6_000 USD\n");
    expect(&book, 2025, &[("ut-529-credit", "224.10")]);
    let book = utah("single", "1988-04-12", account, "2024-02-01 checking <- acme 40_000 USD #wages\n2024-03-01 college <- checking 2_410 USD\n");
    expect(&book, 2024, &[("ut-529-credit", "109.66")]);
    // Under the limit: 1,000 at 4.5% (2025) = 45, taken from the tax after the taxpayer credit: 1,138 - 45 = 1,093 with 40,000 pay.
    let book = utah("single", "1988-04-12", account, "2025-02-01 checking <- acme 40_000 USD #wages\n2025-03-01 college <- checking 1_000 USD\n");
    expect(&book, 2025, &[("ut-529-credit", "45.00"), ("ut-income-tax", "1093.00")]);
}

// ─── Washington ─────────────────────────────────────────────────────────────

/// A Washington resident who sold 1,000 shares bought in 2022 at 100 USD on `sold` at `sell` USD, and gave `gift` USD to charity.
fn washington(sold: &str, sell: &str, gift: &str) -> (Book, Outcome) {
    let root = "base USD\nuse std\nuse us\nuse us/wa\n\ncommodity VTI : fund\n  precision 4\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/wa\n  checking : deposit\n  fidelity : brokerage\nentity clinic : org\n";
    let journal = format!("2022-03-01 checking -> fidelity 1_000 VTI @ 100 USD\n{sold} fidelity 1_000 VTI -> checking @ {sell} USD\n{sold} clinic <- checking {gift} USD #charity\n");
    let book = inline(&[("book.ax", root), ("journal.ax", &journal)]);
    let year: i32 = sold[..4].parse().unwrap();
    let (_, outcome) = run(&book, &format!("{}-12-31", year + 1));
    (book, outcome)
}

#[test]
fn washington_deducts_charitable_gifts_over_the_threshold_up_to_the_limit() {
    // 2025: a gain of 600,000 (1,000 shares bought at 100 and sold at 700, which is also the adjusted gross income); gifts
    // of 300,000 are 22,000 over the threshold of 278,000 (the limit is 111,000): the taxable gains 600,000 - 278,000 -
    // 22,000 = 300,000, tax 7% = 21,000.
    let (book, outcome) = washington("2025-06-02", "700", "300_000");
    assert_eq!(tally(&book, &outcome, 2025, "wa-charity-deduction"), "22000.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-taxable-gains"), "300000.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-capital-gains-tax"), "21000.00");
    // Gifts of 500,000: 222,000 over, held to 111,000: 600,000 - 278,000 - 111,000 = 211,000, 14,770. The federal return
    // allows only 60% of the adjusted gross income, 360,000 (`charity-gifts`), which Washington does not apply: its
    // statute has the gifts of the year, whole.
    let (book, outcome) = washington("2025-06-02", "700", "500_000");
    assert_eq!(tally(&book, &outcome, 2025, "charity-gifts"), "360000.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-charity-deduction"), "111000.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-capital-gains-tax"), "14770.00");
    // Gifts under the threshold are nothing.
    let (book, outcome) = washington("2025-06-02", "700", "200_000");
    assert!(outcome.tally(2025, "wa-charity-deduction").is_none() || tally(&book, &outcome, 2025, "wa-charity-deduction") == "0.00");
    assert_eq!(tally(&book, &outcome, 2025, "wa-capital-gains-tax"), "22540.00");
    // 2024: the threshold 270,000 and the limit 108,000: gifts of 400,000 are 130,000 over, held to 108,000:
    // 600,000 - 270,000 - 108,000 = 222,000, 7% = 15,540.
    let (book, outcome) = washington("2024-06-02", "700", "400_000");
    assert_eq!(tally(&book, &outcome, 2024, "wa-charity-deduction"), "108000.00");
    assert_eq!(tally(&book, &outcome, 2024, "wa-capital-gains-tax"), "15540.00");
}
