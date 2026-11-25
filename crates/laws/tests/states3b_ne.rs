//! The northeastern states of the third round of the states: Connecticut, Rhode Island, Vermont, New Hampshire and Maine.
//!
//! The credits for families and the choice to itemize that each state follows from the federal return, the subtractions
//! and pension rules of Rhode Island, Vermont and Maine, the IRA part of Connecticut's pension subtraction and New
//! Hampshire's added exemptions, and the tax tables of Connecticut and Rhode Island. Each figure is worked by hand from the
//! figures the state's own forms print, through the federal laws (a book with pay, dependents and accounts), at more than one
//! income and family, and the rows of the tables are those the Department prints.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Code;
use axiom_testkit::*;

/// The things every resident has, for the books below: a bank, an employer, a day care, a church, a doctor, a county that
/// charges property tax, a pension fund, the Treasury and a fund to buy.
const THINGS: &str = "commodity VTI : fund\n  precision 4\ncommodity UST : treasury\n  precision 2\nentity acme : employer\nentity bigbank : bank\nentity daycare : org\nentity church #charity\nentity doctor-x : org\n  purpose medical\nentity county : government\n  purpose property-tax\nentity pension-fund : org\n";

/// A pension of a government, and military pay, which a book counts into the slots of Vermont and Maine, as well as a
/// pension into `distributions` (a state tally reads what a pension is, which a book cannot tell: the book says it).
const PENSIONS: &str = "purpose gov-pension : wages\nlaw gov-pension\n  on in\n  when purpose is #gov-pension\n  count amount as vt-government-retirement\npurpose military-pension : wages\nlaw military-pension\n  on in\n  when purpose is #military-pension\n  count amount as vt-military-retirement\n  count amount as me-military-retirement\n  count amount as distributions\n";

/// A resident of `system`, whose tax goes to `authority`, filing as `filing` (`joint` is a household of two): born
/// 1988-04-12 unless `born` says, with the `props` under the person, `kids` the days their dependents were born, and `extra`
/// after the entities. The person has a checking account, a brokerage, a 401(k), a traditional IRA and a Roth IRA
/// (established 2023-01-01).
struct Resident {
    system: String,
    authority: String,
    filing: String,
    born: String,
    props: String,
    kids: Vec<String>,
    extra: String,
}

impl Resident {
    fn new(system: &str, authority: &str, filing: &str) -> Resident {
        Resident { system: system.to_owned(), authority: authority.to_owned(), filing: filing.to_owned(), born: "1988-04-12".to_owned(), props: String::new(), kids: Vec::new(), extra: String::new() }
    }

    fn born(mut self, born: &str) -> Resident {
        self.born = born.to_owned();
        self
    }

    fn props(mut self, props: &str) -> Resident {
        self.props = props.to_owned();
        self
    }

    fn kids(mut self, kids: &[&str]) -> Resident {
        self.kids = kids.iter().map(|k| (*k).to_owned()).collect();
        self
    }

    /// `n` dependents born 2015-05-05.
    fn children(self, n: usize) -> Resident {
        self.kids(&vec!["2015-05-05"; n])
    }

    fn extra(mut self, extra: &str) -> Resident {
        self.extra = extra.to_owned();
        self
    }

    /// The book of `year`: pay of `wages` in February, `withheld` paid to the state in March, and the `lines` between.
    fn book(&self, year: i32, wages: &str, withheld: &str, lines: &str) -> Book {
        let Resident { system, authority, filing, born, props, kids, extra } = self;
        let (who, by) = if filing == "joint" {
            (
                format!("entity family : household\n  filing joint\n  lives {system}\nentity me : person\n  born {born}\n{props}  member family\nentity jo : person\n  born {born}\n  member family\nentity chase : bank\n  checking : deposit\n    owner family\n"),
                "family",
            )
        } else {
            (
                format!("entity me : person\n  born {born}\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n  fidelity : brokerage\n  retirement : 401k\n  ira : traditional-ira\n  roth : roth-ira\n    established 2023-01-01\n"),
                "me",
            )
        };
        let mut text = format!("base USD\nuse std\nuse us/401k\nuse us/ira\nuse {system}\n\n{who}{THINGS}{extra}");
        for (n, born) in kids.iter().enumerate() {
            text += &format!("entity kid-{n} : person\n  born {born}\n  claimed-by {by}\n");
        }
        let opening = if filing == "joint" { "" } else { "  retirement 300_000 USD\n  ira 200_000 USD\n" };
        let journal = format!("opening {}-12-31\n  checking 100_000 USD\n{opening}{year}-02-01 checking <- acme {wages} USD #wages\n{lines}{year}-03-01 checking -> {authority} {withheld} USD\n", year - 1);
        inline(&[("book.ax", &format!("{text}{journal}"))])
    }
}

fn closed(book: &Book, year: i32) -> Outcome {
    run(book, &format!("{}-12-31", year + 1)).1
}

/// The tallies of the year's return, as text, in the order asked.
#[track_caller]
fn tallies(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let outcome = closed(book, year);
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What is owed for the year under `name`, as text: negative is a refund.
#[track_caller]
fn owed(book: &Book, year: i32, name: &str) -> String {
    closed(book, year).owing(year, name).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

/// The missing figures the laws report for a year (a sourced return has none).
#[track_caller]
fn missing(book: &Book, year: i32) -> Vec<String> {
    closed(book, year).diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.clone()).collect()
}

/// A couple filing jointly in `system`, Alex born `alex` and Jordan born `jordan`, with the 401(k) and the IRA of each (Jordan's
/// owned by Jordan) and the `journal` of the year.
fn couple(system: &str, alex: &str, jordan: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us/401k\nuse us/ira\nuse {system}\n\nentity family : household\n  filing joint\n  lives {system}\nentity me : person\n  born {alex}\n  member family\nentity jordan : person\n  born {jordan}\n  member family\n\
         entity chase : bank\n  joint-checking : deposit\n    owner family\nentity fidelity : broker\n  me-401k : 401k\n    owner me\n  me-ira : traditional-ira\n    owner me\n  jo-401k : 401k\n    owner jordan\n  jo-ira : traditional-ira\n    owner jordan\n\
         entity acme : employer\n"
    );
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 100_000 USD\n  me-401k 300_000 USD\n  me-ira 100_000 USD\n  jo-ira 100_000 USD\n  jo-401k 300_000 USD\n{journal}"))])
}

// ─── Connecticut ────────────────────────────────────────────────────────────

const CT: (&str, &str) = ("us/ct", "ct-drs");

/// The tax of Connecticut, `ct-income-tax`, for a filer with `wages` of pay and nothing else.
fn ct_tax(filing: &str, year: i32, wages: &str) -> String {
    let book = Resident::new(CT.0, CT.1, filing).book(year, wages, "0", "");
    tally(&book, &closed(&book, year), year, "ct-income-tax")
}

