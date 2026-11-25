//! The credits of Oregon, Utah, Idaho, Montana and Hawaii for families, each worked by hand from the figures its system
//! cites (`crates/model/systems/us/XX.ax`) and the forms they cite, at more than one income and family, through the
//! federal laws (the earned income credit, the child tax credit and the care expenses the states read are the federal
//! tallies of the same book).

use axiom_model::Book;
use axiom_testkit::*;

/// A book of a person (or, with `spouse`, a household of two) who `lives us/XX`, with the dependents `kids` (each a birth
/// date and the lines under it) and the journal.
fn book(state: &str, filing: &str, spouse: bool, kids: &[(&str, &str)], journal: &str) -> Book {
    let mut text = format!("base USD\nuse std\nuse us\nuse us/{state}\n\n");
    let by = if spouse { "family" } else { "me" };
    if spouse {
        text += &format!("entity family : household\n  filing {filing}\n  lives us/{state}\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n");
    } else {
        text += &format!("entity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/{state}\n  checking : deposit\n");
    }
    for (n, (born, more)) in kids.iter().enumerate() {
        text += &format!("entity kid-{n} : person\n  born {born}\n  claimed-by {by}\n{more}");
    }
    text += "entity acme : employer\nentity daycare : org\nentity town : municipality\n  state ut\n";
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}

/// The figures of `year`, after it has closed.
#[track_caller]
fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// The pay of `year` to the person's checking account.
fn pay(year: i32, amount: &str) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

mod oregon {
    use super::*;

    // The federal earned income credit of 2025 for one child (Rev. Proc. 2024-40): 4,328 USD up to 12,730 USD of earned
    // income, falling by 15.98% over 23,350 USD (single). The Oregon credit is the share of what `us` figures.

    #[test]
    fn the_earned_income_credit_is_9_percent_of_the_federal_and_12_with_a_child_under_three() {
        // A child born in 2023 is under three at the end of 2025, one born in 2022 is three.
        for (born, credit) in [("2023-06-01", "519.00"), ("2022-03-01", "390.00")] {
            let book = book("or", "single", false, &[(born, "")], &pay(2025, "20_000"));
            // 4,328 x 12% = 519.36; x 9% = 389.52: the credit is in whole dollars.
            assert_eq!(figures(&book, 2025, &["earned-income-credit", "or-earned-income-credit"]), ["4328.00", credit]);
        }
    }

    #[test]
    fn the_earned_income_credit_of_a_joint_return_is_read_from_the_federal_table() {
        // 2024, two children (the younger born in 2021: three at the end of 2024, so 9%), 45,000 USD of pay. Federal: the
        // table row of 45,000 to 45,050 has the middle 45,025; 6,960 - 21.06% x (45,025 - 29,640) = 3,720.1 -> 3,720.
        // Oregon: 9% x 3,720 = 334.80 -> 335.
        let journal = "2024-03-01 joint-checking <- acme 45_000 USD #wages\n";
        let book = book("or", "joint", true, &[("2019-08-01", ""), ("2021-06-01", "")], journal);
        assert_eq!(figures(&book, 2024, &["earned-income-credit", "or-earned-income-credit"]), ["3720.00", "335.00"]);
    }

    #[test]
    fn there_is_no_oregon_earned_income_credit_where_the_federal_has_none() {
        let book = book("or", "single", false, &[], &pay(2025, "80_000"));
        assert_eq!(figures(&book, 2025, &["earned-income-credit", "or-earned-income-credit"]), ["none", "none"]);
    }

    // The Oregon Kids Credit of 2025: 1,050 USD for each dependent younger than six, full to a qualifying income of 26,550
    // USD and falling over the next 5,000 USD by the share (to two decimals) that the income is over. The federal tax of
    // these returns is nothing after the child tax credit (single, 15,750 USD standard deduction), so the qualifying
    // income is the pay.

