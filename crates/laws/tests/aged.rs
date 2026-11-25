//! The additional standard deduction for age 65 and for blindness (IRC §63(f)) and the deduction for seniors of 2025 to
//! 2028 (IRC §151(d)(5)(C)), each worked by hand against the figures `us` sources from the revenue procedures and the
//! statute. A person is 65 for the year if born before January 2 sixty-four years before it.


use axiom_syntax::Severity;
use axiom_testkit::*;

/// One person filing as `status` with `wages` paid on the first of March of each of `years`, born `born`; `more` is
/// written under the person (`blind true`).
fn person(status: &str, born: &str, more: &str, years: &[i32], wages: &str, extra: &str) -> axiom_model::Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\nentity me : person\n  born {born}\n  filing {status}\n{more}  lives us\n  checking : deposit\nentity acme : employer\nentity buyer : org\n\n"
    );
    let pay: String = years.iter().map(|y| format!("{y}-03-01 checking <- acme {wages} USD #wages\n")).collect();
    inline(&[("book.ax", &format!("{head}{pay}{extra}"))])
}

/// A household of two, joint, under `us`, each member born as given and `more` written under the second; the pay arrives in
/// their joint account.
fn pair(first: &str, second: &str, more: &str, wages: &str) -> axiom_model::Book {
    let book = format!(
        "base USD\nuse std\nuse us\n\nentity family : household\n  filing joint\n  lives us\n\
         entity me : person\n  born {first}\n  member family\n\
         entity jordan : person\n  born {second}\n{more}  member family\n\
         entity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\n"
    );
    let journal = format!("2026-03-01 joint-checking <- acme {wages} USD #wages\n");
    inline(&[("book.ax", &book), ("journal.ax", &journal)])
}

/// The deductions, taxable income and income tax of the year, with nothing wrong with the laws.
fn return_of(book: &axiom_model::Book, year: i32) -> (String, String, String) {
    let (_, outcome) = run(book, &format!("{}-04-16", year + 1));
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.as_str()).collect();
    assert!(faults.is_empty(), "{faults:?}");
    (tally(book, &outcome, year, "deductions"), tally(book, &outcome, year, "taxable-income"), tally(book, &outcome, year, "income-tax"))
}

fn expect(book: &axiom_model::Book, year: i32, deductions: &str, taxable: &str, tax: &str) {
    assert_eq!(return_of(book, year), (deductions.to_owned(), taxable.to_owned(), tax.to_owned()));
}

#[test]
fn a_single_filer_turning_65_in_the_year_has_the_additional_amount_and_the_senior_deduction() {
    // Born 1962-01-01: the 65th birthday is 2027-01-01, and a person reaches an age the day before it, 2026-12-31.
    // 2026, 60,000 USD of pay, single: 16,100 + 2,050 (Rev. Proc. 2025-32 §4.14(3), unmarried) + 6,000 (the senior
    // deduction, adjusted gross income 60,000 being under 75,000) = 24,150; 60,000 - 24,150 = 35,850. Tax: 10% of
    // 12,400 = 1,240, and 12% of (35,850 - 12,400 = 23,450) = 2,814: 4,054.
    expect(&person("single", "1962-01-01", "", &[2026], "60_000", ""), 2026, "24150.00", "35850.00", "4054.00");
}

#[test]
fn a_filer_one_day_younger_is_not_65_until_the_next_year() {
    // Born 1962-01-02: 65 on 2027-01-01 (the day before the birthday is 2027-01-01), so 2026 has neither amount.
    // 60,000 - 16,100 = 43,900: 1,240 + 12% of 31,500 = 3,780 is 5,020. And in 2027, which has no row of its own, the
    // latest figures serve: the same person has 16,100 + 2,050 + 6,000 with the 2026 rows.
    expect(&person("single", "1962-01-02", "", &[2026], "60_000", ""), 2026, "16100.00", "43900.00", "5020.00");
}

