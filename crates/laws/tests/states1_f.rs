//! What Iowa, Illinois and Indiana take off, add to and credit against the returns worked in `states_midwest.rs`: the
//! subtractions of the schedules, the exemptions and credits of the elderly, the plans of each state and the property
//! credits, each worked by hand from the figures its system cites. The books use the real purposes the federal laws count the
//! tallies from: `#treasury-interest` paid by a bank, Social Security paid by the Administration, a refund paid by the state's
//! authority (income only up to what the year before saved by itemizing, so the year before is itemized in its book) and
//! `#property-tax` paid to the county; the taxable part of the benefits and of a refund is worked by hand as well.


use axiom_model::Book;
use axiom_testkit::*;

/// The tallies of the year's return, as text, in the order asked.
#[track_caller]
fn tallies(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// A book of the system's head, the people and the journal.
fn book(system: &str, people: &str, journal: &str) -> Book {
    let head = format!("base USD\nuse std\nuse us\nuse {system}\n\n");
    inline(&[("book.ax", &format!("{head}{people}entity acme : employer\nentity bank-x : bank\nentity county : org\nentity church : org\nentity landlord : org\n  purpose rent\n")), ("journal.ax", journal)])
}

/// A pension that pays out taxable money (the basis is zero), for the retirement exclusions.
const PENSION: &str = "kind pension : tax-deferred\n  basis zero\n  liquidity 3d\n";

/// One person of `kind` who `lives` in `system`, with a checking account and a college plan of `plan`.
fn lone(system: &str, kind: &str, plan: &str, props: &str) -> String {
    format!("entity me : {kind}\n{props}  lives {system}\n  checking : deposit\n  college : {plan}\n    beneficiary me\n")
}

mod iowa {
    use super::*;

    const NAMES: [&str; 7] = ["agi", "deductions", "ia-subtractions", "ia-taxable-income", "ia-tax-before-credits", "ia-exemption-credit", "ia-income-tax"];

    fn single(year: i32, pay: &str) -> Book {
        let journal = format!("{year}-02-01 checking <- acme 40_000 USD #wages\n{year}-02-02 checking <- bank-x 5_000 USD #treasury-interest\n{year}-03-01 college <- checking {pay} USD\n");
        book("us/ia", &lone("us/ia", "person", "ia-529-plan", "  born 1988-04-12\n  filing single\n"), &journal)
    }

    #[test]
    fn interest_on_federal_securities_and_the_plan_contributions_come_off_with_the_limit_of_the_year() {
        // 2026: AGI 40,000 + 5,000 of Treasury interest = 45,000; standard deduction 16,100; subtractions 5,000 + the plan
        // limit 6,100 of the 7,000 paid = 11,100; Iowa taxable 45,000 - 16,100 - 11,100 = 17,800; 3.8% = 676.40 -> 676; credit 40.
        assert_eq!(tallies(&single(2026, "7_000"), 2026, &NAMES), ["45000.00", "16100.00", "11100.00", "17800.00", "676.00", "40.00", "636.00"]);
        // 2025: deduction 15,750, limit 5,800: subtractions 10,800; 45,000 - 15,750 - 10,800 = 18,450; 3.8% = 701.10 -> 701.
        assert_eq!(tallies(&single(2025, "7_000"), 2025, &NAMES), ["45000.00", "15750.00", "10800.00", "18450.00", "701.00", "40.00", "661.00"]);
        // 2024: deduction 14,600, limit 5,500: subtractions 10,500; 45,000 - 14,600 - 10,500 = 19,900; the schedule:
        // 4.4% of 6,210 = 273.24, 4.82% of 13,690 = 659.858, 933.098 -> 933.
        assert_eq!(tallies(&single(2024, "7_000"), 2024, &NAMES), ["45000.00", "14600.00", "10500.00", "19900.00", "933.00", "40.00", "893.00"]);
        // A contribution under the limit is deducted whole: 2,000 in 2026 is 5,000 + 2,000 = 7,000 off.
        assert_eq!(tallies(&single(2026, "2_000"), 2026, &["ia-529-subtraction", "ia-subtractions", "ia-taxable-income"]), ["2000.00", "7000.00", "21900.00"]);
    }

    #[test]
    fn a_joint_return_excludes_social_security_and_the_retirement_income_of_the_filers_55_or_older() {
        // 2026, a household: me born 1950 (65 or older), jordan born 1990. Pay 90,000, Social Security 12,000 and 30,000 out
        // of a pension. Federal: income 90,000 + 30,000 = 120,000 and half the benefits 6,000 = 126,000, 94,000 over the base
        // 32,000: 6,000 (half the benefits, under 50% of the 12,000 next) + 85% x 82,000 = 69,700 is 75,700, but no more than
        // 85% of the benefits, 10,200: taxable. AGI 130,200. Deductions: 32,200 + 1,650 for the one filer 65 + the 6,000
        // deduction for seniors (AGI under 150,000) = 39,850. Subtractions: the Social Security that is taxed, 10,200, and half
        // of the distributions (one of the two filers is 55 or older) 15,000 = 25,200. Iowa taxable 130,200 - 39,850 - 25,200 =
        // 65,150; 3.8% = 2,475.70 -> 2,476. The test income, 130,200 - 25,200 = 105,000, is over 32,000, and the alternate
        // tax, 4.3% of 73,000 = 3,139, is more. Credits: two filers 80 + 20 for age = 100.
        let people = format!(
            "{PENSION}entity family : household\n  filing joint\n  lives us/ia\nentity me : person\n  born 1950-03-04\n  member family\nentity jordan : person\n  born 1990-02-02\n  member family\n\
             entity chase : bank\n  joint-checking : deposit\n    owner family\n  fund : pension\n    owner me\n"
        );
        let journal = "opening 2025-12-31\n  fund 100_000 USD\n2026-02-01 joint-checking <- acme 90_000 USD #wages\n2026-02-02 joint-checking <- social-security-administration 12_000 USD\n2026-03-01 joint-checking <- fund 30_000 USD\n";
        let names = ["agi", "deductions", "ia-subtractions", "ia-social-security-subtraction", "ia-retirement-subtraction", "ia-taxable-income", "ia-tax-before-credits", "ia-income-tax"];
        assert_eq!(tallies(&book("us/ia", &people, journal), 2026, &names), ["130200.00", "39850.00", "25200.00", "10200.00", "15000.00", "65150.00", "2476.00", "2376.00"]);
    }

    #[test]
    fn a_head_of_household_65_or_older_pays_the_alternate_tax_when_it_is_less() {
        // 2024: pay 40,000, born 1950, head of household. Deduction 21,900 + 1,950 = 23,850, taxable 16,150: the schedule
        // gives 4.4% of 6,210 = 273.24 and 4.82% of 9,940 = 479.108, 752.35. The alternate tax is 5.7% of the income over
        // 32,000 (65 or older): 5.7% of 8,000 = 456.00, which is less. Credits: two filer credits 80 and 20 = 100: 356.00.
        let me = "entity me : person\n  born 1950-04-12\n  filing head-of-household\n  lives us/ia\n  checking : deposit\n";
        let names = ["ia-taxable-income", "ia-tax-before-credits", "ia-exemption-credit", "ia-income-tax"];
        let journal = "2024-02-01 checking <- acme 40_000 USD #wages\n";
        assert_eq!(tallies(&book("us/ia", me, journal), 2024, &names), ["16150.00", "456.00", "100.00", "356.00"]);
        // 2025: the same pay. Deduction 23,625 + 2,000 + 6,000 for seniors = 31,625, taxable 8,375; 3.8% = 318.25 -> 318 is less
        // than 4.3% of 8,000 = 344.00, so the tax is the rate's. 318 - 100.
        let journal = "2025-02-01 checking <- acme 40_000 USD #wages\n";
        assert_eq!(tallies(&book("us/ia", me, journal), 2025, &names), ["8375.00", "318.00", "100.00", "218.00"]);
    }
}

mod illinois {
    use super::*;

    const NAMES: [&str; 8] = ["agi", "il-subtractions", "il-base-income", "il-exemptions", "il-taxable-income", "il-tax-before-credits", "il-property-tax-credit", "il-income-tax"];

    fn single(journal: &str) -> Book {
        book("us/il", &lone("us/il", "person", "il-529-plan", "  born 1988-04-12\n  filing single\n"), journal)
    }

    #[test]
    fn social_security_refunds_treasury_interest_and_the_plan_come_off_and_the_property_tax_is_a_credit() {
        // 2024, the year before: pay 60,000, 3,000 of Illinois income tax paid, 6,000 of property tax and 8,000 given: 3,000 + 6,000 + 8,000 =
        // 17,000 itemized (9,000 of state and local taxes, under the cap of 10,000), over the federal standard deduction 14,600 by 2,400.
        // 2025: pay 80,100, Social Security 9,000, Treasury interest 500, a state refund 300, which is income (less than the 9,000 of taxes,
        // none lost to the cap, and less than the 2,400 that itemizing saved). Federal income 80,100 + 500 + 300 = 80,900, with half the
        // benefits 85,400, 60,400 over 25,000: 4,500 (half the benefits, as much as the 50% of the 9,000 next) + 85% x 51,400 = 43,690 is 48,190,
        // but no more than 85% of the benefits, 7,650: taxable. AGI 80,900 + 7,650 = 88,550. Subtractions: 7,650 + 300 + 500 + 10,000 (the
        // plan limit, of 12,000 paid) = 18,450. Base income 70,100; exemption 2,850; taxable 67,250; 4.95% = 3,328.875 -> 3,329. Property tax
        // 4,000: 5% = 200 credit. 3,129.
        let journal = "2024-02-01 checking <- acme 60_000 USD #wages\n2024-03-01 il-dor <- checking 3_000 USD\n2024-04-01 county <- checking 6_000 USD #property-tax\n2024-05-01 church <- checking 8_000 USD #charity\n\
                       2025-02-01 checking <- acme 80_100 USD #wages\n2025-02-02 checking <- social-security-administration 9_000 USD\n2025-02-03 checking <- bank-x 500 USD #treasury-interest\n\
                       2025-02-04 checking <- il-dor 300 USD\n2025-03-01 college <- checking 12_000 USD\n2025-04-01 county <- checking 4_000 USD #property-tax\n";
        assert_eq!(tallies(&single(journal), 2025, &NAMES), ["88550.00", "18450.00", "70100.00", "2850.00", "67250.00", "3329.00", "200.00", "3129.00"]);
        // Had the year before taken the standard deduction (no gifts: 3,000 + 6,000 = 9,000, under 14,600), the refund would be no income and
        // nothing would come off for it: federal income 80,600, with half the benefits 85,100, 60,100 over: 4,500 + 85% x 51,100 = 43,435 is
        // 47,935, over 7,650, taxable; AGI 88,250; subtractions 7,650 + 500 + 10,000 = 18,150; base income 70,100, the same tax.
        let journal = journal.replace("2024-05-01 church <- checking 8_000 USD #charity\n", "");
        assert_eq!(tallies(&single(&journal), 2025, &["agi", "il-refund-subtraction", "il-subtractions", "il-base-income", "il-income-tax"]), ["88250.00", "none", "18150.00", "70100.00", "3129.00"]);
    }

    #[test]
    fn a_joint_return_subtracts_the_distributions_and_the_plan_up_to_twice_the_limit() {
        // 2024, a household: me born 1950 (one more exemption), jordan born 1990. Pay 120,003, 30,000 out of a pension,
        // Social Security 10,000: federal income 120,003 + 30,000 = 150,003, with half the benefits 155,003, 123,003 over 32,000:
        // 5,000 (half the benefits, under 50% of the 12,000 next) + 85% x 111,003 = 94,352.55 is 99,352.55, but no more than 85% of the
        // benefits, 8,500: taxable. AGI 158,503. Subtractions: 8,500 + 30,000 + 20,000 (the joint limit, of 25,000 paid)
        // = 58,500; base income 100,003. Exemptions 2 x 2,775 + 1,000 = 6,550; taxable 93,453; 4.95% = 4,625.9235 -> 4,626.
        // The credit is 5% of 6,000 = 300.
        let people = format!(
            "{PENSION}entity family : household\n  filing joint\n  lives us/il\nentity me : person\n  born 1950-03-04\n  member family\nentity jordan : person\n  born 1990-02-02\n  member family\n\
             entity chase : bank\n  joint-checking : deposit\n    owner family\n  fund : pension\n    owner me\n  college : il-529-plan\n    owner family\n    beneficiary jordan\n"
        );
        let journal = "opening 2023-12-31\n  fund 100_000 USD\n2024-02-01 joint-checking <- acme 120_003 USD #wages\n2024-03-01 joint-checking <- fund 30_000 USD\n\
                       2024-03-02 joint-checking <- social-security-administration 10_000 USD\n2024-04-01 college <- joint-checking 25_000 USD\n2024-05-01 county <- joint-checking 6_000 USD #property-tax\n";
        assert_eq!(tallies(&book("us/il", &people, journal), 2024, &NAMES), ["158503.00", "58500.00", "100003.00", "6550.00", "93453.00", "4626.00", "300.00", "4326.00"]);
    }

    #[test]
    fn income_over_the_limit_has_no_exemption_and_no_property_tax_credit() {
        // 2025: pay 300,000 is over 250,000 for a single filer: no exemption; 4.95% = 14,850.00; the 5% of the 5,000
        // property tax, 250, is not allowed.
        let journal = "2025-02-01 checking <- acme 300_000 USD #wages\n2025-04-01 county <- checking 5_000 USD #property-tax\n";
        assert_eq!(tallies(&single(journal), 2025, &NAMES), ["300000.00", "none", "300000.00", "none", "300000.00", "14850.00", "none", "14850.00"]);
    }

    #[test]
    fn the_property_tax_credit_is_not_more_than_the_tax() {
        // 2025: pay 11,003: taxable 11,003 - 2,850 = 8,153; 4.95% = 403.5735 -> 404. The property tax 20,000 gives
        // 1,000, so the credit is the tax: 404, and nothing is owed.
        let journal = "2025-02-01 checking <- acme 11_003 USD #wages\n2025-04-01 county <- checking 20_000 USD #property-tax\n";
        assert_eq!(tallies(&single(journal), 2025, &["il-tax-before-credits", "il-property-tax-credit", "il-income-tax"]), ["404.00", "404.00", "none"]);
    }
}

mod indiana {
    use super::*;

    const NAMES: [&str; 9] = ["agi", "in-deductions", "in-exemptions", "in-taxable-income", "in-state-tax", "in-county-tax", "in-529-credit", "in-elderly-credit", "in-income-tax"];

    fn marion(props: &str, plan: &str) -> String {
        lone("us/in", "in-person", plan, &format!("  county marion\n{props}"))
    }

    #[test]
    fn rent_property_tax_social_security_and_the_plan_credit() {
        // 2025, born 1950: pay 40,000 and Social Security 12,000: federal income 40,000 + 6,000 = 46,000, 21,000 over 25,000: 4,500
        // (the 50% of the 9,000 next, under half the benefits) + 85% x 12,000 = 10,200 is 14,700, but no more than 85% of the
        // benefits, 10,200: taxable. AGI 50,200. Deductions: Social Security 10,200, rent 4,800 (up to 3,000), property tax 4,000
        // (up to 2,500) = 15,700. Exemptions 1,000 + 1,000 for age 65 (the 500 more is only under 40,000 of AGI) = 2,000.
        // Taxable 50,200 - 15,700 - 2,000 = 32,500. State 3% = 975.00, Marion County 2.02% = 656.50 -> 657. The Indiana529
        // credit is 20% of 2,000 = 400. Owed 975 + 657 - 400 = 1,232.
        let people = marion("  born 1950-04-12\n  filing single\n", "in-529-plan");
        let journal = "2025-02-01 checking <- acme 40_000 USD #wages\n2025-02-03 checking <- social-security-administration 12_000 USD\n2025-03-01 college <- checking 2_000 USD\n\
                       2025-04-01 landlord <- checking 4_800 USD #rent\n2025-05-01 county <- checking 4_000 USD #property-tax\n";
        assert_eq!(tallies(&book("us/in", &people, journal), 2025, &NAMES), ["50200.00", "15700.00", "2000.00", "32500.00", "975.00", "657.00", "400.00", "none", "1232.00"]);
    }

    #[test]
    fn the_exemptions_for_age_and_blindness_and_the_500_under_40000() {
        let aged = marion("  born 1950-04-12\n  filing single\n", "in-529-plan");
        let blind = marion("  born 1950-04-12\n  blind true\n  filing single\n", "in-529-plan");
        let names = ["in-exemptions", "in-taxable-income", "in-state-tax", "in-county-tax", "in-income-tax"];
        // AGI 30,000, born 1950: 1,000 + 1,000 + 500 = 2,500; taxable 27,500; 3% = 825.00; Marion 2.02% = 555.50 -> 556.
        let pay = |wages: &str| format!("2025-02-01 checking <- acme {wages} USD #wages\n");
        assert_eq!(tallies(&book("us/in", &aged, &pay("30_000")), 2025, &names), ["2500.00", "27500.00", "825.00", "556.00", "1381.00"]);
        // Blind and 65: AGI 39,999 is under 40,000: 1,000 + 1,000 + 1,000 + 500 = 3,500; taxable 36,499; 3% = 1,094.97
        // -> 1,095; Marion 2.02% of 36,499 = 737.2798 -> 737.
        assert_eq!(tallies(&book("us/in", &blind, &pay("39_999")), 2025, &names), ["3500.00", "36499.00", "1095.00", "737.00", "1832.00"]);
        // AGI 40,000 is not under it: 3,000; taxable 37,000; 1,110.00 and 747.40 -> 747.
        assert_eq!(tallies(&book("us/in", &blind, &pay("40_000")), 2025, &names), ["3000.00", "37000.00", "1110.00", "747.00", "1857.00"]);
    }

    #[test]
    fn the_unified_credit_for_the_elderly_is_paid_beyond_the_tax() {
        let names = ["in-taxable-income", "in-state-tax", "in-county-tax", "in-elderly-credit", "in-income-tax"];
        let pay = |wages: &str| format!("2025-02-01 checking <- acme {wages} USD #wages\n");
        let aged = marion("  born 1950-04-12\n  filing single\n", "in-529-plan");
        // One filer 65, AGI 3,500 (Table B, 3,000 to 9,999): 40.00. Taxable 3,500 - 2,500 = 1,000: 30.00 and 20.20 -> 20 less 40.
        assert_eq!(tallies(&book("us/in", &aged, &pay("3_500")), 2025, &names), ["1000.00", "30.00", "20.00", "40.00", "10.00"]);
        // AGI 10,000 is not under 10,000: no credit. Taxable 10,000 - 2,500 = 7,500: 225.00 and 151.50 -> 152.
        assert_eq!(tallies(&book("us/in", &aged, &pay("10_000")), 2025, &names), ["7500.00", "225.00", "152.00", "none", "377.00"]);
        // A joint household of two filers 65 or older with AGI 800 (Table A, under 1,000): 140.00; the exemptions
        // 2,000 + 2 x 1,000 + 2 x 500 = 5,000 leave no tax, so 140.00 is refunded.
        let pair = "entity family : in-household\n  county lake\n  filing joint\n  lives us/in\nentity me : person\n  born 1950-03-04\n  member family\nentity jordan : person\n  born 1955-02-02\n  member family\n\
                    entity chase : bank\n  joint-checking : deposit\n    owner family\n";
        let journal = "2025-02-01 joint-checking <- acme 800 USD #wages\n";
        assert_eq!(tallies(&book("us/in", pair, journal), 2025, &names), ["none", "none", "none", "140.00", "-140.00"]);
    }

    #[test]
    fn the_plan_credit_is_not_more_than_the_state_tax_and_is_half_as_much_on_a_separate_return() {
        let names = ["in-state-tax", "in-county-tax", "in-529-credit", "in-income-tax"];
        // 2025: pay 20,000, 10,000 paid into the plan: 20% is 2,000, the limit 1,500, and the state tax 3% of 19,000
        // (20,000 - 1,000) = 570.00 is the least; the county tax 2.02% = 383.80 -> 384 is not offset.
        let single = marion("  born 1988-04-12\n  filing single\n", "in-529-plan");
        let journal = "2025-02-01 checking <- acme 20_000 USD #wages\n2025-03-01 college <- checking 10_000 USD\n";
        assert_eq!(tallies(&book("us/in", &single, journal), 2025, &names), ["570.00", "384.00", "570.00", "384.00"]);
        // 2024, married filing separately: pay 60,001, plan 10,000, rent 6,000 (up to 1,500), property tax 3,000 (up to
        // 1,250): deductions 2,750; exemption 1,000; taxable 56,251; 3.05% = 1,715.6555 -> 1,716; Marion 2.02% =
        // 1,136.2702 -> 1,136; the credit is the limit of a separate return, 750. Owed 1,716 + 1,136 - 750 = 2,102.
        let separate = marion("  born 1988-04-12\n  filing separate\n", "in-529-plan");
        let journal = "2024-02-01 checking <- acme 60_001 USD #wages\n2024-03-01 college <- checking 10_000 USD\n2024-04-01 landlord <- checking 6_000 USD #rent\n2024-05-01 county <- checking 3_000 USD #property-tax\n";
        assert_eq!(tallies(&book("us/in", &separate, journal), 2024, &["in-deductions", "in-taxable-income", "in-state-tax", "in-county-tax", "in-529-credit", "in-income-tax"]), ["2750.00", "56251.00", "1716.00", "1136.00", "750.00", "2102.00"]);
    }
}
