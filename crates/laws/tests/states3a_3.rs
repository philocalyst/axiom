//! The credits of Missouri, Kansas, Nebraska and Iowa that follow the federal return: the earned income credits, the
//! credits for children and dependents, the credits for child and dependent care, the choice to itemize that the state
//! takes from the federal return, and the property tax credits and refunds that the states read from charts, each worked by
//! hand from the figures its system cites, through the federal laws (`us`), at more than one income and family.


use axiom_model::Book;
use axiom_testkit::*;

/// One resident of `system`, `filing`, born `born`, with `props` (more lines under her) and `kids` dependents she claims
/// (born 2015-05-05), and the `journal`, in a book that opens on 2024-01-01 with 100,000 USD in checking.
fn lone(system: &str, born: &str, filing: &str, props: &str, kids: u32, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity me : person\n  born {born}\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n\
         entity acme : employer\nentity bank-x : bank\nentity clinic : org\nentity county : government\nentity daycare : org\nentity flat : landlord\n\n\
         opening 2024-01-01\n  checking 100_000 USD\n\n"
    );
    inline(&[("book.ax", &format!("{}{journal}", with_kids(head, "me", kids)))])
}

/// A household of two filing jointly, born `first` and `second`, with `kids` dependents of the household (born 2015-05-05).
fn pair(system: &str, first: &str, second: &str, kids: u32, journal: &str) -> Book {
    let head = format!(
        "base USD\nuse std\nuse us\nuse {system}\n\nentity family : household\n  filing joint\n  lives {system}\nentity me : person\n  born {first}\n  member family\n\
         entity jordan : person\n  born {second}\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n\
         entity acme : employer\nentity bank-x : bank\nentity clinic : org\nentity county : government\nentity daycare : org\nentity flat : landlord\n\n"
    );
    inline(&[("book.ax", &format!("{}{journal}", with_kids(head, "family", kids)))])
}