    #[test]
    fn the_kids_credit_falls_over_5000_by_the_share_of_the_income_over_the_start() {
        // (pay, children born, credit)
        let cases: [(&str, &[&str], &str); 6] = [
            ("26_550", &["2022-03-01"], "1050.00"),
            // 27,050 is 500 over: 0.10 x 1,050 = 105; 945.
            ("27_050", &["2022-03-01"], "945.00"),
            // Two children, 800 over: 0.16 x 2,100 = 336; 1,764.
            ("27_350", &["2021-05-05", "2023-02-02"], "1764.00"),
            // 30,550 is 4,000 over: 0.80 x 1,050 = 840; 210.
            ("30_550", &["2022-03-01"], "210.00"),
            ("31_550", &["2022-03-01"], "none"),
            // The child born in 2019 is six at the end of 2025: only the other one counts.
            ("20_000", &["2019-12-31", "2020-01-01"], "1050.00"),
        ];
        for (wages, born, credit) in cases {
            let kids: Vec<(&str, &str)> = born.iter().map(|b| (*b, "")).collect();
            let book = book("or", "single", false, &kids, &pay(2025, wages));
            assert_eq!(figures(&book, 2025, &["or-kids-credit"]), [credit], "{wages} with {born:?}");
        }
    }

    #[test]
    fn the_kids_credit_is_for_five_children_at_most_and_none_on_a_separate_return() {
        let six: Vec<(&str, &str)> = vec![("2021-02-01", ""); 6];
        let alone = book("or", "single", false, &six, &pay(2025, "20_000"));
        assert_eq!(figures(&alone, 2025, &["or-kids-credit"]), ["5250.00"]);
        let apart = book("or", "separate", false, &six, &pay(2025, "20_000"));
        assert_eq!(figures(&apart, 2025, &["or-kids-credit"]), ["none"]);
    }

    #[test]
    fn the_kids_credit_of_2024_is_1000_to_25750_and_gone_at_30750() {
        // Single, a child of three at the end of 2024; 28,250 is 2,500 over: 0.50 x 1,000 = 500; 500. Federal tax: 13,650 of
        // taxable income owes 1,406, which the child tax credit covers, so nothing is subtracted.
        let near = book("or", "single", false, &[("2021-01-02", "")], &pay(2024, "28_250"));
        assert_eq!(figures(&near, 2024, &["or-kids-credit"]), ["500.00"]);
        let over = book("or", "single", false, &[("2021-01-02", "")], &pay(2024, "30_750"));
        assert_eq!(figures(&over, 2024, &["or-kids-credit"]), ["none"]);
    }

    #[test]
    fn the_credits_come_off_what_is_owed_the_refundable_ones_beyond_the_tax() {
        // 2025, single, a child born in 2023, 20,000 USD of pay, nothing withheld. Federal: 20,000 - 15,750 = 4,250 owes 425,
        // all of it covered by the child tax credit. Oregon: 20,000 - 2,835 = 17,165 is taxed on the table at its middle,
        // 17,150: 4.75% x 4,400 = 209, 6.75% x 6,700 = 452.25 -> 452, 8.75% x 6,050 = 529.375 -> 529; 1,190. The exemption
        // credit is 256 x 2 (one filer, one dependent) = 512: 678 owed. Refundable: 12% x 4,328 = 519, and the Kids Credit
        // 1,050 (20,000 is under 26,550): 678 - 519 - 1,050 = -891.
        let book = book("or", "single", false, &[("2023-06-01", "")], &pay(2025, "20_000"));
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(tally(&book, &outcome, 2025, "or-income-tax"), "678.00");
        assert_eq!(outcome.owing(2025, "or-income-tax"), Some(usd(&book, "-891")));
    }

    // The working family household and dependent care credit: the percentage of the table by household size, the income in
    // tenths of the poverty guideline of the size and the age of the youngest child, of the least of the care, the limit
    // and the pay of the one who earned less.

    /// A household of two with two children (born 2019 and 2021); `me` is paid `me` and `jordan` is paid `jordan` (the pay
    /// written `for` each), and `care` is paid to the daycare.
    fn family(year: i32, me: &str, jordan: &str, care: &str) -> Book {
        let journal = format!(
            "{year}-03-01 joint-checking <- acme {me} USD #wages for me\n{year}-03-01 joint-checking <- acme {jordan} USD #wages for jordan\n{year}-06-01 joint-checking -> daycare {care} USD #childcare\n"
        );
        book("or", "joint", true, &[("2019-08-01", ""), ("2021-06-01", "")], &journal)
    }

    #[test]
    fn the_percentage_is_the_row_of_the_income_in_tenths_of_the_poverty_guideline() {
        // 2025, a household of four: the guideline 15,650 + 3 x 5,500 = 32,150 USD, a row 3,215 USD wide. The younger child
        // was born in 2021 (three on January 1, 2025): the column "at least 3 but under 6". Income 45,010 is exactly 14 rows
        // (row M, 59%); one dollar more is the 15th (row N, 53%). The care, 8,000 USD, is under the limit and the pay of
        // the one who earned less (20,000 USD).
        let at = family(2025, "25_010", "20_000", "8_000");
        assert_eq!(figures(&at, 2025, &["or-working-family-care-credit"]), ["4720.00"]);
        let over = family(2025, "25_011", "20_000", "8_000");
        assert_eq!(figures(&over, 2025, &["or-working-family-care-credit"]), ["4240.00"]);
        let below = family(2025, "25_000", "20_000", "8_000");
        assert_eq!(figures(&below, 2025, &["or-working-family-care-credit"]), ["4720.00"]);
    }

