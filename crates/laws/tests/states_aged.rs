//! What the states add for a filer 65 or older and for a blind one, each worked by hand from the figures its system
//! cites. A single filer born 1950-06-15 who is blind has both conditions; a household of two (the first born
//! 1950-03-04, the second born 1990-02-02 and blind) has one of each, so the amounts are read from its members. Pay is
//! 50,000 USD on 2026-02-01 (2025-02-01 for the years noted), with nothing withheld, so adjusted gross income is 50,000 USD.


use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

/// A filer of `system` (`kind` is her kind, `props` more lines under her), born and blind or not as `who` says, paid `wages`.
fn filer(filing: &str, system: &str, kind: &str, props: &str, who: (&str, bool), year: i32, wages: &str) -> Book {
    let (born, blind) = who;
    let blind = if blind { "  blind true\n" } else { "" };
    let book = format!("base USD\nuse std\nuse {system}\n\nentity me : {kind}\n  born {born}\n  filing {filing}\n{blind}{props}  lives {system}\n  checking : deposit\nentity acme : employer\n");
    inline(&[("book.ax", &book), ("journal.ax", &format!("{year}-02-01 checking <- acme {wages} USD #wages\n"))])
}

/// A single filer.
fn lone(system: &str, kind: &str, props: &str, born: &str, blind: bool, year: i32, wages: &str) -> Book {
    filer("single", system, kind, props, (born, blind), year, wages)
}

/// The household of two, joint.
fn pair(system: &str, kinds: (&str, &str), props: &str, year: i32, wages: &str) -> Book {
    let book = format!(
        "base USD\nuse std\nuse {system}\n\nentity family : {}\n  filing joint\n{props}  lives {system}\n\
         entity me : {}\n  born 1950-03-04\n  member family\n\
         entity jordan : {}\n  born 1990-02-02\n  blind true\n  member family\n\
         entity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n",
        kinds.1, kinds.0, kinds.0
    );
    inline(&[("book.ax", &book), ("journal.ax", &format!("{year}-02-01 joint-checking <- acme {wages} USD #wages\n"))])
}

