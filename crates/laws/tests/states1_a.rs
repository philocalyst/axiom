//! What the California system makes of the differences between federal and California law that the book can know: the
//! Schedule CA subtractions and the addition, the itemized deductions with their limitation, the alternative minimum
//! tax of Schedule P (540) and the nonrefundable renter's credit, each worked by hand from the figures `us/ca` cites
//! (the Franchise Tax Board's 2024 and 2025 forms and booklets and its indexing memorandum for 2026).
//!
//! The tallies of the other systems that California reads are the real ones of `us`, counted from real flows: Treasury
//! interest (`#treasury-interest`), Social Security (paid by `social-security-administration`, of which the worksheet of
//! IRC section 86 makes a part income), a refund of California tax (money from `ftb`, income only as far as the year
//! before gave a benefit, so those books itemize the year before), the HSA (a deposit into an account `hsa : hsa`, a
//! deduction of the federal return that California adds back), medical care (`#medical`, of which only the part over
//! 7.5% of federal AGI is a tally), property tax (`#property-tax`), mortgage interest (`#interest of` the home) and gifts
//! (`#charity`, limited by the federal return to 60% of AGI and, from 2026, less 0.5% of it). The federal AGI of each
//! return is worked first, then California's.

use axiom_testkit::*;

/// A Californian who files as `filing`, paid `earned` on February 1 of `year`, with the rest of the amounts of
/// `Items` booked on the days after.
struct Items {
    social_security: u32,
    treasury: u32,
    refund: u32,
    hsa: u32,
    medical: u32,
    property_tax: u32,
    interest: u32,
    gifts: u32,
}

const NOTHING: Items = Items { social_security: 0, treasury: 0, refund: 0, hsa: 0, medical: 0, property_tax: 0, interest: 0, gifts: 0 };

fn californian(year: i32, filing: &str, wages: u32, items: &Items, rent_months: u32) -> axiom_model::Book {
    let rents: Vec<(u32, u32)> = (1..=rent_months).map(|month| (month, 5)).collect();
    renting(year, filing, wages, items, &rents)
}

/// The same, with one rent of 1,500 paid on each (month, day) of `rents`.
fn renting(year: i32, filing: &str, wages: u32, items: &Items, rents: &[(u32, u32)]) -> axiom_model::Book {
    // A joint return has the family limit of an HSA.
    let coverage = if filing == "joint" { "family" } else { "self-only" };
    let root = format!(
        "base USD\nuse std\nuse us\nuse us/ca\n\nentity me : person\n  born 1988-04-12\n  filing {filing}\n  lives us/ca\n  checking : deposit\n  hsa : hsa\n    coverage {coverage}\n\n\
         asset house : home\nentity acme : employer\nentity bank-x : bank\nentity clinic : org\nentity county : government\n\
         entity charity-x : org\nentity landlord-a : landlord\nentity lender : lender\n"
    );
    let mut journal = String::new();
    if items.refund > 0 {
        // A refund is income only as far as the year before gave a benefit: that year itemized, with 100,000 of pay, 4,000
        // paid to the Franchise Tax Board and 30,000 of gifts (34,000 against a standard deduction of 14,600, 15,750 or
        // 29,200, 31,500 on a joint return).
        let before = year - 1;
        journal += &format!("{before}-02-01 checking <- acme 100_000 USD #wages\n{before}-03-01 ftb <- checking 4_000 USD\n{before}-03-02 charity-x <- checking 30_000 USD #charity\n");
    }
    journal += &format!("{year}-02-01 checking <- acme {wages} USD #wages\n");
    if items.social_security > 0 {
        journal += &format!("{year}-03-01 checking <- social-security-administration {} USD\n", items.social_security);
    }
    if items.treasury > 0 {
        journal += &format!("{year}-03-02 checking <- bank-x {} USD #treasury-interest\n", items.treasury);
    }
    if items.refund > 0 {
        journal += &format!("{year}-03-03 checking <- ftb {} USD\n", items.refund);
    }
    let spent = [(items.hsa, "hsa", ""), (items.medical, "clinic", " #medical"), (items.property_tax, "county", " #property-tax"), (items.interest, "lender", " #interest of house"), (items.gifts, "charity-x", " #charity")];
    for (day, (amount, to, purpose)) in spent.iter().enumerate() {
        if *amount > 0 {
            journal += &format!("{year}-04-{:02} {to} <- checking {amount} USD{purpose}\n", day + 1);
        }
    }
    for (month, day) in rents {
        journal += &format!("{year}-{month:02}-{day:02} landlord-a <- checking 1_500 USD #rent\n");
    }
    inline(&[("book.ax", &root), ("journal.ax", &journal)])
}

