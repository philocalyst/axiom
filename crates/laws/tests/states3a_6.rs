//! The credits of Arizona, Washington and North Dakota that follow the family: Arizona's dependent credit by age with its
//! phase-out, Washington's working families' tax credit (a refund that follows the federal earned income credit), and North
//! Dakota's marriage penalty credit and adoption credit. Each figure is worked by hand from the figures the systems cite
//! (`crates/model/systems/us/{az,wa,nd}.ax`), through the federal laws: the books have pay, dependents and an adoption.

use axiom_model::Book;
use axiom_testkit::*;

/// A single filer born 1988 (or 1975 where the test says) living in `system`, with the dependents in `kids` (name, birthday)
/// and `more` lines after her. The journal is the pay and the rest.
fn lone(system: &str, filing: &str, born: &str, kids: &[(&str, &str)], more: &str, journal: &str) -> Book {
    let mut text = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity me : person\n  born {born}\n  filing {filing}\n  lives {system}\n  checking : deposit\nentity acme : employer\nentity agency : org\n{more}"
    );
    for (name, birthday) in kids {
        text += &format!("entity {name} : person\n  born {birthday}\n  claimed-by me\n");
    }
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  checking 200_000 USD\n{journal}"))])
}

/// A household of two filers, joint, with the dependents in `kids`; the pay is written to the joint account, `for` a spouse
/// or for none.
fn pair(system: &str, kids: &[(&str, &str)], journal: &str) -> Book {
    let mut text = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity family : household\n  filing joint\n  lives {system}\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n"
    );
    for (name, birthday) in kids {
        text += &format!("entity {name} : person\n  born {birthday}\n  claimed-by family\n");
    }
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}

fn pay(year: i32, amount: &str) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

fn pay_to(year: i32, amount: &str, to: &str) -> String {
    format!("{year}-03-01 joint-checking <- acme {amount} USD #wages for {to}\n")
}

/// The figures of `year` once it has closed.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

mod arizona {
    use super::*;

    /// A child under 17 at the end of 2025, one who turned 17 in 2025 (born in the first days of the year before), and a
    /// child who was born on the last day that is 17 at the end of 2025 and one on the first that is 16.
    const YOUNG: (&str, &str) = ("young", "2015-05-05");
    const OLDER: (&str, &str) = ("older", "2008-05-05");

    #[test]
    fn the_credit_is_100_for_a_dependent_under_17_and_25_for_one_who_is_older() {
        // A.R.S. §43-1073.01 (Form 140 Table I): born 2009-01-01 is 16 at the end of 2025 (100), born 2008-12-31 is 17 (25);
        // the child of 10 (100) and the dependent of 20 (25): 100 + 100 + 25 + 25 = 250.
        let kids = [YOUNG, ("last-young", "2009-01-01"), ("last-older", "2008-12-31"), ("grown", "2005-05-05")];
        let book = lone("us/az", "single", "1988-04-12", &kids, "", &pay(2025, "100_000"));
        assert_eq!(figures(&book, 2025, &["az-dependent-credit"]), ["250.00"]);
        // No dependents, no credit.
        let book = lone("us/az", "single", "1988-04-12", &[], "", &pay(2025, "100_000"));
        assert_eq!(figures(&book, 2025, &["az-dependent-credit"]), ["none"]);
    }

    #[test]
    fn the_credit_falls_5_percent_for_each_1000_or_part_over_200000_single_and_400000_joint() {
        // Table V: the credit before the reduction, 100 + 25 = 125 USD, times .95 for the first 1,000 USD over the limit (or
        // part of it), .90 for the next, down to .05 at 19,000 USD over, none beyond; the product is rounded to the dollar.
        let kids = [YOUNG, OLDER];
        let cases = [
            ("200_000", "125.00"), // not over the limit
            ("200_001", "119.00"), // 1 step: 125 x .95 = 118.75
            ("203_000", "106.00"), // 3 steps: 125 x .85 = 106.25
            ("210_000", "63.00"),  // 10 steps: 125 x .50 = 62.50, half away from zero
            ("219_000", "6.00"),   // 19 steps: 125 x .05 = 6.25
            ("219_001", "none"),   // 20 steps: none
        ];
        for (wages, credit) in cases {
            let book = lone("us/az", "single", "1988-04-12", &kids, "", &pay(2025, wages));
            assert_eq!(figures(&book, 2025, &["agi", "az-dependent-credit"]), [format!("{wages}.00").replace('_', ""), credit.to_owned()], "{wages}");
        }
        // Head of household: the same limit of 200,000 USD.
        let book = lone("us/az", "head-of-household", "1988-04-12", &kids, "", &pay(2025, "203_000"));
        assert_eq!(figures(&book, 2025, &["az-dependent-credit"]), ["106.00"]);
        // Joint: the limit is 400,000 USD. 2026: 125 USD for the child under 17 (House Bill 4168) and 25 USD for the other,
        // 150 USD; 10,000 USD over is 10 steps, half: 75.00; at 400,000 USD there is none to take off.
        let book = pair("us/az", &[YOUNG, OLDER], &pay_to(2026, "410_000", "me"));
        assert_eq!(figures(&book, 2026, &["az-dependent-credit"]), ["75.00"]);
        let book = pair("us/az", &[YOUNG, OLDER], &pay_to(2026, "400_000", "me"));
        assert_eq!(figures(&book, 2026, &["az-dependent-credit"]), ["150.00"]);
        // 2024: 100 USD for the child, 10 steps, half: 50.00.
        let book = lone("us/az", "single", "1988-04-12", &[YOUNG], "", &pay(2024, "210_000"));
        assert_eq!(figures(&book, 2024, &["az-dependent-credit"]), ["50.00"]);
    }
}