/// The tallies of the year's return, as text, in the order asked.
#[track_caller]
fn ask(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// What is owed on the return named, or refunded if negative.
#[track_caller]
fn owing(book: &Book, year: i32, name: &str) -> String {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    outcome.owing(year, name).map_or("none".to_owned(), |q| q.display(book.units[book.base.0 as usize].scale).to_string())
}

// ─── Missouri ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Pay of `wages` in `year` to the person, and `paid` to the Missouri Department of Revenue the day after.
fn mo_pay(year: i32, wages: &str, paid: &str) -> String {
    format!("{year}-02-01 checking <- acme {wages} USD #wages\n{year}-02-02 mo-dor <- checking {paid} USD\n")
}

#[test]
fn missouri_working_family_credit_is_a_fifth_of_the_federal_credit_and_no_more_than_the_tax() {
    // 2025 single with one child, pay 30,000: federal credit 3,261 (one child: 34% of 12,730 is 4,328.20, 4,328, less
    // 15.98% of 30,025 - 23,350 = 6,675, 1,066.67). The child tax credit takes all the federal tax, so Missouri has no federal
    // tax deduction: taxable 30,000 - 15,750 = 14,250; the 2025 table gives 0 to 1,313, 26.26, 32.82 (32.825, half even),
    // 39.39, 45.96 (45.955), 52.52, 59.08 (59.085) up to 9,191 (256.03) and 4.7% of 5,059 (237.77): 493.80, 494. A fifth of
    // 3,261 is 652.20, more than the tax: the credit is the tax, 494, and 300 paid is 300 back.
    let book = lone("us/mo", "1988-04-12", "single", "", 1, &mo_pay(2025, "30_000", "300"));
    assert_eq!(ask(&book, 2025, &["earned-income-credit", "mo-income-tax", "mo-working-family-credit"]), ["3261.00", "494.00", "494.00"]);
    assert_eq!(owing(&book, 2025, "mo-income-tax"), "-300.00");
    // Three children, pay 40,000: 45% of 17,880 is 8,046 less 21.06% of 40,025 - 23,350 = 16,675 (3,511.76): 4,534. A fifth
    // is 906.80. Taxable 40,000 - 15,750 = 24,250: 256.03 + 4.7% of 15,059 (707.77) = 963.80, 964; the credit is under it, so
    // 964 - 1,000 paid - 906.80 = -942.80.
    let book = lone("us/mo", "1988-04-12", "single", "", 3, &mo_pay(2025, "40_000", "1_000"));
    assert_eq!(ask(&book, 2025, &["earned-income-credit", "mo-income-tax", "mo-working-family-credit"]), ["4534.00", "964.00", "906.80"]);
    assert_eq!(owing(&book, 2025, "mo-income-tax"), "-942.80");
    // 2024, a joint return with two children and 45,000: 40% of 17,400 is 6,960 less 21.06% of 45,025 - 29,640 = 15,385
    // (3,240.08): 3,720; a fifth is 744. Taxable 45,000 - 29,200 = 15,800 on the 2024 table (25.46, 31.82, 38.19, 44.56, 50.92,
    // 57.28 up to 8,911 and 4.8% of 6,889, 330.67): 578.90, 579, under the credit's 744: the credit is 579.
    let book = pair("us/mo", "1988-02-10", "1987-06-21", 2, "2024-03-01 joint-checking <- acme 45_000 USD #wages\n");
    assert_eq!(ask(&book, 2024, &["earned-income-credit", "mo-income-tax", "mo-working-family-credit"]), ["3720.00", "579.00", "579.00"]);
}

#[test]
fn missouri_working_family_credit_stops_at_the_investment_income_of_the_form() {
    // 2025, one child, pay 30,000 and interest of 4,400, the limit of the form (line 3), not over it: the federal credit is
    // the smaller of the one at the pay (3,261) and at the adjusted gross income, 34,400 (4,328 less 15.98% of 34,425 -
    // 23,350 = 11,075, 1,769.69: 2,558); a fifth is 511.60. Taxable 34,400 - 15,750 = 18,650: 256.03 + 4.7% of 9,459 (444.57) =
    // 700.60, 701, over it. One dollar more of interest is over the limit: none.
    let at = |interest: &str| lone("us/mo", "1988-04-12", "single", "", 1, &format!("2025-02-01 checking <- acme 30_000 USD #wages\n2025-03-01 checking <- bank-x {interest} USD #interest\n"));
    assert_eq!(ask(&at("4_400"), 2025, &["earned-income-credit", "mo-income-tax", "mo-working-family-credit"]), ["2558.00", "701.00", "511.60"]);
    assert_eq!(ask(&at("4_401"), 2025, &["mo-working-family-credit"]), ["none"]);
    // 2024's limit is 4,300.
    let at = |interest: &str| lone("us/mo", "1988-04-12", "single", "", 1, &format!("2024-02-01 checking <- acme 30_000 USD #wages\n2024-03-01 checking <- bank-x {interest} USD #interest\n"));
    assert!(ask(&at("4_300"), 2024, &["mo-working-family-credit"])[0] != "none");
    assert_eq!(ask(&at("4_301"), 2024, &["mo-working-family-credit"]), ["none"]);
    // A separate return has none.
    let book = lone("us/mo", "1988-04-12", "separate", "", 1, "2025-02-01 checking <- acme 30_000 USD #wages\n");
    assert_eq!(ask(&book, 2025, &["mo-working-family-credit"]), ["none"]);
}

#[test]
fn missouri_working_family_credit_of_2026_follows_the_figures_of_2025_until_the_form_is_published() {
    // 2026, one child, pay 30,000: the federal credit is 34% of 13,020 (4,426.80, 4,427) less 15.98% of 30,025 - 23,890 =
    // 6,135 (980.37): 3,447. The share and the investment income limit are 2025's (20%, 4,400): 689.40. Taxable 30,000 -
    // 16,100 = 13,900; the 2026 table is 262.86 to 9,436 (the slices of 1,348 at 2%, 2.5%, 3%, 3.5%, 4% and 4.5%) and 4.7% of
    // 4,464 (209.81): 472.67, 473; the credit is the tax.
    let book = lone("us/mo", "1988-04-12", "single", "", 1, &mo_pay(2026, "30_000", "0"));
    assert_eq!(ask(&book, 2026, &["earned-income-credit", "mo-income-tax", "mo-working-family-credit"]), ["3447.00", "473.00", "473.00"]);
}

#[test]
fn missouri_property_tax_credit_reads_the_chart_for_a_filer_65_or_older() {
    // 2025, born 1950, pay 18,000: the net income is 18,000, the 13th row over 14,300 (17,901 to 18,200, middle 18,050); the
    // property tax of 1,000 is in the column 976 to 1,000 (middle 987.50): 987.50 less 13/16 of a percent (0.8125%) of
    // 18,050 (146.66) is 840.84, 841, the cell of the printed chart (row 17,901 to 18,200, column 976 to 1,000). The pay is
    // under the deduction (15,750 + 2,000), so the 841 is all refunded.
    let paid = "2025-02-01 checking <- acme 18_000 USD #wages\n2025-03-02 county <- checking 1_000 USD #property-tax\n";
    let book = lone("us/mo", "1950-06-15", "single", "", 0, paid);
    assert_eq!(ask(&book, 2025, &["mo-property-tax-credit"]), ["841.00"]);
    assert_eq!(owing(&book, 2025, "mo-income-tax"), "-841.00");
    // The Social Security benefits that are not taxed are household income: pay 8,000 and benefits 10,000 (the worksheet of
    // section 86 taxes none of it) are 18,000 again.
    let benefits = "2025-02-01 checking <- acme 8_000 USD #wages\n2025-04-01 checking <- social-security-administration 10_000 USD\n2025-03-02 county <- checking 1_000 USD #property-tax\n";
    let book = lone("us/mo", "1950-06-15", "single", "", 0, benefits);
    assert_eq!(ask(&book, 2025, &["taxable-social-security", "mo-property-tax-credit"]), ["none", "841.00"]);
    // 2024 uses the same chart: pay 18,000 and a property tax of 600 (column 576 to 600, middle 587.50): 587.50 - 146.66 =
    // 440.84, 441.
    let book = lone("us/mo", "1950-06-15", "single", "", 0, "2024-02-01 checking <- acme 18_000 USD #wages\n2024-03-02 county <- checking 600 USD #property-tax\n");
    assert_eq!(ask(&book, 2024, &["mo-property-tax-credit"]), ["441.00"]);
    // Under 65 and not disabled: none; disabled: the same credit.
    let book = lone("us/mo", "1965-06-15", "single", "", 0, paid);
    assert_eq!(ask(&book, 2025, &["mo-property-tax-credit"]), ["none"]);
    let book = lone("us/mo", "1965-06-15", "single", "  disabled true\n", 0, paid);
    assert_eq!(ask(&book, 2025, &["mo-property-tax-credit"]), ["841.00"]);
}

#[test]
fn missouri_property_tax_credit_of_a_couple_and_of_a_renter() {
    // A couple, born 1950 and 1952, pay 30,000, a property tax of 1,100: 4,000 comes off for the home they own, 26,000, in
    // the 39th row over 14,300 (25,701 to 26,000, middle 25,850); 1,087.50 less 39/16 of a percent (2.4375%) of 25,850
    // (630.09) is 457.41, 457: the cell of the chart. Their deduction (31,500 + 2 x 1,600) is over the pay, so it is all a
    // refund.
    let book = pair("us/mo", "1950-06-15", "1952-03-02", 0, "2025-02-01 joint-checking <- acme 30_000 USD #wages\n2025-03-02 county <- joint-checking 1_100 USD #property-tax\n");
    assert_eq!(ask(&book, 2025, &["mo-property-tax-credit"]), ["457.00"]);
    // A renter, born 1950, pay 20,000, rent of 800 a month: a fifth of 9,600 is 1,920, up to 750 (the column 726 to 750,
    // middle 737.50); 20,000 is in the 19th row (19,901 to 20,200, middle 19,850): 19/16 of a percent (1.1875%) of 19,850
    // is 235.72; 737.50 - 235.72 = 501.78, 502.
    let rent: String = (1..=12).map(|m| format!("2025-{m:02}-05 flat <- checking 800 USD #rent\n")).collect();
    let book = lone("us/mo", "1950-06-15", "single", "", 0, &format!("2025-01-01 checking <- acme 20_000 USD #wages\n{rent}"));
    assert_eq!(ask(&book, 2025, &["mo-rent-paid", "mo-property-tax-credit"]), ["9600.00", "502.00"]);
    // At or under 14,300 the percentage is nothing: pay 12,000, the credit is the middle of the column, 738 (737.50).
    let book = lone("us/mo", "1950-06-15", "single", "", 0, &format!("2025-01-01 checking <- acme 12_000 USD #wages\n{rent}"));
    assert_eq!(ask(&book, 2025, &["mo-property-tax-credit"]), ["738.00"]);
}

#[test]
fn missouri_property_tax_credit_ends_at_the_income_limits() {
    // A renter's limit is 27,200 and an owner's 30,000 (Form MO-PTS, line 10). A renter with 27,200: the 43rd row (26,901 to
    // 27,200, middle 27,050), 43/16 of a percent (2.6875%) is 726.97 against 737.50: 10.53, 11. With 27,201: none.
    let rent: String = (1..=12).map(|m| format!("2025-{m:02}-05 flat <- checking 800 USD #rent\n")).collect();
    let renter = |pay: &str| lone("us/mo", "1950-06-15", "single", "", 0, &format!("2025-01-01 checking <- acme {pay} USD #wages\n{rent}"));
    assert_eq!(ask(&renter("27_200"), 2025, &["mo-property-tax-credit"]), ["11.00"]);
    assert_eq!(ask(&renter("27_201"), 2025, &["mo-property-tax-credit"]), ["none"]);
    // An owner with 30,000: the 53rd row is cut at 30,000 (29,901 to 30,000, middle 29,950), 3.3125% of 29,950 is 992.14, over
    // the tax at the middle of any column (1,087.50 at most is more, but 300 is 287.50): none. At 20,000 (the 19th row,
    // 235.72) a tax of 300 gives 287.50 - 235.72 = 51.78, 52. With 30,001 the owner is over the limit.
    let owner = |pay: &str| lone("us/mo", "1950-06-15", "single", "", 0, &format!("2025-01-01 checking <- acme {pay} USD #wages\n2025-03-02 county <- checking 300 USD #property-tax\n"));
    assert_eq!(ask(&owner("29_950"), 2025, &["mo-property-tax-credit"]), ["none"]);
    assert_eq!(ask(&owner("20_000"), 2025, &["mo-property-tax-credit"]), ["52.00"]);
    assert_eq!(ask(&owner("30_001"), 2025, &["mo-property-tax-credit"]), ["none"]);
    // 2026 has another formula (RSMo 135.030.3) and no chart yet: the credit is not figured.
    let book = lone("us/mo", "1950-06-15", "single", "", 0, "2026-02-01 checking <- acme 18_000 USD #wages\n2026-03-02 county <- checking 1_000 USD #property-tax\n");
    assert_eq!(ask(&book, 2026, &["mo-property-tax-credit"]), ["none"]);
}

#[test]
fn missouri_itemizes_only_when_the_federal_return_did() {
    // 2025, pay 100,000, gifts 30,000 and a state income tax of 4,000 paid: the federal return itemizes 34,000 (over 15,750);
    // Missouri takes off the income tax: 30,000, over its standard deduction.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-01 mo-dor <- checking 4_000 USD\n2025-03-02 clinic <- checking 30_000 USD #charity\n";
    let book = lone("us/mo", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["itemizes", "mo-itemized", "mo-deduction"]), ["1", "30000.00", "30000.00"]);
    // The federal return itemized 16,000 (gifts 12,000 and the tax 4,000, over 15,750), but Missouri's are 12,000: the
    // standard deduction is the larger, and Missouri takes it.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-01 mo-dor <- checking 4_000 USD\n2025-03-02 clinic <- checking 12_000 USD #charity\n";
    let book = lone("us/mo", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["itemizes", "mo-itemized", "mo-deduction"]), ["1", "12000.00", "15750.00"]);
    // The federal return took the standard deduction (gifts 5,000 and the tax 4,000 are 9,000): Missouri may not itemize.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-01 mo-dor <- checking 4_000 USD\n2025-03-02 clinic <- checking 5_000 USD #charity\n";
    let book = lone("us/mo", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["itemizes", "mo-deduction"]), ["none", "15750.00"]);
}

