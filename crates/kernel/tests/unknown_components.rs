use axiom_kernel::inference::{Operand, resolve_program};
use axiom_kernel::*;
fn source(name: &str) -> &'static str {
    match name {
        "arrival-hole-no-statement" => {
            include_str!("fixtures/unknown-components/arrival-hole-no-statement.ax")
        }
        "arrival-hole-statement" => {
            include_str!("fixtures/unknown-components/arrival-hole-statement.ax")
        }
        "both-exchange-holes" => include_str!("fixtures/unknown-components/both-exchange-holes.ax"),
        "hole-and-all" => include_str!("fixtures/unknown-components/hole-and-all.ax"),
        "hole-and-remainder" => include_str!("fixtures/unknown-components/hole-and-remainder.ax"),
        "hole-and-target" => include_str!("fixtures/unknown-components/hole-and-target.ax"),
        "incoming-canonical-hole" => {
            include_str!("fixtures/unknown-components/incoming-canonical-hole.ax")
        }
        "known-pending-part-only" => {
            include_str!("fixtures/unknown-components/known-pending-part-only.ax")
        }
        "main-hole-exchange-statement" => {
            include_str!("fixtures/unknown-components/main-hole-exchange-statement.ax")
        }
        "one-hole-known-total" => {
            include_str!("fixtures/unknown-components/one-hole-known-total.ax")
        }
        "one-hole-known-total-and-statement" => {
            include_str!("fixtures/unknown-components/one-hole-known-total-and-statement.ax")
        }
        "one-hole-known-total-inconsistent" => {
            include_str!("fixtures/unknown-components/one-hole-known-total-inconsistent.ax")
        }
        "one-hole-negative-solution" => {
            include_str!("fixtures/unknown-components/one-hole-negative-solution.ax")
        }
        "one-hole-no-statement" => {
            include_str!("fixtures/unknown-components/one-hole-no-statement.ax")
        }
        "one-hole-statement" => include_str!("fixtures/unknown-components/one-hole-statement.ax"),
        "one-hole-zero-solution" => {
            include_str!("fixtures/unknown-components/one-hole-zero-solution.ax")
        }
        "other-unit-hole" => include_str!("fixtures/unknown-components/other-unit-hole.ax"),
        "other-unit-independent-statements" => {
            include_str!("fixtures/unknown-components/other-unit-independent-statements.ax")
        }
        "part-early-return" => include_str!("fixtures/unknown-components/part-early-return.ax"),
        "part-return-after-earlier-statement" => {
            include_str!("fixtures/unknown-components/part-return-after-earlier-statement.ax")
        }
        "pending-header-known-total" => {
            include_str!("fixtures/unknown-components/pending-header-known-total.ax")
        }
        "pending-known-neighbor" => {
            include_str!("fixtures/unknown-components/pending-known-neighbor.ax")
        }
        "pending-part" => include_str!("fixtures/unknown-components/pending-part.ax"),
        "two-holes-one-statement" => {
            include_str!("fixtures/unknown-components/two-holes-one-statement.ax")
        }
        "two-owned-holes-independent-statements" => {
            include_str!("fixtures/unknown-components/two-owned-holes-independent-statements.ax")
        }
        "unknown-header-and-part" => {
            include_str!("fixtures/unknown-components/unknown-header-and-part.ax")
        }
        "unknown-header-known-legs" => {
            include_str!("fixtures/unknown-components/unknown-header-known-legs.ax")
        }
        "invalid-coded-group-return" => {
            include_str!("fixtures/unknown-components/invalid-coded-group-return.ax")
        }
        "dynamic-other-end-observation" => {
            include_str!("fixtures/unknown-components/dynamic-other-end-observation.ax")
        }
        "zero-coded-part-return" => {
            include_str!("fixtures/unknown-components/zero-coded-part-return.ax")
        }
        _ => panic!("unknown fixture"),
    }
}
fn snap(name: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", source(name))],
        "2026-01-31".parse().unwrap(),
    )
}
fn balance(s: &Snapshot, account: &str, amount: i32, unit: &str) {
    let b = s.book();
    assert_eq!(
        s.run().balance(
            b.names().get(account).unwrap(),
            b.names().get(unit).unwrap(),
            s.at()
        ),
        Money::from(amount),
        "{account} {unit}: {:?}",
        s.run().diagnostics
    );
}
#[test]
fn observed_hole_units_keep_their_real_source_binding() {
    let text = format!(
        "commodity TOKEN\n{}",
        source("one-hole-statement").replace("USD", "TOKEN")
    );
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", text.as_str())],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let offset = text.find("? TOKEN").unwrap() as u32 + 2;
    let reference = snapshot.book().reference_at(0, offset).unwrap();
    assert_eq!(
        reference.binding(),
        Some(Binding::Global(
            snapshot.book().names().get("TOKEN").unwrap()
        ))
    );
    assert_eq!(&text[reference.location.span.range()], "TOKEN");
}
#[test]
fn statement_materializes_observed_parts_and_derived_headers() {
    for name in [
        "one-hole-statement",
        "one-hole-known-total-and-statement",
        "unknown-header-known-legs",
        "unknown-header-and-part",
        "pending-known-neighbor",
        "known-pending-part-only",
    ] {
        let s = snap(name);
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        balance(&s, "checking", 9988, "USD");
    }
}
#[test]
fn a_known_budget_is_not_an_observation_and_siblings_still_post() {
    for name in [
        "one-hole-no-statement",
        "one-hole-known-total",
        "one-hole-negative-solution",
    ] {
        let s = snap(name);
        assert!(s.run().has_errors(), "{name}");
        balance(&s, "checking", 9995, "USD");
        assert_eq!(s.run().postings.len(), 1, "{name}");
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.code == Code::Inference)
        );
    }
}
#[test]
fn an_observed_zero_retains_its_motion_identity_without_becoming_unknown() {
    let s = snap("one-hole-zero-solution");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(s.run().postings.len(), 2);
    assert_eq!(s.run().postings[0].known_amount().value, Money::ZERO);
    assert_eq!(s.book().text(s.run().postings[0].to.label()), "vendor");
    let (program, diagnostics) = resolve_program(s.book(), s.at()).unwrap();
    assert!(diagnostics.is_empty());
    assert_eq!(program.solved().next().unwrap().quantity.value, Money::ZERO);
    assert!(matches!(
        program.solved().next().unwrap().operand,
        Operand::Part(_)
    ));
}
#[test]
fn a_fully_materialized_budget_mismatch_rolls_back_the_whole_group() {
    let s = snap("one-hole-known-total-inconsistent");
    assert!(s.run().has_errors());
    balance(&s, "checking", 10000, "USD");
    assert!(s.run().postings.is_empty());
    assert!(s.run().payments.is_empty());
}
#[test]
fn rank_deficiency_does_not_choose_amounts_but_independent_equations_do() {
    let s = snap("two-holes-one-statement");
    assert!(s.run().has_errors());
    assert!(s.run().postings.is_empty());
    balance(&s, "checking", 10000, "USD");
    // Deliberate existing extension over the reference's one-place pass.
    let s = snap("two-owned-holes-independent-statements");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    balance(&s, "checking", 9988, "USD");
    balance(&s, "savings", 7, "USD");
    balance(&s, "reserve", 5, "USD");
}
#[test]
fn the_same_conserved_program_projects_a_residual_and_materializes_it() {
    let s = snap("hole-and-remainder");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    balance(&s, "checking", 9988, "USD");
    balance(&s, "savings", 7, "USD");
    assert_eq!(
        s.run()
            .postings
            .iter()
            .map(|p| p.known_amount().value)
            .collect::<Vec<_>>(),
        [Money::from(7), Money::from(5)]
    );
}
#[test]
fn running_balance_operands_block_inference_without_hiding_known_motions() {
    for (name, checking, savings) in [("hole-and-target", 9993, 7), ("hole-and-all", 0, 10000)] {
        let s = snap(name);
        assert!(s.run().has_errors());
        balance(&s, "checking", checking, "USD");
        balance(&s, "savings", savings, "USD");
    }
}
#[test]
fn child_codes_reuse_payment_returns_including_early_suppression() {
    for name in ["part-return-after-earlier-statement", "part-early-return"] {
        let s = snap(name);
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        balance(&s, "checking", 9995, "USD");
    }
}
#[test]
fn commodities_are_independent_and_pending_is_a_component_mode_override() {
    let s = snap("other-unit-independent-statements");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    balance(&s, "checking", 9995, "USD");
    balance(&s, "checking", 88, "EUR");
    let s = snap("known-pending-part-only");
    assert_eq!(
        s.book().parts().iter().map(|p| p.mode).collect::<Vec<_>>(),
        [None, Some(Mode::Pending)]
    );
    assert!(snap("pending-part").run().has_errors());
}
#[test]
fn main_and_received_holes_have_distinct_field_addresses() {
    for (name, slot) in [
        ("arrival-hole-statement", QuantitySlot::Received),
        ("main-hole-exchange-statement", QuantitySlot::Main),
    ] {
        let s = snap(name);
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        balance(&s, "checking", 9988, "USD");
        balance(&s, "euros", 10, "EUR");
        let (program, ds) = resolve_program(s.book(), s.at()).unwrap();
        assert!(ds.is_empty());
        assert!(
            matches!(program.solved().next().unwrap().operand, Operand::Header(_, got) if got == slot)
        );
    }
}
#[test]
fn solutions_belong_to_one_compilation_and_recompiled_parts_are_not_reused() {
    let a = snap("one-hole-statement");
    let changed = source("one-hole-statement")
        .replace("-> vendor ? USD", "-> vendor 1 USD\n  -> vendor ? USD");
    let b = Snapshot::new(vec![Source::new("book.ax", changed)], a.at());
    assert!(!b.run().has_errors(), "{:?}", b.run().diagnostics);
    balance(&b, "checking", 9988, "USD");
    assert_eq!(a.run().postings[0].known_amount().value, Money::from(7));
    assert_eq!(b.run().postings[1].known_amount().value, Money::from(6));
}
#[test]
fn idle_templates_are_not_authored_payment_declarations() {
    let b = compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking\nentity vendor\ncontract dormant with vendor\n  12 USD monthly on 1 from checking\n  + 2 USD ^idle\n",
    )]);
    assert!(!b.parts().is_empty());
    assert_eq!(b.authored_sources().filter(|s| s.part.is_some()).count(), 0);
}

