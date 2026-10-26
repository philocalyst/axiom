use axiom_kernel::{ledger::EffectKind, *};
use serde::Deserialize;
use std::collections::BTreeMap;
#[derive(Deserialize)]
struct Expected {
    owner: String,
    name: String,
    value: String,
}
#[derive(Deserialize)]
struct Case {
    label: String,
    source: String,
    expected: Vec<Expected>,
}
fn snapshot(source: impl Into<std::sync::Arc<str>>) -> Snapshot {
    Snapshot::new(
        vec![Source::new("capital.ax", source)],
        "2026-01-25".parse().unwrap(),
    )
}
#[test]
fn audited_capital_boundaries_preserve_other_roots_recognition_timing_and_owners() {
    let cases: Vec<Case> =
        serde_json::from_str(include_str!("fixtures/capital-boundary/cases.json")).unwrap();
    assert_eq!(cases.len(), 96);
    for case in cases {
        let s = snapshot(case.source);
        assert!(
            !s.run().has_errors(),
            "{}: {:?}",
            case.label,
            s.run().diagnostics
        );
        let mut actual: BTreeMap<(String, String), Money> = BTreeMap::new();
        for effect in s
            .run()
            .effects
            .iter()
            .filter(|effect| effect.kind == EffectKind::Count)
        {
            let key = (
                s.book().text(effect.owner).to_owned(),
                s.book().text(effect.purpose).to_owned(),
            );
            *actual.entry(key).or_default() += effect.quantity.value;
        }
        actual.retain(|_, value| *value != Money::ZERO);
        let expected: BTreeMap<_, _> = case
            .expected
            .into_iter()
            .map(|e| ((e.owner, e.name), e.value.parse::<Money>().unwrap()))
            .filter(|(_, value)| *value != Money::ZERO)
            .collect();
        assert_eq!(actual, expected, "{}", case.label);
    }
}
#[test]
fn reopened_roots_keep_nominal_identity_laws_and_properties_without_false_cycles() {
    let text = "use std\nbase USD\npurpose income : capital\n  memo root-note\n  law root-observation\n    on flow\n    count amount as root-seen\npurpose capital : income\npurpose chosen : income\naccount checking : bank\nentity client\n2026-01-05 checking <- client 10 USD #chosen\n";
    let s = snapshot(text);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let income = s
        .book()
        .names()
        .get_in(Namespace::Purpose, "income")
        .unwrap();
    let capital = s
        .book()
        .names()
        .get_in(Namespace::Purpose, "capital")
        .unwrap();
    let chosen = s
        .book()
        .names()
        .get_in(Namespace::Purpose, "chosen")
        .unwrap();
    assert!(s.book().is_a_sym(chosen, income));
    assert!(!s.book().is_a_sym(chosen, capital));
    assert!(!s.book().is_a_sym(income, capital));
    assert!(!s.book().is_a_sym(capital, income));
    assert_eq!(s.book().property(income, "memo"), Some("root-note"));
    assert_eq!(
        s.run()
            .counted(s.book().names().get("root-seen").unwrap(), 2026),
        Some(Money::from(10))
    );
}

#[test]
fn ordinary_unrooted_redeclaration_keeps_existing_duplicate_behavior() {
    let s = snapshot("purpose chosen\npurpose chosen : capital\n");
    assert!(
        s.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::Duplicate)
    );
    let chosen = s
        .book()
        .names()
        .get_in(Namespace::Purpose, "chosen")
        .unwrap();
    assert!(!s.book().is_a(chosen, "capital"));
}
#[test]
fn three_root_reopenings_merge_properties_slots_and_laws_without_changing_parent() {
    let text = "use std\nbase USD\npurpose income : capital\n  memo first-note\n  has flag bool\n  flag true\n  law first\n    on flow\n    count 1 USD as first-seen\npurpose income : spending\n  title second-note\n  law second\n    on flow\n    count 1 USD as second-seen\npurpose income : nonexistent\n  law third\n    on flow\n    count 1 USD as third-seen\npurpose chosen : income\naccount checking : bank\nentity client\n2026-01-05 checking <- client 10 USD #chosen\n";
    let s = snapshot(text);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let income = s
        .book()
        .names()
        .get_in(Namespace::Purpose, "income")
        .unwrap();
    assert!(!s.book().is_a(income, "capital"));
    assert!(!s.book().is_a(income, "spending"));
    assert!(
        s.book()
            .names()
            .get_in(Namespace::Purpose, "nonexistent")
            .is_none()
    );
    assert_eq!(s.book().property(income, "memo"), Some("first-note"));
    assert_eq!(s.book().property(income, "title"), Some("second-note"));
    assert_eq!(s.book().property(income, "flag"), Some("true"));
    assert_eq!(s.book().definitions()[&income].slots.len(), 1);
    for name in ["first-seen", "second-seen", "third-seen"] {
        assert_eq!(
            s.run().counted(s.book().names().get(name).unwrap(), 2026),
            Some(Money::ONE)
        );
    }
}
#[test]
fn qualified_income_leaf_is_an_ordinary_capital_purpose() {
    let text = "use std\nbase USD\npurpose nested/income : capital\naccount checking : bank\n  law inspect\n    on in\n    count total(#nested/income, ever) as observed\nentity client\n2026-01-05 checking <- client 10 USD #nested/income\n";
    let s = snapshot(text);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let purpose = s
        .book()
        .names()
        .get_in(Namespace::Purpose, "nested/income")
        .unwrap();
    assert!(s.book().is_a(purpose, "capital"));
    assert!(!s.book().is_a(purpose, "income"));
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(-10))
    );
}
