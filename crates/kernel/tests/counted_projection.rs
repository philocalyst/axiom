use axiom_kernel::{Money, Snapshot, Source, ledger::EffectKind};
#[test]
fn atomic_claim_identity_preserves_purpose_law_occasions_and_physical_ends() {
    for (source, fixed, route) in [
        (include_str!("fixtures/pooled-two-debtors.ax"), 1, "0.02"),
        (include_str!("fixtures/settled-plus-residual.ax"), 2, "0"),
    ] {
        let snapshot = Snapshot::new(
            vec![Source::new("scope.ax", source)],
            "2026-01-31".parse().unwrap(),
        );
        let run = snapshot.run();
        let book = snapshot.book();
        assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
        let total = |line: &str| {
            run.effects
                .iter()
                .filter(|e| e.kind == EffectKind::Count && book.text(e.purpose) == line)
                .map(|e| e.quantity.value)
                .sum::<Money>()
        };
        assert_eq!(total("fixed-z"), Money::from(fixed));
        assert_eq!(total("route-z"), route.parse::<Money>().unwrap());
        if fixed == 1 {
            let ids: std::collections::BTreeSet<_> = run
                .purpose_pieces(book)
                .filter_map(Result::ok)
                .filter_map(|p| p.claim(run).map(|id| id.0))
                .collect();
            assert_eq!(ids.len(), 2);
        }
    }
}

#[test]
fn pooled_counting_preserves_atomic_claim_ids_and_current_source_anchor() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "counted.ax",
            include_str!("fixtures/pooled-two-debtors.ax"),
        )],
        "2026-01-31".parse().unwrap(),
    );
    let run = snapshot.run();
    let book = snapshot.book();
    let atoms: Vec<_> = run
        .purpose_pieces(book)
        .filter_map(Result::ok)
        .filter(|p| p.has_claim())
        .collect();
    assert_eq!(atoms.len(), 2);
    assert_ne!(atoms[0].claim(run), atoms[1].claim(run));
    let rows: Vec<_> = run
        .counted_pieces(book, |p| p.has_claim())
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows[0].signed().unwrap().value,
        "0.02".parse::<Money>().unwrap()
    );
    assert_eq!(rows[0].anchor, atoms[0].anchor);
    assert_eq!(rows[0].location, atoms[0].location);
    assert!(
        matches!(rows[0].place,axiom_kernel::recognition::CountedAt::Account(name) if book.text(name)=="owed")
    );
}
#[test]
fn physical_counting_direction_keeps_legal_purpose_direction_separate() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "counted.ax",
            "base USD\nentity me\nentity jordan\naccount shared\n  owner me 60%, jordan 40%\naccount reserve\npurpose volume-z : transfer\nopening 2026-01-01\n  shared 1 USD\n2026-01-05 shared -> reserve 0.01 USD #volume-z\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    let run = snapshot.run();
    let book = snapshot.book();
    let piece = run.purpose_pieces(book).find_map(Result::ok).unwrap();
    assert_eq!(piece.direction, None);
    assert_eq!(piece.sign(book), 0);
    let row = run.counted_pieces(book, |_| true).next().unwrap().unwrap();
    assert_eq!(row.direction, axiom_kernel::recognition::Direction::Out);
    assert_eq!(row.sign, 1);
    assert_eq!(
        row.signed().unwrap().value,
        "-0.01".parse::<Money>().unwrap()
    );
    assert!(
        matches!(row.place,axiom_kernel::recognition::CountedAt::Account(name) if book.text(name)=="shared")
    );
}

#[test]
fn legal_period_totals_coalesce_before_quantum_window_allocation() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "counted.ax",
            include_str!("fixtures/pooled-period.ax"),
        )],
        "2026-02-28".parse().unwrap(),
    );
    let run = snapshot.run();
    let book = snapshot.book();
    assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
    let amounts: Vec<_> = run
        .effects
        .iter()
        .filter(|e| e.kind == EffectKind::Count && book.text(e.purpose) == "booked-z")
        .map(|e| e.quantity.value)
        .collect();
    assert_eq!(
        amounts,
        vec![
            "0.01".parse::<Money>().unwrap(),
            "0.01".parse::<Money>().unwrap()
        ]
    );
    assert_eq!(
        run.purpose_pieces(book)
            .filter_map(Result::ok)
            .filter(|p| p.has_claim())
            .count(),
        2
    );
}
