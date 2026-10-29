use super::*;
use std::hash::{BuildHasher, Hasher};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default)]
struct Collisions;
struct Zero;
impl Hasher for Zero {
    fn finish(&self) -> u64 {
        0
    }
    fn write(&mut self, _: &[u8]) {}
}
impl BuildHasher for Collisions {
    type Hasher = Zero;
    fn build_hasher(&self) -> Zero {
        Zero
    }
}
fn empty() -> Book {
    compile(vec![Source::new("book.ax", "base USD\n")])
}

#[test]
fn collisions_resize_and_exact_source_bytes_preserve_every_id() {
    let mut book = empty();
    let mut ids = ExpressionIds::<Collisions>::default();
    let mut sources: Vec<_> = (0..1024).map(|i| format!("{i} + 1")).collect();
    sources.extend(
        [
            "1+1",
            "1 + 1 ",
            "\"🦀\"",
            "\"\\ud83e\\udd80\"",
            "alice 50%, bob 50%",
            "alice, if true nope",
            "broken(",
            "if true then",
        ]
        .into_iter()
        .map(str::to_owned),
    );
    let first = book.expressions().len();
    let handles: Vec<_> = sources
        .iter()
        .map(|text| intern_expression(&mut book, &mut ids, text, &Never))
        .collect();
    assert_eq!(book.expressions().len(), first + sources.len());
    for _ in 0..3 {
        for (text, id) in sources.iter().zip(&handles).rev() {
            assert_eq!(intern_expression(&mut book, &mut ids, text, &Never), *id);
            assert_eq!(book.expression_text(*id), text);
        }
    }
    assert!(book.expression(*handles.last().unwrap()).program().is_err());
}

#[test]
fn ordinary_resize_rehashes_canonical_sources_after_arena_growth() {
    let mut book = empty();
    let mut ids: ExpressionIds = ExpressionIds::default();
    let handles: Vec<_> = (0..4096)
        .map(|i| {
            let text = format!("{i} USD");
            let id = intern_expression(&mut book, &mut ids, &text, &Never);
            (text, id)
        })
        .collect();
    for (text, id) in handles
        .iter()
        .step_by(7)
        .chain(handles.iter().rev().step_by(11))
    {
        assert_eq!(intern_expression(&mut book, &mut ids, text, &Never), *id);
        assert_eq!(book.expression_text(*id), text);
    }
}

#[test]
fn abandoned_entries_and_cached_errors_do_not_publish_a_dangling_id() {
    struct NoCreation;
    impl Control for NoCreation {
        fn cancelled(&self) -> bool {
            panic!("cached input was compiled again")
        }
    }
    let mut book = empty();
    let mut ids: ExpressionIds = ExpressionIds::default();
    let before = book.expressions().len();
    {
        let entry = ids.entry(&book, "1 + 2");
        assert!(matches!(entry, Entry::Vacant(_)));
    }
    assert_eq!(book.expressions().len(), before);
    for text in ["1 + 2", "if true then"] {
        let id = intern_expression(&mut book, &mut ids, text, &Never);
        assert_eq!(
            intern_expression(&mut book, &mut ids, text, &NoCreation),
            id
        );
        assert_eq!(book.expression_text(id), text);
    }
}

#[test]
fn cancelled_builds_are_discarded_and_the_next_build_is_independent() {
    let text = format!(
        "base USD\naccount checking\n{}",
        "2026-01-01 checking (1 USD + 2 USD) -> client\n".repeat(300)
    );
    for after in [0, 17, 100, 1000, 10000] {
        let calls = AtomicUsize::new(0);
        let stop = || calls.fetch_add(1, Ordering::Relaxed) >= after;
        let control = axiom_syntax::Cancellation::new(&stop);
        assert!(compile_controlled(vec![Source::new("book.ax", text.clone())], &control).is_err());
        let book = compile(vec![Source::new("book.ax", text.clone())]);
        assert!(
            book.diagnostics().is_empty(),
            "{:?}",
            book.diagnostics().first()
        );
        assert_eq!(book.events().len(), 300);
        assert_eq!(
            book.expressions()
                .filter(|expression| expression.source() == "(1 USD + 2 USD)")
                .count(),
            1
        );
    }
}

