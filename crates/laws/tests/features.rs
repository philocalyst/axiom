//! One test per feature of the law language, each on a small book of its own.
//!
//! The probe book has one resident (`me`, single, born 1988-04-12, living under `us`) and a project law that counts an
//! expression into a tally called `probe` on the one paycheck of 1,000.00 USD on 2026-02-01.


use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

const ROOT: &str = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us\n  checking : deposit\n\nentity acme : employer\n";
const PAY: &str = "2026-02-01 checking <- acme 1_000 USD #wages\n";

/// The probe tally for 2026 after running the project law `body` (indented under a law that fires on wages).
fn probe_with(extra: &str, body: &str) -> String {
    let law = format!("{extra}\nlaw probe-law\n  on in\n  when purpose is #wages\n{body}\n");
    let book = inline(&[("book.ax", &format!("{ROOT}{law}")), ("journal.ax", PAY)]);
    let (_, outcome) = run(&book, "2026-12-31");
    tally(&book, &outcome, 2026, "probe")
}

fn probe(expr: &str) -> String {
    probe_with("", &format!("  count {expr} as probe"))
}

#[test]
fn a_key_of_a_param_is_the_key_of_its_rows_whatever_the_book_names() {
    // A book with an entity called `door` still reads the row of doors: the key word of a param's rows is no name the book
    // can take, so a party's name never changes what a law of a system means.
    let extra = "entity door : org\nparam limit\n  door 250 USD\n  window 600 USD\n";
    assert_eq!(probe_with(extra, "  count limit[door] + limit[window] as probe"), "850.00");
    assert_eq!(probe_with("param limit\n  door 250 USD\n", "  count limit[door] as probe"), "250.00");
}

#[test]
fn amounts_add_scale_and_divide_exactly() {
    assert_eq!(probe("amount"), "1000.00");
    assert_eq!(probe("amount * 3.8%"), "38.00");
    assert_eq!(probe("amount + 250 USD"), "1250.00");
    assert_eq!(probe("amount - 250.5 USD"), "749.50");
    assert_eq!(probe("amount / 4"), "250.00");
    assert_eq!(probe("3 * 0.5% * amount"), "15.00");
    assert_eq!(probe("-(amount - 1_500 USD)"), "500.00", "unary minus on a parenthesis");
    assert_eq!(probe("33.3333% * 100 USD"), "33.33", "rounded half to even to the cent");
}

#[test]
fn round_down_round_up_and_round_take_an_amount_to_a_multiple_of_a_step_exactly() {
    // To whole dollars: below, above, and nearest with a half going away from zero, as the IRS rounds.
    assert_eq!(probe("round-down(1_234.56 USD, 1 USD)"), "1234.00");
    assert_eq!(probe("round-up(1_234.01 USD, 1 USD)"), "1235.00");
    assert_eq!(probe("round(1_234.49 USD, 1 USD)"), "1234.00");
    assert_eq!(probe("round(1_234.50 USD, 1 USD)"), "1235.00", "a half goes up");
    assert_eq!(probe("round(-1_234.50 USD, 1 USD)"), "-1235.00", "and away from zero below it");
    assert_eq!(probe("round-down(-1_234.56 USD, 1 USD)"), "-1235.00", "down is toward minus infinity");
    assert_eq!(probe("round-up(-1_234.56 USD, 1 USD)"), "-1234.00");
    // To another step, and on what a law figures.
    assert_eq!(probe("round(1_234 USD, 100 USD)"), "1200.00");
    assert_eq!(probe("round-up(amount * 3.8%, 5 USD)"), "40.00", "38.00 up to a multiple of 5");
    assert_eq!(probe("round(amount / 3, 0.5 USD)"), "333.50", "333.33 to the nearest half dollar");
    // Two plain numbers round as numbers (a tally of them is not money, so it is read back into one).
    assert_eq!(probe("round-down(7 / 2, 1) * 1 USD"), "3.00");
    assert_eq!(probe("round(7 / 2, 1) * 1 USD"), "4.00");
    assert_eq!(probe("round-up(2.1, 0.5) * 1 USD"), "2.50");
    assert_eq!(probe("round(0.25, 0.5) * 1 USD"), "0.50");
}

