use axiom_kernel::{provenance::SourceTemplate, *};
const PRELUDE: &str = "use std\nbase USD\naccount checking : bank\nentity dentist\npurpose audit-medical : spending\n";
fn book(body: &str) -> Book {
    compile(vec![Source::new("book.ax", format!("{PRELUDE}{body}"))])
}
fn clean(book: &Book) {
    assert!(
        book.diagnostics()
            .iter()
            .all(|d| d.severity != Severity::Error),
        "{:?}",
        book.diagnostics()
    );
}
fn target(book: &Book) -> &Event {
    &book.events()[book.against()[0].target.index()]
}
#[test]
fn transaction_links_follow_day_then_authored_order_not_execution_phase() {
    let b = book(
        "2026-02-01 checking -> dentist 5 USD against ^bill\n2026-01-01 checking -> dentist 5 USD #audit-medical ^bill\n",
    );
    clean(&b);
    assert_eq!(b.against().len(), 1);
    assert_eq!(target(&b).day, "2026-01-01".parse().unwrap());
    assert!(target(&b).location.span.start > b.against()[0].location.span.start);
    for text in [
        "2026-01-01 checking -> dentist 5 USD against ^bill\n2026-02-01 checking -> dentist 5 USD ^bill\n",
        "2026-01-01 checking -> dentist 5 USD against ^bill\n2026-01-01 checking -> dentist 5 USD ^bill\n",
        "2026-01-01 checking -> dentist 5 USD against ^bill ^bill\n",
    ] {
        let b = book(text);
        assert!(b.diagnostics().iter().any(|d| d.code == Code::UnknownName));
        assert!(b.against().is_empty());
    }
}
#[test]
fn one_transaction_deduplicates_header_and_part_aliases_but_distinct_transactions_do_not() {
    let b = book(
        "2026-01-01 checking -> 5 USD ^bill\n  -> dentist 5 USD #audit-medical ^bill\n2026-02-01 checking -> dentist 5 USD against ^bill\n",
    );
    clean(&b);
    assert_eq!(b.against().len(), 1);
    let b = book(
        "2026-01-01 checking -> dentist 5 USD ^bill\n2026-01-02 checking -> dentist 5 USD ^bill\n2026-02-01 checking -> dentist 5 USD against ^bill\n",
    );
    assert!(
        b.diagnostics()
            .iter()
            .any(|d| d.code == Code::AmbiguousName && d.related.len() == 2)
    );
    assert!(b.against().is_empty());
}
#[test]
fn exact_against_reference_is_not_a_new_alias_and_definition_ignores_future_reuse() {
    let b = book(
        "2026-01-01 checking -> dentist 5 USD ^bill\n2026-02-01 checking -> dentist 5 USD against ^bill\n2026-03-01 checking -> dentist 5 USD ^bill\n",
    );
    clean(&b);
    let link = &b.against()[0];
    let reference = b
        .reference_at(link.location.file, link.location.span.start)
        .unwrap();
    assert!(matches!(reference.binding(), Some(Binding::Global(_))));
    let linked = match b.source_template(link.source).unwrap() {
        SourceTemplate::Event(e) => e,
        _ => panic!("header link"),
    };
    assert!(linked.codes.is_empty());
    let Some(editor::Definition::CodeEvents(locations)) = editor::definition(&b, link.location)
    else {
        panic!("resolved code definition")
    };
    assert_eq!(locations, vec![target(&b).location]);
}
#[test]
fn duplicate_clause_and_missing_child_target_remain_errors() {
    for body in [
        "2026-01-01 checking -> dentist 5 USD ^bill\n2026-02-01 checking -> dentist 5 USD against ^bill against ^bill\n",
        "2026-02-01 checking -> 5 USD\n  -> dentist 5 USD against ^missing\n",
    ] {
        assert!(
            book(body)
                .diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error)
        );
    }
}
#[test]
fn code_rename_updates_all_carriers_and_references_and_preserves_resolved_target() {
    let s = Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!(
                "{PRELUDE}2026-01-01 checking -> 5 USD ^bill\n  -> dentist 5 USD ^bill\n2026-02-01 checking -> dentist 5 USD against ^bill\n2026-03-01 checking -> dentist 5 USD ^bill\n"
            ),
        )],
        "2026-04-01".parse().unwrap(),
    );
    clean(s.book());
    let at = s.book().against()[0].location;
    assert_eq!(s.prepare_rename(at).unwrap().placeholder, "^bill");
    let edits = s.rename(at, "invoice").unwrap();
    assert_eq!(edits.len(), 4);
    let edits: Vec<_> = edits.into_iter().map(|e| e.edit).collect();
    let text = axiom_syntax::apply(s.book().sources()[0].text(), &edits).unwrap();
    assert!(!text.contains("^bill"));
    assert_eq!(text.matches("^invoice").count(), 4);
    let next = compile(vec![Source::new("book.ax", text)]);
    clean(&next);
    assert_eq!(target(&next).day, target(s.book()).day);
}

