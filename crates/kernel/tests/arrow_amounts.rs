use axiom_kernel::{Code, Money, Snapshot, Source};
const BASE: &str = "base USD\npurpose auditfee : spending\ncommodity EUR\naccount checking\naccount savings\nentity vendor\nopening 2026-01-01\n  checking 10000 USD\n";
fn book(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("{BASE}{text}"))],
        "2026-01-31".parse().unwrap(),
    )
}
fn balance(s: &Snapshot) -> Money {
    s.run().balance(
        s.book().names().get("checking").unwrap(),
        s.book().base(),
        s.at(),
    )
}
#[test]
fn negative_arrow_literals_reject_both_directions_positions_and_exchange_sides() {
    for line in [
        "checking -> vendor -12 USD",
        "checking <- vendor -12 USD",
        "checking -12 USD -> vendor",
        "checking -12 USD <- vendor",
        "checking -> vendor (-12 USD)",
        "checking 12 USD -> savings -5 EUR",
    ] {
        let s = book(&format!("2026-01-05 {line}\n"));
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.code == Code::InvalidAmount),
            "{line}: {:?}",
            s.run().diagnostics
        );
        assert_eq!(balance(&s), Money::from(10000), "{line}");
        assert!(s.run().postings.is_empty());
    }
}
#[test]
fn signed_openings_and_assertions_remain_supported() {
    let opening = book("opening 2026-01-01\n  checking -12 USD\n");
    assert!(!opening.run().has_errors());
    assert_eq!(balance(&opening), Money::from(9988));
    let assertion = book("2026-01-05 checking = -12 USD !\n");
    assert!(!assertion.run().has_errors());
    assert_eq!(balance(&assertion), Money::from(-12));
}
#[test]
fn subtractive_items_and_positive_percentages_keep_their_direction_semantics() {
    for (item, expected) in [("- 5 USD", 9905), ("+ 5% of amount #auditfee", 9895)] {
        let s = book(&format!(
            "2026-01-05 checking -> vendor 100 USD\n  {item}\n"
        ));
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(balance(&s), Money::from(expected));
    }
}
#[test]
fn declarations_and_computed_adjustments_are_not_subject_to_the_literal_guard() {
    // Computed contract-header money is a separately documented gap. The
    // declaration expression remains accepted by this syntax-only boundary.
    let contract = book(
        "contract auditplan with vendor\n  (-12 USD) monthly from checking\n2026-01-05 auditplan\n",
    );
    assert!(!contract.run().has_errors());
    let computed = book(
        "param adjustment USD\n  2026 -12 USD\n2026-01-05 checking -> vendor adjustment[2026]\n",
    );
    assert!(!computed.run().has_errors());
    assert_eq!(balance(&computed), Money::from(10012));
}
