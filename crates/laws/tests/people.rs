//! The people of a return and the days of their facts: the dependents a household or a person claims, the counts the laws
//! keep of people (plain numbers, never amounts), and the slots a dated line changes (`2026-03-01 me now blind true`),
//! read as of the occasion a law is asked about.


use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

const HEAD: &str = "base USD\nuse std\nuse us\n\n";

/// A household of two, joint, whose pay arrives in their joint account.
const FAMILY: &str = "entity family : household\n  filing joint\n  lives us\nentity me : person\n  born 1988-02-10\n  member family\nentity jordan : person\n  born 1987-06-21\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";

/// A person alone.
const ALONE: &str = "entity me : person\n  born 1988-04-12\n  filing single\n  lives us\n  checking : deposit\nentity acme : employer\n";

/// Counts of the people of a return, for the years the tests run: closing laws, so each year's facts are the year's own.
const COUNTS: &str = "law count-people
  each year closing 04-15
  count filers(true) as filing-people
  count dependents(true) as claimed
  count dependents(self.born > date(year - 17, 12, 31)) as under-17
";

fn pay(account: &str, years: &[i32]) -> String {
    years.iter().map(|y| format!("{y}-02-01 {account} <- acme 60_000 USD #wages\n")).collect()
}

fn read(book: &str, journal: &str) -> axiom_model::Book {
    inline(&[("book.ax", &format!("{HEAD}{book}")), ("journal.ax", journal)])
}

/// The tallies of a year after the closing of `year`, as text, in the order asked.
#[track_caller]
fn tallies(book: &axiom_model::Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

// ─── Dependents ─────────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_return_counts_the_people_claimed_by_its_household_or_one_of_its_filers_and_not_the_filers() {
    let kids = "entity kid-a : person\n  born 2009-01-01\n  claimed-by family\n\
                entity kid-b : person\n  born 2008-12-31\n  claimed-by me\n\
                entity kid-c : person\n  born 2020-05-05\n  claimed-by jordan\n\
                entity aunt : person\n  born 1960-01-01\nentity cousin : person\n  born 2020-05-05\n  claimed-by aunt\n";
    let book = read(&format!("{FAMILY}{COUNTS}{kids}"), &pay("joint-checking", &[2025, 2026]));
    // Three are claimed by the household or by a member; the cousin is the aunt's; the two adults are the filers.
    // A child has not attained 17 by the close of the year (IRC §24(c)(1)) if born after December 31 seventeen years
    // before it: for 2025 the kid born 2008-12-31 attains 17 on 2025-12-31 and is not counted, the one born 2009-01-01
    // is; for 2026 the first has attained 17 on 2026-01-01.
    assert_eq!(tallies(&book, 2025, &["filing-people", "claimed", "under-17"]), ["2", "3", "2"]);
    assert_eq!(tallies(&book, 2026, &["filing-people", "claimed", "under-17"]), ["2", "3", "1"]);
}

#[test]
fn a_person_alone_claims_dependents_and_a_dependent_is_no_filer() {
    let book = read(&format!("{ALONE}{COUNTS}entity kid : person\n  born 2015-05-05\n  claimed-by me\n"), &pay("checking", &[2025]));
    assert_eq!(tallies(&book, 2025, &["filing-people", "claimed", "under-17"]), ["1", "1", "1"]);
    // Nobody claims them: nothing to count.
    let none = read(&format!("{ALONE}{COUNTS}entity kid : person\n  born 2015-05-05\n"), &pay("checking", &[2025]));
    assert_eq!(tallies(&none, 2025, &["filing-people", "claimed", "under-17"]), ["1", "none", "none"]);
}

#[test]
fn what_a_dependent_earns_is_not_the_returns() {
    let book = read(&format!("{FAMILY}entity kid : person\n  born 2015-05-05\n  claimed-by family\n  saving : deposit\n"), &format!("{}2025-03-01 saving <- acme 5_000 USD #wages\n", pay("joint-checking", &[2025])));
    // The household's 60,000 USD, and not the 5,000 USD the dependent was paid: it files its own.
    assert_eq!(tallies(&book, 2025, &["wages"]), ["60000.00"]);
    // A member's pay, by contrast, is the return's.
    let member = read(&FAMILY.replace("  born 1987-06-21\n  member family\n", "  born 1987-06-21\n  member family\n  wallet : cash\n"), &format!("{}2025-03-01 wallet <- acme 5_000 USD #wages\n", pay("joint-checking", &[2025])));
    assert_eq!(tallies(&member, 2025, &["wages"]), ["65000.00"]);
}

