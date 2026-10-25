//! Numerical ports of executed reference exchange-cost and conservation cases.
use axiom_kernel::*;
fn m(s: &str) -> Money {
    scalar::decimal(s).unwrap()
}
fn snap(s: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("axiom.ax", s)],
        "2025-12-31".parse().unwrap(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:#?}", s.run().diagnostics)
}
fn balance(s: &Snapshot, a: &str, u: &str) -> Money {
    s.run().balance(
        s.book().names().get(a).unwrap(),
        s.book().names().get(u).unwrap(),
        s.at(),
    )
}
fn lots(s: &Snapshot, a: &str, u: &str) -> Vec<(Money, Money)> {
    let a = s.book().names().get(a).unwrap();
    let u = s.book().names().get(u).unwrap();
    s.run()
        .parcels
        .live()
        .filter(|&i| {
            let p = &s.run().positions[s.run().parcels.position[i] as usize];
            p.key.place.label() == a && p.key.unit == u
        })
        .map(|i| {
            (
                s.run().parcels.quantity[i],
                s.run().parcels.basis(i).unwrap(),
            )
        })
        .collect()
}
const WISE: &str = "base USD\ncommodity USD\n  precision 2\ncommodity EUR\n  precision 2\npurpose fees : spending\nentity wise\naccount assets/us-checking\naccount assets/girokonto\nopening 2025-06-01\n  us-checking 20000 USD\n2025-06-27 EUR = 1.1660 USD\n2025-07-08 EUR = 1.1673 USD\n";
const SENT: &str =
    "2025-06-27 us-checking 9500 USD ->\n  wise 55.10 USD #fees\n  girokonto 8100.26 EUR\n";
