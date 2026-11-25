//! What the Kansas, Michigan and Missouri systems model beyond their brackets: the subtractions and additions the book knows,
//! the itemized deductions, the credits and refunds by income. Every figure is worked by hand from the figures the systems
//! cite and from the tallies `us` counts itself out of the real purposes, kinds and payers: Treasury interest
//! (`#treasury-interest`), Social Security (paid by `social-security-administration`, of which only the part the worksheet of
//! IRC section 86 taxes is income), a state income tax refund (money from the state's authority, income only as far as
//! itemizing saved in the year before, so that year is a figured, itemizing return), medical expenses, gifts, property tax,
//! home interest, state income tax paid to the authority, sales tax in the price at a store, a private pension (money out of
//! an IRA) and the earnings of a sole proprietorship. The returns are in whole dollars, as the laws round them.


use axiom_model::Book;
use axiom_testkit::*;

/// The tallies of the year's return, as text, in the order asked.
#[track_caller]
fn tallies(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What is owed to an authority for the year (negative when it owes the resident), as text.
#[track_caller]
fn owing(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    outcome.owing(year, name).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

/// A resident of `state` (`extra` lines under her, her 529 plan of kind `plan`) with the journal's flows, a home she owns, a
/// payer of Treasury interest and a store whose prices hold 8% of sales tax.
fn resident_with(state: &str, filing: &str, born: &str, extra: &str, plan: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n\nentity me : person\n  born {born}\n  filing {filing}\n{extra}  lives us/{state}\n  checking : deposit\nentity fidelity : broker\n  college : {plan}\n    owner me\n    beneficiary me\nentity acme : employer\nentity shop : org\nentity us-treasury : org\nasset house : home\nkind local : store\n  sales-tax 8%\nentity grocer : local\n"
    );
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}

/// A household of two (the first born `first`, the second `second`) that files jointly, its pay and plan the household's.
fn pair(state: &str, first: &str, second: &str, extra: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n\nentity family : household\n  filing joint\n{extra}  lives us/{state}\nentity me : person\n  born {first}\n  member family\nentity jordan : person\n  born {second}\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity fidelity : broker\n  college : 529-plan\n    owner family\n    beneficiary me\nentity acme : employer\nentity shop : org\n"
    );
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}


mod kansas {
    use super::*;

    const PLAN: &str = "529-plan";

