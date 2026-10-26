use axiom_kernel::*;
fn snapshot(source: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", source)], at.parse().unwrap())
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn reference<'a>(s: &'a Snapshot, source: &str, needle: &str) -> &'a Reference {
    let at = source.find(needle).unwrap() + needle.len() - 2;
    s.book().reference_at(0, at as u32).unwrap()
}
#[test]
fn known_kind_conflicts_are_uncertain_but_unknown_kind_local_aliases_stay_useful() {
    let source = "use std\nbase USD\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction in\n  law inspect\n    on in\n    let bank = 1 USD\n    let chosen = self.kind\n    count total(self.direction, year, bank) as observed\n    count total(self.direction, year, chosen) as alias\nentity client\n2026-01-05 checking <- client 1 USD\n";
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    let ambiguous = reference(&s, source, "year, bank");
    assert!(matches!(ambiguous.target, ReferenceTarget::LateBound(_)));
    assert!(ambiguous.binding().is_none());
    assert!(matches!(
        reference(&s, source, "year, chosen").binding(),
        Some(Binding::Local(_))
    ));
    let declaration = source.find("let bank").unwrap() + 4;
    assert!(
        s.prepare_rename(Location {
            file: 0,
            span: Span::new(declaration, declaration)
        })
        .is_err()
    );
}
#[test]
fn uncertain_kind_branches_do_not_seed_false_amount_facts() {
    let source = "use std\nbase USD\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction out\n  law inspect\n    on out\n    let choose = 1 == 1\n    let bank = 1 USD\n    count peak(total(self.direction, month, if choose then bank else cash), month) as observed\nentity vendor\nopening 2026-01-01\n  checking 10 USD\n2026-01-05 checking -> vendor 1 USD\n2026-01-06 checking -> vendor 2 USD\n";
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    assert!(matches!(
        reference(&s, source, "then bank").target,
        ReferenceTarget::LateBound(_)
    ));
}
#[test]
fn date_varying_selector_retains_bank_alias_captures_ignored_in_the_first_month() {
    let source = "use std\nbase USD\npurpose meals : spending\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction out\n  law inspect\n    on out\n    let bank = cash\n    let ready = 1 == 1\n    count peak(if ready then total(if date < date(2026,2,1) then self.direction else #meals, month, if 1 == 1 then bank else bank) else empty, year) as observed\nentity vendor\nopening 2026-01-01\n  checking 10 USD\n2026-01-05 checking -> vendor 1 USD #meals\n2026-02-05 checking -> vendor 2 USD #meals\n";
    clean(&snapshot(source, "2026-02-28"));
}
#[test]
fn recognition_words_without_known_kinds_still_capture_physical_kind_aliases() {
    let source = "use std\nbase USD\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction out\n  law inspect\n    on out\n    let accrual = self.kind\n    let ready = 1 == 1\n    count peak(if ready then total(self.direction, month, accrual) else empty, month) as observed\nentity vendor\nopening 2026-01-01\n  checking 10 USD\n2026-01-05 checking -> vendor 1 USD\n2026-01-06 checking -> vendor 2 USD\n";
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    assert!(matches!(
        reference(&s, source, "month, accrual").target,
        ReferenceTarget::LateBound(_)
    ));
}

fn input_source(first: &str, condition: &str, extra: &str) -> String {
    format!(
        "use std\nbase USD\npurpose receipts : income\npurpose auditfee : spending\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction in\nentity vendor\nentity employer\nopening 2026-01-01\n  checking 1000 USD\n2026-01-01 checking <- employer 10 USD #receipts\ncontract auditplan with vendor\n  100 USD monthly on 2 from checking\n  input bank USD\n  + (total({first}, month, if {condition} then bank else cash{extra})) #auditfee\n  from 2026-01-02\n2026-01-02 auditplan\n"
    )
}
#[test]
fn conditional_inputs_keep_runtime_candidates_without_claiming_a_definite_input_use() {
    for (first, condition, extra, omitted) in [
        ("checking.direction", "1 == 1", "", 0),
        ("#receipts", "1 == 2", "", 0),
        ("#receipts", "1 == 1", "", 1),
        ("#receipts", "1 == 1", ", (1 / 0)", 1),
    ] {
        let mut source = input_source(first, condition, extra);
        if first == "#receipts" {
            // Keep this runtime missing-input witness shape-deferred. The typed
            // unlike branches have a separate static rejection control below.
            source = source.replace("input bank USD", "input bank");
        }
        let s = snapshot(&source, "2026-01-31");
        clean(&s);
        assert_eq!(
            s.run().omitted_inputs.len(),
            omitted,
            "{first} {condition} {extra}"
        );
        let usage = reference(&s, &source, "then bank");
        let dynamic = first == "checking.direction";
        assert_eq!(
            matches!(usage.target, ReferenceTarget::LateBound(_)),
            dynamic
        );
        assert_eq!(matches!(usage.binding(), Some(Binding::Input(_))), !dynamic);
        let decl = source.find("input bank").unwrap() + 6;
        let renamed = s.rename(
            Location {
                file: 0,
                span: Span::new(decl, decl),
            },
            "policy-amount",
        );
        assert_eq!(renamed.is_err(), dynamic, "{renamed:?}");
    }
}

