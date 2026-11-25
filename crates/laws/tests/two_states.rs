//! A person who files in more than one state: New Jersey, New York, California, Pennsylvania and Massachusetts, as a resident
//! of the days they lived there and as a nonresident of the income sourced to them, and the credit each gives for the tax of
//! another.
//!
//! Each case is worked by hand from the lines of the forms the systems cite (Form IT-203 and IT-112-R, Form NJ-1040NR and
//! Schedule NJ-COJ, Form 540NR and Schedule S, Form PA-40 and Schedule G-L, Form 1-NR/PY and the worksheet of line 30), on the
//! published rate schedules of 2025, and every figure is commented where it is asserted. The book of each case says where the
//! pay is earned (`works-in`) and where the property is (`located-in`), and nothing else tells a state about it.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_testkit::*;

fn figure(book: &Book, outcome: &Outcome, name: &str) -> String {
    tally(book, outcome, 2025, name)
}

/// What is owed under a name for 2025, as text; negative is a refund.
fn owed(book: &Book, outcome: &Outcome, name: &str) -> String {
    outcome.owing(2025, name).map_or("none".to_owned(), |q| q.display(book.scale(book.base)).to_string())
}

/// A person who lives in `system` the whole year, single, born in 1985, with an employer that works in `works` and a bank.
fn worker(system: &str, works: &str, journal: &str) -> Book {
    let text = format!(
        "base USD\nuse std\nuse {system}\n\nentity me : person\n  born 1985-06-15\n  filing single\n  lives {system}\n  checking : deposit\nentity acme : employer\n  works-in {works}\nentity bigbank : bank\n"
    );
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}

// ─── A New Jersey resident who works in New York ────────────────────────────

/// Pay of 100,000 USD for work done in New York and 1,000 USD of interest, in 2025, single; 6,000 USD withheld by New York and
/// 1,000 USD by New Jersey.
const COMMUTER: &str = "2025-03-01 checking <- acme 50_000 USD #wages\n2025-03-15 checking -> dtf 6_000 USD\n2025-03-15 checking -> nj-dot 1_000 USD\n2025-06-01 checking <- bigbank 1_000 USD #interest\n2025-09-01 checking <- acme 50_000 USD #wages\n";

#[test]
fn a_new_jersey_resident_who_works_in_new_york_files_in_both_and_new_jersey_credits_the_tax_new_york_charged() {
    let book = worker("us/nj", "us/ny", COMMUTER);
    let (laws, outcome) = run(&book, "2026-04-16");
    assert!(laws.system(axiom_laws::Origin::System(book.system("us/ny").unwrap())).file.is_some(), "no `use us/ny`: the employer's `works-in` brings the laws");
    let f = |name: &str| figure(&book, &outcome, name);
    // New York, Form IT-203. The Federal amount column: 101,000 USD of federal adjusted gross income (line 19) and of New York
    // adjusted gross income (line 31), less the 8,000 USD standard deduction (line 33): 93,000 USD taxable (line 37). The tax
    // of the rate schedule: 4% of 8,500 (340.00), 4.5% of 3,200 (144.00), 5.25% of 2,200 (115.50), 5.5% of 66,750
    // (3,671.25) and 6% of 12,350 (741.00) = 5,011.75, to the dollar 5,012 (line 38); the household credit is nothing at this income.
    assert_eq!((f("ny-agi").as_str(), f("ny-taxable-income").as_str(), f("ny-income-tax").as_str()), ("101000.00", "93000.00", "5012.00"));
    // The New York State amount column: the pay of the employer that works in New York, 100,000 USD; the interest has no
    // source of its own, and is not New York's (lines 1 and 2). The income percentage (line 45): 100,000 / 101,000 = 0.9901.
    assert_eq!((f("ny-b-wages").as_str(), f("ny-b-agi").as_str(), f("ny-income-percentage").as_str()), ("100000.00", "100000.00", "0.9901"));
    // The allocated tax (line 46): 5,012 x 0.9901 = 4,962.38 to the dollar, 4,962. 6,000 USD withheld: a refund of 1,038.
    assert_eq!(f("ny-allocated-tax"), "4962.00");
    assert_eq!(owed(&book, &outcome, "ny-income-tax"), "-1038.00");
    // New Jersey, Form NJ-1040: gross income 101,000 USD, the 1,000 USD exemption, 100,000 USD taxable, on Table A: 1.4% of
    // 20,000 (280.00), 1.75% of 15,000 (262.50), 3.5% of 5,000 (175.00), 5.525% of 35,000 (1,933.75) and 6.37% of 25,000 (1,592.50) = 4,243.75.
    assert_eq!((f("nj-gross-income").as_str(), f("nj-taxable-income").as_str(), f("nj-income-tax").as_str()), ("101000.00", "100000.00", "4243.75"));
    // Schedule NJ-COJ: line 1 is the New York State amount, 100,000 USD; line 2 the gross income, 101,000; line 3 their share,
    // 0.9900990 to seven places; line 8 is the tax of line 7 times that, 4,243.75 x 0.990099 = 4,201.73; box 9a is the tax New
    // York charged on it, 4,962.00. The credit is the lesser, 4,201.73.
    assert_eq!(f("nj-credit-for-new-york"), "4201.73");
    // New Jersey owes 4,243.75 less 4,201.73 less the 1,000 USD withheld: a refund of 957.98. There is no nonresident return.
    assert_eq!(owed(&book, &outcome, "nj-income-tax"), "-957.98");
    assert_eq!(f("nj-nr-income-tax"), "none");
}