    #[test]
    fn the_credit_is_no_more_than_the_pay_of_the_one_who_earned_less() {
        // Income 45,000 (row M, 59%); the care is 8,000, but one earned 5,000: 5,000 x 59% = 2,950.
        let book = family(2025, "40_000", "5_000", "8_000");
        assert_eq!(figures(&book, 2025, &["or-working-family-care-credit"]), ["2950.00"]);
    }

    #[test]
    fn a_child_under_three_a_second_child_and_the_limits_of_12000_and_24000() {
        // 2025, single, a child born in 2024 (under 3): a household of two, a row of 2,115 USD. 25,000 / 2,115 = 11.8: the
        // 12th row, K, 71% under 3. The care 5,000 -> 3,550; 15,000 is cut to the limit of 12,000 for one person: 8,520.
        let few = book("or", "single", false, &[("2024-03-01", "")], &format!("{}2025-05-01 checking -> daycare 5_000 USD #childcare\n", pay(2025, "25_000")));
        assert_eq!(figures(&few, 2025, &["or-working-family-care-credit"]), ["3550.00"]);
        let many = book("or", "single", false, &[("2024-03-01", "")], &format!("{}2025-05-01 checking -> daycare 15_000 USD #childcare\n", pay(2025, "25_000")));
        assert_eq!(figures(&many, 2025, &["or-working-family-care-credit"]), ["8520.00"]);
        // Two children: a household of three, a row of 2,665 USD (26,650 / 10); 40,000 / 2,665 = 15.01: the 16th row, O,
        // 50% under 3. The care of 30,000 is cut to 24,000: 12,000.
        let two = book("or", "single", false, &[("2024-03-01", ""), ("2020-01-05", "")], &format!("{}2025-05-01 checking -> daycare 30_000 USD #childcare\n", pay(2025, "40_000")));
        assert_eq!(figures(&two, 2025, &["or-working-family-care-credit"]), ["12000.00"]);
    }

    #[test]
    fn a_disabled_youngest_has_its_own_columns_and_an_income_over_three_guidelines_has_none() {
        // 2025, single, a disabled child of 14: the column "at least 13 but under 18, if disabled", which is the 6 to 13
        // column of every row. 30,000 / 2,115 = 14.2: the 15th row, N, 50%: 6,000 x 50% = 3,000. A disabled dependent of 20
        // is the last column, "18 or older, if disabled": row N, 33%: 1,980.
        let journal = format!("{}2025-05-01 checking -> daycare 6_000 USD #childcare\n", pay(2025, "30_000"));
        let teen = book("or", "single", false, &[("2010-05-05", "  disabled true\n")], &journal);
        assert_eq!(figures(&teen, 2025, &["or-working-family-care-credit"]), ["3000.00"]);
        let adult = book("or", "single", false, &[("2005-05-05", "  disabled true\n")], &journal);
        assert_eq!(figures(&adult, 2025, &["or-working-family-care-credit"]), ["1980.00"]);
        // 70,000 is over 63,450 (three guidelines of 21,150): row Y, nothing.
        let rich = book("or", "single", false, &[("2024-03-01", "")], &format!("{}2025-05-01 checking -> daycare 6_000 USD #childcare\n", pay(2025, "70_000")));
        assert_eq!(figures(&rich, 2025, &["or-working-family-care-credit"]), ["none"]);
    }

