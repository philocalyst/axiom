use axiom_kernel::*;
fn book(text: &str) -> Book {
    compile(vec![Source::new(
        "book.ax",
        format!("use std\nbase USD\n{text}"),
    )])
}
fn clean(book: &Book) {
    assert!(
        !book
            .diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        book.diagnostics()
    );
}
fn wrong_units(text: &str) {
    let book = book(text);
    assert!(
        book.diagnostics()
            .iter()
            .any(|d| d.code == Code::WrongKind && d.message.contains("units differ")),
        "{:?}",
        book.diagnostics()
    );
    assert!(!book.rules().iter().any(|r| book.text(r.name) == "inspect"));
}
const ACCOUNT: &str = "kind typed : bank\n  has minimum USD\naccount checking : typed\n  minimum 1 USD\n  law inspect\n    on out\n    count self.minimum + 1 EUR as observed\n";
#[test]
fn declared_member_units_reject_before_any_occurrence() {
    wrong_units(ACCOUNT);
    wrong_units(&ACCOUNT.replace("self.minimum", "checking.minimum"));
    wrong_units(&format!("{ACCOUNT}2026-01-01 checking now minimum 2 USD\n"));
}
#[test]
fn kind_and_inherited_slot_members_share_static_unit_checking() {
    wrong_units(
        "kind typed : bank\n  has minimum USD\n  minimum 1 USD\n  law inspect\n    on out\n    count self.minimum + 1 EUR as observed\naccount checking : typed\n",
    );
    wrong_units(&ACCOUNT.replace(
        "account checking : typed",
        "kind narrower : typed\naccount checking : narrower",
    ));
}
#[test]
fn member_units_follow_existing_all_branch_static_policy() {
    wrong_units(&ACCOUNT.replace(
        "count self.minimum + 1 EUR",
        "count (if false then self.minimum + 1 EUR else 0 USD)",
    ));
}
fn observed(text: &str) -> Money {
    let book = book(text);
    clean(&book);
    let run = evaluate(&book, "2026-01-31".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    run.effects
        .iter()
        .filter(|c| book.text(c.purpose) == "observed")
        .map(|c| c.quantity.value)
        .fold(Money::ZERO, |a, b| a + b)
}
#[test]
fn same_unit_and_explicit_fx_keep_exact_values() {
    let tail = "entity dentist\nopening 2026-01-01\n  checking 10 USD\n2026-01-02 checking -> dentist 1 USD\n";
    assert_eq!(
        observed(&format!("{}{tail}", ACCOUNT.replace("+ 1 EUR", "+ 1 USD"))),
        Money::from(2)
    );
    assert_eq!(
        observed(&format!(
            "{}{tail}2026-01-01 EUR = 2 USD\n",
            ACCOUNT.replace("+ 1 EUR", "+ value(1 EUR, USD)")
        )),
        Money::from(3)
    );
}
#[test]
fn intrinsic_members_keep_precedence_over_schema_slots() {
    for kind_law in [false, true] {
        let mut text = "kind typed : bank\n  has balance EUR\n  balance 1 EUR\n".to_owned();
        if !kind_law {
            text.push_str("account checking : typed\n");
        }
        text.push_str("  law inspect\n    on out\n    count self.balance + 1 USD as observed\n");
        if kind_law {
            text.push_str("account checking : typed\n");
        }
        text.push_str("entity dentist\nopening 2026-01-01\n  checking 10 USD\n2026-01-02 checking -> dentist 1 USD\n");
        if kind_law {
            let book = book(&text);
            clean(&book);
            let run = evaluate(&book, "2026-01-31".parse().unwrap());
            assert!(
                run.diagnostics
                    .iter()
                    .any(|d| d.code == Code::Law && d.message.contains("units differ"))
            );
        } else {
            assert_eq!(observed(&text), Money::from(11));
        }
    }
}
#[test]
fn inapplicable_intrinsic_spelling_still_reads_ordinary_property() {
    let text = "kind provider : entity\n  has parts USD\nentity dentist : provider\n  parts 2 USD\naccount checking : bank\n  law inspect\n    on out\n    count dentist.parts + 1 USD as observed\nopening 2026-01-01\n  checking 10 USD\n2026-01-02 checking -> dentist 1 USD\n";
    assert_eq!(observed(text), Money::from(3));
}
#[test]
fn optional_and_local_or_unknown_receivers_remain_unproven() {
    clean(&book(
        &ACCOUNT
            .replace("has minimum USD", "has minimum USD optional")
            .replace("  minimum 1 USD\n", ""),
    ));
    clean(&book(&ACCOUNT.replace(
        "    count self.minimum",
        "    let chosen = self\n    count chosen.minimum",
    )));
    clean(&book(&ACCOUNT.replace("self.minimum", "missing.minimum")));
}
#[test]
fn shared_expression_keeps_local_shadow_precedence() {
    let text = "kind typed : bank\n  has minimum USD\naccount checking : typed\n  minimum 1 USD\n  law inspect\n    on out\n    let checking = 1 EUR\n    count checking.unit as unit\n";
    clean(&book(text));
}
#[test]
fn dynamic_kind_cost_keeps_any_dimension_at_runtime() {
    let text = "kind typed : bank\n  has cost USD\n  cost 1 USD\n  law inspect\n    on out\n    count self.cost + 1 USD as observed\naccount checking : typed\nentity dentist\n2026-01-02 checking -> dentist 1 USD\n";
    let book = book(text);
    clean(&book);
    let run = evaluate(&book, "2026-01-31".parse().unwrap());
    assert!(
        run.diagnostics
            .iter()
            .any(|d| d.code == Code::Law && d.message.contains("units differ"))
    );
}
