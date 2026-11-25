//! The retirement and savings accounts of `us/401k`, `us/ira`, `us/hsa`, `us/529` and `us/savers`, each figure worked by
//! hand from the figures the systems source (Notices 2023-75, 2024-80 and 2025-67, Revenue Procedures 2023-23, 2024-25 and
//! 2025-19, the Code), at more than one income and for the filing statuses whose figures differ.


use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

/// The book of one person, born `born`, filing `status`, under the systems `uses` names; `more` lines go under the person
/// and `accounts` under the broker.
fn person_text(uses: &str, born: &str, status: &str, more: &str, accounts: &str) -> String {
    format!(
        "base USD\nuse std\nuse us\n{uses}\nentity me : person\n  born {born}\n  filing {status}\n{more}  lives us\n  checking : deposit\n\
         entity acme : employer\nentity fidelity : broker\n{accounts}entity dr-chen #medical\nentity state-u #education\nentity cafe #dining\n"
    )
}

fn person(uses: &str, born: &str, status: &str, more: &str, accounts: &str, journal: &str) -> Book {
    inline(&[("book.ax", &person_text(uses, born, status, more, accounts)), ("journal.ax", journal)])
}

/// A household, joint, of Alex (`me`, born `alex`) and Jordan (born `jordan`); each has what `accounts` says under the
/// broker, and the pay arrives in the household's account.
fn pair(uses: &str, alex: &str, jordan: &str, accounts: &str, journal: &str) -> Book {
    let book = format!(
        "base USD\nuse std\nuse us\n{uses}\nentity family : household\n  filing joint\n  lives us\n\
         entity me : person\n  born {alex}\n  member family\nentity jordan : person\n  born {jordan}\n  member family\n\
         entity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity fidelity : broker\n{accounts}"
    );
    inline(&[("book.ax", &book), ("journal.ax", journal)])
}

/// The outcome of the return for `year`, with nothing wrong with the laws themselves.
fn closed(book: &Book, year: i32) -> Outcome {
    let (_, outcome) = run(book, &format!("{}-04-16", year + 1));
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error || d.code == Code::Figure).map(|d| d.message.as_str()).collect();
    assert!(faults.is_empty(), "{faults:?}");
    outcome
}

fn warned<'a>(outcome: &'a Outcome, starts: &str) -> Vec<&'a str> {
    outcome.diagnostics.iter().filter(|d| d.code == Code::Warn && d.message.starts_with(starts)).map(|d| d.message.as_str()).collect()
}

fn owed(book: &Book, outcome: &Outcome, year: i32, name: &str) -> String {
    outcome.owing(year, name).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

// ─── 401(k) ─────────────────────────────────────────────────────────────────

const PLANS: &str = "  retirement : 401k\n  roth : roth-401k\n    established 2020-01-01\n  school : 403b\n";

/// Pay of 200,000 USD and a pre-tax deferral of `deferral` in January of `year`, for a person born `born`.
fn deferred(year: i32, born: &str, deferral: &str) -> (Book, Outcome) {
    let journal = format!("opening {}-12-31\n  checking 500_000 USD\n{year}-01-10 checking <- acme 200_000 USD #wages\n{year}-01-15 checking -> retirement {deferral} USD #pre-tax-deferral\n", year - 1);
    let book = person("use us/401k\n", born, "single", "", PLANS, &journal);
    let outcome = closed(&book, year);
    (book, outcome)
}

#[test]
fn the_deferral_limit_is_the_years_with_the_catch_ups_for_the_age_reached_in_the_year() {
    // (year, born, deferral, excess): the limit is that of the notice, 23,000 / 23,500 / 24,500, and with the catch-up of
    // 7,500 / 7,500 / 8,000 for a person who reaches 50 in the year (even on December 31), and 7,500 / 11,250 / 11,250 for one
    // who reaches 60, 61, 62 or 63; at 64 only the first catch-up is left.
    let cases = [
        (2024, "1990-05-05", "24_000", "1000.00"),
        (2024, "1990-05-05", "23_000", "none"),
        (2025, "1990-05-05", "24_000", "500.00"),
        (2026, "1990-05-05", "25_000", "500.00"),
        (2025, "1975-12-31", "31_000", "none"),
        (2025, "1975-12-31", "31_500", "500.00"),
        (2025, "1976-01-01", "31_000", "7500.00"),
        (2025, "1964-06-01", "34_750", "none"),
        (2025, "1964-06-01", "35_000", "250.00"),
        (2025, "1961-12-31", "31_000", "none"),
        (2025, "1961-12-31", "32_000", "1000.00"),
        (2026, "1964-06-01", "35_750", "none"),
        (2026, "1964-06-01", "36_000", "250.00"),
        (2026, "1975-06-01", "32_500", "none"),
        (2026, "1975-06-01", "33_000", "500.00"),
        (2024, "1964-06-01", "30_500", "none"),
        (2024, "1964-06-01", "31_000", "500.00"),
    ];
    for (year, born, deferral, excess) in cases {
        let (book, outcome) = deferred(year, born, deferral);
        assert_eq!(tally(&book, &outcome, year, "excess-deferrals"), excess, "{year} born {born} deferring {deferral}");
    }
}

#[test]
fn what_went_in_over_the_limit_is_income_and_the_deferral_is_warned_not_refused() {
    // 2025, 40 years old: 30,000 deferred against 23,500 is 6,500 over. Pay 200,000 less the 30,000 taken out of income
    // plus the 6,500 that must come back in: 176,500.
    let (book, outcome) = deferred(2025, "1985-05-05", "30_000");
    assert_eq!(tally(&book, &outcome, 2025, "excess-deferrals"), "6500.00");
    assert_eq!(tally(&book, &outcome, 2025, "total-income"), "176500.00");
    assert_eq!(tally(&book, &outcome, 2025, "retirement-savings"), "30000.00");
    let said = warned(&outcome, "401(k) deferrals over the yearly limit");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].ends_with("30_000.00 USD of 23_500.00 USD in 2025, 6_500.00 USD over"), "{}", said[0]);
    assert!(outcome.diagnostics.iter().all(|d| d.code != Code::Require));
}