#[test]
fn the_child_tax_credit_is_for_each_dependent_who_had_not_attained_17_by_the_close_of_the_year() {
    let kids = "entity kid-a : person\n  born 2009-01-01\n  claimed-by family\nentity kid-b : person\n  born 2008-12-31\n  claimed-by family\nentity kid-c : person\n  born 2021-03-01\n  claimed-by me\n";
    let book = read(&format!("{FAMILY}{kids}"), &pay("joint-checking", &[2024, 2025, 2026]));
    let (_, outcome) = run(&book, "2027-12-31");
    let credit = |name: &str| -> Vec<String> { [2024, 2025, 2026].map(|year| tally(&book, &outcome, year, name)).to_vec() };
    // 2024: 2,000 USD each, all three (kid-b is 15 at the close of 2024). 2025: 2,200 USD, two (kid-b is 17 on 2025-12-31),
    // and 500 USD for the other dependent: 4,900.00. 2026: 2,200 USD, one (kid-a is 17 on 2026-01-01), and 500 USD for each of the
    // other two: 3,200.00.
    assert_eq!(credit("child-credit-allowed"), ["6000.00", "4900.00", "3200.00"]);
    // The household files joint with 60,000 USD of pay: taxable 60,000 - 29,200 = 30,800 in 2024, 28,500 in 2025 and 27,800
    // in 2026; the tax is 2,320 + 12% of 7,600 (912) = 3,232.00, 2,385 + 12% of 4,650 (558) = 2,943.00, and 2,480 + 12% of
    // 3,000 (360) = 2,840.00. The credit takes off what the tax has, and the additional child tax credit pays the rest, up
    // to 1,700 USD a child and 15% of the pay over 2,500 USD (8,625.00): 6,000 - 3,232 = 2,768.00 (of 5,100.00), 4,900 - 2,943
    // = 1,957.00 (of 3,400.00) and 3,200 - 2,840 = 360.00 (of 1,700.00).
    assert_eq!(credit("child-tax-credit"), ["3232.00", "2943.00", "2840.00"]);
    assert_eq!(credit("additional-child-tax-credit"), ["2768.00", "1957.00", "360.00"]);
}

#[test]
fn a_dependent_without_a_birthday_is_a_fault_naming_the_person_and_what_to_write() {
    let book = read(&format!("{FAMILY}entity kid : person\n  claimed-by family\n"), &pay("joint-checking", &[2025]));
    let (_, outcome) = run(&book, "2026-12-31");
    let faults: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::Figure && d.message.contains("child-credit-before-limit")).collect();
    assert_eq!(faults.len(), 1, "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert!(faults[0].message.contains("`born` is not set on kid"), "{}", faults[0].message);
    assert_eq!(faults[0].helps[0].message, "write `born VALUE` under `kid`, whose value is date");
    assert_eq!(tally(&book, &outcome, 2025, "credits"), "none", "the count is skipped, and nothing is counted for a child nobody dated");
    // A test that reads no age asks for none.
    let all = read(&format!("{FAMILY}{COUNTS}entity kid : person\n  claimed-by family\n"), &pay("joint-checking", &[2025]));
    let (_, outcome) = run(&all, "2026-12-31");
    assert_eq!(tally(&all, &outcome, 2025, "claimed"), "1");
}

#[test]
fn a_flow_written_for_a_person_of_the_return_is_counted_for_them_and_for_the_return() {
    // Pay `for me` and `for jordan`, tuition `for kid`, and some of each for no one.
    let laws = "entity school : org\nlaw tuition\n  on in\n  when purpose is #education\n  count amount as spent\n\
                law ask\n  each year closing 04-15\n  count filers-total(tally(wages)) as of-filers\n  count filers-least(tally(wages)) as least-of-filers\n  count dependents-total(tally(spent)) as of-dependents\n  count people-total(tally(spent) + tally(wages)) as of-people\n";
    let journal = "2025-02-01 joint-checking <- acme 60_000 USD #wages for me\n2025-02-01 joint-checking <- acme 30_000 USD #wages for jordan\n2025-02-01 joint-checking <- acme 1_000 USD #wages\n\
                   2025-03-01 joint-checking -> school 4_000 USD #education for kid\n2025-03-02 joint-checking -> school 500 USD #education\n";
    let book = read(&format!("{FAMILY}entity kid : person\n  born 2015-05-05\n  claimed-by family\n{laws}"), journal);
    // The return holds all of it; each person's own is what was written for them; the least filer is the one who earned 30,000;
    // the filers' pay and the dependent's tuition are what `people-total` adds.
    assert_eq!(tallies(&book, 2025, &["wages", "spent", "of-filers", "least-of-filers", "of-dependents", "of-people"]), ["91000.00", "4500.00", "90000.00", "30000.00", "4000.00", "94000.00"]);
}

