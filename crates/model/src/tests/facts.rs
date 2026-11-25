//! Facts typed once, where they are declared: the kinds Rust names, a place's traits, the words slots go by, the values
//! slots hold, a commodity's kind, and what a code is given on.

use axiom_syntax::{Help, Vocabulary};

use super::*;
use crate::{At, CodeRule, Known, KnownSlot, MARKET, On};

// ─── Known kinds and what a place is ────────────────────────────────────────────────────────────────────────────────

const ACCOUNTS: &str = "base USD
use std
entity me : person
  checking : deposit
  wallet : cash
  visa : credit-card
entity schwab : broker
  trading : brokerage
entity acme : employer
";

#[test]
fn every_known_kind_is_the_kind_of_its_name() {
    let book = book(&[("b.ax", ACCOUNTS)]);
    for known in Known::ALL {
        let kind = book.known(known).unwrap_or_else(|| panic!("std declares {}", known.name()));
        assert_eq!(book.kinds[kind].name, known.name());
        assert_eq!(book.kind(known.name()), Some(kind), "the same kind a book's text would name");
    }
}

#[test]
fn a_place_knows_which_known_kinds_its_own_is_under() {
    let book = book(&[("b.ax", ACCOUNTS)]);
    let place = |name: &str| book.place(name).unwrap();
    assert!(book.is(place("checking"), Known::Deposit) && book.is(place("checking"), Known::Asset), "a deposit is an asset");
    assert!(book.is(place("wallet"), Known::Deposit), "cash is a deposit");
    assert!(!book.is(place("checking"), Known::Card) && !book.is(place("checking"), Known::Debt));
    assert!(book.is(place("visa"), Known::Card) && book.is(place("visa"), Known::Debt), "a credit card is a card, and a debt");
    assert!(book.is(place("trading"), Known::Brokerage));
    assert!(book.is(place("acme"), Known::Entity) && !book.is(place("acme"), Known::Taxpayer));
    assert!(book.is(ME, Known::Taxpayer) && book.is(ME, Known::Entity), "the owner is a person");
    assert!(!book.is(MARKET, Known::Entity), "a place of no kind is none of them");
}

#[test]
fn a_commodity_issuer_has_the_traits_of_the_commodity_kind() {
    let book = book(&[("b.ax", ACCOUNTS)]);
    let issuer = |name: &str| book.issuer(book.unit(name).unwrap());
    assert!(book.is(issuer("USD"), Known::Currency) && book.is(issuer("USD"), Known::Commodity));
    assert!(book.is(issuer("SQFT"), Known::Measure) && book.is_measure(book.unit("SQFT").unwrap()));
    assert!(!book.is_measure(book.unit("USD").unwrap()));
    assert_eq!(book.units[book.unit("USD").unwrap().0 as usize].kind, book.known(Known::Currency), "USD is written `commodity USD : currency`");
}

#[test]
fn the_place_a_loan_makes_is_a_loan_and_a_debt() {
    let text = "base USD\nuse std\nentity me : person\n  checking : deposit\nentity rocket : lender\ncontract home-loan with rocket\n  loan 1_200 USD on 2026-01-01 at 12% over 1y\n  monthly on 15 from checking\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let home = book.place("home-loan").unwrap();
    assert!(book.is(home, Known::Loan) && book.is(home, Known::Debt) && !book.is(home, Known::Asset));
}

#[test]
fn a_commodity_whose_kind_nothing_declares_is_said_with_the_nearest() {
    let book = book(&[("b.ax", "base USD\nuse std\ncommodity ZZZ : curency\n")]);
    assert_eq!(messages(&book), ["no kind is called `curency`"]);
    assert_eq!(book.diagnostics[0].helps[0].message, "did you mean `currency`?");
    assert_eq!(book.units[book.unit("ZZZ").unwrap().0 as usize].kind, None);
}

// ─── Words ──────────────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_slot_and_each_of_its_options_is_a_word_the_book_keeps_once() {
    let book = book(&[("b.ax", ACCOUNTS)]);
    let filing = book.word("filing").unwrap();
    let (single, joint) = (book.word("single").unwrap(), book.word("joint").unwrap());
    assert_eq!([book.word_name(filing), book.word_name(single), book.word_name(joint)], ["filing", "single", "joint"]);
    assert_eq!(book.word("sideways"), None, "a word nothing declares");
    let mut seen = book.words.clone();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), book.words.len(), "`has filing one of single | joint` and `has coverage one of ...` never repeat a word");
    assert_eq!(book.words.iter().position(|w| w == "filing"), Some(filing.0 as usize), "a word is its place in the list");
}

