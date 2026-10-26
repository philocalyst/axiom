use super::*;

fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn projected(book: &Book) -> Vec<Event> {
    book.authored_sources()
        .filter_map(|source| {
            let (_, part) = source.part?;
            let crate::flow::Amount::Exact(quantity) = part.amount else {
                return None;
            };
            let mut event = source
                .template()
                .projected_event(book, quantity, quantity)?;
            event.day = day("2026-02-03");
            Some(event)
        })
        .collect()
}
fn invoice() -> Book {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\nentity client\n2026-01-02 client owes me ^invoice\n  10 USD ^first\n  20 USD ^second\n  30 USD ^third\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    book
}
#[test]
fn sparse_reversed_and_repeated_parts_retain_clause_and_actual_motion_identity() {
    let book = invoice();
    let all = projected(&book);
    let mut events = vec![all[2].clone(), all[0].clone(), all[2].clone()];
    events[2].quantity.as_mut().unwrap().value = Money::from(70);
    let selected = Selection::all(&book).prefix(0);
    // Internal compound binding can emit a different order from the primary
    // part range. Supplied agenda slices themselves must remain sorted.
    let mut fold = initialize(&book, selected, day("2026-02-04"), &events, None, true);
    for event in &events {
        fold.event(event).unwrap();
    }
    let run = &fold.state.run;
    source_proof::assert_provenance(&book, run);
    assert_eq!(run.source_instances.len(), 1);
    assert_eq!(run.postings.len(), 3);
    assert_eq!(run.claims.len(), 3);
    assert_eq!(run.postings[0].provenance, run.postings[2].provenance);
    assert_ne!(run.postings[0].provenance, run.postings[1].provenance);
    assert_eq!(
        run.postings[0].outgoing(run).known().unwrap().value,
        Money::from(30)
    );
    assert_eq!(
        run.postings[2].outgoing(run).known().unwrap().value,
        Money::from(70)
    );
    assert_ne!(
        SourceRef::posting(0).unwrap(),
        SourceRef::posting(2).unwrap()
    );
    let first = book
        .first_claim_source(crate::EventId::new(0).unwrap(), run.claims[0].place(run))
        .unwrap();
    assert_eq!(
        first.part.unwrap().0.index(),
        0,
        "first authored clause is independent of emitted order and sparsity"
    );
    let place = run.claims[0].place(run);
    let latest = book.last_touching(place).unwrap();
    let (from, to) = latest.ends(&book).unwrap();
    let key = crate::provenance::TouchKey {
        from,
        to,
        payee: latest.template().metadata().unwrap().attribution.payee,
    };
    assert!(
        book.last_other_touching(place, key).is_none(),
        "excluding an authored physical pair excludes all repeated uses"
    );
}
#[test]
fn local_code_erasure_is_typed_and_arbitrary_overrides_keep_full_instances() {
    let book = invoice();
    let mut events = projected(&book);
    events[1].codes = Codes::None;
    events[2].codes = Codes::One(book.base);
    let run = evaluate_selected(
        Selection::all(&book).prefix(0),
        day("2026-02-04"),
        &events,
        true,
    );
    source_proof::assert_provenance(&book, &run);
    assert_eq!(run.source_instances.len(), 2);
    assert!(matches!(run.postings[0].provenance, SourceRef::Part(_)));
    assert!(matches!(
        run.postings[1].provenance,
        SourceRef::PartWithoutLocalCodes(_)
    ));
    assert!(matches!(run.postings[2].provenance, SourceRef::Instance(_)));
    let header = book.names.get("^invoice").unwrap();
    assert!(
        run.source_codes(&book, run.postings[1].provenance)
            .contains(&header)
    );
    assert!(
        run.source_codes(&book, run.postings[1].provenance)
            .local
            .is_empty()
    );
    assert_eq!(
        run.source_codes(&book, run.postings[2].provenance).local,
        &[book.base]
    );
}
#[test]
fn identical_actual_keeps_have_distinct_groups_and_shared_stream_parts() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\nentity client\naccount checking : bank\naccount reserve : bank\ncontract fee with client\n  100 USD monthly on 1 into checking\n  -> reserve 80 USD ^shared\n  -> checking ... ^rest\n  from 2026-01-01\n2026-01-01 fee\n2026-01-01 fee\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let run = evaluate(&book, day("2026-01-01"));
    source_proof::assert_provenance(&book, &run);
    assert_eq!(run.source_instances.len(), 2);
    assert_eq!(run.postings.len(), 4);
    assert_ne!(
        run.source_group(&book, run.postings[0].provenance),
        run.source_group(&book, run.postings[2].provenance)
    );
    assert_ne!(run.postings[0].provenance, run.postings[2].provenance);
}
#[test]
fn virtual_ranges_rewind_after_a_sealed_actual_prefix() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\nentity client\naccount checking : bank\naccount reserve : bank\ncontract fee with client\n  100 USD monthly on 1 into checking\n  -> reserve 80 USD ^shared\n  -> checking ... ^rest\n  from 2026-01-01\n2026-01-01 fee ^first\n2026-02-01 fee ^second\n  -> checking 10 USD ^written\n",
    )]);
    let split = book
        .events
        .partition_point(|event| event.day <= day("2026-01-31"));
    let selected = Selection::all(&book).prefix(split);
    let future = book.events[split..].to_vec();
    let mut continuation =
        Continuation::selected(selected, day("2026-01-31"), day("2026-03-01"), &future);
    for future in [future.clone(), vec![], future.clone(), vec![], future] {
        let fresh = evaluate_selected(selected, day("2026-03-01"), &future, true);
        let actual =
            continuation.with_events(&future, |run| continuation_tests::checked(&book, run));
        assert_eq!(actual, continuation_tests::checked(&book, &fresh));
    }
}

