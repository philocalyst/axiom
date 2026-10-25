use axiom_kernel::*;

#[test]
fn native_budget_reaches_unknown_future_support_after_a_successful_empty_window() {
    let source = "base USD\naccount checking\nentity insurer\npurpose future-premium : spending\n  budget 100 USD monthly\n2026-01-01 EUR = 2 USD\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking ? USD -> insurer 10 EUR #future-premium for 2026-02\n";
    let snapshot = |at: &str| {
        Snapshot::new(
            vec![Source::new("future-partial.ax", source)],
            at.parse().unwrap(),
        )
    };
    let january = snapshot("2026-01-31");
    assert!(
        january.book().diagnostics().is_empty(),
        "{:?}",
        january.book().diagnostics()
    );
    let rule = &january.book().rules()[0];
    let budget_errors = |snapshot: &Snapshot| {
        snapshot
            .run()
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.location == rule.location)
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>()
    };
    assert_eq!(budget_errors(&january), []);
    assert_eq!(january.run().limits.len(), 1);
    assert!(
        january
            .run()
            .limits
            .values()
            .all(|read| read.comparison.counted.value.is_zero())
    );
    let february = snapshot("2026-02-01");
    assert_eq!(budget_errors(&february), [Code::Inference]);
    assert!(
        february
            .run()
            .limits
            .values()
            .all(|read| read.day < "2026-02-01".parse().unwrap())
    );
}
