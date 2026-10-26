use super::*;
use crate::Snapshot;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

fn day(text: &str) -> Day {
    text.parse().unwrap()
}

#[test]
fn long_mixed_calendar_recovers_the_first_unclaimed_miss_once() {
    let book = crate::compile(vec![Source::new(
        "mixed.ax",
        "base USD\nentity ann\naccount checking\ncontract fee with ann\n  10 USD monthly on 1 into checking\n  from 2000-01-01\n  due 5d\nopening 2000-01-01\n  checking 0 USD\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let polls = AtomicUsize::new(0);
    let stop_after = AtomicUsize::new(usize::MAX);
    let count = || polls.fetch_add(1, Ordering::Relaxed) >= stop_after.load(Ordering::Relaxed);
    let control = axiom_syntax::Cancellation::new(&count);
    let at = day("2100-01-31");
    let (mut fold, _) =
        prepare_controlled(&book, Selection::all(&book), at, &[], None, false, &control);
    let stream = &book.promises.streams[0];
    let dates: Vec<_> = book
        .occurrence_days(stream, day("2000-01-01"), day("2099-12-01"))
        .collect();
    assert_eq!(dates.len(), 1200);
    let mut expected = Vec::new();
    let mut resolved = 0;
    let mut first = None;
    for (index, &due) in dates.iter().enumerate() {
        let kept = index % 4 == 1 || index < 1100 && index % 2 == 1;
        if kept {
            fold.state.run.kept.push(Kept {
                stream: StreamId(0),
                due,
                day: due,
            });
        } else {
            resolved += 1;
            first.get_or_insert(due);
            if index < 1100 || index % 4 == 0 {
                fold.claim_missed(0, due, due.add_days(16).unwrap())
                    .unwrap();
            } else {
                expected.push(due);
            }
        }
    }
    fold.state.memory.progress[0] = StreamProgress {
        through: dates.last().copied(),
        missed: resolved,
        first,
    };
    // An unadjudicated tail is reported by the existing deadline predicate.
    expected.push(day("2100-01-01"));
    polls.store(0, Ordering::Relaxed);
    fold.monitor();
    let work = polls.load(Ordering::Relaxed);
    let misses: Vec<_> = fold
        .state
        .run
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::Missed)
        .collect();
    assert_eq!(misses.len(), 1);
    assert_eq!(
        misses[0].message,
        format!(
            "fee has {} missed occurrences since {}",
            expected.len(),
            expected[0]
        )
    );
    assert!(
        work <= dates.len() + fold.state.run.claims.len() + 8,
        "{work}"
    );
    println!(
        "MIXED_CALENDAR dates={} converted={} kept={} remaining={} first={} control_polls={work}",
        dates.len(),
        fold.state.run.claims.len(),
        fold.state.run.kept.len(),
        expected.len(),
        expected[0]
    );
    // Cancel inside earliest-miss recovery when there is no unresolved tail.
    fold.state.run.at = day("2099-12-31");
    let before = fold.state.run.diagnostics.len();
    polls.store(0, Ordering::Relaxed);
    stop_after.store(fold.state.run.claims.len() + 50, Ordering::Relaxed);
    fold.monitor();
    assert!(axiom_syntax::Control::checkpoint(&control).is_err());
    assert_eq!(fold.state.run.diagnostics.len(), before);
}

#[test]
fn a_started_terminal_projection_obeys_control_and_does_not_publish_cancelled_runs() {
    let text = (0..64).fold("base USD\nentity ann\n".to_owned(), |mut text, i| {
        text.push_str(&format!(
            "2026-01-02 ann owes me 1 USD due 2026-02-01 ^i{i}\n"
        ));
        text
    });
    let s = Snapshot::new(
        vec![Source::new("cancel.ax", text.as_str())],
        day("2026-02-02"),
    );
    let started = AtomicBool::new(false);
    let polls = AtomicUsize::new(0);
    let stop = || started.load(Ordering::Relaxed) && polls.fetch_add(1, Ordering::Relaxed) >= 7;
    let control = axiom_syntax::Cancellation::new(&stop);
    let book = s.book();
    let (mut fold, _) = prepare_controlled(
        book,
        Selection::all(book),
        s.at(),
        &[],
        None,
        false,
        &control,
    );
    fold.execute(book.events.iter(), s.at(), false, true, &mut ());
    started.store(true, Ordering::Relaxed);
    fold.report_overdue();
    assert_eq!(polls.load(Ordering::Relaxed), 8);
    assert!(
        !fold
            .state
            .run
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Overdue)
    );
    assert!(axiom_syntax::Control::checkpoint(&control).is_err());
    let total = AtomicUsize::new(0);
    let full = Snapshot::new(vec![Source::new("cancel.ax", text.as_str())], s.at());
    full.try_run(&|| {
        total.fetch_add(1, Ordering::Relaxed);
        false
    })
    .unwrap();
    for limit in [
        1,
        total.load(Ordering::Relaxed) - 12,
        total.load(Ordering::Relaxed) - 2,
    ] {
        let fresh = Snapshot::new(vec![Source::new("cancel.ax", text.as_str())], s.at());
        let polls = AtomicUsize::new(0);
        assert!(
            fresh
                .try_run(&|| polls.fetch_add(1, Ordering::Relaxed) >= limit)
                .is_err()
        );
        assert_eq!(
            fresh
                .run()
                .diagnostics
                .iter()
                .filter(|d| d.code == Code::Overdue)
                .count(),
            64
        );
    }
}

#[test]
fn cached_captured_property_local_checks_keep_their_frame_and_terminal_boundary() {
    let text = "base USD\nentity ann\nentity insurer\n  ceiling 100 USD\nentity treasury\naccount checking\npurpose premium : spending\n  law cap\n    on flow\n    let gate = 1\n    when gate == 1\n    let gate = 2\n    let ceiling = insurer.ceiling\n    require value(total(month), USD) <= ceiling else owe 5 USD to treasury as failed\n    count 7 USD as once\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 ann owes me 300 USD due 2026-01-10 ^invoice\n2026-01-05 checking -> insurer 180 USD #premium for 2026-02\n";
    let book = crate::compile(vec![Source::new("captured.ax", text)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let at = day("2026-01-31");
    let until = day("2026-02-02");
    let revision = book.revision();
    let completed = CachedExecution::prepared(
        Completed::controlled(&book, at, &revision, axiom_syntax::Never).unwrap(),
    );
    assert_eq!(completed.run().diagnostics, evaluate(&book, at).diagnostics);
    assert_eq!(
        completed
            .run()
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Overdue)
            .count(),
        1
    );
    let mut reused = completed.continuation(&book, &revision, at, until, &[], false);
    let prefix = continuation_tests::checked(&book, reused.prefix());
    let mut cold = Continuation::capture(Selection::all(&book), at, until, &[], false);
    for _ in 0..3 {
        let read = |run: &Run| {
            assert!(!run.diagnostics.iter().any(|d| d.code == Code::Overdue));
            assert_eq!(
                run.counted(book.names.get("once").unwrap(), 2026),
                Some(Money::from(7))
            );
            let repairs: Vec<_> = run
                .effects
                .iter()
                .filter(|effect| effect.kind == EffectKind::Penalty)
                .collect();
            assert_eq!(repairs.len(), 1);
            assert_eq!(repairs[0].quantity.value, Money::from(5));
            continuation_tests::checked(&book, run)
        };
        assert_eq!(reused.with_events(&[], read), cold.with_events(&[], read));
        assert_eq!(continuation_tests::checked(&book, reused.prefix()), prefix);
    }
}

#[test]
fn grouped_positive_amounts_report_overflow_instead_of_wrapping() {
    let book = crate::compile(vec![Source::new(
        "overflow.ax",
        "base USD\nentity ann\n2026-01-02 ann owes me 1 USD due 2026-02-01\n",
    )]);
    let at = day("2026-02-02");
    let (mut fold, _) = prepare_controlled(
        &book,
        Selection::all(&book),
        at,
        &[],
        None,
        false,
        axiom_syntax::Never,
    );
    fold.execute(book.events.iter(), at, false, true, &mut ());
    let claim = fold.state.run.claims[0].clone();
    fold.state.run.parcels.quantity[claim.parcel.index()] = Money::MAX;
    fold.state.run.claims.push(claim.clone());
    fold.state.run.claims.push(claim);
    fold.report_overdue();
    assert_eq!(fold.state.run.diagnostics.len(), 1);
    assert_eq!(fold.state.run.diagnostics[0].code, Code::Overflow);
}

#[test]
fn converted_origins_before_the_selected_window_are_not_subtracted() {
    let book = crate::compile(vec![Source::new(
        "selected.ax",
        "base USD\nentity ann\naccount checking\ncontract fee with ann\n  10 USD monthly on 1 into checking\n  from 2026-01-01\n  due 5d\nopening 2026-01-01\n  checking 0 USD\nopening 2026-03-01\n  checking 0 USD\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let ids: Vec<_> = Selection::all(&book)
        .indexed()
        .filter(|(_, event)| event.day >= day("2026-03-01"))
        .map(|(id, _)| id)
        .collect();
    let selected = Selection::from_ids(&book, &ids);
    assert_eq!(selected.observation_start(), Some(day("2026-03-01")));
    let at = day("2026-04-30");
    let (mut fold, _) =
        prepare_controlled(&book, selected, at, &[], None, false, axiom_syntax::Never);
    // Existing canonical issuance can predate the diagnostic observation window.
    fold.claim_missed(0, day("2026-01-01"), day("2026-01-17"))
        .unwrap();
    fold.execute(selected.iter(), at, false, true, &mut ());
    assert_eq!(fold.state.run.claims.len(), 3);
    assert_eq!(fold.state.memory.progress[0].missed, 2);
    fold.monitor();
    assert!(
        !fold
            .state
            .run
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Missed)
    );
    continuation_tests::assert_provenance(&book, &fold.state.run);
    for selected in [selected, Selection::all(&book).prefix(0)] {
        let run = selected.evaluate(at);
        assert!(!run.diagnostics.iter().any(|d| d.code == Code::Missed));
        continuation_tests::assert_provenance(&book, &run);
    }
}

#[test]
fn negative_receivable_parcels_cannot_warn_through_absolute_remaining() {
    let book = crate::compile(vec![Source::new(
        "negative.ax",
        "base USD\nentity ann\n2026-01-02 ann owes me 1 USD due 2026-02-01\n",
    )]);
    let at = day("2026-02-02");
    let (mut fold, _) = prepare_controlled(
        &book,
        Selection::all(&book),
        at,
        &[],
        None,
        false,
        axiom_syntax::Never,
    );
    fold.execute(book.events.iter(), at, false, true, &mut ());
    let claim = &fold.state.run.claims[0];
    assert!(claim.terms(&book, &fold.state.run).unwrap().due.unwrap() < at);
    let parcel = claim.parcel.index();
    // land() only attaches positive receivables today. Guard the projection
    // directly against future producers or invalid externally modified parcels.
    fold.state.run.parcels.quantity[parcel] = -Money::ONE;
    assert_eq!(
        fold.state.run.claims[0].remaining(&fold.state.run),
        Money::ONE
    );
    fold.report_overdue();
    assert!(
        !fold
            .state
            .run
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Overdue)
    );
}

#[test]
fn no_stream_monitor_expires_carries_without_scanning_claims() {
    let book = crate::compile(vec![Source::new(
        "no-stream.ax",
        "base USD\nentity ann\n2026-01-02 ann owes me 1 USD due 2026-02-01\n2026-01-03 ann owes me 2 USD due 2026-02-01\n",
    )]);
    let polls = AtomicUsize::new(0);
    let count = || {
        polls.fetch_add(1, Ordering::Relaxed);
        false
    };
    let control = axiom_syntax::Cancellation::new(&count);
    let at = day("2026-02-02");
    let (mut fold, _) =
        prepare_controlled(&book, Selection::all(&book), at, &[], None, false, &control);
    fold.execute(book.events.iter(), at, false, true, &mut ());
    assert_eq!(fold.state.run.claims.len(), 2);
    polls.store(0, Ordering::Relaxed);
    fold.monitor();
    assert_eq!(polls.load(Ordering::Relaxed), 0);
    fold.report_overdue();
    assert_eq!(
        fold.state
            .run
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::Overdue)
            .count(),
        2
    );
}
