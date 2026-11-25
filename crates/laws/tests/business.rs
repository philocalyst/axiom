//! A sole proprietor's return, each figure worked by hand on a small book: Schedule C, Schedule SE and the Additional
//! Medicare Tax on it, the deductions that follow from the earnings, the qualified business income deduction in every
//! year and status that changes it, and the installments of estimated tax.
//!
//! The book has one resident, single and born in 1988, and a studio she owns. Every figure is from the sources `us` and
//! `us/business` cite: the wage base of the year, the mileage rate, the threshold of the deduction, the dollar limit of a
//! SEP-IRA.


use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

/// A book of one resident under `us` and `us/business`, with a studio that says `slots` of itself, and whatever else is
/// declared in `more`.
fn build(status: &str, slots: &str, more: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse us/business\n\n\
         entity me : person\n  born 1988-04-12\n  filing {status}\n  lives us\n  checking : deposit\n\n\
         entity studio : sole-proprietorship\n  owner me\n{slots}\n\
         entity acme : client\n  purpose design\nentity vendor : merchant\nentity boss : employer\n\
         entity fidelity : broker\n  sep : sep-ira\n\
         purpose design : business-income\n{more}\n\
         opening 2023-12-31\n  checking 5_000_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

fn year(book: &Book, through: &str) -> Outcome {
    run(book, through).1
}

/// The figures of a year, each the dollars as text.
fn figures(book: &Book, outcome: &Outcome, year: i32, expected: &[(&str, &str)]) {
    for (name, want) in expected {
        assert_eq!(tally(book, outcome, year, name), *want, "{name} in {year}");
    }
}

fn warnings<'a>(outcome: &'a Outcome, about: &str) -> Vec<&'a axiom_syntax::Diagnostic> {
    outcome.diagnostics.iter().filter(|d| d.severity == Severity::Warning && d.message.contains(about)).collect()
}

/// When a law checked, from the label under its warning.
fn checked_on(d: &axiom_syntax::Diagnostic) -> String {
    let text = &d.primary().expect("a warning points at its law").text;
    text.rsplit_once(" on ").expect("the label says the day").1.to_owned()
}

// ─── Schedule C ─────────────────────────────────────────────────────────────

#[test]
fn what_the_business_is_paid_less_what_it_pays_is_its_profit_and_a_cost_is_told_by_its_purpose_or_its_tie() {
    let journal = "\
2025-03-01 checking <- acme 50_000 USD #design\n\
2025-03-02 checking -> vendor 10_000 USD #business-expense\n\
2025-03-03 checking -> vendor 1_000 USD #rent for studio\n\
2025-03-04 checking -> vendor 3_000 USD #groceries\n\
2025-03-05 checking -> vendor 500 USD #rent\n";
    let book = build("single", "", "", journal);
    let outcome = year(&book, "2026-04-16");
    // The 10,000 is below #business-expense and the 1,000 is tied to the studio: the business's. The groceries and the
    // rent of the owner's own flat are not.
    figures(&book, &outcome, 2025, &[("gross-receipts", "50000.00"), ("business-expenses", "11000.00"), ("net-profit", "39000.00"), ("total-income", "39000.00")]);
}

#[test]
fn the_costs_the_code_limits_count_at_what_it_lets() {
    let slots = "  phone-use 60%\n  car-use 40%\n  office-share 15%\n";
    let journal = "\
2025-03-01 checking -> vendor 200 USD #business-meal\n\
2025-03-02 checking -> vendor 100 USD #business-phone\n\
2025-03-03 checking -> vendor 1_000 USD #business-vehicle\n\
2025-03-04 checking -> vendor 2_000 USD #home-office-cost\n";
    let book = build("single", slots, "", journal);
    let outcome = year(&book, "2026-04-16");
    // Half of the meal (IRC §274(n)): 100. Sixty percent of the phone: 60. Forty percent of the car: 400. Fifteen percent of
    // the home's costs: 300, which is the office, the one cost the business has no receipts to bear: it is limited to
    // what the business earned without it, which is nothing.
    figures(&book, &outcome, 2025, &[("business-expenses", "560.00"), ("home-office-expenses", "300.00"), ("home-office-deduction", "none"), ("net-profit", "-560.00")]);
}