mod washington {
    use super::*;

    /// The federal earned income credit and the working families' credit it is followed by.
    #[track_caller]
    fn credit(book: &Book, year: i32) -> [String; 2] {
        figures(book, year, &["earned-income-credit", "wa-working-families-credit"]).try_into().unwrap()
    }

    #[test]
    fn the_credit_is_the_most_until_the_reduction_begins_then_falls_to_the_minimum_at_the_federal_limit() {
        // 2025, a single filer of 40 with no child: the most 335 USD, the limit 19,104 USD, the reduction begins 2,500 USD
        // under it, at 16,604 USD (RCW 82.08.0206(3)(b)); the Department's minimum is 50 USD.
        // Federal credit on 15,000 USD of pay: 7.65% of 8,490 is 649.485, or 649; less 7.65% of 15,025 - 10,620 = 4,405, which is
        // 336.98: 312 USD. It is more than nothing, and 15,000 is under 16,604: the most.
        let book = lone("us/wa", "single", "1985-04-12", &[], "", &pay(2025, "15_000"));
        assert_eq!(credit(&book, 2025), ["312.00", "335.00"]);
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(outcome.owing(2025, "wa-working-families-credit"), Some(usd(&book, "-335.00")), "a refund");
        // 18,000 USD: federal 649 - 7.65% of 7,405 (566.48) = 82.52, or 83; Washington 335 x (19,104 - 18,000) / 2,500 =
        // 335 x 0.4416 = 147.94, or 148.
        let book = lone("us/wa", "single", "1985-04-12", &[], "", &pay(2025, "18_000"));
        assert_eq!(credit(&book, 2025), ["83.00", "148.00"]);
        // 19,000 USD: federal 649 - 7.65% of 8,405 (642.98) = 6.02, or 6; Washington 335 x 104 / 2,500 = 13.94, under the
        // minimum: 50 USD.
        let book = lone("us/wa", "single", "1985-04-12", &[], "", &pay(2025, "19_000"));
        assert_eq!(credit(&book, 2025), ["6.00", "50.00"]);
        // 19,200 USD is over the limit: the federal credit is none (649 - 7.65% of 8,605 is less than nothing), and so is the state's.
        let book = lone("us/wa", "single", "1985-04-12", &[], "", &pay(2025, "19_200"));
        assert_eq!(credit(&book, 2025), ["none", "none"]);
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(outcome.owing(2025, "wa-working-families-credit"), None);
    }

