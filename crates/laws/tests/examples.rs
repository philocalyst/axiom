//! The example books, held to the figures v5's own binary printed for them (docs/reading/30-laws-inventory.md).
//! The California lines are held to `us/ca` instead: v5 had no itemized deductions, HSA addition or Tax Table, and the return is in
//! whole dollars (02-household 16,340 - the Tax Table step 16,251 to 16,350 at 16,300: 114.56 + 96.88 = 211; 08-expat 53,205 - the step at
//! 53,200: 110.79 + 303.70 + 607.52 + 704.88 = 1,727; 05-family 186,529 - itemized 34,457 and the 7,000 HSA added back: 10,224).


use axiom_laws::PartKind;
use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

fn figures(book: &axiom_model::Book, outcome: &axiom_laws::Outcome, year: i32, expected: &[(&str, &str)]) {
    for (name, want) in expected {
        assert_eq!(tally(book, outcome, year, name), *want, "{name}");
    }
}

#[test]
fn the_budgeter_files_its_2025_return() {
    let book = example("10-budgeter");
    let (_, outcome) = run(&book, "2026-04-16");
    figures(
        &book,
        &outcome,
        2025,
        &[
            ("pretax", "540.00"),
            ("wages", "20769.21"),
            ("total-income", "20229.21"),
            ("payments", "2034.00"),
            ("agi", "20229.21"),
            ("deductions", "15750.00"),
            ("taxable-income", "4479.21"),
            ("income-tax", "447.92"),
        ],
    );
    let federal = outcome.owing(2025, "federal-income-tax").unwrap();
    assert_eq!(federal, -usd(&book, "1586.08"), "a refund is a negative amount owed");
    let owed = outcome.owed.iter().find(|o| o.name == "federal-income-tax").unwrap();
    assert_eq!((book.place_name(owed.to), owed.due.to_string().as_str()), ("irs", "2026-04-15"));
    // Nothing in the laws of this book went wrong: the only words are about figures that had to come from an earlier year.
    let bad: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != Severity::Note).map(|d| d.message.as_str()).collect();
    assert!(bad.is_empty(), "{bad:?}");
    // 2026's return closes in April 2027: not yet.
    let closing = outcome.closings.iter().find(|c| c.year == 2026).unwrap();
    assert!(!closing.ran);
    assert_eq!(closing.day, day("2027-04-15"));
    assert!(outcome.owing(2026, "federal-income-tax").is_none());
}

#[test]
fn the_budgeter_return_says_when_a_year_is_still_open() {
    let book = example("10-budgeter");
    let (_, outcome) = run(&book, "2026-04-16");
    let open = axiom_laws::tax_report(&book, &outcome, 2026);
    assert!(open.contains("return closes on 2027-04-15; tallies counted so far"), "{open}");
    assert!(!open.contains("federal-income-tax"), "{open}");
    let closed = axiom_laws::tax_report(&book, &outcome, 2025);
    assert!(closed.contains("federal-income-tax") && closed.contains("-1_586.08 USD") && closed.contains("refund"), "{closed}");
    assert!(!closed.contains("tallies counted so far"));
    // Before the closing day, the same year is open and owes nothing yet.
    let (_, early) = run(&book, "2026-04-14");
    assert!(axiom_laws::tax_report(&book, &early, 2025).contains("return closes on 2026-04-15; tallies counted so far"));
    assert!(early.owing(2025, "federal-income-tax").is_none());
    assert_eq!(tally(&book, &early, 2025, "wages"), "20769.21", "the tallies are counted so far");
}

#[test]
fn the_household_files_its_2026_return() {
    let book = example("02-household");
    let (_, outcome) = run(&book, "2027-04-16");
    figures(
        &book,
        &outcome,
        2026,
        &[
            ("wages", "24000.00"),
            ("pretax", "2400.00"),
            ("payments", "2640.00"),
            ("interest", "147.05"),
            ("dividends", "1.88"),
            ("short-term-gains", "141.55"),
            ("elective-deferrals", "2400.00"),
            ("529-contributions", "900.00"),
            ("ca-withheld", "1110.00"),
            ("salt", "1110.00"),
            ("itemized", "1110.00"),
            ("deductions", "16100.00"),
        ],
    );
}