#[test]
fn the_limit_is_the_persons_across_every_plan_and_a_roth_deferral_that_crosses_it_was_taxed_already() {
    // 2026, 40 years old, 24,500 USD: 10,000 to the 401(k), 10,000 to the 403(b), 6,000 to the Roth 401(k) in that order.
    // The last 1,500 is the Roth's and was taxed with the pay: income is 100,000 - 20,000 = 80,000.
    let roth_last = "opening 2025-12-31\n  checking 500_000 USD\n2026-01-10 checking <- acme 100_000 USD #wages\n\
        2026-02-01 checking -> retirement 10_000 USD #pre-tax-deferral\n2026-03-01 checking -> school 10_000 USD #pre-tax-deferral\n\
        2026-04-01 checking -> roth 6_000 USD #roth-deferral\n";
    let book = person("use us/401k\n", "1985-05-05", "single", "", PLANS, roth_last);
    let outcome = closed(&book, 2026);
    assert_eq!(tally(&book, &outcome, 2026, "elective-deferrals"), "26000.00");
    assert_eq!(tally(&book, &outcome, 2026, "excess-deferrals"), "1500.00");
    assert_eq!(tally(&book, &outcome, 2026, "total-income"), "80000.00", "a Roth deferral is not taken out of income, and its excess is not added back");
    // The 6,000 first, then 10,000 and 10,000: the 1,500 over is the 403(b)'s, pre-tax, so it is income: 100,000 - 16,000 - 8,500 + ...
    let pre_tax_last = "opening 2025-12-31\n  checking 500_000 USD\n2026-01-10 checking <- acme 100_000 USD #wages\n\
        2026-02-01 checking -> roth 6_000 USD #roth-deferral\n2026-03-01 checking -> retirement 10_000 USD #pre-tax-deferral\n\
        2026-04-01 checking -> school 10_000 USD #pre-tax-deferral\n";
    let book = person("use us/401k\n", "1985-05-05", "single", "", PLANS, pre_tax_last);
    let outcome = closed(&book, 2026);
    assert_eq!(tally(&book, &outcome, 2026, "excess-deferrals"), "1500.00");
    assert_eq!(tally(&book, &outcome, 2026, "total-income"), "81500.00", "100,000 less 20,000 deferred pre-tax, with the 1,500 over put back");
}

#[test]
fn a_roth_deferral_is_taxed_and_a_pre_tax_one_is_not() {
    let journal = "opening 2025-12-31\n  checking 500_000 USD\n2026-01-10 checking <- acme 60_000 USD #wages\n\
        2026-02-01 checking -> retirement 10_000 USD #pre-tax-deferral\n2026-03-01 checking -> roth 5_000 USD #roth-deferral\n";
    let book = person("use us/401k\n", "1985-05-05", "single", "", PLANS, journal);
    let outcome = closed(&book, 2026);
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "60000.00");
    assert_eq!(tally(&book, &outcome, 2026, "pretax"), "10000.00");
    assert_eq!(tally(&book, &outcome, 2026, "total-income"), "50000.00", "only the pre-tax 10,000 comes off");
    assert_eq!(tally(&book, &outcome, 2026, "elective-deferrals"), "15000.00", "both count against the limit");
}

#[test]
fn a_pay_stub_leg_to_a_roth_account_is_a_roth_deferral() {
    let accounts = "  roth : roth-401k\n    established 2020-01-01\n  retirement : 401k\n";
    let contract = "contract paycheck with acme\n  8_000 USD monthly on 13 into me\n  from 2026-02-13\n  -> roth 500 USD\n  -> retirement 800 USD\n  -> checking ...\n";
    let text = format!("{}{contract}", person_text("use us/401k\n", "1985-05-05", "single", "", accounts));
    let book = inline(&[("book.ax", &text), ("journal.ax", "opening 2026-01-01\n  checking 1_000 USD\n2026-02-13 paycheck\n")]);
    let outcome = closed(&book, 2026);
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "8000.00");
    assert_eq!(tally(&book, &outcome, 2026, "pretax"), "800.00", "only the 401(k) leg is pre-tax");
    assert_eq!(tally(&book, &outcome, 2026, "elective-deferrals"), "1300.00", "both are deferrals");
    assert_eq!(tally(&book, &outcome, 2026, "total-income"), "7200.00");
}

/// A withdrawal of `amount` from a 401(k) of 100,000 USD in 2026, by a person born `born` with `more` under them and
/// `account` written under the account.
fn withdrawn(born: &str, more: &str, account: &str, amount: &str) -> (Book, Outcome) {
    let accounts = format!("  retirement : 401k\n{account}");
    let journal = format!("opening 2025-12-31\n  retirement 100_000 USD\n  checking 1_000 USD\n2026-03-01 retirement -> checking {amount} USD\n");
    let book = person("use us/401k\n", born, "single", more, &accounts, &journal);
    let outcome = closed(&book, 2026);
    (book, outcome)
}

#[test]
fn a_withdrawal_before_59_and_a_half_owes_a_tenth_unless_the_book_knows_why_not() {
    let (book, outcome) = withdrawn("1990-05-05", "", "", "10_000");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "1000.00");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "10000.00", "and all of it is income, having no basis");
    let (book, outcome) = withdrawn("1990-05-05", "  disabled true\n", "", "10_000");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none", "disabled (IRC §72(t)(2)(A)(iii))");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "10000.00", "but the income stays");
    let (book, outcome) = withdrawn("1990-05-05", "", "    separated true\n", "10_000");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none", "left the employer at 55 or later (IRC §72(t)(2)(A)(v))");
    let (book, outcome) = withdrawn("1960-01-01", "", "", "10_000");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none", "66");
    // 59 and a half on 2026-03-01: born 1966-09-01 is 59 years and 6 months on that day, and 1966-09-02 is not yet.
    let (book, outcome) = withdrawn("1966-09-01", "", "", "10_000");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none");
    let (book, outcome) = withdrawn("1966-09-02", "", "", "10_000");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "1000.00");
}

const IRAS: &str = "  retirement : 401k\n  trad : traditional-ira\n  roth : roth-ira\n    established 2010-01-01\n";