#[test]
fn missouri_net_state_income_taxes_follow_the_cap_on_state_and_local_taxes() {
    // 2024, pay 100,000, state income tax 8,000, property tax 4,000, gifts 20,000: the federal return deducts the taxes up to
    // 10,000 (12,000 in all, line 5d), so itemizes 30,000. Missouri's worksheet: the income taxes are 8,000 / 12,000 of the
    // taxes, times the 10,000 allowed: 6,666.67 comes off. 30,000 - 6,666.67 = 23,333.33.
    let journal = "2024-02-01 checking <- acme 100_000 USD #wages\n2024-03-01 mo-dor <- checking 8_000 USD\n2024-03-02 county <- checking 4_000 USD #property-tax\n2024-03-03 clinic <- checking 20_000 USD #charity\n";
    let book = lone("us/mo", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2024, &["itemized", "mo-itemized", "mo-deduction"]), ["30000.00", "23333.33", "23333.33"]);
    // 2025, the cap 40,000 (over 40,000 of taxes sends the filer to the worksheet): pay 300,000, income tax 30,000,
    // property tax 20,000, gifts 10,000: itemized 40,000 + 10,000; the income taxes are 60% of the taxes, so 60% of 40,000 =
    // 24,000 comes off: 26,000.
    let journal = "2025-02-01 checking <- acme 300_000 USD #wages\n2025-03-01 mo-dor <- checking 30_000 USD\n2025-03-02 county <- checking 20_000 USD #property-tax\n2025-03-03 clinic <- checking 10_000 USD #charity\n";
    let book = lone("us/mo", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["itemized", "mo-itemized"]), ["50000.00", "26000.00"]);
}

