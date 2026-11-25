//! The District of Columbia, Delaware, Maryland and Virginia: the family credits, the federal choice to itemize, the tax tables
//! and the leftovers, each worked by hand from the figures the systems cite. A resident is a person born in 1988 (a filer of 25
//! to 64 in every year here) with pay in February and, where it is asked, care paid to a daycare in April; the federal return is
//! the one `us` figures from the same book, whose credits (the earned income credit, the credit for child and dependent care) the
//! states take shares of, worked by hand in the comment of each case from the federal figures.

use axiom_model::Book;
use axiom_testkit::*;

/// A resident of `system`, a person of `kind` born `born` and filing `filing`, with `props` lines under them, `rest` after them
/// (dependents, accounts) and the `journal`. Pay arrives in `checking` from `acme`; `daycare` is an organization.
fn resident(system: &str, kind: &str, props: &str, filing: &str, born: &str, rest: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us/ira\nuse {system}\n\nentity me : {kind}\n  born {born}\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n\
         entity acme : employer\nentity daycare : org\nentity bank : bank\nentity church #charity\nentity doctor-x : org\n  purpose medical\nentity county : government\n  purpose property-tax\n{rest}"
    );
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}

/// The pay of `wages` in February of `year`.
fn pay(year: i32, wages: &str) -> String {
    format!("{year}-02-01 checking <- acme {wages} USD #wages\n")
}

/// A dependent of `me` born `born`.
fn kid(name: &str, born: &str) -> String {
    format!("entity {name} : person\n  born {born}\n  claimed-by me\n")
}

/// The figures of `year` after its return has closed, as text, in the order asked.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What is owed for the year under `name` (negative: a refund), as text.
#[track_caller]
fn owed(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    outcome.owing(year, name).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

// ─── The District of Columbia ───────────────────────────────────────────────

/// A single resident of the District paid `wages` in `year`.
fn dc_paid(year: i32, wages: &str) -> Book {
    resident("us/dc", "person", "", "single", "1988-04-12", "", &pay(year, wages))
}

#[test]
fn the_district_taxes_the_middle_of_each_row_of_its_table_and_one_dollar_less_from_60000() {
    // The tax tables of the 2024 and 2025 D-40 booklets print a tax for each row of 50 USD of taxable income of 100,000 USD or less:
    // 2025 (the standard deduction 15,000 USD): 2,500 to 2,549 is 101 (400 + ... : 4% of 2,525 = 101.00), 15,000 to 15,049 is 702
    // (400 + 6% of 5,025 = 701.50, half up), 25,000 to 25,049 is 1,302, 40,000 to 40,049 is 2,202, 45,000 to 45,049 is 2,527 (2,526.63),
    // 60,000 to 60,049 is 3,501 (the schedule's 3,502.13 less the dollar), 75,000 to 75,049 is 4,776 (4,777.13), 90,000 to 90,049 is 6,051,
    // 99,950 to 99,999 is 6,897, and the last, 100,000 alone, is 6,901 (6,902.13); under 50 USD there is none (the first row is 0).
    let rows = [("17_525", "101.00"), ("30_000", "702.00"), ("40_000", "1302.00"), ("55_000", "2202.00"), ("60_000", "2527.00"), ("75_030", "3501.00"), ("90_000", "4776.00"), ("105_000", "6051.00"), ("114_975", "6897.00"), ("115_000", "6901.00")];
    for (wages, want) in rows {
        assert_eq!(figures(&dc_paid(2025, wages), 2025, &["dc-tax"]), [want], "2025 pay {wages}");
    }
    assert_eq!(figures(&dc_paid(2025, "15_040"), 2025, &["dc-taxable-income", "dc-tax"]), ["40.00", "none"], "the first row, under 50 USD, has no tax");
    // 2024 (the standard deduction 14,600 USD) prints the same rows: 28,100 to 28,149 is 1,488; 45,000 to 45,049 is 2,527.
    assert_eq!(figures(&dc_paid(2024, "42_700"), 2024, &["dc-taxable-income", "dc-tax"]), ["28100.00", "1488.00"]);
    assert_eq!(figures(&dc_paid(2024, "59_600"), 2024, &["dc-tax"]), ["2527.00"]);
    // Over 100,000 the schedule of Calculation I, to the cent: 3,500 + 8.5% of 40,002 = 6,900.17. In 2026, no table is published: the
    // schedule alone, 3,500 + 8.5% of 15,025 at taxable 75,025 (90,025 less the 15,000 of 2025's deduction) = 4,777.12 (the slice 1,277.125, half to even).
    assert_eq!(figures(&dc_paid(2025, "115_002"), 2025, &["dc-taxable-income", "dc-tax"]), ["100002.00", "6900.17"]);
    assert_eq!(figures(&dc_paid(2026, "90_025"), 2026, &["dc-taxable-income", "dc-tax"]), ["75025.00", "4777.12"]);
}

#[test]
fn the_district_pays_a_share_of_the_federal_earned_income_credit_to_a_filer_with_a_child() {
    // A single filer with a child born 2015, paid 30,000 USD. Federal credit (EIC Table, row 30,000 to 30,050, at its middle 30,025), one
    // child: 2025: 34% of 12,730 is 4,328; less 15.98% of the 6,675 over 23,350 (1,066.67) is 3,261.33: 3,261. 2024: 34% of 12,390 is 4,213; less
    // 15.98% of the 7,305 over 22,720 (1,167.39) is 3,045.61: 3,046. 2026: 34% of 13,020 is 4,427; less 15.98% of the 6,135 over 23,890
    // (980.37) is 3,446.63: 3,447. The District's share is 70% (2024), 100% (2025) and 85% (2026): 2,132.20, 3,261.00 and 2,929.95.
    let cases = [(2024, "3046.00", "2132.20"), (2025, "3261.00", "3261.00"), (2026, "3447.00", "2929.95")];
    for (year, federal, credit) in cases {
        let book = resident("us/dc", "person", "", "single", "1988-04-12", &kid("kid", "2015-05-05"), &pay(year, "30_000"));
        assert_eq!(figures(&book, year, &["earned-income-credit", "dc-earned-income-credit"]), [federal, credit], "{year}");
    }
    // Two children of a joint return paid 45,000 USD (2025): 40% of 17,880 is 7,152; less 21.06% of the 14,555 over 30,470 (3,065.28)
    // is 4,086.72: 4,087, all of it the District's. The tax of the District: 45,000 - 30,000 = 15,000: 702; what is owed is 702 - 4,087.
    let book = {
        let text = "base USD\nuse std\nuse us/dc\n\nentity family : household\n  filing joint\n  lives us/dc\nentity me : person\n  born 1988-04-12\n  member family\n\
                    entity jordan : person\n  born 1987-06-21\n  member family\nentity ada : person\n  born 2015-05-05\n  claimed-by family\nentity ben : person\n  born 2018-07-07\n  claimed-by family\n\
                    entity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";
        inline(&[("book.ax", text), ("journal.ax", "2025-02-01 joint-checking <- acme 45_000 USD #wages\n")])
    };
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "dc-earned-income-credit", "dc-tax", "dc-income-tax"]), ["4087.00", "4087.00", "702.00", "702.00"]);
    assert_eq!(owed(&book, 2025, "dc-income-tax"), "-3385.00");
}

