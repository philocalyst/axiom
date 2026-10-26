use super::*;
use num_bigint::BigInt;
use num_rational::BigRational;
use num_traits::{ToPrimitive, Zero};
fn rational(n: Money) -> BigRational {
    BigRational::new(BigInt::from(n.mantissa()), BigInt::from(10).pow(n.scale()))
}
fn oracle(total: Money, weight: Money, whole: Money, precision: u32) -> Result<Money, Code> {
    if whole <= Money::ZERO || precision > 28 {
        return Err(Code::InvalidAmount);
    }
    let value =
        rational(total) * rational(weight) / rational(whole) * BigInt::from(10).pow(precision);
    let floor = value.floor().to_integer();
    let fraction = value - BigRational::from_integer(floor.clone());
    let half = BigRational::new(BigInt::from(1), BigInt::from(2));
    let mut rounded = if fraction > half || fraction == half && (&floor % 2_u32) != BigInt::ZERO {
        floor + 1
    } else {
        floor
    };
    let mut scale = precision;
    while scale > 0 && (&rounded % 10_u32).is_zero() {
        rounded /= 10;
        scale -= 1;
    }
    rounded
        .to_i128()
        .and_then(|n| Money::try_from_i128_with_scale(n, scale).ok())
        .ok_or(Code::Overflow)
}
fn bits(value: Result<Money, Code>) -> Result<[u8; 16], Code> {
    value.map(|n| n.serialize())
}
fn prove(total: Money, weight: Money, whole: Money, precision: u32) {
    let expected = bits(oracle(total, weight, whole, precision));
    assert_eq!(
        bits(cut(total, weight, whole, precision)),
        expected,
        "cut {total}*{weight}/{whole},p{precision}"
    );
    if whole > Money::ZERO && precision <= 28 {
        assert_eq!(
            bits(wide_cut(total, weight, whole, precision)),
            expected,
            "wide {total}*{weight}/{whole},p{precision}"
        );
    }
}
#[test]
fn midpoint_sign_scale_capacity_and_invalid_edges() {
    for total in [
        Money::MIN,
        Money::MAX,
        Money::ZERO,
        Money::ONE,
        -Money::ONE,
        Money::from_i128_with_scale(1, 28),
        Money::from_i128_with_scale(-1, 28),
        Money::from_i128_with_scale(5, 3),
        Money::from_i128_with_scale(-5, 3),
        Money::from_i128_with_scale(3, 2),
        Money::from_i128_with_scale(-3, 2),
    ] {
        for weight in [
            Money::MIN,
            Money::MAX,
            Money::ZERO,
            Money::ONE,
            -Money::ONE,
            Money::from_i128_with_scale(1, 28),
            Money::from_i128_with_scale(-1, 28),
        ] {
            for whole in [
                Money::MAX,
                Money::ONE,
                Money::from(2),
                Money::from_i128_with_scale(1, 28),
            ] {
                for p in [0, 1, 2, 14, 27, 28] {
                    prove(total, weight, whole, p);
                }
            }
        }
    }
    for total in [-5, -3, -1, 1, 3, 5] {
        for p in [0, 2, 28] {
            prove(Money::from(total), Money::ONE, Money::from(2), p);
        }
    }
    prove(
        Money::from_i128_with_scale(5, 3),
        Money::from(2),
        Money::ONE,
        2,
    );
    prove(
        Money::from_i128_with_scale(-5, 3),
        Money::from(2),
        Money::ONE,
        2,
    );
    prove(Money::MAX, Money::ONE, Money::ZERO, 0);
    prove(Money::MAX, Money::ONE, -Money::ONE, 0);
    prove(Money::MAX, Money::ONE, Money::ONE, 29);
}
#[test]
fn full_96_bit_random_terms_all_scales() {
    let mut state = 0xdae8_4c72_139b_6f05_u64;
    let mut next = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for case in 0..10_000 {
        let mut values = [Money::ZERO; 3];
        for (index, value) in values.iter_mut().enumerate() {
            let bits = ((u128::from(next()) << 64) | u128::from(next())) & ((1_u128 << 96) - 1);
            let negative = index < 2 && next() & 1 != 0;
            let mantissa = if negative {
                -(bits as i128)
            } else {
                bits as i128
            };
            *value = Money::from_i128_with_scale(
                mantissa.max(if index == 2 { 1 } else { i128::MIN }),
                (next() % 29) as u32,
            );
        }
        if case % 3 == 0 {
            values[2] = values[1].abs().max(Money::from_i128_with_scale(1, 28));
        }
        prove(values[0], values[1], values[2], (next() % 29) as u32);
    }
}
#[test]
fn share_boundary_telescope_matches_independent_rational_boundaries() {
    for total in [
        Money::MAX,
        Money::from_i128_with_scale(123456, 4),
        Money::from(-10),
    ] {
        let mut shares = Shares::new(total, Money::from(3), 2).unwrap();
        let mut allocated = Money::ZERO;
        for through in 1..=3 {
            let boundary =
                oracle(total.round_dp(2), Money::from(through), Money::from(3), 2).unwrap();
            assert_eq!(
                bits(shares.take(Money::ONE)),
                Ok((boundary - allocated).serialize())
            );
            allocated = boundary;
        }
    }
}
