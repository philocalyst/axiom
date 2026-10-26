use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn day(text: &str) -> Day {
    text.parse().unwrap()
}

#[test]
fn cancellation_during_residual_and_mutation_rewinds_claims_without_a_financial_fault() {
    const COUNT: usize = 4096;
    let mut source = String::from(
        "commodity ZZZ : security\n  precision 0\nentity ann\n2025-12-31 ZZZ = 1 USD\n",
    );
    for index in 0..COUNT {
        source.push_str(&format!("2026-01-01 ann owes me 3 ZZZ ^invoice-{index}\n"));
    }
    source.push_str("2026-01-10 ZZZ split 2 for 1\n");
    let book = crate::compile(vec![Source::new("cancel-split.ax", source.as_str())]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let split = book
        .events
        .partition_point(|event| event.day <= day("2026-01-09"));
    let selected = Selection::all(&book).prefix(split);
    let future = &book.events[split..];
    for (stop, during_mutation) in [(128, false), (COUNT + 128, true)] {
        let polls = AtomicUsize::new(0);
        let stop_after = AtomicUsize::new(usize::MAX);
        let callback =
            || polls.fetch_add(1, Ordering::Relaxed) >= stop_after.load(Ordering::Relaxed);
        let control = axiom_syntax::Cancellation::new(&callback);
        let mut branch = Continuation::capture_controlled(
            selected,
            day("2026-01-09"),
            day("2026-01-31"),
            future,
            true,
            true,
            &control,
        )
        .unwrap();
        polls.store(0, Ordering::Relaxed);
        stop_after.store(stop, Ordering::Relaxed);
        branch
            .fold
            .advance(future.iter(), day("2026-01-31"), true, true);
        assert!(
            branch.fold.state.run.diagnostics.is_empty(),
            "{:?}",
            branch.fold.state.run.diagnostics
        );
        let changed = branch
            .fold
            .state
            .run
            .claims
            .iter()
            .filter(|claim| claim.remaining(&branch.fold.state.run) != Money::from(3))
            .count();
        let work = polls.load(Ordering::Relaxed);
        assert!(axiom_syntax::Control::checkpoint(&control).is_err());
        assert!(work <= stop + 16, "stop={stop}, polls={work}");
        if during_mutation {
            assert!(changed > 0 && changed < COUNT, "{changed}");
        } else {
            assert_eq!(changed, 0);
        }
        branch.fold.rollback(branch.mark);
        let prefix = &branch.fold.state.run;
        assert!(prefix.diagnostics.is_empty());
        assert!(
            prefix
                .claims
                .iter()
                .all(|claim| claim.remaining(prefix) == Money::from(3))
        );
        assert_eq!(prefix.claim_remaining(0, day("2026-01-31")), Money::from(3));
        assert!(
            !prefix
                .histories
                .changes()
                .any(|change| change.step.day == day("2026-01-10"))
        );
        println!(
            "SPLIT_CANCEL components={COUNT} stop={stop} polls={work} changed_before_rewind={changed}"
        );
    }
    let snapshot = crate::Snapshot::new(
        vec![Source::new("cancel-split.ax", source)],
        day("2026-01-31"),
    );
    let polls = AtomicUsize::new(0);
    assert!(
        snapshot
            .try_run(&|| polls.fetch_add(1, Ordering::Relaxed) >= 128)
            .is_err()
    );
    let run = snapshot.run();
    assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
    assert_eq!(run.claims.len(), COUNT);
    assert!(
        run.claims
            .iter()
            .enumerate()
            .all(|(i, claim)| claim.remaining(run) == Money::from(6)
                && run.claim_remaining(i, day("2026-01-31")) == Money::from(6))
    );
}

#[test]
fn an_external_split_index_outside_the_book_is_rejected_without_mutation() {
    let book = crate::compile(vec![Source::new(
        "index.ax",
        "base USD\naccount checking : bank\nopening 2026-01-01\n  checking 100 USD\n",
    )]);
    let (mut fold, _) = prepare_controlled(
        &book,
        Selection::all(&book),
        day("2026-01-31"),
        &[],
        None,
        false,
        axiom_syntax::Never,
    );
    fold.advance(book.events.iter(), day("2026-01-09"), false, false);
    let event = Event::at(
        day("2026-01-10"),
        book.base,
        Action::Split(u32::MAX),
        Location::default(),
        Anchor::default(),
    );
    fold.advance(std::iter::once(&event), day("2026-01-31"), true, false);
    assert_eq!(fold.state.run.positions[0].balance, Money::from(100));
    assert_eq!(fold.state.run.diagnostics.len(), 1);
    assert_eq!(fold.state.run.diagnostics[0].code, Code::InvalidAmount);
}