    #[test]
    fn the_amounts_and_limits_rise_with_the_children_and_a_joint_return() {
        // 2025, a married couple with two children (under 19): the most 995 USD, the limit 64,430 USD (joint), the reduction
        // begins 5,000 USD under it, at 59,430 USD. On 62,000 USD: 995 x (64,430 - 62,000) / 5,000 = 995 x 0.486 = 483.57, or 484.
        // The federal credit is 40% of 17,880 = 7,152 less 21.06% of 62,025 - 30,470 = 31,555 (6,645.48): 506.52, or 507.
        let kids = [("one", "2015-05-05"), ("two", "2018-05-05")];
        let book = pair("us/wa", &kids, &pay_to(2025, "62_000", "me"));
        assert_eq!(credit(&book, 2025), ["507.00", "484.00"]);
        // On 55,000 USD, under the start of the reduction: the most, 995.
        let book = pair("us/wa", &kids, &pay_to(2025, "55_000", "me"));
        assert_eq!(credit(&book, 2025)[1], "995.00");
        // A head of household with three children has the single limit, 61,555 USD, and the most 1,330 USD, until 56,555 USD.
        let kids = [("one", "2015-05-05"), ("two", "2018-05-05"), ("three", "2020-05-05")];
        let book = lone("us/wa", "head-of-household", "1985-04-12", &kids, "", &pay(2025, "55_000"));
        assert_eq!(credit(&book, 2025)[1], "1330.00");
        // On 60,000 USD: 1,330 x (61,555 - 60,000) / 5,000 = 1,330 x 0.311 = 413.63, or 414. The federal credit: 45% of 17,880 =
        // 8,046 less 21.06% of 60,025 - 23,350 = 36,675 (7,723.76): 322.
        let book = lone("us/wa", "head-of-household", "1985-04-12", &kids, "", &pay(2025, "60_000"));
        assert_eq!(credit(&book, 2025), ["322.00", "414.00"]);
        // A fourth child changes nothing: three or more.
        let kids = [("one", "2015-05-05"), ("two", "2018-05-05"), ("three", "2020-05-05"), ("four", "2022-05-05")];
        let book = lone("us/wa", "head-of-household", "1985-04-12", &kids, "", &pay(2025, "60_000"));
        assert_eq!(credit(&book, 2025)[1], "414.00");
    }

    #[test]
    fn the_amounts_of_2024_are_the_departments() {
        // 2024: a single filer with no child, the most 325 USD, the limit 18,591 USD, the reduction from 16,091 USD. On 17,000 USD:
        // 325 x (18,591 - 17,000) / 2,500 = 325 x 0.6364 = 206.83, or 207. The federal credit: 7.65% of 8,260 = 631.89 (632) less
        // 7.65% of 17,025 - 10,330 = 6,695 (512.17): 120.
        let book = lone("us/wa", "single", "1985-04-12", &[], "", &pay(2024, "17_000"));
        assert_eq!(credit(&book, 2024), ["120.00", "207.00"]);
        // A couple with one child: 640 USD to 56,004 USD joint, from 51,004 USD. On 54,000 USD: 640 x 2,004 / 5,000 = 256.51, or 257.
        // The federal credit: 34% of 12,390 = 4,212.6 (4,213) less 15.98% of 54,025 - 29,640 = 24,385 (3,896.7): 316.
        let book = pair("us/wa", &[("one", "2015-05-05")], &pay_to(2024, "54_000", "me"));
        assert_eq!(credit(&book, 2024), ["316.00", "257.00"]);
    }
}

mod north_dakota {
    use super::*;

    /// The tax before the credits, the marriage penalty credit, the credits taken and the tax of the year.
    const NAMES: [&str; 4] = ["nd-tax-before-credits", "nd-marriage-penalty-credit", "nd-credits", "nd-income-tax"];

    fn spouses(year: i32, first: &str, second: &str) -> Book {
        pair("us/nd", &[], &format!("{}{}", pay_to(year, first, "me"), pay_to(year, second, "jordan")))
    }

    #[test]
    fn the_marriage_penalty_credit_is_the_tax_of_the_joint_schedule_less_the_two_taxes_apart() {
        // 2025: 100,000 and 80,000 USD of pay; the federal taxable income, which North Dakota starts from, is 180,000 less the
        // 31,500 standard deduction: 148,500. Joint schedule: (148,500 - 80,975) x 1.95% = 1,316.74, or 1,317.
        // The lesser spouse's 80,000 is over 47,550; less 15,750 (line 5): 64,250, taxed on the single schedule
        // ((64,250 - 48,475) x 1.95% = 307.61, or 308) and the 84,250 left ((84,250 - 48,475) x 1.95% = 697.61, or 698): 1,006.
        // The credit is 1,317 - 1,006 = 311, under the maximum 312; the tax is 1,006.
        assert_eq!(figures(&spouses(2025, "100_000", "80_000"), 2025, &NAMES), ["1317.00", "311.00", "311.00", "1006.00"]);
        // 140,000 and 60,000 USD: taxable 168,500; joint (168,500 - 80,975) x 1.95% = 1,706.74, or 1,707. The lesser's 60,000 - 15,750
        // = 44,250 is under the single schedule's first rate (0); the rest 124,250: (124,250 - 48,475) x 1.95% = 1,477.61, or 1,478.
        // The credit 1,707 - 1,478 = 229.
        assert_eq!(figures(&spouses(2025, "140_000", "60_000"), 2025, &NAMES), ["1707.00", "229.00", "229.00", "1478.00"]);
    }

