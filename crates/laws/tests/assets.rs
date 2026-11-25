//! Assets bought in parts, the basis laws consume from them, and what a sale of one realizes.


use axiom_laws::{Outcome, PartKind, Realization};
use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

/// A kind of thing whose law wears 10 USD from every part, every month.
const WIDGETS: &str = "base USD
use std
use us

kind widget : thing
  law wear
    each month
    consume 10 USD
    count 10 USD as wear

entity me : person
  born 1980-05-02
  filing single
  lives us
  checking : deposit
entity seller : org
entity buyer : org
entity agent : org
asset gadget : widget

opening 2025-01-01
  checking 1_000 USD

2025-01-10 checking -> seller 100 USD #purchase of gadget
2025-02-12 checking -> seller 50 USD #improvement of gadget
";

/// A rental home bought on 2024-12-18 for 120,000 USD, 20,000 of it land, and in service from 2025-01-15.
const HOUSE: &str = "base USD
use std
use us
use us/rental

entity me : person
  born 1980-05-02
  filing single
  lives us
  checking : deposit
entity seller : org
entity buyer : org
entity agent : org
asset house : rental-home
  in-service 2025-01-15
  land 20_000 USD

opening 2024-12-01
  checking 500_000 USD

2024-12-18 checking -> seller 120_000 USD #purchase of house
";

fn book(base: &str, journal: &str) -> axiom_model::Book {
    inline(&[("book.ax", &format!("{base}{journal}"))])
}

/// The widgets' book, with the resident living nowhere.
fn book_without_resident() -> axiom_model::Book {
    book(&WIDGETS.replace("  lives us\n", ""), "")
}

/// The basis taken, as (day, part, amount in dollars): the stream the adjusted basis is read from.
fn stream(book: &axiom_model::Book, outcome: &Outcome) -> Vec<(String, u32, String)> {
    outcome.consumed.iter().map(|c| (c.day.to_string(), c.part, c.amount.display(book.scale(book.base)).to_string())).collect()
}

fn dollars(book: &axiom_model::Book, q: axiom_core::Qty) -> String {
    q.display(book.scale(book.base)).to_string()
}

fn only_sale(outcome: &Outcome) -> Realization {
    assert_eq!(outcome.sales.len(), 1, "{:?}", outcome.sales);
    outcome.sales[0]
}

#[test]
fn a_law_that_consumes_takes_basis_from_each_part_from_its_own_month() {
    let book = book(WIDGETS, "");
    let (_, outcome) = run(&book, "2025-03-31");
    let wants = |day: &str, part: u32| (day.to_owned(), part, "10.00".to_owned());
    // The improvement of 12 February is asked about at the end of that month, and not at the end of January.
    let expected = [wants("2025-01-31", 0), wants("2025-02-28", 0), wants("2025-02-28", 1), wants("2025-03-31", 0), wants("2025-03-31", 1)];
    assert_eq!(stream(&book, &outcome), expected);
    assert_eq!(tally(&book, &outcome, 2025, "wear"), "50.00", "and what it counts is counted on the days it consumed");
    assert!(outcome.sales.is_empty());
}

#[test]
fn the_parts_an_asset_was_bought_in_are_those_bought_by_the_day_the_run_was_taken_to() {
    let book = book(WIDGETS, "");
    let gadget = book.place("gadget").unwrap();
    let (_, january) = run(&book, "2025-01-31");
    let [purchase] = january.parts(gadget) else { panic!("only the purchase by January: {:?}", january.assets) };
    assert_eq!((purchase.kind, purchase.day, purchase.in_service), (PartKind::Acquisition, day("2025-01-10"), day("2025-01-10")), "an asset that says no day goes into service when bought");
    let (_, march) = run(&book, "2025-03-31");
    assert_eq!(march.parts(gadget).iter().map(|p| (p.kind, p.day.to_string())).collect::<Vec<_>>(), [(PartKind::Acquisition, "2025-01-10".to_owned()), (PartKind::Improvement, "2025-02-12".to_owned())]);
    // With no entity living in a system there are no laws to run, and the parts are still said.
    let lonely = book_without_resident();
    let (_, outcome) = run(&lonely, "2025-03-31");
    assert_eq!(outcome.owner, None);
    assert_eq!(outcome.parts(lonely.place("gadget").unwrap()).len(), 2);
}