#[test]
fn connecticut_taxes_by_the_departments_tables_for_income_of_102000_or_less() {
    // The 2025 Connecticut Income Tax Tables (https://portal.ct.gov/-/media/drs/forms/2025/income/2025-income-tax-tables.pdf),
    // "all exemptions and credits are included": each row is "more than" its first figure and "less than or equal to" its
    // second, so an adjusted gross income that is the second figure is in it. The rows printed, for single, married filing
    // jointly, married filing separately and head of household: (income, the four taxes).
    let rows = [
        (12_050, ["none", "none", "none", "none"]),
        (15_150, ["1.00", "none", "19.00", "none"]),
        (18_050, ["15.00", "none", "72.00", "none"]),
        (18_850, ["23.00", "none", "89.00", "none"]),
        (21_000, ["60.00", "none", "135.00", "10.00"]),
        (24_050, ["117.00", "none", "286.00", "30.00"]),
        // The tax of the schedule at the middle of 26,100 to 26,150 is 200.50 for a single filer, 201 to the dollar: the
        // table's, and the same at 27,550 to 27,600 (267.50: 268) and at 48,400 to 48,450 for a married filer who files
        // separately (1,755.50: 1,756), the ties that figuring each slice to the cent would round the other way.
        (26_150, ["201.00", "11.00", "458.00", "71.00"]),
        (27_600, ["268.00", "18.00", "568.00", "111.00"]),
        (30_000, ["360.00", "30.00", "746.00", "143.00"]),
        (40_000, ["1191.00", "208.00", "1394.00", "539.00"]),
        (41_050, ["1315.00", "272.00", "1437.00", "655.00"]),
        (48_450, ["1736.00", "548.00", "1756.00", "1277.00"]),
        (51_050, ["1851.00", "789.00", "2019.00", "1504.00"]),
        (56_000, ["2096.00", "1169.00", "2404.00", "1866.00"]),
        (102_000, ["5119.00", "4159.00", "5119.00", "4649.00"]),
    ];
    for (income, want) in rows {
        for (filing, want) in ["single", "joint", "separate", "head-of-household"].into_iter().zip(want) {
            assert_eq!(ct_tax(filing, 2025, &income.to_string()), want, "2025 {filing} {income}");
        }
    }
    // The 2024 tables print the same rows as 2025's where the two were read (the schedule did not change): 40,000, 60,000, 80,000.
    for (income, want) in [(40_000, ["1191.00", "208.00", "1394.00", "539.00"]), (60_000, ["2316.00", "1493.00", "2649.00", "2069.00"]), (80_000, ["3774.00", "2789.00", "3899.00", "3239.00"])] {
        for (filing, want) in ["single", "joint", "separate", "head-of-household"].into_iter().zip(want) {
            assert_eq!(ct_tax(filing, 2024, &income.to_string()), want, "2024 {filing} {income}");
        }
    }
    // Inside a row the tax is the row's: 39,951 and 40,000 are one row, and 40,001 the next (40,000 to 40,050: 1,234).
    assert_eq!(ct_tax("single", 2025, "39_951"), "1191.00");
    assert_eq!(ct_tax("single", 2025, "40_001"), "1234.00");
}

#[test]
fn connecticut_over_the_tables_figures_the_schedule_to_the_whole_dollar() {
    // 2025 single, 123,457: 200 + 1,800 + 2,750 + 6% of 23,457 (1,407.42) = 6,157.42; add-back 250 (over 101,500); recapture 25 for
    // each 5,000 or part over 105,000: 4 steps, 100; no credit: 6,507.42, 6,507.
    assert_eq!(ct_tax("single", 2025, "123_457"), "6507.00");
    // 2026 joint, 150,010: 400 + 3,600 + 5.5% of 50,010 (2,750.55) = 6,750.55; add-back 500 (over 145,500): 7,250.55: 7,251.
    assert_eq!(ct_tax("joint", 2026, "150_010"), "7251.00");
}

/// The federal earned income credit and Connecticut's, for `filing` with `kids` children born 2015, in `year`.
fn ct_credit(filing: &str, kids: usize, year: i32, wages: &str) -> Vec<String> {
    let book = Resident::new(CT.0, CT.1, filing).children(kids).book(year, wages, "0", "");
    tallies(&book, year, &["earned-income-credit", "ct-earned-income-credit"])
}

#[test]
fn connecticut_gives_40_percent_of_the_federal_earned_income_credit_and_from_2025_250_more_with_a_child() {
    // The federal credit is the Instructions for Form 1040's EIC Table (see tests/family.rs). 2025, one child, 20,000: 4,328;
    // 40% is 1,731.20: 1,731, and 250 for the child: 1,981.
    assert_eq!(ct_credit("head-of-household", 1, 2025, "20_000"), ["4328.00", "1981.00"]);
    // 2025, three children, 35,000: 5,587: 2,234.80: 2,235 and 250: 2,485. Two children joint, 40,000: 5,140: 2,056 and 250.
    assert_eq!(ct_credit("single", 3, 2025, "35_000"), ["5587.00", "2485.00"]);
    assert_eq!(ct_credit("joint", 2, 2025, "40_000"), ["5140.00", "2306.00"]);
    // No child: 649 at 9,000: 259.60: 260, and no 250.
    assert_eq!(ct_credit("single", 0, 2025, "9_000"), ["649.00", "260.00"]);
    // 2024: 40% only: one child, 40,000: 1,448: 579.20: 579.
    assert_eq!(ct_credit("head-of-household", 1, 2024, "40_000"), ["1448.00", "579.00"]);
    // 2026 (the statute, not the Department's forms): three children, 40,000: 4,833: 1,933.20: 1,933 and 250.
    assert_eq!(ct_credit("single", 3, 2026, "40_000"), ["4833.00", "2183.00"]);
    // Over the federal credit's income there is none.
    assert_eq!(ct_credit("head-of-household", 1, 2025, "60_000"), ["none", "none"]);
}

#[test]
fn connecticut_pays_the_earned_income_credit_beyond_the_tax() {
    // 2025 head of household, one child, 20,000 of pay: the tax by the table, the row 19,950 to 20,000, is 5 (19,000 exemption;
    // 975 taxable in the table's 19,975: 19.50, a quarter of it kept: 4.875); the credit 1,981 is paid: 5 - 1,981 = -1,976.
    let hoh = Resident::new(CT.0, CT.1, "head-of-household").children(1);
    let book = hoh.book(2025, "20_000", "0", "");
    assert_eq!(tallies(&book, 2025, &["ct-income-tax"]), ["5.00"]);
    assert_eq!(owed(&book, 2025, "ct-income-tax"), "-1976.00");
    // With 300 withheld, 300 more: -2,276.
    assert_eq!(owed(&hoh.book(2025, "20_000", "300", ""), 2025, "ct-income-tax"), "-2276.00");
}

/// A single filer born 1950 of Connecticut in `year`, with `wages` of pay and what `lines` says; the 401(k) and IRA are hers.
fn ct_retiree(year: i32, wages: &str, lines: &str) -> Book {
    Resident::new(CT.0, CT.1, "single").born("1950-06-15").book(year, wages, "0", lines)
}