#[test]
fn miles_are_valued_at_the_standard_rate_of_the_year() {
    let journal = "asset car : vehicle\n  owner me\n2024-05-01 car used 100 MI #business-mile\n2025-05-01 car used 100 MI #business-mile\n2026-05-01 car used 100 MI #business-mile\n";
    let book = inline(&[("book.ax", &format!("base USD\nuse std\nuse us\nuse us/business\nentity me : person\n  filing single\n  lives us\n  checking : deposit\nentity studio : sole-proprietorship\n  owner me\n{journal}"))]);
    let outcome = year(&book, "2027-04-16");
    // 67 cents in 2024 (Notice 2024-08), 70 cents in 2025 (Notice 2025-5), 72.5 cents in 2026 (Notice 2026-10).
    assert_eq!([2024, 2025, 2026].map(|y| tally(&book, &outcome, y, "business-expenses")), ["67.00", "70.00", "72.50"]);
}

#[test]
fn a_payment_written_as_miles_is_said_and_not_counted() {
    let book = build("single", "", "", "2025-03-01 checking -> vendor 100 USD #business-mile\n");
    let outcome = year(&book, "2026-04-16");
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Warning).map(|d| d.message.as_str()).collect();
    assert!(said.iter().any(|m| m.contains("a rate is multiplied by an amount of what it is per")), "{said:?}");
    assert_eq!(tally(&book, &outcome, 2025, "business-expenses"), "none");
}

