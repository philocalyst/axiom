//! The individual income tax of the midwestern states, each return worked by hand from the figures its system cites
//! (`crates/model/systems/us/XX.ax`). South Dakota, which taxes no wages, is the first test; then a module a state.


use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

#[test]
fn south_dakota_owes_no_income_tax() {
    let book = "base USD\nuse std\nuse us\nuse us/sd\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/sd\n  checking : deposit\n\nentity acme : employer\n";
    let journal = "2026-02-01 checking <- acme 60_000 USD #wages\n";
    let book = inline(&[("book.ax", book), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "60000.00");
    assert_eq!(outcome.owed.len(), 1, "only the federal return is owed");
    assert_eq!(outcome.owed[0].name, "federal-income-tax");
}

mod illinois {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted.

    // Illinois: a flat 4.95% on federal AGI less the exemption allowance, worked by hand.



    const IL_HEAD: &str = "base USD\nuse std\nuse us\nuse us/il\n\n";

    /// A single-person book with the given filing status and children.
    fn il_person(filing: &str, children: u32) -> String {
        with_kids(format!("{IL_HEAD}entity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/il\n  checking : deposit\n\nentity acme : employer\n"), "me", children)
    }

    /// A household (joint return) book.
    fn il_family(filing: &str, children: u32) -> String {
        with_kids(format!("{IL_HEAD}entity family : household\n  filing {filing}\n  lives us/il\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\n"), "family", children)
    }

    /// Pay of `wages` on `date`, `withheld` of it to the Department of Revenue.
    fn il_pay(date: &str, to: &str, wages: &str, withheld: &str) -> String {
        if to == "me" {
            format!("{date} me <- acme {wages} USD #wages\n  -> il-dor {withheld} USD\n  -> checking ...\n")
        } else {
            format!("{date} joint-checking <- acme {wages} USD #wages\n{date} joint-checking -> il-dor {withheld} USD\n")
        }
    }

    /// Runs the book; asserts no fault mentions an Illinois param.
    fn il_run(book_text: &str, journal: &str, through: &str) -> (axiom_model::Book, axiom_laws::Outcome) {
        let book = inline(&[("book.ax", book_text), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, through);
        for d in &outcome.diagnostics {
            assert!(!(d.message.contains("`il-") && d.message.contains("could not be figured")), "an Illinois law faulted: {}", d.message);
            for name in ["`filers`", "`agi-limit`", "`exemption`", "`rate`"] {
                assert!(!d.message.contains(name), "an Illinois param faulted: {}", d.message);
            }
        }
        (book, outcome)
    }

    fn il_check(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, year: i32, [agi, exemptions, taxable, tax, owing]: [&str; 5]) {
        assert_eq!(tally(book, outcome, year, "agi"), agi, "federal agi");
        assert_eq!(tally(book, outcome, year, "il-exemptions"), exemptions, "exemptions");
        assert_eq!(tally(book, outcome, year, "il-taxable-income"), taxable, "net income");
        assert_eq!(tally(book, outcome, year, "il-income-tax"), tax, "tax");
        assert_eq!(outcome.owing(year, "il-income-tax"), Some(usd(book, owing)), "owing");
    }

    // 2026 exemption 2,925; rate 4.95%.

    #[test]
    fn il_single_low() {
        // AGI 60,000; exemption 2,925; net 57,075; tax 57,075 x 4.95% = 2,825.2125 -> 2,825.21; paid 1,000 -> owes 1,825.21.
        let (book, outcome) = il_run(&il_person("single", 0), &il_pay("2026-02-01", "me", "60_000", "1_000"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["60000.00", "2925.00", "57075.00", "2825.00", "1825.00"]);
    }

    #[test]
    fn il_single_over_the_limit_has_no_exemption() {
        // AGI 300,000 > 250,000: no exemption; tax 300,000 x 4.95% = 14,850.00; paid 10,000 -> owes 4,850.
        let (book, outcome) = il_run(&il_person("single", 0), &il_pay("2026-02-01", "me", "300_000", "10_000"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["300000.00", "none", "300000.00", "14850.00", "4850"]);
    }

    #[test]
    fn il_joint_with_children() {
        // AGI 90,000; exemptions (2 filers + 2 children) x 2,925 = 11,700; net 78,300; tax 78,300 x 4.95% = 3,875.85; paid 3,000 -> owes 875.85.
        let (book, outcome) = il_run(&il_family("joint", 2), &il_pay("2026-02-01", "joint-checking", "90_000", "3_000"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["90000.00", "11700.00", "78300.00", "3876.00", "876.00"]);
    }

    #[test]
    fn il_joint_over_the_limit_has_no_exemption() {
        // AGI 600,000 > 500,000: no exemption; tax 600,000 x 4.95% = 29,700.00; paid 25,000 -> owes 4,700.
        let (book, outcome) = il_run(&il_family("joint", 0), &il_pay("2026-02-01", "joint-checking", "600_000", "25_000"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["600000.00", "none", "600000.00", "29700.00", "4700"]);
    }

    #[test]
    fn il_joint_at_the_limit_keeps_the_exemption() {
        // AGI 500,000 is not over 500,000: exemptions 2 x 2,925 = 5,850; net 494,150; tax = 24,460.425 -> 24,460.42 (half-even); paid 24,000 -> owes 460.42.
        let (book, outcome) = il_run(&il_family("joint", 0), &il_pay("2026-02-01", "joint-checking", "500_000", "24_000"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["500000.00", "5850.00", "494150.00", "24460.00", "460.00"]);
    }

    #[test]
    fn il_separate_at_the_limit_keeps_the_exemption_and_a_refund_is_negative() {
        // separate: AGI 250,000 is not over 250,000: exemption 2,925; net 247,075; tax = 12,230.2125 -> 12,230.21; paid 13,000 -> refund 769.79.
        let (book, outcome) = il_run(&il_person("separate", 0), &il_pay("2026-02-01", "me", "250_000", "13_000"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["250000.00", "2925.00", "247075.00", "12230.00", "-770.00"]);
    }

    #[test]
    fn il_head_of_household_counts_the_child() {
        // AGI 80,000; exemptions (1 + 1 child) x 2,925 = 5,850; net 74,150; tax = 3,670.425 -> 3,670.42; paid 3,500 -> owes 170.42.
        let (book, outcome) = il_run(&il_person("head-of-household", 1), &il_pay("2026-02-01", "me", "80_000", "3_500"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["80000.00", "5850.00", "74150.00", "3670.00", "170.00"]);
    }

    #[test]
    fn il_surviving_spouse_is_one_filer() {
        // AGI 100,000; exemption 2,925 (widowed files as single); net 97,075; tax = 4,805.2125 -> 4,805.21; nothing paid -> owes 4,805.21.
        let (book, outcome) = il_run(&il_person("surviving-spouse", 0), "2026-02-01 checking <- acme 100_000 USD #wages\n", "2027-04-16");
        il_check(&book, &outcome, 2026, ["100000.00", "2925.00", "97075.00", "4805.00", "4805.00"]);
    }

    #[test]
    fn il_2025_uses_the_2025_exemption() {
        // 2025: exemption 2,850; AGI 40,000; net 37,150; tax = 1,838.925 -> 1,838.92 (half-even); paid 1,500 -> owes 338.92.
        let (book, outcome) = il_run(&il_person("single", 0), &il_pay("2025-03-01", "me", "40_000", "1_500"), "2026-04-16");
        il_check(&book, &outcome, 2025, ["40000.00", "2850.00", "37150.00", "1839.00", "339.00"]);
    }

    #[test]
    fn il_2024_uses_the_2024_exemption() {
        // 2024: exemption 2,775; AGI 50,000; net 47,225; tax = 2,337.6375 -> 2,337.64; paid 2,000 -> owes 337.64.
        let (book, outcome) = il_run(&il_person("single", 0), &il_pay("2024-03-01", "me", "50_000", "2_000"), "2025-04-16");
        il_check(&book, &outcome, 2024, ["50000.00", "2775.00", "47225.00", "2338.00", "338.00"]);
    }

    #[test]
    fn il_a_part_year_resident_files_for_the_year_on_the_whole_years_income() {
        // Lives in Illinois from 2026-07-01: the return is filed and (not apportioned) the whole AGI 60,000 is taxed as in il_single_low.
        let text = il_person("single", 0).replace("lives us/il", "lives us/il from 2026-07-01");
        let (book, outcome) = il_run(&text, &il_pay("2026-08-01", "me", "60_000", "1_000"), "2027-04-16");
        il_check(&book, &outcome, 2026, ["60000.00", "2925.00", "57075.00", "2825.00", "1825.00"]);
    }
}

mod indiana {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted.

    // Indiana: the state tax (flat rate by year) and the county tax (rate by county of residence on January 1)
    // on federal AGI less the exemptions, worked by hand.
    //
    // Rates read from the Department of Revenue: state 3.05% (2024), 3.00% (2025), 2.95% (2026); exemptions 1,000
    // per filer and per dependent (2,000 joint), 1,500 more per dependent child; county rates (2026): marion 2.02%,
    // porter 0.5%, randolph 3%, la-porte 1.45%, union 2.75%, st-joseph 1.75%; (2025) union 2%; (2024) floyd 1.39%.



    const IN_HEAD: &str = "base USD\nuse std\nuse us\nuse us/in\n\n";

    /// A single-person book: a resident of the given kind (`in-person` or `person`), with a county line if any.
    fn in_person(kind: &str, county: &str, filing: &str, children: u32) -> String {
        let county = if county.is_empty() { String::new() } else { format!("  county {county}\n") };
        with_kids(format!("{IN_HEAD}entity me : {kind}\n{county}  born 1988-04-12\n  filing {filing}\n  lives us/in\n  checking : deposit\n\nentity acme : employer\n"), "me", children)
    }

    /// A household (joint return) book.
    fn in_family(kind: &str, county: &str, children: u32) -> String {
        let county = if county.is_empty() { String::new() } else { format!("  county {county}\n") };
        with_kids(format!("{IN_HEAD}entity family : {kind}\n{county}  filing joint\n  lives us/in\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\n"), "family", children)
    }

    /// Pay of `wages` on `date`, `withheld` of it to the Department of Revenue.
    fn in_pay(date: &str, joint: bool, wages: &str, withheld: &str) -> String {
        if joint {
            format!("{date} joint-checking <- acme {wages} USD #wages\n{date} joint-checking -> indor {withheld} USD\n")
        } else {
            format!("{date} me <- acme {wages} USD #wages\n  -> indor {withheld} USD\n  -> checking ...\n")
        }
    }

    /// Runs the book; asserts no fault mentions an Indiana param.
    fn in_run(book_text: &str, journal: &str, through: &str) -> (axiom_model::Book, axiom_laws::Outcome) {
        let book = inline(&[("book.ax", book_text), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, through);
        for d in &outcome.diagnostics {
            for name in ["`filers`", "`exemption`", "`child-exemption`", "`state-rate`", "`county-rate`"] {
                assert!(!(d.message.contains(name) && d.message.contains("no row")), "an Indiana param faulted: {}", d.message);
            }
        }
        (book, outcome)
    }

    fn in_check(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, year: i32, [agi, exemptions, taxable, state, county, total, owing]: [&str; 7]) {
        assert_eq!(tally(book, outcome, year, "agi"), agi, "federal agi");
        assert_eq!(tally(book, outcome, year, "in-exemptions"), exemptions, "exemptions");
        assert_eq!(tally(book, outcome, year, "in-taxable-income"), taxable, "Indiana adjusted gross income");
        assert_eq!(tally(book, outcome, year, "in-state-tax"), state, "state tax");
        assert_eq!(tally(book, outcome, year, "in-county-tax"), county, "county tax");
        assert_eq!(tally(book, outcome, year, "in-income-tax"), total, "state plus county tax");
        assert_eq!(outcome.owing(year, "in-income-tax"), Some(usd(book, owing)), "owing");
    }

    #[test]
    fn in_single_marion() {
        // 2026: AGI 40,000; exemption 1,000; Indiana AGI 39,000.
        // State 39,000 x 2.95% = 1,150.50; county (marion 2.02%) 39,000 x 2.02% = 787.80; total 1,938.30; paid 1,500 -> owes 438.30.
        let (book, outcome) = in_run(&in_person("in-person", "marion", "single", 0), &in_pay("2026-02-01", false, "40_000", "1_500"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["40000.00", "1000.00", "39000.00", "1151.00", "788.00", "1939.00", "439.00"]);
    }

    #[test]
    fn in_single_low_rate_county_porter() {
        // 2026: AGI 120,000; Indiana AGI 119,000. State 119,000 x 2.95% = 3,510.50; county (porter 0.5%) = 595.00;
        // total 4,105.50; paid 4,000 -> owes 105.50.
        let (book, outcome) = in_run(&in_person("in-person", "porter", "single", 0), &in_pay("2026-02-01", false, "120_000", "4_000"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["120000.00", "1000.00", "119000.00", "3511.00", "595.00", "4106.00", "106.00"]);
    }

    #[test]
    fn in_single_high_rate_county_randolph() {
        // 2026: AGI 120,000; Indiana AGI 119,000. State 3,510.50; county (randolph 3%) 119,000 x 3% = 3,570.00;
        // total 7,080.50; paid 7,000 -> owes 80.50.
        let (book, outcome) = in_run(&in_person("in-person", "randolph", "single", 0), &in_pay("2026-02-01", false, "120_000", "7_000"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["120000.00", "1000.00", "119000.00", "3511.00", "3570.00", "7081.00", "81.00"]);
    }

    #[test]
    fn in_single_rounding_is_per_tax() {
        // 2026: AGI 40,001; Indiana AGI 39,001. State 39,001 x 2.95% = 1,150.5295 -> 1,150.53; county (marion) 39,001 x 2.02%
        // = 787.8202 -> 787.82; total 1,938.35; paid 1,900 -> owes 38.35.
        let (book, outcome) = in_run(&in_person("in-person", "marion", "single", 0), &in_pay("2026-02-01", false, "40_001", "1_900"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["40001.00", "1000.00", "39001.00", "1151.00", "788.00", "1939.00", "39.00"]);
    }

    #[test]
    fn in_joint_with_children_marion() {
        // 2026: AGI 150,000; exemptions 2,000 (joint) + 2 children x (1,000 + 1,500) = 7,000; Indiana AGI 143,000.
        // State 143,000 x 2.95% = 4,218.50; county (marion 2.02%) 143,000 x 2.02% = 2,888.60; total 7,107.10; paid 6,000 -> owes 1,107.10.
        let (book, outcome) = in_run(&in_family("in-household", "marion", 2), &in_pay("2026-02-01", true, "150_000", "6_000"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["150000.00", "7000.00", "143000.00", "4219.00", "2889.00", "7108.00", "1108.00"]);
    }

    #[test]
    fn in_joint_la_porte_refund() {
        // 2026: AGI 60,000; exemptions 2,000; Indiana AGI 58,000. State 58,000 x 2.95% = 1,711.00; county (la-porte 1.45%)
        // 58,000 x 1.45% = 841.00; total 2,552.00; paid 3,000 -> refund 448.00 (negative).
        let (book, outcome) = in_run(&in_family("in-household", "la-porte", 0), &in_pay("2026-02-01", true, "60_000", "3_000"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["60000.00", "2000.00", "58000.00", "1711.00", "841.00", "2552.00", "-448.00"]);
    }

    #[test]
    fn in_separate_st_joseph() {
        // 2026, married filing separately: one filer exemption 1,000; AGI 30,000; Indiana AGI 29,000.
        // State 29,000 x 2.95% = 855.50; county (st-joseph 1.75%) 29,000 x 1.75% = 507.50; total 1,363.00; paid 1,400 -> refund 37.00.
        let (book, outcome) = in_run(&in_person("in-person", "st-joseph", "separate", 0), &in_pay("2026-02-01", false, "30_000", "1_400"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["30000.00", "1000.00", "29000.00", "856.00", "508.00", "1364.00", "-36.00"]);
    }

    #[test]
    fn in_union_county_rate_changed_in_2026() {
        // 2026: AGI 50,000; Indiana AGI 49,000. State 49,000 x 2.95% = 1,445.50; county (union 2.75%) = 1,347.50; total 2,793.00;
        // paid 2,700 -> owes 93.00.
        let (book, outcome) = in_run(&in_person("in-person", "union", "single", 0), &in_pay("2026-02-01", false, "50_000", "2_700"), "2027-04-16");
        in_check(&book, &outcome, 2026, ["50000.00", "1000.00", "49000.00", "1446.00", "1348.00", "2794.00", "94.00"]);
    }

    #[test]
    fn in_2025_union_at_two_percent() {
        // 2025: AGI 50,000 (paid in 2025); Indiana AGI 49,000. State 49,000 x 3% = 1,470.00; county (union 2%) = 980.00;
        // total 2,450.00; paid 2,000 -> owes 450.00. Return for 2025 is closed 2026-04-15.
        let (book, outcome) = in_run(&in_person("in-person", "union", "single", 0), &in_pay("2025-02-01", false, "50_000", "2_000"), "2026-04-16");
        in_check(&book, &outcome, 2025, ["50000.00", "1000.00", "49000.00", "1470.00", "980.00", "2450.00", "450.00"]);
    }

    #[test]
    fn in_2024_head_of_household_floyd() {
        // 2024, head of household (one filer exemption) with 1 child: exemptions 1,000 + 1 x (1,000 + 1,500) = 3,500;
        // AGI 80,000; Indiana AGI 76,500. State 76,500 x 3.05% = 2,333.25; county (floyd 1.39% in 2024) 76,500 x 1.39% = 1,063.35;
        // total 3,396.60; paid 3,000 -> owes 396.60.
        let (book, outcome) = in_run(&in_person("in-person", "floyd", "head-of-household", 1), &in_pay("2024-02-01", false, "80_000", "3_000"), "2025-04-16");
        in_check(&book, &outcome, 2024, ["80000.00", "3500.00", "76500.00", "2333.00", "1063.00", "3396.00", "396.00"]);
    }

    #[test]
    fn in_every_county_has_a_rate_in_every_year() {
        let counties = "adams allen bartholomew benton blackford boone brown carroll cass clark clay clinton crawford daviess de-kalb dearborn decatur delaware dubois elkhart fayette floyd fountain franklin fulton gibson grant greene hamilton hancock harrison hendricks henry howard huntington jackson jasper jay jefferson jennings johnson knox kosciusko la-grange la-porte lake lawrence madison marion marshall martin miami monroe montgomery morgan newton noble ohio orange owen parke perry pike porter posey pulaski putnam randolph ripley rush scott shelby spencer st-joseph starke steuben sullivan switzerland tippecanoe tipton union vanderburgh vermillion vigo wabash warren warrick washington wayne wells white whitley";
        assert_eq!(counties.split(' ').count(), 92);
        for county in counties.split(' ') {
            for (year, pay_date, through) in [(2024, "2024-02-01", "2025-04-16"), (2025, "2025-02-01", "2026-04-16"), (2026, "2026-02-01", "2027-04-16")] {
                let (book, outcome) = in_run(&in_person("in-person", county, "single", 0), &in_pay(pay_date, false, "40_000", "100"), through);
                assert_ne!(tally(&book, &outcome, year, "in-county-tax"), "none", "{county} {year}");
            }
        }
    }

    #[test]
    fn in_a_plain_person_has_no_county_and_owes_nothing() {
        // A `person` has no county slot: a fault naming the county, and no tax at all (not even the state's) is owed.
        let (book, outcome) = in_run(&in_person("person", "", "single", 0), &in_pay("2026-02-01", false, "40_000", "1_500"), "2027-04-16");
        let faults: Vec<&str> = outcome.diagnostics.iter().map(|d| d.message.as_str()).filter(|m| m.contains("county")).collect();
        assert!(!faults.is_empty(), "a fault should name the missing county: {:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
        assert_eq!(outcome.owing(2026, "in-income-tax"), None);
        assert_eq!(tally(&book, &outcome, 2026, "in-income-tax"), "none");
        assert_eq!(tally(&book, &outcome, 2026, "in-county-tax"), "none");
    }

    #[test]
    fn in_an_in_person_without_a_county_owes_nothing() {
        let (book, outcome) = in_run(&in_person("in-person", "", "single", 0), &in_pay("2026-02-01", false, "40_000", "1_500"), "2027-04-16");
        let faults: Vec<&str> = outcome.diagnostics.iter().map(|d| d.message.as_str()).filter(|m| m.contains("county")).collect();
        assert!(!faults.is_empty(), "a fault should name the missing county: {:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
        assert_eq!(outcome.owing(2026, "in-income-tax"), None);
        assert_eq!(tally(&book, &outcome, 2026, "in-income-tax"), "none");
    }

    #[test]
    fn in_a_plain_household_has_no_county_and_owes_nothing() {
        let (book, outcome) = in_run(&in_family("household", "", 0), &in_pay("2026-02-01", true, "60_000", "3_000"), "2027-04-16");
        let faults: Vec<&str> = outcome.diagnostics.iter().map(|d| d.message.as_str()).filter(|m| m.contains("county")).collect();
        assert!(!faults.is_empty(), "a fault should name the missing county");
        assert_eq!(outcome.owing(2026, "in-income-tax"), None);
        assert_eq!(tally(&book, &outcome, 2026, "in-income-tax"), "none");
    }
}

mod iowa {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted.

    // Iowa: federal taxable income taxed at 4.4/4.82/5.7% (2024) or a flat 3.8% (2025 on), less the exemption credits, worked by hand.



    const IA_HEAD: &str = "base USD\nuse std\nuse us\nuse us/ia\n\n";

    /// A single-person book with the given filing status and children.
    fn ia_person(filing: &str, children: u32) -> String {
        with_kids(format!("{IA_HEAD}entity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/ia\n  checking : deposit\n\nentity acme : employer\n"), "me", children)
    }

    /// A household (joint return) book.
    fn ia_family(filing: &str, children: u32) -> String {
        with_kids(format!("{IA_HEAD}entity family : household\n  filing {filing}\n  lives us/ia\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\n"), "family", children)
    }

    /// Pay of `wages` on `date`, `withheld` of it to the Department of Revenue.
    fn ia_pay(date: &str, to: &str, wages: &str, withheld: &str) -> String {
        if to == "me" {
            format!("{date} me <- acme {wages} USD #wages\n  -> ia-dor {withheld} USD\n  -> checking ...\n")
        } else {
            format!("{date} joint-checking <- acme {wages} USD #wages\n{date} joint-checking -> ia-dor {withheld} USD\n")
        }
    }

    /// Runs the book; asserts no fault mentions an Iowa param.
    fn ia_run(book_text: &str, journal: &str, through: &str) -> (axiom_model::Book, axiom_laws::Outcome) {
        let book = inline(&[("book.ax", book_text), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, through);
        for d in &outcome.diagnostics {
            for name in ["`filers`", "`exemption-credit`", "`brackets`"] {
                assert!(!(d.message.contains(name) && d.message.contains("no row")), "an Iowa param faulted: {}", d.message);
            }
        }
        (book, outcome)
    }

    fn ia_check(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, year: i32, [agi, taxable, before, credit, tax, owing]: [&str; 6]) {
        assert_eq!(tally(book, outcome, year, "agi"), agi, "federal agi");
        assert_eq!(tally(book, outcome, year, "ia-taxable-income"), taxable, "Iowa taxable income");
        assert_eq!(tally(book, outcome, year, "ia-tax-before-credits"), before, "tax before credits");
        assert_eq!(tally(book, outcome, year, "ia-exemption-credit"), credit, "exemption credits");
        assert_eq!(tally(book, outcome, year, "ia-income-tax"), tax, "tax");
        assert_eq!(outcome.owing(year, "ia-income-tax"), Some(usd(book, owing)), "owing");
    }

    // 2026: federal standard deduction 16,100 single / 32,200 joint; flat 3.8%; credit 40 per filer credit and dependent (joint: 2 filers).

    #[test]
    fn ia_2026_single_low() {
        // AGI 40,000; federal taxable 40,000 - 16,100 = 23,900; tax 23,900 x 3.8% = 908.20; credit 40 -> 868.20; paid 500 -> owes 368.20.
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2026-02-01", "me", "40_000", "500"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["40000.00", "23900.00", "908.00", "40.00", "868.00", "368.00"]);
    }

    #[test]
    fn ia_2026_single_high() {
        // AGI 120,000; taxable 103,900; tax 103,900 x 3.8% = 3,948.20; credit 40 -> 3,908.20; paid 3,000 -> owes 908.20.
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2026-02-01", "me", "120_000", "3_000"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["120000.00", "103900.00", "3948.00", "40.00", "3908.00", "908.00"]);
    }

    #[test]
    fn ia_2026_single_with_two_dependents() {
        // AGI 40,000; taxable 23,900; tax 908.20; credits 40 + 2 x 40 = 120 -> 788.20; paid 1,000 -> refund 211.80; and the
        // earned income credit: the federal one for two children is 40% of 18,290 (7,316) less 21.06% of 40,025 - 23,890
        // = 16,135 (3,398.03), 3,918; Iowa pays 15% of it, 587.70, 588 (IA 1040 line 25): 788 - 1,000 - 588 = -800.
        let (book, outcome) = ia_run(&ia_person("single", 2), &ia_pay("2026-02-01", "me", "40_000", "1_000"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["40000.00", "23900.00", "908.00", "120.00", "788.00", "-800.00"]);
    }

    #[test]
    fn ia_2026_joint_low() {
        // AGI 50,000; taxable 50,000 - 32,200 = 17,800; tax 17,800 x 3.8% = 676.40; credit 2 x 40 = 80 -> 596.40; paid 100 -> owes 496.40.
        let (book, outcome) = ia_run(&ia_family("joint", 0), &ia_pay("2026-02-01", "family", "50_000", "100"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["50000.00", "17800.00", "676.00", "80.00", "596.00", "496.00"]);
    }

    #[test]
    fn ia_2026_joint_high_with_two_children() {
        // AGI 200,000; taxable 167,800; tax 167,800 x 3.8% = 6,376.40; credit 80 + 2 x 40 = 160 -> 6,216.40; paid 5,000 -> owes 1,216.40.
        let (book, outcome) = ia_run(&ia_family("joint", 2), &ia_pay("2026-02-01", "family", "200_000", "5_000"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["200000.00", "167800.00", "6376.00", "160.00", "6216.00", "1216.00"]);
    }

    #[test]
    fn ia_the_credit_cannot_take_the_tax_below_zero() {
        // AGI 16,500; taxable 400; tax 400 x 3.8% = 15.20; credit 40 would leave -24.80: the tax is 0 (Iowa Code 422.12 "not to exceed the tax"); paid 10 -> refund 10;
        // and the earned income credit of a filer with no children: 7.65% of 8,680 (664) less 7.65% of 16,525 - 10,860 =
        // 5,665 (433.37) is 231; Iowa pays 15%, 34.65, 35: -10 - 35 = -45.
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2026-02-01", "me", "16_500", "10"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["16500.00", "400.00", "15.00", "40.00", "none", "-45.00"]);
    }

    #[test]
    fn ia_nothing_taxable_under_the_federal_deduction() {
        // AGI 10,000 < 16,100: federal taxable income 0; Iowa taxable 0; tax 0; paid 50 -> refund 50; and the earned income
        // credit of a filer with no children, 7.65% of 8,680 (664, the pay being over the earned income amount and under the
        // phase-out start of 10,860); Iowa pays 15%, 99.60, 100: -50 - 100 = -150.
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2026-02-01", "me", "10_000", "50"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["10000.00", "none", "none", "40.00", "none", "-150.00"]);
    }

    // 2025: federal standard deduction 15,750 single / 31,500 joint; flat 3.8%; credits 40.

    #[test]
    fn ia_2025_single() {
        // AGI 30,000; taxable 30,000 - 15,750 = 14,250; tax 14,250 x 3.8% = 541.50; credit 40 -> 501.50; paid 200 -> owes 301.50.
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2025-02-01", "me", "30_000", "200"), "2026-05-01");
        ia_check(&book, &outcome, 2025, ["30000.00", "14250.00", "542.00", "40.00", "502.00", "302.00"]);
    }

    #[test]
    fn ia_2025_joint() {
        // AGI 100,000; taxable 100,000 - 31,500 = 68,500; tax 68,500 x 3.8% = 2,603.00; credit 80 -> 2,523.00; paid 1,000 -> owes 1,523.00.
        let (book, outcome) = ia_run(&ia_family("joint", 0), &ia_pay("2025-02-01", "family", "100_000", "1_000"), "2026-05-01");
        ia_check(&book, &outcome, 2025, ["100000.00", "68500.00", "2603.00", "80.00", "2523.00", "1523.00"]);
    }

    // 2024: federal standard deduction 14,600 single / 29,200 joint; 4.40% to 6,210, 4.82% to 31,050, 5.70% above (joint: 12,420 and 62,100).

    #[test]
    fn ia_2024_single_in_the_first_bracket() {
        // AGI 20,000; taxable 20,000 - 14,600 = 5,400 (< 6,210); tax 5,400 x 4.4% = 237.60; credit 40 -> 197.60; paid 300 -> refund 102.40.
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2024-02-01", "me", "20_000", "300"), "2025-05-01");
        ia_check(&book, &outcome, 2024, ["20000.00", "5400.00", "238.00", "40.00", "198.00", "-102.00"]);
    }

    #[test]
    fn ia_2024_single_in_the_top_bracket() {
        // AGI 90,000; taxable 75,400; tax 6,210 x 4.4% = 273.24, (31,050 - 6,210) x 4.82% = 24,840 x 4.82% = 1,197.288, (75,400 - 31,050) x 5.7% = 44,350 x 5.7% = 2,527.95;
        // total 3,998.478 -> 3,998.48 (the worksheet: 1,470.53 + 2,527.95); credit 40 -> 3,958.48; paid 4,000 -> refund 41.52.
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2024-02-01", "me", "90_000", "4_000"), "2025-05-01");
        ia_check(&book, &outcome, 2024, ["90000.00", "75400.00", "3998.00", "40.00", "3958.00", "-42.00"]);
    }

    #[test]
    fn ia_2024_joint_has_wider_brackets() {
        // AGI 60,000; taxable 60,000 - 29,200 = 30,800; tax 12,420 x 4.4% = 546.48, (30,800 - 12,420) x 4.82% = 18,380 x 4.82% = 885.916;
        // total 1,432.396 -> 1,432.40 (the worksheet: 546.48 + 885.92); credit 80 -> 1,352.40; paid 1,000 -> owes 352.40.
        let (book, outcome) = ia_run(&ia_family("joint", 0), &ia_pay("2024-02-01", "family", "60_000", "1_000"), "2025-05-01");
        ia_check(&book, &outcome, 2024, ["60000.00", "30800.00", "1432.00", "80.00", "1352.00", "352.00"]);
    }

    #[test]
    fn ia_2024_joint_high() {
        // AGI 200,000; taxable 170,800; tax 546.48 + 49,680 x 4.82% (= 2,394.576) + (170,800 - 62,100) x 5.7% = 108,700 x 5.7% = 6,195.90;
        // total 9,136.956 -> 9,136.96 (the worksheet: 2,941.06 + 6,195.90); credit 80 -> 9,056.96; paid 9,000 -> owes 56.96.
        let (book, outcome) = ia_run(&ia_family("joint", 0), &ia_pay("2024-02-01", "family", "200_000", "9_000"), "2025-05-01");
        ia_check(&book, &outcome, 2024, ["200000.00", "170800.00", "9137.00", "80.00", "9057.00", "57.00"]);
    }

    #[test]
    fn ia_2026_is_due_on_april_30() {
        let (book, outcome) = ia_run(&ia_person("single", 0), &ia_pay("2026-02-01", "me", "40_000", "500"), "2027-05-01");
        let _ = &book;
        let due = outcome.owed.iter().find(|o| o.name == "ia-income-tax" && o.year == 2026).expect("Iowa tax is owed");
        assert_eq!(due.due,day("2027-04-30"), "Iowa Code 422.21: the last day of the fourth month");
    }

    #[test]
    fn ia_a_part_year_resident_files_for_the_year_on_the_whole_years_income() {
        // Lives in Iowa from 2026-07-01: the return is filed and (not apportioned) the whole AGI 40,000 is taxed as in ia_2026_single_low.
        let text = ia_person("single", 0).replace("lives us/ia", "lives us/ia from 2026-07-01");
        let (book, outcome) = ia_run(&text, &ia_pay("2026-08-01", "me", "40_000", "500"), "2027-05-01");
        ia_check(&book, &outcome, 2026, ["40000.00", "23900.00", "908.00", "40.00", "868.00", "368.00"]);
    }
}

mod kansas {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted. The tax is the K-40 Tax Table's (the
    // tax at the middle of the 50 USD step, "at least" its first dollar and "but not more than" its last) up to a
    // taxable income of 100,000 USD, and the Tax Computation Worksheet's above it.

    // Kansas individual income tax (us/ks), worked by hand from the Kansas Department of Revenue's figures:
    // standard deduction (single 3,605, joint 8,240, separate 4,120, head of household 6,180), exemption
    // allowance (joint 18,320; single, separate and head of household 9,160; head of household 2,320 more;
    // 2,320 per dependent), and the brackets 5.2% up to 23,000 (46,000 joint) and 5.58% above.



    /// A person's book for one case: the filing line, extra lines, and the journal.
    fn ks_person(filing: &str, extra: &str, journal: &str) -> axiom_model::Book {
        ks_person_with(filing, extra, 0, journal)
    }

    /// A person's book with `kids` dependents.
    fn ks_person_with(filing: &str, extra: &str, kids: u32, journal: &str) -> axiom_model::Book {
        let book = with_kids(
            format!("base USD\nuse std\nuse us\nuse us/ks\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n{extra}  lives us/ks\n  checking : deposit\n\nentity acme : employer\n"),
            "me",
            kids,
        );
        inline(&[("book.ax", &book), ("journal.ax", journal)])
    }

    /// A joint household of two members whose wages go to the joint account.
    fn ks_family(extra: &str, journal: &str) -> axiom_model::Book {
        ks_family_with(extra, 0, journal)
    }

    /// A joint household's book with `kids` dependents.
    fn ks_family_with(extra: &str, kids: u32, journal: &str) -> axiom_model::Book {
        let book = with_kids(
            format!("base USD\nuse std\nuse us\nuse us/ks\n\nentity family : household\n  filing joint\n{extra}  lives us/ks\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\n"),
            "family",
            kids,
        );
        inline(&[("book.ax", &book), ("journal.ax", journal)])
    }

    /// Wages to the person's checking account, with an amount withheld for Kansas (none when "0").
    fn ks_journal(date: &str, wages: &str, withheld: &str) -> String {
        if withheld == "0" {
            format!("{date} me <- acme {wages} USD #wages\n  -> checking ...\n")
        } else {
            format!("{date} me <- acme {wages} USD #wages\n  -> ksdor {withheld} USD\n  -> checking ...\n")
        }
    }

    /// Wages into the joint account, the household's own, and an amount paid to Kansas from it.
    fn ks_family_journal(date: &str, wages: &str, withheld: &str) -> String {
        let mut text = format!("{date} joint-checking <- acme {wages} USD #wages\n");
        if withheld != "0" {
            text += &format!("{date} joint-checking -> ksdor {withheld} USD\n");
        }
        text
    }

    /// No fault or note about any of the Kansas params: every year asked has a row.
    fn ks_no_param_faults(outcome: &axiom_laws::Outcome) {
        let named: Vec<&str> = outcome
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .filter(|m| ["`deduction`", "`personal`", "`additional`", "`dependent`", "`brackets`"].iter().any(|p| m.contains(p)))
            .collect();
        assert!(named.is_empty(), "the Kansas params should have a row for every year asked: {named:?}");
    }

    struct KsReturn {
        agi: &'static str,
        exemptions: &'static str,
        taxable: &'static str,
        tax: &'static str,
        owing: &'static str,
    }

    fn ks_check(book: &axiom_model::Book, through: &str, year: i32, want: KsReturn) {
        let (_, outcome) = run(book, through);
        ks_no_param_faults(&outcome);
        assert_eq!(tally(book, &outcome, year, "agi"), want.agi, "federal AGI");
        assert_eq!(tally(book, &outcome, year, "ks-exemptions"), want.exemptions, "exemptions");
        assert_eq!(tally(book, &outcome, year, "ks-taxable-income"), want.taxable, "Kansas taxable income");
        assert_eq!(tally(book, &outcome, year, "ks-income-tax"), want.tax, "Kansas tax");
        assert_eq!(outcome.owing(year, "ks-income-tax"), Some(usd(book, want.owing)), "owed to the Department of Revenue");
    }

    // Single, 2026, wages 20,000, 100 withheld.
    // Deduction 3,605; exemption 9,160; taxable = 20,000 - 3,605 - 9,160 = 7,235.
    // Tax = 7,235 x 5.2% = 376.22. Owed = 376.22 - 100 = 276.22.
    #[test]
    fn ks_single_low_2026() {
        let book = ks_person("single", "", &ks_journal("2026-02-01", "20_000", "100"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "20000.00", exemptions: "9160.00", taxable: "7235.00", tax: "376.00", owing: "276.00" });
    }

    // Single, 2026, wages 60,000, 1,500 withheld.
    // Taxable = 60,000 - 12,765 = 47,235.
    // Tax = 23,000 x 5.2% = 1,196.00; (47,235 - 23,000) = 24,235 x 5.58% = 1,352.313; total 2,548.313 -> 2,548.31.
    // Owed = 2,548.31 - 1,500 = 1,048.31.
    #[test]
    fn ks_single_high_2026() {
        let book = ks_person("single", "", &ks_journal("2026-02-01", "60_000", "1_500"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "60000.00", exemptions: "9160.00", taxable: "47235.00", tax: "2548.00", owing: "1048.00" });
    }

    // Single, 2026, wages 10,000: below the deduction and exemption (12,765), so taxable income is 0 (a zero is not counted, so those tallies read "none") and the 100 withheld is refunded.
    // The federal earned income credit of a filer with no children is 7.65% of 8,680, 664; 17% of it is 112.88, 113: the tax
    // of 1 takes 1 of it and 112 is refunded with the 100 withheld: 1 - 1 - 112 - 100 = -212.
    #[test]
    fn ks_single_below_deductions_is_refunded_2026() {
        let book = ks_person("single", "", &ks_journal("2026-02-01", "10_000", "100"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "10000.00", exemptions: "9160.00", taxable: "none", tax: "1.00", owing: "-212.00" });
    }

    // Joint, 2026, wages 40,000, 200 withheld.
    // Deduction 8,240; exemption 18,320; taxable = 40,000 - 26,560 = 13,440.
    // Tax = 13,440 x 5.2% = 698.88. Owed = 698.88 - 200 = 498.88.
    #[test]
    fn ks_joint_low_2026() {
        let book = ks_family("", &ks_family_journal("2026-02-01", "40_000", "200"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "40000.00", exemptions: "18320.00", taxable: "13440.00", tax: "698.00", owing: "498.00" });
    }

    // Joint, 2026, wages 150,000, 7,000 withheld.
    // Taxable = 150,000 - 26,560 = 123,440.
    // Tax = 46,000 x 5.2% = 2,392.00; (123,440 - 46,000) = 77,440 x 5.58% = 4,321.152; total 6,713.152 -> 6,713.15.
    // Owed = 6,713.15 - 7,000 = -286.85 (a refund).
    #[test]
    fn ks_joint_high_2026() {
        let book = ks_family("", &ks_family_journal("2026-02-01", "150_000", "7_000"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "150000.00", exemptions: "18320.00", taxable: "123440.00", tax: "6713.00", owing: "-287.00" });
    }

    // Head of household, 2026, two dependents, wages 50,000, 1,000 withheld.
    // Deduction 6,180; exemption 9,160 + 2,320 (head of household) + 2 x 2,320 = 16,120; total 22,300; taxable = 27,700.
    // Tax = 1,196.00 + (27,700 - 23,000) = 4,700 x 5.58% = 262.26; total 1,458.26. Owed = 458.26.
    // The federal earned income credit for two children: 40% of 18,290 (7,316) less 21.06% of 50,025 - 23,890 = 26,135
    // (5,504.03) is 1,812; 17% is 308.04, 308: 1,457 - 308 - 1,000 = 149.
    #[test]
    fn ks_head_of_household_with_dependents_2026() {
        let book = ks_person_with("head-of-household", "", 2, &ks_journal("2026-02-01", "50_000", "1_000"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "50000.00", exemptions: "16120.00", taxable: "27700.00", tax: "1457.00", owing: "149.00" });
    }

    // Married filing separate, 2026, wages 30,000, nothing withheld.
    // Deduction 4,120; exemption 9,160; taxable = 30,000 - 13,280 = 16,720. Tax = 16,720 x 5.2% = 869.44.
    #[test]
    fn ks_separate_2026() {
        let book = ks_person("separate", "", &ks_journal("2026-02-01", "30_000", "0"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "30000.00", exemptions: "9160.00", taxable: "16720.00", tax: "870.00", owing: "870.00" });
    }

    // Surviving spouse is filed as head of household in Kansas: one dependent, wages 40,000, nothing withheld.
    // Deduction 6,180; exemption 9,160 + 2,320 + 2,320 = 13,800; total 19,980; taxable = 20,020. Tax = 20,020 x 5.2% = 1,041.04.
    // The federal earned income credit for one child: 34% of 13,020 (4,427) less 15.98% of 40,025 - 23,890 = 16,135
    // (2,578.33) is 1,849; 17% is 314.33, 314: 1,041 - 314 = 727.
    #[test]
    fn ks_surviving_spouse_files_as_head_of_household_2026() {
        let book = ks_person_with("surviving-spouse", "", 1, &ks_journal("2026-02-01", "40_000", "0"));
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "40000.00", exemptions: "13800.00", taxable: "20020.00", tax: "1041.00", owing: "727.00" });
    }

    // Single, 2025, wages 30,000 paid in 2025, 50 withheld; closed by 2026-04-16.
    // Taxable = 30,000 - 12,765 = 17,235; tax = 17,235 x 5.2% = 896.22; owed = 846.22.
    #[test]
    fn ks_single_2025() {
        let book = ks_person("single", "", &ks_journal("2025-02-01", "30_000", "50"));
        ks_check(&book, "2026-04-16", 2025, KsReturn { agi: "30000.00", exemptions: "9160.00", taxable: "17235.00", tax: "896.00", owing: "846.00" });
    }

    // Joint, 2024, two dependents, wages 80,000 paid in 2024, nothing withheld; closed by 2025-04-16.
    // Deduction 8,240; exemption 18,320 + 2 x 2,320 = 22,960; total 31,200; taxable = 48,800.
    // Tax = 2,392.00 + (48,800 - 46,000) = 2,800 x 5.58% = 156.24; total 2,548.24.
    #[test]
    fn ks_joint_with_dependents_2024() {
        let book = ks_family_with("", 2, &ks_family_journal("2024-02-01", "80_000", "0"));
        ks_check(&book, "2025-04-16", 2024, KsReturn { agi: "80000.00", exemptions: "22960.00", taxable: "48800.00", tax: "2547.00", owing: "2547.00" });
    }

    // What was paid in 2025 is not credited to 2026's tax: the 2026 return (wages 20,000, 100 withheld) is the single-low case.
    #[test]
    fn ks_only_that_years_payments_are_credited() {
        let journal = ks_journal("2025-02-01", "30_000", "500") + &ks_journal("2026-02-01", "20_000", "100");
        let book = ks_person("single", "", &journal);
        ks_check(&book, "2027-04-16", 2026, KsReturn { agi: "20000.00", exemptions: "9160.00", taxable: "7235.00", tax: "376.00", owing: "276.00" });
    }

    // Part-year: a person who moves to Kansas on 2026-07-01 files for 2026 (the income is not apportioned).
    #[test]
    fn ks_part_year_resident_files_for_the_year() {
        let book = "base USD\nuse std\nuse us\nuse us/ks\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us until 2026-06-30\n  lives us/ks from 2026-07-01\n  checking : deposit\nentity acme : employer\n";
        let journal = "2026-08-01 checking <- acme 20_000 USD #wages\n";
        let book = inline(&[("book.ax", book), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, "2027-04-16");
        assert_eq!(tally(&book, &outcome, 2026, "ks-taxable-income"), "7235.00");
        assert_eq!(tally(&book, &outcome, 2026, "ks-income-tax"), "376.00");
    }
}

mod michigan {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted.

    // Michigan's individual income tax (`us/mi`), each return worked by hand from the figures the system cites:
    // exemption allowance 5,600 USD (2024), 5,800 USD (2025), 5,900 USD (2026) for each filer and dependent, taken
    // from federal AGI, and a flat 4.25% rate; no standard deduction; due April 15.



    const MI_HEAD: &str = "base USD\nuse std\nuse us\nuse us/mi\n\n";

    /// A person who lives in Michigan, with `extra` lines (filing), paid by `acme`, with the journal given.
    fn mi_person(extra: &str, journal: &str) -> Book {
        mi_person_with(extra, 0, journal)
    }

    /// The same with `kids` dependents.
    fn mi_person_with(extra: &str, kids: u32, journal: &str) -> Book {
        let book = with_kids(format!("{MI_HEAD}entity me : person\n  born 1988-04-12\n{extra}  lives us/mi\n  checking : deposit\n\nentity acme : employer\n"), "me", kids);
        inline(&[("book.ax", &book), ("journal.ax", journal)])
    }

    /// A household of two who file jointly and live in Michigan.
    fn mi_household(extra: &str, journal: &str) -> Book {
        mi_household_with(extra, 0, journal)
    }

    /// The same with `kids` dependents.
    fn mi_household_with(extra: &str, kids: u32, journal: &str) -> Book {
        let book = with_kids(
            format!(
                "{MI_HEAD}entity family : household\n  filing joint\n{extra}  lives us/mi\n\
                 entity me : person\n  born 1988-04-12\n  member family\n\
                 entity jordan : person\n  born 1987-06-21\n  member family\n\
                 entity bank : bank\n  joint-checking : deposit\n    owner family\n\nentity acme : employer\n"
            ),
            "family",
            kids,
        );
        inline(&[("book.ax", &book), ("journal.ax", journal)])
    }

    /// No fault, and no note, from the Michigan laws and params for the years run.
    fn mi_clean(outcome: &Outcome) {
        let bad: Vec<&str> = outcome
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .filter(|m| m.contains("exemption") || m.contains("filers") || m.contains("mi-") || m.contains("us/mi"))
            .collect();
        assert!(bad.is_empty(), "Michigan's laws should run without a fault: {bad:?}");
    }

    /// Single, 20,000 wages, 100 withheld, 2026.
    /// AGI 20,000. Exemptions 1 x 5,900 = 5,900. Taxable 14,100. Tax 14,100 x 4.25% = 599.25. Owed 599.25 - 100 = 499.25.
    #[test]
    fn mi_single_low_2026() {
        let journal = "2026-02-01 me <- acme 20_000 USD #wages\n  -> treasury-mi 100 USD\n  -> checking ...\n";
        let book = mi_person("  filing single\n", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "agi"), "20000.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-withheld"), "100.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-exemptions"), "5900.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "14100.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "599.00");
        assert_eq!(outcome.owing(2026, "mi-income-tax"), Some(usd(&book, "499.00")));
        let due = outcome.owed.iter().find(|o| o.name == "mi-income-tax").unwrap();
        assert_eq!(due.due, day("2027-04-15"), "due April 15 of the next year");
    }

    /// Single, 120,000 wages, 3,000 withheld, 2026.
    /// Taxable 120,000 - 5,900 = 114,100. Tax: 114,100 x 4% = 4,564.00 and x 0.25% = 285.25, so 4,849.25. Owed 1,849.25.
    #[test]
    fn mi_single_high_2026() {
        let journal = "2026-02-01 me <- acme 120_000 USD #wages\n  -> treasury-mi 3_000 USD\n  -> checking ...\n";
        let book = mi_person("  filing single\n", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "agi"), "120000.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "114100.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "4849.00");
        assert_eq!(outcome.owing(2026, "mi-income-tax"), Some(usd(&book, "1849.00")));
    }

    /// Joint with two children, 60,000 wages, 1,500 withheld, 2026.
    /// Exemptions (2 filers + 2 children) x 5,900 = 23,600. Taxable 60,000 - 23,600 = 36,400.
    /// Tax: 36,400 x 4% = 1,456.00 and x 0.25% = 91.00, so 1,547.00. The federal earned income credit of a joint return with
    /// two children, 40% of 18,290 = 7,316 less 21.06% of the 28,865 over 31,160 (6,078.969), is 1,237.031 -> 1,237, and
    /// Michigan's 30% of it is 371.1 -> 371, refundable. Owed 47.00 - 371.00 = -324.00.
    #[test]
    fn mi_joint_low_with_children_2026() {
        let journal = "2026-02-01 joint-checking <- acme 60_000 USD #wages\n  -> treasury-mi 1_500 USD\n";
        let book = mi_household_with("", 2, journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "agi"), "60000.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-exemptions"), "23600.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "36400.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "1547.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-earned-income-credit"), "371.00");
        assert_eq!(outcome.owing(2026, "mi-income-tax"), Some(-usd(&book, "324.00")));
    }

    /// Joint, no children, 250,000 wages, 9,000 withheld, 2026.
    /// Exemptions 2 x 5,900 = 11,800. Taxable 238,200. Tax: 238,200 x 4% = 9,528.00 and x 0.25% = 595.50, so 10,123.50.
    /// Owed 10,123.50 - 9,000 = 1,123.50.
    #[test]
    fn mi_joint_high_2026() {
        let journal = "2026-02-01 joint-checking <- acme 250_000 USD #wages\n  -> treasury-mi 9_000 USD\n";
        let book = mi_household("", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "mi-exemptions"), "11800.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "238200.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "10124.00");
        assert_eq!(outcome.owing(2026, "mi-income-tax"), Some(usd(&book, "1124.00")));
    }

    /// Single, 40,000 wages in 2025, 1,000 withheld. Exemption 5,800. Taxable 34,200.
    /// Tax: 34,200 x 4% = 1,368.00 and x 0.25% = 85.50, so 1,453.50. Owed 453.50. Run through April 16, 2026.
    #[test]
    fn mi_single_2025() {
        let journal = "2025-03-01 me <- acme 40_000 USD #wages\n  -> treasury-mi 1_000 USD\n  -> checking ...\n";
        let book = mi_person("  filing single\n", journal);
        let (_, outcome) = run(&book, "2026-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2025, "mi-taxable-income"), "34200.00");
        assert_eq!(tally(&book, &outcome, 2025, "mi-income-tax"), "1454.00");
        assert_eq!(outcome.owing(2025, "mi-income-tax"), Some(usd(&book, "454.00")));
        let due = outcome.owed.iter().find(|o| o.name == "mi-income-tax").unwrap();
        assert_eq!(due.due, day("2026-04-15"));
    }

    /// Single, 30,000 wages in 2024, 2,000 withheld. Exemption 5,600. Taxable 24,400.
    /// Tax: 24,400 x 4% = 976.00 and x 0.25% = 61.00, so 1,037.00. Owed 1,037 - 2,000 = -963.00: a refund.
    #[test]
    fn mi_single_2024_refund() {
        let journal = "2024-03-01 me <- acme 30_000 USD #wages\n  -> treasury-mi 2_000 USD\n  -> checking ...\n";
        let book = mi_person("  filing single\n", journal);
        let (_, outcome) = run(&book, "2025-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2024, "mi-taxable-income"), "24400.00");
        assert_eq!(tally(&book, &outcome, 2024, "mi-income-tax"), "1037.00");
        assert_eq!(outcome.owing(2024, "mi-income-tax"), Some(-usd(&book, "963.00")));
    }

    /// Head of household with one child, 50,000 wages, 2026: Michigan has them file as single, so one filer plus the
    /// child. Exemptions 2 x 5,900 = 11,800. Taxable 38,200. Tax: 38,200 x 4% = 1,528.00 and x 0.25% = 95.50, so 1,623.50.
    /// The federal earned income credit of one child, 34% of 13,020 = 4,427 less 15.98% of the 26,135 over 23,890
    /// (4,176.4), is 250.6 -> 251; Michigan's 30% is 75.3 -> 75, refundable: owed 1,624 - 75 = 1,549.
    #[test]
    fn mi_head_of_household_counts_one_filer_and_the_child() {
        let journal = "2026-02-01 me <- acme 50_000 USD #wages\n  -> checking ...\n";
        let book = mi_person_with("  filing head-of-household\n", 1, journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "mi-exemptions"), "11800.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "38200.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "1624.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-earned-income-credit"), "75.00");
        assert_eq!(outcome.owing(2026, "mi-income-tax"), Some(usd(&book, "1549.00")));
    }

    /// Married filing separately, 50,000 wages, 2026: one exemption of 5,900. Taxable 44,100.
    /// Tax: 44,100 x 4% = 1,764.00 and x 0.25% = 110.25, so 1,874.25.
    #[test]
    fn mi_separate_counts_one_filer() {
        let journal = "2026-02-01 me <- acme 50_000 USD #wages\n  -> checking ...\n";
        let book = mi_person("  filing separate\n", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "44100.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "1874.00");
    }

    /// A surviving spouse files as single in Michigan: 30,000 wages, taxable 30,000 - 5,900 = 24,100.
    /// Tax: 24,100 x 4% = 964.00 and x 0.25% = 60.25, so 1,024.25.
    #[test]
    fn mi_surviving_spouse_counts_one_filer() {
        let journal = "2026-02-01 me <- acme 30_000 USD #wages\n  -> checking ...\n";
        let book = mi_person("  filing surviving-spouse\n", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "24100.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "1024.00");
    }

    /// Income under the exemption owes nothing (taxable income floors at zero), and what was withheld comes back:
    /// 4,000 wages - 5,900 = negative, so 0 taxable and 0 tax; 50 withheld, so -50.00 owed. A single filer of 37 with no child has
    /// the federal earned income credit, 7.65% of the table's 4,025 = 307.9 -> 308, and Michigan 30% of it is 92.4 -> 92, refundable:
    /// -50.00 - 92.00 = -142.00.
    #[test]
    fn mi_income_below_the_exemption_is_refunded_the_withholding() {
        let journal = "2026-02-01 me <- acme 4_000 USD #wages\n  -> treasury-mi 50 USD\n  -> checking ...\n";
        let book = mi_person("  filing single\n", journal);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "none", "a zero is not counted");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "none");
        assert_eq!(tally(&book, &outcome, 2026, "mi-earned-income-credit"), "92.00");
        assert_eq!(outcome.owing(2026, "mi-income-tax"), Some(-usd(&book, "142.00")));
    }

    /// A part-year resident (`lives us/mi from 2026-07-01`) files for the year, on the days of the residence. The
    /// year's income is not apportioned, so the pay counted is taxed whole: 20,000 - 5,900 = 14,100, tax 599.25.
    #[test]
    fn mi_part_year_resident_files_for_the_year() {
        let journal = "2026-08-01 me <- acme 20_000 USD #wages\n  -> checking ...\n";
        let book = format!("{MI_HEAD}entity me : person\n  born 1988-04-12\n  filing single\n  lives us/mi from 2026-07-01\n  checking : deposit\n\nentity acme : employer\n");
        let book = inline(&[("book.ax", &book), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, "2027-04-16");
        mi_clean(&outcome);
        assert_eq!(tally(&book, &outcome, 2026, "mi-taxable-income"), "14100.00");
        assert_eq!(tally(&book, &outcome, 2026, "mi-income-tax"), "599.00");
    }
}

mod minnesota {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted. The tax is the Department's Tax Table
    // (the schedule at the middle of the 100 USD step) under the top of the table, 90,000 USD in 2024 and 2026 and
    // 86,800 USD in 2025.

    // Minnesota: federal AGI less the standard deduction (reduced at high incomes) and the dependent exemption
    // (reduced at high incomes), on four indexed brackets by filing status, worked by hand.



    const MN_HEAD: &str = "base USD\nuse std\nuse us\nuse us/mn\n\n";

    /// A single-person book with the given filing status and children.
    fn mn_person(filing: &str, children: u32) -> String {
        with_kids(format!("{MN_HEAD}entity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/mn\n  checking : deposit\n\nentity acme : employer\n"), "me", children)
    }

    /// A household book.
    fn mn_family(filing: &str, children: u32) -> String {
        with_kids(format!("{MN_HEAD}entity family : household\n  filing {filing}\n  lives us/mn\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\n"), "family", children)
    }

    /// Pay of `wages` on `date`, `withheld` of it to the Department of Revenue.
    fn mn_pay(date: &str, to: &str, wages: &str, withheld: &str) -> String {
        if to == "me" {
            format!("{date} me <- acme {wages} USD #wages\n  -> mn-revenue {withheld} USD\n  -> checking ...\n")
        } else {
            format!("{date} joint-checking <- acme {wages} USD #wages\n  -> mn-revenue {withheld} USD\n")
        }
    }

    /// Runs the book; asserts no fault mentions a Minnesota param.
    fn mn_run(book_text: &str, journal: &str, through: &str) -> (axiom_model::Book, axiom_laws::Outcome) {
        let book = inline(&[("book.ax", book_text), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, through);
        for d in &outcome.diagnostics {
            // The federal `standard-or-itemized` law has no `separate` row of its own `standard-deduction`: that is not Minnesota's.
            if d.message.contains("`standard-or-itemized`") {
                continue;
            }
            assert!(!(d.message.contains("`mn-") && d.message.contains("could not be figured")), "a Minnesota law faulted: {}", d.message);
            for name in ["`brackets`", "`deduction-limit-start`", "`deduction-limit-end`", "`exemption`", "`exemption-limit`", "`exemption-step`"] {
                assert!(!d.message.contains(name), "a Minnesota param faulted: {}", d.message);
            }
        }
        (book, outcome)
    }

    fn mn_check(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, year: i32, [agi, deduction, exemptions, taxable, tax, owing]: [&str; 6]) {
        assert_eq!(tally(book, outcome, year, "agi"), agi, "federal agi");
        assert_eq!(tally(book, outcome, year, "mn-standard-deduction"), deduction, "standard deduction");
        assert_eq!(tally(book, outcome, year, "mn-dependent-exemption"), exemptions, "dependent exemption");
        assert_eq!(tally(book, outcome, year, "mn-taxable-income"), taxable, "taxable income");
        assert_eq!(tally(book, outcome, year, "mn-income-tax"), tax, "tax");
        assert_eq!(outcome.owing(year, "mn-income-tax"), Some(usd(book, owing)), "owing");
    }

    // 2026 single: deduction 15,300; brackets 5.35% to 33,310, 6.80% to 109,430, 7.85% to 203,150, 9.85% above.

    #[test]
    fn mn_single_low() {
        // AGI 60,000; deduction 15,300; taxable 44,700.
        // 33,310 x 5.35% = 1,782.085 -> 1,782.08 (half-even); 11,390 x 6.8% = 774.52; tax 2,556.60; paid 2,000 -> owes 556.60.
        let (book, outcome) = mn_run(&mn_person("single", 0), &mn_pay("2026-02-01", "me", "60_000", "2_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["60000.00", "15300.00", "none", "44700.00", "2560.00", "560.00"]);
    }

    #[test]
    fn mn_single_high_has_the_deduction_cut() {
        // AGI 400,000; cut = 3% x (337,800 - 244,400 = 93,400) = 2,802 + 10% x (400,000 - 337,800 = 62,200) = 6,220 -> 9,022 (< 80% x 15,300 = 12,240);
        // deduction 15,300 - 9,022 = 6,278; taxable 393,722.
        // 1,782.08 + 76,120 x 6.8% = 5,176.16 + 93,720 x 7.85% = 7,357.02 + (393,722 - 203,150 = 190,572) x 9.85% = 18,771.342 -> 18,771.34
        // = 33,086.60; paid 20,000 -> owes 13,086.60.
        let (book, outcome) = mn_run(&mn_person("single", 0), &mn_pay("2026-02-01", "me", "400_000", "20_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["400000.00", "6278.00", "none", "393722.00", "33087.00", "13087.00"]);
    }

    #[test]
    fn mn_single_deduction_cut_stops_at_eighty_percent() {
        // AGI 1,000,000; the cut would be 2,802 + 10% x 662,200 = 69,022, but is at most 80% x 15,300 = 12,240; deduction 3,060; taxable 996,940.
        // (996,940 - 203,150 = 793,790) x 9.85% = 78,188.315, a tie: to the even cent, 78,188.32.
        // tax = 1,782.08 + 5,176.16 + 7,357.02 + 78,188.32 = 92,503.58; paid 90,000 -> owes 2,503.58.
        let (book, outcome) = mn_run(&mn_person("single", 0), &mn_pay("2026-02-01", "me", "1_000_000", "90_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["1000000.00", "3060.00", "none", "996940.00", "92504.00", "2504.00"]);
    }

    // 2026 joint: deduction 30,600; exemption 5,300; brackets 5.35% to 48,700, 6.80% to 193,480, 7.85% to 337,930, 9.85% above.

    #[test]
    fn mn_joint_with_children() {
        // AGI 100,000; deduction 30,600; exemptions 2 x 5,300 = 10,600; taxable 58,800.
        // 48,700 x 5.35% = 2,605.45; 10,100 x 6.8% = 686.80; tax 3,292.25; paid 4,000 -> refund 707.75.
        let (book, outcome) = mn_run(&mn_family("joint", 2), &mn_pay("2026-02-01", "joint", "100_000", "4_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["100000.00", "30600.00", "10600.00", "58800.00", "3296.00", "-704.00"]);
    }

    #[test]
    fn mn_joint_high_loses_the_exemption_and_part_of_the_deduction() {
        // AGI 500,000, 3 children; cut = 2,802 + 10% x 162,200 = 16,220 -> 19,022 (< 24,480); deduction 30,600 - 19,022 = 11,578.
        // Exemption: AGI over 366,700 by 133,300 > 122,500: all of the 15,900 disallowed.
        // taxable 488,422. 2,605.45 + 144,780 x 6.8% = 9,845.04 + 144,450 x 7.85% = 11,339.325 -> 11,339.32 + 150,492 x 9.85% = 14,823.462 -> 14,823.46
        // = 38,613.27; paid 40,000 -> refund 1,386.73.
        let (book, outcome) = mn_run(&mn_family("joint", 3), &mn_pay("2026-02-01", "joint", "500_000", "40_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["500000.00", "11578.00", "none", "488422.00", "38613.00", "-1387.00"]);
    }

    #[test]
    fn mn_joint_exemption_falls_two_points_for_each_part_of_2500() {
        // AGI 400,000, 2 children: over 366,700 by 33,300 = 13.32 steps -> 14 steps = 28% disallowed: 10,600 x 28% = 2,968; exemptions 7,632.
        // deduction 30,600 - (2,802 + 6,220 = 9,022) = 21,578; taxable 400,000 - 21,578 - 7,632 = 370,790.
        // 2,605.45 + 9,845.04 + 11,339.32 + (370,790 - 337,930 = 32,860) x 9.85% = 3,236.71 = 27,026.52; paid 27,000 -> owes 26.52.
        let (book, outcome) = mn_run(&mn_family("joint", 2), &mn_pay("2026-02-01", "joint", "400_000", "27_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["400000.00", "21578.00", "7632.00", "370790.00", "27027.00", "27.00"]);
    }

    #[test]
    fn mn_joint_exemption_step_edges() {
        // AGI 369,200 is over 366,700 by exactly 2,500: one step, 2%. One child: 5,300 x 2% = 106; exemption 5,194.
        // deduction 30,600 - (2,802 + 10% x 31,400 = 3,140 -> 5,942) = 24,658; taxable 369,200 - 24,658 - 5,194 = 339,348.
        // 2,605.45 + 9,845.04 + 11,339.32 + (339,348 - 337,930 = 1,418) x 9.85% = 139.673 -> 139.67 = 23,929.48; paid 23,000 -> owes 929.48.
        let (book, outcome) = mn_run(&mn_family("joint", 1), &mn_pay("2026-02-01", "joint", "369_200", "23_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["369200.00", "24658.00", "5194.00", "339348.00", "23929.00", "929.00"]);
        // AGI 369,201 is over by 2,501: part of a second step, 4%: 5,300 x 4% = 212; exemption 5,088.
        // cut = 2,802 + 10% x 31,401 = 3,140.10 -> 5,942.10; deduction 24,657.90; taxable 369,201 - 24,657.90 - 5,088 = 339,455.10.
        // 23,789.81 + 1,525.10 x 9.85% = 150.22235 -> 150.22 = 23,940.03; paid 23,000 -> owes 940.03.
        let (book, outcome) = mn_run(&mn_family("joint", 1), &mn_pay("2026-02-01", "joint", "369_201", "23_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["369201.00", "24658.00", "5088.00", "339455.00", "23940.00", "940.00"]);
    }

    #[test]
    fn mn_surviving_spouse_uses_the_joint_figures() {
        // 2026, AGI 100,000: deduction 30,600; taxable 69,400. 2,605.45 + 20,700 x 6.8% = 1,407.60 = 4,013.05; paid 4,000 -> owes 13.05.
        let (book, outcome) = mn_run(&mn_family("surviving-spouse", 0), &mn_pay("2026-02-01", "joint", "100_000", "4_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["100000.00", "30600.00", "none", "69400.00", "4016.00", "16.00"]);
    }

    #[test]
    fn mn_head_of_household_2025() {
        // 2025: deduction 22,500; exemption 5,200; brackets 5.35% to 40,100, 6.80% to 161,130.
        // AGI 80,000, one child: taxable 80,000 - 22,500 - 5,200 = 52,300. 40,100 x 5.35% = 2,145.35; 12,200 x 6.8% = 829.60; tax 2,974.95; paid 3,000 -> refund 25.05.
        let (book, outcome) = mn_run(&mn_person("head-of-household", 1), &mn_pay("2025-02-01", "me", "80_000", "3_000"), "2026-04-16");
        mn_check(&book, &outcome, 2025, ["80000.00", "22500.00", "5200.00", "52300.00", "2978.00", "-22.00"]);
    }

    #[test]
    fn mn_separate_high_2025_halves_the_thresholds() {
        // 2025 separate: deduction 14,950; cut starts at 119,475, second threshold 165,150; exemption limit 179,275, a step is 1,250.
        // AGI 200,000, one child: cut = 3% x (165,150 - 119,475 = 45,675) = 1,370.25 + 10% x (200,000 - 165,150 = 34,850) = 3,485 -> 4,855.25 (< 80% x 14,950 = 11,960); deduction 10,094.75.
        // Exemption: over 179,275 by 20,725 = 16.58 steps -> 17 steps = 34%: 5,200 x 34% = 1,768 disallowed; exemption 3,432.
        // taxable 200,000 - 10,094.75 - 3,432 = 186,473.25. Brackets 5.35% to 23,810, 6.80% to 94,590, 7.85% to 165,205:
        // 23,810 x 5.35% = 1,273.835 -> 1,273.84 (half-even); 70,780 x 6.8% = 4,813.04; 70,615 x 7.85% = 5,543.2775 -> 5,543.28;
        // (186,473.25 - 165,205 = 21,268.25) x 9.85% = 2,094.922625 -> 2,094.92; tax 13,725.08; paid 13,000 -> owes 725.08.
        let (book, outcome) = mn_run(&mn_person("separate", 1), &mn_pay("2025-02-01", "me", "200_000", "13_000"), "2026-04-16");
        mn_check(&book, &outcome, 2025, ["200000.00", "10095.00", "3432.00", "186473.00", "13725.00", "725.00"]);
    }

    #[test]
    fn mn_separate_2024() {
        // 2024 separate: deduction 14,575; brackets 5.35% to 23,165, 6.80% to 92,020.
        // AGI 70,000: taxable 55,425. 23,165 x 5.35% = 1,239.3275 -> 1,239.33; 32,260 x 6.8% = 2,193.68; tax 3,433.01; paid 3,000 -> owes 433.01.
        let (book, outcome) = mn_run(&mn_person("separate", 0), &mn_pay("2024-02-01", "me", "70_000", "3_000"), "2025-04-16");
        mn_check(&book, &outcome, 2024, ["70000.00", "14575.00", "none", "55425.00", "3435.00", "435.00"]);
    }

    #[test]
    fn mn_single_2024_high_with_children() {
        // 2024 single: deduction 14,575; cut from 232,500 to 321,350 at 3%, then 10%; exemption 5,050, limit 232,550, step 2,500.
        // AGI 300,000, one child: cut = 3% x (300,000 - 232,500 = 67,500) = 2,025; deduction 12,550.
        // Exemption: over 232,550 by 67,450 = 26.98 steps -> 27 steps = 54%: 5,050 x 54% = 2,727 disallowed; exemption 2,323.
        // taxable 300,000 - 12,550 - 2,323 = 285,127. Brackets 5.35% to 31,690, 6.80% to 104,090, 7.85% to 193,240:
        // 31,690 x 5.35% = 1,695.415 -> 1,695.42 (tie, even cent); 72,400 x 6.8% = 4,923.20; 89,150 x 7.85% = 6,998.275 -> 6,998.28 (tie, even cent);
        // (285,127 - 193,240 = 91,887) x 9.85% = 9,050.8695 -> 9,050.87; tax 22,667.77; paid 22,000 -> owes 667.77.
        let (book, outcome) = mn_run(&mn_person("single", 1), &mn_pay("2024-02-01", "me", "300_000", "22_000"), "2025-04-16");
        mn_check(&book, &outcome, 2024, ["300000.00", "12550.00", "2323.00", "285127.00", "22668.00", "668.00"]);
    }

    #[test]
    fn mn_part_year_resident_files_for_the_year_and_is_not_apportioned() {
        // Lives in Minnesota from 2026-07-01: the laws govern on those days, so a return is filed; the whole year's AGI is taxed (as mn_single_low).
        let book_text = mn_person("single", 0).replace("lives us/mn", "lives us/mn from 2026-07-01");
        let (book, outcome) = mn_run(&book_text, &mn_pay("2026-08-01", "me", "60_000", "2_000"), "2027-04-16");
        mn_check(&book, &outcome, 2026, ["60000.00", "15300.00", "none", "44700.00", "2560.00", "560.00"]);
    }
}

mod missouri {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted.

    // Missouri: federal AGI less the federal income tax deduction and the standard deduction, on the
    // Missouri table, worked by hand.



    const MO_HEAD: &str = "base USD\nuse std\nuse us\nuse us/mo\n\n";

    /// A single-person book with the given filing status.
    fn mo_person(filing: &str) -> String {
        format!("{MO_HEAD}entity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/mo\n  checking : deposit\n\nentity acme : employer\n")
    }

    /// A household (combined return) book.
    fn mo_family(filing: &str) -> String {
        format!("{MO_HEAD}entity family : household\n  filing {filing}\n  lives us/mo\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity acme : employer\nentity chase : bank\n  joint-checking : deposit\n    owner family\n")
    }

    /// Pay of `wages` on `date`, `withheld` of it to the Department of Revenue.
    fn mo_pay(date: &str, to: &str, wages: &str, withheld: &str) -> String {
        if to == "me" {
            format!("{date} me <- acme {wages} USD #wages\n  -> mo-dor {withheld} USD\n  -> checking ...\n")
        } else {
            format!("{date} {to} <- acme {wages} USD #wages\n  -> mo-dor {withheld} USD\n")
        }
    }

    /// Runs the book; asserts no fault says a Missouri param has no row for the year.
    fn mo_run(book_text: &str, journal: &str, through: &str, may_lack_federal: bool) -> (axiom_model::Book, axiom_laws::Outcome) {
        let book = inline(&[("book.ax", book_text), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, through);
        for d in &outcome.diagnostics {
            // `standard-deduction` is also the name of a federal param; the federal laws here have no
            // rows for the head of household, separate and surviving spouse.
            let names: &[&str] = if may_lack_federal { &["head-of-household-exemption", "federal-tax-cap", "brackets"] } else { &["standard-deduction", "head-of-household-exemption", "federal-tax-cap", "brackets"] };
            for name in names {
                assert!(!(d.message.contains(name) && d.message.contains("no row")), "a Missouri param faulted: {}", d.message);
            }
        }
        (book, outcome)
    }

    /// agi, federal tax deduction, standard deduction, exemption, taxable income, tax, owing.
    fn mo_check(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, year: i32, [agi, federal, standard, exemption, taxable, tax, owing]: [&str; 7]) {
        assert_eq!(tally(book, outcome, year, "agi"), agi, "federal agi");
        assert_eq!(tally(book, outcome, year, "mo-federal-tax-deduction"), federal, "federal tax deduction");
        assert_eq!(tally(book, outcome, year, "mo-standard-deduction"), standard, "standard deduction");
        assert_eq!(tally(book, outcome, year, "mo-exemption"), exemption, "head of household exemption");
        assert_eq!(tally(book, outcome, year, "mo-taxable-income"), taxable, "taxable income");
        assert_eq!(tally(book, outcome, year, "mo-income-tax"), tax, "tax");
        assert_eq!(outcome.owing(year, "mo-income-tax"), Some(usd(book, owing)), "owing");
    }

    // 2026 table: 0% to 1,348; 2% to 2,696; 2.5% to 4,044; 3% to 5,392; 3.5% to 6,740; 4% to 8,088;
    // 4.5% to 9,436; 4.7% above. The slices below 9,436 add up to 26.96 + 33.70 + 40.44 + 47.18 + 53.92 + 60.66 = 262.86.
    // Federal 2026 single: standard 16,100; 10% to 12,400, 12% to 50,400, 22% to 105,700, 24% above.
    // Federal 2026 joint: standard 32,200; 10% to 24,800, 12% to 100,800, 22% to 211,400.

    #[test]
    fn mo_single_25_percent_of_the_federal_tax() {
        // AGI 40,000; federal taxable 23,900; federal tax 1,240 + 12% x 11,500 = 2,620; AGI in 25,001 to 50,000: 25% = 655.
        // Missouri taxable 40,000 - 655 - 16,100 = 23,245; tax 262.86 + 4.7% x (23,245 - 9,436 = 13,809) = 649.023 -> 649.02 = 911.88; paid 700 -> owes 211.88.
        let (book, outcome) = mo_run(&mo_person("single"), &mo_pay("2026-02-01", "me", "40_000", "700"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["40000.00", "655.00", "16100.00", "none", "23245.00", "912.00", "212.00"]);
        assert_eq!(tally(&book, &outcome, 2026, "income-tax"), "2620.00", "the federal tax the deduction is taken on");
    }

    #[test]
    fn mo_single_35_percent_band_and_a_refund() {
        // AGI 20,000; federal taxable 3,900; federal tax 390; AGI up to 25,000: 35% = 136.50.
        // Missouri taxable 20,000 - 136.50 - 16,100 = 3,763.50; tax 26.96 + 2.5% x (3,763.50 - 2,696 = 1,067.50) = 26.6875 -> 26.69 = 53.65; paid 100 -> refund 46.35.
        let (book, outcome) = mo_run(&mo_person("single"), &mo_pay("2026-02-01", "me", "20_000", "100"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["20000.00", "137.00", "16100.00", "none", "3763.00", "54.00", "-46.00"]);
    }

    #[test]
    fn mo_single_high_income_has_no_federal_tax_deduction() {
        // AGI 150,000 (over 125,000: 0%); federal tax is not deducted. Missouri taxable 150,000 - 16,100 = 133,900;
        // tax 262.86 + 4.7% x (133,900 - 9,436 = 124,464) = 5,849.808 -> 5,849.81 = 6,112.67; paid 6,000 -> owes 112.67.
        let (book, outcome) = mo_run(&mo_person("single"), &mo_pay("2026-02-01", "me", "150_000", "6_000"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["150000.00", "none", "16100.00", "none", "133900.00", "6113.00", "113.00"]);
    }

    #[test]
    fn mo_single_at_100_000_is_still_in_the_15_percent_band() {
        // AGI 100,000; federal taxable 83,900; federal tax 1,240 + 12% x 38,000 + 22% x 33,500 = 1,240 + 4,560 + 7,370 = 13,170; 15% = 1,975.50.
        // Missouri taxable 100,000 - 1,975.50 - 16,100 = 81,924.50; tax 262.86 + 4.7% x 72,488.50 = 3,406.9595 -> 3,406.96 = 3,669.82; paid 3,000 -> owes 669.82.
        let (book, outcome) = mo_run(&mo_person("single"), &mo_pay("2026-02-01", "me", "100_000", "3_000"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["100000.00", "1976.00", "16100.00", "none", "81924.00", "3670.00", "670.00"]);
    }

    #[test]
    fn mo_single_at_125_000_is_still_in_the_5_percent_band() {
        // AGI 125,000; federal taxable 108,900; federal tax 1,240 + 4,560 + 22% x 55,300 (12,166) + 24% x 3,200 (768) = 18,734; 5% = 936.70.
        // Missouri taxable 125,000 - 936.70 - 16,100 = 107,963.30; tax 262.86 + 4.7% x 98,527.30 = 4,630.7831 -> 4,630.78 = 4,893.64; paid 4,000 -> owes 893.64.
        let (book, outcome) = mo_run(&mo_person("single"), &mo_pay("2026-02-01", "me", "125_000", "4_000"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["125000.00", "937.00", "16100.00", "none", "107963.00", "4894.00", "894.00"]);
    }

    #[test]
    fn mo_joint_15_percent_of_the_federal_tax() {
        // AGI 60,000; federal taxable 60,000 - 32,200 = 27,800; federal tax 10% x 24,800 + 12% x 3,000 = 2,840; AGI 50,001 to 100,000: 15% = 426.
        // Missouri taxable 60,000 - 426 - 32,200 = 27,374; tax 262.86 + 4.7% x (27,374 - 9,436 = 17,938) = 843.086 -> 843.09 = 1,105.95; paid 1,000 -> owes 105.95.
        let (book, outcome) = mo_run(&mo_family("joint"), &mo_pay("2026-02-01", "joint-checking", "60_000", "1_000"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["60000.00", "426.00", "32200.00", "none", "27374.00", "1106.00", "106.00"]);
    }

    #[test]
    fn mo_joint_high_income_and_a_refund() {
        // AGI 200,000 (0%); Missouri taxable 200,000 - 32,200 = 167,800; tax 262.86 + 4.7% x (167,800 - 9,436 = 158,364) = 7,443.108 -> 7,443.11 = 7,705.97;
        // paid 8,000 -> refund 294.03.
        let (book, outcome) = mo_run(&mo_family("joint"), &mo_pay("2026-02-01", "joint-checking", "200_000", "8_000"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["200000.00", "none", "32200.00", "none", "167800.00", "7706.00", "-294.00"]);
    }

    #[test]
    fn mo_head_of_household_takes_the_standard_deduction_and_the_1400_exemption() {
        // AGI 130,000 (0%, so the federal tax, which `us` does not figure for this status, does not matter).
        // Standard 24,150 and exemption 1,400: taxable 130,000 - 24,150 - 1,400 = 104,450; tax 262.86 + 4.7% x (104,450 - 9,436 = 95,014) = 4,465.658 -> 4,465.66 = 4,728.52; paid 4,000 -> owes 728.52.
        let (book, outcome) = mo_run(&mo_person("head-of-household"), &mo_pay("2026-02-01", "me", "130_000", "4_000"), "2027-04-16", true);
        mo_check(&book, &outcome, 2026, ["130000.00", "none", "24150.00", "1400.00", "104450.00", "4729.00", "729.00"]);
    }

    #[test]
    fn mo_surviving_spouse_takes_the_joint_standard_deduction_and_the_1400_exemption() {
        // AGI 130,000 (0%). Standard 32,200 and exemption 1,400: taxable 130,000 - 32,200 - 1,400 = 96,400; tax 262.86 + 4.7% x (96,400 - 9,436 = 86,964) = 4,087.308 -> 4,087.31 = 4,350.17; paid 4,000 -> owes 350.17.
        let (book, outcome) = mo_run(&mo_person("surviving-spouse"), &mo_pay("2026-02-01", "me", "130_000", "4_000"), "2027-04-16", true);
        mo_check(&book, &outcome, 2026, ["130000.00", "none", "32200.00", "1400.00", "96400.00", "4350.00", "350.00"]);
    }

    #[test]
    fn mo_separate_takes_the_single_standard_deduction_without_the_exemption() {
        // AGI 130,000 (0%). Standard 16,100: taxable 113,900; tax 262.86 + 4.7% x (113,900 - 9,436 = 104,464) = 4,909.808 -> 4,909.81 = 5,172.67; paid 5,000 -> owes 172.67.
        let (book, outcome) = mo_run(&mo_person("separate"), &mo_pay("2026-02-01", "me", "130_000", "5_000"), "2027-04-16", true);
        mo_check(&book, &outcome, 2026, ["130000.00", "none", "16100.00", "none", "113900.00", "5173.00", "173.00"]);
    }

    // 2025 table: 1,313 steps; 2% 2.5% 3% 3.5% 4% 4.5% then 4.7% above 9,191. Slices of 1,313, each rounded half-even:
    // 26.26, 32.825 -> 32.82, 39.39, 45.955 -> 45.96, 52.52, 59.085 -> 59.08; sum 256.03.
    #[test]
    fn mo_2025_joint_uses_the_2025_table_and_standard_deduction() {
        // Federal 2025 joint: standard 31,500; AGI 70,000; taxable 38,500; tax 10% x 23,850 + 12% x 14,650 = 2,385 + 1,758 = 4,143; AGI 50,001 to 100,000: 15% = 621.45.
        // Missouri taxable 70,000 - 621.45 - 31,500 = 37,878.55; tax 256.03 + 4.7% x (37,878.55 - 9,191 = 28,687.55) = 1,348.31485 -> 1,348.31 = 1,604.34; paid 1,500 -> owes 104.34.
        let (book, outcome) = mo_run(&mo_family("joint"), &mo_pay("2025-03-01", "joint-checking", "70_000", "1_500"), "2026-04-16", false);
        mo_check(&book, &outcome, 2025, ["70000.00", "621.00", "31500.00", "none", "37879.00", "1604.00", "104.00"]);
    }

    // 2024 table: 1,273 steps; top 4.8% above 8,911. Slices of 1,273, each rounded half-even:
    // 25.46, 31.825 -> 31.82, 38.19, 44.555 -> 44.56, 50.92, 57.285 -> 57.28; sum 248.23.
    #[test]
    fn mo_2024_single_uses_the_2024_table_and_the_48_percent_top_rate() {
        // Federal 2024 single: standard 14,600; AGI 30,000; taxable 15,400; tax 10% x 11,600 + 12% x 3,800 = 1,160 + 456 = 1,616; AGI 25,001 to 50,000: 25% = 404.
        // Missouri taxable 30,000 - 404 - 14,600 = 14,996; tax 248.23 + 4.8% x (14,996 - 8,911 = 6,085) = 292.08 = 540.31; paid 500 -> owes 40.31.
        let (book, outcome) = mo_run(&mo_person("single"), &mo_pay("2024-03-01", "me", "30_000", "500"), "2025-04-16", false);
        mo_check(&book, &outcome, 2024, ["30000.00", "404.00", "14600.00", "none", "14996.00", "540.00", "40.00"]);
    }

    #[test]
    fn mo_a_part_year_resident_files_for_the_year_on_the_whole_years_income() {
        // Lives in Missouri from 2026-07-01: the return is filed and (not apportioned) the whole AGI 40,000 is taxed as in mo_single_25_percent_of_the_federal_tax.
        let text = mo_person("single").replace("lives us/mo", "lives us/mo from 2026-07-01");
        let (book, outcome) = mo_run(&text, &mo_pay("2026-08-01", "me", "40_000", "700"), "2027-04-16", false);
        mo_check(&book, &outcome, 2026, ["40000.00", "655.00", "16100.00", "none", "23245.00", "912.00", "212.00"]);
    }
}

mod nebraska {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted.

    // Nebraska's individual income tax (Form 1040N), worked by hand from the Department of Revenue's figures
    // for 2024, 2025 and 2026 (the Tax Calculation Schedules and the Form 1040N lines 6 and 18).



    /// A person who files `filing` with `children` dependents, with `wages` paid in the middle of `year` and
    /// `withheld` paid to the Department of Revenue out of them.
    fn ne_person(filing: &str, children: u32, year: i32, wages: &str, withheld: &str) -> Book {
        let book = with_kids(format!("base USD\nuse std\nuse us\nuse us/ne\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/ne\n  checking : deposit\n\nentity acme : employer\n"), "me", children);
        let journal = if withheld == "0" {
            format!("{year}-02-01 checking <- acme {wages} USD #wages\n")
        } else {
            format!("{year}-02-01 me <- acme {wages} USD #wages\n  -> ne-dor {withheld} USD\n  -> checking ...\n")
        };
        inline(&[("book.ax", &book), ("journal.ax", &journal)])
    }

    /// A household that files jointly.
    fn ne_household(children: u32, year: i32, wages: &str, withheld: &str) -> Book {
        let book = with_kids("base USD\nuse std\nuse us\nuse us/ne\n\nentity family : household\n  filing joint\n  lives us/ne\n\nentity chase : bank\n  joint-checking : deposit\n    owner family\n\nentity acme : employer\n".to_owned(), "family", children);
        let journal = format!("{year}-02-01 joint-checking <- acme {wages} USD #wages\n{year}-11-01 joint-checking -> ne-dor {withheld} USD for {year}\n");
        inline(&[("book.ax", &book), ("journal.ax", &journal)])
    }

    /// The return of `year`, with no fault from Nebraska's own params.
    fn ne_run(book: &Book, year: i32) -> Outcome {
        let (_, outcome) = run(book, &format!("{}-04-16", year + 1));
        let faults: Vec<&str> = outcome
            .diagnostics
            .iter()
            .filter(|d| ["`brackets`", "`deduction`", "`filers`", "`exemption-credit`"].iter().any(|p| d.message.contains(p)))
            .map(|d| d.message.as_str())
            .collect();
        assert!(faults.is_empty(), "no fault from Nebraska's params: {faults:?}");
        let errors: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Error && d.message.contains("ne-")).map(|d| d.message.as_str()).collect();
        assert!(errors.is_empty(), "{errors:?}");
        outcome
    }

    /// Checks the figures of one return: federal AGI, Nebraska taxable income, the credit, the tax, and what is owed.
    fn ne_check(book: &Book, outcome: &Outcome, year: i32, [agi, taxable, credit, tax, owing]: [&str; 5]) {
        assert_eq!(tally(book, outcome, year, "agi"), agi, "federal agi");
        assert_eq!(tally(book, outcome, year, "ne-taxable-income"), taxable, "taxable income");
        assert_eq!(tally(book, outcome, year, "ne-exemption-credit"), credit, "exemption credit");
        assert_eq!(tally(book, outcome, year, "ne-income-tax"), tax, "income tax");
        assert_eq!(outcome.owing(year, "ne-income-tax"), Some(usd(book, owing)), "owed (negative: refund)");
    }

    // 2026: standard deduction 8,850 single / 17,700 joint / 12,950 head of household; credit 176 each;
    // slices 2.46% to 4,130 (8,250 joint, 7,700 head of household), 3.51% to 24,760 (49,530; 39,620), 4.55% above.

    #[test]
    fn single_low_2026() {
        // taxable 30,000 - 8,850 = 21,150.
        // 4,130 * 2.46% = 101.598; (21,150 - 4,130) = 17,020 * 3.51% = 597.402; together 699.000.
        // credit 176 * 1 = 176: tax 523.00. Withheld 400: owes 123.00.
        let book = ne_person("single", 0, 2026, "30_000", "400");
        let outcome = ne_run(&book, 2026);
        ne_check(&book, &outcome, 2026, ["30000.00", "21150.00", "176.00", "523.00", "123"]);
    }

    #[test]
    fn single_high_2026() {
        // taxable 80,000 - 8,850 = 71,150.
        // Each slice is rounded to the cent (half-even): 101.598 = 101.60; (24,760 - 4,130) = 20,630 * 3.51% = 724.113 = 724.11;
        // (39,900 - 24,760) = 15,140 * 4.55% = 688.87; (71,150 - 39,900) = 31,250 * 4.55% = 1,421.875 = 1,421.88:
        // together 2,936.46. Credit 176: 2,760.46.
        // Withheld 3,000: refund of 239.54.
        let book = ne_person("single", 0, 2026, "80_000", "3_000");
        let outcome = ne_run(&book, 2026);
        ne_check(&book, &outcome, 2026, ["80000.00", "71150.00", "176.00", "2760.00", "-240.00"]);
    }

    #[test]
    fn joint_with_children_2026() {
        // taxable 60,010 - 17,700 = 42,310.
        // 8,250 * 2.46% = 202.95; (42,310 - 8,250) = 34,060 * 3.51% = 1,195.506 = 1,195.51: together 1,398.46.
        // credit 176 * (2 + 2 children) = 704: tax 694.46. Withheld 500: owes 194.46.
        // The federal earned income credit for two children on a joint return: 7,316 less 21.06% of 60,025 - 31,160 = 28,865
        // (6,078.97) is 1,237; Nebraska pays 10% of it, 123.70, 124 (line 44): 694 - 500 - 124 = 70.
        let book = ne_household(2, 2026, "60_010", "500");
        let outcome = ne_run(&book, 2026);
        ne_check(&book, &outcome, 2026, ["60010.00", "42310.00", "704.00", "694.00", "70.00"]);
    }

    #[test]
    fn joint_high_2026() {
        // taxable 150,000 - 17,700 = 132,300.
        // 202.95; (49,530 - 8,250) = 41,280 * 3.51% = 1,448.928 = 1,448.93; (79,800 - 49,530) = 30,270 * 4.55% = 1,377.285 = 1,377.28
        // (half-even; the form's constant for the top slice, 3,029.16, is 202.95 + 1,448.93 + 1,377.28);
        // (132,300 - 79,800) = 52,500 * 4.55% = 2,388.75: together 5,417.91. Credit 176 * 2 = 352: 5,065.91.
        // Withheld 5,000: owes 65.91.
        let book = ne_household(0, 2026, "150_000", "5_000");
        let outcome = ne_run(&book, 2026);
        ne_check(&book, &outcome, 2026, ["150000.00", "132300.00", "352.00", "5066.00", "66.00"]);
    }

    #[test]
    fn head_of_household_with_a_child_2026() {
        // taxable 50,010 - 12,950 = 37,060.
        // 7,700 * 2.46% = 189.42; (37,060 - 7,700) = 29,360 * 3.51% = 1,030.536 = 1,030.54: together 1,219.96.
        // credit 176 * (1 + 1 child) = 352: 867.96. Withheld 900: refund of 32.04.
        // The federal earned income credit for one child: 4,427 less 15.98% of 50,025 - 23,890 = 26,135 (4,176.47) is 251;
        // Nebraska pays 10%, 25.10, 25: 868 - 900 - 25 = -57.
        let book = ne_person("head-of-household", 1, 2026, "50_010", "900");
        let outcome = ne_run(&book, 2026);
        ne_check(&book, &outcome, 2026, ["50010.00", "37060.00", "352.00", "868.00", "-57.00"]);
    }

    #[test]
    fn married_filing_separately_has_the_single_figures_2026() {
        // taxable 45,000 - 8,850 = 36,150; credit 176 * 1.
        // 101.598 = 101.60; 724.113 = 724.11; (36,150 - 24,760) = 11,390 * 4.55% = 518.245 = 518.24 (half-even): together 1,343.95.
        // Credit 176: 1,167.95.
        let book = ne_person("separate", 0, 2026, "45_000", "0");
        let outcome = ne_run(&book, 2026);
        ne_check(&book, &outcome, 2026, ["45000.00", "36150.00", "176.00", "1168.00", "1168.00"]);
    }

    #[test]
    fn a_surviving_spouse_has_the_joint_figures_and_one_exemption_2026() {
        // taxable 40,010 - 17,700 = 22,310.
        // 8,250 * 2.46% = 202.95; (22,310 - 8,250) = 14,060 * 3.51% = 493.506 = 493.51: together 696.46.
        // The spouse is counted on a joint return only: credit 176 * 1 = 176. Tax 520.46.
        let book = ne_person("surviving-spouse", 0, 2026, "40_010", "0");
        let outcome = ne_run(&book, 2026);
        ne_check(&book, &outcome, 2026, ["40010.00", "22310.00", "176.00", "520.00", "520.00"]);
    }

    #[test]
    fn the_credit_does_not_take_the_tax_below_zero_2026() {
        // taxable 9,000 - 8,850 = 150; 150 * 2.46% = 3.69, and the credit is 176: no tax is owed. The earned income credit of
        // a filer with no children is 7.65% of 8,680 (664, the pay being over the earned income amount); Nebraska pays 10%, 66.40, 66,
        // as a refund.
        let book = ne_person("single", 0, 2026, "9_000", "0");
        let outcome = ne_run(&book, 2026);
        assert_eq!(tally(&book, &outcome, 2026, "ne-taxable-income"), "150.00");
        assert_eq!(tally(&book, &outcome, 2026, "ne-income-tax"), "none", "a zero is not counted");
        assert_eq!(outcome.owing(2026, "ne-income-tax"), Some(usd(&book, "-66.00")));
    }

    #[test]
    fn income_under_the_standard_deduction_is_taxed_on_nothing() {
        // The earned income credit of a filer with no children: 7.65% of the middle of the row 5,000 to 5,050 (5,025) is 384.41,
        // 384; Nebraska pays 10%, 38.40, 38.
        let book = ne_person("single", 0, 2026, "5_000", "0");
        let outcome = ne_run(&book, 2026);
        assert_eq!(tally(&book, &outcome, 2026, "ne-taxable-income"), "none", "a zero is not counted");
        assert_eq!(tally(&book, &outcome, 2026, "ne-income-tax"), "none");
        assert_eq!(outcome.owing(2026, "ne-income-tax"), Some(usd(&book, "-38.00")));
    }

    #[test]
    fn single_2025() {
        // 2025: deduction 8,600; credit 171; slices 2.46% to 4,030, 3.51% to 24,120, 5.01% to 38,870, 5.20% above.
        // taxable 50,000 - 8,600 = 41,400.
        // Each slice is rounded to the cent (half-even), which is how the form's constants are made:
        // 4,030 * 2.46% = 99.138 = 99.14; (24,120 - 4,030) = 20,090 * 3.51% = 705.159 = 705.16;
        // (38,870 - 24,120) = 14,750 * 5.01% = 738.975 = 738.98 (the form's constant 1,543.28 is these three);
        // (41,400 - 38,870) = 2,530 * 5.20% = 131.56: together 1,674.84. Credit 171: 1,503.84.
        // Withheld 1,000: owes 503.84.
        let book = ne_person("single", 0, 2025, "50_000", "1_000");
        let outcome = ne_run(&book, 2025);
        ne_check(&book, &outcome, 2025, ["50000.00", "41400.00", "171.00", "1504.00", "504.00"]);
    }

    #[test]
    fn joint_with_a_child_2025() {
        // taxable 100,000 - 17,200 = 82,800; slices to 8,040, 48,250, 77,730.
        // 8,040 * 2.46% = 197.784 = 197.78; (48,250 - 8,040) = 40,210 * 3.51% = 1,411.371 = 1,411.37;
        // (77,730 - 48,250) = 29,480 * 5.01% = 1,476.948 = 1,476.95; (82,800 - 77,730) = 5,070 * 5.20% = 263.64:
        // together 3,349.74. Credit 171 * (2 + 1) = 513: 2,836.74.
        // Withheld 2,800: owes 36.74.
        let book = ne_household(1, 2025, "100_000", "2_800");
        let outcome = ne_run(&book, 2025);
        ne_check(&book, &outcome, 2025, ["100000.00", "82800.00", "513.00", "2837.00", "37.00"]);
    }

    #[test]
    fn single_low_2024() {
        // 2024: deduction 8,350; credit 166; slices 2.46% to 3,900, 3.51% to 23,370, 5.01% to 37,670, 5.84% above.
        // taxable 25,010 - 8,350 = 16,660.
        // 3,900 * 2.46% = 95.94; (16,660 - 3,900) = 12,760 * 3.51% = 447.876 = 447.88: together 543.82. Credit 166: 377.82.
        let book = ne_person("single", 0, 2024, "25_010", "0");
        let outcome = ne_run(&book, 2024);
        ne_check(&book, &outcome, 2024, ["25010.00", "16660.00", "166.00", "378.00", "378.00"]);
    }

    #[test]
    fn single_high_2024() {
        // taxable 60,000 - 8,350 = 51,650.
        // 95.94; (23,370 - 3,900) = 19,470 * 3.51% = 683.397 = 683.40; (37,670 - 23,370) = 14,300 * 5.01% = 716.43;
        // (51,650 - 37,670) = 13,980 * 5.84% = 816.432 = 816.43: together 2,312.20. Credit 166: 2,146.20.
        let book = ne_person("single", 0, 2024, "60_000", "0");
        let outcome = ne_run(&book, 2024);
        ne_check(&book, &outcome, 2024, ["60000.00", "51650.00", "166.00", "2146.00", "2146.00"]);
    }

    #[test]
    fn head_of_household_2024() {
        // taxable 40,000 - 12,250 = 27,750; slices to 7,270 and 37,400.
        // 7,270 * 2.46% = 178.842 = 178.84; (27,750 - 7,270) = 20,480 * 3.51% = 718.848 = 718.85: together 897.69. Credit 166: 731.69.
        let book = ne_person("head-of-household", 0, 2024, "40_000", "0");
        let outcome = ne_run(&book, 2024);
        ne_check(&book, &outcome, 2024, ["40000.00", "27750.00", "166.00", "732.00", "732.00"]);
    }

    #[test]
    fn each_year_uses_its_own_figures() {
        // The same 60,000 of wages: 2024 taxable 51,650 (above), 2025 taxable 51,400, 2026 taxable 51,150.
        let book = ne_person("single", 0, 2025, "60_000", "0");
        let outcome = ne_run(&book, 2025);
        // 2025: 99.14 + 705.16 + 738.98 + (51,400 - 38,870) = 12,530 * 5.20% = 651.56 = 2,194.84; credit 171: 2,023.84.
        ne_check(&book, &outcome, 2025, ["60000.00", "51400.00", "171.00", "2024.00", "2024.00"]);
        let book = ne_person("single", 0, 2026, "60_000", "0");
        let outcome = ne_run(&book, 2026);
        // 2026: 101.60 + 724.11 + 688.87 + (51,150 - 39,900) = 11,250 * 4.55% = 511.875 = 511.88 = 2,026.46; credit 176: 1,850.46.
        ne_check(&book, &outcome, 2026, ["60000.00", "51150.00", "176.00", "1850.00", "1850.00"]);
    }

    #[test]
    fn a_part_year_resident_files_for_the_year_on_the_whole_years_agi() {
        // Residence in Nebraska from 2026-07-01: the laws govern from that day and the return is filed for the year;
        // the year's income is not apportioned.
        let book = "base USD\nuse std\nuse us\nuse us/ne\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us until 2026-06-30\n  lives us/ne from 2026-07-01\n  checking : deposit\n\nentity acme : employer\n";
        let journal = "2026-03-01 checking <- acme 10_000 USD #wages\n2026-08-01 checking <- acme 30_000 USD #wages\n";
        let book = inline(&[("book.ax", book), ("journal.ax", journal)]);
        let (_, outcome) = run(&book, "2027-04-16");
        let agi = tally(&book, &outcome, 2026, "agi");
        assert_ne!(agi, "none", "the federal return is filed");
        assert_ne!(tally(&book, &outcome, 2026, "ne-income-tax"), "none", "a residence that touched the year files for it");
        // Whatever the federal AGI of the year is, Nebraska's taxable income is that less the 8,850 standard deduction.
        let agi_amount: f64 = agi.parse().unwrap();
        let taxable: f64 = tally(&book, &outcome, 2026, "ne-taxable-income").parse().unwrap();
        assert!((taxable - (agi_amount - 8850.0).max(0.0)).abs() < 0.005, "agi {agi}, taxable {taxable}");
    }
}

mod north_dakota {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted. Under a taxable income of 100,000 USD
    // the tax is the Tax Table's: the schedule at the middle of the 50 USD step ("at least" and "but less than").

    // ── North Dakota ───────────────────────────────────────────────────────────
    //
    // North Dakota taxes federal TAXABLE income (after the federal standard deduction, 16,100 single / 32,200 joint in
    // 2026, 14,600 single in 2024) at 0% to a threshold, 1.95% to a second, and 2.50% above it.

    const ND_SINGLE: &str = "base USD\nuse std\nuse us\nuse us/nd\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/nd\n  checking : deposit\n\nentity acme : employer\n";
    const ND_JOINT: &str = "base USD\nuse std\nuse us\nuse us/nd\n\nentity family : household\n  filing joint\n  lives us/nd\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";

    /// The ND return of a book with `wages` paid on `date` and `withheld` sent to the Tax Commissioner, closed on `through`.
    fn nd_return(head: &str, who: &str, date: &str, wages: &str, withheld: &str, year: i32, through: &str) -> (String, String, String, String, String) {
        let journal = format!("{date} {who} <- acme {wages} USD #wages\n{date} {who} -> tax-commissioner {withheld} USD\n");
        let book = inline(&[("book.ax", head), ("journal.ax", &journal)]);
        let (_, outcome) = run(&book, through);
        let nd_faults: Vec<&str> = outcome.diagnostics.iter().map(|d| d.message.as_str()).filter(|m| m.contains("brackets")).collect();
        assert!(nd_faults.is_empty(), "no figure of North Dakota's is missing: {nd_faults:?}");
        let owing = outcome.owing(year, "nd-income-tax").map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string());
        (
            tally(&book, &outcome, year, "taxable-income"),
            tally(&book, &outcome, year, "nd-taxable-income"),
            tally(&book, &outcome, year, "nd-income-tax"),
            tally(&book, &outcome, year, "nd-withheld"),
            owing,
        )
    }

    #[test]
    fn nd_single_below_the_first_threshold_owes_nothing_and_is_refunded_what_was_withheld() {
        // 60,000 - 16,100 = 43,900 of federal taxable income, under 49,575: 0%.
        let r = nd_return(ND_SINGLE, "checking", "2026-02-01", "60_000", "100", 2026, "2027-04-16");
        assert_eq!(r, ("43900.00".into(), "43900.00".into(), "none".into(), "100.00".into(), "-100.00".into()));
    }

    #[test]
    fn nd_single_high_income_pays_both_rates() {
        // 300,000 - 16,100 = 283,900. 1.95% of (250,400 - 49,575) = 200,825 * 0.0195 = 3,916.0875 -> 3,916.09;
        // 2.5% of (283,900 - 250,400) = 33,500 * 0.025 = 837.50. Together 4,753.59; 5,000 was withheld.
        let r = nd_return(ND_SINGLE, "checking", "2026-02-01", "300_000", "5_000", 2026, "2027-04-16");
        assert_eq!(r, ("283900.00".into(), "283900.00".into(), "4754.00".into(), "5000.00".into(), "-246.00".into()));
    }

    #[test]
    fn nd_joint_low_and_high() {
        // 100,000 - 32,200 = 67,800, under 82,800: 0%, so the 500 withheld comes back.
        let r = nd_return(ND_JOINT, "joint-checking", "2026-02-01", "100_000", "500", 2026, "2027-04-16");
        assert_eq!(r, ("67800.00".into(), "67800.00".into(), "none".into(), "500.00".into(), "-500.00".into()));
        // 200,000 - 32,200 = 167,800: 1.95% of (167,800 - 82,800) = 85,000 * 0.0195 = 1,657.50; 1,000 withheld.
        let r = nd_return(ND_JOINT, "joint-checking", "2026-02-01", "200_000", "1_000", 2026, "2027-04-16");
        assert_eq!(r, ("167800.00".into(), "167800.00".into(), "1658.00".into(), "1000.00".into(), "658.00".into()));
        // 500,000 - 32,200 = 467,800: 1.95% of (304,850 - 82,800) = 222,050 * 0.0195 = 4,329.975 -> 4,329.98;
        // 2.5% of (467,800 - 304,850) = 162,950 * 0.025 = 4,073.75. Together 8,403.73; 8,000 withheld.
        let r = nd_return(ND_JOINT, "joint-checking", "2026-02-01", "500_000", "8_000", 2026, "2027-04-16");
        assert_eq!(r, ("467800.00".into(), "467800.00".into(), "8404.00".into(), "8000.00".into(), "404.00".into()));
    }

    #[test]
    fn nd_2024_and_2025_use_their_own_thresholds() {
        // 2024 single: 80,000 - 14,600 = 65,400; 1.95% of (65,400 - 47,150) = 18,250 * 0.0195 = 355.875 -> 355.88; 400 withheld.
        let r = nd_return(ND_SINGLE, "checking", "2024-03-01", "80_000", "400", 2024, "2025-04-16");
        assert_eq!(r, ("65400.00".into(), "65400.00".into(), "356.00".into(), "400.00".into(), "-44.00".into()));
        // 2025 joint: 150,000 - 31,500 = 118,500; 1.95% of (118,500 - 80,975) = 37,525 * 0.0195 = 731.7375 -> 731.74; 700 withheld.
        let r = nd_return(ND_JOINT, "joint-checking", "2025-03-01", "150_000", "700", 2025, "2026-04-16");
        assert_eq!(r, ("118500.00".into(), "118500.00".into(), "732.00".into(), "700.00".into(), "32.00".into()));
    }
}

mod ohio {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted.

    // ── Ohio ───────────────────────────────────────────────────────────────────
    //
    // Ohio starts from federal AGI, has no standard deduction, takes a personal exemption per filer and dependent (2,400 / 2,150 /
    // 1,900 USD by income band in 2024 and 2025, zero at 750,000 USD in 2025 and at 500,000 USD in 2026; the 2026 amounts per
    // exemption are not published, so 2026 uses 2025's) and taxes the rest at 0 up to 26,050, then
    //   2024: 360.69 + 2.75% over 26,050, and 2,394.32 + 3.5% over 100,000;
    //   2025: 342.00 + 2.75% over 26,050, and 2,394.32 + 3.125% over 100,000;
    //   2026: 332.00 + 2.75% over 26,050.
    // Every case below is worked by hand with an excess that is a round number, so no half cent arises.

    const OH_SINGLE: &str = "base USD\nuse std\nuse us\nuse us/oh\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/oh\n  checking : deposit\n\nentity acme : employer\n";
    const OH_HOH: &str = "base USD\nuse std\nuse us\nuse us/oh\n\nentity me : person\n  born 1988-04-12\n  filing head-of-household\n  lives us/oh\n  checking : deposit\n\nentity acme : employer\n";
    const OH_SEPARATE: &str = "base USD\nuse std\nuse us\nuse us/oh\n\nentity me : person\n  born 1988-04-12\n  filing separate\n  lives us/oh\n  checking : deposit\n\nentity acme : employer\n";
    const OH_JOINT: &str = "base USD\nuse std\nuse us\nuse us/oh\n\nentity family : household\n  filing joint\n  lives us/oh\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";
    const OH_JOINT_KID: &str = "base USD\nuse std\nuse us\nuse us/oh\n\nentity family : household\n  filing joint\n  lives us/oh\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\nentity kid-1 : person\n  born 2015-05-05\n  claimed-by family\n";

    type OhReturn = (String, String, String, String, String, String);

    /// (federal agi, exemptions, taxable income, tax, withheld, owing) of the Ohio return of a book with `wages` paid on `date` and
    /// `withheld` sent to the Department of Taxation, closed on `through`.
    fn oh_return(head: &str, who: &str, date: &str, wages: &str, withheld: &str, year: i32, through: &str) -> OhReturn {
        let journal = format!("{date} {who} <- acme {wages} USD #wages\n{date} {who} -> oh-department-of-taxation {withheld} USD\n");
        let book = inline(&[("book.ax", head), ("journal.ax", &journal)]);
        let (_, outcome) = run(&book, through);
        let faults: Vec<&str> = outcome
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .filter(|m| ["exemption-", "tax-free-up-to", "lower-", "upper-", "filers"].iter().any(|p| m.contains(p)))
            .collect();
        // The only figures of Ohio's that are not there are the 2026 amounts per exemption (not published): a note that the 2025 row is used.
        let missing: Vec<&&str> = faults.iter().filter(|m| !(year == 2026 && m.contains("exemption-") && m.contains("the latest is 2025, and it is used"))).collect();
        assert!(missing.is_empty(), "no figure of Ohio's is missing for {year}: {missing:?}");
        if year == 2026 {
            assert!(faults.len() <= 1, "only one exemption amount is looked up per return: {faults:?}");
        }
        let owing = outcome.owing(year, "oh-income-tax").map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string());
        (
            tally(&book, &outcome, year, "agi"),
            tally(&book, &outcome, year, "oh-exemptions"),
            tally(&book, &outcome, year, "oh-taxable-income"),
            tally(&book, &outcome, year, "oh-income-tax"),
            tally(&book, &outcome, year, "oh-withheld"),
            owing,
        )
    }

    fn r(a: &str, e: &str, t: &str, x: &str, w: &str, o: &str) -> OhReturn {
        (a.into(), e.into(), t.into(), x.into(), w.into(), o.into())
    }

    #[test]
    fn oh_single_2026_low_income_is_under_the_tax_free_amount_and_refunded() {
        // 20,000 is in the first band: one exemption of 2,400; 17,600 is under 26,050, so no tax and the 100 withheld comes back.
        let x = oh_return(OH_SINGLE, "checking", "2026-02-01", "20_000", "100", 2026, "2027-04-16");
        assert_eq!(x, r("20000.00", "2400.00", "17600.00", "none", "100.00", "-100.00"));
    }

    #[test]
    fn oh_single_2026_just_over_the_tax_free_amount() {
        // 30,450 - 2,400 = 28,050; 332.00 + 2.75% of (28,050 - 26,050) = 2,000 * 0.0275 = 55.00 -> 387.00; the exemption credit of 20
        // (28,050 is under 30,000) leaves 367.00; 300 withheld: 67.00 owed.
        let x = oh_return(OH_SINGLE, "checking", "2026-02-01", "30_450", "300", 2026, "2027-04-16");
        assert_eq!(x, r("30450.00", "2400.00", "28050.00", "387.00", "300.00", "67.00"));
    }

    #[test]
    fn oh_single_2026_middle_and_high_bands() {
        // 60,000 is in the 40,000 to 80,000 band: exemption 2,150; 57,850; 332 + 2.75% of 31,800 = 874.50 -> 1,206.50; 1,500 withheld.
        let x = oh_return(OH_SINGLE, "checking", "2026-02-01", "60_000", "1_500", 2026, "2027-04-16");
        assert_eq!(x, r("60000.00", "2150.00", "57850.00", "1207.00", "1500.00", "-293.00"));
        // 127,950 is above 80,000: exemption 1,900; 126,050; 332 + 2.75% of 100,000 = 2,750.00 -> 3,082.00 (one rate in 2026); 3,000 withheld.
        let x = oh_return(OH_SINGLE, "checking", "2026-02-01", "127_950", "3_000", 2026, "2027-04-16");
        assert_eq!(x, r("127950.00", "1900.00", "126050.00", "3082.00", "3000.00", "82.00"));
    }

    #[test]
    fn oh_exemption_bands_break_at_40_000_and_80_000_and_end_at_the_ceiling() {
        // The exemption amount is by income: 40,000 is still the first band, 40,001 the second, 80,000 the second, 80,001 the third.
        let at = |w: &str| oh_return(OH_SINGLE, "checking", "2026-02-01", w, "0", 2026, "2027-04-16").1;
        assert_eq!(at("40_000"), "2400.00");
        assert_eq!(at("40_001"), "2150.00");
        assert_eq!(at("80_000"), "2150.00");
        assert_eq!(at("80_001"), "1900.00");
        assert_eq!(at("499_999"), "1900.00");
        // From 2026 the exemption is zero at 500,000: 626,050 -> taxable 626,050; 332 + 2.75% of 600,000 = 16,500 -> 16,832.00.
        let x = oh_return(OH_SINGLE, "checking", "2026-02-01", "626_050", "16_000", 2026, "2027-04-16");
        assert_eq!(x.1, "none");
        assert_eq!((x.2.as_str(), x.3.as_str(), x.5.as_str()), ("626050.00", "16832.00", "832.00"));
    }

    #[test]
    fn oh_joint_2026_has_two_exemptions_and_children_add_more() {
        // 34,850 is in the first band: two exemptions of 2,400 = 4,800; 30,050; 332 + 2.75% of 4,000 = 110.00 -> 442.00; 500 withheld.
        let x = oh_return(OH_JOINT, "joint-checking", "2026-02-01", "34_850", "500", 2026, "2027-04-16");
        assert_eq!(x, r("34850.00", "4800.00", "30050.00", "442.00", "500.00", "-58.00"));
        // 129,850 is in the third band: two exemptions of 1,900 = 3,800; 126,050; 332 + 2,750 = 3,082.00; 3,082 withheld.
        let x = oh_return(OH_JOINT, "joint-checking", "2026-02-01", "129_850", "3_082", 2026, "2027-04-16");
        assert_eq!(x, r("129850.00", "3800.00", "126050.00", "3082.00", "3082.00", "none"));
        // With a child, 62,500 is in the middle band: three exemptions of 2,150 = 6,450; 56,050; 332 + 2.75% of 30,000 = 825 -> 1,157.00.
        let x = oh_return(OH_JOINT_KID, "joint-checking", "2026-02-01", "62_500", "1_000", 2026, "2027-04-16");
        assert_eq!(x, r("62500.00", "6450.00", "56050.00", "1157.00", "1000.00", "157.00"));
    }

    #[test]
    fn oh_other_statuses_take_one_exemption_each_and_the_same_schedule() {
        // Head of household and married filing separately: one exemption, as a single filer. 30,450 -> 28,050 -> 387.00, less the
        // exemption credit of 20: 367.00, 67.00 owed.
        let x = oh_return(OH_HOH, "checking", "2026-02-01", "30_450", "300", 2026, "2027-04-16");
        assert_eq!(x, r("30450.00", "2400.00", "28050.00", "387.00", "300.00", "67.00"));
        let x = oh_return(OH_SEPARATE, "checking", "2026-02-01", "30_450", "300", 2026, "2027-04-16");
        assert_eq!(x, r("30450.00", "2400.00", "28050.00", "387.00", "300.00", "67.00"));
    }

    #[test]
    fn oh_2025_has_the_lower_top_rate_and_a_higher_ceiling() {
        // 30,450 - 2,400 = 28,050: 342.00 + 55.00 = 397.00 (the 2025 base amount, not 2026's 332), less the exemption credit of 20: 377.00.
        let x = oh_return(OH_SINGLE, "checking", "2025-03-01", "30_450", "300", 2025, "2026-04-16");
        assert_eq!(x, r("30450.00", "2400.00", "28050.00", "397.00", "300.00", "77.00"));
        // 133,900 - 1,900 = 132,000 is over 100,000: 2,394.32 + 3.125% of 32,000 = 1,000.00 -> 3,394.32; 3,000 withheld.
        let x = oh_return(OH_SINGLE, "checking", "2025-03-01", "133_900", "3_000", 2025, "2026-04-16");
        assert_eq!(x, r("133900.00", "1900.00", "132000.00", "3394.00", "3000.00", "394.00"));
        // 701,900 is under 750,000: the exemption is still 1,900; 700,000; 2,394.32 + 3.125% of 600,000 = 18,750 -> 21,144.32.
        let x = oh_return(OH_SINGLE, "checking", "2025-03-01", "701_900", "21_000", 2025, "2026-04-16");
        assert_eq!(x, r("701900.00", "1900.00", "700000.00", "21144.00", "21000.00", "144.00"));
        // 800,000 is over 750,000: no exemption; 2,394.32 + 3.125% of 700,000 = 21,875 -> 24,269.32.
        let x = oh_return(OH_SINGLE, "checking", "2025-03-01", "800_000", "24_000", 2025, "2026-04-16");
        assert_eq!((x.1.as_str(), x.2.as_str(), x.3.as_str(), x.5.as_str()), ("none", "800000.00", "24269.00", "269.00"));
    }

    #[test]
    fn oh_2024_has_the_old_rates_and_no_ceiling() {
        // 99,950 - 1,900 = 98,050 (under 100,000): 360.69 + 2.75% of 72,000 = 1,980.00 -> 2,340.69; 2,000 withheld.
        let x = oh_return(OH_SINGLE, "checking", "2024-03-01", "99_950", "2_000", 2024, "2025-04-16");
        assert_eq!(x, r("99950.00", "1900.00", "98050.00", "2341.00", "2000.00", "341.00"));
        // 141,900 - 1,900 = 140,000: 2,394.32 + 3.5% of 40,000 = 1,400 -> 3,794.32.
        let x = oh_return(OH_SINGLE, "checking", "2024-03-01", "141_900", "3_800", 2024, "2025-04-16");
        assert_eq!(x, r("141900.00", "1900.00", "140000.00", "3794.00", "3800.00", "-6.00"));
        // 2024 has no income ceiling for the exemption: 800,000 - 1,900 = 798,100; 2,394.32 + 3.5% of 698,100 = 24,433.50 -> 26,827.82.
        let x = oh_return(OH_SINGLE, "checking", "2024-03-01", "800_000", "26_000", 2024, "2025-04-16");
        assert_eq!((x.1.as_str(), x.2.as_str(), x.3.as_str(), x.5.as_str()), ("1900.00", "798100.00", "26828.00", "828.00"));
    }
}

mod wisconsin {
    use super::*;

    // The return is in whole dollars and so are the lines the laws figure (half rounded away from zero): the cents
    // in the arithmetic of a comment below are rounded in the figure asserted. The standard deduction is the
    // Standard Deduction Table's (the formula at the middle of the 500 USD step) and the tax under 100,000 USD of
    // taxable income the Tax Table's (the schedule at the middle of the 100 USD step).

    // ── Wisconsin ──────────────────────────────────────────────────────────────
    //
    // Wisconsin starts from federal AGI, takes a sliding-scale standard deduction (the figure of the status up to a
    // threshold, less a percentage of the income above it, never below zero; a head of household gets the larger of its
    // own and the single amount) and 700 USD per filer and dependent, and taxes the rest at 3.5%, 4.4%, 5.3%, 7.65%.
    //
    // 2026 (Form 1-ES instructions, 2026):
    //   standard deduction: single 13,960 less 12% over 20,120; joint 25,840 less 19.778% over 29,040;
    //     separate 12,280 less 19.778% over 13,780; head of household 18,030 less 22.515% over 20,120, until it
    //     meets the single amount.
    //   brackets: single/HoH 0 | 15,110 | 51,950 | 332,720; joint 0 | 20,150 | 69,260 | 443,630;
    //     separate 0 | 10,080 | 34,630 | 221,820.

    const WI_SINGLE: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/wi\n  checking : deposit\n\nentity acme : employer\n";
    const WI_SINGLE_PART_YEAR: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/wi from 2026-07-01\n  checking : deposit\n\nentity acme : employer\n";
    const WI_SINGLE_KID: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity me : person\n  born 1988-04-12\n  filing head-of-household\n  lives us/wi\n  checking : deposit\n\nentity acme : employer\nentity kid-1 : person\n  born 2015-05-05\n  claimed-by me\n";
    const WI_HOH: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity me : person\n  born 1988-04-12\n  filing head-of-household\n  lives us/wi\n  checking : deposit\n\nentity acme : employer\n";
    const WI_SURVIVING: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity me : person\n  born 1988-04-12\n  filing surviving-spouse\n  lives us/wi\n  checking : deposit\n\nentity acme : employer\n";
    const WI_SEPARATE: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity me : person\n  born 1988-04-12\n  filing separate\n  lives us/wi\n  checking : deposit\n\nentity acme : employer\n";
    const WI_JOINT: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity family : household\n  filing joint\n  lives us/wi\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";
    const WI_JOINT_KIDS: &str = "base USD\nuse std\nuse us\nuse us/wi\n\nentity family : household\n  filing joint\n  lives us/wi\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\nentity kid-1 : person\n  born 2015-05-05\n  claimed-by family\nentity kid-2 : person\n  born 2015-05-05\n  claimed-by family\n";

    /// The WI return of a book with `wages` paid on `date` and `withheld` sent to the Department of Revenue, closed on `through`:
    /// (federal agi, standard deduction, exemptions, taxable income, tax, owing).
    fn wi_return(head: &str, who: &str, date: &str, wages: &str, withheld: &str, year: i32, through: &str) -> (String, String, String, String, String, String) {
        let journal = format!("{date} {who} <- acme {wages} USD #wages\n{date} {who} -> revenue-department {withheld} USD\n");
        let book = inline(&[("book.ax", head), ("journal.ax", &journal)]);
        let (_, outcome) = run(&book, through);
        let wi_faults: Vec<&str> = outcome
            .diagnostics
            .iter()
            .map(|d| d.message.as_str())
            .filter(|m| ["std-max", "std-from", "std-rate", "std-alt", "exemption", "filers", "brackets"].iter().any(|p| m.contains(p)))
            .collect();
        assert!(wi_faults.is_empty(), "no figure of Wisconsin's is missing: {wi_faults:?}");
        let owing = outcome.owing(year, "wi-income-tax").map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string());
        (
            tally(&book, &outcome, year, "agi"),
            tally(&book, &outcome, year, "wi-standard-deduction"),
            tally(&book, &outcome, year, "wi-exemptions"),
            tally(&book, &outcome, year, "wi-taxable-income"),
            tally(&book, &outcome, year, "wi-income-tax"),
            owing,
        )
    }

    fn wi(a: &str, b: &str, c: &str, d: &str, e: &str, f: &str) -> (String, String, String, String, String, String) {
        (a.into(), b.into(), c.into(), d.into(), e.into(), f.into())
    }

    #[test]
    fn wi_single_below_the_threshold_gets_the_full_standard_deduction() {
        // AGI 15,000, under 20,120: the deduction is the whole 13,960. 15,000 - 13,960 - 700 = 340 taxable; Tax Table row 300 to 400
        // (middle 350): 3.5% = 12.25 -> 12; 10 withheld.
        let r = wi_return(WI_SINGLE, "checking", "2026-02-01", "15_000", "10", 2026, "2027-04-16");
        assert_eq!(r, wi("15000.00", "13960.00", "700.00", "340.00", "12.00", "2.00"));
    }

    #[test]
    fn wi_single_low_income_slides_the_standard_deduction() {
        // AGI 40,000 is in the step of the Standard Deduction Table from 40,000 to 40,500 (middle 40,250): 40,250 - 20,120 = 20,130 over;
        // 12% = 2,415.60; deduction 13,960 - 2,415.60 = 11,544.40 -> 11,544. Taxable 40,000 - 11,544 - 700 = 27,756.
        // Tax Table row 27,700 to 27,800 (middle 27,750): 3.5% of 15,110 = 528.85; 4.4% of (27,750 - 15,110) = 12,640 * 0.044 = 556.16.
        // Together 1,085.01 -> 1,085; 1,000 withheld.
        let r = wi_return(WI_SINGLE, "checking", "2026-02-01", "40_000", "1_000", 2026, "2027-04-16");
        assert_eq!(r, wi("40000.00", "11544.00", "700.00", "27756.00", "1085.00", "85.00"));
    }

    #[test]
    fn wi_single_high_income_has_no_standard_deduction_and_pays_all_rates() {
        // AGI 200,000: the deduction would be 13,960 - 12% of 179,880 = negative: 0. Taxable 200,000 - 700 = 199,300.
        // 3.5% of 15,110 = 528.85; 4.4% of (51,950 - 15,110) = 36,840 * 0.044 = 1,620.96; 5.3% of (199,300 - 51,950) = 147,350 * 0.053 = 7,809.55.
        // Together 9,959.36; 10,000 withheld.
        let r = wi_return(WI_SINGLE, "checking", "2026-02-01", "200_000", "10_000", 2026, "2027-04-16");
        assert_eq!(r, wi("200000.00", "none", "700.00", "199300.00", "9959.00", "-41.00"));
    }

    #[test]
    fn wi_single_top_bracket() {
        // AGI 400,000: deduction 0; taxable 399,300. Base 17,030.62 up to 332,720 (528.85 + 1,620.96 + 14,880.81), then
        // 7.65% of (399,300 - 332,720) = 66,580 * 0.0765 = 5,093.37. Together 22,123.99; 22,000 withheld.
        let r = wi_return(WI_SINGLE, "checking", "2026-02-01", "400_000", "22_000", 2026, "2027-04-16");
        assert_eq!(r, wi("400000.00", "none", "700.00", "399300.00", "22124.00", "124.00"));
    }

    #[test]
    fn wi_joint_low_and_high() {
        // AGI 80,000, table step 80,000 to 80,500 (middle 80,250): 80,250 - 29,040 = 51,210 over; 19.778% = 10,128.31;
        // deduction 25,840 - 10,128.31 = 15,711.69 -> 15,712. Two exemptions: 1,400. Taxable 80,000 - 15,712 - 1,400 = 62,888.
        // Tax Table row 62,800 to 62,900 (middle 62,850): 3.5% of 20,150 = 705.25; 4.4% of (62,850 - 20,150) = 42,700 * 0.044 = 1,878.80.
        // Together 2,584.05 -> 2,584; 2,000 withheld.
        let r = wi_return(WI_JOINT, "joint-checking", "2026-02-01", "80_000", "2_000", 2026, "2027-04-16");
        assert_eq!(r, wi("80000.00", "15712.00", "1400.00", "62888.00", "2584.00", "584.00"));
        // AGI 600,130: no standard deduction (it is zero above 159,690). Taxable 600,130 - 1,400 = 598,730.
        // 705.25 + 4.4% of (69,260 - 20,150) = 49,110 * 0.044 = 2,160.84 + 5.3% of (443,630 - 69,260) = 374,370 * 0.053 = 19,841.61
        // (together the printed base 22,707.70) + 7.65% of (598,730 - 443,630) = 155,100 * 0.0765 = 11,865.15 = 34,572.85; 35,000 withheld.
        let r = wi_return(WI_JOINT, "joint-checking", "2026-02-01", "600_130", "35_000", 2026, "2027-04-16");
        assert_eq!(r, wi("600130.00", "none", "1400.00", "598730.00", "34573.00", "-427.00"));
    }

    #[test]
    fn wi_head_of_household_with_a_child_has_the_larger_sliding_amount_and_two_exemptions() {
        // AGI 30,000, table step 30,000 to 30,500 (middle 30,250): 30,250 - 20,120 = 10,130 over. Head of household:
        // 18,030 - 22.515% * 10,130 = 18,030 - 2,280.77 = 15,749.23; single: 13,960 - 1,215.60 = 12,744.40; the larger is the head
        // of household's: 15,749. Exemptions: filer and one child, 1,400. Taxable 30,000 - 15,749 - 1,400 = 12,851.
        // Tax Table row 12,800 to 12,900 (middle 12,850): 3.5% = 449.75 -> 450; 400 withheld. The earned income credit, which
        // Wisconsin pays 4% of for one child (line 30), is paid beyond it: the federal credit for one child at 30,000 is the rate
        // times the amount, 34% x 13,020 = 4,426.80 -> 4,427, less 15.98% x (30,025 - 23,890 = 6,135) = 980.37: 3,446.63 -> 3,447; 4% of
        // it is 137.88 -> 138. Owed 450 - 400 - 138 = -88.
        let r = wi_return(WI_SINGLE_KID, "checking", "2026-02-01", "30_000", "400", 2026, "2027-04-16");
        assert_eq!(r, wi("30000.00", "15749.00", "1400.00", "12851.00", "450.00", "-88.00"));
    }

    #[test]
    fn wi_head_of_household_above_the_meeting_point_uses_the_single_amount() {
        // AGI 100,000, table step 100,000 to 100,500 (middle 100,250): head of household 18,030 - 22.515% * 80,130 = nothing;
        // single 13,960 - 12% * 80,130 = 13,960 - 9,615.60 = 4,344.40. Above the meeting point the single amount is the larger:
        // 4,344. Taxable 100,000 - 4,344 - 700 = 94,956. Tax Table row 94,900 to 95,000 (middle 94,950):
        // 528.85 + 1,620.96 + 5.3% of (94,950 - 51,950) = 43,000 * 0.053 = 2,279.00. Together 4,428.81 -> 4,429; 4,000 withheld.
        let r = wi_return(WI_HOH, "checking", "2026-02-01", "100_000", "4_000", 2026, "2027-04-16");
        assert_eq!(r, wi("100000.00", "4344.00", "700.00", "94956.00", "4429.00", "429.00"));
    }

    #[test]
    fn wi_surviving_spouse_files_as_head_of_household() {
        // AGI 30,000, no children: deduction 15,749 as for a head of household; one exemption 700.
        // Taxable 30,000 - 15,749 - 700 = 13,551; Tax Table row 13,500 to 13,600 (middle 13,550): 3.5% = 474.25 -> 474; 500 withheld.
        let r = wi_return(WI_SURVIVING, "checking", "2026-02-01", "30_000", "500", 2026, "2027-04-16");
        assert_eq!(r, wi("30000.00", "15749.00", "700.00", "13551.00", "474.00", "-26.00"));
    }

    #[test]
    fn wi_separate_uses_its_own_deduction_and_brackets() {
        // AGI 50,000, table step 50,000 to 50,500 (middle 50,250): 50,250 - 13,780 = 36,470 over; 19.778% = 7,213.04;
        // deduction 12,280 - 7,213.04 = 5,066.96 -> 5,067. One exemption 700. Taxable 50,000 - 5,067 - 700 = 44,233.
        // Tax Table row 44,200 to 44,300 (middle 44,250): 3.5% of 10,080 = 352.80; 4.4% of (34,630 - 10,080) = 24,550 * 0.044 = 1,080.20;
        // 5.3% of (44,250 - 34,630) = 9,620 * 0.053 = 509.86. Together 1,942.86 -> 1,943; 2,000 withheld.
        let r = wi_return(WI_SEPARATE, "checking", "2026-02-01", "50_000", "2_000", 2026, "2027-04-16");
        assert_eq!(r, wi("50000.00", "5067.00", "700.00", "44233.00", "1943.00", "-57.00"));
    }

    #[test]
    fn wi_2025_uses_its_own_figures() {
        // 2025 single, AGI 60,000, table step 60,000 to 60,500 (middle 60,250): 60,250 - 19,550 = 40,700 over; 12% = 4,884;
        // deduction 13,560 - 4,884 = 8,676. Taxable 60,000 - 8,676 - 700 = 50,624.
        // Tax Table row 50,600 to 50,700 (middle 50,650): 3.5% of 14,680 = 513.80; 4.4% of (50,480 - 14,680) = 35,800 * 0.044 = 1,575.20;
        // 5.3% of (50,650 - 50,480) = 170 * 0.053 = 9.01. Together 2,098.01 -> 2,098; 2,000 withheld.
        let r = wi_return(WI_SINGLE, "checking", "2025-03-01", "60_000", "2_000", 2025, "2026-04-16");
        assert_eq!(r, wi("60000.00", "8676.00", "700.00", "50624.00", "2098.00", "98.00"));
    }

    #[test]
    fn wi_2024_joint_with_two_children() {
        // 2024 joint, AGI 90,000, table step 90,000 to 90,500 (middle 90,250): 90,250 - 27,520 = 62,730 over; 19.778% = 12,406.74;
        // deduction 24,490 - 12,406.74 = 12,083.26 -> 12,083. Two spouses and two children: 4 * 700 = 2,800. Taxable
        // 90,000 - 12,083 - 2,800 = 75,117. Tax Table row 75,100 to 75,200 (middle 75,150): 3.5% of 19,090 = 668.15;
        // 4.4% of (38,190 - 19,090) = 19,100 * 0.044 = 840.40; 5.3% of (75,150 - 38,190) = 36,960 * 0.053 = 1,958.88.
        // Together 3,467.43 -> 3,467; 3,500 withheld.
        let r = wi_return(WI_JOINT_KIDS, "joint-checking", "2024-03-01", "90_000", "3_500", 2024, "2025-04-16");
        assert_eq!(r, wi("90000.00", "12083.00", "2800.00", "75117.00", "3467.00", "-33.00"));
    }

    #[test]
    fn wi_part_year_resident_files_for_the_year_on_the_whole_income() {
        // Lives in Wisconsin from 2026-07-01: the laws govern on those days, and the year's income is not apportioned.
        // Wages paid 2026-08-01, 40,000: the same return as the single one above (1,083.94; 1,000 withheld).
        let r = wi_return(WI_SINGLE_PART_YEAR, "checking", "2026-08-01", "40_000", "1_000", 2026, "2027-04-16");
        assert_eq!(r, wi("40000.00", "11544.00", "700.00", "27756.00", "1085.00", "85.00"));
    }
}
