//! Exact quantities and exact ratios.
//!
//! A [`Qty`] is a whole number of a commodity's quanta: `12.34 USD` at scale 2 is `Qty(1234)`. Sums are integer sums,
//! so a column of quantities adds in SIMD lanes and never drifts. The one rounding there is happens where a quantity
//! meets a ratio (a rate, a share, a price) and it is half to even, through `i128`, at the commodity's quantum.
//!
//! Magnitudes stay under [`Qty::LIMIT`] (10¹⁷ quanta: a hundred trillion dollars in cents), so the sum of up to
//! ninety of them cannot overflow an `i64` and a product with a ratio of `i64` parts cannot overflow an `i128`.

use std::fmt;
use std::ops::{Add, AddAssign, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Qty(pub i64);

impl Qty {
    pub const ZERO: Qty = Qty(0);
    pub const LIMIT: i64 = 100_000_000_000_000_000;

    pub const fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn checked_add(self, other: Qty) -> Option<Qty> {
        self.0.checked_add(other.0).filter(|n| n.abs() <= Qty::LIMIT).map(Qty)
    }

    /// `self × ratio`, rounded half to even to a whole quantum.
    pub fn times(self, ratio: Ratio) -> Option<Qty> {
        let n = div_half_even(self.0 as i128 * ratio.num as i128, ratio.den as i128)?;
        i64::try_from(n).ok().filter(|n| n.abs() <= Qty::LIMIT).map(Qty)
    }

    /// The same amount at another scale: exact when finer, half to even when coarser.
    pub fn rescale(self, from: u8, to: u8) -> Option<Qty> {
        if to >= from {
            let factor = 10i64.checked_pow((to - from) as u32)?;
            self.0.checked_mul(factor).filter(|n| n.abs() <= Qty::LIMIT).map(Qty)
        } else {
            let divisor = 10i128.pow((from - to) as u32);
            Some(Qty(div_half_even(self.0 as i128, divisor)? as i64))
        }
    }

    /// Reads a written decimal (`1_234.56`, `-3`, `.5`) at `scale`. A digit finer than the quantum is an error, never
    /// a rounding: what was written is what is counted.
    pub fn parse(text: &str, scale: u8) -> Result<Qty, AmountError> {
        let (negative, body) = match text.as_bytes().first() {
            Some(b'-') => (true, &text[1..]),
            Some(b'+') => (false, &text[1..]),
            _ => (false, text),
        };
        let (whole, fraction) = body.split_once('.').unwrap_or((body, ""));
        if whole.is_empty() && fraction.is_empty() {
            return Err(AmountError::NotANumber);
        }
        let mut n: i64 = 0;
        let mut digits = 0;
        for b in whole.bytes() {
            match b {
                b'0'..=b'9' => {
                    n = n.checked_mul(10).and_then(|n| n.checked_add((b - b'0') as i64)).ok_or(AmountError::TooLarge)?;
                    digits += 1;
                }
                b'_' | b',' if digits > 0 => {}
                _ => return Err(AmountError::NotANumber),
            }
        }
        let mut places = 0u8;
        for b in fraction.bytes() {
            match b {
                b'0'..=b'9' => {
                    if places == scale {
                        if b == b'0' {
                            continue;
                        }
                        return Err(AmountError::FinerThanQuantum { scale });
                    }
                    n = n.checked_mul(10).and_then(|n| n.checked_add((b - b'0') as i64)).ok_or(AmountError::TooLarge)?;
                    places += 1;
                }
                b'_' => {}
                _ => return Err(AmountError::NotANumber),
            }
        }
        let n = n.checked_mul(10i64.pow((scale - places) as u32)).ok_or(AmountError::TooLarge)?;
        if n > Qty::LIMIT {
            return Err(AmountError::TooLarge);
        }
        Ok(Qty(if negative { -n } else { n }))
    }

    /// The amount written at `scale`: `1234` at scale 2 is `12.34`.
    pub fn display(self, scale: u8) -> impl fmt::Display {
        struct Shown(i64, u8);
        impl fmt::Display for Shown {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let (n, scale) = (self.0, self.1 as u32);
                let sign = if n < 0 { "-" } else { "" };
                let unit = 10u64.pow(scale);
                let (whole, part) = (n.unsigned_abs() / unit, n.unsigned_abs() % unit);
                if scale == 0 {
                    write!(f, "{sign}{whole}")
                } else {
                    write!(f, "{sign}{whole}.{part:0width$}", width = scale as usize)
                }
            }
        }
        Shown(self.0, scale)
    }
}

impl Add for Qty {
    type Output = Qty;
    fn add(self, other: Qty) -> Qty {
        Qty(self.0 + other.0)
    }
}

impl Sub for Qty {
    type Output = Qty;
    fn sub(self, other: Qty) -> Qty {
        Qty(self.0 - other.0)
    }
}

impl Neg for Qty {
    type Output = Qty;
    fn neg(self) -> Qty {
        Qty(-self.0)
    }
}

impl AddAssign for Qty {
    fn add_assign(&mut self, other: Qty) {
        self.0 += other.0;
    }
}

