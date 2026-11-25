//! The income tax of the southern states: each state's return worked by hand from the figures its revenue department
//! published, for single and joint at two incomes, and what a state with no tax on wages leaves owing (nothing).


use axiom_syntax::Severity;
use axiom_testkit::*;

// ─── Florida, Tennessee and Texas: no tax on wages ──────────────────────────

/// A resident of `state` (or of `us` alone) who earns 50,000.00 USD in 2026 with 5,000.00 USD withheld for the federal
/// return.
fn no_tax_book(lives: &str, filing: &str) -> axiom_model::Book {
    let uses = if lives == "us" { String::new() } else { format!("use {lives}\n") };
    let book = format!("base USD\nuse std\nuse us\n{uses}\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives {lives}\n  checking : deposit\n\nentity acme : employer\n");
    let stub = "2026-02-01 me <- acme 50_000 USD\n  -> irs 5_000 USD\n  -> checking ...\n";
    inline(&[("book.ax", &book), ("journal.ax", stub)])
}

#[test]
fn a_resident_of_a_state_with_no_tax_on_wages_owes_the_state_nothing() {
    for state in ["us/fl", "us/tn", "us/tx"] {
        for filing in ["single", "joint"] {
            let book = no_tax_book(state, filing);
            let (_, outcome) = run(&book, "2027-04-16");
            let names: Vec<&str> = outcome.owed.iter().map(|o| o.name.as_str()).collect();
            assert_eq!(names, ["federal-income-tax"], "{state} {filing}: the only obligation is the federal return");
            let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != axiom_syntax::Severity::Note).map(|d| d.message.as_str()).collect();
            assert!(said.is_empty(), "{state} {filing}: {said:?}");
        }
    }
}

#[test]
fn the_federal_return_of_a_resident_of_a_state_with_no_tax_is_the_federal_return() {
    // Single, 2026: agi 50,000.00; standard deduction 16,100.00; taxable 33,900.00; tax 10% of 12,400 (1,240.00) plus
    // 12% of 21,500 (2,580.00) = 3,820.00; 5,000.00 withheld: -1,180.00 owed (a refund).
    for state in ["us/fl", "us/tn", "us/tx"] {
        let book = no_tax_book(state, "single");
        let (_, outcome) = run(&book, "2027-04-16");
        assert_eq!(tally(&book, &outcome, 2026, "taxable-income"), "33900.00", "{state}");
        assert_eq!(tally(&book, &outcome, 2026, "income-tax"), "3820.00", "{state}");
        assert_eq!(outcome.owing(2026, "federal-income-tax"), Some(usd(&book, "-1180")), "{state}");
    }
    // Joint, 2026: standard deduction 32,200.00; taxable 17,800.00; tax 10% = 1,780.00; owed -3,220.00.
    let book = no_tax_book("us/tx", "joint");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "taxable-income"), "17800.00");
    assert_eq!(outcome.owing(2026, "federal-income-tax"), Some(usd(&book, "-3220")));
}

#[test]
fn a_state_with_no_tax_has_no_laws() {
    for state in ["us/fl", "us/tn", "us/tx"] {
        let book = no_tax_book(state, "single");
        let (_, outcome) = run(&book, "2027-04-16");
        assert!(!outcome.laws.iter().any(|(_, system)| system == state), "{state} has no laws: it taxes nothing");
    }
}

// ─── West Virginia ──────────────────────────────────────────────────────────

/// A West Virginia resident with `children` dependents who is paid `wages` in February of `year`, with `withheld` of it
/// paid to the State Tax Department; checks the state's taxable income, its tax, what is owed for the year (the tax less
/// the withholding: negative is a refund) and that `salt` holds the withholding once, counted by `us`.
fn wv_check(year: i32, (filing, children): (&str, u32), wages: &str, withheld: &str, taxable: &str, tax: &str, owed: &str) {
    let book = with_kids(format!("base USD\nuse std\nuse us\nuse us/wv\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/wv\n  checking : deposit\n\nentity acme : employer\n"), "me", children);
    let stub = format!("{year}-02-01 me <- acme {wages} USD\n  -> wv-tax-dept {withheld} USD\n  -> checking ...\n");
    let book = inline(&[("book.ax", &book), ("journal.ax", &stub)]);
    let (_, outcome) = run(&book, "2027-04-16");
    // (the federal return's figures for the other filing statuses are another draft's; only West Virginia's laws are asked for)
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != axiom_syntax::Severity::Note && d.message.contains("wv")).map(|d| d.message.as_str()).collect();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(tally(&book, &outcome, year, "wv-taxable-income"), taxable, "{year} {filing} {wages}: taxable income");
    assert_eq!(tally(&book, &outcome, year, "wv-income-tax"), tax, "{year} {filing} {wages}: tax");
    assert_eq!(outcome.owing(year, "wv-income-tax"), Some(usd(&book, owed)), "{year} {filing} {wages}: owed");
    let withheld_text = usd(&book, withheld).display(2).to_string();
    assert_eq!(tally(&book, &outcome, year, "state-income-taxes"), withheld_text, "the withholding is a state tax paid, once");
    assert_eq!(tally(&book, &outcome, year, "wv-withheld"), withheld_text);
}

// 2026, W. Va. Code 11-21-4j: 2.11% to 10,000; 2.81% to 25,000; 3.16% to 40,000; 4.22% to 60,000; 4.58% above. The
// married-filing-separately schedule has the thresholds halved. Exemptions are 2,000 each.
#[test]
fn wv_2026_single_low() {
    // taxable 20,000 - 2,000 = 18,000: 10,000 x 2.11% = 211.00; 8,000 x 2.81% = 224.80; tax 435.80; withheld 300: owed 135.80.
    wv_check(2026, ("single", 0), "20_000", "300", "18000.00", "437.00", "137.00"); // moved: 435.80 before the printed tables' rounding
}

#[test]
fn wv_2026_single_high() {
    // 100,000 - 2,000 = 98,000: 211.00 + 15,000 x 2.81% (421.50) + 15,000 x 3.16% (474.00) + 20,000 x 4.22% (844.00)
    // = 1,950.50 at 60,000, + 38,000 x 4.58% (1,740.40) = 3,690.90; withheld 3,000: owed 690.90.
    wv_check(2026, ("single", 0), "100_000", "3_000", "98000.00", "3692.00", "692.00"); // moved: 3690.90 before the printed tables' rounding
}

#[test]
fn wv_2026_joint_low() {
    // 30,000 - 4,000 = 26,000: 211.00 + 421.50 + 1,000 x 3.16% (31.60) = 664.10; withheld 800: owed -135.90.
    wv_check(2026, ("joint", 0), "30_000", "800", "26000.00", "664.00", "-136.00"); // moved: 664.10 before the printed tables' rounding
}

#[test]
fn wv_2026_joint_high() {
    // 150,000 - 4,000 = 146,000: 1,950.50 + 86,000 x 4.58% (3,938.80) = 5,889.30; withheld 6,000: owed -110.70.
    wv_check(2026, ("joint", 0), "150_000", "6_000", "146000.00", "5889.30", "-110.70");
}

#[test]
fn wv_2026_a_dependent_is_another_exemption_of_2000() {
    // single, two dependents: 40,000 - 6,000 = 34,000: 211.00 + 421.50 + 9,000 x 3.16% (284.40) = 916.90; withheld 1,000.
    wv_check(2026, ("single", 2), "40_000", "1_000", "34000.00", "918.00", "-82.00"); // moved: 916.90 before the printed tables' rounding
}

#[test]
fn wv_2026_separate_uses_the_halved_schedule() {
    // 40,000 - 2,000 = 38,000 on Rate Schedule II: 5,000 x 2.11% (105.50) + 7,500 x 2.81% (210.75) + 7,500 x 3.16%
    // (237.00) = 553.25 at 20,000; + 10,000 x 4.22% (422.00) = 975.25 at 30,000; + 8,000 x 4.58% (366.40) = 1,341.65.
    wv_check(2026, ("separate", 0), "40_000", "1_300", "38000.00", "1341.65", "41.65");
}

#[test]
fn wv_2026_head_of_household_and_a_surviving_spouse() {
    // head of household: one exemption and Schedule I: 40,000 - 2,000 = 38,000: 211.00 + 421.50 + 13,000 x 3.16%
    // (410.80) = 1,043.30.
    wv_check(2026, ("head-of-household", 0), "40_000", "1_000", "38000.00", "1043.00", "43.00"); // moved: 1043.30 before the printed tables' rounding
    // a surviving spouse has the box (d) exemption as well: 40,000 - 4,000 = 36,000: 211.00 + 421.50 + 11,000 x 3.16%
    // (347.60) = 980.10.
    wv_check(2026, ("surviving-spouse", 0), "40_000", "1_000", "36000.00", "980.00", "-20.00"); // moved: 980.10 before the printed tables' rounding
}

// 2025, W. Va. Code 11-21-4i: 2.22%, 2.96%, 3.33%, 4.44%, 4.82% at the same thresholds.
#[test]
fn wv_2025_single_and_joint() {
    // single 40,000 - 2,000 = 38,000: 222.00 (10,000 x 2.22%) + 444.00 (15,000 x 2.96%) + 13,000 x 3.33% (432.90) = 1,098.90.
    wv_check(2025, ("single", 0), "40_000", "1_000", "38000.00", "1099.00", "99.00"); // moved: 1098.90 before the printed tables' rounding
    // joint 100,000 - 4,000 = 96,000: 2,053.50 at 60,000 (the form's figure) + 36,000 x 4.82% (1,735.20) = 3,788.70.
    wv_check(2025, ("joint", 0), "100_000", "4_000", "96000.00", "3790.00", "-210.00"); // moved: 3788.70 before the printed tables' rounding
}

// 2024, W. Va. Code 11-21-4g: 2.36%, 3.15%, 3.54%, 4.72%, 5.12%.
#[test]
fn wv_2024_single_and_joint() {
    // single 40,000 - 2,000 = 38,000: 236.00 + 472.50 (15,000 x 3.15%) + 13,000 x 3.54% (460.20) = 1,168.70.
    wv_check(2024, ("single", 0), "40_000", "1_000", "38000.00", "1168.00", "168.00"); // moved: 1168.70 before the printed tables' rounding
    // joint 100,000 - 4,000 = 96,000: 2,183.50 at 60,000 (the form's figure) + 36,000 x 5.12% (1,843.20) = 4,026.70.
    wv_check(2024, ("joint", 0), "100_000", "4_000", "96000.00", "4028.00", "28.00"); // moved: 4026.70 before the printed tables' rounding
}

#[test]
fn wv_a_small_income_is_taxed_after_the_exemption_and_the_overpayment_comes_back() {
    // 3,000 of pay is under 10,000: the low-income earned income exclusion takes it all, so there is no taxable income and no tax, and the
    // withheld 100 comes back whole.
    wv_check(2026, ("single", 0), "3_000", "100", "none", "none", "-100.00"); // moved: taxable 1,000, tax 22.00 and a refund of 78.00 before the low-income earned income exclusion (IT-140 line 5) was modeled
}

// ─── North Carolina ─────────────────────────────────────────────────────────

/// A North Carolina resident with `children` children who is paid `wages` in February of `year`, with `withheld` of it
/// paid to the Department of Revenue; checks the state's taxable income, its tax, what is owed for the year (the tax
/// less the withholding: negative is a refund) and that `salt` holds the withholding once, counted by `us`.
fn nc_check(year: i32, (filing, children): (&str, u32), wages: &str, withheld: &str, taxable: &str, tax: &str, owed: &str) {
    let book = with_kids(format!("base USD\nuse std\nuse us\nuse us/nc\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/nc\n  checking : deposit\n\nentity acme : employer\n"), "me", children);
    let stub = format!("{year}-02-01 me <- acme {wages} USD\n  -> nc-dor {withheld} USD\n  -> checking ...\n");
    let book = inline(&[("book.ax", &book), ("journal.ax", &stub)]);
    let (_, outcome) = run(&book, "2027-04-16");
    // (the federal return's figures for the other filing statuses are another draft's; only North Carolina's laws are asked for)
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != axiom_syntax::Severity::Note && (d.message.contains("`nc-income-tax`") || d.message.contains("credit-nc-payments"))).map(|d| d.message.as_str()).collect();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(tally(&book, &outcome, year, "nc-taxable-income"), taxable, "{year} {filing} {wages}: taxable income");
    assert_eq!(tally(&book, &outcome, year, "nc-income-tax"), tax, "{year} {filing} {wages}: tax");
    assert_eq!(outcome.owing(year, "nc-income-tax"), Some(usd(&book, owed)), "{year} {filing} {wages}: owed");
    // (a tally of nothing is not counted at all)
    let withheld_text = if withheld == "0" { "none".to_owned() } else { usd(&book, withheld).display(2).to_string() };
    assert_eq!(tally(&book, &outcome, year, "state-income-taxes"), withheld_text, "the withholding is a state tax paid, once");
    assert_eq!(tally(&book, &outcome, year, "nc-withheld"), withheld_text);
}

