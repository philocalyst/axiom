//! The federal return line by line: qualified dividends and the 28% rate on collectibles (the Schedule D Tax Worksheet),
//! the alternative minimum tax (Form 6251), the additional Medicare tax (Form 8959), the state and local taxes and the
//! sales tax election (Schedule A), the foreign tax credit (Form 1116, IRC §904(j)) and the credits against the total
//! tax. Each figure is worked by hand from the sourced figures of `us` at more than one income, and for the statuses
//! where they differ.


use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

/// A resident filing as `status` with the parties the returns below need, and `extra` lines under the resident.
fn build(status: &str, extra: &str, rest: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse us/rental\nuse us/401k\n\nentity me : person\n  born 1988-04-12\n  filing {status}\n  lives us\n  checking : deposit\n  fidelity : brokerage\n{extra}\n\
         entity acme : employer\nentity seller : org\nentity blue-cross : insurer\nentity dtf : government\n  purpose state-tax\nentity county : government\nentity foreign-revenue : tax-authority\n\
         kind local : store\n  sales-tax 8%\nentity shop : local\n\
         commodity VTI : fund\n  precision 4\ncommodity VXUS : foreign-fund\n  precision 4\ncommodity GOLD : collectible\n  precision 4\n\n{rest}\nopening 2024-01-01\n  checking 1_000_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

/// Three children under 17 that `me` claims.
const CHILDREN: &str = "entity ada : person\n  born 2014-02-01\n  claimed-by me\nentity ben : person\n  born 2016-07-09\n  claimed-by me\nentity cal : person\n  born 2019-11-30\n  claimed-by me\n";

/// The returns of `through`'s year and the one after, figured, with no fault.
fn figure(book: &Book) -> axiom_laws::Outcome {
    let (_, outcome) = run(book, "2027-04-16");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect();
    assert!(faults.is_empty(), "{faults:?}");
    outcome
}

fn counted(book: &Book, outcome: &axiom_laws::Outcome, year: i32, names: &[&str]) -> Vec<String> {
    names.iter().map(|name| tally(book, outcome, year, name)).collect()
}

fn pay(amount: &str) -> String {
    format!("2026-03-01 checking <- acme {amount} USD #wages\n")
}

// ─── Qualified dividends and the Schedule D Tax Worksheet ───────────────────────────────────────────────────────────

#[test]
fn qualified_dividends_in_the_zero_bracket_pay_nothing_and_those_above_it_pay_15_percent() {
    // 2026 single, 60,000 USD of pay and 5,000 USD qualified: AGI 65,000, taxable 65,000 - 16,100 = 48,900, of which
    // 5,000 are qualified, so 43,900 is ordinary income. Table 3 of Rev. Proc. 2025-32: 10% of 12,400 (1,240) + 12% of
    // 31,500 (3,780) = 5,020. The dividends fill the space from 43,900 to 48,900, under the 49,450 USD where 15% begins:
    // all at 0%. Were they ordinary, the tax on 48,900 would be 1,240 + 12% of 36,500 (4,380) = 5,620.
    let journal = format!("{}2026-06-30 fidelity <- VTI 5_000 USD #qualified-dividend\n", pay("60_000"));
    let book = build("single", "", "", &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["qualified-dividends", "dividends", "taxable-income", "income-tax"]), ["5000.00", "5000.00", "48900.00", "5020.00"]);
    let ordinary = build("single", "", "", &format!("{}2026-06-30 fidelity <- VTI 5_000 USD #dividend\n", pay("60_000")));
    assert_eq!(tally(&ordinary, &figure(&ordinary), 2026, "income-tax"), "5620.00", "the same dividends, not qualified");

    // 80,000 USD of pay: taxable 85,000 - 16,100 = 68,900, ordinary 63,900: 1,240 + 12% of 38,000 (4,560) + 22% of
    // 13,500 (2,970) = 8,770. The 5,000 sit above 49,450: 15% = 750. 9,520.
    let book = build("single", "", "", &format!("{}2026-06-30 fidelity <- VTI 5_000 USD #qualified-dividend\n", pay("80_000")));
    assert_eq!(tally(&book, &figure(&book), 2026, "income-tax"), "9520.00");
}