#[test]
fn unproved_membership_day_and_anchor_keep_full_metadata() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\nentity client\n2026-01-02 client owes me ^one\n  10 USD ^a\n2026-01-03 client owes me ^two\n  20 USD ^b\n",
    )]);
    let events = projected(&book);
    let selected = Selection::all(&book).prefix(0);
    let mut fold = initialize(&book, selected, day("2026-02-04"), &events, None, true);
    let first = fold.source_event(&events[0]).unwrap().into_owned();
    let group = fold.state.run.source_group(&book, first.source.reference());
    let site = book.part_source(0).unwrap();
    for changed_day in [false, true] {
        let mut changed = first.clone();
        changed.source = SourceUse::part(Some(site), group);
        if changed_day {
            changed.day = day("2026-02-04");
        } else {
            changed.anchor.0[0] ^= 1;
        }
        let resolved = fold.source_event(&changed).unwrap();
        assert!(matches!(resolved.source, SourceUse::Instance(_)));
        assert_eq!(resolved.anchor, changed.anchor);
        assert_eq!(
            fold.state
                .run
                .source_day(&book, resolved.source.reference()),
            Some(changed.day)
        );
    }
    let mut foreign = events[1].clone();
    foreign.source = SourceUse::projected(
        book.part_source(1).unwrap(),
        match book.events[0].source {
            SourceUse::Compiled(site) => site,
            _ => unreachable!(),
        },
    );
    let resolved = fold.source_event(&foreign).unwrap();
    assert!(
        matches!(resolved.source, SourceUse::Instance(_)),
        "a different body's part cannot occupy this group's range"
    );
}

#[test]
fn affine_identity_overflow_falls_back_instead_of_truncating_or_aliasing() {
    let last = SourceInstanceId::new(u32::MAX as usize - 1).unwrap();
    let zero = crate::PartId::new(0).unwrap();
    assert_eq!(
        SourceLeafId::part(last, zero, 1).unwrap().index(),
        u32::MAX as usize - 1
    );
    assert!(SourceLeafId::part(last, zero, 2).is_none());
    assert!(SourceLeafId::part(SourceInstanceId::new(0).unwrap(), zero, 0).is_none());
    assert!(
        SourceLeafId::part(
            SourceInstanceId::new(0).unwrap(),
            crate::PartId::new(1).unwrap(),
            1
        )
        .is_none()
    );
}
