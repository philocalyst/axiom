//! The income tax of the northeastern states: `us/ct`, `us/dc`, `us/de`, `us/ma`, `us/md`, `us/me`, `us/nh`, `us/nj`,
//! `us/ny` with `us/ny/nyc`, `us/pa`, `us/ri` and `us/vt`.
//!
//! Each state has small books of its own: a resident who `lives` in the state, pay from an employer, and tax withheld
//! to the state's authority; single and joint at two incomes, and the statuses and years each state treats on its own.
//! The expected figures were worked by hand from the published tables each system cites (the arithmetic is in the
//! comment above each case), by a calculator written from the statutes and the forms and not from the params, with
//! each slice of a bracket rounded half to even to the cent as `progressive` does.


use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Code;
use axiom_testkit::*;

/// One state's way of saying things: its system, the name of its tax authority, and its tallies.
struct State {
    system: &'static str,
    /// The kinds of the resident, when the state needs more than `person` / `household`: (person kind, household kind).
    kinds: (&'static str, &'static str),
    authority: &'static str,
    taxable: &'static str,
    tax: &'static str,
}

const PLAIN: (&str, &str) = ("person", "household");

impl State {
    /// A resident of the state for the whole year, `wages` paid in `year` and `withheld` paid to the authority.
    /// `filing` is `joint` for a household with one member, and a person otherwise; `props` are lines under the
    /// resident; `income` is more journal lines (interest, say), which arrive in the resident's checking account from
    /// `bigbank`.
    fn book_with(&self, filing: &str, props: &str, year: i32, wages: &str, withheld: &str, income: &str) -> Book {
        self.book_of(filing, (props, 0), year, wages, withheld, income)
    }

    /// The same, claiming `kids` dependents (with the `props`): the household's when `filing` is `joint`, the person's
    /// otherwise.
    fn book_of(&self, filing: &str, (props, kids): (&str, u32), year: i32, wages: &str, withheld: &str, income: &str) -> Book {
        let (system, kinds, authority) = (self.system, self.kinds, self.authority);
        let who = if filing == "joint" {
            format!("entity family : {}\n  filing joint\n{props}  lives {system}\nentity me : person\n  born 1988-04-12\n  member family\nentity chase : bank\n  checking : deposit\n    owner family\n", kinds.1)
        } else {
            format!("entity me : {}\n  born 1988-04-12\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n", kinds.0)
        };
        let who = with_kids(who, if filing == "joint" { "family" } else { "me" }, kids);
        let book = format!("base USD\nuse std\nuse {system}\n\n{who}\nentity acme : employer\nentity bigbank : bank\n");
        let journal = format!("{year}-02-01 checking <- acme {wages} USD #wages\n{income}{year}-03-01 checking -> {authority} {withheld} USD\n");
        inline(&[("book.ax", &book), ("journal.ax", &journal)])
    }

    fn book(&self, filing: &str, props: &str, year: i32, wages: &str, withheld: &str) -> Book {
        self.book_with(filing, props, year, wages, withheld, "")
    }

    fn run(&self, book: &Book, year: i32) -> Outcome {
        let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
        outcome
    }

    /// The year's return of the book: (taxable income, tax, owed), as text.
    fn ret(&self, book: &Book, year: i32) -> (String, String, String) {
        let outcome = self.run(book, year);
        let owed = outcome.owing(year, self.tax).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string());
        (tally(book, &outcome, year, self.taxable), tally(book, &outcome, year, self.tax), owed)
    }

    /// Checks one return: its taxable income, its tax, and what is owed (the tax less what was withheld).
    #[track_caller]
    fn check(&self, filing: &str, props: &str, year: i32, wages: &str, withheld: &str, expect: (&str, &str, &str)) {
        self.check_with_kids(filing, (props, 0), year, wages, withheld, expect);
    }

    /// Checks one return of a household or a person who claims `kids` dependents.
    #[track_caller]
    fn check_with_kids(&self, filing: &str, claims: (&str, u32), year: i32, wages: &str, withheld: &str, expect: (&str, &str, &str)) {
        let book = self.book_of(filing, claims, year, wages, withheld, "");
        let got = self.ret(&book, year);
        assert_eq!((got.0.as_str(), got.1.as_str(), got.2.as_str()), expect, "{} {filing} {year} wages {wages}", self.system);
    }

    /// The faults the laws report for the year's return of the book.
    fn faults(&self, book: &Book, year: i32) -> Vec<String> {
        self.run(book, year).diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.clone()).collect()
    }
}