    #[test]
    fn the_guideline_of_each_year_makes_the_rows() {
        // 2024: 15,060 + 5,380 = 20,440 for two, a row of 2,044; a child born in 2020 is four on January 1, 2024: "at least
        // 3 but under 6". 30,000 / 2,044 = 14.7: row N, 53%: 4,000 x 53% = 2,120.
        let journal = format!("{}2024-05-01 checking -> daycare 4_000 USD #childcare\n", pay(2024, "30_000"));
        let early = book("or", "single", false, &[("2020-01-05", "")], &journal);
        assert_eq!(figures(&early, 2024, &["or-working-family-care-credit"]), ["2120.00"]);
        // 2026 (verify): 15,960 + 5,680 = 21,640 for two, a row of 2,164; a child of 2024 is under 3. 30,000 / 2,164 = 13.9:
        // the 14th row, M, 61%: 5,000 x 61% = 3,050.
        let journal = format!("{}2026-05-01 checking -> daycare 5_000 USD #childcare\n", pay(2026, "30_000"));
        let late = book("or", "single", false, &[("2024-03-01", "")], &journal);
        assert_eq!(figures(&late, 2026, &["or-working-family-care-credit"]), ["3050.00"]);
    }

    #[test]
    fn a_separate_return_has_no_care_credit_unless_the_spouses_lived_apart() {
        let journal = format!("{}2025-05-01 checking -> daycare 6_000 USD #childcare\n", pay(2025, "30_000"));
        let book = book("or", "separate", false, &[("2024-03-01", "")], &journal);
        assert_eq!(figures(&book, 2025, &["or-working-family-care-credit"]), ["none"]);
    }
}

mod utah {
    use super::*;

    /// A household of two and the dependents `kids`, the pay of each written `for` them.
    fn pair(year: i32, me: &str, jordan: &str, filing: &str, kids: &[(&str, &str)]) -> Book {
        let journal = format!("{year}-03-01 joint-checking <- acme {me} USD #wages for me\n{year}-03-01 joint-checking <- acme {jordan} USD #wages for jordan\n");
        book("ut", filing, true, kids, &journal)
    }

    fn book_at(wages: &str) -> Book {
        book("ut", "single", false, &[("2023-04-01", "")], &pay(2025, wages))
    }

    #[test]
    fn the_earned_income_credit_is_20_percent_of_the_federal_credit_no_more_than_the_wages() {
        // 2025, single, a child born in 2023. Federal credit at 45,000 USD of pay: the table row of 45,000 to 45,050 has the
        // middle 45,025; 4,328 - 15.98% x (45,025 - 23,350) = 864.3 -> 864. Utah: 20% x 864 = 172.80 -> 173.
        assert_eq!(figures(&book_at("45_000"), 2025, &["earned-income-credit", "ut-earned-income-credit"]), ["864.00", "173.00"]);
        // At 30,000 the row has the middle 30,025: 4,328 - 15.98% x 6,675 = 3,261.3 -> 3,261; 20% = 652.2 -> 652.
        assert_eq!(figures(&book_at("30_000"), 2025, &["earned-income-credit", "ut-earned-income-credit"]), ["3261.00", "652.00"]);
        // On 2,000 of pay the table row of 2,000 to 2,050 has the middle 2,025, 34% of it is 688.5 -> 689, and 20% is 137.8 -> 138,
        // under the wages.
        assert_eq!(figures(&book_at("2_000"), 2025, &["earned-income-credit", "ut-earned-income-credit"]), ["689.00", "138.00"]);
    }

    #[test]
    fn the_child_credit_is_1000_for_each_child_of_the_ages_of_the_year_less_10_cents_over_the_base() {
        // 2025, single, a child under six: the credit is 1,000 to 43,000 USD of modified adjusted gross income, then 10 cents
        // on the dollar over: 45,000 is 2,000 over, 200; 800. 52,000: 9,000 over, 900; 100. 53,000: nothing.
        for (wages, credit) in [("43_000", "1000.00"), ("45_000", "800.00"), ("52_000", "100.00"), ("53_000", "none")] {
            assert_eq!(figures(&book_at(wages), 2025, &["ut-child-credit"]), [credit], "{wages}");
        }
        // The tax-exempt interest is part of the modified adjusted gross income: 1,000 of it on 43,000 of pay is 1,000
        // over, 100 off.
        let journal = format!("{}2025-06-30 checking <- town 1_000 USD\n", pay(2025, "43_000"));
        let book = book("ut", "single", false, &[("2023-04-01", "")], &journal);
        assert_eq!(figures(&book, 2025, &["tax-exempt-interest", "agi", "ut-child-credit"]), ["1000.00", "43000.00", "900.00"]);
    }