    #[test]
    fn subtractions_take_social_security_treasury_interest_refunds_and_plan_contributions_out_of_kansas_income() {
        // 2024 first, an itemizing year for the refund to be income in 2025: wages 60,000, property tax 4,000, Kansas income tax
        // 3,000 and gifts 8,000: itemized 4,000 + 3,000 + 8,000 = 15,000 (the state and local taxes 7,000 are under the cap of
        // 10,000), 400 over the standard deduction 14,600. A refund of 300 in 2025 is income up to the 400 it saved: 300.
        // 2025, single: wages 40,000, Treasury interest 1,000, Social Security 5,000, a state refund 300; 5,000 into a 529.
        // Total income 40,000 + 1,000 + 300 = 41,300. Social Security: 41,300 + half of 5,000 = 43,800 is 18,800 over the base
        // 25,000; the 9,000 band gives min(2,500, 4,500) = 2,500 and 85% of the 9,800 above it 8,330: 10,830, over the cap of
        // 85% of the benefits, 4,250. AGI 41,300 + 4,250 = 45,550. Subtractions: the taxable benefits 4,250 + 1,000 + 300 +
        // min(5,000, 3,000) = 8,550. Kansas AGI 37,000. Less the standard deduction 3,605 and the exemption 9,160: 24,235.
        // Tax Table: the band (24,200, 24,250], at its middle 24,225: 23,000 at 5.2% is 1,196.00; 1,225 at 5.58% is 68.355:
        // 1,264.355, 1,264.
        let journal = "2024-02-01 checking <- acme 60000 USD #wages\n2024-03-01 shop <- checking 4000 USD #property-tax of house\n2024-03-02 checking -> ksdor 3000 USD\n2024-03-03 shop <- checking 8000 USD #charity\n2025-02-01 checking <- acme 40000 USD #wages\n2025-03-01 checking <- us-treasury 1000 USD #treasury-interest\n2025-04-01 checking <- social-security-administration 5000 USD\n2025-05-01 checking <- ksdor 300 USD\n2025-06-01 college <- checking 5000 USD\n";
        let book = resident_with("ks", "single", "1988-04-12", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["taxable-state-refunds", "taxable-social-security", "agi", "ks-subtractions", "ks-agi", "ks-taxable-income", "ks-income-tax"]), ["300.00", "4250.00", "45550.00", "8550.00", "37000.00", "24235.00", "1264.00"]);
        // A joint return has 6,000 for the plan: wages 60,000 and 8,000 into the plan. AGI 60,000 - 6,000 = 54,000; less
        // 8,240 and 18,320: 27,440, all at 5.2% (the first bracket runs to 46,000). Tax Table: the band (27,400, 27,450], at
        // its middle 27,425: 1,426.10, 1,426.
        let journal = "2025-02-01 joint-checking <- acme 60000 USD #wages\n2025-06-01 college <- joint-checking 8000 USD\n";
        let book = pair("ks", "1988-02-10", "1987-06-21", "", journal);
        assert_eq!(tallies(&book, 2025, &["ks-subtractions", "ks-agi", "ks-taxable-income", "ks-income-tax"]), ["6000.00", "54000.00", "27440.00", "1426.00"]);
    }

    #[test]
    fn itemized_deductions_replace_the_standard_one_when_they_are_more() {
        // 2024, single, wages 80,000; medical 9,000 over 7.5% of 80,000 (6,000) is 3,000; property tax 6,000 (no federal cap);
        // home interest 4,000; gifts 1,500: 14,500 against the standard 3,605 (federally the itemized 6,000 + 3,000 + 4,000 +
        // 1,500 is under the standard 14,600, which makes no difference here). Taxable 80,000 - 14,500 - 9,160 = 56,340.
        // Tax Table: the band (56,300, 56,350], at its middle 56,325: 1,196.00 + 33,325 at 5.58% (1,859.535) = 3,055.535, 3,056.
        let journal = "2024-02-01 checking <- acme 80000 USD #wages\n2024-03-01 shop <- checking 9000 USD #medical\n2024-03-02 shop <- checking 6000 USD #property-tax of house\n2024-03-03 shop <- checking 4000 USD #interest of house\n2024-03-04 shop <- checking 1500 USD #charity\n";
        let book = resident_with("ks", "single", "1988-04-12", "", PLAN, journal);
        assert_eq!(tallies(&book, 2024, &["ks-itemized", "ks-deductions", "ks-taxable-income", "ks-income-tax"]), ["14500.00", "14500.00", "56340.00", "3056.00"]);
        // State income tax and sales tax are not Kansas deductions: 5,000 of income tax leaves the schedule where it was, and
        // so does 4,000 of sales tax (a purchase of 54,000 at a store whose price holds 8%: 54,000 - 54,000 / 1.08 = 4,000) in
        // its place. Federally they count into the taxes (6,000 + 5,000 is cut to the cap, 10,000; 6,000 + 4,000).
        let with_income_tax = format!("{journal}2024-03-05 checking -> ksdor 5000 USD\n");
        let book = resident_with("ks", "single", "1988-04-12", "", PLAN, &with_income_tax);
        assert_eq!(tallies(&book, 2024, &["salt-capped", "ks-itemized"]), ["10000.00", "14500.00"]);
        let with_sales_tax = format!("{journal}2024-03-06 checking -> grocer 54000 USD #household\n");
        let book = resident_with("ks", "single", "1988-04-12", "", PLAN, &with_sales_tax);
        assert_eq!(tallies(&book, 2024, &["sales-taxes", "salt-capped", "ks-itemized"]), ["4000.00", "10000.00", "14500.00"]);
        // Wages 30,000 and 1,000 of property tax: the schedule's 1,000 is under the standard 3,605, which is taken: taxable
        // 30,000 - 3,605 - 9,160 = 17,235. Tax Table: the band (17,200, 17,250], at its middle 17,225: 5.2% is 895.70, 896.
        let journal = "2025-02-01 checking <- acme 30000 USD #wages\n2025-03-02 shop <- checking 1000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1988-04-12", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-itemized", "ks-deductions", "ks-taxable-income", "ks-income-tax"]), ["1000.00", "3605.00", "17235.00", "896.00"]);
    }

    #[test]
    fn the_food_sales_tax_credit_of_2024_is_125_for_each_exemption_of_a_filer_55_or_older_blind_or_disabled_under_30615() {
        // Single, born 1960: 55 all of 2024. Wages 20,000: taxable 20,000 - 3,605 - 9,160 = 7,235. Tax Table: the band (7,200,
        // 7,250], at its middle 7,225: 5.2% is 375.70, 376; the credit 125: 251.
        let journal = "2024-02-01 checking <- acme 20000 USD #wages\n";
        let book = resident_with("ks", "single", "1960-03-03", "", PLAN, journal);
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "251.00");
        // Born 1988 and neither blind nor disabled: no credit, 376.
        let book = resident_with("ks", "single", "1988-03-03", "", PLAN, journal);
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "376.00");
        // Blind at 36: the credit, and the 850 USD more of standard deduction: taxable 20,000 - 4,455 - 9,160 = 6,385, at the
        // middle of its band (6,350, 6,400], 6,375: 331.50, 332 (half away from zero), less 125: 207. Disabled: the credit,
        // and no addition: 251.
        let book = resident_with("ks", "single", "1988-03-03", "  blind true\n", PLAN, journal);
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "207.00");
        let book = resident_with("ks", "single", "1988-03-03", "  disabled true\n", PLAN, journal);
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "251.00");
        // Born 1969-06-01 is 54 on January 1, 2024: not 55 all year. Born 1968-12-31 is.
        let book = resident_with("ks", "single", "1969-06-01", "", PLAN, journal);
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "376.00");
        let book = resident_with("ks", "single", "1968-12-31", "", PLAN, journal);
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "251.00");
        // The income limit, 30,615 USD of federal AGI: at it the credit is 125 (taxable 30,615 - 12,765 = 17,850, the top of
        // its band (17,800, 17,850], middle 17,825: 926.90, 927; owed 802); a dollar over there is none (17,851 is in the band
        // (17,850, 17,900], middle 17,875: 929.50, 930 away from zero).
        let book = resident_with("ks", "single", "1960-03-03", "", PLAN, "2024-02-01 checking <- acme 30615 USD #wages\n");
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "802.00");
        let book = resident_with("ks", "single", "1960-03-03", "", PLAN, "2024-02-01 checking <- acme 30616 USD #wages\n");
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "930.00");
        // Joint, one of the two 55 or older (born 1961, so not 65): 2 exemptions, 250. Wages 30,000: taxable 30,000 - 8,240 - 18,320 = 3,440,
        // at the middle of its band (3,400, 3,450], 3,425: 178.10, 178, and the credit is no more than the tax: nothing is owed.
        let book = pair("ks", "1961-06-01", "1990-01-01", "", "2024-02-01 joint-checking <- acme 30000 USD #wages\n");
        assert_eq!(tallies(&book, 2024, &["ks-taxable-income", "ks-income-tax"]), ["3440.00", "178.00"]);
        assert_eq!(owing(&book, 2024, "ks-income-tax"), "none");
        // The credit ended with 2024. Born 1960 is 65 in 2025, so the standard deduction is 3,605 + 850: taxable 20,000 - 4,455 -
        // 9,160 = 6,385, tax 332 (331.50 away from zero), and no credit.
        let book = resident_with("ks", "single", "1960-03-03", "", PLAN, "2025-02-01 checking <- acme 20000 USD #wages\n");
        assert_eq!(owing(&book, 2025, "ks-income-tax"), "332.00");
    }

    #[test]
    fn the_property_tax_refunds_pay_back_the_larger_of_the_seniors_share_and_the_homestead_percentage() {
        // 2025, single, born 1950 (65 all year), wages 18,000, property tax 2,000. Household income 18,000, under 25,380: the
        // seniors' refund is 75% of 2,000 = 1,500. The homestead refund: 18,000 is in the 17,001 to 18,000 band, 50% of
        // min(2,000, 700) = 350. The larger is paid: -1,500.
        let journal = "2025-02-01 checking <- acme 18000 USD #wages\n2025-03-01 shop <- checking 2000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1950-06-15", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["1500.00"]);
        assert_eq!(owing(&book, 2025, "ks-homestead-refund"), "-1500.00");
        // Over the seniors' limit, 25,381, the homestead refund is the one: the 5% band (26,001 and over is not yet 5%: 25,381 is
        // in 25,001 to 26,000, 10%): 10% of 700 = 70.
        let journal = "2025-02-01 checking <- acme 25381 USD #wages\n2025-03-01 shop <- checking 2000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1950-06-15", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["70.00"]);
        // At the seniors' limit, 25,380, the seniors' share still applies: 1,500.
        let journal = "2025-02-01 checking <- acme 25380 USD #wages\n2025-03-01 shop <- checking 2000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1950-06-15", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["1500.00"]);
        // Born 1969-06-01: 55 all of 2025 (before 1970-01-01), not 65. Wages 8,500: the 8,001 to 9,000 band, 88% of
        // min(3,000, 700) = 616.
        let journal = "2025-02-01 checking <- acme 8500 USD #wages\n2025-03-01 shop <- checking 3000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1969-06-01", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["616.00"]);
        // Born 1970-01-01 is 54 at the start of 2025 and is not old enough, unless blind or disabled.
        let book = resident_with("ks", "single", "1970-01-01", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["none"]);
        let book = resident_with("ks", "single", "1970-01-01", "  disabled true\n", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["616.00"]);
        // Half the Social Security counts for the homestead refund (all of it for the seniors'), and the taxable part of it
        // is in the federal AGI and is taken out of it: wages 22,400 and benefits 7,000. Total income 22,400 and half the
        // benefits make 25,900, 900 over the base 25,000: half of it, 450, is taxable (under half the benefits). AGI 22,850;
        // without the taxable benefits 22,400, and half the benefits 3,500: household 25,900, the 25,001 to 26,000 band,
        // 10% of min(2,000, 700) = 70. (Were the taxable 450 left in, 26,350 would be in the 5% band and give 35.)
        let journal = "2025-02-01 checking <- acme 22400 USD #wages\n2025-02-02 checking <- social-security-administration 7000 USD\n2025-03-01 shop <- checking 2000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1969-06-01", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["taxable-social-security", "agi", "ks-homestead-refund"]), ["450.00", "22850.00", "70.00"]);
        // The top of the table, 43,389: 5% of 700 = 35; a dollar over, nothing.
        let journal = "2025-02-01 checking <- acme 43389 USD #wages\n2025-03-01 shop <- checking 3000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1969-06-01", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["35.00"]);
        let journal = "2025-02-01 checking <- acme 43390 USD #wages\n2025-03-01 shop <- checking 3000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1969-06-01", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["none"]);
        // A refund under 5 USD is not paid: 5% of 90 is 4.50; of 100, 5.00 is.
        let journal = "2025-02-01 checking <- acme 30000 USD #wages\n2025-03-01 shop <- checking 90 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1969-06-01", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["none"]);
        let journal = "2025-02-01 checking <- acme 30000 USD #wages\n2025-03-01 shop <- checking 100 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1969-06-01", "", PLAN, journal);
        assert_eq!(tallies(&book, 2025, &["ks-homestead-refund"]), ["5.00"]);
        // 2024: the table's top is 42,600 and the seniors' limit 24,500. 42,600: 5% of 700 = 35; 24,501, born 1950: the 24,001
        // to 25,000 band, 15% of 700 = 105, the seniors' refund being out.
        let journal = "2024-02-01 checking <- acme 42600 USD #wages\n2024-03-01 shop <- checking 3000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1950-06-15", "", PLAN, journal);
        assert_eq!(tallies(&book, 2024, &["ks-homestead-refund"]), ["35.00"]);
        let journal = "2024-02-01 checking <- acme 24501 USD #wages\n2024-03-01 shop <- checking 3000 USD #property-tax of house\n";
        let book = resident_with("ks", "single", "1950-06-15", "", PLAN, journal);
        assert_eq!(tallies(&book, 2024, &["ks-homestead-refund"]), ["105.00"]);
    }
}

