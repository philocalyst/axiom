//! The credits of Illinois, New Mexico and Colorado that the federal family credits feed, each worked by hand from the figures
//! the systems cite (`crates/model/systems/us/{il,nm,co}.ax`): the earned income credits (a share of the federal credit), the
//! child tax credits by the ages of the dependents, Colorado's credit for child and dependent care, and New Mexico's rebates and
//! credits of the Schedule PIT-RC. The federal credit under each is the real one of `us` (its EIC Table rows worked below),
//! from pay and dependents written in the book.

use axiom_model::Book;
use axiom_testkit::*;

/// A person of `system` filing `filing`, born 1988-04-12, with a dependent born on each date of `kids` (`kid-1`, `kid-2`),
/// `props` more lines under the person, and the `journal`.
fn person(system: &str, filing: &str, props: &str, kids: &[&str], journal: &str) -> Book {
    born(system, "1988-04-12", filing, props, kids, journal)
}

/// The same, born `born`.
fn born(system: &str, born: &str, filing: &str, props: &str, kids: &[&str], journal: &str) -> Book {
    let mut text = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity me : person\n  born {born}\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n\
         entity acme : employer\nentity daycare : org\nentity county : government\nentity clinic : org\n"
    );
    for (n, born) in kids.iter().enumerate() {
        text += &format!("entity kid-{} : person\n  born {born}\n  claimed-by me\n", n + 1);
    }
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  checking 200_000 USD\n{journal}"))])
}

/// A household of two filing jointly, born `first` and `second`, with `props` under the first, a dependent born on each
/// date of `kids`, and the journal (pay goes to `joint-checking`).
fn pair(system: &str, first: &str, second: &str, props: &str, kids: &[&str], journal: &str) -> Book {
    let mut text = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity family : household\n  filing joint\n  lives {system}\nentity me : person\n  born {first}\n{props}  member family\n\
         entity jordan : person\n  born {second}\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n\
         entity acme : employer\nentity daycare : org\n"
    );
    for (n, born) in kids.iter().enumerate() {
        text += &format!("entity kid-{} : person\n  born {born}\n  claimed-by family\n", n + 1);
    }
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 200_000 USD\n{journal}"))])
}

/// Pay of `wages` in March of `year` to the person's checking account.
fn pay(year: i32, wages: &str) -> String {
    format!("{year}-03-01 checking <- acme {wages} USD #wages\n")
}