    #[test]
    fn the_child_credit_has_the_base_of_the_filing_status() {
        // 2025, two children under six, 60,000 USD of pay: joint, 54,000 base: 6,000 over, 600; 2,000 - 600 = 1,400.
        let joint = pair(2025, "30_000", "30_000", "joint", &[("2022-03-01", ""), ("2024-01-15", "")]);
        assert_eq!(figures(&joint, 2025, &["ut-child-credit"]), ["1400.00"]);
        // The same pay of a head of household with the same children: base 43,000, 17,000 over, 1,700; 300.
        let head = book("ut", "head-of-household", false, &[("2022-03-01", ""), ("2024-01-15", "")], &pay(2025, "60_000"));
        assert_eq!(figures(&head, 2025, &["ut-child-credit"]), ["300.00"]);
        // A head of household on 44,000: 1,000 over, 100; 2,000 - 100 = 1,900.
        let near = book("ut", "head-of-household", false, &[("2022-03-01", ""), ("2024-01-15", "")], &pay(2025, "44_000"));
        assert_eq!(figures(&near, 2025, &["ut-child-credit"]), ["1900.00"]);
        // Separate: base 27,000: on 30,000 of pay, 3,000 over, 300; one child, 700.
        let apart = book("ut", "separate", false, &[("2022-03-01", "")], &pay(2025, "30_000"));
        assert_eq!(figures(&apart, 2025, &["ut-child-credit"]), ["700.00"]);
    }

    #[test]
    fn the_ages_of_the_credit_are_those_of_the_year() {
        // 2024: at least one year old and no more than three on December 31, 2024. Born 2021-02-02 (3) counts, and so does
        // 2023-12-31, who turns one that day; 2020-12-31 (four that day) does not, nor do 2024-01-01 and 2024-03-01 (not yet one).
        for (born, credit) in [("2021-02-02", "1000.00"), ("2020-12-31", "none"), ("2024-03-01", "none"), ("2024-01-01", "none"), ("2023-12-31", "1000.00")] {
            let book = book("ut", "single", false, &[(born, "")], &pay(2024, "30_000"));
            assert_eq!(figures(&book, 2024, &["ut-child-credit"]), [credit], "2024 {born}");
        }
        // 2025 and 2026: under six on December 31: born on January 1 five years before (5) and in the year (0) count, the day
        // before that (6) does not.
        for year in [2025, 2026] {
            for (born, credit) in [(format!("{}-01-01", year - 5), "1000.00"), (format!("{year}-03-01"), "1000.00"), (format!("{}-12-31", year - 6), "none")] {
                let book = book("ut", "single", false, &[(&born, "")], &pay(year, "30_000"));
                assert_eq!(figures(&book, year, &["ut-child-credit"]), [credit], "{year} {born}");
            }
        }
    }

    #[test]
    fn the_child_credit_of_2026_has_the_new_bases() {
        // 2026 (House Bill 290): single base 49,000. 52,000 is 3,000 over, 300; 700. Joint base 61,000: 64,000 -> 700 too.
        let single = book("ut", "single", false, &[("2022-03-01", "")], &pay(2026, "52_000"));
        assert_eq!(figures(&single, 2026, &["ut-child-credit"]), ["700.00"]);
        let joint = pair(2026, "32_000", "32_000", "joint", &[("2022-03-01", "")]);
        assert_eq!(figures(&joint, 2026, &["ut-child-credit"]), ["700.00"]);
    }

    #[test]
    fn the_credits_come_off_the_tax_and_the_tax_is_not_below_nothing() {
        // 2025, single, a child born in 2023, 45,000 USD of pay: 4.5% x 45,000 = 2,025. Taxpayer credit: 6% x (15,750 +
        // 2,111 x 2 persons-counted?) ... the exemption is 2,111 x (1 dependent + 0 born in the year) = 2,111, so
        // 6% x 17,861 = 1,071.66 -> 1,072, less 1.3% x (45,000 - 18,213) = 348.23 -> 348: 724. Tax 1,301. Credits: child 800,
        // earned income 173: 328.
        let book = book_at("45_000");
        assert_eq!(figures(&book, 2025, &["ut-income-tax"]), ["328.00"]);
        // At 30,000: 1,350 - (1,072 - 153) = 431, less the child credit 1,000 and 652: nothing.
        let low = book_at("30_000");
        assert_eq!(figures(&low, 2025, &["ut-income-tax"]), ["none"]);
    }