/// The tallies of the year's return in the order asked.
#[track_caller]
fn tallies(book: &axiom_model::Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-04-16", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// (year, filing, [wages, social security, treasury interest, state refund, hsa, medical, property tax, mortgage interest,
/// gifts], California AGI, itemized deductions, taxable income, tax on the schedule, alternative minimum tax)
type Return = (i32, &'static str, [u32; 9], &'static str, &'static str, &'static str, &'static str, &'static str);

const RETURNS: &[Return] = &[
    // Schedule CA, 2024 single. Total income is 60,000 + 2,000 = 62,000. The benefits (10,000) are taxed by the worksheet of
    // section 86: 62,000 + half the benefits (5,000) - the HSA deduction (1,000) = 66,000, over the base of 25,000 by 41,000;
    // the 50% tier is 50% of 9,000 = 4,500 (less than half the benefits, 5,000) and 85% of the 32,000 above it is 27,200:
    // 31,700, but never more than 85% of the benefits, 8,500. Federal AGI = 62,000 + 8,500 - 1,000 = 69,500. California's is
    // that less the subtractions (8,500 of taxable benefits + 2,000 of Treasury interest; there is no refund in 2024, the
    // year before it having no federal figures) plus the HSA deduction: 69,500 - 10,500 + 1,000 = 60,000. The standard
    // deduction is taken (nothing was itemized): 2024 5,540, 2025 5,706, 2026 5,900. Taxable 60,000 - 5,540 = 54,460, in
    // the Tax Table's step whose middle is 54,500 (round-up(54,460 - 50, 100)). The schedule X there: 1% of 10,756 = 107.56,
    // 2% of (25,499 - 10,756) = 294.86, 4% of (40,245 - 25,499) = 589.84, 6% of (54,500 - 40,245) = 855.30: 1,847.56, 1,848.
    (2024, "single", [60000, 10000, 2000, 0, 1000, 0, 0, 0, 0], "60000.00", "none", "54460.00", "1848.00", "none"),
    // 2025 single, with a refund of 500 (income: the year before itemized, 34,000 against 15,750, and paid 4,000 of tax, far
    // under the cap). Total income 62,500; worksheet 62,500 + 5,000 - 1,000 = 66,500: the cap again, 8,500. Federal AGI =
    // 62,500 + 8,500 - 1,000 = 70,000; California 70,000 - (8,500 + 2,000 + 500) + 1,000 = 60,000; taxable 60,000 - 5,706 =
    // 54,294, the step of 54,300. 110.79 + 2% of 15,185 (303.70) + 4% of 15,188 (607.52) + 6% of (54,300 - 41,452) 12,848
    // (770.88) = 1,792.89, 1,793.
    (2025, "single", [60000, 10000, 2000, 500, 1000, 0, 0, 0, 0], "60000.00", "none", "54294.00", "1793.00", "none"),
    // 2026 single: the same federal and California income; taxable 60,000 - 5,900 = 54,100, the step of 54,100. 114.56 + 2% of
    // 15,701 (314.02) + 4% of 15,704 (628.16) + 6% of (54,100 - 42,861) 11,239 (674.34) = 1,731.08, 1,731.
    (2026, "single", [60000, 10000, 2000, 500, 1000, 0, 0, 0, 0], "60000.00", "none", "54100.00", "1731.00", "none"),
    // 2025 joint: total income 150,000 + 4,000 + 1,200 = 155,200; worksheet 155,200 + 15,000 - 5,000 = 165,200, over 32,000 by
    // far: 85% of the benefits, 25,500. Federal AGI = 155,200 + 25,500 - 5,000 = 175,700; California 175,700 - (25,500 + 4,000
    // + 1,200) + 5,000 = 150,000; less 11,412 = 138,588 (over 100,000: no table). Schedule Y 2025: 1% of 22,158 (221.58) + 2% of
    // 30,370 (607.40) + 4% of 30,376 (1,215.04) + 6% of 32,180 (1,930.80) + 8% of (138,588 - 115,084) 23,504 (1,880.32) =
    // 5,855.14, 5,855.
    (2025, "joint", [150000, 30000, 4000, 1200, 5000, 0, 0, 0, 0], "150000.00", "none", "138588.00", "5855.00", "none"),
    // Itemizing under the threshold. 2024 single, AGI 100,000: medical 12,000 - 7.5% of 100,000 (7,500) = 4,500; property
    // tax 8,000; interest 15,000; gifts 5,000 (under 60% of AGI, and 50%): 32,500, more than 5,540; taxable 67,500, the step of
    // 67,500: 107.56 + 294.86 + 589.84 + 6% of (55,866 - 40,245) 15,621 (937.26) + 8% of (67,500 - 55,866) 11,634 (930.72) =
    // 2,860.24, 2,860.
    (2024, "single", [100000, 0, 0, 0, 0, 12000, 8000, 15000, 5000], "100000.00", "32500.00", "67500.00", "2860.00", "none"),
    // 2025 joint, AGI 200,000: medical 20,000 - 15,000 = 5,000; 12,000 + 18,000 + 9,000: 44,000; taxable 156,000. Schedule Y
    // 2025: 221.58 + 607.40 + 1,215.04 + 1,930.80 + 8% of (145,448 - 115,084) 30,364 (2,429.12) + 9.3% of (156,000 - 145,448)
    // 10,552 (981.34) = 7,385.28, 7,385.
    (2025, "joint", [200000, 0, 0, 0, 0, 20000, 12000, 18000, 9000], "200000.00", "44000.00", "156000.00", "7385.00", "none"),
    // 2026 head of household, AGI 90,000: medical 3,000 is under 6,750 (nothing); the gifts of 3,000 are cut by the federal
    // return, from 2026, by 0.5% of AGI (450) to 2,550; 6,000 + 4,000 + 2,550 = 12,550, more than 11,800; taxable 77,450, the
    // step of 77,400. Schedule Z 2026: 1% of 22,927 (229.27) + 2% of (54,316 - 22,927) 31,389 (627.78) + 4% of (70,018 -
    // 54,316) 15,702 (628.08) + 6% of (77,400 - 70,018) 7,382 (442.92) = 1,928.05, 1,928.
    (2026, "head-of-household", [90000, 0, 0, 0, 0, 3000, 6000, 4000, 3000], "90000.00", "12550.00", "77450.00", "1928.00", "none"),
    // The limitation. 2025 single, wages 300,000 and an HSA deposit of 100 (federal AGI 299,900, California's 300,000): the
    // limitation reads federal AGI, 47,697 over 252,203: 6% is 2,861.82, less than 80% of the 80,000 of property tax and gifts
    // (64,000), so 2,862. Medical 30,000 - 7.5% of 299,900 (22,492.50) = 7,507.50, the 7,508 of the line, is left out of the
    // cut: 7,508 + 80,000 - 2,862 = 84,646; taxable 300,000 - 84,646 = 215,354. Schedule X 2025: 110.79 + 303.70 + 607.52 + 6%
    // of 16,090 (965.40) + 8% of 15,182 (1,214.56) + 9.3% of (215,354 - 72,724) 142,630 (13,264.59) = 16,466.56, 16,467.
    (2025, "single", [300000, 0, 0, 0, 100, 30000, 60000, 0, 20000], "300000.00", "84646.00", "215354.00", "16467.00", "none"),
    // 2024 joint, AGI 600,000, 110,281 over 489,719: 6% is 6,616.86, 6,617. Medical 60,000 - 45,000 = 15,000; gifts of 350,000
    // (the federal return allows them, 60% of AGI is 360,000) are cut to 50% of AGI (300,000); 50,000 + 30,000 + 300,000 =
    // 380,000 and 80% of that is 304,000: 15,000 + 380,000 - 6,617 = 388,383; taxable 211,617. Schedule Y 2024: 215.12 +
    // 2% of 29,486 (589.72) + 4% of 29,492 (1,179.68) + 6% of 31,242 (1,874.52) + 8% of 29,480 (2,358.40) + 9.3% of
    // (211,617 - 141,212) 70,405 (6,547.67) = 12,765.11, 12,765.
    (2024, "joint", [600000, 0, 0, 0, 0, 60000, 50000, 30000, 350000], "600000.00", "388383.00", "211617.00", "12765.00", "none"),
    // 2026 head of household, AGI 500,000, 108,827 over 391,173: 6% is 6,529.62, 6,530; the gifts of 10,000 are cut by the
    // federal return to 10,000 - 0.5% of 500,000 (2,500) = 7,500; 40,000 + 25,000 + 7,500 = 72,500 and 80% is 58,000:
    // 72,500 - 6,530 = 65,970; taxable 434,030. Schedule Z 2026: 229.27 + 627.78 + 628.08 + 6% of (86,654 - 70,018) 16,636
    // (998.16) + 8% of (102,356 - 86,654) 15,702 (1,256.16) + 9.3% of (434,030 - 102,356) 331,674 (30,845.68) = 34,585.13,
    // 34,585.
    (2026, "head-of-household", [500000, 0, 0, 0, 0, 0, 40000, 25000, 10000], "500000.00", "65970.00", "434030.00", "34585.00", "none"),
    // 2025 separate, AGI 400,000, 147,797 over 252,203: 8,867.82, 8,868; 65,000 - 8,868 = 56,132; taxable 343,868. Schedule X
    // 2025: 110.79 + 303.70 + 607.52 + 965.40 + 1,214.56 + 9.3% of (343,868 - 72,724) 271,144 (25,216.39) =
    // 28,418.36, 28,418.
    (2025, "separate", [400000, 0, 0, 0, 0, 0, 50000, 10000, 5000], "400000.00", "56132.00", "343868.00", "28418.00", "none"),
    // The standard deduction is the larger: 1,000 + 1,500 + 800 = 3,300 (medical 2,000 is under 7,500) and 5,706 is more.
    // Taxable 94,294, the step of 94,300: 110.79 + 303.70 + 607.52 + 965.40 + 1,214.56 + 9.3% of (94,300 - 72,724) 21,576
    // (2,006.57) = 5,208.54, 5,209.
    (2025, "single", [100000, 0, 0, 0, 0, 2000, 1000, 1500, 800], "100000.00", "3300.00", "94294.00", "5209.00", "none"),
    // The alternative minimum tax. 2025 single, AGI 400,000 and property tax of 300,000 (California never capped it):
    // the cut is 6% of 147,797 = 8,867.82, 8,868; itemized 291,132; taxable 108,868; tax 110.79 + 303.70 + 607.52 + 965.40 +
    // 1,214.56 + 9.3% of (108,868 - 72,724) 36,144 (3,361.39) = 6,563.36, 6,563. AMTI = 108,868 + 300,000 + 8,868 = 417,736 (no
    // medical expenses); the exemption 92,749 - 25% of (417,736 - 347,808) 69,928 = 92,749 - 17,482 = 75,267; the tentative
    // tax 7% of (417,736 - 75,267) 342,469 = 23,972.83, 23,973; AMT 23,973 - 6,563 = 17,410.
    (2025, "single", [400000, 0, 0, 0, 0, 0, 300000, 0, 0], "400000.00", "291132.00", "108868.00", "6563.00", "17410.00"),
    // 2024: the cut 6% of 155,143 = 9,308.58, 9,309; itemized 290,691; AMTI 109,309 + 300,000 + 9,309 = 418,618; exemption 90,048
    // - 25% of (418,618 - 337,678) 80,940 = 90,048 - 20,235 = 69,813; tentative tax 7% of 348,805 = 24,416.35, 24,416; less 6,708.
    (2024, "single", [400000, 0, 0, 0, 0, 0, 300000, 0, 0], "400000.00", "290691.00", "109309.00", "6708.00", "17708.00"),
    // 2026: the cut 6% of 139,222 = 8,353.32, 8,353; AMTI 108,353 + 300,000 + 8,353 = 416,706; exemption 95,902 - 25% of
    // (416,706 - 359,633) 57,073 = 95,902 - 14,268.25 = 81,633.75, 81,634; tentative tax 7% of 335,072 = 23,455.04, 23,455;
    // less 6,394.
    (2026, "single", [400000, 0, 0, 0, 0, 0, 300000, 0, 0], "400000.00", "291647.00", "108353.00", "6394.00", "17061.00"),
    // Joint 2025, AGI 800,000 and property tax of 500,000: the cut 6% of 295,589 = 17,735.34, 17,735; AMTI 317,735 + 500,000 +
    // 17,735 = 835,470; exemption 123,667 - 25% of (835,470 - 463,745) 371,725 = 123,667 - 92,931.25 = 30,735.75, 30,736;
    // tentative 7% of (835,470 - 30,736) 804,734 = 56,331.38, 56,331; less 22,427.
    (2025, "joint", [800000, 0, 0, 0, 0, 0, 500000, 0, 0], "800000.00", "482265.00", "317735.00", "22427.00", "33904.00"),
    // Separate 2024, AGI 600,000: the cut 21,308.58, 21,309; AMTI before the separate return's rule 321,309 + 300,000 + 21,309 =
    // 642,618 is over 225,115 + 4 * 60,029 = 465,231 by 177,387, a fourth of which (44,346.75) is added: 686,964.75; the exemption
    // is gone; the tentative tax is 7% of it, 48,087.53, 48,088, less 26,424.
    (2024, "separate", [600000, 0, 0, 0, 0, 0, 300000, 0, 0], "600000.00", "278691.00", "321309.00", "26424.00", "21664.00"),
    // Head of household 2026: the cut 6% of 108,827 = 6,529.62, 6,530; AMTI 156,530 + 350,000 + 6,530 = 513,060; exemption
    // 95,902 - 25% of (513,060 - 359,633) 153,427 = 95,902 - 38,356.75 = 57,545.25, 57,545; tentative tax 7% of (513,060 -
    // 57,545) 455,515 = 31,886.05, 31,886, less 8,778.
    (2026, "head-of-household", [500000, 0, 0, 0, 0, 0, 350000, 0, 0], "500000.00", "343470.00", "156530.00", "8778.00", "23108.00"),
    // The medical add-back (Schedule P, line 2) is the least of the medical deduction (135,000) and 2.5% of AGI (5,000),
    // and the AMT is nothing: AMTI 35,000 + 30,000 + 5,000 = 70,000 is under the exemption. Taxable 35,000, the step of 35,000:
    // 110.79 + 303.70 + 4% of (35,000 - 26,264) 8,736 (349.44) = 763.93, 764.
    (2025, "single", [200000, 0, 0, 0, 0, 150000, 30000, 0, 0], "200000.00", "165000.00", "35000.00", "764.00", "none"),
];

#[test]
fn californias_subtractions_itemized_deductions_and_minimum_tax_are_what_the_forms_make() {
    for &(year, filing, [wages, social_security, treasury, refund, hsa, medical, property_tax, interest, gifts], income, itemized, taxable, tax, minimum) in RETURNS {
        let items = Items { social_security, treasury, refund, hsa, medical, property_tax, interest, gifts };
        let book = californian(year, filing, wages, &items, 0);
        let who = format!("ca {year} {filing} on {wages} with {:?}", (social_security, treasury, refund, hsa, medical, property_tax, interest, gifts));
        let names = ["ca-adjusted-gross-income", "ca-itemized-deductions", "ca-taxable-income", "ca-income-tax", "ca-alternative-minimum-tax"];
        assert_eq!(tallies(&book, year, &names), [income, itemized, taxable, tax, minimum], "{who}");
    }
}

#[test]
fn each_subtraction_and_the_addition_has_a_tally_of_its_own() {
    let items = Items { social_security: 10000, treasury: 2000, refund: 500, hsa: 1000, ..NOTHING };
    let book = californian(2025, "single", 60000, &items, 0);
    // Federal AGI is 62,500 + 8,500 (the taxable benefits, see the first rows) - 1,000 = 70,000; the three subtractions
    // are 8,500, 2,000 and 500, the addition 1,000.
    let names = ["agi", "ca-social-security-subtraction", "ca-treasury-subtraction", "ca-refund-subtraction", "ca-subtractions", "ca-hsa-addition", "ca-additions"];
    assert_eq!(tallies(&book, 2025, &names), ["70000.00", "8500.00", "2000.00", "500.00", "11000.00", "1000.00", "1000.00"]);
}

#[test]
fn california_allows_no_state_income_or_sales_tax_and_no_cap_on_property_tax() {
    // Federal AGI 100,000. The state income tax and sales tax of 9,000 (paid to the Franchise Tax Board) and 3,000 (the 8%
    // inside 40,500 spent at a store: 40,500 - 40,500 / 1.08) are not read; the property tax of 12,000 is deducted whole
    // (the federal cap of 10,000 for 2024 does not apply to it): 12,000 + 4,000 (interest) = 16,000, more than 5,540. The
    // same with 4,000 of medical expense, under 7,500.
    let root = "base USD\nuse std\nuse us\nuse us/ca\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/ca\n  checking : deposit\nasset house : home\nentity acme : employer\nentity county : government\nentity clinic : org\nentity lender : lender\nkind local : store\n  sales-tax 8%\nentity shop : local\n";
    let journal = "2024-02-01 checking <- acme 100_000 USD #wages\n2024-04-01 county <- checking 12_000 USD #property-tax\n2024-04-02 ftb <- checking 9_000 USD\n2024-04-03 shop <- checking 40_500 USD #household\n2024-04-04 lender <- checking 4_000 USD #interest of house\n2024-04-05 clinic <- checking 4_000 USD #medical\n";
    let book = inline(&[("book.ax", root), ("journal.ax", journal)]);
    assert_eq!(tallies(&book, 2024, &["ca-itemized-deductions", "ca-taxable-income"]), ["16000.00", "84000.00"]);
}

#[test]
fn the_renters_credit_needs_six_months_of_rent_and_income_under_the_limit_and_cannot_take_the_tax_below_nothing() {
    // (year, filing, wages, months of rent, credit, tax after the exemption credit and the renter's credit)
    let cases: [(i32, &str, u32, u32, &str, &str); 7] = [
        // 2025 single on 40,000: taxable 34,294, the step of 34,300; 110.79 + 303.70 + 4% of 8,036 (321.44) = 735.93, 736; less the
        // exemption credit of 153 is 583; the credit of 60 leaves 523.
        (2025, "single", 40000, 6, "60.00", "523.00"),
        // Five months is not half the year.
        (2025, "single", 40000, 5, "none", "583.00"),
        // 60,000 is over the limit of 53,994: taxable 54,294, tax 1,793 (the step of 54,300: 1,792.89), less 153.
        (2025, "single", 60000, 6, "none", "1640.00"),
        // 2024 joint on 100,000 (the limit is 104,842): taxable 88,920, the step of 88,900; schedule Y: 215.12 + 589.72 +
        // 1,179.68 + 6% of (88,900 - 80,490) 8,410 (504.60) = 2,489.12, 2,489; less 298 is 2,191, less 120.
        (2024, "joint", 100000, 6, "120.00", "2071.00"),
        // 2026 head of household on 111,000 (111,660) and on 112,000: taxable 99,200 (the step of 99,200: 3,486.97, 3,487) and
        // 100,200 (3,566.97, 3,567; over 100,000 there is no table), less 158; the credit is 120.
        (2026, "head-of-household", 111000, 6, "120.00", "3209.00"),
        (2026, "head-of-household", 112000, 6, "none", "3409.00"),
        // 12,000 is taxable 6,294 and 63 of tax (the step of 6,300), which the exemption credit of 153 wipes out: nothing is
        // left for the renter's credit of 60 to take.
        (2025, "single", 12000, 6, "60.00", "none"),
    ];
    for (year, filing, wages, months, credit, total) in cases {
        let book = californian(year, filing, wages, &NOTHING, months);
        assert_eq!(tallies(&book, year, &["ca-renters-credit", "ca-total-tax"]), [credit, total], "{year} {filing} on {wages} with {months} months of rent");
    }
}

#[test]
fn rent_is_counted_by_the_months_it_was_paid_in_and_two_payments_in_one_month_are_one_month() {
    // Seven payments in five months (two in each of January and February) are five months: no credit. A sixth month
    // makes the credit (60, single, on 40,000 of pay): a payment on the last day of December is the rent of December.
    let five = [(1, 5), (1, 20), (2, 5), (2, 20), (3, 5), (4, 5), (5, 5)];
    let book = renting(2025, "single", 40000, &NOTHING, &five);
    assert_eq!(tallies(&book, 2025, &["ca-renters-credit", "ca-total-tax"]), ["none", "583.00"]);
    let book = renting(2025, "single", 40000, &NOTHING, &[(1, 5), (1, 20), (2, 5), (2, 20), (3, 5), (4, 5), (5, 5), (12, 31)]);
    assert_eq!(tallies(&book, 2025, &["ca-renters-credit", "ca-total-tax"]), ["60.00", "523.00"]);
}

#[test]
fn the_alternative_minimum_tax_is_added_to_the_total_after_the_credits() {
    // 2025 single, AGI 400,000, property tax 300,000: no exemption credit at that income (6 USD for each of 60 steps is
    // more than 153); the tax 6,563 and the AMT 17,410 make 23,973 (the tentative minimum tax, 7% of 342,469).
    let book = californian(2025, "single", 400000, &Items { property_tax: 300000, ..NOTHING }, 0);
    assert_eq!(tallies(&book, 2025, &["ca-total-tax", "ca-tentative-minimum-tax"]), ["23973.00", "23973.00"]);
}

#[test]
fn the_exemption_of_the_minimum_tax_is_the_status_figure_and_falls_to_nothing_four_exemptions_above_its_start() {
    // AMTI is AGI on the standard deduction (the deduction is added back): the exemption at 400,000 of a single filer
    // in 2025 is 92,749 - 25% of 52,192 = 79,701; at 750,000 it is gone (718,804).
    let book = californian(2025, "single", 400000, &NOTHING, 0);
    assert_eq!(tallies(&book, 2025, &["ca-amt-income", "ca-amt-exemption"]), ["400000.00", "79701.00"]);
    let book = californian(2025, "single", 750000, &NOTHING, 0);
    assert_eq!(tallies(&book, 2025, &["ca-amt-income", "ca-amt-exemption", "ca-alternative-minimum-tax"]), ["750000.00", "none", "none"]);
}
