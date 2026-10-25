use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

struct StopInsideExpression(AtomicUsize);
impl axiom_syntax::Control for StopInsideExpression {
    fn cancelled(&self) -> bool {
        self.0.fetch_add(1, Ordering::Relaxed) >= 2
    }
}

#[test]
fn ordinary_when_checks_control_after_its_expression_has_started() {
    let book = crate::compile(vec![Source::new(
        "when-control.ax",
        "base USD\nentity merchant\naccount checking\n  law guard\n    on out\n    when value(amount, USD) > 100 USD\n    count 1 USD as unreachable\n",
    )]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    let checking = book.names.get("checking").unwrap();
    let binding = book.governance.places[&(Trigger::Out, checking)][0];
    let at = "2026-01-02".parse().unwrap();
    let mut event = Event::at(
        at,
        checking,
        Action::Transfer,
        Location::default(),
        Anchor([7; 16]),
    );
    event.to = book.names.get("merchant").unwrap();
    event.quantity = Some(Quantity::new(Money::ONE, book.base));
    let frame = RuleFrame::new(
        binding,
        Occasion {
            at: OccasionAt::Motion(Place::Account(checking)),
            event: 0,
            anchor: event.anchor,
            gain: Some(Money::ZERO),
            realized: None,
            amount: Amount::Known(event.quantity.unwrap()),
            depth: 0,
        },
        None,
    );
    // Build outside the controlled operation. With no temporal watches and a
    // false guard there is exactly one outer-loop poll. The next two polls
    // must be the root and child of the started expression, not a later step.
    let base = Continuation::new(&book, "2026-01-01".parse().unwrap(), at, &[]).fold;
    assert!(base.state.memory.watches.is_none());
    let control = StopInsideExpression(AtomicUsize::new(0));
    let mut fold = Fold {
        book: base.book,
        selected: base.selected,
        state: base.state,
        control: &control,
    };
    fold.apply_rule(
        &frame,
        RuleRead {
            event: &event,
            motion: None,
            before: None,
        },
        &mut Vec::new(),
        &mut Vec::new(),
        Evaluation::Commit,
    )
    .unwrap();
    assert_eq!(control.0.load(Ordering::Relaxed), 3);
    assert_eq!(fold.state.run.diagnostics.len(), 1);
    assert!(fold.state.run.effects.is_empty());
}
