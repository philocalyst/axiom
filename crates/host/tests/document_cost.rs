use axiom_input::document::preview_source;
use axiom_kernel::{Snapshot, Source};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

#[test]
fn proposal_borrows_an_unchanged_large_authored_document() {
    let inert = format!("//{}\n", "x".repeat(2 * 1024 * 1024));
    let snapshot = Snapshot::new(
        vec![
            Source::new(
                "book.ax",
                "commodity VTI\nsync quotes\n  read \"quotes.txt\"\n  into quotes.ax\n",
            ),
            Source::new("inert.ax", inert.as_str()),
        ],
        "2026-03-31".parse().unwrap(),
    );
    let outputs = vec!["2026-03-01 VTI = 2 USD\n".into()];
    // Warm common compiler/thread machinery outside the measured proposal.
    preview_source(&snapshot, "quotes", &outputs).unwrap();
    let region = Region::new(&ALLOCATOR);
    let proposal = preview_source(&snapshot, "quotes", &outputs).unwrap();
    let allocated = region.change().bytes_allocated;
    eprintln!(
        "proposal allocation: {allocated} bytes; unchanged authored document: {} bytes",
        inert.len()
    );
    assert_eq!(proposal.changes.len(), 1);
    assert_eq!(proposal.changes[0].path, "quotes.ax");
    assert!(
        allocated < inert.len() / 2,
        "a small edit must not copy the unchanged 2 MiB document: {allocated} bytes allocated"
    );
}