#[test]
fn connecticut_subtracts_the_pension_whole_and_a_part_of_an_ira_by_the_year() {
    // 2025: 30,000 of pay, 20,000 out of the 401(k) and 10,000 out of the IRA: federal income 60,000, under 75,000: the pension 20,000
    // and 75% of the IRA 7,500 (Pension and Annuity Worksheet, line 2; the instructions of 2025): 27,500.
    let lines = |year: i32| format!("{year}-06-01 retirement -> checking 20_000 USD\n{year}-07-01 ira -> checking 10_000 USD\n");
    let book = ct_retiree(2025, "30_000", &lines(2025));
    assert_eq!(tallies(&book, 2025, &["distributions", "ct-ira-distributions", "ct-subtractions"]), ["30000.00", "10000.00", "27500.00"]);
    // 2024: 50% of the IRA: 20,000 + 5,000. 2026: all of it (the statute): 30,000.
    assert_eq!(tallies(&ct_retiree(2024, "30_000", &lines(2024)), 2024, &["ct-subtractions"]), ["25000.00"]);
    assert_eq!(tallies(&ct_retiree(2026, "30_000", &lines(2026)), 2026, &["ct-subtractions"]), ["30000.00"]);
    // 47,500 of pay: federal income 77,500, 2,500 over 75,000: the second step of the table, .70 of the 27,500: 19,250 (2025).
    assert_eq!(tallies(&ct_retiree(2025, "47_500", &lines(2025)), 2025, &["agi", "ct-subtractions"]), ["77500.00", "19250.00"]);
    // 70,000 of pay: 100,000 and over, none.
    assert_eq!(tallies(&ct_retiree(2025, "70_000", &lines(2025)), 2025, &["agi", "ct-subtractions"]), ["100000.00", "none"]);
}

#[test]
fn connecticut_counts_a_conversion_as_the_ira_and_leaves_a_roth_ira_out() {
    // A conversion of 5,000 from the traditional IRA to the Roth IRA is income (Form 1040, line 4b), subtracted as IRA income at
    // 75%: 3,750. 2,000 of earnings of a Roth IRA that is not qualified (established 2023-01-01) are income, and are no part of
    // the pension: "Distributions from Roth IRAs" are left out of the worksheet's amounts.
    let lines = "2025-01-15 checking -> roth 10_000 USD\n2025-06-30 roth = 12_000 USD via market\n2025-07-01 roth -> checking 12_000 USD\n2025-09-01 ira -> roth 5_000 USD\n";
    let book = ct_retiree(2025, "30_000", lines);
    assert_eq!(tallies(&book, 2025, &["distributions", "ct-ira-distributions", "ct-roth-distributions", "ct-subtractions"]), ["7000.00", "5000.00", "2000.00", "3750.00"]);
    // The same 2,000 with no IRA: nothing is subtracted.
    let lines = "2025-01-15 checking -> roth 10_000 USD\n2025-06-30 roth = 12_000 USD via market\n2025-07-01 roth -> checking 12_000 USD\n";
    assert_eq!(tallies(&ct_retiree(2025, "30_000", lines), 2025, &["distributions", "ct-subtractions"]), ["2000.00", "none"]);
}

#[test]
fn connecticut_joint_filers_have_their_own_table_for_the_pension() {
    // Joint, 100,000 or more of federal income: the pension phases out in steps of 5,000: 104,000 is the first step, .85. Alex (born
    // 1950) takes 30,000 from a 401(k) and 10,000 from an IRA, with 64,000 of pay: federal income 104,000; the subtraction .85 of
    // 30,000 + 75% of 10,000 = 37,500: 31,875.
    let journal = "2025-02-01 joint-checking <- acme 64_000 USD #wages\n2025-06-01 me-401k -> joint-checking 30_000 USD\n2025-07-01 me-ira -> joint-checking 10_000 USD\n";
    let book = couple(CT.0, "1950-03-04", "1951-02-02", journal);
    assert_eq!(tallies(&book, 2025, &["agi", "ct-subtractions"]), ["104000.00", "31875.00"]);
}

// ─── Rhode Island ───────────────────────────────────────────────────────────

const RI: (&str, &str) = ("us/ri", "ri-dot");

/// The Rhode Island taxable income and tax of a single filer whose taxable income is `taxable`, by the deduction and the
/// exemption of `year`.
fn ri_row(year: i32, taxable: i32) -> Vec<String> {
    let allowances = if year == 2024 { 10_550 + 4_950 } else { 10_900 + 5_100 };
    let book = Resident::new(RI.0, RI.1, "single").book(year, &(taxable + allowances).to_string(), "0", "");
    tallies(&book, year, &["ri-taxable-income", "ri-income-tax"])
}

#[test]
fn rhode_island_taxes_by_the_divisions_tax_table_under_100000_and_by_the_worksheet_over_it() {
    // The Rhode Island Tax Tables of 2025 and 2024 (tax.ri.gov, "2025 RI Tax Tables" and "2024 RI Tax Tables Complete"; "At least ... But less than ... Tax"): the tax at
    // the middle of the 50 USD row, to the dollar. 2025: (taxable income at least, the tax printed). The taxable income is 10 over.
    for (at_least, printed) in [
        (1_000, "38.00"),
        (4_000, "151.00"),
        (25_300, "950.00"), // the sample of the table's page: "The tax amount shown in the column TAX is $950.00"
        (30_000, "1126.00"),
        (42_000, "1576.00"),
        (45_000, "1688.00"),
        (56_000, "2101.00"),
        (65_000, "2438.00"),
        (79_900, "2997.00"),
        (80_000, "3002.00"),
        (85_000, "3240.00"),
        (90_000, "3477.00"),
        (95_000, "3715.00"),
        (99_950, "3950.00"),
    ] {
        assert_eq!(ri_row(2025, at_least + 10), [format!("{}.00", at_least + 10), printed.to_owned()], "2025 {at_least}");
    }
    for (at_least, printed) in [(20_000, "751.00"), (50_000, "1876.00"), (60_000, "2251.00"), (77_450, "2906.00"), (85_000, "3264.00"), (99_950, "3974.00")] {
        assert_eq!(ri_row(2024, at_least + 10)[1], printed, "2024 {at_least}");
    }
    // The first row, 0 to 50, prints no tax ("0 50 0"), and the second, 50 to 100, 3 (the middle, 75, is 2.81).
    assert_eq!(ri_row(2025, 10)[1], "none");
    assert_eq!(ri_row(2025, 60)[1], "3.00");
    assert_eq!(ri_row(2024, 10)[1], "none");
    // 100,000 and over, the Tax Computation Worksheet (the schedule), to a whole dollar: 2025, 150,000: 2,996.25 + 4.75% of 70,100
    // (3,329.75) = 6,326; 150,010: 6,326.475: 6,326.
    assert_eq!(ri_row(2025, 150_000)[1], "6326.00");
    assert_eq!(ri_row(2025, 150_010)[1], "6326.00");
}

