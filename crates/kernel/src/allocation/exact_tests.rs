use super::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
fn rational(n: Money) -> BigRational {
    BigRational::new(BigInt::from(n.mantissa()), BigInt::from(10).pow(n.scale()))
}
fn fit(value: BigRational, preferred: u32) -> Option<Money> {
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
fn rounded(value: BigRational, precision: u32) -> BigRational {
    let power = BigInt::from(10).pow(precision);
    let scaled = value * &power;
    let floor = scaled.floor().to_integer();
    let fraction = scaled - BigRational::from_integer(floor.clone());
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    let units = if fraction > half || fraction == half && (&floor % 2_u32) != BigInt::ZERO {
        floor + 1
    } else {
        floor
    };
    BigRational::new(units, power)
}
fn prove(initial: &[Money], ratio: Money, precision: u32, tail: &[Money]) {
    let mut exact = Exact::new(Money::ZERO);
    let mut value = BigRational::zero();
    let mut scale = 0;
    for n in initial {
        exact.add(*n).unwrap();
        value += rational(*n);
        scale = scale.max(n.scale());
    }
    assert_eq!(exact.is_zero(), value.is_zero());
    assert_eq!(
        exact.into_money().map(|n| n.serialize()),
        fit(value.clone(), scale).map(|n| n.serialize())
    );
    let mut exact = exact
        .quantized_ratio(ratio, Money::ONE, precision, ratio.scale() as u8)
        .unwrap();
    value = rounded(value * rational(ratio), precision);
    scale = (scale + ratio.scale()).min(28);
    assert_eq!(exact.is_zero(), value.is_zero());
    for n in tail {
        exact.add(*n).unwrap();
        value += rational(*n);
        scale = scale.max(n.scale());
    }
    assert_eq!(
        exact.into_money().map(|n| n.serialize()),
        fit(value, scale).map(|n| n.serialize()),
        "initial={initial:?} ratio={ratio} p={precision} tail={tail:?}"
    );
}
#[test]
fn wide_residuals_survive_nonidentity_quantization_and_final_cancellation() {
    let max = Money::MAX;
    let half = Money::from_i128_with_scale(5, 1);
    let tiny = Money::from_i128_with_scale(1, 28);
    for sign in [Money::ONE, -Money::ONE] {
        let max = max * sign;
        for ratio in [Money::ONE, half, Money::from(2), tiny, -half] {
            for precision in [0, 2, 28] {
                prove(&[max, max], ratio, precision, &[-max]);
            }
        }
    }
    prove(&[max, max], Money::ONE, 0, &[-max]);
    prove(&[-max, -max], Money::ONE, 0, &[max]);
    prove(&[max, max], Money::from(2), 0, &[-max, -max, -max]);
    prove(&[max, max, max, max], half, 0, &[-max]);
    prove(&[max, max], Money::ONE, 0, &[]);
    let mut residual = Exact::new(max);
    residual.add(max).unwrap();
    assert!(residual.into_money().is_none());
    let mut residual = residual
        .quantized_ratio(Money::ONE, Money::ONE, 0, 0)
        .unwrap();
    assert!(residual.into_money().is_none());
    residual.add(-max).unwrap();
    assert_eq!(residual.into_money().unwrap().serialize(), max.serialize());
}
#[test]
fn preferred_scale_zero_near_quantum_and_signed_ties() {
    assert_eq!(exact_sum([]).unwrap().serialize(), Money::ZERO.serialize());
    for value in [
        Money::from_parts(0, 0, 0, true, 28),
        Money::from_i128_with_scale(120, 2),
    ] {
        prove(&[value], Money::from_i128_with_scale(100, 2), 28, &[]);
    }
    for n in [-5, -3, -1, 1, 3, 5] {
        prove(&[Money::from(n)], Money::from_i128_with_scale(5, 1), 0, &[]);
    }
    for ratio in [
        Money::ZERO,
        Money::ONE,
        Money::from(2),
        Money::from_i128_with_scale(1, 28),
    ] {
        prove(&[Money::from_i128_with_scale(1, 28)], ratio, 0, &[]);
        prove(&[Money::ONE], ratio, 28, &[]);
    }
    assert!(
        Exact::new(Money::ONE)
            .quantized_ratio(Money::ONE, Money::ONE, 29, 0)
            .is_none()
    );
}
#[test]
fn seeded_composed_pipelines_match_independent_rational_oracle() {
    let mut state = 0xb953_ad8e_1c47_f206_u64;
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
        let count = 1 + next() % 12;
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
        let ratio = match next() % 8 {
            0 => Money::ONE,
            1 => Money::from(2),
            2 => Money::from_i128_with_scale(5, 1),
            3 => Money::from_i128_with_scale(1, 28),
            4 => Money::from_i128_with_scale(-5, 1),
            5 => Money::from_i128_with_scale(12300, 4),
            6 => Money::MAX,
            _ => {
                let n = (((u128::from(next()) << 64) | u128::from(next())) & ((1_u128 << 96) - 1))
                    as i128;
                Money::from_i128_with_scale(
                    if next() & 1 == 0 { n } else { -n },
                    (next() % 29) as u32,
                )
            }
        };
        prove(&initial, ratio, (next() % 29) as u32, &tail);
    }
}
#[test]
fn numeric_width_bound_includes_balance_and_cash_terms() {
    assert_eq!(size_of::<Exact>(), 72);
    let terms = (BigInt::from(1) << 64) + 1;
    let coefficient = ((BigInt::from(1) << 96) - 1) * BigInt::from(10).pow(28);
    assert!(terms * coefficient < BigInt::from(1) << 254);
}

fn exact_sum(values: impl IntoIterator<Item = Money>) -> Option<Money> {
    let mut total = Exact::new(Money::ZERO);
    for value in values {
        total.add(value)?;
    }
    total.into_money()
}