    #[test]
    fn the_credit_needs_both_spouses_to_have_qualified_income_over_the_threshold_and_is_limited_to_the_maximum() {
        // The lesser-earning spouse has 40,000 USD, under 47,550 (line 5): none.
        assert_eq!(figures(&spouses(2025, "120_000", "40_000"), 2025, &NAMES[1..2]), ["none"]);
        // One spouse earns it all: none.
        assert_eq!(figures(&spouses(2025, "150_000", "0"), 2025, &NAMES[1..2]), ["none"]);
        // Both spouses over 47,550 (50,000 and 48,000 USD), but the taxable income, 98,000 - 31,500 = 66,500, is under 81,036: none.
        assert_eq!(figures(&spouses(2025, "50_000", "48_000"), 2025, &NAMES[1..2]), ["none"]);
        // 600,000 and 100,000 USD: taxable 668,500. Joint: (298,075 - 80,975) x 1.95% = 4,233.45 and (668,500 - 298,075) x 2.5% =
        // 9,260.62: 13,494. Apart: the lesser's 100,000 - 15,750 = 84,250 is 698, and the rest, 584,250, is
        // (244,825 - 48,475) x 1.95% = 3,828.82 and (584,250 - 244,825) x 2.5% = 8,485.62: 12,314; together 13,012. The
        // difference 482 is over the maximum 312, which is the credit; the tax is 13,494 - 312 = 13,182.
        assert_eq!(figures(&spouses(2025, "600_000", "100_000"), 2025, &NAMES), ["13494.00", "312.00", "312.00", "13182.00"]);
        // 2024 figures (78,836; 46,275; 14,600; 303): 200,000 and 100,000 USD, taxable 300,000 - 29,200 = 270,800. Joint:
        // (270,800 - 78,775) x 1.95% = 3,744.49, or 3,744. Apart: 100,000 - 14,600 = 85,400, (85,400 - 47,150) x 1.95% = 745.88, or
        // 746, and 185,400, (185,400 - 47,150) x 1.95% = 2,695.88, or 2,696: 3,442. The credit 302 is under 303.
        assert_eq!(figures(&spouses(2024, "200_000", "100_000"), 2024, &NAMES), ["3744.00", "302.00", "302.00", "3442.00"]);
    }

    #[test]
    fn a_single_filer_has_no_marriage_penalty_credit() {
        let book = lone("us/nd", "single", "1988-04-12", &[], "", &pay(2025, "200_000"));
        assert_eq!(figures(&book, 2025, &NAMES[1..2]), ["none"]);
    }

    /// A single filer of 50 with a child adopted in the year, `paid` USD of expenses, and `wages` of pay.
    fn adopting(year: i32, wages: &str) -> Book {
        let more = format!("entity kid : person\n  born 2008-01-02\n  claimed-by me\n  adoption-final {year}-06-01\n");
        lone("us/nd", "single", "1975-01-01", &[], &more, &format!("{}{year}-02-01 checking -> agency 20_000 USD #adoption for kid\n", pay(year, wages)))
    }

    #[test]
    fn the_adoption_credit_is_a_tenth_of_the_federal_credit_and_no_more_than_half_the_tax() {
        // 2025, 100,000 USD of pay: the federal credit is 12,280 USD and 5,000 USD refundable (17,280 USD); ten percent is 1,728.
        // The tax: the federal taxable income 84,250, in the Tax Table at 84,275: (84,275 - 48,475) x 1.95% = 698.10, or 698;
        // half is 349, which is the credit; the tax is 349.
        assert_eq!(figures(&adopting(2025, "100_000"), 2025, &["nd-tax-before-credits", "nd-adoption-credit", "nd-income-tax"]), ["698.00", "349.00", "349.00"]);
        // 250,000 USD (under the 259,190 where the federal credit begins to fall): the tax (234,250 - 48,475) x 1.95% = 3,622.61, or
        // 3,623, half 1,811.50: the credit is the tenth, 1,728, and the tax 1,895.
        assert_eq!(figures(&adopting(2025, "250_000"), 2025, &["nd-tax-before-credits", "nd-adoption-credit", "nd-income-tax"]), ["3623.00", "1728.00", "1895.00"]);
        // 2024: the form has the credit of Schedule 3 only (16,810 USD, none refundable): 1,681. 250,000 USD of pay (under 252,150):
        // the tax (235,400 - 47,150) x 1.95% = 3,670.88, or 3,671; the credit 1,681 is under half, 1,835.50; the tax is 1,990.
        assert_eq!(figures(&adopting(2024, "250_000"), 2024, &["nd-tax-before-credits", "nd-adoption-credit", "nd-income-tax"]), ["3671.00", "1681.00", "1990.00"]);
    }
}
