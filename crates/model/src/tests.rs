use axiom_core::{Day, Id, Qty, Ratio, Span as Length};
use axiom_engine::{Admit, Modality, Order, Place, Positions};
use axiom_syntax::{Code, Severity};

use crate::{Book, Carry, Contract, Gain, ME, Payments, Realized, Rule, Select, Source, State, Taking, Value, Verdict};

/// The first contract a book declares.
const FIRST: Id<Contract> = Id::new(0);

/// The payments of the first contract's loan.
fn payments(book: &Book) -> &Payments {
    book.unfolds[FIRST].payments.as_ref().unwrap()
}

fn day(s: &str) -> Day {
    Day::parse(s.as_bytes()).unwrap()
}

fn book(files: &[(&str, &str)]) -> Book {
    let sources: Vec<Source<'_>> = files.iter().map(|&(path, text)| Source { path, text }).collect();
    Book::read(&sources)
}

fn errors(book: &Book) -> Vec<String> {
    book.diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.clone()).collect()
}

const FIRST_STEPS: &str = "base USD
use std

entity me : person
entity acme : employer
entity trader-joes : grocer
entity chase : bank
  checking : deposit

2026-01-15 checking <- acme         3_200 USD
2026-01-18 checking -> trader-joes  84.20 USD
2026-01-31 checking =  3_115.80 USD
";

