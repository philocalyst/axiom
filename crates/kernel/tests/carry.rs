use axiom_kernel::*;
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}
fn book(source: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("axiom.ax", source)], at.parse().unwrap())
}
fn clean(snapshot: &Snapshot) {
    assert!(
        !snapshot.run().has_errors(),
        "{:#?}",
        snapshot.run().diagnostics
    );
}
const POLICY: &str = "commodity VTI : security
  precision 3
kind broker : brokerage
  select fifo
  law wash
    on gain
    when gain < empty
    carry -gain to amount.unit within 30d
account checking : bank
account brokerage : broker
";

#[test]
fn prior_and_future_replacements_match_only_the_first_parcels_loss_once() {
    // Numerical port of fed4762 source_tests::wash_sale_*; the opening is moved
    // from Jan 1 to Jan 2 so both acquisition dates precede the opening.
    let source = include_str!("fixtures/wash-sale.ax");
    let snapshot = book(source, "2026-02-28");
    clean(&snapshot);
    let run = snapshot.run();
    assert_eq!(
        run.realizations
            .iter()
            .map(|slice| (
                slice.proceeds.unwrap(),
                slice.basis.unwrap(),
                slice.gain.unwrap()
            ))
            .collect::<Vec<_>>(),
        [
            (money("250"), money("270"), -money("20")),
            (money("250"), money("330"), -money("80")),
        ]
    );
    assert_eq!(
        run.adjustments
            .iter()
            .map(|adjustment| adjustment.amount.value)
            .collect::<Vec<_>>(),
        [money("10"), money("10")]
    );
    let unit = snapshot.book().names().get("VTI").unwrap();
    let lots: Vec<_> = run
        .parcels
        .live()
        .filter(|&at| run.positions[run.parcels.position[at] as usize].key.unit == unit)
        .collect();
    assert_eq!(lots.len(), 2);
    for at in lots {
        assert_eq!(run.parcels.quantity[at], money("2.5"));
        assert_eq!(run.parcels.basis(at).unwrap(), money("135"));
        assert!(run.parcels.metadata[at].status.wash_matched());
        assert_eq!(run.parcels.held_since[at].to_string(), "2026-01-01");
    }
    assert_eq!(run.pending_carries.len(), 1);
    let pending = run.pending_carries.values().next().unwrap();
    assert_eq!(
        (pending.quantity, pending.amount),
        (money("5"), money("80"))
    );
    assert!(book(source, "2026-03-07").run().pending_carries.is_empty());
}

#[test]
fn partial_matching_splits_only_the_matched_quantity_and_conserves_total_basis() {
    let source = format!(
        "{POLICY}opening 2026-01-01
  checking 2000 USD
  brokerage 5 VTI basis 550 USD since 2026-01-01
2026-01-20 checking -> brokerage 10 VTI @ 100 USD
2026-02-01 brokerage 5 VTI -> checking @ 100 USD
"
    );
    let snapshot = book(&source, "2026-02-02");
    clean(&snapshot);
    let run = snapshot.run();
    let unit = snapshot.book().names().get("VTI").unwrap();
    let lots: Vec<_> = run
        .parcels
        .live()
        .filter(|&at| run.positions[run.parcels.position[at] as usize].key.unit == unit)
        .collect();
    assert_eq!(lots.len(), 2);
    assert_eq!(
        lots.iter()
            .map(|&at| run.parcels.quantity[at])
            .sum::<Money>(),
        money("10")
    );
    assert_eq!(
        lots.iter()
            .map(|&at| run.parcels.basis(at).unwrap())
            .sum::<Money>(),
        money("1050")
    );
    for at in lots {
        assert_eq!(run.parcels.quantity[at], money("5"));
        assert_eq!(
            run.parcels.basis(at).unwrap(),
            if run.parcels.metadata[at].status.wash_matched() {
                money("550")
            } else {
                money("500")
            }
        );
    }
    assert!(run.pending_carries.is_empty());
}

#[test]
fn a_later_sale_cannot_reuse_already_matched_replacement_capacity() {
    let source = format!(
        "{POLICY}opening 2026-01-01
  checking 1000 USD
  brokerage 5 VTI basis 270 USD since 2026-01-01
2026-01-15 brokerage 2.5 VTI -> checking @ 50 USD
2026-01-20 checking -> brokerage 2.5 VTI @ 100 USD basis 125 USD
2026-02-01 brokerage 2.5 VTI -> checking @ 50 USD
"
    );
    let snapshot = book(&source, "2026-02-02");
    clean(&snapshot);
    assert_eq!(snapshot.run().adjustments.len(), 1);
    assert_eq!(snapshot.run().pending_carries.len(), 1);
    let pending = snapshot.run().pending_carries.values().next().unwrap();
    assert_eq!(
        (pending.quantity, pending.amount),
        (money("2.5"), money("10"))
    );
}