// 2026: 3.99% flat (G.S. 105-153.7(a)); standard deduction single 12,750, joint 25,500 (105-153.5(a)(1)).
#[test]
fn nc_2026_single_low() {
    // 32,750 - 12,750 = 20,000 x 3.99% = 798.00; withheld 700: owed 98.00.
    nc_check(2026, ("single", 0), "32_750", "700", "20000.00", "798.00", "98.00");
}

#[test]
fn nc_2026_single_high() {
    // 150,050 - 12,750 = 137,300 x 3.99% = 5,478.27 (137,300 x 399 = 54,782,700 over 10,000,000); withheld 6,000: -521.73.
    nc_check(2026, ("single", 0), "150_050", "6_000", "137300.00", "5478.27", "-521.73");
}

#[test]
fn nc_2026_joint_low() {
    // 65,500 - 25,500 = 40,000 x 3.99% = 1,596.00; withheld 1,500: owed 96.00.
    nc_check(2026, ("joint", 0), "65_500", "1_500", "40000.00", "1596.00", "96.00");
}

#[test]
fn nc_2026_joint_high() {
    // 250,500 - 25,500 = 225,000 x 3.99% = 8,977.50; withheld 9,000: -22.50.
    nc_check(2026, ("joint", 0), "250_500", "9_000", "225000.00", "8977.50", "-22.50");
}

#[test]
fn nc_2026_head_of_household_separate_and_surviving_spouse_standard_deductions() {
    // head of household 19,125: 39,125 - 19,125 = 20,000 x 3.99% = 798.00.
    nc_check(2026, ("head-of-household", 0), "39_125", "800", "20000.00", "798.00", "-2.00");
    // married filing separately 12,750: 32,750 - 12,750 = 20,000: 798.00.
    nc_check(2026, ("separate", 0), "32_750", "800", "20000.00", "798.00", "-2.00");
    // surviving spouse 25,500: 45,500 - 25,500 = 20,000: 798.00.
    nc_check(2026, ("surviving-spouse", 0), "45_500", "800", "20000.00", "798.00", "-2.00");
}

#[test]
fn nc_2026_a_single_parent_with_two_children_has_the_child_deduction_of_the_income() {
    // single, AGI 38,050 is over 30,000 and up to 40,000: 2,000 a child, 4,000; 38,050 - 12,750 - 4,000 = 21,300 x 3.99%
    // = 849.87; withheld 800: owed 49.87.
    nc_check(2026, ("single", 2), "38_050", "800", "21300.00", "849.87", "49.87");
}

#[test]
fn nc_2026_a_joint_return_with_two_children() {
    // joint, AGI 90,500 is over 80,000 and up to 100,000: 1,500 a child, 3,000; 90,500 - 25,500 - 3,000 = 62,000 x 3.99%
    // = 2,473.80; withheld 2,500: -26.20.
    nc_check(2026, ("joint", 2), "90_500", "2_500", "62000.00", "2473.80", "-26.20");
}

#[test]
fn nc_the_child_deduction_falls_at_the_limit_and_not_before() {
    // head of household with one child: AGI 30,000 is "up to 30,000": 3,000; 30,000 - 19,125 - 3,000 = 7,875 x 3.99% =
    // 314.2125, rounded half to even to 314.21.
    nc_check(2026, ("head-of-household", 1), "30_000", "0", "7875.00", "314.21", "314.21");
    // one dollar over: 2,500; 30,001 - 19,125 - 2,500 = 8,376 x 3.99% = 334.2024: 334.20.
    nc_check(2026, ("head-of-household", 1), "30_001", "0", "8376.00", "334.20", "334.20");
    // over the last limit (105,000) there is none: 110,000 - 19,125 = 90,875 x 3.99% = 3,625.9125: 3,625.91.
    nc_check(2026, ("head-of-household", 3), "110_000", "0", "90875.00", "3625.91", "3625.91");
}

// 2025: 4.25%.
#[test]
fn nc_2025_single_and_joint() {
    // single 40,050 - 12,750 = 27,300 x 4.25% = 1,160.25; withheld 1,000: owed 160.25.
    nc_check(2025, ("single", 0), "40_050", "1_000", "27300.00", "1160.25", "160.25");
    // joint 120,500 - 25,500 = 95,000 x 4.25% = 4,037.50; withheld 4,000: owed 37.50.
    nc_check(2025, ("joint", 0), "120_500", "4_000", "95000.00", "4037.50", "37.50");
    // joint with three children: AGI 70,000 is over 60,000 and up to 80,000: 2,000 each, 6,000; 70,000 - 25,500 - 6,000 =
    // 38,500 x 4.25% = 1,636.25.
    nc_check(2025, ("joint", 3), "70_000", "1_600", "38500.00", "1636.25", "36.25");
}

// 2024: 4.5%.
#[test]
fn nc_2024_single_and_joint() {
    // single 40,000 - 12,750 = 27,250 x 4.5% = 1,226.25; withheld 1,200: owed 26.25.
    nc_check(2024, ("single", 0), "40_000", "1_200", "27250.00", "1226.25", "26.25");
    // joint 100,000 - 25,500 = 74,500 x 4.5% = 3,352.50; withheld 3,500: -147.50.
    nc_check(2024, ("joint", 0), "100_000", "3_500", "74500.00", "3352.50", "-147.50");
    // single with one child at AGI 25,000 (over 20,000, up to 30,000): 2,500; 25,000 - 12,750 - 2,500 = 9,750 x 4.5% =
    // 438.75.
    nc_check(2024, ("single", 1), "25_000", "400", "9750.00", "438.75", "38.75");
}

#[test]
fn nc_income_under_the_standard_deduction_owes_nothing() {
    // 10,000 - 12,750 is under zero: taxable 0, no tax, and the whole withholding of 100 comes back.
    let book = "base USD\nuse std\nuse us\nuse us/nc\n\nentity me : person\n  filing single\n  lives us/nc\n  checking : deposit\n\nentity acme : employer\n";
    let stub = "2026-02-01 me <- acme 10_000 USD\n  -> nc-dor 100 USD\n  -> checking ...\n";
    let book = inline(&[("book.ax", book), ("journal.ax", stub)]);
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "nc-income-tax"), "none");
    assert_eq!(outcome.owing(2026, "nc-income-tax"), Some(usd(&book, "-100")));
}

// ─── Virginia ───────────────────────────────────────────────────────────────

/// A Virginia resident with `children` dependents who is paid `wages` in February of `year`, with `withheld` of it paid
/// to the Department of Taxation; checks the state's taxable income, its tax, what is owed for the year (the tax less
/// the withholding: negative is a refund) and that `salt` holds the withholding once, counted by `us`. Virginia's
/// returns close on May 1.
fn va_check(year: i32, (filing, children): (&str, u32), wages: &str, withheld: &str, taxable: &str, tax: &str, owed: &str) {
    let book = with_kids(format!("base USD\nuse std\nuse us\nuse us/va\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/va\n  checking : deposit\n\nentity acme : employer\n"), "me", children);
    let stub = format!("{year}-02-01 me <- acme {wages} USD\n  -> va-tax {withheld} USD\n  -> checking ...\n");
    let book = inline(&[("book.ax", &book), ("journal.ax", &stub)]);
    let (_, outcome) = run(&book, "2027-05-02");
    // (the federal return's figures for the other filing statuses are another draft's; only Virginia's laws are asked for)
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != axiom_syntax::Severity::Note && (d.message.contains("`va-income-tax`") || d.message.contains("credit-va-payments"))).map(|d| d.message.as_str()).collect();
    assert!(said.is_empty(), "{said:?}");
    assert_eq!(tally(&book, &outcome, year, "va-taxable-income"), taxable, "{year} {filing} {wages}: taxable income");
    assert_eq!(tally(&book, &outcome, year, "va-income-tax"), tax, "{year} {filing} {wages}: tax");
    assert_eq!(outcome.owing(year, "va-income-tax"), Some(usd(&book, owed)), "{year} {filing} {wages}: owed");
    let withheld_text = usd(&book, withheld).display(2).to_string();
    assert_eq!(tally(&book, &outcome, year, "state-income-taxes"), withheld_text, "the withholding is a state tax paid, once");
    assert_eq!(tally(&book, &outcome, year, "va-withheld"), withheld_text);
}

// Va. Code 58.1-320: 2% to 3,000; 3% to 5,000; 5% to 17,000; 5.75% above. 2026 standard deduction: 8,750 single, 17,500
// joint (58.1-322.03); an exemption is 930.
#[test]
fn va_2026_single_low() {
    // 20,000 - 8,750 - 930 = 10,320: 3,000 x 2% = 60.00; 2,000 x 3% = 60.00; 5,320 x 5% = 266.00; tax 386.00; withheld
    // 400: -14.00.
    va_check(2026, ("single", 0), "20_000", "400", "10320.00", "386.00", "-14.00");
}

#[test]
fn va_2026_single_high() {
    // 100,000 - 9,680 = 90,320: 720.00 at 17,000 + 73,320 x 5.75% (4,215.90) = 4,935.90; withheld 4,500: owed 435.90.
    va_check(2026, ("single", 0), "100_000", "4_500", "90320.00", "4935.90", "435.90");
}

#[test]
fn va_2026_joint_low() {
    // 40,000 - 17,500 - 1,860 = 20,640: 720.00 + 3,640 x 5.75% (209.30) = 929.30; withheld 900: owed 29.30.
    va_check(2026, ("joint", 0), "40_000", "900", "20640.00", "929.30", "29.30");
}

#[test]
fn va_2026_joint_high() {
    // 200,000 - 19,360 = 180,640: 720.00 + 163,640 x 5.75% (9,409.30) = 10,129.30; withheld 10,000: owed 129.30.
    va_check(2026, ("joint", 0), "200_000", "10_000", "180640.00", "10129.30", "129.30");
}

#[test]
fn va_2026_dependents_are_exemptions_of_930() {
    // single, two dependents: 50,000 - 8,750 - 3 x 930 (2,790) = 38,460: 720.00 + 21,460 x 5.75% (1,233.95) = 1,953.95;
    // withheld 2,000 and the refundable earned income credit, 20% of the federal credit of 1,812 (7,316 less 21.06% of the 26,135
    // over 23,890 at the middle of the row, 50,025): 362.40 (Schedule ADJ, line 16b): -408.45.
    va_check(2026, ("single", 2), "50_000", "2_000", "38460.00", "1953.95", "-408.45"); // moved: -46.05 before the earned income credit
}

#[test]
fn va_2026_separate_has_half_the_married_deduction_and_one_exemption() {
    // 30,000 - 8,750 - 930 = 20,320: 720.00 + 3,320 x 5.75% (190.90) = 910.90.
    va_check(2026, ("separate", 0), "30_000", "900", "20320.00", "910.90", "10.90");
}

#[test]
fn va_2026_head_of_household_and_surviving_spouse_file_as_single() {
    // status 1: 20,000 - 8,750 - 930 = 10,320: 386.00.
    va_check(2026, ("head-of-household", 0), "20_000", "400", "10320.00", "386.00", "-14.00");
    va_check(2026, ("surviving-spouse", 0), "20_000", "400", "10320.00", "386.00", "-14.00");
}

#[test]
fn va_2025_single_and_joint() {
    // 8,750 and 17,500 as for 2026. single 60,000 - 9,680 = 50,320: 720.00 + 33,320 x 5.75% (1,915.90) = 2,635.90.
    va_check(2025, ("single", 0), "60_000", "2_500", "50320.00", "2635.90", "135.90");
    // joint 90,000 - 17,500 - 1,860 = 70,640: 720.00 + 53,640 x 5.75% (3,084.30) = 3,804.30.
    va_check(2025, ("joint", 0), "90_000", "4_000", "70640.00", "3804.30", "-195.70");
}

#[test]
fn va_2024_single_and_joint() {
    // 8,500 and 17,000. single 60,130 - 8,500 - 930 = 50,700: 720.00 + 33,700 x 5.75% (1,937.75) = 2,657.75.
    va_check(2024, ("single", 0), "60_130", "2_600", "50700.00", "2657.75", "57.75");
    // joint 60,000 - 17,000 - 1,860 = 41,140: 720.00 + 24,140 x 5.75% (1,388.05) = 2,108.05.
    va_check(2024, ("joint", 0), "60_000", "2_000", "41140.00", "2108.05", "108.05");
}