#[test]
fn known_asks_whether_a_slot_is_written_and_and_if_do_not_read_what_it_guards() {
    // Two dependents: `done` has the day its adoption became final, `pending` has none.
    let kids = "entity done : person\n  born 2015-05-05\n  claimed-by family\n  adoption-final 2025-06-01\nentity pending : person\n  born 2016-05-05\n  claimed-by family\n";
    // `known` is true of what can be figured and false of what reads a slot nobody wrote; `and` and `or` and `if` stop before
    // the slot, so a guarded read never faults.
    let laws = "law ask\n  each year closing 04-15\n  count dependents(known(self.adoption-final)) as written\n\
                \x20 count dependents(known(self.adoption-final) and self.adoption-final <= date(year, 12, 31)) as final\n\
                \x20 count dependents(not known(self.adoption-final) or self.adoption-final > date(year, 12, 31)) as pending\n\
                \x20 count dependents(if known(self.adoption-final) then self.adoption-final < date(year, 1, 1) else false) as before\n";
    let book = read(&format!("{FAMILY}{kids}{laws}"), &pay("joint-checking", &[2025]));
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(["written", "final", "pending", "before"].map(|name| tally(&book, &outcome, 2025, name)), ["1", "1", "1", "none"]);
    assert!(outcome.diagnostics.iter().all(|d| d.code != Code::Figure), "{:?}", outcome.diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    // Without the guard the read of the unset slot is a fault, and only an unset slot is what `known` forgives: a date that
    // is not on the calendar is still one.
    let laws = "law bare\n  each year closing 04-15\n  count dependents(self.adoption-final <= date(year, 12, 31)) as bare\nlaw broken\n  each year closing 04-15\n  count known(date(year, 13, 1)) as broken\n";
    let book = read(&format!("{FAMILY}{kids}{laws}"), &pay("joint-checking", &[2025]));
    let (_, outcome) = run(&book, "2026-12-31");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.as_str()).collect();
    assert!(faults.iter().any(|m| m.contains("law `bare`") && m.contains("`adoption-final` is not set on pending")), "{faults:?}");
    assert!(faults.iter().any(|m| m.contains("law `broken`")), "{faults:?}");
    assert_eq!([tally(&book, &outcome, 2025, "bare"), tally(&book, &outcome, 2025, "broken")], ["none", "none"]);
}

#[test]
fn a_let_names_a_value_for_the_expression_after_in_and_is_figured_once_for_each_person() {
    let laws = "law bind\n  each year closing 04-15\n  count let x = 2 USD in x * 3 + x as simple\n\
                \x20 count let x = 1 USD in (let y = x + 1 USD in y * 2) + x as nested\n\
                \x20 count filers-total(let w = tally(wages) in w + w / 2) as of-filers\n";
    let book = read(&format!("{FAMILY}{laws}"), "2025-02-01 joint-checking <- acme 60_000 USD #wages for me\n2025-02-01 joint-checking <- acme 30_000 USD #wages for jordan\n");
    let (_, outcome) = run(&book, "2026-12-31");
    // 2 x 3 + 2; (1 + 1) x 2 + 1, the inner name being the inner expression's alone; 60,000 + 30,000 and their halves.
    assert_eq!(["simple", "nested", "of-filers"].map(|name| tally(&book, &outcome, 2025, name)), ["8.00", "5.00", "135000.00"]);
}