#[test]
fn the_district_has_its_own_earned_income_credit_for_a_filer_without_a_child() {
    // 2025 worksheet: 7.65% of the earned income under 8,484 USD, 649 USD from there, and under 23,288 USD of earned income or income;
    // then 649 less 8.48% of the excess over 23,288, to nothing at 30,941. (The federal credit of the same filer ends at 19,104.)
    let cases = [
        ("6_000", "459.00"),  // 7.65% of 6,000
        ("12_000", "649.00"), // the most
        ("27_000", "334.22"), // 649 - 8.48% of 3,712 (314.78)
        ("30_900", "3.50"),   // 649 - 8.48% of 7,612 (645.50)
        ("31_000", "none"),   // over 30,941
    ];
    for (wages, want) in cases {
        assert_eq!(figures(&dc_paid(2025, wages), 2025, &["dc-earned-income-credit"]), [want], "2025 {wages}");
    }
    // 2024 worksheet: 632 USD at most from 8,261, falling from 22,566: 27,000 is 632 - 8.48% of 4,434 (376.00) = 256.00.
    assert_eq!(figures(&dc_paid(2024, "27_000"), 2024, &["dc-earned-income-credit"]), ["256.00"]);
    // It needs a filer 25 or older and under 65 (born after 1960-12-31 and before 2001-01-02 for 2025), and investment income of no more than
    // 11,950 USD.
    let young = resident("us/dc", "person", "", "single", "2005-03-03", "", &pay(2025, "12_000"));
    assert_eq!(figures(&young, 2025, &["dc-earned-income-credit"]), ["none"]);
    let old = resident("us/dc", "person", "", "single", "1950-03-03", "", &pay(2025, "12_000"));
    assert_eq!(figures(&old, 2025, &["dc-earned-income-credit"]), ["none"]);
    let rich = resident("us/dc", "person", "", "single", "1988-04-12", "", &format!("{}2025-06-01 checking <- bank 12_500 USD #interest\n", pay(2025, "12_000")));
    assert_eq!(figures(&rich, 2025, &["dc-earned-income-credit"]), ["none"]);
}

#[test]
fn the_district_takes_32_percent_of_the_federal_credit_for_care_against_its_tax() {
    // A single filer paid 55,000 USD with a child of 5 whom the daycare cared for, 4,000 USD: 3,000 count; the federal percentage at
    // 55,000 is 35% less 1 point for each 2,000 over 15,000 (20 steps) is 15%, which falls to the floor, 20%: 600. The District's is 32%:
    // 192.00. Its tax: 55,000 - 15,000 = 40,000: the table's row 40,000 to 40,049 is 2,202; less 192: 2,010. (No earned income credit: the
    // federal one ends under 55,000 with a child.)
    let journal = format!("{}2025-04-01 checking -> daycare 4_000 USD #childcare\n", pay(2025, "55_000"));
    let book = resident("us/dc", "person", "", "single", "1988-04-12", &kid("kid", "2020-05-05"), &journal);
    assert_eq!(figures(&book, 2025, &["child-care-credit", "dc-child-care-credit", "dc-tax", "dc-income-tax"]), ["600.00", "192.00", "2202.00", "2010.00"]);
    assert_eq!(owed(&book, 2025, "dc-income-tax"), "2010.00");
    // The credit is no more than the District's tax: a federal credit of 5,000 USD (a helper law's, as a project would count it) at 32% is
    // 1,600, over the tax of 16,000 USD of pay (taxable 1,000, the row 1,000 to 1,049 is 41): the credit is the tax, 41.
    let helper = "law helper\n  each year closing 04-15\n  count 5_000 USD as child-care-credit\n";
    let book = resident("us/dc", "person", "", "single", "1988-04-12", helper, &pay(2025, "16_000"));
    assert_eq!(figures(&book, 2025, &["dc-taxable-income", "dc-tax", "dc-child-care-credit"]), ["1000.00", "41.00", "41.00"]);
}