#[test]
fn qualified_dividends_straddle_the_limits_of_the_joint_return_and_reach_the_20_percent_bracket() {
    // 2026 joint, 90,000 of pay and 50,000 qualified: taxable 140,000 - 32,200 = 107,800, ordinary 57,800: 2,480 +
    // 12% of 33,000 (3,960) = 6,440. The dividends begin at 57,800: 41,100 of them are under 98,900 USD (0%), the other
    // 8,900 are at 15% = 1,335. 7,775.
    let book = build("joint", "", "", &format!("{}2026-06-30 fidelity <- VTI 50_000 USD #qualified-dividend\n", pay("90_000")));
    assert_eq!(tally(&book, &figure(&book), 2026, "income-tax"), "7775.00");
    // 2026 single, 600,000 of qualified dividends and nothing else: taxable 583,900, all of it qualified (line 13 is the
    // 600,000 whole, the standard deduction having come off the dividends), from 0: 49,450 at 0%, 496,050 at 15%
    // (74,407.50) up to 545,500, and 38,400 at 20% (7,680) = 82,087.50.
    let book = build("single", "", "", "2026-06-30 fidelity <- VTI 600_000 USD #qualified-dividend\n");
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["taxable-income", "income-tax", "capital-rate-income"]), ["583900.00", "82087.50", "600000.00"]);
}

#[test]
fn a_long_term_gain_on_a_collectible_is_taxed_at_28_percent_where_the_ordinary_rate_is_higher() {
    let buy = "2024-02-01 checking -> fidelity 10 GOLD @ 1_000.00 USD\n2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n";
    let sell = "2026-03-02 fidelity 10 GOLD -> checking @ 3_000.00 USD\n2026-03-02 fidelity 100 VTI -> checking @ 300.00 USD\n";
    // 2026 single, 250,000 of pay, a 20,000 USD gain on gold and another of 20,000 on a fund: taxable 290,000 - 16,100 =
    // 273,900, net capital gain 40,000, of which 20,000 is the 28% rate gain. Schedule D Tax Worksheet: line 13 = 40,000
    // - 20,000 = 20,000 (the gain at 0/15/20); line 14 = 253,900; line 18 = 233,900; line 19 = 201,775; line 20 =
    // 201,775; line 21 = 233,900; line 22 = 0; line 23 = 20,000; line 30 = 20,000 (15% = 3,000); line 41 = 233,900 +
    // 20,000 = 253,900, so line 42 = 20,000 at 28% = 5,600; line 44 = tax on 233,900 = 1,240 + 4,560 + 12,166 + 24% of
    // 96,075 (23,058) + 32% of 32,125 (10,280) = 51,304. Line 45 = 3,000 + 5,600 + 51,304 = 59,904, under the 64,634.25
    // that all ordinary rates would take (line 46).
    let book = build("single", "", "", &format!("{}{buy}{sell}", pay("250_000")));
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["collectibles-gain", "net-long-term-gains", "taxable-income", "capital-rate-income", "ordinary-rate-income", "income-tax"]), ["20000.00", "40000.00", "273900.00", "20000.00", "233900.00", "59904.00"]);
    // 100,000 of pay: taxable 123,900. Ordinary income is 83,900 and the gold's 20,000 fits under the 201,775 USD where
    // the ordinary rate passes 28%: line 21 = 103,900 and line 42 = 0, so the gold pays the ordinary 24% (the tax on
    // 103,900 is 17,570) and the 20,000 of gains on the fund 15% (3,000): 20,570.
    let book = build("single", "", "", &format!("{}{buy}{sell}", pay("100_000")));
    assert_eq!(tally(&book, &figure(&book), 2026, "income-tax"), "20570.00");
    // A loss on the gold is no 28% rate gain: sold at 500 a unit it loses 5,000 USD against the fund's 20,000, a net
    // capital gain of 15,000 taxed as any other (line 12 = min(15,000, 0) = 0): the tax on the ordinary 233,900 (51,304) and
    // 15% of 15,000 (2,250) = 53,554.
    let loss = "2026-03-02 fidelity 10 GOLD -> checking @ 500.00 USD\n2026-03-02 fidelity 100 VTI -> checking @ 300.00 USD\n";
    let book = build("single", "", "", &format!("{}{buy}{loss}", pay("250_000")));
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["collectibles-gain", "net-long-term-gains", "taxable-income", "income-tax"]), ["-5000.00", "15000.00", "248900.00", "53554.00"]);
}

