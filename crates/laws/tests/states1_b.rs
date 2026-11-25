//! What Arizona, Colorado and New Mexico subtract, add back, deduct and credit beyond the plain return, each figure worked
//! by hand from the figures its system cites. The tallies of other systems that the states read are the real ones of `us`,
//! counted from real flows: Treasury interest (`#treasury-interest`), Social Security (paid by
//! `social-security-administration`; the worksheet of IRC section 86 makes only a part of it income, and the states read
//! that part), a refund of the state's tax (money from its authority, income only as far as the year before gave a benefit,
//! so those books itemize the year before), gifts (`#charity`), medical care (`#medical`, whole for New Mexico, which has
//! its own threshold), property tax (`#property-tax`), state income tax (paid to the state's authority), tax-exempt
//! interest (`#exempt-interest`), dependents (`claimed-by`) and the qualified business income deduction (a sole
//! proprietorship with payroll, as `business.rs` has it). A pension is fed by a project law of the book that counts into
//! `distributions`.


use axiom_model::Book;
use axiom_testkit::*;

/// A pension: income, and what the retirement accounts' distributions count into.
const PENSION: &str = "purpose test-pension : wages\nlaw test-pension\n  on in\n  when purpose is #test-pension\n  count amount as distributions\n";

/// One resident of `system`, `filing`, born `born`, with `props` (more lines under her), `accounts` (places of hers) and the
/// `journal`, in a book that opens on 2024-01-01 with a brokerage and a fund.
fn lone(system: &str, born: &str, filing: &str, props: &str, accounts: &str, journal: &str) -> Book {
    lone_with_kids(system, born, filing, props, accounts, 0, journal)
}

/// The same, with `kids` dependents she claims (born 2015-05-05).
fn lone_with_kids(system: &str, born: &str, filing: &str, props: &str, accounts: &str, kids: u32, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity me : person\n  born {born}\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n  fidelity : brokerage\n{accounts}\n\
         entity acme : employer\nentity bank-x : bank\nentity clinic : org\nentity county : government\n\ncommodity VTI : fund\n  precision 4\n\nopening 2024-01-01\n  checking 100_000 USD\n\n{PENSION}\n"
    );
    inline(&[("book.ax", &format!("{}{journal}", with_kids(head, "me", kids)))])
}

/// A household of two filing jointly, born `first` and `second`, with the journal.
fn pair(system: &str, first: &str, second: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity family : household\n  filing joint\n  lives {system}\nentity me : person\n  born {first}\n  member family\n\
         entity jordan : person\n  born {second}\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n\
         entity acme : employer\nentity bank-x : bank\nentity clinic : org\n\n{PENSION}\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

/// A sole proprietor of Colorado, `filing`, who is paid `receipts` for design work and pays `payroll` to employees, in
/// 2025: the book of `business.rs`.
fn proprietor(filing: &str, receipts: &str, payroll: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse us/business\nuse us/co\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/co\n  checking : deposit\n\n\
         entity studio : sole-proprietorship\n  owner me\nentity acme : client\n  purpose design\nentity boss : employer\npurpose design : business-income\n\n\
         opening 2024-12-31\n  checking 5_000_000 USD\n\n\
         2025-03-01 checking <- acme {receipts} USD #design\n2025-03-02 checking -> boss {payroll} USD #payroll\n"
    );
    inline(&[("book.ax", &head)])
}

