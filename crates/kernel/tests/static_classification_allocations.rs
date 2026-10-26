use axiom_kernel::*;
use recognition::Piece;
use std::{cell::Cell, hint::black_box};
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

#[test]
fn public_static_and_borrowed_property_reads_allocate_nothing() {
    let book = compile(vec![Source::new(
        "axiom.ax",
        include_str!("fixtures/static-classification.ax"),
    )]);
    let run = evaluate(&book, "2026-03-31".parse().unwrap());
    let template = Cell::new(None);
    run.counted_pieces(&book, |piece| {
        template.set(Some(*piece));
        true
    })
    .for_each(drop);
    let template = template.get().unwrap();
    let names: Vec<_> = book.names().iter().map(|(name, _)| name).collect();
    let region = stats_alloc::Region::new(GLOBAL);
    for _ in 0..100 {
        for &name in &names {
            black_box(book.is_claim(black_box(name)));
            black_box(book.is_debt(black_box(name)));
            black_box(book.property(black_box(name), "claim"));
            black_box(book.properties(black_box(name)).len());
            black_box(
                Piece {
                    purpose: name,
                    ..template
                }
                .sign(&book),
            );
        }
    }
    assert_eq!(region.change().allocations, 0);
}
