//! The premium tax credit (IRC §36B; Form 8962), each figure worked by hand from the sources `us` cites: the poverty line of the year
//! before by the size of the family, the household income as a whole percent of it, the applicable figure of the table of the year
//! (Revenue Procedures 2023-29, 2024-35 and 2025-25), the contribution to the dollar, the credit of each month, and the repayment of
//! advance payments with the limit of the year, which Public Law 119-21 §71305 removes from 2026.
//!
//! The resident is single and born in 1980; her policy has an enrollment premium of 600 USD a month, a benchmark of 700 USD and an
//! advance payment of 400 USD (4,800 USD a year) unless a test says otherwise. Her household income is her pay: nothing else is taxable.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

const POLICY: &str = "asset plan : marketplace-policy\n  premium 600 USD\n  benchmark 700 USD\n  advance 400 USD\n";

/// A book of one resident under `us`, filing as `status`, with her policy and what else is declared in `rest`.
fn build(status: &str, rest: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\n\
         entity me : person\n  born 1980-04-12\n  filing {status}\n  lives us\n  checking : deposit\n\
         entity acme : employer\nentity insurer : health-insurer\n\n{rest}\n\
         opening 2023-12-31\n  checking 5_000_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

fn year(book: &Book) -> Outcome {
    let (_, outcome) = run(book, "2027-04-16");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect();
    assert!(faults.is_empty(), "{faults:?}");
    outcome
}

fn figures(book: &Book, outcome: &Outcome, year: i32, expected: &[(&str, &str)]) {
    for (name, want) in expected {
        assert_eq!(tally(book, outcome, year, name), *want, "{name} in {year}");
    }
}

fn pay(year: i32, amount: u32) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

#[test]
fn the_credit_is_the_benchmark_less_the_contribution_and_what_it_comes_to_over_the_advance_payments_is_refundable() {
    let book = build("single", POLICY, &pay(2025, 40_000));
    let outcome = year(&book);
    // The poverty line for one in 2025 is 15,060 USD (the guideline of 2024); 40,000 / 15,060 is 265.6%: 265. The table of 2025 at
    // 265% is 4% + 2% × (265 - 250) / 50 = 4.6%; the contribution is 40,000 × 0.046 = 1,840 USD, 153 USD a month (153.33). Each month's
    // credit is the smaller of the premium (600) and the benchmark less the contribution (700 - 153 = 547): 547, and 6,564 for the year.
    // The advance payments were 4,800 USD, so 1,764 USD is paid beyond the tax.
    figures(&book, &outcome, 2025, &[
        ("premium-household-income", "40000.00"),
        ("poverty-line", "15060.00"),
        ("poverty-percent", "265"),
        ("premium-contribution", "1840.00"),
        ("premium-tax-credit", "6564.00"),
        ("advance-premium-credit", "4800.00"),
        ("net-premium-tax-credit", "1764.00"),
        ("refundable-credits", "1764.00"),
        ("excess-advance-repayment", "none"),
    ]);
}

#[test]
fn advance_payments_over_the_credit_are_repaid_up_to_the_limit_of_the_year() {
    // 7,200 USD of advance payments (600 a month) against a credit of 6,564 USD: 636 USD over, under the 975 USD a single return
    // repays between 200% and 300% of the poverty line in 2025 (Rev. Proc. 2024-40 §3.07). It is an other tax.
    let policy = POLICY.replace("advance 400 USD", "advance 600 USD");
    let book = build("single", &policy, &pay(2025, 40_000));
    let outcome = year(&book);
    figures(&book, &outcome, 2025, &[("premium-tax-credit", "6564.00"), ("advance-premium-credit", "7200.00"), ("net-premium-tax-credit", "none"), ("excess-advance-repayment", "636.00"), ("other-taxes", "636.00")]);
    // 60,000 USD of pay: 398%, the table at 398% is 6% + 2.5% × 98 / 100 = 8.45%; 60,000 × 0.0845 = 5,070 USD, 422.50 a month:
    // 423 (a half goes up). The credit of a month is 700 - 423 = 277 and the year's 3,324 USD; 7,200 - 3,324 = 3,876 USD over, but a
    // single return repays 1,625 USD at most between 300% and 400%.
    let book = build("single", &policy, &pay(2025, 60_000));
    figures(&book, &year(&book), 2025, &[("poverty-percent", "398"), ("premium-contribution", "5070.00"), ("premium-tax-credit", "3324.00"), ("excess-advance-repayment", "1625.00")]);
    // 70,000 USD of pay is over 400% (464%, coded 401): the figure is 8.5% as the table of 2025 has it, 5,950 USD, 496 USD a month
    // (495.83); the credit is 700 - 496 = 204 a month, 2,448 USD; the 4,752 USD over it are all repaid, with no limit.
    let book = build("single", &policy, &pay(2025, 70_000));
    figures(&book, &year(&book), 2025, &[("poverty-percent", "401"), ("premium-contribution", "5950.00"), ("premium-tax-credit", "2448.00"), ("excess-advance-repayment", "4752.00")]);
}

#[test]
fn the_family_is_the_filers_and_the_dependents_and_the_limit_of_a_head_of_household_is_the_larger_one() {
    let kid = "entity kid : person\n  born 2020-05-05\n  claimed-by me\n";
    let policy = POLICY.replace("premium 600 USD", "premium 700 USD").replace("benchmark 700 USD", "benchmark 800 USD").replace("advance 400 USD", "advance 0 USD");
    // A head of household with a child: two in the family, a poverty line of 15,060 + 5,380 = 20,440 USD. 50,000 / 20,440 is 244.6%:
    // 244; the figure 2% + 2% × 44 / 50 = 3.76%; 1,880 USD; 156.67 a month: 157. The credit of a month is the smaller of 700 and
    // 800 - 157 = 643: 643, 7,716 USD, with no advance payments to take from it.
    let book = build("head-of-household", &format!("{kid}{policy}"), &pay(2025, 50_000));
    figures(&book, &year(&book), 2025, &[("poverty-line", "20440.00"), ("poverty-percent", "244"), ("premium-contribution", "1880.00"), ("premium-tax-credit", "7716.00"), ("net-premium-tax-credit", "7716.00")]);
    // 40,000 USD of pay is 195%: 2% × 45 / 50 = 1.8%, 720 USD, 60 USD a month. The credit is the premium's 700 (the benchmark less 60 is
    // 740), 8,400 USD; 800 USD a month of advance payments is 9,600 USD, 1,200 USD over; under 200% a head of household repays 750 USD
    // at most, as any filing status but a single return does.
    let policy = policy.replace("advance 0 USD", "advance 800 USD");
    let book = build("head-of-household", &format!("{kid}{policy}"), &pay(2025, 40_000));
    figures(&book, &year(&book), 2025, &[("poverty-percent", "195"), ("premium-tax-credit", "8400.00"), ("excess-advance-repayment", "750.00")]);
}

#[test]
fn there_is_no_credit_under_100_percent_of_the_poverty_line_or_for_a_married_person_filing_separately() {
    // 10,000 USD of pay is 66% of the poverty line: no credit, and the 4,800 USD of advance payments are repaid up to 375 USD, the limit
    // of a single return under 200% in 2025.
    let book = build("single", POLICY, &pay(2025, 10_000));
    figures(&book, &year(&book), 2025, &[("poverty-percent", "66"), ("premium-tax-credit", "none"), ("excess-advance-repayment", "375.00")]);
    // Married, filing separately: no credit at 265% either, and the advance payments are repaid up to 1,950 USD (200% to 300%, any
    // filing status but a single return).
    let book = build("separate", POLICY, &pay(2025, 40_000));
    let outcome = year(&book);
    figures(&book, &outcome, 2025, &[("premium-tax-credit", "none"), ("excess-advance-repayment", "1950.00")]);
    assert!(outcome.diagnostics.iter().any(|d| d.severity == Severity::Warning && d.message.contains("filing separately")));
}

#[test]
fn the_benchmark_and_the_premium_change_by_month() {
    // The benchmark rises to 800 USD on July 1: the credit of a month is 547 until June (700 - 153), and the smaller of 600 and
    // 800 - 153 = 647 afterwards: 600. 6 × 547 + 6 × 600 = 6,882 USD.
    let book = build("single", POLICY, &format!("{}2025-07-01 plan now benchmark 800 USD\n", pay(2025, 40_000)));
    figures(&book, &year(&book), 2025, &[("premium-tax-credit", "6882.00"), ("advance-premium-credit", "4800.00")]);
    // A policy that ends in September (the dated line sets its figures to nothing): 9 months of 547 USD, 3,600 USD of advance payments.
    let ended = "2025-10-01 plan now premium 0 USD\n2025-10-01 plan now benchmark 0 USD\n2025-10-01 plan now advance 0 USD\n";
    let book = build("single", POLICY, &format!("{}{ended}", pay(2025, 40_000)));
    figures(&book, &year(&book), 2025, &[("premium-tax-credit", "4923.00"), ("advance-premium-credit", "3600.00")]);
}

#[test]
fn a_policy_in_alaska_is_measured_against_its_higher_poverty_line() {
    let policy = POLICY.replace("advance 400 USD", "advance 400 USD\n  area alaska");
    // 18,810 USD for one in 2025. 40,000 / 18,810 is 212.6%: 212; the figure 2% + 2% × 12 / 50 = 2.48%; 992 USD; 82.67 a month:
    // 83. The credit of a month is the premium's 600 (the benchmark less 83 is 617): 7,200 USD.
    let book = build("single", &policy, &pay(2025, 40_000));
    figures(&book, &year(&book), 2025, &[("poverty-line", "18810.00"), ("poverty-percent", "212"), ("premium-contribution", "992.00"), ("premium-tax-credit", "7200.00")]);
}

// ─── 2024 and 2026 ──────────────────────────────────────────────────────────

#[test]
fn the_year_2024_uses_the_poverty_line_of_2023_and_the_same_table_and_limits_as_2025() {
    // 14,580 USD: 40,000 / 14,580 is 274.3%: 274; 4% + 2% × 24 / 50 = 4.96%; 1,984 USD; 165.33 a month: 165. The credit of a month
    // is 700 - 165 = 535, 6,420 USD; 1,620 USD beyond the 4,800 of the advance payments.
    let book = build("single", POLICY, &pay(2024, 40_000));
    figures(&book, &year(&book), 2024, &[("poverty-line", "14580.00"), ("poverty-percent", "274"), ("premium-contribution", "1984.00"), ("premium-tax-credit", "6420.00"), ("net-premium-tax-credit", "1620.00")]);
    // Over the premium, 2024's limit for 200% to 300% is 950 USD for a single return (Rev. Proc. 2023-34 §3.07).
    let policy = POLICY.replace("advance 400 USD", "advance 600 USD");
    let book = build("single", &policy, &pay(2024, 40_000));
    figures(&book, &year(&book), 2024, &[("premium-tax-credit", "6420.00"), ("excess-advance-repayment", "780.00")]);
    let policy = POLICY.replace("advance 400 USD", "advance 700 USD");
    let book = build("single", &policy, &pay(2024, 40_000));
    figures(&book, &year(&book), 2024, &[("premium-tax-credit", "6420.00"), ("excess-advance-repayment", "950.00")]);
}

#[test]
fn the_year_2026_has_the_table_without_the_enhancement_a_limit_of_400_percent_and_no_limit_on_the_repayment() {
    // 15,650 USD (the guideline of 2025): 40,000 / 15,650 is 255.6%: 255; the table of 2026 at 255%: 8.44% + 1.52% × 5 / 50 = 8.592%,
    // 8.59% to four places; 3,436 USD; 286.33 a month: 286. The credit of a month is 700 - 286 = 414 (the premium is 600), 4,968 USD;
    // 168 USD beyond the 4,800 of advance payments.
    let book = build("single", POLICY, &pay(2026, 40_000));
    figures(&book, &year(&book), 2026, &[("poverty-line", "15650.00"), ("poverty-percent", "255"), ("premium-contribution", "3436.00"), ("premium-tax-credit", "4968.00"), ("net-premium-tax-credit", "168.00")]);
    // 70,000 USD is 447% of it, over 400%: no credit, and the 4,800 USD are all repaid.
    let book = build("single", POLICY, &pay(2026, 70_000));
    figures(&book, &year(&book), 2026, &[("poverty-percent", "401"), ("premium-tax-credit", "none"), ("excess-advance-repayment", "4800.00")]);
    // 62,600 USD is exactly 400%: the credit is allowed at 9.96%, 6,234.96 USD to the dollar 6,235, 519.58 a month: 520; the credit of a
    // month is 700 - 520 = 180, 2,160 USD, and the 2,640 USD over it are repaid whole, there being no limit from 2026 (Public Law
    // 119-21 §71305), where 2025 would have stopped at 1,625 USD.
    let book = build("single", POLICY, &pay(2026, 62_600));
    figures(&book, &year(&book), 2026, &[("poverty-percent", "400"), ("premium-contribution", "6235.00"), ("premium-tax-credit", "2160.00"), ("excess-advance-repayment", "2640.00")]);
    // Below 133% of the poverty line the figure is 2.10% alone: 20,000 USD is 127% of 15,650, a contribution of 420 USD, 35 a month.
    let book = build("single", POLICY, &pay(2026, 20_000));
    figures(&book, &year(&book), 2026, &[("poverty-percent", "127"), ("premium-contribution", "420.00"), ("premium-tax-credit", "7200.00")]);
    // At 143% the band of 133% to 150% begins: 3.14% + 1.05% × 10 / 17 = 3.7576%, 3.76% to four places; 22,500 × 0.0376 = 846 USD,
    // 70.50 a month: 71. The credit is the premium's 600 a month, 7,200 USD. With 12,000 USD of advance payments the 4,800 USD over
    // it are repaid whole in 2026, where a single return under 200% of the poverty line repaid 375 USD at most in 2025.
    let policy = POLICY.replace("advance 400 USD", "advance 1000 USD");
    let book = build("single", &policy, &pay(2026, 22_500));
    figures(&book, &year(&book), 2026, &[("poverty-percent", "143"), ("premium-contribution", "846.00"), ("premium-tax-credit", "7200.00"), ("excess-advance-repayment", "4800.00")]);
}