#[test]
fn rounding_an_amount_to_a_step_of_another_kind_or_of_nothing_is_a_fault_and_not_a_guess() {
    let wrong = |expr: &str| {
        let book = inline(&[("book.ax", &format!("{ROOT}law probe-law\n  on in\n  when purpose is #wages\n  count {expr} as probe\n")), ("journal.ax", PAY)]);
        let (_, outcome) = run(&book, "2026-12-31");
        let faults: Vec<String> = outcome.diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.clone()).collect();
        (tally(&book, &outcome, 2026, "probe"), faults)
    };
    let (counted, faults) = wrong("round(amount, 1)");
    assert_eq!(counted, "none");
    assert!(faults[0].contains("`round` takes an amount and a step of the same unit, or two numbers"), "{faults:?}");
    assert!(wrong("round(amount, 0 USD)").1[0].contains("a step to round to is above nothing"));
    assert!(wrong("round(amount, 1 EUR)").1[0].contains("amounts of different units"));
    let errors = compile_errors("count round(amount) as probe");
    assert!(errors[0].contains("`round` takes 2 arguments, found 1"), "{errors:?}");
}

fn compile_errors(body: &str) -> Vec<String> {
    let book = inline(&[("book.ax", &format!("{ROOT}law probe-law\n  on in\n  {body}\n")), ("journal.ax", PAY)]);
    let (_, diagnostics) = axiom_laws::compile(&book);
    diagnostics.iter().filter(|d| d.severity == Severity::Error).map(|d| d.message.clone()).collect()
}

/// The probe tally of 2026 after a project law that watches what leaves counts `expr`, in a book whose store prices
/// include a sales tax of 8.625%, over `journal`.
fn spent(expr: &str, journal: &str) -> String {
    let store = "kind local : store\n  sales-tax 8.625%\nentity best-buy : local\nentity trader-joes : grocer\n";
    let book = inline(&[("book.ax", &format!("{ROOT}{store}law probe-law\n  on out\n  count {expr} as probe\n")), ("journal.ax", journal)]);
    let (_, outcome) = run(&book, "2026-12-31");
    tally(&book, &outcome, 2026, "probe")
}

const SHOPPING: &str = "2026-01-24 checking -> best-buy 1_739.13 USD\n2026-01-25 checking -> trader-joes 84.20 USD\n";

#[test]
fn a_law_reads_the_sales_tax_a_flow_holds_as_it_reads_its_amount() {
    assert_eq!(spent("amount", SHOPPING), "1823.33");
    assert_eq!(spent("sales-tax", SHOPPING), "138.09", "the store's price holds it, the grocer's holds none");
    assert_eq!(spent("amount - sales-tax", SHOPPING), "1685.24", "1,601.04 and 84.20: the prices without the tax");
    assert_eq!(spent("sales-tax * 50%", SHOPPING), "69.04", "half of 138.09, rounded half to even");
    assert_eq!(spent("if sales-tax > empty then 1 USD else 2 USD", SHOPPING), "3.00", "1 for the store, 2 for the grocer: empty when none");
    assert_eq!(spent("sales-tax", "2026-01-25 checking -> trader-joes 84.20 USD\n"), "none", "a count of nothing is skipped");
    // 330.00 paid on four days, two of them in 2026, holds 26.20: 2026 has half.
    assert_eq!(spent("sales-tax", "2025-12-30..2026-01-02 checking -> best-buy 330 USD\n"), "13.10", "a flow that covers days shares its tax as its amount");
}