/// A person who earns `wages` in `year`, defers `deferral` pre-tax if it is not nothing (so is an active participant), and puts
/// `trad` and `roth` into their IRAs.
fn saver(year: i32, born: &str, status: &str, wages: &str, deferral: &str, trad: &str, roth: &str) -> (Book, Outcome) {
    let mut journal = format!("opening {}-12-31\n  checking 500_000 USD\n{year}-01-10 checking <- acme {wages} USD #wages\n", year - 1);
    if deferral != "0" {
        journal += &format!("{year}-01-15 checking -> retirement {deferral} USD #pre-tax-deferral\n");
    }
    if trad != "0" {
        journal += &format!("{year}-03-15 checking -> trad {trad} USD\n");
    }
    if roth != "0" {
        journal += &format!("{year}-03-16 checking -> roth {roth} USD\n");
    }
    let book = person("use us/ira\n", born, status, "", IRAS, &journal);
    let outcome = closed(&book, year);
    (book, outcome)
}

#[test]
fn the_ira_deduction_falls_over_the_range_of_an_active_participant_and_is_rounded_as_the_code_says() {
    // (year, born, status, wages, deferral, traditional, deduction): the deferral makes the person an active participant,
    // and takes itself out of income, so the income that limits the deduction is wages less deferral.
    let cases = [
        // 2025 single: 79,000 to 89,000, 7,000 USD. Over 79,000, 7,000 x excess / 10,000, rounded down to 10 USD.
        (2025, "1980-04-12", "single", "100_000", "15_000", "7_000", "2800.00"), // 85,000: 4,200 off
        (2025, "1980-04-12", "single", "91_000", "10_000", "7_000", "5600.00"), // 81,000: 1,400 off
        (2025, "1980-04-12", "single", "87_000", "10_000", "7_000", "7000.00"), // 77,000: under the range
        (2025, "1980-04-12", "single", "98_500", "10_000", "7_000", "350.00"), // 88,500: 6,650 off
        (2025, "1980-04-12", "single", "98_900", "10_000", "7_000", "200.00"), // 88,900: 6,930 off leaves 70, and 200 is the least
        (2025, "1980-04-12", "single", "99_000", "10_000", "7_000", "none"), // 89,000: the end of the range
        (2025, "1980-04-12", "single", "95_123", "10_000", "7_000", "2720.00"), // 85,123: 4,286.10 rounds down to 4,280
        (2025, "1980-04-12", "head-of-household", "94_000", "10_000", "7_000", "3500.00"), // 84,000: as single
        (2025, "1980-04-12", "separate", "10_000", "5_000", "7_000", "3500.00"), // 5,000 of 0 to 10,000
        // 2024 single: 77,000 to 87,000, 7,000 USD.
        (2024, "1980-04-12", "single", "92_000", "10_000", "7_000", "3500.00"), // 82,000
        // 2026 single: 81,000 to 91,000, 7,500 USD; and 8,600 USD for a person who reaches 50 in the year.
        (2026, "1980-04-12", "single", "96_000", "10_000", "7_500", "3750.00"), // 86,000: half
        (2026, "1976-12-31", "single", "96_000", "10_000", "8_600", "4300.00"), // 50 on the last day of the year: half of 8,600
        (2026, "1977-01-01", "single", "96_000", "10_000", "8_600", "3750.00"), // 49: the cap is 7,500, and half is left
    ];
    for (year, born, status, wages, deferral, trad, deduction) in cases {
        let (book, outcome) = saver(year, born, status, wages, deferral, trad, "0");
        assert_eq!(tally(&book, &outcome, year, "ira-deduction"), deduction, "{year} {status} born {born}, pay {wages}, deferral {deferral}");
        let income = (wages.replace('_', "").parse::<i64>().unwrap() - deferral.replace('_', "").parse::<i64>().unwrap()) * 100;
        let taken = if deduction == "none" { 0 } else { deduction.replace('.', "").parse::<i64>().unwrap() };
        assert_eq!(tally(&book, &outcome, year, "agi"), format!("{}.{:02}", (income - taken) / 100, (income - taken) % 100), "{year} {status}: the deduction comes off adjusted gross income");
    }
}

#[test]
fn someone_with_no_plan_deducts_the_whole_limit_whatever_they_earn() {
    let (book, outcome) = saver(2025, "1980-04-12", "single", "200_000", "0", "7_000", "0");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "7000.00");
    assert_eq!(tally(&book, &outcome, 2025, "agi"), "193000.00");
}

#[test]
fn what_the_deduction_leaves_out_is_said_so_that_it_can_be_given_basis() {
    let (_, outcome) = saver(2025, "1980-04-12", "single", "95_123", "10_000", "7_000", "0");
    let said = warned(&outcome, "traditional IRA contributions that are not deductible");
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].ends_with(": 4_280.00 USD"), "7,000 less the 2,720 deducted: {}", said[0]);
    let (_, outcome) = saver(2025, "1980-04-12", "single", "100_000", "0", "7_000", "0");
    assert!(warned(&outcome, "traditional IRA contributions that are not deductible").is_empty(), "all of it is deducted");
}

#[test]
fn contributions_over_the_limit_or_the_pay_are_not_deducted_and_owe_6_percent() {
    // 8,000 into an IRA against a limit of 7,000: the deduction stops at 7,000 and 1,000 is over: 60 USD.
    let (book, outcome) = saver(2025, "1990-05-05", "single", "100_000", "0", "8_000", "0");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "7000.00");
    assert_eq!(tally(&book, &outcome, 2025, "excess-contributions"), "1000.00");
    assert_eq!(owed(&book, &outcome, 2025, "ira-excess-tax"), "60.00");
    assert_eq!(warned(&outcome, "IRA contributions over the yearly limit").len(), 1, "the deposit that crossed it");
    // Pay of 3,000 and 7,000 put in: no more than the pay can be put in, so 4,000 is over and 3,000 is deducted.
    let (book, outcome) = saver(2025, "1990-05-05", "single", "3_000", "0", "7_000", "0");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "3000.00");
    assert_eq!(tally(&book, &outcome, 2025, "excess-contributions"), "4000.00");
    assert_eq!(owed(&book, &outcome, 2025, "ira-excess-tax"), "240.00");
    // Someone who reaches 50 in the year may put in the catch-up too.
    let (book, outcome) = saver(2025, "1975-06-01", "single", "100_000", "0", "8_000", "0");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "8000.00");
    assert_eq!(tally(&book, &outcome, 2025, "excess-contributions"), "none");
}

