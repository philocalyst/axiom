//! A landlord's return, each figure worked by hand on a small book: Schedule E, the limit on passive losses of Form 8582
//! (the special allowance at several incomes and in several statuses, the loss carried, the loss released by a sale, the
//! rentals told apart), the sale of a rental (unrecaptured section 1250 gain at 25%, section 1245 equipment, section 1231
//! losses) and the tax on it, regular and alternative minimum.
//!
//! The house of the tests costs 120,000 USD, 20,000 of it land, and is in service on 2025-01-01: the building is 100,000 USD
//! over 330 months, and the mid-month convention counts a half of the first month, so by the end of 2025 it has had 23
//! half months of 660: 100,000.00 × 23 / 660 = 3,484.85 USD, and in 2026 the 24 after them: 100,000.00 × 47 / 660 =
//! 7,121.21 USD in all, 3,636.36 USD of it in 2026. A flat that is 50,000 USD of building has 1,742.42 USD in 2025.
//! Every figure is from the sources `us` and `us/rental` cite: Form 8582 (lines 4 to 9), IRC §469(i), the Schedule D Tax
//! Worksheet and the 2025 tables.

use axiom_laws::Outcome;
use axiom_model::Book;
use axiom_testkit::*;

const HOUSE: &str = "asset house : rental-home\n  in-service 2025-01-01\n  land 20_000 USD\n";
const BOUGHT: &str = "2024-12-15 checking -> seller 120_000 USD #purchase of house\n";

/// A book of one resident under `us` and `us/rental`, whose status and facts are `status` and `slots`, with the assets in
/// `assets` and whatever else is declared in `more`.
fn build(status: &str, slots: &str, assets: &str, more: &str, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse us/rental\n\n\
         entity me : person\n  born 1980-05-02\n  filing {status}\n{slots}  lives us\n  checking : deposit\n\
         entity boss : employer\nentity tenant : tenant\nentity vendor : merchant\nentity seller : org\nentity buyer : org\n\
         {assets}{more}\n\
         opening 2023-12-31\n  checking 5_000_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{head}{journal}"))])
}

fn year(book: &Book, through: &str) -> Outcome {
    run(book, through).1
}

/// The figures of a year, each the dollars as text.
fn figures(book: &Book, outcome: &Outcome, year: i32, expected: &[(&str, &str)]) {
    for (name, want) in expected {
        assert_eq!(tally(book, outcome, year, name), *want, "{name} in {year}");
    }
}

fn none(outcome: &Outcome, year: i32, names: &[&str]) {
    for name in names {
        assert_eq!(outcome.tally(year, name), None, "{name} in {year}");
    }
}

/// Wages for 2025: one payment, counted whole.
fn wages(amount: u32) -> String {
    format!("2025-03-01 checking <- boss {amount} USD #wages\n")
}

/// Four thousand of rent and eighteen thousand of repairs on the house: with its 3,484.85 USD of depreciation a loss of
/// 17,484.85 USD.
const LOSS: &str = "2025-06-01 checking <- tenant 4_000 USD #rent of house\n2025-06-02 checking -> vendor 18_000 USD #repair of house\n";

// ─── Schedule E ─────────────────────────────────────────────────────────────

#[test]
fn the_rents_less_the_costs_and_the_depreciation_of_the_rentals_are_the_rental_income_of_the_return() {
    let journal = format!("{BOUGHT}{}2025-06-01 checking <- tenant 12_000 USD #rent of house\n2025-06-02 checking -> vendor 3_000 USD #repair of house\n", wages(50_000));
    let book = build("single", "", HOUSE, "", &journal);
    let outcome = year(&book, "2026-04-16");
    // 12,000.00 less 3,000.00 and the 3,484.85 of depreciation: 5,515.15. A gain is all income, whoever's the income.
    figures(&book, &outcome, 2025, &[("rental-income", "12000.00"), ("rental-expenses", "3000.00"), ("rental-depreciation", "3484.85"), ("rental-net", "5515.15"), ("total-income", "50000.00"), ("agi", "55515.15"), ("investment-income", "5515.15")]);
}

