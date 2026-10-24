//! Bounded exact numbers; amounts retain their independent Decimal capacity.
use super::Error;
use crate::{Money, allocation};
use num_rational::Ratio;
use num_traits::{CheckedAdd, CheckedDiv, CheckedMul, CheckedSub, Zero};
#[repr(transparent)]
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Scalar(Ratio<i64>);
impl Scalar {
    pub fn new(numerator: i64, denominator: i64) -> Option<Self> {
        if denominator == 0 {
            return None;
        }
        narrow(Ratio::new(i128::from(numerator), i128::from(denominator)))
    }
    pub const fn from_integer(value: i64) -> Self {
        Self(Ratio::new_raw(value, 1))
    }
    pub const fn numer(&self) -> &i64 {
        self.0.numer()
    }
    pub const fn denom(&self) -> &i64 {
        self.0.denom()
    }
    pub fn scale(self, value: Money, precision: u32) -> Option<Money> {
        scale(value, self, u8::try_from(precision).ok()?)
    }
    pub fn from_money(value: Money) -> Option<Self> {
        from_money(value)
    }
    pub fn checked_mul(self, other: Self) -> Option<Self> {
        mul(self, other)
    }
    pub fn checked_div(self, other: Self) -> Option<Self> {
        div(self, other)
    }
    pub fn is_zero(self) -> bool {
        *self.numer() == 0
    }
    pub fn is_negative(self) -> bool {
        *self.numer() < 0
    }
    pub fn is_integer(self) -> bool {
        *self.denom() == 1
    }
}
impl std::str::FromStr for Scalar {
    type Err = Error;
    fn from_str(text: &str) -> Result<Self, Error> {
        parse(text)
    }
}
impl std::fmt::Display for Scalar {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Display::fmt(&self.0, formatter)
    }
}
fn wide(value: Scalar) -> Ratio<i128> {
    Ratio::new_raw(i128::from(*value.numer()), i128::from(*value.denom()))
}
fn narrow(value: Ratio<i128>) -> Option<Scalar> {
    Some(Scalar(Ratio::new_raw(
        i64::try_from(*value.numer()).ok()?,
        i64::try_from(*value.denom()).ok()?,
    )))
}
fn exact(value: Money) -> Ratio<i128> {
    Ratio::new(value.mantissa(), 10_i128.pow(value.scale()))
}
pub(super) fn parse(text: &str) -> Result<Scalar, Error> {
    let (text, percent) = text
        .strip_suffix('%')
        .map_or((text, false), |text| (text, true));
    if text.bytes().filter(|byte| *byte == b'/').count() > 1 || text.contains('%') {
        return Err(Error::Syntax("invalid scalar literal"));
    }
    if percent && text.contains('/') {
        return Err(Error::Syntax("a percent needs a decimal"));
    }
    let decimal = |text: &str| {
        crate::scalar::decimal(text)
            .map(exact)
            .map_err(|_| Error::Syntax("invalid scalar literal"))
    };
    let value = if let Some((numerator, denominator)) = text.split_once('/') {
        let (numerator, denominator) = (decimal(numerator)?, decimal(denominator)?);
        if denominator.is_zero() {
            return Err(Error::Arithmetic);
        }
        numerator
            .checked_div(&denominator)
            .ok_or(Error::ScalarCapacity)?
    } else {
        decimal(text)?
    };
    let value = if percent {
        value
            .checked_div(&Ratio::from_integer(100))
            .ok_or(Error::ScalarCapacity)?
    } else {
        value
    };
    narrow(value).ok_or(Error::ScalarCapacity)
}
pub(super) fn from_money(value: Money) -> Option<Scalar> {
    narrow(exact(value))
}
pub(super) fn to_money(value: Scalar) -> Option<Money> {
    Money::from(*value.numer()).checked_div(Money::from(*value.denom()))
}
macro_rules! checked {
    ($name:ident, $op:ident) => {
        pub(super) fn $name(left: Scalar, right: Scalar) -> Option<Scalar> {
            left.0
                .$op(&right.0)
                .map(Scalar)
                .or_else(|| narrow(wide(left).$op(&wide(right))?))
        }
    };
}
checked!(add, checked_add);
checked!(sub, checked_sub);
checked!(mul, checked_mul);
checked!(div, checked_div);
pub(super) fn floor(value: Scalar) -> Option<Scalar> {
    narrow(wide(value).floor())
}
pub(super) fn ceil(value: Scalar) -> Option<Scalar> {
    narrow(wide(value).ceil())
}
pub(super) fn quotient(left: Money, right: Money) -> Option<Scalar> {
    narrow(exact(left).checked_div(&exact(right))?)
}
/// Quantize once through the same signed ratio primitive as allocation.
pub(super) fn scale(value: Money, ratio: Scalar, precision: u8) -> Option<Money> {
    allocation::cut(
        value,
        Money::from(*ratio.numer()),
        Money::from(*ratio.denom()),
        u32::from(precision),
    )
    .ok()
}
pub(super) fn divide(value: Money, ratio: Scalar, precision: u8) -> Option<Money> {
    if *ratio.denom() <= 0 {
        return None;
    }
    let inverse = Ratio::from_integer(1).checked_div(&wide(ratio))?;
    allocation::cut(
        value,
        Money::try_from_i128_with_scale(*inverse.numer(), 0).ok()?,
        Money::try_from_i128_with_scale(*inverse.denom(), 0).ok()?,
        u32::from(precision),
    )
    .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use num_bigint::BigInt;
    use num_rational::BigRational;
    use num_traits::{Signed, ToPrimitive};
    use proptest::prelude::*;
    fn oracle(value: Scalar) -> BigRational {
        BigRational::new(BigInt::from(*value.numer()), BigInt::from(*value.denom()))
    }
    fn bounded(value: BigRational) -> Option<Scalar> {
        Scalar::new(value.numer().to_i64()?, value.denom().to_i64()?)
    }
    fn quantized(value: BigRational, precision: u8) -> Option<Money> {
        let product = value * BigRational::from_integer(BigInt::from(10).pow(u32::from(precision)));
        let (q, r) = (product.to_integer(), product.fract());
        let mut rounded = if r.abs() > BigRational::new(1.into(), 2.into())
            || r.abs() == BigRational::new(1.into(), 2.into()) && (&q % 2_u8) != BigInt::ZERO
        {
            q + BigInt::from(if product.is_negative() { -1 } else { 1 })
        } else {
            q
        };
        let mut precision = u32::from(precision);
        while precision > 0 && (&rounded % 10_u8).is_zero() {
            rounded /= 10_u8;
            precision -= 1;
        }
        Money::try_from_i128_with_scale(rounded.to_i128()?, precision).ok()
    }
    proptest! {
        #![proptest_config(ProptestConfig::with_cases(512))]
        #[test]
        fn checked_scalar_operations_match_a_big_integer_oracle(a in any::<i64>(), b in 1..=i64::MAX, c in any::<i64>(), d in 1..=i64::MAX) {
            let (a,b)=(Scalar::new(a,b).unwrap(),Scalar::new(c,d).unwrap());
            prop_assert_eq!(add(a,b),bounded(oracle(a)+oracle(b)));
            prop_assert_eq!(sub(a,b),bounded(oracle(a)-oracle(b)));
            prop_assert_eq!(mul(a,b),bounded(oracle(a)*oracle(b)));
            prop_assert_eq!(div(a,b),if b.is_zero(){None}else{bounded(oracle(a)/oracle(b))});
            prop_assert_eq!(floor(a),bounded(oracle(a).floor()));
            prop_assert_eq!(ceil(a),bounded(oracle(a).ceil()));
        }
        #[test]
        fn exact_amount_scaling_matches_independent_quantum_rounding(m in -((1_i128 << 96)-1)..=((1_i128 << 96)-1), scale_in in 0..=28_u32, n in any::<i64>(), d in 1..=i64::MAX, precision in 0..=28_u8) {
            let value=Money::from_i128_with_scale(m,scale_in);
            let ratio=Scalar::new(n,d).unwrap();
            let amount=BigRational::new(BigInt::from(m),BigInt::from(10).pow(scale_in));
            prop_assert_eq!(super::scale(value,ratio,precision),quantized(amount.clone()*oracle(ratio),precision));
            let expected=if ratio.is_zero(){None}else{quantized(amount/oracle(ratio),precision)};
            prop_assert_eq!(super::divide(value,ratio,precision),expected);
        }
    }
    #[test]
    fn scalar_limits_and_canonical_zero_do_not_depend_on_unrepresentable_intermediates() {
        let max = Scalar::new(i64::MAX, 2).unwrap();
        assert_eq!(add(max, max), Some(Scalar::from_integer(i64::MAX)));
        assert_eq!(
            div(Scalar::from_integer(0), Scalar::from_integer(i64::MIN)),
            Some(Scalar::from_integer(0))
        );
        assert_eq!(
            sub(Scalar::from_integer(0), Scalar::from_integer(i64::MIN)),
            None
        );
        assert_eq!(
            floor(Scalar::new(i64::MIN, 3).unwrap()),
            Some(Scalar::from_integer(-3074457345618258603))
        );
        assert_eq!(
            ceil(Scalar::new(i64::MAX, 3).unwrap()),
            Some(Scalar::from_integer(3074457345618258603))
        );
        assert!(matches!(
            parse("0.00000000000000000001"),
            Err(Error::ScalarCapacity)
        ));
        assert_eq!(
            parse("33.3333333333333333%"),
            Ok(Scalar::new(333333333333333333, 1000000000000000000).unwrap())
        );
    }
    #[test]
    fn subquantum_inputs_are_not_rounded_before_scaling() {
        let half_cent = crate::scalar::decimal("0.005").unwrap();
        assert_eq!(
            scale(half_cent, Scalar::from_integer(2), 2),
            Some(Money::new(1, 2))
        );
        assert_eq!(
            scale(-half_cent, Scalar::from_integer(2), 2),
            Some(Money::new(-1, 2))
        );
        assert_eq!(
            divide(Money::ZERO, Scalar::from_integer(i64::MIN), 2),
            Some(Money::ZERO)
        );
        assert_eq!(
            divide(Money::ONE, Scalar::from_integer(i64::MIN), 2),
            Some(Money::ZERO)
        );
    }
    #[test]
    fn decimal_amount_capacity_is_independent_of_scalar_capacity() {
        let max = Money::MAX;
        let cases = [
            (Money::from(i64::MIN), Scalar::from_integer(1)),
            (Money::from(i64::MIN), Scalar::from_integer(-1)),
            (
                Money::from_i128_with_scale(1_i128 << 64, 1),
                Scalar::new(i64::MIN, i64::MAX).unwrap(),
            ),
        ];
        for (value, ratio) in cases {
            let amount = BigRational::new(
                BigInt::from(value.mantissa()),
                BigInt::from(10).pow(value.scale()),
            );
            assert_eq!(scale(value, ratio, 0), quantized(amount * oracle(ratio), 0));
        }
        for value in [max, -max] {
            let minimum = Scalar::from_integer(i64::MIN);
            let amount = BigRational::from_integer(BigInt::from(value.mantissa()));
            assert_eq!(
                divide(value, minimum, 2),
                quantized(amount / oracle(minimum), 2)
            );
        }
        for precision in [0, 2, 28] {
            assert_eq!(scale(max, Scalar::from_integer(1), precision), Some(max));
            assert_eq!(scale(-max, Scalar::from_integer(1), precision), Some(-max));
        }
        assert_eq!(
            scale(max, Scalar::new(1, 3).unwrap(), 0),
            Some(max.checked_div(Money::from(3)).unwrap())
        );
        assert_eq!(
            divide(Money::ZERO, Scalar::from_integer(i64::MIN), 2),
            Some(Money::ZERO)
        );
        assert_eq!(from_money(max), None);
    }
}