#[test]
fn the_roth_limit_falls_with_income_whether_or_not_the_person_has_a_plan() {
    // 2025 single: 150,000 to 165,000, divided by 15,000, 7,000 USD, rounded down to 10 USD, 200 USD the least.
    let cases = [
        ("149_000", "none", "none"),
        ("157_500", "3500.00", "210.00"),   // half: 3,500 left, 3,500 over
        ("164_000", "6530.00", "391.80"),   // 14,000 / 15,000 of 7,000 is 6,533.33, rounded down to 6,530; 470 left
        ("164_900", "6800.00", "408.00"),   // 6,953.33 down to 6,950; 50 left, and 200 is the least
        ("170_000", "7000.00", "420.00"),   // past the range: none may be put in
    ];
    for (wages, excess, tax) in cases {
        let (book, outcome) = saver(2025, "1980-04-12", "single", wages, "0", "0", "7_000");
        assert_eq!(tally(&book, &outcome, 2025, "excess-contributions"), excess, "pay {wages}");
        assert_eq!(owed(&book, &outcome, 2025, "ira-excess-tax"), tax, "pay {wages}");
        assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "none", "a Roth contribution is never deducted");
    }
}

#[test]
fn the_roth_limit_adds_back_the_ira_deduction_and_is_shared_with_the_traditional_one() {
    // Pay 156,000 and 3,500 into each kind: the traditional one is deducted (no plan), so adjusted gross income is 152,500, but the
    // Roth income is 156,000. 6,000 / 15,000 = 0.4 of 7,000 is 2,800, so 4,200 may go in for the two together: the Roth
    // has 4,200 - 3,500 = 700 of room for its 3,500, and 2,800 is over: 168 USD.
    let (book, outcome) = saver(2025, "1980-04-12", "single", "156_000", "0", "3_500", "3_500");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "3500.00");
    assert_eq!(tally(&book, &outcome, 2025, "agi"), "152500.00");
    assert_eq!(tally(&book, &outcome, 2025, "excess-contributions"), "2800.00");
    assert_eq!(owed(&book, &outcome, 2025, "ira-excess-tax"), "168.00");
    // Both kinds at an income under the range share the 7,000: 8,000 in all is 1,000 over.
    let (book, outcome) = saver(2025, "1980-04-12", "single", "100_000", "0", "4_000", "4_000");
    assert_eq!(tally(&book, &outcome, 2025, "excess-contributions"), "1000.00");
    assert_eq!(owed(&book, &outcome, 2025, "ira-excess-tax"), "60.00");
}

/// A household of Alex (`me`, born 1980) and Jordan (born 1990), joint, with the pay `wages`, what Alex defers pre-tax
/// (`deferral`, which makes Alex an active participant), and what each puts in a traditional IRA.
fn couple(year: i32, alex_born: &str, wages: &str, deferral: &str, alex: &str, jordan: &str) -> (Book, Outcome) {
    let accounts = "  alex-401k : 401k\n  alex-trad : traditional-ira\n  jordan-trad : traditional-ira\n    owner jordan\n";
    let mut journal = format!("opening {}-12-31\n  joint-checking 500_000 USD\n{year}-01-10 joint-checking <- acme {wages} USD #wages\n", year - 1);
    if deferral != "0" {
        journal += &format!("{year}-01-15 joint-checking -> alex-401k {deferral} USD #pre-tax-deferral\n");
    }
    for (name, amount) in [("alex-trad", alex), ("jordan-trad", jordan)] {
        if amount != "0" {
            journal += &format!("{year}-03-15 joint-checking -> {name} {amount} USD\n");
        }
    }
    let book = pair("use us/ira\n", alex_born, "1990-06-21", accounts, &journal);
    let outcome = closed(&book, year);
    (book, outcome)
}

#[test]
fn on_a_joint_return_each_spouse_has_the_range_their_own_plan_and_their_spouses_gives_them() {
    // 2025, joint: an active participant 126,000 to 146,000 (divided by 20,000), a spouse who is not 236,000 to 246,000
    // (divided by 10,000). Income 136,000 after Alex's deferral of 14,000: Alex is half of 7,000 off, Jordan is under it.
    let (book, outcome) = couple(2025, "1980-04-12", "150_000", "14_000", "7_000", "7_000");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "10500.00", "3,500 for Alex, 7,000 for Jordan");
    assert_eq!(tally(&book, &outcome, 2025, "agi"), "125500.00");
    // Income 240,000: Alex is past the range, and Jordan 4,000 / 10,000 of the way through theirs: 4,200 left of 7,000.
    let (book, outcome) = couple(2025, "1980-04-12", "254_000", "14_000", "7_000", "7_000");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "4200.00");
    // Neither has a plan, and Alex reaches 50 in the year: 8,000 and 7,000, all deducted.
    let (book, outcome) = couple(2025, "1975-06-01", "150_000", "0", "8_000", "7_000");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "15000.00");
    assert_eq!(tally(&book, &outcome, 2025, "excess-contributions"), "none");
    // Alex puts in 7,000 and Jordan nothing, with Alex covered at 136,000: only Alex's part is limited.
    let (book, outcome) = couple(2025, "1980-04-12", "150_000", "14_000", "7_000", "0");
    assert_eq!(tally(&book, &outcome, 2025, "ira-deduction"), "3500.00");
}