// ─── Kansas ──────────────────────────────────────────────────────────────────────────────────────────────────────

/// Pay of `wages` in `year` to the person, and `paid` to the Kansas Department of Revenue the day after.
fn ks_pay(year: i32, wages: &str, paid: &str) -> String {
    format!("{year}-02-01 checking <- acme {wages} USD #wages\n{year}-02-02 ksdor <- checking {paid} USD\n")
}

#[test]
fn kansas_earned_income_credit_is_17_percent_of_the_federal_credit_and_the_rest_is_refunded() {
    // 2025 single with one child, pay 30,000: federal credit 3,261 (34% of 12,730, 4,328, less 15.98% of 30,025 - 23,350,
    // 1,066.67); 17% is 554.37, 554. Taxable 30,000 - 3,605 (standard) - 11,480 (9,160 and 2,320 for the child) = 14,915,
    // in the Tax Table's band 14,901 to 14,950 (middle 14,925): 5.2% is 776.10, 776. The credit is under it: 776 - 554 = 222,
    // and 300 paid is 78 back.
    let book = lone("us/ks", "1988-04-12", "single", "", 1, &ks_pay(2025, "30_000", "300"));
    assert_eq!(ask(&book, 2025, &["earned-income-credit", "ks-taxable-income", "ks-income-tax", "ks-earned-income-credit", "ks-earned-income-refund"]), ["3261.00", "14915.00", "776.00", "554.00", "none"]);
    assert_eq!(owing(&book, 2025, "ks-income-tax"), "-78.00");
    // Two children, pay 20,000: 40% of 17,880 is 7,152; 17% is 1,215.84, 1,216. Taxable 20,000 - 3,605 - 13,800 = 2,595,
    // the band 2,551 to 2,600 (middle 2,575): 133.90, 134. The credit takes the tax, 134, and the other 1,082 is refunded
    // with the 100 paid: 134 - 134 - 1,082 - 100 = -1,182.
    let book = lone("us/ks", "1988-04-12", "single", "", 2, &ks_pay(2025, "20_000", "100"));
    assert_eq!(ask(&book, 2025, &["earned-income-credit", "ks-income-tax", "ks-earned-income-credit", "ks-earned-income-refund"]), ["7152.00", "134.00", "134.00", "1082.00"]);
    assert_eq!(owing(&book, 2025, "ks-income-tax"), "-1182.00");
    // 2024, joint, two children, pay 45,000: 6,960 less 21.06% of 45,025 - 29,640 (3,240.08) is 3,720; 17% is 632.40, 632.
    // Taxable 45,000 - 8,240 - (18,320 + 4,640) = 13,800, the band 13,751 to 13,800 (middle 13,775): 5.2% is 716.30, 716.
    let book = pair("us/ks", "1988-02-10", "1987-06-21", 2, "2024-03-01 joint-checking <- acme 45_000 USD #wages\n");
    assert_eq!(ask(&book, 2024, &["earned-income-credit", "ks-income-tax", "ks-earned-income-credit"]), ["3720.00", "716.00", "632.00"]);
    assert_eq!(owing(&book, 2024, "ks-income-tax"), "84.00");
}