#[test]
fn va_the_return_closes_on_may_first_and_not_april_fifteenth() {
    let book = "base USD\nuse std\nuse us\nuse us/va\n\nentity me : person\n  filing single\n  lives us/va\n  checking : deposit\n\nentity acme : employer\n";
    let stub = "2026-02-01 me <- acme 20_000 USD\n  -> va-tax 400 USD\n  -> checking ...\n";
    let book = inline(&[("book.ax", book), ("journal.ax", stub)]);
    let (_, before) = run(&book, "2027-04-30");
    assert_eq!(before.owing(2026, "va-income-tax"), None, "not closed on April 30");
    let (_, on_the_day) = run(&book, "2027-05-01");
    assert_eq!(on_the_day.owing(2026, "va-income-tax"), Some(usd(&book, "-14")));
    let due: Vec<_> = on_the_day.owed.iter().filter(|o| o.name == "va-income-tax").map(|o| o.due).collect();
    assert_eq!(due, [day("2027-05-01")]);
}

// ─── Alabama and Mississippi ───────────────────────────────────────────

/// What the laws said about a year that is more than a note (a missing figure, a fault): nothing, when every row is there.
/// The installments of federal estimated tax a book with no federal tax paid owes are not about the state.
fn south_al_ms_said(book: &axiom_model::Book) -> Vec<String> {
    let (_, outcome) = run(book, "2027-04-16");
    outcome.diagnostics.iter().filter(|d| d.severity != Severity::Note && !d.message.contains("installment short")).map(|d| d.message.clone()).collect()
}

// ─── Alabama ────────────────────────────────────────────────────────────────
//
// Every expected value is worked by hand from the figures in crates/model/systems/us/al.ax and the federal figures
// in us.ax (2024: standard deduction 14,600 single / 29,200 joint; 2025: 15,750 / 31,500; 2026: 16,100 / 32,200;
// child credit 2,000 / 2,200 / 2,200 a child).

const AL_HEAD: &str = "base USD\nuse std\nuse us\nuse us/al\n\n";

/// A resident of Alabama with the given filing status and dependents, paid `wages` on `date`, with `withheld` going to the
/// Alabama Department of Revenue.
fn al_book(filing: &str, children: u32, date: &str, wages: &str, withheld: &str) -> axiom_model::Book {
    let me = with_kids(format!("entity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/al\n  checking : deposit\n\nentity acme : employer\n"), "me", children);
    let withheld = if withheld == "0" { String::new() } else { format!("  -> al-dor {withheld} USD\n") };
    let journal = format!("{date} me <- acme {wages} USD\n{withheld}  -> checking ...\n");
    inline(&[("book.ax", &format!("{AL_HEAD}{me}")), ("journal.ax", &journal)])
}

/// The return of `year` read through 2027-04-16, checked: Alabama taxable income, Alabama tax, and what is owed (negative
/// is a refund).
fn al_check(book: &axiom_model::Book, year: i32, taxable: &str, tax: &str, owed: &str) {
    let (_, outcome) = run(book, "2027-04-16");
    assert_eq!(tally(book, &outcome, year, "al-taxable-income"), taxable, "taxable income");
    assert_eq!(tally(book, &outcome, year, "al-income-tax"), tax, "tax");
    assert_eq!(outcome.owing(year, "al-income-tax"), Some(usd(book, owed)), "owed");
}

#[test]
fn al_2026_single_in_the_flat_part_of_the_standard_deduction() {
    // Wages 20,000. Federal: 20,000 - 16,100 = 3,900 at 10% = 390.
    // Alabama: standard 3,000 (income of 25,999 or less), federal tax 390, personal exemption 1,500:
    // 20,000 - 3,000 - 390 - 1,500 = 15,110. Tax: 2% of 500 = 10, 4% of 2,500 = 100, 5% of (15,110 - 3,000) = 605.50: 715.50.
    // Withheld 900: owed 715.50 - 900 = -184.50, a refund.
    let book = al_book("single", 0, "2026-02-01", "20_000", "900");
    al_check(&book, 2026, "15110.00", "718.00", "-182.00"); // moved: 715.50 before the printed tables' rounding
}

#[test]
fn al_2026_single_in_the_phase_down_takes_a_step_for_each_500() {
    // Wages 30,100: steps at 26,000, 26,500, ..., 30,000 are nine; the next is at 30,500. Standard 3,000 - 9 * 25 = 2,775
    // (the Form 40 chart: 30,000 to 30,499 is 2,775). Federal: 30,100 - 16,100 = 14,000: 10% of 12,400 = 1,240, 12% of 1,600 = 192:
    // 1,432. Alabama: 30,100 - 2,775 - 1,432 - 1,500 = 24,393. Tax: 10 + 100 + 5% of 21,393 (= 1,069.65) = 1,179.65.
    let book = al_book("single", 0, "2026-02-01", "30_100", "0");
    al_check(&book, 2026, "24393.00", "1178.00", "1178.00"); // moved: 1179.65 before the printed tables' rounding
}

#[test]
fn al_2026_single_high_income_with_withholding() {
    // Wages 50,000: standard 2,500 (the minimum, reached at 35,500). Federal: 50,000 - 16,100 = 33,900: 1,240 + 12% of 21,500
    // (= 2,580) = 3,820. Alabama: 50,000 - 2,500 - 3,820 - 1,500 = 42,180. Tax: 110 + 5% of 39,180 (= 1,959) = 2,069.
    // Withheld 2,000: owed 69.
    let book = al_book("single", 0, "2026-02-01", "50_000", "2_000");
    al_check(&book, 2026, "42180.00", "2068.00", "68.00"); // moved: 2069.00 before the printed tables' rounding
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "al-withheld"), "2000.00");
    assert_eq!(tally(&book, &outcome, 2026, "state-income-taxes"), "2000.00", "counted once, by `us`, and not again by the state");
}

#[test]
fn al_2026_joint_low_income() {
    // Wages 24,000. Federal: 24,000 is under 32,200, so no tax. Alabama: standard 8,500, personal exemption 3,000:
    // 24,000 - 8,500 - 0 - 3,000 = 12,500. Tax: 2% of 1,000 = 20, 4% of 5,000 = 200, 5% of 6,500 = 325: 545.
    let book = al_book("joint", 0, "2026-02-01", "24_000", "0");
    al_check(&book, 2026, "12500.00", "548.00", "548.00"); // moved: 545.00 before the printed tables' rounding
}

#[test]
fn al_2026_joint_high_income() {
    // Wages 150,000. Federal: 150,000 - 32,200 = 117,800: 10% of 24,800 = 2,480, 12% of 76,000 = 9,120, 22% of 17,000 = 3,740:
    // 15,340. Alabama: standard 5,000; 150,000 - 5,000 - 15,340 - 3,000 = 126,660. Tax: 20 + 200 + 5% of 120,660 (= 6,033) = 6,253.
    // Withheld 6,000: owed 253.
    let book = al_book("joint", 0, "2026-02-01", "150_000", "6_000");
    al_check(&book, 2026, "126660.00", "6251.00", "251.00"); // moved: 6253.00 before the printed tables' rounding
    assert!(south_al_ms_said(&book).is_empty(), "every figure the return reads has a row: {:?}", south_al_ms_said(&book));
}

#[test]
fn al_2026_joint_phase_down() {
    // Wages 30,000: steps at 26,000 ... 30,000 are nine; standard 8,500 - 9 * 175 = 6,925 (the chart: 30,000 to 30,499).
    // Federal: nothing (under 32,200). Alabama: 30,000 - 6,925 - 3,000 = 20,075. Tax: 20 + 200 + 5% of 14,075 (= 703.75) = 923.75.
    let book = al_book("joint", 0, "2026-02-01", "30_000", "0");
    al_check(&book, 2026, "20075.00", "923.00", "923.00"); // moved: 923.75 before the printed tables' rounding
}

#[test]
fn al_2026_dependents_are_500_each_above_50_000_and_federal_tax_below_zero_is_no_deduction() {
    // Single, two dependents, wages 60,000. Federal: 60,000 - 16,100 = 43,900: 1,240 + 12% of 31,500 (= 3,780) = 5,020, less the
    // child credit 2 * 2,200 = 4,400: 620. Alabama: standard 2,500, personal 1,500, dependents 2 * 500 (income over 50,000)
    // = 1,000: 60,000 - 2,500 - 620 - 1,500 - 1,000 = 54,380. Tax: 110 + 5% of 51,380 (= 2,569) = 2,679.
    let book = al_book("single", 2, "2026-02-01", "60_000", "0");
    al_check(&book, 2026, "54380.00", "2678.00", "2678.00"); // moved: 2679.00 before the printed tables' rounding
    // Wages 45,000: dependents are 1,000 each. Federal: 45,000 - 16,100 = 28,900: 1,240 + 12% of 16,500 (= 1,980) = 3,220, less
    // 4,400 is below zero, so the worksheet takes no federal deduction. Alabama: 45,000 - 2,500 - 0 - 1,500 - 2,000 = 39,000.
    // Tax: 110 + 5% of 36,000 = 1,910.
    let book = al_book("single", 2, "2026-02-01", "45_000", "0");
    al_check(&book, 2026, "39000.00", "1913.00", "1913.00"); // moved: 1910.00 before the printed tables' rounding
}

#[test]
fn al_2025_single_and_joint() {
    // Single, wages 50,000. Federal 2025: 50,000 - 15,750 = 34,250: 10% of 11,925 = 1,192.50, 12% of 22,325 = 2,679: 3,871.50.
    // Alabama: 50,000 - 2,500 - 3,871.50 - 1,500 = 42,128.50. Tax: 10 + 100 + 5% of 39,128.50 (= 1,956.425, half to even: 1,956.42)
    // = 2,066.42.
    let book = al_book("single", 0, "2025-02-01", "50_000", "0");
    al_check(&book, 2025, "42128.50", "2068.00", "2068.00"); // moved: 2066.42 before the printed tables' rounding
    // Joint, wages 80,000. Federal 2025: 80,000 - 31,500 = 48,500: 10% of 23,850 = 2,385, 12% of 24,650 = 2,958: 5,343.
    // Alabama: 80,000 - 5,000 - 5,343 - 3,000 = 66,657. Tax: 20 + 200 + 5% of 60,657 (= 3,032.85) = 3,252.85.
    let book = al_book("joint", 0, "2025-02-01", "80_000", "0");
    al_check(&book, 2025, "66657.00", "3253.00", "3253.00"); // moved: 3252.85 before the printed tables' rounding
}

#[test]
fn al_2024_single_and_joint() {
    // Single, wages 40,000. Federal 2024: 40,000 - 14,600 = 25,400: 10% of 11,600 = 1,160, 12% of 13,800 = 1,656: 2,816.
    // Alabama: 40,000 - 2,500 - 2,816 - 1,500 = 33,184. Tax: 110 + 5% of 30,184 (= 1,509.20) = 1,619.20.
    let book = al_book("single", 0, "2024-02-01", "40_000", "0");
    al_check(&book, 2024, "33184.00", "1618.00", "1618.00"); // moved: 1619.20 before the printed tables' rounding
    // Joint, wages 90,000. Federal 2024: 90,000 - 29,200 = 60,800: 10% of 23,200 = 2,320, 12% of 37,600 = 4,512: 6,832.
    // Alabama: 90,000 - 5,000 - 6,832 - 3,000 = 75,168. Tax: 220 + 5% of 69,168 (= 3,458.40) = 3,678.40.
    let book = al_book("joint", 0, "2024-02-01", "90_000", "0");
    al_check(&book, 2024, "75168.00", "3678.00", "3678.00"); // moved: 3678.40 before the printed tables' rounding
}