// ─── The alternative minimum tax ────────────────────────────────────────────────────────────────────────────────────

/// A project's adjustment to the minimum tax, such as the spread of an exercised incentive stock option (Form 6251, line 2i).
const ADJUSTMENT: &str = "law iso-spread\n  each year closing 04-15\n  count 300_000 USD as amt-adjustments\n";

fn adjustment(amount: &str) -> String {
    ADJUSTMENT.replace("300_000", amount)
}

#[test]
fn the_minimum_tax_is_the_tentative_tax_on_the_income_less_the_exemption_less_the_regular_tax() {
    // 2026 single, 200,000 of pay and a 300,000 USD adjustment: taxable 183,900, regular tax 1,240 + 4,560 + 12,166 +
    // 24% of 78,200 (18,768) = 36,734. AMTI (lines 1 to 4) = 200,000 - 16,100 + 16,100 (the standard deduction taken
    // back) + 300,000 = 500,000, which is not over the 500,000 where the exemption begins to fall: 90,100. Excess
    // 409,900: 26% of 244,500 (63,570) + 28% of 165,400 (46,312) = 109,882. The tax is 109,882 - 36,734 = 73,148.
    let book = build("single", "", &adjustment("300_000"), &pay("200_000"));
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["income-tax", "alternative-minimum-tax", "total-tax"]), ["36734.00", "73148.00", "109882.00"]);
    // The same in 2025: the exemption is 88,100 (Rev. Proc. 2024-40), the 28% starts at 239,100, taxable 184,250 (the
    // standard deduction is 15,750): regular 37,067; excess 411,900: 62,166 + 28% of 172,800 (48,384) = 110,550.
    let journal = "2025-03-01 checking <- acme 200_000 USD #wages\n";
    let book = build("single", "", &adjustment("300_000"), journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2025, &["income-tax", "alternative-minimum-tax"]), ["37067.00", "73483.00"]);
    // No adjustment, no minimum tax: the standard deduction is taken back and the exemption is larger.
    let book = build("single", "", "", &pay("200_000"));
    assert_eq!(tally(&book, &figure(&book), 2026, "alternative-minimum-tax"), "none");
}

#[test]
fn the_state_and_local_taxes_itemized_are_taken_back_in_the_minimum_tax() {
    // 40,400 USD of state income tax is the cap of 2026, and it is more than the 16,100 standard deduction: taxable
    // 159,600, regular tax 30,902. AMTI = 200,000 - 40,400 + 40,400 (line 2a: Schedule A, line 7) + 300,000 = 500,000:
    // the same as above, 109,882, and 109,882 - 30,902 = 78,980.
    let journal = format!("{}2026-04-01 checking -> dtf 40_400 USD\n", pay("200_000"));
    let book = build("single", "", &adjustment("300_000"), &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["itemized", "salt-capped", "deductions", "income-tax", "alternative-minimum-tax"]), ["40400.00", "40400.00", "40400.00", "30902.00", "78980.00"]);
}