#[test]
fn the_same_commuter_at_another_income_and_the_credit_is_the_lesser_of_the_two() {
    // 60,000 USD of pay and 1,000 USD of interest. New York: 61,000 USD adjusted gross income, 53,000 taxable, under 65,000 USD,
    // so the tax table: the middle of its 50 USD line, 53,025 USD: 600.00 at 13,900 and 5.5% of 39,125 (2,151.875), to the
    // dollar 2,752. The income percentage 60,000 / 61,000 = 0.9836, the allocated tax 2,752 x 0.9836 = 2,706.87, to the dollar 2,707.
    let journal = "2025-03-01 checking <- acme 30_000 USD #wages\n2025-06-01 checking <- bigbank 1_000 USD #interest\n2025-09-01 checking <- acme 30_000 USD #wages\n";
    let book = worker("us/nj", "us/ny", journal);
    let (_, outcome) = run(&book, "2026-04-16");
    let f = |name: &str| figure(&book, &outcome, name);
    assert_eq!((f("ny-income-tax").as_str(), f("ny-income-percentage").as_str(), f("ny-allocated-tax").as_str()), ("2752.00", "0.9836", "2707.00"));
    // New Jersey: 61,000 less 1,000 = 60,000 USD, on the tax table at 60,025 USD: 280.00, 262.50, 175.00 and 5.525% of 20,025
    // (1,106.38) = 1,823.88, to the dollar 1,824. NJ-COJ line 3 = 60,000 / 61,000 = 0.9836066, line 8 = 1,824 x 0.9836066 = 1,794.10,
    // which is less than the 2,707 New York charged.
    assert_eq!((f("nj-income-tax").as_str(), f("nj-credit-for-new-york").as_str()), ("1824.00", "1794.10"));
    assert_eq!(owed(&book, &outcome, "nj-income-tax"), "29.90");
}

#[test]
fn a_new_york_resident_who_works_in_new_jersey_files_in_both_and_new_york_gives_the_resident_credit() {
    // The other way round: the pay of 90,000 USD is New Jersey's, and New York's resident return (Form IT-201) gives the credit of
    // Form IT-112-R. New York: 82,000 USD taxable after the 8,000 standard deduction, on the schedule: 340.00 + 144.00 + 115.50 +
    // 3,671.25 + 6% of 1,350 (81.00) = 4,351.75, 4,352. New Jersey's return of a nonresident (Form NJ-1040NR): column A and column B
    // are both the 90,000 USD, the income percentage 1.0000, 1,000 USD of exemptions, 89,000 taxable on the table at 89,025 USD:
    // 280.00 + 262.50 + 175.00 + 1,933.75 + 6.37% of 14,025 (893.39) = 3,544.64, 3,545.
    let journal = "2025-03-01 checking <- acme 45_000 USD #wages\n2025-09-01 checking <- acme 45_000 USD #wages\n";
    let book = worker("us/ny", "us/nj", journal);
    let (_, outcome) = run(&book, "2026-04-16");
    let f = |name: &str| figure(&book, &outcome, name);
    assert_eq!((f("ny-income-tax").as_str(), f("nj-nr-tax-on-the-whole").as_str(), f("nj-income-percentage").as_str(), f("nj-nr-income-tax").as_str()), ("4352.00", "3545.00", "1", "3545.00"));
    // The credit of IT-112-R: line 25 is 4,352, line 26 the share the New Jersey income is of New York adjusted gross income, 1.0000,
    // line 27 their product, 4,352; line 24 is New Jersey's tax on it, 3,545. The credit is the lesser, 3,545.
    assert_eq!((f("ny-credit-for-new-jersey").as_str(), f("ny-resident-credit-taken").as_str()), ("3545.00", "3545.00"));
    assert_eq!(owed(&book, &outcome, "ny-income-tax"), "807.00");
    // New Jersey's nonresident return owes its tax: nothing is withheld.
    assert_eq!(owed(&book, &outcome, "nj-income-tax"), "3545.00");
}