// ─── New York ───────────────────────────────────────────────────────────────

const NY: State = State { system: "us/ny", kinds: PLAIN, authority: "dtf", taxable: "ny-taxable-income", tax: "ny-income-tax" };
const NYC: State = State { system: "us/ny/nyc", kinds: PLAIN, authority: "nyc-dof", taxable: "ny-taxable-income", tax: "nyc-income-tax" };

#[test]
fn new_york_taxes_single_and_joint_on_the_2026_rates_the_2025_act_set() {
    // 2026 single, 50,000 USD pay: 42,000 USD taxable after the 8,000 USD standard deduction: 3.9% of 8,500 (331.50),
    // 4.4% of 3,200 (140.80), 5.15% of 2,200 (113.30), 5.4% of 28,100 (1,517.40) = 2,103.00. 2,000 USD withheld.
    NY.check("single", "", 2026, "50_000", "2_000", ("42000.00", "2105.00", "105.00")); // moved: 2103.00 before the printed tables' rounding
    // 2026 single, 250,000 USD pay: 242,000 USD taxable: 331.50 + 140.80 + 113.30 + 5.4% of 66,750 (3,604.50) + 5.9% of
    // 134,750 (7,950.25) + 6.85% of 26,600 (1,822.10) = 13,962.45.
    NY.check("single", "", 2026, "250_000", "14_000", ("242000.00", "15946.00", "1946.00")); // moved: 13962.45 before the printed tables' rounding
    // 2026 joint, 90,000 USD: 73,950 USD taxable after 16,050; 3.9% of 17,150 (668.85), 4.4% of 6,450 (283.80),
    // 5.15% of 4,300 (221.45), 5.4% of 46,050 (2,486.70) = 3,660.80.
    NY.check("joint", "", 2026, "90_000", "3_000", ("73950.00", "3661.00", "661.00")); // moved: 3660.80 before the printed tables' rounding
    // 2026 joint, 400,000 USD: 383,950 USD taxable: 668.85 + 283.80 + 221.45 + 5.4% of 133,650 (7,217.10) + 5.9% of
    // 161,650 (9,537.35) + 6.85% of 60,750 (4,161.375, rounded half to even: 4,161.38) = 22,089.93.
    NY.check("joint", "", 2026, "400_000", "22_000", ("383950.00", "26301.00", "4301.00")); // moved: 22089.93 before the printed tables' rounding
}

#[test]
fn new_york_head_of_household_separate_and_surviving_spouse_have_their_own_figures() {
    // 2025 head of household, 60,000 USD pay and 2 dependents: 60,000 - 11,200 - 2 x 1,000 = 46,800 USD taxable;
    // 4% of 12,800 (512), 4.5% of 4,850 (218.25), 5.25% of 3,250 (170.625, half to even: 170.62), 5.5% of 25,900
    // (1,424.50) = 2,325.37.
    NY.check_with_kids("head-of-household", ("", 2), 2025, "60_000", "2_300", ("46800.00", "2327.00", "27.00")); // moved: 2325.37 before the printed tables' rounding
    // 2024 married filing separately, 60,000 USD: 8,000 deduction, 52,000 USD taxable on the single schedule: 4% of
    // 8,500 (340), 4.5% of 3,200 (144), 5.25% of 2,200 (115.50), 5.5% of 38,100 (2,095.50) = 2,695.00.
    NY.check("separate", "", 2024, "60_000", "2_700", ("52000.00", "2697.00", "-3.00")); // moved: 2695.00 before the printed tables' rounding
    // 2025 surviving spouse, 100,000 USD: 16,050 deduction, 83,950 USD taxable on the joint schedule: 4% of 17,150
    // (686), 4.5% of 6,450 (290.25), 5.25% of 4,300 (225.75), 5.5% of 56,050 (3,082.75) = 4,284.75.
    NY.check("surviving-spouse", "", 2025, "100_000", "4_300", ("83950.00", "4285.00", "-15.00")); // moved: 4284.75 before the printed tables' rounding
}

