use axiom_kernel::{Namespace, Snapshot, Sort, Source, Sym, forecast};
use std::sync::atomic::AtomicBool;

#[test]
fn preorder_follows_declarations_and_preserves_parent_membership() {
    let book = axiom_kernel::compile(vec![Source::new(
        "order.ax",
        "base USD\npurpose early : spending\npurpose descendant : early\npurpose gifts : spending\npurpose fees : spending\nkind younger : older\nkind older : asset\naccount checking : younger\n",
    )]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let rank = |text| {
        let name = book.names().get_in(Namespace::Purpose, text).unwrap();
        book.taxonomy()[&name].start
    };
    let order = ["spending", "early", "descendant", "gifts", "fees"].map(rank);
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]));

    // Parent walking is independent of the compiled interval representation.
    for definition in book.definitions().values() {
        for ancestor in book
            .definitions()
            .values()
            .filter(|ancestor| matches!(ancestor.sort, Sort::Kind | Sort::Purpose))
        {
            let mut current = definition.name;
            let mut expected = false;
            for _ in 0..=book.definitions().len() {
                if current == ancestor.name {
                    expected = true;
                    break;
                }
                let Some(parent) = book.definitions().get(&current).map(|d| d.kind) else {
                    break;
                };
                if parent == Sym(0) || parent == current {
                    break;
                }
                current = parent;
            }
            assert_eq!(
                book.is_a(definition.name, book.text(ancestor.name)),
                expected,
                "{} / {}",
                book.text(definition.name),
                book.text(ancestor.name)
            );
        }
    }
}

#[test]
fn seeded_categories_use_the_authored_preorder_including_the_root() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "order.ax",
            include_str!("fixtures/forecast-category-order.ax"),
        )],
        "2026-04-01".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let result = forecast::forecast(
        &snapshot,
        &forecast::Spec {
            until: "2026-05-31".parse().unwrap(),
            paths: 32,
            ..Default::default()
        },
        &AtomicBool::new(false),
    );
    assert_eq!(result.bands.len(), 3, "{:?}", result.diagnostics);
    assert_eq!(result.paths, 32);
    // Captured from the original reference executable with its fixed seed.
    for (band, expected) in result.bands[1..]
        .iter()
        .zip([["8278", "8403.67", "8548.67"], ["7825", "7995.67", "8197"]])
    {
        for (actual, expected) in [band.low, band.median, band.high].into_iter().zip(expected) {
            assert_eq!(actual, expected.parse().unwrap());
        }
    }
}
