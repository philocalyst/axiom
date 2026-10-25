use axiom_kernel::{allocation::Shares, *};
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::Signed;
use proptest::prelude::*;

fn rational(value: Money) -> BigRational {
    BigRational::new(
        BigInt::from(value.mantissa()),
        BigInt::from(10).pow(value.scale()),
    )
}
fn rounded(value: BigRational) -> BigInt {
    let quotient = value.numer() / value.denom();
    let remainder = value.numer() % value.denom();
    let twice = remainder.abs() * 2;
    if twice > *value.denom() || twice == *value.denom() && &quotient % 2 != BigInt::ZERO {
        quotient + remainder.signum()
    } else {
        quotient
    }
}

proptest! {
    #[test]
    fn arbitrary_weight_partitions_agree_with_exact_rounded_integrals(
        total in -10_000_000_000_i64..10_000_000_000,
        weights in prop::collection::vec(1_u32..1_000_000, 1..40),
        precision in 0_u32..9,
        scale in 0_u32..9,
    ) {
        let total = Money::new(total, precision);
        let whole = Money::new(weights.iter().map(|&weight| i64::from(weight)).sum(), scale);
        let mut shares = Shares::new(total, whole, precision).unwrap();
        let mut through = BigRational::from_integer(BigInt::ZERO);
        let mut before = BigInt::ZERO;
        let mut sum = Money::ZERO;
        let quantum = BigInt::from(10).pow(precision);
        for weight in weights {
            let weight = Money::new(i64::from(weight), scale);
            through += rational(weight);
            let target = rounded(rational(total) * &through / rational(whole) * &quantum);
            let actual = shares.take(weight).unwrap();
            prop_assert_eq!(rational(actual), BigRational::new(&target - &before, quantum.clone()));
            before = target;
            sum += actual;
        }
        prop_assert_eq!(sum, total);
    }
}

#[test]
fn thirds_refunds_and_extreme_values_conserve_the_last_quantum() {
    for sign in [Money::ONE, -Money::ONE] {
        let mut shares = Shares::new(sign, Money::from(3), 2).unwrap();
        let values = [
            shares.take(Money::ONE).unwrap(),
            shares.take(Money::ONE).unwrap(),
            shares.take(Money::ONE).unwrap(),
        ];
        assert_eq!(
            values,
            [
                Money::new(33, 2) * sign,
                Money::new(34, 2) * sign,
                Money::new(33, 2) * sign
            ]
        );
    }
    // The intermediate product exceeds i128; the exact fallback still fits.
    let total = Money::MAX - Money::ONE;
    let mut shares = Shares::new(total, Money::MAX, 0).unwrap();
    assert_eq!(shares.take(total).unwrap(), total - Money::ONE);
    assert_eq!(shares.take(Money::ONE).unwrap(), Money::ONE);
}

#[test]
fn rejected_weights_do_not_advance_the_allocator() {
    let mut shares = Shares::new(Money::ONE, Money::from(3), 2).unwrap();
    assert_eq!(shares.take(-Money::ONE), Err(Code::InvalidAmount));
    assert_eq!(shares.take(Money::from(4)), Err(Code::InvalidAmount));
    assert_eq!(shares.take(Money::ONE).unwrap(), Money::new(33, 2));
}