#[test]
fn two_rentals_net_against_each_other_and_a_loss_of_one_is_a_gain_of_the_return_after_the_other() {
    let flat = "asset flat : rental-home\n  in-service 2025-01-01\n  land 10_000 USD\n";
    let journal = format!("{BOUGHT}2024-12-15 checking -> seller 60_000 USD #purchase of flat\n{LOSS}2025-06-03 checking <- tenant 20_000 USD #rent of flat\n{}", wages(90_000));
    let book = build("single", "", &format!("{HOUSE}{flat}"), "", &journal);
    let outcome = year(&book, "2026-04-16");
    // The flat: 20,000.00 less 1,742.42 of depreciation is 18,257.58; the house -17,484.85. Both have the owner's active
    // participation, so Form 8582's line 3 is 772.73, a gain: every loss is allowed.
    figures(&book, &outcome, 2025, &[("rental-depreciation", "5227.27"), ("rental-net", "772.73")]);
    none(&outcome, 2025, &["active-loss-carried", "inactive-loss-carried"]);
}

// ─── Form 8582: the special allowance ───────────────────────────────────────

#[test]
fn the_special_allowance_is_25000_less_half_the_income_over_100000_and_what_is_not_allowed_is_carried() {
    // A loss of 17,484.85 USD against wages of each amount. Single: below 100,000 the 25,000 USD is more than the loss; at
    // 120,000 it is 50% of (150,000 - 120,000) = 15,000; at 149,000, 500; from 150,000 none.
    for (pay, allowed, carried) in [(90_000, "-17484.85", "none"), (120_000, "-15000.00", "2484.85"), (149_000, "-500.00", "16984.85"), (150_000, "none", "17484.85"), (180_000, "none", "17484.85")] {
        let book = build("single", "", HOUSE, "", &format!("{BOUGHT}{LOSS}{}", wages(pay)));
        let outcome = year(&book, "2026-04-16");
        assert_eq!(tally(&book, &outcome, 2025, "rental-net"), allowed, "allowed against wages of {pay}");
        assert_eq!(tally(&book, &outcome, 2025, "active-loss-carried"), carried, "carried from wages of {pay}");
        assert_eq!(tally(&book, &outcome, 2025, "total-income"), format!("{pay}.00"), "the loss is no part of total income: `agi` adds it");
    }
}

#[test]
fn the_modified_income_has_the_gains_of_the_year_in_it_but_not_the_loss() {
    // Wages of 100,000 USD alone leave the whole 25,000 USD, but with a long-term gain of 40,000 USD (a project's law counts
    // it) modified income is 140,000 and the allowance 50% of (150,000 - 140,000): 5,000 USD.
    let more = "law gain\n  each year closing 04-15\n  when year == 2025\n  count 40_000 USD as long-term-gains\n";
    let book = build("single", "", HOUSE, more, &format!("{BOUGHT}{LOSS}{}", wages(100_000)));
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("capital-gain", "40000.00"), ("rental-net", "-5000.00"), ("active-loss-carried", "12484.85"), ("agi", "135000.00")]);
}

#[test]
fn the_allowance_is_the_same_for_a_joint_return_and_a_head_of_household() {
    for status in ["joint", "head-of-household"] {
        let book = build(status, "", HOUSE, "", &format!("{BOUGHT}{LOSS}{}", wages(120_000)));
        let outcome = year(&book, "2026-04-16");
        figures(&book, &outcome, 2025, &[("rental-net", "-15000.00"), ("active-loss-carried", "2484.85")]);
    }
}

#[test]
fn a_separate_return_has_half_of_it_with_half_the_range_if_the_spouses_lived_apart_and_none_if_they_did_not() {
    // Apart: 12,500 USD, reduced by 50% of the income over 50,000 USD, gone at 75,000: at 40,000 the cap, at 60,000 half of
    // 15,000 (7,500), at 80,000 nothing. Together: nothing at any income.
    for (pay, allowed, carried) in [(40_000, "-12500.00", "4984.85"), (60_000, "-7500.00", "9984.85"), (80_000, "none", "17484.85")] {
        let book = build("separate", "  lived-apart true\n", HOUSE, "", &format!("{BOUGHT}{LOSS}{}", wages(pay)));
        let outcome = year(&book, "2026-04-16");
        assert_eq!(tally(&book, &outcome, 2025, "rental-net"), allowed, "apart, on wages of {pay}");
        assert_eq!(tally(&book, &outcome, 2025, "active-loss-carried"), carried, "apart, on wages of {pay}");
    }
    let book = build("separate", "", HOUSE, "", &format!("{BOUGHT}{LOSS}{}", wages(20_000)));
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("active-loss-carried", "17484.85")]);
    none(&outcome, 2025, &["rental-net"]);
}