#[test]
fn the_home_office_by_the_simplified_method_is_five_dollars_a_foot_up_to_300_and_never_more_than_the_business_earned() {
    let costs = "2025-03-04 checking -> vendor 2_000 USD #home-office-cost\n";
    // 120 square feet: 600, a line of its own after the other costs. The 2,000 of costs are not counted at all, whatever
    // the share.
    let book = build("single", "  home-office simplified\n  office-area 120 SQFT\n  office-share 50%\n", "", &format!("2025-03-01 checking <- acme 10_000 USD #design\n{costs}"));
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("home-office-deduction", "600.00"), ("business-expenses", "none"), ("net-profit", "9400.00")]);
    // 400 square feet count as 300: 1,500.
    let book = book_of("  home-office simplified\n  office-area 400 SQFT\n", "2025-03-01 checking <- acme 10_000 USD #design\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("home-office-deduction", "1500.00")]);
    // With 1,000 of receipts and 800 of other costs, 200 is all the limit allows (IRC §280A(c)(5)).
    let book = book_of("  home-office simplified\n  office-area 400 SQFT\n", "2025-03-01 checking <- acme 1_000 USD #design\n2025-03-02 checking -> vendor 800 USD #business-expense\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("business-expenses", "800.00"), ("home-office-deduction", "200.00"), ("net-profit", "none")]);
}

fn book_of(slots: &str, journal: &str) -> Book {
    build("single", slots, "", journal)
}

#[test]
fn the_home_office_by_the_actual_share_is_the_share_of_the_costs_up_to_what_the_business_earned() {
    let slots = "  office-share 15%\n";
    // 15% of 2,000 is 300, under the 5,000 the business earned.
    let book = book_of(slots, "2025-03-01 checking <- acme 5_000 USD #design\n2025-03-04 checking -> vendor 2_000 USD #home-office-cost\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("home-office-expenses", "300.00"), ("home-office-deduction", "300.00"), ("net-profit", "4700.00")]);
    // Receipts of 100 and costs of 60 leave room for 40 of the 300.
    let book = book_of(slots, "2025-03-01 checking <- acme 100 USD #design\n2025-03-02 checking -> vendor 60 USD #business-expense\n2025-03-04 checking -> vendor 2_000 USD #home-office-cost\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("business-expenses", "60.00"), ("home-office-deduction", "40.00"), ("net-profit", "none")]);
}

#[test]
fn a_flow_that_needs_a_business_the_owner_has_not_one_of_is_said() {
    let none = inline(&[("book.ax", "base USD\nuse std\nuse us\nuse us/business\nentity me : person\n  filing single\n  lives us\n  checking : deposit\nentity vendor : merchant\n2025-03-01 checking -> vendor 100 USD #business-phone\n")]);
    let outcome = year(&none, "2026-04-16");
    assert!(outcome.diagnostics.iter().any(|d| d.message.contains("the owner owns no business")), "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    let two = build("single", "  phone-use 60%\n", "entity shop : sole-proprietorship\n  owner me\n", "2025-03-01 checking -> vendor 100 USD #business-phone\n2025-03-02 checking -> vendor 100 USD #business-phone for shop\n");
    let outcome = year(&two, "2026-04-16");
    assert!(outcome.diagnostics.iter().any(|d| d.message.contains("more than one business")), "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
}

// ─── Schedule SE ────────────────────────────────────────────────────────────

fn profit_of(amount: &str) -> String {
    format!("2025-03-01 checking <- acme {amount} USD #design\n")
}

#[test]
fn the_self_employment_tax_is_15_point_3_percent_of_92_point_35_percent_of_the_profit_up_to_the_wage_base() {
    let book = book_of("", &profit_of("40_000"));
    let outcome = year(&book, "2026-04-16");
    // 40,000 × 92.35% = 36,940. 12.4% is 4,580.56 and 2.9% 1,071.26: 5,651.82, half 2,825.91.
    figures(&book, &outcome, 2025, &[("se-earnings", "36940.00"), ("se-tax", "5651.82"), ("se-deduction", "2825.91"), ("other-taxes", "5651.82"), ("adjustments", "2825.91")]);
    // 200,000 × 92.35% = 184,700, over the 2025 wage base of 176,100: 12.4% of 176,100 is 21,836.40, 2.9% of 184,700 is
    // 5,356.30: 27,192.70, half 13,596.35.
    let book = book_of("", &profit_of("200_000"));
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("se-tax", "27192.70"), ("se-deduction", "13596.35")]);
}

#[test]
fn wages_use_up_the_wage_base_and_less_than_400_of_earnings_owes_nothing() {
    // 100,000 of pay leaves 76,100 of the base: 12.4% of it is 9,436.40, and 5,356.30 for Medicare: 14,792.70.
    let book = book_of("", &format!("2025-02-01 checking <- boss 100_000 USD #wages\n{}", profit_of("200_000")));
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("payroll-wages", "100000.00"), ("se-tax", "14792.70"), ("se-deduction", "7396.35")]);
    // 433 × 92.35% = 399.87: under 400, no tax. 434 × 92.35% = 400.80: 12.4% is 49.70 and 2.9% is 11.62.
    let book = book_of("", &profit_of("433"));
    assert_eq!(tally(&book, &year(&book, "2026-04-16"), 2025, "se-tax"), "none");
    let book = book_of("", &profit_of("434"));
    figures(&book, &year(&book, "2026-04-16"), 2025, &[("se-earnings", "400.80"), ("se-tax", "61.32"), ("se-deduction", "30.66")]);
}

#[test]
fn the_wage_base_is_that_of_the_year() {
    // 30,000 × 92.35% = 27,705 is under every base: 15.3% of it, 4,238.86.
    let journal = "2024-03-01 checking <- acme 30_000 USD #design\n2025-03-01 checking <- acme 30_000 USD #design\n2026-03-01 checking <- acme 30_000 USD #design\n";
    let book = book_of("", journal);
    let outcome = year(&book, "2027-04-16");
    assert_eq!([2024, 2025, 2026].map(|y| tally(&book, &outcome, y, "se-tax")), ["4238.86"; 3]);
    // 250,000 of profit: 230,875 of earnings. 2024 base 168,600, 2025 176,100, 2026 184,500 (SSA).
    //   2024: 20,906.40 + 6,695.38 = 27,601.78   2025: 21,836.40 + 6,695.38 = 28,531.78   2026: 22,878.00 + 6,695.38 = 29,573.38
    let journal = "2024-03-01 checking <- acme 250_000 USD #design\n2025-03-01 checking <- acme 250_000 USD #design\n2026-03-01 checking <- acme 250_000 USD #design\n";
    let book = book_of("", journal);
    let outcome = year(&book, "2027-04-16");
    assert_eq!([2024, 2025, 2026].map(|y| tally(&book, &outcome, y, "se-tax")), ["27601.78", "28531.78", "29573.38"]);
}

#[test]
fn the_additional_medicare_tax_on_earnings_is_below_the_wages_that_used_up_the_threshold() {
    // 300,000 × 92.35% = 277,050, 77,050 over the 200,000 of a single return: 0.9% is 693.45.
    let book = book_of("", &profit_of("300_000"));
    figures(&book, &year(&book, "2026-04-16"), 2025, &[("additional-medicare-tax", "693.45")]);
    // 150,000 of pay leaves 50,000 of the threshold: 227,050 over it, 2,043.45. The Social Security tax has nothing left.
    let book = book_of("", &format!("2025-02-01 checking <- boss 150_000 USD #wages\n{}", profit_of("300_000")));
    figures(&book, &year(&book, "2026-04-16"), 2025, &[("additional-medicare-tax", "2043.45")]);
    // Joint: 250,000, so 27,050 over, 243.45; separately, 125,000, 152,050 over, 1,368.45.
    let joint = build("joint", "", "", &profit_of("300_000"));
    figures(&joint, &year(&joint, "2026-04-16"), 2025, &[("additional-medicare-tax", "243.45")]);
    let separate = build("separate", "", "", &profit_of("300_000"));
    figures(&separate, &year(&separate, "2026-04-16"), 2025, &[("additional-medicare-tax", "1368.45")]);
    // It is in the tax: 300,000 profit, 29,870.85 of Social Security and Medicare and 693.45 more.
    let book = book_of("", &profit_of("300_000"));
    assert_eq!(tally(&book, &year(&book, "2026-04-16"), 2025, "other-taxes"), "30564.30");
}

#[test]
fn earned_income_is_the_taxable_pay_and_the_earnings_less_the_half_of_the_tax() {
    // 30,000 of pay and 20,000 of profit: 18,470 of earnings, 2,825.91 of tax, 1,412.96 its half (2,825.91 / 2 = 1,412.955,
    // to the even cent): 30,000 + 20,000 - 1,412.96 = 48,587.04.
    let book = book_of("", &format!("2025-02-01 checking <- boss 30_000 USD #wages\n{}", profit_of("20_000")));
    figures(&book, &year(&book, "2026-04-16"), 2025, &[("earned-income", "48587.04")]);
    // A loss lowers the pay it is added to: 30,000 - 2,000.
    let book = book_of("", "2025-02-01 checking <- boss 30_000 USD #wages\n2025-03-01 checking -> vendor 2_000 USD #business-expense\n");
    figures(&book, &year(&book, "2026-04-16"), 2025, &[("earned-income", "28000.00")]);
    // Without the business system, pay alone.
    let plain = inline(&[("book.ax", "base USD\nuse std\nuse us\nentity me : person\n  filing single\n  lives us\n  checking : deposit\nentity boss : employer\n2025-02-01 checking <- boss 30_000 USD #wages\n")]);
    figures(&plain, &year(&plain, "2026-04-16"), 2025, &[("earned-income", "30000.00")]);
}

// ─── The deductions that follow from the earnings ───────────────────────────

#[test]
fn a_sep_ira_deducts_a_fifth_of_the_earnings_after_the_half_of_the_tax_and_no_more() {
    // 60,000 of profit: 8,477.73 of tax, 4,238.86 its half; 20% of 55,761.14 is 11,152.23. Of 12,000 paid in, 847.77 is over.
    let journal = format!("{}2025-04-01 checking -> sep 12_000 USD\n", profit_of("60_000"));
    let book = book_of("", &journal);
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("sep-contributions", "12000.00"), ("sep-deduction", "11152.23"), ("adjustments", "15391.09")]);
    assert_eq!(warnings(&outcome, "SEP-IRA contributions over the limit").len(), 1);
    // Paid in under the limit: all of it is deducted and nothing is said.
    let journal = format!("{}2025-04-01 checking -> sep 11_000 USD\n", profit_of("60_000"));
    let book = book_of("", &journal);
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("sep-deduction", "11000.00"), ("adjustments", "15238.86")]);
    assert!(warnings(&outcome, "SEP-IRA contributions over the limit").is_empty());
}