// ─── Values ─────────────────────────────────────────────────────────────────────────────────────────────────────────

const WORKSHOP: &str = "base USD
use std

kind gadget : thing
  has made date
  has count number
  has working bool
  has tax percent
  has price amount
  has floor SQFT
  has goal purpose
  has grade one of a | b
  has maker merchant
entity me : person
entity acme : merchant
asset g : gadget
";

fn workshop(lines: &str) -> Book {
    let written: String = lines.lines().map(|l| format!("  {l}\n")).collect();
    book(&[("b.ax", &format!("{WORKSHOP}{written}"))])
}

fn value(book: &Book, slot: &str) -> Option<Value> {
    book.slot(book.place("g").unwrap(), book.word(slot).unwrap()).map(|prop| prop.value)
}

#[test]
fn a_value_is_kept_as_the_type_of_its_slot() {
    let book = workshop("made 2026-03-15\ncount 1_200\nworking true\ntax 4.5%\nprice 1_000 USD\nfloor 1_200 SQFT\ngoal groceries\ngrade b\nmaker acme");
    assert_eq!(errors(&book), Vec::<String>::new());
    let (usd, sqft) = (book.unit("USD").unwrap(), book.unit("SQFT").unwrap());
    assert_eq!(value(&book, "made"), Some(Value::Day(day("2026-03-15"))));
    assert_eq!(value(&book, "count"), Some(Value::Number(Ratio { num: 1_200, den: 1 })));
    assert_eq!(value(&book, "working"), Some(Value::Bool(true)));
    assert_eq!(value(&book, "tax"), Some(Value::Percent(Ratio { num: 9, den: 200 })));
    assert_eq!(value(&book, "price"), Some(Value::Amount(Qty(100_000), usd)), "an amount of a commodity, at its scale");
    assert_eq!(value(&book, "floor"), Some(Value::Measure(Qty(120_000), sqft)), "SQFT is counted to the cent, as it is declared");
    assert_eq!(value(&book, "goal"), Some(Value::Purpose(book.purpose("groceries").unwrap())));
    assert_eq!(value(&book, "grade"), Some(Value::Choice(book.word("b").unwrap())));
    assert_eq!(value(&book, "maker"), Some(Value::Entity(book.place("acme").unwrap())));
    let g = book.place("g").unwrap();
    let at = book.slot(g, book.word("made").unwrap()).unwrap().at;
    assert_eq!(book.text(at), "made", "a value says where its line is written");
}

#[test]
fn a_value_that_is_not_of_its_slots_type_is_said_and_not_kept() {
    let lines = "made yesterday\ncount lots\ncount 12 14\nworking yes\ntax lots\ngoal nothing\ngrade c\nmaker me\nprice 12\nfloor 12 SQFTT\nfloor 12 USD";
    let book = workshop(lines);
    assert_eq!(
        messages(&book),
        [
            "`made yesterday`: not a date: write it `2026-03-15`",
            "`count lots`: not a number",
            "`count 12 14`: `14` is not read after it",
            "`working yes`: write `true` or `false`",
            "`tax lots`: not a percentage: write it `4.5%`",
            "`goal nothing`: no purpose is called `nothing`",
            "`grade c`: it is one of `a`, `b`",
            "`maker me`: `me` is not a merchant",
            "`price 12`: an amount is a number and its commodity: `1_000 USD`",
            "`floor 12 SQFTT`: no commodity is called `SQFTT`",
            "`floor 12 USD`: it is an amount of SQFT, not of USD",
        ]
    );
    assert!(book.places[book.place("g").unwrap().0 as usize].props.is_empty(), "a value that does not type is not kept");
}

#[test]
fn a_measure_with_no_commodity_has_one_sure_fix_and_a_misspelt_one_the_nearest() {
    let book = workshop("floor 1_200\nfloor 12 SQFTT");
    let missing = &book.diagnostics[0];
    assert_eq!(missing.message, "`floor 1_200`: an amount of SQFT is a number and SQFT");
    let [Help { message, edits, sure: true }] = &missing.helps[..] else { panic!("one sure fix: {:?}", missing.helps) };
    assert_eq!(message, "write it in SQFT");
    let edit = &edits[0];
    assert_eq!((edit.span.start == edit.span.end, edit.text.as_str()), (true, " SQFT"), "an insertion");
    assert!(book.sources[edit.file as usize].1[..edit.span.start as usize].ends_with("floor 1_200"), "it goes at the end of the line");

    let misspelt = &book.diagnostics[1];
    let edit = &misspelt.helps[0].edits[0];
    assert_eq!((misspelt.helps[0].message.as_str(), edit.text.as_str(), book.text(At { file: edit.file, span: edit.span })), ("did you mean `SQFT`?", "SQFT", "SQFTT"));
}