#[test]
fn a_loss_carried_is_set_against_the_next_years_income_and_what_it_cannot_use_is_carried_again() {
    let earlier = format!("{BOUGHT}{LOSS}{}", wages(180_000));
    // 2026: rent of 30,000 USD less 3,636.36 of depreciation is 26,363.64; the 17,484.85 carried leaves 8,878.79, a gain.
    let book = build("single", "", HOUSE, "", &format!("{earlier}2026-06-01 checking <- tenant 30_000 USD #rent of house\n"));
    let outcome = year(&book, "2027-04-16");
    figures(&book, &outcome, 2026, &[("rental-net", "8878.79")]);
    none(&outcome, 2026, &["active-loss-carried"]);
    // Rent of 10,000 USD: 6,363.64 less the 17,484.85 is a loss of 11,121.21, and wages of 180,000 USD leave no allowance.
    let book = build("single", "", HOUSE, "", &format!("{earlier}2026-06-01 checking <- tenant 10_000 USD #rent of house\n2026-03-01 checking <- boss 180000 USD #wages\n"));
    let outcome = year(&book, "2027-04-16");
    figures(&book, &outcome, 2026, &[("active-loss-carried", "11121.21")]);
    none(&outcome, 2026, &["rental-net"]);
}

// ─── Form 8582: the classes of a rental ─────────────────────────────────────

#[test]
fn a_rental_without_active_participation_has_no_allowance_and_is_set_against_the_passive_income_of_another() {
    let house = "asset house : rental-home\n  in-service 2025-01-01\n  land 20_000 USD\n  active-participation false\n";
    // On its own the loss of 17,484.85 USD is Part V's, with no special allowance at any income.
    let book = build("single", "", house, "", &format!("{BOUGHT}{LOSS}{}", wages(50_000)));
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("inactive-loss-carried", "17484.85")]);
    none(&outcome, 2025, &["rental-net", "active-loss-carried"]);
    // A flat the owner takes part in earns 8,257.58 USD (10,000.00 less 1,742.42): it is passive income, and sets off that
    // much of the loss. Line 3 is -9,227.27; line 1d is a gain, so Part II is skipped and nothing more is allowed.
    let flat = "asset flat : rental-home\n  in-service 2025-01-01\n  land 10_000 USD\n";
    let journal = format!("{BOUGHT}2024-12-15 checking -> seller 60_000 USD #purchase of flat\n{LOSS}2025-06-03 checking <- tenant 10_000 USD #rent of flat\n{}", wages(50_000));
    let book = build("single", "", &format!("{house}{flat}"), "", &journal);
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("inactive-loss-carried", "9227.27")]);
    none(&outcome, 2025, &["rental-net", "active-loss-carried"]);
}

#[test]
fn a_real_estate_professionals_rentals_are_not_passive_and_not_net_investment_income() {
    let house = "asset house : rental-home\n  in-service 2025-01-01\n  land 20_000 USD\n  real-estate-professional true\n";
    let book = build("single", "", house, "", &format!("{BOUGHT}{LOSS}{}", wages(180_000)));
    let outcome = year(&book, "2026-04-16");
    // The whole loss, at an income that leaves a passive loss no allowance, and none of it carried or in net investment income.
    figures(&book, &outcome, 2025, &[("rental-net", "-17484.85"), ("agi", "162515.15")]);
    none(&outcome, 2025, &["active-loss-carried", "inactive-loss-carried", "investment-income"]);
}

// ─── Form 8582: the sale of the last rental ─────────────────────────────────

/// The house of the 2024 and 2025 returns: in service on 2024-01-01, a loss in 2024 that wages of 180,000 USD in each year
/// leave suspended, and sold on 2025-12-29 for `price`.
fn sold(price: u32) -> Book {
    let house = "asset house : rental-home\n  in-service 2024-01-01\n  land 20_000 USD\n";
    let journal = format!(
        "2023-12-15 checking -> seller 120_000 USD #purchase of house\n\
         2024-03-01 checking <- boss 180_000 USD #wages\n2024-06-01 checking <- tenant 4_000 USD #rent of house\n2024-06-02 checking -> vendor 18_000 USD #repair of house\n\
         2025-03-01 checking <- boss 180_000 USD #wages\n2025-06-01 checking <- tenant 4_000 USD #rent of house\n\
         2025-12-29 checking <- buyer {price} USD #sale of house\n"
    );
    build("single", "", house, "", &journal)
}