#[test]
fn a_sale_stops_the_consuming_and_realizes_what_the_basis_left_gained() {
    let sale = "2025-04-15 checking <- buyer 120 USD #sale of gadget\n2025-04-15 checking -> agent 5 USD #selling-cost of gadget\n";
    let book = book(WIDGETS, sale);
    let (_, outcome) = run(&book, "2025-04-30");
    // January to March for the purchase and February to March for the improvement, and the law is asked once more on
    // the day of the sale, about the days of April up to it: there is no end of April to ask on.
    let days: Vec<(String, u32)> = stream(&book, &outcome).into_iter().map(|(day, part, _)| (day, part)).collect();
    assert_eq!(days.last(), Some(&("2025-04-15".to_owned(), 1)));
    assert_eq!(days.len(), 7);
    assert_eq!(tally(&book, &outcome, 2025, "wear"), "70.00");
    let sold = only_sale(&outcome);
    assert_eq!((sold.sale.day, sold.acquired), (day("2025-04-15"), day("2025-01-10")));
    assert_eq!((dollars(&book, sold.sale.price), dollars(&book, sold.sale.costs), dollars(&book, sold.sale.realized())), ("120.00".into(), "5.00".into(), "115.00".into()));
    assert_eq!(dollars(&book, sold.basis), "80.00", "150.00 USD of two parts, less 70.00 USD consumed");
    assert_eq!(dollars(&book, sold.gain()), "35.00");
    assert_eq!(tally(&book, &outcome, 2025, "short-term-gains"), "35.00", "held three months");
    assert_eq!(outcome.tally(2025, "long-term-gains"), None);
    // The sale is behind the count: its first receipt.
    let counted = outcome.why(2025, "short-term-gains").next().unwrap();
    let row = counted.row.unwrap() as usize;
    assert_eq!((book.place_name(book.flows.from[row]), book.flows.day[row], counted.gain), ("buyer", day("2025-04-15"), None));
}

#[test]
fn a_law_cannot_consume_more_than_a_part_has_left() {
    let book = book(&WIDGETS.replace("consume 10 USD", "consume 60 USD"), "");
    let (_, outcome) = run(&book, "2025-03-31");
    let purchase: Vec<_> = stream(&book, &outcome).into_iter().filter(|(_, part, _)| *part == 0).map(|(day, _, amount)| (day, amount)).collect();
    assert_eq!(purchase, [("2025-01-31".to_owned(), "60.00".to_owned()), ("2025-02-28".to_owned(), "40.00".to_owned())], "the 100.00 USD the purchase cost and no more");
    let broke: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::Consume).collect();
    assert_eq!(broke.len(), 2, "said once for each part, not each month: {:?}", broke.iter().map(|d| &d.message).collect::<Vec<_>>());
    let d = broke[0];
    assert_eq!(d.severity, Severity::Error);
    assert_eq!(d.message, "law `wear` consumes 60.00 USD of the purchase of gadget, which had 40.00 USD of its basis left");
    assert!(d.notes.iter().any(|n| n.contains("the purchase cost 100.00 USD, and the laws had already consumed 60.00 USD of it")), "{:?}", d.notes);
}

#[test]
fn a_rental_home_sold_within_the_year_is_ordinary_income() {
    let book = book(HOUSE, "2025-06-20 checking <- buyer 150_000 USD #sale of house\n2025-06-20 checking -> agent 9_000 USD #selling-cost of house\n");
    let (_, outcome) = run(&book, "2025-12-31");
    // Mid-month: a half of January, February to May whole, a half of June: five months in all.
    assert_eq!(tally(&book, &outcome, 2025, "rental-depreciation"), "1515.15");
    let sold = only_sale(&outcome);
    assert_eq!(dollars(&book, sold.basis), "118484.85", "120,000.00 USD less the depreciation");
    assert_eq!((dollars(&book, sold.sale.realized()), dollars(&book, sold.gain())), ("141000.00".into(), "22515.15".into()));
    // Held under a year: `us` counted it short-term, and a rental is neither a capital asset nor a section 1231 asset (IRC
    // §1221(a)(2)), so the gain is income as it stands and nothing is left of it among the gains.
    assert_eq!(tally(&book, &outcome, 2025, "short-term-gains"), "0.00");
    assert_eq!(tally(&book, &outcome, 2025, "total-income"), "22515.15");
    assert_eq!(outcome.tally(2025, "long-term-gains"), None);
    assert_eq!(outcome.tally(2025, "rental-sales"), None);
    assert_eq!(outcome.consumed.last().map(|c| c.day), Some(day("2025-06-20")), "and none after the sale");
}

