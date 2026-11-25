//! What the added laws of Minnesota (Schedules M1SA, M1M, M1R, M1529, M1MT and NIIT), North Dakota (Form ND-1 lines 5, 6,
//! 12, 13 and 15) and South Dakota make of a return, each worked by hand from the figures the systems cite. The books use the
//! real purposes the federal laws count the tallies from: `#treasury-interest`, `#exempt-interest`, `#qualified-dividend`,
//! Social Security paid by the Administration, a refund paid by the state's authority (which needs the year before itemized,
//! or it is no income), `#medical`, `#charity`, `#property-tax` and `#interest of` a home. The federal tallies they make
//! (the taxable part of the benefits, the allowed gifts) are worked by hand too.


use axiom_model::Book;
use axiom_testkit::*;

/// What the purposes that arrive from a bank are; the other purposes are paid out to a payee. Four are special: `social-security`
/// arrives from the Administration, `state-refund` from Minnesota's revenue department, `state-tax` is paid to it, and
/// `interest of house` is the interest of the home.
const INCOME: &[&str] = &["treasury-interest", "exempt-interest", "interest", "dividend", "qualified-dividend"];

/// The journal of a year: `wages` on February 1, then each (purpose, amount) on the first of a later month.
fn journal(year: i32, wages: &str, flows: &[(&str, &str)]) -> String {
    let mut text = if wages == "0" { String::new() } else { format!("{year}-02-01 checking <- acme {wages} USD #wages\n") };
    for (i, (purpose, amount)) in flows.iter().enumerate() {
        let day = format!("{year}-{:02}-01", 3 + i);
        text += &match *purpose {
            "social-security" => format!("{day} checking <- social-security-administration {amount} USD\n"),
            "state-refund" => format!("{day} checking <- mn-revenue {amount} USD\n"),
            "state-tax" => format!("{day} mn-revenue <- checking {amount} USD\n"),
            p if INCOME.contains(&p) => format!("{day} checking <- bank-x {amount} USD #{p}\n"),
            p => format!("{day} payee <- checking {amount} USD #{p}\n"),
        };
    }
    text
}