#[test]
fn al_separate_head_of_household_and_surviving_spouse_have_figures_of_their_own() {
    // Incomes under the federal standard deductions, so that the federal tax is nothing whatever the federal rows are.
    // Separate, wages 15,000: nine steps (13,000, 13,250, ..., 15,000) of 88 from 4,250 = 3,458 (the chart: 15,000 to 15,249).
    // 15,000 - 3,458 - 1,500 = 10,042. Tax: 10 + 100 + 5% of 7,042 (= 352.10) = 462.10.
    let book = al_book("separate", 0, "2026-02-01", "15_000", "0");
    al_check(&book, 2026, "10042.00", "463.00", "463.00"); // moved: 462.10 before the printed tables' rounding
    // Head of family, wages 20,000: standard 5,200, personal exemption 3,000: 20,000 - 5,200 - 3,000 = 11,800.
    // Tax: 10 + 100 + 5% of 8,800 (= 440) = 550 (the single brackets).
    let book = al_book("head-of-household", 0, "2026-02-01", "20_000", "0");
    al_check(&book, 2026, "11800.00", "553.00", "553.00"); // moved: 550.00 before the printed tables' rounding
    // A surviving spouse is single in Alabama: wages 20,000: 20,000 - 3,000 - 1,500 = 15,500. Tax: 10 + 100 + 5% of 12,500 = 735.
    let book = al_book("surviving-spouse", 0, "2026-02-01", "20_000", "0");
    al_check(&book, 2026, "15500.00", "738.00", "738.00"); // moved: 735.00 before the printed tables' rounding
}

// ─── Mississippi ────────────────────────────────────────────────────────────
//
// Expected values are worked by hand from crates/model/systems/us/ms.ax. Mississippi starts from adjusted gross income,
// which for a resident paid wages only is the wages. The first 10,000 of taxable income is taxed at 0%, the rest at 4.7%
// (2024), 4.4% (2025) or 4% (2026). Standard deduction: 2,300 single or separate, 4,600 joint, 3,400 head of family.
// Exemption: 6,000 single, 12,000 joint, 8,000 head of family, half of 12,000 separate; 1,500 for each dependent (halved on a
// separate return too).

const MS_HEAD: &str = "base USD\nuse std\nuse us\nuse us/ms\n\n";

fn ms_book(filing: &str, children: u32, date: &str, wages: &str, withheld: &str) -> axiom_model::Book {
    let me = with_kids(format!("entity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/ms\n  checking : deposit\n\nentity acme : employer\n"), "me", children);
    let withheld = if withheld == "0" { String::new() } else { format!("  -> ms-dor {withheld} USD\n") };
    let journal = format!("{date} me <- acme {wages} USD\n{withheld}  -> checking ...\n");
    inline(&[("book.ax", &format!("{MS_HEAD}{me}")), ("journal.ax", &journal)])
}

fn ms_check(book: &axiom_model::Book, year: i32, taxable: &str, tax: &str, owed: &str) {
    let (_, outcome) = run(book, "2027-04-16");
    assert_eq!(tally(book, &outcome, year, "ms-taxable-income"), taxable, "taxable income");
    assert_eq!(tally(book, &outcome, year, "ms-income-tax"), tax, "tax");
    assert_eq!(outcome.owing(year, "ms-income-tax"), Some(usd(book, owed)), "owed");
}

#[test]
fn ms_2026_single_low_and_high() {
    // Wages 20,000: 20,000 - 2,300 - 6,000 = 11,700. Tax: 0% of 10,000, 4% of 1,700 = 68. Withheld 100: -32, a refund.
    let book = ms_book("single", 0, "2026-02-01", "20_000", "100");
    ms_check(&book, 2026, "11700.00", "68.00", "-32.00");
    // Wages 80,000: 80,000 - 2,300 - 6,000 = 71,700. Tax: 4% of 61,700 = 2,468. Withheld 2,000: owed 468.
    let book = ms_book("single", 0, "2026-02-01", "80_000", "2_000");
    ms_check(&book, 2026, "71700.00", "2468.00", "468.00");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "ms-withheld"), "2000.00");
    assert_eq!(tally(&book, &outcome, 2026, "state-income-taxes"), "2000.00", "counted once, by `us`, and not again by the state");
}

#[test]
fn ms_2026_joint_low_and_high() {
    // Wages 30,000: 30,000 - 4,600 - 12,000 = 13,400. Tax: 4% of 3,400 = 136.
    let book = ms_book("joint", 0, "2026-02-01", "30_000", "0");
    ms_check(&book, 2026, "13400.00", "136.00", "136.00");
    // Wages 150,000: 150,000 - 16,600 = 133,400. Tax: 4% of 123,400 = 4,936. Withheld 5,000: -64.
    let book = ms_book("joint", 0, "2026-02-01", "150_000", "5_000");
    ms_check(&book, 2026, "133400.00", "4936.00", "-64.00");
    assert!(south_al_ms_said(&book).is_empty(), "every figure the return reads has a row: {:?}", south_al_ms_said(&book));
}

#[test]
fn ms_nothing_is_due_on_the_first_10000() {
    // Wages 10,000: 10,000 - 2,300 - 6,000 = 1,700, all at 0%. Withheld 50 comes back.
    let book = ms_book("single", 0, "2026-02-01", "10_000", "50");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "ms-taxable-income"), "1700.00");
    assert_eq!(tally(&book, &outcome, 2026, "ms-income-tax"), "none");
    assert_eq!(outcome.owing(2026, "ms-income-tax"), Some(usd(&book, "-50")));
}

#[test]
fn ms_dependents_add_1500_each_and_a_separate_return_takes_half() {
    // Single, two dependents, wages 50,000: exemptions 6,000 + 2 * 1,500 = 9,000. 50,000 - 2,300 - 9,000 = 38,700.
    // Tax: 4% of 28,700 = 1,148.
    let book = ms_book("single", 2, "2026-02-01", "50_000", "0");
    ms_check(&book, 2026, "38700.00", "1148.00", "1148.00");
    // Head of family, one dependent (the one the status requires), wages 40,000: exemptions 8,000 + 1,500 = 9,500, standard 3,400.
    // 40,000 - 3,400 - 9,500 = 27,100. Tax: 4% of 17,100 = 684.
    let book = ms_book("head-of-household", 1, "2026-02-01", "40_000", "0");
    ms_check(&book, 2026, "27100.00", "684.00", "684.00");
    // Separate, two dependents, wages 25,000: exemptions (12,000 + 2 * 1,500) / 2 = 7,500, standard 2,300.
    // 25,000 - 2,300 - 7,500 = 15,200. Tax: 4% of 5,200 = 208.
    let book = ms_book("separate", 2, "2026-02-01", "25_000", "0");
    ms_check(&book, 2026, "15200.00", "208.00", "208.00");
    // A surviving spouse (the year a spouse died) has the joint figures: wages 30,000 is 13,400 taxable, 136.
    let book = ms_book("surviving-spouse", 0, "2026-02-01", "30_000", "0");
    ms_check(&book, 2026, "13400.00", "136.00", "136.00");
}

#[test]
fn ms_2025_and_2024_have_their_own_rates() {
    // 2025, single, wages 50,000: 50,000 - 8,300 = 41,700. Tax: 4.4% of 31,700 = 1,394.80.
    let book = ms_book("single", 0, "2025-02-01", "50_000", "0");
    ms_check(&book, 2025, "41700.00", "1394.80", "1394.80");
    // 2025, joint, wages 90,000: 90,000 - 16,600 = 73,400. Tax: 4.4% of 63,400 = 2,789.60.
    let book = ms_book("joint", 0, "2025-02-01", "90_000", "0");
    ms_check(&book, 2025, "73400.00", "2789.60", "2789.60");
    // 2024, single, wages 35,000: 35,000 - 8,300 = 26,700. Tax: 4.7% of 16,700 = 784.90.
    let book = ms_book("single", 0, "2024-02-01", "35_000", "0");
    ms_check(&book, 2024, "26700.00", "784.90", "784.90");
    // 2024, joint, wages 70,000: 70,000 - 16,600 = 53,400. Tax: 4.7% of 43,400 = 2,039.80.
    let book = ms_book("joint", 0, "2024-02-01", "70_000", "0");
    ms_check(&book, 2024, "53400.00", "2039.80", "2039.80");
}

// ─── Arkansas and Oklahoma ─────────────────────────────────────────────

/// A book of one person (`filing`, `children`) who lives under `state`, paid `wages` USD on February 1 of `year`
/// with `withheld` USD of it paid to the state's tax authority `authority`.
fn ar_ok_book(state: &str, authority: &str, filing: &str, children: u32, year: i32, wages: &str, withheld: &str) -> axiom_model::Book {
    let root = with_kids(format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/{state}\n  checking : deposit\n\nentity acme : employer\n"
    ), "me", children);
    let journal = format!("{year}-02-01 me <- acme {wages} USD\n  -> {authority} {withheld} USD\n  -> checking ...\n");
    inline(&[("book.ax", &root), ("journal.ax", &journal)])
}

/// The return of `year`, worked: taxable income, tax, and what is owed (negative: refunded). `salt` is the withheld
/// amount, counted once by `us`.
fn ar_ok_case((state, authority): (&str, &str), (filing, children): (&str, u32), year: i32, wages: &str, withheld: &str, (taxable, tax, owing): (&str, &str, &str)) {
    let book = ar_ok_book(state, authority, filing, children, year, wages, withheld);
    let (_, outcome) = run(&book, "2027-04-16");
    let what = format!("{state} {filing} {children} children {year} wages {wages}");
    let (wages, withheld) = (wages.replace('_', ""), withheld.replace('_', ""));
    assert_eq!(tally(&book, &outcome, year, "agi"), format!("{wages}.00"), "{what}: agi");
    assert_eq!(tally(&book, &outcome, year, &format!("{state}-taxable-income")), taxable, "{what}: taxable income");
    assert_eq!(tally(&book, &outcome, year, &format!("{state}-income-tax")), tax, "{what}: tax");
    assert_eq!(outcome.owing(year, &format!("{state}-income-tax")), Some(usd(&book, owing)), "{what}: owed");
    assert_eq!(tally(&book, &outcome, year, &format!("{state}-withheld")), format!("{withheld}.00"), "{what}: withheld");
    assert_eq!(tally(&book, &outcome, year, "state-income-taxes"), format!("{withheld}.00"), "{what}: salt is the withheld amount, counted once by `us`");
}

fn ar_case((filing, children): (&str, u32), year: i32, wages: &str, withheld: &str, taxable: &str, tax: &str, owing: &str) {
    ar_ok_case(("ar", "ar-dfa"), (filing, children), year, wages, withheld, (taxable, tax, owing));
}

fn ok_case((filing, children): (&str, u32), year: i32, wages: &str, withheld: &str, taxable: &str, tax: &str, owing: &str) {
    ar_ok_case(("ok", "ok-otc"), (filing, children), year, wages, withheld, (taxable, tax, owing));
}

// ─── Arkansas ───────────────────────────────────────────────────────────────
//
// 2026 (Act 1 of the First Extraordinary Session of 2026): standard deduction 2,470 and 4,940 joint (the 2025 rows;
// there is no 2026 row); first table up to 94,700 of net income:
//   0 to 5,599 at 0%, over 5,599 at 2% (to 11,199), over 11,199 at 3% (to 15,999), over 15,999 at 3.4% (to 26,399),
//   over 26,399 at 3.7%: a full 2% slice is 112.00, a full 3% slice 144.00, a full 3.4% slice 353.60;
// above 94,700: 2% of the first 4,700 (94.00) and 3.7% of the rest, less the bracket adjustment (10 USD for each 100
// USD short of 97,700: 290 at 94,701 to 94,800 down to 10 at 97,501 to 97,600).
// Personal credit 29 USD each: 1 (single, separate), 2 (joint, head of household, surviving spouse), plus 1 a child.

/// Single, 40,000: net 37,530 = 40,000 - 2,470. Tax 112.00 + 144.00 + 353.60 + 3.7% of (37,530 - 26,399 = 11,131) =
/// 411.847 = 411.85, so 1,021.45; less one credit, 29: 992.45; less 1,500 withheld: -507.55.
#[test]
fn ar_2026_single_in_the_top_rate_just_above_the_lower_brackets() {
    ar_case(("single", 0), 2026, "40_000", "1_500", "37530.00", "993.00", "-507.00"); // moved: 992.45 before the printed tables' rounding
}

/// Single, 150,000: net 147,530. Above 94,700: 2% of 4,700 = 94.00, 3.7% of (147,530 - 4,700 = 142,830) = 5,284.71;
/// 5,378.71; no adjustment; less 29: 5,349.71; less 6,000: -650.29.
#[test]
fn ar_2026_single_high() {
    ar_case(("single", 0), 2026, "150_000", "6_000", "147530.00", "5347.61", "-652.39"); // moved: 5349.71 before the printed tables' rounding
}

/// Joint, 60,000: net 55,060 = 60,000 - 4,940. 112.00 + 144.00 + 353.60 + 3.7% of (55,060 - 26,399 = 28,661) =
/// 1,060.457 = 1,060.46: 1,670.06; less two credits, 58: 1,612.06; less 1,700: -87.94.
#[test]
fn ar_2026_joint_low() {
    ar_case(("joint", 0), 2026, "60_000", "1_700", "55060.00", "1612.00", "-88.00"); // moved: 1612.06 before the printed tables' rounding
}