#[test]
fn a_roth_ira_withdrawal_is_tax_free_when_it_is_qualified_and_its_earnings_are_income_when_it_is_not() {
    // 10,000 USD put in, worth 12,000 when it all comes out in 2026: 2,000 USD of earnings.
    let roth = |born: &str, established: &str| {
        let accounts = format!("  roth : roth-ira\n    established {established}\n");
        let journal = "opening 2025-12-31\n  checking 1_000 USD\n2026-01-15 checking -> roth 10_000 USD\n2026-06-30 roth = 12_000 USD via market\n2026-07-01 roth -> checking 12_000 USD\n";
        let book = person("use us/ira\n", born, "single", "", &accounts, journal);
        let outcome = closed(&book, 2026);
        (book, outcome)
    };
    // Age 66 and the five taxable years that began on 2019-01-01 ended on 2023-12-31: qualified.
    let (book, outcome) = roth("1960-01-01", "2019-06-01");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none");
    // 2023-06-01: the five years end on 2027-12-31, so 2026 is not qualified and the earnings count; at 66 there is no 10%.
    let (book, outcome) = roth("1960-01-01", "2023-06-01");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "2000.00");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none");
    // The first day of the year the five ended: 2021 begins the years that end on 2025-12-31.
    let (book, outcome) = roth("1960-01-01", "2021-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none", "the year of the first contribution counts whole");
    // A person of 36 is never qualified, and owes the 10% on the earnings: 200 USD.
    let (book, outcome) = roth("1990-05-05", "2010-01-01");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "2000.00");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "200.00");
    // Disabled is qualified (IRC §408A(d)(2)(A)(iii)).
    let accounts = "  roth : roth-ira\n    established 2010-01-01\n";
    let journal = "opening 2025-12-31\n  checking 1_000 USD\n2026-01-15 checking -> roth 10_000 USD\n2026-06-30 roth = 12_000 USD via market\n2026-07-01 roth -> checking 12_000 USD\n";
    let book = person("use us/ira\n", "1990-05-05", "single", "  disabled true\n", accounts, journal);
    let outcome = closed(&book, 2026);
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none");
}

#[test]
fn a_roth_401k_follows_the_same_rule_with_its_own_clock() {
    let roth = |born: &str, established: &str| {
        let accounts = format!("  roth : roth-401k\n    established {established}\n");
        let journal = "opening 2025-12-31\n  checking 1_000 USD\n2026-01-15 checking -> roth 10_000 USD #roth-deferral\n2026-06-30 roth = 12_000 USD via market\n2026-07-01 roth -> checking 12_000 USD\n";
        let book = person("use us/401k\n", born, "single", "", &accounts, journal);
        let outcome = closed(&book, 2026);
        (book, outcome)
    };
    let (book, outcome) = roth("1960-01-01", "2019-03-01");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none");
    let (book, outcome) = roth("1960-01-01", "2023-03-01");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "2000.00");
    let (book, outcome) = roth("1990-05-05", "2019-03-01");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "2000.00");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "200.00");
}

#[test]
fn a_conversion_to_a_roth_account_is_income_once_and_its_withdrawal_is_not_taxed_again() {
    let accounts = "  trad : traditional-ira\n  roth : roth-ira\n    established 2015-01-01\n";
    let journal = "opening 2025-12-31\n  trad 50_000 USD\n  checking 1_000 USD\n2026-03-01 trad -> roth 50_000 USD\n2026-06-01 roth -> checking 10_000 USD\n";
    let book = person("use us/ira\n", "1990-05-05", "single", "", accounts, journal);
    let outcome = closed(&book, 2026);
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "50000.00", "the conversion, and nothing of the 10,000 that came out of the Roth at cost");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none", "a conversion owes no additional tax");
    // Moving an IRA to another traditional IRA is a rollover.
    let accounts = "  trad : traditional-ira\n  other : traditional-ira\n";
    let journal = "opening 2025-12-31\n  trad 50_000 USD\n2026-03-01 trad -> other 50_000 USD\n";
    let book = person("use us/ira\n", "1990-05-05", "single", "", accounts, journal);
    let outcome = closed(&book, 2026);
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none");
}

#[test]
fn an_ira_withdrawal_for_education_owes_no_additional_tax_but_is_income() {
    let accounts = "  trad : traditional-ira\n";
    let paid = |to: &str, purpose: &str| {
        let journal = format!("opening 2025-12-31\n  trad 50_000 USD\n  checking 100 USD\n2026-03-01 trad -> {to} 10_000 USD{purpose}\n");
        let book = person("use us/ira\n", "1990-05-05", "single", "", accounts, &journal);
        let outcome = closed(&book, 2026);
        (book, outcome)
    };
    let (book, outcome) = paid("state-u", " #education");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "none");
    let (book, outcome) = paid("checking", "");
    assert_eq!(owed(&book, &outcome, 2026, "early-withdrawal-penalty"), "1000.00");
}

// ─── Required minimum distributions ─────────────────────────────────────────

/// A person born `born` with `balance` in a 401(k) at the end of `year - 1`, who takes `taken` out in `year`.
fn required(year: i32, born: &str, accounts: &str, opening: &str, taken: &str) -> (Book, Outcome) {
    let mut journal = format!("opening {}-12-31\n{opening}  checking 1_000 USD\n", year - 1);
    if taken != "0" {
        journal += &format!("{year}-06-01 retirement -> checking {taken} USD\n");
    }
    let book = person("use us/ira\n", born, "single", "", accounts, &journal);
    let outcome = closed(&book, year);
    (book, outcome)
}

#[test]
fn a_required_distribution_is_the_year_ends_balance_over_the_divisor_of_the_age_reached() {
    let accounts = "  retirement : 401k\n";
    // Born 1953, 73 in 2026: 265,000 / 26.5 = 10,000. Taking 6,000 leaves 4,000 short: the tax is 25% = 1,000.
    let (book, outcome) = required(2026, "1953-05-05", accounts, "  retirement 265_000 USD\n", "6_000");
    let said = warned(&outcome, "no required minimum distribution taken for the year");
    assert_eq!(said.len(), 1);
    assert!(said[0].ends_with(": 4_000.00 USD"), "{}", said[0]);
    assert_eq!(owed(&book, &outcome, 2026, "rmd-excise-tax"), "1000.00");
    let (book, outcome) = required(2026, "1953-05-05", accounts, "  retirement 265_000 USD\n", "10_000");
    assert!(warned(&outcome, "no required minimum distribution").is_empty());
    assert_eq!(owed(&book, &outcome, 2026, "rmd-excise-tax"), "none");
    // Nothing taken out at 76 (born 1950, divisor 23.7): 100,000 / 23.7 = 4,219.41, and a quarter is 1,054.85 (half to even of
    // 1,054.8525).
    let (book, outcome) = required(2026, "1950-05-05", accounts, "  retirement 100_000 USD\n", "0");
    assert!(warned(&outcome, "no required minimum distribution")[0].ends_with(": 4_219.41 USD"));
    assert_eq!(owed(&book, &outcome, 2026, "rmd-excise-tax"), "1054.85");
    // Born 1951: 74 in 2025, divisor 25.5: 255,000 / 25.5 = 10,000, and a quarter is 2,500.
    let (book, outcome) = required(2025, "1951-12-31", accounts, "  retirement 255_000 USD\n", "0");
    assert_eq!(owed(&book, &outcome, 2025, "rmd-excise-tax"), "2500.00");
    // Born 1960 is 66 in 2026, and 1954's 72 is a year short of 73.
    let (_, outcome) = required(2026, "1960-01-01", accounts, "  retirement 265_000 USD\n", "0");
    assert!(warned(&outcome, "no required minimum distribution").is_empty(), "the age is 75 for those born in 1960 or later");
    let (_, outcome) = required(2026, "1954-05-05", accounts, "  retirement 265_000 USD\n", "0");
    assert!(warned(&outcome, "no required minimum distribution").is_empty(), "72 in 2026");
}

