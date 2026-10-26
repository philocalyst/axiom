use axiom_kernel::{Cadence, Day, Landing, calendar_days};

#[global_allocator]
static ALLOCATOR: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

#[test]
fn seeking_cloning_and_consuming_calendars_need_no_heap_storage() {
    let annual = [Landing::Annual { month: 4, day: 15 }];
    for (on, expected) in [(&[][..], 3_652_059), (&annual[..], 9_999)] {
        let region = stats_alloc::Region::new(ALLOCATOR);
        let dates = calendar_days(Cadence::Days(1), on, Day::MIN, Day::MIN, Day::MAX);
        let first = dates.clone().next();
        let count = std::hint::black_box(dates).count();
        let allocations = region.change();

        assert!(first.is_some());
        assert_eq!(count, expected);
        assert_eq!(allocations.allocations, 0);
        assert_eq!(allocations.reallocations, 0);
        assert_eq!(allocations.deallocations, 0);
    }
}