/// The 529's pro-rata earnings come from the lots stage as gains of the withdrawal.
#[test]
fn the_household_taxes_its_529_earnings() {
    let book = example("02-household");
    let (_, outcome) = run(&book, "2027-04-16");
    figures(
        &book,
        &outcome,
        2026,
        &[
            ("distributions", "349.37"),
            ("total-income", "22098.30"),
            ("investment-income", "290.48"),
            ("agi", "22239.85"),
            ("taxable-income", "6139.85"),
            ("income-tax", "613.98"),
            ("ca-taxable-income", "16340.00"),
            ("ca-income-tax", "211.00"),
        ],
    );
    // The 3,600 USD of tuition that checking paid `State U`, less the 1,200 USD the 529 paid, is 3,600 USD of expenses for the
    // lifetime learning credit: 20% is 720.00 USD, and the tax of 613.98 USD takes all it can. Nothing is left to pay, and
    // the 2,640.00 USD withheld is the refund.
    assert_eq!(tally(&book, &outcome, 2026, "education-credit"), "613.98");
    assert_eq!(outcome.owing(2026, "federal-income-tax"), Some(-usd(&book, "2640.00")));
    assert_eq!(outcome.owing(2026, "ca-income-tax"), Some(-usd(&book, "1057.00")));
    let penalty = outcome.owed.iter().find(|o| o.name == "nonqualified-529-penalty").unwrap();
    assert_eq!((penalty.amount, penalty.penalty, penalty.due), (usd(&book, "34.94"), true, day("2027-04-15")));
    // The tuition withdrawal paid for education: no earnings counted, no penalty.
    assert_eq!(outcome.owed.iter().filter(|o| o.penalty).count(), 1);
}

#[test]
fn the_household_limits_are_read_as_counted_against_allowed() {
    let book = example("02-household");
    let (_, outcome) = run(&book, "2027-04-16");
    let reading = |law: &str| {
        let r = outcome.readings.iter().find(|r| outcome.laws[r.law.0 as usize].0 == law && r.year == 2026).unwrap();
        (r.counted, r.limit)
    };
    assert_eq!(reading("deferral-limit"), (usd(&book, "2400"), usd(&book, "24500")));
    assert_eq!(reading("gift-exclusion"), (usd(&book, "900"), usd(&book, "19000")));
    let table = axiom_laws::limits_report(&book, &outcome, 2026);
    assert!(table.contains("deferral-limit") && table.contains("on retirement") && table.contains("2_400.00 USD") && table.contains("24_500.00 USD") && table.contains("9.80%"), "{table}");
    assert!(table.contains("gift-exclusion") && table.contains("4.74%"), "{table}");
}

#[test]
fn the_household_report_lays_the_year_out_by_system() {
    let book = example("02-household");
    let (_, outcome) = run(&book, "2027-04-16");
    let report = axiom_laws::tax_report(&book, &outcome, 2026);
    for needle in ["Taxes 2026 for me", "\n  us\n", "\n  us/401k\n", "\n  us/529\n", "\n  us/ca\n", "wages", "24_000.00 USD", "ca-income-tax", "nonqualified-529-penalty", "penalty", "refund"] {
        assert!(report.contains(needle), "missing {needle:?} in\n{report}");
    }
    assert!(!report.contains("tallies counted so far"));
}

#[test]
fn a_tally_keeps_the_flows_that_fed_it() {
    let book = example("02-household");
    let (_, outcome) = run(&book, "2027-04-16");
    let wages: Vec<_> = outcome.why(2026, "wages").collect();
    assert_eq!(wages.len(), 3, "three paychecks");
    for c in &wages {
        let row = c.row.unwrap() as usize;
        assert_eq!((book.place_name(book.flows.from[row]), book.place_name(book.flows.to[row])), ("acme", "me"));
    }
    let distributions: Vec<_> = outcome.why(2026, "distributions").collect();
    assert_eq!(distributions.len(), 1);
    assert!(distributions[0].gain.is_some());
}

#[test]
fn the_shared_flat_files_its_2025_return() {
    let book = example("09-shared");
    let (_, outcome) = run(&book, "2026-04-16");
    // The 9,110.47 USD of cash tips are qualified tips (IRC §224), deducted beside the 15,750 USD standard deduction:
    // 40,192.89 - 15,750.00 - 9,110.47 = 15,332.42, taxed at 10% to 11,925 (1,192.50) and 12% above (3,407.42 is 408.89).
    figures(&book, &outcome, 2025, &[("wages", "40192.89"), ("payments", "3854.21"), ("taxable-income", "15332.42"), ("income-tax", "1601.39")]);
    assert_eq!(outcome.owing(2025, "federal-income-tax"), Some(-usd(&book, "2252.82")));
    assert!(outcome.tallies.get(book.place("green-table").unwrap(), 2025, "wages").is_none(), "the collective's money is not Alex's income");
}