/// The tallies of the year's return, as text, in the order asked.
#[track_caller]
fn tallies(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

const PERSON: &str = "person";
const PLAIN: (&str, &str) = ("person", "household");

#[test]
fn mississippi_adds_1500_to_the_exemptions_for_each_condition() {
    // Single: exemptions 6,000 + 1,500 + 1,500 = 9,000; 50,000 - 2,300 - 9,000 = 38,700.
    let book = lone("us/ms", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ms-age-blind-exemption", "ms-taxable-income"]), ["3000.00", "38700.00"]);
    // Joint, one of each: exemptions 12,000 + 3,000 = 15,000; 50,000 - 4,600 - 15,000 = 30,400.
    let book = pair("us/ms", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ms-age-blind-exemption", "ms-taxable-income"]), ["3000.00", "30400.00"]);
    // Separate, born 1950, not blind: the additional exemption is halved with the rest, (12,000 + 1,500) / 2 = 6,750;
    // 50,000 - 2,300 - 6,750 = 40,950.
    let book = filer("separate", "us/ms", PERSON, "", ("1950-06-15", false), 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ms-taxable-income"]), ["40950.00"]);
}

#[test]
fn arizona_takes_2100_for_age_and_1500_for_blindness_before_the_standard_deduction() {
    // 2026 has no deduction row: 2025's 15,750 serves. 50,000 - 3,600 - 15,750 = 30,650; tax 2.5% = 766.25.
    let book = lone("us/az", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["az-age-blind-exemption", "az-taxable-income", "az-income-tax"]), ["3600.00", "30650.00", "766.00"]);
    let book = pair("us/az", PLAIN, "", 2025, "50_000");
    // Joint 2025: 31,500 deduction; 50,000 - 3,600 - 31,500 = 14,900.
    assert_eq!(tallies(&book, 2025, &["az-age-blind-exemption", "az-taxable-income"]), ["3600.00", "14900.00"]);
}

#[test]
fn delaware_adds_2500_to_the_standard_deduction_for_each_condition() {
    // 53,250 - (3,250 + 5,000) = 45,000. Tax: 0% to 2,000; 2.2% of 3,000 = 66; 3.9% of 5,000 = 195; 4.8% of 10,000 = 480;
    // 5.2% of 5,000 = 260; 5.55% of 20,000 = 1,110: 2,111 at 45,000, and the Tax Table's line of 45,000 to 45,050 is taxed at its
    // middle, 45,025: 2,111 + 5.55% of 25 = 2,112.39, to the dollar 2,112; less the credit of 110 for the filer and 110 more
    // for a filer 60 or older: 1,892.
    let book = lone("us/de", PERSON, "", "1950-06-15", true, 2026, "53_250");
    assert_eq!(tallies(&book, 2026, &["de-age-blind-deduction", "de-taxable-income", "de-income-tax"]), ["5000.00", "45000.00", "1892.00"]);
}

#[test]
fn kansas_adds_850_or_700_to_the_standard_deduction_for_each_condition() {
    // Single: 3,605 + 1,700 = 5,305; exemption 9,160; 50,000 - 5,305 - 9,160 = 35,535. Tax: 5.2% of 23,000 = 1,196, and
    // 5.58% of 12,535 = 699.453, 699.45: 1,895.45.
    let book = lone("us/ks", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ks-age-blind-deduction", "ks-taxable-income", "ks-income-tax"]), ["1700.00", "35535.00", "1895.00"]);
    // Joint, one of each: 700 each, 1,400; 8,240 + 1,400 = 9,640; exemption 18,320; 50,000 - 9,640 - 18,320 = 22,040.
    let book = pair("us/ks", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ks-age-blind-deduction", "ks-taxable-income"]), ["1400.00", "22040.00"]);
}

#[test]
fn minnesota_adds_to_the_standard_deduction_before_it_is_cut_for_income() {
    // Single: 15,300 + 2 * 2,000 = 19,300; 50,000 - 19,300 = 30,700.
    let book = lone("us/mn", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["mn-age-blind-deduction", "mn-standard-deduction", "mn-taxable-income"]), ["4000.00", "19300.00", "30700.00"]);
    // Joint, one of each: 30,600 + 2 * 1,600 = 33,800; 50,000 - 33,800 = 16,200.
    let book = pair("us/mn", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["mn-age-blind-deduction", "mn-standard-deduction", "mn-taxable-income"]), ["3200.00", "33800.00", "16200.00"]);
    // Income over the first threshold cuts the whole sum: 300,000 USD of pay is 55,600 over 244,400 (the second
    // threshold, 337,800, is not reached), 3% is 1,668, under 80% of 19,300: 19,300 - 1,668 = 17,632.
    let book = lone("us/mn", PERSON, "", "1950-06-15", true, 2026, "300_000");
    assert_eq!(tallies(&book, 2026, &["mn-age-blind-deduction", "mn-standard-deduction"]), ["4000.00", "17632.00"]);
}

#[test]
fn nebraska_adds_to_the_standard_deduction_for_each_condition() {
    // Single 2026: 8,850 + 2 * 2,050 = 12,950; 50,000 - 12,950 = 37,050.
    let book = lone("us/ne", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ne-age-blind-deduction", "ne-taxable-income"]), ["4100.00", "37050.00"]);
    // Joint, one of each: 2 * 1,700.
    let book = pair("us/ne", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ne-age-blind-deduction"]), ["3400.00"]);
}

#[test]
fn vermont_adds_the_amount_per_box_of_the_year() {
    // 2025: 1,250 each, 2,500; 7,650 + 2,500 = 10,150; exemption 5,300; 50,000 - 10,150 - 5,300 = 34,550.
    let book = lone("us/vt", PERSON, "", "1950-06-15", true, 2025, "50_000");
    assert_eq!(tallies(&book, 2025, &["vt-age-blind-deduction", "vt-taxable-income"]), ["2500.00", "34550.00"]);
    // 2024: 1,200 each.
    let book = lone("us/vt", PERSON, "", "1950-06-15", true, 2024, "50_000");
    assert_eq!(tallies(&book, 2024, &["vt-age-blind-deduction"]), ["2400.00"]);
}

#[test]
fn illinois_adds_1000_to_the_exemption_allowance_and_a_person_is_65_by_the_last_day_of_the_year() {
    // Single: 2,925 + 2 * 1,000 = 4,925; 50,000 - 4,925 = 45,075; 4.95% = 2,231.2125, 2,231.21.
    let book = lone("us/il", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["il-age-blind-exemption", "il-exemptions", "il-taxable-income", "il-income-tax"]), ["2000.00", "4925.00", "45075.00", "2231.00"]);
    // Joint, one of each: 2 * 2,925 + 2,000 = 7,850; 42,150.
    let book = pair("us/il", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["il-exemptions", "il-taxable-income"]), ["7850.00", "42150.00"]);
    // Born 1961-12-31 turns 65 on 2026-12-31; born 1962-01-01, the day after: not by the last day, though the federal
    // rule (the day before the birthday) counts that one.
    let early = lone("us/il", PERSON, "", "1961-12-31", false, 2026, "50_000");
    let late = lone("us/il", PERSON, "", "1962-01-01", false, 2026, "50_000");
    assert_eq!(tallies(&early, 2026, &["il-age-blind-exemption"]), ["1000.00"]);
    assert_eq!(tallies(&late, 2026, &["il-age-blind-exemption", "additional-standard-deduction"]), ["none", "2050.00"]);
}

#[test]
fn maryland_adds_1000_beside_the_exemption_that_is_cut_for_income() {
    // 2026, single in kent, 90,000 USD: the 3,200 exemption of the filer; the 1,000 each is not cut. Born 1950, blind.
    let book = lone("us/md", "md-person", "  md-county kent\n", "1950-06-15", true, 2026, "90_000");
    // Standard deduction 3,400 (see the Maryland cases): 90,000 - 3,400 - 3,200 - 2,000 = 81,400.
    assert_eq!(tallies(&book, 2026, &["md-age-blind-exemption", "md-taxable-income"]), ["2000.00", "81400.00"]);
    let late = lone("us/md", "md-person", "  md-county kent\n", "1962-01-01", false, 2026, "90_000");
    assert_eq!(tallies(&late, 2026, &["md-age-blind-exemption"]), ["none"], "65 on the last day of the year, not the day before");
}

#[test]
fn new_jersey_adds_1000_for_age_and_1000_for_blindness() {
    // 50,000 - 1,000 - 2,000 = 47,000.
    let book = lone("us/nj", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["nj-age-blind-exemption", "nj-taxable-income"]), ["2000.00", "47000.00"]);
    let late = lone("us/nj", PERSON, "", "1962-01-01", false, 2026, "50_000");
    assert_eq!(tallies(&late, 2026, &["nj-age-blind-exemption"]), ["none"], "born in 1962 is 65 in 2027 (born 1960 or earlier in 2025)");
}

#[test]
fn wisconsin_adds_250_for_age_and_nothing_for_blindness() {
    // 700 + 250 = 950.
    let book = lone("us/wi", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["wi-aged-exemption", "wi-exemptions"]), ["250.00", "950.00"]);
    let blind_only = lone("us/wi", PERSON, "", "1990-01-01", true, 2026, "50_000");
    assert_eq!(tallies(&blind_only, 2026, &["wi-aged-exemption", "wi-exemptions"]), ["none", "700.00"]);
}

#[test]
fn hawaii_adds_one_exemption_for_age_and_gives_a_blind_filer_the_disability_exemption_in_place_of_both() {
    // 2026 has no exemption row: 2025's 1,144 serves. Aged and not blind: exemptions 1,144 + 1,144; standard deduction
    // 8,000; 50,000 - 8,000 - 2,288 = 39,712.
    let book = lone("us/hi", PERSON, "", "1950-06-15", false, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["hi-aged-exemption", "hi-taxable-income"]), ["1144.00", "39712.00"]);
    // Blind as well: the exemption for disability, 7,000 (the 2025 row serves), is in place of the regular one and of the
    // one for age: 50,000 - 8,000 - 7,000 = 35,000. (Until the disability exemption was modeled this was 39,712.)
    let book = lone("us/hi", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["hi-disability-exemption", "hi-exemptions", "hi-taxable-income"]), ["7000.00", "7000.00", "35000.00"]);
}