#[test]
fn the_district_pays_the_keep_child_care_affordable_credit_for_each_child_under_4_up_to_the_maximum() {
    // Care of a child born 2023-03-01 (under 4 on 2025-09-30): 3,000 USD paid, the credit is the lesser of that and 1,200 USD (2025); 900 paid
    // is 900. A child born 2020-05-05 is 5: none. 2024: the maximum is 1,160 USD.
    let care = |kids: &str, lines: &str, year: i32, wages: &str| {
        resident("us/dc", "person", "", "single", "1988-04-12", kids, &format!("{}{lines}", pay(year, wages)))
    };
    let tot = kid("tot", "2023-03-01");
    let book = care(&tot, "2025-04-01 checking -> daycare 3_000 USD #childcare for tot\n", 2025, "100_000");
    assert_eq!(figures(&book, 2025, &["dc-affordable-credit"]), ["1200.00"]);
    let book = care(&tot, "2025-04-01 checking -> daycare 900 USD #childcare for tot\n", 2025, "100_000");
    assert_eq!(figures(&book, 2025, &["dc-affordable-credit"]), ["900.00"]);
    let book = care(&tot, "2024-04-01 checking -> daycare 3_000 USD #childcare for tot\n", 2024, "100_000");
    assert_eq!(figures(&book, 2024, &["dc-affordable-credit"]), ["1160.00"]);
    let big = kid("big", "2020-05-05");
    let book = care(&big, "2025-04-01 checking -> daycare 3_000 USD #childcare for big\n", 2025, "100_000");
    assert_eq!(figures(&book, 2025, &["dc-affordable-credit"]), ["none"]);
    // Two children under 4, 1,500 USD each, at most 1,200 USD for each: 2,400 USD. The District taxable income of the limit is 180,100 USD in 2025: 195,100 USD of pay (taxable
    // 180,100) has the credit, 195,101 has none.
    let two = format!("{}{}", kid("tot", "2023-03-01"), kid("baby", "2025-01-10"));
    let lines = "2025-04-01 checking -> daycare 1_500 USD #childcare for tot\n2025-04-02 checking -> daycare 1_500 USD #childcare for baby\n";
    assert_eq!(figures(&care(&two, lines, 2025, "100_000"), 2025, &["dc-affordable-credit"]), ["2400.00"]);
    assert_eq!(figures(&care(&two, lines, 2025, "195_100"), 2025, &["dc-taxable-income", "dc-affordable-credit"]), ["180100.00", "2400.00"]);
    assert_eq!(figures(&care(&two, lines, 2025, "195_101"), 2025, &["dc-taxable-income", "dc-affordable-credit"]), ["180101.00", "none"]);
    // Married filing separately: 90,000 USD of taxable income (105,000 of pay): the credit; one dollar over: none.
    let sep = |wages: &str| resident("us/dc", "person", "", "separate", "1988-04-12", &tot, &format!("{}2025-04-01 checking -> daycare 3_000 USD #childcare for tot\n", pay(2025, wages)));
    assert_eq!(figures(&sep("105_000"), 2025, &["dc-affordable-credit"]), ["1200.00"]);
    assert_eq!(figures(&sep("105_001"), 2025, &["dc-affordable-credit"]), ["none"]);
}

#[test]
fn a_return_that_itemized_federally_itemizes_in_the_district_even_for_less_than_its_standard_deduction() {
    // The 16,000 USD paid to the District is a state tax federally, over the standard deduction of 15,750 USD: the federal return
    // itemizes (`itemizes` is 1), and the District's must (D-40, line 17). Its itemized deductions leave out the District's own income tax:
    // 16,000 less 16,000, none. Taxable 90,000 USD: the table's row 90,000 to 90,049, 6,051.
    let itemizing = format!("{}2025-03-01 checking -> dc-otr 16_000 USD\n", pay(2025, "90_000"));
    let book = resident("us/dc", "person", "", "single", "1988-04-12", "", &itemizing);
    assert_eq!(figures(&book, 2025, &["itemizes", "dc-itemized", "dc-taxable-income", "dc-tax"]), ["1", "none", "90000.00", "6051.00"]);
    // With 15,000 paid the federal return takes the standard deduction (15,750), and the District's 15,000: taxable 75,000, row 4,776.
    let standard = format!("{}2025-03-01 checking -> dc-otr 15_000 USD\n", pay(2025, "90_000"));
    let book = resident("us/dc", "person", "", "single", "1988-04-12", "", &standard);
    assert_eq!(figures(&book, 2025, &["itemizes", "dc-taxable-income", "dc-tax"]), ["none", "75000.00", "4776.00"]);
}

// ─── Delaware ───────────────────────────────────────────────────────────────

#[test]
fn delaware_takes_the_better_of_a_refundable_and_a_nonrefundable_earned_income_credit() {
    // The federal credit of the PIT-RSS (line 13). 2025 single paid 8,000 USD: 7.65% of 8,025 (the middle of its row) is 614; the return's
    // tax: 8,000 - 3,250 = 4,750 taxable, the table's row 4,750 to 4,800 at 4,775: 2.2% of 2,775 = 61.05, 61; the personal credit of 110
    // takes it to nothing; 4.5% of 614 (27.63) is more than the nothing left of the tax, so it is paid: -27.63.
    let one = |year: i32, wages: &str| resident("us/de", "person", "", "single", "1988-04-12", "", &pay(year, wages));
    let book = one(2025, "8_000");
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "de-tax", "de-personal-credit", "de-earned-income-credit", "de-income-tax"]), ["614.00", "61.00", "61.00", "27.63", "none"]);
    assert_eq!(owed(&book, 2025, "de-income-tax"), "-27.63");
    // 13,275 USD of pay: taxable 10,025, the row 10,000 to 10,050 is 262; less 110: 152. The federal credit is 649 less 7.65% of the 2,655
    // over 10,620 (203.11) = 445.89, 446: 4.5% is 20.07, under the tax, so the 20% is taken, 89.20, up to the tax: 62.80.
    let book = one(2025, "13_275");
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "de-earned-income-credit", "de-income-tax"]), ["446.00", "89.20", "62.80"]);
    // A head of household with a child paid 20,000 USD (2025): taxable 16,750, the row 16,750 to 16,800 at 16,775: 66 + 195 + 4.8% of 6,775
    // (325.20) = 586; the credits of 2 x 110 leave 366; the federal credit is 34% of 12,730 (4,328), whose 4.5% (194.76) is under 366 and
    // whose 20% (865.60) is over it: the tax is taken whole, 366, and nothing is owed.
    let rest = kid("kid", "2015-05-05");
    let book = resident("us/de", "person", "", "head-of-household", "1988-04-12", &rest, &pay(2025, "20_000"));
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "de-tax", "de-personal-credit", "de-earned-income-credit", "de-income-tax"]), ["4328.00", "586.00", "220.00", "366.00", "none"]);
    // 2024 and 2026 have the same shares: 2026 single paid 5,000 USD, whose federal credit is 7.65% of 5,025 (384): 4.5% is 17.28.
    assert_eq!(owed(&one(2026, "5_000"), 2026, "de-income-tax"), "-17.28");
    assert_eq!(figures(&one(2024, "8_000"), 2024, &["earned-income-credit", "de-earned-income-credit"]), ["614.00", "27.63"]);
}

