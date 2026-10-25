use super::*;
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn diagnostic(failure: &TrialError) -> &Diagnostic {
    match failure {
        TrialError::Blocked(diagnostic) | TrialError::Unavailable(diagnostic) => diagnostic,
    }
}
#[test]
fn a_year_end_withdrawal_precedes_its_pending_closing_and_rewinds() {
    let book = crate::compile(vec![Source::new(
        "book.ax",
        include_str!("../../tests/fixtures/available-tax.ax"),
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let at = day("2026-12-31");
    let mut branch = Continuation::open(&book, at, at);
    let ira = book.names.get("ira").unwrap();
    let mut draw = Event::at(
        at,
        ira,
        Action::Transfer,
        Location::default(),
        Anchor([7; 16]),
    );
    draw.to = book.names.get("checking").unwrap();
    draw.quantity = Some(Quantity::new(Money::from(10000), book.base));
    draw.mode = Mode::Planned;
    let tax = |run: &Run| {
        run.effects
            .iter()
            .filter(|e| e.kind == EffectKind::Owe)
            .map(|e| e.quantity.value)
            .sum::<Money>()
    };
    assert_eq!(branch.with_movement(None, tax).unwrap(), Money::ZERO);
    for _ in 0..3 {
        assert_eq!(
            branch.with_movement(Some(&draw), tax).unwrap(),
            Money::from(2000)
        );
        assert_eq!(
            branch.prefix().balance(ira, book.base, at),
            Money::from(10000)
        );
        assert_eq!(branch.with_movement(None, tax).unwrap(), Money::ZERO);
    }
}
#[test]
fn withdrawal_blocking_is_the_immediate_requirement_not_future_diagnostics() {
    for (trigger, blocked) in [("on out", true), ("each year", false)] {
        let source = format!(
            "base USD\nentity treasury\nentity employer\nkind retirement : asset\n  liquidity 30d\naccount checking : asset\naccount ira : retirement\n  law lock\n    {trigger}\n    require 1 == 0 \"locked\"\nopening 2026-01-01\n  checking 1 USD\n  ira 10 USD\n2026-01-05 checking <- employer 1 USD\n"
        );
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let at = day("2026-06-01");
        let mut branch = Continuation::open(&book, at, day("2026-12-31"));
        let mut draw = Event::at(
            at,
            book.names.get("ira").unwrap(),
            Action::Transfer,
            Location::default(),
            Anchor([8; 16]),
        );
        draw.to = book.names.get("checking").unwrap();
        draw.quantity = Some(Quantity::new(Money::from(10), book.base));
        draw.mode = Mode::Planned;
        for _ in 0..2 {
            let result = branch.with_movement(Some(&draw), |run| {
                assert!(run.diagnostics.iter().any(|d| d.message == "locked"));
            });
            assert_eq!(result.is_err(), blocked);
            if let Err(failure) = result {
                assert_eq!(diagnostic(&failure).message, "locked");
            }
        }
    }
}
#[test]
fn a_prior_failure_is_not_confused_with_a_trial_failure() {
    let source = "base USD\naccount checking\naccount reserve\naccount ira\n  law lock\n    on out\n    require 1 == 0 \"withdrawal lock\"\naccount other\n  law prior\n    on out\n    require 1 == 0 \"prior failure\"\nopening 2026-01-01\n  checking 1 USD\n  reserve 10 USD\n  ira 10 USD\n  other 1 USD\n2026-01-05 other -> checking 1 USD\n";
    let book = crate::compile(vec![Source::new("book.ax", source)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let at = day("2026-06-01");
    let mut branch = Continuation::open(&book, at, day("2026-12-31"));
    assert!(
        branch
            .prefix()
            .diagnostics
            .iter()
            .any(|d| d.message == "prior failure")
    );
    let mut draw = Event::at(
        at,
        book.names.get("ira").unwrap(),
        Action::Transfer,
        Location::default(),
        Anchor([9; 16]),
    );
    draw.to = book.names.get("checking").unwrap();
    draw.quantity = Some(Quantity::new(Money::from(10), book.base));
    draw.mode = Mode::Planned;
    for _ in 0..3 {
        let failure = branch.with_movement(Some(&draw), |_| ()).unwrap_err();
        assert_eq!(diagnostic(&failure).message, "withdrawal lock");
        assert_eq!(branch.prefix().diagnostics.len(), 1);
        assert_eq!(branch.prefix().diagnostics[0].message, "prior failure");
        assert_eq!(
            branch.prefix().balance(draw.from, book.base, at),
            Money::from(10)
        );
        let mut harmless = draw.clone();
        harmless.from = book.names.get("reserve").unwrap();
        assert!(branch.with_movement(Some(&harmless), |_| ()).is_ok());
        assert_eq!(branch.prefix().diagnostics.len(), 1);
        assert_eq!(
            branch.prefix().balance(harmless.from, book.base, at),
            Money::from(10)
        );
    }
}
#[test]
fn warnings_and_reparations_do_not_block_a_trial() {
    for check in [
        "warn 1 == 0 \"warning\"",
        "require 1 == 0 else owe 1 USD to treasury as fee",
    ] {
        let source = format!(
            "base USD\nentity treasury\nentity employer\naccount checking\naccount ira\n  law check\n    on out\n    {check}\nopening 2026-01-01\n  checking 1 USD\n  ira 10 USD\n2026-01-05 checking <- employer 1 USD\n"
        );
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let at = day("2026-06-01");
        let mut branch = Continuation::open(&book, at, day("2026-12-31"));
        let mut draw = Event::at(
            at,
            book.names.get("ira").unwrap(),
            Action::Transfer,
            Location::default(),
            Anchor([10; 16]),
        );
        draw.to = book.names.get("checking").unwrap();
        draw.quantity = Some(Quantity::new(Money::from(10), book.base));
        draw.mode = Mode::Planned;
        assert!(branch.with_movement(Some(&draw), |_| ()).is_ok());
    }
}