#[test]
fn the_sale_of_the_last_rental_frees_the_suspended_loss_and_the_loss_of_the_year() {
    let book = sold(120_000);
    let outcome = year(&book, "2026-04-16");
    // 2024: 4,000 less 18,000 and 3,484.85 is -17,484.85, none of it allowed at 180,000 USD: carried. 2025: the rent less 3,484.85
    // of depreciation (the building has had 46 half months by the sale, 6,969.70 USD in all) is 515.15, and the 17,484.85
    // carried leaves -16,969.70. The house was the owner's last rental, so all of it is allowed.
    figures(&book, &outcome, 2024, &[("active-loss-carried", "17484.85")]);
    none(&outcome, 2024, &["rental-net"]);
    figures(&book, &outcome, 2025, &[("rental-net", "-16969.70"), ("rentals-held", "1"), ("rentals-sold-through", "1")]);
    none(&outcome, 2025, &["active-loss-carried", "inactive-loss-carried"]);
}

#[test]
fn a_sale_that_leaves_another_rental_frees_nothing() {
    let book = {
        let flat = "asset flat : rental-home\n  in-service 2024-01-01\n  land 10_000 USD\n";
        let house = "asset house : rental-home\n  in-service 2024-01-01\n  land 20_000 USD\n";
        let journal = "2023-12-15 checking -> seller 120_000 USD #purchase of house\n2023-12-15 checking -> seller 60_000 USD #purchase of flat\n\
             2024-03-01 checking <- boss 180_000 USD #wages\n2024-06-02 checking -> vendor 18_000 USD #repair of house\n\
             2025-03-01 checking <- boss 180_000 USD #wages\n2025-12-29 checking <- buyer 120_000 USD #sale of house\n";
        build("single", "", &format!("{house}{flat}"), "", journal)
    };
    let outcome = year(&book, "2026-04-16");
    // The flat is still the owner's, so the loss of 2024 (18,000 USD and the depreciation of both: 3,484.85 and 1,742.42 USD,
    // 23,227.27 in all) stays suspended through the sale, and 2025's depreciation (3,484.85 on the flat, and the house's 3,484.85 to the
    // sale) is added to it.
    figures(&book, &outcome, 2024, &[("active-loss-carried", "23227.27")]);
    figures(&book, &outcome, 2025, &[("active-loss-carried", "28530.31"), ("rentals-held", "2"), ("rentals-sold-through", "1")]);
    none(&outcome, 2025, &["rental-net"]);
}

// ─── The sale of a rental ───────────────────────────────────────────────────

#[test]
fn the_gain_on_a_house_up_to_its_depreciation_is_unrecaptured_section_1250_gain_and_all_of_it_is_long_term() {
    let book = sold(120_000);
    let outcome = year(&book, "2026-04-16");
    // Bought for 120,000 and sold for the same: the gain is the 6,969.70 USD of depreciation, all of it unrecaptured.
    figures(&book, &outcome, 2025, &[("long-term-gains", "6969.70"), ("rental-sales", "6969.70"), ("section-1250-gain", "6969.70"), ("unrecaptured-gain", "6969.70"), ("unrecaptured-rate-gain", "6969.70")]);
    // And a price of 130,000 USD makes the rise in price long-term gain taxed at the usual rates, and the 6,969.70 as before.
    let outcome = year(&sold(130_000), "2026-04-16");
    figures(&book, &outcome, 2025, &[("long-term-gains", "16969.70"), ("section-1250-gain", "6969.70"), ("unrecaptured-rate-gain", "6969.70")]);
}

#[test]
fn a_sale_below_the_depreciated_basis_has_no_unrecaptured_gain_and_its_loss_is_an_ordinary_loss() {
    let book = sold(100_000);
    let outcome = year(&book, "2026-04-16");
    // The basis is 120,000.00 less 6,969.70 = 113,030.30, so 100,000 is a loss of 13,030.30 USD. A section 1231 loss is
    // not capital: `us` counted it as a long-term loss, and the law takes it back out and counts it into total income,
    // beside the 180,000 of wages and the 2025 rent of 4,000 less depreciation (released with the suspended loss, which the
    // sale freed: -16,969.70, in `rental-net`).
    figures(&book, &outcome, 2025, &[("rental-sales", "-13030.30"), ("long-term-gains", "0.00"), ("total-income", "166969.70")]);
    none(&outcome, 2025, &["capital-gain", "section-1250-gain", "unrecaptured-gain", "unrecaptured-rate-gain"]);
}