impl SubAssign for Qty {
    fn sub_assign(&mut self, other: Qty) {
        self.0 -= other.0;
    }
}

impl std::iter::Sum for Qty {
    fn sum<I: Iterator<Item = Qty>>(iter: I) -> Qty {
        Qty(iter.map(|q| q.0).sum())
    }
}

/// Why a written amount is not one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AmountError {
    NotANumber,
    TooLarge,
    /// More decimal places than the commodity counts: `1.234 USD`.
    FinerThanQuantum { scale: u8 },
}

impl fmt::Display for AmountError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AmountError::NotANumber => f.write_str("not a number"),
            AmountError::TooLarge => f.write_str("too large to count exactly"),
            AmountError::FinerThanQuantum { scale } => {
                write!(f, "has more than the {scale} decimal places its commodity counts")
            }
        }
    }
}

/// An exact ratio `num / den`, `den > 0`, kept in lowest terms: a rate, a share, a price per unit.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Ratio {
    pub num: i64,
    pub den: i64,
}

impl Ratio {
    pub const ZERO: Ratio = Ratio { num: 0, den: 1 };
    pub const ONE: Ratio = Ratio { num: 1, den: 1 };

    pub fn new(num: i64, den: i64) -> Option<Ratio> {
        if den == 0 {
            return None;
        }
        let g = gcd(num.unsigned_abs(), den.unsigned_abs()) as i64;
        let sign = den.signum();
        Some(Ratio { num: sign * num / g, den: sign * den / g })
    }

    /// Reads `3.8%`, `0.70`, `1/3`.
    pub fn parse(text: &str) -> Option<Ratio> {
        if let Some((n, d)) = text.split_once('/') {
            let (n, d) = (Ratio::parse(n)?, Ratio::parse(d)?);
            return Ratio::new(n.num.checked_mul(d.den)?, n.den.checked_mul(d.num)?);
        }
        let (body, percent) = text.strip_suffix('%').map_or((text, false), |b| (b, true));
        let places = body.split_once('.').map_or(0, |(_, f)| f.bytes().filter(u8::is_ascii_digit).count());
        let num = Qty::parse(body, u8::try_from(places).ok()?).ok()?.0;
        let den = 10i64.checked_pow(places as u32)?.checked_mul(if percent { 100 } else { 1 })?;
        Ratio::new(num, den)
    }

    /// `self × other`, reduced as it is formed; none if it does not fit.
    pub fn checked_mul(self, other: Ratio) -> Option<Ratio> {
        let (a, b) = (gcd(self.num.unsigned_abs(), other.den as u64) as i64, gcd(other.num.unsigned_abs(), self.den as u64) as i64);
        Ratio::new((self.num / a).checked_mul(other.num / b)?, (self.den / b).checked_mul(other.den / a)?)
    }
}

fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.max(1)
}

/// `n / d` rounded half to even, `d > 0`.
pub fn div_half_even(n: i128, d: i128) -> Option<i128> {
    if d <= 0 {
        return None;
    }
    let (q, r) = (n.div_euclid(d), n.rem_euclid(d));
    let twice = r * 2;
    Some(if twice > d || twice == d && q & 1 == 1 { q + 1 } else { q })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn written_amounts_are_exact() {
        assert_eq!(Qty::parse("1_234.56", 2), Ok(Qty(123_456)));
        assert_eq!(Qty::parse("-3", 2), Ok(Qty(-300)));
        assert_eq!(Qty::parse(".5", 2), Ok(Qty(50)));
        assert_eq!(Qty::parse("1.230", 2), Ok(Qty(123)));
        assert_eq!(Qty::parse("1.234", 2), Err(AmountError::FinerThanQuantum { scale: 2 }));
        assert_eq!(Qty::parse("1.2.3", 2), Err(AmountError::NotANumber));
        assert_eq!(Qty(-123_456).display(2).to_string(), "-1234.56");
        assert_eq!(Qty(7).display(0).to_string(), "7");
    }

    #[test]
    fn rounding_is_half_to_even_at_the_quantum() {
        let third = Ratio::new(1, 3).unwrap();
        assert_eq!(Qty(100).times(third), Some(Qty(33)));
        assert_eq!(Qty(5).times(Ratio::new(1, 2).unwrap()), Some(Qty(2)));
        assert_eq!(Qty(15).times(Ratio::new(1, 2).unwrap()), Some(Qty(8)));
        assert_eq!(Qty(-15).times(Ratio::new(1, 2).unwrap()), Some(Qty(-8)));
        assert_eq!(Qty(12_345).rescale(2, 0), Some(Qty(123)));
        assert_eq!(Qty(12_350).rescale(2, 0), Some(Qty(124)));
        assert_eq!(Qty(12_250).rescale(2, 0), Some(Qty(122)));
        assert_eq!(Ratio::parse("3.8%"), Ratio::new(38, 1000));
        assert_eq!(Ratio::parse("1/3"), Ratio::new(1, 3));
        assert_eq!(Ratio::parse("0.70"), Ratio::new(7, 10));
    }
}