/// The tallies of the year's return, as text, in the order asked.
#[track_caller]
fn ask(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What is owed on the return named, or refunded if negative.
#[track_caller]
fn owing(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    outcome.owing(year, name).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

/// The year `year` as a return that itemizes, so that a refund received in the next year is income: 100,000 of pay, 4,000
/// paid to the state's authority and 30,000 of gifts (34,000 against a standard deduction of 14,600 or 15,750, and an
/// income tax of 4,000 under the cap).
fn itemized_in(year: i32, authority: &str) -> String {
    format!("{year}-02-01 checking <- acme 100_000 USD #wages\n{year}-03-01 {authority} <- checking 4_000 USD\n{year}-03-02 clinic <- checking 30_000 USD #charity\n")
}

/// The same pay, Treasury interest, Social Security and gifts on `date`'s year: 40,000 + 2,000 + 5,000 and 3,000 of gifts.
fn mixed(year: i32) -> String {
    format!(
        "{year}-02-01 checking <- acme 40_000 USD #wages\n{year}-03-01 checking <- bank-x 2_000 USD #treasury-interest\n\
         {year}-04-01 checking <- social-security-administration 5_000 USD\n{year}-05-01 clinic <- checking 3_000 USD #charity\n"
    )
}

// ─── Arizona ──────────────────────────────────────────────────────────────────

#[test]
fn arizona_subtracts_treasury_interest_and_social_security_and_raises_the_standard_deduction_by_a_share_of_gifts() {
    // 2025: income 40,000 + 2,000 = 42,000; the benefits (5,000) are taxed by the worksheet of section 86: 42,000 + half the
    // benefits (2,500) = 44,500, over 25,000 by 19,500; the 50% tier is the smaller of 50% of 9,000 = 4,500 and half the
    // benefits, 2,500, and 85% of the 10,500 above it is 8,925: 11,425, but at most 85% of the benefits, 4,250. Federal AGI
    // 46,250. The subtractions are 2,000 + 4,250 = 6,250 (Form 140 lines 28 and 30), so Arizona gross income is the pay,
    // 40,000; the standard deduction is 15,750 + 34% of 3,000 (1,020) = 16,770 (line 44); taxable 40,000 - 16,770 = 23,230;
    // 2.5% is 580.75, 581.
    let book = lone("us/az", "1988-04-12", "single", "", "", &mixed(2025));
    assert_eq!(ask(&book, 2025, &["az-subtractions", "az-deduction", "az-gross-income", "az-taxable-income", "az-income-tax"]), ["6250.00", "16770.00", "40000.00", "23230.00", "581.00"]);
    // 2024: the same worksheet (the tiers are not indexed); the share is 33% (990): 14,600 + 990 = 15,590; 40,000 - 15,590 =
    // 24,410; 2.5% is 610.25, 610.
    let book = lone("us/az", "1988-04-12", "single", "", "", &mixed(2024));
    assert_eq!(ask(&book, 2024, &["az-deduction", "az-taxable-income", "az-income-tax"]), ["15590.00", "24410.00", "610.00"]);
    // 2026: the gifts count up to 1,000 USD for a single return (the federal return allows 3,000 less 0.5% of 46,250, 2,768.75,
    // over it): 15,750 (the 2025 deduction, there being no 2026 row) + 1,000 = 16,750; 40,000 - 16,750 = 23,250; 2.5% is
    // 581.25, 581.
    let book = lone("us/az", "1988-04-12", "single", "", "", &mixed(2026));
    assert_eq!(ask(&book, 2026, &["az-deduction", "az-taxable-income", "az-income-tax"]), ["16750.00", "23250.00", "581.00"]);
    // A joint return has 2,000 USD of gifts from 2026: 31,500 + 2,000 = 33,500. Its worksheet starts at 32,000 (tier 12,000):
    // 44,500 - 32,000 = 12,500; 50% of 12,000 = 6,000 (more than 2,500: 2,500) + 85% of 500 (425) = 2,925, under 4,250.
    // Federal AGI 44,925, less 2,000 + 2,925: 40,000; 40,000 - 33,500 = 6,500; 162.50, 163.
    let book = lone("us/az", "1988-04-12", "joint", "", "", &mixed(2026));
    assert_eq!(ask(&book, 2026, &["az-deduction", "az-taxable-income", "az-income-tax"]), ["33500.00", "6500.00", "163.00"]);
}

#[test]
fn arizona_takes_the_federal_itemized_deductions_when_they_are_more_than_the_standard_deduction_with_the_share_of_gifts() {
    // 2025, 100,000 of pay and 30,000 of gifts, itemized on the federal return: the standard deduction with its increase is
    // 15,750 + 34% of 30,000 (10,200) = 25,950, under 30,000; taxable 100,000 - 30,000 = 70,000; 2.5% is 1,750.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-05-01 clinic <- checking 30_000 USD #charity\n";
    let book = lone("us/az", "1988-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["az-standard-deduction", "az-deduction", "az-taxable-income", "az-income-tax"]), ["25950.00", "30000.00", "70000.00", "1750.00"]);
    // 10,000 of gifts: 15,750 + 3,400 = 19,150 is more than the 10,000 itemized; taxable 80,850; 2.5% is 2,021.25, 2,021.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-05-01 clinic <- checking 10_000 USD #charity\n";
    let book = lone("us/az", "1988-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["az-deduction", "az-taxable-income", "az-income-tax"]), ["19150.00", "80850.00", "2021.00"]);
}

#[test]
fn arizona_takes_the_federal_itemized_deductions_as_the_limit_of_the_highest_bracket_leaves_them() {
    // 2026, single, pay 800,000 and gifts of 200,000: the federal return allows the gifts less 0.5% of AGI (4,000), 196,000.
    // The limit of IRC section 68 reduces them by 2/37 of the smaller of them and the income over the start of the 37%
    // bracket (800,000 - 640,600 = 159,400): 2/37 of 159,400 = 8,616.22, so 196,000 - 8,616.22 = 187,383.78, more than the
    // standard deduction with the increase (15,750 + 1,000). Taxable 800,000 - 187,383.78 = 612,616.22; 2.5% is 15,315.41, 15,315.
    let journal = "2026-02-01 checking <- acme 800_000 USD #wages\n2026-05-01 clinic <- checking 200_000 USD #charity\n";
    let book = lone("us/az", "1988-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2026, &["itemized-reduction", "az-deduction", "az-taxable-income", "az-income-tax"]), ["8616.22", "187383.78", "612616.22", "15315.00"]);
}

#[test]
fn arizona_subtracts_a_quarter_of_the_net_long_term_gain_and_529_contributions_up_to_the_limit() {
    // 2025: pay 60,000 and 100 VTI bought at 100 sold at 300 (20,000 of long-term gain): income 80,000. The subtractions are
    // 25% of 20,000 (5,000) and 2,000 of the 5,000 paid into a 529 plan (4,000 on a joint return): 7,000, so taxable
    // 80,000 - 7,000 - 15,750 = 57,250; 2.5% is 1,431.25, 1,431. Joint: 5,000 + 4,000 = 9,000; 80,000 - 9,000 - 31,500 =
    // 39,500; 987.50, 988.
    let journal = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2025-03-02 fidelity 100 VTI -> checking @ 300.00 USD\n2025-03-03 checking <- acme 60_000 USD #wages\n2025-03-04 college <- checking 5_000 USD\n";
    let accounts = "  college : 529-plan\n    beneficiary me\n";
    let book = lone("us/az", "1988-04-12", "single", "", accounts, journal);
    assert_eq!(ask(&book, 2025, &["az-gain-subtraction", "az-plan-subtraction", "az-subtractions", "az-taxable-income", "az-income-tax"]), ["5000.00", "2000.00", "7000.00", "57250.00", "1431.00"]);
    let book = lone("us/az", "1988-04-12", "joint", "", accounts, journal);
    assert_eq!(ask(&book, 2025, &["az-plan-subtraction", "az-taxable-income", "az-income-tax"]), ["4000.00", "39500.00", "988.00"]);
    // Under the limit the whole contribution is subtracted: 1,500.
    let journal = "2025-03-03 checking <- acme 60_000 USD #wages\n2025-03-04 college <- checking 1_500 USD\n";
    let book = lone("us/az", "1988-04-12", "single", "", accounts, journal);
    assert_eq!(ask(&book, 2025, &["az-plan-subtraction"]), ["1500.00"]);
}

#[test]
fn arizona_gives_the_family_income_tax_credit_to_the_low_incomes_the_statute_names() {
    // A.R.S. §43-1073: 40 USD for the taxpayer, a spouse and each dependent, up to 240 USD (joint, head of household) or 120
    // USD, for an income no more than 10,000 (single, separate), 20,000 (joint, head of household with one dependent or none)
    // and more with more dependents.
    let pay = |year: i32, wages: &str| format!("{year}-02-01 checking <- acme {wages} USD #wages\n");
    // Single, 9,000: 40 USD; 11,000: none.
    for (wages, credit) in [("9_000", "40.00"), ("11_000", "none")] {
        let book = lone("us/az", "1988-04-12", "single", "", "", &pay(2025, wages));
        assert_eq!(ask(&book, 2025, &["az-family-credit"]), [credit], "single on {wages}");
    }
    // Joint with two dependents: 4 people, 160 USD, to 23,600; over it none.
    for (wages, credit) in [("23_600", "160.00"), ("23_601", "none")] {
        let book = lone_with_kids("us/az", "1988-04-12", "joint", "", "", 2, &pay(2025, wages));
        assert_eq!(ask(&book, 2025, &["az-family-credit"]), [credit], "joint, 2 children, on {wages}");
    }
    // Head of household: three dependents to 23,800 (4 people, 160 USD); five to 26,575 (6 people, 240 USD, the most).
    for (children, wages, credit) in [(3, "23_800", "160.00"), (3, "23_801", "none"), (5, "26_575", "240.00"), (5, "26_576", "none"), (4, "25_200", "200.00")] {
        let book = lone_with_kids("us/az", "1988-04-12", "head-of-household", "", "", children, &pay(2025, wages));
        assert_eq!(ask(&book, 2025, &["az-family-credit"]), [credit], "head of household, {children} children, on {wages}");
    }
}

#[test]
fn arizona_pays_the_increased_excise_tax_credit_beyond_the_tax() {
    // A.R.S. §43-1072.01: 25 USD for each person up to 100 USD, for an income of 12,500 or less (single, separate) or 25,000
    // or less (joint, head of household). Single, 9,000: taxable income is nothing, tax nothing, so the 25 USD is refunded.
    let pay = |wages: &str| format!("2025-02-01 checking <- acme {wages} USD #wages\n");
    let book = lone("us/az", "1988-04-12", "single", "", "", &pay("9_000"));
    assert_eq!(ask(&book, 2025, &["az-excise-credit", "az-refundable-credits"]), ["25.00", "25.00"]);
    assert_eq!(owing(&book, 2025, "az-income-tax"), "-25.00");
    // Joint with two children, 4 people: 100 USD at 24,000; single over 12,500: none.
    let book = lone_with_kids("us/az", "1988-04-12", "joint", "", "", 2, &pay("24_000"));
    assert_eq!(ask(&book, 2025, &["az-excise-credit"]), ["100.00"]);
    let book = lone("us/az", "1988-04-12", "single", "", "", &pay("12_501"));
    assert_eq!(ask(&book, 2025, &["az-excise-credit"]), ["none"]);
}

#[test]
fn arizona_pays_a_property_tax_credit_to_a_filer_65_or_older_by_the_statutory_table() {
    // A.R.S. §43-1072: a filer 65 or older who lives alone and has household income under 3,751 has the lesser of the property
    // taxes paid and the credit of the first table, 502 USD to 1,750 of income and 23 USD less (22, 22, 23, ...) in each band
    // of 100. Single, born 1950, pay 3,000: 2,951 to 3,050 is 212 USD; property tax 600, so 212. Property tax of 150 is less.
    let journal = |tax: &str| format!("2025-02-01 checking <- acme 3_000 USD #wages\n2025-05-01 county <- checking {tax} USD #property-tax\n");
    let book = lone("us/az", "1950-06-15", "single", "", "", &journal("600"));
    assert_eq!(ask(&book, 2025, &["az-property-credit"]), ["212.00"]);
    let book = lone("us/az", "1950-06-15", "single", "", "", &journal("150"));
    assert_eq!(ask(&book, 2025, &["az-property-credit"]), ["150.00"]);
    // Not 65: none. Alone and 3,751 of income: none; a joint return uses the second table, 4,451 to 4,600 is 189 USD.
    let book = lone("us/az", "1988-04-12", "single", "", "", &journal("600"));
    assert_eq!(ask(&book, 2025, &["az-property-credit"]), ["none"]);
    let journal = |wages: &str| format!("2025-02-01 checking <- acme {wages} USD #wages\n2025-05-01 county <- checking 600 USD #property-tax\n");
    let book = lone("us/az", "1950-06-15", "single", "", "", &journal("3_751"));
    assert_eq!(ask(&book, 2025, &["az-property-credit"]), ["none"]);
    let book = lone("us/az", "1950-06-15", "joint", "", "", &journal("4_500"));
    assert_eq!(ask(&book, 2025, &["az-property-credit"]), ["189.00"]);
    // The Social Security benefits that are taxed are not household income: 1,000 of pay and 60,000 of benefits make 31,000
    // for the worksheet of section 86, 6,000 over the base: 50% of it, 3,000, is taxed (less than half the benefits), so
    // federal AGI is 4,000; less the 3,000, household income is 1,000, the first band, 502 (Without the subtraction, 4,000
    // would be over 3,750: none.)
    let journal = "2025-02-01 checking <- acme 1_000 USD #wages\n2025-04-01 checking <- social-security-administration 60_000 USD\n2025-05-01 county <- checking 700 USD #property-tax\n";
    let book = lone("us/az", "1950-06-15", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["agi", "az-property-credit"]), ["4000.00", "502.00"]);
    // Federal income of 4,000 is under 12,500, so the excise tax credit (25 USD) is paid too: -502 - 25.
    assert_eq!(owing(&book, 2025, "az-income-tax"), "-527.00");
}

// ─── Colorado ─────────────────────────────────────────────────────────────────

#[test]
fn colorado_subtracts_a_refund_treasury_interest_social_security_and_the_gifts_of_a_return_that_does_not_itemize() {
    // 2025, single, born 1958: pay 30,000, Treasury interest 2,000, benefits 9,000, a refund of 1,000 (income: 2024 itemized,
    // see `itemized_in`), gifts 3,000. Total income 33,000; the worksheet of section 86: 33,000 + 4,500 = 37,500, over 25,000
    // by 12,500; 50% of 9,000 = 4,500 (the half of the benefits) + 85% of (12,500 - 9,000) 3,500 (2,975) = 7,475, under 85% of
    // the benefits (7,650). Federal AGI 40,475; the deductions: 15,750 + 2,000 aged + 6,000 (the deduction for seniors) =
    // 23,750 (the itemized 3,000 of gifts and 1,000 counted as state tax are less); taxable income 40,475 - 23,750 = 16,725.
    // The subtractions are 1,000 + 2,000 + 7,475 (a filer 65 or older, all of it) + (3,000 - 500) = 12,975; taxable 3,750;
    // 4.4% is 165.
    let journal = format!(
        "{}2025-02-01 checking <- acme 30_000 USD #wages\n2025-03-01 checking <- bank-x 2_000 USD #treasury-interest\n2025-04-01 checking <- social-security-administration 9_000 USD\n\
         2025-05-01 checking <- co-dor 1_000 USD\n2025-06-01 clinic <- checking 3_000 USD #charity\n",
        itemized_in(2024, "co-dor")
    );
    let book = lone("us/co", "1958-04-12", "single", "", "", &journal);
    assert_eq!(
        ask(&book, 2025, &["taxable-income", "co-refund-subtraction", "co-obligation-subtraction", "co-social-security-subtraction", "co-charity-subtraction", "co-subtractions", "co-taxable-income", "co-income-tax"]),
        ["16725.00", "1000.00", "2000.00", "7475.00", "2500.00", "12975.00", "3750.00", "165.00"]
    );
    // 2024 (no senior deduction; 14,600 + 1,950 aged; no refund, the year before it having no federal figures): total income
    // 32,000; 32,000 + 4,500 = 36,500, over 25,000 by 11,500: 4,500 + 85% of 2,500 (2,125) = 6,625; AGI 38,625; federal taxable
    // 38,625 - 16,550 = 22,075; the subtractions 2,000 + 6,625 + 2,500 = 11,125; 10,950 at 4.25%, the step of 10,950
    // (round-up(10,950, 100) - 50): 465.375, 465.
    let journal = "2024-02-01 checking <- acme 30_000 USD #wages\n2024-03-01 checking <- bank-x 2_000 USD #treasury-interest\n2024-04-01 checking <- social-security-administration 9_000 USD\n2024-06-01 clinic <- checking 3_000 USD #charity\n";
    let book = lone("us/co", "1958-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2024, &["taxable-income", "co-subtractions", "co-taxable-income", "co-income-tax"]), ["22075.00", "11125.00", "10950.00", "465.00"]);
    // A return that itemizes (20,000 of gifts over the 17,750 standard deduction) has no subtraction for them.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-06-01 clinic <- checking 20_000 USD #charity\n";
    let book = lone("us/co", "1958-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["co-charity-subtraction"]), ["none"]);
}

#[test]
fn colorado_subtracts_social_security_and_pensions_by_the_age_of_the_filer() {
    let flows = |year: i32, wages: &str, pension: &str, benefits: &str| {
        format!("{year}-02-01 checking <- acme {wages} USD #wages\n{year}-03-01 checking <- bank-x {pension} USD #test-pension\n{year}-04-01 checking <- social-security-administration {benefits} USD\n")
    };
    // 2025, born 1965 (60 at the year's end): income 50,000, benefits 12,000: the worksheet of section 86 has 50,000 + 6,000 =
    // 56,000, over 25,000 by 31,000: 4,500 + 85% of 22,000 (18,700) = 23,200, so 85% of the benefits, 10,200, are taxed. AGI
    // 60,200 is under 75,000, so all 10,200 are subtracted, and of the pension 20,000 - 10,200 = 9,800 of the 30,000: 20,000.
    let book = lone("us/co", "1965-05-05", "single", "", "", &flows(2025, "20_000", "30_000", "12_000"));
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction", "co-pension-subtraction", "co-subtractions"]), ["10200.00", "9800.00", "20000.00"]);
    // Income 70,000 and benefits 30,000 (85% of them are taxed: 25,500) make AGI 95,500, over 75,000: the benefits are
    // limited to 20,000 (of 25,500), and no pension is left to subtract.
    let book = lone("us/co", "1965-05-05", "single", "", "", &flows(2025, "40_000", "30_000", "30_000"));
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction", "co-pension-subtraction"]), ["20000.00", "none"]);
    // 2024 has no such test: a filer under 65 has no more than 20,000 of benefits, at any income. Pay 40,000 and benefits
    // 30,000: 40,000 + 15,000 = 55,000; 4,500 + 85% of 21,000 (17,850) = 22,350, under 85% of the benefits (25,500): 22,350
    // are taxed, 20,000 subtracted. The same pay in 2025 (AGI 62,350, under 75,000) has all of the taxed part.
    let book = lone("us/co", "1965-05-05", "single", "", "", &flows(2024, "40_000", "0", "30_000"));
    assert_eq!(ask(&book, 2024, &["co-social-security-subtraction"]), ["20000.00"]);
    let book = lone("us/co", "1965-05-05", "single", "", "", &flows(2025, "40_000", "0", "30_000"));
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction"]), ["22350.00"]);
    // A filer 65 or older (born 1950): all the taxed benefits and, with 30,000 of them, no pension (income 50,000: 65,000
    // for the worksheet, 4,500 + 85% of 21,000 over 34,000: 30,850, so 25,500 are taxed; 24,000 - 25,500 is nothing); with
    // 10,000 of benefits (55,000: 4,500 + 17,850 = 22,350, so 8,500 are taxed), 24,000 - 8,500 = 15,500 of the 30,000 pension.
    let book = lone("us/co", "1950-06-15", "single", "", "", &flows(2025, "20_000", "30_000", "30_000"));
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction", "co-pension-subtraction"]), ["25500.00", "none"]);
    let book = lone("us/co", "1950-06-15", "single", "", "", &flows(2025, "20_000", "30_000", "10_000"));
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction", "co-pension-subtraction"]), ["8500.00", "15500.00"]);
    // Under 55 (born 1980): nothing is known to subtract.
    let book = lone("us/co", "1980-06-15", "single", "", "", &flows(2025, "20_000", "30_000", "10_000"));
    assert_eq!(ask(&book, 2025, &["co-subtractions"]), ["none"]);
    // The age is the one of December 31: born on January 1, 1961 is 64 at the end of 2025, and 55 or older (AGI 75,500 is over
    // 75,000: 20,000 of the 25,500 taxed); born on December 31, 1960, 65, all 25,500.
    let book = lone("us/co", "1961-01-01", "single", "", "", &flows(2025, "20_000", "30_000", "30_000"));
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction"]), ["20000.00"]);
    let book = lone("us/co", "1960-12-31", "single", "", "", &flows(2025, "20_000", "30_000", "30_000"));
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction"]), ["25500.00"]);
    // A joint return, one filer 65 or older (born 1950) and one 63 (1962): benefits 20,000 and a pension of 20,000, 10,000
    // each, and pay 40,000. The worksheet (base 32,000, tier 12,000): 60,000 + 10,000 = 70,000, over by 38,000: 50% of 12,000 =
    // 6,000 + 85% of 26,000 (22,100) = 28,100, so 85% of the benefits, 17,000, are taxed; AGI 77,000 is under 95,000. Each has
    // 8,500 of it; the older 24,000 - 8,500 = 15,500 and the other 20,000 - 8,500 = 11,500 of the 10,000 pension: 10,000 each.
    // 17,000 + 20,000 = 37,000.
    let journal = "2025-02-01 joint-checking <- acme 40_000 USD #wages\n2025-03-01 joint-checking <- bank-x 20_000 USD #test-pension\n2025-04-01 joint-checking <- social-security-administration 20_000 USD\n";
    let book = pair("us/co", "1950-03-04", "1962-02-02", journal);
    assert_eq!(ask(&book, 2025, &["co-social-security-subtraction", "co-pension-subtraction", "co-subtractions"]), ["17000.00", "20000.00", "37000.00"]);
}

#[test]
fn colorado_adds_back_state_income_tax_the_qualified_business_income_deduction_and_the_deductions_over_the_limit() {
    // 2025, single, pay 400,000, itemized: gifts 40,000, state income tax 20,000 and property tax 5,000 (25,000 of taxes, the
    // cap being 40,000). Itemized 65,000 over the standard 15,750 is 49,250; the income tax deducted after the property tax
    // is 25,000 - 5,000 = 20,000: the addback is 20,000. Income over 300,000 adds back the deductions over 12,000, less the
    // 20,000 already: 65,000 - 12,000 - 20,000 = 33,000. Taxable 400,000 - 65,000 + 53,000 = 388,000; 4.4% is 17,072.
    let journal = "2025-02-01 checking <- acme 400_000 USD #wages\n2025-05-01 clinic <- checking 40_000 USD #charity\n2025-05-02 co-dor <- checking 20_000 USD\n2025-05-04 county <- checking 5_000 USD #property-tax\n";
    let book = lone("us/co", "1988-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["co-income-tax-addback", "co-additions", "co-taxable-income", "co-income-tax"]), ["20000.00", "53000.00", "388000.00", "17072.00"]);
    // Over 500,000 the qualified business income deduction is added back, with the deductions over 12,000. A studio paid
    // 640,000 that pays 40,000 of wages has a profit of 600,000. Schedule SE: 92.35% of it is 554,100; 12.4% of the wage base
    // (176,100: 21,836.40) + 2.9% of 554,100 (16,068.90) = 37,905.30, half 18,952.65. AGI 581,047.35. The deduction is limited
    // by the wages (far above the threshold of 197,300 and its range): 50% of 40,000 = 20,000, under a fifth of the income
    // (116,209.47). Taxable income 581,047.35 - 15,750 - 20,000 = 545,297.35; the additions 20,000 + (15,750 - 12,000) 3,750 =
    // 23,750; taxable 569,047.35, 569,047; 4.4% is 25,038.07, 25,038.
    let book = proprietor("single", "640_000", "40_000");
    assert_eq!(ask(&book, 2025, &["agi", "qbi-deduction", "co-qbi-addback", "co-additions", "co-taxable-income", "co-income-tax"]), ["581047.35", "20000.00", "20000.00", "23750.00", "569047.00", "25038.00"]);
    // A joint return needs 1,000,000: a profit of 900,000 (940,000 less 40,000 of wages) leaves AGI under it, and only the
    // deductions over 16,000 (31,500 - 16,000 = 15,500) are added back. Schedule SE: 92.35% of 900,000 is 831,150; 21,836.40 +
    // 2.9% of it (24,103.35) = 45,939.75, half 22,969.88 (22,969.875, half away); AGI 877,030.12; the deduction is 20,000 again.
    // Taxable income 877,030.12 - 31,500 - 20,000 = 825,530.12; + 15,500 = 841,030.12, 841,030; 4.4% is 37,005.32, 37,005.
    let book = proprietor("joint", "940_000", "40_000");
    assert_eq!(ask(&book, 2025, &["agi", "qbi-deduction", "co-qbi-addback", "co-additions", "co-taxable-income", "co-income-tax"]), ["877030.12", "20000.00", "none", "15500.00", "841030.00", "37005.00"]);
}

#[test]
fn colorado_subtracts_what_was_paid_into_collegeinvest_up_to_the_limit_of_the_beneficiary() {
    // 2025: 30,000 paid into an account of CollegeInvest (a `co-529-plan`): the limit is 25,400 USD single, 38,100 USD joint.
    // An account of another state's plan is not subtracted.
    let accounts = "  college : co-529-plan\n    beneficiary me\n  other : 529-plan\n    beneficiary me\n";
    let journal = "2025-02-01 checking <- acme 80_000 USD #wages\n2025-03-04 college <- checking 30_000 USD\n2025-03-05 other <- checking 10_000 USD\n";
    let book = lone("us/co", "1988-04-12", "single", "", accounts, journal);
    assert_eq!(ask(&book, 2025, &["co-529-contributions", "co-plan-subtraction"]), ["30000.00", "25400.00"]);
    let journal = "2025-02-01 checking <- acme 80_000 USD #wages\n2025-03-04 college <- checking 40_000 USD\n";
    let book = lone("us/co", "1988-04-12", "joint", "", accounts, journal);
    assert_eq!(ask(&book, 2025, &["co-plan-subtraction"]), ["38100.00"]);
    // 2024: 22,700 single.
    let journal = "2024-02-01 checking <- acme 80_000 USD #wages\n2024-03-04 college <- checking 30_000 USD\n";
    let book = lone("us/co", "1988-04-12", "single", "", accounts, journal);
    assert_eq!(ask(&book, 2024, &["co-plan-subtraction"]), ["22700.00"]);
}

#[test]
fn colorado_pays_the_disability_assistance_credit_to_a_disabled_filer_of_low_income() {
    // 2025: a disabled single filer with income no more than 20,000 has 1,200 USD to 10,000 and 200 less in each next 2,500.
    // Income 11,000 is the second band: 1,000 USD, paid beyond a tax of nothing. Joint: 1,200 to 16,000, 200 less in each next
    // 4,000; 25,000 is the fourth band: 600 USD.
    let pay = |wages: &str| format!("2025-02-01 checking <- acme {wages} USD #wages\n");
    for (filing, wages, credit) in [("single", "10_000", "1200.00"), ("single", "11_000", "1000.00"), ("single", "20_000", "400.00"), ("single", "20_001", "none"), ("joint", "25_000", "600.00"), ("joint", "32_001", "none")] {
        let book = lone("us/co", "1988-04-12", filing, "  disabled true\n", "", &pay(wages));
        assert_eq!(ask(&book, 2025, &["co-disability-credit"]), [credit], "{filing} on {wages}");
    }
    // The pay of 11,000 also earns the federal earned income credit of a filer with no children: the table row of 11,000 to 11,050
    // (taken at 11,025), 7.65% of the 8,490 earned income amount (649) less 7.65% of the 405 over the 10,620 threshold (31): 618,
    // and Colorado's half of it, 309 USD, is paid beyond the tax too: -1,000 - 309.
    let book = lone("us/co", "1988-04-12", "single", "  disabled true\n", "", &pay("11_000"));
    assert_eq!(owing(&book, 2025, "co-income-tax"), "-1309.00");
    // Not disabled: none. 2024: no credit.
    let book = lone("us/co", "1988-04-12", "single", "", "", &pay("11_000"));
    assert_eq!(ask(&book, 2025, &["co-disability-credit"]), ["none"]);
    let book = lone("us/co", "1988-04-12", "single", "  disabled true\n", "", "2024-02-01 checking <- acme 11_000 USD #wages\n");
    assert_eq!(ask(&book, 2024, &["co-disability-credit"]), ["none"]);
}

// ─── New Mexico ───────────────────────────────────────────────────────────────

#[test]
fn new_mexico_exempts_8000_less_1000_for_each_band_of_income_for_each_filer_65_or_older_or_blind() {
    // Table 1 of the PIT-ADJ instructions. 2025, single, born 1950, blind too (one exemption for a person): 25,000 of pay is
    // over 18,000 and under 28,500: bands 19,500, 21,000, 22,500, 24,000 passed (and 18,000): 5 steps, 8,000 - 5,000 = 3,000.
    let pay = |wages: &str| format!("2025-02-01 checking <- acme {wages} USD #wages\n");
    let book = lone("us/nm", "1950-06-15", "single", "  blind true\n", "", &pay("25_000"));
    assert_eq!(ask(&book, 2025, &["nm-aged-blind-exemption"]), ["3000.00"]);
    // Under 18,000: 8,000. Over 28,500: none.
    for (wages, exemption) in [("18_000", "8000.00"), ("18_001", "7000.00"), ("28_500", "1000.00"), ("28_501", "none")] {
        let book = lone("us/nm", "1950-06-15", "single", "", "", &pay(wages));
        assert_eq!(ask(&book, 2025, &["nm-aged-blind-exemption"]), [exemption], "single on {wages}");
    }
    // Married filing separately starts at 15,000 and steps 1,500: 20,000 is 4 steps, 4,000. A joint return starts at 30,000
    // and steps 3,000: a household of one filer 65 and one blind, 40,000 of pay is 4 steps (4,000 each): 8,000.
    let book = lone("us/nm", "1950-06-15", "separate", "", "", &pay("20_000"));
    assert_eq!(ask(&book, 2025, &["nm-aged-blind-exemption"]), ["4000.00"]);
    let journal = "2025-02-01 joint-checking <- acme 40_000 USD #wages\n";
    let book = pair("us/nm", "1950-03-04", "1990-02-02", journal);
    assert_eq!(ask(&book, 2025, &["nm-aged-blind-exemption"]), ["4000.00"], "one of them is 65");
    let book = lone("us/nm", "1950-06-15", "joint", "  blind true\n", "", &pay("40_000"));
    assert_eq!(ask(&book, 2025, &["nm-aged-blind-exemption"]), ["4000.00"], "one person is one exemption");
}

#[test]
fn new_mexico_subtracts_treasury_interest_social_security_refunds_gains_the_medical_exemption_and_the_529_plan() {
    // 2025, single, born 1988: pay 60,000, Treasury interest 2,000, benefits 7,000, a refund of 500 (income: 2024 itemized, see
    // `itemized_in`), a long-term gain of 20,000 (100 VTI bought at 100 and sold at 300) and 3,000 paid into the New Mexico
    // plan. Total income 60,000 + 2,000 + 500 + 20,000 = 82,500. The worksheet of section 86: 82,500 + 3,500 = 86,000, far over
    // the 34,000: 85% of the benefits, 5,950, are taxed. AGI 88,450 (income 100,000 and under is exempt): the subtractions
    // are 2,000 + 5,950 + 500 + 2,500 (the gains deduction) + 3,000 = 13,950.
    let accounts = "  college : nm-529-plan\n    beneficiary me\n  other : 529-plan\n    beneficiary me\n";
    let journal = format!(
        "2024-01-15 checking -> fidelity 100 VTI @ 100.00 USD\n{}2025-02-01 checking <- acme 60_000 USD #wages\n\
         2025-03-01 checking <- bank-x 2_000 USD #treasury-interest\n2025-03-02 fidelity 100 VTI -> checking @ 300.00 USD\n2025-04-01 checking <- social-security-administration 7_000 USD\n2025-05-01 checking <- nm-trd 500 USD\n\
         2025-06-01 college <- checking 3_000 USD\n2025-06-02 other <- checking 9_000 USD\n",
        itemized_in(2024, "nm-trd")
    );
    let book = lone("us/nm", "1988-04-12", "single", "", accounts, &journal);
    assert_eq!(
        ask(&book, 2025, &["nm-obligation-deduction", "nm-social-security-exemption", "nm-refund-deduction", "nm-gains-deduction", "nm-plan-deduction", "nm-subtractions"]),
        ["2000.00", "5950.00", "500.00", "2500.00", "3000.00", "13950.00"]
    );
    // Separate returns: half the gains deduction, 1,250.
    let book = lone("us/nm", "1988-04-12", "separate", "", accounts, &journal);
    assert_eq!(ask(&book, 2025, &["nm-gains-deduction"]), ["1250.00"]);
    // Over the limit (100,000 single) the Social Security is not exempt. With 7,000 of benefits 85% of them (5,950) are taxed
    // whenever the pay is so large: 94,050 of pay makes AGI 100,000 and is under the limit; one dollar more is not (the whole
    // of it is lost, not a part).
    for (wages, exempt) in [("94_050", "5950.00"), ("94_051", "none")] {
        let journal = format!("2025-02-01 checking <- acme {wages} USD #wages\n2025-04-01 checking <- social-security-administration 7_000 USD\n");
        let book = lone("us/nm", "1988-04-12", "single", "", "", &journal);
        assert_eq!(ask(&book, 2025, &["nm-social-security-exemption"]), [exempt], "pay of {wages}");
    }
}

#[test]
fn new_mexico_exempts_3000_of_medical_care_of_a_filer_65_or_older_with_28000_of_it_and_refunds_2800() {
    // 2025: unreimbursed medical care of 28,000 USD or more, a filer 65 or older: the exemption is 3,000 USD and the
    // refundable credit 2,800 USD (1,400 on a separate return); 27,999.99 USD: neither; under 65: neither.
    let journal = |medical: &str| format!("2025-02-01 checking <- acme 60_000 USD #wages\n2025-05-01 clinic <- checking {medical} USD #medical\n");
    let book = lone("us/nm", "1950-06-15", "single", "", "", &journal("28_000"));
    assert_eq!(ask(&book, 2025, &["nm-medical-exemption", "nm-medical-credit", "nm-refundable-credits"]), ["3000.00", "2800.00", "2800.00"]);
    let book = lone("us/nm", "1950-06-15", "separate", "", "", &journal("28_000"));
    assert_eq!(ask(&book, 2025, &["nm-medical-credit"]), ["1400.00"]);
    let book = lone("us/nm", "1950-06-15", "single", "", "", &journal("27_999.99"));
    assert_eq!(ask(&book, 2025, &["nm-medical-exemption", "nm-medical-credit"]), ["none", "none"]);
    let book = lone("us/nm", "1988-04-12", "single", "", "", &journal("30_000"));
    assert_eq!(ask(&book, 2025, &["nm-medical-exemption", "nm-medical-credit"]), ["none", "none"]);
    // Born on January 1, 1961: 64 on the last day of 2025 (the day before the birthday is not the rule here).
    let book = lone("us/nm", "1960-12-31", "single", "", "", &journal("28_000"));
    assert_eq!(ask(&book, 2025, &["nm-medical-credit"]), ["2800.00"]);
    let book = lone("us/nm", "1961-01-01", "single", "", "", &journal("28_000"));
    assert_eq!(ask(&book, 2025, &["nm-medical-credit"]), ["none"]);
    // The credit is paid beyond the tax. Pay 60,000, born 1950: the federal return itemizes the medical care, 28,000 less 7.5%
    // of 60,000 (4,500) = 23,500, more than the standard deduction with the additional amount (15,750 + 2,000 = 17,750); no
    // exemption at this income (60,000 - 20,000 = 40,000 at 15% is over 2,500) and none for age (over 28,500); the 3,000
    // exemption of the medical care: taxable 60,000 - 23,500 - 3,000 = 33,500; tax 1.5% of 5,500 (82.50) + 3.2% of 11,000 (352)
    // + 4.3% of 17,000 (731) = 1,165.50, 1,166; owed 1,166 - 2,800 = -1,634.
    let book = lone("us/nm", "1950-06-15", "single", "", "", &journal("28_000"));
    assert_eq!(ask(&book, 2025, &["nm-taxable-income", "nm-income-tax"]), ["33500.00", "1166.00"]);
    assert_eq!(owing(&book, 2025, "nm-income-tax"), "-1634.00");
}

#[test]
fn new_mexico_rebates_the_property_tax_and_the_rent_of_a_filer_65_or_older_with_16000_or_less() {
    // PIT-RC section 3: the property tax and 6% of the rent, over the maximum property tax liability of Table 2 for the
    // modified gross income, up to 250 USD (125 USD on a separate return, half the difference).
    // 2025, born 1950: pay 4,000 and benefits 9,000 (the worksheet of section 86 taxes none of it: 4,000 + 4,500 is under 25,000;
    // modified gross income 4,000 + 9,000 = 13,000, a liability of 120 USD); property tax 200 and rent 800 (48): 248 - 120 = 128.
    let journal = "2025-02-01 checking <- acme 4_000 USD #wages\n2025-04-01 checking <- social-security-administration 9_000 USD\n2025-05-01 county <- checking 200 USD #property-tax\n2025-06-01 clinic <- checking 800 USD #rent\n";
    let book = lone("us/nm", "1950-06-15", "single", "", "", journal);
    // The refundable credits also hold the low income comprehensive tax rebate (Table 1 of 2025, the band 11,501 to 13,000, three
    // exemptions: the filer and the two of an age of 65 or more): 270 USD, so 128 + 270 = 398.
    assert_eq!(ask(&book, 2025, &["nm-modified-gross-income", "nm-rent-paid", "nm-property-rebate", "nm-refundable-credits"]), ["13000.00", "800.00", "128.00", "398.00"]);
    // Separate: half of 128, 64.
    let book = lone("us/nm", "1950-06-15", "separate", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-property-rebate"]), ["64.00"]);
    // The most is 250: property tax of 4,000.
    let journal = "2025-02-01 checking <- acme 4_000 USD #wages\n2025-04-01 checking <- social-security-administration 9_000 USD\n2025-05-01 county <- checking 4_000 USD #property-tax\n";
    let book = lone("us/nm", "1950-06-15", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-property-rebate"]), ["250.00"]);
    let book = lone("us/nm", "1950-06-15", "separate", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-property-rebate"]), ["125.00"]);
    // Income over 16,000 or a filer under 65: none. Income 16,000 is the last band, a liability of 180 USD.
    let journal = "2025-02-01 checking <- acme 16_001 USD #wages\n2025-05-01 county <- checking 4_000 USD #property-tax\n";
    let book = lone("us/nm", "1950-06-15", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-property-rebate"]), ["none"]);
    let journal = "2025-02-01 checking <- acme 16_000 USD #wages\n2025-05-01 county <- checking 400 USD #property-tax\n";
    let book = lone("us/nm", "1950-06-15", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-property-rebate"]), ["220.00"]);
    let book = lone("us/nm", "1988-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-property-rebate"]), ["none"]);
}

#[test]
fn new_mexico_adds_back_the_state_income_tax_itemized_and_the_interest_of_tax_exempt_bonds() {
    // 2025, single, born 1988: pay 100,000, gifts 30,000, state income tax 3,000, property tax 2,000 (5,000 of taxes, under
    // the cap of 40,000), tax-exempt interest 1,000. Itemized 35,000 over the standard 15,750 is 19,250: the addback is the
    // 3,000 of income tax (5,000 of taxes allowed x the share 3,000 / 5,000 = 0.6000); the bonds add 1,000. Taxable
    // 100,000 + 4,000 - 35,000 = 69,000 (no exemption above 36,667 of income);
    // tax: 1.5% of 5,500 (82.50), 3.2% of 11,000 (352), 4.3% of 17,000 (731), 4.7% of 33,000 up to 66,500 (1,551) and 4.9% of
    // 2,500 (122.50) = 2,839.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-05-01 nm-trd <- checking 3_000 USD\n\
                   2025-05-03 county <- checking 2_000 USD #property-tax\n2025-05-05 clinic <- checking 30_000 USD #charity\n\
                   2025-05-06 checking <- bank-x 1_000 USD #exempt-interest\n";
    let book = lone("us/nm", "1988-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-tax-addition", "nm-bond-addition", "nm-additions", "nm-taxable-income", "nm-income-tax"]), ["3000.00", "1000.00", "4000.00", "69000.00", "2839.00"]);
    // Under the standard deduction (not itemizing) there is no addback.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-05-01 nm-trd <- checking 3_000 USD\n";
    let book = lone("us/nm", "1988-04-12", "single", "", "", journal);
    assert_eq!(ask(&book, 2025, &["nm-tax-addition"]), ["none"]);
}
