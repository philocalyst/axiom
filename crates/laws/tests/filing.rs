//! The five filing statuses of the Internal Revenue Code, each worked by hand on a small book against the figures `us`
//! sources from the IRS (Rev. Proc. 2023-34, 2024-40 and 2025-32, and the statutes for the fixed amounts).


use axiom_syntax::Severity;
use axiom_testkit::*;

/// One resident filing as `status`, with `wages` of pay and the extra `journal`, in a book that opens on 2024-01-01.
fn build(status: &str, extra: &str, journal: &str) -> axiom_model::Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\nentity me : person\n  born 1988-04-12\n  filing {status}\n  lives us\n  checking : deposit\n  fidelity : brokerage\n{extra}\n\
         entity acme : employer\nentity bank-x : bank\nentity buyer : org\n\ncommodity VTI : fund\n  precision 4\n\nopening 2024-01-01\n  checking 100_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

fn money(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, year: i32, name: &str) -> String {
    tally(book, outcome, year, name)
}

/// 150,000 USD of pay on 2026-03-01 and 10,000 USD of interest on 2026-06-30.
const PAY_AND_INTEREST: &str = "2026-03-01 checking <- acme 150_000 USD #wages\n2026-06-30 checking <- bank-x 10_000 USD #interest\n";

/// The 2026 return of the same pay and interest, for a status: (deduction, taxable income, income tax, net investment income tax).
fn return_2026(status: &str) -> (String, String, String, String, Option<axiom_core::Qty>) {
    let book = build(status, "", PAY_AND_INTEREST);
    let (_, outcome) = run(&book, "2027-04-16");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect();
    assert!(faults.is_empty(), "{status}: {faults:?}");
    (
        money(&book, &outcome, 2026, "deductions"),
        money(&book, &outcome, 2026, "taxable-income"),
        money(&book, &outcome, 2026, "income-tax"),
        money(&book, &outcome, 2026, "other-taxes"),
        outcome.owing(2026, "federal-income-tax"),
    )
}

fn check(status: &str, deduction: &str, taxable: &str, tax: &str, niit: &str) {
    let (d, t, x, n, _) = return_2026(status);
    assert_eq!((d.as_str(), t.as_str(), x.as_str(), n.as_str()), (deduction, taxable, tax, niit), "{status}");
}

// The pay is 150,000 USD and the interest 10,000 USD: adjusted gross income 160,000 USD, whatever the status.

#[test]
fn single_pays_on_the_single_table_and_owes_no_investment_tax_below_200000() {
    // Rev. Proc. 2025-32 table 3: 17,966 USD at 105,700 USD, then 24% of the excess. 160,000 - 16,100 = 143,900;
    // 17,966 + 24% of 38,200 (9,168) = 27,134.
    check("single", "16100.00", "143900.00", "27134.00", "none");
}

#[test]
fn a_joint_return_has_double_the_deduction_and_brackets() {
    // Table 1: 11,600 USD at 100,800 USD, then 22% of the excess. 160,000 - 32,200 = 127,800; 11,600 + 22% of 27,000
    // (5,940) = 17,540. No investment tax below 250,000.
    check("joint", "32200.00", "127800.00", "17540.00", "none");
}

#[test]
fn a_surviving_spouse_files_on_the_joint_figures() {
    check("surviving-spouse", "32200.00", "127800.00", "17540.00", "none");
}

#[test]
fn head_of_household_has_its_own_deduction_and_brackets() {
    // Table 2: 16,155 USD at 105,700 USD, then 24% of the excess. 160,000 - 24,150 = 135,850; 1,770 + 12% of 49,750
    // (5,970) + 22% of 38,250 (8,415) + 24% of 30,150 (7,236) = 23,391. Head of household's investment tax starts at 200,000.
    check("head-of-household", "24150.00", "135850.00", "23391.00", "none");
}

#[test]
fn married_filing_separately_pays_the_single_brackets_and_the_investment_tax_from_125000() {
    // Table 4 is table 3 up to 384,350 USD: the same 27,134 USD on the same 143,900 USD. The net investment income tax
    // (IRC §1411(b)) starts at 125,000 USD: the 10,000 USD of interest is under the 35,000 USD above it, so 3.8% of
    // 10,000 = 380. The additional Medicare tax (IRC §3101(b)(2)) starts at 125,000 USD of pay as well: 0.9% of the
    // 25,000 USD over it = 225. The two are the other taxes: 605.
    let (deduction, taxable, tax, other, owed) = return_2026("separate");
    assert_eq!((deduction.as_str(), taxable.as_str(), tax.as_str(), other.as_str()), ("16100.00", "143900.00", "27134.00", "605.00"));
    assert_eq!(owed.map(|q| q.display(2).to_string()), Some("27739.00".to_owned()), "27,134 + 605 owed on April 15");
}

