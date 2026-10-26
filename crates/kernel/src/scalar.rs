//! Stack-resident decimals and calendar arithmetic, with checked public operations.
use crate::model::Sym;
use jiff::{Span as DateSpan, civil::Date};
use rust_decimal::{Decimal, RoundingStrategy, prelude::ToPrimitive};
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

pub type Money = Decimal;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Quantity {
    pub value: Money,
    pub unit: Sym,
}
impl Quantity {
    pub const fn new(value: Money, unit: Sym) -> Self {
        Self { value, unit }
    }
    pub fn same_representation(self, other: Self) -> bool {
        self.unit == other.unit
            && self.value.mantissa() == other.value.mantissa()
            && self.value.scale() == other.value.scale()
            && self.value.is_sign_negative() == other.value.is_sign_negative()
    }
    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        if self.unit != rhs.unit {
            return None;
        }
        Some(Self::new(self.value.checked_add(rhs.value)?, self.unit))
    }
    pub fn rounded(self, precision: u32) -> Self {
        Self {
            value: self
                .value
                .round_dp_with_strategy(precision, RoundingStrategy::MidpointNearestEven),
            ..self
        }
    }
}
/// Parse separators using a stack buffer; no allocation on a valid amount.
pub fn decimal(text: &str) -> Result<Money, &'static str> {
    if text.is_empty()
        || !text
            .bytes()
            .all(|b| b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-' | b'+' | b'/' | b'%'))
    {
        return Err("invalid number");
    }

    let mut buffer = [0_u8; 64];
    let mut end = 0;
    for byte in text.bytes().filter(|b| *b != b'_') {
        if end == buffer.len() {
            return Err("number exceeds decimal capacity");
        }
        buffer[end] = byte;
        end += 1;
    }
    let text = std::str::from_utf8(&buffer[..end]).map_err(|_| "invalid number")?;
    if let Some((n, d)) = text.split_once('/') {
        return Money::from_str_exact(n)
            .ok()
            .and_then(|n| Money::from_str_exact(d).ok().and_then(|d| n.checked_div(d)))
            .ok_or("invalid fraction or division by zero");
    }
    let (text, percent) = text.strip_suffix('%').map_or((text, false), |s| (s, true));
    let n = Money::from_str_exact(text).map_err(|_| "invalid or unrepresentable decimal")?;
    if percent {
        n.checked_div(Money::ONE_HUNDRED).ok_or("decimal overflow")
    } else {
        Ok(n)
    }
}

/// A Gregorian civil date in years 0001 through 9999.
/// Jiff owns calendar validation and arithmetic; the private wrapper enforces the book's domain.
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
#[repr(transparent)]
pub struct Day(Date);
impl Day {
    pub const EPOCH: Self = Self(Date::constant(1970, 1, 1));
    pub const MIN: Self = Self(Date::constant(1, 1, 1));
    pub const MAX: Self = Self(Date::constant(9999, 12, 31));
    /// Construct from an epoch-day integer, checking the supported book calendar.
    pub fn from_epoch_days(days: i32) -> Option<Self> {
        Self::EPOCH.add_days(i64::from(days))
    }
    pub fn epoch_days(self) -> i32 {
        self.days_since(Self::EPOCH)
    }
    /// Signed whole civil days since an earlier date, independent of time zones.
    /// The supported calendar's entire difference fits in an i32.
    pub fn days_since(self, earlier: Self) -> i32 {
        (self.0.duration_since(earlier.0).as_secs() / 86_400) as i32
    }
    /// Import a native civil date, rejecting year zero and negative years.
    pub fn from_date(date: Date) -> Option<Self> {
        (1..=9999).contains(&date.year()).then_some(Self(date))
    }
    /// Export the validated civil date without a fallible conversion.
    pub fn date(self) -> Date {
        self.0
    }
    pub fn ymd(year: i32, month: u8, day: u8) -> Option<Self> {
        Self::from_date(
            Date::new(
                i16::try_from(year).ok()?,
                i8::try_from(month).ok()?,
                i8::try_from(day).ok()?,
            )
            .ok()?,
        )
    }
    pub fn year(self) -> i32 {
        i32::from(self.0.year())
    }
    pub fn month(self) -> u8 {
        self.0.month() as u8
    }
    pub fn day(self) -> u8 {
        self.0.day() as u8
    }
    pub fn add_days(self, days: i64) -> Option<Self> {
        // Domain exhaustion is ordinary calendar termination, not a Jiff error.
        let target = i64::from(self.days_since(Self::MIN)).checked_add(days)?;
        if !(0..=i64::from(Self::MAX.days_since(Self::MIN))).contains(&target) {
            return None;
        }
        Self::from_date(
            self.0
                .checked_add(DateSpan::new().try_days(days).ok()?)
                .ok()?,
        )
    }
    pub fn add_months(self, months: i32) -> Option<Self> {
        let target = (self.year() * 12 + i32::from(self.month())).checked_add(months)?;
        let first = Self::MIN.year() * 12 + i32::from(Self::MIN.month());
        let last = Self::MAX.year() * 12 + i32::from(Self::MAX.month());
        if !(first..=last).contains(&target) {
            return None;
        }
        Self::from_date(
            self.0
                .checked_add(DateSpan::new().try_months(months).ok()?)
                .ok()?,
        )
    }
    /// Whole calendar months, then remaining days, for holding-period rules.
    /// Preserve the financial decomposition, including mixed signs for reverse periods.
    pub fn since(self, earlier: Self) -> Option<Span> {
        let months = (self.year() - earlier.year()) * 12 + self.month() as i32
            - earlier.month() as i32
            - i32::from(self.day() < earlier.day());
        let boundary = earlier.add_months(months)?;
        Some(Span {
            months,
            days: self.days_since(boundary),
        })
    }
    pub fn month_start(self) -> Self {
        Self(self.0.first_of_month())
    }
    pub fn year_start(self) -> Self {
        Self(self.0.first_of_year())
    }
    pub(crate) fn weekday(self) -> u8 {
        self.0.weekday().to_monday_zero_offset() as u8
    }
    pub fn week_start(self) -> Self {
        // MIN is Monday, so every supported week's Monday is also supported.
        self.add_days(-i64::from(self.weekday()))
            .expect("Monday falls within the supported calendar")
    }
}
impl std::hash::Hash for Day {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::hash::Hash::hash(&self.epoch_days(), state);
    }
}
impl Default for Day {
    fn default() -> Self {
        Self::EPOCH
    }
}
impl fmt::Debug for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Day").field(&self.epoch_days()).finish()
    }
}
impl Serialize for Day {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.epoch_days().serialize(serializer)
    }
}
impl<'de> Deserialize<'de> for Day {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let days = i32::deserialize(deserializer)?;
        Self::from_epoch_days(days)
            .ok_or_else(|| serde::de::Error::custom("date must be in years 0001 through 9999"))
    }
}
impl FromStr for Day {
    type Err = &'static str;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let expected = "expected a valid YYYY-MM-DD in years 0001 through 9999";
        let bytes = text.as_bytes();
        // The financial language accepts a date token, not Jiff's broader datetime syntax.
        if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
            return Err(expected);
        }
        text.parse::<Date>()
            .ok()
            .and_then(Self::from_date)
            .ok_or(expected)
    }
}
impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

