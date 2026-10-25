use axiom_kernel::{ledger::EventSelection, provenance::SourceTemplate, *};

#[test]
fn a_sparse_pending_exchange_keeps_its_canonical_operand_and_budget_unit() {
    let book = compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking\naccount euros\nentity client\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 client -> checking ? USD ^omitted\n2026-01-05 checking ? USD -> euros (10 EUR) ^kept\n2026-01-10 ^kept settled 10 EUR\n2026-01-11 checking = 88 USD\n",
    )]);
    let omitted = book.names().get("^omitted").unwrap();
    let kept = book.names().get("^kept").unwrap();
    let ids: Vec<_> = EventSelection::all(&book)
        .indexed()
        .filter(|(_, event)| !event.codes.contains(&omitted))
        .map(|(id, _)| id)
        .collect();
    let run = EventSelection::from_ids(&book, &ids).evaluate("2026-01-31".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.postings.len(), 1);
    let posting = &run.postings[0];
    assert_eq!(
        posting.outgoing(&run).known().unwrap().value,
        Money::from(12)
    );
    assert_eq!(
        posting.incoming(&run).known().unwrap().value,
        Money::from(10)
    );
    assert_eq!(
        run.payments[0].remaining_quantity().unwrap().unit,
        book.names().get("EUR").unwrap()
    );
    let Some(SourceTemplate::Event(event)) = run.source_template(&book, posting.provenance) else {
        panic!("settlement must retain its canonical authored exchange")
    };
    assert!(event.codes.contains(&kept));
    assert!(!event.unknown.is_empty());
    assert_eq!(event.day.to_string(), "2026-01-05");
}

#[test]
fn excluded_facts_and_quotes_do_not_establish_a_temporal_origin() {
    let book = compile(vec![Source::new(
        "book.ax",
        "use std\nbase USD\nentity me\n  law inspect\n    by 2026-12-31\n    count low(year, ever) * 1 USD as first-year\nentity client\naccount checking\n2024-01-01 EUR = 1 USD\n2025-01-01 client -> checking 10 USD\n2026-01-01 client -> checking 20 USD\n",
    )]);
    let ids: Vec<_> = EventSelection::all(&book)
        .indexed()
        .filter(|(_, event)| event.day.year() == 2026)
        .map(|(id, _)| id)
        .collect();
    let run = EventSelection::from_ids(&book, &ids).evaluate("2026-12-31".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(
        run.counted(book.names().get("first-year").unwrap(), 2026),
        Some(Money::from(2026))
    );
    assert_eq!(book.events().len(), 3);
}

#[test]
fn selecting_an_inferred_motion_preserves_its_original_arena_identity() {
    let book = compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking : bank\nentity client\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking <- client ? USD ^omitted\n2026-01-03 checking <- client ? USD ^kept\n2026-01-04 checking = 140 USD\n",
    )]);
    let omitted = book.names().get("^omitted").unwrap();
    let kept = book.names().get("^kept").unwrap();
    let ids: Vec<_> = EventSelection::all(&book)
        .indexed()
        .filter(|(_, event)| !event.codes.contains(&omitted))
        .map(|(id, _)| id)
        .collect();
    let selected = EventSelection::from_ids(&book, &ids);
    let run = selected.evaluate("2026-01-31".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.postings.len(), 1);
    let posting = &run.postings[0];
    assert_eq!(
        posting.outgoing(&run).known().unwrap().value,
        Money::from(40)
    );
    let Some(SourceTemplate::Event(event)) = run.source_template(&book, posting.provenance) else {
        panic!("solved source must resolve to its original event")
    };
    assert!(event.codes.contains(&kept));
    assert_eq!(event.anchor, posting.anchor);
    assert_eq!(event.location, posting.location);
    assert_eq!(event.day.to_string(), "2026-01-03");
    assert!(
        !event.unknown.is_empty(),
        "the canonical authored hole stays unchanged"
    );
    assert_eq!(book.events().len(), 4);
    assert_eq!(
        EventSelection::all(&book)
            .prefix(1)
            .evaluate("2026-01-31".parse().unwrap())
            .postings
            .len(),
        0
    );
}