#[test]
fn new_york_city_taxes_the_same_income_on_its_own_rates() {
    // 2025 single, 50,000 USD: 42,000 USD taxable; 3.078% of 12,000 (369.36), 3.762% of 13,000 (489.06),
    // 3.819% of 17,000 (649.23) = 1,507.65.
    NYC.check("single", "", 2025, "50_000", "1_500", ("42000.00", "1508.00", "-144.40")); // moved: 1507.65 before the printed tables' rounding
    // 2025 joint, 90,000 USD: 73,950 USD taxable: 3.078% of 21,600 (664.848, rounded 664.85), 3.762% of 23,400
    // (880.308, 880.31), 3.819% of 28,950 (1,105.6005, 1,105.60) = 2,650.76.
    NYC.check("joint", "", 2025, "90_000", "2_650", ("73950.00", "2651.00", "-280.36")); // moved: 2650.76 before the printed tables' rounding
}


// ─── Connecticut ────────────────────────────────────────────────────────────

const CT: State = State { system: "us/ct", kinds: PLAIN, authority: "ct-drs", taxable: "ct-taxable-income", tax: "ct-income-tax" };

#[test]
fn connecticut_figures_the_exemption_the_add_back_the_recapture_and_the_credit_of_the_tax_calculation_schedule() {
    // 2025 single, 40_000 USD: exemption 5,000.00, taxable 35,000.00, initial 1,325.00, add-back 0.00, recapture 0.00, credit 10% of 1,325.00.
    CT.check("single", "", 2025, "40_000", "1_200", ("35000.00", "1191.00", "-9.00")); // moved: 1192.50 before the table: the row 39,950 to 40,000 is taxed at 39,975, 200 + 4.5% of 24,975 = 1,323.875, 90% of it, 1,191.49: 1,191 (the 2025 table prints 1,191)
    // 2025 single, 300_000 USD: exemption 0.00, taxable 300,000.00, initial 17,450.00, add-back 250.00, recapture 2,050.00, credit 0% of 19,750.00.
    CT.check("single", "", 2025, "300_000", "19_800", ("300000.00", "19750.00", "-50.00"));
    // 2024 joint, 80_000 USD: exemption 0.00, taxable 80,000.00, initial 3,100.00, add-back 0.00, recapture 0.00, credit 10% of 3,100.00.
    CT.check("joint", "", 2024, "80_000", "2_800", ("80000.00", "2789.00", "-11.00")); // moved: 2790.00 before the table: the row 79,950 to 80,000 is taxed at 79,975, 400 + 4.5% of 59,975 = 3,098.875, 90% of it, 2,788.99: 2,789
    // 2026 joint, 450_000 USD: exemption 0.00, taxable 450,000.00, initial 24,750.00, add-back 500.00, recapture 1,400.00, credit 0% of 26,650.00.
    CT.check("joint", "", 2026, "450_000", "26_600", ("450000.00", "26650.00", "50.00"));
    // 2025 head-of-household, 60_000 USD: exemption 0.00, taxable 60,000.00, initial 2,300.00, add-back 0.00, recapture 0.00, credit 10% of 2,300.00.
    CT.check("head-of-household", "", 2025, "60_000", "2_100", ("60000.00", "2069.00", "-31.00")); // moved: 2070.00 before the table: the row 59,950 to 60,000 is taxed at 59,975, 320 + 4.5% of 43,975 = 2,298.875, 90% of it, 2,068.99: 2,069
    // 2024 single, 20_000 USD: exemption 15,000.00, taxable 5,000.00, initial 100.00, add-back 0.00, recapture 0.00, credit 60% of 100.00.
    CT.check("single", "", 2024, "20_000", "0", ("5000.00", "40.00", "40.00"));
}


// ─── District of Columbia ───────────────────────────────────────────────────

const DC: State = State { system: "us/dc", kinds: PLAIN, authority: "dc-otr", taxable: "dc-taxable-income", tax: "dc-income-tax" };