#[test]
fn a_short_term_loss_of_the_year_is_set_against_the_unrecaptured_gain_before_it_is_taxed() {
    let more = "law loss\n  each year closing 04-15\n  when year == 2025\n  count -5_000 USD as short-term-gains\n";
    let house = "asset house : rental-home\n  in-service 2024-01-01\n  land 20_000 USD\n";
    let journal = "2023-12-15 checking -> seller 120_000 USD #purchase of house\n2025-12-29 checking <- buyer 120_000 USD #sale of house\n";
    let book = build("single", "", house, more, journal);
    let outcome = year(&book, "2026-04-16");
    // Line 17 of the Unrecaptured Section 1250 Gain Worksheet is the net short-term loss, 5,000 USD, and line 18 takes it
    // from the 6,969.70 of unrecaptured gain: 1,969.70 USD (Schedule D, line 19). The long-term gain is still 6,969.70
    // before the netting: `capital-gain-or-loss` sets the loss against it, a net gain of 1,969.70 USD.
    figures(&book, &outcome, 2025, &[("unrecaptured-gain", "6969.70"), ("unrecaptured-rate-gain", "1969.70"), ("capital-gain", "1969.70")]);
}

#[test]
fn equipment_is_recaptured_as_ordinary_income_up_to_its_depreciation_and_the_rest_is_a_section_1231_gain() {
    let stove = "asset stove : rental-equipment\n  in-service 2024-06-01\n  life five-years\n";
    let for_price = |price: &str| {
        let journal = format!("2024-06-01 checking -> seller 1_000 USD #purchase of stove\n2025-06-15 checking <- buyer {price} USD #sale of stove\n");
        build("single", "", stove, "", &journal)
    };
    // Straight-line over 60 months from June 2024: by the sale in June 2025, 12 months and the half of the first and of the
    // sale month's, 24 half months of 120: 200.00 USD (108.33 of it in 2024). The basis is 800.00 USD.
    // Sold for 1,100.00: a gain of 300, 200 of it ordinary income and the 100 above it a section 1231 gain, long-term.
    let book = for_price("1_100");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("rental-depreciation", "91.67"), ("total-income", "200.00"), ("long-term-gains", "100.00"), ("rental-sales", "100.00")]);
    none(&outcome, 2025, &["section-1250-gain", "unrecaptured-rate-gain"]);
    // For 900.00: a gain of 100, all of it ordinary, since it is less than the 200 taken.
    let book = for_price("900");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("total-income", "100.00"), ("long-term-gains", "0.00")]);
    none(&outcome, 2025, &["rental-sales"]);
    // For 700.00: a loss of 100, which is a section 1231 loss, ordinary.
    let book = for_price("700");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("rental-sales", "-100.00"), ("total-income", "-100.00"), ("long-term-gains", "0.00")]);
}

// ─── The tax ────────────────────────────────────────────────────────────────

/// The house of the 25% tests: 220,000 USD, 20,000 of it land, in service on 2024-01-01 and sold on 2025-12-29 for 300,000.
/// The building (200,000 USD) has had 46 half months of 660 by the sale: 13,939.39 USD, of which 2024 took 23 (6,969.70) and
/// 2025 the rest (6,969.69). The basis is 206,060.61 USD, the gain 93,939.39 USD.
fn big(status: &str, pay: u32, more: &str) -> Book {
    let house = "asset house : rental-home\n  in-service 2024-01-01\n  land 20_000 USD\n";
    let journal = format!("2023-12-15 checking -> seller 220_000 USD #purchase of house\n{}2025-12-29 checking <- buyer 300_000 USD #sale of house\n", wages(pay));
    build(status, "", house, more, &journal)
}