/// A checked inclusive calendar interval, independent of an occurrence date.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct DayRange(Day, Day);
impl DayRange {
    pub fn new(first: Day, last: Day) -> Option<Self> {
        (first <= last).then_some(Self(first, last))
    }
    pub fn on(day: Day) -> Self {
        Self(day, day)
    }
    pub fn week(day: Day) -> Self {
        let first = day.week_start();
        Self(first, first.add_days(6).unwrap_or(Day::MAX))
    }
    pub fn week_ending(day: Day) -> Self {
        Self(day.add_days(-6).unwrap_or(Day::MIN), day)
    }
    pub fn month(day: Day) -> Self {
        Self(day.month_start(), Day(day.0.last_of_month()))
    }
    pub fn year(day: Day) -> Self {
        Self(day.year_start(), Day(day.0.last_of_year()))
    }
    pub fn bounds(self) -> (Day, Day) {
        (self.0, self.1)
    }
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Span {
    pub months: i32,
    pub days: i32,
}
impl Span {
    pub fn after(self, day: Day) -> Option<Day> {
        day.add_months(self.months)?.add_days(self.days as i64)
    }
    pub fn parse(mut text: &str) -> Option<Self> {
        if !matches!(text.as_bytes().last(), Some(b'y' | b'm' | b'w' | b'd')) {
            return None;
        }
        let mut span = Self::default();
        while !text.is_empty() {
            let digits = text
                .bytes()
                .take_while(|b| b.is_ascii_digit() || *b == b'.')
                .count();
            if digits == 0 {
                return None;
            }
            let suffix = *text.as_bytes().get(digits)?;
            let (target, multiplier) = match suffix {
                b'y' => (&mut span.months, 12),
                b'm' => (&mut span.months, 1),
                b'w' => (&mut span.days, 7),
                b'd' => (&mut span.days, 1),
                _ => return None,
            };
            let number = decimal(&text[..digits]).ok()?;
            let value = number.checked_mul(Money::from(multiplier))?;
            if !value.fract().is_zero() {
                return None;
            }
            *target = target.checked_add(value.to_i32()?)?;
            text = &text[digits + 1..];
        }
        Some(span)
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts = [
            (self.months / 12, "y"),
            (self.months % 12, "m"),
            (self.days, "d"),
        ];
        if self.months == 0 && self.days == 0 {
            return f.write_str("0d");
        }
        for (value, unit) in parts.into_iter().filter(|(value, _)| *value != 0) {
            write!(f, "{value}{unit}")?;
        }
        Ok(())
    }
}