#[test]
fn a_sep_ira_is_held_to_the_dollar_limit_of_the_year() {
    // 500,000 of profit in 2026: 36,268.75 of tax (184,500 of the base, 12.4% is 22,878.00, and 2.9% of 461,750 is 13,390.75),
    // its half 18,134.38; 20% of 481,865.62 is 96,373.12: over the 72,000 of 2026 (Notice 2025-67). 80,000 paid in, 8,000 over.
    let journal = "2026-03-01 checking <- acme 500_000 USD #design\n2026-04-01 checking -> sep 80_000 USD\n";
    let book = book_of("", journal);
    let outcome = year(&book, "2027-04-16");
    figures(&book, &outcome, 2026, &[("se-tax", "36268.75"), ("se-deduction", "18134.38"), ("sep-deduction", "72000.00")]);
    // The same in 2025 against 70,000, and 2024 against 69,000.
    let journal = "2025-03-01 checking <- acme 500_000 USD #design\n2025-04-01 checking -> sep 80_000 USD\n2024-03-01 checking <- acme 500_000 USD #design\n2024-04-01 checking -> sep 80_000 USD\n";
    let book = book_of("", journal);
    let outcome = year(&book, "2027-04-16");
    assert_eq!([2024, 2025].map(|y| tally(&book, &outcome, y, "sep-deduction")), ["69000.00", "70000.00"]);
}