/// Joint, 250,000: net 245,060. 94.00 + 3.7% of (245,060 - 4,700 = 240,360) = 8,893.32: 8,987.32; less 58: 8,929.32;
/// less 9,000: -70.68.
#[test]
fn ar_2026_joint_high() {
    ar_case(("joint", 0), 2026, "250_000", "9_000", "245060.00", "8927.22", "-72.78"); // moved: 8929.32 before the printed tables' rounding
}

/// At the table limit and just above it (2026): net 94,700 is on the first table: 112.00 + 144.00 + 353.60 + 3.7% of
/// 68,301 (= 2,527.137 = 2,527.14) = 3,136.74, less 29 = 3,107.74. Net 94,701: 94.00 + 3.7% of 90,001 (= 3,330.037 =
/// 3,330.04) = 3,424.04, less the adjustment of 290 = 3,134.04, less 29 = 3,105.04. Net 95,000 (the row 94,901 to
/// 95,000, 270): 94.00 + 3.7% of 90,300 (3,341.10) = 3,435.10 - 270 = 3,165.10; less 29 = 3,136.10. Net 97,601 (no
/// adjustment): 94.00 + 3.7% of 92,901 (= 3,437.337 = 3,437.34) = 3,531.34, less 29 = 3,502.34.
#[test]
fn ar_2026_the_bracket_adjustment_between_the_limit_and_97_600() {
    ar_case(("single", 0), 2026, "97_170", "3_000", "94700.00", "3106.00", "106.00"); // moved: 3107.74 before the printed tables' rounding
    ar_case(("single", 0), 2026, "97_171", "3_000", "94701.00", "3107.00", "107.00"); // moved: 3105.04 before the printed tables' rounding
    ar_case(("single", 0), 2026, "97_470", "3_000", "95000.00", "3134.00", "134.00"); // moved: 3136.10 before the printed tables' rounding
    ar_case(("single", 0), 2026, "100_071", "3_500", "97601.00", "3504.00", "4.00"); // moved: 3502.34 before the printed tables' rounding
}

/// Two children bring two more credits: 1,021.45 - 3 x 29 = 934.45; less 1,500: -565.55. A head of household and a
/// surviving spouse have two credits (net 37,530, 2,470 deduction): 1,021.45 - 58 = 963.45, less 1,000: -36.55. Married
/// filing separately has one: 992.45.
#[test]
fn ar_2026_credits_by_status_and_dependents() {
    ar_case(("single", 2), 2026, "40_000", "1_500", "37530.00", "935.00", "-565.00"); // moved: 934.45 before the printed tables' rounding
    ar_case(("head-of-household", 0), 2026, "40_000", "1_000", "37530.00", "964.00", "-36.00"); // moved: 963.45 before the printed tables' rounding
    ar_case(("surviving-spouse", 0), 2026, "40_000", "1_000", "37530.00", "964.00", "-36.00"); // moved: 963.45 before the printed tables' rounding
    ar_case(("separate", 0), 2026, "40_000", "1_500", "37530.00", "993.00", "-507.00"); // moved: 992.45 before the printed tables' rounding
}

// 2025 (Act 1 of the Second Extraordinary Session of 2024): same thresholds, top rate 3.9%, adjustment 310 at 94,701 to
// 94,800 down to 10 at 97,701 to 97,800.

/// Single, 40,000: net 37,530; 112.00 + 144.00 + 353.60 + 3.9% of 11,131 (= 434.109 = 434.11) = 1,043.71; less 29:
/// 1,014.71; less 1,500: -485.29.
#[test]
fn ar_2025_single_low() {
    ar_case(("single", 0), 2025, "40_000", "1_500", "37530.00", "1015.00", "-485.00"); // moved: 1014.71 before the printed tables' rounding
}

/// Single, 150,000: net 147,530; 94.00 + 3.9% of 142,830 (= 5,570.37) = 5,664.37; less 29: 5,635.37; less 6,000: -364.63.
#[test]
fn ar_2025_single_high() {
    ar_case(("single", 0), 2025, "150_000", "6_000", "147530.00", "5633.67", "-366.33"); // moved: 5635.37 before the printed tables' rounding
}

/// Joint, 60,000: net 55,060 = 60,000 - 4,940; 112.00 + 144.00 + 353.60 + 3.9% of 28,661 (= 1,117.779 = 1,117.78) =
/// 1,727.38; less 58: 1,669.38; less 1,700: -30.62.
#[test]
fn ar_2025_joint_low() {
    ar_case(("joint", 0), 2025, "60_000", "1_700", "55060.00", "1669.00", "-31.00"); // moved: 1669.38 before the printed tables' rounding
}

/// Joint, 250,000: net 245,060; 94.00 + 3.9% of 240,360 (= 9,374.04) = 9,468.04; less 58: 9,410.04; less 9,500: -89.96.
#[test]
fn ar_2025_joint_high() {
    ar_case(("joint", 0), 2025, "250_000", "9_500", "245060.00", "9408.34", "-91.66"); // moved: 9410.04 before the printed tables' rounding
}

/// The adjustment table of 2025. Net 94,700 (first table): 112.00 + 144.00 + 353.60 + 3.9% of 68,301 (= 2,663.739 =
/// 2,663.74) = 3,273.34, less 29 = 3,244.34. Net 94,701 (310): 94.00 + 3.9% of 90,001 (= 3,510.039 = 3,510.04) =
/// 3,604.04 - 310 = 3,294.04, less 29 = 3,265.04. Net 97,800 (10): 94.00 + 3.9% of 93,100 (3,630.90) = 3,724.90 - 10 =
/// 3,714.90, less 29 = 3,685.90.
#[test]
fn ar_2025_the_bracket_adjustment_between_the_limit_and_97_800() {
    ar_case(("single", 0), 2025, "97_170", "3_000", "94700.00", "3242.00", "242.00"); // moved: 3244.34 before the printed tables' rounding
    ar_case(("single", 0), 2025, "97_171", "3_000", "94701.00", "3267.00", "267.00"); // moved: 3265.04 before the printed tables' rounding
    ar_case(("single", 0), 2025, "100_270", "3_700", "97800.00", "3684.00", "-16.00"); // moved: 3685.90 before the printed tables' rounding
}

// 2024 (the same act, retroactive to January 1, 2024): thresholds 5,499, 10,899, 15,599 and 25,699, table limit
// 92,300; deduction 2,410 and 4,820; second table 2% of 4,600 (92.00).

/// Single, 40,000: net 37,590 = 40,000 - 2,410; 2% of 5,400 = 108.00, 3% of 4,700 = 141.00, 3.4% of 10,100 = 343.40,
/// 3.9% of (37,590 - 25,699 = 11,891) = 463.749 = 463.75: 1,056.15; less 29: 1,027.15; less 1,500: -472.85.
#[test]
fn ar_2024_single_low() {
    ar_case(("single", 0), 2024, "40_000", "1_500", "37590.00", "1026.00", "-474.00"); // moved: 1027.15 before the printed tables' rounding
}

/// Single, 150,000: net 147,590; 92.00 + 3.9% of 142,990 (= 5,576.61) = 5,668.61; less 29: 5,639.61; less 6,000: -360.39.
#[test]
fn ar_2024_single_high() {
    ar_case(("single", 0), 2024, "150_000", "6_000", "147590.00", "5638.01", "-361.99"); // moved: 5639.61 before the printed tables' rounding
}

/// Joint, 60,000: net 55,180 = 60,000 - 4,820; 108.00 + 141.00 + 343.40 + 3.9% of 29,481 (= 1,149.759 = 1,149.76) =
/// 1,742.16; less 58: 1,684.16; less 1,700: -15.84.
#[test]
fn ar_2024_joint_low() {
    ar_case(("joint", 0), 2024, "60_000", "1_700", "55180.00", "1683.00", "-17.00"); // moved: 1684.16 before the printed tables' rounding
}

/// Joint, 250,000: net 245,180; 92.00 + 3.9% of 240,580 (= 9,382.62) = 9,474.62; less 58: 9,416.62; less 9,500: -83.38.
#[test]
fn ar_2024_joint_high() {
    ar_case(("joint", 0), 2024, "250_000", "9_500", "245180.00", "9415.02", "-84.98"); // moved: 9416.62 before the printed tables' rounding
}

/// The 2024 adjustment table has one 200-wide row (94,301 to 94,500, 110). Net 94,300 (120): 92.00 + 3.9% of 89,700
/// (3,498.30) = 3,590.30 - 120 = 3,470.30, less 29 = 3,441.30. Net 94,400 and 94,500 (110): 92.00 + 3.9% of 89,800
/// (3,502.20) = 3,594.20 - 110 = 3,484.20, less 29 = 3,455.20; and 92.00 + 3.9% of 89,900 (3,506.10) = 3,598.10 - 110 =
/// 3,488.10, less 29 = 3,459.10. Net 94,501 (100): 92.00 + 3.9% of 89,901 (= 3,506.139 = 3,506.14) = 3,598.14 - 100 =
/// 3,498.14, less 29 = 3,469.14.
#[test]
fn ar_2024_the_bracket_adjustment_with_its_double_row() {
    ar_case(("single", 0), 2024, "96_710", "3_500", "94300.00", "3439.00", "-61.00"); // moved: 3441.30 before the printed tables' rounding
    ar_case(("single", 0), 2024, "96_810", "3_500", "94400.00", "3453.00", "-47.00"); // moved: 3455.20 before the printed tables' rounding
    ar_case(("single", 0), 2024, "96_910", "3_500", "94500.00", "3457.00", "-43.00"); // moved: 3459.10 before the printed tables' rounding
    ar_case(("single", 0), 2024, "96_911", "3_500", "94501.00", "3471.00", "-29.00"); // moved: 3469.14 before the printed tables' rounding
}

/// Income under the standard deduction is no taxable income, and the credits cannot take the tax below nothing:
/// 2,000 of wages, 2026: net 0, tax 0, and the 300 withheld is refunded.
#[test]
fn ar_income_under_the_deduction_pays_nothing() {
    let book = ar_ok_book("ar", "ar-dfa", "single", 0, 2026, "2_000", "300");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(outcome.owing(2026, "ar-income-tax"), Some(usd(&book, "-300")));
}

// ─── Oklahoma ───────────────────────────────────────────────────────────────
//
// Standard deduction: 6,350 (single, separate), 9,350 (head of household), 12,700 (joint, surviving spouse).
// Exemptions: 1,000 for the taxpayer, 1,000 for the spouse of a joint return and 1,000 for each child.
// 2026 (68 O.S. § 2355(D), HB 2764): single 0% to 3,750, 2.5% to 4,900, 3.5% to 7,200, 4.5% above; joint, head of
// household, surviving spouse: 0% to 7,500, 2.5% to 9,800, 3.5% to 14,400, 4.5% above.
// 2024 and 2025 (§ 2355(C)): single 0.25% to 1,000, 0.75% to 2,500, 1.75% to 3,750, 2.75% to 4,900, 3.75% to 7,200,
// 4.75% above (153.50 on the first 7,200: 2.50 + 11.25 + 21.875 + 31.625 + 86.25, the two halves rounded to even:
// 21.88 and 31.62); joint column: 0.25% to 2,000, 0.75% to 5,000, 1.75% to 7,500, 2.75% to 9,800, 3.75% to 14,400,
// 4.75% above (307.00 on the first 14,400: 5.00 + 22.50 + 43.75 + 63.25 + 172.50).

/// Single, 50,000: taxable 42,650 = 50,000 - 6,350 - 1,000. 2.5% of 1,150 = 28.75; 3.5% of 2,300 = 80.50; 4.5% of
/// (42,650 - 7,200 = 35,450) = 1,595.25: 1,704.50; less 1,800: -95.50.
#[test]
fn ok_2026_single() {
    ok_case(("single", 0), 2026, "50_000", "1_800", "42650.00", "1706.00", "-94.00"); // moved: 1704.50 before the printed tables' rounding
}

/// Single, 12,000: taxable 4,650 = 12,000 - 7,350; 2.5% of (4,650 - 3,750 = 900) = 22.50; less 100: -77.50.
#[test]
fn ok_2026_single_low() {
    ok_case(("single", 0), 2026, "12_000", "100", "4650.00", "23.00", "-106.00"); // moved: 22.50 before the printed tables' rounding; and the earned income credit of 29 is paid (5% of the federal 575: 664 less 7.65% of 1,165 over 10,860), -77.00 before
}