#[test]
fn kansas_credit_for_child_and_dependent_care_is_half_the_federal_credit() {
    // 2025 single with one child, pay 60,000, 3,000 paid for care: the federal credit is the 20% rate (the percentage is 35%
    // less a point for each 2,000 of income over 15,000, 23 steps, to its floor) of 3,000: 600. Kansas takes 50%: 300.
    // Taxable 60,000 - 3,605 - 11,480 = 44,915, the band 44,901 to 44,950 (middle 44,925): 5.2% of 23,000 (1,196) and 5.58% of
    // 21,925 (1,223.42) is 2,419.42, 2,419. Less the care credit: 2,119.
    let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ks", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["child-care-credit", "ks-income-tax", "ks-care-credit", "ks-earned-income-credit"]), ["600.00", "2419.00", "300.00", "none"]);
    assert_eq!(owing(&book, 2025, "ks-income-tax"), "2119.00");
    // 2024 has the same share; a household of two with a child and the same care, pay 100,000: the percentage is 20%, the
    // credit 600, the Kansas credit 300.
    let journal = "2024-02-01 joint-checking <- acme 100_000 USD #wages\n2024-04-01 daycare <- joint-checking 3_000 USD #childcare\n";
    let book = pair("us/ks", "1988-02-10", "1987-06-21", 1, journal);
    assert_eq!(ask(&book, 2024, &["child-care-credit", "ks-care-credit"]), ["600.00", "300.00"]);
}

#[test]
fn kansas_returns_that_itemize_choose_whichever_is_larger_whatever_the_federal_return_did() {
    // 2025, single, pay 100,000 and gifts of 8,000: the federal return takes its standard deduction (15,750 against 8,000);
    // Kansas itemizes the gifts, 8,000, over its own standard deduction, 3,605 (K-40 instructions, line 4).
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-02 clinic <- checking 8_000 USD #charity\n";
    let book = lone("us/ks", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["itemizes", "ks-itemized", "ks-deductions"]), ["none", "8000.00", "8000.00"]);
    // Gifts of 3,000 are under the standard deduction: it is taken.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-02 clinic <- checking 3_000 USD #charity\n";
    let book = lone("us/ks", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["ks-itemized", "ks-deductions"]), ["3000.00", "3605.00"]);
}

#[test]
fn kansas_property_tax_relief_of_seniors_is_the_increase_over_the_base_year() {
    // 2025, born 1958 (65 for the whole of 2024, the base year): property tax 2,000 in 2024 and 2,600 in 2025, pay 40,000.
    // The household income (40,000, over the 25,380 of the K-40PT) leaves the homestead refund of 5% (the table's last
    // step) of 700, 35, and the relief of 2,600 - 2,000 = 600, which is paid in place of it.
    let journal = "2024-02-01 checking <- acme 40_000 USD #wages\n2024-03-01 county <- checking 2_000 USD #property-tax\n\
                   2025-02-01 checking <- acme 40_000 USD #wages\n2025-03-01 county <- checking 2_600 USD #property-tax\n";
    let book = lone("us/ks", "1958-06-15", "single", "", 0, journal);
    assert_eq!(owing(&book, 2025, "ks-homestead-refund"), "-600.00");
    // Over the household income limit of 58,041 (pay 60,000): none; and the homestead refund ends at 43,389.
    let journal = "2024-02-01 checking <- acme 60_000 USD #wages\n2024-03-01 county <- checking 2_000 USD #property-tax\n\
                   2025-02-01 checking <- acme 60_000 USD #wages\n2025-03-01 county <- checking 2_600 USD #property-tax\n";
    let book = lone("us/ks", "1958-06-15", "single", "", 0, journal);
    assert_eq!(owing(&book, 2025, "ks-homestead-refund"), "none");
    // The property tax fell: no increase. A claimant whose base year (2021 for one born in 1950) has no tax in the book: none.
    let journal = "2024-02-01 checking <- acme 40_000 USD #wages\n2024-03-01 county <- checking 3_000 USD #property-tax\n\
                   2025-02-01 checking <- acme 40_000 USD #wages\n2025-03-01 county <- checking 2_600 USD #property-tax\n";
    let book = lone("us/ks", "1958-06-15", "single", "", 0, journal);
    assert_eq!(owing(&book, 2025, "ks-homestead-refund"), "-35.00");
    let journal = "2025-02-01 checking <- acme 40_000 USD #wages\n2025-03-01 county <- checking 2_600 USD #property-tax\n";
    let book = lone("us/ks", "1950-06-15", "single", "", 0, journal);
    assert_eq!(owing(&book, 2025, "ks-homestead-refund"), "-35.00");
}

