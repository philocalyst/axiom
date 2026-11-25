//! A loss carried into the lots bought around its sale: the wash sale of `us/securities`, asked of the laws.


use axiom_laws::Outcome;
use axiom_testkit::*;

const HEAD: &str = "base USD
use std
use us
use us/securities

entity me : person
  born 1988-04-12
  filing single
  lives us/securities
  checking : deposit
  fidelity : brokerage
  schwab : brokerage

commodity VTI : fund
  precision 4
commodity BTC : crypto
  precision 4

opening 2024-01-01
  checking 100_000 USD

";

fn book(journal: &str) -> axiom_model::Book {
    inline(&[("book.ax", &format!("{HEAD}{journal}"))])
}

fn dollars(book: &axiom_model::Book, q: axiom_core::Qty) -> String {
    q.display(book.scale(book.base)).to_string()
}

/// The sale at a loss of 10 VTI, bought on 2025-01-10 at 100.00 and sold on 2025-03-03 at 80.00: 200.00 lost.
const LOSS: &str = "2025-01-10 checking -> fidelity 10 VTI @ 100.00 USD\n2025-03-03 fidelity 10 VTI -> checking @ 80.00 USD\n";

fn only_gain(outcome: &Outcome) -> axiom_model::Gain {
    assert_eq!(outcome.gains.len(), 1, "{:?}", outcome.gains);
    outcome.gains[0]
}

#[test]
fn a_loss_with_no_replacement_is_a_loss() {
    let book = book(LOSS);
    let (_, outcome) = run(&book, "2025-12-31");
    let sale = only_gain(&outcome);
    assert_eq!((dollars(&book, sale.gain()), sale.adjustment), ("-200.00".to_owned(), axiom_core::Qty::ZERO));
    assert_eq!(tally(&book, &outcome, 2025, "short-term-gains"), "-200.00");
}

#[test]
fn a_replacement_at_another_broker_takes_the_loss_and_the_laws_see_the_taxable_gain() {
    let book = book(&format!("{LOSS}2025-03-13 checking -> schwab 10 VTI @ 75.00 USD\n"));
    let (_, outcome) = run(&book, "2025-12-31");
    let sale = only_gain(&outcome);
    // The row keeps what was sold and what it cost; the loss is added back, so nothing is left to count.
    assert_eq!((dollars(&book, sale.gain()), dollars(&book, sale.adjustment), dollars(&book, sale.taxable())), ("-200.00".to_owned(), "200.00".to_owned(), "0.00".to_owned()));
    assert_eq!(tally(&book, &outcome, 2025, "short-term-gains"), "none");
    let lot = outcome.unsold.iter().find(|l| book.place_name(l.place) == "schwab").expect("the replacement is held");
    assert_eq!((dollars(&book, lot.basis), lot.acquired, lot.held_since), ("950.00".to_owned(), day("2025-03-13"), day("2025-03-13").add_days(-52)));
    // The book itself is as it was: its gain is the loss, and nothing in it carries.
    assert_eq!(book.gains[0].adjustment, axiom_core::Qty::ZERO);
}

#[test]
fn a_replacement_bought_before_the_sale_takes_the_loss_too_and_one_bought_after_the_window_does_not() {
    let before = book(&format!("2025-02-20 checking -> schwab 10 VTI @ 75.00 USD\n{LOSS}"));
    let (_, outcome) = run(&before, "2025-12-31");
    assert_eq!(dollars(&before, only_gain(&outcome).adjustment), "200.00");
    let late = book(&format!("{LOSS}2025-04-03 checking -> schwab 10 VTI @ 75.00 USD\n"));
    let (_, outcome) = run(&late, "2025-12-31");
    assert_eq!(only_gain(&outcome).adjustment, axiom_core::Qty::ZERO, "31 days after is outside the window");
    // And a replacement the run has not reached is not known: the horizon cuts the window short.
    let replaced = book(&format!("{LOSS}2025-03-13 checking -> schwab 10 VTI @ 75.00 USD\n"));
    let (_, outcome) = run(&replaced, "2025-03-10");
    assert_eq!(only_gain(&outcome).adjustment, axiom_core::Qty::ZERO);
}

