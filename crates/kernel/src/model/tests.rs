//! Internal construction fixtures; public embedders recompile sources or use owned programs.
use crate::{
    provenance::{SourceTemplate, TemplateHeader},
    temporal::{Layer, Temporal},
    *,
};
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn snapshot(text: &str, at: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new("main.ax", format!("use std\nbase USD\n{text}"))],
        day(at),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}
#[test]
fn inherited_temporal_terms_and_local_precedence_share_schedule_boundaries() {
    let mut book = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking : bank\ncontract rent with landlord\n  100 USD monthly on 1 from checking\n  from 2026-01-01\n",
        )],
        day("2026-03-31"),
    )
    .book()
    .clone();
    let name = book.promises[0].name;
    let parent = book.definitions[&name].kind;
    let key = book.names.get("active").unwrap();
    let layer = |from, until, value| Layer {
        from: day(from),
        until: day(until),
        value: Term::Value(expr::Value::Bool(value)),
        location: Location::default(),
        anchor: Anchor::default(),
    };
    book.terms.insert(
        (parent, key),
        Temporal::compile(vec![layer("2026-02-01", "2026-02-28", false)]).unwrap(),
    );
    let schedule = |book: &Book| {
        book.scheduled_days(
            book.promises.regular(&book.promises[0]).unwrap().1,
            day("2026-01-01"),
            day("2026-03-31"),
        )
        .collect::<Vec<_>>()
    };
    assert_eq!(schedule(&book), [day("2026-01-01"), day("2026-03-01")]);
    book.terms.insert(
        (name, key),
        Temporal::compile(vec![layer("2026-02-01", "2026-02-01", true)]).unwrap(),
    );
    assert_eq!(
        schedule(&book),
        [day("2026-01-01"), day("2026-02-01"), day("2026-03-01")]
    );
    assert!(!book.active_at(name, day("2026-02-02")));
    let mut ids: crate::compile::ExpressionIds = Default::default();
    let active =
        crate::compile::intern_expression(&mut book, &mut ids, "true", &axiom_syntax::Never);
    book.push_property(
        name,
        key,
        Property {
            value: active,
            location: Location::default(),
        },
    );
    book.normalize_properties();
    assert!(book.active_at(name, day("2026-02-02")));
    // The child's static value hides the parent's February boundaries entirely.
    let segments: Vec<_> = book
        .property_segments(name, "active", day("2026-02-02"), Day::MAX)
        .collect();
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].1, Day::MAX);
}

#[test]
fn projected_parts_share_only_their_own_occurrence_group() {
    let snapshot = snapshot(
        "entity client\npurpose work : income\n2026-01-02 client owes me ^invoice\n  100 USD #work ^first\n  50 USD #work ^second\n",
        "2026-01-03",
    );
    let book = snapshot.book();
    let mut projected = Vec::new();
    let header = book
        .events
        .iter()
        .find(|event| matches!(event.action, Action::ClaimItems(_)))
        .unwrap();
    let Action::ClaimItems(flow) = header.action else {
        unreachable!()
    };
    let parts = book.flows[flow as usize].parts.clone();
    for day in ["2026-02-02", "2026-03-02"] {
        for (offset, part) in book.parts[parts.clone()].iter().enumerate() {
            let site = book.part_source(parts.start + offset).unwrap();
            let crate::flow::Amount::Exact(quantity) = part.amount else {
                unreachable!()
            };
            let mut event = crate::flow::Bound {
                site: Some(site),
                part: Some(part),
                quantity,
                received: None,
                from: header.from,
                to: header.to,
            }
            .event(header, book);
            event.action = Action::Claim;
            event.day = day.parse().unwrap();
            let template = book.source_template(site).unwrap();
            event.source = template.projected_source().unwrap();
            projected.push(event);
        }
    }
    let run =
        crate::ledger::evaluate_events(book, "2026-03-03".parse().unwrap(), &projected, false);
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.claims.len(), 6);
    // Resolve every result independently through the intact canonical graph.
    // Group equality alone could also pass with two equally dangling paths.
    for (i, claim) in run.claims.iter().enumerate() {
        let Some(SourceTemplate::Part {
            header: TemplateHeader::Event(template_header),
            part,
            ..
        }) = run.source_template(book, claim.source.provenance)
        else {
            panic!("each occurrence must retain its exact authored part and header")
        };
        assert!(std::ptr::eq(template_header, header));
        let crate::flow::Amount::Exact(authored) = part.amount else {
            unreachable!()
        };
        assert_eq!(claim.source.amount, authored);
        assert_eq!(
            claim.source.made,
            day(["2026-01-02", "2026-02-02", "2026-03-02"][i / 2])
        );
    }
    let groups: Vec<_> = run
        .claims
        .iter()
        .map(|claim| run.source_group(book, claim.source.provenance))
        .collect();
    assert_eq!(groups[0], groups[1]);
    assert_eq!(groups[2], groups[3]);
    assert_eq!(groups[4], groups[5]);
    assert_ne!(groups[0], groups[2]);
    assert_ne!(groups[2], groups[4]);
    assert_ne!(run.claims[0].source.anchor, run.claims[2].source.anchor);
    assert_ne!(run.claims[2].source.anchor, run.claims[4].source.anchor);
}