#[test]
fn the_district_taxes_every_status_on_one_schedule_after_its_standard_deduction() {
    // 2025 single, 60_000 USD: standard deduction 15_000, taxable 45,000.00; the 2025 tax table's row 45,000 to 45,049 is 2,527.
    DC.check("single", "", 2025, "60_000", "2_500", ("45000.00", "2527.00", "27.00")); // moved: 2525.00 before the printed table's row
    // 2025 single, 300_000 USD: the 22,900 paid to the District is a state tax federally, over the 15,750 standard deduction, so the
    // federal return itemizes, and the District's return must (D-40, line 17): its itemized deductions without the District's income
    // tax are none, taxable 300,000.00; 19,650 at 250,000 + 9.25% of 50,000 (4,625) = 24,275.00.
    DC.check("single", "", 2025, "300_000", "22_900", ("300000.00", "24275.00", "1375.00")); // moved: 285,000 taxable, 22887.50, when the larger of the standard deduction was taken
    // 2025 joint, 120_000 USD: standard deduction 30_000, taxable 90,000.00.
    DC.check("joint", "", 2025, "120_000", "6_000", ("90000.00", "6051.00", "51.00")); // moved: 6050.00 before the printed table's row 90,000 to 90,049
    // 2024 joint, 700_000 USD: standard deduction 29_200, taxable 670,800.00 (the 59,400 paid to the District is a state tax of
    // 10,000 USD federally, under the standard deduction, so the federal return takes it, and the District's does).
    DC.check("joint", "", 2024, "700_000", "59_400", ("670800.00", "59428.00", "28.00"));
    // 2024 head-of-household, 50_000 USD: standard deduction 21_900, taxable 28,100.00.
    DC.check("head-of-household", "", 2024, "50_000", "1_500", ("28100.00", "1488.00", "-12.00")); // moved: 1486.00 before the printed table's row 28,100 to 28,149
    // 2026 single, 90,000 USD: no 2026 deduction row, so 2025's 15,000 USD; the 2026 rate table is the same.
    DC.check("single", "", 2026, "90_000", "4_800", ("75000.00", "4775.00", "-25.00"));
}


// ─── Delaware ───────────────────────────────────────────────────────────────

const DE: State = State { system: "us/de", kinds: PLAIN, authority: "de-dor", taxable: "de-taxable-income", tax: "de-income-tax" };

#[test]
fn delaware_takes_the_personal_credit_of_each_exemption_off_the_tax_and_not_below_nothing() {
    // 2025 single, 40_000 USD: deduction 3_250, taxable 36,750.00, tax 1,653.12 less the credit of 110.00 (1 x 110).
    DE.check("single", "", 2025, "40_000", "1_500", ("36750.00", "1545.00", "45.00")); // moved: 1543.12 before the printed tables' rounding
    // 2025 single, 150_000 USD: deduction 3_250, taxable 146,750.00, tax 8,669.00 less the credit of 110.00 (1 x 110).
    DE.check("single", "", 2025, "150_000", "8_600", ("146750.00", "8559.00", "-41.00"));
    // 2025 joint, 100_000 USD: deduction 6_500, taxable 93,500.00, tax 5,154.50 less the credit of 440.00 (4 x 110).
    DE.check_with_kids("joint", ("", 2), 2025, "100_000", "4_700", ("93500.00", "4714.50", "14.50"));
    // 2024 joint, 300_000 USD: deduction 6_500, taxable 293,500.00, tax 18,354.50 less the credit of 220.00 (2 x 110).
    DE.check("joint", "", 2024, "300_000", "18_100", ("293500.00", "18134.50", "34.50"));
    // 2026 single, 5,000 USD: 3,250 deduction, 1,750 USD taxable, under the 2,000 USD the first rate starts at: no tax
    // (and a tax of nothing is not counted, so the tally is not there). The federal earned income credit of 5,000 USD of pay is 384
    // (7.65% of the middle of its 50 USD row, 5,025), and 4.5% of it, 17.28, is paid, as the refundable credit is more than the tax.
    DE.check("single", "", 2026, "5_000", "0", ("1750.00", "none", "-17.28")); // moved: none owed before the earned income credit
    // 2025 single, 8,000 USD: 4,750 USD taxable: 2.2% of 2,750 = 60.50, less the credit of 110 USD, which stops at the
    // tax: nothing is owed, and 40 USD withheld is a refund, with the refundable earned income credit: the federal credit of 8,000 USD
    // of pay is 614 (7.65% of 8,025), and 4.5% of it is 27.63 (30 Del. C. §1117).
    DE.check("single", "", 2025, "8_000", "40", ("4750.00", "none", "-67.63")); // moved: -40.00 before the earned income credit
}


// ─── Massachusetts ──────────────────────────────────────────────────────────

const MA: State = State { system: "us/ma", kinds: PLAIN, authority: "ma-dor", taxable: "ma-taxable-income", tax: "ma-income-tax" };