    #[test]
    fn the_at_home_parent_credit_is_100_for_each_baby_of_a_parent_who_earned_3000_or_less() {
        // 2025, a household with a child born in 2025: the one at home was paid 2,000, the other 40,000: the adjusted gross
        // income is 42,000, under 50,000, and the least pay under 3,000.
        let baby = [("2025-02-01", "")];
        let home = pair(2025, "2_000", "40_000", "joint", &baby);
        assert_eq!(figures(&home, 2025, &["ut-at-home-parent-credit"]), ["100.00"]);
        // 3,001 of pay: none. 51,000 of income: none. A child born December 31, 2024 is 12 months old on the last day: 100;
        // one born December 30, 2024 is older: none.
        let paid = pair(2025, "3_001", "40_000", "joint", &baby);
        assert_eq!(figures(&paid, 2025, &["ut-at-home-parent-credit"]), ["none"]);
        let rich = pair(2025, "2_000", "49_001", "joint", &baby);
        assert_eq!(figures(&rich, 2025, &["ut-at-home-parent-credit"]), ["none"]);
        let edge = pair(2025, "2_000", "40_000", "joint", &[("2024-12-31", "")]);
        assert_eq!(figures(&edge, 2025, &["ut-at-home-parent-credit"]), ["100.00"]);
        let old = pair(2025, "2_000", "40_000", "joint", &[("2024-12-30", "")]);
        assert_eq!(figures(&old, 2025, &["ut-at-home-parent-credit"]), ["none"]);
    }
}

mod idaho {
    use super::*;

    // Idaho taxes the income over a first amount at 5.3% (2025; 5.695% in 2024) and takes the federal standard deduction
    // (15,750 USD single in 2025, 14,600 in 2024, 29,200 joint in 2024).

    #[test]
    fn the_child_credit_is_205_for_each_child_of_16_or_less_and_no_more_than_the_tax() {
        // 2025, single, 40,000 USD of pay: 40,000 - 15,750 = 24,250 over the 4,811 first amount is 19,439 x 5.3% = 1,030.27 ->
        // 1,030. One child is 16 on December 31 (born 2009-01-01) and counts; the other is 17 (born 2008-12-31) and does not:
        // 205 off, 825.
        let kids = [("2009-01-01", ""), ("2008-12-31", "")];
        let one = book("id", "single", false, &kids, &pay(2025, "40_000"));
        assert_eq!(figures(&one, 2025, &["id-tax-before-credits", "id-child-credit", "id-income-tax"]), ["1030.00", "205.00", "825.00"]);
        // 22,000 of pay with two children: 22,000 - 15,750 = 6,250; 1,439 x 5.3% = 76.27 -> 76 of tax, which is under the
        // 410 of the credit: the credit is the tax and nothing is owed.
        let two = book("id", "single", false, &[("2015-05-05", ""), ("2018-05-05", "")], &pay(2025, "22_000"));
        assert_eq!(figures(&two, 2025, &["id-tax-before-credits", "id-child-credit", "id-income-tax"]), ["76.00", "76.00", "none"]);
    }

    #[test]
    fn the_child_credit_of_2024_and_a_joint_return_and_none_in_2026() {
        // 2024, joint, two children, 60,000 USD of pay: 60,000 - 29,200 = 30,800 over 9,346 is 21,454 x 5.695% = 1,221.8
        // -> 1,222; 410 off: 812.
        let joint = book("id", "joint", true, &[("2015-05-05", ""), ("2018-05-05", "")], "2024-03-01 joint-checking <- acme 60_000 USD #wages\n");
        assert_eq!(figures(&joint, 2024, &["id-tax-before-credits", "id-child-credit", "id-income-tax"]), ["1222.00", "410.00", "812.00"]);
        // Idaho Code §63-3029L is for the years before 2026.
        let late = book("id", "single", false, &[("2015-05-05", "")], &pay(2026, "40_000"));
        assert_eq!(figures(&late, 2026, &["id-child-credit"]), ["none"]);
    }

    #[test]
    fn the_deduction_for_care_is_the_least_of_the_expenses_the_limit_and_the_pay_of_the_one_who_earned_less() {
        // 2025, single, a child of five, 40,000 USD of pay and 5,000 of care: the deduction is 5,000. Taxable income 40,000 -
        // 5,000 - 15,750 = 19,250; 14,439 over 4,811 x 5.3% = 765.27 -> 765; less the child credit 205: 560.
        let care = format!("{}2025-05-01 checking -> daycare 5_000 USD #childcare\n", pay(2025, "40_000"));
        let small = book("id", "single", false, &[("2020-05-05", "")], &care);
        assert_eq!(figures(&small, 2025, &["id-care-deduction", "id-subtractions", "id-taxable-income", "id-income-tax"]), ["5000.00", "5000.00", "19250.00", "560.00"]);
        // 15,000 of care is cut to 12,000.
        let more = format!("{}2025-05-01 checking -> daycare 15_000 USD #childcare\n", pay(2025, "40_000"));
        let large = book("id", "single", false, &[("2020-05-05", "")], &more);
        assert_eq!(figures(&large, 2025, &["id-care-deduction"]), ["12000.00"]);
        // A joint return of 30,000 and 4,000 of pay with 6,000 of care: 4,000, the pay of the one who earned less.
        let journal = "2025-03-01 joint-checking <- acme 30_000 USD #wages for me\n2025-03-01 joint-checking <- acme 4_000 USD #wages for jordan\n2025-06-01 joint-checking -> daycare 6_000 USD #childcare\n";
        let pair = book("id", "joint", true, &[("2020-05-05", "")], journal);
        assert_eq!(figures(&pair, 2025, &["id-care-deduction"]), ["4000.00"]);
    }
}