#[test]
fn a_literal_policy_word_keeps_an_input_candidate_for_unknown_kind_fallback() {
    for (first, omitted) in [("checking.direction", 1), ("#receipts", 0)] {
        let source = input_source(first, "1 == 1", "")
            .replace("input bank USD", "input accrual USD")
            .replace("if 1 == 1 then bank else cash", "accrual");
        let s = snapshot(&source, "2026-01-31");
        clean(&s);
        assert_eq!(s.run().omitted_inputs.len(), omitted);
        let target = reference(&s, &source, "month, accrual").target;
        assert_eq!(
            matches!(target, ReferenceTarget::LateBound(_)),
            first == "checking.direction"
        );
        assert_eq!(
            matches!(target, ReferenceTarget::Literal),
            first == "#receipts"
        );
    }
}

#[test]
fn a_policy_word_inside_a_conditional_keeps_expression_input_semantics() {
    for (first, bare, omitted) in [
        ("#receipts", false, 1),
        ("#receipts", true, 0),
        ("checking.direction", false, 0),
    ] {
        let mut source =
            input_source(first, "1 == 2", "").replace("input bank USD", "input cash USD");
        if bare {
            source = source.replace("if 1 == 2 then bank else cash", "cash");
        } else if first == "#receipts" {
            source = source.replace("input cash USD", "input cash");
        }
        let s = snapshot(&source, "2026-01-31");
        clean(&s);
        assert_eq!(s.run().omitted_inputs.len(), omitted, "{first} bare={bare}");
    }
}

#[test]
fn an_unknown_kind_expression_input_keeps_its_provable_input_binding() {
    let source = input_source("#receipts", "1 == 2", "")
        .replace("input bank USD", "input water USD")
        .replace("then bank else cash", "then water else water");
    let s = snapshot(&source, "2026-01-31");
    clean(&s);
    assert!(matches!(
        reference(&s, &source, "then water").binding(),
        Some(Binding::Input(_))
    ));
    let decl = source.find("input water").unwrap() + 6;
    assert!(
        s.rename(
            Location {
                file: 0,
                span: Span::new(decl, decl)
            },
            "meter"
        )
        .is_ok()
    );
}

#[test]
fn ambiguous_property_policy_dependencies_keep_computed_budget_reads_honest() {
    use axiom_kernel::query::{Cell, Query, View};
    let source = "use std\nbase USD\nentity me : person\n  has accrual kind\n  accrual bank\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction in\nentity employer\nentity vendor\npurpose receipts : income\npurpose meals : spending\n  budget (total(checking.direction, month, accrual, cash)) monthly\nopening 2026-01-01\n  checking 100 USD\n2026-01-30 checking <- employer 20 USD #receipts for 2026-01-30..2026-02-02\n2026-01-31 checking -> vendor 1 USD #meals\n2026-02-01 me now accrual cash\n";
    for (day, expected) in [("2026-01-31", [1, 20, 19]), ("2026-02-28", [0, 0, 0])] {
        let s = snapshot(source, day);
        clean(&s);
        let table = s.query(&Query {
            view: View::Budget,
            ..Query::default()
        });
        assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
        let values: Vec<_> = table
            .row(0)
            .unwrap_or(&[])
            .iter()
            .filter_map(|c| {
                if let Cell::Amount { value, .. } = c {
                    Some(*value)
                } else {
                    None
                }
            })
            .collect();
        if expected != [0, 0, 0] || !values.is_empty() {
            assert_eq!(values, expected.map(Money::from));
        }
        assert_eq!(
            serde_json::to_value(&table).unwrap(),
            serde_json::to_value(s.query(&Query {
                view: View::Budget,
                ..Query::default()
            }))
            .unwrap()
        );
    }
}
#[test]
fn future_checks_keep_a_possible_local_policy_after_the_selector_changes() {
    let source = "use std\nbase USD\npurpose meals : spending\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction out\n  law inspect\n    on out\n    let bank = cash\n    warn total(if date < date(2026,2,1) then self.direction else #meals, month, bank) <= 100 USD\nentity vendor\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> vendor 1 USD #meals for 2026-02\n";
    clean(&snapshot(source, "2026-03-31"));
}

#[test]
fn a_known_purpose_policy_does_not_poison_an_unrelated_local_rename() {
    let source = "use std\npurpose meals : spending\naccount checking : bank\n  law inspect\n    on in\n    let cash = 1 USD\n    count cash as ordinary\n    count total(#meals, month, cash) as observed\nentity client\n2026-01-01 checking <- client 10 USD\n";
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    assert!(matches!(
        reference(&s, source, "month, cash").target,
        ReferenceTarget::Literal
    ));
    let decl = source.find("let cash").unwrap() + 4;
    let edits = s
        .rename(
            Location {
                file: 0,
                span: Span::new(decl, decl),
            },
            "ordinary-cash",
        )
        .unwrap();
    assert_eq!(edits.len(), 2);
    assert!(
        edits
            .iter()
            .all(|edit| &source[edit.edit.span.range()] == "cash")
    );
    assert!(
        edits
            .iter()
            .all(|edit| edit.edit.span.start < source.find("total(").unwrap() as u32)
    );
}

#[test]
fn a_known_purpose_exposes_definite_incompatible_input_branch_shapes() {
    for source in [
        input_source("#receipts", "1 == 1", ""),
        input_source("#receipts", "1 == 2", "").replace("input bank USD", "input cash USD"),
    ] {
        let s = snapshot(&source, "2026-01-31");
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.code == Code::WrongKind
                    && d.message
                        .contains("if branches must have compatible types and units")),
            "{:?}",
            s.book().diagnostics()
        );
    }
}