#[test]
fn the_requirement_is_for_all_of_a_persons_plans_and_ira_together_and_not_for_a_roth() {
    let accounts = "  retirement : 401k\n  trad : traditional-ira\n  roth : roth-ira\n    established 2010-01-01\n  roth-plan : roth-401k\n    established 2010-01-01\n";
    // 165,000 and 100,000 make 265,000: 10,000 is due, and 10,000 out of the IRA is enough. The Roth accounts' 500,000 do not count.
    let opening = "  retirement 165_000 USD\n  trad 100_000 USD\n  roth 300_000 USD\n  roth-plan 200_000 USD\n";
    let journal_taken = |from: &str| {
        let journal = format!("opening 2025-12-31\n{opening}  checking 1_000 USD\n2026-06-01 {from} -> checking 10_000 USD\n");
        let book = person("use us/ira\n", "1953-05-05", "single", "", accounts, &journal);
        let outcome = closed(&book, 2026);
        (book, outcome)
    };
    let (_, outcome) = journal_taken("trad");
    assert!(warned(&outcome, "no required minimum distribution").is_empty());
    // A withdrawal from a Roth account is not one that counts.
    let (book, outcome) = journal_taken("roth");
    assert_eq!(owed(&book, &outcome, 2026, "rmd-excise-tax"), "2500.00");
}

// ─── HSA ────────────────────────────────────────────────────────────────────

/// A person born `born` with an HSA of `coverage` who puts `personal` into it from their own account in `year`, and has
/// `payroll` put into it from pay.
fn health(year: i32, born: &str, coverage: &str, personal: &str, payroll: &str) -> (Book, Outcome) {
    let accounts = format!("  hsa : hsa\n    coverage {coverage}\n");
    let mut journal = format!("opening {}-12-31\n  checking 50_000 USD\n{year}-01-10 checking <- acme 50_000 USD #wages\n", year - 1);
    if personal != "0" {
        journal += &format!("{year}-02-01 checking -> hsa {personal} USD\n");
    }
    if payroll != "0" {
        journal += &format!("{year}-03-01 hsa <- acme {payroll} USD #wages\n");
    }
    let book = person("use us/hsa\n", born, "single", "", &accounts, &journal);
    let outcome = closed(&book, year);
    (book, outcome)
}

#[test]
fn the_hsa_limit_is_the_years_by_coverage_with_the_catch_up_from_55() {
    // (year, born, coverage, deposit, excess): 4,150 / 8,300, 4,300 / 8,550 and 4,400 / 8,750, and 1,000 more for a person who
    // reaches 55 in the year.
    let cases = [
        (2024, "1990-05-05", "self-only", "4_200", "50.00"),
        (2024, "1990-05-05", "family", "8_300", "none"),
        (2025, "1990-05-05", "self-only", "5_000", "700.00"),
        (2025, "1990-05-05", "family", "8_800", "250.00"),
        (2026, "1990-05-05", "self-only", "4_400", "none"),
        (2026, "1990-05-05", "family", "9_000", "250.00"),
        (2025, "1969-12-31", "self-only", "5_300", "none"),
        (2025, "1969-12-31", "self-only", "5_500", "200.00"),
        (2025, "1971-01-01", "self-only", "5_300", "1000.00"), // 54: the cap is 4,300
    ];
    for (year, born, coverage, deposit, excess) in cases {
        let (book, outcome) = health(year, born, coverage, deposit, "0");
        assert_eq!(tally(&book, &outcome, year, "hsa-excess"), excess, "{year} {coverage} born {born}, {deposit}");
        assert_eq!(tally(&book, &outcome, year, "excess-contributions"), excess);
    }
}

#[test]
fn what_is_over_the_hsa_limit_is_not_deducted_if_it_was_yours_and_is_income_if_it_was_pay() {
    // 5,000 of your own against 4,300: 4,300 deducted, 700 over, and 6% of it is 42 USD.
    let (book, outcome) = health(2025, "1990-05-05", "self-only", "5_000", "0");
    assert_eq!(tally(&book, &outcome, 2025, "adjustments"), "4300.00");
    assert_eq!(tally(&book, &outcome, 2025, "total-income"), "50000.00");
    assert_eq!(owed(&book, &outcome, 2025, "hsa-excess-tax"), "42.00");
    assert_eq!(warned(&outcome, "HSA contributions over the yearly limit").len(), 2, "the deposit that crossed it, and the year's return");
    // 5,000 from pay against 4,300: it came out of income, and 700 of it goes back in.
    let (book, outcome) = health(2025, "1990-05-05", "self-only", "0", "5_000");
    assert_eq!(tally(&book, &outcome, 2025, "adjustments"), "none");
    assert_eq!(tally(&book, &outcome, 2025, "total-income"), "50700.00", "50,000 of pay, less the 5,000 deferred, plus the 5,000 counted as pay, plus 700");
    assert_eq!(owed(&book, &outcome, 2025, "hsa-excess-tax"), "42.00");
    // The employer's and your own count against the one limit: 2,000 of yours and 3,000 of pay is 700 over.
    let (book, outcome) = health(2025, "1990-05-05", "self-only", "2_000", "3_000");
    assert_eq!(tally(&book, &outcome, 2025, "hsa-contributions"), "5000.00");
    assert_eq!(tally(&book, &outcome, 2025, "hsa-excess"), "700.00");
}