#[test]
fn a_law_tells_what_a_payment_is_of_by_the_kind_of_the_thing() {
    let things = "kind widget : thing\nkind keepsake : personal-use\nasset gadget : widget\nasset locket : keepsake\nentity seller : org\n";
    let book = inline(&[
        ("book.ax", &format!("{ROOT}{things}law probe-law\n  on out\n  when not of is thing or of is personal-use\n  count amount as probe\n")),
        ("journal.ax", "opening 2026-01-01\n  checking 1_000 USD\n2026-02-01 checking -> seller 100 USD #purchase of gadget\n2026-02-02 checking -> seller 20 USD #purchase of locket\n2026-02-03 checking -> seller 3 USD #household\n"),
    ]);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "23.00", "a keepsake and no thing at all, and not the gadget");
}

#[test]
fn an_amount_over_an_amount_is_the_share_it_is() {
    assert_eq!(probe("amount * (250 USD / amount)"), "250.00");
    assert_eq!(probe("1_000 USD * (amount / 4_000 USD)"), "250.00");
    assert_eq!(probe("amount * min(5_000 USD / amount, 1)"), "1000.00", "a share of one at most");
}

#[test]
fn min_max_abs_and_empty() {
    assert_eq!(probe("min(amount, 300 USD)"), "300.00");
    assert_eq!(probe("max(amount, 1_500 USD, 200 USD)"), "1500.00");
    assert_eq!(probe("abs(300 USD - amount)"), "700.00");
    assert_eq!(probe("amount + empty"), "1000.00", "empty is the zero of anything");
    assert_eq!(probe("max(300 USD - amount, empty)"), "none", "a count of nothing is skipped");
    assert_eq!(probe("min(amount, empty)"), "none");
}

#[test]
fn conditions_compare_combine_and_branch() {
    assert_eq!(probe("if amount > 500 USD then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if amount <= 999.99 USD then 1 USD else 2 USD"), "2.00");
    assert_eq!(probe("if amount == 1_000 USD and not amount != 1_000 USD then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if amount < 1 USD or amount >= 1_000 USD then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if year == 2026 then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if date >= 2026-02-01 then 1 USD else 2 USD"), "1.00", "a day written out");
    assert_eq!(probe("if date >= 2026-02-02 then 1 USD else 2 USD"), "2.00");
    assert_eq!(probe("if amount > 0 USD then (if amount > 2_000 USD then 3 USD else 4 USD) else 5 USD"), "4.00");
}

#[test]
fn is_tests_kinds_purposes_entities_and_units() {
    assert_eq!(probe("if to is deposit then 1 USD else 2 USD"), "1.00", "a place's kind");
    assert_eq!(probe("if to is asset then 1 USD else 2 USD"), "1.00", "a kind above it");
    assert_eq!(probe("if from is employer | landlord then 1 USD else 2 USD"), "1.00", "any of several");
    assert_eq!(probe("if from is acme then 1 USD else 2 USD"), "1.00", "an entity itself");
    assert_eq!(probe("if to is acme then 1 USD else 2 USD"), "2.00");
    assert_eq!(probe("if purpose is #wages then 1 USD else 2 USD"), "1.00", "a purpose");
    assert_eq!(probe("if purpose is #rent | #groceries then 1 USD else 2 USD"), "2.00");
    assert_eq!(probe("if amount.unit is currency then 1 USD else 2 USD"), "1.00", "a unit's kind");
    assert_eq!(probe("if amount.unit == USD then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if not to is tax-deferred then 1 USD else 2 USD"), "1.00");
}

#[test]
fn amounts_of_one_unit_divide_into_a_number_and_round_down_to_a_step() {
    assert_eq!(probe("amount * (300 USD / 1_200 USD)"), "250.00", "USD over USD is the number 1/4");
    assert_eq!(probe("amount * (2_000 USD / 3_000 USD)"), "666.67", "exactly 2/3, rounded once when it scales an amount");
    assert_eq!(probe("round-down(1_234.56 USD, 10 USD)"), "1230.00");
    assert_eq!(probe("round-down(1_230 USD, 10 USD)"), "1230.00", "a multiple of the step stays");
    assert_eq!(probe("round-down(-1 USD, 10 USD)"), "-10.00", "down, not toward zero");
    assert_eq!(probe("round-down(9 USD, 10 USD)"), "none", "nothing is skipped");
}

