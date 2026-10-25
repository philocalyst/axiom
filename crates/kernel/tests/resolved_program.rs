use axiom_kernel::{
    Source, compile,
    inference::{Operand, resolve, resolve_program},
};

#[test]
fn sparse_program_borrows_originals_and_shares_only_solved_operands() {
    let book = compile(vec![Source::new(
        "test.ax",
        "use std\nbase USD\naccount checking : bank\naccount euros : bank\nentity client\n2026-01-01 EUR = 1.2 USD\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 euros <- client ? EUR ^eur ^two\n2026-01-03 euros = 25 EUR\n2026-01-04 checking <- client ? USD ^usd ^two\n2026-01-05 checking = 1100 USD\n2026-02-01 checking <- client ? USD ^future\n",
    )]);
    let at = "2026-01-31".parse().unwrap();
    let (program, diagnostics) = resolve_program(&book, at).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(program.len(), book.events().len());
    assert_eq!(program.solved().len(), 2);
    let indices: Vec<_> = program
        .solved()
        .map(|v| match v.operand {
            Operand::Header(id, _) => id.index(),
            Operand::Part(_) => unreachable!(),
        })
        .collect();
    assert!(indices.windows(2).all(|w| w[0] < w[1]));
    let cloned = program.clone();
    for (i, original) in book.events().iter().enumerate() {
        let event = program.get(i).unwrap();
        if indices.contains(&i) {
            assert!(event.unknown.is_empty());
            assert!(matches!(event, std::borrow::Cow::Owned(_)));
            assert_eq!(
                format!("{event:?}"),
                format!("{:?}", cloned.get(i).unwrap())
            );
        } else {
            assert!(std::ptr::eq(&*event, original));
        }
        assert_eq!(event.anchor, original.anchor);
        assert_eq!(event.location, original.location);
        assert_eq!(
            event.codes.iter().copied().collect::<Vec<_>>(),
            original.codes.iter().copied().collect::<Vec<_>>()
        );
    }
    for first in 0..=book.events().len() {
        for end in first..=book.events().len() {
            let events = program.iter_range(first..end);
            assert_eq!(events.len(), end - first);
            assert_eq!(
                format!("{:?}", events.collect::<Vec<_>>()),
                format!(
                    "{:?}",
                    program
                        .iter()
                        .skip(first)
                        .take(end - first)
                        .collect::<Vec<_>>()
                )
            );
        }
    }
    assert!(program.get(book.events().len()).is_none());
    let (owned, old_diagnostics) = resolve(&book, at).unwrap();
    assert_eq!(
        format!("{owned:?}"),
        format!("{:?}", program.iter().collect::<Vec<_>>())
    );
    assert_eq!(
        serde_json::to_value(diagnostics).unwrap(),
        serde_json::to_value(old_diagnostics).unwrap()
    );
    assert!(
        book.events()
            .iter()
            .filter(|e| !e.unknown.is_empty())
            .count()
            == 3
    );
}
#[test]
fn unresolved_holes_remain_original_unknown_events() {
    let book = compile(vec![Source::new(
        "test.ax",
        "account checking : bank\n2026-01-02 checking <- client ? USD ^hole\n",
    )]);
    let (program, diagnostics) = resolve_program(&book, "2026-01-31".parse().unwrap()).unwrap();
    assert!(!diagnostics.is_empty());
    assert_eq!(program.solved().len(), 0);
    for (i, event) in program.iter().enumerate() {
        assert!(std::ptr::eq(&*event, &book.events()[i]));
    }
    assert!(!program.get(0).unwrap().unknown.is_empty());
    let (events, owned_diagnostics) = resolve(&book, "2026-01-31".parse().unwrap()).unwrap();
    assert!(!events[0].unknown.is_empty());
    assert_eq!(
        serde_json::to_value(owned_diagnostics).unwrap(),
        serde_json::to_value(diagnostics).unwrap()
    );
    assert!(resolve_program(&book, "2026-01-01".parse().unwrap()).is_none());
}
#[test]
fn partially_solved_units_keep_failed_holes_unmodified() {
    let book = compile(vec![Source::new(
        "partial.ax",
        "use std\nbase USD\naccount checking : bank\naccount euros : bank\nentity client\n2026-01-01 EUR = 1.2 USD\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 euros <- client ? EUR\n2026-01-03 checking <- client ? USD\n2026-01-04 checking = 1100 USD\n",
    )]);
    let (program, diagnostics) = resolve_program(&book, "2026-01-31".parse().unwrap()).unwrap();
    assert_eq!(program.solved().len(), 1);
    assert_eq!(diagnostics.len(), 1);
    let solved = program.solved().next().unwrap();
    assert_eq!(solved.quantity.value, axiom_kernel::Money::from(100));
    let index = book
        .events()
        .iter()
        .position(|e| {
            !e.unknown.is_empty() && e.quantity.unwrap().unit == book.names().get("EUR").unwrap()
        })
        .unwrap();
    assert!(std::ptr::eq(
        &*program.get(index).unwrap(),
        &book.events()[index]
    ));
    assert!(!program.get(index).unwrap().unknown.is_empty());
}
#[test]
fn a_proven_zero_is_distinct_from_an_unresolved_placeholder() {
    let book = compile(vec![Source::new(
        "zero.ax",
        "account checking : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking <- client ? USD\n2026-01-03 checking = 100 USD\n",
    )]);
    let (program, diagnostics) = resolve_program(&book, "2026-01-31".parse().unwrap()).unwrap();
    assert!(diagnostics.is_empty());
    assert_eq!(program.solved().len(), 1);
    let value = program.solved().next().unwrap();
    let Operand::Header(id, _) = value.operand else {
        unreachable!()
    };
    let event = program.get(id.index()).unwrap();
    assert!(event.unknown.is_empty());
    assert_eq!(value.quantity.value, axiom_kernel::Money::ZERO);
    assert!(!book.events()[id.index()].unknown.is_empty());
}