#[test]
fn rhode_island_gives_16_percent_of_the_federal_earned_income_credit_beyond_the_tax() {
    // 2025 head of household, two children, 30,000: the federal credit 5,746 (EIC Table); 16% is 919.36: 919. The deduction 16,350 and
    // three exemptions 15,300 leave nothing to tax: 0 - 919.
    let book = Resident::new(RI.0, RI.1, "head-of-household").children(2).book(2025, "30_000", "0", "");
    assert_eq!(tallies(&book, 2025, &["earned-income-credit", "ri-earned-income-credit", "ri-income-tax"]), ["5746.00", "919.00", "none"]);
    assert_eq!(owed(&book, 2025, "ri-income-tax"), "-919.00");
    // 2024, one child, 40,000: 1,448; 16%: 231.68: 232. Deduction 15,850 and two exemptions 9,900: 14,250 taxable, the row 14,250 to
    // 14,300, taxed at 14,275: 535.31: 535; 535 - 232 = 303.
    let book = Resident::new(RI.0, RI.1, "head-of-household").children(1).book(2024, "40_000", "0", "");
    assert_eq!(tallies(&book, 2024, &["ri-earned-income-credit", "ri-income-tax"]), ["232.00", "535.00"]);
    assert_eq!(owed(&book, 2024, "ri-income-tax"), "303.00");
}

#[test]
fn rhode_island_takes_25_percent_of_the_federal_credit_for_care_off_the_tax_and_not_below_nothing() {
    let care = |wages: &str| Resident::new(RI.0, RI.1, "head-of-household").kids(&["2020-05-05"]).book(2025, wages, "0", "2025-04-01 checking -> daycare 4_000 USD #childcare\n");
    // 2025, 60,000: 20% of the 3,000 that counts, 600 (Form 2441); 25%: 150. Taxable 60,000 - 16,350 - 10,200 = 33,450: the row 33,450
    // to 33,500, taxed at 33,475: 1,255.31: 1,255; less 150: 1,105.
    assert_eq!(tallies(&care("60_000"), 2025, &["child-care-credit", "ri-child-care-credit", "ri-income-tax"]), ["600.00", "150.00", "1105.00"]);
    // 28,000: the federal credit is 28% of 3,000, 840, but not more than the federal tax, 10% of 28,000 - 23,625 = 4,375: 437.50 (the
    // credit is not refundable); 25% is 109.375: 109. Taxable 1,450: the row 1,450 to 1,500, taxed at 1,475: 55.31: 55; the credit is
    // 55, and the tax none.
    assert_eq!(tallies(&care("28_000"), 2025, &["child-care-credit", "ri-child-care-credit", "ri-income-tax"]), ["437.50", "109.00", "none"]);
}

/// A single filer of Rhode Island born `born`, with `wages` of pay, 30,000 out of the 401(k), 20,000 out of the IRA and 12,000 of
/// Social Security, in `year`.
fn ri_retiree(born: &str, year: i32, wages: &str) -> Book {
    let lines = format!("{year}-06-01 retirement -> checking 30_000 USD\n{year}-07-01 ira -> checking 20_000 USD\n{year}-04-01 checking <- social-security-administration 12_000 USD\n");
    Resident::new(RI.0, RI.1, "single").born(born).book(year, wages, "0", &lines)
}

#[test]
fn rhode_island_takes_the_pension_and_social_security_off_for_a_filer_of_full_retirement_age_not_the_ira() {
    // 2025, born 1950, 20,000 of pay, 30,000 of 401(k), 20,000 of IRA, 12,000 of Social Security (10,200 taxed: 85%): federal income
    // 80,200, under 107,000. The pension modification takes the 30,000 (the IRA "does not qualify"), the Social Security
    // modification the 10,200: 40,200. 40,000 less the deduction 10,900 and the exemption 5,100: 24,000; the row 24,000 to
    // 24,050, taxed at 24,025: 900.94: 901.
    let book = ri_retiree("1950-06-15", 2025, "20_000");
    assert_eq!(tallies(&book, 2025, &["agi", "ri-pension-distributions", "ri-subtractions", "ri-taxable-income", "ri-income-tax"]), ["80200.00", "30000.00", "40200.00", "24000.00", "901.00"]);
    // 2024: the pension is taken up to 20,000 (and the Social Security, 10,200).
    assert_eq!(tallies(&ri_retiree("1950-06-15", 2024, "20_000"), 2024, &["ri-subtractions"]), ["30200.00"]);
    // The cap is 50,000 for 2025: 60,000 out of the 401(k) gives 50,000.
    let book = Resident::new(RI.0, RI.1, "single").born("1950-06-15").book(2025, "20_000", "0", "2025-06-01 retirement -> checking 60_000 USD\n");
    assert_eq!(tallies(&book, 2025, &["ri-subtractions"]), ["50000.00"]);
}

#[test]
fn rhode_island_asks_the_age_of_each_year_and_an_income_under_the_limit() {
    // Full retirement age is reached by those born on or before May 1, 1958 (2024), March 1, 1959 (2025) and January 1, 1960 (2026):
    // the day after is not. 2024: the pension up to 20,000 and the Social Security 10,200: 30,200; 2025 and 2026: 40,200 (2026 has
    // no row of the cap and the limit: 2025's are used).
    for (year, born, takes) in [
        (2024, "1958-05-01", "30200.00"),
        (2024, "1958-05-02", "none"),
        (2025, "1959-03-01", "40200.00"),
        (2025, "1959-03-02", "none"),
        (2026, "1960-01-01", "40200.00"),
        (2026, "1960-01-02", "none"),
    ] {
        assert_eq!(tallies(&ri_retiree(born, year, "20_000"), year, &["ri-subtractions"]), [takes], "{year} {born}");
    }
    // The limit: 107,000 of federal income and no more for the pension (2025): 77,000 of pay and 30,000 of 401(k) are 107,000: 30,000 is
    // taken; 77,001, 107,001: none.
    let lines = "2025-06-01 retirement -> checking 30_000 USD\n";
    let at = Resident::new(RI.0, RI.1, "single").born("1950-06-15").book(2025, "77_000", "0", lines);
    assert_eq!(tallies(&at, 2025, &["agi", "ri-subtractions"]), ["107000.00", "30000.00"]);
    let over = Resident::new(RI.0, RI.1, "single").born("1950-06-15").book(2025, "77_001", "0", lines);
    assert_eq!(tallies(&over, 2025, &["agi", "ri-subtractions"]), ["107001.00", "none"]);
}