#[test]
fn the_year_of_a_date_is_a_number() {
    assert_eq!(probe("if year - owner.born.year == 38 then 1 USD else 2 USD"), "1.00", "2026 less 1988");
    assert_eq!(probe("if date.year == 2026 then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if owner.born.year >= 1988 + 1 then 1 USD else 2 USD"), "2.00");
}

#[test]
fn let_unless_and_when_shape_a_law() {
    let body = "  let half = amount / 2\n  let quarter = half / 2\n  count quarter as probe";
    assert_eq!(probe_with("", body), "250.00", "a let may read an earlier one");
    assert_eq!(probe_with("", "  unless amount > 5_000 USD\n  count amount as probe"), "1000.00");
    assert_eq!(probe_with("", "  unless amount > 500 USD\n  count amount as probe"), "none", "a true `unless` ends the law");
    assert_eq!(probe_with("", "  when amount > 5_000 USD\n  count amount as probe"), "none", "a false `when` ends the law");
    assert_eq!(probe_with("", "  count amount as probe\n  when amount > 5_000 USD\n  count amount as probe"), "1000.00", "counts before it stand");
    // The trigger's own filter is a `when`.
    let book = inline(&[("book.ax", &format!("{ROOT}law only-to-acme\n  on in from landlord | acme\n  count amount as probe\n")), ("journal.ax", PAY)]);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "1000.00");
}

#[test]
fn dates_spans_and_slots_of_the_resident() {
    assert_eq!(probe("if owner.age >= 37y then 1 USD else 2 USD"), "1.00", "37 years and 9 months on 2026-02-01");
    assert_eq!(probe("if owner.age >= 38y then 1 USD else 2 USD"), "2.00");
    assert_eq!(probe("if owner.age >= 37y9m and owner.age < 37y10m then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if date >= date(2026, 2, 1) then 1 USD else 2 USD"), "1.00");
    assert_eq!(probe("if date > date(year, 2, 1) then 1 USD else 2 USD"), "2.00");
    assert_eq!(probe("if owner.blind == false then 1 USD else 2 USD"), "1.00", "a kind's default: `blind false` on person");
    assert_eq!(probe("if self == owner then 1 USD else 2 USD"), "1.00");
}

/// A resident of a kind with a slot of each type the laws read, `extra` lines more under `me`.
const BUILDER: &str = "base USD\nuse std\nuse us\n\nkind builder : person\n  has floor SQFT\n  has fee percent\n  has paid amount\n  has tier one of low | high\n  has note date optional\n  tier low\n\nentity me : builder\n  born 1988-04-12\n  filing single\n  floor 1_200 SQFT\n  fee 2.5%\n  paid 400 USD\n  lives us\n  checking : deposit\n\nentity acme : employer\n";

fn typed(me: &str, expr: &str) -> (String, Vec<String>) {
    let book = inline(&[("book.ax", &format!("{}param tier-rate\n  2025 low 10%\n  2025 high 20%\nlaw probe-law\n  on in\n  when purpose is #wages\n  count {expr} as probe\n", BUILDER.replace("  lives us\n", &format!("{me}  lives us\n")))), ("journal.ax", PAY)]);
    let (_, outcome) = run(&book, "2026-12-31");
    let faults = outcome.diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.clone()).collect();
    (tally(&book, &outcome, 2026, "probe"), faults)
}