#[test]
fn code_rename_refuses_unselected_alias_collisions_and_unprovable_selectors() {
    for extra in [
        "2026-03-01 checking -> dentist 1 USD ^other\n",
        "account other-account : bank\n  law check-open\n    on in\n    require open(^invoice*) >= 0 USD\n",
        "account other-account : bank\n  law check-open\n    on in\n    require open(if true then ^bill else ^other) >= 0 USD\n",
    ] {
        let source = format!(
            "{PRELUDE}2026-01-01 checking -> dentist 5 USD ^bill\n2026-02-01 checking -> dentist 5 USD against ^bill\n{extra}"
        );
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", source.clone())],
            "2026-02-15".parse().unwrap(),
        );
        let at = snapshot.book().against()[0].location;
        let new_name = if extra.starts_with("2026-") {
            "other"
        } else {
            "receipt"
        };
        assert!(snapshot.rename(at, new_name).is_err());
        assert_eq!(snapshot.book().sources()[0].text(), source);
    }
}

#[test]
fn linked_hsa_borrows_target_classification_only_for_gain_while_preserving_realization() {
    const LINKED: &str = include_str!("fixtures/against/hsa-linked.ax");
    let make = |text: String| {
        Snapshot::new(
            vec![Source::new("book.ax", text)],
            "2026-04-15".parse().unwrap(),
        )
    };
    let linked = make(LINKED.to_owned());
    clean(linked.book());
    let unlinked = make(LINKED.replace(" against ^bill", " !"));
    clean(unlinked.book());
    let day: Day = "2025-11-05".parse().unwrap();
    for snapshot in [&linked, &unlinked] {
        let gain = snapshot
            .run()
            .realizations
            .iter()
            .find(|row| row.day == day)
            .unwrap();
        assert_eq!(gain.basis, Some(Money::ZERO));
        assert_eq!(gain.proceeds, Some(Money::from(620)));
        assert_eq!(gain.gain, Some(Money::from(620)));
        assert_eq!(gain.quantity.value, Money::from(620));
        let withdrawal = snapshot
            .book()
            .events()
            .iter()
            .find(|event| event.day == day)
            .unwrap();
        assert_eq!(gain.cause, withdrawal.anchor);
        assert_eq!(gain.location, withdrawal.location);
        let expense = snapshot
            .book()
            .events()
            .iter()
            .find(|event| event.day == "2025-05-09".parse().unwrap())
            .unwrap();
        assert_ne!(gain.cause, expense.anchor);
        let bill = snapshot.book().names().get("^bill").unwrap();
        assert_eq!(snapshot.book().code_events(bill).count(), 1);
        assert!(
            snapshot
                .run()
                .postings
                .iter()
                .filter(|row| row.day == day)
                .all(|row| row.attribution.purpose == Sym(0))
        );
    }
    let distributions = |snapshot: &Snapshot| {
        snapshot
            .run()
            .effects
            .iter()
            .filter(|effect| {
                effect.kind == ledger::EffectKind::Count
                    && snapshot.book().text(effect.purpose) == "distributions"
            })
            .map(|effect| effect.quantity.value)
            .fold(Money::ZERO, |a, b| a + b)
    };
    assert_eq!(distributions(&unlinked), Money::from(620));
    assert_eq!(distributions(&linked), Money::ZERO);
}