/// The same to the household's.
fn joint_pay(year: i32, wages: &str) -> String {
    format!("{year}-03-01 joint-checking <- acme {wages} USD #wages\n")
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

/// Dependents' birthdays: a child of 7 at the end of 2025, one of 17, one of 13 and one of 3.
const SEVEN: &str = "2018-03-03";
const SEVENTEEN: &str = "2008-09-09";
const THIRTEEN: &str = "2012-02-02";
const THREE: &str = "2022-06-01";

// ─── Illinois ─────────────────────────────────────────────────────────────────────────────────────────────────────────

mod illinois {
    use super::*;

    const SYSTEM: &str = "us/il";

    #[test]
    fn the_earned_income_credit_is_20_percent_of_the_federal_credit_and_the_child_credit_40_percent_of_that() {
        // 2025, head of household, one child of 7, pay 20,000. The federal credit (EIC Table, one child): the row 20,000 to
        // 20,050 is under the 23,350 phase-out, and its earned income is over the 12,730 earned income amount: 34% of 12,730 =
        // 4,328.20, 4,328. Illinois: 20% = 865.60, 866 (the 2025 maximum of Publication 132 for one child); the child tax credit
        // (the child is under 12) 40% of 866 = 346.40, 346. Tax: the exemptions (the filer and the child) 2 x 2,850 = 5,700;
        // 20,000 - 5,700 = 14,300 x 4.95% = 707.85, 708. Owed 708 - 866 - 346 = -504.
        let book = person(SYSTEM, "head-of-household", "", &[SEVEN], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "il-earned-income-credit", "il-child-tax-credit", "il-income-tax"]), ["4328.00", "866.00", "346.00", "708.00"]);
        assert_eq!(owing(&book, 2025, "il-income-tax"), "-504.00");
    }

    #[test]
    fn the_credits_fall_with_the_federal_credit_as_income_rises_and_are_gone_over_it() {
        // 2025, head of household, two children (7 and 17), pay 30,000: the federal credit is 40% of 17,880 = 7,152 less 21.06% of
        // the row's 30,025 over 23,350 (6,675: 1,405.755) = 5,746.245, 5,746. Illinois 20% = 1,149.20, 1,149; child credit (one child
        // is under 12) 40% of 1,149 = 459.60, 460. Tax: 3 x 2,850 = 8,550; 21,450 x 4.95% = 1,061.775, 1,062; owed 1,062 - 1,149 - 460 =
        // -547.
        let book = person(SYSTEM, "head-of-household", "", &[SEVEN, SEVENTEEN], &pay(2025, "30_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "il-earned-income-credit", "il-child-tax-credit", "il-income-tax"]), ["5746.00", "1149.00", "460.00", "1062.00"]);
        assert_eq!(owing(&book, 2025, "il-income-tax"), "-547.00");
        // Pay of 60,000, one child: the phase-out of 15.98% of 36,675 (5,860.65) is over the 4,328: no federal credit, none in
        // Illinois. Tax 60,000 - 5,700 = 54,300 x 4.95% = 2,687.85, 2,688.
        let book = person(SYSTEM, "head-of-household", "", &[SEVEN], &pay(2025, "60_000"));
        assert_eq!(ask(&book, 2025, &["il-earned-income-credit", "il-child-tax-credit"]), ["none", "none"]);
        assert_eq!(owing(&book, 2025, "il-income-tax"), "2688.00");
    }

    #[test]
    fn the_child_tax_credit_is_for_a_dependent_under_12_on_the_last_day_of_the_year() {
        // Born 2014-01-01 is 11 on 2025-12-31: the credit, 346. Born 2013-12-31 is 12: none, but the earned income credit (866) is
        // the same, the child being a qualifying child under 19. Owed 708 - 866 = -158.
        let book = person(SYSTEM, "head-of-household", "", &["2014-01-01"], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["il-earned-income-credit", "il-child-tax-credit"]), ["866.00", "346.00"]);
        let book = person(SYSTEM, "head-of-household", "", &["2013-12-31"], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["il-earned-income-credit", "il-child-tax-credit"]), ["866.00", "none"]);
        assert_eq!(owing(&book, 2025, "il-income-tax"), "-158.00");
        // No child at all: the earned income credit of a filer 25 to 64 only: pay 9,000 gives the federal 649 (7.65% of the 8,490
        // earned income amount, 649.485) and Illinois 20%, 129.80, 130.
        let book = person(SYSTEM, "single", "", &[], &pay(2025, "9_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "il-earned-income-credit", "il-child-tax-credit"]), ["649.00", "130.00", "none"]);
    }

    #[test]
    fn a_joint_return_has_the_higher_phase_out_and_both_credits() {
        // 2025, joint, children of 9 and 6, pay 50,000: 7,152 less 21.06% of (50,025 - 30,470 = 19,555: 4,118.283) = 3,033.717,
        // 3,034. Illinois 20% = 606.80, 607; child credit 40% of 607 = 242.80, 243. Tax: 4 x 2,850 = 11,400; 38,600 x 4.95% =
        // 1,910.70, 1,911; owed 1,911 - 607 - 243 = 1,061.
        let book = pair(SYSTEM, "1988-02-10", "1987-06-21", "", &["2016-05-05", "2019-08-08"], &joint_pay(2025, "50_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "il-earned-income-credit", "il-child-tax-credit", "il-income-tax"]), ["3034.00", "607.00", "243.00", "1911.00"]);
        assert_eq!(owing(&book, 2025, "il-income-tax"), "1061.00");
    }

    #[test]
    fn the_child_credit_of_2024_is_20_percent() {
        // 2024, head of household, one child of 6, pay 20,000: the federal credit 34% of 12,390 = 4,212.60, 4,213 (the 2024
        // maximum); Illinois 20% = 842.60, 843; the child credit is 20% of that in 2024: 168.60, 169. Tax: 2 x 2,775 = 5,550;
        // 14,450 x 4.95% = 715.275, 715; owed 715 - 843 - 169 = -297.
        let book = person(SYSTEM, "head-of-household", "", &["2018-03-03"], &pay(2024, "20_000"));
        assert_eq!(ask(&book, 2024, &["earned-income-credit", "il-earned-income-credit", "il-child-tax-credit", "il-income-tax"]), ["4213.00", "843.00", "169.00", "715.00"]);
        assert_eq!(owing(&book, 2024, "il-income-tax"), "-297.00");
    }

    #[test]
    fn the_shares_of_2025_serve_for_2026() {
        // 2026 has no row of its own (the statute has no end date): the federal credit 34% of 13,020 = 4,426.80, 4,427; Illinois
        // 20% = 885.40, 885; child credit 40% = 354. Tax: 2 x 2,925 = 5,850; 14,150 x 4.95% = 700.425, 700; owed 700 - 885 - 354 = -539.
        let book = person(SYSTEM, "head-of-household", "", &["2018-03-03"], &pay(2026, "20_000"));
        assert_eq!(ask(&book, 2026, &["earned-income-credit", "il-earned-income-credit", "il-child-tax-credit", "il-income-tax"]), ["4427.00", "885.00", "354.00", "700.00"]);
        assert_eq!(owing(&book, 2026, "il-income-tax"), "-539.00");
    }
}

// ─── New Mexico ───────────────────────────────────────────────────────────────────────────────────────────────────────

mod new_mexico {
    use super::*;

    const SYSTEM: &str = "us/nm";

    const REFUNDABLE: [&str; 4] = ["nm-working-families-credit", "nm-child-income-credit", "nm-comprehensive-rebate", "nm-refundable-credits"];

    #[test]
    fn the_credits_of_a_family_of_low_income() {
        // 2025, head of household, a child of 7, pay 20,000. The federal credit is 4,328 (see Illinois); the working families
        // tax credit 25% = 1,082. The child income tax credit: an adjusted gross income of 20,000 is in the first band of Table 4:
        // 637 for the child. The low income comprehensive tax rebate: the modified gross income is 20,000 and the exemptions 2 (the
        // filer and the child); Table 1 of 2025, the band 19,501 to 21,000, the column of 2: 120. Together 1,839. The tax is
        // nothing (20,000 is under the standard deduction of 23,625), so 1,839 is refunded.
        let book = person(SYSTEM, "head-of-household", "", &[SEVEN], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &REFUNDABLE), ["1082.00", "637.00", "120.00", "1839.00"]);
        assert_eq!(owing(&book, 2025, "nm-income-tax"), "-1839.00");
    }

    #[test]
    fn two_children_at_a_higher_income_have_the_second_band_and_no_rebate() {
        // 2025, head of household, children of 9 and 13, pay 40,000: the federal credit 7,152 less 21.06% of (40,025 - 23,350 =
        // 16,675: 3,511.755) = 3,640.245, 3,640; the working families tax credit 910. Child income tax credit: 40,000 is in the
        // second band (424) for each of two: 848. A modified gross income of 40,000 is over 36,000: no rebate. Together 1,758.
        // The tax: 40,000 less the standard deduction 23,625, the 4,000 for the second dependent, and the exemptions: 40,000 is 10,000
        // over the base of 30,000, at 10% = 1,000 off 2,500: 1,500 for each of 3 people (4,500) = 7,875; 1.5% of it = 118.125,
        // 118. Owed 118 - 1,758 = -1,640.
        let book = person(SYSTEM, "head-of-household", "", &["2016-05-05", THIRTEEN], &pay(2025, "40_000"));
        assert_eq!(ask(&book, 2025, &REFUNDABLE), ["910.00", "848.00", "none", "1758.00"]);
        assert_eq!(ask(&book, 2025, &["nm-taxable-income", "nm-income-tax"]), ["7875.00", "118.00"]);
        assert_eq!(owing(&book, 2025, "nm-income-tax"), "-1640.00");
    }

    #[test]
    fn the_child_income_tax_credit_falls_by_band_to_the_last_row_and_a_separate_return_has_half() {
        // Table 4 of 2025, for one child (the three children below also have a child under 19): 25,000 and under 637; 50,000
        // 424; 75,000 212; 100,000 106; 200,000 79; 350,000 53; over 26.
        let cases = [("25_000", "637.00"), ("25_001", "424.00"), ("50_000", "424.00"), ("75_000", "212.00"), ("75_001", "106.00"), ("100_000", "106.00"), ("200_000", "79.00"), ("350_000", "53.00"), ("350_001", "26.00")];
        for (wages, credit) in cases {
            let book = person(SYSTEM, "head-of-household", "", &[SEVEN], &pay(2025, wages));
            assert_eq!(ask(&book, 2025, &["nm-child-income-credit"]), [credit], "pay {wages}");
        }
        // Three children: 3 x 212 at 60,000.
        let book = person(SYSTEM, "head-of-household", "", &[SEVEN, SEVENTEEN, THREE], &pay(2025, "60_000"));
        assert_eq!(ask(&book, 2025, &["nm-child-income-credit"]), ["636.00"]);
        // A separate return has half of it: 212 / 2 = 106 (and no earned income credit, the spouses not living apart).
        let book = person(SYSTEM, "separate", "", &[SEVEN], &pay(2025, "60_000"));
        assert_eq!(ask(&book, 2025, &["nm-child-income-credit", "nm-working-families-credit", "nm-refundable-credits"]), ["106.00", "none", "106.00"]);
        // A child of 19 who is no student is no qualifying child.
        let book = person(SYSTEM, "head-of-household", "", &["2006-01-01"], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["nm-child-income-credit"]), ["none"]);
        // 2024's amounts (Table 4 of 2024): 622 in the first band, 414 in the second.
        let book = person(SYSTEM, "head-of-household", "", &[SEVEN], &pay(2024, "20_000"));
        assert_eq!(ask(&book, 2024, &["nm-child-income-credit"]), ["622.00"]);
        let book = person(SYSTEM, "head-of-household", "", &[SEVEN], &pay(2024, "30_000"));
        assert_eq!(ask(&book, 2024, &["nm-child-income-credit"]), ["414.00"]);
    }

    #[test]
    fn the_amounts_of_2024_are_its_own() {
        // 2024, head of household, a child of 6, pay 20,000: the federal credit 4,213 (34% of 12,390, 4,212.60); the working
        // families tax credit 25% = 1,053.25, 1,053; the child income tax credit of the first band 622; the rebate of Table 1 of
        // 2024, the band 19,501 to 21,000 and the column of 2 exemptions: 117. Together 1,792.
        let book = person(SYSTEM, "head-of-household", "", &["2018-03-03"], &pay(2024, "20_000"));
        assert_eq!(ask(&book, 2024, &REFUNDABLE), ["1053.00", "622.00", "117.00", "1792.00"]);
    }

    #[test]
    fn the_rebate_follows_the_bands_of_table_1_and_the_exemptions() {
        // Table 1 of 2025, one exemption (a single filer of 37, pay the modified gross income): the first band to 1,000 is 224, the
        // next (to 1,500) 252, the same to 7,500, then 235 (to 8,000); the last band, to 36,000, is 17; over it none.
        for (wages, rebate) in [("1_000", "224.00"), ("1_001", "252.00"), ("7_500", "252.00"), ("7_501", "235.00"), ("20_000", "91.00"), ("36_000", "17.00"), ("36_001", "none")] {
            let book = person(SYSTEM, "single", "", &[], &pay(2025, wages));
            assert_eq!(ask(&book, 2025, &["nm-comprehensive-rebate"]), [rebate], "pay {wages}");
        }
        // A blind filer has one exemption more: two, the column of 2 in the band 2,501 to 7,500: 362.
        let book = person(SYSTEM, "single", "  blind true\n", &[], &pay(2025, "5_000"));
        assert_eq!(ask(&book, 2025, &["nm-comprehensive-rebate"]), ["362.00"]);
        // A filer 65 or older has two more: three exemptions, the band 11,501 to 13,000: 270.
        let book = born(SYSTEM, "1950-06-15", "single", "", &[], &pay(2025, "12_000"));
        assert_eq!(ask(&book, 2025, &["nm-comprehensive-rebate"]), ["270.00"]);
        // A separate return has half of the single's: 252 / 2 = 126.
        let book = person(SYSTEM, "separate", "", &[], &pay(2025, "5_000"));
        assert_eq!(ask(&book, 2025, &["nm-comprehensive-rebate"]), ["126.00"]);
        // A couple both 65 or older (1 + 1 filers and 2 + 2 more: 6, the last column) with pay of 30,000: the band 29,501 to 31,000: 149.
        let book = pair(SYSTEM, "1950-03-04", "1952-02-02", "", &[], &joint_pay(2025, "30_000"));
        assert_eq!(ask(&book, 2025, &["nm-comprehensive-rebate"]), ["149.00"]);
        // A couple, one 65 or older and blind and one not: 2 + 2 + 1 = 5 exemptions, pay of 15,000, the band 14,501 to 16,500: 327.
        let book = pair(SYSTEM, "1950-03-04", "1990-02-02", "  blind true\n", &[], &joint_pay(2025, "15_000"));
        assert_eq!(ask(&book, 2025, &["nm-comprehensive-rebate"]), ["327.00"]);
        // Seven exemptions (a couple and five children) count as six: pay of 8,000, the band 7,501 to 8,000: 839.
        let kids = ["2010-01-01", "2012-01-01", "2014-01-01", "2016-01-01", "2018-01-01"];
        let book = pair(SYSTEM, "1988-02-10", "1987-06-21", "", &kids, &joint_pay(2025, "8_000"));
        assert_eq!(ask(&book, 2025, &["nm-comprehensive-rebate"]), ["839.00"]);
        // 2024's table: one exemption, the band 2,501 to 7,500: 246. 2026 has none of its own: the 2025 table, 252.
        let book = person(SYSTEM, "single", "", &[], &pay(2024, "5_000"));
        assert_eq!(ask(&book, 2024, &["nm-comprehensive-rebate"]), ["246.00"]);
        let book = person(SYSTEM, "single", "", &[], &pay(2026, "5_000"));
        assert_eq!(ask(&book, 2026, &["nm-comprehensive-rebate"]), ["252.00"]);
    }

    #[test]
    fn the_state_income_tax_added_back_is_the_share_of_the_taxes_the_cap_leaves() {
        // Line 10 Worksheet, 2024: pay 100,000; 4,000 of state income tax paid to New Mexico, 9,000 of property tax, 30,000 of gifts.
        // Schedule A: taxes 4,000 (line 5a) + 9,000 = 13,000 (5d), capped at 10,000 (5e, the cap of 2024); the itemized deductions
        // 10,000 + 30,000 = 40,000 against the standard deduction 14,600. Worksheet: line 3 = 4,000 / 13,000 = 0.3077; line 5 = 10,000 x
        // 0.3077 = 3,077; line 6 = 3,077; line 9 = 40,000 - 14,600 = 25,400; line 10 = the lesser, 3,077.
        let journal = format!("{}2024-05-01 nm-trd <- checking 4_000 USD\n2024-05-02 county <- checking 9_000 USD #property-tax\n2024-05-03 clinic <- checking 30_000 USD #charity\n", pay(2024, "100_000"));
        let book = person(SYSTEM, "single", "", &[], &journal);
        assert_eq!(ask(&book, 2024, &["salt", "salt-capped", "itemizes", "nm-tax-addition"]), ["13000.00", "10000.00", "1", "3077.00"]);
        // 2025: the cap is 40,000, the taxes (13,000) are all deducted: line 5 = 13,000 x 0.3077 = 4,000.1, the state tax added
        // back, 4,000.
        let journal = format!("{}2025-05-01 nm-trd <- checking 4_000 USD\n2025-05-02 county <- checking 9_000 USD #property-tax\n2025-05-03 clinic <- checking 30_000 USD #charity\n", pay(2025, "100_000"));
        let book = person(SYSTEM, "single", "", &[], &journal);
        assert_eq!(ask(&book, 2025, &["salt-capped", "nm-tax-addition"]), ["13000.00", "4000.00"]);
        // A return that takes the standard deduction adds nothing back and deducts the standard deduction (PIT-1 line 12).
        let journal = format!("{}2025-05-01 nm-trd <- checking 4_000 USD\n", pay(2025, "100_000"));
        let book = person(SYSTEM, "single", "", &[], &journal);
        assert_eq!(ask(&book, 2025, &["itemizes", "nm-tax-addition", "nm-taxable-income"]), ["none", "none", "84250.00"]);
    }
}

// ─── Colorado ─────────────────────────────────────────────────────────────────────────────────────────────────────────

mod colorado {
    use super::*;

    const SYSTEM: &str = "us/co";

    const CREDITS: [&str; 3] = ["co-earned-income-credit", "co-child-tax-credit", "co-child-care-credit"];

    #[test]
    fn the_earned_income_credit_is_half_the_federal_credit_rounded_to_the_dollar() {
        // 2025, a single filer of 37 with no children, pay 9,000: the federal credit is 7.65% of the 8,490 earned income amount =
        // 649.485, 649 (the income is under the 10,620 threshold); half of it 324.50, 325 (the form's lines are whole dollars).
        let book = person(SYSTEM, "single", "", &[], &pay(2025, "9_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "co-earned-income-credit"]), ["649.00", "325.00"]);
        // Pay 11,000: the row 11,000 to 11,050 (taken at 11,025) is 405 over the threshold: 649 - 7.65% of 405 (30.98) = 618.
        // Half is 309.
        let book = person(SYSTEM, "single", "", &[], &pay(2025, "11_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "co-earned-income-credit"]), ["618.00", "309.00"]);
        // Two children (3 and 13), pay 20,000: 40% of 17,880 = 7,152; half is 3,576. A joint return of the same, pay 50,000: 7,152
        // less 21.06% of 19,555 = 3,034, half 1,517.
        let book = person(SYSTEM, "head-of-household", "", &[THREE, THIRTEEN], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "co-earned-income-credit"]), ["7152.00", "3576.00"]);
        let book = pair(SYSTEM, "1988-02-10", "1987-06-21", "", &[THREE, THIRTEEN], &joint_pay(2025, "50_000"));
        assert_eq!(ask(&book, 2025, &["earned-income-credit", "co-earned-income-credit"]), ["3034.00", "1517.00"]);
        // 2024: one child of 6, pay 20,000: the federal 4,213, half 2,106.50, 2,107.
        let book = person(SYSTEM, "head-of-household", "", &["2018-03-03"], &pay(2024, "20_000"));
        assert_eq!(ask(&book, 2024, &["earned-income-credit", "co-earned-income-credit"]), ["4213.00", "2107.00"]);
        // Over the federal limit: none.
        let book = person(SYSTEM, "single", "", &[], &pay(2025, "30_000"));
        assert_eq!(ask(&book, 2025, &["co-earned-income-credit"]), ["none"]);
    }

    #[test]
    fn the_child_tax_credit_and_the_family_affordability_credit_by_age_and_income() {
        // 2025, a single filer, a child of 3 and a child of 13, pay 20,000 (the head of household's single table). The regular
        // credit (the child under 6): the income is in the first band, to 26,000: 1,200. The family affordability credit: 20,000
        // is the second band of the table (15,001 to 20,000): 3,048 for the child under 6 and 2,286 for the one 6 to 16.
        // Together 1,200 + 3,048 + 2,286 = 6,534.
        let kids = [THREE, THIRTEEN];
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["6534.00"]);
        // 15,000 is the first band (3,273 and 2,455): 1,200 + 3,273 + 2,455 = 6,928; 15,001 is the second.
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "15_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["6928.00"]);
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "15_001"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["6534.00"]);
        // 40,000: the regular credit's second band (to 51,000), 600; the family credit's band 35,001 to 40,000, 2,148 and 1,611:
        // 600 + 2,148 + 1,611 = 4,359.
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "40_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["4359.00"]);
        // 70,000: the regular third band (to 77,000), 200; the family credit's band 65,001 to 70,000, 798 and 598:
        // 200 + 798 + 598 = 1,596.
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "70_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["1596.00"]);
        // 80,000: over the regular limit of 77,000; the family credit's band 75,001 to 80,000: 348 and 261 = 609.
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "80_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["609.00"]);
        // 85,000 is the last band (80,001 to 85,000): 123 and 92 = 215; 85,001 has none.
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "85_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["215.00"]);
        let book = person(SYSTEM, "single", "", &kids, &pay(2025, "85_001"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["none"]);
        // A child is under 6 if born in 2020 or later (the form says "born in 2019 or later" for 2024): born 2020-01-01 has the
        // regular credit and the under-6 family credit, 1,200 + 3,048 = 4,248; born 2019-12-31 is 6 on December 31 and has the
        // family credit for the age of 6 to 16 only, 2,286, as does one born 2009-01-01 (16). A child born 2008-09-09 (17) has neither.
        let book = person(SYSTEM, "single", "", &["2020-01-01"], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["4248.00"]);
        let book = person(SYSTEM, "single", "", &["2019-12-31"], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["2286.00"]);
        let book = person(SYSTEM, "single", "", &["2009-01-01"], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["2286.00"]);
        let book = person(SYSTEM, "single", "", &[SEVENTEEN], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["none"]);
    }

    #[test]
    fn a_joint_return_has_wider_bands() {
        // 2025, joint, a child of 3 and one of 10 (born 2015-05-05), pay 80,000: the regular credit's third band for joint
        // returns (61,001 to 87,000), 200 for the child under 6; the family credit (joint bands start at 25,000): the band
        // 75,001 to 80,000, 798 and 598. Together 1,596.
        let book = pair(SYSTEM, "1988-02-10", "1987-06-21", "", &[THREE, "2015-05-05"], &joint_pay(2025, "80_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["1596.00"]);
        // 95,000 is the last band (90,001 to 95,000): 123 and 92 = 215; the regular credit ends at 87,000.
        let book = pair(SYSTEM, "1988-02-10", "1987-06-21", "", &[THREE, "2015-05-05"], &joint_pay(2025, "95_000"));
        assert_eq!(ask(&book, 2025, &["co-child-tax-credit"]), ["215.00"]);
        // 2024, joint, pay 85,000: the regular credit's last band (60,001 to 85,000) 200; the family credit's 2024 band
        // 80,001 to 85,000: 560 and 420 (the tables of 2024 fall by 220 and 165 in each band from 3,200 and 2,400).
        let book = pair(SYSTEM, "1988-02-10", "1987-06-21", "", &["2021-03-03", "2015-05-05"], &joint_pay(2024, "85_000"));
        assert_eq!(ask(&book, 2024, &["co-child-tax-credit"]), ["1180.00"]);
    }

    #[test]
    fn the_bands_and_amounts_of_2024_are_its_own() {
        // 2024, single, a child of 3 and one of 14. Pay 75,000 (the limit of the regular credit): the regular third band 200; the
        // family credit's band 70,001 to 75,000: 560 and 420; together 1,180. Pay 25,000: the regular first band (to 25,000) 1,200;
        // the family band 20,001 to 25,000: 2,760 and 2,070: 6,030. Pay 25,001: the regular 600 and the next family band
        // 2,540 and 1,905: 5,045. Over 85,000 there is none.
        let kids = ["2021-03-03", "2010-01-01"];
        for (wages, credit) in [("75_000", "1180.00"), ("25_000", "6030.00"), ("25_001", "5045.00"), ("85_001", "none")] {
            let book = person(SYSTEM, "single", "", &kids, &pay(2024, wages));
            assert_eq!(ask(&book, 2024, &["co-child-tax-credit"]), [credit], "pay {wages}");
        }
    }

    #[test]
    fn there_is_no_family_credit_in_2026() {
        // The family affordability credit is for 2024 and 2025 only. The regular credit has no 2026 row: the 2025 one serves,
        // 1,200 for a child of 3 at an income of 20,000.
        let book = person(SYSTEM, "single", "", &["2024-03-03", THIRTEEN], &pay(2026, "20_000"));
        assert_eq!(ask(&book, 2026, &["co-child-tax-credit"]), ["1200.00"]);
    }

    #[test]
    fn the_child_care_credit_is_half_the_federal_credit_for_an_income_of_60000_or_less() {
        // 2025, a single filer, a child of 5, 3,000 paid for care, pay 40,000: the federal credit: expenses 3,000 (one person),
        // the percentage 35% less one point for each 2,000 (or part of it) of the 25,000 over 15,000 (13): 22%: 660, under the tax
        // (about 2,671). Colorado: half, 330.
        let journal = format!("{}2025-04-01 checking -> daycare 3_000 USD #childcare\n", pay(2025, "40_000"));
        let book = person(SYSTEM, "single", "", &["2020-01-15"], &journal);
        assert_eq!(ask(&book, 2025, &["child-care-credit", "co-child-care-credit"]), ["660.00", "330.00"]);
        // Pay 70,000: the federal credit (the percentage 20%: 600) is allowed, but over 60,000 Colorado's is not.
        let journal = format!("{}2025-04-01 checking -> daycare 3_000 USD #childcare\n", pay(2025, "70_000"));
        let book = person(SYSTEM, "single", "", &["2020-01-15"], &journal);
        assert_eq!(ask(&book, 2025, &["child-care-credit", "co-child-care-credit"]), ["600.00", "none"]);
        // 2024: the same, 330 (the 2024 tax is under: 40,000 - 14,600 = 25,400).
        let journal = format!("{}2024-04-01 checking -> daycare 3_000 USD #childcare\n", pay(2024, "40_000"));
        let book = person(SYSTEM, "single", "", &["2020-01-15"], &journal);
        assert_eq!(ask(&book, 2024, &["child-care-credit", "co-child-care-credit"]), ["660.00", "330.00"]);
        // A separate return has none.
        let journal = format!("{}2025-04-01 checking -> daycare 3_000 USD #childcare\n", pay(2025, "40_000"));
        let book = person(SYSTEM, "separate", "", &["2020-01-15"], &journal);
        assert_eq!(ask(&book, 2025, &["co-child-care-credit"]), ["none"]);
        // 2026: the rule changes (the full federal credit, whatever the tax): none here.
        let journal = format!("{}2026-04-01 checking -> daycare 3_000 USD #childcare\n", pay(2026, "40_000"));
        let book = person(SYSTEM, "single", "", &["2021-01-15"], &journal);
        assert_eq!(ask(&book, 2026, &["co-child-care-credit"]), ["none"]);
    }

    #[test]
    fn a_return_with_no_federal_tax_has_a_quarter_of_the_expenses_up_to_500_or_1000() {
        // 2025, a single filer of 37, a child of 5, pay 15,000 (under the standard deduction: no federal tax, so no federal
        // credit), 2,000 paid for care: 25% of the least of the expenses and the earned income (2,000), 500, which is also the most
        // for one child. 1,200 of expenses: 300.
        for (expenses, credit) in [("2_000", "500.00"), ("1_200", "300.00")] {
            let journal = format!("{}2025-04-01 checking -> daycare {expenses} USD #childcare\n", pay(2025, "15_000"));
            let book = person(SYSTEM, "single", "", &["2020-01-15"], &journal);
            assert_eq!(ask(&book, 2025, &["child-care-credit", "co-child-care-credit"]), ["none", credit], "{expenses} paid");
        }
        // Two children under 13: the most is 1,000: 5,000 of expenses is 1,250, so 1,000.
        let journal = format!("{}2025-04-01 checking -> daycare 5_000 USD #childcare\n", pay(2025, "15_000"));
        let book = person(SYSTEM, "single", "", &["2020-01-15", "2022-06-01"], &journal);
        assert_eq!(ask(&book, 2025, &["co-child-care-credit"]), ["1000.00"]);
        // Pay of 20,000 is under the limit of 25,000 but has a federal tax (20,000 - 15,750 = 4,250 at 10%: 425): there is a federal
        // credit, 32% of 2,000 = 640 but no more than the tax, 425, and the first rule applies: half of it, 212.50, 213.
        let journal = format!("{}2025-04-01 checking -> daycare 2_000 USD #childcare\n", pay(2025, "20_000"));
        let book = person(SYSTEM, "single", "", &["2020-01-15"], &journal);
        assert_eq!(ask(&book, 2025, &["child-care-credit", "co-child-care-credit"]), ["425.00", "213.00"]);
    }

    #[test]
    fn the_credits_are_paid_beyond_the_tax() {
        // 2025, a single filer with a child of 3 and one of 13 and pay 20,000: the earned income credit 3,576, the child credit
        // 6,534. Colorado starts from the federal taxable income, 20,000 - 15,750 = 4,250, whose tax is 4.4% of 4,250 (the middle of
        // the table's step of 4,200 to 4,300) = 187. Owed 187 - 3,576 - 6,534 = -9,923.
        let book = person(SYSTEM, "single", "", &[THREE, THIRTEEN], &pay(2025, "20_000"));
        assert_eq!(ask(&book, 2025, &CREDITS), ["3576.00", "6534.00", "none"]);
        assert_eq!(ask(&book, 2025, &["co-income-tax"]), ["187.00"]);
        assert_eq!(owing(&book, 2025, "co-income-tax"), "-9923.00");
    }

    #[test]
    fn the_return_follows_the_federal_choice_to_itemize() {
        // 2025, single, pay 100,000, 30,000 of gifts: the federal return itemizes (the gifts are over the standard deduction of
        // 15,750), so Colorado has no subtraction of the gifts of a return that does not itemize. Pay 100,000 with 1,000 of gifts
        // (the standard deduction is the larger): the gifts less 500 are subtracted, 500.
        let journal = format!("{}2025-05-01 clinic <- checking 30_000 USD #charity\n", pay(2025, "100_000"));
        let book = person(SYSTEM, "single", "", &[], &journal);
        assert_eq!(ask(&book, 2025, &["itemizes", "co-charity-subtraction"]), ["1", "none"]);
        let journal = format!("{}2025-05-01 clinic <- checking 1_000 USD #charity\n", pay(2025, "100_000"));
        let book = person(SYSTEM, "single", "", &[], &journal);
        assert_eq!(ask(&book, 2025, &["itemizes", "co-charity-subtraction"]), ["none", "500.00"]);
    }
}
