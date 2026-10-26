use axiom_kernel::{
    Snapshot, Source,
    query::{Query, View},
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System;

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

// This integration binary has one test, so its allocation regions cannot overlap.
#[test]
fn filtering_measure_facts_adds_no_allocations_to_a_money_only_result() {
    let source = "base USD\naccount checking\nentity outside\npurpose zork : spending\nopening 2026-01-01\n  checking 100 USD\n2026-04-01 checking -> outside 1 USD #zork\n";
    let make = |extra: &str| {
        let snapshot = Snapshot::new(
            vec![Source::new("alloc.ax", format!("{source}{extra}"))],
            "2026-04-10".parse().unwrap(),
        );
        assert!(!snapshot.run().has_errors());
        snapshot
    };
    let plain = make("");
    let earlier_measure = make("2026-03-04 me worked 6 HR #zork\n");
    let query = Query {
        view: View::Flow,
        from: Some("2026-04-01".parse().unwrap()),
        ..Query::default()
    };
    let measured = |snapshot: &Snapshot| {
        let region = Region::new(ALLOC);
        let table = snapshot.query(&query);
        let stats = region.change();
        assert_eq!(table.columns, ["Purpose", "Amount"]);
        (
            stats.allocations,
            stats.reallocations,
            stats.bytes_allocated,
        )
    };
    assert_eq!(measured(&plain), measured(&earlier_measure));
}