#[test]
fn the_exemption_falls_by_a_quarter_of_the_income_over_its_threshold_and_by_half_from_2026() {
    // 800,000 of income (600,000 of pay and a 200,000 USD adjustment). 2026: the exemption begins to fall at 500,000
    // (Public Law 119-21 §70107) by 50% of the excess, 150,000, and is gone: excess 800,000, 63,570 + 28% of 555,500
    // (155,540) = 219,110, less the regular tax on 583,900 (173,134.25) = 45,975.75.
    let book = build("single", "", &adjustment("200_000"), &pay("600_000"));
    assert_eq!(tally(&book, &figure(&book), 2026, "alternative-minimum-tax"), "45975.75");
    // 2025: the exemption of 88,100 falls by 25% of the 173,650 over 626,350 (43,412.50): 44,687.50, excess 755,312.50,
    // 62,166 + 28% of 516,212.50 (144,539.50) = 206,705.50, less the regular tax on 584,250 (174,034.75) = 32,670.75.
    let book = build("single", "", &adjustment("200_000"), "2025-03-01 checking <- acme 600_000 USD #wages\n");
    assert_eq!(tally(&book, &figure(&book), 2025, "alternative-minimum-tax"), "32670.75");
    // 2026, 540,000 of income, with 40,000 of it qualified dividends: the exemption is 90,100 less 50% of the 40,000
    // over 500,000 = 70,100 (it would be 80,100 at the 25% of earlier years).
    let journal = format!("{}2026-06-30 fidelity <- VTI 40_000 USD #qualified-dividend\n", pay("200_000"));
    let book = build("single", "", &adjustment("300_000"), &journal);
    let outcome = figure(&book);
    // Part III: the 40,000 of qualified dividends are the capital rate income (line 13). Of the excess 469,900,
    // 429,900 is at 26% and 28% (63,570 + 28% of 185,400 = 51,912: 115,482) and the 40,000 at 15% (6,000): 121,482,
    // under the 126,682 of all of it at 26% and 28%. The regular tax on 223,900 is 42,734 (the dividends at 15%), the
    // minimum tax 78,748, and the net investment income tax 3.8% of the 40,000 over 200,000: 1,520.
    assert_eq!(counted(&book, &outcome, 2026, &["income-tax", "alternative-minimum-tax", "other-taxes", "total-tax"]), ["42734.00", "78748.00", "1520.00", "123002.00"]);
}

#[test]
fn a_separate_return_adds_back_the_exemption_it_has_lost_and_taxes_28_percent_from_half_the_breakpoint() {
    // 2026 separate: 800,000 of income, the exemption 70,100 would be gone at 500,000 + 70,100 / 50% = 640,200 USD, so
    // 50% of the 159,800 over it (79,900), at most the exemption, is added: 870,100. Excess 870,100: 26% of 122,250
    // (31,785) + 28% of 747,850 (209,398) = 241,183; the regular tax on 183,900 is the single table's 36,734; 204,449.
    let book = build("separate", "", &adjustment("600_000"), &pay("200_000"));
    assert_eq!(tally(&book, &figure(&book), 2026, "alternative-minimum-tax"), "204449.00");
    // And a joint return of 300,000 and 800,000: AMTI 1,100,000, the exemption 140,200 less 50% of 100,000 = 90,200,
    // excess 1,009,800: 63,570 + 28% of 765,300 (214,284) = 277,854, less the regular tax on 267,800 (49,468): 228,386.
    let book = build("joint", "", &adjustment("800_000"), &pay("300_000"));
    assert_eq!(tally(&book, &figure(&book), 2026, "alternative-minimum-tax"), "228386.00");
}

#[test]
fn net_capital_gains_are_taxed_at_their_rates_in_the_minimum_tax_too() {
    // 2026 joint, 150,000 of pay, a 100,000 USD gain on a fund held 2 years, and a 400,000 USD adjustment: taxable
    // 250,000 - 32,200 = 217,800, ordinary 117,800, so the regular tax is 30,340. AMTI 650,000, exemption 140,200,
    // excess 509,800. Part III: the gain (line 13) is 100,000, all at 15% (15,000), the 613,700 limit being far;
    // the other 409,800 at 26% and 28%: 63,570 + 28% of 165,300 (46,284) = 109,854; 124,854 against 137,854 for
    // all of it at 26% and 28%: line 40 = 124,854; the minimum tax is 124,854 - 30,340 = 94,514.
    let journal = format!("{}2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2026-03-02 fidelity 100 VTI -> checking @ 1_100.00 USD\n", pay("150_000"));
    let book = build("joint", "", &adjustment("400_000"), &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["long-term-gains", "income-tax", "alternative-minimum-tax"]), ["100000.00", "30340.00", "94514.00"]);
}

#[test]
fn the_deduction_for_seniors_is_added_back_in_the_minimum_tax() {
    // 2025 single, born 1950, 100,000 of pay and a 300,000 adjustment. Deductions: the standard 15,750 + 2,000 for age
    // + the seniors' 6,000 - 6% of the 25,000 over 75,000 = 4,500: 22,250. Taxable 77,750, regular tax 1,192.50 +
    // 4,386 + 22% of 29,275 (6,440.50) = 12,019. AMTI = 100,000 - 22,250 + 4,500 (back) + 17,750 (the standard
    // deduction taken back) + 300,000 = 400,000; excess 311,900: 62,166 + 28% of 72,800 (20,384) = 82,550; 70,531.
    let rest = adjustment("300_000");
    let head = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1950-03-04\n  filing single\n  lives us\n  checking : deposit\n\nentity acme : employer\n\nopening 2024-01-01\n  checking 1_000_000 USD\n\n";
    let book = inline(&[("book.ax", &format!("{head}{rest}2025-03-01 checking <- acme 100_000 USD #wages\n"))]);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2025, &["deductions", "seniors-deducted", "taxable-income", "income-tax", "alternative-minimum-tax"]), ["22250.00", "4500.00", "77750.00", "12019.00", "70531.00"]);
}

