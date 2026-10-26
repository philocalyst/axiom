use super::*;
fn day(s: &str) -> Day {
    s.parse().unwrap()
}
#[test]
fn acquisition_validation_and_rollback_keep_the_complete_state() {
    let book = crate::compile(vec![Source::new(
        "acquisition.ax",
        "asset house : thing\n2026-02-01 house basis 5 USD\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let source = &book.events[0];
    let mut fold = initialize(
        &book,
        Selection::all(&book),
        day("2026-02-06"),
        &[],
        None,
        false,
    );
    let observable =
        |fold: &Fold<'_, axiom_syntax::Never>| continuation_tests::checked(&book, &fold.state.run);
    let empty = observable(&fold);
    let mark = fold.checkpoint();
    fold.event(source).unwrap();
    let acquired = observable(&fold);
    assert_ne!(acquired, empty);
    assert_eq!(fold.event(source).unwrap_err().code, Code::Duplicate);
    assert_eq!(observable(&fold), acquired);
    fold.rollback(mark);
    assert_eq!(observable(&fold), empty);
    for invalid in 0..4 {
        let mut event = source.clone();
        match invalid {
            0 => event.acquired = Some(day("2027-01-01")),
            1 => event.basis.as_mut().unwrap().value = -Money::ONE,
            2 => event.basis.as_mut().unwrap().unit = event.to,
            _ => event.quantity.as_mut().unwrap().value = Money::from(2),
        }
        assert!(fold.event(&event).is_err());
        assert_eq!(observable(&fold), empty, "invalid acquisition {invalid}");
    }
    fold.event(source).unwrap();
    assert_eq!(observable(&fold), acquired);
}
#[test]
fn dynamic_acquisition_disposal_and_failed_clock_rewind_in_one_continuation() {
    let book = crate::compile(vec![Source::new(
        "acquisition.ax",
        "account checking : bank\nasset house : thing\n  law depreciation\n    each month\n    consume 1 USD\nopening 2026-01-01\n  checking 100 USD\n2026-02-01 checking -> seller 20 USD #spending\n2026-02-02 house basis 50% of checking.balance\n2026-03-03 buyer -> checking 80 USD #sale of house\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let split = book
        .events
        .partition_point(|event| event.day <= day("2026-01-31"));
    let selected = Selection::all(&book).prefix(split);
    let program = book.events[split..].to_vec();
    let mut continuation =
        Continuation::selected(selected, day("2026-01-31"), day("2026-03-31"), &program);
    let observable = |run: &Run| continuation_tests::checked(&book, run);
    let prefix = observable(continuation.prefix());
    for (spent, future) in [
        (20, false),
        (40, false),
        (30, true),
        (20, false),
        (60, false),
        (20, false),
    ] {
        let mut branch = program.clone();
        branch[0].quantity.as_mut().unwrap().value = Money::from(spent);
        if future {
            branch
                .iter_mut()
                .find(|e| e.action == Action::Acquire)
                .unwrap()
                .acquired = Some(day("2027-01-01"));
        }
        let expected = evaluate_selected(selected, day("2026-03-31"), &branch, true);
        assert_eq!(
            continuation.with_events(&branch, observable),
            observable(&expected)
        );
        assert_eq!(observable(continuation.prefix()), prefix);
    }
}

#[test]
fn manually_selected_ordinary_opening_still_enters_the_physical_acquisition_primitive() {
    let book = crate::compile(vec![Source::new(
        "acquisition.ax",
        "asset house : thing\nopening 2026-02-01\n  house basis 5 USD since 2020-01-01\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let source = &book.events[0];
    let mut selected = source.clone();
    selected.action = Action::Opening;
    selected.mode = Mode::Posted;
    let run = evaluate_selected(
        Selection::all(&book).prefix(0),
        day("2026-02-06"),
        &[selected],
        false,
    );
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.parts(source.to).count(), 1);
    assert_eq!(run.asset_parts[0].source, source.anchor);
    assert_eq!(run.asset_parts[0].basis, Some(Money::from(5)));
    assert_eq!(run.asset_parts[0].acquired, day("2020-01-01"));
    assert_eq!(
        run.balance(source.to, source.to, day("2026-02-06")),
        Money::ONE
    );
    assert!(run.postings.is_empty());
    continuation_tests::checked(&book, &run);
}