#[test]
fn a_rental_home_held_over_a_year_has_unrecaptured_section_1250_gain_up_to_its_depreciation() {
    let book = book(HOUSE, "2025-12-29 checking <- buyer 150_000 USD #sale of house\n2025-12-29 checking -> agent 9_000 USD #selling-cost of house\n");
    let (_, outcome) = run(&book, "2026-04-16");
    assert_eq!(tally(&book, &outcome, 2025, "rental-depreciation"), "3333.33", "eleven months of 100,000.00 USD over 27.5 years");
    let sold = only_sale(&outcome);
    assert_eq!(sold.sale.day.since(sold.acquired).to_string(), "1y11d", "held more than a year");
    assert_eq!((dollars(&book, sold.basis), dollars(&book, sold.gain())), ("116666.67".into(), "24333.33".into()));
    // The whole gain is a long-term gain; the depreciation is not ordinary income (straight-line building), only taxed at 25%.
    assert_eq!(tally(&book, &outcome, 2025, "long-term-gains"), "24333.33");
    assert_eq!(outcome.tally(2025, "short-term-gains"), None);
    assert_eq!(tally(&book, &outcome, 2025, "rental-sales"), "24333.33");
    assert_eq!(tally(&book, &outcome, 2025, "section-1250-gain"), "3333.33");
    assert_eq!(tally(&book, &outcome, 2025, "unrecaptured-gain"), "3333.33");
    assert_eq!(tally(&book, &outcome, 2025, "unrecaptured-rate-gain"), "3333.33");
    assert_eq!(tally(&book, &outcome, 2025, "net-long-term-gains"), "24333.33");
}

#[test]
fn the_depreciation_a_sale_reads_is_everything_the_laws_took_from_all_its_parts_in_every_year() {
    // A law of the project reads `depreciation` where a sale finds it: the house bought on 2024-12-18 and in service from
    // 2025-01-15, with a roof billed on 2025-09-15, sold on 2026-06-20.
    let taken = "law taken\n  on gain\n  count depreciation as taken\n  count gain as gained\n";
    let sale = "2025-09-15 checking -> seller 14_200 USD #improvement of house\n2026-06-20 checking <- buyer 150_000 USD #sale of house\n";
    let book = book(&format!("{HOUSE}{taken}"), sale);
    let (_, outcome) = run(&book, "2026-12-31");
    // The building: 100,000.00 USD over 660 half months, 34 of them by the sale (a half of January 2025, the 16 months after it,
    // and a half of June 2026 for the month of the sale): 5,151.52 USD. The roof: 14,200.00 USD, from September 2025 to the
    // month of the sale, 9 months and the half of the first and of the last in 18 half months: 387.27 USD.
    assert_eq!(tally(&book, &outcome, 2026, "taken"), "5538.79");
    let consumed: axiom_core::Qty = outcome.consumed.iter().map(|c| c.amount).sum();
    assert_eq!(dollars(&book, consumed), "5538.79", "the parts' consumption, the 2025 months included");
    assert_eq!(dollars(&book, only_sale(&outcome).basis), "128661.21", "134,200.00 USD of cost less the same");
    assert_eq!(tally(&book, &outcome, 2026, "gained"), "21338.79", "150,000.00 USD less that basis");
}

#[test]
fn the_depreciation_of_a_sale_is_known_to_the_laws_of_gains_alone() {
    let (_, diagnostics) = axiom_laws::compile(&book(HOUSE, "law probe\n  on in\n  count depreciation as probe\n"));
    let d = errors(&diagnostics)[0];
    assert!(d.message.contains("`depreciation` is known only to `on gain` laws"), "{}", d.message);
}