// ─── The additional Medicare tax ────────────────────────────────────────────────────────────────────────────────────

#[test]
fn the_additional_medicare_tax_is_nine_tenths_of_a_percent_of_wages_over_the_threshold_of_the_status() {
    let medicare = |status: &str, wages: &str| {
        let book = build(status, "", "", &pay(wages));
        let outcome = figure(&book);
        tally(&book, &outcome, 2026, "additional-medicare-tax")
    };
    assert_eq!(medicare("single", "250_000"), "450.00", "0.9% of the 50,000 over 200,000");
    assert_eq!(medicare("single", "200_000"), "none", "not over");
    assert_eq!(medicare("head-of-household", "205_000"), "45.00", "200,000 for a head of household");
    assert_eq!(medicare("surviving-spouse", "205_000"), "45.00", "and for a qualifying surviving spouse (Form 8959, line 5)");
    assert_eq!(medicare("joint", "260_000"), "90.00", "250,000 on a joint return");
    assert_eq!(medicare("joint", "250_000"), "none");
    assert_eq!(medicare("separate", "130_000"), "45.00", "125,000 on a separate one");
    // It is one of the other taxes, beside the 3.8% on net investment income (125,000 is its threshold on a separate
    // return too): 130,000 of pay and 10,000 of interest is 45 + 3.8% of the 10,000 (AGI is 15,000 over) = 45 + 380.
    let journal = format!("{}2026-06-30 checking <- bank-x 10_000 USD #interest\n", pay("130_000"));
    let book = build("separate", "", "entity bank-x : bank\n", &journal);
    assert_eq!(tally(&book, &figure(&book), 2026, "other-taxes"), "425.00");
}

#[test]
fn what_a_cafeteria_plan_takes_is_no_medicare_wage_and_a_401k_deferral_still_is() {
    // 250,000 of pay, 10,000 USD of it a cafeteria plan benefit (`#pretax-benefit`): Medicare wages 240,000, 0.9% of
    // 40,000 = 360. A 401(k) deferral of the same pay would leave the 250,000 whole (IRC §3121(v)(1)(A)).
    let journal = format!("{}2026-03-02 checking -> blue-cross 10_000 USD #pretax-benefit\n", pay("250_000"));
    let book = build("single", "", "", &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["wages", "pretax-benefits", "additional-medicare-tax"]), ["250000.00", "10000.00", "360.00"]);
    let deferral = "2026-03-01 me <- acme 250_000 USD #wages\n  -> retirement 20_000 USD\n  -> checking ...\n";
    let book = build("single", "  retirement : 401k\n", "", deferral);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["pretax", "additional-medicare-tax"]), ["20000.00", "450.00"]);
}

// ─── State and local taxes, and the sales tax election ──────────────────────────────────────────────────────────────

#[test]
fn the_taxes_deducted_are_the_property_taxes_and_the_larger_of_the_income_taxes_and_the_sales_taxes() {
    // 5,000 USD of state income tax, 3,000 of property tax on the home, and 10,800 USD spent at a store whose price
    // includes 8% (10,800 - 10,800 / 1.08 = 800): the income tax is larger, so salt is 3,000 + 5,000 = 8,000.
    let rest = "asset house : home\n";
    let journal = format!(
        "{}2026-02-01 checking -> seller 300_000 USD #purchase of house\n2026-03-01 checking -> dtf 5_000 USD\n2026-03-02 checking -> county 3_000 USD #property-tax of house\n2026-03-03 checking -> shop 10_800 USD #household\n",
        pay("60_000")
    );
    let book = build("single", "", rest, &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["state-income-taxes", "property-taxes", "sales-taxes", "salt", "salt-capped", "itemized", "deductions"]), ["5000.00", "3000.00", "800.00", "8000.00", "8000.00", "8000.00", "16100.00"]);
    // 500 of income tax and 21,600 spent (1,600 of sales tax): the sales taxes are larger, 3,000 + 1,600.
    let journal = format!(
        "{}2026-02-01 checking -> seller 300_000 USD #purchase of house\n2026-03-01 checking -> dtf 500 USD\n2026-03-02 checking -> county 3_000 USD #property-tax of house\n2026-03-03 checking -> shop 21_600 USD #household\n",
        pay("60_000")
    );
    let book = build("single", "", rest, &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["state-income-taxes", "sales-taxes", "salt", "itemized"]), ["500.00", "1600.00", "4600.00", "4600.00"]);
}