// ─── Counts as tallies ──────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_count_of_a_plain_number_is_a_tally_of_numbers_that_a_law_reads_as_a_number() {
    let laws = "law twice\n  each year closing 04-15\n  count 2 as pair\n  count 0.5 as half\n  count 1 as half\nlaw read-pair\n  each year closing 04-15\n  count tally(pair) * 100 USD + tally(half) * 10 USD as money\n";
    let book = read(&format!("{ALONE}{laws}"), &pay("checking", &[2025]));
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!([tally(&book, &outcome, 2025, "pair"), tally(&book, &outcome, 2025, "half")], ["2", "1.5"]);
    assert_eq!(tally(&book, &outcome, 2025, "money"), "215.00", "2 x 100 + 1.5 x 10");
    // `axiom tax` shows a count without a unit, and an amount with one.
    let shown = axiom_laws::tax_report(&book, &outcome, 2025);
    let line = |name: &str| shown.lines().find(|l| l.trim_start().starts_with(name)).unwrap_or_else(|| panic!("no {name} in {shown}")).split_whitespace().collect::<Vec<_>>();
    assert_eq!(line("pair"), ["pair", "2"]);
    assert_eq!(line("half"), ["half", "1.5"]);
    assert_eq!(line("money"), ["money", "215.00", "USD"]);
}

#[test]
fn a_tally_counted_as_numbers_and_as_money_where_both_are_known_does_not_compile() {
    let laws = "law people\n  each year closing 04-15\n  count 2 as mixed\nlaw dollars\n  each year closing 04-15\n  count 5 USD as mixed\n";
    let book = read(&format!("{ALONE}{laws}"), &pay("checking", &[2025]));
    let (laws, diagnostics) = axiom_laws::compile(&book);
    let d = diagnostics.iter().find(|d| d.code == Code::Tally).expect("a diagnostic for the tally");
    assert_eq!((d.severity, d.message.as_str()), (Severity::Error, "`mixed` is counted as amounts here, and as numbers elsewhere"));
    assert_eq!(d.labels.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["this counts amounts", "this counts numbers"]);
    assert!(d.helps[0].message.contains("count the amounts under a name of its own"), "{:?}", d.helps);
    assert!(laws.laws.iter().all(|l| l.name != "dollars"), "the law that disagrees is dropped");
    // What a project law says of a tally of a system that declares it holds amounts is held to the declaration.
    let book = read(&format!("{ALONE}law more\n  each year closing 04-15\n  count 3 as agi\n"), &pay("checking", &[2025]));
    let (laws, diagnostics) = axiom_laws::compile(&book);
    assert!(diagnostics.iter().any(|d| d.code == Code::Tally && d.message == "`agi` is declared to hold amounts, and this counts numbers"), "{:?}", diagnostics.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert!(laws.laws.iter().any(|l| l.name == "adjusted-gross-income"), "the system's law is not the one left out");
}

#[test]
fn a_count_whose_type_only_the_run_knows_is_a_fault_when_it_is_the_other() {
    // `size` is a number on one kind and an amount on another, so no law can say which it is before it runs.
    let book = "kind plot : person\n  has size number\nkind lot : person\n  has size amount\nentity me : plot\n  born 1988-04-12\n  filing single\n  size 3\n  lives us\n  checking : deposit\nentity acme : employer\nlaw sized\n  each year closing 04-15\n  count owner.size as sized\nlaw dollars\n  each year closing 04-15\n  count 5 USD as sized\n";
    let book = read(book, &pay("checking", &[2025]));
    let (_, outcome) = run(&book, "2026-12-31");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.as_str()).collect();
    assert_eq!(faults.len(), 1, "{faults:?}");
    assert!(faults[0].contains("law `sized` could not be figured for 2025: a tally holds amounts, and this counts a number"), "{}", faults[0]);
    assert_eq!(tally(&book, &outcome, 2025, "sized"), "5.00", "the amount stands");
}