#[test]
fn what_the_owner_paid_into_an_hsa_is_a_deduction_and_what_pay_or_an_employer_paid_in_is_excluded_within_the_limit() {
    // The states that do not recognize an HSA (California, R&TC §17215.4) add back each: Form 8889 line 13 and line 9.
    let both = |own: &str, pay: &str| {
        let (book, outcome) = health(2025, "1990-05-05", "self-only", own, pay);
        let figure = |name: &str| tally(&book, &outcome, 2025, name);
        (figure("hsa-deduction"), figure("hsa-excluded"))
    };
    // 2,000 of the owner's own money: all of it deducted (Form 8889 line 13), none excluded.
    assert_eq!(both("2_000", "0"), ("2000.00".to_owned(), "none".to_owned()));
    // 3,000 put in from pay: all of it left out of wages (line 9), none deducted.
    assert_eq!(both("0", "3_000"), ("none".to_owned(), "3000.00".to_owned()));
    // Both, 5,000 against the 4,300 limit: the pay came second and crossed it, so 700 of it is income again (700 over the
    // limit) and only 3,000 - 700 = 2,300 is excluded; the 2,000 deducted is within the limit.
    assert_eq!(both("2_000", "3_000"), ("2000.00".to_owned(), "2300.00".to_owned()));
    // 5,000 of the owner's own money alone: the deduction stops at the limit, 4,300.
    assert_eq!(both("5_000", "0"), ("4300.00".to_owned(), "none".to_owned()));
    // 5,000 from pay alone: 4,300 excluded, 700 counted as pay again.
    assert_eq!(both("0", "5_000"), ("none".to_owned(), "4300.00".to_owned()));
}

#[test]
fn an_hsa_withdrawal_that_pays_no_medical_expense_is_income_with_a_fifth_added_before_65() {
    let accounts = "  hsa : hsa\n    coverage self-only\n";
    let taken = |born: &str, more: &str, to: &str| {
        let journal = format!("opening 2025-12-31\n  hsa 10_000 USD\n  checking 100 USD\n2026-03-01 hsa -> {to} 1_000 USD\n");
        let book = person("use us/hsa\n", born, "single", more, accounts, &journal);
        let outcome = closed(&book, 2026);
        (book, outcome)
    };
    let (book, outcome) = taken("1990-05-05", "", "checking");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-hsa-penalty"), "200.00");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "1000.00");
    let (book, outcome) = taken("1990-05-05", "", "dr-chen");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-hsa-penalty"), "none", "it paid a medical expense");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none");
    let (book, outcome) = taken("1960-01-01", "", "checking");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-hsa-penalty"), "none", "65 or older");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "1000.00", "but it is income");
    let (book, outcome) = taken("1990-05-05", "  disabled true\n", "checking");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-hsa-penalty"), "none", "disabled");
}

// ─── 529 ────────────────────────────────────────────────────────────────────

/// A 529 plan of `opened` for `me`, funded with 100,000 USD on January 15 of `year` and worth 125,000 USD on June 30: a fifth of
/// what comes out is earnings. `journal` is what is done with it, and `more` goes under the person.
fn college(year: i32, opened: &str, more: &str, journal: &str) -> (Book, Outcome) {
    let accounts = format!("  college : 529-plan\n    beneficiary me\n    opened {opened}\n  roth : roth-ira\n    established 2015-01-01\n");
    let journal = format!("opening {}-12-31\n  checking 100_000 USD\n{year}-01-15 checking -> college 100_000 USD\n{year}-06-30 college = 125_000 USD via market\n{journal}", year - 1);
    let book = person("use us/529\n", "1990-05-05", "single", more, &accounts, &journal);
    let outcome = closed(&book, year);
    (book, outcome)
}

#[test]
fn a_529_withdrawal_that_pays_no_education_expense_has_its_earnings_taxed_and_a_tenth_added() {
    // A fifth of 3,000 is earnings: 600 income and 60 USD.
    let (book, outcome) = college(2026, "2008-01-01", "", "2026-09-01 college -> checking 3_000 USD\n2026-09-02 college -> state-u 3_000 USD #education\n");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "600.00");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-529-penalty"), "60.00", "the second one paid tuition (`taking is paid`)");
    // The beneficiary's disability lifts the additional tax and not the income.
    let (book, outcome) = college(2026, "2008-01-01", "  disabled true\n", "2026-09-01 college -> checking 3_000 USD\n");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "600.00");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-529-penalty"), "none");
}

#[test]
fn school_tuition_is_qualified_up_to_the_years_limit() {
    // 2025: 10,000 USD. 12,000 USD of tuition has 2,400 of earnings in it, and a sixth of it is over: 400 USD income, 40 USD.
    let (book, outcome) = college(2025, "2008-01-01", "", "2025-09-01 college -> state-u 12_000 USD #k12-tuition\n");
    assert_eq!(tally(&book, &outcome, 2025, "k12-tuition"), "12000.00");
    assert_eq!(tally(&book, &outcome, 2025, "distributions"), "400.00");
    assert_eq!(owed(&book, &outcome, 2025, "nonqualified-529-penalty"), "40.00");
    // 2026: 20,000 USD. 25,000 USD has 5,000 of earnings, a fifth of it over: 1,000 USD income, 100 USD.
    let (book, outcome) = college(2026, "2008-01-01", "", "2026-09-01 college -> state-u 25_000 USD #k12-tuition\n");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "1000.00");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-529-penalty"), "100.00");
    // 20,000 USD in 2026 is under it.
    let (book, outcome) = college(2026, "2008-01-01", "", "2026-09-01 college -> state-u 20_000 USD #k12-tuition\n");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-529-penalty"), "none");
    // Two payments in a year share the limit: 6,000 and 6,000 in 2025, the second 2,000 over, a sixth of 1,200 earnings.
    let (book, outcome) = college(2025, "2008-01-01", "", "2025-09-01 college -> state-u 6_000 USD #k12-tuition\n2025-10-01 college -> state-u 6_000 USD #k12-tuition\n");
    assert_eq!(tally(&book, &outcome, 2025, "distributions"), "400.00");
}

