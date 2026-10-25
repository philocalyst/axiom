use axiom_kernel::{ledger::EffectKind, *};

fn counts(lines: &str) -> Vec<(String, Money)> {
    let source = format!(
        "base USD\nentity me\nentity vendor\nentity client\naccount checking\nlaw incoming\n  on in\n  count total(in, year) as in-seen\nlaw outgoing\n  on out\n  count total(out, year) as out-seen\nopening 2026-01-01\n  checking 100 USD\n{lines}"
    );
    let snapshot = Snapshot::new(
        vec![Source::new("physical.ax", source)],
        "2026-01-31".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
        .run()
        .effects
        .iter()
        .filter(|effect| effect.kind == EffectKind::Count)
        .map(|effect| {
            (
                snapshot.book().text(effect.purpose).to_owned(),
                effect.quantity.value,
            )
        })
        .collect()
}

#[test]
fn payable_creation_is_not_an_outgoing_asset_movement() {
    assert_eq!(
        counts("2026-01-02 me owes vendor 30 USD ^bill\n2026-01-03 checking -> vendor 10 USD\n"),
        vec![("out-seen".into(), Money::from(10))]
    );
}

#[test]
fn claim_creation_and_cash_collection_each_cross_the_owner_boundary_once() {
    assert_eq!(
        counts("2026-01-02 client owes me 30 USD ^invoice\n2026-01-03 checking <- client 10 USD\n"),
        vec![
            ("in-seen".into(), Money::from(30)),
            ("in-seen".into(), Money::from(40))
        ]
    );
}

#[test]
fn a_return_is_a_physical_receipt_and_keeps_the_original_outgoing_volume() {
    assert_eq!(
        counts("2026-01-02 checking -> vendor 10 USD ^paid\n2026-01-03 ^paid returned\n"),
        vec![
            ("out-seen".into(), Money::from(10)),
            ("out-seen".into(), Money::from(10)),
            ("in-seen".into(), Money::from(10))
        ]
    );
}
