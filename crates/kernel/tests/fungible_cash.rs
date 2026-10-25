use axiom_kernel::{Snapshot, Source};

#[test]
fn cash_full_spends_preserve_the_existing_basis_decimal_representation() {
    for (source, expected) in [
        (include_str!("fixtures/fungible-cash-basis-scale.ax"), "20"),
        (
            include_str!("fixtures/fungible-cash-basis-scale-partial.ax"),
            "15",
        ),
        (
            include_str!("fixtures/fungible-cash-basis-scale-split.ax"),
            "40.00",
        ),
        (
            include_str!("fixtures/fungible-cash-zero-scale-split.ax"),
            "20",
        ),
    ] {
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(
            snapshot
                .run()
                .postings
                .last()
                .unwrap()
                .basis(snapshot.run())
                .unwrap()
                .to_string(),
            expected
        );
        assert!(snapshot.run().parcels.quantity.is_empty());
    }
}