#[test]
fn an_invalid_early_return_retains_no_provisional_copy_of_the_future_source() {
    const BASE: &str = "account checking : bank\nentity client\nentity vendor\nopening 2026-01-01\n  checking 100 USD\n";
    let mut compiled = compile(vec![Source::new(
        "book.ax",
        format!(
            "{BASE}2026-01-05 checking <- client 12 USD ^payment\n2026-01-02 ^payment returned\n2026-01-06 ^payment returned\n"
        ),
    )]);
    let control = compiled
        .events
        .iter_mut()
        .find(|e| e.action == Action::Returned)
        .unwrap();
    control.quantity = Some(Quantity::new(Money::from(-1), compiled.base));
    let at = "2026-01-31".parse().unwrap();
    let run = evaluate(&compiled, at);
    assert_eq!(
        run.balance(compiled.names.get("checking").unwrap(), compiled.base, at),
        Money::from(100)
    );
    assert_eq!(run.payments.len(), 1);
    assert_eq!(run.diagnostics.len(), 1);
    assert_eq!(run.diagnostics[0].code, Code::InvalidAmount);
    assert_eq!(
        run.payments[0].state(),
        crate::ledger::PaymentState::Returned
    );
}

#[test]
fn invalid_core_return_quantities_cannot_commit_source_suppression() {
    const BASE: &str = "use std\nbase USD\nentity client\nentity vendor\naccount checking\nopening 2026-01-01\n  checking 1000 USD\n";
    for wrong_unit in [false, true] {
        let mut book = compile(vec![Source::new(
            "test.ax",
            format!(
                "{BASE}commodity ABC : security\n2026-01-05 checking <- client 100 USD ^payment\n2026-01-02 ^payment returned\n"
            ),
        )]);
        let unit = if wrong_unit {
            book.names.get("ABC").unwrap()
        } else {
            book.base
        };
        let control = book
            .events
            .iter_mut()
            .find(|e| e.action == crate::Action::Returned)
            .unwrap();
        control.quantity = Some(crate::Quantity::new(Money::from(-10), unit));
        let at = "2026-01-31".parse().unwrap();
        let run = evaluate(&book, at);
        assert_eq!(
            run.balance(book.names.get("checking").unwrap(), book.base, at),
            Money::from(1100)
        );
        assert!(run.diagnostics.iter().any(|d| d.code
            == if wrong_unit {
                Code::UnitMismatch
            } else {
                Code::InvalidAmount
            }));
        assert!(run.payments.iter().all(|p| !p.voided()));
    }
}

