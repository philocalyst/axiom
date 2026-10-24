//! A money total is an integral over cumulative weight. Taking differences of
//! rounded boundaries conserves its quanta, even for refunds or unequal lots.
use crate::{Code, Money};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};

#[derive(Clone, Copy, Debug)]
pub struct Shares {
    total: Money,
    whole: Money,
    through: Money,
    allocated: Money,
    precision: u32,
}
impl Shares {
    pub fn new(total: Money, whole: Money, precision: u32) -> Result<Self, Code> {
        if whole <= Money::ZERO || precision > 28 {
            return Err(Code::InvalidAmount);
        }
        Ok(Self {
            total: total.round_dp(precision),
            whole,
            through: Money::ZERO,
            allocated: Money::ZERO,
            precision,
        })
    }
    pub fn take(&mut self, weight: Money) -> Result<Money, Code> {
        let through = self.through.checked_add(weight).ok_or(Code::Overflow)?;
        if weight < Money::ZERO || through > self.whole {
            return Err(Code::InvalidAmount);
        }
        let target = if through == self.whole {
            self.total
        } else if through.is_zero() {
            Money::ZERO
        } else {
            cut(self.total, through, self.whole, self.precision)?
        };
        let share = target.checked_sub(self.allocated).ok_or(Code::Overflow)?;
        self.through = through;
        self.allocated = target;
        Ok(share)
    }
}

pub(crate) fn money(mut units: i128, mut precision: u32) -> Option<Money> {
    if let Ok(value) = Money::try_from_i128_with_scale(units, precision) {
        return Some(value.normalize());
    }
    while precision > 0 && units % 10 == 0 {
        units /= 10;
        precision -= 1;
    }
    Money::try_from_i128_with_scale(units, precision).ok()
}
fn coefficient(value: Money, scale: u32) -> Option<i128> {
    value
        .mantissa()
        .checked_mul(10_i128.pow(scale - value.scale()))
}
fn cut(total: Money, weight: Money, whole: Money, precision: u32) -> Result<Money, Code> {
    let scale = weight.scale().max(whole.scale());
    let fitted = (|| {
        let (total, weight, whole) = (
            coefficient(total, precision)?,
            coefficient(weight, scale)?,
            coefficient(whole, scale)?,
        );
        // Decompose before multiplying. A large total with small weights
        // therefore stays in native arithmetic rather than overflowing t*w.
        let small = (|| {
            let (total, weight, whole) = (
                i64::try_from(total).ok()?,
                i64::try_from(weight).ok()?,
                i64::try_from(whole).ok()?,
            );
            let product = (total % whole).checked_mul(weight)?;
            let quotient = (total / whole)
                .checked_mul(weight)?
                .checked_add(product / whole)?;
            Some((i128::from(quotient), i128::from(product % whole)))
        })();
        let (quotient, residual) = small.or_else(|| {
            let product = (total % whole).checked_mul(weight)?;
            let quotient = (total / whole)
                .checked_mul(weight)?
                .checked_add(product / whole)?;
            Some((quotient, product % whole))
        })?;
        let rest = whole as u128 - residual.unsigned_abs();
        let rounded = if residual.unsigned_abs() > rest
            || residual.unsigned_abs() == rest && quotient & 1 != 0
        {
            quotient.checked_add(residual.signum())?
        } else {
            quotient
        };
        money(rounded, precision)
    })();
    fitted.map_or_else(|| wide_cut(total, weight, whole, precision), Ok)
}
#[cold]
#[inline(never)]
fn wide_cut(total: Money, weight: Money, whole: Money, precision: u32) -> Result<Money, Code> {
    fn coefficient(value: Money, scale: u32) -> BigInt {
        BigInt::from(value.mantissa()) * BigInt::from(10).pow(scale - value.scale())
    }
    let scale = weight.scale().max(whole.scale());
    let product = coefficient(total, precision) * coefficient(weight, scale);
    let whole = coefficient(whole, scale);
    let mut quotient = &product / &whole;
    let remainder = product % &whole;
    let twice = remainder.abs() * 2;
    if twice > whole || twice == whole && &quotient % 2 != BigInt::ZERO {
        quotient += remainder.signum();
    }
    let mut precision = precision;
    while precision > 0 && (&quotient % 10_u32).is_zero() {
        quotient /= 10;
        precision -= 1;
    }
    quotient
        .to_i128()
        .and_then(|value| money(value, precision))
        .ok_or(Code::Overflow)
}
