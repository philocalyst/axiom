use axiom_kernel::{flow::Bound, *};
#[test]
fn a_conserved_part_keeps_its_bearing_owner_and_optional_payee() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking\nentity vendor\nentity studio\npurpose fees : spending\n2026-01-01 checking -> vendor 100 USD\n  20 USD #fees\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    let book = snapshot.book();
    let mut header = book.events()[0].clone();
    header.attribution.owner = book.names().get("me").unwrap();
    header.attribution.payee = book.names().get("vendor").unwrap();
    let mut part = book.parts()[0].clone();
    part.attribution.owner = book.names().get("studio").unwrap();
    part.attribution.payee = Sym(0);
    let bound = Bound {
        site: book.part_source(0),
        part: Some(&part),
        quantity: Quantity::new(Money::from(20), book.base()),
        received: None,
        from: header.from,
        to: header.to,
    };
    let event = bound.event(&header, book);
    assert_eq!(event.attribution.owner, part.attribution.owner);
    assert_eq!(event.attribution.payee, header.attribution.payee);
    assert_eq!(event.attribution.purpose, part.attribution.purpose);
    assert_eq!(event.quantity.unwrap().value, Money::from(20));
    assert_eq!(event.cause, Some(header.anchor));
}
#[test]
fn claim_title_can_change_without_replacing_motion_attribution() {
    let original = Attribution {
        owner: Sym(1),
        purpose: Sym(2),
        object: Sym(3),
        payee: Sym(4),
        description: Sym(5),
    };
    let claim = original.with_owner(Sym(6));
    assert_eq!(claim.owner, Sym(6));
    assert_eq!(
        (claim.purpose, claim.object, claim.payee, claim.description),
        (
            original.purpose,
            original.object,
            original.payee,
            original.description
        )
    );
    let restored: Attribution =
        serde_json::from_str(&serde_json::to_string(&claim).unwrap()).unwrap();
    assert_eq!(restored.owner, claim.owner);
    assert_eq!(restored.payee, claim.payee);
}
