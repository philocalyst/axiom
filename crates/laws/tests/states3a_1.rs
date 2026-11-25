//! The credits of Minnesota and Wisconsin that read the family, each worked by hand from the figures its system cites
//! (`crates/model/systems/us/mn.ax`, `wi.ax`), through the federal laws: the earned income, the dependents and the pay
//! of each filer are the book's, and the federal credits the states take a share of are the ones `us` figures.

use axiom_model::Book;
use axiom_testkit::*;

/// The figures of `year` after it has closed, as text.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    for d in &outcome.diagnostics {
        assert!(!d.message.contains("could not be figured"), "a law faulted: {}", d.message);
    }
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

#[track_caller]
fn one(book: &Book, year: i32, name: &str) -> String {
    figures(book, year, &[name]).remove(0)
}

/// What the state is owed for `year` (negative: a refund), by the obligation of its return.
#[track_caller]
fn owing(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    match outcome.owing(year, name) {
        Some(q) => q.display(book.units[book.base.0 as usize].scale).to_string(),
        None => "none".to_owned(),
    }
}

/// A person filing as `status` in `state`, born `born`, with `under` lines under them, the dependents and other entities
/// in `rest` and the `journal`.
fn person(state: &str, status: &str, born: &str, rest: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n\nentity me : person\n  born {born}\n  filing {status}\n  lives us/{state}\n  checking : deposit\n\nentity acme : employer\nentity daycare : org\nentity landlord : landlord\nentity county : org\n{rest}"
    );
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}

/// A household of two filers, joint, in `state`; the first is born `born`, the second 1987-06-21.
fn household(state: &str, born: &str, rest: &str, journal: &str) -> Book {
    household_with(state, "", born, rest, "", journal)
}

