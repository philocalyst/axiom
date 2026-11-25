//! The credits of the home and of the clean vehicle, each worked by hand from the sources `us` cites: the energy efficient home
//! improvement credit and the residential clean energy credit (Form 5695), the clean vehicle credit and the credit for previously owned
//! clean vehicles (Form 8936), their limits, the order they take from the tax in, and the day each ends on (Public Law 119-21 §70501 to
//! §70506).
//!
//! The resident is single and born in 1980, with 5,000,000 USD in checking. 2025 single: 100,000 USD of pay is a taxable income of 84,250
//! USD (the standard deduction is 15,750 USD), whose tax is 10% of 11,925 (1,192.50), 12% of 36,550 (4,386.00) and 22% of 35,775
//! (7,870.50): 13,449.00 USD. 30,000 USD of pay is a taxable income of 14,250 USD and a tax of 1,192.50 + 12% of 2,325 (279.00) =
//! 1,471.50 USD. 60,000 USD of pay: 44,250 USD, 1,192.50 + 12% of 32,325 (3,879.00) = 5,071.50 USD. 2026 single, 100,000 USD of pay:
//! 83,900 USD after the standard deduction of 16,100 USD, 10% of 12,400 (1,240.00), 12% of 38,000 (4,560.00) and 22% of 33,500
//! (7,370.00): 13,170.00 USD.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_syntax::Severity;
use axiom_testkit::*;