#[test]
fn a_failed_coded_group_never_becomes_a_successful_return_source() {
    let s = snap("invalid-coded-group-return");
    assert!(s.run().has_errors());
    balance(&s, "checking", 10000, "USD");
    assert!(s.run().postings.is_empty());
    assert!(s.run().payments.is_empty());
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::UnknownName)
    );
}
#[test]
fn an_observation_on_an_independent_endpoint_can_solve_beside_a_target() {
    let s = snap("dynamic-other-end-observation");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    balance(&s, "checking", 9988, "USD");
    balance(&s, "reserve", 7, "USD");
    balance(&s, "savings", 5, "USD");
}
#[test]
fn a_proven_zero_remains_a_controlled_source_after_materialization() {
    let s = snap("zero-coded-part-return");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    balance(&s, "checking", 9995, "USD");
    assert_eq!(s.run().payments.len(), 1);
    assert_eq!(
        s.run().payments[0].event().quantity.unwrap().value,
        Money::ZERO
    );
}

#[test]
fn observed_holes_are_not_accepted_as_openings_statements_or_template_inputs() {
    for source in [
        "base USD\naccount checking\nopening 2026-01-01\n  checking ? USD\n",
        "base USD\naccount checking\n2026-01-01 checking = ? USD\n",
        "base USD\naccount checking\nentity vendor\n2026-01-01 checking -> vendor 12 USD\n  + ? USD\n",
        "base USD\naccount checking\nentity vendor\ncontract recurring with vendor\n  12 USD monthly on 1 from checking\n  + ? USD\n",
    ] {
        let s = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        assert!(s.run().has_errors(), "{source}");
        assert!(s.run().postings.is_empty(), "{source}");
    }
}

#[test]
fn an_observation_in_a_different_exchange_side_cannot_invent_an_arrival() {
    let s = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "base USD\naccount checking\naccount euros\n2026-01-01 EUR = 1 USD\nopening 2026-01-01\n  checking 100 USD\n  checking 100 EUR\n2026-01-05 checking -> 12 USD\n  -> euros ? EUR\n2026-01-06 checking = 88 EUR\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    assert!(s.run().has_errors());
    balance(&s, "euros", 0, "EUR");
    balance(&s, "checking", 100, "EUR");
}