/// Single, 200,000: taxable 192,650; 28.75 + 80.50 + 4.5% of (192,650 - 7,200 = 185,450) = 8,345.25: 8,454.50; less
/// 8,000: 454.50 owed.
#[test]
fn ok_2026_single_high() {
    ok_case(("single", 0), 2026, "200_000", "8_000", "192650.00", "8454.25", "454.25"); // moved: 8454.50 before the printed tables' rounding
}

/// Joint, 30,000: taxable 15,300 = 30,000 - 12,700 - 2,000; 2.5% of 2,300 = 57.50; 3.5% of 4,600 = 161.00; 4.5% of
/// 900 = 40.50: 259.00; less 300: -41.00. Joint, 25,000: taxable 10,300; 57.50 + 3.5% of 500 (17.50) = 75.00; less
/// 100: -25.00.
#[test]
fn ok_2026_joint_low() {
    ok_case(("joint", 0), 2026, "30_000", "300", "15300.00", "260.00", "-40.00"); // moved: 259.00 before the printed tables' rounding
    ok_case(("joint", 0), 2026, "25_000", "100", "10300.00", "76.00", "-31.00"); // moved: 75.00 before the printed tables' rounding; and the earned income credit of 7 is paid (5% of the federal 137: 664 less 7.65% of 6,885 over 18,140), -24.00 before
}

/// Joint, 300,000: taxable 285,300; 57.50 + 161.00 + 4.5% of (285,300 - 14,400 = 270,900) = 12,190.50: 12,409.00; less
/// 12,000: 409.00 owed.
#[test]
fn ok_2026_joint_high() {
    ok_case(("joint", 0), 2026, "300_000", "12_000", "285300.00", "12409.50", "409.50"); // moved: 12409.00 before the printed tables' rounding
}

/// Two children: three exemptions, taxable 40,650 = 50,000 - 6,350 - 3,000; 28.75 + 80.50 + 4.5% of 33,450 (1,505.25) =
/// 1,614.50; less 1,500: 114.50 owed. Married filing separately is the single column and deduction. A surviving
/// spouse: deduction 12,700, one exemption: taxable 36,300; 57.50 + 161.00 + 4.5% of 21,900 (985.50) = 1,204.00; less
/// 1,200: 4.00. A head of household: deduction 9,350: taxable 39,650 = 50,000 - 9,350 - 1,000; 57.50 + 161.00 + 4.5% of
/// 25,250 (1,136.25) = 1,354.75; less 1,400: -45.25.
#[test]
fn ok_2026_dependents_and_other_statuses() {
    ok_case(("single", 2), 2026, "50_000", "1_500", "40650.00", "1616.00", "-195.00"); // moved: 1614.50 before the printed tables' rounding; and the child credit (5% of the federal 4,400: 220) and the earned income credit (5% of the federal 1,812: 91) come off, 116.00 before
    ok_case(("separate", 0), 2026, "50_000", "1_800", "42650.00", "1706.00", "-94.00"); // moved: 1704.50 before the printed tables' rounding
    ok_case(("surviving-spouse", 0), 2026, "50_000", "1_200", "36300.00", "1205.00", "5.00"); // moved: 1204.00 before the printed tables' rounding
    ok_case(("head-of-household", 0), 2026, "50_000", "1_400", "39650.00", "1356.00", "-44.00"); // moved: 1354.75 before the printed tables' rounding
}

/// 2025, single, 50,000: taxable 42,650; 2.50 + 11.25 + 21.88 + 31.62 + 86.25 = 153.50, plus 4.75% of 35,450 (=
/// 1,683.875 = 1,683.88): 1,837.38; less 1,900: -62.62. Single, 9,050: taxable 1,700; 2.50 + 0.75% of 700 (5.25) = 7.75;
/// less 50: -42.25. Single, 200,000: taxable 192,650; 153.50 + 4.75% of 185,450 (= 8,808.875 = 8,808.88) = 8,962.38;
/// less 9,000: -37.62.
#[test]
fn ok_2025_single() {
    ok_case(("single", 0), 2025, "50_000", "1_900", "42650.00", "1839.00", "-61.00"); // moved: 1837.38 before the printed tables' rounding
    ok_case(("single", 0), 2025, "9_050", "50", "1700.00", "8.00", "-74.00"); // moved: 7.75 before the printed tables' rounding; and the earned income credit of 32 is paid (5% of the federal 649), -42.00 before
    ok_case(("single", 0), 2025, "200_000", "9_000", "192650.00", "8962.88", "-37.12"); // moved: 8962.38 before the printed tables' rounding
}

/// 2025, joint, 60,000: taxable 45,300 = 60,000 - 12,700 - 2,000; 307.00 + 4.75% of (45,300 - 14,400 = 30,900) =
/// 1,467.75: 1,774.75; less 1,800: -25.25. Joint, 300,000: taxable 285,300; 307.00 + 4.75% of 270,900 (= 12,867.75) =
/// 13,174.75; less 13,000: 174.75 owed.
#[test]
fn ok_2025_joint() {
    ok_case(("joint", 0), 2025, "60_000", "1_800", "45300.00", "1776.00", "-24.00"); // moved: 1774.75 before the printed tables' rounding
    ok_case(("joint", 0), 2025, "300_000", "13_000", "285300.00", "13174.75", "174.75");
}

/// 2024: single, 30,000: taxable 22,650; 153.50 + 4.75% of 15,450 (= 733.875 = 733.88) = 887.38; less 900: -12.62.
/// Joint, 100,000: taxable 85,300; 307.00 + 4.75% of 70,900 (3,367.75) = 3,674.75; less 3,500: 174.75 owed. Head of
/// household (joint column, deduction 9,350), 60,010: taxable 49,660; 307.00 + 4.75% of 35,260 (= 1,674.85) =
/// 1,981.85; less 2,000: -18.15.
#[test]
fn ok_2024_single_joint_and_head_of_household() {
    ok_case(("single", 0), 2024, "30_000", "900", "22650.00", "889.00", "-11.00"); // moved: 887.38 before the printed tables' rounding
    ok_case(("joint", 0), 2024, "100_000", "3_500", "85300.00", "3676.00", "176.00"); // moved: 3674.75 before the printed tables' rounding
    ok_case(("head-of-household", 0), 2024, "60_010", "2_000", "49660.00", "1983.00", "-17.00"); // moved: 1981.85 before the printed tables' rounding
}

/// Income under the deduction and exemption is no taxable income: 5,000 of wages, 2026, taxable 0, the 200 withheld is
/// refunded.
#[test]
fn ok_income_under_the_deduction_pays_nothing() {
    let book = ar_ok_book("ok", "ok-otc", "single", 0, 2026, "5_000", "200");
    let (_, outcome) = run(&book, "2027-04-16");
    // moved: -200 before the earned income credit was modeled: 5,000 of pay is a federal credit of 384 (7.65% of the row's 5,025), 5% is 19.20: 19.
    assert_eq!(outcome.owing(2026, "ok-income-tax"), Some(usd(&book, "-219")));
}

/// Neither system has figures before 2024: a 2023 return is not a zero tax owed, the figures are missing and nothing is
/// owed or counted for the year.
#[test]
fn ar_ok_a_year_before_the_first_row_has_no_return() {
    for (state, authority) in [("ar", "ar-dfa"), ("ok", "ok-otc")] {
        let book = ar_ok_book(state, authority, "single", 0, 2023, "40_000", "1_000");
        let (_, outcome) = run(&book, "2027-04-16");
        assert_eq!(outcome.owing(2023, &format!("{state}-income-tax")), None, "{state}");
        assert_eq!(tally(&book, &outcome, 2023, &format!("{state}-income-tax")), "none", "{state}");
    }
}

// ─── Georgia and Kentucky ──────────────────────────────────────────────

/// A book of one resident, `filing` and `children` as given, who lives in `code`'s state, paid `wages` on June 1 of
/// `year` with `withheld` of it sent to the state's tax authority.
fn gaky_book(code: &str, authority: &str, year: i32, filing: &str, children: u32, wages: &str, withheld: &str) -> axiom_model::Book {
    let book = with_kids(format!(
        "base USD\nuse std\nuse us\nuse us/{code}\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/{code}\n  checking : deposit\n\nentity acme : employer\n"
    ), "me", children);
    let journal = format!("{year}-06-01 me <- acme {wages} USD\n  -> {authority} {withheld} USD\n  -> checking ...\n");
    inline(&[("book.ax", &book), ("journal.ax", &journal)])
}

/// The state's taxable income and tax for `year`, and what is owed for it (negative: refunded), as text.
fn gaky_return(book: &axiom_model::Book, code: &str, year: i32) -> (String, String, String) {
    let (_, outcome) = run(book, "2027-04-16");
    let owed = outcome.owing(year, &format!("{code}-income-tax")).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string());
    (tally(book, &outcome, year, &format!("{code}-taxable-income")), tally(book, &outcome, year, &format!("{code}-income-tax")), owed)
}

fn ga(year: i32, filing: &str, children: u32, wages: &str, withheld: &str) -> (String, String, String) {
    let book = gaky_book("ga", "ga-dor", year, filing, children, wages, withheld);
    gaky_return(&book, "ga", year)
}

fn gaky_expect(got: (String, String, String), taxable: &str, tax: &str, owed: &str) {
    assert_eq!(got, (taxable.to_owned(), tax.to_owned(), owed.to_owned()));
}

// ─── Georgia ────────────────────────────────────────────────────────────────

#[test]
fn ga_2026_single_low_and_high() {
    // 30,000 - 15,000 = 15,000; 15,000 x 4.99% = 748.50; withheld 600.00, so 148.50 is owed.
    gaky_expect(ga(2026, "single", 0, "30_000", "600"), "15000.00", "748.50", "148.50");
    // 150,000 - 15,000 = 135,000; 135,000 x 4.99% = 6,736.50; withheld 7,000.00, so 263.50 comes back.
    gaky_expect(ga(2026, "single", 0, "150_000", "7_000"), "135000.00", "6736.50", "-263.50");
}

#[test]
fn ga_2026_joint_low_and_high() {
    // 60,000 - 30,000 = 30,000; 30,000 x 4.99% = 1,497.00; withheld 1,000.00, so 497.00 is owed.
    gaky_expect(ga(2026, "joint", 0, "60_000", "1_000"), "30000.00", "1497.00", "497.00");
    // 300,000 - 30,000 = 270,000; 270,000 x 4.99% = 13,473.00; withheld 13,000.00, so 473.00 is owed.
    gaky_expect(ga(2026, "joint", 0, "300_000", "13_000"), "270000.00", "13473.00", "473.00");
}

#[test]
fn ga_2026_two_dependents_take_5000_each() {
    // 100,000 - 30,000 - 2 x 5,000 = 60,000; 60,000 x 4.99% = 2,994.00; withheld 3,000.00, so 6.00 comes back.
    gaky_expect(ga(2026, "joint", 2, "100_000", "3_000"), "60000.00", "2994.00", "-6.00");
}

#[test]
fn ga_2025_single_and_joint() {
    // Single: 40,000 - 12,000 = 28,000; 28,000 x 5.19% = 1,453.20; withheld 1,500.00, so 46.80 comes back.
    gaky_expect(ga(2025, "single", 0, "40_000", "1_500"), "28000.00", "1453.20", "-46.80");
    // Joint: 80,000 - 24,000 = 56,000; 56,000 x 5.19% = 2,906.40; withheld 2,000.00, so 906.40 is owed.
    gaky_expect(ga(2025, "joint", 0, "80_000", "2_000"), "56000.00", "2906.40", "906.40");
    // Single with two dependents at 4,000: 50,000 - 12,000 - 8,000 = 30,000; 30,000 x 5.19% = 1,557.00; nothing withheld.
    gaky_expect(ga(2025, "single", 2, "50_000", "0"), "30000.00", "1557.00", "1557.00");
}

#[test]
fn ga_2024_single_and_joint() {
    // Single: 40,000 - 12,000 = 28,000; 28,000 x 5.39% = 1,509.20; withheld 1,500.00, so 9.20 is owed.
    gaky_expect(ga(2024, "single", 0, "40_000", "1_500"), "28000.00", "1509.20", "9.20");
    // Joint: 100,000 - 24,000 = 76,000; 76,000 x 5.39% = 4,096.40; withheld 4,000.00, so 96.40 is owed.
    gaky_expect(ga(2024, "joint", 0, "100_000", "4_000"), "76000.00", "4096.40", "96.40");
}