#[test]
fn the_depreciation_of_a_lot_is_not_known_a_lot_is_not_an_asset_with_parts() {
    // A withdrawal from a place that holds money is a gain too, and the law that asks it for its depreciation is told so once.
    let plan = "kind plan : asset\n  basis cost\n  select prorata\n  law probe\n    on gain\n    count depreciation as probe\n    count gain as gained\n";
    let book = inline(&[("book.ax", &format!("base USD\nuse std\nuse us\n{plan}entity me : person\n  born 1980-05-02\n  filing single\n  lives us\n  checking : deposit\n  college : plan\nopening 2026-01-01\n  college 1_500 USD basis 1_000 USD since 2024-01-01\n2026-02-04 college -> checking 600 USD\n"))]);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(outcome.tally(2026, "probe"), None);
    assert_eq!(tally(&book, &outcome, 2026, "gained"), "200.00", "and the rest of the law is asked");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.as_str()).collect();
    assert_eq!(faults, ["law `probe` could not be figured for 2026: this is not known on this occasion"]);
}

#[test]
fn what_it_cost_to_sell_is_netted_only_when_it_is_paid_by_the_day_of_the_sale() {
    let gross = book(HOUSE, "2025-12-29 checking <- buyer 150_000 USD #sale of house\n");
    let (_, outcome) = run(&gross, "2025-12-31");
    assert_eq!((dollars(&gross, only_sale(&outcome).sale.realized()), dollars(&gross, only_sale(&outcome).gain())), ("150000.00".into(), "33333.33".into()));
    let early = book(HOUSE, "2025-12-20 checking -> agent 2_000 USD #selling-cost of house\n2025-12-29 checking <- buyer 150_000 USD #sale of house\n2026-01-05 checking -> agent 500 USD #selling-cost of house\n");
    let (_, outcome) = run(&early, "2026-01-31");
    assert_eq!(dollars(&early, only_sale(&outcome).sale.costs), "2000.00", "paid before the closing counts; paid after does not");
    let late: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::AfterSale).collect();
    assert_eq!(late.len(), 1, "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert_eq!(late[0].severity, Severity::Warning);
    assert_eq!(late[0].message, "house was sold on 2025-12-29, so this cost of selling on 2026-01-05 is not counted in the sale");
}

#[test]
fn a_second_receipt_after_the_sale_is_said_not_added() {
    let book = book(HOUSE, "2025-12-29 checking <- buyer 150_000 USD #sale of house\n2026-01-10 checking <- buyer 1_000 USD #sale of house\n");
    let (_, outcome) = run(&book, "2026-01-31");
    assert_eq!(dollars(&book, only_sale(&outcome).sale.price), "150000.00");
    let late: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::AfterSale).map(|d| d.message.as_str()).collect();
    assert_eq!(late, ["house was sold on 2025-12-29, so this receipt on 2026-01-10 is not counted in the sale"]);
}

#[test]
fn a_house_not_yet_sold_is_still_depreciating_and_has_no_gain() {
    let book = book(HOUSE, "2025-12-29 checking <- buyer 150_000 USD #sale of house\n");
    let (_, outcome) = run(&book, "2025-06-30");
    assert!(outcome.sales.is_empty());
    // January to June: a half month and five whole ones.
    assert_eq!(tally(&book, &outcome, 2025, "rental-depreciation"), "1666.67");
    assert_eq!(outcome.consumed.last().map(|c| c.day), Some(day("2025-06-30")));
    assert_eq!(outcome.tally(2025, "short-term-gains"), None);
}

#[test]
fn a_house_that_is_not_in_service_yet_consumes_nothing() {
    let book = book(&HOUSE.replace("2025-01-15", "2026-02-01"), "");
    let (_, outcome) = run(&book, "2025-12-31");
    assert!(outcome.consumed.is_empty() && outcome.tally(2025, "rental-depreciation").is_none());
}

#[test]
fn straight_line_in_any_each_law_recovers_a_cost_on_the_cumulative_curve() {
    // 1,200.00 USD over 12 months from January, a half month in the first.
    let book = book(WIDGETS, "law amortize\n  each month\n  count straight-line(1_200 USD, 12m, 2025-01-01, month, mid-month) as amortized\n");
    let (_, outcome) = run(&book, "2026-01-31");
    assert_eq!(tally(&book, &outcome, 2025, "amortized"), "1150.00", "23 half months of 24");
    assert_eq!(tally(&book, &outcome, 2026, "amortized"), "50.00", "and the half month left, in the thirteenth");
}