#[test]
fn delaware_takes_half_the_federal_credit_for_care_after_the_personal_credit() {
    // A single filer paid 55,000 USD with a child of 5, 4,000 USD of care: the federal credit is 20% of 3,000: 600; Delaware's is 50%: 300.
    // Taxable 55,000 - 3,250 = 51,750, the row 51,750 to 51,800 at 51,775: 66 + 195 + 480 + 260 + 5.55% of 26,775 (1,486.01) = 2,487; the
    // credits are 2 x 110 and 300: 1,967.
    let journal = format!("{}2025-04-01 checking -> daycare 4_000 USD #childcare\n", pay(2025, "55_000"));
    let book = resident("us/de", "person", "", "single", "1988-04-12", &kid("kid", "2020-05-05"), &journal);
    assert_eq!(figures(&book, 2025, &["child-care-credit", "de-tax", "de-personal-credit", "de-child-care-credit", "de-income-tax"]), ["600.00", "2487.00", "220.00", "300.00", "1967.00"]);
    // The credits together cannot take the tax below nothing, the personal credit first: a helper law's federal credit of 4,000 USD (2,000 USD
    // for Delaware) over a tax of 1,377 (taxable 31,750, the row at 31,775: 1,001 + 5.55% of 6,775 = 376.01) less the 110 of the personal credit.
    let helper = "law helper\n  each year closing 04-15\n  count 4_000 USD as child-care-credit\n";
    let book = resident("us/de", "person", "", "single", "1988-04-12", helper, &pay(2025, "35_000"));
    assert_eq!(figures(&book, 2025, &["de-tax", "de-personal-credit", "de-child-care-credit", "de-income-tax"]), ["1377.00", "110.00", "1267.00", "none"]);
}

#[test]
fn delaware_counts_an_ira_as_no_pension_of_a_filer_under_60_and_the_same_for_one_over() {
    // 2025: a traditional IRA of 50,000 USD, 20,000 USD out of it, and a 401(k) of 30,000 USD, 5,000 USD out of it. A filer under 60 (born
    // 1970): the exclusion is 2,000 USD or the pension, whichever is less, and an IRA is no pension of an employer: 5,000 of the 401(k), so
    // 2,000, and the IRA's 20,000 is not part of it. A filer 60 or older (born 1960-06-01): the IRA is eligible retirement income, which
    // counts with the pension up to 12,500: min(25,000, 12,500).
    let accounts = "  ira : traditional-ira\n  plan : 401k\n";
    let journal = "opening 2024-12-31\n  ira 50_000 USD\n  plan 30_000 USD\n2025-03-01 ira -> checking 20_000 USD\n2025-03-02 plan -> checking 5_000 USD\n";
    let young = resident("us/de", "person", accounts, "single", "1970-01-01", "", journal);
    assert_eq!(figures(&young, 2025, &["distributions", "de-ira-distributions", "de-pension-exclusion"]), ["25000.00", "20000.00", "2000.00"]);
    let old = resident("us/de", "person", accounts, "single", "1960-06-01", "", journal);
    assert_eq!(figures(&old, 2025, &["distributions", "de-ira-distributions", "de-pension-exclusion"]), ["25000.00", "20000.00", "12500.00"]);
    // An IRA alone leaves a filer under 60 with no exclusion (2,000 USD before the IRA was told from a pension); moved to a Roth IRA it is a
    // conversion, an IRA's money as well; moved to another traditional IRA it is a rollover and nothing.
    let alone = "opening 2024-12-31\n  ira 50_000 USD\n2025-03-01 ira -> checking 20_000 USD\n";
    let book = resident("us/de", "person", accounts, "single", "1970-01-01", "", alone);
    assert_eq!(figures(&book, 2025, &["de-ira-distributions", "de-pension-exclusion"]), ["20000.00", "none"]);
    let roth = "  ira : traditional-ira\n  roth : roth-ira\n    established 2010-01-01\n";
    let book = resident("us/de", "person", roth, "single", "1970-01-01", "", "opening 2024-12-31\n  ira 50_000 USD\n2025-03-01 ira -> roth 50_000 USD\n");
    assert_eq!(figures(&book, 2025, &["de-ira-distributions", "de-pension-exclusion"]), ["50000.00", "none"]);
    let rollover = "  ira : traditional-ira\n  other : traditional-ira\n";
    let book = resident("us/de", "person", rollover, "single", "1970-01-01", "", "opening 2024-12-31\n  ira 50_000 USD\n2025-03-01 ira -> other 50_000 USD\n");
    assert_eq!(figures(&book, 2025, &["de-ira-distributions", "de-pension-exclusion"]), ["none", "none"]);
}

// ─── Maryland ───────────────────────────────────────────────────────────────

/// A resident of Maryland in Montgomery County (3.2%).
fn md(filing: &str, born: &str, rest: &str, journal: &str) -> Book {
    resident("us/md", "md-person", "  md-county montgomery\n", filing, born, rest, journal)
}