#[test]
fn the_sales_tax_and_the_property_tax_of_a_rental_and_of_the_business_are_costs_there() {
    // A house to live in, a car, and a flat to rent out, bought for cash. 10,800 USD of household spending holds 800;
    // a repair of the car, 1,080, holds 80; a repair of the flat, 2,160, holds 160 and is a rental cost (Schedule E),
    // and so is a laptop of the business (equipment). Property tax: 3,000 on the home counts, 1,000 on the flat does not.
    let rest = "asset house : home\nasset car : vehicle\nasset flat : rental-home\n  in-service 2026-01-01\n  land 10_000 USD\nasset laptop : equipment\n";
    let journal = format!(
        "{}2026-02-01 checking -> seller 300_000 USD #purchase of house\n2026-02-02 checking -> seller 20_000 USD #purchase of car\n2026-02-03 checking -> seller 100_000 USD #purchase of flat\n\
         2026-03-02 checking -> county 3_000 USD #property-tax of house\n2026-03-03 checking -> county 1_000 USD #property-tax of flat\n\
         2026-03-04 checking -> shop 10_800 USD #household\n2026-03-05 checking -> shop 1_080 USD #repair of car\n2026-03-06 checking -> shop 2_160 USD #repair of flat\n2026-03-07 checking -> shop 1_080 USD #purchase of laptop\n",
        pay("60_000")
    );
    let book = build("single", "", rest, &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["sales-taxes", "property-taxes", "salt"]), ["880.00", "3000.00", "3880.00"]);
}

#[test]
fn the_cap_limits_what_is_itemized_and_not_what_salt_counts() {
    // 60,000 USD of state income tax: the cap of 2026 is 40,400 (IRC §164(b)(6)), the AGI is under the 505,000 where it falls.
    let journal = format!("{}2026-03-01 checking -> dtf 60_000 USD\n", pay("300_000"));
    let book = build("single", "", "", &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["salt", "salt-capped", "itemized"]), ["60000.00", "40400.00", "40400.00"]);
    // On a separate return the cap is 20,200, while the AGI is under the 252,500 where it falls (30% of the 47,500 over it
    // would take it to 5,950 on this pay).
    let journal = format!("{}2026-03-01 checking -> dtf 60_000 USD\n", pay("200_000"));
    let book = build("separate", "", "", &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["salt", "itemized"]), ["60000.00", "20200.00"]);
}

// ─── The foreign tax credit ─────────────────────────────────────────────────────────────────────────────────────────

/// A dividend from a fund abroad, with the tax a foreign country took at the source of it.
fn foreign(gross: &str, tax: &str) -> String {
    format!("2026-06-30 checking <- VXUS {gross} USD\n  -> foreign-revenue {tax} USD #foreign-tax\n  -> fidelity ...\n")
}