#[test]
fn an_amount_finer_than_its_commodity_is_said_and_not_rounded() {
    let book = workshop("price 1_000.123 USD");
    assert_eq!(errors(&book).len(), 1);
    assert!(book.diagnostics[0].message.starts_with("`price 1_000.123 USD`: `1_000.123`"), "{}", book.diagnostics[0].message);
    assert_eq!(value(&book, "price"), None);
}

#[test]
fn a_property_a_kind_has_no_slot_for_is_said_and_one_it_does_not_read_yet_is_not_kept() {
    let book = workshop("colour red\nmade 2026-01-01");
    assert_eq!(messages(&book), ["a gadget has no `colour`"]);
    assert!(value(&book, "made").is_some(), "the line around it is read");
    let book = workshop("made 2026-01-01\nshare 50% for acme\ncolour red");
    assert_eq!(messages(&book), ["`share` is not read by this version of Axiom"], "after a line not read, the lines under it are likely its own");
    assert!(value(&book, "made").is_some());
}

// ─── Kinds' defaults ────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_kinds_defaults_are_typed_and_pass_down_with_a_kinds_own_before_its_parents() {
    let text = "base USD\nuse std\nkind elder : person\n  filing joint\nentity me : person\nentity gran : elder\nentity pat : elder\n  filing single\nentity family : household\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let (filing, blind) = (book.word("filing").unwrap(), book.word("blind").unwrap());
    let value = |name: &str, slot| book.slot(book.place(name).unwrap(), slot).map(|prop| prop.value);
    let choice = |name: &str| Some(Value::Choice(book.word(name).unwrap()));
    assert_eq!(value("me", filing), choice("single"), "`person` says `filing single`");
    assert_eq!(value("gran", filing), choice("joint"), "`elder` says its own, and it shadows `person`'s");
    assert_eq!(value("pat", filing), choice("single"), "a place's own value shadows its kind's");
    assert_eq!(value("family", filing), choice("joint"), "`household` says `filing joint`");
    let sighted = Some(Value::Bool(false));
    assert_eq!([value("me", blind), value("gran", blind), value("pat", blind)], [sighted; 3], "`person` says `blind false`, for every kind under it");
    assert_eq!(value("family", blind), None, "and a household, which is no person, says nothing");
    let elder = &book.kinds[book.kind("elder").unwrap()];
    let slots: Vec<&str> = elder.defaults.iter().map(|p| book.word_name(p.slot)).collect();
    assert_eq!(slots, ["filing", "blind", "disabled", "student", "educator", "undergraduate", "aotc-years", "special-needs", "lived-apart"], "its own first, then those it inherits");
}

#[test]
fn a_default_that_is_not_of_its_slots_type_is_said_and_the_kind_still_inherits() {
    let text = "base USD\nuse std\nkind odd : taxpayer\n  filing sideways\n  colour red\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["`filing sideways`: it is one of `single`, `joint`, `separate`, `head-of-household`, `surviving-spouse`", "`colour` says nothing under kind `odd`"]);
    let odd = &book.kinds[book.kind("odd").unwrap()];
    assert_eq!(odd.defaults.iter().map(|p| book.word_name(p.slot)).collect::<Vec<_>>(), ["lived-apart"], "nothing was kept for `filing`");
}

#[test]
fn the_slots_rust_reads_are_resolved_to_their_words_once() {
    let said = book(&[("b.ax", "base USD\nuse std\nkind home : thing\n  has in-service date optional\nasset house : home\n")]);
    for slot in KnownSlot::ALL {
        let word = said.known_slot(*slot).unwrap_or_else(|| panic!("a kind of std or of the book has {}", slot.word()));
        assert_eq!(said.word_name(word), slot.word());
    }
    let silent = book(&[("b.ax", "base USD\nuse std\n")]);
    assert_eq!(silent.known_slot(KnownSlot::InService), None, "no kind of this book has a slot of that name");
    assert!(silent.known_slot(KnownSlot::Born).is_some(), "std's person has one");
}

// ─── What a code is given on ────────────────────────────────────────────────────────────────────────────────────────