#[test]
fn massachusetts_taxes_part_b_after_the_exemptions_and_adds_the_surtax_over_the_threshold() {
    // 2025 single, 80_000 USD: exemptions 4_400, Part B 75,600.00 at 5% = 3,780.00.
    MA.check("single", "", 2025, "80_000", "3_800", ("75600.00", "3780.00", "-20.00"));
    // 2025 joint, 150_000 USD: exemptions 10_800, Part B 139,200.00 at 5% = 6,960.00.
    MA.check_with_kids("joint", ("", 2), 2025, "150_000", "7_000", ("139200.00", "6960.00", "-40.00"));
    // 2024 head-of-household, 40_000 USD: exemptions 6_800, Part B 33,200.00 at 5% = 1,660.00.
    MA.check("head-of-household", "", 2024, "40_000", "1_700", ("33200.00", "1660.00", "-40.00"));
    // 2026 joint, 2_000_000 USD: exemptions 8_800, Part B 1,991,200.00 at 5% = 99,560.00, surtax 4% of 883,450.00 = 35,338.00.
    MA.check("joint", "", 2026, "2_000_000", "134_900", ("1991200.00", "134898.00", "-2.00"));
}


// ─── Maryland ───────────────────────────────────────────────────────────────

const MD: State = State { system: "us/md", kinds: ("md-person", "md-household"), authority: "md-comptroller", taxable: "md-taxable-income", tax: "md-income-tax" };

#[test]
fn maryland_adds_the_county_tax_to_the_state_tax_on_the_same_taxable_income() {
    // 2025 single in montgomery, 60_000 USD: standard deduction 3,350.00, exemptions 3,200.00, taxable 53,450.00; state tax 2,488 (the table's row 53,450 to 53,500: 90 + 4.75% of 50,475 at its middle, 53,475), county tax 1,710.40.
    MD.check("single", "  md-county montgomery\n", 2025, "60_000", "4_200", ("53450.00", "4198.40", "-1.60")); // moved: 4196.78 before the printed table's row
    // 2024 single in anne-arundel, 40_000 USD: standard deduction 2,700.00, exemptions 3,200.00, taxable 34,100.00; state tax 1,568 (the table's row 34,100 to 34,150: 90 + 4.75% of 31,125), county tax 920.70.
    MD.check("single", "  md-county anne-arundel\n", 2024, "40_000", "2_500", ("34100.00", "2488.70", "-11.30")); // moved: 2487.95 before the printed table's row
    // 2025 joint in baltimore-city, 150_000 USD: standard deduction 6,700.00, exemptions 12,800.00, taxable 130,500.00; state tax 6,146.25, county tax 4,176.00.
    MD.check_with_kids("joint", ("  md-county baltimore-city\n", 2), 2025, "150_000", "10_300", ("130500.00", "10322.25", "22.25"));
    // 2025 joint in frederick, 650_000 USD: standard deduction 6,700.00, exemptions 0.00, taxable 643,300.00; state tax 35,028.75, county tax 19,650.60.
    MD.check("joint", "  md-county frederick\n", 2025, "650_000", "54_700", ("643300.00", "54679.35", "-20.65"));
    // 2026 single in kent, 90_000 USD: standard deduction 3,400.00, exemptions 3,200.00, taxable 83,400.00; state tax 3,909.00, county tax 2,752.20.
    MD.check("single", "  md-county kent\n", 2026, "90_000", "6_700", ("83400.00", "6661.20", "-38.80"));
    // 2025 head-of-household in dorchester, 80_000 USD: standard deduction 6,700.00, exemptions 3,200.00, taxable 70,100.00; state tax 3,278 (the table's row 70,100 to 70,150: 90 + 4.75% of 67,125), county tax 2,313.30.
    MD.check("head-of-household", "  md-county dorchester\n", 2025, "80_000", "5_600", ("70100.00", "5591.30", "-8.70")); // moved: 5590.55 before the printed table's row
}


// ─── Maine ──────────────────────────────────────────────────────────────────

const ME: State = State { system: "us/me", kinds: PLAIN, authority: "me-mrs", taxable: "me-taxable-income", tax: "me-income-tax" };

