use axiom_kernel::*;
macro_rules! source {
    ($name:literal) => {
        include_str!(concat!("fixtures/contracts/", $name, ".ax"))
    };
}
fn snapshot(text: &str, today: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", text)], today.parse().unwrap())
}
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn cash(s: &Snapshot) -> Money {
    s.run().balance(
        s.book().names().get("checking").unwrap(),
        s.book().base(),
        s.at(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:#?}", s.run().diagnostics);
}
#[test]
fn scoped_inputs_shadow_context_and_boolean_names_with_one_typed_binding() {
    for text in [
        source!("input-bound"),
        source!("shadow-amount"),
        source!("shadow-self"),
        source!("shadow-false"),
        source!("shadow-true"),
        source!("input-unit-access"),
        source!("input-written-item"),
    ] {
        let s = snapshot(text, "2026-01-31");
        clean(&s);
        assert_eq!(cash(&s), money("99881.40"));
        assert!(s.run().omitted_inputs.is_empty());
        assert_eq!(s.run().kept.len(), 1);
    }
}
#[test]
fn a_missing_item_keeps_known_money_and_reports_the_actual_missing_input() {
    let s = snapshot(source!("input-missing"), "2026-01-31");
    clean(&s);
    assert_eq!(cash(&s), money("99900"));
    assert_eq!(s.run().omitted_inputs.len(), 1);
    assert_eq!(
        s.book()
            .text(s.book().input(s.run().omitted_inputs[0].input).name),
        "water"
    );
    assert_eq!(s.run().kept.len(), 1);
}
#[test]
fn missing_header_input_omits_the_group_even_when_a_header_override_is_written() {
    for text in [
        source!("input-header-missing"),
        source!("input-header-override"),
    ] {
        let s = snapshot(text, "2026-01-31");
        clean(&s);
        assert_eq!(cash(&s), money("100000"));
        assert!(s.run().postings.is_empty());
        assert_eq!(s.run().kept.len(), 1);
        assert_eq!(s.run().omitted_inputs.len(), 1);
    }
    let s = snapshot(source!("input-header"), "2026-01-31");
    clean(&s);
    assert_eq!(cash(&s), money("99845"));
}
#[test]
fn rejected_bindings_cannot_post_a_partial_occurrence() {
    for text in [
        source!("input-duplicate-value"),
        source!("input-wrong-unit"),
        source!("input-declared-unit"),
        source!("shadow-empty"),
        source!("shadow-commodity"),
    ] {
        let s = snapshot(text, "2026-01-31");
        assert!(s.run().has_errors());
        assert_eq!(cash(&s), money("100000"));
        assert!(s.run().kept.is_empty());
        assert!(s.run().postings.is_empty());
    }
}
#[test]
fn regular_and_standing_schedules_have_distinct_occurrence_identity() {
    let s = snapshot(source!("regular-and-standing"), "2026-01-31");
    clean(&s);
    assert_eq!(cash(&s), money("99850"));
    let kept: Vec<_> = s
        .run()
        .kept
        .iter()
        .map(|k| (s.book().stream(k.stream).kind, k.due.to_string()))
        .collect();
    assert_eq!(
        kept,
        [
            (StreamKind::Regular, "2026-01-01".into()),
            (
                StreamKind::Standing(s.book().names().get("VTI").unwrap()),
                "2026-01-15".into()
            )
        ]
    );
}
#[test]
fn equidistant_streams_are_rejected_without_picking_a_primary_schedule() {
    for text in [source!("stream-tie"), source!("stream-equal-distance")] {
        let s = snapshot(text, "2026-01-31");
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.code == Code::AmbiguousName)
        );
        assert_eq!(cash(&s), money("100000"));
        assert!(s.run().kept.is_empty());
        assert!(s.run().postings.is_empty());
    }
}
#[test]
fn bought_quantity_and_spend_overrides_use_due_day_quotes_including_future_quotes() {
    for (text, today) in [
        (source!("buy-quantity-override"), "2026-01-31"),
        (source!("buy-spend-override"), "2026-01-31"),
        (source!("buy-due-price"), "2026-01-31"),
        (source!("buy-future-quote-before-horizon"), "2026-01-14"),
    ] {
        let s = snapshot(text, today);
        clean(&s);
        assert_eq!(cash(&s), money("99940"));
        assert_eq!(s.run().postings.len(), 1);
        assert_eq!(s.run().postings[0].known_amount().value, money("60"));
        assert_eq!(
            s.run().postings[0].covers,
            Some(("2026-01-15".parse().unwrap(), "2026-01-15".parse().unwrap()))
        );
    }
}
#[test]
fn recognition_period_and_proration_factor_are_independent() {
    for (text, today, amount, first, last) in [
        (
            source!("recognize-last-month"),
            "2026-02-28",
            "100",
            "2026-01-01",
            "2026-01-31",
        ),
        (
            source!("covers-year"),
            "2026-01-31",
            "100",
            "2026-01-01",
            "2026-12-31",
        ),
        (
            source!("prorated-month"),
            "2026-01-31",
            "51.61",
            "2026-01-01",
            "2026-01-31",
        ),
        (
            source!("prorated-last-month"),
            "2026-02-28",
            "51.61",
            "2026-01-01",
            "2026-01-31",
        ),
    ] {
        let s = snapshot(text, today);
        clean(&s);
        assert_eq!(s.run().postings[0].known_amount().value, money(amount));
        assert_eq!(
            s.run().postings[0].covers,
            Some((first.parse().unwrap(), last.parse().unwrap()))
        );
    }
    let s = snapshot(source!("recognition-conflict"), "2026-01-31");
    assert!(s.run().has_errors());
    assert!(s.run().postings.is_empty());
    assert!(s.run().kept.is_empty());
}
#[test]
fn literal_and_computed_items_scale_at_the_contract_anniversary() {
    for (text, today) in [
        (source!("rising-header-and-item"), "2027-01-31"),
        (source!("indexed-header-and-item"), "2027-01-31"),
        (source!("computed-scaled-item"), "2027-01-31"),
        (source!("index-anniversary"), "2027-02-28"),
    ] {
        let s = snapshot(text, today);
        clean(&s);
        assert_eq!(cash(&s), money("99879"));
        assert_eq!(
            s.run()
                .postings
                .iter()
                .map(|p| p.known_amount().value)
                .collect::<Vec<_>>(),
            [money("110"), money("11")]
        );
    }
}
#[test]
fn written_items_append_once_and_remain_unscaled_with_a_written_header_override() {
    let s = snapshot(source!("written-extra"), "2026-01-31");
    clean(&s);
    assert_eq!(cash(&s), money("99885"));
    assert_eq!(
        s.run()
            .postings
            .iter()
            .map(|p| p.known_amount().value)
            .collect::<Vec<_>>(),
        [money("100"), money("10"), money("5")]
    );
    let s = snapshot(source!("written-override-escalated-template"), "2027-01-31");
    clean(&s);
    assert_eq!(cash(&s), money("99784"));
    assert_eq!(
        s.run()
            .postings
            .iter()
            .map(|p| p.known_amount().value)
            .collect::<Vec<_>>(),
        [money("200"), money("11"), money("5")]
    );
}
#[test]
fn measured_fraction_and_percent_shares_preserve_the_bearing_owner() {
    for (text, ordinary, bearing) in [
        (source!("percentage-share"), "750", "250"),
        (source!("measured-share"), "880", "120"),
        (source!("area-after-share"), "880", "120"),
        (source!("fraction-share"), "66.67", "33.33"),
    ] {
        let s = snapshot(text, "2026-01-31");
        clean(&s);
        let rows: Vec<_> = s
            .run()
            .postings
            .iter()
            .map(|p| (s.book().text(p.attribution.owner), p.known_amount().value))
            .collect();
        assert_eq!(rows, [("me", money(ordinary)), ("studio", money(bearing))]);
    }
}
#[test]
fn declaration_inputs_are_real_editor_bindings_without_capturing_other_scopes() {
    let text = source!("input-bound").replace("entity vendor\n", "entity vendor\nentity water\n")
        + "2026-01-02 checking -> water 1 USD\n";
    let s = snapshot(&text, "2026-01-31");
    clean(&s);
    let declaration = s
        .book()
        .references()
        .iter()
        .find(|r| matches!(r.target, ReferenceTarget::InputDeclaration(_)))
        .unwrap();
    let binding = declaration.binding().unwrap();
    assert_eq!(s.book().references_to(binding).count(), 3);
    assert_eq!(
        s.book().declaration(binding).unwrap().identifier(s.book()),
        Some(declaration.location)
    );
    let edits = s.rename(declaration.location, "meter").unwrap();
    assert_eq!(edits.len(), 3);
    let mut revised = text;
    for edit in edits.iter().rev() {
        revised.replace_range(edit.edit.span.range(), &edit.edit.text);
    }
    assert!(revised.contains("entity water"));
    assert!(revised.contains("checking -> water 1 USD"));
    let next = snapshot(&revised, "2026-01-31");
    clean(&next);
    assert_eq!(cash(&s), cash(&next));
}
#[test]
fn an_input_does_not_create_a_global_value_in_an_unrelated_law() {
    let text = source!("input-bound").replace(
        "account checking\n",
        "account checking\n  law inspect\n    on out\n    when water == water\n    count 1 USD as observed\n",
    );
    let s = snapshot(&text, "2026-01-31");
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Law && d.message.contains("unknown value `water`")),
        "{:?}",
        s.run().diagnostics
    );
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::ZERO)
    );
    assert_eq!(cash(&s), money("99881.40"));
    let water = s.book().names().get("water").unwrap();
    assert_eq!(s.book().references_to(Binding::Global(water)).count(), 0);
}
#[test]
fn closed_negative_expressions_keep_their_signed_economics() {
    let s = snapshot(source!("computed-negative-header"), "2026-01-31");
    clean(&s);
    assert_eq!(cash(&s), money("100012"));
}