#[test]
fn the_commuter_of_2024_and_of_2026_is_figured_on_the_rows_of_their_own_years() {
    // 2024 has the same New York rate schedule, standard deduction and New Jersey Table A as 2025, so the figures are the same:
    // 5,012 on the whole, 0.9901, 4,962 allocated, 4,243.75 for New Jersey, 4,201.73 credit.
    // 2026 has the rates the 2025 act set: 3.9% of 8,500 (331.50), 4.4% of 3,200 (140.80), 5.15% of 2,200 (113.30), 5.4% of 66,750
    // (3,604.50) and 5.9% of 12,350 (728.65) = 4,918.75, 4,919 on the whole, and 4,919 x 0.9901 = 4,870.30, 4,870 allocated. New
    // Jersey's table has not changed, so its credit is the same 4,201.73, the lesser of it and New York's tax.
    for (year, whole, allocated) in [(2024, "5012.00", "4962.00"), (2026, "4919.00", "4870.00")] {
        let journal = COMMUTER.replace("2025-", &format!("{year}-"));
        let book = worker("us/nj", "us/ny", &journal);
        let (_, outcome) = run(&book, &format!("{}-04-16", year + 1));
        let f = |name: &str| tally(&book, &outcome, year, name);
        assert_eq!((f("ny-income-tax").as_str(), f("ny-income-percentage").as_str(), f("ny-allocated-tax").as_str()), (whole, "0.9901", allocated), "{year}");
        assert_eq!((f("nj-income-tax").as_str(), f("nj-credit-for-new-york").as_str()), ("4243.75", "4201.73"), "{year}");
    }
}