mod montana {
    use super::*;

    #[test]
    fn the_earned_income_credit_is_10_percent_of_the_federal_credit_and_20_from_2026() {
        // 2025, single, a child: the federal credit on 30,000 USD of pay is 4,328 - 15.98% x (30,025 - 23,350) = 3,261 (the
        // table row's middle); Montana's is 10%: 326.1 -> 326. At 45,000 it is 864 (middle 45,025): 86.4 -> 86.
        for (wages, federal, credit) in [("30_000", "3261.00", "326.00"), ("45_000", "864.00", "86.00")] {
            let book = book("mt", "single", false, &[("2015-05-05", "")], &pay(2025, wages));
            assert_eq!(figures(&book, 2025, &["earned-income-credit", "mt-earned-income-credit"]), [federal, credit], "{wages}");
        }
        // 2024, 10% too: the federal credit of one child on 15,000 is the largest, 12,390 x 34% = 4,213.
        let early = book("mt", "single", false, &[("2015-05-05", "")], &pay(2024, "15_000"));
        assert_eq!(figures(&early, 2024, &["earned-income-credit", "mt-earned-income-credit"]), ["4213.00", "421.00"]);
        // 2026, 20%: 13,020 x 34% = 4,427 (the largest) and 20% = 885.4 -> 885.
        let late = book("mt", "single", false, &[("2015-05-05", "")], &pay(2026, "15_000"));
        assert_eq!(figures(&late, 2026, &["earned-income-credit", "mt-earned-income-credit"]), ["4427.00", "885.00"]);
    }

    #[test]
    fn the_earned_income_credit_is_paid_beyond_the_tax() {
        // 2025, single, a child, 15,000 USD of pay and 300 withheld. Federal: the largest credit, 12,730 x 34% = 4,328.2 ->
        // 4,328; Montana 10% = 433 (432.8). The federal tax is nothing, and Montana's: 15,000 - 15,750 is under nothing.
        // The tax is 0, so the credit and the withholding come back: -433 - 300 = -733.
        let journal = "2025-03-01 me <- acme 15_000 USD #wages\n  -> mt-dor 300 USD\n  -> checking ...\n";
        let book = book("mt", "single", false, &[("2015-05-05", "")], journal);
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(tally(&book, &outcome, 2025, "mt-earned-income-credit"), "433.00");
        assert_eq!(outcome.owing(2025, "mt-income-tax"), Some(usd(&book, "-733")));
    }
}

mod hawaii {
    use super::*;

    #[test]
    fn the_earned_income_credit_is_40_percent_of_the_federal_credit_and_refundable() {
        // 2025, single, a child. The federal credit on 30,000 USD of pay is 3,261 (the middle of the table row, 30,025:
        // 4,328 - 15.98% x 6,675), on 45,000 it is 864 (middle 45,025). Hawaii's is 40%: 1,304.4 -> 1,304; 345.6 -> 346.
        for (wages, federal, credit) in [("30_000", "3261.00", "1304.00"), ("45_000", "864.00", "346.00")] {
            let book = book("hi", "single", false, &[("2015-05-05", "")], &pay(2025, wages));
            assert_eq!(figures(&book, 2025, &["earned-income-credit", "hi-earned-income-credit"]), [federal, credit], "{wages}");
        }
        // 2024: 12,390 x 34% = 4,213 on 15,000; 40% is 1,685.2 -> 1,685. 2026: 13,020 x 34% = 4,427; 1,770.8 -> 1,771.
        let early = book("hi", "single", false, &[("2015-05-05", "")], &pay(2024, "15_000"));
        assert_eq!(figures(&early, 2024, &["earned-income-credit", "hi-earned-income-credit"]), ["4213.00", "1685.00"]);
        let late = book("hi", "single", false, &[("2015-05-05", "")], &pay(2026, "15_000"));
        assert_eq!(figures(&late, 2026, &["earned-income-credit", "hi-earned-income-credit"]), ["4427.00", "1771.00"]);
    }