#[test]
fn a_slot_is_read_as_the_type_it_was_declared_with() {
    let read = |expr: &str| typed("", expr).0;
    assert_eq!(read("owner.paid"), "400.00", "an amount");
    assert_eq!(read("amount * owner.fee"), "25.00", "a percentage");
    assert_eq!(read("if owner.floor > 1_000 SQFT then 1 USD else 2 USD"), "1.00", "an amount of a measure, compared in its measure");
    assert_eq!(read("amount * tier-rate[year, owner.tier]"), "100.00", "one of a slot's options: the kind's default, `low`");
    assert_eq!(typed("  tier high\n", "amount * tier-rate[year, owner.tier]").0, "200.00", "a place's own shadows its kind's");
}

#[test]
fn a_slot_nobody_set_is_a_fault_and_never_a_value_nobody_wrote() {
    let (counted, faults) = typed("", "if owner.note >= 2026-01-01 then 1 USD else 2 USD");
    assert_eq!(counted, "none", "the count is skipped");
    assert_eq!(faults.len(), 1);
    assert!(faults[0].contains("`note` is not set on me"), "{}", faults[0]);
    let (counted, faults) = typed("  note 2026-01-31\n", "if owner.note >= 2026-01-01 then 1 USD else 2 USD");
    assert_eq!((counted.as_str(), faults.len()), ("1.00", 0));
}

#[test]
fn params_take_the_latest_row_on_or_before_the_year() {
    let params = "param bonus-rate\n  2025 single 10%\n  2025 joint 20%\n  2027 single 30%\n";
    let law = |year: i32| {
        let book = inline(&[("book.ax", &format!("{ROOT}{params}law probe-law\n  on in\n  when purpose is #wages\n  count amount * bonus-rate[year, owner.filing] as probe\n")), ("journal.ax", &format!("{year}-02-01 checking <- acme 1_000 USD #wages\n"))]);
        let (_, outcome) = run(&book, "2028-12-31");
        (tally(&book, &outcome, year, "probe"), outcome.diagnostics.iter().filter(|d| d.severity == Severity::Note && d.message.contains("`bonus-rate`")).count())
    };
    assert_eq!(law(2025), ("100.00".to_owned(), 0), "the row of the year itself");
    assert_eq!(law(2026), ("100.00".to_owned(), 1), "no row of its own: the 2025 row, and a note says so once");
    assert_eq!(law(2027), ("300.00".to_owned(), 0));
}

#[test]
fn a_param_before_its_first_row_is_a_fault_said_once() {
    let params = "param bonus-rate\n  2027 single 10%\n";
    let book = inline(&[
        ("book.ax", &format!("{ROOT}{params}law probe-law\n  on in\n  when purpose is #wages\n  count amount * bonus-rate[year, owner.filing] as probe\n")),
        ("journal.ax", &format!("{PAY}2026-03-01 checking <- acme 1_000 USD #wages\n")),
    ]);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "none", "the count is skipped");
    let faults: Vec<&str> = outcome.diagnostics.iter().filter(|d| d.code == Code::Figure).map(|d| d.message.as_str()).collect();
    assert_eq!(faults.len(), 1, "once per year, not per flow: {faults:?}");
    assert!(faults[0].contains("no row of `bonus-rate` for 2026 single: the earliest is 2027"), "{}", faults[0]);
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "2000.00", "the other laws still run");
}

#[test]
fn progressive_rounds_each_slice() {
    let params = "param steps\n  2025 single 0 USD 10% | 500 USD 20% | 900 USD 50%\n";
    let at = |amount: &str| {
        let body = format!("{ROOT}{params}law probe-law\n  on in\n  when purpose is #wages\n  count progressive(steps[year, owner.filing], amount) as probe\n");
        let book = inline(&[("book.ax", &body), ("journal.ax", &format!("2026-02-01 checking <- acme {amount} USD #wages\n"))]);
        tally(&book, &run(&book, "2026-12-31").1, 2026, "probe")
    };
    assert_eq!(at("300"), "30.00");
    assert_eq!(at("1_000"), "180.00", "50 + 80 + 50 of the last 100");
}