#[test]
fn the_separate_brackets_end_sooner_than_the_single_ones() {
    // 2026, 400,000 USD of pay: separate 37% starts at 384,350, single at 640,600.
    // taxable 400,000 - 16,100 = 383,900, under 384,350, so still in the 35% line of Rev. Proc. 2025-32 table 4:
    // 58,448 + 35% of (383,900 - 256,225 = 127,675) = 58,448 + 44,686.25 = 103,134.25.
    let book = build("separate", "", "2026-03-01 checking <- acme 400_000 USD #wages\n");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(money(&book, &outcome, 2026, "taxable-income"), "383900.00");
    assert_eq!(money(&book, &outcome, 2026, "income-tax"), "103134.25");
    // 400,550 of pay is 384,450 taxable, 100 above 384,350 and so at 37%.
    let book = book_with_pay("separate", "400_550");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(money(&book, &outcome, 2026, "taxable-income"), "384450.00");
    // 103,291.75 + 37% of (384,450 - 384,350 = 100) = 103,328.75
    assert_eq!(money(&book, &outcome, 2026, "income-tax"), "103328.75");
}

fn book_with_pay(status: &str, pay: &str) -> axiom_model::Book {
    build(status, "", &format!("2026-03-01 checking <- acme {pay} USD #wages\n"))
}

// 2025: the standard deduction of Public Law 119-21 and the brackets of Rev. Proc. 2024-40, for each status.

