//! A money total is an integral over cumulative weight. Taking differences of
//! rounded boundaries conserves its quanta, even for refunds or unequal lots.
use crate::{Code, Money};
use bnum::types::I512;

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
        .checked_mul(10_i128.pow(scale.checked_sub(value.scale())?))
}
pub(crate) fn cut(
    total: Money,
    weight: Money,
    whole: Money,
    precision: u32,
) -> Result<Money, Code> {
    if whole <= Money::ZERO || precision > 28 {
        return Err(Code::InvalidAmount);
    }
    let scale = weight.scale().max(whole.scale());
    let total_scale = total.scale().max(precision);
    let fitted = (|| {
        let (total, weight, whole) = (
            coefficient(total, total_scale)?,
            coefficient(weight, scale)?,
            coefficient(whole, scale)?.checked_mul(10_i128.pow(total_scale - precision))?,
        );
        // Decompose before multiplying. A large total with small weights
        // therefore stays in native arithmetic rather than overflowing t*w.
        let small = (|| {
            let (total, weight, whole) = (
                i64::try_from(total).ok()?,
                i64::try_from(weight).ok()?,
                i64::try_from(whole).ok()?,
            );
            // whole>0: q*whole lies between the dividend and zero, even at MIN.
            let total_quotient = total / whole;
            let total_remainder = total - total_quotient * whole;
            let product = total_remainder.checked_mul(weight)?;
            let product_quotient = product / whole;
            let product_remainder = product - product_quotient * whole;
            let quotient = total_quotient
                .checked_mul(weight)?
                .checked_add(product_quotient)?;
            Some((i128::from(quotient), i128::from(product_remainder)))
        })();
        let (quotient, residual) = small.or_else(|| {
            let total_quotient = total / whole;
            let total_remainder = total - total_quotient * whole;
            let product = total_remainder.checked_mul(weight)?;
            let product_quotient = product / whole;
            let product_remainder = product - product_quotient * whole;
            let quotient = total_quotient
                .checked_mul(weight)?
                .checked_add(product_quotient)?;
            Some((quotient, product_remainder))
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
/// A transient exact coefficient; only into_money narrows to Decimal capacity.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Exact {
    coefficient: I512,
    scale: u32,
}
impl Exact {
    pub(crate) fn new(value: Money) -> Self {
        Self {
            coefficient: I512::from(value.mantissa()),
            scale: value.scale(),
        }
    }
    fn at_scale(&self, scale: u32) -> Option<I512> {
        if scale == self.scale {
            Some(self.coefficient)
        } else {
            self.coefficient
                .checked_mul(I512::from(10).pow(scale.checked_sub(self.scale)?))
        }
    }
    pub(crate) fn add(&mut self, value: Money) -> Option<()> {
        self.add_exact(Self::new(value))
    }
    pub(crate) fn add_exact(&mut self, other: Self) -> Option<()> {
        let scale = self.scale.max(other.scale);
        let coefficient = self.at_scale(scale)?.checked_add(other.at_scale(scale)?)?;
        self.coefficient = coefficient;
        self.scale = scale;
        Some(())
    }
    pub(crate) fn is_zero(&self) -> bool {
        self.coefficient == I512::ZERO
    }
    fn rounded_units(self, weight: Money, whole: Money, precision: u32) -> Option<I512> {
        if whole <= Money::ZERO || precision > 28 {
            return None;
        }
        // Initial aligned sums use <254 bits; the first scaled product uses <444.
        let scale = weight.scale().max(whole.scale());
        let total_scale = self.scale.max(precision);
        let numerator = self
            .at_scale(total_scale)?
            .checked_mul(Self::new(weight).at_scale(scale)?)?;
        let denominator = Self::new(whole).at_scale(scale + total_scale - precision)?;
        rounded_ratio(numerator, denominator)
    }
    pub(crate) fn quantized_ratio(
        self,
        numerator: Money,
        denominator: Money,
        precision: u32,
        presentation_scale: u8,
    ) -> Option<Self> {
        if presentation_scale > 28 {
            return None;
        }
        let preferred = (self.scale + u32::from(presentation_scale)).min(28);
        let mut coefficient = self.rounded_units(numerator, denominator, precision)?;
        let mut scale = precision;
        let ten = I512::from(10);
        if preferred > scale {
            coefficient = coefficient.checked_mul(ten.pow(preferred - scale))?;
            scale = preferred;
        } else {
            while scale > preferred && coefficient % ten == I512::ZERO {
                coefficient /= ten;
                scale -= 1;
            }
        }
        Some(Self { coefficient, scale })
    }
    pub(crate) fn into_money(self) -> Option<Money> {
        let (mut coefficient, mut scale) = (self.coefficient, self.scale);
        let ten = I512::from(10);
        loop {
            if let Ok(coefficient) = i128::try_from(coefficient)
                && let Ok(value) = Money::try_from_i128_with_scale(coefficient, scale)
            {
                return Some(value);
            }
            if scale == 0 || coefficient % ten != I512::ZERO {
                return None;
            }
            coefficient /= ten;
            scale -= 1;
        }
    }
}
fn rounded_ratio(numerator: I512, denominator: I512) -> Option<I512> {
    if denominator <= I512::ZERO {
        return None;
    }
    let mut quotient = numerator.checked_div(denominator)?;
    // Positive denominator keeps quotient*denominator between numerator and zero.
    let integral = quotient.checked_mul(denominator)?;
    let remainder = numerator.checked_sub(integral)?;
    let rest = denominator - remainder.abs();
    if remainder.abs() > rest || remainder.abs() == rest && quotient % I512::from(2) != I512::ZERO {
        quotient = quotient.checked_add(remainder.signum())?;
    }
    Some(quotient)
}
#[cold]
#[inline(never)]
fn wide_cut(total: Money, weight: Money, whole: Money, precision: u32) -> Result<Money, Code> {
    let coefficient = Exact::new(total)
        .rounded_units(weight, whole, precision)
        .ok_or(Code::Overflow)?;
    Exact {
        coefficient,
        scale: precision,
    }
    .into_money()
    .map(|value| value.normalize())
    .ok_or(Code::Overflow)
}

#[cfg(test)]
#[path = "allocation/ratio_tests.rs"]
mod ratio_tests;

#[cfg(test)]
#[path = "allocation/exact_tests.rs"]
mod exact_tests;

#[cfg(test)]
#[path = "allocation/raw_tests.rs"]
mod raw_tests;