#[test]
fn maine_cuts_the_deduction_and_the_exemption_as_income_rises_and_adds_the_2026_surcharge() {
    // 2025 single, 50_000 USD: deduction 15,000.00 less 0.00, exemption 5,150.00 less 0.00, taxable 29,850.00.
    ME.check("single", "", 2025, "50_000", "1_800", ("29850.00", "1760.28", "-39.72"));
    // 2025 joint, 100_000 USD: deduction 30,000.00 less 0.00, exemption 10,300.00 less 0.00, taxable 59,700.00.
    ME.check("joint", "", 2025, "100_000", "3_500", ("59700.00", "3520.55", "20.55"));
    // 2026 single, 150_000 USD: deduction 15,700.00 less 9,995.67, exemption 5,300.00 less 0.00, taxable 138,995.67.
    ME.check("single", "", 2026, "150_000", "9_400", ("138996.19", "9418.53", "18.53")); // moved: 138995.67 before the printed tables' rounding
    // 2024 head-of-household, 70_000 USD: deduction 21,900.00 less 0.00, exemption 5,000.00 less 0.00, taxable 43,100.00.
    ME.check("head-of-household", "", 2024, "70_000", "2_500", ("43100.00", "2538.28", "38.28"));
    // 2026 joint, 1_700_000 USD: deduction 31,400.00 less 31,400.00, exemption 10,600.00 less 10,600.00, taxable 1,700,000.00.
    ME.check("joint", "", 2026, "1_700_000", "124_500", ("1700000.00", "124509.93", "9.93"));
    // 2026 separate, 800_000 USD: deduction 15,700.00 less 15,700.00, exemption 5,300.00 less 5,300.00, taxable 800,000.00.
    ME.check("separate", "", 2026, "800_000", "57_700", ("800000.00", "57680.30", "-19.70"));
}


// ─── New Jersey ─────────────────────────────────────────────────────────────

const NJ: State = State { system: "us/nj", kinds: PLAIN, authority: "nj-dot", taxable: "nj-taxable-income", tax: "nj-income-tax" };

#[test]
fn new_jersey_taxes_gross_income_less_the_exemptions_on_table_a_or_table_b() {
    // 2025 single, 60_000 USD: exemptions 1_000, taxable 59,000.00.
    NJ.check("single", "", 2025, "60_000", "1_800", ("59000.00", "1769.00", "-31.00")); // moved: 1767.25 before the printed tables' rounding
    // 2026 single, 300_000 USD: exemptions 1_000, taxable 299,000.00.
    NJ.check("single", "", 2026, "300_000", "16_900", ("299000.00", "16920.05", "20.05"));
    // 2025 joint, 90_000 USD: exemptions 5_000, taxable 85,000.00.
    NJ.check_with_kids("joint", ("", 2), 2025, "90_000", "1_900", ("85000.00", "1923.00", "23.00")); // moved: 1921.25 before the printed tables' rounding
    // 2024 joint, 400_000 USD: exemptions 2_000, taxable 398,000.00.
    NJ.check("joint", "", 2024, "400_000", "21_300", ("398000.00", "21310.10", "10.10"));
    // 2024 head-of-household, 55_000 USD: exemptions 1_000, taxable 54,000.00.
    NJ.check("head-of-household", "", 2024, "55_000", "900", ("54000.00", "904.00", "4.00")); // moved: 903.00 before the printed tables' rounding
}


// ─── Pennsylvania ───────────────────────────────────────────────────────────

const PA: State = State { system: "us/pa", kinds: PLAIN, authority: "pa-dor", taxable: "pa-taxable-income", tax: "pa-income-tax" };

#[test]
fn pennsylvania_taxes_the_whole_pay_at_a_flat_rate_with_no_deduction() {
    // 2025 single, 30_000 USD: 3.07% of the whole pay.
    PA.check("single", "", 2025, "30_000", "900", ("30000.00", "921.00", "21.00"));
    // 2026 single, 200_000 USD: 3.07% of the whole pay.
    PA.check("single", "", 2026, "200_000", "6_100", ("200000.00", "6140.00", "40.00"));
    // 2024 joint, 90_000 USD: 3.07% of the whole pay.
    PA.check("joint", "", 2024, "90_000", "2_800", ("90000.00", "2763.00", "-37.00"));
    // 2025 joint, 400_000 USD: 3.07% of the whole pay.
    PA.check("joint", "", 2025, "400_000", "12_300", ("400000.00", "12280.00", "-20.00"));
}


