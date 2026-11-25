//! The family and property credits of Michigan, Ohio and Indiana, each worked by hand from the figures the systems cite
//! (`crates/model/systems/us/mi.ax`, `oh.ax`, `in.ax`): the state earned income credits as shares of the federal credit
//! that `us` figures from the children and the pay, the Michigan homestead property tax credit and the Ohio and Indiana
//! credits that depend on the filers' own income. Every book has dependents and pay, through the federal laws.

use axiom_model::Book;
use axiom_testkit::*;

/// The tallies of the year's return, as text, in the order asked.
#[track_caller]
fn tallies(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// A book of the system's head, the people and the journal.
fn book(system: &str, people: &str, journal: &str) -> Book {
    let head = format!("base USD\nuse std\nuse us\nuse {system}\n\n");
    inline(&[("book.ax", &format!("{head}{people}entity acme : employer\nentity county : org\nentity daycare : org\nentity landlord : landlord\n")), ("journal.ax", journal)])
}

/// A person of `kind` filing as `filing`, born `born`, with `kids` dependents born 2015-05-05 and `extra` lines under them.
fn person(system: &str, kind: &str, filing: &str, born: &str, extra: &str, kids: u32) -> String {
    with_kids(format!("entity me : {kind}\n  born {born}\n  filing {filing}\n{extra}  lives {system}\n  checking : deposit\n"), "me", kids)
}

/// A household of `kind` of two filers, joint, with `kids` dependents.
fn household(system: &str, kind: &str, extra: &str, kids: u32) -> String {
    with_kids(
        format!(
            "entity family : {kind}\n  filing joint\n{extra}  lives {system}\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\n\
             entity chase : bank\n  joint-checking : deposit\n    owner family\n"
        ),
        "family",
        kids,
    )
}

mod michigan {
    use super::*;

    fn single(filing: &str, born: &str, extra: &str, kids: u32, journal: &str) -> Book {
        book("us/mi", &person("us/mi", "person", filing, born, extra, kids), journal)
    }

    #[test]
    fn the_earned_income_credit_is_30_percent_of_the_federal_one_and_is_refundable() {
        let names = ["earned-income-credit", "mi-earned-income-credit", "mi-income-tax"];
        let pay = "2025-02-01 checking <- acme 20_000 USD #wages\n";
        // 2025, head of household with one child, pay 20,000: the federal credit is 34% of the earned income amount 12,730 =
        // 4,328 (the pay is under the phase-out start 23,350). Michigan 30% = 1,298.4 -> 1,298. Tax: exemptions 2 x 5,800 =
        // 11,600, taxable 8,400, 4.25% = 357.
        let book = single("head-of-household", "1988-04-12", "", 1, pay);
        assert_eq!(tallies(&book, 2025, &names), ["4328.00", "1298.00", "357.00"]);
        // Nothing withheld: 357 - 1,298 = -941 owed, a refund.
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(outcome.owing(2025, "mi-income-tax"), Some(usd(&book, "-941.00")));
        // Pay 30,000: the federal credit falls by 15.98% of the 6,675 over 23,350 (table midpoint 30,025): 4,328 - 1,066.665 =
        // 3,261.335 -> 3,261; Michigan 978.3 -> 978.
        let richer = single("head-of-household", "1988-04-12", "", 1, "2025-02-01 checking <- acme 30_000 USD #wages\n");
        assert_eq!(tallies(&richer, 2025, &["earned-income-credit", "mi-earned-income-credit"]), ["3261.00", "978.00"]);
    }

    #[test]
    fn the_earned_income_credit_of_a_joint_return_with_two_children() {
        // 2024, a household with two children and pay 40,000: 40% of 17,400 = 6,960 less 21.06% of the 10,385 over the joint
        // start 29,640 (the midpoint 40,025) = 2,187.081, so 4,773; Michigan 30% = 1,431.9 -> 1,432.
        let people = household("us/mi", "household", "", 2);
        let in_2024 = book("us/mi", &people, "2024-02-01 joint-checking <- acme 40_000 USD #wages\n");
        assert_eq!(tallies(&in_2024, 2024, &["earned-income-credit", "mi-earned-income-credit"]), ["4773.00", "1432.00"]);
        // 2026: the share stays 30%: 40% of 18,290 = 7,316 less 21.06% of (40,025 - 31,160 = 8,865) = 1,866.969 -> 5,449; 30% = 1,634.7 -> 1,635.
        let in_2026 = book("us/mi", &people, "2026-02-01 joint-checking <- acme 40_000 USD #wages\n");
        assert_eq!(tallies(&in_2026, 2026, &["earned-income-credit", "mi-earned-income-credit"]), ["5449.00", "1635.00"]);
    }

    fn homestead(born: &str, extra: &str, wages: &str, property: &str, rent: &str) -> Book {
        let mut journal = format!("2025-02-01 checking <- acme {wages} USD #wages\n");
        if property != "0" {
            journal += &format!("2025-05-01 county <- checking {property} USD #property-tax\n");
        }
        if rent != "0" {
            journal += &format!("2025-06-01 landlord <- checking {rent} USD #rent\n");
        }
        single("single", born, extra, 0, &journal)
    }

    #[test]
    fn the_homestead_credit_of_an_owner_is_60_percent_of_the_tax_over_3_2_percent_of_the_resources() {
        let names = ["mi-rent", "mi-homestead-credit"];
        // Resources 40,000 (the pay): 3.2% = 1,280; tax 3,000; 1,720 left; 60% = 1,032; Table B whole under 62,500.
        assert_eq!(tallies(&homestead("1988-04-12", "", "40_000", "3_000", "0"), 2025, &names), ["none", "1032.00"]);
        // Resources 66,000: 3.2% = 2,112; tax 5,000; 2,888; 60% = 1,732.8 -> 1,733; 3,500 over 62,500 is 4 steps: 60% of it = 1,039.8 -> 1,040.
        assert_eq!(tallies(&homestead("1988-04-12", "", "66_000", "5_000", "0"), 2025, &names), ["none", "1040.00"]);
        // Resources 71,500, the limit: 9 steps, 10%: tax 6,000 - 2,288 = 3,712; 60% = 2,227.2 -> 2,227, the maximum 1,900; 10% = 190.
        assert_eq!(tallies(&homestead("1988-04-12", "", "71_500", "6_000", "0"), 2025, &names), ["none", "190.00"]);
        // Over the limit: nothing.
        assert_eq!(tallies(&homestead("1988-04-12", "", "71_501", "6_000", "0"), 2025, &names), ["none", "none"]);
        // A tax under 3.2% of the resources: nothing.
        assert_eq!(tallies(&homestead("1988-04-12", "", "40_000", "1_200", "0"), 2025, &names), ["none", "none"]);
    }

    #[test]
    fn the_homestead_credit_of_2024_has_its_own_start_and_maximum() {
        let journal = |wages: &str, property: &str| format!("2024-02-01 checking <- acme {wages} USD #wages\n2024-05-01 county <- checking {property} USD #property-tax\n");
        // Resources 61,000: 3.2% = 1,952; tax 4,000; 2,048; 60% = 1,228.8 -> 1,229; 300 over the start 60,700 is 1 step: 90% = 1,106.1 -> 1,106.
        assert_eq!(tallies(&single("single", "1988-04-12", "", 0, &journal("61_000", "4_000")), 2024, &["mi-homestead-credit"]), ["1106.00"]);
        // The maximum of 2024 is 1,800: resources 30,000, tax 9,000: 3.2% = 960; 8,040; 60% = 4,824 -> 1,800.
        assert_eq!(tallies(&single("single", "1988-04-12", "", 0, &journal("30_000", "9_000")), 2024, &["mi-homestead-credit"]), ["1800.00"]);
        // 69,700 is the limit of 2024 (9 steps, 10%): 3.2% = 2,230.4 -> 2,230; tax 7,000; 4,770 x 60% = 2,862 -> 1,800 x 10% = 180.
        assert_eq!(tallies(&single("single", "1988-04-12", "", 0, &journal("69_700", "7_000")), 2024, &["mi-homestead-credit"]), ["180.00"]);
        assert_eq!(tallies(&single("single", "1988-04-12", "", 0, &journal("69_701", "7_000")), 2024, &["mi-homestead-credit"]), ["none"]);
    }

    #[test]
    fn a_senior_has_all_of_the_excess_by_table_a_and_less_to_keep_under_6000() {
        let names = ["mi-homestead-credit"];
        // Born 1955: 70 in 2025. Resources 25,000: 3.2% = 800; tax 2,000; 1,200; Table A 4 steps over 21,000: 84% = 1,008.
        assert_eq!(tallies(&homestead("1955-03-03", "", "25_000", "2_000", "0"), 2025, &names), ["1008.00"]);
        // Over 30,000 the table is 60%: 40,000; 3.2% = 1,280; tax 3,000; 1,720 x 60% = 1,032.
        assert_eq!(tallies(&homestead("1955-03-03", "", "40_000", "3_000", "0"), 2025, &names), ["1032.00"]);
        // Resources 5,000: Table 2 is 2% (2 steps over 3,000): 100; tax 1,000; 900; Table A 100%.
        assert_eq!(tallies(&homestead("1955-03-03", "", "5_000", "1_000", "0"), 2025, &names), ["900.00"]);
        // Resources 3,000 or less keep nothing: the whole tax of 1,000.
        assert_eq!(tallies(&homestead("1955-03-03", "", "3_000", "1_000", "0"), 2025, &names), ["1000.00"]);
        // Resources 6,001 are over the table: 3.2% = 192.03 -> 192; 808.
        assert_eq!(tallies(&homestead("1955-03-03", "", "6_001", "1_000", "0"), 2025, &names), ["808.00"]);
    }

    #[test]
    fn a_disabled_claimant_has_all_of_the_excess_and_a_senior_renter_may_have_the_rent_over_40_percent() {
        let names = ["mi-homestead-credit"];
        // Blind, 39: resources 4,000: Table 2 1% = 40; tax 1,500; 1,460, all of it (Section B).
        assert_eq!(tallies(&homestead("1986-04-12", "  blind true\n", "4_000", "1_500", "0"), 2025, &names), ["1460.00"]);
        // Disabled over 62,500: Section B whole, Table B applies: 64,000: 2 steps over 62,500: 80%; tax 6,000; 3.2% = 2,048; 3,952 -> 1,900 x 80% = 1,520.
        assert_eq!(tallies(&homestead("1986-04-12", "  disabled true\n", "64_000", "6_000", "0"), 2025, &names), ["1520.00"]);
        // A senior renter, resources 30,000, rent 9,000: tax 23% = 2,070; 3.2% = 960; 1,110; Table A 9 steps = 64% = 710.4 -> 710; the rent over 40% of
        // the resources (9,000 - 12,000) is nothing: 710.
        assert_eq!(tallies(&homestead("1955-03-03", "", "30_000", "0", "9_000"), 2025, &["mi-rent", "mi-homestead-credit"]), ["9000.00", "710.00"]);
        // Resources 10,000, rent 6,000: 23% = 1,380; Table 2 is 3.2% from 6,000: 320; 1,060 at 100%; the rent over 40% = 6,000 - 4,000 = 2,000, the larger,
        // but no more than the maximum 1,900.
        assert_eq!(tallies(&homestead("1955-03-03", "", "10_000", "0", "6_000"), 2025, &names), ["1900.00"]);
        // A renter who is not 65: 60% of the excess only: resources 30,000, rent 9,000: 1,110 x 60% = 666.
        assert_eq!(tallies(&homestead("1988-04-12", "", "30_000", "0", "9_000"), 2025, &names), ["666.00"]);
    }

    #[test]
    fn the_credits_come_off_what_is_owed() {
        // 2025, single, pay 40,000, 1,000 withheld, tax 3,000: AGI 40,000; exemption 5,800; taxable 34,200; 4.25% = 1,453.5 -> 1,454 (half up).
        // Credit 1,032: owed 1,454 - 1,000 - 1,032 = -578.
        let mut journal = String::from("2025-02-01 checking <- acme 40_000 USD #wages\n  -> treasury-mi 1_000 USD\n  -> checking ...\n");
        journal += "2025-05-01 county <- checking 3_000 USD #property-tax\n";
        let book = single("single", "1988-04-12", "", 0, &journal);
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(tally(&book, &outcome, 2025, "mi-income-tax"), "1454.00");
        assert_eq!(outcome.owing(2025, "mi-income-tax"), Some(usd(&book, "-578.00")));
    }
}

mod ohio {
    use super::*;

    fn pair(year: i32, me: &str, jordan: &str, kids: u32) -> Book {
        let journal = format!("{year}-02-01 joint-checking <- acme {me} USD #wages for me\n{year}-02-01 joint-checking <- acme {jordan} USD #wages for jordan\n");
        book("us/oh", &household("us/oh", "household", "", kids), &journal)
    }

    fn parent(year: i32, wages: &str, care: &str, kids: u32) -> Book {
        let mut journal = format!("{year}-02-01 checking <- acme {wages} USD #wages\n");
        if care != "0" {
            journal += &format!("{year}-04-01 checking -> daycare {care} USD #childcare\n");
        }
        book("us/oh", &person("us/oh", "person", "head-of-household", "1988-04-12", "", kids), &journal)
    }

    const NAMES: [&str; 5] = ["oh-income-tax", "oh-first-credits", "oh-joint-filing-credit", "oh-earned-income-credit", "oh-credits"];

    #[test]
    fn the_joint_filing_credit_is_a_share_of_the_tax_by_income_when_each_spouse_has_500_of_their_own() {
        // 2025, each spouse paid 30,000: AGI 60,000; 2 exemptions x 2,150 = 4,300; taxable 55,700; tax 342.00 + 2.75% of
        // 29,650 = 815.375, so 1,157.375 -> 1,157. The exemption credit needs less than 30,000 (it is 55,700): none. The
        // income less exemptions is in the 10% row: 115.7 -> 116.
        assert_eq!(tallies(&pair(2025, "30_000", "30_000", 0), 2025, &NAMES), ["1157.00", "none", "116.00", "none", "116.00"]);
        // Spouses paid 34,500 and 500 (AGI 35,000): 2 x 2,400 = 4,800; taxable 30,200; tax 342.00 + 2.75% of 4,150 = 114.125, so
        // 456.125 -> 456. The income less exemptions 30,200 is in the 15% row: 68.4 -> 68.
        assert_eq!(tallies(&pair(2025, "34_500", "500", 0), 2025, &NAMES), ["456.00", "none", "68.00", "none", "68.00"]);
        // 499 is under 500 of the spouse's own: none.
        assert_eq!(tallies(&pair(2025, "34_501", "499", 0), 2025, &NAMES), ["456.00", "none", "none", "none", "none"]);
        // Each paid 50,000 (AGI 100,000): 2 x 1,900 = 3,800; taxable 96,200; tax 342.00 + 2.75% of 70,150 = 1,929.125, so 2,271.125 -> 2,271; the 5% row: 113.55 -> 114.
        assert_eq!(tallies(&pair(2025, "50_000", "50_000", 0), 2025, &NAMES), ["2271.00", "none", "114.00", "none", "114.00"]);
    }

    #[test]
    fn the_joint_filing_credit_is_at_most_650_and_has_a_ceiling_of_the_year() {
        // 2025, AGI 504,000: 2 x 1,900 = 3,800; taxable 500,200; tax 2,394.32 + 3.125% of 400,200 (12,506.25) = 14,900.57 -> 14,901;
        // 5% = 745.05, so the most, 650.
        assert_eq!(tallies(&pair(2025, "252_000", "252_000", 0), 2025, &NAMES), ["14901.00", "none", "650.00", "none", "650.00"]);
        // 2026 has one rate above 26,050: AGI 499,998, under the ceiling of 500,000: 2 x 1,900 (the amount of 2025 stands) = 3,800;
        // taxable 496,198; tax 332.00 + 2.75% of 470,148 (12,929.07) = 13,261.07 -> 13,261; 5% = 663.05, so 650.
        assert_eq!(tallies(&pair(2026, "249_999", "249_999", 0), 2026, &NAMES), ["13261.00", "none", "650.00", "none", "650.00"]);
        // AGI 520,000 is over it: no credit (R.C. 5747.05(E)(2)), and no exemptions: tax 332.00 + 2.75% of 493,950 = 13,583.625, so 13,915.625 -> 13,916.
        assert_eq!(tallies(&pair(2026, "260_000", "260_000", 0), 2026, &NAMES), ["13916.00", "none", "none", "none", "none"]);
    }

    #[test]
    fn a_return_whose_pay_is_not_told_by_spouse_has_no_joint_filing_credit() {
        let book = book("us/oh", &household("us/oh", "household", "", 0), "2025-02-01 joint-checking <- acme 60_000 USD #wages\n");
        assert_eq!(tallies(&book, 2025, &NAMES), ["1157.00", "none", "none", "none", "none"]);
    }

    #[test]
    fn the_earned_income_credit_is_30_percent_of_the_federal_one_and_the_tax_limits_it() {
        // 2025, head of household, one child, pay 40,000: AGI 40,000; 2 x 2,400 = 4,800; taxable 35,200; tax 342.00 + 2.75% of 9,150
        // (251.625) = 593.625 -> 594. The federal credit: 4,328 less 15.98% of 16,675 (2,664.665) = 1,663.335 -> 1,663; 30% = 498.9 -> 499.
        let names = ["earned-income-credit", "oh-income-tax", "oh-earned-income-credit", "oh-credits"];
        assert_eq!(tallies(&parent(2025, "40_000", "0", 1), 2025, &names), ["1663.00", "594.00", "499.00", "499.00"]);
        // Two children: 3 x 2,400 = 7,200; taxable 32,800; tax 342.00 + 2.75% of 6,750 (185.625) = 527.625 -> 528. The federal credit
        // 7,152 less 21.06% of 16,675 (3,511.755) = 3,640.245 -> 3,640; 30% = 1,092, but the tax leaves 528: the credit is 528.
        assert_eq!(tallies(&parent(2025, "40_000", "0", 2), 2025, &names), ["3640.00", "528.00", "528.00", "528.00"]);
        // 2024: tax 360.69 + 2.75% of 9,150 (251.625) = 612.315 -> 612; the federal credit 4,213 less 15.98% of 17,305 (2,765.339) =
        // 1,447.661 -> 1,448; 30% = 434.4 -> 434.
        assert_eq!(tallies(&parent(2024, "40_000", "0", 1), 2024, &names), ["1448.00", "612.00", "434.00", "434.00"]);
    }

    #[test]
    fn the_credit_for_child_and_dependent_care_is_the_federal_credit_before_the_tax_under_20000_and_a_quarter_of_it_to_40000() {
        let names = ["child-care-credit", "oh-child-care-credit"];
        // 2025, one child, care 3,000. Pay 18,000: the rate 35% less 2 points (3,000 over 15,000 is 2 steps of 2,000) = 33%: 990 before the
        // tax, which is nothing (the standard deduction), so the federal credit is 0; Ohio's is the whole 990.
        assert_eq!(tallies(&parent(2025, "18_000", "3_000", 1), 2025, &names), ["none", "990.00"]);
        // Pay 35,000: 10 steps, 25%: 750 before the tax; a quarter is 187.5 -> 188.
        assert_eq!(tallies(&parent(2025, "35_000", "3_000", 1), 2025, &["oh-child-care-credit"]), ["188.00"]);
        // Pay 39,999: 13 steps, 22%: 660; a quarter is 165. Pay 40,000 is not under 40,000: none.
        assert_eq!(tallies(&parent(2025, "39_999", "3_000", 1), 2025, &["oh-child-care-credit"]), ["165.00"]);
        assert_eq!(tallies(&parent(2025, "40_000", "3_000", 1), 2025, &["oh-child-care-credit"]), ["none"]);
        // 2026 begins at 50% (Public Law 119-21): pay 35,000, 10 steps: 40% of 3,000 = 1,200; a quarter is 300.
        assert_eq!(tallies(&parent(2026, "35_000", "3_000", 1), 2026, &["oh-child-care-credit"]), ["300.00"]);
    }

    #[test]
    fn the_credits_are_taken_in_the_order_of_the_schedule_and_the_tax_limits_the_sum() {
        // 2025, head of household, one child, pay 35,000, care 3,000: AGI 35,000; 4,800 exemptions; taxable 30,200; tax 456.
        // The care credit 188 (first credits 188); the tax left 268. The earned income credit: 4,328 less 15.98% of 11,675 (1,865.665)
        // = 2,462.335 -> 2,462; 30% = 738.6 -> 739, limited to the 268 left. All credits 456: nothing owed.
        let names = ["oh-income-tax", "oh-first-credits", "oh-earned-income-credit", "oh-credits"];
        let book = parent(2025, "35_000", "3_000", 1);
        assert_eq!(tallies(&book, 2025, &names), ["456.00", "188.00", "268.00", "456.00"]);
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(outcome.owing(2025, "oh-income-tax"), None, "nothing is owed");
    }
}

mod indiana {
    use super::*;

    fn lone(year: i32, filing: &str, county: &str, kids: u32, wages: &str, property: &str) -> Book {
        let mut journal = format!("{year}-02-01 checking <- acme {wages} USD #wages\n");
        if property != "0" {
            journal += &format!("{year}-05-01 county <- checking {property} USD #property-tax\n");
        }
        book("us/in", &person("us/in", "in-person", filing, "1988-04-12", &format!("  county {county}\n"), kids), &journal)
    }

    #[test]
    fn the_earned_income_credit_is_10_percent_of_the_federal_one_and_is_paid_beyond_the_tax() {
        let names = ["earned-income-credit", "in-earned-income-credit", "in-taxable-income", "in-state-tax", "in-county-tax", "in-income-tax"];
        // 2025, head of household with one child, pay 30,000: the federal credit 4,328 less 15.98% of 6,675 (1,066.665) = 3,261.335 -> 3,261;
        // Indiana 10% = 326.1 -> 326. Exemptions: 1,000 for the filer and 1,000 for the child and 1,500 more for the child under 19 = 3,500;
        // taxable 26,500; 3% = 795; Marion 2.02% = 535.3 -> 535. Owed 795 + 535 - 326 = 1,004.
        assert_eq!(tallies(&lone(2025, "head-of-household", "marion", 1, "30_000", "0"), 2025, &names), ["3261.00", "326.00", "26500.00", "795.00", "535.00", "1004.00"]);
        // 2024, pay 26,100: row 26,100; 4,213 less 15.98% of 3,405 (544.119) = 3,668.881 -> 3,669; 10% = 366.9 -> 367. Taxable 26,100 - 3,500 = 22,600;
        // 3.05% = 689.3 -> 689; Marion 2.02% = 456.52 -> 457. Owed 689 + 457 - 367 = 779.
        assert_eq!(tallies(&lone(2024, "head-of-household", "marion", 1, "26_100", "0"), 2024, &names), ["3669.00", "367.00", "22600.00", "689.00", "457.00", "779.00"]);
        // Pay so small that the tax is nothing: the credit is paid. Pay 12,000 in 2025: the federal credit is 34% of 12,000 (the row
        // midpoint 12,025 is under the amount 12,730) = 4,088.5 -> 4,089; Indiana 408.9 -> 409. Taxable 12,000 - 3,500 = 8,500; 255 and 171.7 -> 172.
        // Owed 255 + 172 - 409 = 18.
        assert_eq!(tallies(&lone(2025, "head-of-household", "marion", 1, "12_000", "0"), 2025, &names), ["4089.00", "409.00", "8500.00", "255.00", "172.00", "18.00"]);
    }

    #[test]
    fn the_earned_income_credit_of_a_joint_return_with_two_children() {
        // 2025, pay 40,000: 7,152 less 21.06% of 9,555 (2,012.283) = 5,139.717 -> 5,140; 10% = 514. Exemptions 2 x 1,000 + 2 x 1,000 + 2 x 1,500 = 7,000;
        // taxable 33,000; 3% = 990; Marion 2.02% = 666.6 -> 667. Owed 990 + 667 - 514 = 1,143.
        let people = household("us/in", "in-household", "  county marion\n", 2);
        let book = book("us/in", &people, "2025-02-01 joint-checking <- acme 40_000 USD #wages\n");
        assert_eq!(tallies(&book, 2025, &["earned-income-credit", "in-earned-income-credit", "in-taxable-income", "in-income-tax"]), ["5140.00", "514.00", "33000.00", "1143.00"]);
    }

    #[test]
    fn the_lake_county_credit_replaces_the_homeowners_deduction() {
        let names = ["in-home-deduction", "in-lake-credit", "in-taxable-income", "in-state-tax", "in-county-tax", "in-income-tax"];
        // 2025, a single filer in Lake County (1.5%), pay 17,000, property tax 3,000. The deduction is 2,500; Indiana AGI 17,000 - 2,500 = 14,500 less
        // the exemption 1,000 = 13,500; with the deduction given back 16,000, under 18,000: the credit is the tax, 3,000, up to 300.
        // With the credit: 3% of 16,000 = 480, 1.5% = 240, less 300 = 420; with the deduction: 405 + 202.5 -> 203 = 608. The credit.
        // The filer, 37 with no children, has the federal credit too: 649 (7.65% of 8,490) less 7.65% of the 6,405 over 10,620 (489.98) = 159,
        // and Indiana's 10% is 15.9 -> 16: owed 420 - 16 = 404.
        assert_eq!(tallies(&lone(2025, "single", "lake", 0, "17_000", "3_000"), 2025, &names), ["2500.00", "300.00", "16000.00", "480.00", "240.00", "404.00"]);
        // Between 18,000 and 18,600 it is half of the difference from 18,600: pay 19,300, so 17,000 + ... : 19,300 - 2,500 - 1,000 = 15,800; 18,300 with the
        // deduction given back; (18,600 - 18,300) x 0.5 = 150. Credit: 549 + 274.5 -> 275 - 150 = 674; deduction: 474 + 237 = 711.
        assert_eq!(tallies(&lone(2025, "single", "lake", 0, "19_300", "3_000"), 2025, &names), ["2500.00", "150.00", "18300.00", "549.00", "275.00", "674.00"]);
        // At 18,600 and over: none, and the deduction is kept: pay 20,000: 20,000 - 2,500 - 1,000 = 16,500 (19,000 with the deduction back).
        // 3% = 495; 1.5% = 247.5 -> 248.
        assert_eq!(tallies(&lone(2025, "single", "lake", 0, "20_000", "3_000"), 2025, &names), ["2500.00", "none", "16500.00", "495.00", "248.00", "743.00"]);
        // The credit is no more than the tax paid: 200 of tax is a credit of 200 (the deduction is 200 too).
        assert_eq!(tallies(&lone(2025, "single", "lake", 0, "17_000", "200"), 2025, &["in-lake-credit"]), ["200.00"]);
        // Another county has none.
        assert_eq!(tallies(&lone(2025, "single", "marion", 0, "17_000", "3_000"), 2025, &["in-lake-credit"]), ["none"]);
        // A married individual filing separately: the maximum 150 under 9,000: pay 8,000, tax 1,000: deduction 1,000; 7,000 - 1,000 = 6,000;
        // given back 7,000: 3% = 210, 1.5% = 105, less 150 = 165.
        assert_eq!(tallies(&lone(2025, "separate", "lake", 0, "8_000", "1_000"), 2025, &["in-lake-credit", "in-taxable-income", "in-income-tax"]), ["150.00", "7000.00", "165.00"]);
    }
}
