use axiom_kernel::*;
#[global_allocator]
static ALLOC: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;

#[test]
fn dated_membership_and_legal_containment_reads_allocate_nothing() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "closure.ax",
            include_str!("fixtures/member-projection/closure.ax"),
        )],
        "2026-02-01".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let book = snapshot.book();
    let index = book.governance();
    let family = book.names().get("family").unwrap();
    let other = book.names().get("other").unwrap();
    let branch = book.names().get("branch").unwrap();
    let jo = book.names().get("jo").unwrap();
    let checking = book.names().get("checking").unwrap();
    let early = "2026-01-19".parse().unwrap();
    let late = "2026-01-20".parse().unwrap();
    #[cfg(feature = "parallel")]
    rayon::broadcast(|_| ());
    let region = stats_alloc::Region::new(ALLOC);
    for _ in 0..1000 {
        assert!(index.is_member_of(jo, jo, late));
        assert!(index.is_member_of(jo, family, early));
        assert!(!index.is_member_of(jo, family, late));
        assert!(index.is_member_of(jo, other, late));
        assert!(!index.is_member_of(branch, other, late));
        assert!(!index.is_member_of(other, family, late));
        assert!(book.contains(family, checking, early));
        assert!(!book.contains(family, checking, late));
        assert!(book.contains(other, checking, late));
        assert!(book.contains(checking, checking, late));
    }
    let stats = region.change();
    assert_eq!(
        (
            stats.allocations,
            stats.reallocations,
            stats.bytes_allocated
        ),
        (0, 0, 0)
    );
}
