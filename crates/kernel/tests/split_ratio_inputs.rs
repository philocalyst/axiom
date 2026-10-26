use axiom_kernel::{Action, Code, Money, Snapshot, Source, compile};
fn day(text: &str) -> axiom_kernel::Day {
    text.parse().unwrap()
}
fn source(tail: &str) -> String {
    format!(
        "base USD\naccount checking : bank\nopening 2026-01-01\n  checking 100 USD\n2099-01-01 USD split {tail}\n"
    )
}
#[test]
fn malformed_future_ratios_have_source_diagnostics_and_no_semantic_payload() {
    for tail in [
        "",
        "for 2",
        "2 for",
        "2 for bogus",
        "2 1",
        "2 nonsense 1",
        "0 for 1",
        "1 for 0",
        "-1 for 1",
        "1 for -2",
    ] {
        let text = source(tail);
        let book = compile(vec![Source::new("bad-ratio.ax", text.as_str())]);
        assert!(
            book.diagnostics()
                .iter()
                .any(|d| matches!(d.code, Code::Syntax | Code::InvalidAmount)),
            "{tail}: {:?}",
            book.diagnostics()
        );
        assert!(book.split_ratios().is_empty(), "{tail}");
        assert!(
            !book
                .events()
                .iter()
                .any(|e| matches!(e.action, Action::Split(_))),
            "{tail}"
        );
        let s = Snapshot::new(vec![Source::new("bad-ratio.ax", text)], day("2026-01-31"));
        assert_eq!(s.run().positions[0].balance, Money::from(100));
    }
}
#[test]
fn bare_split_keeps_implicit_one_and_exact_records_keep_authored_scale_and_codes() {
    let text = source("2.0 ^split-mark \"split note\"");
    let book = compile(vec![Source::new("ratio.ax", text)]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    assert_eq!(book.split_ratios().len(), 1);
    let event = book
        .events()
        .iter()
        .find(|event| matches!(event.action, Action::Split(_)))
        .unwrap();
    let Action::Split(index) = event.action else {
        unreachable!()
    };
    let ratio = &book.split_ratios()[index as usize];
    assert_eq!(ratio.numerator().to_string(), "2.0");
    assert_eq!(ratio.denominator(), Money::ONE);
    assert_eq!(ratio.presentation_scale(), 1);
    assert!(event.quantity.is_none());
    assert!(event.received.is_none());
    assert_eq!(event.codes.len(), 1);
    assert_eq!(book.text(event.attribution.description), "split note");
}
#[test]
fn exact_one_sixth_reaches_the_half_even_zero_constraint() {
    let s = Snapshot::new(
        vec![Source::new(
            "sixth.ax",
            "commodity ZZZ : security\n  precision 0\naccount broker : brokerage\nopening 2026-01-01\n  broker 3 ZZZ basis 30 USD\n2026-01-10 ZZZ split 1 for 6\n",
        )],
        day("2026-01-31"),
    );
    assert_eq!(s.run().diagnostics.len(), 1, "{:?}", s.run().diagnostics);
    assert_eq!(s.run().diagnostics[0].code, Code::Unsupported);
    assert_eq!(s.run().positions[0].balance, Money::from(3));
    assert_eq!(s.run().lots().next().unwrap().quantity, Money::from(3));
}
#[test]
fn full_decimal_count_terms_remain_accepted_without_scalar_capacity_narrowing() {
    let text = format!(
        "base USD\naccount checking : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-10 USD split {0} for {0}\n",
        Money::MAX
    );
    let s = Snapshot::new(vec![Source::new("large-ratio.ax", text)], day("2026-01-31"));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(s.run().positions[0].balance, Money::from(100));
    assert_eq!(s.book().split_ratios()[0].numerator(), Money::MAX);
    assert_eq!(s.book().split_ratios()[0].denominator(), Money::MAX);
}
#[test]
fn an_unrepresentable_or_underflowing_quotient_can_have_a_representable_result() {
    for (quantity, numerator, denominator, expected, presentation) in [
        (
            "0.1".to_string(),
            Money::MAX.to_string(),
            "0.1".to_string(),
            Money::MAX,
            28,
        ),
        (
            Money::MAX.to_string(),
            "0.0000000000000000000000000001".to_string(),
            Money::MAX.to_string(),
            Money::new(1, 28),
            0,
        ),
    ] {
        let text = format!(
            "base USD\ncommodity USD\n  precision 28\naccount checking : bank\nopening 2026-01-01\n  checking {quantity} USD\n2026-01-10 USD split {numerator} for {denominator}\n"
        );
        let s = Snapshot::new(vec![Source::new("wide-ratio.ax", text)], day("2026-01-31"));
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(s.run().positions[0].balance, expected);
        assert_eq!(s.run().plain_cash(0), expected);
        assert_eq!(
            s.book().split_ratios()[0].presentation_scale(),
            presentation
        );
    }
}
#[test]
fn split_payload_layouts_are_explicit() {
    println!(
        "Action={} Event={} Book={} SplitRatio={} ExactRatioPoolHeader={}",
        std::mem::size_of::<Action>(),
        std::mem::size_of::<axiom_kernel::Event>(),
        std::mem::size_of::<axiom_kernel::Book>(),
        std::mem::size_of::<axiom_kernel::SplitRatio>(),
        std::mem::size_of::<Vec<axiom_kernel::SplitRatio>>()
    );
}