#[test]
fn rhode_island_modifies_for_each_spouse_by_the_age_and_the_benefits_of_each() {
    // A couple: Alex born 1957, Jordan born 1965 (not yet of full retirement age in 2025); 30,000 of pay; Alex takes 30,000 out of
    // a 401(k) and 10,000 out of an IRA, Jordan 8,000 out of a 401(k) and 5,000 out of an IRA; 20,000 of Social Security, Alex's: 17,000
    // taxed. Federal income 100,000, under 133,750. The pension modification is Alex's 30,000 (not Jordan's, not the IRAs); the Social
    // Security is all Alex's: 17,000. 47,000; less the deduction 21,800 and two exemptions 10,200: 21,000 taxable, the row 21,000
    // to 21,050, taxed at 21,025: 788.44: 788.
    let journal = |benefits: &str| {
        format!("2025-02-01 joint-checking <- acme 30_000 USD #wages\n2025-06-01 me-401k -> joint-checking 30_000 USD\n2025-06-02 jo-401k -> joint-checking 8_000 USD\n2025-07-01 me-ira -> joint-checking 10_000 USD\n2025-08-01 jo-ira -> joint-checking 5_000 USD\n{benefits}")
    };
    let alex = journal("2025-04-01 joint-checking <- social-security-administration 20_000 USD for me\n");
    let book = couple(RI.0, "1957-01-01", "1965-01-01", &alex);
    assert_eq!(tallies(&book, 2025, &["agi", "ri-pension-distributions", "ri-subtractions", "ri-taxable-income", "ri-income-tax"]), ["100000.00", "38000.00", "47000.00", "21000.00", "788.00"]);
    // The benefits shared 12,000 to Alex and 8,000 to Jordan: Alex's are 0.6 of the benefits: 0.6 of 17,000 is 10,200: 40,200.
    let split = journal("2025-04-01 joint-checking <- social-security-administration 12_000 USD for me\n2025-04-02 joint-checking <- social-security-administration 8_000 USD for jordan\n");
    assert_eq!(tallies(&couple(RI.0, "1957-01-01", "1965-01-01", &split), 2025, &["ri-subtractions"]), ["40200.00"]);
    // Benefits not said to be anyone's are shared by the filers alike: half is Alex's, 8,500: 38,500.
    let alike = journal("2025-04-01 joint-checking <- social-security-administration 20_000 USD\n");
    assert_eq!(tallies(&couple(RI.0, "1957-01-01", "1965-01-01", &alike), 2025, &["ri-subtractions"]), ["38500.00"]);
    // Both of full retirement age: the pensions of both, 38,000, and all of the Social Security, 17,000.
    assert_eq!(tallies(&couple(RI.0, "1957-01-01", "1957-06-01", &alike), 2025, &["ri-subtractions"]), ["55000.00"]);
}

// ─── Vermont ────────────────────────────────────────────────────────────────

const VT: (&str, &str) = ("us/vt", "vt-dtax");

#[test]
fn vermont_gives_38_percent_of_the_federal_earned_income_credit_and_all_of_it_from_2025_to_a_filer_with_no_child() {
    // The federal credits are the Instructions for Form 1040's EIC Table (see tests/family.rs): (year, filing, children, pay, the
    // federal credit, Vermont's).
    for (year, filing, kids, wages, federal, state) in [
        // 2025, one child, 20,000: 38% of 4,328 is 1,644.64: 1,645 (Schedule IN-112, Part II, lines 5 to 7).
        (2025, "head-of-household", 1, "20_000", "4328.00", "1645.00"),
        // Three children, 35,000: 5,587; 2,123.06.
        (2025, "single", 3, "35_000", "5587.00", "2123.00"),
        // No child, 2025: "If Line 5 is zero, enter the amount from Line 6": all of 649.
        (2025, "single", 0, "9_000", "649.00", "649.00"),
        // 2024: 38% for every filer: one child, 40,000: 1,448: 550.24; no child, 9,000: the 632 that 7.65% of 8,260 is: 240.16.
        (2024, "head-of-household", 1, "40_000", "1448.00", "550.00"),
        (2024, "single", 0, "9_000", "632.00", "240.00"),
    ] {
        let book = Resident::new(VT.0, VT.1, filing).children(kids).book(year, wages, "0", "");
        assert_eq!(tallies(&book, year, &["earned-income-credit", "vt-earned-income-credit"]), [federal, state], "{year} {filing} {kids} {wages}");
    }
}

#[test]
fn vermont_gives_a_child_tax_credit_for_each_young_child_less_20_for_each_1000_over_125000() {
    let credit = |year: i32, kids: &[&str], wages: &str| tallies(&Resident::new(VT.0, VT.1, "single").kids(kids).book(year, wages, "0", ""), year, &["vt-child-tax-credit"]);
    // 2025: 1,000 for the child born 2021 (the one born 2013 is not young): to 125,000; 125,001 to 126,000: 980 (the table of
    // Schedule IN-112); 130,500, 6 steps: 880; 174,000: 20; 174,001 and over: none.
    let kids = ["2021-03-03", "2013-01-01"];
    assert_eq!(credit(2025, &kids, "125_000"), ["1000.00"]);
    assert_eq!(credit(2025, &kids, "125_001"), ["980.00"]);
    assert_eq!(credit(2025, &kids, "130_500"), ["880.00"]);
    assert_eq!(credit(2025, &kids, "174_000"), ["20.00"]);
    assert_eq!(credit(2025, &kids, "174_001"), ["none"]);
    // Two young children: twice that.
    assert_eq!(credit(2025, &["2021-03-03", "2024-02-02"], "130_500"), ["1760.00"]);
    // Born 2019 or after for both years ("Qualifying children are those born between 2019 and 2024", "2019 and 2025"): 2018-12-31
    // is not, 2019-01-01 is.
    for year in [2024, 2025] {
        assert_eq!(credit(year, &["2018-12-31"], "50_000"), ["none"], "{year}");
        assert_eq!(credit(year, &["2019-01-01"], "50_000"), ["1000.00"], "{year}");
    }
}

#[test]
fn vermont_gives_72_percent_of_the_federal_credit_for_care() {
    // 2025 and 2024, head of household, one child born 2020, 4,000 of care, 40,000: 22% of the 3,000 that counts, 660 (Form 2441);
    // 72% is 475.20: 475.
    for year in [2024, 2025] {
        let book = Resident::new(VT.0, VT.1, "head-of-household").kids(&["2020-05-05"]).book(year, "40_000", "0", &format!("{year}-04-01 checking -> daycare 4_000 USD #childcare\n"));
        assert_eq!(tallies(&book, year, &["child-care-credit", "vt-child-care-credit"]), ["660.00", "475.00"], "{year}");
    }
}

#[test]
fn vermont_pays_the_credits_beyond_the_tax_and_the_charity_credit_only_within_it() {
    // 2025 head of household, two children (one born 2021), 30,000 of pay, 3,000 of care and 1,000 given to the church.
    let book = Resident::new(VT.0, VT.1, "head-of-household").kids(&["2021-05-05", "2012-05-05"]).book(2025, "30_000", "500", "2025-04-01 checking -> daycare 3_000 USD #childcare\n2025-05-01 checking -> church 1_000 USD\n");
    // The allowances: 11,450 + 3 x 5,300 = 27,350; taxable 2,650: 3.35% is 88.775 (88.78 to the cent); the gift's credit is 5%: 50;
    // 38.78 after it. Credits: 2,183 (5,746 at 38%), 1,000 (the child born 2021), 459 (72% of 637.50): 38.78 - 500 - 2,183 - 1,000 -
    // 459 = -4,103.22.
    assert_eq!(tallies(&book, 2025, &["vt-allowances", "vt-taxable-income", "vt-income-tax", "vt-earned-income-credit", "vt-child-tax-credit", "vt-child-care-credit"]), ["27350.00", "2650.00", "38.78", "2183.00", "1000.00", "459.00"]);
    assert_eq!(owed(&book, 2025, "vt-income-tax"), "-4103.22");
}