// ─── Nebraska ────────────────────────────────────────────────────────────────────────────────────────────────────

/// Pay of `wages` in `year` to the person, and `paid` to the Nebraska Department of Revenue the day after.
fn ne_pay(year: i32, wages: &str, paid: &str) -> String {
    format!("{year}-02-01 checking <- acme {wages} USD #wages\n{year}-02-02 ne-dor <- checking {paid} USD\n")
}

#[test]
fn nebraska_earned_income_credit_is_10_percent_of_the_federal_credit_and_is_paid() {
    // 2025 single with one child, pay 30,000: federal credit 3,261 (34% of 12,730, 4,328, less 15.98% of 30,025 - 23,350,
    // 1,066.67); 10% is 326.10, 326. Taxable 30,000 - 8,600 = 21,400: 2.46% of 4,030 (99.14) and 3.51% of 17,370 (609.69) is
    // 708.83, 709; the exemption credits are 171 x 2 (the filer and the child) = 342: 367. With 400 paid: 367 - 400 - 326 = -359.
    let book = lone("us/ne", "1988-04-12", "single", "", 1, &ne_pay(2025, "30_000", "400"));
    assert_eq!(ask(&book, 2025, &["earned-income-credit", "ne-taxable-income", "ne-exemption-credit", "ne-income-tax", "ne-earned-income-credit"]), ["3261.00", "21400.00", "342.00", "367.00", "326.00"]);
    assert_eq!(owing(&book, 2025, "ne-income-tax"), "-359.00");
    // 2024, a joint return with two children and 45,000: 3,720 (40% of 17,400 less 21.06% of 15,385); 10% is 372. Taxable
    // 45,000 - 16,700 = 28,300: 2.46% of 7,790 (191.63) and 3.51% of 20,510 (719.90) is 911.53, 912; the credits are 166 x 4 =
    // 664: 248; 248 - 372 = -124.
    let book = pair("us/ne", "1988-02-10", "1987-06-21", 2, "2024-03-01 joint-checking <- acme 45_000 USD #wages\n");
    assert_eq!(ask(&book, 2024, &["earned-income-credit", "ne-income-tax", "ne-earned-income-credit"]), ["3720.00", "248.00", "372.00"]);
    assert_eq!(owing(&book, 2024, "ne-income-tax"), "-124.00");
}

#[test]
fn nebraska_child_and_dependent_care_is_25_percent_of_the_federal_credit_over_29000_and_a_form_of_its_own_under_it() {
    // 2025 single with one child, pay 60,000, 3,000 paid for care: the federal credit is 600 (20% of 3,000). Nebraska takes
    // 25%, 150, from the tax: taxable 60,000 - 8,600 = 51,400, 99.14 + 3.51% of 20,090 (705.16) + 5.01% of 14,750 (738.98) +
    // 5.20% of 12,530 (651.56) = 2,194.84, 2,195; less 342 and 150: 1,703.
    let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ne", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["child-care-credit", "ne-care-credit", "ne-income-tax", "ne-care-refundable-credit"]), ["600.00", "150.00", "1703.00", "none"]);
    // Pay 25,000 (at the limit of 29,000 or less): Form 2441N. The expenses 3,000 (one person, earned income 25,000); the federal
    // decimal at 25,000 is .30 (23,000 to 25,000): 900; the state decimal is .70 (24,000 to 25,000): 630. The earned income
    // credit: 4,328 less 15.98% of 25,025 - 23,350 (267.67) is 4,060; 10% is 406. Taxable 25,000 - 8,600 = 16,400: 99.14 +
    // 3.51% of 12,370 (434.19) = 533.33, 533; less 342: 191. 191 - 630 - 406 = -845.
    let journal = "2025-02-01 checking <- acme 25_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ne", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["ne-care-credit", "ne-care-refundable-credit", "ne-earned-income-credit", "ne-income-tax"]), ["none", "630.00", "406.00", "191.00"]);
    assert_eq!(owing(&book, 2025, "ne-income-tax"), "-845.00");
    // Pay 22,000: the state decimal is 1.00 (up to 22,000), the federal one .31 (21,000 to 23,000): 3,000 x .31 = 930, x 1.00.
    let journal = "2025-02-01 checking <- acme 22_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ne", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["ne-care-refundable-credit"]), ["930.00"]);
    // Pay 29,000: .28 and .30 (28,000 to 29,000): 840 x .30 = 252; 29,001: none of the refundable, 25% of the federal credit instead.
    let journal = "2025-02-01 checking <- acme 29_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ne", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["ne-care-refundable-credit", "ne-care-credit"]), ["252.00", "none"]);
    let journal = "2025-02-01 checking <- acme 29_001 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ne", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["ne-care-refundable-credit"]), ["none"]);
    assert_ne!(ask(&book, 2025, &["ne-care-credit"]), ["none"]);
}