#[test]
fn what_is_not_a_security_is_not_carried() {
    let book = book("2025-01-10 checking -> fidelity 1 BTC @ 40_000.00 USD\n2025-03-03 fidelity 1 BTC -> checking @ 30_000.00 USD\n2025-03-13 checking -> schwab 1 BTC @ 31_000.00 USD\n");
    let (_, outcome) = run(&book, "2025-12-31");
    assert_eq!(only_gain(&outcome).adjustment, axiom_core::Qty::ZERO);
    assert!(outcome.carried.is_empty(), "a law that admits nothing walks nothing again");
    assert_eq!(tally(&book, &outcome, 2025, "short-term-gains"), "-10000.00");
}

#[test]
fn the_replacement_sold_later_is_judged_by_the_term_of_what_it_replaced() {
    // Held 376 days when sold at a loss, so the replacement bought on 2025-02-01 is held since 2024-01-22, and long-term
    // when it is sold four weeks later, against the 900.00 it has for basis.
    let journal = "2024-01-10 checking -> fidelity 10 VTI @ 100.00 USD
2025-01-20 fidelity 10 VTI -> checking @ 80.00 USD
2025-02-01 checking -> fidelity 10 VTI @ 70.00 USD
2025-03-01 fidelity 10 VTI -> checking @ 95.00 USD
";
    let book = book(journal);
    let (_, outcome) = run(&book, "2025-12-31");
    let sold = outcome.gains.iter().find(|g| g.sold == day("2025-03-01")).expect("the second sale");
    assert_eq!((dollars(&book, sold.basis), dollars(&book, sold.gain()), sold.acquired, sold.held_since, sold.long), ("900.00".to_owned(), "50.00".to_owned(), day("2025-02-01"), day("2024-01-22"), true));
    assert_eq!(tally(&book, &outcome, 2025, "long-term-gains"), "50.00");
    assert_eq!(tally(&book, &outcome, 2025, "short-term-gains"), "none", "the first loss was carried, and the second sale is not short-term");
    // Held 28 days and bought at 700.00, the same sale would be a short-term gain of 250.00.
    assert_eq!(book.gains.iter().find(|g| g.sold == day("2025-03-01")).map(|g| (dollars(&book, g.gain()), g.long)), Some(("250.00".to_owned(), false)));
}

#[test]
fn only_the_units_that_replace_a_loss_carry_it_and_the_rest_of_the_lot_is_sold_on_its_own_terms() {
    // 80.00 is lost on 4 units. Of the 10 bought after, 4 take it: 280.00 and the loss, held since 2024-01-22. The 6 others
    // cost 420.00 and are held from 2025-02-01, so selling them is a short-term gain of 30.00 and nothing else is counted.
    let journal = "2024-01-10 checking -> fidelity 4 VTI @ 100.00 USD
2025-01-20 fidelity 4 VTI -> checking @ 80.00 USD
2025-02-01 checking -> fidelity 10 VTI @ 70.00 USD
2025-03-01 fidelity 6 VTI -> checking @ 75.00 USD
";
    let book = book(journal);
    let (_, outcome) = run(&book, "2025-12-31");
    let second = outcome.gains.iter().find(|g| g.sold == day("2025-03-01")).expect("the second sale");
    assert_eq!((dollars(&book, second.basis), dollars(&book, second.gain()), second.held_since, second.long), ("420.00".to_owned(), "30.00".to_owned(), day("2025-02-01"), false));
    assert_eq!(tally(&book, &outcome, 2025, "short-term-gains"), "30.00");
    assert_eq!(tally(&book, &outcome, 2025, "long-term-gains"), "none");
    let [piece] = outcome.unsold[..] else { panic!("one piece is left: {:?}", outcome.unsold) };
    assert_eq!((dollars(&book, piece.basis), piece.acquired, piece.held_since), ("360.00".to_owned(), day("2025-02-01"), day("2024-01-22")));
}