#[test]
fn the_gain_on_selling_property_is_sourced_to_the_state_it_is_in() {
    // A Massachusetts resident sells land in Pennsylvania for 150,000 USD that cost 100,000 USD two years before: a long-term gain of
    // 50,000 USD. Pennsylvania taxes the gain of property inside it (Form PA-40, line 5): 3.07% of 50,000 = 1,535.00. Massachusetts
    // taxes it as long-term gain at 5%: 2,500.00 (no pay, and the exemption is against the 5.0% income of Part B only). The
    // worksheet credits the lesser of Pennsylvania's tax on it, 1,535.00, and the Massachusetts tax on it, 2,500.00: 965.00 is owed.
    let text = "base USD\nuse std\nuse us/ma\n\nentity me : person\n  born 1980-05-02\n  filing single\n  lives us/ma\n  checking : deposit\nentity seller : org\nentity buyer : org\nasset parcel : property\n  located-in us/pa\n\nopening 2023-05-01\n  checking 400_000 USD\n";
    let journal = "2023-06-01 checking -> seller 100_000 USD #purchase of parcel\n2025-06-20 checking <- buyer 150_000 USD #sale of parcel\n";
    let book = inline(&[("book.ax", text), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2026-04-16");
    let f = |name: &str| figure(&book, &outcome, name);
    assert_eq!((f("long-term-gains").as_str(), f("pa-taxable-income").as_str(), f("pa-income-tax").as_str()), ("50000.00", "50000.00", "1535.00"));
    assert_eq!((f("ma-income-tax").as_str(), f("ma-credit-for-pennsylvania").as_str()), ("2500.00", "1535.00"));
    assert_eq!(owed(&book, &outcome, "ma-income-tax"), "965.00");
}

#[test]
fn an_employer_that_moves_its_work_moves_the_source_of_the_pay_from_the_day_a_dated_line_says() {
    // Acme works in New York until June and in New Jersey from July 1 (`now works-in`): the March pay is New York's (10,000 USD of the
    // New York State amount column) and the September pay New Jersey's (10,000 USD of column B of Form NJ-1040NR). The dated line
    // alone names New Jersey, and its laws are read all the same.
    let text = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1985-06-15\n  filing single\n  lives us\n  checking : deposit\nentity acme : employer\n  works-in us/ny\n";
    let journal = "2025-03-01 checking <- acme 10_000 USD #wages\n2025-07-01 acme now works-in us/nj\n2025-09-01 checking <- acme 10_000 USD #wages\n";
    let book = inline(&[("book.ax", text), ("journal.ax", journal)]);
    let (laws, outcome) = run(&book, "2026-04-16");
    assert!(laws.system(axiom_laws::Origin::System(book.system("us/nj").unwrap())).file.is_some());
    let f = |name: &str| figure(&book, &outcome, name);
    assert_eq!((f("ny-b-wages").as_str(), f("nj-b-income").as_str()), ("10000.00", "10000.00"));
}

// ─── Someone who moves from California to New York in July ──────────────────

const MOVER: &str = "base USD\nuse std\n\nentity me : person\n  born 1985-06-15\n  filing single\n  lives us/ca from 2025-01-01 until 2025-06-30\n  lives us/ny from 2025-07-01\n  checking : deposit\nentity acme : employer\nentity bigbank : bank\n";

/// 30,000 USD of pay and 600 USD of interest while in California, 40,000 USD and 400 USD in New York.
const MOVES: &str = "2025-02-01 checking <- bigbank 600 USD #interest\n2025-03-01 checking <- acme 30_000 USD #wages\n2025-03-20 checking -> ftb 1_500 USD\n2025-09-01 checking <- acme 40_000 USD #wages\n2025-10-01 checking <- bigbank 400 USD #interest\n2025-10-15 checking -> dtf 1_000 USD\n";

#[test]
fn someone_who_moves_from_california_to_new_york_in_july_files_540nr_for_the_first_half_and_it_203_for_the_second() {
    let book = inline(&[("book.ax", MOVER), ("journal.ax", MOVES)]);
    let (laws, outcome) = run(&book, "2026-04-16");
    assert_eq!(laws.resident.as_ref().unwrap().days_home(axiom_laws::Origin::System(book.system("us/ny").unwrap()), 2025), 184, "July 1 to December 31");
    let f = |name: &str| figure(&book, &outcome, name);
    // The whole year's income: 71,000 USD of federal adjusted gross income, in both states' first column.
    // California, Form 540NR. Line 19: 71,000 less the 5,706 USD standard deduction, 65,294 USD. The tax of its table, at the
    // middle of the 100 USD step, 65,300: 1% of 11,079 (110.79), 2% of 15,185 (303.70), 4% of 15,188 (607.52), 6% of 16,090 (965.40)
    // and 8% of 7,758 (620.64) = 2,608.05, 2,608 (line 31).
    assert_eq!((f("ca-adjusted-gross-income").as_str(), f("ca-taxable-income").as_str(), f("ca-income-tax").as_str()), ("71000.00", "65294.00", "2608.00"));
    // Column E: the first half's pay and interest, 30,600 USD. Its share of the whole, 30,600 / 71,000 = 0.4310, cuts the
    // deduction to 2,459.29 (Part IV); California taxable income is 30,600 - 2,459.29 = 28,140.71 (line 35). The rate is 2,608 /
    // 65,294 = 0.0399 (line 36), the tax before the exemption credit 28,140.71 x 0.0399 = 1,122.81, 1,123 (line 37).
    assert_eq!((f("ca-source-agi").as_str(), f("ca-deduction-percentage").as_str(), f("ca-source-taxable-income").as_str()), ("30600.00", "0.431", "28140.71"));
    assert_eq!((f("ca-tax-rate").as_str(), f("ca-tax-on-source").as_str()), ("0.0399", "1123.00"));
    // The exemption credit percentage is 28,140.71 / 65,294 = 0.4310 (line 38): the 153 USD credit is 65.94 (line 39). The tax
    // is 1,123 - 65.94 = 1,057.06, and with 1,500 USD withheld California refunds 442.94.
    assert_eq!((f("ca-exemption-percentage").as_str(), f("ca-prorated-exemption-credits").as_str(), f("ca-net-tax").as_str()), ("0.431", "65.94", "1057.06"));
    assert_eq!(f("ca-total-tax"), "1057.06");
    assert_eq!(owed(&book, &outcome, "ca-income-tax"), "-442.94");
    // New York, Form IT-203. The Federal amount column: 71,000 USD, 63,000 taxable after the 8,000 deduction, on the table (under
    // 65,000 USD) at 63,025: 600.00 + 5.5% of 49,125 (2,701.875) = 3,301.875, 3,302 (line 38). The New York State amount column:
    // the second half's pay and interest, 40,400 USD. The income percentage 40,400 / 71,000 = 0.5690 (line 45); the allocated
    // tax is 3,302 x 0.5690 = 1,878.84, 1,879 (line 46). With 1,000 USD withheld New York is owed 879.
    assert_eq!((f("ny-agi").as_str(), f("ny-taxable-income").as_str(), f("ny-income-tax").as_str()), ("71000.00", "63000.00", "3302.00"));
    assert_eq!((f("ny-b-agi").as_str(), f("ny-income-percentage").as_str(), f("ny-allocated-tax").as_str()), ("40400.00", "0.569", "1879.00"));
    assert_eq!(owed(&book, &outcome, "ny-income-tax"), "879.00");
    // Nothing was earned in the other's state during the days of the residence, so neither gives the credit.
    assert_eq!((f("ca-other-state-credit-taken").as_str(), f("ny-resident-credit-taken").as_str()), ("none", "none"));
}

#[test]
fn a_payment_to_a_state_before_the_residence_is_not_that_states() {
    let book = inline(&[("book.ax", MOVER), ("journal.ax", &format!("{MOVES}2025-02-10 checking -> dtf 700 USD\n"))]);
    let (_, outcome) = run(&book, "2026-04-16");
    assert_eq!(owed(&book, &outcome, "ny-income-tax"), "879.00", "the New York payment of February is dated in the days of California");
}

// ─── A Massachusetts resident with a Pennsylvania rental ────────────────────

/// A house in Pennsylvania, bought on 2023-06-01 for 220,000 USD with 40,000 USD of land, in service from 2023-07-01.
const RENTAL: &str = "base USD\nuse std\nuse us/ma\nuse us/rental\n\nentity me : person\n  born 1980-05-02\n  filing single\n  lives us/ma\n  checking : deposit\nentity acme : employer\nentity seller : org\nentity tenant : tenant\nentity county : government\n  purpose property-tax\nasset house : rental-home\n  in-service 2023-07-01\n  land 40_000 USD\n  located-in us/pa\n\nopening 2023-05-01\n  checking 400_000 USD\n";

fn landlord_year() -> String {
    let mut journal = "2023-06-01 checking -> seller 220_000 USD #purchase of house\n2025-03-01 checking <- acme 40_000 USD #wages\n2025-03-15 checking -> ma-dor 3_000 USD\n2025-04-01 checking -> county 3_000 USD #property-tax of house\n2025-09-01 checking <- acme 40_000 USD #wages\n".to_owned();
    for month in 1..=12 {
        journal += &format!("2025-{month:02}-05 checking <- tenant 1_500 USD #rent of house\n");
    }
    journal
}

#[test]
fn a_massachusetts_resident_with_a_pennsylvania_rental_files_in_pennsylvania_and_massachusetts_credits_its_tax() {
    let book = inline(&[("book.ax", RENTAL), ("journal.ax", &landlord_year())]);
    let (laws, outcome) = run(&book, "2026-04-16");
    assert!(laws.system(axiom_laws::Origin::System(book.system("us/pa").unwrap())).file.is_some(), "`located-in us/pa` brings the laws of Pennsylvania");
    let f = |name: &str| figure(&book, &outcome, name);
    // Pennsylvania, Form PA-40, a nonresident: the rents of the property inside it, 12 x 1,500 = 18,000 USD, less the 3,000 USD of
    // property tax and the year's depreciation of the building. 180,000 USD over 27.5 years from the middle of July 2023: by the end
    // of 2025, 29.5 months of 330 are recovered (16,090.91 USD) and by the end of 2024, 17.5 (9,545.45), so 6,545.46 USD. Net rents
    // are 18,000 - 3,000 - 6,545.46 = 8,454.54 USD. The pay has no source in Pennsylvania, and is not reported. 3.07% of 8,454.54 is 259.55.
    assert_eq!((f("rental-income").as_str(), f("rental-expenses").as_str(), f("rental-depreciation").as_str()), ("18000.00", "3000.00", "6545.46"));
    assert_eq!((f("pa-rents").as_str(), f("pa-taxable-income").as_str(), f("pa-income-tax").as_str()), ("8454.54", "8454.54", "259.55"));
    assert_eq!(owed(&book, &outcome, "pa-income-tax"), "259.55");
    // Massachusetts, Form 1: Part B income is the pay and the rents, 80,000 + 8,454.54 = 88,454.54 USD, less the 4,400 USD exemption,
    // 84,054.54 USD at 5%: 4,202.73.
    assert_eq!((f("ma-five-percent-income").as_str(), f("ma-prorated-exemptions").as_str(), f("ma-taxable-income").as_str(), f("ma-income-tax").as_str()), ("88454.54", "4400.00", "84054.54", "4202.73"));
    // The credit (line 30 worksheet): line 3 is the 5.0% income taxed by Pennsylvania over the 5.0% income, 8,454.54 / 88,454.54;
    // line 7 is the tax of line 4 times it, 4,202.73 x 0.0955 = 401.70; line 8 is Pennsylvania's tax on it, 259.55. The credit is the
    // lesser, 259.55, and Massachusetts is owed 4,202.73 - 259.55 less the 3,000 USD withheld = 943.18.
    assert_eq!(f("ma-credit-for-pennsylvania"), "259.55");
    assert_eq!(owed(&book, &outcome, "ma-income-tax"), "943.18");
}

#[test]
fn the_same_rental_for_a_couple_changes_the_exemption_and_not_the_credit_when_pennsylvania_charges_less() {
    // Joint, 8,800 USD of exemptions: 88,454.54 - 8,800 = 79,654.54 at 5% is 3,982.73 (3,982.727). The limit of the worksheet is
    // 3,982.73 x 8,454.54 / 88,454.54 = 380.68, and Pennsylvania's tax 259.55 is the lesser again.
    let book = RENTAL.replace("entity me : person\n  born 1980-05-02\n  filing single\n  lives us/ma\n  checking : deposit\n", "entity family : household\n  filing joint\n  lives us/ma\nentity me : person\n  born 1980-05-02\n  member family\nentity chase : bank\n  checking : deposit\n    owner family\n");
    let book = inline(&[("book.ax", &book), ("journal.ax", &landlord_year())]);
    let (_, outcome) = run(&book, "2026-04-16");
    let f = |name: &str| figure(&book, &outcome, name);
    assert_eq!((f("ma-prorated-exemptions").as_str(), f("ma-income-tax").as_str(), f("ma-credit-for-pennsylvania").as_str()), ("8800.00", "3982.73", "259.55"));
}

// ─── A resident of the whole year, whose figures do not move ────────────────

/// A single resident of `system` for the whole of 2025 with 70,000 USD of pay, whose employer works nowhere in particular.
fn resident(system: &str) -> (Book, Outcome) {
    let book = worker_without_a_place(system, "2025-03-01 checking <- acme 35_000 USD #wages\n2025-09-01 checking <- acme 35_000 USD #wages\n");
    let (_, outcome) = run(&book, "2026-04-16");
    (book, outcome)
}

fn worker_without_a_place(system: &str, journal: &str) -> Book {
    let text = format!("base USD\nuse std\nuse {system}\n\nentity me : person\n  born 1985-06-15\n  filing single\n  lives {system}\n  checking : deposit\nentity acme : employer\n");
    inline(&[("book.ax", &text), ("journal.ax", journal)])
}

#[test]
fn a_resident_of_the_whole_year_has_the_figures_of_the_resident_return_and_none_of_the_others() {
    // New York, 70,000 USD of pay: 62,000 USD taxable, on the table at 62,025 USD: 600.00 + 5.5% of 48,125 (2,646.875), 3,247.
    let (book, outcome) = resident("us/ny");
    // Form IT-201: no income percentage, no allocation, and nothing for the others to credit.
    assert_eq!((figure(&book, &outcome, "ny-income-tax").as_str(), figure(&book, &outcome, "ny-income-percentage").as_str(), figure(&book, &outcome, "ny-allocated-tax").as_str()), ("3247.00", "none", "none"));
    assert_eq!((figure(&book, &outcome, "ny-resident-credit-taken").as_str(), figure(&book, &outcome, "ny-credit-tax").as_str(), owed(&book, &outcome, "ny-income-tax").as_str()), ("none", "none", "3247.00"));
    // New Jersey: 69,000 USD taxable on the table at 69,025 USD: 280.00 + 262.50 + 175.00 + 5.525% of 29,025 (1,603.63) = 2,321.13, 2,321.
    let (book, outcome) = resident("us/nj");
    assert_eq!((figure(&book, &outcome, "nj-income-tax").as_str(), figure(&book, &outcome, "nj-nr-income-tax").as_str(), figure(&book, &outcome, "nj-credit-taken").as_str()), ("2321.00", "none", "none"));
    assert_eq!(owed(&book, &outcome, "nj-income-tax"), "2321.00");
    // California: 64,294 USD taxable, on the table at 64,300: 110.79 + 303.70 + 607.52 + 965.40 + 8% of 6,758 (540.64) = 2,528.05, 2,528,
    // less the 153 USD credit: 2,375. Nothing is prorated and the credit for another state is nothing.
    let (book, outcome) = resident("us/ca");
    assert_eq!((figure(&book, &outcome, "ca-income-tax").as_str(), figure(&book, &outcome, "ca-total-tax").as_str(), figure(&book, &outcome, "ca-other-state-credit-taken").as_str()), ("2528.00", "2375.00", "none"));
    // Pennsylvania: 3.07% of 70,000.
    let (book, outcome) = resident("us/pa");
    assert_eq!((figure(&book, &outcome, "pa-income-tax").as_str(), figure(&book, &outcome, "pa-resident-credit-taken").as_str()), ("2149.00", "none"));
    // Massachusetts: 70,000 less 4,400 USD at 5%.
    let (book, outcome) = resident("us/ma");
    assert_eq!((figure(&book, &outcome, "ma-income-tax").as_str(), figure(&book, &outcome, "ma-prorated-exemptions").as_str(), figure(&book, &outcome, "ma-credit-taken").as_str()), ("3280.00", "4400.00", "none"));
}

// ─── The reverse credit ─────────────────────────────────────────────────────

#[test]
fn california_gives_a_nonresident_the_credit_for_the_tax_of_the_state_they_live_in_when_that_state_says_it_charged_some() {
    // 50,000 USD of pay for work done in California, by a person who lives elsewhere. Form 540NR: the whole is California's income;
    // line 19 is 44,294 USD, its tax 1,193 on the table at 44,300; the rate 1,193 / 44,294 = 0.0269, the tax of line 37 44,294 x
    // 0.0269 = 1,191.51, 1,192, less the 153 USD credit: 1,039. The state they live in (Arizona, which has yet to count its own
    // tax: a law of the project stands in) charged 500 USD on 60,000 USD, so 500 x 50,000 / 60,000 = 416.67 is the tax on the
    // California income; that is less than California's tax on it. The credit is 416.67 and California owes 622.33.
    let project = "law arizona-stands-in\n  each year closing 04-15\n  count 500 USD as az-credit-tax\n  count 60_000 USD as az-credit-income\n";
    let text = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1985-06-15\n  filing single\n  lives us\n  checking : deposit\nentity acme : employer\n  works-in us/ca\n";
    let book = inline(&[("book.ax", text), ("stand-in.ax", project), ("journal.ax", "2025-03-01 checking <- acme 25_000 USD #wages\n2025-09-01 checking <- acme 25_000 USD #wages\n")]);
    let (_, outcome) = run(&book, "2026-04-16");
    let f = |name: &str| figure(&book, &outcome, name);
    assert_eq!((f("ca-income-tax").as_str(), f("ca-tax-rate").as_str(), f("ca-tax-on-source").as_str(), f("ca-net-tax").as_str()), ("1193.00", "0.0269", "1192.00", "1039.00"));
    assert_eq!((f("ca-credit-for-arizona").as_str(), f("ca-total-tax").as_str()), ("416.67", "622.33"));
}