fn md_paid(year: i32, wages: &str) -> Book {
    md("single", "1988-04-12", "", &pay(year, wages))
}

#[test]
fn maryland_taxes_the_middle_of_each_row_of_its_table_under_100000() {
    // The 2025 resident booklet's tax table: under 50 USD there is no tax; 50 to 75 is 1 (2% of 62.50), 75 to 100 is 2, then rows of
    // 50 USD: 100 to 150 is 3 (2.5, half up), 150 to 200 is 4, 3,000 to 3,050 is 91 (90 + 4.75% of 25), 53,450 to 53,500 is 2,488, and the
    // last, 99,950 to 100,000, is 4,696. The deduction 3,350 USD and one exemption 3,200 USD (two halves of it over 100,000, 1,600) come
    // off pay; at 100,000 exactly the schedule's 4,697.50 is the tax.
    let rows = [("6_590", "none"), ("6_610", "1.00"), ("6_630", "2.00"), ("6_670", "3.00"), ("6_710", "4.00"), ("9_560", "91.00"), ("60_000", "2488.00"), ("104_925", "4696.00"), ("104_950", "4697.50")];
    for (wages, want) in rows {
        assert_eq!(figures(&md_paid(2025, wages), 2025, &["md-state-tax"]), [want], "2025 pay {wages}");
    }
    // 2024: the same table; the standard deduction is 15% of income, no more than 2,700 USD: pay 40,000 is taxable 34,100 and the row 34,100 to
    // 34,150 is 1,568. 2026 has no table published: the schedule, 90 + 4.75% of 80,400 = 3,909.00 at taxable 83,400.
    assert_eq!(figures(&md_paid(2024, "40_000"), 2024, &["md-taxable-income", "md-state-tax"]), ["34100.00", "1568.00"]);
    assert_eq!(figures(&md_paid(2026, "90_000"), 2026, &["md-taxable-income", "md-state-tax"]), ["83400.00", "3909.00"]);
}

#[test]
fn maryland_pays_the_earned_income_credit_over_the_tax_and_against_the_county_tax() {
    // A single filer without a child paid 9,000 USD (2025): the federal credit is 649 (7.65% of 8,490); Maryland's is all of it (Instruction 18).
    // Taxable 9,000 - 3,350 - 3,200 = 2,450: the row 2,450 to 2,500 is 69. The credit takes the state tax to nothing and 649 - 69 = 580 is the
    // refundable credit. The county tax is 3.2% of 2,450 = 78.40; the local credit is the federal credit times ten times 3.2%: 207.68.
    let book = md_paid(2025, "9_000");
    assert_eq!(
        figures(&book, 2025, &["earned-income-credit", "md-state-tax", "md-earned-income-credit", "md-refundable-earned-income-credit", "md-county-tax", "md-local-earned-income-credit", "md-income-tax"]),
        ["649.00", "69.00", "649.00", "580.00", "78.40", "207.68", "none"]
    );
    assert_eq!(owed(&book, 2025, "md-income-tax"), "-580.00");
    // Paid 15,000 USD: the federal credit is 649 - 7.65% of the 4,405 over 10,620 = 312; taxable 8,450, the row is 350. The poverty level credit: the
    // poverty level for one is 15,650 USD, over the income, and the tax is over the earned income credit: 5% of the 15,000 USD earned, 750.
    let book = md_paid(2025, "15_000");
    assert_eq!(
        figures(&book, 2025, &["earned-income-credit", "md-state-tax", "md-earned-income-credit", "md-poverty-level-credit", "md-local-poverty-level-credit", "md-income-tax"]),
        ["312.00", "350.00", "312.00", "750.00", "480.00", "none"]
    );
    // With a child (born 2015) paid 20,000 USD: the federal credit is 34% of 12,730 = 4,328; half of it is Maryland's, 2,164; the tax: taxable
    // 20,000 - 3,350 - 2 x 3,200 = 10,250, the row 10,250 to 10,300 is 436, so the refundable credit is 45% of 4,328 (1,947.60) less 436: 1,511.60.
    // The county tax of 328 is under the local credit (4,328 x 0.32 = 1,384.96).
    let book = md("single", "1988-04-12", &kid("kid", "2015-05-05"), &pay(2025, "20_000"));
    assert_eq!(
        figures(&book, 2025, &["earned-income-credit", "md-state-tax", "md-earned-income-credit", "md-refundable-earned-income-credit", "md-county-tax", "md-local-earned-income-credit"]),
        ["4328.00", "436.00", "2164.00", "1511.60", "328.00", "1384.96"]
    );
    assert_eq!(owed(&book, 2025, "md-income-tax"), "-1511.60");
}

#[test]
fn maryland_gives_500_for_each_child_under_6_and_less_over_15000_to_24000() {
    // 2025: 500 USD for each child under 6 on the last day of the year (born 2022-03-01), or over 5 and under 17 with a disability; less 50 USD for each
    // 1,000 USD or part of it of income over 15,000, to nothing over 24,000.
    let child = |wages: &str, year: i32, kids: &str| md("head-of-household", "1988-04-12", kids, &pay(year, wages));
    let tot = kid("tot", "2022-03-01");
    let cases = [("14_000", "500.00"), ("15_000", "500.00"), ("15_001", "450.00"), ("20_000", "250.00"), ("24_000", "50.00"), ("24_001", "none")];
    for (wages, want) in cases {
        assert_eq!(figures(&child(wages, 2025, &tot), 2025, &["md-child-tax-credit"]), [want], "2025 {wages}");
    }
    // Two children under 6: twice. A child of 10 is not one, unless disabled.
    let two = format!("{}{}", tot, kid("baby", "2024-06-01"));
    assert_eq!(figures(&child("20_000", 2025, &two), 2025, &["md-child-tax-credit"]), ["500.00"]);
    let ten = kid("ten", "2015-05-05");
    assert_eq!(figures(&child("14_000", 2025, &ten), 2025, &["md-child-tax-credit"]), ["none"]);
    let disabled = "entity ten : person\n  born 2015-05-05\n  claimed-by me\n  disabled true\n";
    assert_eq!(figures(&child("14_000", 2025, disabled), 2025, &["md-child-tax-credit"]), ["500.00"]);
    // 2024: 500 USD up to 15,000 USD, none over it.
    assert_eq!(figures(&child("15_000", 2024, &tot), 2024, &["md-child-tax-credit"]), ["500.00"]);
    assert_eq!(figures(&child("15_001", 2024, &tot), 2024, &["md-child-tax-credit"]), ["none"]);
    // The credit is paid: 14,000 USD of pay, tax of the owed less the 500.
    let book = child("14_000", 2025, &tot);
    assert!(owed(&book, 2025, "md-income-tax").starts_with('-'));
}