#[test]
fn duplicate_sources_keep_one_program_and_each_authored_binding() {
    let book = compile(vec![
        Source::new(
            "a.ax",
            "base USD\naccount first\n  select fifo\n2026-01-01 first (1 USD + 2 USD) -> client\n",
        ),
        Source::new(
            "b.ax",
            "account second\n  select fifo\n2026-01-02 second (1 USD + 2 USD) -> client\n",
        ),
    ]);
    assert!(
        book.diagnostics().is_empty(),
        "{:?}",
        book.diagnostics().first()
    );
    assert_eq!(
        book.expressions()
            .filter(|expression| expression.source() == "(1 USD + 2 USD)")
            .count(),
        1
    );
    assert_eq!(book.events().len(), 2);
    let units: Vec<_> = book
        .references()
        .iter()
        .filter(|reference| {
            reference.binding() == book.names().get("USD").map(Binding::Global)
                && reference.location.span.start > 20
        })
        .collect();
    assert!(units.iter().any(|reference| reference.location.file == 0));
    assert!(units.iter().any(|reference| reference.location.file == 1));
}

#[test]
fn caller_arena_restores_failed_parses_and_preserves_expression_local_nodes() {
    let book = empty();
    let mut arena = crate::expr::Arena::default();
    let first = arena
        .parse("7 + 2", crate::expr::ParseMode::Expression, &Never)
        .unwrap()
        .0;
    let mark = arena.mark();
    assert!(
        arena
            .parse("1 + 2 +", crate::expr::ParseMode::Expression, &Never)
            .is_err()
    );
    assert_eq!(arena.mark(), mark);
    let second = arena
        .parse("8 + 3", crate::expr::ParseMode::Expression, &Never)
        .unwrap()
        .0;
    assert!(second.nodes.start > first.nodes.start);
    assert_eq!(first.root, second.root);
    for text in [
        "peak(water, month)",
        "open(^invoice)",
        "resident.lives is US",
    ] {
        assert!(
            arena
                .parse(text, crate::expr::ParseMode::Expression, &Never)
                .is_ok(),
            "{text}"
        );
    }

    assert_eq!(
        arena
            .program(&first, "7 + 2")
            .evaluate(&crate::expr::Constant(&book))
            .unwrap()
            .integer()
            .unwrap(),
        9
    );
    assert_eq!(
        arena
            .program(&second, "8 + 3")
            .evaluate(&crate::expr::Constant(&book))
            .unwrap()
            .integer()
            .unwrap(),
        11
    );
}

#[test]
fn duplicate_prefixes_keep_only_the_canonical_nodes() {
    let source = |count| {
        Source::new(
            "book.ax",
            format!(
                "base USD\naccount checking\nentity client\n{}",
                "2026-01-01 checking (1 USD + 2 USD) -> client\n".repeat(count)
            ),
        )
    };
    let first = compile(vec![source(1)]);
    let repeated = compile(vec![source(100)]);
    assert!(first.diagnostics.is_empty(), "{:?}", first.diagnostics);
    assert!(
        repeated.diagnostics.is_empty(),
        "{:?}",
        repeated.diagnostics
    );
    assert_eq!(first.expressions.len(), repeated.expressions.len());
    assert_eq!(first.code.mark(), repeated.code.mark());
}

#[test]
#[cfg(target_pointer_width = "64")]
fn primary_expression_layouts_keep_small_owners_and_borrowed_callbacks() {
    use crate::expr::{Expression, Program, ProgramView, TemporalRead};
    assert_eq!(size_of::<Program>(), 48);
    assert_eq!(size_of::<Expression>(), 48);
    assert_eq!(size_of::<ProgramView<'_>>(), 40);
    assert_eq!(size_of::<TemporalRead<'_, '_>>(), 24);
    assert_eq!(size_of::<InputBinding>(), 12);
    assert_eq!(size_of::<crate::expr::Record>(), 40);
    assert_eq!(size_of::<crate::expr::Error>(), 24);
    assert_eq!(
        size_of::<Result<crate::expr::Parsed, crate::expr::Error>>(),
        24
    );
    assert_eq!(size_of::<crate::expr::NameUse<'_, '_>>(), 40);
    assert_eq!(size_of::<crate::expr::CallUse<'_>>(), 40);
}
