use axiom_kernel::*;

const SOURCE: &str = include_str!("fixtures/nested-else.ax");

fn snapshot(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("nested-else.ax", source)],
        "2026-01-31".parse().unwrap(),
    )
}

#[test]
fn nested_reparation_uses_ordered_locals_and_its_own_source_location() {
    let snapshot = snapshot(SOURCE);
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let effect = &snapshot.run().effects[0];
    assert_eq!(snapshot.run().effects.len(), 1);
    assert_eq!(effect.quantity.value, Money::from(3));
    assert_eq!(snapshot.book().text(effect.purpose), "auditfirst");
    let law = &snapshot.book().rules()[0];
    let Instruction::Check { otherwise, .. } = &law.steps(snapshot.book())[1].kind else {
        panic!("expected the compiled require");
    };
    assert_eq!(otherwise.clone(), 2..3);
    assert!(matches!(
        law.steps(snapshot.book())[2].kind,
        Instruction::Owe { penalty: true, .. }
    ));
    assert!(
        SOURCE[law.steps(snapshot.book())[2].location.span.range()]
            .trim_start()
            .starts_with("else owe")
    );
}

#[test]
fn reparations_keep_first_effect_semantics_across_both_spellings() {
    for body in [
        "    require 1 < 0\n      else owe 1 USD to vendor as auditfirst\n      else owe 2 USD to vendor as auditsecond\n",
        "    require 1 < 0 else owe 1 USD to vendor as auditfirst\n      else owe 2 USD to vendor as auditsecond\n",
        "    require 1 < 0 else owe 1 USD to vendor as auditfirst else owe 2 USD to vendor as auditsecond\n",
    ] {
        let start = SOURCE.find("    let fine").unwrap();
        let end = SOURCE.find("opening").unwrap();
        let source = format!("{}{}{}", &SOURCE[..start], body, &SOURCE[end..]);
        let snapshot = snapshot(&source);
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(snapshot.run().effects.len(), 1);
        assert_eq!(snapshot.run().effects[0].quantity.value, Money::ONE);
        assert_eq!(
            snapshot.book().text(snapshot.run().effects[0].purpose),
            "auditfirst"
        );
    }
}

#[test]
fn passed_checks_and_false_guards_do_not_evaluate_reparations() {
    for source in [
        SOURCE
            .replace("require 1 < 0", "require 1 > 0")
            .replace("owe fine", "owe (1 USD / 0)"),
        SOURCE.replace("    require", "    when 1 == 2\n    require"),
    ] {
        let snapshot = snapshot(&source);
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        assert!(snapshot.run().effects.is_empty());
    }
}

#[test]
fn nested_count_is_an_existing_effect_and_keeps_following_steps() {
    let source = SOURCE.replace(
        "      else owe fine to vendor as auditfirst",
        "      else count fine as audited\n    count 4 USD as afterwards",
    );
    let snapshot = snapshot(&source);
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert!(snapshot.run().claims.is_empty());
    for (name, expected) in [("audited", 3), ("afterwards", 4)] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get(name).unwrap(), 2026),
            Some(Money::from(expected)),
        );
    }
}

#[test]
fn child_syntax_and_message_boundaries_match_require_grammar() {
    for source in [
        SOURCE.replace("require 1 < 0", "warn 1 < 0"),
        SOURCE.replace("else owe fine to vendor as auditfirst", "when 1 == 1"),
        SOURCE.replace("require 1 < 0", "require 1 < 0 \"ended\""),
    ] {
        let snapshot = snapshot(&source);
        assert!(
            snapshot
                .book()
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.code == Code::Syntax)
        );
        assert!(snapshot.run().effects.is_empty());
    }
}

#[test]
fn reparation_offsets_stay_relative_when_the_primary_step_range_is_not_zero() {
    let source = SOURCE.replace(
        "account checking",
        "law prior\n  on out\n  let unused = 1 USD\n  count unused as prior-line\naccount checking",
    );
    let snapshot = snapshot(&source);
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let book = snapshot.book();
    let law = book
        .rules()
        .iter()
        .find(|rule| book.text(rule.name) == "auditlaw")
        .unwrap();
    let id = law.step_id(2).unwrap();
    assert_eq!(id.index(), 4);
    let Instruction::Check { otherwise, .. } = &law.steps(book)[1].kind else {
        panic!("compiled require")
    };
    assert_eq!(otherwise.clone(), 2..3);
    let (_, leaf) = book.step(id).unwrap();
    assert!(
        source[leaf.location.span.range()]
            .trim_start()
            .starts_with("else owe")
    );
    let effect = snapshot
        .run()
        .effects
        .iter()
        .find(|effect| book.text(effect.purpose) == "auditfirst")
        .unwrap();
    assert_eq!(effect.quantity.value, Money::from(3));
    assert_eq!(effect.step, 2);
    assert_eq!(effect.location, law.location);
}