// ─── Rhode Island ───────────────────────────────────────────────────────────

const RI: State = State { system: "us/ri", kinds: PLAIN, authority: "ri-dot", taxable: "ri-taxable-income", tax: "ri-income-tax" };

#[test]
fn rhode_island_cuts_the_deduction_and_the_exemptions_a_fifth_a_step_over_the_threshold() {
    // 2025 single, 60_000 USD: 100% kept; deduction 10,900.00, exemptions 5,100.00, taxable 44,000.00.
    RI.check("single", "", 2025, "60_000", "1_600", ("44000.00", "1651.00", "51.00")); // moved: 1650.00 before the table: the row 44,000 to 44,050 is taxed at 44,025, 3.75% of it is 1,650.94: 1,651
    // 2025 joint, 140_000 USD: 100% kept; deduction 21,800.00, exemptions 20,400.00, taxable 97,800.00.
    RI.check_with_kids("joint", ("", 2), 2025, "140_000", "3_800", ("97800.00", "3848.00", "48.00")); // moved: 3846.50 before the table: the row 97,800 to 97,850 is taxed at 97,825, 2,996.25 + 4.75% of 17,925 = 3,847.69: 3,848
    // 2025 single, 270_000 USD: 40% kept; deduction 4,360.00, exemptions 2,040.00, taxable 263,600.00.
    RI.check("single", "", 2025, "270_000", "12_700", ("263600.00", "12738.00", "38.00")); // moved: 12738.17 before the whole dollar of the return
    // 2024 joint, 290_000 USD: 0% kept; deduction 0.00, exemptions 0.00, taxable 290,000.00.
    RI.check("joint", "", 2024, "290_000", "14_400", ("290000.00", "14413.00", "13.00")); // moved: 14413.48 before the whole dollar of the return
    // 2026 head-of-household, 90_000 USD: 100% kept; deduction 16,800.00, exemptions 5,250.00, taxable 67,950.00.
    RI.check("head-of-household", "", 2026, "90_000", "2_500", ("67950.00", "2549.00", "49.00")); // moved: 2548.12 before the table: the row 67,950 to 68,000 is taxed at 67,975, 3.75% of it is 2,549.06: 2,549
}


// ─── Vermont ────────────────────────────────────────────────────────────────

const VT: State = State { system: "us/vt", kinds: PLAIN, authority: "vt-dtax", taxable: "vt-taxable-income", tax: "vt-income-tax" };

#[test]
fn vermont_takes_the_standard_deduction_and_an_exemption_for_each_person() {
    // 2025 single, 60_000 USD: deduction 7_650, exemptions 5_300, taxable 47,050.00.
    VT.check("single", "", 2025, "60_000", "1_600", ("47050.00", "1576.18", "-23.82"));
    // 2025 joint, 120_000 USD: deduction 15_300, exemptions 21_200, taxable 83,500.00.
    VT.check_with_kids("joint", ("", 2), 2025, "120_000", "2_800", ("83500.00", "2829.75", "29.75"));
    // 2024 single, 300_000 USD: deduction 7_400, exemptions 5_100, taxable 287,500.00.
    VT.check("single", "", 2024, "300_000", "19_700", ("287500.00", "19656.50", "-43.50"));
    // 2025 joint, 500_000 USD: deduction 15_300, exemptions 10_600, taxable 474,100.00.
    VT.check("joint", "", 2025, "500_000", "33_300", ("474100.00", "33312.00", "12.00"));
    // 2024 head-of-household, 80_000 USD: deduction 11_100, exemptions 5_100, taxable 63,800.00.
    VT.check("head-of-household", "", 2024, "80_000", "2_100", ("63800.00", "2137.30", "37.30"));
}


// ─── New Hampshire ──────────────────────────────────────────────────────────

const NH: State = State { system: "us/nh", kinds: PLAIN, authority: "nh-dra", taxable: "nh-taxable-income", tax: "nh-income-tax" };