#[test]
fn nebraska_takes_the_credit_for_the_elderly_that_the_federal_return_allows() {
    // A project law counts 120 USD of the federal credit for the elderly (the filer's income is over the limit of the
    // credit, so `us` allows nothing by itself): line 20 takes it from the tax. 2025 single, born 1950, pay 40,000: the
    // standard deduction is 8,600 and 2,000 for age, so the taxable income is 29,400; 99.14 + 3.51% of 20,090 (705.16) + 5.01%
    // of 5,280 (264.53) = 1,068.83, 1,069; less 171 and 120: 778.
    let extra = "purpose test-credit\nlaw test-credit\n  on in\n  when purpose is #test-credit\n  count amount as elderly-credit\n";
    let journal = "2025-02-01 checking <- acme 40_000 USD #wages\n2025-02-02 checking <- bank-x 120 USD #test-credit\n";
    let book = lone("us/ne", "1950-06-15", "single", "", 0, &format!("{journal}{extra}"));
    assert_eq!(ask(&book, 2025, &["ne-elderly-credit", "ne-income-tax"]), ["120.00", "778.00"]);
}

#[test]
fn nebraska_itemizes_only_when_the_federal_return_did() {
    // 2025, pay 100,000, gifts of 30,000 and a state income tax of 3,000: the federal return itemizes 33,000; Nebraska's are
    // 33,000 less the income tax, 30,000, over its standard deduction of 8,600.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-01 ne-dor <- checking 3_000 USD\n2025-03-02 clinic <- checking 30_000 USD #charity\n";
    let book = lone("us/ne", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["itemizes", "ne-itemized-deductions", "ne-income-before-adjustments"]), ["1", "30000.00", "70000.00"]);
    // Gifts of 9,000 are more than Nebraska's standard deduction (8,600) but less than the federal one (15,750), which the
    // federal return took: Nebraska must take its standard deduction.
    let journal = "2025-02-01 checking <- acme 100_000 USD #wages\n2025-03-02 clinic <- checking 9_000 USD #charity\n";
    let book = lone("us/ne", "1988-04-12", "single", "", 0, journal);
    assert_eq!(ask(&book, 2025, &["itemizes", "ne-income-before-adjustments"]), ["none", "91400.00"]);
}

// ─── Iowa ────────────────────────────────────────────────────────────────────────────────────────────────────────

/// Pay of `wages` in `year` to the person, and `paid` to the Iowa Department of Revenue the day after.
fn ia_pay(year: i32, wages: &str, paid: &str) -> String {
    format!("{year}-02-01 checking <- acme {wages} USD #wages\n{year}-02-02 ia-dor <- checking {paid} USD\n")
}

#[test]
fn iowa_earned_income_credit_is_15_percent_of_the_federal_credit_and_is_paid() {
    // 2025 single with one child, pay 30,000: federal credit 3,261 (34% of 12,730, 4,328, less 15.98% of 30,025 - 23,350,
    // 1,066.67); 15% is 489.15, 489. Federal taxable income 30,000 - 15,750 = 14,250; 3.8% is 541.50, 542; the exemption
    // credits are 40 x 2 = 80: 462 (the income tax reduction of a single filer, the income over 9,000, is more). With 500
    // paid: 462 - 500 - 489 = -527.
    let book = lone("us/ia", "1988-04-12", "single", "", 1, &ia_pay(2025, "30_000", "500"));
    assert_eq!(ask(&book, 2025, &["earned-income-credit", "ia-taxable-income", "ia-income-tax", "ia-earned-income-credit"]), ["3261.00", "14250.00", "462.00", "489.00"]);
    assert_eq!(owing(&book, 2025, "ia-income-tax"), "-527.00");
    // 2024, a joint return with two children and 45,000: 3,720 (40% of 17,400 less 21.06% of 15,385); 15% is 558. Federal
    // taxable income 45,000 - 29,200 = 15,800: 4.40% of 12,420 (546.48) and 4.82% of 3,380 (162.92) is 709.40, 709, under the
    // alternate tax of 5.7% of the income over 13,500 (1,795.50); credits 40 x 4 = 160: 549; 549 - 558 = -9.
    let book = pair("us/ia", "1988-02-10", "1987-06-21", 2, "2024-03-01 joint-checking <- acme 45_000 USD #wages\n");
    assert_eq!(ask(&book, 2024, &["earned-income-credit", "ia-income-tax", "ia-earned-income-credit"]), ["3720.00", "549.00", "558.00"]);
    assert_eq!(owing(&book, 2024, "ia-income-tax"), "-9.00");
}