#[test]
fn maryland_takes_a_share_of_the_federal_credit_for_care_by_the_chart_and_subtracts_the_expenses() {
    // A single filer paid 62,000 USD with a child of 5 and 4,000 USD of care: 3,000 USD count, the federal percentage is 20% (24 steps over 15,000):
    // 600. Line 9 subtracts 3,000. The chart's decimal at 62,000 USD (the row 60,001 to 62,001) is 0.2688: 161.28; over 60,900 USD none is paid.
    // Taxable (62,000 - 3,000) - 3,350 - 2 x 3,200 = 49,250, the row 49,250 to 49,300 is 2,288; less the credit: 2,126.72.
    let journal = format!("{}2025-04-01 checking -> daycare 4_000 USD #childcare\n", pay(2025, "62_000"));
    let book = md("single", "1988-04-12", &kid("kid", "2020-05-05"), &journal);
    assert_eq!(
        figures(&book, 2025, &["child-care-credit", "md-care-subtraction", "md-state-tax", "md-care-credit", "md-refundable-care-credit"]),
        ["600.00", "3000.00", "2288.00", "161.28", "none"]
    );
    // The chart (a helper law gives a federal credit of 1,000 USD): 2025 individual, 0.3200 to 30,000, then 0.0032 less for each 2,000 USD, the
    // rows 112,001 to 112,101 being the last (0.1856); joint, 0.3200 to 50,000, then each 3,000 USD, the last row 173,001 to 174,301.
    let helper = "law helper\n  each year closing 04-15\n  count 1_000 USD as child-care-credit\n";
    let at = |year: i32, filing: &str, wages: &str| figures(&md(filing, "1988-04-12", helper, &pay(year, wages)), year, &["md-care-credit"]);
    let single = [("30_000", "320.00"), ("30_001", "316.80"), ("80_000", "240.00"), ("102_001", "201.60"), ("112_000", "188.80"), ("112_050", "185.60"), ("112_100", "185.60"), ("112_101", "none")];
    for (wages, want) in single {
        assert_eq!(at(2025, "single", wages), [want], "2025 single {wages}");
    }
    let joint = [("50_000", "320.00"), ("50_001", "316.80"), ("173_000", "188.80"), ("174_000", "185.60"), ("174_300", "185.60"), ("174_301", "none")];
    for (wages, want) in joint {
        assert_eq!(at(2025, "joint", wages), [want], "2025 joint {wages}");
    }
    // 2024: individual 109,000 is 0.1824 and 109,300 the last row (0.1792); joint 167,000 is 0.1952 and 169,900 the last row (0.1920).
    assert_eq!(at(2024, "single", "109_000"), ["182.40"]);
    assert_eq!(at(2024, "single", "109_300"), ["179.20"]);
    assert_eq!(at(2024, "single", "109_301"), ["none"]);
    assert_eq!(at(2024, "joint", "167_000"), ["195.20"]);
    assert_eq!(at(2024, "joint", "169_900"), ["192.00"]);
    assert_eq!(at(2024, "joint", "169_901"), ["none"]);
    // The refundable credit (worksheet 21B): a credit over the tax is paid for an income of 60,900 USD or less (2025). A helper credit of 3,000 USD
    // at 20,000 USD of pay: 960; taxable 13,450, the row at 13,475 is 588; 372 is paid and the county tax of 430.40 is owed: 58.40.
    let big = "law helper\n  each year closing 04-15\n  count 3_000 USD as child-care-credit\n";
    let book = md("single", "1988-04-12", big, &pay(2025, "20_000"));
    assert_eq!(figures(&book, 2025, &["md-care-credit", "md-state-tax", "md-refundable-care-credit"]), ["960.00", "588.00", "372.00"]);
    assert_eq!(owed(&book, 2025, "md-income-tax"), "58.40");
    // A credit of 20,000 USD: at 60,900 USD of pay (0.2688: 5,376.00; tax 2,530) 2,846.00 is paid, at 60,901 none.
    let huge = "law helper\n  each year closing 04-15\n  count 20_000 USD as child-care-credit\n";
    let book = md("single", "1988-04-12", huge, &pay(2025, "60_900"));
    assert_eq!(figures(&book, 2025, &["md-care-credit", "md-state-tax", "md-refundable-care-credit"]), ["5376.00", "2530.00", "2846.00"]);
    let book = md("single", "1988-04-12", huge, &pay(2025, "60_901"));
    assert_eq!(figures(&book, 2025, &["md-refundable-care-credit"]), ["none"]);
}