/// The tallies of the return of `year` as text, in the order asked, run through the end of the year after.
#[track_caller]
fn values(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What the return of `year` owes under `system`, or `none`, run through the end of the year after.
fn owing(book: &Book, year: i32, system: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    outcome.owing(year, system).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

mod minnesota {
    use super::*;

    const HEAD: &str = "base USD\nuse std\nuse us\nuse us/mn\n\n";
    const TAIL: &str = "  checking : deposit\n  college : 529-plan\n    beneficiary me\nentity acme : employer\nentity bank-x : bank\nentity payee : org\nentity lord : landlord\nasset house : home\n";

    /// A single-person book born on `born`.
    fn person(born: &str, filing: &str) -> String {
        format!("{HEAD}entity me : person\n  born {born}\n  filing {filing}\n  lives us/mn\n{TAIL}")
    }

    /// A household of two filing jointly, the first born 1950-03-04 and the second on `second`.
    fn pair(second: &str) -> String {
        format!(
            "{HEAD}entity family : household\n  filing joint\n  lives us/mn\nentity me : person\n  born 1950-03-04\n  member family\nentity jordan : person\n  born {second}\n  member family\n\
             entity acme : employer\nentity bank-x : bank\nentity payee : org\nentity lord : landlord\nentity chase : bank\n  joint-checking : deposit\n    owner family\n  college : 529-plan\n    owner family\n    beneficiary me\n"
        )
    }

    fn book(head: &str, journal: &str) -> Book {
        inline(&[("book.ax", head), ("journal.ax", journal)])
    }

    // ── Schedule M1SA: itemized deductions ─────────────────────────────────────

    #[test]
    fn itemizing_takes_what_exceeds_the_standard_deduction_with_its_floors_and_caps() {
        let flows = [("medical", "12_000"), ("property-tax", "12_000"), ("interest of house", "8_000"), ("charity", "3_000")];
        let names = ["mn-medical-deduction", "mn-tax-deduction", "mn-interest-deduction", "mn-charity-deduction", "mn-itemized-limitation", "mn-itemized-deductions", "mn-deduction", "mn-subtractions", "mn-taxable-income", "mn-income-tax"];
        // 2026, single, pay 100,000: medical 12,000 less 10% of 100,000 = 2,000 (line 4); real estate taxes 12,000 up to 10,000 (line 8); mortgage
        // interest 8,000 (no mortgage debt is booked, so the federal limit on the debt takes none of it); gifts 3,000 less 1% of 100,000 = 2,000
        // (2026 line 20: Minnesota takes the gifts the 60% limit allows, before the federal 0.5% floor of 500, and its own floor is 1%).
        // 2,000 + 10,000 + 8,000 + 2,000 = 22,000, over the standard 15,300 (and over it with the charitable subtraction, (2,000 - 500) / 2 = 750,
        // that goes unused), so it itemizes. Taxable 78,000, in the table's step 78,000 to 78,100, at its middle 78,050:
        // 33,310 x 5.35% = 1,782.085 + 44,740 x 6.8% = 3,042.32 = 4,824.405 -> 4,824.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "100_000", &flows));
        assert_eq!(values(&b, 2026, &names), ["2000.00", "10000.00", "8000.00", "2000.00", "none", "22000.00", "22000.00", "none", "78000.00", "4824.00"]);
        // 2025: no 1% floor (and no federal one), so gifts count whole: 2,000 + 10,000 + 8,000 + 3,000 = 23,000; taxable 77,000, the step's middle
        // 77,050: 32,570 x 5.35% = 1,742.495 + 44,480 x 6.8% = 3,024.64 = 4,767.135 -> 4,767.
        let b = book(&person("1988-04-12", "single"), &journal(2025, "100_000", &flows));
        assert_eq!(values(&b, 2025, &names), ["2000.00", "10000.00", "8000.00", "3000.00", "none", "23000.00", "23000.00", "none", "77000.00", "4767.00"]);
        // Separate: the cap on real estate taxes is 5,000 (2026), so 2,000 + 5,000 + 8,000 + 2,000 = 17,000 against 15,300 (and 750): 17,000.
        let b = book(&person("1988-04-12", "separate"), &journal(2026, "100_000", &flows));
        assert_eq!(values(&b, 2026, &["mn-tax-deduction", "mn-itemized-deductions", "mn-deduction"]), ["5000.00", "17000.00", "17000.00"]);
    }

    #[test]
    fn a_return_with_less_to_itemize_keeps_the_standard_deduction() {
        // 2026 single, pay 60,000: gifts 2,000 less 1% = 1,400 and nothing else: 1,400 against 15,300: the standard deduction.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "60_000", &[("charity", "2_000")]));
        assert_eq!(values(&b, 2026, &["mn-itemized-deductions", "mn-deduction"]), ["1400.00", "15300.00"]);
    }

    #[test]
    fn the_itemized_limitation_takes_three_percent_then_ten_and_stops_at_eighty() {
        let flows = [("medical", "50_000"), ("property-tax", "12_000"), ("interest of house", "40_000"), ("charity", "20_000")];
        let names = ["mn-medical-deduction", "mn-charity-deduction", "mn-itemized-limitation", "mn-itemized-deductions", "mn-standard-deduction", "mn-taxable-income", "mn-income-tax", "mn-alternative-minimum-tax"];
        // 2026 single, pay 400,000: medical 50,000 less 40,000 = 10,000; real estate 10,000; interest 40,000; gifts 20,000 less 4,000 = 16,000.
        // The cut is 3% of (337,800 - 244,400 = 93,400) = 2,802 plus 10% of (400,000 - 337,800 = 62,200) = 6,220, 9,022, under 80% of the
        // 66,000 kept (the medical expenses are not cut). Itemized 10,000 + 66,000 - 9,022 = 66,978 (the standard deduction, cut by
        // the same 9,022, is 6,278). Taxable 333,022 (over the table, so the schedule itself): 1,782.085 + 76,120 x 6.8% = 5,176.16 +
        // 93,720 x 7.85% = 7,357.02 + 129,872 x 9.85% = 12,792.392 = 27,107.657 -> 27,108. The minimum tax: income 400,000 less 10,000 and
        // 16,000 = 374,000, the exemption 73,100 less 25% x (374,000 - 112,500) = 65,375 is 7,725, 366,275 x 6.75% = 24,724.3 -> 24,724,
        // under the tax.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "400_000", &flows));
        assert_eq!(values(&b, 2026, &names), ["10000.00", "16000.00", "9022.00", "66978.00", "6278.00", "333022.00", "27108.00", "none"]);
        // Pay 1,200,000: medical 50,000 less 120,000 is nothing; gifts 20,000 less 12,000 = 8,000; kept 58,000; the cut would be 2,802 + 86,220
        // but is at most 80% of 58,000 = 46,400; itemized 11,600 (the standard deduction is cut to 3,060). Taxable 1,188,400:
        // 1,782.085 + 5,176.16 + 7,357.02 + 985,250 x 9.85% = 97,046.... = 111,362.39 -> 111,362.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "1_200_000", &flows));
        assert_eq!(values(&b, 2026, &["mn-medical-deduction", "mn-itemized-limitation", "mn-itemized-deductions", "mn-standard-deduction", "mn-taxable-income", "mn-income-tax"]), ["none", "46400.00", "11600.00", "3060.00", "1188400.00", "111362.00"]);
    }

    // ── Schedule M1M: the subtractions ─────────────────────────────────────────

    #[test]
    fn treasury_interest_and_the_state_refund_come_off_income() {
        // 2025: pay 60,000 and the tax itemized: 4,000 of Minnesota income tax paid to the department, 8,000 of property tax and 6,000 of gifts
        // are 18,000 itemized (12,000 of state and local taxes, far under the cap of 40,000), over the federal standard deduction 15,750 by 2,250.
        // 2026 single, pay 60,000, Treasury interest 2,000 (in AGI) and a refund of 1,000, which is income, for it is less than the 12,000 of
        // taxes paid, the cap lost none of them, and less than the 2,250 that itemizing saved: AGI 63,000; taxable 63,000 - 15,300 - 2,000
        // - 1,000 = 44,700, in the table's step 44,700 to 44,800, at its middle 44,750: 33,310 x 5.35% = 1,782.085 + 11,440 x 6.8% = 777.92
        // = 2,560.005 -> 2,560.
        let prior = journal(2025, "60_000", &[("state-tax", "4_000"), ("property-tax", "8_000"), ("charity", "6_000")]);
        let b = book(&person("1988-04-12", "single"), &(prior + &journal(2026, "60_000", &[("treasury-interest", "2_000"), ("state-refund", "1_000")])));
        assert_eq!(values(&b, 2026, &["agi", "mn-bond-interest-subtraction", "mn-state-refund-subtraction", "mn-subtractions", "mn-taxable-income", "mn-income-tax"]), ["63000.00", "2000.00", "1000.00", "3000.00", "44700.00", "2560.00"]);
        // Had the year before taken the standard deduction (4,000 of tax and 8,000 of property tax are 12,000, under 15,750), the refund
        // would be no income, and nothing would come off: AGI 62,000; taxable 62,000 - 15,300 - 2,000 = 44,700, the same tax.
        let prior = journal(2025, "60_000", &[("state-tax", "4_000"), ("property-tax", "8_000")]);
        let b = book(&person("1988-04-12", "single"), &(prior + &journal(2026, "60_000", &[("treasury-interest", "2_000"), ("state-refund", "1_000")])));
        assert_eq!(values(&b, 2026, &["agi", "mn-state-refund-subtraction", "mn-subtractions", "mn-taxable-income", "mn-income-tax"]), ["62000.00", "none", "2000.00", "44700.00", "2560.00"]);
    }

    #[test]
    fn social_security_is_subtracted_whole_under_the_threshold_and_by_the_better_method_over_it() {
        let names = ["agi", "taxable-social-security", "mn-social-security-subtraction", "mn-taxable-income", "mn-income-tax"];
        // 2026 single: threshold 86,410. Pay 60,000 and benefits 20,000. Federal: income 60,000 + half the benefits 10,000 = 70,000, 45,000 over 25,000:
        // 9,000 at 50% = 4,500 and 36,000 at 85% = 30,600 are 35,100, but no more than 85% of the benefits, 17,000: that is taxable.
        // AGI 77,000, under the threshold: all 17,000 comes off; taxable 77,000 - 15,300 - 17,000 = 44,700, and the tax of the first test: 2,560.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "60_000", &[("social-security", "20_000")]));
        assert_eq!(values(&b, 2026, &names), ["77000.00", "17000.00", "17000.00", "44700.00", "2560.00"]);
        // Pay 70,000, benefits 30,000: federal income 70,000 + 15,000 = 85,000, 60,000 over: 4,500 + 85% x 51,000 = 43,350 is 47,850, over 85% of
        // the benefits, 25,500: taxable. AGI 95,500, 9,090 over 86,410: 3 steps of 4,000 = 30%: the simplified method leaves 25,500 x 70% = 17,850.
        // The alternate: provisional income 95,500 - 25,500 + 15,000 = 85,000, 15,750 over 69,250, 20% = 3,150, 4,560 - 3,150 = 1,410.
        // The greater, 17,850. Taxable 95,500 - 15,300 - 17,850 = 62,350, the step's middle: 1,782.085 + 29,040 x 6.8% = 1,974.72 = 3,756.805 -> 3,757.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "70_000", &[("social-security", "30_000")]));
        assert_eq!(values(&b, 2026, &names), ["95500.00", "25500.00", "17850.00", "62350.00", "3757.00"]);
        // The alternate method is the greater only when the benefits are small (what the benefits add to the income of the simplified method and to the
        // provisional income is the same, and the alternate falls with that income): pay 87,500, benefits 1,000. Federal: 87,500 + 500 = 88,000, so
        // 85% of 1,000 = 850 is taxable. AGI 88,350, 1,940 over: 1 step, 10%: 765 is left. The alternate: provisional income 88,350 - 850 + 500 = 88,000,
        // 18,750 over 69,250, 20% = 3,750, 4,560 - 3,750 = 810, not more than the 850. The greater, 810. Taxable 88,350 - 15,300 - 810 = 72,240, in the
        // step 72,200 to 72,300, at its middle 72,250: 1,782.085 + 38,940 x 6.8% = 2,647.92 = 4,430.005 -> 4,430.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "87_500", &[("social-security", "1_000")]));
        assert_eq!(values(&b, 2026, &names), ["88350.00", "850.00", "810.00", "72240.00", "4430.00"]);
        // Pay 80,000, benefits 100,000: federal income 80,000 + 50,000 = 130,000, 105,000 over: 4,500 + 85% x 96,000 = 81,600 is 86,100, over 85% of the
        // benefits, 85,000. AGI 165,000, over by more than 36,000 (20 steps, 10 count): the simplified method leaves nothing. The alternate:
        // provisional income 130,000 and 60,750 over 69,250: 12,150 is more than 4,560, so nothing. No subtraction. Taxable 165,000 - 15,300 =
        // 149,700: 1,782.085 + 5,176.16 + 40,270 x 7.85% = 3,161.195 = 10,119.44 -> 10,119.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "80_000", &[("social-security", "100_000")]));
        assert_eq!(values(&b, 2026, &names), ["165000.00", "85000.00", "none", "149700.00", "10119.00"]);
        // 2025 joint (threshold 108,320, 4,000 a step; base 32,000): pay 100,000 and benefits 30,000: federal income 100,000 + 15,000 = 115,000, 83,000
        // over: 6,000 + 85% x 71,000 = 60,350 is 66,350, over 25,500, taxable. AGI 125,500, 17,180 over: 5 steps, 50% off, 12,750 left.
        // The alternate is 5,840 - 20% x (115,000 - 88,630) = 566. The first filer is 65 or older, so the standard deduction is 29,900 + 1,550:
        // taxable 125,500 - 31,450 - 12,750 = 81,300, in the step 81,300 to 81,400, at its middle 81,350: 47,620 x 5.35% = 2,547.67 +
        // 33,730 x 6.8% = 2,293.64 = 4,841.31 -> 4,841.
        let b = book(&pair("1990-02-02"), "2025-02-01 joint-checking <- acme 100_000 USD #wages\n2025-03-01 joint-checking <- social-security-administration 30_000 USD\n");
        assert_eq!(values(&b, 2025, &names), ["125500.00", "25500.00", "12750.00", "81300.00", "4841.00"]);
    }

    #[test]
    fn a_person_65_or_older_with_a_small_income_subtracts_the_credit_for_the_elderly() {
        let names = ["mn-elderly-subtraction", "mn-taxable-income", "mn-income-tax"];
        // 2026 single born 1950, pay 25,000: 9,600 less half of (25,000 - 14,500) = 5,250 is 4,350. The standard deduction is 15,300 + 2,000 = 17,300;
        // taxable 25,000 - 17,300 - 4,350 = 3,350, the middle of the table's step 3,300 to 3,400; tax 3,350 x 5.35% = 179.225 -> 179.
        let b = book(&person("1950-06-15", "single"), &journal(2026, "25_000", &[]));
        assert_eq!(values(&b, 2026, &names), ["4350.00", "3350.00", "179.00"]);
        // At 33,700, the limit, there is none (the income must be under it); one born 1988 has none at any income.
        let b = book(&person("1950-06-15", "single"), &journal(2026, "33_700", &[]));
        assert_eq!(values(&b, 2026, &["mn-elderly-subtraction"]), ["none"]);
        let b = book(&person("1988-04-12", "single"), &journal(2026, "25_000", &[]));
        assert_eq!(values(&b, 2026, &["mn-elderly-subtraction"]), ["none"]);
        // Joint, pay 38,000, one filer 65 or older: 12,000 less half of (38,000 - 14,500) = 11,750 is 250 (the limit is 38,500).
        // Standard deduction 30,600 + 1,600; taxable 38,000 - 32,200 - 250 = 5,550, a step's middle; tax 5,550 x 5.35% = 296.925 -> 297.
        let b = book(&pair("1990-02-02"), "2026-02-01 joint-checking <- acme 38_000 USD #wages\n");
        assert_eq!(values(&b, 2026, &names), ["250.00", "5550.00", "297.00"]);
        // Both filers 65 or older: the limit is 42,000 and the base 18,000: 12,000 less half of 20,000 is 2,000; standard 30,600 + 3,200;
        // taxable 38,000 - 33,800 - 2,000 = 2,200, in the step 2,200 to 2,300, at its middle 2,250; tax 2,250 x 5.35% = 120.375 -> 120. There
        // are no Social Security benefits in this book, so none of the 12,000 is taken by benefits that are not taxable.
        let b = book(&pair("1951-05-05"), "2026-02-01 joint-checking <- acme 38_000 USD #wages\n");
        assert_eq!(values(&b, 2026, &names), ["2000.00", "2200.00", "120.00"]);
        // Benefits that are not taxable take from the 12,000 first: single, born 1950, pay 10,000 and benefits 8,000. Federal income 10,000 + 4,000
        // = 14,000, under 25,000: none taxable, so 8,000 is unpaid, and 9,600 - 8,000 = 1,600, less half the income over 14,500 (none): 1,600.
        // Standard deduction 17,300 is over the income 10,000: taxable nothing.
        let b = book(&person("1950-06-15", "single"), &journal(2026, "10_000", &[("social-security", "8_000")]));
        assert_eq!(values(&b, 2026, &["taxable-social-security", "mn-elderly-subtraction", "mn-taxable-income"]), ["none", "1600.00", "none"]);
    }

    #[test]
    fn a_return_that_does_not_itemize_subtracts_half_the_gifts_over_500() {
        let names = ["mn-charity-subtraction", "mn-subtractions", "mn-deduction", "mn-taxable-income", "mn-income-tax"];
        // 2026 single, pay 60,000, gifts 2,000: allowed 2,000 - 1% x 60,000 = 1,400; less 500 = 900; half is 450. Taxable 60,000 - 15,300 - 450 = 44,250,
        // the step's middle: 1,782.085 + 10,940 x 6.8% = 743.92 = 2,526.005 -> 2,526.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "60_000", &[("charity", "2_000")]));
        assert_eq!(values(&b, 2026, &names), ["450.00", "450.00", "15300.00", "44250.00", "2526.00"]);
        // 2025: no 1% floor: (2,000 - 500) / 2 = 750; taxable 60,000 - 14,950 - 750 = 44,300, in the step 44,300 to 44,400, at its middle 44,350:
        // 1,742.495 + 11,780 x 6.8% = 801.04 = 2,543.535 -> 2,544.
        let b = book(&person("1988-04-12", "single"), &journal(2025, "60_000", &[("charity", "2_000")]));
        assert_eq!(values(&b, 2025, &names), ["750.00", "750.00", "14950.00", "44300.00", "2544.00"]);
    }

    // ── Schedule M1529: the plan credit or the subtraction ─────────────────────

    #[test]
    fn a_529_contribution_takes_the_credit_or_the_subtraction_whichever_leaves_less_tax() {
        let names = ["mn-529-credit", "mn-529-subtraction", "mn-taxable-income", "mn-income-tax", "mn-total-tax"];
        let contribution = |year: i32, wages: &str, amount: &str| format!("{year}-02-01 checking <- acme {wages} USD #wages\n{year}-03-01 college <- checking {amount} USD\n");
        // 2026 single, pay 60,000, 2,000 put in: the credit is half, 1,000, up to 500 (AGI under 98,410); the subtraction would take 1,500 off:
        // the tax on 43,200 (the step's middle 43,250: 1,782.085 + 9,940 x 6.8% = 675.92 = 2,458.005) is 2,458. The credit: the tax on 44,700
        // (the step's middle 44,750: 1,782.085 + 11,440 x 6.8% = 777.92 = 2,560.005) is 2,560, less 500 = 2,060, the smaller of the two.
        let b = book(&person("1988-04-12", "single"), &contribution(2026, "60_000", "2_000"));
        assert_eq!(values(&b, 2026, &names), ["500.00", "none", "44700.00", "2560.00", "2060.00"]);
        // Pay 150,000: the credit's maximum is 500 - 2% x (150,000 - 98,410) < 0, nothing; the subtraction 1,500: taxable 150,000 - 15,300 - 1,500 = 133,200:
        // 1,782.085 + 76,120 x 6.8% = 5,176.16 + 23,770 x 7.85% = 1,865.945 = 8,824.19 -> 8,824 (a credit of nothing would leave 8,942).
        let b = book(&person("1988-04-12", "single"), &contribution(2026, "150_000", "2_000"));
        assert_eq!(values(&b, 2026, &names), ["none", "1500.00", "133200.00", "8824.00", "8824.00"]);
        // 2024 single (threshold 93,610), pay 100,000, 400 put in: credit 200 (the maximum is 500 - 2% x 6,390 = 372.20): taxable 100,000 - 14,575 = 85,425;
        // the step's middle 85,450: 31,690 x 5.35% = 1,695.415 + 53,760 x 6.8% = 3,655.68 = 5,351.095 -> 5,351, less 200 = 5,151 (the
        // subtraction of 400 would leave 5,324).
        let b = book(&person("1988-04-12", "single"), &contribution(2024, "100_000", "400"));
        assert_eq!(values(&b, 2024, &names), ["200.00", "none", "85425.00", "5351.00", "5151.00"]);
        // Joint 2026, pay 190,000, 1,000 put in: the maximum is 500 less 1% of the excess over 98,410, but not under 250; over the second threshold
        // 177,140 by 12,860 it falls by 128.60 more: 121.40 -> 121 (the credit is rounded to the dollar), under half the contribution, 500. The
        // subtraction (1,000 x 6.8% = 68) is worth less. The first filer is 65 or older, so the standard deduction is 30,600 + 1,600:
        // taxable 190,000 - 32,200 = 157,800: tax 2,605.45 (the schedule's base at 48,700) + 109,100 x 6.8% = 7,418.80 = 10,024.25 -> 10,024,
        // less 121 = 9,903 (the subtraction would leave 156,800 taxed: 2,605.45 + 108,100 x 6.8% = 9,956.25 -> 9,956).
        let b = book(&pair("1990-02-02"), "2026-02-01 joint-checking <- acme 190_000 USD #wages\n2026-03-01 college <- joint-checking 1_000 USD\n");
        assert_eq!(values(&b, 2026, &names), ["121.00", "none", "157800.00", "10024.00", "9903.00"]);
    }

    // ── Schedule M1RENT: the renter's credit ───────────────────────────────────

    #[test]
    fn the_renters_credit_is_the_worksheet_of_the_band_the_household_income_falls_in() {
        let rent = |year: i32, wages: &str, rent: &str| format!("{year}-02-01 checking <- acme {wages} USD #wages\n{year}-03-01 lord <- checking {rent} USD #rent\n");
        let names = ["mn-rent-paid", "mn-renters-credit"];
        // 2026 single, income 30,000, rent 12,000: 17% is 2,040. The band 29,470 to 31,740 takes 1.6% of the income, 480, leaving 1,560 of which the
        // claimant pays 20%: 1,248.00 (under the band's maximum, 2,290). The tax, 789, is more than made up: the credit is refundable,
        // so 789 - 1,248.00 = -459 is owed (taxable 14,700, in the table's step 14,700 to 14,800, at its middle 14,750: 14,750 x 5.35% =
        // 789.125 -> 789), less the working family credit of a filer of 19 to 64 without a child, which is also refundable: 4% of the first
        // 9,690 of the earnings, 387.60 -> 388 (the income, 30,000, is under the 32,680 over which it falls): -847.
        let b = book(&person("1988-04-12", "single"), &rent(2026, "30_000", "12_000"));
        assert_eq!(values(&b, 2026, &names), ["12000.00", "1248.00"]);
        assert_eq!(owing(&b, 2026, "mn-income-tax"), "-847.00");
        // Income 70,000, rent 20,000: 3,400; the band 68,000 to 70,280 takes 2% of 70,000 = 1,400, leaving 2,000 of which the claimant pays 45%: 1,100.00.
        let b = book(&person("1988-04-12", "single"), &rent(2026, "70_000", "20_000"));
        assert_eq!(values(&b, 2026, &names), ["20000.00", "1100.00"]);
        // Income 10,000, rent 30,000: 5,100 less 1.1% of 10,000 = 4,990, 90% of it is 4,491, but the band's maximum is 2,700.
        let b = book(&person("1988-04-12", "single"), &rent(2026, "10_000", "30_000"));
        assert_eq!(values(&b, 2026, &["mn-renters-credit"]), ["2700.00"]);
        // A filer 65 or older takes 5,300 off the income: 30,000 is 24,700, in the band 22,670 to 24,920 (1.4%, claimant pays 20%): 2,040 - 345.80 = 1,694.20, 80%:
        // 1,355.36 -> 1,355 (the credit is rounded to the dollar).
        let b = book(&person("1950-06-15", "single"), &rent(2026, "30_000", "12_000"));
        assert_eq!(values(&b, 2026, &["mn-renters-credit"]), ["1355.00"]);
        // At 79,330 and over there is none.
        let b = book(&person("1988-04-12", "single"), &rent(2026, "80_000", "12_000"));
        assert_eq!(values(&b, 2026, &["mn-renters-credit"]), ["none"]);
        // 2025, the band 28,820 to 31,030 (1.6%, 20%): the same 1,248.00 for the same rent and income. 2024: the band 28,010 to 30,160 (1.6%, 20%).
        let b = book(&person("1988-04-12", "single"), &rent(2025, "30_000", "12_000"));
        assert_eq!(values(&b, 2025, &["mn-renters-credit"]), ["1248.00"]);
        let b = book(&person("1988-04-12", "single"), &rent(2024, "30_000", "12_000"));
        assert_eq!(values(&b, 2024, &["mn-renters-credit"]), ["1248.00"]);
    }

    // ── Schedules M1MT and NIIT ────────────────────────────────────────────────

    #[test]
    fn the_net_investment_income_tax_is_one_percent_over_a_million_less_treasury_interest() {
        let names = ["mn-net-investment-income-tax", "mn-taxable-income", "mn-income-tax", "mn-alternative-minimum-tax", "mn-total-tax"];
        // 2026 single: interest 1,200,000 (of which 100,000 Treasury) and dividends 50,000: investment income 1,250,000 less 100,000 = 1,150,000;
        // 1% x 150,000 = 1,500. AGI 1,250,000; the standard deduction is cut to 3,060; taxable 1,250,000 - 3,060 - 100,000 = 1,146,940:
        // 1,782.085 + 5,176.16 + 7,357.02 + 943,790 x 9.85% = 92,962.... = 107,278.58 -> 107,279; total 107,279 + 1,500 = 108,779.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "0", &[("interest", "1_100_000"), ("treasury-interest", "100_000"), ("dividend", "50_000")]));
        assert_eq!(values(&b, 2026, &names), ["1500.00", "1146940.00", "107279.00", "none", "108779.00"]);
        // Under a million of net investment income there is none: 1,000,000 of interest, 100,000 of it Treasury.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "0", &[("interest", "900_000"), ("treasury-interest", "100_000")]));
        assert_eq!(values(&b, 2026, &["mn-net-investment-income-tax"]), ["none"]);
        // 2024 was the first year: the same tax. Interest 1,500,000: 1% x 500,000 = 5,000.
        let b = book(&person("1988-04-12", "single"), &journal(2024, "0", &[("interest", "1_500_000")]));
        assert_eq!(values(&b, 2024, &["mn-net-investment-income-tax"]), ["5000.00"]);
    }

    #[test]
    fn the_alternative_minimum_tax_is_what_six_and_three_quarters_percent_of_the_income_over_the_exemption_adds_to_the_tax() {
        let names = ["mn-income-tax", "mn-alternative-minimum-tax", "mn-total-tax"];
        // 2026 single, pay 400,000, mortgage interest 300,000 itemized (not an adjustment of the minimum tax): the cut is 9,022; itemized 290,978;
        // taxable 109,022; tax 1,782.085 + 75,712 x 6.8% = 5,148.416 = 6,930.501 -> 6,931. Minimum taxable income 400,000; the exemption
        // 73,100 - 25% x 287,500 = 1,225; 398,775 x 6.75% = 26,917.3125 -> 26,917; the minimum tax is 26,917 - 6,931 = 19,986.
        let b = book(&person("1988-04-12", "single"), &journal(2026, "400_000", &[("interest of house", "300_000")]));
        assert_eq!(values(&b, 2026, &names), ["6931.00", "19986.00", "26917.00"]);
        // Nothing was withheld, so the whole total is owed on April 15.
        assert_eq!(owing(&b, 2026, "mn-income-tax"), "26917.00");
    }
}

mod north_dakota {
    use super::*;

    const HEAD: &str = "base USD\nuse std\nuse us\nuse us/nd\n\n";

    fn single(born: &str) -> String {
        format!("{HEAD}entity me : person\n  born {born}\n  filing single\n  lives us/nd\n  checking : deposit\n  college : nd-529-plan\n    beneficiary me\n  other-plan : 529-plan\n    beneficiary me\nentity acme : employer\nentity bank-x : bank\nentity payee : org\n")
    }

    fn joint() -> String {
        format!("{HEAD}entity family : household\n  filing joint\n  lives us/nd\nentity me : person\n  born 1988-02-10\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n  college : nd-529-plan\n    owner family\n    beneficiary me\nentity acme : employer\nentity bank-x : bank\n")
    }

    fn book(head: &str, journal: &str) -> Book {
        inline(&[("book.ax", head), ("journal.ax", journal)])
    }

    #[test]
    fn the_subtractions_come_off_federal_taxable_income() {
        let names = ["taxable-income", "nd-obligation-interest", "nd-dividend-exclusion", "nd-college-save-deduction", "nd-social-security-exclusion", "nd-subtractions", "nd-taxable-income", "nd-income-tax"];
        // 2026 single, pay 80,000, Treasury interest 3,000, qualified dividends 1,000, benefits 5,000, 7,000 put in the College SAVE plan:
        // federal income 80,000 + 3,000 + 1,000 = 84,000; of the benefits, income 84,000 + 2,500 = 86,500, 61,500 over 25,000: 2,500 (half the
        // benefits, under 50% of the 9,000 next) + 85% x 52,500 = 44,625 is 47,125, but no more than 85% of the benefits: 4,250 is taxable. AGI 88,250; federal taxable income 88,250 - 16,100 = 72,150. Subtractions: 3,000 + 40% x 1,000 + 5,000 (the most,
        // 5,000, of the 7,000) + 4,250 (the benefits in income) = 12,650; North Dakota taxable income 59,500, in the table's step 59,500 to 59,550,
        // at its middle 59,525: 1.95% x (59,525 - 49,575 = 9,950) = 194.025 -> 194.
        let flows = "2026-02-01 checking <- acme 80_000 USD #wages\n2026-03-01 checking <- bank-x 3_000 USD #treasury-interest\n2026-04-01 checking <- bank-x 1_000 USD #qualified-dividend\n2026-05-01 checking <- social-security-administration 5_000 USD\n2026-06-01 college <- checking 7_000 USD\n";
        let b = book(&single("1988-04-12"), flows);
        assert_eq!(values(&b, 2026, &names), ["72150.00", "3000.00", "400.00", "5000.00", "4250.00", "12650.00", "59500.00", "194.00"]);
        // A deposit into a plan that is not College SAVE earns nothing.
        let flows = "2026-02-01 checking <- acme 80_000 USD #wages\n2026-06-01 other-plan <- checking 7_000 USD\n";
        let b = book(&single("1988-04-12"), flows);
        assert_eq!(values(&b, 2026, &["nd-college-save-deduction", "nd-subtractions"]), ["none", "none"]);
    }

    #[test]
    fn forty_percent_of_a_net_long_term_gain_is_excluded() {
        // 2026 single: pay 60,000 and a gain of 20,000 held more than a year (100 shares bought 2024-02-01 at 100, sold 2026-06-01 at 300).
        // AGI 80,000; federal taxable income 80,000 - 16,100 = 63,900; 40% of the 20,000 is 8,000; North Dakota taxable income 55,900;
        // in the table's step 55,900 to 55,950, at its middle 55,925: 1.95% x (55,925 - 49,575 = 6,350) = 123.825 -> 124.
        let head = format!("{}commodity VTI : fund\n  precision 4\n\nopening 2024-01-01\n  checking 100_000 USD\n", single("1988-04-12").replace("entity acme", "  fidelity : brokerage\nentity acme"));
        let flows = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2026-02-01 checking <- acme 60_000 USD #wages\n2026-06-01 fidelity 100 VTI -> checking @ 300.00 USD\n";
        let b = book(&head, flows);
        assert_eq!(values(&b, 2026, &["net-long-term-gains", "taxable-income", "nd-gain-exclusion", "nd-taxable-income", "nd-income-tax"]), ["20000.00", "63900.00", "8000.00", "55900.00", "124.00"]);
    }

    #[test]
    fn the_college_save_deduction_is_ten_thousand_on_a_joint_return() {
        // 2026 joint, pay 150,000, 12,000 put in: federal taxable income 150,000 - 32,200 = 117,800; the deduction is at most 10,000; North Dakota
        // taxable income 107,800, over the table's top (100,000), so the schedule itself: 1.95% x (107,800 - 82,800 = 25,000) = 487.50 -> 488.
        let b = book(&joint(), "2026-02-01 joint-checking <- acme 150_000 USD #wages\n2026-03-01 college <- joint-checking 12_000 USD\n");
        assert_eq!(values(&b, 2026, &["nd-college-save-deduction", "nd-taxable-income", "nd-income-tax"]), ["10000.00", "107800.00", "488.00"]);
    }
}

mod south_dakota {
    use super::*;

    #[test]
    fn a_resident_of_south_dakota_owes_it_nothing_whatever_the_income_and_the_status() {
        let head = "base USD\nuse std\nuse us\nuse us/sd\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/sd\n  checking : deposit\nentity acme : employer\nentity bank-x : bank\n";
        let b = inline(&[("book.ax", head), ("journal.ax", "2026-02-01 checking <- acme 2_000_000 USD #wages\n2026-03-01 checking <- bank-x 500_000 USD #interest\n")]);
        let (_, outcome) = run(&b, "2027-12-31");
        assert!(outcome.owed.iter().all(|o| !o.name.starts_with("sd-")), "no obligation is South Dakota's");
        assert!(axiom_model::SYSTEMS.iter().any(|(n, text)| *n == "us/sd" && text.contains("no individual income tax")));
    }
}
