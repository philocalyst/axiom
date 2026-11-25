//! What the checker says about laws and params that are wrong, and that the shipped systems are right.


use axiom_model::At;
use axiom_syntax::{Code, Severity};
use axiom_testkit::*;

const ROOT: &str = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us\n  checking : deposit\n\nentity acme : employer\n";

fn check(extra: &str) -> (axiom_model::Book, Vec<axiom_syntax::Diagnostic>) {
    let book = inline(&[("book.ax", &format!("{ROOT}{extra}"))]);
    let (_, diagnostics) = axiom_laws::compile(&book);
    (book, diagnostics)
}

fn only_error(diagnostics: &[axiom_syntax::Diagnostic]) -> &axiom_syntax::Diagnostic {
    let errors = errors(diagnostics);
    assert_eq!(errors.len(), 1, "{:?}", errors.iter().map(|d| &d.message).collect::<Vec<_>>());
    errors[0]
}

/// The first fix offered, as the text it would write.
fn suggestion(d: &axiom_syntax::Diagnostic) -> Option<&str> {
    d.helps.iter().flat_map(|h| h.edits.iter()).next().map(|e| e.text.as_str())
}

#[test]
fn every_shipped_system_compiles_clean() {
    let uses = "use us/401k\nuse us/529\nuse us/business\nuse us/hsa\nuse us/ira\nuse us/rental\nuse us/securities\nuse us/ny/nyc\nuse us/ca/san-francisco\nuse us/yearly-rates\n";
    let book = inline(&[("book.ax", &format!("{ROOT}{uses}"))]);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    assert!(errors(&diagnostics).is_empty(), "{:?}", errors(&diagnostics).iter().map(|d| (&d.message, d.primary().map(|l| book.text(At { file: l.file, span: l.span }).to_owned()))).collect::<Vec<_>>());
    let systems: Vec<&str> = laws.laws.iter().map(|l| laws.system_name(l.system)).collect();
    for s in ["us", "us/401k", "us/529", "us/business", "us/hsa", "us/ira", "us/ca", "us/ca/san-francisco", "us/ny", "us/ny/nyc"] {
        assert!(systems.contains(&s), "no law compiled from {s}");
    }
    // The laws of balances, deadlines, spending, assets, lots and the end of a year are evaluated now.
    let evaluated: Vec<&str> = laws.laws.iter().map(|l| l.name.as_str()).collect();
    for name in ["overdraft", "payoff", "purpose", "deadline", "required-minimum-distribution", "home-interest", "rental-income", "depreciation", "wash-sale", "self-employment-tax", "first-installment"] {
        assert!(evaluated.contains(&name), "{name} should be evaluated");
    }
}