/// A single filer of Vermont born 1955, with `wages` of pay and what `lines` says; `PENSIONS` are the laws that tell the
/// pensions of governments from the rest.
fn vt_retiree(year: i32, wages: &str, lines: &str) -> Book {
    Resident::new(VT.0, VT.1, "single").born("1955-06-15").extra(PENSIONS).book(year, wages, "0", lines)
}

#[test]
fn vermont_exempts_the_taxable_social_security_whole_under_the_income_and_in_part_to_the_end_of_the_phase_out() {
    let benefits = |year: i32| format!("{year}-04-01 checking <- social-security-administration 12_000 USD\n");
    // 2025: 20,000 of pay, 10,000 out of the 401(k) and 12,000 of benefits: provisional income 36,000, 6,200 of benefits taxed (85% of
    // the 2,000 over 34,000 and 4,500): federal income 36,200, under 55,000: the whole 6,200.
    let lines = format!("2025-06-01 retirement -> checking 10_000 USD\n{}", benefits(2025));
    assert_eq!(tallies(&vt_retiree(2025, "20_000", &lines), 2025, &["agi", "taxable-social-security", "vt-subtractions"]), ["36200.00", "6200.00", "6200.00"]);
    // 52,000 of pay: provisional 58,000, 10,200 taxed: 62,200: between 55,000 and 65,000: (65,000 - 62,200) / 10,000 = .28 of it: 2,856.
    assert_eq!(tallies(&vt_retiree(2025, "52_000", &benefits(2025)), 2025, &["agi", "vt-subtractions"]), ["62200.00", "2856.00"]);
    // 2024: whole under 50,000 and none from 60,000: 45,000 of pay: 55,200: (60,000 - 55,200) / 10,000 = .48 of 10,200: 4,896; 52,000: none.
    assert_eq!(tallies(&vt_retiree(2024, "45_000", &benefits(2024)), 2024, &["agi", "vt-subtractions"]), ["55200.00", "4896.00"]);
    assert_eq!(tallies(&vt_retiree(2024, "52_000", &benefits(2024)), 2024, &["vt-subtractions"]), ["none"]);
    // A joint return has its own limits (70,000 and 80,000 in 2025): 62,200 is whole.
    let journal = "2025-02-01 joint-checking <- acme 52_000 USD #wages\n2025-04-01 joint-checking <- social-security-administration 12_000 USD\n";
    assert_eq!(tallies(&couple(VT.0, "1950-03-04", "1951-02-02", journal), 2025, &["agi", "vt-subtractions"]), ["62200.00", "10200.00"]);
}

#[test]
fn vermont_takes_the_larger_of_social_security_and_up_to_10000_of_a_governments_pension() {
    // 20,000 of pay, 15,000 of a government's pension and 6,000 of benefits (5,100 taxed): federal income 40,100, whole: the Social
    // Security 5,100, or the pension up to 10,000: the larger, 10,000.
    let lines = "2025-04-01 checking <- pension-fund 15_000 USD #gov-pension\n2025-04-02 checking <- social-security-administration 6_000 USD\n";
    assert_eq!(tallies(&vt_retiree(2025, "20_000", lines), 2025, &["agi", "vt-government-retirement", "vt-subtractions"]), ["40100.00", "15000.00", "10000.00"]);
}

#[test]
fn vermont_exempts_military_retirement_by_the_income_from_2025_and_as_a_pension_before() {
    let military = |year: i32| format!("{year}-04-01 checking <- pension-fund 30_000 USD #military-pension\n");
    // 2025: all of it up to 125,000 of federal income: 40,000 + 30,000 = 70,000: 30,000. 150,000: (175,000 - 150,000) / 50,000 = .5:
    // 15,000. 175,000: none.
    assert_eq!(tallies(&vt_retiree(2025, "40_000", &military(2025)), 2025, &["agi", "vt-subtractions"]), ["70000.00", "30000.00"]);
    assert_eq!(tallies(&vt_retiree(2025, "120_000", &military(2025)), 2025, &["agi", "vt-subtractions"]), ["150000.00", "15000.00"]);
    assert_eq!(tallies(&vt_retiree(2025, "145_000", &military(2025)), 2025, &["vt-subtractions"]), ["none"]);
    // 2024: one of the pensions of governments, up to 10,000 and under 50,000 of income for the whole: 15,000 + 30,000 = 45,000: 10,000;
    // 70,000: none.
    assert_eq!(tallies(&vt_retiree(2024, "15_000", &military(2024)), 2024, &["agi", "vt-subtractions"]), ["45000.00", "10000.00"]);
    assert_eq!(tallies(&vt_retiree(2024, "40_000", &military(2024)), 2024, &["vt-subtractions"]), ["none"]);
}

#[test]
fn vermont_deducts_medical_expenses_only_with_the_federal_itemized_deductions() {
    let paid = |medical: &str| Resident::new(VT.0, VT.1, "single").book(2025, "90_000", "0", &format!("2025-04-01 checking -> doctor-x {medical} USD\n"));
    // 19,750 paid: Schedule A, line 4 is 13,000 (over 7.5% of 90,000, 6,750), under the standard deduction 15,750: the federal return
    // does not itemize, and Vermont gives no medical deduction.
    assert_eq!(tallies(&paid("19_750"), 2025, &["medical-expenses", "itemizes", "vt-subtractions"]), ["13000.00", "none", "none"]);
    // 23,750 paid: line 4 is 17,000, over 15,750: the return itemizes. The deduction is that less the standard deduction 7,650 and the
    // exemption 5,300 (line 6): 4,050.
    assert_eq!(tallies(&paid("23_750"), 2025, &["medical-expenses", "itemizes", "vt-allowances", "vt-subtractions"]), ["17000.00", "1", "12950.00", "4050.00"]);
}

#[test]
fn vermont_excludes_5000_of_the_long_term_gain_and_never_more_than_40_percent_of_federal_taxable_income() {
    // 100 VTI bought at 100 and sold at 180 in 2025: 8,000 of long-term gain; 50,000 of pay: the flat exclusion, 5,000.
    let sold = |price: &str, wages: &str| Resident::new(VT.0, VT.1, "single").book(2025, wages, "0", &format!("2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2025-03-02 fidelity 100 VTI -> checking @ {price} USD\n"));
    assert_eq!(tallies(&sold("180.00", "50_000"), 2025, &["net-long-term-gains", "vt-capital-gains-exclusion", "vt-subtractions"]), ["8000.00", "5000.00", "5000.00"]);
    // 3,000 of gain: all of it.
    assert_eq!(tallies(&sold("130.00", "50_000"), 2025, &["vt-capital-gains-exclusion"]), ["3000.00"]);
    // 12,000 of pay and 5,000 of gain: federal taxable income 17,000 - 15,750 = 1,250; 40% is 500.
    assert_eq!(tallies(&sold("150.00", "12_000"), 2025, &["taxable-income", "vt-capital-gains-exclusion"]), ["1250.00", "500.00"]);
    // A loss has none.
    assert_eq!(tallies(&sold("90.00", "50_000"), 2025, &["vt-capital-gains-exclusion"]), ["none"]);
}

