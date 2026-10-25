use axiom_kernel::*;

#[test]
fn one_invocation_keeps_before_inventory_and_reads_new_tallies_after_each_effect() {
    let source = "base USD\nentity merchant\naccount checking\n  law observe\n    on out\n    when self.balance == 100 USD\n    let previous = tally(paid)\n    count 10 USD as paid\n    let current = tally(paid)\n    count current - previous as difference\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking -> merchant 10 USD\n";
    let s = Snapshot::new(
        vec![Source::new("invocation.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    for line in ["paid", "difference"] {
        assert_eq!(
            s.run().counted(s.book().names().get(line).unwrap(), 2026),
            Some(Money::from(10)),
            "{line}"
        );
    }
    assert_eq!(
        s.run().balance(
            s.book().names().get("checking").unwrap(),
            s.book().base(),
            s.at()
        ),
        Money::from(90)
    );
}