/// A book of one resident under `us`, filing as `status`, with whatever else is declared in `rest`, and the journal after it.
fn build(status: &str, rest: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\n\n\
         entity me : person\n  born 1980-04-12\n  filing {status}\n  lives us\n  checking : deposit\n\
         entity acme : employer\nentity vendor : merchant\n\n{rest}\n\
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

/// The figures of a year, each the dollars as text.
fn figures(book: &Book, outcome: &Outcome, year: i32, expected: &[(&str, &str)]) {
    for (name, want) in expected {
        assert_eq!(tally(book, outcome, year, name), *want, "{name} in {year}");
    }
}

fn pay(year: i32, amount: u32) -> String {
    format!("{year}-03-01 checking <- acme {amount} USD #wages\n")
}

// ─── The energy efficient home improvement credit (Form 5695, Part II) ──────

/// The improvements of the tests: insulation, windows, a door, a central air conditioner and a heat pump.
const IMPROVEMENTS: &str = "asset insulation-job : energy-property\n  type insulation\nasset panes : energy-property\n  type window\n\
                            asset front-door : energy-property\n  type exterior-door\nasset cooler : energy-property\n  type central-air-conditioner\n\
                            asset pump : energy-property\n  type heat-pump\n";

fn improvements(year: i32) -> String {
    format!(
        "{year}-05-01 checking -> vendor 2_000 USD #purchase of insulation-job\n{year}-05-02 checking -> vendor 5_000 USD #purchase of panes\n\
         {year}-05-03 checking -> vendor 1_200 USD #purchase of front-door\n{year}-05-04 checking -> vendor 4_000 USD #purchase of cooler\n\
         {year}-05-05 checking -> vendor 10_000 USD #purchase of pump\n{year}-05-06 checking -> vendor 400 USD #home-energy-audit\n"
    )
}

#[test]
fn each_type_of_improvement_is_limited_and_the_types_together_to_1200_and_the_heat_pump_to_2000_more() {
    let book = build("single", IMPROVEMENTS, &format!("{}{}", pay(2025, 100_000), improvements(2025)));
    let outcome = year(&book);
    // 30% of each: the insulation 600, the windows 1,500 (600 for all of them), the door 360 (250 for one), the air conditioner
    // 1,200 (600 for an item), the audit 120 (150 at most), the heat pump 3,000 (2,000). The types that are limited: 600 + 600 + 250
    // + 600 + 120 = 2,170, limited to 1,200 together; with the heat pump's 2,000 the credit is 3,200 USD. The tax of 13,449.00 allows it.
    figures(&book, &outcome, 2025, &[
        ("home-insulation-credit", "600.00"),
        ("home-window-credit", "1500.00"),
        ("home-door-credit", "250.00"),
        ("home-air-conditioner-credit", "600.00"),
        ("home-audit-credit", "120.00"),
        ("home-heat-pump-credit", "3000.00"),
        ("energy-home-credit", "3200.00"),
        ("credits", "3200.00"),
        ("total-tax", "10249.00"),
    ]);
}

#[test]
fn the_energy_efficient_home_improvement_credit_is_limited_by_the_tax() {
    // 30,000 USD of pay has a tax of 1,471.50: the 3,200 USD the work allows is cut to it, and the rest is lost.
    let book = build("single", IMPROVEMENTS, &format!("{}{}", pay(2025, 30_000), improvements(2025)));
    let outcome = year(&book);
    figures(&book, &outcome, 2025, &[("income-tax", "1471.50"), ("energy-home-credit", "1471.50"), ("total-tax", "none")]);
}

#[test]
fn the_energy_efficient_home_improvement_credit_ends_with_2025_and_only_the_main_home_that_was_not_built_has_it() {
    // The same work done in 2026 is placed in service after December 31, 2025 (Public Law 119-21 §70505): nothing.
    let book = build("single", IMPROVEMENTS, &format!("{}{}", pay(2026, 100_000), improvements(2026)));
    let outcome = year(&book);
    figures(&book, &outcome, 2026, &[("home-insulation-credit", "none"), ("home-heat-pump-credit", "none"), ("energy-home-credit", "none"), ("credits", "none")]);
    // Insulation of a home that is not the main home, or is part of building a new one, has no credit; less than 80% personal use
    // takes only that share (70% of the 600 USD: 420 USD); 80% takes all of it (600 USD).
    for (slots, credit) in [("  main-home false\n", "none"), ("  new-construction true\n", "none"), ("  personal-use 70%\n", "420.00"), ("  personal-use 80%\n", "600.00")] {
        let rest = format!("asset insulation-job : energy-property\n  type insulation\n{slots}");
        let book = build("single", &rest, &format!("{}2025-05-01 checking -> vendor 2_000 USD #purchase of insulation-job\n", pay(2025, 100_000)));
        figures(&book, &year(&book), 2025, &[("home-insulation-credit", credit)]);
    }
}

// ─── The residential clean energy credit (Form 5695, Part I) ────────────────

const SOLAR: &str = "asset panels : energy-property\n  type solar-electric\nasset cell : energy-property\n  type fuel-cell\n  kilowatts 2\n";

#[test]
fn the_residential_clean_energy_credit_is_30_percent_and_the_part_the_tax_cannot_use_is_carried() {
    let purchases = "2025-05-01 checking -> vendor 40_000 USD #purchase of panels\n2025-05-02 checking -> vendor 20_000 USD #purchase of cell\n";
    let book = build("single", SOLAR, &format!("{}{}{}", pay(2025, 100_000), purchases, pay(2026, 100_000)));
    let outcome = year(&book);
    // The panels 12,000 and the fuel cell: 30% of 20,000 is 6,000, but 1,000 USD for each of its 2 kilowatts is 2,000. 14,000 USD,
    // and the tax of 13,449.00 allows 13,449.00: 551.00 is carried. In 2026 (a tax of 13,170.00 on 100,000 USD of pay) the 551.00
    // is used though nothing was bought, and it is the whole credit.
    figures(&book, &outcome, 2025, &[("clean-energy-property-credit", "14000.00"), ("clean-energy-credit", "13449.00"), ("clean-energy-carried", "551.00"), ("total-tax", "none")]);
    figures(&book, &outcome, 2026, &[("income-tax", "13170.00"), ("clean-energy-property-credit", "none"), ("clean-energy-credit", "551.00"), ("clean-energy-carried", "none"), ("total-tax", "12619.00")]);
}

#[test]
fn the_residential_clean_energy_credit_follows_the_home_improvement_credit_and_ends_for_what_is_paid_in_2026() {
    let rest = format!("{SOLAR}asset pump : energy-property\n  type heat-pump\n");
    let purchases = "2025-05-01 checking -> vendor 20_000 USD #purchase of panels\n2025-05-02 checking -> vendor 2_000 USD #purchase of pump\n";
    let book = build("single", &rest, &format!("{}{}", pay(2025, 30_000), purchases));
    let outcome = year(&book);
    // Tax 1,471.50. The heat pump's 600 USD comes first (Schedule 3, line 5b); the panels' 6,000 USD are limited to 871.50 and
    // 5,128.50 is carried.
    figures(&book, &outcome, 2025, &[("energy-home-credit", "600.00"), ("clean-energy-credit", "871.50"), ("clean-energy-carried", "5128.50"), ("credits", "1471.50")]);
    // Paid in 2026 (Public Law 119-21 §70506): nothing.
    let book = build("single", &rest, &format!("{}2026-05-01 checking -> vendor 20_000 USD #purchase of panels\n", pay(2026, 100_000)));
    figures(&book, &year(&book), 2026, &[("clean-energy-property-credit", "none"), ("clean-energy-credit", "none")]);
}

// ─── The clean vehicle credits (Form 8936) ──────────────────────────────────

/// A new clean vehicle with the facts of the seller's report, placed in service on `day`, and `slots` under it.
fn vehicle(day: &str, slots: &str) -> String {
    format!("asset ev : clean-vehicle\n  placed-in-service {day}\n  critical-minerals true\n  battery-components true\n{slots}")
}

#[test]
fn a_new_clean_vehicle_has_3750_for_each_requirement_if_its_price_is_within_the_limit() {
    let cases = [
        ("  msrp 50_000 USD\n", "7500.00"),
        ("  msrp 55_000 USD\n", "7500.00"),
        ("  msrp 56_000 USD\n", "none"),
        ("  msrp 80_000 USD\n  body suv\n", "7500.00"),
        ("  msrp 81_000 USD\n  body pickup\n", "none"),
        ("  msrp 56_000 USD\n  body sedan\n", "none"),
        ("  msrp 50_000 USD\n  business-use 40%\n", "4500.00"),
    ];
    for (slots, credit) in cases {
        let book = build("single", &vehicle("2025-06-10", slots), &pay(2025, 100_000));
        let outcome = year(&book);
        // The credit comes off the tax of 13,449.00.
        assert_eq!(tally(&book, &outcome, 2025, "new-vehicle-credit-base"), credit, "{slots:?}");
        assert_eq!(tally(&book, &outcome, 2025, "new-vehicle-credit"), credit, "{slots:?}");
    }
    // Only the critical minerals requirement: 3,750 USD.
    let rest = "asset ev : clean-vehicle\n  placed-in-service 2025-06-10\n  critical-minerals true\n  msrp 50_000 USD\n";
    let book = build("single", rest, &pay(2025, 100_000));
    figures(&book, &year(&book), 2025, &[("new-vehicle-credit", "3750.00"), ("total-tax", "9699.00")]);
}

#[test]
fn the_credits_for_vehicles_end_with_those_acquired_after_september_30_2025() {
    let slots = "  msrp 50_000 USD\n";
    // Placed in service in October after being acquired in September (a binding contract and a payment): the credit. Acquired on
    // October 1 is not (Public Law 119-21 §70502); a vehicle with no day of acquisition is acquired the day it was placed in service.
    for (day, acquired, credit) in [("2025-10-20", "2025-09-30", "7500.00"), ("2025-10-20", "2025-10-01", "none"), ("2025-10-05", "2025-10-05", "none"), ("2025-06-10", "2025-06-10", "7500.00")] {
        let book = build("single", &vehicle(day, &format!("{slots}  acquired {acquired}\n")), &pay(2025, 100_000));
        assert_eq!(tally(&book, &year(&book), 2025, "new-vehicle-credit"), credit, "{day} acquired {acquired}");
    }
    // Acquired in September 2025 and placed in service in February 2026: the credit of 2026, against its tax of 13,170.00.
    let book = build("single", &vehicle("2026-02-01", &format!("{slots}  acquired 2025-09-01\n")), &pay(2026, 100_000));
    figures(&book, &year(&book), 2026, &[("new-vehicle-credit", "7500.00"), ("total-tax", "5670.00")]);
    let book = build("single", &vehicle("2026-02-01", slots), &pay(2026, 100_000));
    figures(&book, &year(&book), 2026, &[("new-vehicle-credit-base", "none"), ("new-vehicle-credit", "none")]);
}

#[test]
fn the_income_limit_is_the_smaller_of_the_year_and_the_year_before_and_depends_on_the_status() {
    let rest = vehicle("2025-06-10", "  msrp 50_000 USD\n");
    // 2025 pay of 160,000 is over 150,000 USD for a single return: none; with 100,000 the year before, the smaller is under.
    let book = build("single", &rest, &pay(2025, 160_000));
    assert_eq!(tally(&book, &year(&book), 2025, "new-vehicle-credit"), "none");
    let book = build("single", &rest, &format!("{}{}", pay(2024, 100_000), pay(2025, 160_000)));
    assert_eq!(tally(&book, &year(&book), 2025, "new-vehicle-credit"), "7500.00");
    for (status, wages, credit) in [("joint", 250_000, "7500.00"), ("joint", 310_000, "none"), ("single", 250_000, "none"), ("head-of-household", 230_000, "none"), ("head-of-household", 220_000, "7500.00"), ("separate", 149_000, "7500.00"), ("separate", 151_000, "none")] {
        let book = build(status, &rest, &pay(2025, wages));
        assert_eq!(tally(&book, &year(&book), 2025, "new-vehicle-credit"), credit, "{status} {wages}");
    }
}

/// A previously owned clean vehicle sold for `price`, of the model year `model`, placed in service on `day`.
fn used(day: &str, price: u32, model: u32) -> String {
    format!("asset old-ev : clean-vehicle\n  placed-in-service {day}\n  previously-owned true\n  sales-price {price} USD\n  model-year {model}\n")
}

#[test]
fn a_previously_owned_vehicle_has_30_percent_of_its_price_up_to_4000_within_its_limits() {
    // 30% of 20,000 is 6,000, but 4,000 at most; 30% of 10,000 is 3,000; over 25,000 USD, or of a model year too recent (2024 is
    // under two years before 2025), none.
    for (price, model, credit) in [(20_000, 2022, "4000.00"), (10_000, 2022, "3000.00"), (25_000, 2023, "4000.00"), (26_000, 2022, "none"), (20_000, 2024, "none")] {
        let book = build("single", &used("2025-03-01", price, model), &pay(2025, 70_000));
        let outcome = year(&book);
        assert_eq!(tally(&book, &outcome, 2025, "used-vehicle-credit-base"), credit, "{price} {model}");
        assert_eq!(tally(&book, &outcome, 2025, "used-vehicle-credit"), credit, "{price} {model}");
    }
    // The income limit is 75,000 USD, 112,500 USD for a head of household and 150,000 USD joint.
    for (status, wages, credit) in [("single", 74_000, "4000.00"), ("single", 80_000, "none"), ("head-of-household", 110_000, "4000.00"), ("head-of-household", 115_000, "none"), ("joint", 149_000, "4000.00"), ("joint", 152_000, "none")] {
        let book = build(status, &used("2025-03-01", 20_000, 2022), &pay(2025, wages));
        assert_eq!(tally(&book, &year(&book), 2025, "used-vehicle-credit"), credit, "{status} {wages}");
    }
    let book = build("single", &used("2025-10-01", 20_000, 2022), &pay(2025, 70_000));
    assert_eq!(tally(&book, &year(&book), 2025, "used-vehicle-credit"), "none", "acquired October 1, 2025");
}

#[test]
fn the_previously_owned_credit_takes_from_the_tax_first_and_the_new_credit_what_is_left() {
    let rest = format!("{}{}", used("2025-03-01", 20_000, 2022), vehicle("2025-06-10", "  msrp 50_000 USD\n").replace("asset ev", "asset new-ev"));
    // 30,000 USD of pay, tax 1,471.50: the used vehicle's 4,000 is cut to all of it, and nothing is left for the new one's 7,500.
    let book = build("single", &rest, &pay(2025, 30_000));
    figures(&book, &year(&book), 2025, &[("new-vehicle-credit-base", "7500.00"), ("used-vehicle-credit", "1471.50"), ("new-vehicle-credit", "none"), ("total-tax", "none")]);
    // 60,000 USD of pay, tax 5,071.50: the used 4,000, then 1,071.50 of the new one.
    let book = build("single", &rest, &pay(2025, 60_000));
    figures(&book, &year(&book), 2025, &[("used-vehicle-credit", "4000.00"), ("new-vehicle-credit", "1071.50"), ("credits", "5071.50")]);
}