#[test]
fn the_freelancer_counts_its_miles_and_files_its_2025_return() {
    let book = example("04-freelancer");
    let (_, outcome) = run(&book, "2026-04-16");
    // 585.20 USD of the costs is the 836 business miles at 0.70 USD: measures, which move nothing, valued by their purpose's
    // law. The home office (3,463.24 USD) is the line after them, Schedule C line 30.
    figures(&book, &outcome, 2025, &[("gross-receipts", "74800.00"), ("business-expenses", "10007.77"), ("home-office-deduction", "3463.24"), ("health-premiums", "4944.00"), ("sep-contributions", "8000.00"), ("agi", "44342.35"), ("income-tax", "2506.37")]);
    assert_eq!(outcome.owing(2025, "federal-income-tax"), Some(usd(&book, "71.88")));
}

#[test]
fn the_freelancers_return_is_the_systems_and_the_estimated_tax_is_held_to_90_percent_of_the_year() {
    let book = example("04-freelancer");
    let (laws, outcome) = run(&book, "2026-04-16");
    assert!(laws.laws.iter().all(|l| laws.system_name(l.system) != "project"), "the project writes no law: us/business does");
    figures(&book, &outcome, 2025, &[("se-tax", "8665.51"), ("se-deduction", "4332.76"), ("deductions", "15750.00"), ("qbi-deduction", "5718.47"), ("taxable-income", "22873.88")]);
    // The book begins in 2025, so no year before is there to read: 90% of 11,171.88 is 10,054.69, and each installment a quarter
    // of it: 2,513.67, 5,027.34 (June 15 was a Sunday: June 16), 7,541.02 and 10,054.69. The 9,600.00 paid is short of the last.
    figures(&book, &outcome, 2025, &[("required-payment", "10054.69"), ("estimated-payments", "9600.00")]);
    let short: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.message.contains("installment short")).map(|d| d.message.as_str()).collect();
    assert_eq!(short.len(), 4, "{short:?}");
}

#[test]
fn the_studio_of_sam_is_paid_by_a_client_and_bears_what_is_tied_to_it() {
    let book = example("11-sam");
    let (_, outcome) = run(&book, "2026-04-16");
    // Halcyon's 3,800.00 USD; three rents' 12% (348.00 each), the phone's 60% of 45.00 (27.00, three times), Figma's 15.00 twice.
    figures(&book, &outcome, 2026, &[("gross-receipts", "3800.00"), ("business-expenses", "1155.00")]);
}