#[test]
fn the_filers_65_or_older_and_the_blind_are_counted_once_for_the_states_to_read() {
    // Two filers, born 1950-03-04 and 1990-02-02 and blind: one of each.
    let house = "entity family : household\n  filing joint\n  lives us\nentity me : person\n  born 1950-03-04\n  member family\nentity jordan : person\n  born 1990-02-02\n  blind true\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";
    let book = read(house, &pay("joint-checking", &[2026]));
    assert_eq!(tallies(&book, 2026, &["aged-filers", "blind-filers", "additional-standard-deduction"]), ["1", "1", "3300.00"], "1,650 x (1 + 1), Rev. Proc. 2025-32 §4.14(3)");
    // A state that reads them has no filers of its own to count.
    let ca = "entity family : household\n  filing joint\n  lives us/ca\nentity me : person\n  born 1950-03-04\n  member family\nentity jordan : person\n  born 1990-02-02\n  blind true\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\nentity acme : employer\n";
    let book = inline(&[("book.ax", &format!("base USD\nuse std\nuse us\nuse us/ca\n\n{ca}")), ("journal.ax", &pay("joint-checking", &[2026]))]);
    let (_, outcome) = run(&book, "2027-12-31");
    let credits = outcome.counts.iter().filter(|c| outcome.laws[c.law.0 as usize].0 == "exemption-credits" && c.year == 2026).count();
    assert!(credits >= 2, "California's credits count the age and blindness apart from the personal ones");
}

// ─── Dated slots ────────────────────────────────────────────────────────────────────────────────────────────────────

#[test]
fn a_closing_law_reads_a_slot_as_it_stood_at_the_close_of_the_year() {
    // Blind from 2026-03-01: the 2026 return (IRC §63(f)(2)(A): "blind at the close of the taxable year") has the
    // additional amount, the 2025 one does not. Single, unmarried: 2,050 USD in 2026 (Rev. Proc. 2025-32 §4.14(3)).
    let book = read(&format!("{ALONE}2026-03-01 me now blind true\n"), &pay("checking", &[2025, 2026]));
    assert_eq!(tallies(&book, 2025, &["blind-filers", "additional-standard-deduction"]), ["none", "none"]);
    assert_eq!(tallies(&book, 2026, &["blind-filers", "additional-standard-deduction"]), ["1", "2050.00"]);
    // The line may name the day before the close, or the close itself, and is read all the same; the day after is the
    // next year's.
    let late = read(&format!("{ALONE}2026-12-31 me now blind true\n2027-01-01 me now blind false\n"), &pay("checking", &[2026, 2027]));
    assert_eq!(tallies(&late, 2026, &["blind-filers"]), ["1"]);
    assert_eq!(tallies(&late, 2027, &["blind-filers"]), ["none"]);
}

#[test]
fn a_status_that_changes_on_a_day_is_the_returns_at_the_close_of_the_year() {
    // Single through 2025; joint from 2026-12-20: the 2026 return has the joint standard deduction, 32,200 USD, and the
    // 2025 one the single, 15,750 USD (marital status is fixed "as of the close of his taxable year", IRC §7703(a)(1)).
    // The person has no household, so the book is warned that the spouse is not in it.
    let book = read(&format!("{ALONE}2026-12-20 me now filing joint\n"), &pay("checking", &[2025, 2026]));
    assert_eq!(tallies(&book, 2025, &["deductions"]), ["15750.00"]);
    assert_eq!(tallies(&book, 2026, &["deductions"]), ["32200.00"]);
    assert!(book.diagnostics.iter().any(|d| d.code == Code::Spouse && d.severity == Severity::Warning));
}

#[test]
fn a_flow_law_reads_a_slot_on_the_day_of_the_flow_and_a_by_law_on_the_day_it_names() {
    let flow = "law blind-pay\n  on in\n  when purpose is #wages\n  when owner.blind\n  count amount as blind-pay\n";
    let journal = "2026-02-01 checking <- acme 1_000 USD #wages\n2026-03-01 checking <- acme 2_000 USD #wages\n2026-09-01 checking <- acme 4_000 USD #wages\n";
    let book = read(&format!("{ALONE}{flow}2026-03-01 me now blind true\n2026-06-01 me now blind false\n"), journal);
    // Blind from March 1 to May 31: only the pay of March 1 falls in it.
    assert_eq!(tallies(&book, 2026, &["blind-pay"]), ["2000.00"]);
    // A `by` law is asked on the day it names.
    let by = "law blind-on\n  by date(2026, 4, 1)\n  when owner.blind\n  count 1 USD as blind-on\nlaw blind-later\n  by date(2026, 7, 1)\n  when owner.blind\n  count 1 USD as blind-later\n";
    let book = read(&format!("{ALONE}{by}2026-03-01 me now blind true\n2026-06-01 me now blind false\n"), journal);
    assert_eq!(tallies(&book, 2026, &["blind-on", "blind-later"]), ["1.00", "none"]);
}