#[test]
fn an_unknown_tally_names_the_nearest() {
    let (book, diagnostics) = check("law probe\n  on in\n  count tally(wagse) as probe\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::UnknownTally);
    assert!(d.message.contains("no tally is called `wagse`"));
    assert_eq!(suggestion(d), Some("wages"));
    let at = d.primary().unwrap();
    assert_eq!(book.text(At { file: at.file, span: at.span }), "wagse");
    assert_eq!(book.path(at.file), "book.ax");
}

#[test]
fn the_project_is_not_a_system_even_one_named_project() {
    let book = inline(&[("book.ax", &format!("{ROOT}law mine\n  on in\n  count amount as mine\n")), ("theirs.ax", "system project\n\nlaw theirs\n  on in\n  count amount as theirs\n")]);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    assert!(errors(&diagnostics).is_empty(), "{:?}", errors(&diagnostics).iter().map(|d| &d.message).collect::<Vec<_>>());
    let home = |tally: &str| laws.tally_home[laws.tally_id(tally).unwrap().0 as usize];
    assert_ne!(home("mine"), home("theirs"));
    assert_eq!(home("mine"), axiom_laws::Origin::Project);
    assert_eq!(home("theirs"), axiom_laws::Origin::System(book.system("project").unwrap()));
}

#[test]
fn an_unknown_name_names_the_nearest() {
    let (_, diagnostics) = check("law probe\n  on in\n  count amoutn as probe\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::UnknownName);
    assert_eq!(suggestion(d), Some("amount"));
    let (_, diagnostics) = check("law probe\n  on in\n  when to is dposit\n  count amount as probe\n");
    assert_eq!(suggestion(only_error(&diagnostics)), Some("deposit"));
    let (_, diagnostics) = check("law probe\n  on in\n  when purpose is #wagse\n  count amount as probe\n");
    assert_eq!(suggestion(only_error(&diagnostics)), Some("#wages").map(|s| s.trim_start_matches('#')));
    let (_, diagnostics) = check("law probe\n  on in\n  count amount as probe\n  owe amount to irz\n");
    assert_eq!(suggestion(only_error(&diagnostics)), Some("irs"));
}

#[test]
fn a_gain_is_only_known_to_gain_laws() {
    let (_, diagnostics) = check("law probe\n  on in\n  count gain as probe\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("`gain` is known only to `on gain` laws"), "{}", d.message);
}

#[test]
fn what_took_a_gain_out_is_only_known_to_gain_laws_and_is_tested_by_its_words() {
    let (_, diagnostics) = check("law probe\n  on gain\n  when taking is paid | withdrawn | sold\n  count gain as probe\n");
    assert!(errors(&diagnostics).is_empty());
    let (_, diagnostics) = check("law probe\n  on in\n  when taking is paid\n  count amount as probe\n");
    assert!(errors(&diagnostics)[0].message.contains("`taking` is known only to `on gain` laws"));
    let (_, diagnostics) = check("law probe\n  on gain\n  when taking is payd\n  count gain as probe\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.message, "no taking is called `payd`");
    assert_eq!(suggestion(d), Some("paid"));
}

#[test]
fn a_sales_tax_is_only_known_to_laws_that_fire_on_a_flow() {
    let (_, diagnostics) = check("law probe\n  on out\n  count sales-tax as probe\n");
    assert!(errors(&diagnostics).is_empty(), "a flow holds it");
    let (_, diagnostics) = check("law probe\n  on gain\n  count sales-tax as probe\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("`sales-tax` is known only to laws that fire on a flow"), "{}", d.message);
    let (_, diagnostics) = check("law probe\n  each year closing 04-15\n  count sales-tax as probe\n");
    assert!(only_error(&diagnostics).message.contains("`sales-tax` is known only to laws that fire on a flow"));
}

#[test]
fn the_thing_a_payment_is_of_is_only_known_to_laws_that_fire_on_a_flow() {
    let (_, diagnostics) = check("law probe\n  on out\n  when of is thing\n  count amount as probe\n");
    assert!(errors(&diagnostics).is_empty(), "a flow is of a thing, or of none");
    let (_, diagnostics) = check("law probe\n  on gain\n  when of is thing\n  count gain as probe\n");
    assert!(only_error(&diagnostics).message.contains("`of` is known only to laws that fire on a flow"));
    let (_, diagnostics) = check("law probe\n  each year closing 04-15\n  when of is thing\n  count 1 USD as probe\n");
    assert!(only_error(&diagnostics).message.contains("`of` is known only to laws that fire on a flow"));
}

#[test]
fn an_unknown_param_and_wrong_keys_are_said_plainly() {
    let (_, diagnostics) = check("law probe\n  on in\n  count standard-deductoin[year, owner.filing] as probe\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("no param is called `standard-deductoin`"), "{}", d.message);
    assert_eq!(suggestion(d), Some("standard-deduction"));

    let (_, diagnostics) = check("law probe\n  on in\n  count standard-deduction[year] as probe\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::ParamKey);
    assert!(d.message.contains("`standard-deduction` takes 2 keys, found 1"), "{}", d.message);
    assert!(d.helps[0].message.contains("standard-deduction[year, key]"), "{:?}", d.helps);

    let (_, diagnostics) = check("law probe\n  on in\n  count standard-deduction[year, singel] as probe\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("no row of `standard-deduction` has the key `singel`"), "{}", d.message);
    assert_eq!(suggestion(d), Some("single"));
    assert!(d.labels.iter().any(|l| l.text.contains("has rows for: single, joint")), "{:?}", d.labels);

    let (_, diagnostics) = check("law probe\n  on in\n  count standard-deduction as probe\n");
    assert!(only_error(&diagnostics).message.contains("needs its keys"));
}

#[test]
fn triggers_steps_and_functions_are_checked() {
    let (_, diagnostics) = check("law probe\n  on inn\n  count amount as probe\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::UnknownTrigger);
    assert_eq!(suggestion(d), Some("in"));

    let (_, diagnostics) = check("law probe\n  on in\n  counts amount as probe\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::UnknownStep);
    assert_eq!(suggestion(d), Some("count"));

    let (_, diagnostics) = check("law probe\n  on in\n  count mni(amount, 1 USD) as probe\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("no function is called `mni`"), "{}", d.message);
    assert_eq!(suggestion(d), Some("min"));

    let (_, diagnostics) = check("law probe\n  on in\n  count abs(amount, 1 USD) as probe\n");
    assert_eq!(only_error(&diagnostics).code, Code::Arity);

    let (_, diagnostics) = check("law probe\n  on in\n  count total(sideways, year) as probe\n");
    assert_eq!(only_error(&diagnostics).code, Code::Arity);
    let (_, diagnostics) = check("law probe\n  on in\n  count total(out, year, 3) as probe\n");
    assert_eq!(only_error(&diagnostics).code, Code::Arity);

    let (_, diagnostics) = check("law probe\n  count amount as probe\n");
    assert!(only_error(&diagnostics).message.contains("law"), "a law needs its trigger first");

    let (_, diagnostics) = check("law probe\n  on in\n  count amount * as probe\n");
    assert_eq!(only_error(&diagnostics).code, Code::Syntax);
}

#[test]
fn a_slot_nobody_declares_is_an_error_with_the_nearest() {
    let (_, diagnostics) = check("law probe\n  on in\n  count owner.agee as probe\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("no slot is called `agee`"), "{}", d.message);
    assert_eq!(suggestion(d), Some("age"));
}

#[test]
fn a_kind_is_asked_of_the_place_and_not_read_as_a_slot() {
    let (_, diagnostics) = check("law probe\n  on in\n  when owner.kind is person\n  count amount as probe\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.message, "`owner.kind`: a place's kind is not a slot");
    let fix = &d.helps[0];
    assert_eq!((fix.message.as_str(), fix.edits[0].text.as_str()), ("ask it of `owner`: `owner is KIND`", ""), "the fix takes `.kind` away");
}

#[test]
fn closing_laws_that_read_each_other_have_no_order() {
    let (_, diagnostics) = check("law a\n  each year closing 04-15\n  count tally(y) as x\nlaw b\n  each year closing 04-15\n  count tally(x) as y\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::LawCycle);
    assert!(d.message.contains("`a`") && d.message.contains("`b`"), "{}", d.message);
}

#[test]
fn params_must_have_one_shape_and_no_row_twice() {
    let (_, diagnostics) = check("param rate\n  2025 single 10%\n  2025 single 12%\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::DuplicateRow);
    assert!(d.message.contains("two rows for 2025 single"));
    assert_eq!(d.labels.len(), 2);

    let (_, diagnostics) = check("param rate\n  2025 single 10%\n  2026 11%\n");
    assert_eq!(only_error(&diagnostics).code, Code::ParamShape);

    let (_, diagnostics) = check("param rate\n  2025 single 10%\nparam rate\n  2025 single 11%\n");
    assert_eq!(only_error(&diagnostics).code, Code::Duplicate);

    let (_, diagnostics) = check("param steps\n  2025 single 500 USD 10% | 100 USD 20%\n");
    assert!(only_error(&diagnostics).message.contains("thresholds of a schedule rise"));

    let (_, diagnostics) = check("param amountish\n  2025 single 5 DOLLARS\n");
    assert_eq!(suggestion(&diagnostics[0]), None, "no near unit to suggest");
}

#[test]
fn a_slot_named_by_is_must_be_one_the_kinds_declare() {
    let (_, diagnostics) = check("kind pot : asset\n  law probe\n    on spend\n    require purpose is self.grant-purpse \"outside its purpose\"\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("no slot is called `grant-purpse`"), "{}", d.message);
    assert_eq!(suggestion(d), Some("grant-purpose"));
}

#[test]
fn the_days_a_law_waits_for_are_expressions_checked_like_any_other() {
    let (_, diagnostics) = check("law probe\n  by date(2026, 6)\n  count 1 USD as probe\n");
    assert_eq!(only_error(&diagnostics).code, Code::Arity);
    let (_, diagnostics) = check("law probe\n  by 2026-02-30\n  count 1 USD as probe\n");
    assert!(only_error(&diagnostics).message.contains("is not a day of the calendar"));
    let (_, diagnostics) = check("law probe\n  by 2026-06-30\n  count amount as probe\n");
    assert!(only_error(&diagnostics).message.contains("`amount`"), "a day a law waits for has no flow to read an amount from");
}

#[test]
fn a_law_with_an_error_is_dropped_and_the_rest_still_run() {
    let book = inline(&[
        ("book.ax", &format!("{ROOT}law broken\n  on in\n  count tally(nope) as probe\nlaw fine\n  on in\n  when purpose is #wages\n  count amount as probe2\n")),
        ("journal.ax", "2026-02-01 checking <- acme 1_000 USD #wages\n"),
    ]);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    assert_eq!(errors(&diagnostics).len(), 1);
    let outcome = axiom_laws::evaluate(&book, &laws, day("2026-12-31"));
    assert_eq!(tally(&book, &outcome, 2026, "probe2"), "1000.00");
    assert_eq!(tally(&book, &outcome, 2026, "wages"), "1000.00");
    assert!(laws.laws.iter().all(|l| l.name != "broken"));
    assert!(diagnostics.iter().all(|d| d.severity == Severity::Error));
}

const THING: &str = "kind widget : thing\n  has in-service date optional\n  law wear\n    each month\n";

#[test]
fn a_consume_belongs_to_an_each_law_of_an_asset() {
    let (_, diagnostics) = check("law probe\n  each month\n  consume 1 USD\n");
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::Consume);
    assert!(d.message.contains("law `probe` takes basis, which only a law of an asset can do"), "{}", d.message);
    let (_, diagnostics) = check("kind gadget : thing\n  law probe\n    on flow\n    consume 1 USD\n");
    assert_eq!(only_error(&diagnostics).code, Code::Consume, "a kind of thing is not enough: the law is asked once each period");
    let (_, diagnostics) = check("kind pot : asset\n  law probe\n    each month\n    consume 1 USD\n");
    assert_eq!(only_error(&diagnostics).code, Code::Consume, "and an account is not a thing");
    let (_, diagnostics) = check(&format!("{THING}    consume 1 USD\n"));
    assert!(errors(&diagnostics).is_empty(), "{:?}", errors(&diagnostics).iter().map(|d| &d.message).collect::<Vec<_>>());
}

#[test]
fn a_carry_belongs_to_a_law_of_gains_and_says_what_it_is_missing() {
    let (_, diagnostics) = check("law probe\n  on in\n  carry -amount to amount.unit within 30d\n");
    assert_eq!(only_error(&diagnostics).code, Code::Carry, "a loss is carried by the law of a sale");
    let (_, diagnostics) = check("law probe\n  on gain\n  carry -gain amount.unit within 30d\n");
    assert!(only_error(&diagnostics).message.contains("expected `to`"));
    let (_, diagnostics) = check("law probe\n  on gain\n  carry -gain to amount.unit\n");
    assert!(only_error(&diagnostics).message.contains("expected `within`"));
    let (_, diagnostics) = check("law probe\n  on gain\n  carry -gain to amoutn.unit within 30d\n");
    assert_eq!(suggestion(only_error(&diagnostics)), Some("amount"));
    let (_, diagnostics) = check("law probe\n  on gain\n  carry -gain to amount.unit within 30d\n");
    assert!(errors(&diagnostics).is_empty(), "{:?}", errors(&diagnostics).iter().map(|d| &d.message).collect::<Vec<_>>());
}

#[test]
fn a_derive_is_said_and_the_law_left_out() {
    let book = inline(&[("book.ax", &format!("{ROOT}law probe\n  on gain\n  derive 1 USD\n"))]);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::NotYet);
    assert!(d.message.contains("`derive`"), "{}", d.message);
    assert!(laws.laws.iter().all(|l| l.name != "probe"));
}

#[test]
fn a_law_its_owner_is_never_asked_about_is_said_with_where_it_belongs() {
    // A closing law under a kind: the SEP limit of an earlier freelancer's book, which never ran.
    let kind = "kind sep : tax-deferred\n  law limit\n    each year closing 04-15\n    require value(tally(agi), USD) >= empty \"never\"\n";
    let (_, diagnostics) = check(kind);
    let d = only_error(&diagnostics);
    assert_eq!(d.code, Code::NeverAsked);
    assert!(d.message.contains("law `limit` of the kind `sep` would never run"), "{}", d.message);
    assert!(d.helps.iter().any(|h| h.message.contains("move the law out to the top level")), "{:?}", d.helps);
    // A purpose's law of gains, and a top-level law of a balance.
    for (text, says) in [
        ("purpose gift\n  law sold\n    on gain\n    count gain as gifts\n", "a gain has no purpose of its own"),
        ("law low\n  always\n  warn balance >= empty \"low\"\n", "this watches one place"),
    ] {
        let (_, diagnostics) = check(text);
        let d = only_error(&diagnostics);
        assert!(d.code == Code::NeverAsked && d.message.contains(says), "{}", d.message);
    }
}

#[test]
fn straight_line_names_its_period_and_convention() {
    let law = |args: &str| format!("{THING}    let amount = straight-line(self.cost, 27.5y, self.in-service, {args})\n    consume amount\n");
    let (_, diagnostics) = check(&law("month, mid-month"));
    assert!(errors(&diagnostics).is_empty(), "{:?}", errors(&diagnostics).iter().map(|d| &d.message).collect::<Vec<_>>());

    let (_, diagnostics) = check(&law("year, mid-month"));
    let d = only_error(&diagnostics);
    assert!(d.message.contains("`straight-line` takes `month` here, the period of an `each month` law"), "{}", d.message);
    assert_eq!(suggestion(d), Some("month"));

    let (_, diagnostics) = check(&law("month, mid-moth"));
    let d = only_error(&diagnostics);
    assert!(d.message.contains("takes `mid-month` here"), "{}", d.message);
    assert_eq!(suggestion(d), Some("mid-month"));

    let (_, diagnostics) = check(&format!("{THING}    let amount = straight-line(self.cost, 27.5y, self.in-service, month)\n    consume amount\n"));
    let d = only_error(&diagnostics);
    assert_eq!((d.code, d.message.as_str()), (Code::Arity, "`straight-line` takes 5 arguments, found 4"));

    let (_, diagnostics) = check("law probe\n  on in\n  count straight-line(amount, 1y, 2025-01-01, month, mid-month) as probe\n");
    let d = only_error(&diagnostics);
    assert!(d.message.contains("belongs to an `each month` or `each year` law"), "{}", d.message);
}