#[test]
fn the_health_insurance_of_the_self_employed_is_deducted_up_to_what_the_trade_earned() {
    // 3,000 of profit: 2,770.50 of earnings, 423.88 of tax, 211.94 its half: 2,788.06 earned, of 5,000 of premiums.
    let journal = format!("{}2025-04-01 checking -> vendor 5_000 USD #health-premium\n", profit_of("3_000"));
    let book = book_of("", &journal);
    figures(&book, &year(&book, "2026-04-16"), 2025, &[("health-premiums", "5000.00"), ("se-health-deduction", "2788.06"), ("adjustments", "3000.00")]);
    // 60,000 of profit earned enough for 5,000, after the 8,000 paid into a SEP-IRA: 60,000 - 4,238.86 - 8,000 = 47,761.14.
    let journal = format!("{}2025-04-01 checking -> vendor 5_000 USD #health-premium\n2025-04-02 checking -> sep 8_000 USD\n", profit_of("60_000"));
    let book = book_of("", &journal);
    figures(&book, &year(&book, "2026-04-16"), 2025, &[("se-health-deduction", "5000.00"), ("adjustments", "17238.86")]);
}

// ─── The qualified business income deduction ────────────────────────────────

/// The return of one year of a studio that is paid `receipts` and pays `expenses`, `payroll` of it to employees, owning
/// property that cost `property`.
fn qbi(status: &str, slots: &str, day: &str, receipts: &str, other: &str, payroll: &str, property: &str) -> (Book, Outcome) {
    let mut journal = format!("{day} checking <- acme {receipts} USD #design\n");
    if other != "0" {
        journal += &format!("{day} checking -> vendor {other} USD #business-expense\n");
    }
    if payroll != "0" {
        journal += &format!("{day} checking -> boss {payroll} USD #payroll\n");
    }
    let more = if property == "0" { "" } else { "asset rig : equipment\n  owner studio\n" };
    if property != "0" {
        journal += &format!("{day} checking -> vendor {property} USD #purchase of rig\n");
    }
    let book = build(status, slots, more, &journal);
    // The return closes on April 15 of the next year: the book is read to the day after.
    let closes: i32 = day[..4].parse::<i32>().expect("a day begins with its year") + 1;
    let outcome = year(&book, &format!("{closes}-04-16"));
    (book, outcome)
}

#[test]
fn below_the_threshold_the_deduction_is_a_fifth_of_the_income_but_never_over_a_fifth_of_the_taxable_income() {
    // 60,000: 4,238.86 of half tax, 55,761.14 of income, 15,750 of standard deduction, 40,011.14 of taxable income before it.
    // A fifth of the income is 11,152.23; a fifth of the taxable income, 8,002.23, is less.
    let (book, outcome) = qbi("single", "", "2025-03-01", "60_000", "0", "0", "0");
    figures(&book, &outcome, 2025, &[("agi", "55761.14"), ("deductions", "15750.00"), ("qbi-deduction", "8002.23"), ("taxable-income", "32008.91")]);
}

#[test]
fn above_the_range_the_deduction_is_held_to_the_wages_or_the_wages_and_the_property() {
    // 340,000 received, 40,000 paid, 300,000 of profit: 29,870.85 of tax, 14,935.42 its half, 285,064.58 of income and of
    // adjusted gross income; less 15,750, 269,314.58 of taxable income, 72,014.58 over the 197,300 threshold of 2025: over the
    // 50,000 range. A fifth of the income is 57,012.92 and a fifth of the taxable income 53,862.92.
    //   no wages, no property: the limit is nothing, and so is the deduction;
    //   10,000 paid in wages: the greater of 5,000 and 2,500 + 2.5% of nothing is 5,000... but 40,000 paid is 20,000;
    //   10,000 paid and 200,000 of property: 25% of the wages, 2,500, and 2.5% of the property, 5,000: 7,500.
    let (book, outcome) = qbi("single", "", "2025-03-01", "300_000", "0", "0", "0");
    figures(&book, &outcome, 2025, &[("net-profit", "300000.00"), ("agi", "285064.58"), ("qbi-deduction", "none")]);
    let (book, outcome) = qbi("single", "", "2025-03-01", "340_000", "0", "40_000", "0");
    figures(&book, &outcome, 2025, &[("w2-wages", "40000.00"), ("net-profit", "300000.00"), ("qbi-deduction", "20000.00"), ("deductions", "15750.00"), ("taxable-income", "249314.58")]);
    let (book, outcome) = qbi("single", "", "2025-03-01", "310_000", "0", "10_000", "200_000");
    figures(&book, &outcome, 2025, &[("w2-wages", "10000.00"), ("qbi-deduction", "7500.00")]);
}