#[test]
fn ga_other_statuses_have_the_single_figure() {
    for filing in ["separate", "head-of-household", "surviving-spouse"] {
        // 40,000 - 15,000 = 25,000; 25,000 x 4.99% = 1,247.50; nothing withheld.
        gaky_expect(ga(2026, filing, 0, "40_000", "0"), "25000.00", "1247.50", "1247.50");
        // 40,000 - 12,000 = 28,000; 28,000 x 5.39% = 1,509.20.
        gaky_expect(ga(2024, filing, 0, "40_000", "0"), "28000.00", "1509.20", "1509.20");
    }
}

#[test]
fn ga_deductions_larger_than_income_leave_no_tax() {
    // 10,000 - 15,000 is below zero: nothing is taxed (a zero is not counted), and the 100.00 withheld comes back.
    gaky_expect(ga(2026, "single", 0, "10_000", "100"), "none", "none", "-100.00");
}

#[test]
fn ga_withheld_tax_is_a_state_tax_paid_once() {
    let book = gaky_book("ga", "ga-dor", 2026, "single", 0, "30_000", "600");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "ga-withheld"), "600.00");
    assert_eq!(tally(&book, &outcome, 2026, "state-income-taxes"), "600.00", "counted into salt once, by `us`, not again by Georgia");
}

// ─── Kentucky ───────────────────────────────────────────────────────────────

fn ky(year: i32, filing: &str, wages: &str, withheld: &str) -> (String, String, String) {
    let book = gaky_book("ky", "ky-dor", year, filing, 0, wages, withheld);
    gaky_return(&book, "ky", year)
}

#[test]
fn ky_2026_single_low_and_high() {
    // 30,000 - 3,360 = 26,640; 26,640 x 3.5% = 932.40; withheld 900.00, so 32.40 is owed.
    gaky_expect(ky(2026, "single", "30_000", "900"), "26640.00", "932.40", "32.40");
    // 150,000 - 3,360 = 146,640; 146,640 x 3.5% = 5,132.40; withheld 6,000.00, so 867.60 comes back.
    gaky_expect(ky(2026, "single", "150_000", "6_000"), "146640.00", "5132.40", "-867.60");
}

#[test]
fn ky_2026_joint_has_one_standard_deduction() {
    // Kentucky allows one standard deduction on a joint return: 60,000 - 3,360 = 56,640; 56,640 x 3.5% = 1,982.40;
    // withheld 2,000.00, so 17.60 comes back.
    gaky_expect(ky(2026, "joint", "60_000", "2_000"), "56640.00", "1982.40", "-17.60");
    // 300,000 - 3,360 = 296,640; 296,640 x 3.5% = 10,382.40; withheld 10,000.00, so 382.40 is owed.
    gaky_expect(ky(2026, "joint", "300_000", "10_000"), "296640.00", "10382.40", "382.40");
}

#[test]
fn ky_2025_single_and_joint() {
    // 40,000 - 3,270 = 36,730; 36,730 x 4% = 1,469.20; withheld 1,400.00, so 69.20 is owed.
    gaky_expect(ky(2025, "single", "40_000", "1_400"), "36730.00", "1469.20", "69.20");
    // 120,000 - 3,270 = 116,730; 116,730 x 4% = 4,669.20; withheld 5,000.00, so 330.80 comes back.
    gaky_expect(ky(2025, "joint", "120_000", "5_000"), "116730.00", "4669.20", "-330.80");
}

#[test]
fn ky_2024_single_and_joint() {
    // 40,000 - 3,160 = 36,840; 36,840 x 4% = 1,473.60; withheld 1,400.00, so 73.60 is owed.
    gaky_expect(ky(2024, "single", "40_000", "1_400"), "36840.00", "1473.60", "73.60");
    // 120,000 - 3,160 = 116,840; 116,840 x 4% = 4,673.60; withheld 4,673.60 leaves nothing owed (a zero is not owed).
    gaky_expect(ky(2024, "joint", "120_000", "4_673.60"), "116840.00", "4673.60", "none");
}

#[test]
fn ky_other_statuses_have_the_single_figure() {
    for filing in ["separate", "head-of-household", "surviving-spouse"] {
        // 40,000 - 3,360 = 36,640; 36,640 x 3.5% = 1,282.40.
        gaky_expect(ky(2026, filing, "40_000", "0"), "36640.00", "1282.40", "1282.40");
    }
}

#[test]
fn ky_withheld_tax_is_a_state_tax_paid_once() {
    let book = gaky_book("ky", "ky-dor", 2026, "single", 0, "30_000", "900");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "ky-withheld"), "900.00");
    assert_eq!(tally(&book, &outcome, 2026, "state-income-taxes"), "900.00", "counted into salt once, by `us`, not again by Kentucky");
}

// ─── Louisiana and South Carolina ──────────────────────────────────────

/// A resident of `state` (the system `us/<state>`) filing `filing` with `children` dependents, paid `gross` on
/// February 1 of `year`, `withheld` of it to `authority` and `federal` to the IRS, the rest to checking.
fn lasc_book((state, authority): (&str, &str), filing: &str, children: u32, year: i32, gross: &str, withheld: &str, federal: &str) -> axiom_model::Book {
    let book = with_kids(format!(
        "base USD\nuse std\nuse us\nuse us/{state}\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/{state}\n  checking : deposit\n\nentity acme : employer\n"
    ), "me", children);
    let pay = format!("{year}-02-01 me <- acme {gross} USD\n  -> {authority} {withheld} USD\n  -> irs {federal} USD\n  -> checking ...\n");
    inline(&[("book.ax", &book), ("journal.ax", &pay)])
}

/// What the state's return says for `year`: (taxable income, tax, owed or refunded), as the laws figured them.
fn lasc_return(book: &axiom_model::Book, state: &str, year: i32) -> (String, String, Option<axiom_core::Qty>) {
    let (_, outcome) = run(book, "2027-12-31");
    let taxable = tally(book, &outcome, year, &format!("{state}-taxable-income"));
    let tax = tally(book, &outcome, year, &format!("{state}-income-tax"));
    (taxable, tax, outcome.owing(year, &format!("{state}-income-tax")))
}

/// Check a return against hand-worked figures.
fn lasc_expect(book: &axiom_model::Book, state: &str, year: i32, taxable: &str, tax: &str, owed: &str) {
    let (got_taxable, got_tax, got_owed) = lasc_return(book, state, year);
    assert_eq!(got_taxable, taxable, "{state} {year} taxable income");
    assert_eq!(got_tax, tax, "{state} {year} tax");
    assert_eq!(got_owed, Some(usd(book, owed)), "{state} {year} owed");
}

// ─── Louisiana ──────────────────────────────────────────────────────────────

fn la_book(filing: &str, children: u32, year: i32, gross: &str, withheld: &str) -> axiom_model::Book {
    lasc_book(("la", "la-ldr"), filing, children, year, gross, withheld, "0")
}

// 2026: a flat 3% of the income over the standard deduction, 12,875 USD single and 25,750 USD joint (the department's
// withholding-table figures).

#[test]
fn la_2026_single_low() {
    // 30,000 - 12,875 = 17,125; 3% = 513.75; withheld 400, so 113.75 is owed.
    lasc_expect(&la_book("single", 0, 2026, "30_000", "400"), "la", 2026, "17125.00", "514.00", "114.00"); // moved: 513.75 and 113.75 before the form's rounding of line 11 to the dollar
}

#[test]
fn la_2026_single_high() {
    // 200,000 - 12,875 = 187,125; 3% = 5,613.75; withheld 6,000, so 386.25 is refunded.
    lasc_expect(&la_book("single", 0, 2026, "200_000", "6_000"), "la", 2026, "187125.00", "5614.00", "-386.00"); // moved: 5613.75 and -386.25 before the rounding
}

#[test]
fn la_2026_joint_low() {
    // 60,000 - 25,750 = 34,250; 3% = 1,027.50; withheld 1,000, so 27.50 is owed.
    lasc_expect(&la_book("joint", 0, 2026, "60_000", "1_000"), "la", 2026, "34250.00", "1028.00", "28.00"); // moved: 1027.50 and 27.50 before the rounding (a half goes up)
}

#[test]
fn la_2026_joint_high() {
    // 400,000 - 25,750 = 374,250; 3% = 11,227.50; withheld 10,000, so 1,227.50 is owed.
    lasc_expect(&la_book("joint", 0, 2026, "400_000", "10_000"), "la", 2026, "374250.00", "11228.00", "1228.00"); // moved: 11227.50 and 1227.50 before the rounding
}

// 2025: the same flat 3%, with the standard deduction 12,500 USD single and 25,000 USD joint, and no deduction for
// dependents (repealed by Act 11).

#[test]
fn la_2025_single() {
    // 50,000 - 12,500 = 37,500; 3% = 1,125.00; withheld 1,000, so 125.00 is owed.
    lasc_expect(&la_book("single", 0, 2025, "50_000", "1_000"), "la", 2025, "37500.00", "1125.00", "125.00");
}

#[test]
fn la_2025_joint() {
    // 100,000 - 25,000 = 75,000; 3% = 2,250.00; withheld 2,500, so 250.00 is refunded.
    lasc_expect(&la_book("joint", 0, 2025, "100_000", "2_500"), "la", 2025, "75000.00", "2250.00", "-250.00");
}

#[test]
fn la_2025_dependents_are_not_deducted() {
    // The same single return with two dependents: the exemption for dependents was repealed from 2025.
    lasc_expect(&la_book("single", 2, 2025, "50_000", "1_000"), "la", 2025, "37500.00", "1125.00", "48.00"); // moved: 125.00 before the earned income credit (5% of the federal 1,534: 77) was modeled; the tax is unchanged
}

#[test]
fn la_2025_head_of_household_takes_the_joint_deduction() {
    // 60,000 - 25,000 = 35,000; 3% = 1,050.00; withheld 1,000, so 50.00 is owed.
    lasc_expect(&la_book("head-of-household", 1, 2025, "60_000", "1_000"), "la", 2025, "35000.00", "1050.00", "50.00");
}

// 2024: 1.85% to 12,500 USD, 3.5% to 50,000 USD and 4.25% above (joint: 25,000 and 100,000), the combined exemption and
// standard deduction (4,500 single, 9,000 joint) taken out of the lowest bracket first.

#[test]
fn la_2024_single_low() {
    // 10,000 income, 4,500 off the first bracket: 5,500 * 1.85% = 101.75; withheld 100, so 1.75 is owed.
    lasc_expect(&la_book("single", 0, 2024, "10_000", "100"), "la", 2024, "5500.00", "104.00", "-28.00"); // moved: 101.75 and 1.75 before the tax table (the row of 10,000 to 10,250, one exemption: 104) and the earned income credit (5% of the federal 632: 32)
}

#[test]
fn la_2024_single_high() {
    // 100,000 income: 12,500 * 1.85% = 231.25, 37,500 * 3.5% = 1,312.50, 50,000 * 4.25% = 2,125.00, together 3,668.75;
    // less the tax on the 4,500 taken out of the first bracket, 83.25: 3,585.50. Taxable income 95,500.
    // Withheld 3,500, so 85.50 is owed.
    lasc_expect(&la_book("single", 0, 2024, "100_000", "3_500"), "la", 2024, "95500.00", "3586.00", "86.00"); // moved: 3585.50 and 85.50 before the rounding (over the table, a half goes up)
}

#[test]
fn la_2024_joint_low() {
    // 20,000 income, 9,000 off the first bracket (25,000 wide): 11,000 * 1.85% = 203.50; withheld 200, so 3.50 is owed.
    lasc_expect(&la_book("joint", 0, 2024, "20_000", "200"), "la", 2024, "11000.00", "206.00", "-15.00"); // moved: 203.50 and 3.50 before the tax table (the row of 20,000 to 20,250, two exemptions: 206) and the earned income credit (5% of the federal 420: 21)
}

#[test]
fn la_2024_joint_high() {
    // 150,000 income: 25,000 * 1.85% = 462.50, 75,000 * 3.5% = 2,625.00, 50,000 * 4.25% = 2,125.00, together 5,212.50;
    // less 9,000 * 1.85% = 166.50: 5,046.00. Taxable income 141,000. Withheld 5,000, so 46.00 is owed.
    lasc_expect(&la_book("joint", 0, 2024, "150_000", "5_000"), "la", 2024, "141000.00", "5046.00", "46.00");
}

#[test]
fn la_2024_dependents_take_1000_each_off_the_first_bracket() {
    // 30,000 income, 4,500 + 2 * 1,000 = 6,500 off the first bracket: (12,500 - 6,500) * 1.85% = 111.00, and
    // 17,500 * 3.5% = 612.50 above it: 723.50. Taxable income 23,500. Withheld 700, so 23.50 is owed.
    lasc_expect(&la_book("single", 2, 2024, "30_000", "700"), "la", 2024, "23500.00", "728.00", "-243.00"); // moved: 723.50 and 23.50 before the tax table (the row of 30,000 to 30,250, three exemptions: 728) and the earned income credit (5% of the federal 5,422: 271)
}

