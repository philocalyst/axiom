use axiom_kernel::{Money, Snapshot, Source};

#[test]
fn base_cash_splits_keep_face_basis_and_foreign_splits_keep_historical_cost() {
    for (unit, transferred, disposed, gain) in [
        ("USD", Money::from(50), Money::from(25), Money::ZERO),
        (
            "EUR",
            Money::from(25),
            Money::new(125, 1),
            Money::new(125, 1),
        ),
    ] {
        let source = format!(
            "base USD\naccount checking : bank\naccount savings : bank\nentity vendor\n2025-12-31 EUR = 1 USD\nopening 2026-01-01\n  checking 100 {unit} basis 100 USD\n2026-01-02 {unit} split 2 for 1\n2026-01-03 checking -> savings 50 {unit}\n2026-01-04 checking -> vendor 25 {unit}\n"
        );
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
            snapshot.run().postings[0].basis(snapshot.run()).unwrap(),
            transferred
        );
        assert_eq!(
            snapshot.run().postings[1].basis(snapshot.run()).unwrap(),
            disposed
        );
        assert_eq!(
            snapshot
                .run()
                .realizations
                .iter()
                .map(|row| row.gain.unwrap())
                .sum::<Money>(),
            gain
        );
    }
}