const TRADES: &str = "base USD\ncommodity USD\n  precision 2\ncommodity VTI\n  precision 0\npurpose fees : spending\naccount assets/broker\naccount assets/checking\nopening 2024-01-01\n  checking 5000 USD\n  broker 10 VTI basis 1000 USD since 2020-01-01\n";
#[test]
fn wise_cash_paid_once_and_fee_joins_exact_acquired_basis() {
    let s = snap(&format!("{WISE}{SENT}"));
    clean(&s);
    assert_eq!(balance(&s, "assets/us-checking", "USD"), m("10500"));
    assert_eq!(
        lots(&s, "assets/girokonto", "EUR"),
        [(m("8100.26"), m("9500"))]
    );
}
#[test]
fn wise_sale_cost_reduces_proceeds_but_never_reduces_cash_received() {
    let s = snap(&format!(
        "{WISE}{SENT}2025-07-08 girokonto 900 EUR ->\n  wise 4.77 EUR #fees\n  us-checking 1027.63 USD\n"
    ));
    clean(&s);
    let sale = s
        .run()
        .realizations
        .iter()
        .find(|r| r.quantity.value == m("895.23"))
        .unwrap();
    assert_eq!(
        (sale.proceeds.unwrap(), sale.basis.unwrap()),
        (m("1022.06"), m("1049.93"))
    );
    assert_eq!(balance(&s, "assets/us-checking", "USD"), m("11527.63"));
    assert_eq!(
        lots(&s, "assets/girokonto", "EUR"),
        [(m("7200.26"), m("8444.48"))]
    );
}
#[test]
fn incoming_sibling_leg_is_not_cost_of_exchange() {
    let s = snap(&format!(
        "{WISE}{SENT}2025-07-08 us-checking <- 900 USD\n  <- wise 5 USD #fees\n  <- girokonto 800 EUR\n"
    ));
    clean(&s);
    let sale = s
        .run()
        .realizations
        .iter()
        .find(|r| r.quantity.value == m("800"))
        .unwrap();
    assert_eq!(
        (sale.proceeds.unwrap(), sale.basis.unwrap()),
        (m("895"), m("938.24"))
    );
    assert_eq!(balance(&s, "assets/us-checking", "USD"), m("11400"));
    assert_eq!(
        lots(&s, "assets/girokonto", "EUR"),
        [(m("7300.26"), m("8561.76"))]
    );
}
#[test]
fn explicitly_stated_basis_wins_over_cost_pairing() {
    let s = snap(&format!(
        "{WISE}2025-06-27 us-checking 9500 USD ->\n  wise 55.10 USD #fees\n  girokonto 8100.26 EUR basis 9300 USD\n"
    ));
    clean(&s);
    assert_eq!(
        lots(&s, "assets/girokonto", "EUR"),
        [(m("8100.26"), m("9300"))]
    );
}
#[test]
fn direct_sale_fee_is_ordinary_cash_and_reduces_realized_proceeds() {
    let s = snap(&format!(
        "{TRADES}2025-03-01 broker 10 VTI -> checking 1500 USD\n  - 10 USD #fees\n"
    ));
    clean(&s);
    let r = s
        .run()
        .realizations
        .iter()
        .find(|r| r.quantity.value == m("10"))
        .unwrap();
    assert_eq!(
        (r.proceeds.unwrap(), r.basis.unwrap(), r.gain.unwrap()),
        (m("1490"), m("1000"), m("490"))
    );
    assert_eq!(balance(&s, "assets/checking", "USD"), m("6490"));
    assert_eq!(balance(&s, "assets/broker", "USD"), m("10"));
}
#[test]
fn direct_purchase_keeps_both_sides_and_current_reference_item_cash() {
    let s = snap(&format!(
        "{TRADES}2025-04-01 checking 2000 USD -> broker 7 VTI\n  5 USD #fees\n"
    ));
    clean(&s);
    assert_eq!(
        lots(&s, "assets/broker", "VTI"),
        [(m("10"), m("1000")), (m("7"), m("2000"))]
    );
    assert_eq!(balance(&s, "assets/checking", "USD"), m("2995"));
    assert_eq!(balance(&s, "assets/broker", "USD"), m("5"));
}
#[test]
fn foreign_remainder_never_swallows_a_written_price_or_unknown_tail() {
    for tail in ["@ 1.10 USD", "nonsense", "basis nonsense"] {
        let s = snap(&format!(
            "{WISE}2025-06-27 us-checking -> 9500 USD\n  -> wise 55.10 USD #fees\n  -> girokonto 8100.26 EUR {tail}\n"
        ));
        assert!(s.run().has_errors());
        assert_eq!(balance(&s, "assets/us-checking", "USD"), m("20000"));
        assert!(s.run().postings.is_empty());
    }
}
#[test]
fn a_foreign_disposal_keeps_its_shortfall_and_observed_fee() {
    let s = snap(
        "commodity EUR : currency\naccount girokonto : bank\naccount checking : bank\npurpose fees : spending\nopening 2025-01-01\n  girokonto 100 EUR basis 110 USD\n2025-01-01 EUR = 1.1 USD\n2025-01-02 girokonto -> 200 EUR\n  -> wise 1 EUR #fees\n  -> checking 200 USD\n",
    );
    assert!(s.run().has_errors());
    assert_eq!(balance(&s, "girokonto", "EUR"), m("-100"));
    assert_eq!(balance(&s, "checking", "USD"), m("200"));
    assert_eq!(lots(&s, "girokonto", "EUR"), [(m("-100"), Money::ZERO)]);
    assert_eq!(s.run().postings.len(), 2);
}

#[test]
fn header_basis_does_not_give_fee_cash_the_assets_basis() {
    let s = snap(&format!(
        "{TRADES}entity vendor\n2025-04-01 checking 2000 USD -> broker 7 VTI basis 1990 USD\n  5 USD #fees\n2025-04-02 broker -> vendor 5 USD\n"
    ));
    clean(&s);
    assert_eq!(
        lots(&s, "assets/broker", "VTI"),
        [(m("10"), m("1000")), (m("7"), m("1990"))]
    );
    assert!(
        s.run().realizations.is_empty(),
        "spending plain fee cash must not invent a realized capital loss"
    );
    assert_eq!(balance(&s, "assets/checking", "USD"), m("2995"));
    assert_eq!(balance(&s, "assets/broker", "USD"), m("0"));
    let fee = s
        .run()
        .postings
        .iter()
        .find(|p| s.book().text(p.attribution.purpose) == "fees")
        .unwrap();
    assert_eq!(s.book().text(fee.from.label()), "assets/checking");
    assert_eq!(s.book().text(fee.to.label()), "assets/broker");
    assert_eq!(fee.known_amount(), Quantity::new(m("5"), s.book().base()));
}