#[test]
fn the_additional_amount_is_in_each_year_of_figures() {
    let years = [2024, 2025, 2026];
    let book = person("single", "1950-06-15", "", &years, "60_000", "");
    let (_, outcome) = run(&book, "2027-04-16");
    let got = |name: &str| -> Vec<String> { years.iter().map(|&y| tally(&book, &outcome, y, name)).collect() };
    // Single and unmarried: 14,600 + 1,950 (Rev. Proc. 2023-34 §3.15(3)), 15,750 + 2,000 (2024-40 §2.15(3)) + 6,000,
    // 16,100 + 2,050 + 6,000. The deduction for seniors begins in 2025.
    assert_eq!(got("additional-standard-deduction"), ["1950.00", "2000.00", "2050.00"]);
    assert_eq!(got("deductions"), ["16550.00", "23750.00", "24150.00"]);
    // 2024: 60,000 - 16,550 = 43,450: 1,160 + 12% of 31,850 (3,822) = 4,982.
    // 2025: 60,000 - 23,750 = 36,250: 1,192.50 + 12% of 24,325 (2,919) = 4,111.50.
    assert_eq!(got("income-tax")[..2], ["4982.00", "4111.50"]);
}

#[test]
fn a_married_status_has_the_smaller_amount_and_each_blindness_and_age_counts() {
    // 2026, 60,000 USD of pay, born 1950 and blind: two conditions. Joint, separate and surviving spouse 1,650 each
    // (Rev. Proc. 2025-32 §4.14(3)); single and head of household 2,050 each. A separate return has no senior deduction.
    //   single             16,100 + 2 * 2,050 + 6,000 = 26,200
    //   head-of-household  24,150 + 2 * 2,050 + 6,000 = 34,250
    //   surviving-spouse   32,200 + 2 * 1,650 + 6,000 = 41,500
    //   joint              32,200 + 2 * 1,650 + 6,000 = 41,500 (a person who files joint alone has no spouse to read)
    //   separate           16,100 + 2 * 1,650         = 19,400
    let cases = [("single", "26200.00"), ("head-of-household", "34250.00"), ("surviving-spouse", "41500.00"), ("joint", "41500.00"), ("separate", "19400.00")];
    for (status, deductions) in cases {
        let book = person(status, "1950-06-15", "  blind true\n", &[2026], "60_000", "");
        let (_, outcome) = run(&book, "2027-04-16");
        assert_eq!(tally(&book, &outcome, 2026, "deductions"), deductions, "{status}");
    }
}

#[test]
fn a_blind_spouse_of_a_joint_return_has_the_amount_for_married_filers() {
    // 2026, a household of two born 1988 and 1987, the second blind; 100,000 USD of pay. 32,200 + 1,650 = 33,850;
    // 100,000 - 33,850 = 66,150. Tax: 10% of 24,800 = 2,480, 12% of (66,150 - 24,800 = 41,350) = 4,962: 7,442.
    expect(&pair("1988-02-10", "1987-06-21", "  blind true\n", "100_000"), 2026, "33850.00", "66150.00", "7442.00");
    // Neither blind: the standard deduction alone, 100,000 - 32,200 = 67,800: 2,480 + 12% of 43,000 = 5,160: 7,640.
    expect(&pair("1988-02-10", "1987-06-21", "", "100_000"), 2026, "32200.00", "67800.00", "7640.00");
}

#[test]
fn a_household_of_two_66_year_olds_has_each_members_age_and_the_senior_deduction_twice() {
    // 2026, born 1960-03-04 and 1959-11-20, 140,000 USD of pay (under 150,000): 32,200 + 2 * 1,650 = 35,500, and 6,000
    // each: 47,500; 140,000 - 47,500 = 92,500. Tax: 2,480 + 12% of (92,500 - 24,800 = 67,700) = 8,124: 10,604.
    expect(&pair("1960-03-04", "1959-11-20", "", "140_000"), 2026, "47500.00", "92500.00", "10604.00");
    // Only one of them is 65: 32,200 + 1,650 + 6,000 = 39,850; 100,000 - 39,850 = 60,150: 2,480 + 12% of 35,350 (4,242) = 6,722.
    expect(&pair("1960-03-04", "1988-02-10", "", "100_000"), 2026, "39850.00", "60150.00", "6722.00");
}

