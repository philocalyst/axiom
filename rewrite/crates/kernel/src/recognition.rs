//! Recognition is a projection of a fact, not a second kind of cash movement.
//! Currency allocation uses differences of one cumulative function; adjacent
//! windows therefore telescope, including refunds and one-quantum amounts.
use crate::allocation::money;
use crate::{Code, Day, Money, Quantity};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Recognition {
    Cash,
    /// Retain sub-quantum decimal accrual, for compatibility and legal formulas.
    #[default]
    Accrual,
    /// Allocate target-unit quanta with nearest-even cumulative boundaries.
    AccrualRounded,
}
impl FromStr for Recognition {
    type Err = &'static str;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "cash" => Ok(Self::Cash),
            "accrual" => Ok(Self::Accrual),
            "accrual-rounded" => Ok(Self::AccrualRounded),
            _ => Err("recognition must be cash, accrual or accrual-rounded"),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Support {
    On(Day),
    Over { from: Day, until: Day },
}
#[derive(Clone, Copy, Debug)]
pub struct Measure {
    pub occurred: Day,
    pub quantity: Quantity,
    pub support: Support,
}
impl Measure {
    pub const fn impulse(day: Day, quantity: Quantity) -> Self {
        Self {
            occurred: day,
            quantity,
            support: Support::On(day),
        }
    }
    pub fn covered(day: Day, quantity: Quantity, covers: Option<(Day, Day)>) -> Self {
        Self {
            occurred: day,
            quantity,
            support: covers.map_or(Support::On(day), |(from, until)| Support::Over {
                from,
                until,
            }),
        }
    }
    /// Clip before valuation. Unrelated out-of-window facts need no FX quote.
    /// Conversion is always dated by occurrence, never by a report boundary.
    pub fn recognize(
        self,
        from: Day,
        until: Day,
        policy: Recognition,
        precision: u32,
        value: impl FnOnce(Quantity, Day) -> Option<Money>,
    ) -> Result<Money, Code> {
        if from > until {
            return Ok(Money::ZERO);
        }
        let support = if policy == Recognition::Cash {
            Support::On(self.occurred)
        } else {
            self.support
        };
        let (first, last) = match support {
            Support::On(day) => (day, day),
            Support::Over { from, until } if from <= until => (from, until),
            _ => return Err(Code::InvalidDate),
        };
        let lo = first.max(from);
        let hi = last.min(until);
        if hi < lo {
            return Ok(Money::ZERO);
        }
        let total = value(self.quantity, self.occurred).ok_or(Code::MissingPrice)?;
        let count = last.epoch_days() as i64 - first.epoch_days() as i64 + 1;
        let before = lo.epoch_days() as i64 - first.epoch_days() as i64;
        let through = hi.epoch_days() as i64 - first.epoch_days() as i64 + 1;
        if policy == Recognition::AccrualRounded {
            allocated(total, before, through, count, precision)
        } else if before == 0 && through == count {
            Ok(total)
        } else {
            total
                .checked_mul(Money::from(through - before))
                .and_then(|value| value.checked_div(Money::from(count)))
                .ok_or(Code::Overflow)
        }
    }
}
/// Split once, then evaluate both cuts. q*k + r*k/n avoids multiplying a large
/// amount by a date count. Only the quotient needs wide arithmetic; the
/// remainder product is bounded by the square of the supported calendar range.
struct Allocation {
    quotient: i128,
    remainder: i64,
    days: u64,
}
impl Allocation {
    fn new(total: i128, days: i64) -> Self {
        let quotient = match i64::try_from(total) {
            Ok(total) => (total / days) as i128,
            Err(_) => total / days as i128,
        };
        Self {
            quotient,
            remainder: (total - quotient * days as i128) as i64,
            days: days as u64,
        }
    }
    fn prefix(&self, elapsed: i64) -> i128 {
        let product = self.remainder.unsigned_abs() * elapsed as u64;
        let whole = product / self.days;
        let residual = product - whole * self.days;
        let sign = self.remainder.signum() as i128;
        let quotient = self.quotient * elapsed as i128 + sign * whole as i128;
        let twice = residual * 2;
        if twice > self.days || twice == self.days && quotient & 1 != 0 {
            quotient + sign
        } else {
            quotient
        }
    }
}
fn allocated(
    value: Money,
    from: i64,
    until: i64,
    days: i64,
    precision: u32,
) -> Result<Money, Code> {
    if precision > 28 {
        return Err(Code::InvalidAmount);
    }
    let value = value.round_dp_with_strategy(
        precision,
        rust_decimal::RoundingStrategy::MidpointNearestEven,
    );
    let scale = precision - value.scale();
    if let Some(units) = value.mantissa().checked_mul(10_i128.pow(scale)) {
        let allocation = Allocation::new(units, days);
        let units = allocation.prefix(until) - allocation.prefix(from);
        return money(units, precision).ok_or(Code::Overflow);
    }
    // A rare huge-value/high-precision combination exceeds i128 quanta even
    // though Decimal can store the unscaled amount. Keep that case exact.
    fn cut(total: &BigInt, elapsed: i64, days: i64) -> BigInt {
        let product = total * elapsed;
        let quotient = &product / days;
        let remainder = &product % days;
        let twice = remainder.abs() * 2;
        if twice > BigInt::from(days)
            || twice == BigInt::from(days) && &quotient % 2 != BigInt::ZERO
        {
            quotient + remainder.signum()
        } else {
            quotient
        }
    }
    let units = BigInt::from(value.mantissa()) * BigInt::from(10).pow(scale);
    let mut result = cut(&units, until, days) - cut(&units, from, days);
    let mut precision = precision;
    while precision > 0 && (&result % 10_u32).is_zero() {
        result /= 10;
        precision -= 1;
    }
    result
        .to_i128()
        .and_then(|n| money(n, precision))
        .ok_or(Code::Overflow)
}