#[test]
fn the_landlord_depreciates_the_house_part_by_part_and_files_the_readme_return() {
    let book = example("07-landlord");
    let (_, outcome) = run(&book, "2026-04-16");
    // The 350.00 USD kept of tenant A's deposit moves between two of the owner's accounts, and is rent: it is released
    // `for me`.
    figures(
        &book,
        &outcome,
        2025,
        &[
            ("rental-income", "24725.00"),
            ("rental-expenses", "31886.76"),
            ("rental-depreciation", "10178.42"),
            ("rental-net", "-17340.18"),
            ("rental-sales", "23659.67"),
            ("section-1250-gain", "10178.42"),
            ("unrecaptured-gain", "10178.42"),
            ("unrecaptured-rate-gain", "10178.42"),
            ("long-term-gains", "23659.67"),
            ("net-long-term-gains", "23659.67"),
            ("capital-rate-income", "13481.25"),
            ("total-income", "96000.00"),
            ("investment-income", "6319.49"),
            ("agi", "102319.49"),
            ("taxable-income", "86569.49"),
            ("income-tax", "13015.60"),
        ],
    );
    assert_eq!(outcome.owing(2025, "federal-income-tax"), Some(-usd(&book, "1564.40")));
    // The sale of the only rental frees the 17,340.18 USD loss from the limit of the passive losses: it is allowed whole, and the
    // gain is not short-term, as the project's own law once made it: the depreciation is unrecaptured section 1250 gain.
    assert_eq!(outcome.tally(2025, "short-term-gains"), None);
    // The README's 42,065.18 USD of rental expenses is the costs and the depreciation together.
    assert_eq!(outcome.tally(2025, "rental-expenses").unwrap() + outcome.tally(2025, "rental-depreciation").unwrap(), usd(&book, "42065.18"));
    // The building for 11 months and the roof for 3, each from its own day: the roof was billed in September and paid in October.
    let of_part = |part| outcome.consumed.iter().filter(|c| c.part == part).map(|c| c.amount).sum::<axiom_core::Qty>();
    assert_eq!((of_part(0), of_part(1)), (usd(&book, "10049.33"), usd(&book, "129.09")));
    // The house is sold for 431,500.00 USD less the 26,968.75 USD of selling costs written under the sale, at its cost and
    // the roof's, less what was consumed.
    let [sold] = outcome.sales[..] else { panic!("one sale: {:?}", outcome.sales) };
    assert_eq!((sold.sale.day, sold.acquired), (day("2025-12-29"), day("2024-12-18")));
    assert_eq!(sold.sale.realized(), usd(&book, "404531.25"));
    assert_eq!(sold.basis, usd(&book, "380871.58"));
    assert_eq!(sold.gain(), usd(&book, "23659.67"));
    assert!(outcome.diagnostics.iter().all(|d| d.severity == Severity::Note), "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
}

#[test]
fn the_landlords_house_reports_its_parts_with_the_day_each_went_into_service() {
    let book = example("07-landlord");
    let (_, outcome) = run(&book, "2026-04-16");
    let [purchase, roof] = outcome.parts(book.place("house").unwrap()) else { panic!("a purchase and a roof: {:?}", outcome.assets) };
    // Bought in December and in service from the day the house says; the roof, from the day it was billed.
    assert_eq!((purchase.kind, purchase.day, purchase.in_service, purchase.cost), (PartKind::Acquisition, day("2024-12-18"), day("2025-01-15"), usd(&book, "376850.00")));
    assert_eq!((roof.kind, roof.day, roof.in_service, roof.cost), (PartKind::Improvement, day("2025-09-15"), day("2025-09-15"), usd(&book, "14200.00")));
    assert_eq!(book.path(purchase.at.file), "journal/2024/12.ax", "and each names the line that bought it");
    assert!(outcome.parts(book.place("checking").unwrap()).is_empty());
}

#[test]
fn the_investors_wash_sale_is_carried_by_us_securities_and_the_return_needs_no_law_of_its_own() {
    let book = example("06-investor");
    let (laws, outcome) = run(&book, "2026-04-16");
    assert!(laws.laws.iter().all(|l| l.name != "wash-sale-tax-addback"), "the project states no disallowance: the system carries it");
    // The loss the add-back law used to count back is now the sale's adjustment: the return is the same to the cent,
    // but for the 296.45 USD of qualified dividends (the four quarterly VTI dividends, `#qualified-dividend`), taxed at
    // 15% in place of the 24% of the bracket they sit in: 9% of 296.45 is 26.68 USD, and the tax, worked by hand on the
    // 2025 single table, is 1,192.50 + 4,386.00 + 12,072.50 + 24% of 81,110.36 (19,466.49) = 37,117.49 on 184,460.36 of
    // ordinary income, and 15% of 296.45 (44.47) = 37,161.96. The additional Medicare tax is 0.9% of the 10,832.45 USD of
    // pay over 200,000 USD (97.49), and the net investment income tax 19.26: 37,161.96 + 116.75 = 37,278.71.
    figures(
        &book,
        &outcome,
        2025,
        &[("wages", "210832.45"), ("short-term-gains", "6429.04"), ("long-term-gains", "-584.67"), ("agi", "200506.81"), ("taxable-income", "184756.81"), ("qualified-dividends", "296.45"), ("income-tax", "37161.96"), ("additional-medicare-tax", "97.49"), ("total-tax", "37278.71")],
    );
    assert_eq!(outcome.owing(2025, "federal-income-tax"), Some(-usd(&book, "3212.83")));
    // The row keeps the sale as it was; the laws read it less the 1,978.60 USD of the 2,949.54 USD loss that the ten
    // shares bought on 2025-06-10 took.
    let unh = book.unit("UNH").unwrap();
    assert!(outcome.carried.contains(&unh) && !outcome.carried.contains(&book.unit("VTI").unwrap()), "only commodities with a loss are walked again");
    let [sale] = outcome.gains.iter().filter(|g| g.unit == unh).copied().collect::<Vec<_>>()[..] else { panic!("one sale of UNH") };
    assert_eq!((sale.gain(), sale.adjustment, sale.taxable()), (-usd(&book, "2949.54"), usd(&book, "1978.60"), -usd(&book, "970.94")));
    assert_eq!(book.gains.iter().find(|g| g.unit == unh).map(|g| (g.gain(), g.adjustment)), Some((-usd(&book, "2949.54"), axiom_core::Qty::ZERO)), "the book's own walk carries nothing");
    // The lot costs 3,022.10 USD and the loss of 10 of the 14.9072 shares sold, 2,949.54 × 10 / 14.9072 rounded once. It is
    // held since 2025-06-10 less the 133 days the January lot was held.
    let lot = outcome.unsold.iter().find(|l| l.unit == unh && l.acquired == day("2025-06-10")).expect("the replacement lot is held");
    assert_eq!((lot.units, lot.basis, lot.held_since), (axiom_core::Qty::parse("10", book.scale(unh)).unwrap(), usd(&book, "5000.70"), day("2025-06-10").add_days(-133)));
    assert_eq!(lot.held_since, day("2025-01-28"));
}

#[test]
fn a_system_the_book_uses_governs_with_the_one_it_builds_on_and_carries_sams_wash_sale() {
    // Sam lives in San Francisco and only `use`s us/securities: its laws govern on the days `us` does.
    let book = example("11-sam");
    let (_, outcome) = run(&book, "2026-04-16");
    let vti = book.unit("VTI").expect("Sam holds VTI");
    let sale = outcome.gains.iter().find(|g| g.unit == vti && g.sold == day("2026-02-05")).expect("the January lot is sold");
    assert_eq!((sale.gain(), sale.adjustment, sale.taxable()), (-usd(&book, "18.86"), usd(&book, "18.86"), usd(&book, "0")));
    // The 1.620 units bought on 02-20 replace the 1.620 sold, and take the loss and the 16 days; the other 0.040 do not.
    let bought: Vec<_> = outcome.unsold.iter().filter(|l| l.unit == vti && l.acquired == day("2026-02-20")).map(|l| (l.basis, l.held_since)).collect();
    assert_eq!(bought, [(usd(&book, "12.05"), day("2026-02-20")), (usd(&book, "506.81"), day("2026-02-04"))]);
}

#[test]
fn the_family_files_one_joint_return() {
    let book = example("05-family");
    let (_, outcome) = run(&book, "2026-04-16");
    figures(
        &book,
        &outcome,
        2025,
        &[
            ("wages", "247440.07"),
            ("pretax", "36946.36"),
            ("interest", "2479.02"),
            ("salt", "20907.75"),
            ("itemized", "48885.07"),
            ("deductions", "48885.07"),
            ("payments", "27594.00"),
            ("credits", "2200.00"),
            ("income-tax", "26150.13"),
            ("total-tax", "23950.13"),
            ("ca-withheld", "11239.60"),
            ("ca-income-tax", "10224.00"),
            ("total-income", "213985.67"),
            ("agi", "213985.67"),
            ("taxable-income", "165100.60"),
        ],
    );
    assert_eq!(outcome.owing(2025, "federal-income-tax"), Some(-usd(&book, "3643.87")));
    assert_eq!(outcome.owing(2025, "ca-income-tax"), Some(-usd(&book, "1796.60")));
    let unsaid: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.severity != Severity::Note).map(|d| d.message.as_str()).collect();
    assert!(unsaid.is_empty(), "no one is asked for a birthday the household lacks: {unsaid:?}");
    // What each member counted is theirs, and the household's return reads it all.
    let (alex, jordan) = (book.place("me").unwrap(), book.place("jordan").unwrap());
    let own = |who, name| outcome.tallies.get(who, 2025, name).unwrap();
    assert_eq!((own(alex, "elective-deferrals"), own(jordan, "elective-deferrals")), (usd(&book, "15000"), usd(&book, "5846.36")));
    assert_eq!(outcome.tally(2025, "elective-deferrals"), Some(usd(&book, "20846.36")));
    // A member's count lands in the household's once: the deferrals are pre-tax for each of them (20,846.36 USD together),
    // and the household's line is those and the benefits taken from the pay (16,100.00 USD), never the deferrals twice.
    assert_eq!((own(alex, "pretax"), own(jordan, "pretax")), (usd(&book, "15000"), usd(&book, "5846.36")));
    assert_eq!(outcome.tally(2025, "pretax"), Some(usd(&book, "20846.36") + usd(&book, "16100.00")));
}