#[test]
fn the_unrecaptured_gain_is_taxed_at_25_percent_where_the_ordinary_rate_is_higher() {
    let book = big("single", 400_000, "");
    let outcome = year(&book, "2026-04-16");
    // Wages 400,000.00 less the 2025 depreciation 6,969.69 (the sale freed the loss) and the gain of 93,939.39 is 486,969.70;
    // less the standard deduction 15,750.00, taxable income 471,219.70. The ordinary income is 471,219.70 - 93,939.39 =
    // 377,280.31, taxed by the single table: 1,192.50 + 4,386.00 + 12,072.50 + 22,548.00 + 17,032.00 + 35% of 126,755.31
    // (44,364.36) = 101,595.36. The gain is stacked above it, within the limit of the 15% rate (533,400): the part that is
    // not the 13,939.39 of unrecaptured gain, 80,000.00, is at 15% (12,000.00), and the 13,939.39 at 25%: 3,484.85. The
    // tax is 117,080.21; as ordinary income it would have been 35% of 13,939.39 (4,878.79) in place of 3,484.85, 1,393.94
    // more: 118,474.15.
    figures(&book, &outcome, 2025, &[("agi", "486969.70"), ("taxable-income", "471219.70"), ("unrecaptured-rate-gain", "13939.39"), ("capital-rate-income", "80000.00"), ("ordinary-rate-income", "377280.31"), ("income-tax", "117080.21")]);
}

#[test]
fn the_unrecaptured_gain_is_taxed_at_the_ordinary_rate_where_that_is_lower() {
    // Wages of 60,000.00: with the 2025 loss of 6,969.69 freed and the gain of 93,939.39, AGI is 146,969.70 and taxable income
    // 131,219.70, of which 37,280.31 is ordinary income. The 13,939.39 of unrecaptured gain stacks on it from 37,280.31 to
    // 51,219.70, still in the 22% bracket (to 103,350.00), so it is taxed there and not at 25%: the ordinary income is
    // 51,219.70 (1,192.50 + 4,386.00 + 22% of 2,744.70, 603.83: 6,182.33) and the other 80,000.00 of gain is at 15%
    // (12,000.00): 18,182.33.
    let book = big("single", 60_000, "");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("agi", "146969.70"), ("taxable-income", "131219.70"), ("unrecaptured-rate-gain", "13939.39"), ("ordinary-rate-income", "51219.70"), ("capital-rate-income", "80000.00"), ("income-tax", "18182.33")]);
}

#[test]
fn the_unrecaptured_gain_of_a_joint_return_is_taxed_by_the_joint_limits() {
    // Wages of 700,000.00 and the same sale: AGI 786,969.70, less the joint standard deduction 31,500.00, taxable income
    // 755,469.70, of which 661,530.31 is ordinary income (the joint table: 170,630.11). The gain is above the 15% limit of
    // a joint return (600,050.00), so the 80,000.00 that is not unrecaptured is at 20% (16,000.00) and the 13,939.39 at 25%
    // (3,484.85): 190,114.96.
    let book = big("joint", 700_000, "");
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("agi", "786969.70"), ("taxable-income", "755469.70"), ("ordinary-rate-income", "661530.31"), ("income-tax", "190114.96")]);
}

#[test]
fn the_minimum_tax_taxes_the_unrecaptured_gain_at_25_percent_too() {
    // The sale of the 25% test with 200,000.00 of adjustments to the minimum tax income (a project's, `amt-adjustments`):
    // income 486,969.70 + 200,000.00 = 686,969.70 (the standard deduction is added back), less the exemption of 88,100.00
    // reduced by 25% of the income over 626,350.00 (15,154.92): 72,945.08; the excess is 614,024.62. Form 6251, Part III:
    // line 13 is 80,000.00 (the regular worksheet's line 13), line 14 13,939.39, line 15 the smaller of their sum and the
    // 93,939.39 of gain, line 16 the same, so line 17 is 520,085.23, taxed at 26% to 239,100.00 and 28% above (140,841.86);
    // line 30 puts 80,000.00 at 15% (12,000.00) and line 36 13,939.39 at 25% (3,484.85): line 38 is 156,326.71, under line 39
    // (167,144.89), the tentative tax. The regular tax is 117,080.21, so the minimum tax is 39,246.50. The total adds the net
    // investment income tax, 3.8% of the gain less the rental loss, 93,939.39 - 6,969.69 = 86,969.70 (3,304.85), and the
    // additional Medicare tax on the 200,000.00 of wages over 200,000 (1,800.00): 161,431.56.
    let more = "law adjust\n  each year closing 04-15\n  when year == 2025\n  count 200_000 USD as amt-adjustments\n";
    let book = big("single", 400_000, more);
    let outcome = year(&book, "2026-04-16");
    figures(&book, &outcome, 2025, &[("income-tax", "117080.21"), ("alternative-minimum-tax", "39246.50"), ("investment-income", "86969.70"), ("total-tax", "161431.56")]);
}
