use super::*;
use crate::provenance::TemplateHeader;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
#[test]
fn a_selected_out_compound_keeps_overlay_child_control_classification() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking : bank\nentity client\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 me <- client 12 USD ^header\n  -> checking 12 USD ^child\n2026-01-06 ^child settled\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let (source_id, source) = Selection::all(&book)
        .indexed()
        .find(|(_, event)| matches!(event.action, Action::Compound(_)))
        .unwrap();
    let ids: Vec<_> = Selection::all(&book)
        .indexed()
        .filter(|(id, _)| *id != source_id)
        .map(|(id, _)| id)
        .collect();
    let selected = Selection::from_ids(&book, &ids);
    let supplied = std::slice::from_ref(source);
    let mut continuation =
        Continuation::selected(selected, day("2026-01-04"), day("2026-01-31"), &[]);
    for extra in [supplied, &[], supplied, &[]] {
        let run = evaluate_selected(selected, day("2026-01-31"), extra, true);
        assert_eq!(run.diagnostics.len(), 1, "{:?}", run.diagnostics);
        assert_eq!(
            run.diagnostics[0].code,
            if extra.is_empty() {
                Code::UnknownName
            } else {
                Code::WrongKind
            }
        );
        assert_eq!(
            continuation.with_events(extra, |run| continuation_tests::checked(&book, run)),
            continuation_tests::checked(&book, &run)
        );
    }
}
#[test]
fn projected_selected_parts_retain_their_exact_template_and_new_occurrence_day() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\nentity client\n2026-01-02 client owes me ^invoice\n  100 USD ^first\n  50 USD ^second\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let selected = Selection::all(&book).prefix(0);
    let header = &book.events[0];
    let mut projected = Vec::new();
    for source in book
        .authored_sources()
        .filter(|source| source.part.is_some())
    {
        let (_, part) = source.part.unwrap();
        let crate::flow::Amount::Exact(quantity) = part.amount else {
            unreachable!()
        };
        let mut event = source
            .template()
            .projected_event(&book, quantity, quantity)
            .unwrap();
        event.day = day("2026-02-03");
        projected.push(event);
    }
    let run = evaluate_selected(selected, day("2026-02-04"), &projected, true);
    source_proof::assert_provenance(&book, &run);
    assert_eq!(run.claims.len(), 2);
    for (index, claim) in run.claims.iter().enumerate() {
        assert_eq!(claim.source.made, day("2026-02-03"));
        let Some(SourceTemplate::Part {
            header: TemplateHeader::Event(actual),
            part,
            ..
        }) = run.source_template(&book, claim.source.provenance)
        else {
            panic!("projection retains its exact authored clause")
        };
        assert!(std::ptr::eq(actual, header));
        assert!(std::ptr::eq(part, &book.parts[index]));
        assert_ne!(claim.source.anchor, part.anchor);
        let codes = run.source_codes(&book, claim.source.provenance);
        assert!(codes.contains(&book.names.get("^invoice").unwrap()));
        assert!(
            codes.contains(
                &book
                    .names
                    .get(if index == 0 { "^first" } else { "^second" })
                    .unwrap()
            )
        );
        assert_eq!(claim.source.location, part.location);
    }
    assert_ne!(run.claims[0].source.anchor, run.claims[1].source.anchor);
}

#[test]
fn a_selected_observation_keeps_generated_claims_on_the_original_stream_site() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking : bank\nentity client\ncontract fee with client\n  100 USD monthly on 1 into checking\n  from 2026-01-01\n  due 1d\nopening 2026-01-01\n  checking 0 USD\n2026-03-01 fee\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let selected = Selection::all(&book).prefix(1);
    let run = evaluate_selected(selected, day("2026-01-20"), &[], true);
    assert_eq!(run.claims.len(), 1);
    source_proof::assert_provenance(&book, &run);
    assert_eq!(run.claims[0].source.amount.value, Money::from(100));
    let ClaimOrigin::Generated { stream, recognized } = run.claims[0].source.origin else {
        unreachable!()
    };
    assert_eq!(recognized, day("2026-01-01"));
    assert!(
        matches!(run.source_template(&book, run.claims[0].source.provenance), Some(SourceTemplate::Stream { stream: actual, .. }) if std::ptr::eq(actual, book.stream(stream)))
    );
}
#[test]
fn selected_dynamic_inventory_ignores_excluded_balance_and_excluded_hole() {
    for excluded_hole in [false, true] {
        let source = format!(
            "base USD\naccount checking\naccount savings\naccount reserve\nentity client\nentity vendor\nopening 2026-01-01\n  checking 10000 USD\n2026-01-02 client -> savings 100 USD\n{}2026-01-05 checking ->\n  -> reserve ? USD\n  -> savings = 5 USD\n2026-01-05 reserve = 7 USD\n2026-01-05 checking = 9988 USD\n",
            if excluded_hole {
                "2026-01-03 checking -> vendor ? USD\n"
            } else {
                ""
            }
        );
        let book = crate::compile(vec![Source::new("selected-inventory.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let ids: Vec<_> = Selection::all(&book)
            .indexed()
            .filter(|(_, event)| ![day("2026-01-02"), day("2026-01-03")].contains(&event.day))
            .map(|(id, _)| id)
            .collect();
        let selected = Selection::from_ids(&book, &ids);
        let at = day("2026-01-31");
        let run = evaluate_selected(selected, at, &[], false);
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        for (name, amount) in [("checking", 9988), ("savings", 5), ("reserve", 7)] {
            assert_eq!(
                run.balance(book.names.get(name).unwrap(), book.base, at),
                Money::from(amount)
            );
        }
        continuation_tests::checked(&book, &run);
    }
}