#[test]
fn every_template_item_keeps_recognition_while_written_header_purpose_overrides_only_the_header() {
    let s = snapshot(
        source!("recognition-written-purpose-purposed-item"),
        "2026-01-31",
    );
    clean(&s);
    let rows: Vec<_> = s
        .run()
        .postings
        .iter()
        .map(|p| (s.book().text(p.attribution.purpose), p.covers))
        .collect();
    let year = Some(("2026-01-01".parse().unwrap(), "2026-12-31".parse().unwrap()));
    assert_eq!(rows, [("auditfee", year), ("auditservice", year)]);
}

#[test]
fn a_contract_header_precedes_its_explicit_legs_after_one_pre_post_binding() {
    let s = snapshot(source!("header-before-explicit-legs"), "2026-01-31");
    clean(&s);
    let rows: Vec<_> = s
        .run()
        .postings
        .iter()
        .map(|p| (s.book().text(p.to.label()), p.known_amount().value))
        .collect();
    assert_eq!(
        rows,
        [
            ("vendor", money("60")),
            ("savings", money("40")),
            ("vendor", money("10"))
        ]
    );
}

#[test]
fn negative_schedule_literals_are_rejected_while_computed_adjustments_remain_valid() {
    let s = snapshot(source!("negative-literal-header"), "2026-01-31");
    assert!(s.run().has_errors());
    assert_eq!(cash(&s), money("100000"));
    assert!(s.run().postings.is_empty());
    assert!(s.run().kept.is_empty());
}