#[test]
fn tallies_are_read_with_the_laws_own_earlier_counts() {
    assert_eq!(probe_with("", "  count amount as probe\n  count tally(probe) * 2 as probe2"), "1000.00");
    let book = inline(&[("book.ax", &format!("{ROOT}law probe-law\n  on in\n  when purpose is #wages\n  count amount as probe\n  count tally(probe) * 2 as twice\n")), ("journal.ax", PAY)]);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "twice"), "2000.00", "a later step sees an earlier count of the same law");
    assert_eq!(probe("tally(wages)"), "1000.00", "and the systems' laws ran before the project's");
}

#[test]
fn a_flow_that_covers_days_counts_in_each_year_by_day() {
    let book = inline(&[("book.ax", &format!("{ROOT}law probe-law\n  on in\n  when purpose is #wages\n  count amount as probe\n")), ("journal.ax", "2026-07-02..2027-07-01 checking <- acme 365 USD #wages\n")]);
    let (_, outcome) = run(&book, "2027-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "183.00", "July 2 to December 31");
    assert_eq!(tally(&book, &outcome, 2027, "probe"), "182.00", "January 1 to July 1");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "183.00");
}

#[test]
fn a_payment_for_last_year_counts_in_last_year() {
    let book = inline(&[("book.ax", &format!("{ROOT}entity treasury : tax-authority\n  purpose federal-tax\n")), ("journal.ax", "2027-01-10 checking -> irs 500 USD for 2026\n")]);
    let (_, outcome) = run(&book, "2027-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "payments"), "500.00");
    assert_eq!(tally(&book, &outcome, 2027, "payments"), "none");
}

#[test]
fn internal_moves_are_skipped_by_system_laws() {
    let book = inline(&[("book.ax", &format!("{ROOT}  savings : deposit\nlaw probe-law\n  on in\n  count amount as probe\n")), ("journal.ax", "2026-02-01 checking -> savings 100 USD\n2026-02-02 checking -> acme 7 USD\n")]);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "probe"), "7.00", "checking to savings is inside the owner's books");
}

// ── Stratum 2: limits ──────────────────────────────────────────────────────

fn limited(journal: &str, step: &str) -> (axiom_model::Book, axiom_laws::Outcome) {
    let law = format!("law cap\n  on in\n  when purpose is #wages\n  count amount as paid\n{step}\n");
    let book = inline(&[("book.ax", &format!("{ROOT}/// Pay is capped.\n///\n/// To fix: ask for less.\n{law}")), ("journal.ax", journal)]);
    let outcome = run(&book, "2027-12-31").1;
    (book, outcome)
}

const THREE_PAYS: &str = "2026-02-01 checking <- acme 1_000 USD #wages\n2026-03-01 checking <- acme 1_000 USD #wages\n2026-04-01 checking <- acme 1_000 USD #wages\n";

#[test]
fn a_require_is_broken_once_at_its_first_crossing() {
    let (book, outcome) = limited(THREE_PAYS, "  require value(tally(paid), USD) <= 2_500 USD \"pay over the cap\"");
    let broken: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::Require).collect();
    assert_eq!(broken.len(), 1, "once, not for every flow after the crossing");
    let d = broken[0];
    assert_eq!(d.severity, Severity::Error);
    assert!(d.message.starts_with("pay over the cap") && d.message.contains("3_000.00 USD of 2_500.00 USD in 2026"), "{}", d.message);
    let primary = d.primary().unwrap();
    assert!(book.text(axiom_model::At { file: primary.file, span: primary.span }).starts_with("2026-04-01"), "the label is the flow that crossed");
    assert!(primary.text.contains("over 2_500.00 USD"));
    assert!(d.labels.iter().any(|l| !l.primary && l.text.contains("law `cap`")), "and the law is a second label");
    assert_eq!(d.notes, ["Pay is capped."], "the law's first paragraph");
    assert_eq!(d.helps.len(), 1);
    assert!(d.helps[0].message.starts_with("To fix: ask for less."));
    let reading = outcome.readings.iter().find(|r| r.year == 2026).unwrap();
    assert_eq!((reading.counted, reading.limit, reading.room()), (usd(&book, "3000"), usd(&book, "2500"), -usd(&book, "500")));
}

