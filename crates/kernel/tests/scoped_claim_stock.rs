use axiom_kernel::{
    Money, Snapshot, Source,
    query::{Cell, Query, View},
};

const SOURCE: &str = "use std\nbase USD\nentity me\n  books accrual\nentity jordan\nentity ann\nentity bob\naccount owed : receivable\n  owner me 60%, jordan 40%\npurpose service-z : income\n2026-01-02 ann -> owed 0.01 USD #service-z ^a\n2026-01-03 bob -> owed 0.01 USD #service-z ^b\n";

#[test]
fn reports_allocate_the_shared_claim_tab_before_rounding() {
    let at = "2026-01-31".parse().unwrap();
    let snapshot = Snapshot::new(vec![Source::new("claims.ax", SOURCE)], at);
    assert!(
        snapshot.run().diagnostics.is_empty(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(snapshot.run().claims.len(), 2);
    for owner in ["me", "jordan"] {
        for view in [View::Balance, View::Timeline, View::Flow] {
            let table = snapshot.query(&Query {
                view,
                owner: Some(owner.into()),
                from: Some(at),
                until: Some(at),
                ..Query::default()
            });
            assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
            let amounts: Vec<_> = table
                .cells
                .iter()
                .filter_map(|cell| match cell {
                    Cell::Amount { value, .. } => Some(*value),
                    _ => None,
                })
                .collect();
            // Flow's cash window excludes January's earlier claims. Stock views
            // retain one cent for each owner rather than rounding each claim.
            if view == View::Flow {
                assert!(amounts.iter().all(Money::is_zero));
            } else {
                assert_eq!(amounts, [Money::new(1, 2)], "{owner} {view:?}");
            }
        }
        let flow = snapshot.query(&Query {
            view: View::Flow,
            owner: Some(owner.into()),
            ..Query::default()
        });
        assert!(flow.diagnostics.is_empty());
        let sum: Money = flow
            .cells
            .iter()
            .filter_map(|cell| match cell {
                Cell::Amount { value, .. } => Some(*value),
                _ => None,
            })
            .sum();
        assert_eq!(sum, Money::new(1, 2), "{owner}");
    }
}