#[test]
fn each_status_takes_its_standard_deduction_in_2024_2025_and_2026() {
    let expected = [
        ("single", ["14600.00", "15750.00", "16100.00"]),
        ("joint", ["29200.00", "31500.00", "32200.00"]),
        ("separate", ["14600.00", "15750.00", "16100.00"]),
        ("head-of-household", ["21900.00", "23625.00", "24150.00"]),
        ("surviving-spouse", ["29200.00", "31500.00", "32200.00"]),
    ];
    for (status, deductions) in expected {
        let journal = "2024-03-01 checking <- acme 60_000 USD #wages\n2025-03-01 checking <- acme 60_000 USD #wages\n2026-03-01 checking <- acme 60_000 USD #wages\n";
        let book = build(status, "", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        let got: Vec<String> = [2024, 2025, 2026].iter().map(|y| money(&book, &outcome, *y, "deductions")).collect();
        assert_eq!(got, deductions, "{status}");
    }
}

#[test]
fn head_of_household_2025_and_the_separate_2024_returns_match_their_tables() {
    // 2025 head of household, 70,000 USD of pay: taxable 70,000 - 23,625 = 46,375; Rev. Proc. 2024-40 table 2: 1,700 USD
    // at 17,000 USD, then 12%: 1,700 + 12% of 29,375 (3,525) = 5,225.
    let book = build("head-of-household", "", "2025-03-01 checking <- acme 70_000 USD #wages\n");
    let (_, outcome) = run(&book, "2026-04-16");
    assert_eq!((money(&book, &outcome, 2025, "taxable-income"), money(&book, &outcome, 2025, "income-tax")), ("46375.00".into(), "5225.00".into()));
    // 2024 married filing separately, 120,000 USD of pay: taxable 120,000 - 14,600 = 105,400; Rev. Proc. 2023-34 table 4:
    // 17,168.50 USD at 100,525 USD, then 24% of the excess: 5,426 + 22% of (100,525 - 47,150 = 53,375) is 17,168.50;
    // 17,168.50 + 24% of 4,875 (1,170) = 18,338.50.
    let book = build("separate", "", "2024-03-01 checking <- acme 120_000 USD #wages\n");
    let (_, outcome) = run(&book, "2025-04-16");
    assert_eq!((money(&book, &outcome, 2024, "taxable-income"), money(&book, &outcome, 2024, "income-tax")), ("105400.00".into(), "18338.50".into()));
}

#[test]
fn the_capital_gains_brackets_are_by_status() {
    // 2026, 80,000 USD of long-term gain and nothing else: taxable 80,000 - deduction. The 0% rate runs to 98,900 joint,
    // 66,200 head of household and 49,450 single or separate (Rev. Proc. 2025-32 §4.03), and 15% above.
    //   single: 80,000 - 16,100 = 63,900: 49,450 at 0%, 14,450 at 15% = 2,167.50
    //   head of household: 80,000 - 24,150 = 55,850: all under 66,200 = 0
    //   joint, surviving spouse: 80,000 - 32,200 = 47,800 = 0
    let journal = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2026-03-02 fidelity 100 VTI -> checking @ 900.00 USD\n";
    for (status, tax) in [("single", "2167.50"), ("separate", "2167.50"), ("head-of-household", "none"), ("joint", "none"), ("surviving-spouse", "none")] {
        let book = build(status, "", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        assert_eq!(money(&book, &outcome, 2026, "long-term-gains"), "80000.00", "{status}: 90,000 sold for 10,000 bought");
        assert_eq!(money(&book, &outcome, 2026, "income-tax"), tax, "{status}");
    }
}

#[test]
fn a_net_capital_loss_lowers_income_by_3000_and_by_1500_on_a_separate_return() {
    // 2025, 60,000 USD of pay and 6,000 USD of long-term loss (100 VTI bought at 100 on 2024-02-01, sold at 40).
    let journal = "2024-02-01 checking -> fidelity 100 VTI @ 100.00 USD\n2025-03-02 fidelity 100 VTI -> checking @ 40.00 USD\n2025-03-03 checking <- acme 60_000 USD #wages\n";
    let cases = [
        // (status, agi, carried to 2026, income tax)
        ("single", "57000.00", "3000.00", "4711.50"),
        ("separate", "58500.00", "4500.00", "4891.50"),
    ];
    for (status, agi, carried, tax) in cases {
        let book = build(status, "", journal);
        let (_, outcome) = run(&book, "2026-04-16");
        assert_eq!(money(&book, &outcome, 2025, "agi"), agi, "{status}");
        assert_eq!(money(&book, &outcome, 2025, "long-loss-carried"), carried, "{status}");
        // 15,750 deduction: single 41,250 taxable is 1,192.50 + 12% of 29,325 (3,519); separate 42,750 is 1,192.50 + 12% of 30,825 (3,699).
        assert_eq!(money(&book, &outcome, 2025, "income-tax"), tax, "{status}");
    }
    // Head of household and the others have the full 3,000.
    for status in ["head-of-household", "joint", "surviving-spouse"] {
        let book = build(status, "", journal);
        let (_, outcome) = run(&book, "2026-04-16");
        assert_eq!(money(&book, &outcome, 2025, "agi"), "57000.00", "{status}");
    }
}

#[test]
fn the_home_sale_exclusion_is_500000_only_on_a_joint_return() {
    // A home bought for 100,000 on 2024-01-10 and sold for 500,000 on 2026-03-01, held over two years: 400,000 USD of gain.
    let extra = "asset house : home\n";
    let journal = "2024-01-10 checking -> buyer 100_000 USD #purchase of house\n2026-03-01 checking <- buyer 500_000 USD #sale of house\n";
    for (status, taxed) in [("single", "150000.00"), ("separate", "150000.00"), ("head-of-household", "150000.00"), ("surviving-spouse", "150000.00"), ("joint", "none")] {
        let book = build(status, extra, journal);
        let (_, outcome) = run(&book, "2027-04-16");
        assert_eq!(money(&book, &outcome, 2026, "long-term-gains"), taxed, "{status}: 400,000 USD less the 250,000 USD (500,000 USD joint) of IRC §121");
    }
}

#[test]
fn the_state_and_local_tax_cap_is_half_on_a_separate_return_and_shrinks_with_income_from_2025() {
    // 2026: 30,000 USD of property tax paid on 2026-04-01; wages set the adjusted gross income.
    let property = |status: &str, pay: &str| {
        let book = build(status, "", &format!("2026-03-01 checking <- acme {pay} USD #wages\n2026-04-01 checking -> buyer 30_000 USD #property-tax\n"));
        let (_, outcome) = run(&book, "2027-04-16");
        money(&book, &outcome, 2026, "itemized")
    };
    // under the threshold: the cap itself, 40,400 USD (20,200 separate; 30,000 is under the first, over the second)
    assert_eq!(property("single", "200_000"), "30000.00");
    assert_eq!(property("separate", "200_000"), "20200.00");
    // 605,000 USD of income, 100,000 above 505,000: 40,400 - 30,000 = 10,400, the cap below 30,000
    assert_eq!(property("single", "605_000"), "10400.00");
    assert_eq!(property("head-of-household", "605_000"), "10400.00");
    // far above: the floor, 10,000 USD (5,000 separate), and in the 37% bracket (768,700 USD joint, 384,350 USD separate) the
    // itemized deductions are reduced by 2/37 of themselves (IRC §68), counted as `itemized-reduction`: 540.54, and 270.27
    assert_eq!(property("joint", "800_000"), "10000.00");
    assert_eq!(property("separate", "800_000"), "5000.00");
    let reduction = |status: &str, pay: &str| {
        let book = build(status, "", &format!("2026-03-01 checking <- acme {pay} USD #wages\n2026-04-01 checking -> buyer 30_000 USD #property-tax\n"));
        let (_, outcome) = run(&book, "2027-04-16");
        money(&book, &outcome, 2026, "itemized-reduction")
    };
    assert_eq!(reduction("joint", "800_000"), "540.54");
    assert_eq!(reduction("separate", "800_000"), "270.27");
    assert_eq!(reduction("single", "605_000"), "none");
    // the cap of 2024 does not shrink: 10,000 USD at 700,000 USD of income
    let book = build("single", "", "2024-03-01 checking <- acme 700_000 USD #wages\n2024-04-01 checking -> buyer 30_000 USD #property-tax\n");
    let (_, outcome) = run(&book, "2025-04-16");
    assert_eq!(money(&book, &outcome, 2024, "itemized"), "10000.00");
}

#[test]
fn a_status_without_a_year_of_figures_is_a_fault_not_a_zero() {
    // 2023 has no rows for any status.
    let book = build("separate", "", "2023-03-01 checking <- acme 60_000 USD #wages\n");
    let (_, outcome) = run(&book, "2024-04-16");
    assert!(outcome.tally(2023, "income-tax").is_none(), "no tax is figured from no table");
    let said: Vec<&str> = outcome.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert!(said.iter().any(|m| m.contains("no row of `standard-deduction` for 2023 separate")), "{said:?}");
}