#[test]
fn a_warn_is_a_warning_and_a_bang_waives() {
    let (_, outcome) = limited(THREE_PAYS, "  warn value(tally(paid), USD) <= 2_500 USD \"pay over the cap\"");
    let d = outcome.diagnostics.iter().find(|d| d.code == Code::Warn).unwrap();
    assert_eq!(d.severity, Severity::Warning);
    let waived = "2026-02-01 checking <- acme 1_000 USD #wages\n2026-03-01 checking <- acme 1_000 USD #wages\n2026-04-01 checking <- acme 1_000 USD #wages !\n";
    let (_, outcome) = limited(waived, "  require value(tally(paid), USD) <= 2_500 USD \"pay over the cap\"");
    assert!(outcome.diagnostics.iter().all(|d| d.code != Code::Require), "a `!` on the flow that crosses waives it");
}

#[test]
fn the_limit_is_judged_per_year() {
    let two_years = "2026-12-01 checking <- acme 2_000 USD #wages\n2027-01-05 checking <- acme 2_000 USD #wages\n2027-02-05 checking <- acme 2_000 USD #wages\n";
    let (_, outcome) = limited(two_years, "  require value(tally(paid), USD) <= 3_000 USD \"over\"");
    let broken: Vec<_> = outcome.diagnostics.iter().filter(|d| d.code == Code::Require).collect();
    assert_eq!(broken.len(), 1, "2026 held; 2027 broke once");
    assert!(broken[0].message.contains("in 2027"));
}

#[test]
fn a_requirement_with_an_else_owes_a_penalty_instead() {
    let step = "  require value(tally(paid), USD) <= 2_500 USD else owe 10% * amount to irs by date(year + 1, 4, 15) as overpay \"over\"";
    let (book, outcome) = limited(THREE_PAYS, step);
    assert!(outcome.diagnostics.iter().all(|d| d.code != Code::Require), "it is a price, not an error");
    let owed: Vec<_> = outcome.owed.iter().filter(|o| o.penalty).collect();
    assert_eq!(owed.len(), 1);
    assert_eq!((owed[0].name.as_str(), owed[0].amount, owed[0].penalty), ("overpay", usd(&book, "100"), true));
    assert_eq!((book.place_name(owed[0].to), owed[0].due), ("irs", day("2027-04-15")));
}

// ── Stratum 3: closings ────────────────────────────────────────────────────

const CLOSING: &str = "law first\n  each year closing 04-15\n  count tally(later) + 1 USD as seen\nlaw second\n  each year closing 04-15\n  count 5 USD as later\n  owe tally(wages) to irs by date(year + 1, 4, 15) as wage-bill\n";

#[test]
fn closings_run_in_the_order_of_what_they_read() {
    let book = inline(&[("book.ax", &format!("{ROOT}{CLOSING}")), ("journal.ax", PAY)]);
    let (_, outcome) = run(&book, "2027-04-15");
    assert_eq!(tally(&book, &outcome, 2026, "seen"), "6.00", "`second` declares the tally `first` reads, so it runs first");
    assert_eq!(outcome.owing(2026, "wage-bill"), Some(usd(&book, "1000")));
}

#[test]
fn a_closing_waits_for_its_day_and_never_reads_a_clock() {
    let book = inline(&[("book.ax", &format!("{ROOT}{CLOSING}")), ("journal.ax", PAY)]);
    let (_, before) = run(&book, "2027-04-14");
    assert!(before.owed.is_empty() && before.tally(2026, "seen").is_none());
    assert_eq!(before.closings, [axiom_laws::Closing { year: 2026, day: day("2027-04-15"), ran: false }]);
    assert_eq!(tally(&book, &before, 2026, "wages"), "1000.00", "what is counted so far is there");
    let (_, on_the_day) = run(&book, "2027-04-15");
    assert!(on_the_day.closings[0].ran && !on_the_day.owed.is_empty());
}