#[test]
fn the_expat_files_under_the_systems_of_each_residence() {
    let book = example("08-expat");
    let (_, outcome) = run(&book, "2026-04-16");
    figures(
        &book,
        &outcome,
        2025,
        &[
            ("foreign-earned", "37564.56"),
            ("feie-excluded", "37564.56"),
            ("feie-stacking-tax", "3463.56"),
            ("agi", "58911.04"),
            ("taxable-income", "43161.04"),
            ("income-tax", "4940.82"),
            ("total-tax", "8404.38"),
            ("ca-taxable-income", "53205.00"),
            ("ca-income-tax", "1727.00"),
            ("foreign-tax-paid", "6357.40"),
            ("fbar-girokonto", "9444.90"),
            ("fbar-tagesgeld", "24093.88"),
            ("fbar-kaution", "4223.52"),
            ("fbar-wise", "1164.86"),
            ("fbar-aggregate", "38927.16"),
        ],
    );
    assert_eq!(outcome.owing(2025, "federal-income-tax"), Some(usd(&book, "124.38")));
    // California's return of a part-year resident (Form 540NR) runs for the half year Dana lived there. The German pay of the other
    // half is no California income and the federal return left it out of adjusted gross income too, so California's income
    // is 58,812 USD of the 58,911 USD of the year: 0.9983 of it. That cuts the 5,706 USD deduction to 5,696.30 (taxable 53,115.70),
    // and the tax at the average rate of the year, 1,727 / 53,205 = 0.0325, is 1,726 (53,115.70 x 0.0325 = 1,726.26) before the
    // 153 USD exemption credit, cut in the same share to 152.74: 1,573.26 USD, with 2,820 USD withheld.
    assert_eq!(outcome.owing(2025, "ca-income-tax"), Some(-usd(&book, "1246.74")));
    assert!(outcome.tally(2026, "ca-withheld").is_none(), "and not for 2026");
    let fbar: Vec<_> = outcome.diagnostics.iter().filter(|d| d.severity == Severity::Warning).collect();
    assert_eq!(fbar.len(), 1, "{:?}", fbar.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert!(fbar[0].message.contains("38_927.16 USD of 10_000.00 USD in 2025, 28_927.16 USD over"), "{}", fbar[0].message);
}

#[test]
fn the_violations_example_breaks_the_laws_it_says_it_does() {
    let book = single("03-violations.ax");
    let (_, outcome) = run(&book, "2026-12-31");
    let said = |code: Code, starts: &str| {
        let found: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == code && d.message.starts_with(starts)).collect();
        assert_eq!(found.len(), 1, "{code:?} {starts}: {:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
        let d = found[0];
        let at = d.primary().unwrap();
        (d, book.text(axiom_model::At { file: at.file, span: at.span }).to_owned(), at.text.clone())
    };
    let (d, line, label) = said(Code::Warn, "401(k) deferrals over the yearly limit");
    assert!(d.message.ends_with("26_000.00 USD of 24_500.00 USD in 2026, 1_500.00 USD over"), "{}", d.message);
    assert!(line.starts_with("2026-01-30 retirement <- acme"), "{line}");
    assert!(label.contains("over 24_500.00 USD by 1_500.00 USD"), "{label}");
    let (d, line, _) = said(Code::Priced, "401(k) withdrawal before age 59½");
    assert!(d.message.ends_with("1_000.00 USD owed to irs as early-withdrawal-penalty, due 2027-04-15"), "{}", d.message);
    assert!(line.starts_with("2026-02-02 retirement -> checking"), "{line}");
    assert_eq!(outcome.owed.iter().filter(|o| o.penalty).map(|o| (o.amount, o.due)).collect::<Vec<_>>(), [(usd(&book, "1000"), day("2027-04-15"))]);
    let (d, line, label) = said(Code::Require, "grant money spent outside its purpose");
    assert_eq!(d.severity, Severity::Error);
    assert!(line.starts_with("2026-04-02 education-fund -> theater"), "{line}");
    assert!(label.contains("this spent scholarship's money on #fun"), "{label}");
    let (d, _, label) = said(Code::Require, "grant money left unspent at the deadline");
    assert!(d.message.ends_with(": 900.00 USD"), "{}", d.message);
    assert!(label.contains("checked for scholarship on 2026-12-31"), "{label}");
}