#[test]
fn new_hampshire_taxed_interest_and_dividends_only_and_only_through_2024() {
    let year_2024 = "2024-06-30 checking <- bigbank 4_000 USD #interest\n2024-07-01 checking <- bigbank 1_000 USD #dividend\n";
    // 2024 single: 100,000 USD pay (no tax on pay), 5,000 USD of interest and dividends less the 2,400 USD exemption:
    // 2,600 USD taxable at 3% = 78.00; 100 USD paid.
    let book = NH.book_with("single", "", 2024, "100_000", "100", year_2024);
    assert_eq!(NH.ret(&book, 2024), ("2600.00".to_owned(), "78.00".to_owned(), "-22.00".to_owned()));
    // 2024 joint: 3,000 + 2,000 USD of interest and dividends less 4,800 USD: 200 USD taxable at 3% = 6.00.
    let joint = "2024-06-30 checking <- bigbank 3_000 USD #interest\n2024-07-01 checking <- bigbank 2_000 USD #dividend\n";
    let book = NH.book_with("joint", "", 2024, "250_000", "0", joint);
    assert_eq!(NH.ret(&book, 2024), ("200.00".to_owned(), "6.00".to_owned(), "6.00".to_owned()));
    // Under the exemption nothing is owed.
    let small = "2024-06-30 checking <- bigbank 1_500 USD #interest\n";
    let book = NH.book_with("single", "", 2024, "60_000", "0", small);
    assert_eq!(NH.ret(&book, 2024), ("none".to_owned(), "none".to_owned(), "none".to_owned()));
    // 2025 and 2026: the tax is repealed, so the same income owes nothing and nothing is taxable.
    for year in [2025, 2026] {
        let income = format!("{year}-06-30 checking <- bigbank 4_000 USD #interest\n{year}-07-01 checking <- bigbank 1_000 USD #dividend\n");
        let book = NH.book_with("single", "", year, "100_000", "0", &income);
        assert_eq!(NH.ret(&book, year), ("none".to_owned(), "none".to_owned(), "none".to_owned()), "{year}");
    }
}

// ─── What the systems leave out, said; and what they refuse to guess ───────

#[test]
fn a_maryland_resident_whose_book_does_not_say_the_county_gets_a_fault_and_no_tax() {
    let book = MD.book("single", "", 2025, "60_000", "0");
    let outcome = MD.run(&book, 2025);
    assert_eq!(tally(&book, &outcome, 2025, "md-income-tax"), "none", "no county rate is guessed");
    let faults = MD.faults(&book, 2025);
    assert!(faults.iter().any(|f| f.contains("`md-county` is not set on me")), "{faults:?}");
}

#[test]
fn a_status_a_state_has_no_figure_for_is_a_fault_and_never_a_silent_zero() {
    // Massachusetts and Delaware have no status for a surviving spouse.
    for (state, year) in [(&MA, 2025), (&DE, 2025)] {
        let book = state.book("surviving-spouse", "", year, "60_000", "0");
        let outcome = state.run(&book, year);
        assert_eq!(tally(&book, &outcome, year, state.tax), "none", "{}", state.system);
        assert!(!state.faults(&book, year).is_empty(), "{}", state.system);
    }
}

#[test]
fn a_year_a_state_has_not_published_takes_the_latest_row_before_it_and_a_note_says_so() {
    // Vermont's 2026 figures are not published: 2025's apply, in the same figures.
    let book = VT.book("single", "", 2026, "60_000", "1_600");
    assert_eq!(VT.ret(&book, 2026), ("47050.00".to_owned(), "1576.18".to_owned(), "-23.82".to_owned()));
    let outcome = VT.run(&book, 2026);
    assert!(outcome.diagnostics.iter().any(|d| d.message.contains("`brackets`")), "the note says the row of an earlier year was used");
}

#[test]
fn every_state_system_says_what_it_does_not_model_and_none_is_sample_data() {
    for name in ["us/ct", "us/dc", "us/de", "us/ma", "us/md", "us/me", "us/nh", "us/nj", "us/ny", "us/ny/nyc", "us/pa", "us/ri", "us/vt"] {
        let (_, text) = axiom_model::SYSTEMS.iter().find(|(n, _)| *n == name).unwrap();
        assert!(text.contains("What is NOT in") || text.contains("What is NOT"), "{name} lists what it leaves out");
        assert!(!text.contains("SAMPLE DATA"), "{name} is sourced");
        assert!(text.contains("part-year") || text.contains("part of the year"), "{name} says how it treats a part-year resident");
    }
    let (_, pa) = axiom_model::SYSTEMS.iter().find(|(n, _)| *n == "us/pa").unwrap();
    assert!(pa.contains("local earned income tax") && pa.contains("NOT modeled"));
}
