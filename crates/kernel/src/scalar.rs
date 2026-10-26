//! Stack-resident decimals and calendar arithmetic, with checked public operations.
use crate::model::Sym;
use rust_decimal::{Decimal, RoundingStrategy, prelude::ToPrimitive};
use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};
use time::{Date, Month, macros::format_description};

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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize)]
#[serde(transparent)]
pub struct Day(pub(crate) i32);
impl Day {
    pub const EPOCH: Self = Self(0);
    pub const fn from_epoch_days(days: i32) -> Option<Self> {
        if days >= Self::MIN.0 && days <= Self::MAX.0 {
            Some(Self(days))
        } else {
            None
        }
    }
    pub const fn epoch_days(self) -> i32 {
        self.0
    }
    pub const MIN: Self = Self(-719_162);
    pub const MAX: Self = Self(2_932_896);
    pub(crate) const fn from_date(date: Date) -> Self {
        Self(date.to_julian_day() - 2_440_588)
    }
    pub fn date(self) -> Option<Date> {
        Date::from_julian_day(self.0.checked_add(2_440_588)?).ok()
    }
    pub fn ymd(year: i32, month: u8, day: u8) -> Option<Self> {
        if !(1..=9999).contains(&year) {
            return None;
        }
        Date::from_calendar_date(year, Month::try_from(month).ok()?, day)
            .ok()
            .map(Self::from_date)
    }
    pub fn year(self) -> i32 {
        self.date().map_or(1970, |d| d.year())
    }
    pub fn month(self) -> u8 {
        self.date().map_or(1, |d| d.month() as u8)
    }
    pub fn day(self) -> u8 {
        self.date().map_or(1, |d| d.day())
    }
    pub fn add_days(self, days: i64) -> Option<Self> {
        let days = i32::try_from(days).ok()?;
        Self::from_epoch_days(self.0.checked_add(days)?)
    }
    pub fn add_months(self, months: i32) -> Option<Self> {
        let month = self
            .year()
            .checked_mul(12)?
            .checked_add(self.month() as i32 - 1)?
            .checked_add(months)?;
        let year = month.div_euclid(12);
        let month = (month.rem_euclid(12) + 1) as u8;
        (1..=self.day())
            .rev()
            .find_map(|d| Self::ymd(year, month, d))
    }
    /// Whole calendar months, then remaining days, for holding-period rules.
    pub fn since(self, earlier: Self) -> Option<Span> {
        let months = (self.year() - earlier.year()) * 12 + self.month() as i32
            - earlier.month() as i32
            - i32::from(self.day() < earlier.day());
        let boundary = earlier.add_months(months)?;
        Some(Span {
            months,
            days: self.0 - boundary.0,
        })
    }
    pub fn month_start(self) -> Self {
        Self::ymd(self.year(), self.month(), 1).unwrap_or(self)
    }
    pub fn year_start(self) -> Self {
        Self::ymd(self.year(), 1, 1).unwrap_or(self)
    }
    pub(crate) fn weekday(self) -> u8 {
        (self.0 + 3).rem_euclid(7) as u8
    }
    pub fn week_start(self) -> Self {
        Self(self.0 - i32::from(self.weekday()))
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
        Date::parse(text, format_description!("[year]-[month]-[day]"))
            .ok()
            .map(Self::from_date)
            .filter(|d| Self::from_epoch_days(d.0).is_some())
            .ok_or("expected a valid YYYY-MM-DD in years 0001 through 9999")
    }
}
impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let d = self.date().ok_or(fmt::Error)?;
        write!(f, "{:04}-{:02}-{:02}", d.year(), d.month() as u8, d.day())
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
        let first = day.month_start();
        Self(
            first,
            first
                .add_months(1)
                .and_then(|next| next.add_days(-1))
                .unwrap_or(Day::MAX),
        )
    }
    pub fn year(day: Day) -> Self {
        Self(day.year_start(), Day::ymd(day.year(), 12, 31).unwrap())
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