fn plain_snapshot(source: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", source)], day("2026-12-31"))
}
#[test]
fn interning_alone_never_introduces_an_expression_or_property_binding() {
    for condition in ["water == water", "owner.saved == owner.saved"] {
        let mut book = compile(vec![Source::new(
            "book.ax",
            format!(
                "base USD\nentity donor-party\nentity me\n  saved water\naccount checking\n  law inspect\n    on in\n    require {condition}\n2026-01-02 donor-party -> checking 1 USD\n"
            ),
        )]);
        book.names.intern("water");
        let run = evaluate(&book, "2026-12-31".parse().unwrap());
        assert!(
            run.diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("unknown value `water`")),
            "{:?}",
            run.diagnostics
        );
    }
    let s = plain_snapshot(
        "base USD\nentity donor-party\nentity me\n  saved water\naccount checking\n  law inspect\n    on in\n    let water = 1 USD\n    count owner.saved as observed\n2026-01-02 donor-party -> checking 1 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(
        s.run()
            .counted(s.book().names.get("observed").unwrap(), 2026),
        Some(Money::ONE)
    );
}

#[test]
fn primary_steps_follow_dependency_order_and_keep_the_original_source_ids() {
    let source = "base USD\naccount checking : bank\n2026-01-01 checking <- client 10 USD\nlaw last\n  on in\n  count tally(b) + 1 USD as c\nlaw vacant\n  on in\nlaw middle\n  on in\n  count tally(a) * 2 as b\nlaw first\n  on in\n  count amount as a\n";
    let book = compile(vec![Source::new("steps.ax", source)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    assert_eq!(
        book.rules
            .iter()
            .map(|r| book.text(r.name))
            .collect::<Vec<_>>(),
        ["vacant", "first", "middle", "last"]
    );
    assert!(book.rules[0].step_id(0).is_none());
    assert_eq!(book.steps.len(), 3);
    for (offset, name) in ["a", "b", "c"].into_iter().enumerate() {
        let id = book.rules[offset + 1].step_id(0).unwrap();
        assert_eq!(id.index(), offset);
        let (rule, step) = book.step(id).unwrap();
        assert!(std::ptr::eq(rule, &book.rules[offset + 1]));
        assert!(std::ptr::eq(step, &book.steps[offset]));
        let site = book.step_source(id).unwrap();
        assert_eq!(site.index(), offset + 1); // One original event precedes all instructions.
        let Some(SourceTemplate::RuleStep {
            rule: header,
            step: leaf,
        }) = book.source_template(site)
        else {
            panic!("canonical instruction template")
        };
        assert!(std::ptr::eq(header, rule));
        assert!(std::ptr::eq(leaf, step));
        assert_eq!(
            source[step.location.span.range()].split_whitespace().last(),
            Some(name)
        );
    }
    let run = evaluate(&book, day("2026-01-02"));
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    for (name, amount) in [("a", 10), ("b", 20), ("c", 21)] {
        assert_eq!(
            run.counted(book.names.get(name).unwrap(), 2026),
            Some(Money::from(amount))
        );
    }
}
#[test]
fn rejected_rule_suffixes_do_not_become_canonical_instructions() {
    for rejected in [
        "  count 99 USD as rejected\n  on invalid\n",
        "  count 99 USD as rejected\n  derive -> checking 1 USD\n",
        "  on in\n  when purpose is nonexistent\n  count 99 USD as rejected\n",
    ] {
        let source = format!(
            "base USD\naccount checking : bank\nlaw rejected\n{rejected}law accepted\n  on in\n  count 1 USD as accepted\n"
        );
        let book = compile(vec![Source::new("reject.ax", source.clone())]);
        assert!(!book.diagnostics.is_empty());
        assert_eq!(book.rules.len(), 1);
        assert_eq!(book.steps.len(), 1);
        assert_eq!(book.rules[0].step_id(0).unwrap().index(), 0);
        assert!(source[book.steps[0].location.span.range()].contains("as accepted"));
    }
}