mod missouri {
    use super::*;

    /// A resident of Missouri who files `filing`, born `born`, with a brokerage, a 529 plan, an IRA (a million in it from the
    /// start, the source of a private pension) and the journal's flows.
    fn single(filing: &str, born: &str, extra: &str, journal: &str) -> Book {
        let text = format!(
            "base USD\nuse std\nuse us\nuse us/ira\nuse us/mo\n\nentity me : person\n  born {born}\n  filing {filing}\n{extra}  lives us/mo\n  checking : deposit\n  fidelity : brokerage\n  college : 529-plan\n    beneficiary me\n  retire : ira\nentity acme : employer\nentity buyer : org\nentity us-treasury : org\n\ncommodity VTI : fund\n  precision 4\n\nopening 2024-01-01\n  checking 100_000 USD\n  retire 1_000_000 USD\n\n"
        );
        inline(&[("book.ax", &text), ("journal.ax", journal)])
    }

    /// A joint household of two born `first` and `second`, the first with an IRA.
    fn family(first: &str, second: &str, journal: &str) -> Book {
        let text = format!(
            "base USD\nuse std\nuse us\nuse us/ira\nuse us/mo\n\nentity family : household\n  filing joint\n  lives us/mo\nentity me : person\n  born {first}\n  member family\nentity jordan : person\n  born {second}\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n  college : 529-plan\n    owner family\n    beneficiary me\nentity vanguard : broker\n  retire : ira\n    owner me\nentity acme : employer\nentity buyer : org\n\nopening 2024-01-01\n  joint-checking 100_000 USD\n  retire 1_000_000 USD\n\n"
        );
        inline(&[("book.ax", &text), ("journal.ax", journal)])
    }

