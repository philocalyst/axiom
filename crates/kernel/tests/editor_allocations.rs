use axiom_kernel::editor::argument_expectation;
use axiom_syntax::Document;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

#[test]
fn ordinary_nested_call_expectations_need_no_request_heap_storage() {
    let text = "count max(1 USD, min(2 USD, value(3 USD, ";
    let document = Document::parse(text);
    let measured = Region::new(ALLOCATOR);
    for _ in 0..2_000 {
        assert!(black_box(argument_expectation(&document, text.len())).is_some());
    }
    let changes = measured.change();
    assert_eq!(changes.allocations, 0);
    assert_eq!(changes.reallocations, 0);
    assert_eq!(changes.deallocations, 0);
}