#[test]
fn up_to_300_usd_of_foreign_tax_is_a_credit_without_the_form_and_its_limit() {
    // 2026 single, 100,000 of pay and 1,000 of dividends from abroad, 150 USD taken at the source: AGI 101,000, taxable
    // 84,900, tax 1,240 + 4,560 + 22% of 34,500 (7,590) = 13,390. The election (IRC §904(j)) is open under 300: the
    // credit is the 150 paid, and the total tax 13,390 - 150 = 13,240.
    let book = build("single", "", "", &format!("{}{}", pay("100_000"), foreign("1_000", "150")));
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["foreign-income", "foreign-taxes", "dividends", "income-tax", "foreign-tax-credit", "credits", "total-tax"]), ["1000.00", "150.00", "1000.00", "13390.00", "150.00", "150.00", "13240.00"]);
    // The credit is never more than the tax: 50 USD of pay and 400 of foreign dividends, 250 taken abroad - AGI 450, no tax.
    let book = build("single", "", "", &format!("2026-03-01 checking <- acme 50 USD #wages\n{}", foreign("400", "250")));
    assert_eq!(tally(&book, &figure(&book), 2026, "foreign-tax-credit"), "none");
    // The limit is 600 USD on a joint return: 500 USD of foreign tax is claimed whole there, the same tax is limited on
    // the single one below.
    let book = build("joint", "", "", &format!("{}{}", pay("100_000"), foreign("3_000", "500")));
    assert_eq!(tally(&book, &figure(&book), 2026, "foreign-tax-credit"), "500.00");
}

#[test]
fn over_300_usd_the_credit_is_the_tax_on_the_foreign_share_of_the_income() {
    // 2026 single, 100,000 of pay and 3,000 of dividends from abroad, 500 taken at the source (over 300: Form 1116). AGI
    // 103,000, taxable 86,900, tax 1,240 + 4,560 + 22% of 36,500 (8,030) = 13,830. Line 3g: the standard deduction
    // 16,100 times 3,000 / 103,000 = 468.93; line 7: 3,000 - 468.93 = 2,531.07; line 19: 2,531.07 / 86,900; line 21:
    // 13,830 times that = 402.82, which is less than the 500 paid: the credit.
    let book = build("single", "", "", &format!("{}{}", pay("100_000"), foreign("3_000", "500")));
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["foreign-taxable-income", "income-tax", "foreign-tax-credit", "total-tax"]), ["2531.07", "13830.00", "402.82", "13427.18"]);
    // Taxes under the limit are claimed whole: 350 taken on 3,000 abroad is under the 402.82.
    let book = build("single", "", "", &format!("{}{}", pay("100_000"), foreign("3_000", "350")));
    assert_eq!(tally(&book, &figure(&book), 2026, "foreign-tax-credit"), "350.00");
}

#[test]
fn the_foreign_tax_credit_of_the_minimum_tax_is_the_foreign_taxes_up_to_the_tentative_tax_on_the_foreign_share() {
    // 200,000 of pay, 20,000 of dividends from abroad with 2,000 taken at the source, and a 300,000 adjustment. AGI
    // 220,000, taxable 203,900, regular tax 41,704. The foreign income is 20,000 less the standard deduction's share,
    // 16,100 x 20,000 / 220,000 = 1,463.64: 18,536.36, which on 203,900 is a limit of 41,704 x 9.09% = 3,791, over the
    // 2,000 paid: the regular credit. The minimum tax: AMTI 520,000, the exemption 90,100 less 50% of 20,000 = 80,100,
    // excess 439,900: 63,570 + 28% of 195,400 (54,712) = 118,282. Its credit is the foreign taxes up to the tentative
    // tax times the foreign share of the AMTI (18,536.36 / 520,000: 4,216), so the 2,000 again. The tax is 118,282 -
    // 2,000 - the regular tax after its credit (39,704) = 76,578, and the total tax 41,704 + 76,578 - 2,000 credit +
    // 760 of net investment income tax (3.8% of the 20,000 of dividends) = 117,042.
    let journal = format!("{}{}", pay("200_000"), foreign("20_000", "2_000"));
    let book = build("single", "", &adjustment("300_000"), &journal);
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["income-tax", "foreign-tax-credit", "alternative-minimum-tax", "total-tax"]), ["41704.00", "2000.00", "76578.00", "117042.00"]);
}

