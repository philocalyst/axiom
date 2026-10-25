use axiom_kernel::*;
#[test]
fn kind_totals_widen_to_member_receipts_of_the_primary_owner() {
    for (source, owner, expected) in [
        (
            include_str!("fixtures/kind-totals/account-kind.ax"),
            "me",
            165,
        ),
        (
            include_str!("fixtures/kind-totals/entity-kind.ax"),
            "me",
            125,
        ),
        (
            include_str!("fixtures/kind-totals/computed-kind.ax"),
            "me",
            165,
        ),
        (
            include_str!("fixtures/kind-totals/joint-kind.ax"),
            "me",
            135,
        ),
        (
            include_str!("fixtures/kind-totals/joint-kind-jordan.ax"),
            "jordan",
            200,
        ),
    ] {
        let snapshot = Snapshot::new(
            vec![Source::new("main.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        let book = snapshot.book();
        let owner = book.names().get(owner).unwrap();
        let line = book.names().get("observed").unwrap();
        let actual: Money = snapshot
            .run()
            .effects
            .iter()
            .filter(|effect| effect.owner == owner && effect.purpose == line)
            .map(|effect| effect.quantity.value)
            .sum();
        assert_eq!(actual, Money::from(expected));
    }
}

fn snapshot(source: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("main.ax", source)], at.parse().unwrap())
}
fn counted(snapshot: &Snapshot, name: &str) -> Money {
    snapshot
        .run()
        .counted(snapshot.book().names().get(name).unwrap(), 2026)
        .unwrap_or_default()
}
fn clean(snapshot: &Snapshot) {
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
}
#[test]
fn kind_namespace_reaches_both_conditional_arms_before_same_spelled_values() {
    let source = include_str!("fixtures/kind-totals/account-kind.ax");
    for expression in [
        "cash",
        "if 1 == 1 then cash else bank",
        "if 1 == 0 then bank else cash",
    ] {
        let text = source.replace("count total(in, month, bank)", &format!("let cash = 1 USD\n    count cash as ordinary\n    count total(in, month, {expression})"));
        let s = snapshot(&text, "2026-01-31");
        clean(&s);
        assert_eq!(counted(&s, "observed"), Money::from(100), "{expression}");
        assert_eq!(counted(&s, "ordinary"), Money::from(2));
        let kind = s.book().names().get_in(Namespace::Kind, "cash").unwrap();
        let start = text
            .rfind("cash)")
            .or_else(|| text.rfind("cash else"))
            .unwrap() as u32;
        assert_eq!(
            s.book().reference_at(0, start).unwrap().binding(),
            Some(Binding::Global(kind))
        );
    }
}
#[test]
fn kind_aliases_keep_actual_local_identity_and_runtime_values() {
    let source = include_str!("fixtures/kind-totals/account-kind.ax");
    for expression in [
        "selected",
        "if 1 == 1 then selected else cash",
        "if 1 == 0 then cash else selected",
    ] {
        let text = source.replace(
            "count total(in, month, bank)",
            &format!("let selected = self.kind\n    count total(in, month, {expression})"),
        );
        let s = snapshot(&text, "2026-01-31");
        clean(&s);
        assert_eq!(counted(&s, "observed"), Money::from(165));
        let at = text.rfind("selected").unwrap() as u32;
        let binding = s.book().reference_at(0, at).unwrap().binding().unwrap();
        assert!(matches!(binding, Binding::Local(_)));
        assert_eq!(s.book().references_to(binding).count(), 2);
    }
}
#[test]
fn kind_widening_counts_member_volumes_while_default_entity_totals_consolidate() {
    let source = "use std\nbase USD\nentity me\n  law inspect\n    by 2026-01-31\n    count total(in, month) as consolidated-in\n    count total(out, month) as consolidated-out\n    count total(in, month, bank) as member-in\n    count total(out, month, bank) as member-out\naccount checking : bank\n  owner me\naccount savings : bank\n  owner me\nentity employer\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 employer -> checking 40 USD\n2026-01-03 checking -> savings 10 USD\n2026-01-04 savings -> savings 3 USD\n";
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    for (name, expected) in [
        ("consolidated-in", 40),
        ("consolidated-out", 0),
        ("member-in", 50),
        ("member-out", 10),
    ] {
        assert_eq!(counted(&s, name), Money::from(expected), "{name}");
    }
}
#[test]
fn claim_kinds_use_the_same_classifier_as_place_fields() {
    let source = include_str!("fixtures/kind-totals/claim-kinds.ax");
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    for (name, expected) in [("claims-in", 30), ("claims-out", 0), ("debts-out", 20)] {
        assert_eq!(counted(&s, name), Money::from(expected), "{name}");
    }
    for holding in s
        .run()
        .holdings(s.book())
        .filter(|holding| holding.place.is_claim(s.book()))
    {
        let name = if holding.place.is_debt(s.book()) {
            "debt-claim"
        } else {
            "claim"
        };
        assert_eq!(
            holding.place.kind(s.book()),
            s.book().names().get_in(Namespace::Kind, name)
        );
    }
}
#[test]
fn explicit_fourth_policy_preserves_default_boundary_and_purpose_policy_forms() {
    let source = "use std\nbase USD\nentity me\n  law inspect\n    by 2026-01-31\n    count total(out, month, empty, cash) as default-cash\n    count total(out, month, bank, cash) as member-cash\n    count total(out, month, bank, accrual) as member-accrual\n    count total(#kind-rent, month, cash) as purpose-cash\npurpose kind-rent : spending\naccount checking : bank\n  owner me\nentity landlord\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking -> landlord 28 USD #kind-rent for 2026-02\n";
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    for (name, expected) in [
        ("default-cash", 28),
        ("member-cash", 28),
        ("member-accrual", 0),
        ("purpose-cash", 28),
    ] {
        assert_eq!(counted(&s, name), Money::from(expected), "{name}");
    }
}
#[test]
fn concrete_wrong_kind_names_and_dynamic_values_are_diagnosed() {
    let source = include_str!("fixtures/kind-totals/account-kind.ax");
    let wrong = snapshot(
        &source.replace("total(in, month, bank)", "total(in, month, me)"),
        "2026-01-31",
    );
    assert!(
        wrong
            .book()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == Code::WrongKind)
    );
    let inactive = snapshot(
        &source.replace(
            "total(in, month, bank)",
            "total(in, month, if true then bank else me)",
        ),
        "2026-01-31",
    );
    assert!(
        inactive
            .book()
            .diagnostics()
            .iter()
            .any(|diagnostic| diagnostic.code == Code::WrongKind)
    );
    for value in ["1 USD", "0", "amount"] {
        let text = source.replace(
            "count total(in, month, bank)",
            &format!("let selected = {value}\n    count total(in, month, selected)"),
        );
        let s = snapshot(&text, "2026-01-31");
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == Code::WrongKind),
            "{value}: {:?}",
            s.run().diagnostics
        );
        assert!(
            s.run()
                .effects
                .iter()
                .all(|effect| s.book().text(effect.purpose) != "observed")
        );
    }
}
#[test]
fn kind_window_filters_and_clips_before_requesting_an_unknown_physical_end() {
    let base = "use std\nbase USD\nentity me\n  law inspect\n    by DATE\n    count total(TARGET, month, KIND) as observed\naccount checking : bank\n  owner me\naccount euros : bank\n  owner me\n2026-01-01 EUR = 2 USD\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> euros 10 EUR for 2026-02\n";
    for (at, target, kind, expected, error) in [
        ("2026-01-31", "out", "bank", 0, false),
        ("2026-02-28", "in", "bank", 20, false),
        ("2026-02-28", "out", "cash", 0, false),
        ("2026-02-28", "out", "bank", 0, true),
    ] {
        let text = base
            .replace("DATE", at)
            .replace("TARGET", target)
            .replace("KIND", kind);
        let s = snapshot(&text, at);
        assert!(
            s.book().diagnostics().is_empty(),
            "{:?}",
            s.book().diagnostics()
        );
        let rule = s
            .book()
            .rules()
            .iter()
            .find(|rule| s.book().text(rule.name) == "inspect")
            .unwrap();
        let errors: Vec<_> = s
            .run()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.location == rule.location)
            .map(|diagnostic| diagnostic.code)
            .collect();
        assert_eq!(errors, if error { vec![Code::Inference] } else { vec![] });
        assert_eq!(counted(&s, "observed"), Money::from(expected));
    }
}

#[test]
fn self_place_exclusion_precedes_unavailable_knowledge_on_a_real_partial_motion() {
    let source = "use std\nbase USD\nentity me\n  law inspect\n    by 2026-02-28\n    count total(out, month, bank) as observed\naccount checking : bank\n  owner me\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> checking 10 EUR for 2026-02\n";
    let s = snapshot(source, "2026-02-28");
    assert!(
        s.book().diagnostics().is_empty(),
        "{:?}",
        s.book().diagnostics()
    );
    assert_eq!(s.run().postings.len(), 1);
    let rule = s
        .book()
        .rules()
        .iter()
        .find(|rule| s.book().text(rule.name) == "inspect")
        .unwrap();
    assert!(
        s.run()
            .diagnostics
            .iter()
            .all(|diagnostic| diagnostic.location != rule.location)
    );
    assert_eq!(counted(&s, "observed"), Money::ZERO);
    let unit = s.book().names().get("EUR").unwrap();
    assert_eq!(
        s.run()
            .positions
            .iter()
            .find(|position| position.key.unit == unit)
            .unwrap()
            .balance,
        Money::from(10)
    );
}