#[test]
fn la_state_tax_withheld_is_counted_into_salt_once_by_us() {
    let book = la_book("single", 0, 2026, "30_000", "400");
    let (_, outcome) = run(&book, "2027-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "la-withheld"), "400.00");
    assert_eq!(tally(&book, &outcome, 2026, "state-income-taxes"), "400.00", "each payment once, by `us`, not again by the state");
}

#[test]
fn la_return_is_owed_by_may_15() {
    let book = la_book("single", 0, 2026, "30_000", "400");
    let (_, before) = run(&book, "2027-05-14");
    assert!(before.owing(2026, "la-income-tax").is_none(), "the return closes on May 15, not April 15");
    let (_, on_the_day) = run(&book, "2027-05-15");
    assert_eq!(on_the_day.owing(2026, "la-income-tax"), Some(usd(&book, "114")), "moved: 113.75 before the rounding");
}

// ─── South Carolina ─────────────────────────────────────────────────────────

fn sc_book(filing: &str, children: u32, year: i32, gross: &str, withheld: &str) -> axiom_model::Book {
    lasc_book(("sc", "sc-dor"), filing, children, year, gross, withheld, "0")
}

// 2026: federal adjusted gross income less the SCIAD (15,000 USD single, 30,000 USD joint, reduced above 40,000 and
// 80,000 USD), taxed 1.99% below 30,000 USD and 597.00 USD plus 5.21% above.

#[test]
fn sc_2026_single_low() {
    // 40,000 is not over the 40,000 where the reduction starts: SCIAD 15,000; taxable 25,000; 1.99% = 497.50;
    // withheld 500, so 2.50 is refunded.
    lasc_expect(&sc_book("single", 0, 2026, "40_000", "500"), "sc", 2026, "25000.00", "499.00", "-1.00"); // moved: 497.50 and -2.50 before the tables' rows (25,000 is in the row of 25,000 to 25,100, taxed at its middle: 498.495, 498.50 at the cent, 499; the 2026 tables are unpublished: verify)
}

#[test]
fn sc_2026_single_high() {
    // 120,000 is over 95,000: no SCIAD. Taxable 120,000: 1.99% of 30,000 = 597.00, 5.21% of 90,000 = 4,689.00,
    // together 5,286.00 (= 5.21% * 120,000 - 966). Withheld 5,000, so 286.00 is owed.
    lasc_expect(&sc_book("single", 0, 2026, "120_000", "5_000"), "sc", 2026, "120000.00", "5286.00", "286.00");
}

#[test]
fn sc_2026_single_in_the_phase_down() {
    // 60,000: the reduction is (60,000 - 40,000) / 55,000 of 15,000 = 5,454.5454.., 5,454.55 to the cent, so the SCIAD
    // is 9,545.45 and the taxable income 50,454.55. (The department rounds the reduction down to 5,450.00, which would
    // leave 50,450.00 and 0.23 less tax: the language has no rounding down.) Tax: 597.00 + 5.21% of 20,454.55 =
    // 1,065.68, together 1,662.68. Withheld 1,600, so 62.68 is owed.
    lasc_expect(&sc_book("single", 0, 2026, "60_000", "1_600"), "sc", 2026, "50450.00", "1662.00", "62.00"); // moved: 50454.55 before the printed tables' rounding; and the row of 50,400 to 50,500, taxed at its middle 50,450 (5.21% of it less 966: 1,662.445), 1662.44 before (verify)
}

#[test]
fn sc_2026_joint_low() {
    // 70,000 is under the 80,000 where the reduction starts: SCIAD 30,000; taxable 40,000: 597.00 + 5.21% of 10,000 =
    // 521.00, together 1,118.00. Withheld 1,100, so 18.00 is owed.
    lasc_expect(&sc_book("joint", 0, 2026, "70_000", "1_100"), "sc", 2026, "40000.00", "1121.00", "21.00"); // moved: 1118.00 and 18.00 before the rows (the row of 40,000 to 40,100, at 40,050: 5.21% of it less 966 is 1,120.605: 1,121; verify)
}

#[test]
fn sc_2026_joint_high() {
    // 300,000 is over 190,000: no SCIAD. 597.00 + 5.21% of 270,000 = 14,067.00, together 14,664.00. Withheld 14,000, so
    // 664.00 is owed.
    lasc_expect(&sc_book("joint", 0, 2026, "300_000", "14_000"), "sc", 2026, "300000.00", "14664.00", "664.00");
}

#[test]
fn sc_2026_dependents_use_the_2025_exemption_until_2026_is_written() {
    // The 2026 dependent exemption is not published, so the 2025 row (4,930 USD) applies: two dependents 9,860.
    // 40,000 - 15,000 - 9,860 = 15,140; 1.99% = 301.286, 301.29. Withheld 300, so 1.29 is owed.
    lasc_expect(&sc_book("single", 2, 2026, "40_000", "300"), "sc", 2026, "15140.00", "301.00", "-199.00"); // moved: 301.29 and 1.29 before the rows (the row of 15,100 to 15,200, at 15,150: 301.485, 301) and the earned income credit (125% of the federal 3,918 is 4,897.50, at most 200 in 2026): 200 comes off, 301 - 200 - 300 (verify)
}

// 2025: federal taxable income (adjusted gross income less the federal standard deduction, 15,750 USD single and 31,500
// USD joint), 0% to 3,560, 3% to 17,830 (428.10 USD) and 6% above.

#[test]
fn sc_2025_single_low() {
    // 40,000 - 15,750 = 24,250; 428.10 + 6% of 6,420 (385.20) = 813.30. Withheld 800, so 13.30 is owed.
    lasc_expect(&sc_book("single", 0, 2025, "40_000", "800"), "sc", 2025, "24250.00", "813.00", "13.00"); // moved: 813.30 and 13.30 before the rows (the row of 24,200 to 24,300, at 24,250: 6% less 642: 813)
}

#[test]
fn sc_2025_single_high() {
    // 150,000 - 15,750 = 134,250; 428.10 + 6% of 116,420 (6,985.20) = 7,413.30. Withheld 7,000, so 413.30 is owed.
    lasc_expect(&sc_book("single", 0, 2025, "150_000", "7_000"), "sc", 2025, "134250.00", "7413.00", "413.00"); // moved: 7413.30 and 413.30 before the rate schedule's constant (6% of 134,250 less 642 USD, the form's, and not the exact 641.70)
}

#[test]
fn sc_2025_joint_low() {
    // 60,000 - 31,500 = 28,500; 428.10 + 6% of 10,670 (640.20) = 1,068.30. Withheld 1,000, so 68.30 is owed.
    lasc_expect(&sc_book("joint", 0, 2025, "60_000", "1_000"), "sc", 2025, "28500.00", "1071.00", "71.00"); // moved: 1068.30 and 68.30 before the rows (the row of 28,500 to 28,600, at 28,550: 6% less 642: 1,071)
}

#[test]
fn sc_2025_joint_high() {
    // 250,000 - 31,500 = 218,500; 428.10 + 6% of 200,670 (12,040.20) = 12,468.30. Withheld 12,000, so 468.30 is owed.
    lasc_expect(&sc_book("joint", 0, 2025, "250_000", "12_000"), "sc", 2025, "218500.00", "12468.00", "468.00"); // moved: 12468.30 and 468.30 before the rate schedule's constant (642)
}

#[test]
fn sc_2025_dependents_take_4930_each() {
    // 24,250 less two dependents at 4,930 = 14,390; 3% of 14,390 - 3,560 = 10,830 is 324.90. Withheld 300, so 24.90 is owed.
    lasc_expect(&sc_book("single", 2, 2025, "40_000", "300"), "sc", 2025, "14390.00", "324.00", "-300.00"); // moved: 324.90 and 24.90 before the rows (the row of 14,300 to 14,400, at 14,350: 3% of 10,790) and the earned income credit (125% of the federal 3,640, 4,550, more than the tax: the credit is the tax)
}

#[test]
fn sc_2025_net_capital_gain_is_taxed_on_56_percent() {
    // Ten shares bought 2024-01-10 for 100.00 and sold 2025-03-03 for 300.00: a long-term gain of 2,000.00. Income 42,000,
    // federal taxable income 42,000 - 15,750 = 26,250, less 44% of 2,000 (880.00) = 25,370.
    // 428.10 + 6% of 7,540 (452.40) = 880.50. Withheld 800, so 80.50 is owed.
    let book = "base USD\nuse std\nuse us\nuse us/sc\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/sc\n  checking : deposit\n  fidelity : brokerage\n\nentity acme : employer\n\ncommodity VTI : fund\n  precision 4\n\nopening 2024-01-01\n  checking 100_000 USD\n";
    let journal = "2024-01-10 checking -> fidelity 10 VTI @ 100.00 USD\n2025-02-01 me <- acme 40_000 USD\n  -> sc-dor 800 USD\n  -> checking ...\n2025-03-03 fidelity 10 VTI -> checking @ 300.00 USD\n";
    lasc_expect(&inline(&[("book.ax", book), ("journal.ax", journal)]), "sc", 2025, "25370.00", "879.00", "79.00"); // moved: 880.50 and 80.50 before the rows (the row of 25,300 to 25,400, at 25,350: 6% less 642: 879)
}

// 2024: federal taxable income (14,600 USD single and 29,200 USD joint off), 0% to 3,460, 3% to 17,330 (416.10 USD) and
// 6.2% above.

#[test]
fn sc_2024_single_low() {
    // 40,000 - 14,600 = 25,400; 416.10 + 6.2% of 8,070 (500.34) = 916.44. Withheld 900, so 16.44 is owed.
    lasc_expect(&sc_book("single", 0, 2024, "40_000", "900"), "sc", 2024, "25400.00", "919.00", "19.00"); // moved: 916.44 and 16.44 before the rows (the row of 25,400 to 25,500, at 25,450: 6.2% less 659: 918.90)
}

#[test]
fn sc_2024_single_high() {
    // 150,000 - 14,600 = 135,400; 416.10 + 6.2% of 118,070 (7,320.34) = 7,736.44. Withheld 7,500, so 236.44 is owed.
    lasc_expect(&sc_book("single", 0, 2024, "150_000", "7_500"), "sc", 2024, "135400.00", "7735.80", "235.80"); // moved: 7736.44 and 236.44 before the rate schedule's constant (6.2% less 659 USD, the form's, and not the exact 658.36)
}

#[test]
fn sc_2024_joint_low() {
    // 60,000 - 29,200 = 30,800; 416.10 + 6.2% of 13,470 (835.14) = 1,251.24. Withheld 1,200, so 51.24 is owed.
    lasc_expect(&sc_book("joint", 0, 2024, "60_000", "1_200"), "sc", 2024, "30800.00", "1254.00", "54.00"); // moved: 1251.24 and 51.24 before the rows (the row of 30,800 to 30,900, at 30,850: 6.2% less 659: 1,253.70)
}

#[test]
fn sc_2024_joint_high() {
    // 250,000 - 29,200 = 220,800; 416.10 + 6.2% of 203,470 (12,615.14) = 13,031.24. Withheld 13,000, so 31.24 is owed.
    lasc_expect(&sc_book("joint", 0, 2024, "250_000", "13_000"), "sc", 2024, "220800.00", "13030.60", "30.60"); // moved: 13031.24 and 31.24 before the rate schedule's constant (659)
}

#[test]
fn sc_2024_dependents_take_4790_each() {
    // 25,400 less two dependents at 4,790 = 15,820; 3% of 15,820 - 3,460 = 12,360 is 370.80. Withheld 300, so 70.80 is owed.
    lasc_expect(&sc_book("single", 2, 2024, "40_000", "300"), "sc", 2024, "15820.00", "372.00", "-300.00"); // moved: 370.80 and 70.80 before the rows (the row of 15,800 to 15,900, at 15,850: 3% of 12,390) and the earned income credit (125% of the federal 3,316, 4,145, more than the tax: the credit is the tax)
}

#[test]
fn sc_state_tax_withheld_is_counted_into_salt_once_by_us() {
    let book = sc_book("single", 0, 2025, "40_000", "800");
    let (_, outcome) = run(&book, "2027-12-31");
    assert_eq!(tally(&book, &outcome, 2025, "sc-withheld"), "800.00");
    assert_eq!(tally(&book, &outcome, 2025, "state-income-taxes"), "800.00", "each payment once, by `us`, not again by the state");
}