#[test]
fn vermont_takes_the_interest_of_united_states_obligations_off_the_income_and_off_the_minimum_tax() {
    // 2025 single, 160,000 of pay and 10,000 of Treasury interest: federal income 170,000; the interest comes off (line 7): 160,000 less
    // 7,650 and 5,300: 147,050 taxable: 1,654.90 + 6.6% of 70,300 (4,639.80) + 7.6% of 27,350 (2,078.60) = 8,373.30, over the minimum, 3%
    // of 170,000 less 10,000: 4,800.
    let book = Resident::new(VT.0, VT.1, "single").book(2025, "160_000", "0", "2025-03-01 checking <- UST 10_000 USD\n");
    assert_eq!(tallies(&book, 2025, &["agi", "us-obligation-interest", "vt-taxable-income", "vt-income-tax"]), ["170000.00", "10000.00", "147050.00", "8373.30"]);
}

// ─── New Hampshire ──────────────────────────────────────────────────────────

const NH: (&str, &str) = ("us/nh", "nh-dra");

#[test]
fn new_hampshire_adds_1200_to_the_exemption_for_each_of_age_blindness_and_disability() {
    let income = "2024-06-30 checking <- bigbank 4_000 USD #interest\n2024-07-01 checking <- bigbank 2_000 USD #dividend\n";
    let figures = |r: &Resident| tallies(&r.book(2024, "1_000", "0", income), 2024, &["nh-taxable-income", "nh-income-tax"]);
    // 6,000 of interest and dividends, a filer under 65 with none of the conditions: 6,000 - 2,400 = 3,600 at 3%: 108.
    assert_eq!(figures(&Resident::new(NH.0, NH.1, "single")), ["3600.00", "108.00"]);
    // 70: 1,200 more: 2,400, 72. Blind as well: 1,200 more: 1,200, 36. Disabled and under 65: 1,200 more: 2,400.
    assert_eq!(figures(&Resident::new(NH.0, NH.1, "single").born("1954-02-02")), ["2400.00", "72.00"]);
    assert_eq!(figures(&Resident::new(NH.0, NH.1, "single").born("1954-02-02").props("  blind true\n")), ["1200.00", "36.00"]);
    assert_eq!(figures(&Resident::new(NH.0, NH.1, "single").props("  disabled true\n")), ["2400.00", "72.00"]);
    // A disabled filer of 65 has the exemption for age only.
    assert_eq!(figures(&Resident::new(NH.0, NH.1, "single").born("1954-02-02").props("  disabled true\n")), ["2400.00", "72.00"]);
    // A joint return, 10,000: 4,800 and, "if either or both taxpayers are 65 years of age or older", 1,200 once, though both are: 4,000, 120.
    let joint = Resident::new(NH.0, NH.1, "joint").born("1954-02-02");
    let income = "2024-06-30 checking <- bigbank 6_000 USD #interest\n2024-07-01 checking <- bigbank 4_000 USD #dividend\n";
    assert_eq!(tallies(&joint.book(2024, "1_000", "0", income), 2024, &["nh-taxable-income", "nh-income-tax"]), ["4000.00", "120.00"]);
    // 2025: repealed.
    let after = "2025-06-30 checking <- bigbank 4_000 USD #interest\n";
    assert_eq!(tallies(&Resident::new(NH.0, NH.1, "single").born("1954-02-02").book(2025, "1_000", "0", after), 2025, &["nh-taxable-income", "nh-income-tax"]), ["none", "none"]);
}

// ─── Maine ──────────────────────────────────────────────────────────────────

const ME: (&str, &str) = ("us/me", "me-mrs");

#[test]
fn maine_itemizes_only_when_the_federal_return_does() {
    // 2024: 90,000 of pay and 30,000 of property tax paid to the county: the federal return takes the 10,000 the cap allows, under the
    // standard deduction 14,600, and does not itemize; Maine's Schedule 2 would have all 30,000 (the property tax in whole), but "if you
    // use the standard deduction on your federal return, you must use the Maine standard deduction": 14,600. 90,000 - 14,600 - 5,000.
    let book = Resident::new(ME.0, ME.1, "single").book(2024, "90_000", "0", "2024-05-01 checking -> county 30_000 USD\n");
    assert_eq!(tallies(&book, 2024, &["itemized", "itemizes", "me-itemized", "me-taxable-income"]), ["10000.00", "none", "30000.00", "70400.00"]);
    // 2025: 12,000 to a doctor (5,250 over 7.5%), 6,000 of property tax and 20,000 to charity: 31,250, over the federal standard
    // deduction 15,750: it itemizes, and Maine takes its 31,250 (all but the medical expenses within the ceiling 36,300) for the standard
    // 15,000: 90,000 - 31,250 - 5,150.
    let lines = "2025-04-01 checking -> doctor-x 12_000 USD\n2025-05-01 checking -> county 6_000 USD\n2025-06-01 checking -> church 20_000 USD\n";
    let book = Resident::new(ME.0, ME.1, "single").book(2025, "90_000", "0", lines);
    assert_eq!(tallies(&book, 2025, &["itemizes", "me-itemized", "me-taxable-income"]), ["1", "31250.00", "53600.00"]);
    // 16,000 paid to Maine for income tax: the federal return itemizes (16,000 over 15,750), but Schedule 2 takes the income taxes out:
    // nothing, and the standard deduction 15,000 stays.
    let book = Resident::new(ME.0, ME.1, "single").book(2025, "90_000", "16_000", "");
    assert_eq!(tallies(&book, 2025, &["itemizes", "me-itemized", "me-taxable-income"]), ["1", "none", "69850.00"]);
}

#[test]
fn maine_gives_25_percent_of_the_federal_earned_income_credit_and_50_percent_to_a_filer_with_no_child() {
    for (year, filing, kids, wages, federal, state) in [
        (2025, "head-of-household", 2, "30_000", "5746.00", "1436.50"),
        (2025, "single", 0, "9_000", "649.00", "324.50"),
        (2024, "head-of-household", 1, "40_000", "1448.00", "362.00"),
        (2024, "single", 0, "9_000", "632.00", "316.00"),
        (2026, "single", 3, "40_000", "4833.00", "1208.25"),
    ] {
        let book = Resident::new(ME.0, ME.1, filing).children(kids).book(year, wages, "0", "");
        assert_eq!(tallies(&book, year, &["earned-income-credit", "me-earned-income-credit"]), [federal, state], "{year} {filing} {kids} {wages}");
    }
}

