use super::*;

fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn compile_book(text: &str) -> Book {
    let book = crate::compile(vec![Source::new("returns.ax", text)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    book
}
fn run(book: &Book, at: &str) -> Run {
    let run = crate::evaluate(book, day(at));
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    source_proof::assert_provenance(book, &run);
    run
}
fn balance(book: &Book, run: &Run, account: &str) -> Money {
    run.balance(book.names.get(account).unwrap(), book.base, run.at)
}
const BASE: &str = "use std\nbase USD\nentity me : person\nentity shop\nentity issuer\naccount checking : bank\nopening 2026-01-01\n  checking 1000 USD\n";

#[test]
fn returned_derivations_keep_original_amounts_and_actual_return_dates() {
    let book = compile_book(&format!(
        "{BASE}param rebate\n  2026 2%\n  2027 9%\nkind rewards : credit-card\n  also issuer -> self rebate[year] of amount\naccount visa : rewards\n2026-01-05 visa -> shop 100 USD ^purchase\n2027-01-20 ^purchase returned\n"
    ));
    let run = run(&book, "2027-01-31");
    assert_eq!(balance(&book, &run, "visa"), Money::ZERO);
    let reversals: Vec<_> = run
        .postings
        .iter()
        .filter_map(|post| match post.cause {
            PostingCause::Reversed(original) => Some((post, PostId(original.get() as usize - 1))),
            _ => None,
        })
        .collect();
    assert_eq!(reversals.len(), 1);
    let (returned, original) = reversals[0];
    assert_eq!(returned.day, day("2027-01-20"));
    assert_eq!(
        returned.outgoing(&run).known().unwrap().value,
        Money::from(2)
    );
    assert_eq!(returned.provenance, run.postings[original.0].provenance);
    assert_eq!(
        run.original_motion(&book, PostId(run.postings.len() - 1))
            .id,
        original
    );
    assert_eq!(run.payments.len(), 1, "derivations do not invent payments");
}

#[test]
fn same_step_distinguishes_parents_and_reverses_cascades_in_emission_order() {
    let book = compile_book(&format!(
        "{BASE}entity tax-office\naccount visa : credit-card\n  law reward\n    on flow\n    when to == shop\n    derive issuer -> self 2% of amount\n  law withheld\n    on flow\n    when from == issuer\n    derive self -> tax-office 10% of amount\n2026-01-05 visa -> shop 100 USD ^one\n2026-01-06 visa -> shop 50 USD ^two\n2026-01-20 ^one returned\n"
    ));
    let before = run(&book, "2026-01-10");
    let after = run(&book, "2026-01-31");
    assert_eq!(balance(&book, &after, "visa"), "-49.1".parse().unwrap());
    let derived: Vec<_> = before
        .postings
        .iter()
        .enumerate()
        .filter(|(_, post)| matches!(post.cause, PostingCause::Derived(_)))
        .collect();
    assert_eq!(derived.len(), 4);
    assert_ne!(derived[0].1.provenance, derived[2].1.provenance);
    let reversed: Vec<_> = after
        .postings
        .iter()
        .filter_map(|post| match post.cause {
            PostingCause::Reversed(original) => Some(original.get() as usize - 1),
            _ => None,
        })
        .collect();
    assert_eq!(reversed, vec![derived[0].0, derived[1].0]);
}

#[test]
fn pending_settlement_rounding_and_repeated_return_cycles_use_actual_children() {
    let book = compile_book(&format!(
        "{BASE}kind rewards : credit-card\n  also issuer -> self 2% of amount\naccount visa : rewards\n2026-01-05 visa -> shop (1 USD) ^purchase\n2026-01-06 ^purchase settled 0.25 USD\n2026-01-07 ^purchase settled 0.25 USD\n2026-01-10 ^purchase returned\n2026-01-11 ^purchase settled 0.5 USD\n2026-01-20 ^purchase returned\n"
    ));
    let run = run(&book, "2026-01-31");
    assert_eq!(balance(&book, &run, "visa"), Money::ZERO);
    assert_eq!(
        run.postings
            .iter()
            .filter(|post| matches!(post.cause, PostingCause::Derived(_)))
            .count(),
        3
    );
    assert_eq!(
        run.postings
            .iter()
            .filter(|post| matches!(post.cause, PostingCause::Reversed(_)))
            .count(),
        3
    );
    assert_eq!(run.payments[0].remaining(), Money::ONE);
    assert_eq!(run.payments[0].settled(), Money::ZERO);
}

#[test]
fn derived_claim_settlements_are_reopened_without_extra_payment_state() {
    let book = compile_book(&format!(
        "{BASE}entity client\naccount savings : bank\nlaw extra\n  on flow\n  when to == checking\n  derive client -> savings 10 USD\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-03 client -> checking 100 USD ^payment\n2026-01-05 ^payment returned\n"
    ));
    let run = run(&book, "2026-01-31");
    assert_eq!(balance(&book, &run, "checking"), Money::from(1000));
    assert_eq!(balance(&book, &run, "savings"), Money::ZERO);
    assert_eq!(run.claims[0].remaining(&run), Money::from(300));
    assert_eq!(run.payments.len(), 1);
}

#[test]
fn a_local_return_keeps_the_other_source_and_early_returns_create_no_children() {
    let source = format!(
        "{BASE}entity other\nkind rewards : credit-card\n  also issuer -> self 2% of amount\naccount visa : rewards\n2026-01-05 visa -> 150 USD ^batch\n  -> shop 100 USD ^one\n  -> other 50 USD ^two\n2026-01-20 ^one returned\n"
    );
    let book = compile_book(&source);
    let before = run(&book, "2026-01-10");
    let after = run(&book, "2026-01-31");
    assert_eq!(balance(&book, &after, "visa"), Money::from(-49));
    let original = after
        .postings
        .iter()
        .find_map(|post| match post.cause {
            PostingCause::Reversed(original) => Some(PostId(original.get() as usize - 1)),
            _ => None,
        })
        .unwrap();
    assert_eq!(
        before.postings[original.0].provenance,
        after.postings[original.0].provenance
    );
    let SourceRef::Instance(instance) = after.postings[original.0].provenance else {
        panic!("actual rule invocation")
    };
    let SourceRef::Posting(parent) = after.source_instances[instance.index()].parent else {
        panic!("actual parent")
    };
    assert!(
        after
            .source_codes(&book, after.postings[parent.get() as usize - 1].provenance)
            .contains(&book.names.get("^one").unwrap())
    );
    assert_eq!(
        after
            .postings
            .iter()
            .filter(|post| matches!(post.cause, PostingCause::Reversed(_)))
            .count(),
        1
    );
    let early =
        compile_book(&source.replace("2026-01-20 ^one returned", "2026-01-04 ^batch returned"));
    let early = run(&early, "2026-01-31");
    assert!(early.postings.is_empty());
    assert!(early.source_instances.is_empty());
}

#[test]
fn reversal_keeps_legal_count_guard_and_check_occasions() {
    let book = compile_book(&format!(
        "{BASE}kind rewards : credit-card\n  also issuer -> self 2% of amount\naccount visa : rewards\n  law observed\n    on flow\n    when value(amount, USD) > 0 USD\n    count 1 USD as visits\n    require value(amount, USD) <= 100 USD\n2026-01-05 visa -> shop 100 USD ^purchase\n2026-01-20 ^purchase returned\n"
    ));
    let run = run(&book, "2026-01-31");
    let visits: Vec<_> = run
        .effects
        .iter()
        .filter(|effect| effect.kind == EffectKind::Count)
        .collect();
    assert_eq!(
        visits.len(),
        4,
        "source, reward and both legal return occasions remain"
    );
    assert_eq!(
        visits
            .iter()
            .filter(|effect| effect.occurred == day("2026-01-20"))
            .count(),
        2
    );
    assert_eq!(balance(&book, &run, "visa"), Money::ZERO);
}

#[test]
fn foreign_derived_quantities_and_basis_survive_a_changed_return_quote() {
    let book = compile_book(&format!(
        "{BASE}account euros : bank\n2026-01-01 EUR = 2 USD\n2026-01-15 EUR = 3 USD\naccount visa : credit-card\n  law reward\n    on flow\n    when to == shop\n    derive issuer -> euros 1 EUR\n2026-01-05 visa -> shop 100 USD ^purchase\n2026-01-20 ^purchase returned\n"
    ));
    let before = run(&book, "2026-01-10");
    let after = run(&book, "2026-01-31");
    let euros = book.names.get("euros").unwrap();
    let eur = book.names.get("EUR").unwrap();
    assert_eq!(after.balance(euros, eur, after.at), Money::ZERO);
    let reverse = after
        .postings
        .iter()
        .find(|post| matches!(post.cause, PostingCause::Reversed(_)))
        .unwrap();
    assert_eq!(
        reverse.outgoing(&after).known().unwrap(),
        Quantity::new(Money::ONE, eur)
    );
    assert_eq!(
        reverse.basis,
        before
            .positions
            .iter()
            .find(|position| position.key.place == Place::Account(euros))
            .unwrap()
            .balance
            * Money::from(2)
    );
}

#[test]
fn failed_and_cancelled_returns_restore_scoped_cause_and_all_primary_state() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct StopAfter {
        calls: AtomicUsize,
        limit: usize,
    }
    impl axiom_syntax::Control for StopAfter {
        fn cancelled(&self) -> bool {
            self.calls.fetch_add(1, Ordering::Relaxed) >= self.limit
        }
    }
    let source = format!(
        "{BASE}account savings : bank\naccount visa : credit-card\n  law reward\n    on flow\n    when to == shop\n    derive issuer -> savings 2 USD\n2026-01-05 visa -> shop 100 USD ^purchase\n2026-01-20 ^purchase returned\n"
    );
    let book = compile_book(&source);
    let base = Continuation::new(&book, day("2026-01-10"), day("2026-01-31"), &[]).fold;
    let returned = book
        .events
        .iter()
        .find(|event| event.action == Action::Returned)
        .unwrap();
    let expected = format!("{:?}", base.state.run);
    let mut cancelled_after_motion = false;
    for limit in 0..80 {
        let control = StopAfter {
            calls: AtomicUsize::new(0),
            limit,
        };
        let mut fold = Fold {
            book: &book,
            selected: base.selected,
            state: base.state.clone(),
            control: &control,
        };
        let mark = fold.checkpoint();
        let _ = fold.event(returned);
        assert!(fold.state.memory.returning.is_none());
        cancelled_after_motion |= control.calls.load(Ordering::Relaxed) > limit
            && fold
                .state
                .run
                .postings
                .iter()
                .any(|post| matches!(post.cause, PostingCause::Reversed(_)));
        fold.rollback(mark);
        assert_eq!(format!("{:?}", fold.state.run), expected);
    }
    assert!(
        cancelled_after_motion,
        "cancellation reached an accepted derived reversal"
    );
    let failing = compile_book(&source.replace(
        "2026-01-20 ^purchase returned",
        "2026-01-15 savings ends\n2026-01-20 ^purchase returned",
    ));
    let mut fold = Continuation::new(&failing, day("2026-01-16"), day("2026-01-31"), &[]).fold;
    let returned = failing
        .events
        .iter()
        .find(|event| event.action == Action::Returned)
        .unwrap();
    let before = format!("{:?}", fold.state.run);
    let mark = fold.checkpoint();
    assert!(fold.event(returned).is_err());
    assert!(fold.state.memory.returning.is_none());
    fold.rollback(mark);
    assert_eq!(format!("{:?}", fold.state.run), before);
}
