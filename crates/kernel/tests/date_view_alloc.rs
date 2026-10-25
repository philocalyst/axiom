use axiom_kernel::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;
#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;
#[test]
fn constructing_a_dated_value_clones_no_source_and_allocates_nothing() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            include_str!("fixtures/date-views.ax"),
        )],
        "2026-01-31".parse().unwrap(),
    );
    let day = "2026-02-15".parse().unwrap();
    let region = Region::new(ALLOC);
    let dated = snapshot.on(day);
    let stats = region.change();
    assert_eq!(
        (
            stats.allocations,
            stats.reallocations,
            stats.bytes_allocated
        ),
        (0, 0, 0)
    );
    assert!(std::ptr::eq(dated.book(), snapshot.book()));
    assert_eq!(dated.revision().as_ptr(), snapshot.revision().as_ptr());
}