    const RETURN: [&str; 4] = ["mo-agi", "mo-deduction", "mo-taxable-income", "mo-income-tax"];

    #[test]
    fn subtractions_take_treasury_interest_refunds_and_plan_contributions_off_before_the_federal_tax_percentage() {
        // 2024 first, an itemizing year, for the refund to be income in 2025: wages 59,000, property tax 4,000, Missouri income tax
        // 5,000 and gifts 8,000: itemized 4,000 + 5,000 + 8,000 = 17,000 (under the cap on the taxes, 10,000), 2,400 over the
        // standard deduction 14,600. The refund of 1,000 in 2025 is income up to the 2,400 it saved: 1,000.
        // 2025 single: wages 59,000, Treasury interest 2,000, a state refund 1,000, 10,000 into a 529 plan. Federal AGI 62,000.
        // Subtractions 2,000 + 1,000 + min(10,000, 8,000) = 11,000: Missouri AGI 51,000, in the 15% band (50,001 to 100,000).
        // Federal tax: taxable 62,000 - 15,750 = 46,250: 1,192.50 + 12% of 34,325 (4,119.00) = 5,311.50, 5,312 in whole
        // dollars; 15% is 796.80, 797. Missouri taxable 51,000 - 797 - 15,750 = 34,453; tax 256.035 (the slices to 9,191:
        // 26.26 + 32.825 + 39.39 + 45.955 + 52.52 + 59.085) + 4.7% of 25,262 (1,187.314) = 1,443.349, 1,443.
        let journal = "2024-02-01 checking <- acme 59000 USD #wages\n2024-03-01 checking -> buyer 4000 USD #property-tax\n2024-03-02 checking -> mo-dor 5000 USD\n2024-03-03 checking -> buyer 8000 USD #charity\n2025-02-01 checking <- acme 59000 USD #wages\n2025-03-01 checking <- us-treasury 2000 USD #treasury-interest\n2025-03-02 checking <- mo-dor 1000 USD\n2025-04-01 college <- checking 10000 USD\n";
        let book = single("single", "1988-04-12", "", journal);
        assert_eq!(tallies(&book, 2025, &["taxable-state-refunds", "agi", "mo-subtractions", "mo-federal-tax-deduction"]), ["1000.00", "62000.00", "11000.00", "797.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["51000.00", "15750.00", "34453.00", "1443.00"]);
        // A joint return has 16,000 for the plans: 20,000 contributed by a couple takes 16,000 off.
        let journal = "2025-02-01 joint-checking <- acme 90000 USD #wages\n2025-04-01 college <- joint-checking 20000 USD\n";
        let book = family("1988-02-10", "1987-06-21", journal);
        assert_eq!(tallies(&book, 2025, &["mo-subtractions", "mo-agi"]), ["16000.00", "74000.00"]);
    }

    #[test]
    fn the_net_capital_gain_is_subtracted_in_full_from_2025_and_not_in_2024() {
        // 2025: 100 VTI bought 2024-02-01 at 100 and sold 2025-03-02 at 500: 40,000 of long-term gain; wages 30,000. Federal AGI
        // 70,000; Missouri AGI 30,000 (25% band). Federal tax: ordinary 30,000 - 15,750 = 14,250 is 1,471.50; the gain is stacked
        // above it in taxable income 54,250: 0% to 48,350 and 15% on the 5,900 above it, 885.00: 2,356.50, 2,357 in whole
        // dollars. 25% is 589.25, 589. Missouri taxable 30,000 - 589 - 15,750 = 13,661; tax 256.035 at 9,191 plus 4.7% of 4,470
        // (210.09) = 466.125, 466.
        let journal = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2025-03-02 fidelity 100 VTI -> checking @ 500.00 USD\n2025-03-03 checking <- acme 30000 USD #wages\n";
        let book = single("single", "1988-04-12", "", journal);
        assert_eq!(tallies(&book, 2025, &["agi", "long-term-gains", "mo-subtractions", "mo-federal-tax-deduction"]), ["70000.00", "40000.00", "40000.00", "589.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["30000.00", "15750.00", "13661.00", "466.00"]);
        // 2024: the same gain, short-term, is taxed in Missouri (no subtraction before 2025): Missouri AGI 70,000 (15%). Federal
        // tax on 55,400: 1,160 + 4,266 + 1,815 = 7,241; 15% is 1,086.15, 1,086. Taxable 70,000 - 1,086 - 14,600 = 54,314; tax
        // 248.235 (the slices to 8,911) + 4.8% of 45,403 (2,179.344) = 2,427.579, 2,428.
        let journal = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2024-08-02 fidelity 100 VTI -> checking @ 500.00 USD\n2024-08-03 checking <- acme 30000 USD #wages\n";
        let book = single("single", "1988-04-12", "", journal);
        assert_eq!(tallies(&book, 2024, &["agi", "short-term-gains", "mo-subtractions"]), ["70000.00", "40000.00", "none"]);
        assert_eq!(tallies(&book, 2024, &RETURN), ["70000.00", "14600.00", "54314.00", "2428.00"]);
    }

    #[test]
    fn social_security_and_a_private_pension_are_exempt_by_age_and_income() {
        // 2025, single born 1950: wages 20,000, Social Security 12,000, a private pension 8,000 (out of an IRA). Total income
        // 28,000; with half the benefits, 34,000, which is 9,000 over the base 25,000: 50% of it is 4,500, under half the
        // benefits (6,000), and nothing is over the band: 4,500 of the benefits are taxable. AGI 32,500.
        // Federal: standard 15,750 + 2,000 and the deduction for seniors 6,000 (income under 75,000): taxable 8,750, tax 875;
        // 25% (32,500 is in 25,001 to 50,000) is 218.75, 219.
        // Exempt: the taxable Social Security 4,500; the pension up to 6,000, less (32,500 - 4,500 - 25,000) = 3,000: 3,000.
        // Taxable 32,500 - 219 - 17,750 - 7,500 = 7,031; tax 144.43 (the slices to 6,565: 26.26 + 32.825 + 39.39 + 45.955) +
        // 4% of 466 (18.64) = 163.07, 163.
        let journal = "2025-02-01 checking <- acme 20000 USD #wages\n2025-03-01 checking <- social-security-administration 12000 USD\n2025-04-01 checking <- retire 8000 USD\n";
        let book = single("single", "1950-06-15", "", journal);
        assert_eq!(tallies(&book, 2025, &["taxable-social-security", "agi", "mo-pension-exemption", "mo-federal-tax-deduction"]), ["4500.00", "32500.00", "7500.00", "219.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["32500.00", "17750.00", "7031.00", "163.00"]);
        // Born 1970 (55): no Social Security exemption (under 62). The pension's 6,000 is less the income over 25,000 without the
        // Social Security (32,500 - 4,500 - 25,000 = 3,000): 3,000.
        let book = single("single", "1970-06-15", "", journal);
        assert_eq!(tallies(&book, 2025, &["mo-pension-exemption"]), ["3000.00"]);
        // Born 1963-12-31 is 62 on December 31, 2025: 4,500 + 3,000; born 1964-01-01 is not: 3,000.
        let book = single("single", "1963-12-31", "", journal);
        assert_eq!(tallies(&book, 2025, &["mo-pension-exemption"]), ["7500.00"]);
        let book = single("single", "1964-01-01", "", journal);
        assert_eq!(tallies(&book, 2025, &["mo-pension-exemption"]), ["3000.00"]);
        // A pension of 4,000 with the income under 25,000 is exempt whole (under the 6,000 cap).
        let journal = "2025-02-01 checking <- acme 15000 USD #wages\n2025-04-01 checking <- retire 4000 USD\n";
        let book = single("single", "1970-06-15", "", journal);
        assert_eq!(tallies(&book, 2025, &["mo-pension-exemption"]), ["4000.00"]);
        // 2024 has the same exemption and limits: pension 8,000, wages 20,000, AGI 28,000: 6,000 less 3,000 = 3,000.
        let journal = "2024-02-01 checking <- acme 20000 USD #wages\n2024-04-01 checking <- retire 8000 USD\n";
        let book = single("single", "1970-06-15", "", journal);
        assert_eq!(tallies(&book, 2024, &["mo-pension-exemption"]), ["3000.00"]);
    }

    #[test]
    fn a_couple_has_the_pension_cap_for_each_filer_the_combined_limit_and_the_social_security_share_of_those_62_or_older() {
        // 2025 joint, the first born 1960 (65), the second 1970 (55): wages 20,000, Social Security 10,000, a pension 20,000 (out
        // of the first's IRA). Total income 40,000; with half the benefits 45,000, 13,000 over the base 32,000: the first 12,000
        // give 50% of it, 6,000, under half the benefits (5,000): 5,000; 85% of the 1,000 above is 850: 5,850 taxable (under
        // 85% of the benefits, 8,500). AGI 45,850. Social Security exempt for the one of two who is 62: 2,925. Pension:
        // min(20,000, 2 x 6,000) = 12,000, less (45,850 - 5,850 - 32,000) = 8,000: 4,000. Exempt 6,925.
        // Federal: standard 31,500 + 1,600, deduction for seniors 6,000: taxable 6,750, tax 675; 25% is 168.75, 169.
        // Taxable 45,850 - 169 - 33,100 - 6,925 = 5,656; tax 98.475 (26.26 + 32.825 + 39.39) + 3.5% of 404 (14.14) = 112.615, 113.
        let journal = "2025-02-01 joint-checking <- acme 20000 USD #wages\n2025-03-01 joint-checking <- social-security-administration 10000 USD\n2025-04-01 joint-checking <- retire 20000 USD\n";
        let book = family("1960-02-01", "1970-02-01", journal);
        assert_eq!(tallies(&book, 2025, &["taxable-social-security", "agi", "mo-pension-exemption", "mo-federal-tax-deduction"]), ["5850.00", "45850.00", "6925.00", "169.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["45850.00", "33100.00", "5656.00", "113.00"]);
    }

    #[test]
    fn a_return_that_itemized_federally_may_itemize_without_the_state_income_tax() {
        // 2025 single, wages 80,000; property tax 16,000, state income tax 6,000 (both under the federal cap of 40,000), gifts 3,000.
        // Federal itemized 22,000 + 3,000 = 25,000 (over the standard 15,750): taxable 55,000, tax 1,192.50 + 4,386 + 1,435.50 =
        // 7,014.00; 15% is 1,052.10, 1,052. Missouri itemized 25,000 - 6,000 = 19,000, over the standard: taxable
        // 80,000 - 1,052 - 19,000 = 59,948; tax 256.035 + 4.7% of 50,757 (2,385.579) = 2,641.614, 2,642.
        let journal = "2025-02-01 checking <- acme 80000 USD #wages\n2025-03-01 checking -> buyer 16000 USD #property-tax\n2025-03-02 checking -> mo-dor 6000 USD\n2025-03-03 checking -> buyer 3000 USD #charity\n";
        let book = single("single", "1988-04-12", "", journal);
        assert_eq!(tallies(&book, 2025, &["itemized", "mo-itemized", "mo-standard-deduction"]), ["25000.00", "19000.00", "15750.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["80000.00", "19000.00", "59948.00", "2642.00"]);
        // With 12,000 of property tax the Missouri itemized deductions, 21,000 - 6,000 = 15,000, are under the standard 15,750: the
        // standard deduction is taken though the federal return itemized.
        let journal = "2025-02-01 checking <- acme 80000 USD #wages\n2025-03-01 checking -> buyer 12000 USD #property-tax\n2025-03-02 checking -> mo-dor 6000 USD\n2025-03-03 checking -> buyer 3000 USD #charity\n";
        let book = single("single", "1988-04-12", "", journal);
        assert_eq!(tallies(&book, 2025, &["itemized", "mo-itemized"]), ["21000.00", "15000.00"]);
        assert_eq!(tallies(&book, 2025, &["mo-deduction"]), ["15750.00"]);
    }
}

mod michigan {
    use super::*;

    /// A resident of Michigan who files `filing`, born `born`, with `extra` lines under her, a Michigan plan `michigan` and another
    /// state's plan `other`, an IRA (a million in it from the start, the source of retirement benefits), a sole proprietorship
    /// with a client, a bank and the journal's flows.
    fn single(filing: &str, born: &str, extra: &str, journal: &str) -> Book {
        let text = format!(
            "base USD\nuse std\nuse us\nuse us/ira\nuse us/mi\n\nentity me : person\n  born {born}\n  filing {filing}\n{extra}  lives us/mi\n  checking : deposit\n  michigan : mi-529-plan\n    beneficiary me\n  other : 529-plan\n    beneficiary me\n  retire : ira\nentity acme : employer\nentity shop : org\nentity us-treasury : org\nentity bank-x : bank\nentity studio : sole-proprietorship\n  owner me\nentity northwind : client\n  purpose design\npurpose design : business-income\n\nopening 2024-01-01\n  checking 100_000 USD\n  retire 1_000_000 USD\n\n"
        );
        inline(&[("book.ax", &text), ("journal.ax", journal)])
    }

    /// A joint household of two born `first` and `second`, `extra` lines under the household, the first with an IRA.
    fn family(first: &str, second: &str, extra: &str, journal: &str) -> Book {
        let text = format!(
            "base USD\nuse std\nuse us\nuse us/ira\nuse us/mi\n\nentity family : household\n  filing joint\n{extra}  lives us/mi\nentity me : person\n  born {first}\n  member family\nentity jordan : person\n  born {second}\n  member family\nentity bank : bank\n  joint-checking : deposit\n    owner family\nentity vanguard : broker\n  retire : ira\n    owner me\nentity acme : employer\n\nopening 2024-01-01\n  joint-checking 100_000 USD\n  retire 1_000_000 USD\n\n"
        );
        inline(&[("book.ax", &text), ("journal.ax", journal)])
    }

    const RETURN: [&str; 3] = ["mi-income", "mi-taxable-income", "mi-income-tax"];

    #[test]
    fn a_blind_or_disabled_filer_has_a_special_exemption_in_addition_to_the_personal_one() {
        // 2025, wages 30,000: personal exemption 5,800 and the special exemption 3,400 for blind: 30,000 - 9,200 = 20,800, tax
        // 4.25% = 884.00. Both blind and disabled is one exemption for the person.
        let journal = "2025-02-01 checking <- acme 30000 USD #wages\n";
        let book = single("single", "1988-04-12", "  blind true\n", journal);
        assert_eq!(tallies(&book, 2025, &["mi-exemptions", "mi-special-exemptions", "mi-taxable-income", "mi-income-tax"]), ["5800.00", "3400.00", "20800.00", "884.00"]);
        let book = single("single", "1988-04-12", "  blind true\n  disabled true\n", journal);
        assert_eq!(tallies(&book, 2025, &["mi-special-exemptions"]), ["3400.00"]);
        let book = single("single", "1988-04-12", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-special-exemptions", "mi-taxable-income"]), ["none", "24200.00"]);
        // 2024, disabled: 5,600 + 3,300 = 8,900; 30,000 - 8,900 = 21,100; tax 896.75, 897 in whole dollars.
        let journal = "2024-02-01 checking <- acme 30000 USD #wages\n";
        let book = single("single", "1988-04-12", "  disabled true\n", journal);
        assert_eq!(tallies(&book, 2024, &["mi-special-exemptions", "mi-taxable-income", "mi-income-tax"]), ["3300.00", "21100.00", "897.00"]);
        // A joint household, one blind and one disabled, 2025: 2 x 5,800 + 2 x 3,400 = 18,400; 60,000 - 18,400 = 41,600; tax 1,768.00.
        let text = "base USD\nuse std\nuse us\nuse us/mi\n\nentity family : household\n  filing joint\n  lives us/mi\nentity me : person\n  born 1988-04-12\n  blind true\n  member family\nentity jordan : person\n  born 1987-06-21\n  disabled true\n  member family\nentity bank : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";
        let book = inline(&[("book.ax", text), ("journal.ax", "2025-02-01 joint-checking <- acme 60000 USD #wages\n")]);
        assert_eq!(tallies(&book, 2025, &["mi-special-exemptions", "mi-taxable-income", "mi-income-tax"]), ["6800.00", "41600.00", "1768.00"]);
    }

    #[test]
    fn schedule_1_adds_the_se_deduction_and_subtracts_treasury_interest_social_security_refunds_and_michigan_plan_contributions() {
        // 2024 first, an itemizing year, for the refund to be income in 2025: wages 40,000, property tax 4,000, Michigan income tax
        // 6,000 and gifts 12,000: itemized 4,000 + 6,000 + 12,000 = 22,000 (the taxes are at the cap, 10,000), 7,400 over the
        // standard deduction 14,600. The refund of 500 in 2025 is income up to what it saved: 500.
        // 2025: wages 40,000, a business of 14,000 (earnings 92.35% of it, 12,929; the self-employment tax 12.4% and 2.9% of
        // that, 1,603.196 + 374.941 = 1,978.137; half of it is the deduction, 989.0685), Treasury interest 2,000, Social Security 5,000,
        // a refund 500; 7,000 into a Michigan plan (5,000 is the limit) and 3,000 into another state's (nothing).
        // Total income 40,000 + 14,000 + 2,000 + 500 = 56,500. Social Security: 56,500 + 2,500 - 989.07 = 58,010.93 is far over
        // the base: the tax takes the most there is, 85% of 5,000 = 4,250. AGI 56,500 + 4,250 - 989.07 = 59,760.93, 59,761.
        // Additions 989. Subtractions 2,000 + 4,250 + 500 + 5,000 = 11,750.
        // Michigan income 59,761 + 989 - 11,750 = 49,000; less the exemption 5,800: 43,200; tax 1,836.00.
        let journal = "2024-02-01 checking <- acme 40000 USD #wages\n2024-03-01 shop <- checking 4000 USD #property-tax\n2024-03-02 checking -> treasury-mi 6000 USD\n2024-03-03 shop <- checking 12000 USD #charity\n2025-02-01 checking <- acme 40000 USD #wages\n2025-02-15 checking <- northwind 14000 USD\n2025-03-01 checking <- us-treasury 2000 USD #treasury-interest\n2025-03-02 checking <- social-security-administration 5000 USD\n2025-03-03 checking <- treasury-mi 500 USD\n2025-04-01 michigan <- checking 7000 USD\n2025-04-02 other <- checking 3000 USD\n";
        let book = single("single", "1988-04-12", "", journal);
        assert_eq!(tallies(&book, 2025, &["se-deduction", "taxable-state-refunds", "taxable-social-security", "agi", "mi-additions", "mi-subtractions"]), ["989.07", "500.00", "4250.00", "59760.93", "989.00", "11750.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["49000.00", "43200.00", "1836.00"]);
    }

    #[test]
    fn a_filer_born_before_1946_subtracts_the_private_benefits_up_to_the_limit_and_investment_income_up_to_what_is_left_of_its_limit() {
        // 2025, born 1940: wages 10,000, a private pension 10,000 (out of an IRA), interest 6,000. AGI 26,000. Section A: 10,000
        // (under 65,897). Interest, dividends and gains: 14,688 - 10,000 = 4,688, under the 6,000 there is. Income 26,000 - 10,000 -
        // 4,688 = 11,312; less 5,800: 5,512; tax 234.26, 234.
        let journal = "2025-02-01 checking <- acme 10000 USD #wages\n2025-03-01 checking <- retire 10000 USD\n2025-03-02 checking <- bank-x 6000 USD #interest\n";
        let book = single("single", "1940-05-05", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction", "mi-investment-deduction"]), ["10000.00", "4688.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["11312.00", "5512.00", "234.00"]);
        // Benefits over the limit: 80,000 gives 65,897 in 2025 and 64,040 in 2024; nothing is left of the investment limit.
        let journal = "2025-03-01 checking <- retire 80000 USD\n2025-03-02 checking <- bank-x 6000 USD #interest\n";
        let book = single("single", "1940-05-05", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction", "mi-investment-deduction"]), ["65897.00", "none"]);
        let journal = "2024-03-01 checking <- retire 80000 USD\n";
        let book = single("single", "1940-05-05", "", journal);
        assert_eq!(tallies(&book, 2024, &["mi-retirement-subtraction"]), ["64040.00"]);
        // A joint return has twice: 140,000 of benefits, 131,794 in 2025.
        let journal = "2025-03-01 joint-checking <- retire 140000 USD\n";
        let book = family("1940-05-05", "1942-06-06", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction"]), ["131794.00"]);
    }

    #[test]
    fn a_filer_born_1946_to_1952_takes_the_larger_of_the_standard_deduction_and_the_subtraction_of_benefits() {
        // 2025, born 1950 (Tier 2): benefits 60,000 (out of an IRA) and wages 10,000, AGI 70,000. Section D: 49,423, over the
        // standard deduction 20,000: income 70,000 - 49,423 = 20,577; less 5,800: 14,777; tax 628.0225, 628.
        let journal = "2025-02-01 checking <- acme 10000 USD #wages\n2025-03-01 checking <- retire 60000 USD\n";
        let book = single("single", "1950-06-15", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction"]), ["49423.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["20577.00", "14777.00", "628.00"]);
        // Benefits 15,000 and wages 40,000: the standard deduction 20,000 is more than the benefits: income 55,000 - 20,000 = 35,000;
        // less 5,800: 29,200; tax 1,241.00.
        let journal = "2025-02-01 checking <- acme 40000 USD #wages\n2025-03-01 checking <- retire 15000 USD\n";
        let book = single("single", "1950-06-15", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction"]), ["20000.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["35000.00", "29200.00", "1241.00"]);
        // A couple, the older born 1948, the other 1990: 40,000 against all income. Wages 80,000: 40,000 less 2 x 5,800 = 28,400; tax 1,207.00.
        let journal = "2025-02-01 joint-checking <- acme 80000 USD #wages\n";
        let book = family("1990-02-02", "1948-03-03", "", journal);
        assert_eq!(tallies(&book, 2025, &RETURN), ["40000.00", "28400.00", "1207.00"]);
    }

    #[test]
    fn a_filer_born_1953_to_1958_has_a_standard_deduction_less_social_security_and_the_exemptions() {
        // 2025, born 1955-05-05 (67 by December 31): wages 40,000, Social Security 10,000. Total income 40,000; with half the benefits
        // 45,000, 20,000 over the base: 9,000 of it at 50% (4,500) and 85% of the 11,000 above (9,350): more than 85% of the
        // benefits, 8,500, which is taxable. AGI 48,500; the Social Security is subtracted (8,500); the Tier 3 deduction is
        // 20,000 - 8,500 - 5,800 = 5,700. Income 48,500 - 8,500 - 5,700 = 34,300; less 5,800: 28,500; tax 1,211.25, 1,211.
        let journal = "2025-02-01 checking <- acme 40000 USD #wages\n2025-03-01 checking <- social-security-administration 10000 USD\n";
        let book = single("single", "1955-05-05", "", journal);
        assert_eq!(tallies(&book, 2025, &["taxable-social-security", "agi", "mi-retirement-subtraction"]), ["8500.00", "48500.00", "5700.00"]);
        assert_eq!(tallies(&book, 2025, &RETURN), ["34300.00", "28500.00", "1211.00"]);
        // Born 1959-01-01 turns 67 the day before, December 31, 2025: Tier 3. Born 1959-01-02 does not, and has no benefits to subtract.
        let book = single("single", "1959-01-01", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction"]), ["5700.00"]);
        let book = single("single", "1959-01-02", "", journal);
        assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction"]), ["none"]);
    }

    #[test]
    fn a_filer_born_up_to_the_last_year_of_section_d_subtracts_benefits_to_the_limit_and_a_later_one_nothing() {
        // 2025: born 1962 and 1966 subtract 30,000 of benefits; born 1967 nothing. 2024: born 1962 does, 1963 does not.
        let journal = "2025-03-01 checking <- retire 30000 USD\n";
        for (born, want) in [("1962-06-01", "30000.00"), ("1966-12-31", "30000.00"), ("1967-01-01", "none")] {
            let book = single("single", born, "", journal);
            assert_eq!(tallies(&book, 2025, &["mi-retirement-subtraction"]), [want], "born {born}");
        }
        let journal = "2024-03-01 checking <- retire 30000 USD\n";
        for (born, want) in [("1962-06-01", "30000.00"), ("1963-01-01", "none")] {
            let book = single("single", born, "", journal);
            assert_eq!(tallies(&book, 2024, &["mi-retirement-subtraction"]), [want], "born {born}");
        }
        // The limit in 2024 is 32,020: 40,000 of benefits give 32,020.
        let journal = "2024-03-01 checking <- retire 40000 USD\n";
        let book = single("single", "1962-06-01", "", journal);
        assert_eq!(tallies(&book, 2024, &["mi-retirement-subtraction"]), ["32020.00"]);
    }
}
