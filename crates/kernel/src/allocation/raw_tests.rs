use super::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
fn rational(n: Money) -> BigRational {
    BigRational::new(BigInt::from(n.mantissa()), BigInt::from(10).pow(n.scale()))
}
fn quantize(value: BigRational, precision: u32) -> BigRational {
    let power = BigInt::from(10).pow(precision);
    let scaled = value * &power;
    let floor = scaled.floor().to_integer();
    let fractional = scaled - BigRational::from_integer(floor.clone());
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    BigRational::new(
        if fractional > half || fractional == half && (&floor % 2_u32) != BigInt::ZERO {
            floor + 1
        } else {
            floor
        },
        power,
    )
}
fn fit(value: BigRational, mut preferred: u32, precision: u32) -> Option<Money> {
    while preferred < precision && !(&value * BigInt::from(10).pow(preferred)).is_integer() {
        preferred += 1;
    }
    for scale in (0..=preferred).rev() {
        let units = &value * BigInt::from(10).pow(scale);
        if units.is_integer()
            && let Some(n) = units.to_integer().to_i128()
            && let Ok(value) = Money::try_from_i128_with_scale(n, scale)
        {
            return Some(value);
        }
    }
    None
}
fn presentation(numerator: Money, denominator: Money) -> u8 {
    numerator
        .checked_div(denominator)
        .map_or(28, |n| n.scale() as u8)
}
fn prove(
    initial: &[Money],
    numerator: Money,
    denominator: Money,
    precision: u32,
    tail: &[Money],
    hint: u8,
) {
    let mut exact = Exact::new(Money::ZERO);
    let mut value = BigRational::zero();
    let mut scale = 0;
    for n in initial {
        exact.add(*n).unwrap();
        value += rational(*n);
        scale = scale.max(n.scale());
    }
    let mut exact = exact
        .quantized_ratio(numerator, denominator, precision, hint)
        .unwrap();
    value = quantize(
        value * rational(numerator) / rational(denominator),
        precision,
    );
    assert_eq!(exact.is_zero(), value.is_zero());
    scale = (scale + u32::from(hint)).min(28);
    // Presentation can never erase required fractional precision.
    while scale < precision && !(&value * BigInt::from(10).pow(scale)).is_integer() {
        scale += 1;
    }
    for n in tail {
        exact.add(*n).unwrap();
        value += rational(*n);
        scale = scale.max(n.scale());
    }
    assert_eq!(
        exact.into_money().map(|n| n.serialize()),
        fit(value, scale, precision).map(|n| n.serialize()),
        "initial={initial:?} ratio={numerator}/{denominator} p={precision} tail={tail:?} hint={hint}"
    );
}
#[test]
fn exact_sixths_finite_presentation_and_unrepresentable_ratio() {
    let three = Money::from(3);
    let six = Money::from(6);
    let rounded_ratio = Money::ONE.checked_div(six).unwrap();
    assert_eq!(
        three.checked_mul(rounded_ratio).unwrap().round_dp(0),
        Money::ONE
    );
    let exact = Exact::new(three)
        .quantized_ratio(Money::ONE, six, 0, 28)
        .unwrap();
    assert!(exact.is_zero());
    for n in [-9, -3, -1, 1, 3, 9] {
        prove(&[Money::from(n)], Money::ONE, six, 0, &[], 28);
    }
    let two = Money::from_i128_with_scale(20, 1);
    assert_eq!(presentation(two, Money::ONE), 1);
    let value = Exact::new(three)
        .quantized_ratio(two, Money::ONE, 0, 1)
        .unwrap()
        .into_money()
        .unwrap();
    assert_eq!(
        value.serialize(),
        Money::from_i128_with_scale(60, 1).serialize()
    );
    let tiny = Money::from_i128_with_scale(1, 28);
    assert!(Money::MAX.checked_div(tiny).is_none());
    prove(&[tiny], Money::MAX, tiny, 0, &[], 28);
    prove(&[-tiny], Money::MAX, tiny, 0, &[], 28);
    for hint in [0, 1, 2, 14, 28] {
        prove(&[Money::ONE], Money::ONE, six, 2, &[], hint);
    }
    assert!(
        Exact::new(three)
            .quantized_ratio(Money::ONE, Money::ZERO, 0, 0)
            .is_none()
    );
    assert!(
        Exact::new(three)
            .quantized_ratio(Money::ONE, -Money::ONE, 0, 0)
            .is_none()
    );
    assert!(
        Exact::new(three)
            .quantized_ratio(Money::ONE, Money::ONE, 0, 29)
            .is_none()
    );
}
#[test]
fn wide_residual_and_final_cancellation_with_raw_terms() {
    let max = Money::MAX;
    for sign in [Money::ONE, -Money::ONE] {
        let max = max * sign;
        for (n, d) in [
            (Money::ONE, Money::ONE),
            (Money::ONE, Money::from(2)),
            (Money::from(2), Money::ONE),
            (Money::ONE, Money::from(6)),
        ] {
            for p in [0, 2, 28] {
                prove(&[max, max], n, d, p, &[-max], presentation(n, d));
            }
        }
    }
    prove(
        &[max, max],
        Money::from(2),
        Money::ONE,
        0,
        &[-max, -max, -max],
        0,
    );
    prove(&[max, max], Money::ONE, Money::ONE, 0, &[], 0);
}
#[test]
fn full_96_bit_raw_pairs_and_all_scales_match_rational_oracle() {
    let mut state = 0x91e3_4ac8_b572_6fd0_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let mut initial = Vec::new();
    let mut tail = Vec::new();
    for _ in 0..4_000 {
        initial.clear();
        tail.clear();
        let count = 1 + next() % 10;
        let mut raw = [Money::ONE; 2];
        for n in &mut raw {
            let coefficient = ((((u128::from(next()) << 64) | u128::from(next()))
                & ((1_u128 << 96) - 1)) as i128)
                .max(1);
            *n = Money::from_i128_with_scale(coefficient, (next() % 29) as u32);
        }
        for i in 0..count + 3 {
            let n =
                (((u128::from(next()) << 64) | u128::from(next())) & ((1_u128 << 96) - 1)) as i128;
            let n = if next() & 1 == 0 { n } else { -n };
            let value = Money::from_i128_with_scale(n, (next() % 29) as u32);
            if i < count {
                initial.push(value);
            } else {
                tail.push(value);
            }
        }
        prove(
            &initial,
            raw[0],
            raw[1],
            (next() % 29) as u32,
            &tail,
            presentation(raw[0], raw[1]),
        );
    }
}