#[test]
fn a_flows_sales_tax_is_its_partys_rate_on_the_flows_day() {
    let store = "kind local : store\n  sales-tax 10%\nentity best-buy : local\nlaw tax\n  on out\n  count sales-tax as sales-tax-paid\n";
    let journal = "2026-06-30 checking -> best-buy 110 USD\n2026-07-01 best-buy now sales-tax 20%\n2026-07-01 checking -> best-buy 120 USD\n2026-07-02 checking -> best-buy 130 USD\n";
    let book = read(&format!("{ALONE}{store}"), journal);
    // 110 includes 10 at 10%; 120 and 130 include 20 and 21.67 at 20%.
    assert_eq!(tallies(&book, 2026, &["sales-tax-paid"]), ["51.67"]);
}

#[test]
fn an_age_is_counted_to_the_close_of_the_year_a_closing_law_figures() {
    // Born 1962-01-01: 65 on 2027-01-01, so the day before it, 2026-12-31, is the day the person reaches 65 and the 2026
    // return has the additional amount. `self.age` is read the same way: at the close of the year, not when the return is due.
    let aged = "law age-in-the-year\n  each year closing 04-15\n  when owner.age >= 64y11m\n  count 1 as aged-by-the-close\n";
    let book = inline(&[("book.ax", &format!("{HEAD}{}{aged}", ALONE.replace("1988-04-12", "1962-01-01"))), ("journal.ax", &pay("checking", &[2026]))]);
    assert_eq!(tallies(&book, 2026, &["aged-by-the-close"]), ["1"], "64 years and 11 months on 2026-12-31, not 65 years and 3 months on 2027-04-15");
}

// ─── The states that count only a child under an age ────────────────────────────────────────────────────────────────

/// A single resident of `state` with a child of 10, and `older` more dependents born in 2005 (20 at the close of 2025).
fn resident_with(state: &str, older: u32) -> axiom_model::Book {
    let mut kids = "entity kid : person\n  born 2015-05-05\n  claimed-by me\n".to_owned();
    for n in 1..=older {
        kids += &format!("entity grown-{n} : person\n  born 2005-05-05\n  claimed-by me\n");
    }
    let book = format!("base USD\nuse std\nuse us\nuse us/{state}\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us/{state}\n  checking : deposit\nentity acme : employer\n{kids}");
    inline(&[("book.ax", &book), ("journal.ax", &pay("checking", &[2025]))])
}

#[test]
fn arizona_credits_the_dependent_under_17_more_than_an_older_one_and_indiana_gives_the_child_exemption_only_under_19() {
    // Arizona: 100 USD (A.R.S. §43-1073.01) for the child of 10, and 25 USD for the dependent of 20 (Form 140 Table I).
    assert_eq!(tallies(&resident_with("az", 1), 2025, &["az-dependent-credit"]), ["125.00"]);
    assert_eq!(tallies(&resident_with("az", 0), 2025, &["az-dependent-credit"]), ["100.00"]);
    // Indiana, 2025: 1,000 for the filer and for each of the two dependents, and 1,500 more for the one under 19.
    assert_eq!(tallies(&resident_with("in", 1), 2025, &["in-exemptions"]), ["4500.00"]);
    assert_eq!(tallies(&resident_with("in", 0), 2025, &["in-exemptions"]), ["3500.00"]);
}

#[test]
fn north_carolina_counts_only_the_children_the_federal_credit_counts_and_utah_every_dependent_the_credits_allow() {
    let (with, without) = (tallies(&resident_with("nc", 1), 2025, &["nc-taxable-income"]), tallies(&resident_with("nc", 0), 2025, &["nc-taxable-income"]));
    assert_eq!(with, without, "nc: a dependent of 20 changes nothing");
    assert_ne!(without, ["none"], "nc: the child of 10 is counted");
    // Utah (TC-40 line 2): the dependents "you were allowed to claim for a tax credit" on the federal return, those 16 or
    // younger on line 2a and the others, for the credit for other dependents, on line 2b: the dependent of 20 is one.
    let (with, without) = (tallies(&resident_with("ut", 1), 2025, &["ut-taxpayer-credit"]), tallies(&resident_with("ut", 0), 2025, &["ut-taxpayer-credit"]));
    assert_ne!(with, without, "ut: a dependent of 20 is counted on line 2b");
    assert_ne!(without, ["none"], "ut: the child of 10 is counted");
}