#[test]
fn maryland_follows_the_federal_choice_to_itemize_and_leaves_an_ira_out_of_the_pension() {
    // Paid 80,000 USD with 12,000 USD of gifts: the federal return takes the standard deduction (15,750 USD), so Maryland's must be the standard
    // deduction, 3,350 USD ("You may claim itemized deductions on your Maryland return only if you claimed itemized deductions on your federal
    // return"): taxable 80,000 - 3,350 - 3,200 = 73,450. With 20,000 USD of gifts the federal return itemizes, and Maryland takes the larger,
    // the 20,000: taxable 80,000 - 20,000 - 3,200 = 56,800.
    let gifts = |amount: &str| md("single", "1988-04-12", "", &format!("{}2025-06-01 checking -> church {amount} USD\n", pay(2025, "80_000")));
    assert_eq!(figures(&gifts("12_000"), 2025, &["itemizes", "md-taxable-income"]), ["none", "73450.00"]);
    assert_eq!(figures(&gifts("20_000"), 2025, &["itemizes", "md-taxable-income"]), ["1", "56800.00"]);
    // A filer of 75 (born 1950) with 30,000 USD out of a traditional IRA and 10,000 USD out of a 401(k): the pension exclusion is for the 401(k)'s
    // 10,000 (the maximum 41,200 less no benefits), and the IRA's 30,000 is not part of it.
    let accounts = "  ira : traditional-ira\n  plan : 401k\n";
    let journal = "opening 2024-12-31\n  ira 50_000 USD\n  plan 30_000 USD\n2025-03-01 ira -> checking 30_000 USD\n2025-03-02 plan -> checking 10_000 USD\n";
    let book = resident("us/md", "md-person", &format!("  md-county montgomery\n{accounts}"), "single", "1950-06-15", "", journal);
    assert_eq!(figures(&book, 2025, &["distributions", "md-ira-distributions", "md-pension-exclusion"]), ["40000.00", "30000.00", "10000.00"]);
    // Money out of an IRA alone is no pension.
    let book = resident("us/md", "md-person", &format!("  md-county montgomery\n{accounts}"), "single", "1950-06-15", "", "opening 2024-12-31\n  ira 50_000 USD\n2025-03-01 ira -> checking 30_000 USD\n");
    assert_eq!(figures(&book, 2025, &["md-ira-distributions", "md-pension-exclusion"]), ["30000.00", "none"]);
}

// ─── Virginia ───────────────────────────────────────────────────────────────

fn va(filing: &str, born: &str, rest: &str, journal: &str) -> Book {
    resident("us/va", "person", "", filing, born, rest, journal)
}

fn va_paid(year: i32, wages: &str) -> Book {
    va("single", "1988-04-12", "", &pay(year, wages))
}

#[test]
fn virginia_takes_the_better_of_the_refundable_earned_income_credit_and_the_nonrefundable_ones() {
    // 2025: a single filer with a child (born 2015) paid 30,000 USD: the federal credit is 3,261 (4,328 less 15.98% of 6,675); Virginia's
    // refundable credit is 20%: 652.20. The tax: 30,000 - 8,750 - 2 x 930 = 19,390: 60 + 60 + 600 + 5.75% of 2,390 (137.42) = 857.42; owed 205.22.
    let book = va("single", "1988-04-12", &kid("kid", "2015-05-05"), &pay(2025, "30_000"));
    assert_eq!(figures(&book, 2025, &["earned-income-credit", "va-tax-before-credits", "va-refundable-credit", "va-income-tax"]), ["3261.00", "857.42", "652.20", "857.42"]);
    assert_eq!(owed(&book, 2025, "va-income-tax"), "205.22");
    // 2024: the refundable credit is 15% of the federal credit 3,046 (456.90); the nonrefundable one is 20% of it (609.20), more, and up to the
    // tax of 60 + 60 + 600 + 5.75% of 2,640 (151.80) = 871.80: 262.60 is owed.
    let book = va("single", "1988-04-12", &kid("kid", "2015-05-05"), &pay(2024, "30_000"));
    assert_eq!(figures(&book, 2024, &["earned-income-credit", "va-tax-before-credits", "va-nonrefundable-credit", "va-refundable-credit"]), ["3046.00", "871.80", "609.20", "none"]);
    assert_eq!(owed(&book, 2024, "va-income-tax"), "262.60");
    // A single filer paid 12,000 USD (2025) is under the poverty guideline of 15,650 USD: the credit for low-income individuals is 300 USD for
    // the one exemption, up to the tax of 46.40; the refundable credit is 20% of the federal 542 (108.40), more: the tax 46.40, owed -62.00.
    let book = va_paid(2025, "12_000");
    assert_eq!(figures(&book, 2025, &["va-low-income-credit", "va-refundable-earned-income-credit", "va-refundable-credit", "va-nonrefundable-credit", "va-income-tax"]), ["300.00", "108.40", "108.40", "none", "46.40"]);
    assert_eq!(owed(&book, 2025, "va-income-tax"), "-62.00");
    // A filer with an adult dependent (born 2000), two people: the guideline is 21,150 USD, and 21,000 USD is under it: 300 USD for each of the two
    // exemptions, 600, up to the tax of 389.50 (60 + 60 + 5% of 5,390): nothing is owed. No earned income credit: none for a filer without a
    // child over 19,104 USD.
    let book = va("single", "1988-04-12", &kid("adult", "2000-01-01"), &pay(2025, "21_000"));
    assert_eq!(figures(&book, 2025, &["va-low-income-credit", "va-nonrefundable-credit", "va-income-tax"]), ["600.00", "389.50", "none"]);
    let book = va("single", "1988-04-12", &kid("adult", "2000-01-01"), &pay(2025, "21_200"));
    assert_eq!(figures(&book, 2025, &["va-low-income-credit"]), ["none"], "over the guideline");
    // A filer 65 or older has the exemption for age, and so neither credit.
    let book = va("single", "1950-06-15", "", &pay(2025, "10_000"));
    assert_eq!(figures(&book, 2025, &["va-age-blind-exemption", "va-low-income-credit"]), ["800.00", "none"]);
}