#[test]
fn virginia_adds_800_for_each_condition() {
    // 50,000 - 8,750 - (930 + 1,600) = 38,720, less the age deduction of 12,000 USD (the income, 50,000, is not over the limit
    // of 50,000): 26,720.
    let book = lone("us/va", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["va-age-blind-exemption", "va-taxable-income"]), ["1600.00", "26720.00"]);
}

#[test]
fn massachusetts_adds_700_for_age_and_2200_for_blindness() {
    // Part B: 50,000 - 4,400 - 2,900 = 42,700; at 5%.
    let book = lone("us/ma", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ma-age-blind-exemption", "ma-taxable-income"]), ["2900.00", "42700.00"]);
    let blind_only = lone("us/ma", PERSON, "", "1990-01-01", true, 2026, "50_000");
    assert_eq!(tallies(&blind_only, 2026, &["ma-age-blind-exemption"]), ["2200.00"]);
}

#[test]
fn oregon_adds_to_the_standard_deduction_1200_or_1000_for_each_condition() {
    let book = lone("us/or", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["or-age-blind-deduction"]), ["2400.00"]);
    let book = pair("us/or", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["or-age-blind-deduction"]), ["2000.00"]);
}

#[test]
fn missouri_follows_the_federal_additional_standard_deduction() {
    // Single: 16,100 + 2 * 2,050 = 20,200. Joint, one of each: 32,200 + 2 * 1,650 = 35,500.
    let book = lone("us/mo", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["mo-standard-deduction"]), ["20200.00"]);
    let book = pair("us/mo", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["mo-standard-deduction"]), ["35500.00"]);
}