#[test]
fn invalid_link_transactions_leave_neither_financial_prefix_nor_target_carriers() {
    let b = book(
        "2026-01-01 checking -> dentist 5 USD ^bill\n2026-01-02 checking -> dentist 5 USD against ^missing ^blocked\n2026-01-03 checking -> dentist 5 USD against ^blocked\n2026-01-04 checking -> dentist 5 USD against ^bill\n",
    );
    assert_eq!(
        b.diagnostics()
            .iter()
            .filter(|d| d.code == Code::UnknownName)
            .count(),
        2
    );
    assert_eq!(b.events().len(), 2);
    assert_eq!(b.against().len(), 1);
    assert_eq!(target(&b).day, "2026-01-01".parse().unwrap());
    assert_eq!(b.code_events(b.names().get("^blocked").unwrap()).count(), 0);
}

#[test]
fn native_child_link_overrides_header_and_child_only_link_inherits_through_one_source_rule() {
    const LINKED: &str = include_str!("fixtures/against/hsa-linked.ax");
    let withdrawal = "2025-11-05 hsa -> checking 620 USD against ^bill";
    for (replacement, count) in [
        (
            "2025-11-05 hsa -> 620 USD\n  -> checking 620 USD against ^bill",
            0,
        ),
        (
            "2025-11-05 hsa -> 620 USD against ^bill\n  -> checking 310 USD\n  -> checking 310 USD against ^office-bill",
            310,
        ),
    ] {
        let text = LINKED
            .replace(
                "entity dentist : clinic",
                "purpose office : spending\nentity dentist : clinic",
            )
            .replace(
                withdrawal,
                &format!(
                    "2025-06-01 checking -> dentist 1 USD #office ^office-bill\n{replacement}"
                ),
            );
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", text)],
            "2026-04-15".parse().unwrap(),
        );
        clean(snapshot.book());
        let distributions = snapshot
            .run()
            .effects
            .iter()
            .filter(|effect| {
                effect.kind == ledger::EffectKind::Count
                    && snapshot.book().text(effect.purpose) == "distributions"
            })
            .map(|effect| effect.quantity.value)
            .fold(Money::ZERO, |a, b| a + b);
        assert_eq!(distributions, Money::from(count));
    }
}