#[test]
fn a_return_that_needs_the_adjustment_of_foreign_qualified_dividends_is_told_so() {
    // 300,000 of pay, 30,000 of qualified dividends and 25,000 of dividends from abroad with 2,000 taken at the source
    // (over 300, so the limit applies): the ordinary income is over the 24% bracket and the foreign dividends are over
    // 20,000, so the instructions of Form 1116 would have the foreign qualified dividends adjusted first (the Worksheet
    // for Line 18), which is not figured.
    let journal = format!("{}2026-06-30 fidelity <- VTI 30_000 USD #qualified-dividend\n{}", pay("300_000"), foreign("25_000", "2_000"));
    let book = build("single", "", "", &journal);
    let outcome = figure(&book);
    let told: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Warning).map(|d| d.message.as_str()).collect();
    assert!(told.iter().any(|m| m.contains("foreign qualified dividends and capital gains are not adjusted")), "{told:?}");
    // The same return with 300 USD of foreign tax elects instead, and is not told.
    let journal = format!("{}2026-06-30 fidelity <- VTI 30_000 USD #qualified-dividend\n{}", pay("300_000"), foreign("25_000", "300"));
    let book = build("single", "", "", &journal);
    let outcome = figure(&book);
    assert!(outcome.diagnostics.iter().all(|d| !d.message.contains("not adjusted")));
}

// ─── Credits against the total tax ──────────────────────────────────────────────────────────────────────────────────

#[test]
fn nonrefundable_credits_take_off_at_most_the_tax_and_a_refundable_credit_is_paid_beyond_it() {
    // 2026 single with 3 children: 30,000 of pay, taxable 13,900, tax 1,240 + 12% of 1,500 (180) = 1,420. The child tax
    // credit is 3 x 2,200 = 6,600, which takes off the 1,420 and no more: the total tax is nothing, not 5,180 less. The 5,180
    // it could not use is paid as the additional child tax credit, up to 15% of the pay over 2,500 (4,125.00), and the
    // earned income credit for three children, 8,231.00 less 21.06% of 30,025 - 23,890 (1,292.03), is 6,939.00.
    let book = build("single", "", CHILDREN, &pay("30_000"));
    let outcome = figure(&book);
    assert_eq!(counted(&book, &outcome, 2026, &["income-tax", "credits", "total-tax"]), ["1420.00", "1420.00", "none"]);
    assert_eq!(counted(&book, &outcome, 2026, &["additional-child-tax-credit", "earned-income-credit", "refundable-credits"]), ["4125.00", "6939.00", "11064.00"]);
    // A refundable credit of 1,000 USD (a project's), and 500 withheld: owed = 0 - 500 - 1,000 - 11,064, a refund of 12,564.
    let rest = format!("{CHILDREN}law refundable-probe\n  each year closing 04-15\n  count 1_000 USD as refundable-credits\n");
    let journal = format!("{}2026-03-02 checking -> irs 500 USD #federal-tax\n", pay("30_000"));
    let book = build("single", "", &rest, &journal);
    let outcome = figure(&book);
    assert_eq!(outcome.owing(2026, "federal-income-tax").map(|q| q.display(2).to_string()), Some("-12564.00".to_owned()));
    // And with a tax larger than the credit: 100,000 of pay and one child: the single table on 83,900 is 1,240 + 4,560 +
    // 22% of 33,500 (7,370) = 13,170, less 2,200 = 10,970.
    let book = build("single", "", "entity ada : person\n  born 2014-02-01\n  claimed-by me\n", &pay("100_000"));
    assert_eq!(tally(&book, &figure(&book), 2026, "total-tax"), "10970.00");
}

// ─── Refunds ────────────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_refund_a_government_pays_back_is_no_tax_paid() {
    // 2026: 900 USD back from the IRS and 400 USD back from the state, of what 2025 overpaid, and 300 USD back from the
    // county. None of it is a payment for 2026 or a tax paid in it; the state's is a refund received, which
    // `taxable-state-refunds` weighs against the year before.
    let back = "2026-05-01 checking <- irs 900 USD\n2026-05-02 checking <- dtf 400 USD\n2026-05-03 checking <- county 300 USD #property-tax\n";
    let book = build("single", "", "", back);
    let figures = counted(&book, &figure(&book), 2026, &["payments", "state-income-taxes", "property-taxes", "state-tax-refunds"]);
    assert_eq!(figures, ["none", "none", "none", "400.00"]);
    // The same money going the other way is paid.
    let paid = "2026-04-01 checking -> irs 900 USD #federal-tax\n2026-04-02 checking -> dtf 400 USD\n2026-04-03 checking -> county 300 USD #property-tax\n";
    let book = build("single", "", "", paid);
    let figures = counted(&book, &figure(&book), 2026, &["payments", "state-income-taxes", "property-taxes", "state-tax-refunds"]);
    assert_eq!(figures, ["900.00", "400.00", "300.00", "none"]);
}