#[test]
fn the_district_keeps_the_federal_amounts_beside_its_own_standard_deduction() {
    // 2025: 15,000 + 2 * 2,000 = 19,000; 50,000 - 19,000 = 31,000.
    let book = lone("us/dc", PERSON, "", "1950-06-15", true, 2025, "50_000");
    assert_eq!(tallies(&book, 2025, &["dc-age-blind-deduction", "dc-taxable-income"]), ["4000.00", "31000.00"]);
}

#[test]
fn california_adds_a_credit_of_a_persons_for_each_condition_and_the_phase_out_reduces_each() {
    // 158 each, 316.
    let book = lone("us/ca", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ca-age-blind-credits", "ca-exemption-credits"]), ["316.00", "158.00"]);
    // Joint, one of each: a person's credit is 316 / 2 = 158 each.
    let book = pair("us/ca", PLAIN, "", 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ca-age-blind-credits", "ca-exemption-credits"]), ["316.00", "316.00"]);
    // 270,000 USD, 9,222 over the single threshold of 260,778: 4 steps of 2,500, 24 less: 134 each, 268 and 134.
    let book = lone("us/ca", PERSON, "", "1950-06-15", true, 2026, "270_000");
    assert_eq!(tallies(&book, 2026, &["ca-age-blind-credits", "ca-exemption-credits"]), ["268.00", "134.00"]);
}

#[test]
fn kentucky_takes_40_for_each_condition_off_the_tax_and_not_below_nothing() {
    // 50,000 - 3,360 = 46,640; 3.5% = 1,632.40, less 80: 1,552.40.
    let book = lone("us/ky", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ky-age-blind-credit", "ky-taxable-income", "ky-income-tax"]), ["80.00", "46640.00", "1552.40"]);
    // 2,000 USD of pay is under the deduction: no tax, and the credits take nothing.
    let book = lone("us/ky", PERSON, "", "1950-06-15", true, 2026, "2_000");
    assert_eq!(tallies(&book, 2026, &["ky-age-blind-credit", "ky-income-tax"]), ["80.00", "none"]);
}

#[test]
fn iowa_takes_20_for_each_condition_beside_the_credit_of_each_exemption() {
    // Iowa taxable income is the federal: 50,000 - (16,100 + 4,100) - 6,000 (the deduction for seniors) = 23,800.
    // 3.8% = 904.40; credits 40 + 40 = 80: 824.40.
    let book = lone("us/ia", PERSON, "", "1950-06-15", true, 2026, "50_000");
    assert_eq!(tallies(&book, 2026, &["ia-age-blind-credit", "ia-taxable-income", "ia-exemption-credit", "ia-income-tax"]), ["40.00", "23800.00", "80.00", "824.00"]);
}

#[test]
fn indiana_adds_1000_to_the_exemptions_for_each_condition_and_500_for_age_under_40000() {
    // 2025 (the latest the amounts are published for). Single, 65 and blind, AGI 30,000: 1,000 + 1,000 + 500 = 2,500 more;
    // 1,000 + 2,500 = 3,500; 30,000 - 3,500 = 26,500.
    let book = lone("us/in", "in-person", "  county marion\n", "1950-06-15", true, 2025, "30_000");
    assert_eq!(tallies(&book, 2025, &["in-age-blind-exemption", "in-exemptions", "in-taxable-income"]), ["2500.00", "3500.00", "26500.00"]);
    // Joint, one of each (the one 65 is 1,000 + 500, the blind one 1,000): 2,000 + 2,500 = 4,500; 25,500.
    let book = pair("us/in", ("person", "in-household"), "  county marion\n", 2025, "30_000");
    assert_eq!(tallies(&book, 2025, &["in-age-blind-exemption", "in-exemptions", "in-taxable-income"]), ["2500.00", "4500.00", "25500.00"]);
}

#[test]
fn a_birthday_not_written_costs_the_state_return_only_the_line() {
    // Kentucky, single, no `born`: the return is figured, the credit is not, and it is said where `us` counts the filers.
    let book = inline(&[(
        "book.ax",
        "base USD\nuse std\nuse us/ky\n\nentity me : person\n  filing single\n  lives us/ky\n  checking : deposit\nentity acme : employer\n",
    ), ("journal.ax", "2026-02-01 checking <- acme 50_000 USD #wages\n")]);
    let (_, outcome) = run(&book, "2027-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "ky-taxable-income"), "46640.00");
    assert_eq!(tally(&book, &outcome, 2026, "ky-income-tax"), "1632.40");
    let said: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Warning).map(|d| d.message.as_str()).collect();
    assert!(said.contains(&"law `additional-standard-deduction` could not be figured for 2026: `born` is not set on me"), "{said:?}");
    assert_eq!(tally(&book, &outcome, 2026, "ky-age-blind-credit"), "none", "the state counts nothing for a count that was not made");
}