#[test]
fn maine_gives_the_dependent_exemption_credit_by_the_age_and_less_by_the_income() {
    let credit = |year: i32, filing: &str, kids: &[&str], wages: &str| tallies(&Resident::new(ME.0, ME.1, filing).kids(kids).book(year, wages, "0", ""), year, &["me-dependent-credit"]);
    let kids = ["2021-03-03", "2012-05-05"];
    // 2025: 305 for each of six or older, 610 for each under six at the end of the year: 915; head of household, 30,000: no cut.
    assert_eq!(credit(2025, "head-of-household", &kids, "30_000"), ["915.00"]);
    // Single, 110,000: 10,000 over 100,000 is 20 steps of 500, 20 USD each: 400: 515. 120,000: 40 steps, 800: 115. 124,000: 48: none.
    assert_eq!(credit(2025, "single", &kids, "110_000"), ["515.00"]);
    assert_eq!(credit(2025, "single", &kids, "120_000"), ["115.00"]);
    assert_eq!(credit(2025, "single", &kids, "124_000"), ["none"]);
    // Joint, 160,000: 10,000 over 150,000: 515.
    assert_eq!(credit(2025, "joint", &kids, "160_000"), ["515.00"]);
    // A child born 2019-12-31 is six at the end of 2025, one born 2020-01-01 is not.
    assert_eq!(credit(2025, "single", &["2019-12-31"], "30_000"), ["305.00"]);
    assert_eq!(credit(2025, "single", &["2020-01-01"], "30_000"), ["610.00"]);
    // 2024: 300 each, less 7.50 for each 1,000 or part over 200,000 (400,000 joint): 250,000: 50 steps, 375: 600 - 375 = 225; joint, 450,000.
    assert_eq!(credit(2024, "single", &kids, "30_000"), ["600.00"]);
    assert_eq!(credit(2024, "single", &kids, "250_000"), ["225.00"]);
    assert_eq!(credit(2024, "joint", &kids, "450_000"), ["225.00"]);
}

#[test]
fn maine_refunds_up_to_500_of_the_child_care_credit_and_limits_the_rest_by_the_tax() {
    // 2025, one child born 2020, 4,000 of care, 60,000: the federal credit 20% of 3,000, 600; 25% is 150, all refundable.
    let book = Resident::new(ME.0, ME.1, "head-of-household").kids(&["2020-05-05"]).book(2025, "60_000", "0", "2025-04-01 checking -> daycare 4_000 USD #childcare\n");
    assert_eq!(tallies(&book, 2025, &["child-care-credit", "me-child-care-refundable", "me-child-care-nonrefundable"]), ["600.00", "150.00", "none"]);
    // 2026, two children, 7,000 of care, 60,000: 6,000 count at 35%: 2,100; 25% is 525: 500 refundable and 25 not. Maine tax: 60,000 less the
    // standard deduction 23,550 and the exemption 5,300: 31,150 at 5.8%: 1,806.70, less 25.
    let book = Resident::new(ME.0, ME.1, "head-of-household").kids(&["2020-05-05", "2022-05-05"]).book(2026, "60_000", "0", "2026-04-01 checking -> daycare 7_000 USD #childcare\n");
    assert_eq!(tallies(&book, 2026, &["child-care-credit", "me-child-care-refundable", "me-child-care-nonrefundable", "me-income-tax"]), ["2100.00", "500.00", "25.00", "1781.70"]);
    // The credits are paid beyond the tax, all three together: 35,000 of pay, one child born 2020: the earned income credit 25% of 2,462
    // (615.50), the dependent exemption credit 610 (under six), and the child care credit, 25% of the federal 25% of 3,000 (750): 187.50.
    let book = Resident::new(ME.0, ME.1, "head-of-household").kids(&["2020-05-05"]).book(2025, "35_000", "0", "2025-04-01 checking -> daycare 4_000 USD #childcare\n");
    assert_eq!(tallies(&book, 2025, &["me-earned-income-credit", "me-dependent-credit", "me-child-care-refundable"]), ["615.50", "610.00", "187.50"]);
}

#[test]
fn maine_takes_military_retirement_whole_and_other_pensions_to_the_cap_the_income_phases_out_from_2025() {
    let lines = |year: i32| format!("{year}-06-01 retirement -> checking 50_000 USD\n");
    let retiree = |year: i32, wages: &str, lines: &str| Resident::new(ME.0, ME.1, "single").born("1950-06-15").extra(PENSIONS).book(year, wages, "0", lines);
    // 2025: 100,000 of pay and 50,000 out of the 401(k): federal income 150,000, 25,000 over 125,000: a quarter of the 100,000 the
    // deduction is cut by; 48,216 (the cap, no benefits) less a quarter: 36,162.
    assert_eq!(tallies(&retiree(2025, "100_000", &lines(2025)), 2025, &["agi", "me-subtractions"]), ["150000.00", "36162.00"]);
    // 2024: no phase-out, the cap 45,864.
    assert_eq!(tallies(&retiree(2024, "100_000", &lines(2024)), 2024, &["me-subtractions"]), ["45864.00"]);
    // 20,000 of pay, 20,000 of 401(k) and 30,000 of military retirement pay: the military 30,000 whole and the 20,000: 50,000.
    let military = "2025-06-01 retirement -> checking 20_000 USD\n2025-07-01 checking <- pension-fund 30_000 USD #military-pension\n";
    assert_eq!(tallies(&retiree(2025, "20_000", military), 2025, &["distributions", "me-military-retirement", "me-subtractions"]), ["50000.00", "30000.00", "50000.00"]);
    // A conversion of the IRA to a Roth IRA is no pension: 10,000 of 401(k) and 8,000 converted: 10,000; 8,000 taken out of the IRA: 18,000.
    let convert = "2025-06-01 retirement -> checking 10_000 USD\n2025-09-01 ira -> roth 8_000 USD\n";
    assert_eq!(tallies(&retiree(2025, "20_000", convert), 2025, &["distributions", "roth-conversions", "me-subtractions"]), ["18000.00", "8000.00", "10000.00"]);
    let taken = "2025-06-01 retirement -> checking 10_000 USD\n2025-09-01 ira -> checking 8_000 USD\n";
    assert_eq!(tallies(&retiree(2025, "20_000", taken), 2025, &["me-subtractions"]), ["18000.00"]);
}

// ─── What the laws report ───────────────────────────────────────────────────

#[test]
fn no_year_of_these_states_lacks_a_figure_the_credits_and_tables_need() {
    // The years each state has figures for: Connecticut, Rhode Island and Maine 2024 to 2026 (2026 with the rows of 2025 the lookup takes
    // where the state has not published, said in a note, never a fault), Vermont 2024 and 2025 (and 2026 by the note), New Hampshire 2024.
    let lines = |year: i32| format!("{year}-04-01 checking -> daycare 4_000 USD #childcare\n{year}-05-01 checking -> church 1_000 USD\n");
    for (system, authority) in [CT, RI, VT, ME] {
        for filing in ["single", "joint", "head-of-household", "separate", "surviving-spouse"] {
            for year in [2024, 2025, 2026] {
                let book = Resident::new(system, authority, filing).kids(&["2020-05-05", "2012-05-05"]).extra(PENSIONS).book(year, "30_000", "0", &lines(year));
                assert_eq!(missing(&book, year), Vec::<String>::new(), "{system} {filing} {year}");
            }
        }
    }
    let book = Resident::new(NH.0, NH.1, "single").book(2024, "30_000", "0", "2024-06-30 checking <- bigbank 4_000 USD #interest\n");
    assert_eq!(missing(&book, 2024), Vec::<String>::new());
}