/// The same with the systems `uses` names, and the openings of other accounts in `opened`.
fn household_with(state: &str, uses: &str, born: &str, rest: &str, opened: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n{uses}\nentity family : household\n  filing joint\n  lives us/{state}\nentity me : person\n  born {born}\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\nentity daycare : org\nentity landlord : landlord\nentity county : org\n{rest}"
    );
    inline(&[("book.ax", &text), ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 400_000 USD\n{opened}{journal}"))])
}

/// A dependent of `by`.
fn kid(name: &str, born: &str, by: &str, more: &str) -> String {
    format!("entity {name} : person\n  born {born}\n  claimed-by {by}\n{more}")
}

fn pay(date: &str, amount: &str) -> String {
    format!("{date} checking <- acme {amount} USD #wages\n")
}

fn pay_for(date: &str, amount: &str, who: &str) -> String {
    format!("{date} joint-checking <- acme {amount} USD #wages for {who}\n")
}

mod minnesota {
    use super::*;

    fn mn(status: &str, born: &str, rest: &str, journal: &str) -> Book {
        let journal = format!("opening 2023-12-31\n  checking 100_000 USD\n{journal}");
        person("mn", status, born, rest, &journal)
    }

    fn mn_family(born: &str, rest: &str, journal: &str) -> Book {
        household("mn", born, rest, journal)
    }

    // ─── The child and working family credits (Schedule M1CWFC) ────────────────────────────────────────────────────────

    #[test]
    fn a_parent_with_a_child_gets_the_child_credit_and_four_percent_of_the_earnings() {
        // 2026, head of household, one child under 18, pay 20,000. Earned income 20,000; line 3 is the 9,690 limit; line 4 is
        // 4% x 9,690 = 387.60 -> 388; line 8 is 1 x 1,800; line 9 is 2,188. The income is under 32,680: the credit is all 2,188.
        let book = mn("head-of-household", "1988-04-12", &kid("kid", "2015-05-05", "me", ""), &pay("2026-03-01", "20_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "2188.00");
        // The pay is under the standard deduction (23,000): no tax, and the credit is all refunded.
        assert_eq!(owing(&book, 2026, "mn-income-tax"), "-2188.00");
    }

    #[test]
    fn the_credits_are_cut_by_twelve_percent_of_the_income_over_the_threshold() {
        // 2026, head of household, two children, pay 50,000: 388 + 2 x 1,800 = 3,988. 12% x (50,000 - 32,680 = 17,320) = 2,078.40
        // -> 2,078. The credit is 1,910.
        let kids = format!("{}{}", kid("kid-1", "2015-05-05", "me", ""), kid("kid-2", "2018-08-08", "me", ""));
        let book = mn("head-of-household", "1988-04-12", &kids, &pay("2026-03-01", "50_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "1910.00");
        // The tax: 50,000 less the head of household's 23,000 and two exemptions of 5,300 is 16,400; the Tax Table at the middle
        // of the step, 16,450 x 5.35% = 880.08 -> 880. Owed: 880 - 1,910.
        assert_eq!(owing(&book, 2026, "mn-income-tax"), "-1030.00");
        // At 105,000 the credit is gone: 12% x 72,320 = 8,678 is more than 3,988.
        let book = mn("head-of-household", "1988-04-12", &kids, &pay("2026-03-01", "105_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "none");
    }

    #[test]
    fn a_child_who_turned_18_counts_for_the_older_child_credit_and_the_threshold_rate_is_nine_percent() {
        // 2025, head of household, one child born 2007-06-10 (18 in the year) and a student: a qualifying child of the earned
        // income credit, and a qualifying older child. Pay 15,000: 4% x 9,480 = 379.20 -> 379, plus 1,000 for one older child:
        // 1,379, the maximum the schedule gives for one older child. No child under 18.
        let child = kid("kid", "2007-06-10", "me", "  student true\n");
        let book = mn("head-of-household", "1988-04-12", &child, &pay("2025-03-01", "15_000"));
        assert_eq!(one(&book, 2025, "mn-family-credit"), "1379.00");
        // Pay 40,000: 1,379 less 9% (not 12%: there is an older child and none under 18) x (40,000 - 31,950 = 8,050) = 724.50
        // -> 725 (half away from zero) = 654.
        let book = mn("head-of-household", "1988-04-12", &child, &pay("2025-03-01", "40_000"));
        assert_eq!(one(&book, 2025, "mn-family-credit"), "654.00");
    }

    #[test]
    fn a_joint_return_has_the_higher_threshold() {
        // 2025, joint, two children under 18, pay 60,000 between the two: 379 + 2 x 1,750 = 3,879; 12% x (60,000 - 37,910 =
        // 22,090) = 2,650.80 -> 2,651; the credit is 1,228.
        let kids = format!("{}{}", kid("kid-1", "2015-05-05", "family", ""), kid("kid-2", "2018-08-08", "family", ""));
        let book = mn_family("1988-02-10", &kids, &format!("{}{}", pay_for("2025-03-01", "40_000", "me"), pay_for("2025-03-01", "20_000", "jordan")));
        assert_eq!(one(&book, 2025, "mn-family-credit"), "1228.00");
        // The same pay, single-threshold: a separate return of one filer with the pay of 60,000 and two children has 12% x
        // (60,000 - 31,950 = 28,050) = 3,366: 3,879 - 3,366 = 513.
        let book = mn("head-of-household", "1988-04-12", &kids.replace("family", "me"), &pay("2025-03-01", "60_000"));
        assert_eq!(one(&book, 2025, "mn-family-credit"), "513.00");
    }

    #[test]
    fn a_filer_with_no_children_between_19_and_64_gets_only_the_four_percent() {
        // 2026, single, pay 8,000: 4% x 8,000 = 320; the income is under 32,680.
        let book = mn("single", "1988-04-12", "", &pay("2026-03-01", "8_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "320.00");
        // Pay 33,000: 388 (the limit) less 12% x (33,000 - 32,680 = 320) = 38.40 -> 38: 350.
        let book = mn("single", "1988-04-12", "", &pay("2026-03-01", "33_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "350.00");
        // At 40,000 the credit is gone (12% x 7,320 = 878).
        let book = mn("single", "1988-04-12", "", &pay("2026-03-01", "40_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "none");
        // Born in 1958 the filer was 68 at the end of 2026: no credit. Born in 2008, 18: none either.
        let book = mn("single", "1958-04-12", "", &pay("2026-03-01", "8_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "none");
        let book = mn("single", "2008-04-12", "", &pay("2026-03-01", "8_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "none");
        // Born in 2006 (age 20): the credit, which the federal credit (25 and older) would not give.
        let book = mn("single", "2006-04-12", "", &pay("2026-03-01", "8_000"));
        assert_eq!(one(&book, 2026, "mn-family-credit"), "320.00");
        assert_eq!(one(&book, 2026, "earned-income-credit"), "none");
    }

    #[test]
    fn the_credit_for_a_child_is_paid_without_any_earnings() {
        // 2024, head of household, one child, pay of 1 USD (a return needs some income to be figured): line 4 is 4% of 1, which
        // rounds to 0, and line 8 is 1,750 (the child credit needs no earned income).
        let book = mn("head-of-household", "1988-04-12", &kid("kid", "2015-05-05", "me", ""), &pay("2024-03-01", "1"));
        assert_eq!(one(&book, 2024, "mn-family-credit"), "1750.00");
    }

    // ─── The credit for child and dependent care (Schedule M1CD) ──────────────────────────────────────────────────────

    #[test]
    fn the_care_credit_is_a_share_of_the_expenses_that_falls_with_the_income() {
        // 2025, single parent, one child (born 2020), pay 30,000, care 4,000 -> 3,000 counts. The income is 30,000: 15,000 over
        // is 7.5 steps of 2,000, so 8: 35% - 8 points = 27%; 27% x 3,000 = 810. The income is under 64,150: 810.
        let journal = format!("{}{}", pay("2025-03-01", "30_000"), "2025-04-01 checking -> daycare 4_000 USD #childcare\n");
        let book = mn("single", "1988-04-12", &kid("kid", "2020-03-03", "me", ""), &journal);
        assert_eq!(one(&book, 2025, "mn-dependent-care-credit"), "810.00");
    }

    #[test]
    fn the_care_credit_is_cut_by_five_percent_of_the_income_over_the_limit() {
        // Two children (2019 and 2021), care 7,000 -> 6,000; pay 70,000: 28 steps (55,000 / 2,000 = 27.5): 35% - 28 = 7%, but not
        // under 20%: 20% x 6,000 = 1,200. 2025: the schedule takes 1,200 (two persons) less 5% x (70,000 - 64,150 = 5,850) = 292.50
        // -> 293: 907.
        let kids = format!("{}{}", kid("kid-1", "2019-05-05", "me", ""), kid("kid-2", "2021-09-09", "me", ""));
        let journal = format!("{}{}", pay("2025-03-01", "70_000"), "2025-04-01 checking -> daycare 7_000 USD #childcare\n");
        let book = mn("head-of-household", "1988-04-12", &kids, &journal);
        assert_eq!(one(&book, 2025, "mn-dependent-care-credit"), "907.00");
        // 2026: no ceiling; the credit itself, 1,200, less 5% x (70,000 - 65,610 = 4,390) = 219.50 -> 220: 980.
        let journal = format!("{}{}", pay("2026-03-01", "70_000"), "2026-04-01 checking -> daycare 7_000 USD #childcare\n");
        let book = mn("head-of-household", "1988-04-12", &kids, &journal);
        assert_eq!(one(&book, 2026, "mn-dependent-care-credit"), "980.00");
    }

    #[test]
    fn the_care_credit_is_no_more_than_the_pay_of_the_lesser_earner() {
        // 2025, joint, one child, care 5,000 -> 3,000; the pay is 70,000 and 1,800: the limit is 1,800. 71,800: 20%; the income is
        // over 64,150: 5% x 7,650 = 382.50 -> 383; 20% x 1,800 = 360, which is under 600 - 383 = 217? No: 360 > 217, so the
        // credit is 217.
        let journal = format!("{}{}{}", pay_for("2025-03-01", "70_000", "me"), pay_for("2025-03-01", "1_800", "jordan"), "2025-04-01 joint-checking -> daycare 5_000 USD #childcare\n");
        let book = mn_family("1988-02-10", &kid("kid", "2020-03-03", "family", ""), &journal);
        assert_eq!(one(&book, 2025, "mn-dependent-care-credit"), "217.00");
    }

    #[test]
    fn a_child_born_in_the_year_counts_for_3000_in_2024_and_2025_but_not_in_2026() {
        // 2024, joint, a child born in February and no care: the Worksheet for Child Born in 2024. The pay is 40,000 and 30,000,
        // 70,000 together: step 4 is the smaller of that and 3,000; no other child; line 4 is 3,000. The income 70,000: 20% x 3,000
        // = 600, and 5% x (70,000 - 62,410 = 7,590) = 379.50 -> 380 comes off the ceiling 600: 220.
        let journal = format!("{}{}", pay_for("2024-03-01", "40_000", "me"), pay_for("2024-03-01", "30_000", "jordan"));
        let book = mn_family("1988-02-10", &kid("baby", "2024-02-02", "family", ""), &journal);
        assert_eq!(one(&book, 2024, "mn-dependent-care-credit"), "220.00");
        // 2026: the schedule gives the deemed expenses only to a day care operator: no expenses, no credit.
        let journal = format!("{}{}", pay_for("2026-03-01", "40_000", "me"), pay_for("2026-03-01", "30_000", "jordan"));
        let book = mn_family("1988-02-10", &kid("baby", "2026-02-02", "family", ""), &journal);
        assert_eq!(one(&book, 2026, "mn-dependent-care-credit"), "none");
    }

    #[test]
    fn a_newborn_and_an_older_child_use_the_worksheet_with_the_lesser_pay() {
        // 2025, joint, pay 60,000 and 2,000; a baby born in January, and a child of 2020 with 5,000 of care. The lesser pay is
        // under 3,000, so the worksheet is used: step 4 is the smaller of 62,000 and 3,000; step 5 is the smaller of the 5,000 paid,
        // 60,000 and 2,000: 2,000; 5,000 together (under 6,000). The income is 62,000: 24 steps, 35% - 24 points is under 20%:
        // 20% x 5,000 = 1,000, under 64,150: 1,000.
        let kids = format!("{}{}", kid("baby", "2025-01-15", "family", ""), kid("kid", "2020-03-03", "family", ""));
        let journal = format!("{}{}{}", pay_for("2025-03-01", "60_000", "me"), pay_for("2025-03-01", "2_000", "jordan"), "2025-04-01 joint-checking -> daycare 5_000 USD #childcare for kid\n");
        let book = mn_family("1988-02-10", &kids, &journal);
        assert_eq!(one(&book, 2025, "mn-dependent-care-credit"), "1000.00");
    }

    // ─── The marriage credit (Schedule M1MA) ──────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_marriage_credit_of_the_2026_table() {
        // 2026, joint, pay 50,000 and 40,000. Federal AGI 90,000; the standard deduction 30,600; taxable income 59,400. The lesser
        // spouse's 40,000 is in the row 40,000 - 41,000 (middle 40,500); the 59,400 is in the column 59,000 - 69,000 (middle 64,000):
        // spouse A's taxable income 40,500 - 15,300 = 25,200 pays 1,348.20; spouse B's 64,000 - 25,200 = 38,800 pays 1,782.08 +
        // 5,490 x 6.8% = 373.32 = 2,155.40; together 3,503.60. The joint tax on 64,000 is 2,605.45 + 15,300 x 6.8% = 1,040.40 =
        // 3,645.85. The credit is 142.25 -> 142, the cell of the table (row 40,000, column 59,000) which reads 142.
        let journal = format!("{}{}", pay_for("2026-03-01", "50_000", "me"), pay_for("2026-03-01", "40_000", "jordan"));
        let book = mn_family("1988-02-10", "", &journal);
        assert_eq!(figures(&book, 2026, &["mn-taxable-income", "mn-marriage-credit"]), ["59400.00", "142.00"]);
        // The tax of the return is the Tax Table's at 59,450: 2,605.45 + 10,750 x 6.8% = 731.00 = 3,336.45 -> 3,336; less 142.
        assert_eq!(one(&book, 2026, "mn-total-tax"), "3194.00");
    }

    #[test]
    fn the_marriage_credit_of_the_2025_table_at_the_edge_of_the_first_row() {
        // 2025, joint, pay 70,000 and 31,000 (the lowest the schedule allows). AGI 101,000; the standard deduction 29,900; taxable
        // 71,100. The row is 31,000 - 33,000 (32,000) and the column 68,000 - 88,000 (78,000): 32,000 - 14,950 = 17,050 pays 912.18;
        // 78,000 - 17,050 = 60,950 pays 1,742.50 + 28,380 x 6.8% = 1,929.84; the joint tax on 78,000 is 2,547.67 + 30,380 x 6.8% =
        // 2,065.84 = 4,613.51. 4,613.51 - (912.18 + 1,742.50 + 1,929.84) = 28.99 -> 29, the table's cell.
        let journal = format!("{}{}", pay_for("2025-03-01", "70_000", "me"), pay_for("2025-03-01", "31_000", "jordan"));
        let book = mn_family("1988-02-10", "", &journal);
        assert_eq!(one(&book, 2025, "mn-marriage-credit"), "29.00");
        // A spouse under 31,000 has none.
        let journal = format!("{}{}", pay_for("2025-03-01", "70_000", "me"), pay_for("2025-03-01", "30_999", "jordan"));
        let book = mn_family("1988-02-10", "", &journal);
        assert_eq!(one(&book, 2025, "mn-marriage-credit"), "none");
        // Pay not written for either spouse is nobody's: no credit.
        let journal = "2025-03-01 joint-checking <- acme 101_000 USD #wages\n";
        let book = mn_family("1988-02-10", "", journal);
        assert_eq!(one(&book, 2025, "mn-marriage-credit"), "none");
    }

    #[test]
    fn the_marriage_credit_is_exact_from_the_limit() {
        // 2026, joint, pay 130,000 and 125,000 (the limit). AGI 255,000; the standard deduction 30,600 less 3% x (255,000 - 244,400)
        // = 318 is 30,282; taxable 224,718, taxed 2,605.45 + 144,780 x 6.8% = 9,845.04 + 31,238 x 7.85% = 2,452.18 = 14,902.67 ->
        // 14,903. The lesser spouse's 125,000 less half the joint deduction 15,300 is 109,700 and pays 1,782.08 + 76,120 x 6.8% =
        // 5,176.16 + 270 x 7.85% = 21.20 (109,700 is 270 over the single filer's second bracket) = 6,979.44 -> 6,979; the rest,
        // 224,718 - 109,700 = 115,018, pays 1,782.08 + 5,176.16 + 5,588 x 7.85% = 438.66 = 7,396.90 -> 7,397. The credit:
        // 14,903 - 6,979 - 7,397 = 527, under the ceiling of 1,894.
        let journal = format!("{}{}", pay_for("2026-03-01", "130_000", "me"), pay_for("2026-03-01", "125_000", "jordan"));
        let book = mn_family("1988-02-10", "", &journal);
        assert_eq!(figures(&book, 2026, &["mn-taxable-income", "mn-income-tax", "mn-marriage-credit"]), ["224718.00", "14903.00", "527.00"]);
    }

    #[test]
    fn the_marriage_credit_reads_a_spouses_pension_as_income() {
        // 2026, joint: one spouse's pay is 90,000; the other has a pension of 36,000 (distributions) and no pay. The pension is
        // income of the second column: the lesser income is 36,000, in the row 36,000 - 37,000, which with an AGI of 126,000 less
        // 30,600 is 95,400 taxable (column 89,000 - 99,000, middle 94,000): the credit is the table's cell, 99 (row 38,000 - 39,000
        // is 113; this is row 36,000: 84), worked below.
        // 36,500 - 15,300 = 21,200 pays 1,134.20; 94,000 - 21,200 = 72,800 pays 1,782.08 + 39,490 x 6.8% = 2,685.32 = 4,467.40; the
        // joint tax on 94,000: 2,605.45 + 45,300 x 6.8% = 3,080.40 = 5,685.85; 5,685.85 - 5,601.60 = 84.25 -> 84.
        let journal = format!("{}{}", pay_for("2026-03-01", "90_000", "me"), "2026-04-01 jordan-401k -> joint-checking 36_000 USD for jordan\n");
        let book = household_with("mn", "use us/401k\n", "1988-02-10", "entity fidelity : broker\n  jordan-401k : 401k\n    owner jordan\n", "  jordan-401k 100_000 USD\n", &journal);
        let [dist, credit] = figures(&book, 2026, &["distributions", "mn-marriage-credit"]).try_into().unwrap();
        assert_eq!(dist, "36000.00", "the pension is a distribution");
        assert_eq!(credit, "84.00");
    }
}

mod wisconsin {
    use super::*;

    fn wi(status: &str, born: &str, rest: &str, journal: &str) -> Book {
        let journal = format!("opening 2023-12-31\n  checking 100_000 USD\n{journal}");
        person("wi", status, born, rest, &journal)
    }

    fn wi_family(rest: &str, journal: &str) -> Book {
        household("wi", "1988-02-10", rest, journal)
    }

    // ─── The earned income credit (Form 1 line 30) ─────────────────────────────────────────────────────────────────────

    #[test]
    fn the_credit_is_a_share_of_the_federal_credit_by_the_children() {
        // 2026, head of household, pay 20,000, which is past the earned income amount and under the phase-out (23,890). The
        // federal credit is the rate times the earned income amount, rounded: one child 34% x 13,020 = 4,426.80 -> 4,427; two
        // children 40% x 18,290 = 7,316; three 45% x 18,290 = 8,230.50 -> 8,231. Wisconsin: 4%, 11% and 34% of those.
        let cases = [(1, "4427.00", "177.00"), (2, "7316.00", "805.00"), (3, "8231.00", "2799.00")];
        for (count, federal, state) in cases {
            let book = wi("head-of-household", "1988-04-12", &with_kids(String::new(), "me", count), &pay("2026-03-01", "20_000"));
            assert_eq!(figures(&book, 2026, &["earned-income-credit", "wi-earned-income-credit"]), [federal, state], "{count} children");
        }
    }

    #[test]
    fn the_credit_falls_with_the_federal_credit_in_the_phase_out() {
        // 2026, two children, pay 40,000: 7,316 - 21.06% x (40,025 - 23,890 = 16,135) = 3,398.03 is 3,917.97 -> 3,918; 11% of it is
        // 430.98 -> 431. 2025, one child, pay 30,000: 4,328 - 15.98% x (30,025 - 23,350 = 6,675) = 1,066.67 is 3,261.33 -> 3,261; 4% is
        // 130.44 -> 130.
        let book = wi("head-of-household", "1988-04-12", &with_kids(String::new(), "me", 2), &pay("2026-03-01", "40_000"));
        assert_eq!(figures(&book, 2026, &["earned-income-credit", "wi-earned-income-credit"]), ["3918.00", "431.00"]);
        let book = wi("head-of-household", "1988-04-12", &with_kids(String::new(), "me", 1), &pay("2025-03-01", "30_000"));
        assert_eq!(figures(&book, 2025, &["earned-income-credit", "wi-earned-income-credit"]), ["3261.00", "130.00"]);
    }

    #[test]
    fn a_filer_without_a_child_has_none_and_the_credit_is_paid_beyond_the_tax() {
        // No child: the federal credit (2026, 7.65% x 8,025 = 613.91 -> 614: the table takes the middle of the 50 USD row) and none of Wisconsin's.
        let book = wi("single", "1988-04-12", "", &pay("2026-03-01", "8_000"));
        assert_eq!(figures(&book, 2026, &["earned-income-credit", "wi-earned-income-credit"]), ["614.00", "none"]);
        // One child, pay 20,000, head of household: the standard deduction is 18,030 less 22.515% of the middle of the income's step
        // (20,250) over 20,120, 29.27, is 18,000.73 -> 18,001; the exemptions are 2 x 700; taxable 20,000 - 18,001 - 1,400 = 599,
        // taxed by the Tax Table at the middle of its 100 USD step: 3.5% x 550 = 19.25 -> 19. The credit of 177 is paid beyond
        // it: 19 - 177 = -158.
        let book = wi("head-of-household", "1988-04-12", &with_kids(String::new(), "me", 1), &pay("2026-03-01", "20_000"));
        assert_eq!(figures(&book, 2026, &["wi-taxable-income", "wi-income-tax"]), ["599.00", "19.00"]);
        assert_eq!(owing(&book, 2026, "wi-income-tax"), "-158.00");
    }

    // ─── The additional child and dependent care credit (Schedule WI-2441) ─────────────────────────────────────────────

    #[test]
    fn the_care_credit_has_the_higher_limit_and_the_federal_decimal() {
        // 2025, head of household, one child (2020), pay 30,000, care 12,000: the limit is 10,000. 30,000 is 7.5 steps of 2,000
        // over 15,000, 8: 27%; 27% x 10,000 = 2,700.
        let journal = format!("{}{}", pay("2025-03-01", "30_000"), "2025-04-01 checking -> daycare 12_000 USD #childcare\n");
        let book = wi("head-of-household", "1988-04-12", &kid("kid", "2020-03-03", "me", ""), &journal);
        assert_eq!(one(&book, 2025, "wi-care-credit"), "2700.00");
        // Two children and 25,000 of care: 20,000; the income 45,000 is 15 steps: 20%: 4,000.
        let kids = format!("{}{}", kid("kid-1", "2019-05-05", "me", ""), kid("kid-2", "2021-09-09", "me", ""));
        let journal = format!("{}{}", pay("2025-03-01", "45_000"), "2025-04-01 checking -> daycare 25_000 USD #childcare\n");
        let book = wi("head-of-household", "1988-04-12", &kids, &journal);
        assert_eq!(one(&book, 2025, "wi-care-credit"), "4000.00");
    }

    #[test]
    fn the_care_credit_is_no_more_than_the_pay_of_the_lesser_earner() {
        // 2025, joint, one child, care 12,000, pay 70,000 and 5,000: 5,000 counts. 75,000 is 30 steps: 20%: 1,000.
        let journal = format!("{}{}{}", pay_for("2025-03-01", "70_000", "me"), pay_for("2025-03-01", "5_000", "jordan"), "2025-04-01 joint-checking -> daycare 12_000 USD #childcare\n");
        let book = wi_family(&kid("kid", "2020-03-03", "family", ""), &journal);
        assert_eq!(one(&book, 2025, "wi-care-credit"), "1000.00");
    }

    // ─── The married couple credit (Schedule 2) ─────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_married_couple_credit_is_three_percent_of_the_lesser_pay_to_480() {
        // 2026, joint, pay 50,000 and 12,000: 3% x 12,000 = 360. Pay 40,000 and 30,000: 16,000 is the most counted: 480.
        let journal = format!("{}{}", pay_for("2026-03-01", "50_000", "me"), pay_for("2026-03-01", "12_000", "jordan"));
        assert_eq!(one(&wi_family("", &journal), 2026, "wi-married-couple-credit"), "360.00");
        let journal = format!("{}{}", pay_for("2026-03-01", "40_000", "me"), pay_for("2026-03-01", "30_000", "jordan"));
        assert_eq!(one(&wi_family("", &journal), 2026, "wi-married-couple-credit"), "480.00");
        // Pay written for no one is nobody's, and a spouse without pay has none: no credit.
        assert_eq!(one(&wi_family("", "2026-03-01 joint-checking <- acme 70_000 USD #wages\n"), 2026, "wi-married-couple-credit"), "none");
        assert_eq!(one(&wi_family("", &pay_for("2026-03-01", "70_000", "me")), 2026, "wi-married-couple-credit"), "none");
    }

    #[test]
    fn the_credits_come_off_the_tax_together_and_no_more_than_it() {
        // 2026, joint, pay 40,000 and 30,000: the married couple credit is 3% x 16,000 = 480. The standard deduction at 70,000 (the
        // middle of the step, 70,250) is 25,840 - 19.778% x (70,250 - 29,040) = 8,150.51 is 17,689.49 -> 17,689; the exemptions
        // 2 x 700; taxable 70,000 - 17,689 - 1,400 = 50,911; the Tax Table at the middle of the step, 50,950: 20,150 x 3.5% =
        // 705.25 + 30,800 x 4.4% = 1,355.20 = 2,060.45 -> 2,060. Less 480: 1,580.
        let journal = format!("{}{}", pay_for("2026-03-01", "40_000", "me"), pay_for("2026-03-01", "30_000", "jordan"));
        let book = wi_family("", &journal);
        assert_eq!(figures(&book, 2026, &["wi-taxable-income", "wi-credits", "wi-income-tax"]), ["50911.00", "480.00", "1580.00"]);
        // Pay of 6,000 and 5,000: no taxable income, no tax; the credit 3% x 5,000 = 150 is limited to the tax: none.
        let journal = format!("{}{}", pay_for("2026-03-01", "6_000", "me"), pay_for("2026-03-01", "5_000", "jordan"));
        let book = wi_family("", &journal);
        assert_eq!(figures(&book, 2026, &["wi-married-couple-credit", "wi-credits", "wi-income-tax"]), ["150.00", "none", "none"]);
    }

    // ─── The school property tax credit (Form 1 line 16) ────────────────────────────────────────────────────────────────

    #[test]
    fn the_renters_credit_is_read_from_the_table() {
        // 2025, single: rent of 500 a month for 12 months, 6,000 in all, without the heat: the table row 6,000 to 6,100 gives
        // 182 (3% x 6,050 = 181.50, half up); with the heat: 145 (2.4% x 6,050 = 145.20).
        let rent = (1..=12).map(|m| format!("2025-{m:02}-01 checking -> landlord 500 USD #rent\n")).collect::<String>();
        let book = wi("single", "1988-04-12", "", &format!("{}{}", pay("2025-03-01", "60_000"), rent));
        assert_eq!(one(&book, 2025, "wi-school-property-credit"), "182.00");
        let heated = rent.replace("#rent", "#rent-with-heat");
        let book = wi("single", "1988-04-12", "", &format!("{}{}", pay("2025-03-01", "60_000"), heated));
        assert_eq!(one(&book, 2025, "wi-school-property-credit"), "145.00");
        // Rent of 12,500 or more is the top: 300.
        let big = (1..=10).map(|m| format!("2025-{m:02}-01 checking -> landlord 1_250 USD #rent\n")).collect::<String>();
        let book = wi("single", "1988-04-12", "", &format!("{}{}", pay("2025-03-01", "60_000"), big));
        assert_eq!(one(&book, 2025, "wi-school-property-credit"), "300.00");
    }

    #[test]
    fn the_homeowners_credit_and_the_two_together_are_limited() {
        // Property tax of 1,000: the row 1,000 to 1,025 gives 122 (12% x 1,012.50 = 121.50, half up). Of 2,600: 300.
        let book = wi("single", "1988-04-12", "", &format!("{}{}", pay("2025-03-01", "60_000"), "2025-11-01 checking -> county 1_000 USD #property-tax\n"));
        assert_eq!(one(&book, 2025, "wi-school-property-credit"), "122.00");
        let book = wi("single", "1988-04-12", "", &format!("{}{}", pay("2025-03-01", "60_000"), "2025-11-01 checking -> county 2_600 USD #property-tax\n"));
        assert_eq!(one(&book, 2025, "wi-school-property-credit"), "300.00");
        // Rent of 6,000 without heat (182) and tax of 1,000 (122) together are 304: 300, and 150 for a separate return.
        let rent = (1..=12).map(|m| format!("2025-{m:02}-01 checking -> landlord 500 USD #rent\n")).collect::<String>();
        let journal = format!("{}{}{}", pay("2025-03-01", "60_000"), rent, "2025-11-01 checking -> county 1_000 USD #property-tax\n");
        assert_eq!(one(&wi("single", "1988-04-12", "", &journal), 2025, "wi-school-property-credit"), "300.00");
        assert_eq!(one(&wi("separate", "1988-04-12", "", &journal), 2025, "wi-school-property-credit"), "150.00");
    }

    // ─── The homestead credit (Schedule H) ──────────────────────────────────────────────────────────────────────────────

    #[test]
    fn the_homestead_credit_of_an_owner_is_read_from_tables_a_and_b() {
        // 2025, single, born 1950, pay 9,000 and property tax of 2,000. Household income 9,000; the taxes are 2,000, so line 16 is
        // 1,460. Table A: 9,000 is in the row 8,980 to 9,095 (middle 9,037.50): 1,460 x (9,037.50 - 8,060) / 16,620 = 85.87 -> 86.
        // Line 18: 1,460 - 86 = 1,374, in the row 1,370 to 1,380 of Table B: 80% x 1,375 = 1,100.
        let journal = format!("{}{}", pay("2025-03-01", "9_000"), "2025-11-01 checking -> county 2_000 USD #property-tax\n");
        let book = wi("single", "1950-03-03", "", &journal);
        assert_eq!(one(&book, 2025, "wi-homestead-credit"), "1100.00");
        // It is paid beyond the tax, which is none (the school credit, limited to the tax, is none): owed -1,100.
        assert_eq!(owing(&book, 2025, "wi-income-tax"), "-1100.00");
    }

    #[test]
    fn the_homestead_credit_of_a_renter_counts_twenty_percent_of_rent_with_heat() {
        // 2025, single, born 1950, pay 20,000, rent with heat of 6,000: 20% = 1,200 (line 16). Table A: 20,000 in 19,905 to 20,020
        // (19,962.50): 1,460 x 11,902.50 / 16,620 = 1,045.6 -> 1,046. Line 18: 154; Table B row 150 to 160: 80% x 155 = 124.
        let rent = (1..=12).map(|m| format!("2025-{m:02}-01 checking -> landlord 500 USD #rent-with-heat\n")).collect::<String>();
        let book = wi("single", "1950-03-03", "", &format!("{}{}", pay("2025-03-01", "20_000"), rent));
        assert_eq!(one(&book, 2025, "wi-homestead-credit"), "124.00");
        // At 25,000 there is none (24,680 or more).
        let book = wi("single", "1950-03-03", "", &format!("{}{}", pay("2025-03-01", "25_000"), rent));
        assert_eq!(one(&book, 2025, "wi-homestead-credit"), "none");
    }

    #[test]
    fn the_homestead_credit_counts_the_untaxed_benefits_and_takes_500_for_each_dependent() {
        // 2025, single, born 1950, pay 5,000 and Social Security of 12,000 (none of it taxed): household 17,000, taxes 1,500 -> 1,460.
        // Table A: 17,000 is in the row 16,915 to 17,030 (16,972.50): 1,460 x 8,912.50 / 16,620 = 782.9 -> 783. Line 18: 677; Table B:
        // row 670 to 680, 80% x 675 = 540.
        let journal = format!("{}{}{}", pay("2025-03-01", "5_000"), "2025-02-01 checking <- social-security-administration 12_000 USD\n", "2025-11-01 checking -> county 1_500 USD #property-tax\n");
        let book = wi("single", "1950-03-03", "", &journal);
        assert_eq!(one(&book, 2025, "wi-homestead-credit"), "540.00");
        // 2025, head of household, pay 15,000 and two dependents: household 15,000 - 2 x 500 = 14,000, taxes 2,500 -> 1,460. Table A:
        // the row 13,925 to 14,040 (13,982.50): 1,460 x 5,922.50 / 16,620 = 520.27 -> 520. Line 18: 940; Table B: 80% x 945 = 756. A
        // filer under 62 must have earned income: this one has.
        let kids = with_kids(String::new(), "me", 2);
        let journal = format!("{}{}", pay("2025-03-01", "15_000"), "2025-11-01 checking -> county 2_500 USD #property-tax\n");
        let book = wi("head-of-household", "1988-04-12", &kids, &journal);
        assert_eq!(one(&book, 2025, "wi-homestead-credit"), "756.00");
    }

    #[test]
    fn the_retirement_subtraction_that_gives_up_the_credits_is_compared_with_the_net_payment() {
        // 2025, single, born 1955 (70), a 401(k) withdrawal of 20,000 and rent with heat of 6,000. The return with the 24,000
        // subtraction has no taxable income and no tax; the other has the school property tax credit and the homestead credit,
        // which is paid beyond the tax: its net payment is less than none, so it is the return.
        let rent = (1..=12).map(|m| format!("2025-{m:02}-01 checking -> landlord 500 USD #rent-with-heat\n")).collect::<String>();
        let text = "base USD\nuse std\nuse us\nuse us/401k\nuse us/wi\n\nentity me : person\n  born 1955-05-05\n  filing single\n  lives us/wi\n  checking : deposit\n\nentity fidelity : broker\n  retirement : 401k\nentity landlord : landlord\n";
        let journal = format!("opening 2024-12-31\n  retirement 100_000 USD\n  checking 20_000 USD\n2025-03-01 retirement -> checking 20_000 USD\n{rent}");
        let book = inline(&[("book.ax", text), ("journal.ax", &journal)]);
        let [income, refundable] = figures(&book, 2025, &["wi-income", "wi-refundable-credits"]).try_into().unwrap();
        assert_eq!(income, "20000.00", "the 24,000 subtraction was not chosen");
        assert_eq!(refundable, "124.00");
    }
}