#[test]
fn rejected_written_keep_releases_its_owned_body_inputs_and_future_monitoring() {
    let header = format!(
        "{PRELUDE}contract fee with dentist\n  input audit USD\n  5 USD monthly on 5 from checking\n  from 2026-01-05\n  until 2026-03-05\nopening 2025-12-31\n  checking 100 USD\n"
    );
    let rejected =
        "2026-01-05 fee against ^missing\n  audit 3 USD\n  -> dentist 5 USD ^rejected-leg\n";
    let surviving = "2026-02-05 fee\n  audit 4 USD\n  -> dentist 5 USD ^valid-leg\n";
    let invalid_source = format!("{header}{rejected}{surviving}");
    let control_source = format!("{header}{surviving}");
    let make = |source: &str, at: &str| {
        Snapshot::new(vec![Source::new("book.ax", source)], at.parse().unwrap())
    };
    let actual = make(&invalid_source, "2026-03-01");
    let control = make(&control_source, "2026-03-01");
    let b = actual.book();
    assert!(b.diagnostics().iter().any(|d| d.code == Code::UnknownName));
    let checking = b.names().get("checking").unwrap();
    assert_eq!(
        actual.run().balance(checking, b.base(), actual.at()),
        Money::from(95)
    );
    assert_eq!(actual.run().kept.len(), 1);
    assert_eq!(
        actual
            .run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Missed)
            .count(),
        control
            .run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Missed)
            .count()
    );
    assert_eq!(b.parts().len(), control.book().parts().len());
    assert!(b.parts().iter().all(|part| part.source_parent.is_some()));
    let keep = b
        .events()
        .iter()
        .find(|event| event.action == Action::Keep)
        .unwrap();
    let written = b.promises().written(keep.anchor).unwrap();
    assert_eq!(
        b.promises().values(Some(written))[0].quantity.value,
        Money::from(4)
    );
    assert!(b.authored_sources().all(|source| {
        !source
            .codes()
            .contains(&b.names().get("^rejected-leg").unwrap())
    }));
    let spec = forecast::Spec {
        until: "2026-03-31".parse().unwrap(),
        paths: 1,
        infer: false,
        ..Default::default()
    };
    let cancelled = std::sync::atomic::AtomicBool::new(false);
    let forecast =
        |source: &str| forecast::forecast(&make(source, "2026-01-02"), &spec, &cancelled);
    assert_eq!(
        serde_json::to_value(forecast(&invalid_source).bands).unwrap(),
        serde_json::to_value(forecast(&control_source).bands).unwrap()
    );
}