fn rules(book: &Book) -> Vec<(&str, Option<On>)> {
    book.code_rules.iter().map(|CodeRule { pattern, on, .. }| (pattern.as_str(), *on)).collect()
}

#[test]
fn a_code_is_given_on_a_place_a_kind_or_a_claim_and_each_name_is_resolved_where_it_is_declared() {
    let text = "base USD
use std
entity me : person
  checking : deposit
  vault : deposit
code check-* on deposit
code tax-* on vault
code inv-* on debt-claim
code rent-* shared-*
  on claim
code plain-*
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let deposit = book.known(Known::Deposit).unwrap();
    assert_eq!(
        rules(&book),
        [
            ("check-*", Some(On::Kind(deposit))),
            ("tax-*", Some(On::Place(book.place("vault").unwrap()))),
            ("inv-*", Some(On::Claim)),
            ("rent-*", Some(On::Claim)),
            ("shared-*", Some(On::Claim)),
            ("plain-*", None),
        ]
    );
}

#[test]
fn a_code_given_on_a_name_nothing_declares_is_said_once_with_the_nearest() {
    let text = "base USD\nuse std\nentity me : person\n  checking : deposit\ncode check-* chek-*\n  on depsit\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["no place or kind is called `depsit`"]);
    let help = &book.diagnostics[0].helps[0];
    assert_eq!((help.message.as_str(), help.edits[0].text.as_str()), ("did you mean `deposit`?", "deposit"));
    assert!(book.code_rules.is_empty(), "a rule given on nothing is none");
}

#[test]
fn a_code_given_on_a_line_that_touches_none_of_what_it_is_for_is_said() {
    let text = "base USD
use std
entity me : person
  checking : deposit
  vault : deposit
entity cafe #dining
code tax-* on vault
code check-* on deposit
2026-01-05 checking -> cafe 5 USD ^tax-1
2026-01-06 checking -> cafe 5 USD ^check-1
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["`^tax-1` is given on a line that touches no vault"]);
    let rule = book.diagnostics[0].labels.iter().find(|l| l.text.contains("is for a vault")).expect("the rule is named");
    assert_eq!(book.text(At { file: rule.file, span: rule.span }), "code tax-* on vault");
}

// ─── What an account holds ──────────────────────────────────────────────────────────────────────────────────────────

const WALLETS: &str = "base USD
use std
commodity BTC : crypto
  precision 8
commodity ETH : crypto
  precision 8
entity me : person
  checking : deposit
entity coinbase : broker
  wallet : brokerage
    holds ETH, USD
";

#[test]
fn an_account_that_says_what_it_holds_is_given_nothing_else() {
    let book = |journal: &str| book(&[("a.ax", WALLETS), ("journal.ax", journal)]);
    let fine = book("2026-01-05 checking -> wallet 2 ETH @ 3_000 USD\n");
    assert_eq!(errors(&fine), Vec::<String>::new());
    let wrong = book("2026-01-05 checking -> wallet 0.1 BTC @ 60_000 USD\n2026-01-06 wallet 0.1 BTC -> checking @ 61_000 USD\n");
    assert_eq!(messages(&wrong), ["`wallet` holds ETH, USD, and this moves BTC into it", "`wallet` holds ETH, USD, and this moves BTC out of it"], "each line once");
    let fix = &wrong.diagnostics[0].helps[0];
    assert_eq!((fix.message.as_str(), fix.edits[0].text.as_str()), ("let `wallet` hold BTC too", ", BTC"));
    assert!(wrong.sources[0].1[..fix.edits[0].span.start as usize].ends_with("holds ETH, USD"), "the fix goes at the end of the line");
}

#[test]
fn what_an_account_holds_is_each_a_commodity_and_a_budget_is_of_a_purpose() {
    let book = book(&[("a.ax", &WALLETS.replace("holds ETH, USD", "holds ETH, UDS\n    budget 50 USD monthly"))]);
    assert_eq!(messages(&book), ["no commodity is called `UDS`", "a budget is of a purpose, not of a place"]);
    assert_eq!(book.places[book.place("wallet").unwrap().0 as usize].said.holds, None, "a list with a mistake in it holds nothing against anyone");
}

#[test]
fn the_facts_are_shared_by_reference_between_threads_and_a_book_reads_as_them() {
    fn shared<T: Sync>() {}
    shared::<crate::Facts>();
    let book = book(&[("a.ax", WALLETS)]);
    let facts: &crate::Facts = &book;
    assert_eq!(facts.place("wallet"), book.place("wallet"));
}