#[test]
fn in_the_range_the_limit_phases_in_and_a_specified_service_phases_out() {
    // 250,000 of profit: 28,531.78 of tax, 14,265.89 its half; 235,734.11 of income; 219,984.11 of taxable income, 22,684.11
    // over the threshold of 197,300, of a range of 50,000: 45.36822% of the way.
    //   not a specified service, no wages: a fifth of the income, 47,146.82, less all of it by 45.36822%: 25,757.15;
    //   a specified service: 54.63178% of the income, 235,734.11 × 54.63178% × 20% = 25,757.15, less all of it by 45.36822%: 14,071.59.
    let (book, outcome) = qbi("single", "", "2025-03-01", "250_000", "0", "0", "0");
    figures(&book, &outcome, 2025, &[("agi", "235734.11"), ("qbi-deduction", "25757.15")]);
    let (book, outcome) = qbi("single", "  specified-service true\n", "2025-03-01", "250_000", "0", "0", "0");
    figures(&book, &outcome, 2025, &[("qbi-deduction", "14071.59")]);
    // Below the threshold a specified service is nothing special: 225,000 of profit, 195,318.88 of taxable income, under
    // 197,300. A fifth of it, 39,063.78 (it is under a fifth of the income, 42,213.78).
    let (book, outcome) = qbi("single", "  specified-service true\n", "2025-03-01", "225_000", "0", "0", "0");
    figures(&book, &outcome, 2025, &[("qbi-deduction", "39063.78")]);
}

#[test]
fn from_2026_the_range_is_wider_the_threshold_is_that_of_the_year_and_the_least_deduction_is_400() {
    // 250,000 of profit in 2026: 29,573.38 of tax, 14,786.69 its half, 235,213.31 of income; less 16,100, 219,113.31 of taxable
    // income, 17,363.31 over the 201,750 of a range of 75,000: 23.15108% of the way. A specified service counts 76.84892% of
    // its income: 36,151.78 a fifth, less 23.15108% of it.
    let (book, outcome) = qbi("single", "  specified-service true\n", "2026-03-01", "250_000", "0", "0", "0");
    figures(&book, &outcome, 2026, &[("agi", "235213.31"), ("deductions", "16100.00"), ("qbi-deduction", "27782.25")]);
    // Joint, 500,000: 449,665.62 of taxable income, 46,165.62 over 403,500, of a range of 150,000.
    let (book, outcome) = qbi("joint", "  specified-service true\n", "2026-03-01", "500_000", "0", "0", "0");
    figures(&book, &outcome, 2026, &[("qbi-deduction", "46180.20")]);
    // 2,000 of profit has 1,858.70 of income and no taxable income to take a fifth of; the least deduction is 400.
    let (book, outcome) = qbi("single", "", "2026-03-01", "2_000", "0", "0", "0");
    figures(&book, &outcome, 2026, &[("qbi-deduction", "400.00")]);
    // Under 1,000 of income (1,050 of profit is 975.82 after the half of its tax) there is none, and none for an owner who does
    // not work in the business.
    let (book, outcome) = qbi("single", "", "2026-03-01", "1_050", "0", "0", "0");
    assert_eq!(tally(&book, &outcome, 2026, "qbi-deduction"), "none");
    let (book, outcome) = qbi("single", "  materially-participates false\n", "2026-03-01", "2_000", "0", "0", "0");
    assert_eq!(tally(&book, &outcome, 2026, "qbi-deduction"), "none");
    // 2025 had no least deduction.
    let (book, outcome) = qbi("single", "", "2025-03-01", "2_000", "0", "0", "0");
    assert_eq!(tally(&book, &outcome, 2025, "qbi-deduction"), "none");
}

#[test]
fn the_threshold_is_that_of_the_year_and_the_status() {
    // 2024: 191,950 single, 383,900 joint; 2025: 197,300 and 394,600; 2026: 201,750 and 403,500. The same 260,000 of profit
    // has less of a deduction as the threshold rises, for a specified service.
    let got = [2024, 2025, 2026].map(|y| {
        let (book, outcome) = qbi("single", "  specified-service true\n", &format!("{y}-03-01"), "260_000", "0", "0", "0");
        tally(&book, &outcome, y, "qbi-deduction")
    });
    // Worked by the same lines as above, with each year's standard deduction (14,600; 15,750; 16,100), brackets of the tax
    // and wage base, and range (50,000; 50,000; 75,000).
    assert_eq!(got, ["2164.02", "5982.73", "19885.46"]);
}

// ─── Estimated tax ──────────────────────────────────────────────────────────

/// The days the installments of a year were short, in the order they were due.
fn short_in(outcome: &Outcome, year: i32) -> Vec<String> {
    let mut days: Vec<String> = warnings(outcome, "installment short").into_iter().filter(|d| d.message.contains(&format!(" in {year},"))).map(checked_on).collect();
    days.sort();
    days
}