#[test]
fn late_child_link_error_cannot_publish_an_against_carrier_or_create_ambiguity() {
    let invalid = "2026-01-02 checking -> 5 USD ^bill\n  -> dentist 5 USD via checking\n";
    let following = "2026-02-01 checking -> dentist 2 USD against ^bill ^following\n";
    let day: Day = "2026-03-01".parse().unwrap();
    for (prior, expected) in [
        ("", -5),
        ("2026-01-01 checking -> dentist 1 USD ^bill\n", -8),
    ] {
        let b = book(&format!("{prior}{invalid}{following}"));
        let wrong = b
            .diagnostics()
            .iter()
            .find(|d| d.code == Code::WrongKind)
            .unwrap();
        assert_eq!(wrong.message, "via must name one declared entity");
        assert!(b.sources()[0].text()[wrong.location.span.range()].contains("via checking"));
        assert!(
            !b.diagnostics()
                .iter()
                .any(|d| d.code == Code::AmbiguousName)
        );
        let control = if prior.is_empty() {
            assert!(b.diagnostics().iter().any(|d| d.code == Code::UnknownName));
            assert!(b.against().is_empty());
            assert_eq!(
                b.code_events(b.names().get("^following").unwrap()).count(),
                0
            );
            book(invalid)
        } else {
            assert!(!b.diagnostics().iter().any(|d| d.code == Code::UnknownName));
            assert_eq!(b.against().len(), 1);
            assert_eq!(target(&b).day, "2026-01-01".parse().unwrap());
            assert_eq!(
                b.code_events(b.names().get("^following").unwrap()).count(),
                1
            );
            book(&format!(
                "{prior}{invalid}{}",
                following.replace("against ^bill ", "")
            ))
        };
        // The pre-existing invalid row keeps native prefix behavior. Only the
        // unresolved linked transaction is rejected, including its own alias.
        assert_eq!(b.events().len(), control.events().len());
        let run = evaluate(&b, day);
        let unchanged = evaluate(&control, day);
        let checking = b.names().get("checking").unwrap();
        assert_eq!(run.balance(checking, b.base(), day), Money::from(expected));
        assert_eq!(
            run.balance(checking, b.base(), day),
            unchanged.balance(
                control.names().get("checking").unwrap(),
                control.base(),
                day
            )
        );
        let gains = |run: &Run| {
            run.realizations
                .iter()
                .map(|row| {
                    (
                        row.day,
                        row.quantity.value,
                        row.basis,
                        row.proceeds,
                        row.gain,
                    )
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(gains(&run), gains(&unchanged));
    }
}

#[test]
fn unresolved_against_definitions_never_fall_through_to_future_or_ambiguous_carriers() {
    for body in [
        "2026-01-01 checking -> dentist 5 USD against ^bill\n2026-02-01 checking -> dentist 5 USD ^bill\n",
        "2026-01-01 checking -> dentist 5 USD against ^bill\n2026-01-01 checking -> dentist 5 USD ^bill\n",
        "2026-01-01 checking -> dentist 5 USD ^bill\n2026-01-02 checking -> dentist 5 USD ^bill\n2026-02-01 checking -> dentist 5 USD against ^bill\n",
    ] {
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", format!("{PRELUDE}{body}"))],
            "2026-03-01".parse().unwrap(),
        );
        let b = snapshot.book();
        let start = (b.sources()[0].text().find("against ^bill").unwrap() + 8) as u32;
        let at = Location {
            file: 0,
            span: Span { start, end: start },
        };
        let reference = b.reference_at(0, start).unwrap();
        assert!(matches!(reference.target, ReferenceTarget::Unresolved(_)));
        assert_eq!(
            &b.sources()[0].text()[reference.location.span.range()],
            "^bill"
        );
        assert!(reference.binding().is_none());
        assert!(editor::definition(b, at).is_none());
        assert!(snapshot.prepare_rename(at).is_err());
        assert!(
            b.diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error && d.location == reference.location)
        );
    }
}

#[test]
fn discarded_owner_does_not_leave_a_successful_clause_as_a_broad_code_definition() {
    let body = "2026-01-01 checking -> dentist 5 USD ^bill\n2026-02-01 checking -> 5 USD against ^bill\n  -> dentist 5 USD via checking\n2026-03-01 checking -> dentist 5 USD ^bill\n";
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", format!("{PRELUDE}{body}"))],
        "2026-04-01".parse().unwrap(),
    );
    let b = snapshot.book();
    assert!(b.diagnostics().iter().any(|d| d.code == Code::WrongKind));
    assert!(b.against().is_empty());
    let start = (b.sources()[0].text().find("against ^bill").unwrap() + 8) as u32;
    let at = Location {
        file: 0,
        span: Span { start, end: start },
    };
    assert!(
        editor::definition(b, at).is_none(),
        "{:?}",
        editor::definition(b, at)
    );
    assert!(matches!(
        b.reference_at(0, start).unwrap().target,
        ReferenceTarget::Unresolved(_)
    ));
    assert!(snapshot.prepare_rename(at).is_err());
    let valid = snapshot.preview(
        "book.ax",
        &format!("{PRELUDE}{}", body.replace(" via checking", "")),
    );
    clean(valid.book());
    let Some(editor::Definition::CodeEvents(locations)) = editor::definition(valid.book(), at)
    else {
        panic!("valid owner retains its exact earlier definition")
    };
    assert_eq!(locations, vec![target(valid.book()).location]);
    assert_eq!(target(valid.book()).day, "2026-01-01".parse().unwrap());
    let duplicate = body.replace(
        "checking -> 5 USD against ^bill\n  -> dentist 5 USD via checking",
        "checking -> dentist 5 USD against ^bill against ^bill",
    );
    let unpublished = Snapshot::new(
        vec![Source::new("book.ax", format!("{PRELUDE}{duplicate}"))],
        "2026-04-01".parse().unwrap(),
    );
    assert!(
        unpublished
            .book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::Duplicate)
    );
    let start = (unpublished.book().sources()[0]
        .text()
        .find("against ^bill")
        .unwrap()
        + 8) as u32;
    let at = Location {
        file: 0,
        span: Span { start, end: start },
    };
    assert!(matches!(
        unpublished.book().reference_at(0, start).unwrap().target,
        ReferenceTarget::Unresolved(_)
    ));
    assert!(editor::definition(unpublished.book(), at).is_none());
    assert!(unpublished.prepare_rename(at).is_err());
}