#[test]
fn a_plan_open_for_15_years_may_move_up_to_the_ira_limit_to_a_roth_ira() {
    // 2026: 7,500 USD for a beneficiary of 36. 8,000 USD moved has 1,600 of earnings and 500 over: 100 USD income, 10 USD.
    let (book, outcome) = college(2026, "2008-01-01", "", "2026-10-01 college -> roth 8_000 USD\n");
    assert_eq!(tally(&book, &outcome, 2026, "roth-rollovers"), "8000.00");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "100.00");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-529-penalty"), "10.00");
    // 7,500 USD is the limit: nothing is over.
    let (book, outcome) = college(2026, "2008-01-01", "", "2026-10-01 college -> roth 7_500 USD\n");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "none");
    // A plan opened in 2020 is not 15 years old: the whole move is a withdrawal, 1,600 of earnings and 160 USD.
    let (book, outcome) = college(2026, "2020-01-01", "", "2026-10-01 college -> roth 8_000 USD\n");
    assert_eq!(tally(&book, &outcome, 2026, "distributions"), "1600.00");
    assert_eq!(owed(&book, &outcome, 2026, "nonqualified-529-penalty"), "160.00");
}

// ─── The saver's credit ─────────────────────────────────────────────────────

/// A filer of `status` born `born` with `more` under them, earning `wages` in 2025 and putting 1,000 USD in a Roth IRA, with
/// `before` and `after` written in the journal before and after the contribution.
fn credit(status: &str, born: &str, more: &str, wages: &str, before: &str, after: &str) -> (Book, Outcome) {
    let journal = format!("opening 2023-12-31\n  checking 500_000 USD\n{before}2025-01-10 checking <- acme {wages} USD #wages\n2025-03-16 checking -> roth 1_000 USD\n{after}");
    let book = person("use us/savers\n", born, status, more, "  roth : roth-ira\n    established 2010-01-01\n", &journal);
    let outcome = closed(&book, 2025);
    (book, outcome)
}

#[test]
fn the_credit_is_50_20_or_10_percent_by_the_bands_of_the_year_and_the_status() {
    // 2025 (Notice 2024-80): single 23,750 / 25,500 / 39,500, head of household 35,625 / 38,250 / 59,250. 1,000 USD saved.
    let cases = [
        ("single", "23_750", "500.00"),
        ("single", "23_750.01", "200.00"),
        ("single", "25_500", "200.00"),
        ("single", "25_500.01", "100.00"),
        ("single", "39_500", "100.00"),
        ("single", "39_500.01", "none"),
        ("separate", "23_750", "500.00"),
        ("head-of-household", "35_625", "500.00"),
        ("head-of-household", "35_625.01", "200.00"),
        ("head-of-household", "59_250", "100.00"),
        ("head-of-household", "59_251", "none"),
    ];
    for (status, wages, credit_of) in cases {
        let (book, outcome) = credit(status, "1990-05-05", "", wages, "", "");
        assert_eq!(tally(&book, &outcome, 2025, "credits"), credit_of, "{status}, adjusted gross income {wages}");
    }
}

#[test]
fn only_the_first_2000_a_person_saved_counts_and_a_student_or_a_minor_has_none() {
    // 5,000 saved is 2,000 at 50%.
    let journal = "opening 2024-12-31\n  checking 500_000 USD\n2025-01-10 checking <- acme 20_000 USD #wages\n2025-03-16 checking -> roth 5_000 USD\n";
    let book = person("use us/savers\n", "1990-05-05", "single", "", "  roth : roth-ira\n    established 2010-01-01\n", journal);
    let outcome = closed(&book, 2025);
    // The tax limits it (Form 8880, line 11): 20,000 - 15,750 = 4,250 taxable, 10% is 425.00 USD, less than the 1,000.
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "425.00");
    assert_eq!(tally(&book, &outcome, 2025, "savers-credit"), "425.00");
    let (book, outcome) = credit("single", "1990-05-05", "  student true\n", "20_000", "", "");
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "none");
    // 18 by the end of 2025 is born on or before 2008-01-01 (the day before the birthday is when an age is reached).
    let (book, outcome) = credit("single", "2008-01-01", "", "20_000", "", "");
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "425.00", "the tax of 4,250 USD at 10% is the least of the 500.00 and itself");
    let (book, outcome) = credit("single", "2008-01-02", "", "20_000", "", "");
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "none");
}

#[test]
fn distributions_of_the_testing_period_take_the_savings_back() {
    // 1,000 USD saved in 2025 less 300 taken in 2024 (after putting 5,000 in): 700 at 50%.
    let put_in = "2024-01-15 checking -> roth 5_000 USD\n2024-06-01 roth -> checking 300 USD\n";
    let (book, outcome) = credit("single", "1990-05-05", "", "20_000", put_in, "");
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "350.00");
    // And 400 more taken out on 2026-02-01, before the return is due, leaves 300 of the 1,000: 150 USD.
    let (book, outcome) = credit("single", "1990-05-05", "", "20_000", put_in, "2026-02-01 roth -> checking 400 USD\n");
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "150.00");
    // Taken out after the due day, it is no part of this return's.
    let (book, outcome) = credit("single", "1990-05-05", "", "20_000", put_in, "2026-04-20 roth -> checking 400 USD\n");
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "350.00");
}

#[test]
fn a_joint_return_adds_each_spouses_savings_at_the_rate_of_the_combined_income() {
    // 2025 joint: 47,500 / 51,000 / 79,000. Each puts 1,500 USD in a Roth IRA: 3,000 USD at 50%, then 20%.
    let accounts = "  alex-roth : roth-ira\n    established 2010-01-01\n  jordan-roth : roth-ira\n    established 2010-01-01\n    owner jordan\n";
    let journal = |wages: &str| format!("opening 2024-12-31\n  joint-checking 500_000 USD\n2025-01-10 joint-checking <- acme {wages} USD #wages\n2025-03-16 joint-checking -> alex-roth 1_500 USD\n2025-03-16 joint-checking -> jordan-roth 1_500 USD\n");
    let book = pair("use us/savers\n", "1980-04-12", "1990-06-21", accounts, &journal("47_500"));
    let outcome = closed(&book, 2025);
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "1500.00");
    let book = pair("use us/savers\n", "1980-04-12", "1990-06-21", accounts, &journal("47_500.01"));
    let outcome = closed(&book, 2025);
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "600.00");
    // Only Alex's 1,500 is saved: 750 USD.
    let book = pair("use us/savers\n", "1980-04-12", "1990-06-21", accounts, &journal("47_500").replace("2025-03-16 joint-checking -> jordan-roth 1_500 USD\n", ""));
    let outcome = closed(&book, 2025);
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "750.00");
}