/// A resident under `us` alone, paid `pay` a year, and the extra `journal`.
fn employee(status: &str, journal: &str) -> Book {
    inline(&[("book.ax", &format!("base USD\nuse std\nuse us\nentity me : person\n  born 1988-04-12\n  filing {status}\n  lives us\n  checking : deposit\nentity boss : employer\nopening 2023-12-31\n  checking 5_000_000 USD\n\n{journal}"))])
}

#[test]
fn the_required_payment_is_the_smaller_of_90_percent_of_the_tax_and_100_percent_of_the_year_before() {
    // 2024: 80,000 of pay, 9,441.00 of tax. 2025: 90,000 of pay, 11,249.00. 90% of 2025's is 10,124.10; 100% of 2024's, 9,441.00.
    let book = employee("single", "2024-03-01 checking <- boss 80_000 USD #wages\n2025-03-01 checking <- boss 90_000 USD #wages\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("total-tax", "11249.00"), ("required-payment", "9441.00")]);
    // Nothing is paid: the four installments of 2,360.25 (9,441.00 / 4), cumulative, are all short, on the days they are due:
    // April 15, Monday June 16 (the 15th is a Sunday), September 15, and Thursday January 15.
    assert_eq!(short_in(&outcome, 2025), ["2025-04-15", "2025-06-16", "2025-09-15", "2026-01-15"]);
    let first = warnings(&outcome, "first installment short");
    let of_2025 = first.iter().find(|d| d.message.contains("in 2025,")).expect("2025's first installment is short");
    assert!(of_2025.message.contains("against a minimum of 2_360.25 USD in 2025, short by 2_360.25 USD"), "{}", of_2025.message);
    // 2024 itself has no year before it in the book, so it is held to 90% of its own tax: 8,496.90.
    figures(&book, &outcome, 2024, &[("required-payment", "8496.90")]);
}

#[test]
fn it_is_110_percent_of_the_year_before_when_that_year_had_more_than_150000_of_income() {
    // 2024: 200,000 of pay, 37,538.50 of tax; 110% is 41,292.35. 2025: 400,000, 104,034.75 of income tax and 1,800 of
    // additional Medicare tax (0.9% of the 200,000 over the threshold): 105,834.75, and 90% of it is 95,251.28.
    let book = employee("single", "2024-03-01 checking <- boss 200_000 USD #wages\n2025-03-01 checking <- boss 400_000 USD #wages\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("total-tax", "105834.75"), ("required-payment", "41292.35")]);
    // At 150,000 exactly it is 100%: 135,400 of taxable income, 1,160 + 4,266 + 11,742.50 + 24% of 34,875 (8,370) is 25,538.50.
    let book = employee("single", "2024-03-01 checking <- boss 150_000 USD #wages\n2025-03-01 checking <- boss 400_000 USD #wages\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("required-payment", "25538.50")]);
    // On a separate return the line is 75,000, and 80,000 is over it: 9,441.00 of 2024 becomes 10,385.10, under 90% of 2025's
    // 17,867.00 on 120,000 of pay (1,192.50 + 4,386 + 12,072.50 + 216), which is 16,080.30.
    let book = employee("separate", "2024-03-01 checking <- boss 80_000 USD #wages\n2025-03-01 checking <- boss 120_000 USD #wages\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("total-tax", "17867.00"), ("required-payment", "10385.10")]);
    // And on a single return 80,000 is under the line: 9,441.00.
    let book = employee("single", "2024-03-01 checking <- boss 80_000 USD #wages\n2025-03-01 checking <- boss 120_000 USD #wages\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("required-payment", "9441.00")]);
}

#[test]
fn tax_withheld_that_leaves_under_1000_owes_no_installments_and_a_year_before_without_tax_none() {
    // 11,249.00 of tax with 10,500 withheld: 749 left, under 1,000.
    let book = employee("single", "2025-03-01 checking <- boss 90_000 USD #wages\n2025-12-01 checking -> irs 10_500 USD #federal-tax\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("total-tax", "11249.00"), ("required-payment", "none")]);
    assert!(warnings(&outcome, "installment short").is_empty());
    // Estimated tax paid is not withheld: the same payment as an estimate leaves the whole tax to be paid in installments.
    let book = employee("single", "2025-03-01 checking <- boss 90_000 USD #wages\n2025-12-01 checking -> irs 10_500 USD #estimated-tax\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("estimated-payments", "10500.00"), ("required-payment", "10124.10")]);
    // Paid in December, after three of the four days: January 15 sees it.
    assert_eq!(short_in(&outcome, 2025).len(), 3);
    // A year before that is in the book and owed nothing (14,000 of pay is under the deduction) requires nothing (IRC §6654(e)(2)).
    let book = employee("single", "2024-03-01 checking <- boss 14_000 USD #wages\n2025-03-01 checking <- boss 90_000 USD #wages\n");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("required-payment", "none")]);
}

#[test]
fn an_installment_is_judged_by_what_was_paid_by_its_day_and_a_due_day_on_a_weekend_is_the_next_business_day() {
    // The required 9,441.00: 2,360.25 by April 15, 4,720.50 by June 16, 7,080.75 by September 15, 9,441.00 by January 15.
    // 2,400 paid on April 14 meets the first. 2,400 on June 16, the 15th being a Sunday, makes 4,800, which meets the second;
    // 2,400 on June 17 would not have. The third, 7,080.75, is 7,200 with 2,400 more on September 15; the fourth is met by
    // 2,400 paid `for` 2025 on January 15, 2026, but not by 1,500 more on April 10.
    let pay = "2024-03-01 checking <- boss 80_000 USD #wages\n2025-03-01 checking <- boss 90_000 USD #wages\n";
    let paid = "2025-04-14 checking -> irs 2_400 USD #estimated-tax\n2025-06-16 checking -> irs 2_400 USD #estimated-tax\n2025-09-15 checking -> irs 2_400 USD #estimated-tax\n2026-01-15 checking -> irs 2_400 USD #estimated-tax for 2025\n";
    let book = employee("single", &format!("{pay}{paid}"));
    let outcome = year(&book, "2026-04-16");
    assert!(short_in(&outcome, 2025).is_empty(), "{:?}", short_in(&outcome, 2025));
    let late = paid.replace("2025-06-16 checking -> irs", "2025-06-17 checking -> irs").replace("2026-01-15 checking", "2026-01-16 checking");
    let book = employee("single", &format!("{pay}{late}"));
    let outcome = year(&book, "2026-04-16");
    assert_eq!(short_in(&outcome, 2025), ["2025-06-16", "2026-01-15"], "June 16 saw 2,400 of 4,720.50, and January 15 saw 7,200 of 9,441.00");
}

// ─── The language ───────────────────────────────────────────────────────────

const ROOT: &str = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us\n  checking : deposit\n\nentity acme : employer\n";
const PAY: &str = "2026-02-01 checking <- acme 1_000 USD #wages\n";

fn probe(law: &str, through: &str) -> (Book, Outcome) {
    let book = inline(&[("book.ax", &format!("{ROOT}{law}")), ("journal.ax", PAY)]);
    let outcome = year(&book, through);
    (book, outcome)
}

#[test]
fn business_day_is_the_day_or_the_next_that_is_no_weekend_or_holiday() {
    // June 15, 2025 is a Sunday; April 16, 2022 a Saturday, its Emancipation Day kept on the Friday; July 4, 2026 a Saturday.
    let law = "law probe-law\n  on in\n  when business-day(2025-06-15) == 2025-06-16\n  when business-day(2022-04-15) == 2022-04-18\n  when business-day(2026-07-04) == 2026-07-06\n  when business-day(2026-07-03) == 2026-07-06\n  when business-day(2026-07-06) == 2026-07-06\n  count 1 USD as probe\n";
    let (book, outcome) = probe(law, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "1.00");
}

#[test]
fn a_law_each_year_by_a_day_runs_on_that_day_for_that_year() {
    let law = "law probe-law\n  each year by date(year, 3, 1)\n  count 1 USD as probe\nlaw earlier\n  on in\n  count 1 USD as probe\n";
    // The pay is in 2026, whose March 1 is before the horizon at the end of March and after it on February 15.
    let (book, outcome) = probe(law, "2026-03-31");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "2.00");
    let (book, outcome) = probe(law, "2026-02-15");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "1.00", "the first of March has not come");
}

#[test]
fn a_return_that_uses_the_system_and_has_no_business_is_asked_nothing_of_one() {
    // A state reads `net-profit`, so a book uses `us/business` with no business in it: the home office has nothing to be
    // the office of, and its law asks nothing (`known(business)`), where it used to fault on every such return.
    let book = inline(&[("book.ax", "base USD\nuse std\nuse us\nuse us/business\n\nentity me : person\n  born 1980-01-01\n  lives us\n  checking : deposit\nentity acme : employer\n2025-03-01 checking <- acme 50_000 USD #wages\n")]);
    let outcome = year(&book, "2026-04-16");
    let said: Vec<&str> = warnings(&outcome, "business").iter().map(|d| d.message.as_str()).collect();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(tally(&book, &outcome, 2025, "home-office-deduction"), "none");
}