#[test]
fn first_steps_balance_and_their_purposes_are_inferred() {
    let book = book(&[("first.ax", FIRST_STEPS)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let checking = book.place("checking").unwrap();
    let usd = book.unit("USD").unwrap();
    let actual = Positions::new(&book.flows, Admit::ACTUAL);
    assert_eq!(actual.balance(checking, usd, day("2026-01-31")), Qty(311_580));
    let wages = book.purpose("wages").unwrap();
    let groceries = book.purpose("groceries").unwrap();
    assert_eq!(book.flows.purpose, [wages, groceries], "an employer pays wages; a grocer is paid for groceries");
    assert_eq!(book.frontier, day("2026-01-31"));
}

#[test]
fn a_month_file_dates_its_short_days_and_a_hole_is_solved() {
    let accounts = "base USD\nentity chase : bank\n  checking : deposit\n  cash : cash\nentity cafe #dining\nentity plumber #repair\n";
    let feb = "/// The ATM amount is inferred from the two checking statements.
opening 01
  checking 1_000 USD
01 checking = 1_000 USD
05 checking -> plumber (350 USD) ^check-1041
10 checking -> cash ? USD
12 ^check-1041 settled
14 cash -> cafe 12.50 USD
14 checking = 450 USD
";
    let book = book(&[("accounts.ax", accounts), ("journal/2026/02.ax", feb)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let (checking, cash) = (book.place("checking").unwrap(), book.place("cash").unwrap());
    let usd = book.unit("USD").unwrap();
    let actual = Positions::new(&book.flows, Admit::ACTUAL);
    assert_eq!(actual.balance(cash, usd, day("2026-02-14")), Qty(18_750), "200 USD from the ATM, 12.50 spent");
    assert_eq!(actual.balance(checking, usd, day("2026-02-11")), Qty(80_000), "the check had not cleared");
    let committed = Positions::new(&book.flows, Admit::COMMITTED);
    assert_eq!(committed.balance(checking, usd, day("2026-02-06")), Qty(65_000), "but it was already spent");
}

#[test]
fn a_statement_that_disagrees_points_at_what_explains_it() {
    let text = "base USD\nentity chase : bank\n  checking : deposit\nentity cafe #dining\n
opening 2026-03-01
  checking 500 USD
2026-03-01 checking = 500 USD
2026-03-02 checking -> cafe 27.60 USD
2026-03-03 checking -> cafe 27.60 USD
2026-03-31 checking = 472.40 USD
";
    let book = book(&[("march.ax", text)]);
    let d = book.diagnostics.iter().find(|d| d.code == Code::Statement).expect("a mismatch");
    assert_eq!(d.message, "checking holds 444.80 USD at the end of 2026-03-31, and the statement says 472.40 USD");
    assert!(d.labels.iter().any(|l| l.text.contains("written twice")), "{d:#?}");
    assert!(d.notes[0].contains("agreed with its statement of 2026-03-01"), "{:?}", d.notes);
    assert_eq!(d.helps[0].edits[0].text, " !");
    assert_eq!(book.verdicts, [Verdict::Agreed, Verdict::Disagreed { by: Qty(-2_760) }], "the books are 27.60 USD below the second statement");
}

#[test]
fn an_accepted_gap_is_booked_to_the_unknown_party() {
    let text = "base USD\nentity chase : bank\n  checking : deposit\n
opening 2026-03-01
  checking 500 USD
2026-03-31 checking = 472.40 USD !
2026-04-30 checking = 472.40 USD
";
    let book = book(&[("march.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert!(book.diagnostics.iter().any(|d| d.code == Code::Gap));
    assert_eq!(book.verdicts, [Verdict::Accepted { by: Qty(2_760) }, Verdict::Agreed], "27.60 USD above the first statement, accepted; the next agrees once it is booked");
}

#[test]
fn a_statement_beside_a_hole_no_statement_settles_is_not_judged() {
    let text = "base USD\nentity chase : bank\n  checking : deposit\n  cash : cash\n
2026-03-01 checking = 1_000 USD
2026-03-02 checking -> cash ? USD
2026-03-03 checking -> cash ? USD
2026-03-31 checking = 700 USD
";
    let book = book(&[("march.ax", text)]);
    assert!(book.diagnostics.iter().any(|d| d.code == Code::UnknownAmount));
    assert_eq!(book.verdicts.last(), Some(&Verdict::Unsolved), "two unknowns share one statement, so it settles neither");
}

#[test]
fn a_budget_overspent_names_the_flow_that_crossed_it() {
    let text = "base USD\nentity chase : bank\n  checking : deposit\nentity kroger : grocer\nbudget groceries 100 USD monthly
2026-03-02 checking -> kroger 60 USD
2026-03-09 checking -> kroger 30 USD
2026-03-16 checking -> kroger (25 USD) ^check-7
2026-04-02 checking -> kroger 60 USD
";
    let book = book(&[("march.ax", text)]);
    let warnings: Vec<_> = book.diagnostics.iter().filter(|d| d.code == Code::Budget).collect();
    assert_eq!(warnings.len(), 1, "April is within its budget");
    assert_eq!(warnings[0].message, "groceries: 115.00 USD spent in 2026-03, 15.00 USD over its budget of 100.00 USD");
    assert!(warnings[0].primary().unwrap().text.contains("crossed it, on 2026-03-16"), "a written check counts against a budget");
}

#[test]
fn names_that_do_not_exist_get_their_nearest_as_a_fix() {
    let text = "base USD\nentity chase : bank\n  checking : deposit\nentity trader-joes : grocer\n2026-01-18 checking -> trader-joe 84.20 USD\n2026-01-19 checking -> trader-joes 84.20 USB\n";
    let book = book(&[("j.ax", text)]);
    let d = &book.diagnostics[0];
    assert_eq!(d.message, "no place is called `trader-joe`");
    assert_eq!(d.helps[0].message, "did you mean `trader-joes`?");
    assert_eq!(book.diagnostics[1].message, "no commodity is called `USB`");
    assert_eq!(book.diagnostics[1].helps[0].message, "did you mean `USD`?");
}

#[test]
fn a_split_carves_its_legs_and_the_rest_goes_where_it_says() {
    let text = "base USD\nentity me : person\n  checking : deposit\n  retirement : deposit\nentity acme : employer\nentity irs : tax-authority
2026-02-13 me <- acme 8_000 USD
  -> retirement 800 USD #pre-tax-deferral
  -> irs 880 USD
  -> checking ...
";
    let book = book(&[("j.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let actual = Positions::new(&book.flows, Admit::ACTUAL);
    let usd = book.unit("USD").unwrap();
    assert_eq!(actual.balance(book.place("checking").unwrap(), usd, day("2026-02-13")), Qty(632_000));
    assert_eq!(actual.balance(book.place("me").unwrap(), usd, day("2026-02-13")), Qty(0));
}

#[test]
fn each_stretch_between_statements_is_judged_on_its_own() {
    let text = "base USD\nentity chase : bank\n  checking : deposit\nentity kroger : grocer\nentity cafe #dining\n
2026-03-01 checking = 1_000 USD
2026-03-02 checking -> kroger 82.40 USD
2026-03-10 checking = 915.80 USD
2026-03-12 checking -> cafe 30 USD
2026-03-20 checking = 885.80 USD
";
    let book = book(&[("march.ax", text)]);
    let codes: Vec<Code> = book.diagnostics.iter().map(|d| d.code).collect();
    assert_eq!(codes, [Code::Unopened, Code::Statement], "the second stretch agrees once read from its own statement: {:#?}", book.diagnostics);
    let opening = &book.diagnostics[0];
    assert_eq!(opening.helps[0].edits[0].text, "opening 2026-03-01\n  checking 1_000.00 USD\n");
    let swapped = &book.diagnostics[1];
    assert!(swapped.labels.iter().any(|l| l.text == "82.40 USD: if it was 84.20 USD, two digits swapped"), "{swapped:#?}");
}

#[test]
fn a_line_with_an_error_is_named_by_the_statement_it_upsets() {
    let text = "base USD\nentity chase : bank\n  checking : deposit\nentity cafe #dining\n
opening 2026-03-01
  checking 100 USD
2026-03-05 checking -> cafe $12.50
2026-03-31 checking = 87.50 USD
";
    let book = book(&[("march.ax", text)]);
    let symbol = book.diagnostics.iter().find(|d| d.code == Code::Amount).unwrap();
    assert_eq!(symbol.helps[0].edits[0].text, "12.50 USD");
    let statement = book.diagnostics.iter().find(|d| d.code == Code::Statement).unwrap();
    assert!(statement.labels.iter().any(|l| l.text.contains("has an error above")));
}

const GARAGE: &str = "base USD
use std

entity me : person
entity chase : bank
  checking : deposit
entity lender : lender
entity roofer : contractor
entity tenant-a : tenant
entity brightwave : client
entity buyer : org
purpose business-mile
kind rental-home : property
  has in-service date
  has land amount
asset house : rental-home
  in-service 2025-01-15
  land 75_370 USD
asset car : vehicle
";

/// The garage's declarations and then `rest`, read as one book.
fn garage(rest: &str) -> Book {
    book(&[("garage.ax", &format!("{GARAGE}{rest}"))])
}

#[test]
fn an_asset_is_a_place_of_the_owners_with_properties_its_kind_gives_it() {
    let book = garage("");
    assert_eq!(errors(&book), Vec::<String>::new());
    let house = book.place("house").unwrap();
    assert!(book.is_asset(house) && book.owned(house));
    assert_eq!(book.places[house.0 as usize].class, crate::Class::Asset);
    let slot = |name: &str| book.slot(house, book.word(name).unwrap()).map(|prop| prop.value);
    assert_eq!(slot("land"), Some(Value::Amount(Qty(7_537_000), book.unit("USD").unwrap())), "an amount is kept at its commodity's scale");
    assert_eq!(slot("in-service"), Some(Value::Day(day("2025-01-15"))));
    assert!(!book.is_asset(book.place("checking").unwrap()));
}

#[test]
fn an_asset_property_is_held_to_its_kinds_slots() {
    let book = garage("asset barn : rental-home\n  in-service someday\n  roof new\n");
    assert_eq!(errors(&book), ["`in-service someday`: not a date: write it `2026-03-15`", "a rental-home has no `roof`"]);
}

#[test]
fn an_asset_of_no_kind_or_of_a_kind_of_party_or_account_is_said() {
    let book = garage("asset shed\nasset lessor : bank\nasset savings : deposit\nasset boat : yacht\n");
    let messages: Vec<_> = book.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(messages, ["`shed` is an asset of what kind?", "`bank` is not a kind of thing, and an asset is one", "`deposit` is not a kind of thing, and an asset is one", "no kind is called `yacht`"]);
    assert!(book.diagnostics[0].helps[0].message.contains("`vehicle`"), "{:?}", book.diagnostics[0].helps);
    let party = &book.diagnostics[1].helps[0];
    assert_eq!((party.message.as_str(), party.edits[0].text.as_str()), ("a bank is a party: declare it `entity`", "entity"));
    assert_eq!(book.diagnostics[2].helps[0].edits[0].text, "account");
}

#[test]
fn an_opening_gives_an_asset_its_basis_and_the_day_it_was_bought() {
    let book = garage("opening 2025-01-01\n  house basis 540_000 USD since 2023-06-15\n  checking 1_000 USD since 2024-02-01\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    let house = book.place("house").unwrap();
    let bought = |place| book.acquisitions.iter().find(|a| a.place == place).map(|a| (a.day, a.units, a.basis));
    assert_eq!(bought(house), Some((day("2023-06-15"), Qty(54_000_000), Qty(54_000_000))));
    assert_eq!(bought(book.place("checking").unwrap()).map(|a| a.0), Some(day("2024-02-01")), "`since` dates what any opening records");
    assert_eq!(book.flows.len(), 1, "an asset holds no amount, so its opening moves nothing");
}

#[test]
fn an_asset_opening_without_a_basis_is_told_to_write_one() {
    let book = garage("opening 2025-01-01\n  house 540_000 USD\n  car\n");
    let found: Vec<_> = book.diagnostics.iter().filter(|d| d.code == Code::Opening).collect();
    assert_eq!(found[0].message, "`house` is an asset, and an opening says what it cost");
    let insertion = &found[0].helps[0].edits[0];
    assert_eq!((insertion.text.as_str(), insertion.span.start), ("basis ", found[0].primary().unwrap().span.start));
    assert!(found[1].helps[0].message.contains("house basis 540_000 USD since 2023-06-15") || found[1].helps[0].message.contains("car basis 540_000 USD since 2023-06-15"), "{:?}", found[1].helps);
    let book = garage("opening 2025-01-01\n  house basis 540_000 USD since\n");
    assert_eq!(book.diagnostics[0].message, "since when?");
}

#[test]
fn a_line_of_an_asset_says_so_on_every_row_it_makes() {
    let text = "2025-03-01 checking <- tenant-a 2_400 USD #rent of house
  -> roofer 240 USD #repair of house
  -> lender 100 USD
2025-03-02 checking -> lender 2_019.18 USD #interest of house
2025-03-03 checking -> lender 40 USD #interest
";
    let book = garage(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    let house = book.place("house");
    let of: Vec<_> = (0..book.flows.len()).map(|row| book.line(row).of).collect();
    assert_eq!(of, [house, house, None, house, None], "a leg is of an asset when it says so, not because the flow does");
}

#[test]
fn a_contract_term_is_of_an_asset_in_every_occurrence_kept_or_planned() {
    let text = "contract rental with tenant-a
  2_400 USD monthly on 1 into checking #rent of house
2025-02-01 rental
2025-03-01 rental
";
    let book = garage(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    let planned = (0..book.flows.len()).filter(|&row| book.flows.modality[row] == axiom_engine::Modality::Planned).count();
    assert!(planned > 0);
    assert!((0..book.flows.len()).all(|row| book.line(row).of == book.place("house")));
}

#[test]
fn what_the_owner_pays_for_an_asset_under_capital_is_part_of_what_it_cost() {
    let text = "2025-03-02 checking -> roofer 14_200 USD #improvement of house
2025-03-03 checking -> roofer 96 USD #repair of house
2025-03-04 checking <- buyer 431_500 USD #sale of house
2025-03-05 checking -> roofer 80 USD #improvement
";
    let book = garage(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    let lots: Vec<_> = book.acquisitions.iter().map(|a| (book.place_name(a.place), a.day, a.units, a.basis)).collect();
    assert_eq!(lots, [("house", day("2025-03-02"), Qty(1_420_000), Qty(1_420_000))], "a repair is spent, a sale is proceeds, and a cost of nothing is of no asset");
}

#[test]
fn a_bill_for_an_asset_is_a_cost_of_it_the_day_it_is_owed_and_its_payment_is_not_a_second() {
    let text = "2025-03-05 me owes roofer ^inv-1 due 30d
  9_000 USD #improvement of house
2025-03-20 checking -> roofer 9_000 USD ^inv-1
";
    let book = garage(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    let lots: Vec<_> = book.acquisitions.iter().map(|a| (book.place_name(a.place), a.day, a.basis)).collect();
    // The work was done when it was billed: that is the day the part goes into service, and depreciation counts from it.
    assert_eq!(lots, [("house", day("2025-03-05"), Qty(900_000))]);
    assert_eq!(book.line(0).of, book.place("house"), "the payment is of the asset its bill was");
}

#[test]
fn an_of_that_names_no_asset_is_said_with_the_assets_there_are() {
    let book = garage("2025-03-02 checking -> roofer 96 USD #repair of hosue\n2025-03-03 checking -> roofer 96 USD #repair of checking\n2025-03-04 checking -> roofer 96 USD #repair of\n");
    assert_eq!(errors(&book), ["no asset is called `hosue`", "`checking` is not an asset", "`of` what?"]);
    assert_eq!(book.diagnostics[0].helps[0].message, "did you mean `house`?");
    let not = &book.diagnostics[1];
    assert_eq!(not.helps[0].message, "the assets here are `house`, `car`");
    assert_eq!(not.labels[0].text, "not declared with `asset`");
    assert!(book.diagnostics[2].helps[0].message.contains("#repair of house"), "{:?}", book.diagnostics[2].helps);
    let leg = garage("2025-03-01 checking <- tenant-a 2_400 USD\n  -> roofer 240 USD #repair of hose\n");
    assert_eq!(errors(&leg), ["no asset is called `hose`"]);
    let term = garage("contract rental with tenant-a\n  2_400 USD monthly on 1 into checking #rent of checking\n");
    assert_eq!(errors(&term), ["`rental` promises nothing", "`checking` is not an asset"], "a term that is not read is no term");
}

#[test]
fn a_use_of_an_asset_moves_nothing_and_is_valued_at_the_measures_rate() {
    let text = "2025-01-01 MI = 0.70 USD
2025-01-22 car used 34 MI #business-mile for brightwave
2025-02-03 car used 10 MI
";
    let book = garage(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert!(book.flows.is_empty(), "a use moves no money");
    let (first, second) = (book.measures[0], book.measures[1]);
    assert_eq!((first.asset, first.units, first.unit), (book.place("car").unwrap(), Qty(3_400), book.unit("MI").unwrap()));
    assert_eq!((first.purpose, first.party), (book.purpose("business-mile").unwrap(), book.place("brightwave")));
    assert_eq!((second.purpose.0, second.party), (0, None));
    assert_eq!(book.value(first.units, first.unit, first.day), Some(Qty(2_380)));
}

#[test]
fn a_use_of_a_commodity_that_is_not_a_measure_names_the_measures() {
    let book = garage("commodity VTI : fund\n2025-01-22 car used 34 USD\n2025-01-23 car used 34 VTI\n2025-01-24 car used 34 MJ\n");
    let messages: Vec<_> = book.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(messages, ["`USD` is not a measure, and only a measure is used", "`VTI` is not a measure, and only a measure is used", "no commodity is called `MJ`"]);
    assert_eq!(book.diagnostics[0].labels[0].text, "a commodity that is held, not used");
    assert!(book.diagnostics[0].helps[0].message.starts_with("the measures here are `HR`, `MI`"), "{:?}", book.diagnostics[0].helps);
}

#[test]
fn a_use_of_what_is_not_an_asset_is_said() {
    let book = garage("2025-01-22 checking used 34 MI\n2025-01-23 cra used 34 MI\n");
    assert_eq!(errors(&book), ["`checking` is not an asset", "no asset is called `cra`"]);
    assert!(book.diagnostics[0].notes[0].contains("car used 34 MI"), "{:?}", book.diagnostics[0].notes);
    assert_eq!(book.diagnostics[1].helps[0].message, "did you mean `car`?");
}

#[test]
fn a_use_with_no_amount_or_with_trailing_words_is_said_where_it_goes_wrong() {
    let book = garage("2025-01-22 car used\n2025-01-23 car used #business-mile\n2025-01-24 car used ? MI\n2025-01-25 car used (3 MI)\n2025-01-26 car used 3 MI for\n2025-01-27 car used 3 MI tomorrow\n");
    let messages: Vec<_> = book.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(messages, ["`car` was used for how much?", "`car` was used for how much?", "a use says how much", "a use is not pending", "for whom?", "`tomorrow` is not read after a use"]);
    assert_eq!(book.diagnostics[1].labels[0].text, "expected an amount of a measure");
    assert!(book.diagnostics[0].helps[0].message.starts_with("`car used 34 HR`"), "{:?}", book.diagnostics[0].helps);
}

#[test]
fn a_withdrawal_realizes_against_the_day_an_opening_says_the_money_went_in() {
    let text = "base USD\nuse std\nkind plan : asset\n  basis cost\nentity chase : bank\n  checking : deposit\n  college : plan
opening 2025-01-01
  college 8_500 USD basis 6_300 USD since 2019-01-01
2025-06-01 college -> checking 500 USD
";
    let book = book(&[("plan.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let gain = &book.gains[0];
    assert_eq!((gain.acquired, gain.taking, gain.long), (day("2019-01-01"), Taking::Withdrawn, true));
    assert_eq!((gain.basis, gain.proceeds), (Qty(37_059), Qty(50_000)));
}

#[test]
fn a_cost_in_another_commodity_is_counted_at_its_price_or_said_to_have_none() {
    let book = garage("2025-03-01 EUR = 1.10 USD\n2025-03-02 checking -> roofer 50 EUR #improvement of house\n2025-03-03 checking -> roofer 50 GBP #improvement of house\n");
    assert_eq!(errors(&book), ["GBP has no price in USD by 2025-03-03, so what it cost the asset is unknown"]);
    let (units, basis) = (book.acquisitions[0].units, book.acquisitions[0].basis);
    assert_eq!((book.show(units, book.unit("EUR").unwrap()), book.show(basis, book.base)), ("50.00 EUR".to_owned(), "55.00 USD".to_owned()));
    assert!(book.diagnostics[0].helps[0].message.contains("2025-03-03 GBP = PRICE USD"), "{:?}", book.diagnostics[0].helps);
}

// ─── Contract terms ──────────────────────────────────────────────────────────

/// The rows of `modality` on a day, as (from, to, amount), in the order they were made.
fn rows_on(book: &Book, on: &str, modality: Modality) -> Vec<(String, String, Qty)> {
    let f = &book.flows;
    (0..f.len()).filter(|&i| f.day[i] == day(on) && f.modality[i] == modality).map(|i| (book.place_name(f.from[i]).to_owned(), book.place_name(f.to[i]).to_owned(), f.amount[i])).collect()
}

/// The garage, with a second bank and `rest`, read as one book.
fn terms(rest: &str) -> Book {
    garage(&format!("entity ally : bank\n  savings : deposit\n  vault : deposit\n{rest}"))
}

fn messages(book: &Book) -> Vec<&str> {
    book.diagnostics.iter().map(|d| d.message.as_str()).collect()
}

#[test]
fn twice_monthly_on_two_days_is_two_occurrences_a_month() {
    let book = terms("contract paycheck with brightwave\n  1_000 USD twice monthly on 15, last into checking #wages\n  from 2026-01-01\n2026-01-15 paycheck\n2026-01-31 paycheck\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    let dues: Vec<String> = book.occurrences.iter().take(5).map(|o| o.due.to_string()).collect();
    assert_eq!(dues, ["2026-01-15", "2026-01-31", "2026-02-15", "2026-02-28", "2026-03-15"]);
    assert_eq!(book.occurrences.iter().filter(|o| o.state.keeper().is_some()).count(), 2);
}

#[test]
fn a_leg_may_be_a_share_of_the_whole_and_the_rest_takes_what_is_left() {
    let book = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> savings 6% #pre-tax-deferral\n  -> vault 184.20 USD\n  -> checking ...\n2026-01-15 job\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-01-15", Modality::Actual), [("brightwave", "me", 460_000), ("me", "savings", 27_600), ("me", "vault", 18_420), ("me", "checking", 413_980)].map(|(f, t, q)| (f.to_owned(), t.to_owned(), Qty(q))));
    let flow = terms("2026-01-15 checking <- brightwave 1_000 USD\n  -> savings 33.3333%\n  -> vault ...\n");
    assert_eq!(errors(&flow), Vec::<String>::new(), "a flow's legs are shares as well");
    assert_eq!(rows_on(&flow, "2026-01-15", Modality::Actual)[1].2, Qty(33_333));
}

#[test]
fn a_leg_says_its_own_tie_code_and_days_and_is_its_flows_where_it_says_none() {
    let book = terms("entity studio : envelope\n2026-01-15 me <- brightwave 1_000 USD ^invoice-7 for 2026-01\n  -> vault 100 USD for studio ^tax-1 for 2026-02\n  -> savings 200 USD\n  -> checking ...\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    let (january, february) = ((day("2026-01-01"), day("2026-01-31")), (day("2026-02-01"), day("2026-02-28")));
    let rows = 0..book.flows.len();
    let ties: Vec<Option<&str>> = rows.clone().map(|i| Some(book.flows.tie[i]).filter(|&tie| tie != Place::NONE).map(|tie| book.place_name(tie))).collect();
    let codes: Vec<&str> = rows.clone().map(|i| book.codes[book.line(i).code.unwrap() as usize].as_str()).collect();
    let covers: Vec<Option<(Day, Day)>> = rows.map(|i| book.line(i).covers).collect();
    assert_eq!(ties, [None, Some("studio"), None, None]);
    assert_eq!(codes, ["invoice-7", "tax-1", "invoice-7", "invoice-7"]);
    assert_eq!(covers, [Some(january), Some(february), Some(january), Some(january)]);
    let word = terms("2026-01-15 me <- brightwave 1_000 USD\n  -> vault 100 USD @ 5 USD\n");
    assert_eq!(errors(&word), ["`@` is not read after a leg's amount"]);
    let term = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> savings 6% ^stub\n");
    assert_eq!(errors(&term), ["a contract's leg carries no `^code`"]);
}

#[test]
fn a_share_is_more_than_nothing_and_at_most_all_and_the_legs_cannot_take_more_than_the_whole() {
    let book = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> savings 150%\n");
    assert_eq!(errors(&book), ["`150%` is not a share"]);
    assert_eq!(book.diagnostics[0].labels[0].text, "more than nothing, and at most all");
    let over = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> savings 60%\n  -> vault 60%\n");
    assert_eq!(errors(&over), ["the legs take 5_520.00 USD of 4_600.00 USD"]);
}

#[test]
fn an_also_adds_a_fixed_flow_from_where_the_term_is_paid() {
    let book = terms("contract rent with lender\n  900 USD monthly on 1 from checking #rent\n  also -> savings 50 USD #contribution\n  also ally -> vault 5 USD\n2026-01-01 rent\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-01-01", Modality::Actual), [("checking", "lender", 90_000), ("checking", "savings", 5_000), ("ally", "vault", 500)].map(|(f, t, q)| (f.to_owned(), t.to_owned(), Qty(q))));
}

#[test]
fn an_employers_match_follows_what_the_paycheck_put_in_up_to_a_cap() {
    let pay = |cap: &str| terms(&format!("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> savings 6% #pre-tax-deferral\n  -> checking ...\n  also brightwave -> savings 50% of ([savings] up to {cap} of amount) #contribution\n2026-01-15 job\n"));
    assert_eq!(errors(&pay("6%")), Vec::<String>::new());
    let rows = rows_on(&pay("6%"), "2026-01-15", Modality::Actual);
    assert_eq!(rows.last().unwrap(), &("brightwave".to_owned(), "savings".to_owned(), Qty(13_800)), "half of the 276.00 put in");
    let capped = rows_on(&pay("3%"), "2026-01-15", Modality::Actual);
    assert_eq!(capped.last().unwrap().2, Qty(6_900), "half of the 3% that counts, 138.00");
    let none = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> checking ...\n  also brightwave -> savings 50% of ([savings] up to 6% of amount)\n2026-01-15 job\n");
    assert_eq!(rows_on(&none, "2026-01-15", Modality::Actual).len(), 2, "nothing put in is nothing to match");
}

#[test]
fn an_also_that_is_not_read_says_where_it_goes_wrong() {
    let book = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  also savings 5 USD\n  also -> savings 50% of (savings up to 6% of amount)\n  also -> savings 150% of ([savings] up to 6% of amount)\n  also -> savings 5 EUR\n  also -> savings 5 USD tomorrow\n");
    let labels: Vec<&str> = book.diagnostics.iter().map(|d| d.labels[0].text.as_str()).collect();
    assert_eq!(labels, ["no `->` after it", "expected `[`, and `savings`", "more than nothing, and at most all", "EUR", "not read"]);
    assert_eq!(book.diagnostics[1].message, "a match is written `40% of ([alex-401k] up to 10% of amount)`");
    assert!(book.diagnostics[0].helps[0].message.contains("also [SOURCE] -> TARGET"), "{:?}", book.diagnostics[0].helps);
}

#[test]
fn a_deposit_is_paid_in_with_the_first_occurrence_and_owed_back_when_it_falls_due() {
    let text = "contract lease with tenant-a\n  2_400 USD monthly on 1 into checking #rent of house\n  deposit 2_400 USD into vault due 2026-06-30\n  from 2026-01-01\n  until 2026-05-31\n2026-01-03 lease\n2026-02-02 lease\n2026-02-28 vault = 2_400 USD\n";
    let book = terms(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-01-03", Modality::Actual), [("tenant-a", "checking", 240_000), ("tenant-a", "vault", 240_000)].map(|(f, t, q)| (f.to_owned(), t.to_owned(), Qty(q))));
    assert_eq!(rows_on(&book, "2026-02-02", Modality::Actual).len(), 1, "only the first occurrence brings it");
    let (tenant, vault) = (book.place("tenant-a").unwrap(), book.place("vault").unwrap());
    let deposit = (0..book.flows.len()).find(|&i| book.flows.to[i] == vault).unwrap();
    assert_eq!(book.flows.tie[deposit], tenant, "held for the tenant, not the owner's to spend");
    let claim = &book.claims[0];
    assert_eq!((claim.debtor, claim.creditor, claim.amount, claim.due), (crate::ME, tenant, Qty(240_000), Some(day("2026-06-30"))));
    let returned = rows_on(&book, "2026-06-30", Modality::Planned);
    assert_eq!(returned, [("vault".to_owned(), "tenant-a".to_owned(), Qty(240_000))], "owed back from where it is held, on the day it says");
}

#[test]
fn a_deposit_the_owner_keeps_is_a_release_for_me_and_what_is_owed_back_falls_by_it() {
    let text = "contract lease with tenant-a\n  2_400 USD monthly on 1 into checking #rent of house\n  deposit 2_400 USD into vault due 2026-06-30\n  from 2026-01-01\n  until 2026-05-31\n2026-01-03 lease\n2026-02-01 vault -> tenant-a 2_050 USD\n2026-02-01 vault -> checking 100 USD\n2026-02-02 vault -> checking 250 USD for me\n2026-02-28 me owes tenant-a = 100 USD\n";
    let book = terms(text);
    assert_eq!(errors(&book), Vec::<String>::new(), "a transfer between the owner's places leaves it owed; a release for me does not");
    let claim = &book.claims[0];
    assert_eq!((claim.open(day("2026-02-01")), claim.open(day("2026-02-02"))), (Qty(35_000), Qty(10_000)), "250.00 kept of the 350.00 left");
    assert_eq!(rows_on(&book, "2026-06-30", Modality::Planned), [("vault".to_owned(), "tenant-a".to_owned(), Qty(10_000))], "and the rest is planned");
}

#[test]
fn a_deposit_the_first_occurrence_has_yet_to_bring_is_planned_with_its_return() {
    let book = terms("contract lease with tenant-a\n  2_400 USD monthly on 1 into checking #rent of house\n  deposit 2_400 USD into vault\n  from 2026-02-01\n  until 2026-04-30\n2026-01-10 checking -> roofer 5 USD #repair\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-02-01", Modality::Planned).len(), 2, "the rent, and the deposit with it");
    let back = rows_on(&book, "2026-04-30", Modality::Planned);
    assert_eq!(back, [("vault".to_owned(), "tenant-a".to_owned(), Qty(240_000))], "back from where it was held, the day the contract ends");
}

#[test]
fn a_deposit_that_is_never_owed_back_or_is_unreadable_is_said() {
    let book = terms("contract lease with tenant-a\n  2_400 USD monthly on 1 into checking\n  deposit 2_400 USD into vault\n");
    assert_eq!(messages(&book), ["a deposit is owed back when?"]);
    assert!(book.diagnostics[0].helps[0].message.contains("until 2025-08-31"));
    let bad = terms("contract lease with tenant-a\n  2_400 USD monthly on 1 into checking\n  until 2026-06-30\n  deposit ? USD\n  deposit 5 USD into\n  deposit 5 USD by\n  deposit 5 USD due\n");
    assert_eq!(messages(&bad), ["a deposit is a known, positive amount", "`into` what?", "`by` is not read after a deposit", "`due` what?"]);
}

#[test]
fn a_grace_is_how_late_a_line_may_keep_a_due_day_and_how_long_before_it_is_owed() {
    let fee = |grace: &str, until: &str| terms(&format!("contract fee with lender\n  about 192 USD monthly on 5 from checking\n  from 2026-03-05\n  until {until}\n{grace}2026-03-12 fee 190 USD\n2026-04-20 fee 190 USD\n"));
    let book = fee("  grace 10d\n", "2026-04-30");
    assert_eq!(messages(&book), ["nothing of `fee` is due near 2026-04-20"], "15 days after April 5 is past a grace of 10");
    assert_eq!(messages(&fee("  grace 20d\n", "2026-04-30")), Vec::<&str>::new());
    let owed = |grace: &str| messages(&terms(&format!("contract fee with lender\n  192 USD monthly on 5 from checking\n  from 2026-03-05\n{grace}2026-03-01 checking -> roofer 1 USD #repair\n2026-03-10 checking -> roofer 5 USD #repair\n"))).len();
    assert_eq!((owed(""), owed("  grace 10d\n")), (1, 0), "March 5 is owed on March 10, unless it has ten days of grace");
}

#[test]
fn what_was_due_before_the_books_began_is_behind_them_and_not_owed() {
    let behind = terms("contract rent with lender\n  900 USD monthly on 1 from checking #rent\n  from 2025-11-01\n  deposit 900 USD into vault due 2026-06-30\n2026-01-01 rent\n2026-02-01 rent\n");
    assert_eq!(messages(&behind), Vec::<&str>::new());
    assert_eq!(behind.occurrences.first().map(|o| o.due), Some(day("2026-01-01")), "November and December are not the books'");
    assert_eq!(behind.claims.len(), 1, "but the deposit paid then is owed back from the day they begin");
    assert_eq!((behind.claims[0].day, behind.claims[0].due), (day("2026-01-01"), Some(day("2026-06-30"))));
}

#[test]
fn a_grace_is_a_number_of_days_or_weeks() {
    let book = terms("contract fee with lender\n  192 USD monthly on 5 from checking\n  grace\n  grace 1m\n  grace soon\n  grace 2w\n");
    assert_eq!(messages(&book), ["grace how long?", "`1m` is not a grace of days", "`soon` is not a grace of days"]);
    assert_eq!(book.contracts[FIRST].grace, Some(14));
}

#[test]
fn an_occurrence_may_be_waived_and_is_then_neither_paid_nor_owed() {
    let book = terms("contract figma with brightwave\n  15 USD monthly on 3 from checking\n  from 2026-01-03\n2026-01-03 figma\n2026-02-03 figma waived \"a month free\"\n2026-03-03 figma\n");
    assert_eq!(messages(&book), Vec::<&str>::new());
    let actual = (0..book.flows.len()).filter(|&i| book.flows.modality[i] == Modality::Actual).count();
    assert_eq!(actual, 2, "February moved nothing");
    assert!(book.occurrences.iter().take(3).all(|o| o.state.keeper().is_some()), "and it was kept");
    let states: Vec<State> = book.occurrences.iter().map(|o| o.state).collect();
    let [State::Kept { day: first, moved, .. }, State::Waived { day: forgiven, line }, State::Kept { .. }, State::Planned, ..] = states[..] else { panic!("{states:?}") };
    assert_eq!((first, moved, forgiven), (day("2026-01-03"), Qty(1_500), day("2026-02-03")), "kept, at what the term says; forgiven, on the day its line is dated");
    assert!(book.text(book.lines[line].at).contains("a month free"), "the waived state names the line that forgave it");
    let bad = terms("contract figma with brightwave\n  15 USD monthly on 3 from checking\n  from 2026-01-03\n2026-01-03 figma waived 15 USD\n2026-02-03 figma waived tomorrow\n");
    assert_eq!(messages(&bad), ["a waived occurrence moves nothing, so it has no amount", "`tomorrow` is not read after `waived`"]);
    assert!(bad.diagnostics[0].helps[0].message.contains("2026-01-03 figma waived"));
}

#[test]
fn a_contract_that_ends_has_nothing_due_after_the_day_it_ends() {
    let text = "contract netflix with brightwave\n  15.49 USD monthly on 22 from checking\n  from 2026-01-22\n2026-01-22 netflix\n2026-02-22 netflix\n2026-03-10 netflix ends \"cancelled\"\n";
    let book = terms(text);
    assert_eq!(messages(&book), Vec::<&str>::new(), "no more payments are expected, and none is missing");
    assert_eq!(book.occurrences.iter().map(|o| o.due.to_string()).collect::<Vec<_>>(), ["2026-01-22", "2026-02-22"]);
    let after = terms(&format!("{text}2026-03-22 netflix\n"));
    assert_eq!(messages(&after), ["nothing of `netflix` is due near 2026-03-22"]);
    assert!(after.diagnostics[0].notes[0].contains("it ended 2026-03-10"));
    let before = terms("contract netflix with brightwave\n  15.49 USD monthly on 22 from checking\n  from 2026-01-22\n2026-01-10 netflix ends\n");
    assert_eq!(messages(&before), ["`netflix` would end 2026-01-10, before it begins 2026-01-22"]);
}

#[test]
fn a_contract_may_be_amended_to_run_until_another_day() {
    let text = "contract promo with brightwave\n  120 USD monthly on 1 from checking\n  from 2026-03-01\n  until 2026-04-30\n2026-03-01 promo\n2026-03-28 promo now until 2026-06-30\n";
    let book = terms(text);
    assert_eq!(messages(&book), Vec::<&str>::new());
    assert_eq!(book.occurrences.last().unwrap().due, day("2026-06-01"));
    assert_eq!(book.unfolds[FIRST].until, Some(day("2026-06-30")));
    let code = terms("contract gym-promotion with brightwave\n  120 USD monthly on 1 from checking\n2026-03-28 ^promo now until 2026-06-30\n");
    assert_eq!(messages(&code), ["`^promo` names no contract, and only a contract is amended"]);
    let fix = &code.diagnostics[0].helps[0];
    assert_eq!((fix.message.as_str(), fix.edits[0].text.as_str()), ("did you mean the contract `gym-promotion`?", "gym-promotion"));
    let many = terms("contract gym-promo with brightwave\n  120 USD monthly on 1 from checking\ncontract promo-b with brightwave\n  120 USD monthly on 1 from checking\n2026-03-28 ^promo now until 2026-06-30\n");
    assert!(many.diagnostics[0].helps[0].edits.is_empty() && many.diagnostics[0].helps[0].message.contains("CONTRACT now until"));
}

#[test]
fn what_a_contract_is_not_yet_changed_by_says_so() {
    let book = terms("contract promo with brightwave\n  120 USD monthly on 1 from checking\n2026-03-28 promo now 3_050 USD monthly\n2026-03-28 promo now at 5%\n2026-03-28 promo now until\n2026-03-28 promo now\n");
    assert_eq!(messages(&book), ["`now 3_050` is not read by this version of Axiom", "`promo` is no loan, so it has no rate to change", "`now until` what?", "`promo` is now what?"]);
    assert!(book.diagnostics[0].helps[0].message.contains("promo ends"), "{:?}", book.diagnostics[0].helps);
}

#[test]
fn a_line_under_an_occurrence_that_is_neither_a_leg_nor_an_input_is_said() {
    let book = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> checking ...\n2026-01-15 job\n  savings 276 USD\n  -> checking ...\n");
    assert_eq!(messages(&book), ["a line under an occurrence is a leg or an input"]);
    assert!(book.diagnostics[0].helps[0].message.contains("-> irs 498.00 USD"), "{:?}", book.diagnostics[0].helps);
}

#[test]
fn the_contract_lines_of_an_earlier_axiom_that_are_not_read_are_errors_and_not_dropped() {
    let book = terms("contract flat with lender\n  2_900 USD monthly on 1 from checking\n  prorated\n  rising 3% yearly\n  indexed to cpi yearly\n");
    let words: Vec<&str> = book.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(words, ["`prorated` is not read by this version of Axiom", "`rising` is not read by this version of Axiom", "`indexed` is not read by this version of Axiom"]);
    assert!(book.diagnostics.iter().all(|d| d.code == Code::NotYet));
}

#[test]
fn a_contract_whose_only_line_is_not_read_yet_does_not_also_promise_nothing() {
    let unread = terms("contract flat with lender\n  prorated\n");
    assert_eq!(messages(&unread), ["`prorated` is not read by this version of Axiom"]);
    let empty = terms("contract flat with lender\n");
    assert_eq!(messages(&empty), ["`flat` promises nothing"]);
}

// ─── Loans ───────────────────────────────────────────────────────────────────

const MORTGAGE: &str = "contract mortgage with lender
  loan 1_200 USD on 2026-01-01 at 12% over 1y for house
  monthly on 15 from checking
";

#[test]
fn a_loans_payment_follows_from_its_terms_and_the_last_one_absorbs_the_rounding() {
    let book = terms(MORTGAGE);
    assert_eq!(errors(&book), Vec::<String>::new());
    let loan = book.contracts[FIRST].loan.as_ref().unwrap();
    assert_eq!((loan.payment, loan.count), (Qty(10_662), 12));
    assert_eq!(book.contracts[FIRST].terms[0].amount, Qty(10_662), "the term's amount is the payment");
    let split: Vec<_> = payments(&book).iter().map(|p| (p.interest.0, p.principal.0, p.owed.0)).collect();
    assert_eq!(split[..2], [(1_200, 9_462, 110_538), (1_105, 9_557, 100_981)]);
    assert_eq!(split[11], (106, 10_554, 0), "the last payment is what is left, 106.60 and not 106.62");
    assert_eq!(payments(&book).iter().map(|p| p.principal).sum::<Qty>(), loan.principal);
}

#[test]
fn a_kept_payment_pays_the_lender_its_interest_and_the_loan_its_principal() {
    let book = terms(&format!("{MORTGAGE}opening 2026-01-01\n  checking 1_000 USD\n2026-01-01 mortgage\n2026-01-15 mortgage\n"));
    assert_eq!(errors(&book), Vec::<String>::new());
    let row = |from: &str, to: &str, q| (from.to_owned(), to.to_owned(), Qty(q));
    assert_eq!(rows_on(&book, "2026-01-01", Modality::Actual), [row("opening", "checking", 100_000), row("mortgage", "checking", 120_000)], "the line on the day it was made is the loan itself");
    assert_eq!(rows_on(&book, "2026-01-15", Modality::Actual), [row("checking", "mortgage", 9_462), row("checking", "lender", 1_200)]);
    let (lender, house) = (book.place("lender").unwrap(), book.place("house"));
    let interest = (0..book.flows.len()).find(|&i| book.flows.to[i] == lender).unwrap();
    assert_eq!((book.purpose_name(book.flows.purpose[interest]), book.line(interest).of), ("interest", house));
    let actual = Positions::new(&book.flows, Admit::ACTUAL);
    let (mortgage, usd) = (book.place("mortgage").unwrap(), book.base);
    assert_eq!((actual.balance(mortgage, usd, day("2026-01-01")), actual.balance(mortgage, usd, day("2026-01-15"))), (Qty(-120_000), Qty(-110_538)));
    let planned = rows_on(&book, "2026-02-15", Modality::Planned);
    assert_eq!(planned, [row("checking", "mortgage", 9_557), row("checking", "lender", 1_105)], "and the next is planned the same");
}

#[test]
fn an_occurrence_is_owed_when_due_by_the_end_of_the_books_and_no_line_keeps_it() {
    let book = terms("contract figma with brightwave\n  15 USD monthly on 3 from checking\n  from 2026-01-03\n2026-01-03 figma\n2026-03-20 checking -> roofer 5 USD #repair\n");
    let states: Vec<State> = book.occurrences.iter().take(5).map(|o| o.state).collect();
    assert!(matches!(states[0], State::Kept { .. }));
    assert_eq!(states[1..], [State::Owed, State::Owed, State::Planned, State::Planned], "February and March fell due by the 20th; April comes after");
    let as_of = |on: &str| book.occurrences.iter().take(3).map(|o| o.as_of(day(on), book.frontier)).collect::<Vec<_>>();
    assert_eq!(as_of("2026-02-10")[1..], [State::Owed, State::Planned], "asked as of February 10, March was still to come");
    assert!(matches!(as_of("2026-01-02")[0], State::Planned), "and the January payment, dated the 3rd, had not been kept by the 2nd");
}

#[test]
fn a_pending_occurrence_moved_what_it_wrote_as_a_maybe() {
    let book = terms("contract figma with brightwave\n  15 USD monthly on 3 from checking\n  from 2026-01-03\n2026-01-03 figma (15 USD)\n2026-01-05 checking -> roofer 5 USD #repair\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    assert!(matches!(book.occurrences[0].state, State::Pending { moved: Qty(1_500), .. }), "{:?}", book.occurrences[0].state);
}

#[test]
fn a_loan_payment_moved_its_interest_and_its_principal_from_the_term_place() {
    let book = terms(&format!("{MORTGAGE}opening 2026-01-01\n  checking 1_000 USD\n2026-01-01 mortgage\n2026-01-15 mortgage\n"));
    let kept = book.occurrences.iter().find(|o| o.due == day("2026-01-15")).unwrap();
    assert!(matches!(kept.state, State::Kept { moved: Qty(10_662), .. }), "9,462 to the loan and 1,200 to the lender: {:?}", kept.state);
}

#[test]
fn a_loan_under_an_account_makes_the_account_the_loans_own_place() {
    let text = "entity rocket : lender\n  home-loan : mortgage\n    owner me\n    loan 1_200 USD on 2026-01-01 at 12% over 1y for house\n    monthly on 15 from checking\n    from 2026-01-15\n    also -> savings 50 USD\n2026-01-01 home-loan\n2026-01-15 home-loan\n";
    let book = terms(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    let c = &book.contracts[FIRST];
    assert_eq!((c.name.as_str(), book.place_name(c.party)), ("home-loan", "rocket"));
    let home = book.place("home-loan").unwrap();
    assert_eq!((book.places[home.0 as usize].class, c.loan.as_ref().map(|l| l.debt)), (crate::Class::Debt, Some(home)));
    assert_eq!(book.places[home.0 as usize].said.owner.map(|(owner, _)| owner), Some(ME), "what is not the loan's stays the account's");
    assert_eq!(rows_on(&book, "2026-01-15", Modality::Actual).len(), 3, "principal, interest and the `also`");
}

#[test]
fn what_is_not_the_loans_under_its_account_is_said_once_and_the_entitys_other_loans_are_read() {
    let loan = "    loan 1_200 USD on 2026-01-01 at 12% over 1y\n    monthly on 15 from checking\n";
    let text = format!("base USD\nuse std\n\nentity me : person\n  car-loan : loan\n{loan}  van-loan : loan\n{loan}entity chase : bank\n  checking : deposit\nentity rocket : lender\n  home-loan : mortgage\n    share 50% for alex\n{loan}");
    let book = book(&[("loans.ax", &text)]);
    assert_eq!(errors(&book), ["a loan is owed to a lender", "a loan is owed to a lender", "`share` is not read by this version of Axiom"]);
    assert!(book.contract("home-loan").is_some());
}

#[test]
fn a_rate_the_lender_changed_refigures_the_payment_over_what_is_left() {
    let book = terms(&format!("{MORTGAGE}2026-04-15 mortgage now at 6%\n"));
    assert_eq!(errors(&book), Vec::<String>::new());
    let paid = payments(&book);
    assert_eq!(paid.len(), 12);
    assert_eq!(paid[2].owed, Qty(91_329), "the three before it were at 12%");
    assert_eq!((paid[3].interest, paid[3].principal), (Qty(457), Qty(9_946)), "and the one on the day is at 6%");
    assert_eq!(paid[3].total(), Qty(10_403));
    assert_eq!(paid.last().unwrap().owed, Qty::ZERO);
}

#[test]
fn principal_paid_beyond_a_payment_ends_the_loan_sooner() {
    let book = terms(&format!("{MORTGAGE}opening 2026-01-01\n  checking 1_000 USD\n2026-01-01 mortgage\n2026-01-15 mortgage\n2026-02-15 mortgage\n2026-02-20 checking -> mortgage 300 USD\n"));
    assert_eq!(errors(&book), Vec::<String>::new());
    let paid = payments(&book);
    assert_eq!(paid.len(), 9);
    assert_eq!((paid[2].interest, paid[8].principal, paid[8].owed), (Qty(710), Qty(9_755), Qty::ZERO));
    let last = book.occurrences.last().unwrap();
    assert_eq!(last.due, day("2026-09-15"), "nothing is planned after it is paid off");
}

#[test]
fn a_loan_made_before_the_books_begin_opens_owing_what_its_terms_say() {
    let text = "contract mortgage with lender\n  loan 320_000 USD on 2024-02-20 at 5.875% over 30y\n  monthly on 1 from checking\n  also -> savings 410 USD\nopening 2026-01-01\n  checking 10_000 USD\n2026-01-01 mortgage\n2026-02-01 mortgage\n";
    let book = terms(text);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(book.contracts[FIRST].terms[0].amount, Qty(189_292));
    let actual = Positions::new(&book.flows, Admit::ACTUAL);
    let (mortgage, usd) = (book.place("mortgage").unwrap(), book.base);
    assert_eq!(actual.balance(mortgage, usd, day("2026-01-01")), Qty(-31_207_786), "312,441.12 less the principal of the payment that day, 363.26");
    assert_eq!(actual.balance(mortgage, usd, day("2026-02-01")), Qty(-31_171_282));
    let note = book.diagnostics.iter().find(|d| d.code == Code::LoanOpening).expect("a note");
    assert_eq!(note.message, "`mortgage` opens owing 312_441.12 USD, what its terms say on 2026-01-01");
    assert!(book.occurrences.iter().all(|o| o.due >= day("2026-01-01")), "the 22 payments before the books are behind them, and not owed");
    assert!(book.diagnostics.iter().all(|d| d.code != Code::Owed));
    let stated = terms(&text.replace("opening 2026-01-01\n", "opening 2026-01-01\n  mortgage 312_000 USD\n"));
    assert!(stated.diagnostics.iter().all(|d| d.code != Code::LoanOpening), "an opening that names the debt says what is owed");
}

#[test]
fn a_loan_is_with_a_lender_and_is_a_debt_kept_in_a_place_of_its_name() {
    let bad_account = terms("account home-loan : mortgage\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n  monthly on 15 from checking\n");
    assert_eq!(messages(&bad_account), ["a loan is owed to a lender"]);
    let held = terms("entity rocket : lender\n  home-loan : deposit\n    loan 1_200 USD on 2026-01-01 at 12% over 1y\n    monthly on 15 from checking\n");
    assert_eq!(messages(&held), ["`home-loan` is a deposit, and a loan is a debt"]);
    let taken = terms("contract savings with lender\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n  monthly on 15 from checking\n");
    assert_eq!(messages(&taken), ["`savings` is a name that is taken, and a loan keeps what it owes in a place named for its contract"]);
}

#[test]
fn a_loan_line_that_is_not_read_says_what_it_expected() {
    let loan = |line: &str| terms(&format!("contract mortgage with lender\n  {line}\n  monthly on 15 from checking\n"));
    let book = loan("loan 1_200 USD at 12% over 1y");
    assert_eq!(book.diagnostics[0].message, "a loan says `on` here");
    assert_eq!(book.diagnostics[0].labels[0].text, "expected `on`, and `at`");
    assert!(book.diagnostics[0].helps[0].message.contains("loan AMOUNT UNIT on DAY at RATE over SPAN"));
    let book = loan("loan 1_200 USD on 2026-01-01 at 12 over 1y");
    assert_eq!(book.diagnostics[0].message, "`12` is not a rate");
    assert_eq!(book.diagnostics[0].helps[0].edits[0].text, "%", "a percentage lacks its sign");
    assert_eq!(loan("loan 1_200 USD on 2026-01-01 at 112% over 1y").diagnostics[0].message, "`112%` is not a rate");
    assert_eq!(loan("loan 1_200 USD on 2026-01-01 at 12% over soon").diagnostics[0].message, "`soon` is not a length of time");
    assert_eq!(loan("loan 1_200 USD on 2026-01-01 at 12% over").diagnostics[0].message, "`over` what?");
    assert_eq!(loan("loan 1_200 USD on 2026-01-01 at 12% over 1y for").diagnostics[0].message, "`for` what?");
    assert_eq!(loan("loan 1_200 USD on 2026-01-01 at 12% over 1y for hosue").diagnostics[0].message, "no asset is called `hosue`");
    assert_eq!(loan("loan 1_200 USD on 2026-01-01 at 12% over 1y soon").diagnostics[0].message, "`soon` is not read after a loan");
    assert_eq!(loan("loan ? USD on 2026-01-01 at 12% over 1y").diagnostics[0].message, "a loan is for a known, positive amount");
}

#[test]
fn a_loan_and_the_schedule_that_pays_it_must_fit() {
    let days = terms("contract mortgage with lender\n  loan 1_200 USD on 2026-01-01 at 12% over 90d\n  monthly on 15 from checking\n");
    assert_eq!(messages(&days), ["the loan's term is in days, and its payments are every few months"]);
    let long = terms("contract mortgage with lender\n  loan 1_200 USD on 2026-01-01 at 12% over 500y\n  monthly on 15 from checking\n");
    assert_eq!(messages(&long), ["a loan of more than 5000 payments is not counted"]);
    let nothing = terms("contract mortgage with lender\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n");
    assert_eq!(messages(&nothing), ["`mortgage` promises nothing", "`mortgage` has a loan and nothing pays it"]);
    let no_loan = terms("contract mortgage with lender\n  monthly on 15 from checking\n");
    assert_eq!(messages(&no_loan), ["a term says how much"]);
    let into = terms("contract mortgage with lender\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n  monthly on 15 into checking\n");
    assert_eq!(messages(&into), ["a loan is paid from the owner's account, not received"]);
    let legs = terms("contract mortgage with lender\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n  monthly on 15 from checking\n  -> savings 5 USD\n");
    assert_eq!(messages(&legs), ["a loan's payment is split by its terms"]);
    let twice = terms("contract mortgage with lender\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n  monthly on 15 from checking\n  monthly on 16 from checking\n");
    assert_eq!(messages(&twice), ["a loan has one schedule"]);
}

#[test]
fn a_loan_payment_is_not_written_with_an_amount_or_waived() {
    let book = terms(&format!("{MORTGAGE}2026-01-15 mortgage 100 USD\n2026-01-15 mortgage waived\n2026-01-01 mortgage 100 USD\n"));
    assert_eq!(messages(&book), ["`mortgage` is a loan, and its payment follows from its terms", "a payment of `mortgage` is not waived: what it owes is still owed", "`mortgage` was made on 2026-01-01: this line is the loan, and says no amount"]);
    assert!(book.diagnostics[0].helps[0].message.contains("2026-01-15 checking -> mortgage AMOUNT USD"), "{:?}", book.diagnostics[0].helps);
}

#[test]
fn a_payment_missed_is_owed_at_what_the_schedule_says_it_pays() {
    let book = terms(&format!("{MORTGAGE}opening 2026-01-01\n  checking 1_000 USD\n2026-01-01 mortgage\n2026-03-20 checking -> roofer 5 USD #repair\n"));
    let owed = book.diagnostics.iter().find(|d| d.code == Code::Owed).expect("two payments due and not kept");
    assert_eq!(owed.message, "`mortgage` was due 3 times, and no line keeps them: 2026-01-15, 2026-02-15, 2026-03-15");
    assert!(owed.notes[0].starts_with("319.86 USD is owed"), "{:?}", owed.notes);
}

// ─── Lots ─────────────────────────────────────────────────────────────────────

/// An investor's places: `fidelity` relieves dearest first, `vault` newest first, `schwab` oldest first, and `wallet`
/// says nothing, so a sale there that could take from different lots is ambiguous.
const INVESTOR: &str = "base USD
use std

purpose network-fee
entity me : person
  checking : deposit
  fidelity : brokerage
    select hifo
  vault : brokerage
    select lifo
  schwab : brokerage
  wallet : asset
entity acme : employer
entity network-fees #network-fee

commodity VTI : fund
  precision 4
commodity FAST : stock
  precision 0
commodity BTC : crypto
  precision 8
commodity ETH : crypto
  precision 8
";

fn investor(rest: &str) -> Book {
    book(&[("investor.ax", &format!("{INVESTOR}{rest}"))])
}

/// What a place's sales realized, slice by slice: the day each lot was bought, its units, its basis and its proceeds.
fn slices(book: &Book, place: &str) -> Vec<(String, i64, i64, i64)> {
    let place = book.place(place).unwrap();
    book.gains.iter().filter(|g| g.place == place).map(|g| (g.acquired.to_string(), g.units.0, g.basis.0, g.proceeds.0)).collect()
}

fn buys(place: &str) -> String {
    format!("2025-01-10 checking -> {place} 5 VTI @ 100.00 USD\n2025-02-10 checking -> {place} 5 VTI @ 300.00 USD\n2025-03-10 checking -> {place} 5 VTI @ 200.00 USD\n")
}

#[test]
fn a_place_chooses_its_lots_by_its_own_select_then_its_kinds_then_the_commodities() {
    let book = investor("");
    assert_eq!(errors(&book), Vec::<String>::new());
    let select = |name: &str| book.places[book.place(name).unwrap().0 as usize].select;
    assert_eq!((select("fidelity"), select("vault"), select("schwab"), select("wallet")), (Some(Select::Hifo), Some(Select::Lifo), Some(Select::Fifo), None), "the brokerage kind says fifo, a place's own line wins");
    let (btc, usd) = (book.unit("BTC").unwrap(), book.unit("USD").unwrap());
    assert_eq!((book.order(book.place("fidelity").unwrap(), btc), book.order(book.place("wallet").unwrap(), btc)), (Some(Order::Hifo), None));
    assert_eq!(book.order(book.place("wallet").unwrap(), usd), Some(Order::Fifo), "the commodity's kind speaks when the place does not");
}

#[test]
fn a_select_that_is_not_a_policy_is_said_with_the_nearest() {
    let book = book(&[("a.ax", "base USD\nuse std\nentity me : person\n  fidelity : brokerage\n    select fifoo\n")]);
    assert_eq!(errors(&book), ["`select fifoo`: a select is `fifo` or `lifo` or `hifo` or `prorata`"]);
    assert_eq!(book.diagnostics[0].helps[0].edits[0].text, "fifo");
}

#[test]
fn a_sale_relieves_lots_as_the_places_policy_says_and_their_basis_adds_up() {
    let sale = |place: &str| format!("2025-04-10 {place} 7 VTI -> checking @ 250.00 USD\n");
    let book = investor(&format!("{}{}{}{}{}{}", buys("fidelity"), buys("vault"), buys("schwab"), sale("fidelity"), sale("vault"), sale("schwab")));
    assert_eq!(errors(&book), Vec::<String>::new());
    let day = |d: &str| d.to_owned();
    assert_eq!(slices(&book, "fidelity"), [(day("2025-02-10"), 50_000, 150_000, 125_000), (day("2025-03-10"), 20_000, 40_000, 50_000)], "dearest first");
    assert_eq!(slices(&book, "vault"), [(day("2025-03-10"), 50_000, 100_000, 125_000), (day("2025-02-10"), 20_000, 60_000, 50_000)], "newest first");
    assert_eq!(slices(&book, "schwab"), [(day("2025-01-10"), 50_000, 50_000, 125_000), (day("2025-02-10"), 20_000, 60_000, 50_000)], "oldest first");
    let proceeds: i64 = book.gains.iter().map(|g| g.proceeds.0).sum();
    assert_eq!(proceeds, 3 * 175_000, "each sale's slices add to what it fetched");
}

#[test]
fn a_place_relieved_by_the_walk_agrees_with_one_relieved_by_the_rank_query() {
    let plain = investor(&format!("{}2025-04-10 schwab 7 VTI -> checking @ 250.00 USD\n2025-05-10 schwab 3 VTI -> checking @ 260.00 USD\n", buys("schwab")));
    // A split of one for one changes nothing, but a commodity that splits is walked, not ranked.
    let walked = investor(&format!("2025-01-01 VTI split 1 for 1\n{}2025-04-10 schwab 7 VTI -> checking @ 250.00 USD\n2025-05-10 schwab 3 VTI -> checking @ 260.00 USD\n", buys("schwab")));
    assert_eq!(errors(&plain), Vec::<String>::new());
    assert_eq!(errors(&walked), Vec::<String>::new());
    assert_eq!(slices(&plain, "schwab"), slices(&walked, "schwab"));
    assert_eq!(slices(&plain, "schwab").len(), 3);
}

#[test]
fn named_lots_narrow_what_a_sale_may_take_and_the_places_policy_orders_them() {
    let book = investor(&format!("{}2025-04-10 fidelity[2025-01-10, 2025-03-10] 6 VTI -> checking @ 250.00 USD\n", buys("fidelity")));
    assert_eq!(errors(&book), Vec::<String>::new());
    let days: Vec<String> = slices(&book, "fidelity").into_iter().map(|s| s.0).collect();
    assert_eq!(days, ["2025-03-10", "2025-01-10"], "the dearer of the two named, though the dearest lot is not named");
}

#[test]
fn a_named_day_with_no_lot_offers_the_nearest_days_that_have_one() {
    let book = investor(&format!("{}2025-04-10 schwab[2025-01-11] 1 VTI -> checking @ 250.00 USD\n", buys("schwab")));
    assert_eq!(errors(&book), ["`schwab` holds no VTI bought on 2025-01-11"]);
    let fixes: Vec<&str> = book.diagnostics[0].helps.iter().map(|h| h.edits[0].text.as_str()).collect();
    assert_eq!(fixes, ["2025-01-10", "2025-02-10", "2025-03-10"], "nearest first");
    assert!(book.diagnostics[0].helps.iter().all(|h| !h.sure), "which lot was meant is a choice");
    assert!(book.gains.is_empty(), "a line that is said relieves nothing");
}

#[test]
fn named_lots_that_hold_too_little_say_what_they_hold() {
    let book = investor(&format!("{}2025-04-10 schwab[2025-01-10] 6 VTI -> checking @ 250.00 USD\n", buys("schwab")));
    assert_eq!(errors(&book), ["the lots of `schwab` the line names hold 5.0000 VTI, and it takes 6.0000 VTI"]);
    assert!(book.gains.is_empty());
    let unnamed = investor(&format!("{}2025-04-10 schwab 16 VTI -> checking @ 250.00 USD\n", buys("schwab")));
    assert_eq!(errors(&unnamed), ["schwab sells 1.0000 VTI it does not hold"]);
}

#[test]
fn lots_are_named_on_the_place_units_leave_and_nowhere_else() {
    let book = investor("2025-01-10 checking[2025-01-01] -> schwab 5 VTI @ 100.00 USD\n2025-01-11 checking -> schwab[2025-01-10] 5 VTI @ 100.00 USD\n2025-01-12 schwab[ -> checking 1 USD\n2025-01-13 schwab[] 1 VTI -> checking @ 1 USD\n");
    assert_eq!(
        errors(&book),
        [
            "`checking` names lots, and this flow takes none from it",
            "`schwab` names lots, and this flow takes none from it",
            "the `[` of a lot is never closed",
            "which lots?"
        ]
    );
}

#[test]
fn all_moves_every_lot_with_its_cost_and_day_and_realizes_nothing() {
    let book = investor(&format!("{}2025-03-15 fidelity all VTI -> schwab\n2025-03-16 schwab = 15 VTI\n2025-04-10 schwab 7 VTI -> checking @ 250.00 USD\n", buys("fidelity")));
    assert_eq!(errors(&book), Vec::<String>::new(), "the flow's amount is what fidelity held, so the statement of schwab agrees");
    let f = &book.flows;
    let moved: Vec<Qty> = (0..f.len()).filter(|&i| f.from[i] == book.place("fidelity").unwrap() && f.to[i] == book.place("schwab").unwrap()).map(|i| f.amount[i]).collect();
    assert_eq!(moved, [Qty(150_000)]);
    assert_eq!(slices(&book, "schwab"), [("2025-01-10".to_owned(), 50_000, 50_000, 125_000), ("2025-02-10".to_owned(), 20_000, 60_000, 50_000)], "each lot kept its basis and its day");
    assert_eq!(book.gains.len(), 2, "only the sale realized anything");
}

#[test]
fn all_of_nothing_or_with_a_price_or_of_money_is_said() {
    let book = investor("2025-03-01 fidelity all VTI -> schwab\n2025-03-02 fidelity all VTI -> schwab @ 5 USD\n2025-03-03 checking all USD -> schwab\n2025-03-04 fidelity all -> schwab\n2025-03-05 fidelity all NOPE -> schwab\n");
    assert_eq!(
        errors(&book),
        [
            "fidelity holds no VTI to move",
            "`all` moves every lot of a commodity from one of your places to another",
            "`all` moves every lot of a commodity from one of your places to another",
            "all of what?",
            "no commodity is called `NOPE`"
        ]
    );
}

#[test]
fn a_move_between_places_carries_lots_by_the_sources_policy() {
    let book = investor(&format!("{}2025-03-15 fidelity 6 VTI -> schwab\n2025-04-10 schwab 6 VTI -> checking @ 250.00 USD\n", buys("fidelity")));
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(slices(&book, "schwab"), [("2025-02-10".to_owned(), 50_000, 150_000, 125_000), ("2025-03-10".to_owned(), 10_000, 20_000, 25_000)], "the dearest lot, then a fifth of the next, as fidelity chooses");
    assert_eq!(book.gains.len(), 2);
    let short = investor(&format!("{}2025-03-15 fidelity 16 VTI -> schwab\n", buys("fidelity")));
    assert_eq!(errors(&short), ["fidelity moves 1.0000 VTI it does not hold"]);
}

#[test]
fn a_split_multiplies_every_lot_keeping_cost_and_day_and_gives_each_place_the_rows_that_agree() {
    let text = "2025-01-10 checking -> schwab 5 FAST @ 10.00 USD\n2025-02-10 checking -> schwab 2 FAST @ 30.00 USD\n2025-03-01 FAST split 3 for 2\n2025-03-02 schwab = 10 FAST\n2025-04-10 schwab 10 FAST -> checking @ 12.00 USD\n";
    let book = investor(text);
    assert_eq!(errors(&book), Vec::<String>::new(), "7 units are 10.5 after the split: rounded once, to the 10 the statement says");
    let (schwab, fast) = (book.place("schwab").unwrap(), book.unit("FAST").unwrap());
    let f = &book.flows;
    let gave: Vec<(Place, Place, Qty)> = (0..f.len()).filter(|&i| f.unit[i] == fast && f.day[i] == day("2025-03-01")).map(|i| (f.from[i], f.to[i], f.amount[i])).collect();
    assert_eq!(gave, [(book.issuer(fast), schwab, Qty(3))], "the issuer gives what the place gained");
    assert_eq!(slices(&book, "schwab"), [("2025-01-10".to_owned(), 7, 5_000, 8_400), ("2025-02-10".to_owned(), 3, 6_000, 3_600)], "the lots share the 10 on the curve of the 7 they held, and keep their cost");
}

#[test]
fn a_split_of_fewer_units_takes_them_back_and_a_split_that_is_not_one_is_said() {
    let book = investor("2025-01-10 checking -> schwab 4 FAST @ 10.00 USD\n2025-03-01 FAST split 1 for 2\n2025-03-02 schwab = 2 FAST\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    let f = &book.flows;
    let back: Vec<(Place, Place, Qty)> = (0..f.len()).filter(|&i| f.day[i] == day("2025-03-01")).map(|i| (f.from[i], f.to[i], f.amount[i])).collect();
    assert_eq!(back, [(book.place("schwab").unwrap(), book.issuer(book.unit("FAST").unwrap()), Qty(2))]);
    let bad = investor("2025-03-01 FAST split 2\n2025-03-02 FAST split 2 of 1\n2025-03-03 FAST split 0 for 1\n2025-03-04 USD split 2 for 1\n");
    assert_eq!(errors(&bad), ["`FAST` splits how?", "`2 of 1` is not a split", "`0 for 1` is not a split", "`USD` is not held as lots, and only lots split"]);
}

#[test]
fn a_basis_on_a_purchase_is_what_the_arriving_lot_cost_and_the_cash_is_units_times_price() {
    let book = investor("2024-12-31 checking -> schwab 10 VTI @ 100.00 USD for me basis 1_400.00 USD\n2025-01-31 schwab 10 VTI -> checking @ 150.00 USD\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    let paid: Vec<Qty> = (0..book.flows.len()).filter(|&i| book.flows.to[i] == crate::MARKET && book.flows.unit[i] == book.base).map(|i| book.flows.amount[i]).collect();
    assert_eq!(paid, [Qty(100_000)]);
    assert_eq!(slices(&book, "schwab"), [("2024-12-31".to_owned(), 100_000, 140_000, 150_000)]);
    let sale = investor("2025-01-10 checking -> schwab 10 VTI @ 100.00 USD\n2025-01-31 schwab 10 VTI -> checking @ 150.00 USD basis 1 USD\n");
    assert_eq!(errors(&sale), ["a basis is what arriving units cost, and nothing arrives here"]);
}

#[test]
fn an_exchange_within_a_place_is_a_disposal_worth_what_was_given_and_a_lot_of_what_came_back() {
    let text = "2025-01-10 checking -> schwab 0.5 BTC @ 60_000.00 USD
2025-04-08 BTC = 80_000.00 USD
2025-04-08 ETH = 2_000.00 USD
2025-04-08 schwab -> 0.25 BTC @ 10.5 ETH
2025-04-08 schwab = 0.25 BTC
2025-04-08 schwab = 2.625 ETH
2025-05-01 schwab 2.625 ETH -> checking @ 1_900.00 USD
";
    let book = investor(text);
    assert_eq!(errors(&book), Vec::<String>::new(), "the BTC left and 0.25 × 10.5 ETH arrived, rounded to ETH's places");
    assert_eq!(slices(&book, "schwab"), [("2025-01-10".to_owned(), 25_000_000, 1_500_000, 2_000_000), ("2025-04-08".to_owned(), 262_500_000, 2_000_000, 498_750)], "20,000.00 USD of BTC given is the proceeds of the one and the cost of the other");
}

#[test]
fn an_exchange_that_cannot_be_priced_or_is_of_money_is_said() {
    let unpriced = investor("2025-01-10 checking -> schwab 0.5 BTC @ 60_000.00 USD\n2025-04-08 schwab -> 0.25 BTC @ 10.5 ETH\n");
    assert_eq!(errors(&unpriced), ["BTC has no price in USD by 2025-04-08, so what the units fetched is unknown"]);
    let cash = investor("2025-04-08 checking -> 5 USD @ 0.9 VTI\n");
    assert_eq!(errors(&cash), ["an exchange of USD within a place is not read by this version of Axiom"]);
}

#[test]
fn units_paid_in_kind_are_a_disposal_at_what_they_were_worth() {
    let book = investor("2025-01-10 checking -> schwab 1 ETH @ 2_000.00 USD\n2025-02-10 ETH = 2_500.00 USD\n2025-02-10 schwab 0.01 ETH -> network-fees\n2025-02-10 schwab = 0.99 ETH\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(slices(&book, "schwab"), [("2025-01-10".to_owned(), 1_000_000, 2_000, 2_500)]);
    let unpriced = investor("2025-01-10 checking -> schwab 1 ETH @ 2_000.00 USD\n2025-02-10 schwab 0.01 ETH -> network-fees\n");
    assert_eq!(errors(&unpriced), ["ETH has no price in USD by 2025-02-10, so what they fetched is unknown"]);
}

#[test]
fn a_trade_that_states_both_sides_must_add_up_and_posts_with_the_cash_it_states() {
    let book = investor("2026-03-04 checking 1_000 USD -> schwab 4 VTI @ 285.70 USD\n");
    assert_eq!(errors(&book), ["4.0000 VTI at 285.70 USD cost 1_142.80 USD, and the line says 1_000.00 USD"]);
    let d = &book.diagnostics[0];
    assert_eq!(d.code, Code::Price);
    let fixes: Vec<(&str, &str)> = d.helps.iter().map(|h| (h.message.as_str(), h.edits[0].text.as_str())).collect();
    assert_eq!(fixes, [("the amount is 1_142.80 USD", "1_142.80 USD"), ("the price is 250.00 USD", "250.00")]);
    assert!(d.helps.iter().all(|h| !h.sure), "which side is wrong is a choice");
    assert_eq!(book.acquisitions[0].basis, Qty(100_000), "it posts with the 1,000.00 USD the line states");
    let agreeing = investor("2026-03-04 checking 1_142.80 USD -> schwab 4 VTI @ 285.70 USD\n");
    assert_eq!(errors(&agreeing), Vec::<String>::new());
    let inexact = investor("2026-03-04 checking 1_000 USD -> schwab 3 VTI @ 285.70 USD\n");
    assert_eq!(inexact.diagnostics[0].helps.len(), 1, "a price that does not divide cannot be offered");
}

#[test]
fn a_trade_may_state_its_cash_and_no_price_and_an_outside_party_may_pay_in_kind() {
    let book = investor("2026-03-04 checking 1_000 USD -> schwab 4 VTI\n2026-03-05 acme 9_452.40 USD -> schwab 60 VTI\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    let lots: Vec<(Qty, Qty)> = book.acquisitions.iter().map(|a| (a.units, a.basis)).collect();
    assert_eq!(lots, [(Qty(40_000), Qty(100_000)), (Qty(600_000), Qty(945_240))], "the stated cash is each lot's basis");
    let vti = book.unit("VTI").unwrap();
    assert_eq!(book.price(vti, book.base, day("2026-03-05")), axiom_core::Ratio::new(15_754, 100), "and implies the price of the day");
    let wages = book.purpose("wages").unwrap();
    assert!((0..book.flows.len()).any(|i| book.flows.from[i] == book.place("acme").unwrap() && book.flows.purpose[i] == wages && book.flows.amount[i] == Qty(600_000)), "an employer in kind is wages");
}

#[test]
fn a_price_a_line_writes_is_the_price_of_the_day_over_one_a_trade_implies() {
    let book = investor("2026-03-04 checking -> schwab 4 VTI @ 285.70 USD\n2026-03-04 VTI = 285.00 USD\n2026-03-04 checking -> schwab 1 VTI @ 286.00 USD\n");
    assert_eq!(book.price(book.unit("VTI").unwrap(), book.base, day("2026-03-04")), axiom_core::Ratio::new(285, 1));
}

#[test]
fn a_sale_that_could_take_from_lots_of_different_gains_is_ambiguous_and_relieves_nothing() {
    let book = investor("2026-02-10 checking -> wallet 0.5 BTC @ 60_000.00 USD\n2026-02-20 checking -> wallet 0.5 BTC @ 90_000.00 USD\n2026-03-01 wallet 0.25 BTC -> checking @ 96000.00 USD\n");
    assert_eq!(errors(&book), ["which BTC did this sell? The lots give different gains"]);
    let d = &book.diagnostics[0];
    assert_eq!(d.code, Code::Ambiguous);
    let texts: Vec<&str> = d.labels.iter().map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["sells 0.25000000 BTC from wallet", "bought 2026-02-10: 0.25000000 BTC would realize 9_000.00 USD", "bought 2026-02-20: 0.25000000 BTC would realize 1_500.00 USD"]);
    let fixes: Vec<(&str, &str)> = d.helps.iter().filter(|h| !h.edits.is_empty()).map(|h| (h.message.as_str(), h.edits[0].text.as_str())).collect();
    assert_eq!(fixes, [("take it from the lot bought 2026-02-10: `wallet[2026-02-10]`", "[2026-02-10]"), ("take it from the lot bought 2026-02-20: `wallet[2026-02-20]`", "[2026-02-20]")]);
    assert!(d.helps.last().unwrap().message.contains("`select fifo` under `wallet`"));
    assert!(d.notes[0].contains("relieves nothing"), "{:?}", d.notes);
    assert!(book.gains.is_empty());
    let inserts = d.helps[0].edits[0].span;
    assert_eq!(book.text(crate::At { file: d.labels[0].file, span: axiom_syntax::Span { start: inserts.start - 6, end: inserts.start } }), "wallet", "the fix goes right after the place");
}

#[test]
fn lots_that_realize_the_same_one_lot_or_the_whole_holding_are_not_ambiguous() {
    let same = investor("2026-02-10 checking -> wallet 0.5 BTC @ 60_000.00 USD\n2026-02-20 checking -> wallet 0.5 BTC @ 60_000.00 USD\n2026-03-01 wallet 0.25 BTC -> checking @ 96000.00 USD\n");
    assert_eq!(errors(&same), Vec::<String>::new(), "either lot gives the same gain");
    assert_eq!(slices(&same, "wallet")[0].0, "2026-02-10");
    let one = investor("2026-02-10 checking -> wallet 0.5 BTC @ 60_000.00 USD\n2026-03-01 wallet 0.25 BTC -> checking @ 96000.00 USD\n");
    assert_eq!(errors(&one), Vec::<String>::new());
    let everything = investor("2026-02-10 checking -> wallet 0.5 BTC @ 60_000.00 USD\n2026-02-20 checking -> wallet 0.5 BTC @ 90_000.00 USD\n2026-03-01 wallet 1 BTC -> checking @ 96000.00 USD\n");
    assert_eq!(errors(&everything), Vec::<String>::new());
    assert_eq!(slices(&everything, "wallet").len(), 2);
    let named = investor("2026-02-10 checking -> wallet 0.5 BTC @ 60_000.00 USD\n2026-02-20 checking -> wallet 0.5 BTC @ 90_000.00 USD\n2026-03-01 wallet[2026-02-20] 0.25 BTC -> checking @ 96000.00 USD\n");
    assert_eq!(errors(&named), Vec::<String>::new(), "naming one lot settles it");
    let fifo = investor("2026-02-10 checking -> schwab 0.5 BTC @ 60_000.00 USD\n2026-02-20 checking -> schwab 0.5 BTC @ 90_000.00 USD\n2026-03-01 schwab 0.25 BTC -> checking @ 96000.00 USD\n");
    assert_eq!(errors(&fifo), Vec::<String>::new(), "a policy settles it");
}

#[test]
fn a_move_that_could_carry_lots_of_different_cost_is_ambiguous_too() {
    let book = investor("2026-02-10 checking -> wallet 0.5 BTC @ 60_000.00 USD\n2026-02-20 checking -> wallet 0.5 BTC @ 90_000.00 USD\n2026-03-01 wallet 0.25 BTC -> schwab\n");
    assert_eq!(errors(&book), ["which BTC did this move? The lots cost different amounts"]);
    assert!(book.diagnostics[0].labels[1].text.ends_with("cost 15_000.00 USD"), "{:?}", book.diagnostics[0].labels);
}

#[test]
fn a_withdrawal_from_a_prorata_account_rounds_the_basis_it_releases_once() {
    let text = "base USD
use std
kind plan : asset
  basis cost
  select prorata
entity chase : bank
  checking : deposit
  college : plan
opening 2025-01-01
  college 0.03 USD basis 0.01 USD since 2019-01-01
  college 0.03 USD basis 0.01 USD since 2019-01-01
  college 0.03 USD basis 0.01 USD since 2019-01-01
2025-06-01 college -> checking 0.02 USD
";
    let book = book(&[("plan.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let gain = &book.gains[0];
    assert_eq!((gain.basis, gain.proceeds), (Qty(1), Qty(2)), "two of nine cents releases two thirds of a cent of basis: one, rounded once, where each lot's third would round to none");
}

#[test]
fn what_an_account_pays_for_is_paid_and_any_other_money_it_gives_up_is_withdrawn() {
    let text = "base USD
use std
purpose medical
purpose education
purpose tuition : education
kind care : asset
  basis zero
  pays childcare
kind health : asset
  basis zero
  pays medical
kind plan : asset
  basis cost
  select prorata
  pays education
entity chase : bank
  checking : deposit
  fsa : care
  hsa : health
  college : plan
entity daycare #childcare
entity clinic #medical
entity school #education
opening 2025-01-01
  fsa 1_000 USD
  hsa 1_000 USD
  college 1_500 USD basis 1_000 USD since 2024-01-01
2025-02-01 fsa -> daycare 400 USD
2025-02-02 hsa -> clinic 250 USD
2025-02-03 college -> school 300 USD #tuition
2025-02-04 college -> checking 600 USD
2025-02-05 hsa -> checking 100 USD
";
    let book = book(&[("pays.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let taken: Vec<(&str, Taking, i64, i64)> = book.gains.iter().map(|g| (book.place_name(g.place), g.taking, g.basis.0, g.gain().0)).collect();
    assert_eq!(
        taken,
        [
            ("fsa", Taking::Paid, 0, 40_000),
            ("hsa", Taking::Paid, 0, 25_000),
            // Tuition, a purpose under `education`, is a fifth of the 1,500.00 and of its 1,000.00 basis; it relieves the lots
            // all the same, so the 600.00 taken out after it is half of the 1,200.00 left, with half of the 800.00 basis.
            ("college", Taking::Paid, 20_000, 10_000),
            ("college", Taking::Withdrawn, 40_000, 20_000),
            ("hsa", Taking::Withdrawn, 0, 10_000),
        ]
    );
}

/// The lots of VTI walked with a rule that carries every loss into the lots bought within 30 days of the sale.
fn washed(book: &Book) -> Realized {
    let rule: Rule<'_> = &|gain: &Gain| Some(Carry { amount: -gain.gain(), within: Length::days(30) });
    book.walk(Day::MAX, &[book.unit("VTI").unwrap()], Some(rule))
}

/// Each sale's day, basis, gain, the loss carried away and the day its term counts from.
fn losses(walked: &Realized) -> Vec<(String, i64, i64, i64, String)> {
    walked.gains.iter().map(|g| (g.sold.to_string(), g.basis.0, g.gain().0, g.adjustment.0, g.held_since.to_string())).collect()
}

#[test]
fn a_loss_goes_into_the_lot_bought_after_it_and_a_lot_that_took_a_loss_may_pass_it_on() {
    let book = investor(
        "2025-01-10 checking -> schwab 10 VTI @ 100.00 USD
2025-02-01 schwab 10 VTI -> checking @ 80.00 USD
2025-02-10 checking -> schwab 10 VTI @ 85.00 USD
2025-03-01 schwab 10 VTI -> checking @ 90.00 USD
2025-03-20 checking -> schwab 10 VTI @ 95.00 USD
",
    );
    assert_eq!(errors(&book), Vec::<String>::new());
    assert!(book.gains.iter().all(|g| g.adjustment.is_zero() && g.held_since == g.acquired), "the book's own walk carries nothing");
    let walked = washed(&book);
    // The first sale lost 200.00. The lot bought 22 days after it costs 850.00 and is held since 22 days before its day.
    // Sold at 900.00 it loses 150.00 on the 1,050.00 it has, and the third lot takes that, being held 41 days before its own.
    assert_eq!(
        losses(&walked),
        [("2025-02-01".into(), 100_000, -20_000, 20_000, "2025-01-10".into()), ("2025-03-01".into(), 105_000, -15_000, 15_000, "2025-01-19".into())]
    );
    assert!(walked.gains.iter().all(|g| g.taxable().0 == 0), "every loss was replaced");
    let unsold = &walked.unsold[0];
    assert_eq!((walked.unsold.len(), unsold.units, unsold.basis, unsold.acquired.to_string(), unsold.held_since.to_string()), (1, Qty(100_000), Qty(110_000), "2025-03-20".into(), "2025-02-07".into()));
}

#[test]
fn a_loss_waits_thirty_days_for_a_replacement_and_each_unit_bought_takes_one_unit_sold() {
    let book = investor(
        "2025-01-02 checking -> schwab 10 VTI @ 100.00 USD
2025-02-01 schwab 10 VTI -> checking @ 90.00 USD
2025-03-03 checking -> schwab 4 VTI @ 80.00 USD
2025-03-04 checking -> schwab 8 VTI @ 80.00 USD
",
    );
    assert_eq!(errors(&book), Vec::<String>::new());
    let walked = washed(&book);
    // 100.00 lost on 10 units: the 4 bought on the thirtieth day take 40.00, and the 8 bought a day after take none.
    assert_eq!(losses(&walked), [("2025-02-01".into(), 100_000, -10_000, 4_000, "2025-01-02".into())]);
    assert_eq!(walked.gains[0].taxable(), Qty(-6_000));
    let mut lots: Vec<_> = walked.unsold.iter().map(|l| (l.acquired.to_string(), l.basis.0, l.held_since.to_string())).collect();
    lots.sort();
    assert_eq!(lots, [("2025-03-03".to_string(), 36_000, "2025-02-01".to_string()), ("2025-03-04".to_string(), 64_000, "2025-03-04".to_string())]);
}

#[test]
fn a_loss_takes_the_lots_bought_before_the_sale_first_and_what_they_cannot_cover_waits() {
    let book = investor(
        "2025-01-01 checking -> schwab 20 VTI @ 100.00 USD
2025-01-20 checking -> schwab 10 VTI @ 90.00 USD
2025-02-01 schwab[2025-01-01] 20 VTI -> checking @ 80.00 USD
2025-02-15 checking -> schwab 5 VTI @ 85.00 USD
2025-03-10 checking -> schwab 5 VTI @ 85.00 USD
",
    );
    assert_eq!(errors(&book), Vec::<String>::new());
    let walked = washed(&book);
    // 400.00 lost on 20 units: the 10 bought 12 days before take 200.00, the 5 bought 14 days after 100.00, and the 5
    // bought after the window nothing.
    assert_eq!(losses(&walked), [("2025-02-01".into(), 200_000, -40_000, 30_000, "2025-01-01".into())]);
    let mut lots: Vec<_> = walked.unsold.iter().map(|l| (l.acquired.to_string(), l.basis.0, l.held_since.to_string())).collect();
    lots.sort();
    assert_eq!(
        lots,
        [("2025-01-20".to_string(), 110_000, "2024-12-20".to_string()), ("2025-02-15".to_string(), 52_500, "2025-01-15".to_string()), ("2025-03-10".to_string(), 42_500, "2025-03-10".to_string())]
    );
}

#[test]
fn the_lots_a_sale_relieved_are_not_its_replacements_and_a_unit_takes_one_loss_only() {
    let both = investor(
        "2025-01-01 checking -> schwab 10 VTI @ 100.00 USD
2025-01-10 checking -> schwab 10 VTI @ 90.00 USD
2025-01-20 schwab 15 VTI -> checking @ 80.00 USD
",
    );
    assert_eq!(errors(&both), Vec::<String>::new());
    assert!(washed(&both).gains.iter().all(|g| g.adjustment.is_zero()), "the 5 units left of the second lot are bought within the window, but the sale relieved that lot");
    let once = investor(
        "2024-11-01 checking -> schwab 5 VTI @ 100.00 USD
2025-01-01 checking -> schwab 5 VTI @ 100.00 USD
2025-01-05 checking -> schwab 5 VTI @ 100.00 USD
2025-01-10 schwab[2025-01-01] 5 VTI -> checking @ 80.00 USD
2025-01-12 schwab[2024-11-01] 5 VTI -> checking @ 80.00 USD
",
    );
    assert_eq!(errors(&once), Vec::<String>::new());
    let walked = washed(&once);
    // The lot of the fifth took the first sale's loss, so it replaced one and is not free to replace the second's.
    assert_eq!(losses(&walked), [("2025-01-10".into(), 50_000, -10_000, 10_000, "2025-01-01".into()), ("2025-01-12".into(), 50_000, -10_000, 0, "2024-11-01".into())]);
}

#[test]
fn only_the_units_that_replace_a_loss_take_it_and_the_rest_of_the_lot_is_as_it_was() {
    let book = investor(
        "2025-01-02 checking -> schwab 4 VTI @ 100.00 USD
2025-02-01 schwab 4 VTI -> checking @ 90.00 USD
2025-02-10 checking -> schwab 10 VTI @ 95.00 USD
2025-05-01 schwab 6 VTI -> checking @ 100.00 USD
",
    );
    assert_eq!(errors(&book), Vec::<String>::new());
    let walked = washed(&book);
    // The 40.00 lost on 4 units goes to 4 of the 10 bought: 380.00 and the loss, held since 30 days before their day. The
    // 6 others cost 570.00 and are held from their own day, so selling them is a short-term gain of 30.00.
    assert_eq!(losses(&walked), [("2025-02-01".into(), 40_000, -4_000, 4_000, "2025-01-02".into()), ("2025-05-01".into(), 57_000, 3_000, 0, "2025-02-10".into())]);
    assert!(!walked.gains[1].long);
    let [piece] = walked.unsold[..] else { panic!("one piece is left: {:?}", walked.unsold) };
    assert_eq!((piece.units, piece.basis, piece.acquired.to_string(), piece.held_since.to_string()), (Qty(40_000), Qty(42_000), "2025-02-10".to_owned(), "2025-01-11".to_owned()));
}

// ─── Place paths, shares, inputs, restated legs, money lent and standing orders ──────────────────

/// An owner with a bank, two brokers (one holds two accounts of the brokerage kind) and a few parties.
const BROKER: &str = "base USD
use std

entity me : person
entity chase : bank
  checking : deposit
  savings : deposit
entity fidelity : broker
  brokerage : brokerage
  roth : brokerage
entity schwab : broker
  trading : brokerage
entity studio : org
entity partner : org
entity landlord : landlord
entity jo : person
commodity VTI : fund
  precision 3
";

fn broker(rest: &str) -> Book {
    book(&[("broker.ax", &format!("{BROKER}{rest}"))])
}

/// What was tied to an entity on a day, as (entity, amount).
fn tied_on(book: &Book, on: &str) -> Vec<(String, Qty)> {
    let f = &book.flows;
    (0..f.len()).filter(|&i| f.day[i] == day(on) && f.tie[i] != Place::NONE).map(|i| (book.place_name(f.tie[i]).to_owned(), f.amount[i])).collect()
}

/// What each row of a day was for.
fn purposes_on(book: &Book, on: &str) -> Vec<String> {
    let f = &book.flows;
    (0..f.len()).filter(|&i| f.day[i] == day(on)).map(|i| book.purpose_name(f.purpose[i]).to_owned()).collect()
}

fn rows(list: &[(&str, &str, i64)]) -> Vec<(String, String, Qty)> {
    list.iter().map(|&(from, to, q)| (from.to_owned(), to.to_owned(), Qty(q))).collect()
}

#[test]
fn a_path_names_the_place_held_at_the_one_before_it_and_a_bare_name_still_does() {
    let book = broker("2026-01-05 chase/checking -> schwab/trading 3 VTI @ 100.00 USD\n2026-01-06 checking -> trading 1 VTI @ 100.00 USD\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-01-05", Modality::Actual), rows(&[("checking", "market", 30_000), ("market", "trading", 3_000)]));
    assert_eq!(rows_on(&book, "2026-01-06", Modality::Actual), rows(&[("checking", "market", 10_000), ("market", "trading", 1_000)]));
}

#[test]
fn a_path_whose_last_part_is_not_held_at_the_one_before_says_what_that_one_holds() {
    let book = broker("2026-01-05 checking -> chase/brokerage 5 USD\n2026-01-06 checking -> chase/chekcing 5 USD\n2026-01-07 checking -> chasse/checking 5 USD\n2026-01-08 checking -> fidelity/brokerage/roth 5 USD\n");
    assert_eq!(errors(&book), ["`brokerage` is not held at `chase`", "`chase` holds no place called `chekcing`", "no place is called `chasse`", "`roth` is not held at `brokerage`"]);
    let [elsewhere, typo, first, deeper] = &book.diagnostics[..] else { panic!("{:?}", book.diagnostics) };
    assert_eq!(elsewhere.labels[0].text, "held at `fidelity`");
    assert_eq!(elsewhere.helps[0].message, "write the path to it: `fidelity/brokerage`");
    assert_eq!(elsewhere.helps[0].edits[0].text, "fidelity/brokerage");
    assert_eq!(elsewhere.helps[1].message, "`chase` holds `checking`, `savings`");
    assert_eq!(typo.helps[0].message, "did you mean `checking`?");
    assert_eq!(first.helps[0].message, "did you mean `chase`?");
    assert_eq!(deeper.helps[0].message, "write the path to it: `fidelity/roth`");
    assert!(deeper.helps[1].message.starts_with("`brokerage` holds nothing"), "{:?}", deeper.helps);
    assert!(deeper.helps[1].edits.is_empty(), "a help that only says");
}

#[test]
fn a_share_of_a_contract_is_a_row_of_its_own_tied_to_the_entity() {
    let flat = "contract flat with landlord\n  2_900 USD monthly on 1 from checking\n  area 1_000 SQFT\n  share 120 SQFT for studio\n";
    let book = broker(&format!("{flat}2026-03-01 flat\n"));
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-03-01", Modality::Actual), rows(&[("checking", "landlord", 255_200), ("checking", "landlord", 34_800)]));
    assert_eq!(tied_on(&book, "2026-03-01"), [("studio".to_owned(), Qty(34_800))], "12% of 2,900.00");
    let planned = rows_on(&book, "2026-04-01", Modality::Planned);
    assert_eq!(planned, rows(&[("checking", "landlord", 255_200), ("checking", "landlord", 34_800)]), "what is planned is shared the same");
    let percent = broker("contract phone with landlord\n  45 USD monthly on 8 from checking\n  share 60% for studio\n2026-03-08 phone\n");
    assert_eq!(rows_on(&percent, "2026-03-08", Modality::Actual), rows(&[("checking", "landlord", 1_800), ("checking", "landlord", 2_700)]));
    assert_eq!(tied_on(&percent, "2026-03-08"), [("studio".to_owned(), Qty(2_700))]);
}

#[test]
fn the_rows_of_a_share_add_to_the_whole_exactly() {
    // A third of 100.00 rounds once, and the rest takes what is left.
    let third = broker("contract tip with landlord\n  100 USD monthly on 1 from checking\n  area 3 SQFT\n  share 1 SQFT for studio\n2026-03-01 tip\n");
    assert_eq!(rows_on(&third, "2026-03-01", Modality::Actual), rows(&[("checking", "landlord", 6_667), ("checking", "landlord", 3_333)]));
    // Half of 0.25 is 12.5 quanta: half to even is 12, and the rest 13.
    let half = broker("contract tip with landlord\n  0.25 USD monthly on 1 from checking\n  share 50% for studio\n2026-03-01 tip\n");
    assert_eq!(rows_on(&half, "2026-03-01", Modality::Actual), rows(&[("checking", "landlord", 13), ("checking", "landlord", 12)]));
    // Two halves of 0.03 are cut on the cumulative curve, 1.5 to 2 and then 3 less 2, and nothing is left to the owner.
    let two = broker("contract tip with landlord\n  0.03 USD monthly on 1 from checking\n  share 50% for studio\n  share 50% for partner\n2026-03-01 tip\n");
    assert_eq!(rows_on(&two, "2026-03-01", Modality::Actual), rows(&[("checking", "landlord", 2), ("checking", "landlord", 1)]));
    assert_eq!(tied_on(&two, "2026-03-01"), [("studio".to_owned(), Qty(2)), ("partner".to_owned(), Qty(1))]);
}

#[test]
fn a_share_that_cannot_be_counted_is_said_where_it_goes_wrong() {
    let text = "contract over with landlord
  100 USD monthly on 1 from checking
  share 150% for studio
contract bare with landlord
  100 USD monthly on 1 from checking
  share 120 SQFT for studio
contract mismatched with landlord
  100 USD monthly on 1 from checking
  area 1_000 SQFT
  share 120 MI for studio
contract beyond with landlord
  100 USD monthly on 1 from checking
  area 1_000 SQFT
  share 1_200 SQFT for studio
contract crowded with landlord
  100 USD monthly on 1 from checking
  share 60% for studio
  share 60% for partner
contract money with landlord
  100 USD monthly on 1 from checking
  area 1_000 USD
contract nobody with landlord
  100 USD monthly on 1 from checking
  share 60%
";
    let book = broker(text);
    assert_eq!(
        errors(&book),
        [
            "`150%` is not a share",
            "`share 120 SQFT` is a part of an area, and `bare` has none",
            "the area of `mismatched` is counted in SQFT, and this share in MI",
            "`share 1_200 SQFT` is more than the whole, 1_000.00 SQFT",
            "the shares of `crowded` add up to more than the whole",
            "`USD` is not a measure, and an area is counted in one",
            "whose share?",
        ]
    );
    let [_, bare, mismatched, ..] = &book.diagnostics[..] else { panic!("{:?}", book.diagnostics) };
    assert!(bare.helps[0].message.contains("area 1_000 SQFT"), "{:?}", bare.helps);
    assert_eq!(mismatched.helps[0].message, "count it in SQFT");
    assert_eq!(mismatched.helps[0].edits[0].text, "SQFT");
    assert!(!mismatched.helps[0].sure, "it decides what the share is of");
}

#[test]
fn a_shared_occurrence_that_says_no_amount_is_said_and_a_loans_or_a_purchases_share_is_not_read() {
    let hole = broker("contract bill with landlord\n  about 100 USD monthly on 1 from checking\n  share 50% for studio\n2026-03-01 bill\n");
    assert_eq!(errors(&hole), ["`bill` is shared, and this occurrence does not say how much it was"]);
    let loan = broker("contract mortgage with landlord\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n  monthly on 1 from checking\n  share 50% for studio\n");
    assert_eq!(errors(&loan), ["`mortgage` shares a loan's payment, and only a term's own amount is shared"]);
}

#[test]
fn an_input_an_occurrence_gives_adds_its_share_for_its_purpose_and_one_not_given_adds_nothing() {
    let flat = "contract flat with landlord\n  2_900 USD monthly on 1 from checking #rent\n  input water USD\n  + 12% of water #utilities\n";
    let book = broker(&format!("{flat}2026-03-01 flat\n  -> water = 155.00 USD\n2026-04-01 flat\n"));
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-03-01", Modality::Actual), rows(&[("checking", "landlord", 290_000), ("checking", "landlord", 1_860)]), "12% of 155.00");
    assert_eq!(purposes_on(&book, "2026-03-01"), ["rent", "utilities"]);
    assert_eq!(rows_on(&book, "2026-04-01", Modality::Actual), rows(&[("checking", "landlord", 290_000)]), "the water did not come in April");
    assert_eq!(rows_on(&book, "2026-05-01", Modality::Planned), rows(&[("checking", "landlord", 290_000)]), "and is not planned");
}

#[test]
fn an_input_the_contract_does_not_declare_is_said_with_the_inputs_it_does() {
    let flat = "contract flat with landlord\n  2_900 USD monthly on 1 from checking\n  input water USD\n  + 12% of gas\n";
    let book = broker(&format!("{flat}2026-03-01 flat\n  -> watr = 155.00 USD\n  -> water = 1 EUR\n  -> water = 5 USD\n  -> water = 6 USD\ncontract bare with landlord\n  100 USD monthly on 2 from checking\n2026-03-02 bare\n  -> water = 5 USD\n"));
    assert_eq!(
        errors(&book),
        ["`flat` declares no input called `gas`", "`flat` declares no input called `watr`", "`water` is counted in USD, and this is EUR", "`water` is given twice", "`bare` declares no input called `water`"]
    );
    let [gas, watr, unit, twice, bare] = &book.diagnostics[..] else { panic!("{:?}", book.diagnostics) };
    assert_eq!(gas.helps[0].message, "the inputs of `flat` are `water`");
    assert_eq!(watr.helps[0].message, "did you mean `water`?");
    assert_eq!((unit.helps[0].message.as_str(), unit.helps[0].edits[0].text.as_str()), ("write it in USD", "USD"));
    assert_eq!(twice.labels.len(), 2, "the second, and the first");
    assert_eq!(bare.helps[0].message, "declare it in the contract, above the lines that use it: `input water USD`");
}

#[test]
fn the_legs_under_an_occurrence_are_its_legs_in_place_of_the_contracts_and_an_also_follows_them() {
    let job = |stub: &str| terms(&format!("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  -> savings 6% #pre-tax-deferral\n  -> checking ...\n  also brightwave -> savings 50% of ([savings] up to 6% of amount) #contribution\n{stub}"));
    let plain = job("2026-01-15 job\n");
    assert_eq!(rows_on(&plain, "2026-01-15", Modality::Actual), rows(&[("brightwave", "me", 460_000), ("me", "savings", 27_600), ("me", "checking", 432_400), ("brightwave", "savings", 13_800)]));
    let stub = job("2026-01-15 job\n  -> savings 300 USD\n  -> vault 100 USD\n  -> checking ...\n");
    assert_eq!(errors(&stub), Vec::<String>::new());
    assert_eq!(
        rows_on(&stub, "2026-01-15", Modality::Actual),
        rows(&[("brightwave", "me", 460_000), ("me", "savings", 30_000), ("me", "vault", 10_000), ("me", "checking", 420_000), ("brightwave", "savings", 13_800)]),
        "the match counts what this paystub put in, up to its cap"
    );
    let over = job("2026-01-15 job\n  -> savings 5_000 USD\n");
    assert_eq!(errors(&over), ["the legs take 5_000.00 USD of 4_600.00 USD"]);
}

#[test]
fn a_line_that_keeps_nothing_has_nothing_under_it_and_legs_need_one_term() {
    let book = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n2026-01-15 job waived\n  -> savings 5 USD\n2026-02-15 job ends\n  -> savings 5 USD\n");
    assert_eq!(errors(&book), ["`waived` has nothing under it", "`ends` has nothing under it"]);
    let two = terms("contract job with brightwave\n  4_600 USD monthly on 15 into me #wages\n  1_000 USD monthly on 20 into me #wages\n2026-01-15 job\n  -> savings 5 USD\n");
    assert_eq!(errors(&two), ["`job` has 2 terms: which does this keep?"]);
    assert_eq!(two.diagnostics[0].labels[0].text, "legs for one of them");
}

#[test]
fn money_lent_is_a_flow_and_a_claim_the_party_owes_by_the_day_and_a_payment_settles_it() {
    let book = book(&[("broker.ax", BROKER), ("2026/01.ax", "12 checking -> jo 600 USD \"for the car repair\" due 04-01\n"), ("2026/02.ax", "12 checking <- jo 200 USD\n")]);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-01-12", Modality::Actual), rows(&[("checking", "jo", 60_000)]));
    let [claim] = &book.claims[..] else { panic!("{:?}", book.claims) };
    assert_eq!((book.place_name(claim.debtor), book.place_name(claim.creditor), claim.amount, claim.due), ("jo", "me", Qty(60_000), Some(day("2026-04-01"))));
    assert_eq!((claim.open(day("2026-02-11")), claim.open(day("2026-02-12"))), (Qty(60_000), Qty(40_000)), "the payment settled 200.00 of it");
    assert_eq!(rows_on(&book, "2026-04-01", Modality::Planned), rows(&[("jo", "me", 40_000)]), "and the rest is planned for its day, as any claim is");
}

#[test]
fn a_due_can_be_a_length_and_a_party_that_lends_to_the_owner_is_owed() {
    let book = broker("2026-01-12 checking -> jo 100 USD due 30d\n2026-01-13 checking <- jo 50 USD due 2026-04-01\n");
    assert_eq!(errors(&book), Vec::<String>::new());
    let claims: Vec<(&str, &str, Qty, Option<Day>)> = book.claims.iter().map(|c| (book.place_name(c.debtor), book.place_name(c.creditor), c.amount, c.due)).collect();
    assert_eq!(claims, [("jo", "me", Qty(10_000), Some(day("2026-02-11"))), ("me", "jo", Qty(5_000), Some(day("2026-04-01")))]);
}

#[test]
fn a_due_on_a_flow_that_lends_nothing_is_said() {
    let book = broker("2026-01-12 checking -> jo (100 USD) due 2026-04-01\n2026-01-13 checking -> savings 5 USD due 2026-04-01\n2026-01-14 checking -> jo 100 USD due 2026-04-01\n  -> savings 40 USD\n2026-01-15 checking -> jo 100 USD due\n");
    assert_eq!(errors(&book), ["a `due` day is for money lent", "a `due` day is for money lent", "a `due` day is for money lent", "due when?"]);
    let labels: Vec<&str> = book.diagnostics.iter().take(3).map(|d| d.labels[0].text.as_str()).collect();
    assert_eq!(labels, ["a pending flow has not lent anything yet", "money lent goes between the owner and a party", "only a plain flow, with its amount, is lent"]);
    assert!(book.diagnostics[0].helps[0].message.contains("12 checking -> jo 600 USD due 04-01"), "{:?}", book.diagnostics[0].helps);
    assert!(book.claims.is_empty());
}

const ORDER: &str = "contract vti-monthly with schwab\n  buy VTI for 500 USD monthly on 20 from chase/checking\n";

#[test]
fn a_standing_order_buys_the_units_its_line_says_for_its_cash_and_a_lot_arrives() {
    let book = broker(&format!("{ORDER}2026-01-20 vti-monthly 1.620 VTI\n"));
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-01-20", Modality::Actual), rows(&[("checking", "market", 50_000), ("market", "trading", 1_620)]));
    let [lot] = &book.acquisitions[..] else { panic!("{:?}", book.acquisitions) };
    assert_eq!((book.place_name(lot.place), lot.units, lot.basis), ("trading", Qty(1_620), Qty(50_000)));
    let vti = book.unit("VTI").unwrap();
    let implied: Vec<Ratio> = book.prices.iter().filter(|p| p.unit == vti && !p.written).map(|p| p.per).collect();
    assert_eq!(implied, [Ratio::new(50_000 * 1_000, 1_620 * 100).unwrap()], "500.00 USD for 1.620 VTI");
}

#[test]
fn a_planned_standing_order_buys_at_the_last_price_and_makes_no_lot() {
    let book = broker(&format!("{ORDER}2026-01-20 VTI = 310.00 USD\n2026-01-20 vti-monthly 1.620 VTI\n"));
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(rows_on(&book, "2026-02-20", Modality::Planned), rows(&[("checking", "market", 50_000), ("market", "trading", 1_613)]), "500.00 at 310.00 is 1.6129 units, to the quantum");
    assert_eq!(book.acquisitions.len(), 1, "only what was bought is a lot");
    let unpriced = broker(&format!("{ORDER}2026-01-05 checking -> landlord 5 USD\n"));
    assert_eq!(errors(&unpriced), ["VTI has no price in USD by 2026-01-05, so what `vti-monthly` will buy is unknown"], "said once, and not for every occurrence");
    assert!(unpriced.diagnostics[0].helps[0].message.contains("2026-01-05 VTI = PRICE USD"), "{:?}", unpriced.diagnostics[0].helps);
}

#[test]
fn a_standing_order_arrives_in_the_account_its_party_is_or_holds_as_a_brokerage() {
    let named = broker("contract vti-monthly with fidelity/roth\n  buy VTI for 500 USD monthly on 20 from chase/checking\n2026-01-20 vti-monthly 1.620 VTI\n");
    assert_eq!(rows_on(&named, "2026-01-20", Modality::Actual)[1], ("market".to_owned(), "roth".to_owned(), Qty(1_620)), "the path the contract is with");
    let two = broker("contract vti-monthly with fidelity\n  buy VTI for 500 USD monthly on 20 from chase/checking\n");
    assert_eq!(errors(&two), ["`vti-monthly` promises nothing", "`fidelity` holds 2 brokerage accounts: which does VTI arrive in?"], "a term that is not read is no term");
    let choices: Vec<&str> = two.diagnostics[1].helps.iter().map(|h| h.edits[0].text.as_str()).collect();
    assert_eq!(choices, ["fidelity/brokerage", "fidelity/roth"]);
    let none = broker("contract vti-monthly with landlord\n  buy VTI for 500 USD monthly on 20 from chase/checking\n");
    assert_eq!(errors(&none), ["`vti-monthly` promises nothing", "`landlord` holds no brokerage account to buy VTI into"]);
}

#[test]
fn an_occurrence_of_a_standing_order_that_does_not_say_its_units_is_said() {
    let book = broker(&format!("{ORDER}2026-01-20 vti-monthly\n2026-02-20 vti-monthly 500 USD\n2026-03-20 vti-monthly 0 VTI\n"));
    assert_eq!(
        errors(&book),
        ["`vti-monthly` buys VTI, and this occurrence does not say how many", "`vti-monthly` buys VTI, and this is USD", "`vti-monthly` buys VTI, and this says none of it"]
    );
    assert_eq!(book.diagnostics[0].helps[0].message, "say the units the cash bought: `2026-01-20 vti-monthly UNITS VTI`");
}

#[test]
fn a_standing_order_that_is_not_one_is_said() {
    let book = broker(
        "2026-01-01 VTI = 300.00 USD\n2026-01-05 checking -> landlord 5 USD\ncontract a with schwab\n  buy VTI for 500 USD monthly on 20 into chase/checking\ncontract b with schwab\n  buy VTI for 500 EUR monthly on 20 from chase/checking\ncontract c with schwab\n  buy USD for 5 USD monthly on 20 from chase/checking\ncontract d with schwab\n  buy VTI for 500 USD monthly on 20 from chase/checking\n  -> chase/savings 5 USD\ncontract e with schwab\n  buy VTI for 500 USD monthly on 20 from chase/checking\n  share 50% for studio\ncontract f with schwab\n  buy VTI\n",
    );
    assert_eq!(
        errors(&book),
        [
            "`a` promises nothing",
            "a standing order spends from a place",
            "`b` promises nothing",
            "a standing order spends the base currency, USD",
            "`c` promises nothing",
            "`USD` is not held as lots, and a standing order buys lots",
            "a standing order's purchase is not split",
            "`e` shares a standing order's purchase, and only a term's own amount is shared",
            "`f` promises nothing",
            "buy VTI for how much?",
        ]
    );
}

mod changes;
mod extend;
mod facts;
mod mistakes;
mod parallel;
mod people;
mod sales_tax;
mod standing;