#[test]
fn a_closing_sees_only_flows_dated_by_its_day() {
    let journal = format!("{PAY}2026-12-01 checking <- acme 1_000 USD #wages\n2027-04-20 checking <- acme 1_000 USD #wages for 2026\n");
    let book = inline(&[("book.ax", &format!("{ROOT}{CLOSING}")), ("journal.ax", &journal)]);
    let (_, outcome) = run(&book, "2027-12-31");
    assert_eq!(outcome.owing(2026, "wage-bill"), Some(usd(&book, "2000")), "the April 20 pay for 2026 came after April 15");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "2000.00", "and the year's tally stays as the return saw it");
}

#[test]
fn the_horizon_decides_which_years_have_closed() {
    let journal = format!("{PAY}2027-02-01 checking <- acme 1_000 USD #wages\n");
    let book = inline(&[("book.ax", &format!("{ROOT}{CLOSING}")), ("journal.ax", &journal)]);
    let (_, outcome) = run(&book, "2027-06-01");
    let ran: Vec<_> = outcome.closings.iter().map(|c| (c.year, c.ran)).collect();
    assert_eq!(ran, [(2026, true), (2027, false)]);
}

#[test]
fn a_law_watches_the_purposes_its_is_tests_name_and_those_under_them() {
    let book = inline(&[("book.ax", &format!("{ROOT}law food-only\n  on out\n  when purpose is #food | #rent\n  count amount as probe\nlaw anything\n  on out\n  count amount as probe\n"))]);
    let laws = compiled(&book);
    let watches = |name: &str, purpose: &str| laws.laws.iter().find(|l| l.name == name).unwrap().watches(book.purpose(purpose).unwrap());
    assert!(watches("food-only", "food") && watches("food-only", "groceries") && watches("food-only", "rent"), "a purpose and all under it, from either side of a `|`");
    assert!(!watches("food-only", "home") && !watches("food-only", "wages"), "not the purpose above it, nor another");
    assert!(!watches("anything", "food"), "a law that tests no purpose watches none");
}

#[test]
fn a_members_pay_moved_on_to_the_households_account_is_counted_once() {
    // The stub arrives at the member and moves on to the household's account: one return, so one pay.
    let book = "base USD\nuse std\nuse us\n\nentity family : household\n  filing joint\n  lives us\n  joint-checking : deposit\n\nentity me : person\n  born 1988-04-12\n  member family\n\nentity acme : employer\n";
    let stub = "2026-02-01 me <- acme 10_000 USD\n  -> irs 1_000 USD\n  -> joint-checking ...\n";
    let book = inline(&[("book.ax", book), ("journal.ax", stub)]);
    let (_, outcome) = run(&book, "2027-04-16");
    assert_eq!((tally(&book, &outcome, 2026, "wages"), tally(&book, &outcome, 2026, "agi")), ("10000.00".to_owned(), "10000.00".to_owned()));
}

#[test]
fn a_state_and_a_city_tax_withheld_is_a_state_and_local_tax_paid_once() {
    let root = ROOT.replace("  lives us\n", "  lives us/ny/nyc\n");
    let stub = "2026-02-01 me <- acme 5_000 USD\n  -> dtf 300 USD\n  -> nyc-dof 150 USD\n  -> checking ...\n";
    let book = inline(&[("book.ax", &root), ("journal.ax", stub)]);
    let (_, outcome) = run(&book, "2026-12-31");
    let counted = |name: &str| tally(&book, &outcome, 2026, name);
    assert_eq!((counted("ny-withheld"), counted("nyc-withheld")), ("300.00".to_owned(), "150.00".to_owned()));
    assert_eq!(counted("state-income-taxes"), "450.00", "each payment once, by `us`, not again by the state and the city");
}
