use super::*;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn checked(book: &Book, run: &Run) -> serde_json::Value {
    continuation_tests::checked(book, run)
}
#[test]
fn completed_state_preserves_runs_captured_locals_support_and_repeated_branches() {
    for (text, at, until) in [
        (
            "base USD\nentity client\nentity treasury\naccount checking\nlaw annual\n  each year\n  count 5 USD as assessed\n  let closed = tally(assessed)\n  count peak(closed, ever) as observed\n  owe tally(assessed) to treasury as tax\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 client -> checking 1 USD\n",
            "2026-12-31",
            "2027-01-31",
        ),
        (
            "base USD\nentity me\n  books accrual\nentity vendor\npurpose consumables-z : spending\naccount checking\nopening 2026-01-01\n  checking 1000 USD\ncontract bill with vendor\n  10 USD monthly on 1 into checking #consumables-z\n  from 2026-01-01\n  due 5d\n",
            "2026-05-15",
            "2026-08-31",
        ),
        (
            include_str!("../../../tests/fixtures/available-tax.ax"),
            "2026-12-31",
            "2027-04-15",
        ),
        (
            include_str!("../../../tests/fixtures/temporal-watches/captured-order.ax"),
            "2026-01-03",
            "2026-12-31",
        ),
        (
            include_str!(
                "../../../tests/fixtures/watch-subscriptions/captured-switch-property/axiom.ax"
            ),
            "2026-01-02",
            "2026-04-30",
        ),
        (
            include_str!("../../../tests/fixtures/budget-future-support.ax"),
            "2026-01-31",
            "2026-02-28",
        ),
        (
            include_str!("../../../tests/fixtures/unknown-components/one-hole-statement.ax"),
            "2026-01-31",
            "2026-03-31",
        ),
    ] {
        let book = crate::compile(vec![Source::new("book.ax", text)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let at = day(at);
        let until = day(until);
        let revision = book.revision();
        let completed = Completed::controlled(&book, at, &revision, axiom_syntax::Never).unwrap();
        assert_eq!(
            checked(&book, &completed.state.run),
            checked(&book, &evaluate(&book, at))
        );
        for closed in [false, true] {
            let mut reused = CachedExecution::prepared(Completed {
                state: completed.state.clone(),
                prefix: completed.prefix,
            })
            .continuation(&book, &revision, at, until, &[], closed);
            let mut cold = Continuation::capture(Selection::all(&book), at, until, &[], closed);
            let prefix = checked(&book, cold.prefix());
            assert_eq!(checked(&book, reused.prefix()), prefix);
            for _ in 0..3 {
                assert_eq!(
                    reused.with_events(&[], |run| checked(&book, run)),
                    cold.with_events(&[], |run| checked(&book, run))
                );
                assert_eq!(checked(&book, reused.prefix()), prefix);
            }
        }
    }
}
#[test]
fn a_later_statement_changes_an_earlier_sparse_operand_and_rebuilds_the_prefix() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking\naccount euros\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> euros 10 EUR\n2026-02-01 checking = 88 USD\n",
    )]);
    let at = day("2026-01-31");
    let until = day("2026-02-28");
    let revision = book.revision();
    let completed = Completed::controlled(&book, at, &revision, axiom_syntax::Never).unwrap();
    let checking = book.names.get("checking").unwrap();
    assert_eq!(
        completed.state.run.balance(checking, book.base, at),
        Money::from(100)
    );
    let mut reused = CachedExecution::prepared(Completed {
        state: completed.state.clone(),
        prefix: completed.prefix,
    })
    .continuation(&book, &revision, at, until, &[], false);
    let mut cold = Continuation::capture(Selection::all(&book), at, until, &[], false);
    assert_eq!(
        reused.prefix().balance(checking, book.base, at),
        Money::from(88)
    );
    for _ in 0..2 {
        assert_eq!(
            reused.with_events(&[], |run| checked(&book, run)),
            cold.with_events(&[], |run| checked(&book, run))
        );
    }
}
#[test]
fn future_quotes_and_backdated_controls_keep_the_cold_authority() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking\nentity vendor\npurpose meals : spending\nbudget meals 100 EUR monthly\nopening 2026-01-01\n  checking 100 EUR basis 100 USD\n2026-01-01 EUR = 1 USD\n2026-01-05 checking -> vendor 10 EUR #meals ^paid\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let at = day("2026-01-15");
    let until = day("2026-03-31");
    let revision = book.revision();
    let completed = Completed::controlled(&book, at, &revision, axiom_syntax::Never).unwrap();
    let mut price = Event::at(
        day("2026-01-31"),
        book.names.get("EUR").unwrap(),
        Action::Price,
        Location::default(),
        Anchor([91; 16]),
    );
    price.quantity = Some(Quantity::new(Money::from(3), book.base));
    let returned = Event::at(
        day("2026-01-01"),
        book.events
            .iter()
            .find(|event| !event.codes.is_empty())
            .unwrap()
            .codes[0],
        Action::Returned,
        Location::default(),
        Anchor([92; 16]),
    );
    for extra in [[price].as_slice(), [returned].as_slice()] {
        let expected = checked(&book, &evaluate_events(&book, until, extra, true));
        let mut branch = CachedExecution::prepared(Completed {
            state: completed.state.clone(),
            prefix: completed.prefix,
        })
        .continuation(&book, &revision, at, until, extra, false);
        for _ in 0..2 {
            assert_eq!(
                branch.with_events(extra, |run| checked(&book, run)),
                expected
            );
        }
    }
}
#[test]
fn a_zero_closing_keeps_its_agenda_frontier_and_can_rewind_without_effect_rows() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        "base USD\naccount checking\nentity vendor\nentity treasury\nlaw no-tax\n  each year\n  owe 0 USD to treasury as tax\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 vendor -> checking 1 USD\n",
    )]);
    let at = day("2026-12-31");
    let revision = book.revision();
    let completed = Completed::controlled(&book, at, &revision, axiom_syntax::Never).unwrap();
    assert!(completed.state.run.effects.is_empty());
    assert!(completed.state.memory.undo.is_empty());
    assert_eq!(
        completed.state.memory.agenda.next,
        completed.prefix.open.agenda + 1
    );
    let agenda = completed.prefix.open.agenda;
    let branch = CachedExecution::prepared(completed).continuation(
        &book,
        &revision,
        at,
        day("2027-03-31"),
        &[],
        false,
    );
    assert_eq!(branch.fold.state.memory.agenda.next, agenda);
}
#[test]
fn cached_property_checks_keep_actual_locals_order_and_count_once_across_trials() {
    let text = "base USD\nentity merchant\naccount checking\n  ceiling if month == 2 then captured else 200 USD\n  law cap\n    on out\n    let captured = value(amount, USD)\n    count 1 USD as once\n    warn value(total(out, month), USD) <= self.ceiling\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD for 2026-02\n2026-01-06 checking -> merchant 1 USD for 2026-02\n";
    let book = crate::compile(vec![Source::new("captured.ax", text)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let start = day("2026-01-31");
    let until = day("2026-02-01");
    let revision = book.revision();
    let completed = Completed::controlled(&book, start, &revision, axiom_syntax::Never).unwrap();
    assert_eq!(completed.state.memory.agenda.reaching.len(), 2);
    let mut branch = CachedExecution::prepared(Completed {
        state: completed.state.clone(),
        prefix: completed.prefix,
    })
    .continuation(&book, &revision, start, until, &[], false);
    for (key, read) in &completed.state.memory.agenda.reaching {
        assert!(
            Arc::ptr_eq(
                read,
                branch.fold.state.memory.agenda.reaching.get(key).unwrap()
            ),
            "the actual captured subscription must be reused"
        );
    }
    let once = book.names.get("once").unwrap();
    let checking = book.names.get("checking").unwrap();
    let read = |run: &Run| {
        assert_eq!(
            run.counted(once, 2026),
            Some(Money::from(2)),
            "Count and Let initializers must not replay"
        );
        run.diagnostics
            .iter()
            .filter(|d| d.code == Code::Law && d.severity == Severity::Warning)
            .count()
    };
    assert_eq!(read(branch.prefix()), 0);
    assert_eq!(branch.with_movement(None, read).unwrap(), 2);
    let original = checked(&book, branch.prefix());
    for quantity in [1, 20, 1] {
        let mut receipt = Event::at(
            start,
            book.names.get("merchant").unwrap(),
            Action::Transfer,
            Location::default(),
            Anchor([103; 16]),
        );
        receipt.to = checking;
        receipt.quantity = Some(Quantity::new(Money::from(quantity), book.base));
        assert_eq!(branch.with_movement(Some(&receipt), read).unwrap(), 2);
        assert_eq!(checked(&book, branch.prefix()), original);
        assert_eq!(branch.fold.state.memory.agenda.reaching.len(), 2);
        assert_eq!(
            branch.prefix().balance(checking, book.base, start),
            Money::from(819)
        );
    }
}

#[test]
fn closed_resume_retains_a_nonempty_real_motion_tail_across_repeated_suffixes() {
    let text = "base USD\nentity client\naccount checking\naccount reserve\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 client -> checking 1 USD\n2026-12-31 checking -> reserve 10 USD\n";
    let book = crate::compile(vec![Source::new("closing-history.ax", text)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let start = day("2026-12-31");
    let next = day("2027-01-01");
    let until = day("2027-01-31");
    let revision = book.revision();
    let selected = Selection::all(&book);
    let checking = book.names.get("checking").unwrap();
    let (mut fold, resolved) = prepare_controlled(
        &book,
        selected,
        start,
        &[],
        Some(day("2026-12-30")),
        false,
        axiom_syntax::Never,
    );
    assert!(resolved.is_none());
    let prepared_diagnostics = fold.state.run.diagnostics.len();
    let before = selected.partition_point(|event| event.day < start);
    let split = selected.partition_point(|event| event.day <= start);
    fold.advance_open(
        selected.iter_range(0..before),
        day("2026-12-30"),
        false,
        false,
        None,
    );
    fold.freeze();
    fold.state.seal();
    // Use a real authored motion after the shared tape boundary. Both saved
    // completion phases now address a nonempty current-day history tail.
    fold.advance_open(selected.iter_range(before..split), start, false, true, None);
    let open = fold.checkpoint();
    fold.close_through(start, true);
    let closed = fold.checkpoint();
    assert!(closed.changes > 0);
    fold.monitor();
    fold.freeze();
    fold.state.trim_scratch();
    let completed = Completed {
        state: fold.state,
        prefix: Prefix {
            open,
            closed,
            split,
            through: start,
            prepared_diagnostics,
            revision: blake3::hash(revision.as_bytes()),
        },
    };
    assert_eq!(
        checked(&book, &completed.state.run),
        checked(&book, &evaluate(&book, start))
    );
    let cache = CachedExecution::prepared(completed);
    let mut branch = cache.continuation(&book, &revision, start, until, &[], true);
    let prefix = checked(&book, branch.prefix());
    assert_eq!(
        branch.prefix().balance(checking, book.base, start),
        Money::from(91)
    );
    assert_eq!(
        branch.prefix().balance(checking, book.base, next),
        Money::from(91)
    );
    for quantity in [1, 7, 1] {
        let mut event = Event::at(
            next,
            book.names.get("client").unwrap(),
            Action::Transfer,
            Location::default(),
            Anchor([111; 16]),
        );
        event.to = checking;
        event.quantity = Some(Quantity::new(Money::from(quantity), book.base));
        let extra = [event];
        let expected = checked(&book, &evaluate_events(&book, until, &extra, true));
        assert_eq!(
            branch.with_events(&extra, |run| {
                assert_eq!(run.balance(checking, book.base, start), Money::from(91));
                assert_eq!(
                    run.balance(checking, book.base, next),
                    Money::from(91 + quantity)
                );
                checked(&book, run)
            }),
            expected
        );
        assert_eq!(checked(&book, branch.prefix()), prefix);
    }
}
