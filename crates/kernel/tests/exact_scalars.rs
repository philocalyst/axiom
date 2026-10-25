use axiom_kernel::*;
#[test]
fn exact_scalar_laws_match_the_executed_reference_at_quantum_boundaries() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            include_str!("fixtures/exact-scalars/reference.ax"),
        )],
        "2026-01-02".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    for (name, expected) in [
        ("left-associated", "0.99"),
        ("grouped", "1"),
        ("divided", "0.33"),
        ("even-low", "0"),
        ("even-high", "0.02"),
        ("negative-tie", "-0.02"),
        ("yen-even-low", "0"),
        ("yen-even-high", "2"),
        ("division-tie", "0.02"),
    ] {
        let name = snapshot.book().names().get(name).unwrap();
        assert_eq!(
            snapshot.run().counted(name, 2026).unwrap_or(Money::ZERO),
            scalar::decimal(expected).unwrap()
        );
    }
}

#[test]
fn full_capacity_amounts_do_not_become_bounded_scalars() {
    let source = "account checking : bank\nlaw capacity\n  on in\n  count 79228162514264337593543950335 USD * 1 as huge\n2026-01-02 checking <- customer 1 USD\n";
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-02".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    assert_eq!(
        snapshot
            .run()
            .counted(snapshot.book().names().get("huge").unwrap(), 2026),
        Some(Money::MAX)
    );
    let source = "account checking : bank\nlaw capacity\n  on in\n  let scalar = 79228162514264337593543950335\n  count scalar as invalid\n2026-01-02 checking <- customer 1 USD\n";
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-02".parse().unwrap(),
    );
    assert!(
        snapshot
            .run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("exact scalar") && d.message.contains("64-bit"))
    );
    assert!(snapshot.run().effects.is_empty());
}

#[test]
fn unit_metadata_survives_dated_properties_and_local_aliases() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            include_str!("fixtures/exact-scalars/unit-property.ax"),
        )],
        "2026-01-02".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
}

#[test]
fn zero_compatibility_does_not_allow_scalar_over_amount_or_non_numeric_builtins() {
    for (expression, valid) in [
        ("0 + 1 USD == 1 USD", true),
        ("min(0, 1 USD) == 0 USD", true),
        ("0 / 1 USD == 0", false),
        ("1 == 1 USD", false),
        ("min(true) == true", false),
    ] {
        let source = format!(
            "account checking : bank\nlaw check\n  on in\n  require {expression}\n2026-01-02 checking <- customer 1 USD\n"
        );
        let snapshot = Snapshot::new(
            vec![Source::new("book.ax", source)],
            "2026-01-02".parse().unwrap(),
        );
        assert_eq!(
            !snapshot.run().has_errors(),
            valid,
            "{expression}: {:?}",
            snapshot.run().diagnostics
        );
    }
}

#[test]
fn public_scalars_are_canonical_checked_and_stack_resident() {
    use expr::Scalar;
    const MINIMUM: Scalar = Scalar::from_integer(i64::MIN);
    assert_eq!((*MINIMUM.numer(), *MINIMUM.denom()), (i64::MIN, 1));
    let third: Scalar = "1/3".parse().unwrap();
    assert_eq!(third.to_string(), "1/3");
    for invalid in ["not-a-number", "1/2/4", "1/2%", "12%%"] {
        assert!(matches!(
            invalid.parse::<Scalar>(),
            Err(expr::Error::Syntax(_))
        ));
    }
    assert_eq!(Scalar::new(1, -3), Some("-1/3".parse().unwrap()));
    assert_eq!(Scalar::new(0, i64::MIN), Some(Scalar::from_integer(0)));
    assert_eq!(
        Scalar::new(i64::MIN, i64::MIN),
        Some(Scalar::from_integer(1))
    );
    for (numerator, denominator) in [(1, 0), (1, i64::MIN), (i64::MIN, -1)] {
        assert!(Scalar::new(numerator, denominator).is_none());
    }
    assert_eq!(size_of::<Scalar>(), 16);
    assert_eq!(size_of::<expr::Value>(), 32);
}