#[test]
fn the_senior_deduction_falls_by_6_percent_of_the_income_over_75000_for_each_filer_and_does_not_go_below_nothing() {
    // Single, born 1950, 2026. 80,000 USD of pay: 5,000 over, 6% is 300, so 5,700. 16,100 + 2,050 + 5,700 = 23,850;
    // 80,000 - 23,850 = 56,150. Tax: 1,240 + 12% of 38,000 (4,560) = 5,800 at 50,400, and 22% of 5,750 = 1,265: 7,065.
    expect(&person("single", "1950-06-15", "", &[2026], "80_000", ""), 2026, "23850.00", "56150.00", "7065.00");
    // 70,000 USD, below 75,000: the whole 6,000, 24,150 in all.
    assert_eq!(return_of(&person("single", "1950-06-15", "", &[2026], "70_000", ""), 2026).0, "24150.00");
    // 175,000 USD: 100,000 over, 6% is 6,000: nothing is left, and the additional amount stands alone (18,150).
    assert_eq!(return_of(&person("single", "1950-06-15", "", &[2026], "175_000", ""), 2026).0, "18150.00");
    // 300,000 USD: more than that over, and still not below nothing.
    assert_eq!(return_of(&person("single", "1950-06-15", "", &[2026], "300_000", ""), 2026).0, "18150.00");
    // A joint household of two seniors: the threshold is 150,000, and each one's amount falls. 170,000 USD: 20,000 over,
    // 1,200 less each, 4,800 each, 9,600; 35,500 + 9,600 = 45,100; 170,000 - 45,100 = 124,900. Tax: 2,480 + 12% of 76,000
    // (9,120) = 11,600 at 100,800, and 22% of 24,100 = 5,302: 16,902.
    expect(&pair("1950-03-04", "1951-11-20", "", "170_000"), 2026, "45100.00", "124900.00", "16902.00");
    // 260,000 USD, over 250,000 where each reaches nothing: 35,500 alone.
    assert_eq!(return_of(&pair("1950-03-04", "1951-11-20", "", "260_000"), 2026).0, "35500.00");
}

#[test]
fn an_itemizer_has_the_senior_deduction_but_not_the_additional_standard_amount() {
    // Single, born 1950, 100,000 USD of pay, 30,000 USD given to charity (a payment `#charity` is itemized, over 0.5% of
    // adjusted gross income from 2026, IRC §170(b)(1)(I): 500 USD is not deducted): 25,000 over 75,000, 6% is 1,500, so
    // 4,500. The standard deduction with its additional amount, 18,150, is less than 29,500, so 29,500 is taken, and
    // 4,500 beside it: 34,000; 100,000 - 34,000 = 66,000.
    let book = person("single", "1950-06-15", "", &[2026], "100_000", "2026-06-01 checking -> buyer 30_000 USD #charity\n");
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "itemized"), "29500.00");
    assert_eq!(tally(&book, &outcome, 2026, "deductions"), "34000.00");
    assert_eq!(tally(&book, &outcome, 2026, "taxable-income"), "66000.00");
}

#[test]
fn a_separate_return_has_no_senior_deduction() {
    // Married filing separately, born 1950, 60,000 USD: 16,100 + 1,650 = 17,750, and nothing for seniors; 42,250. Tax:
    // 1,240 + 12% of 29,850 (3,582) = 4,822.
    expect(&person("separate", "1950-06-15", "", &[2026], "60_000", ""), 2026, "17750.00", "42250.00", "4822.00");
}

#[test]
fn the_senior_deduction_ends_with_2028() {
    // A person born 1950 with the same pay in 2028 and 2029.
    let book = person("single", "1950-06-15", "", &[2028, 2029], "60_000", "");
    let (_, outcome) = run(&book, "2030-04-16");
    // 2028 takes the 2026 rows (the latest published) and the 6,000; 2029 has the 2029 row of nothing.
    assert_eq!(tally(&book, &outcome, 2028, "deductions"), "24150.00");
    assert_eq!(tally(&book, &outcome, 2029, "deductions"), "18150.00");
}

#[test]
fn a_birthday_not_written_is_said_and_the_rest_of_the_return_is_figured() {
    let book = inline(&[(
        "book.ax",
        "base USD\nuse std\nuse us\n\nentity me : person\n  filing single\n  lives us\n  checking : deposit\nentity acme : employer\n\n2026-03-01 checking <- acme 60_000 USD #wages\n",
    )]);
    let (_, outcome) = run(&book, "2027-04-16");
    // A year of pay with nothing withheld owes its installments of estimated tax, which is no matter of the birthday.
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Warning && !d.message.contains("installment short")).map(|d| d.message.as_str()).collect();
    // Said once, where the filers are counted: the deduction for seniors reads the count that law makes, and none is made.
    assert_eq!(said, ["law `additional-standard-deduction` could not be figured for 2026: `born` is not set on me"]);
    assert_eq!(tally(&book, &outcome, 2026, "deductions"), "16100.00", "the standard deduction alone: no age is guessed");
}
