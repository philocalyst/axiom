//! What a place says of itself, what a kind makes of what arrives, restricted money after it arrives, and the entities
//! the owner owns.

use axiom_core::Span as Length;
use axiom_engine::{Purpose, Row};

use super::*;
use crate::claims::{self, Claim, ClaimAssert};
use crate::{At, Basis, Line, Lines, MARKET, ME};

// ─── What a place says of itself: owners, households, residences, liquidity ─────────────────────────────────────────

const HOUSEHOLD: &str = "base USD
use std
entity family : household
entity me : person
  member family
  checking : deposit
entity jordan : person
  member family
  wallet : cash
entity chase : bank
  joint : deposit
    owner family
  savings : deposit
entity acme : employer
";

#[test]
fn a_place_is_the_owners_unless_it_says_whose_or_is_held_at_a_taxpayer() {
    let book = book(&[("b.ax", HOUSEHOLD)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let place = |name: &str| book.place(name).unwrap();
    assert_eq!(book.owner(place("checking")), ME, "held at the taxpayer who is the owner");
    assert_eq!(book.owner(place("wallet")), place("jordan"), "held at another taxpayer");
    assert_eq!(book.owner(place("joint")), place("family"), "it says whose");
    assert_eq!(book.owner(place("savings")), ME, "an account at a bank is the owner's");
    assert_eq!(book.owner(place("acme")), place("acme"), "an entity owns itself");
    assert_eq!(book.owner(MARKET), ME);
}

#[test]
fn a_member_belongs_to_the_household_it_names() {
    let book = book(&[("b.ax", HOUSEHOLD)]);
    let place = |name: &str| book.place(name).unwrap();
    assert_eq!(book.household(ME), Some(place("family")));
    assert_eq!(book.household(place("jordan")), Some(place("family")));
    assert_eq!(book.household(place("family")), None);
    assert_eq!(book.household(place("checking")), None);
}

#[test]
fn an_owner_that_is_no_entity_is_said_with_the_nearest() {
    let unknown = book(&[("b.ax", &HOUSEHOLD.replace("owner family", "owner famly"))]);
    let d = &unknown.diagnostics[0];
    assert_eq!(d.message, "no entity is called `famly`");
    assert_eq!(d.helps[0].message, "did you mean `family`?");
    let edit = &d.helps[0].edits[0];
    assert_eq!((edit.text.as_str(), unknown.text(At { file: edit.file, span: edit.span })), ("family", "famly"), "the fix replaces the name and not the line");
    assert_eq!(unknown.owner(unknown.place("joint").unwrap()), ME, "an owner nobody declared owns nothing");

    let account = book(&[("b.ax", &HOUSEHOLD.replace("member family\n  checking", "member checking\n  checking"))]);
    assert_eq!(messages(&account), ["`checking` is not an entity, and `member` names one"]);
}

#[test]
fn a_property_said_twice_or_under_what_has_none_is_said() {
    let twice = book(&[("b.ax", &HOUSEHOLD.replace("  member family\n  checking", "  member family\n  member jordan\n  checking"))]);
    assert_eq!(messages(&twice), ["`member` is said twice"]);
    assert_eq!(twice.household(ME), Some(twice.place("family").unwrap()), "the first line is read");

    let text = "base USD\nentity me : person\n  lives us\n  liquidity 3d\n  checking : deposit\n    lives us\nentity chase : bank\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["a person has no `liquidity`", "a deposit has no `lives`"]);
}

#[test]
fn a_kind_that_names_who_may_own_its_things_is_held_to_it() {
    let text = "base USD
use std
kind plan : asset
  owner taxpayer
entity me : person
entity pat : person
entity chase : bank
  a : plan
    owner chase
  b : plan
    owner pat
  c : plan
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["`a` is owned by `chase`, and a plan belongs to a taxpayer"]);
    let d = &book.diagnostics[0];
    assert_eq!(d.labels[0].text, "`chase` is not a taxpayer");
    assert_eq!(d.helps.iter().map(|h| h.message.as_str()).collect::<Vec<_>>(), ["make `me` its owner", "make `pat` its owner"]);
    assert!(d.helps.iter().all(|h| !h.sure), "who owns it is a choice");
    assert_eq!(d.applicable(false), None);

    let misspelt = book_with_kind("owner taxpyer");
    assert_eq!(messages(&misspelt), ["no kind is called `taxpyer`"]);
    assert_eq!(misspelt.diagnostics[0].helps[0].message, "did you mean `taxpayer`?");
    let not_entity = book_with_kind("owner deposit");
    assert_eq!(messages(&not_entity), ["`deposit` is not a kind of entity, and an owner is one"]);
}

fn book_with_kind(line: &str) -> Book {
    book(&[("b.ax", &format!("base USD\nuse std\nkind plan : asset\n  {line}\n"))])
}

#[test]
fn a_residence_is_typed_and_its_system_is_used_without_a_use_line() {
    let text = "base USD
entity me : person
  lives us/ca/san-francisco until 2025-06-30
  lives toy from 2025-07-01
";
    let book = book(&[("b.ax", text), ("toy.ax", "system toy\n")]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let residences: Vec<_> = book.residences(ME).iter().map(|r| (book.systems()[r.system].name.as_str(), r.from, r.until)).collect();
    assert_eq!(residences, [("us/ca/san-francisco", None, Some(day("2025-06-30"))), ("toy", Some(day("2025-07-01")), None)]);
    let toy = book.system("toy").expect("a system a file declares is known");
    assert_eq!((book.residences(ME)[1].system, toy.index()), (toy, crate::SYSTEMS.len()), "the project's systems are numbered after those Axiom ships");
    let loaded = |system: &str| book.sources.iter().any(|(path, _)| path == &format!("<{system}>"));
    assert!(loaded("us/ca/san-francisco") && loaded("us/ca") && loaded("us"), "the system a residence names is used, with everything it uses");
    assert!(!loaded("us/ny"), "and no other");
    assert_eq!(book.resident(), Some(ME));
}

#[test]
fn the_resident_is_the_entity_with_a_residence_and_me_comes_first() {
    let text = "base USD\nentity jordan : person\n  lives us\nentity me : person\n  lives us\n";
    let both = book(&[("b.ax", text)]);
    assert_eq!(both.resident(), Some(ME));
    let neither = book(&[("b.ax", "base USD\nentity jordan : person\nentity me : person\n")]);
    assert_eq!(neither.resident(), None);
    let only = book(&[("b.ax", "base USD\nentity me : person\nentity jordan : person\n  lives us\n")]);
    assert_eq!(only.resident(), only.place("jordan"));
}

#[test]
fn a_residence_that_cannot_be_read_is_said_where_it_is_written() {
    let book_of = |lives: &str| book(&[("b.ax", &format!("base USD\nentity me : person\n  {lives}\n"))]);
    let tomorrow = book_of("lives us from tomorrow");
    assert_eq!((tomorrow.diagnostics[0].code, tomorrow.diagnostics[0].message.as_str()), (Code::Residence, "`from` takes a date such as 2025-06-30"));
    assert_eq!(tomorrow.text(At { file: 0, span: tomorrow.diagnostics[0].labels[0].span }), "lives us from tomorrow");
    assert!(tomorrow.residences(ME).is_empty());

    let backwards = book_of("lives us from 2026-02-01 until 2026-01-01");
    assert_eq!(messages(&backwards), ["`us` would end 2026-01-01, before it begins 2026-02-01"]);
    assert_eq!(messages(&book_of("lives us sometimes")), ["`sometimes` is neither `from` nor `until`"]);
}

#[test]
fn a_residence_in_no_system_names_the_nearest() {
    let book = book(&[("b.ax", "base USD\nentity me : person\n  lives us/ny/nyx\n")]);
    let d = &book.diagnostics[0];
    assert_eq!(d.message, "no system is called `us/ny/nyx`");
    assert_eq!(d.helps[0].message, "did you mean `us/ny/nyc`?");
    let edit = &d.helps[0].edits[0];
    assert_eq!(book.text(At { file: edit.file, span: edit.span }), "us/ny/nyx");
    assert!(d.notes[0].contains("the systems Axiom ships"), "{:?}", d.notes);
    assert!(book.residences(ME).is_empty(), "a residence nothing governs is not kept");
}

#[test]
fn a_place_takes_as_long_as_it_says_else_as_its_kind_says() {
    let text = "base USD
use std
kind slow : asset
  liquidity 5d
kind slower : slow
entity chase : bank
  a : slow
  b : slower
  c : slow
    liquidity 2w
  d : deposit
commodity COIN : crypto
commodity ROCK
  liquidity 1m
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let liquidity = |name: &str| book.liquidity(book.place(name).unwrap());
    assert_eq!([liquidity("a"), liquidity("b"), liquidity("c"), liquidity("d")], [Some(Length::days(5)), Some(Length::days(5)), Some(Length::days(14)), None]);
    let unit = |name: &str| book.unit_liquidity(book.unit(name).unwrap());
    assert_eq!([unit("COIN"), unit("ROCK"), unit("USD")], [Some(Length::days(1)), Some(Length::months(1)), None], "a commodity's own, else its kind's");
}

#[test]
fn a_liquidity_that_is_no_length_is_said() {
    let text = "base USD\nkind slow : asset\n  liquidity soon\nentity chase : bank\n  a : slow\n    liquidity a while\n  b : slow\n    liquidity 3d\n    liquidity 4d\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(messages(&book), ["`liquidity soon`: a liquidity is a length of time", "`liquidity a while`: a liquidity is a length of time", "`liquidity` is said twice"]);
    assert_eq!(book.diagnostics[0].helps[0].message, "write days, weeks, months or years: `liquidity 3d`, `2w`, `6m`, `1y`");
}

#[test]
fn a_deferred_kind_counts_what_is_not_said_to_be_counted_at_cost_as_none() {
    let text = "base USD
kind vault : asset
  deferred
kind vault-cost : vault
  basis cost
kind vault-sub : vault
kind plain : asset
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let basis = |name: &str| book.kinds[book.kind(name).unwrap()].basis;
    assert_eq!([basis("vault"), basis("vault-cost"), basis("vault-sub"), basis("plain")], [Some(Basis::Zero), Some(Basis::Cost), Some(Basis::Zero), None]);
    assert!(book.kinds[book.kind("vault-sub").unwrap()].deferred && !book.kinds[book.kind("plain").unwrap()].deferred);
}

#[test]
fn a_claim_under_a_kind_is_not_yet_and_not_dropped() {
    let book = book_with_kind("claim");
    assert_eq!(messages(&book), ["`claim` is not read by this version of Axiom"]);
    assert_eq!(book.diagnostics[0].code, Code::NotYet);
    assert!(book.diagnostics[0].helps[0].message.contains("ben owes me"), "{:?}", book.diagnostics[0].helps);
}

// ─── What a kind makes of what arrives ──────────────────────────────────────────────────────────────────────────────

const PLANS: &str = "base USD
use std
kind plan : asset
  takes pre-tax-deferral from wages
kind roth : plan
  takes transfer from wages
kind other : plan
entity me : person
  checking : deposit
  k : plan
  r : roth
  o : other
entity acme : employer
2026-01-15 k <- acme 500 USD
2026-01-15 r <- acme 400 USD
2026-01-15 o <- acme 300 USD #wages
2026-01-15 checking <- acme 3_000 USD
2026-01-16 checking -> k 50 USD #wages
";

#[test]
fn a_kind_makes_another_purpose_of_what_arrives_from_outside_and_its_children_inherit_it() {
    let book = book(&[("b.ax", PLANS)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let purposes: Vec<&str> = book.flows.purpose.iter().map(|&p| book.purpose_name(p)).collect();
    assert_eq!(purposes, ["pre-tax-deferral", "transfer", "pre-tax-deferral", "wages", "wages"], "a roth says its own, `other` has its parent's, a deposit takes nothing, and the owner's own move says its own");
    let takes = |name: &str| book.kinds[book.kind(name).unwrap()].takes.len();
    assert_eq!([takes("plan"), takes("roth"), takes("other")], [1, 1, 1], "a child's take of the same purpose replaces its parent's");
}

/// What each actual row that moved into `place` was for.
fn purposes_into<'a>(book: &'a Book, place: &str) -> Vec<&'a str> {
    let (place, f) = (book.place(place).unwrap(), &book.flows);
    (0..f.len()).filter(|&i| f.to[i] == place && f.modality[i] == Modality::Actual).map(|i| book.purpose_name(f.purpose[i])).collect()
}

#[test]
fn a_leg_of_a_line_that_arrived_from_outside_arrives_as_the_head_did() {
    let stub = "base USD
use std
kind plan : asset
  takes pre-tax-deferral from wages
entity me : person
  checking : deposit
  k : plan
  j : plan
entity acme : employer
entity irs : tax-authority
2026-01-15 me <- acme 8_000 USD
  -> k 800 USD
  -> j 100 USD #wages
  -> irs 880 USD
  -> checking ...
contract paycheck with acme
  8_000 USD monthly on 13 into me
  from 2026-02-13
  -> k 800 USD
  -> checking ...
2026-02-13 paycheck
";
    let book = book(&[("b.ax", stub)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(purposes_into(&book, "k"), ["pre-tax-deferral", "pre-tax-deferral"], "the stub's leg and the contract's are the deferral, as `acme -> k 800 USD` is");
    assert_eq!(purposes_into(&book, "j"), ["wages"], "a leg that says its own purpose keeps it");
    assert_eq!(purposes_into(&book, "checking"), ["wages", "wages"], "a place that takes nothing leaves the head's purpose");
}

#[test]
fn a_take_that_names_no_purpose_names_the_nearest() {
    let book = book(&[("b.ax", "base USD\nuse std\nkind plan : asset\n  takes pre-tax-deferal from wages\n")]);
    let d = &book.diagnostics[0];
    assert_eq!(d.message, "no purpose is called `pre-tax-deferal`");
    assert_eq!(d.helps[0].message, "did you mean `pre-tax-deferral`?");
    let at = d.primary().unwrap();
    assert_eq!(book.text(At { file: at.file, span: at.span }), "pre-tax-deferal");
    let bad = book_with_kind("takes wages");
    assert_eq!(messages(&bad), ["a `takes` line names what an arrival becomes and what it was"]);
    assert_eq!(bad.diagnostics[0].helps[0].message, "write `takes pre-tax-deferral from wages`");
}

// ─── Restricted money after it arrives ──────────────────────────────────────────────────────────────────────────────

fn row_on(book: &Book, on: &str) -> usize {
    book.flows.day.iter().position(|&d| d == day(on)).unwrap()
}

#[test]
fn a_spend_draws_the_money_it_may_use_first_and_a_grants_only_when_nothing_else_is_left() {
    let text = "base USD
use std
purpose education
entity me : person
  checking : deposit
entity foundation : grant
  grant-purpose education
entity school #education
entity cafe #dining
opening 2026-01-01
  checking 500 USD
2026-01-05 checking <- foundation 1_000 USD
2026-01-06 checking -> school 400 USD
2026-01-07 checking -> cafe 100 USD
2026-01-08 checking -> cafe 500 USD
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let (foundation, usd) = (book.place("foundation").unwrap(), book.base);
    let draw = |on: &str| -> Vec<(Place, Qty)> { book.draws(row_on(&book, on)).iter().map(|d| (d.tie, d.amount)).collect() };
    assert_eq!(draw("2026-01-06"), [(foundation, Qty(40_000))], "what the grant allows is paid from the grant first");
    assert_eq!(draw("2026-01-07"), Vec::new(), "what it does not allow is paid from untied money");
    assert_eq!(draw("2026-01-08"), [(foundation, Qty(10_000))], "and from the grant's only when the rest has run out");
    let left = |on: &str| book.remaining(foundation, day(on)).collect::<Vec<_>>();
    assert_eq!([left("2026-01-04"), left("2026-01-05"), left("2026-01-06"), left("2026-01-07"), left("2026-01-08")], [vec![(usd, Qty::ZERO)], vec![(usd, Qty(100_000))], vec![(usd, Qty(60_000))], vec![(usd, Qty(60_000))], vec![(usd, Qty(50_000))]]);
    assert_eq!(book.held(day("2026-01-08")), [(foundation, Qty(50_000))]);
}

#[test]
fn an_envelopes_money_is_spent_by_its_own_flows_and_by_no_others() {
    let text = "base USD
use std
entity me : person
  checking : deposit
  savings : deposit
entity trip-fund : envelope
  via savings
entity hotel #travel
entity cafe #dining
opening 2026-01-01
  checking 1_000 USD
  savings 300 USD
2026-01-05 checking -> savings 250 USD for trip-fund
2026-01-10 savings -> cafe 50 USD
2026-01-20 trip-fund -> hotel 100 USD
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let trip = book.place("trip-fund").unwrap();
    assert!(book.draws(row_on(&book, "2026-01-10")).is_empty(), "the savings that pay for a cafe are the owner's, not the trip's");
    assert_eq!(book.draws(row_on(&book, "2026-01-20")).iter().map(|d| (d.tie, d.amount)).collect::<Vec<_>>(), [(trip, Qty(10_000))]);
    assert_eq!([book.held(day("2026-01-04")), book.held(day("2026-01-09")), book.held(day("2026-01-20"))], [vec![], vec![(trip, Qty(25_000))], vec![(trip, Qty(15_000))]]);
}

#[test]
fn a_deposit_held_for_a_party_is_drawn_when_it_is_paid_back_or_kept() {
    let text = "base USD
use std
entity me : person
  rental : deposit
  vault : deposit
entity tenant-a : tenant
2026-01-05 vault <- tenant-a 2_400 USD for tenant-a
2026-02-10 vault -> tenant-a 2_050 USD
2026-02-10 vault -> rental 350 USD for me
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let tenant = book.place("tenant-a").unwrap();
    assert_eq!(book.held(day("2026-01-31")), [(tenant, Qty(240_000))]);
    assert_eq!(book.draws(row_on(&book, "2026-02-10")).iter().map(|d| (d.tie, d.amount)).collect::<Vec<_>>(), [(tenant, Qty(205_000))], "paid back to the tenant");
    assert_eq!(book.held(day("2026-02-10")), [(tenant, Qty::ZERO)], "and what the owner keeps (`for me`) is the owner's again");
}

#[test]
fn a_tie_to_a_person_of_the_return_says_whose_the_flow_is_and_holds_nothing_back() {
    // Pay written `for jordan` or `for me`, and tuition `for riley`, are the earnings and the expense of those people; the
    // money is the household's all the same, and none of it is held back from what can be spent.
    let text = "base USD
use std
entity family : household
entity me : person
  member family
entity jordan : person
  member family
entity riley : person
  claimed-by family
entity chase : bank
  joint : deposit
    owner family
entity acme : employer
entity school : org
2026-01-05 joint <- acme 3_000 USD #wages for jordan
2026-01-06 joint <- acme 2_000 USD #wages for me
2026-01-07 joint -> school 500 USD for riley
";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert_eq!(book.held(day("2026-01-07")), vec![], "no person is an envelope");
    assert!(book.draws(row_on(&book, "2026-01-07")).is_empty());
}

// ─── An entity the owner owns ───────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_claim_between_a_party_and_an_entity_the_owner_owns_is_a_claim_of_the_owners_books() {
    let text = "base USD\nuse std\nkind sole-proprietorship : entity\nentity me : person\n  checking : deposit\nentity studio : sole-proprietorship\n  owner me\nentity halcyon : client\n";
    let book = book(&[("b.ax", text)]);
    assert_eq!(errors(&book), Vec::<String>::new());
    let (studio, halcyon, checking) = (book.place("studio").unwrap(), book.place("halcyon").unwrap(), book.place("checking").unwrap());
    assert_eq!([book.pocket(studio), book.pocket(halcyon), book.pocket(checking), book.pocket(ME)], [ME, halcyon, checking, ME], "the owner's pocket stands for what the owner owns, and for nothing else");
    let at = At::default();
    let claim = Claim { day: day("2026-01-27"), debtor: halcyon, creditor: studio, unit: book.base, amount: Qty(380_000), purpose: Purpose(0), of: None, code: None, due: None, held: None, at, settled: Vec::new(), waived: None };
    let (mut lines, mut found) = (Lines::default(), Vec::new());
    let line = lines.add(Line::new(at));
    let payment = Row { day: day("2026-02-20"), from: halcyon, to: checking, unit: book.base, purpose: Purpose(0), modality: Modality::Actual, amount: Qty(380_000), tie: Place::NONE, source: line.raw() };
    let mut rows = vec![payment];
    let claims = claims::settle(&book, &mut lines, &mut found, vec![claim], &[], &[], &mut rows);
    let settled = &claims[0];
    assert_eq!((settled.debtor, settled.creditor), (halcyon, ME));
    assert_eq!(settled.open(day("2026-02-19")), Qty(380_000));
    assert_eq!(settled.open(day("2026-02-20")), Qty::ZERO, "what the client pays settles it");
    assert_eq!((settled.party(&book), settled.owed_to_owner(&book)), (halcyon, true));

    let statement = ClaimAssert { day: day("2026-02-19"), debtor: halcyon, creditor: studio, unit: book.base, amount: Qty(10_000), at };
    claims::check(&book, &mut found, &claims, &[statement]);
    let said: Vec<&str> = found.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(said, ["halcyon owes studio 3_800.00 USD at the end of 2026-02-19 by the books, and the statement says 100.00 USD"]);
}
