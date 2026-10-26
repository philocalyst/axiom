use axiom_kernel::*;

fn snapshot(source: impl Into<std::sync::Arc<str>>) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn counted(s: &Snapshot, name: &str) -> Option<Money> {
    s.run().counted(s.book().names().get(name).unwrap(), 2026)
}

#[test]
fn evaluated_directions_select_known_kinds_before_local_shadows() {
    let base = include_str!("fixtures/semantic-contracts/field-total.ax");
    for kind in ["bank", "cash"] {
        let source = base.replace("cashbox : bank", &format!("cashbox : {kind}"));
        for selector in [
            "self.direction",
            "selection",
            "(if 1 == 1 then self.direction else self.direction)",
        ] {
            for policy in ["", ", cash"] {
                let source = source.replace("    count total", &format!("    let {kind} = 1 USD\n    let selection = self.direction\n    count total"))
                    .replace("total(self.direction, year, bank, cash)", &format!("total({selector}, year, {kind}{policy})"));
                let s = snapshot(source);
                clean(&s);
                assert_eq!(counted(&s, "observed"), Some(Money::ONE));
            }
        }
    }
}

#[test]
fn purpose_policy_alias_and_physical_kind_keep_their_distinct_roles() {
    let source = "use std\nbase USD\npurpose meals : spending\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction out\n  law inspect\n    on out\n    let selection = self.direction\n    let target = #meals\n    let bank = cash\n    count total(target, year, bank) as policy-alias\n    count total(selection, year, bank) as physical\nentity vendor\nopening 2026-01-01\n  checking 10 USD\n2026-01-05 checking -> vendor 1 USD #meals\n";
    let s = snapshot(source);
    clean(&s);
    assert_eq!(counted(&s, "policy-alias"), Some(Money::ONE));
    assert_eq!(counted(&s, "physical"), Some(Money::ONE));
}

#[test]
fn historical_captures_and_conditional_kind_operands_follow_the_runtime_selector() {
    let source = "use std\nbase USD\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction out\n  law inspect\n    on out\n    let choose = 1 == 1\n    let bank = 1 USD\n    let cash = 2 USD\n    count peak(total(self.direction, month, if choose then bank else cash), month) as observed\nentity vendor\nopening 2026-01-01\n  checking 10 USD\n2026-01-05 checking -> vendor 1 USD\n2026-01-06 checking -> vendor 2 USD\n";
    let dynamic = snapshot(source);
    let literal = snapshot(source.replace("total(self.direction,", "total(out,"));
    clean(&dynamic);
    clean(&literal);
    assert_eq!(counted(&dynamic, "observed"), counted(&literal, "observed"));
    assert!(counted(&dynamic, "observed").is_some_and(|value| value > Money::ZERO));
}

#[test]
fn historical_symbolic_locals_can_guard_their_own_initial_empty_prefix() {
    let source = "use std\nbase USD\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction out\n  law inspect\n    on out\n    let selection = self.direction\n    let bank = 1 USD\n    count peak(if selection == self.direction then total(selection, month, bank) else empty, month) as observed\nentity vendor\nopening 2026-01-01\n  checking 10 USD\n2026-01-05 checking -> vendor 1 USD\n2026-01-06 checking -> vendor 2 USD\n";
    let dynamic = snapshot(source);
    let literal = snapshot(source.replace("total(selection,", "total(out,"));
    clean(&dynamic);
    clean(&literal);
    assert_eq!(counted(&dynamic, "observed"), counted(&literal, "observed"));
}

#[test]
fn dynamic_windows_select_recognition_before_lexical_cash() {
    let base = include_str!("fixtures/semantic-contracts/field-total.ax");
    let source = base
        .replace(
            "has direction one of in | out",
            "has window one of year | month",
        )
        .replace("  direction in\n", "  window year\n")
        .replace("    count total", "    let cash = 1 USD\n    count total")
        .replace(
            "total(self.direction, year, bank, cash)",
            "total(self.window, cash)",
        );
    clean(&snapshot(source));
}

#[test]
fn later_operand_errors_still_precede_evaluated_arity_and_kind_checks() {
    let base = include_str!("fixtures/semantic-contracts/field-total.ax");
    for source in [
        base.replace("one of in | out", "one of in | out | gain")
            .replace("direction in\n", "direction gain\n")
            .replace("year, bank, cash", "year, bank, (1 / 0)"),
        base.replace("year, bank, cash", "year, cash, (1 / 0)"),
    ] {
        let s = snapshot(source);
        assert!(s.run().diagnostics.iter().any(|d| {
            d.message
                .contains("arithmetic overflow or division by zero")
        }));
        assert!(
            !s.run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("wrong number") || d.code == Code::WrongKind)
        );
    }
}

#[test]
fn checks_use_the_same_symbol_capability_without_an_environment_wrapper() {
    let base = include_str!("fixtures/semantic-contracts/field-total.ax");
    let source = base
        .replace("    count total", "    let bank = 1 USD\n    count total")
        .replace(
            "count total(self.direction, year, bank, cash) as observed",
            "require total(self.direction, year, bank) <= 1 USD",
        );
    clean(&snapshot(source));
}

#[test]
fn historical_purpose_aliases_keep_possible_local_policy_reads() {
    let source = "use std\nbase USD\npurpose meals : spending\naccount checking : bank\n  law inspect\n    on out\n    let target = #meals\n    let bank = cash\n    count peak(if target == #meals and bank == cash then total(target, month, if 1 == 1 then bank else bank) else empty, month) as observed\nentity vendor\nopening 2026-01-01\n  checking 10 USD\n2026-01-05 checking -> vendor 1 USD #meals\n2026-01-06 checking -> vendor 2 USD #meals\n";
    let s = snapshot(source);
    clean(&s);
    assert!(counted(&s, "observed").is_some_and(|value| value > Money::ZERO));
}