#[test]
fn virginia_deducts_the_cost_of_care_and_takes_the_kind_of_deduction_the_federal_return_took() {
    // Paid 60,000 USD with a child of 5 and 4,000 USD of care: 3,000 count (code 101): 60,000 - 8,750 - 2 x 930 - 3,000 = 46,390.
    let journal = format!("{}2025-04-01 checking -> daycare 4_000 USD #childcare\n", pay(2025, "60_000"));
    let book = va("single", "1988-04-12", &kid("kid", "2020-05-05"), &journal);
    assert_eq!(figures(&book, 2025, &["va-care-deduction", "va-taxable-income"]), ["3000.00", "46390.00"]);
    // 12,000 USD of gifts under the federal standard deduction of 15,750 USD: the federal return takes it, so Virginia's does, 8,750 (the
    // itemized 12,000 is not taken): 80,000 - 8,750 - 930 = 70,320. With 20,000 USD of gifts the federal return itemizes, and so does Virginia's:
    // 80,000 - 20,000 - 930 = 59,070.
    let gifts = |amount: &str| va("single", "1988-04-12", "", &format!("{}2025-06-01 checking -> church {amount} USD\n", pay(2025, "80_000")));
    assert_eq!(figures(&gifts("12_000"), 2025, &["itemizes", "va-itemized", "va-taxable-income"]), ["none", "12000.00", "70320.00"]);
    assert_eq!(figures(&gifts("20_000"), 2025, &["itemizes", "va-itemized", "va-taxable-income"]), ["1", "20000.00", "59070.00"]);
    // A return that itemized federally itemizes in Virginia even for less than its standard deduction: 14,000 USD of Virginia tax paid and 2,000 USD
    // of gifts are 16,000 federally, over 15,750; Virginia takes the gifts and not the tax (line 18): 2,000 USD, under the 8,750 of the standard
    // deduction, and 80,000 - 2,000 - 930 = 77,070.
    let paid = va("single", "1988-04-12", "", &format!("{}2025-03-01 checking -> va-tax 14_000 USD\n2025-06-01 checking -> church 2_000 USD\n", pay(2025, "80_000")));
    assert_eq!(figures(&paid, 2025, &["itemizes", "va-itemized", "va-taxable-income"]), ["1", "2000.00", "77070.00"]);
}

#[test]
fn virginia_limits_the_itemized_deductions_over_its_threshold_by_3_percent_of_the_excess() {
    // 2025 single, threshold 332,700 USD. 500,000 USD of pay, 100,000 USD of gifts and 30,000 USD of property tax: Part A: line 1 is 130,000,
    // line 2 (the medical expenses and the investment interest) none, line 3 130,000, 80% of it 104,000; 3% of the 167,300 over the threshold is
    // 5,019; the smaller, 5,019, comes off: 124,981.
    let lines = format!("{}2025-05-01 checking -> county 30_000 USD\n2025-06-01 checking -> church 100_000 USD\n", pay(2025, "500_000"));
    let book = va("single", "1988-04-12", "", &lines);
    assert_eq!(figures(&book, 2025, &["va-itemized-total", "va-itemized-reduction", "va-itemized"]), ["130000.00", "5019.00", "124981.00"]);
    // With 20,000 USD of Virginia income tax paid: line 5a is the tax, 20,000 (within the cap of 40,000), line 1 150,000, 80% of it 120,000, the
    // smaller of it and 5,019 is 5,019; line 11 is 5,019 / 150,000 = 0.033; Part B: 20,000 less 20,000 x 0.033 (660) = 19,340 is line 18.
    // Line 19: 150,000 - 5,019 - 19,340 = 125,641.
    let taxed = format!("{lines}2025-03-01 checking -> va-tax 20_000 USD\n");
    let book = va("single", "1988-04-12", "", &taxed);
    assert_eq!(figures(&book, 2025, &["va-itemized-total", "va-itemized-income-tax", "va-itemized-reduction", "va-itemized"]), ["150000.00", "20000.00", "4359.00", "125641.00"]);
    // 900,000 USD of pay and 20,000 USD of gifts: 80% of 20,000 (16,000) is less than 3% of the 567,300 over (17,019): 4,000 is left.
    let book = va("single", "1988-04-12", "", &format!("{}2025-06-01 checking -> church 20_000 USD\n", pay(2025, "900_000")));
    assert_eq!(figures(&book, 2025, &["va-itemized-reduction", "va-itemized"]), ["16000.00", "4000.00"]);
    // The medical expenses are not limited: 400,000 USD of pay, 50,000 of gifts and 70,000 of medical bills (10% of the pay is 40,000: 30,000
    // count): line 1 is 80,000, line 2 30,000, line 3 50,000, 80% of it 40,000; 3% of 67,300 is 2,019: 77,981 is left.
    let book = va("single", "1988-04-12", "", &format!("{}2025-04-01 checking -> doctor-x 70_000 USD\n2025-06-01 checking -> church 50_000 USD\n", pay(2025, "400_000")));
    assert_eq!(figures(&book, 2025, &["va-itemized-reduction", "va-itemized"]), ["2019.00", "77981.00"]);
    // Under the threshold nothing is limited (332,700 exactly); 2024's is 323,650: 400,000 USD of pay and 100,000 of gifts lose 3% of 76,350.
    let book = va("single", "1988-04-12", "", &format!("{}2025-06-01 checking -> church 100_000 USD\n", pay(2025, "332_700")));
    assert_eq!(figures(&book, 2025, &["va-itemized-reduction", "va-itemized"]), ["none", "100000.00"]);
    let book = va("single", "1988-04-12", "", &format!("{}2024-06-01 checking -> church 100_000 USD\n", pay(2024, "400_000")));
    assert_eq!(figures(&book, 2024, &["va-itemized-reduction", "va-itemized"]), ["2290.50", "97709.50"]);
    // A surviving spouse has the threshold of a joint return: 399,200 USD in 2025, so 400,000 USD is 800 over, and 3% of it 24.
    let book = va("surviving-spouse", "1988-04-12", "", &format!("{}2025-06-01 checking -> church 100_000 USD\n", pay(2025, "400_000")));
    assert_eq!(figures(&book, 2025, &["va-itemized-reduction"]), ["24.00"]);
}