    #[test]
    fn the_credits_come_off_what_is_owed_beyond_the_tax() {
        // 2025, single, a child, 15,000 USD of pay and 100 withheld. Hawaii: the standard deduction 4,400 and two exemptions
        // of 1,144 leave 15,000 - 4,400 - 2,288 = 8,312; the Tax Table takes the middle of the step, 8,325, all in the first
        // bracket (to 9,600): 1.4% x 8,325 = 116.55 -> 117. The food/excise credit is 200 for each of two persons at
        // 15,000 (220 only under 15,000): 400. The earned income credit: 12,730 x 34% = 4,328 and 40% = 1,731
        // (1,731.2). Owed: 117 - 400 - 1,731 - 100 = -2,114.
        let journal = "2025-03-01 me <- acme 15_000 USD #wages\n  -> hi-dotax 100 USD\n  -> checking ...\n";
        let book = book("hi", "single", false, &[("2015-05-05", "")], journal);
        let (_, outcome) = run(&book, "2026-12-31");
        assert_eq!(tally(&book, &outcome, 2025, "hi-earned-income-credit"), "1731.00");
        assert_eq!(tally(&book, &outcome, 2025, "hi-income-tax"), "117.00");
        assert_eq!(outcome.owing(2025, "hi-income-tax"), Some(usd(&book, "-2114")));
    }

    #[test]
    fn the_care_credit_is_a_decimal_of_the_expenses_by_hawaii_income() {
        // 2025, single, a child of five, care of 4,000 USD (the limit for one person is 10,000): the decimal by the
        // adjusted gross income: 20,000 and 25,000 .25 -> 1,000; 25,001 .24 -> 960; 30,000 .24; 55,000 .15 -> 600.
        let care = "2025-05-01 checking -> daycare 4_000 USD #childcare\n";
        for (wages, credit) in [("20_000", "1000.00"), ("25_000", "1000.00"), ("25_001", "960.00"), ("30_000", "960.00"), ("30_001", "920.00"), ("45_001", "800.00"), ("55_000", "600.00")] {
            let book = book("hi", "single", false, &[("2020-05-05", "")], &format!("{}{care}", pay(2025, wages)));
            assert_eq!(figures(&book, 2025, &["hi-care-credit"]), [credit], "{wages}");
        }
    }

    #[test]
    fn the_care_credit_is_limited_to_10000_and_20000_and_to_the_pay_of_the_one_who_earned_less() {
        // One person: 15,000 of care is cut to 10,000; at 55,000 USD, .15: 1,500. Two persons: 25,000 is cut to 20,000: 3,000.
        let one = book("hi", "single", false, &[("2020-05-05", "")], &format!("{}2025-05-01 checking -> daycare 15_000 USD #childcare\n", pay(2025, "55_000")));
        assert_eq!(figures(&one, 2025, &["hi-care-credit"]), ["1500.00"]);
        let two = book("hi", "single", false, &[("2020-05-05", ""), ("2022-05-05", "")], &format!("{}2025-05-01 checking -> daycare 25_000 USD #childcare\n", pay(2025, "55_000")));
        assert_eq!(figures(&two, 2025, &["hi-care-credit"]), ["3000.00"]);
        // A joint return of 30,000 and 6,000 USD of pay (36,000, .22) with 8,000 of care: the pay of the one who earned less,
        // 6,000 x .22 = 1,320.
        let journal = "2025-03-01 joint-checking <- acme 30_000 USD #wages for me\n2025-03-01 joint-checking <- acme 6_000 USD #wages for jordan\n2025-06-01 joint-checking -> daycare 8_000 USD #childcare\n";
        let pair = book("hi", "joint", true, &[("2020-05-05", "")], journal);
        assert_eq!(figures(&pair, 2025, &["hi-care-credit"]), ["1320.00"]);
        // A separate return has none.
        let apart = book("hi", "separate", false, &[("2020-05-05", "")], &format!("{}2025-05-01 checking -> daycare 4_000 USD #childcare\n", pay(2025, "20_000")));
        assert_eq!(figures(&apart, 2025, &["hi-care-credit"]), ["none"]);
    }
}