#[test]
fn iowa_child_and_dependent_care_credit_is_a_share_of_the_federal_credit_before_its_limit() {
    // 2025 single with one child, pay 20,000, 3,000 paid for care: the federal percentage at 20,000 is 32% (3 steps of
    // 2,000 over 15,000), so the credit is 960, which the federal tax (4,250 at 10% is 425) limits to 425. Iowa takes the credit
    // without the limit (Iowa Code 422.12C(1)): Iowa taxable income 4,250 is under 10,000, so 75% of 960, 720. The federal
    // earned income credit is 4,328 (20,000 is under the phase-out): 15% is 649.20, 649. The tax: 3.8% of 4,250 is 161.50,
    // 162, less 80 of exemption credits: 82. 82 - 720 - 649 = -1,287.
    let journal = "2025-02-01 checking <- acme 20_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ia", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["child-care-credit", "ia-income-tax", "ia-care-credit", "ia-earned-income-credit"]), ["425.00", "82.00", "720.00", "649.00"]);
    assert_eq!(owing(&book, 2025, "ia-income-tax"), "-1287.00");
    // Pay 60,000: the federal percentage is the floor, 20%, of 3,000: 600; Iowa taxable income 44,250 is 30% (40,000 to 89,999):
    // 180. Over 90,000 of Iowa taxable income (pay 110,000: 94,250) there is none.
    let journal = "2025-02-01 checking <- acme 60_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ia", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["ia-taxable-income", "ia-care-credit"]), ["44250.00", "180.00"]);
    let journal = "2025-02-01 checking <- acme 110_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ia", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["ia-taxable-income", "ia-care-credit"]), ["94250.00", "none"]);
    // The percentages by Iowa taxable income: pay 30,000, taxable 14,250 (10,000 to 19,999): 65% of the federal credit, which
    // at 30,000 is 27% (8 steps over 15,000) of 3,000, 810: 526.50, 527.
    let journal = "2025-02-01 checking <- acme 30_000 USD #wages\n2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ia", "1988-04-12", "single", "", 1, journal);
    assert_eq!(ask(&book, 2025, &["ia-care-credit"]), ["527.00"]);
}

#[test]
fn iowa_early_childhood_development_credit_is_for_the_dependents_of_three_to_five() {
    // 2025 single, pay 60,000, a child born in 2021 (4 at the end of the year) and 1,500 paid for a preschool: 25% of the first
    // 1,000 is 250. Iowa taxable income 44,250 is 3.8%, 1,681.50, 1,682, less 80: 1,602; 1,602 - 250 = 1,352.
    let kid = "entity tot : person\n  born 2021-03-03\n  claimed-by me\nentity school : org\n";
    let journal = format!("2025-02-01 checking <- acme 60_000 USD #wages\n2025-08-20 school <- checking 1_500 USD #early-childhood for tot\n{kid}");
    let book = lone("us/ia", "1988-04-12", "single", "", 0, &journal);
    assert_eq!(ask(&book, 2025, &["ia-income-tax", "ia-care-credit"]), ["1602.00", "250.00"]);
    assert_eq!(owing(&book, 2025, "ia-income-tax"), "1352.00");
    // With 3,000 paid for care of the same child the care credit is 20% of 3,000 (600) x 30% = 180: the larger credit is
    // taken, 250; with 500 of preschool (125) the care credit is the larger, 180.
    let care = "2025-04-01 daycare <- checking 3_000 USD #childcare\n";
    let book = lone("us/ia", "1988-04-12", "single", "", 0, &format!("{journal}{care}"));
    assert_eq!(ask(&book, 2025, &["ia-care-credit"]), ["250.00"]);
    let journal = format!("2025-02-01 checking <- acme 60_000 USD #wages\n2025-08-20 school <- checking 500 USD #early-childhood for tot\n{care}{kid}");
    let book = lone("us/ia", "1988-04-12", "single", "", 0, &journal);
    assert_eq!(ask(&book, 2025, &["ia-care-credit"]), ["180.00"]);
    // A child of 6 (born 2019) or of 2 (born 2023) does not count.
    for born in ["2019-03-03", "2023-03-03"] {
        let kid = format!("entity tot : person\n  born {born}\n  claimed-by me\nentity school : org\n");
        let journal = format!("2025-02-01 checking <- acme 60_000 USD #wages\n2025-08-20 school <- checking 1_500 USD #early-childhood for tot\n{kid}");
        let book = lone("us/ia", "1988-04-12", "single", "", 0, &journal);
        assert_eq!(ask(&book, 2025, &["ia-care-credit"]), ["none"], "born {born}");
    }
}

#[test]
fn iowa_tuition_and_textbook_credit_is_a_quarter_of_the_first_2000_for_each_dependent() {
    // 2025 single with two children, pay 60,000, K-12 tuition of 2,400 for the first and 1,700 for the second: 25% of
    // 2,000 (500) and of 1,700 (425) is 925. Iowa taxable income 44,250: 3.8% is 1,681.50, 1,682; the exemption credits are
    // 40 x 3 = 120: 1,682 - 120 - 925 = 637.
    let journal = "entity school : org\n2025-02-01 checking <- acme 60_000 USD #wages\n2025-08-20 school <- checking 2_400 USD #k12-tuition for kid-1\n2025-08-21 school <- checking 1_700 USD #k12-tuition for kid-2\n";
    let book = lone("us/ia", "1988-04-12", "single", "", 2, journal);
    assert_eq!(ask(&book, 2025, &["ia-tuition-credit", "ia-exemption-credit", "ia-income-tax"]), ["925.00", "120.00", "637.00"]);
    // The credit cannot take the tax below nothing: with pay of 20,000 the tax is 162 and 42 after the exemption credits, and
    // a tuition credit of 500 (25% of 2,000) leaves none.
    let journal = "entity school : org\n2025-02-01 checking <- acme 20_000 USD #wages\n2025-08-20 school <- checking 2_400 USD #k12-tuition for kid-1\n";
    let book = lone("us/ia", "1988-04-12", "single", "", 2, journal);
    assert_eq!(ask(&book, 2025, &["ia-tuition-credit", "ia-income-tax"]), ["500.00", "none"]);
}