#[test]
fn code_rename_protects_only_canonical_observation_ids_in_both_directions() {
    const GENERATED: &str = "^bank/000000000000000000000001";
    for code in [GENERATED, "^bank/human", "^bill"] {
        let source = format!("{PRELUDE}2026-01-01 checking -> dentist 5 USD {code}\n");
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-02-01".parse().unwrap(),
        );
        clean(snapshot.book());
        let start = snapshot.book().sources()[0].text().find(code).unwrap() as u32;
        let at = Location {
            file: 0,
            span: Span { start, end: start },
        };
        if code == GENERATED {
            assert_eq!(
                snapshot.prepare_rename(at).unwrap_err().to_string(),
                "generated observation identities cannot be renamed"
            );
        } else {
            assert!(snapshot.prepare_rename(at).is_ok());
            assert!(!snapshot.rename(at, "invoice").unwrap().is_empty());
            if code == "^bill" {
                assert!(!snapshot.rename(at, "^bank/human").unwrap().is_empty());
            }
            for requested in [GENERATED, &GENERATED[1..]] {
                assert_eq!(
                    snapshot.rename(at, requested).unwrap_err().to_string(),
                    "generated observation identities cannot be renamed"
                );
            }
        }
    }
}

#[test]
fn unanchored_template_links_cannot_borrow_a_written_keeps_calendar_day() {
    let body = "2026-01-01 checking -> dentist 5 USD ^bill #audit-medical\ncontract fee with dentist\n  5 USD monthly on 2 from checking\n  -> dentist 5 USD against ^bill\n  from 2026-02-02\n  until 2026-02-02\n";
    for keep in ["", "2026-02-02 fee\n"] {
        let b = book(&format!("{body}{keep}"));
        assert!(b.diagnostics().iter().any(|d| d.code == Code::Unsupported));
        assert!(b.against().is_empty());
        let start = (b.sources()[0].text().find("against ^bill").unwrap() + 8) as u32;
        let at = Location {
            file: 0,
            span: Span { start, end: start },
        };
        assert!(matches!(
            b.reference_at(0, start).unwrap().target,
            ReferenceTarget::Unresolved(_)
        ));
        assert!(editor::definition(&b, at).is_none());
    }
}

#[test]
fn code_rename_refuses_dynamic_enumeration_spelling_collisions() {
    for (marker, before) in [("^bill", 1), ("^invoice", 0)] {
        let source = format!(
            "use std\nbase USD\nentity dentist\nkind marked-bank : bank\n  has marker one of {marker} | ^other\naccount checking : marked-bank\n  marker {marker}\n  law inspect\n    on out\n    count (if self.marker == ^bill then amount else 0 USD) as observed\nopening 2026-01-01\n  checking 10 USD\n2026-01-02 checking -> dentist 1 USD ^bill\n"
        );
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", source.clone())],
            "2026-02-01".parse().unwrap(),
        );
        clean(snapshot.book());
        let observed = |snapshot: &Snapshot| {
            snapshot
                .run()
                .effects
                .iter()
                .filter(|effect| snapshot.book().text(effect.purpose) == "observed")
                .map(|effect| effect.quantity.value)
                .fold(Money::ZERO, |a, b| a + b)
        };
        assert_eq!(observed(&snapshot), Money::from(before));
        let start = source.rfind("^bill").unwrap() as u32;
        let at = Location {
            file: 0,
            span: Span { start, end: start },
        };
        for requested in ["invoice", "^invoice"] {
            if let Ok(edits) = snapshot.rename(at, requested) {
                let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
                let changed = axiom_syntax::apply(&source, &edits).unwrap();
                let next = Snapshot::new(vec![Source::new("book.ax", changed)], snapshot.at());
                panic!(
                    "code rename changed enumeration comparison: before={}, after={}",
                    observed(&snapshot),
                    observed(&next)
                );
            }
        }
    }
}
