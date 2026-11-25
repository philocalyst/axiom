//! Calendar days, and the only door the kernel has to the calendar.
//!
//! A [`Day`] counts days since 1970-01-01 in an `i32`, so a column of them is four bytes a row and compares as
//! integers. Converting to and from the civil calendar is Ben Joffe's arithmetic
//! (<https://www.benjoffe.com/fast-date-64>, Boost Software License 1.0, © 2025 Ben Joffe): the Gregorian cycle is
//! unfolded by multiply-shifts instead of divisions, counting backwards from a far epoch so every intermediate stays
//! positive. The weekday is one multiplication (<https://www.benjoffe.com/fast-day-of-week>).
//!
//! `jiff` is the calendar's authority: [`Day`] converts to and from `jiff::civil::Date` exactly, and the tests hold
//! Joffe's arithmetic to `jiff` over jiff's whole range. The kernel never asks either one what day it is now: a day
//! is always given (see `docs/v6/DESIGN.md` §2.3).

use std::fmt;
use std::ops::Add;

/// Days since 1970-01-01.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
#[repr(transparent)]
pub struct Day(pub i32);

// Joffe's constants for the full 32-bit range.
const ERAS: u64 = 14_704;
const D_SHIFT: u64 = 146_097 * ERAS - 719_469;
const Y_SHIFT: u32 = (400 * ERAS - 1) as u32;
const SCALE: u32 = 32;
const SHIFT_0: u32 = 30_556 * SCALE;
const SHIFT_1: u32 = 5_980 * SCALE;
const C1: u64 = 505_054_698_555_331; // ⌊2^64·4 / 146097⌋: divides by days per century
const C2: u64 = 50_504_432_782_230_121; // ⌈2^64·4 / 1461⌉: divides by days per year
const C3: u64 = 8_619_973_866_219_416 * 32 / SCALE as u64; // ⌊2^64 / 2140⌋

impl Day {
    /// The bounds of an unbounded span: before every day, and after every day.
    pub const MIN: Day = Day(i32::MIN);
    pub const MAX: Day = Day(i32::MAX);

    /// The day of a civil date, if the date exists.
    pub const fn from_ymd(year: i32, month: u32, day: u32) -> Option<Day> {
        if year < -999_999 || year > 999_999 || month < 1 || month > 12 || day < 1 || day > days_in_month(year, month)
        {
            return None;
        }
        // Joffe's overflow-safe inverse: years that begin in March, then the month table as one multiply-shift.
        let bump = (month <= 2) as u32;
        let years = (year + 5_880_000) as u32 - bump;
        let centuries = years / 100;
        let shift: i32 = if bump == 1 { 8_829 } else { -2_919 };
        let year_days = years * 365 + years / 4 - centuries + centuries / 4;
        let month_days = (979 * month as i32 + shift) as u32 / 32;
        Some(Day(year_days.wrapping_add(month_days + day).wrapping_sub(2_148_345_369) as i32))
    }

    /// The civil date: `(year, month 1–12, day 1–31)`.
    pub const fn ymd(self) -> (i32, u32, u32) {
        // Reverse the count, then fold the 100- and 400-year rules onto a Julian calendar.
        let rev = (D_SHIFT as i64 - self.0 as i64) as u64;
        let cen = ((C1 as u128 * rev as u128) >> 64) as u64;
        let jul = rev - cen / 4 + cen;
        // Years and the fraction of the year from one 128-bit product: both halves are used.
        let num = C2 as u128 * jul as u128;
        let years = Y_SHIFT.wrapping_sub((num >> 64) as u32);
        let part = (((24_451 * SCALE) as u128 * (num as u64) as u128) >> 64) as u32;
        // January and February belong to the next civil year.
        let bump = (part < 3_952 * SCALE) as u32;
        let shift = if bump == 1 { SHIFT_1 } else { SHIFT_0 };
        let n = (years % 4) * (16 * SCALE) + shift - part;
        let month = n / (2_048 * SCALE);
        let day = ((C3 as u128 * (n % (2_048 * SCALE)) as u128) >> 64) as u32 + 1;
        (years.wrapping_add(bump) as i32, month, day)
    }

    pub const fn year(self) -> i32 {
        self.ymd().0
    }

    /// Monday = 0 … Sunday = 6, in one multiply. `rd × ⌊2^32/7⌋` leaves the remainder mod 7 in the top three bits;
    /// two shifts correct the truncated constant, and a table rotates Joffe's Sunday-first count to Monday-first.
    pub const fn weekday(self) -> u32 {
        const M: u32 = ((1u64 << 32) / 7) as u32;
        const Z: u32 = 0x9500_0000;
        const MONDAY_FIRST: [u32; 8] = [6, 0, 1, 2, 3, 4, 5, 0];
        let rd = self.0;
        let a = (rd as u32).wrapping_mul(M).wrapping_add(Z);
        let b = ((rd >> 1) + (rd >> 4)) as u32;
        MONDAY_FIRST[(a.wrapping_add(b) >> 29) as usize]
    }

    pub const fn add_days(self, n: i32) -> Day {
        Day(self.0 + n)
    }

    /// Days from `earlier` to `self`.
    pub const fn days_since(self, earlier: Day) -> i32 {
        self.0 - earlier.0
    }

    /// `self + span`, months first and clamped to the month's end (Jan 31 + 1m = Feb 28), then days; `None` past the
    /// calendar, or from an unbounded end, which has no month to count from.
    pub fn checked_add(self, span: Span) -> Option<Day> {
        if self == Day::MIN || self == Day::MAX {
            return None;
        }
        let (y, m, d) = self.ymd();
        let months = y as i64 * 12 + (m as i64 - 1) + span.months as i64;
        let (y, m) = (i32::try_from(months.div_euclid(12)).ok()?, months.rem_euclid(12) as u32 + 1);
        let clamped = Day::from_ymd(y, m, d.min(days_in_month(y, m)))?;
        clamped.0.checked_add(span.days).map(Day)
    }

    /// The calendar span from `earlier` to `self`: whole months, then the days left. An age, a holding period.
    pub fn since(self, earlier: Day) -> Span {
        let ((y1, m1, d1), (y2, m2, d2)) = (earlier.ymd(), self.ymd());
        let months = (y2 - y1) * 12 + m2 as i32 - m1 as i32 - (d2 < d1) as i32;
        Span { months, days: self.0 - (earlier + Span::months(months)).0 }
    }

    pub fn month_start(self) -> Day {
        let (y, m, _) = self.ymd();
        Day::from_ymd(y, m, 1).expect("the first of a month")
    }

    pub fn month_end(self) -> Day {
        let (y, m, _) = self.ymd();
        Day::from_ymd(y, m, days_in_month(y, m)).expect("the last of a month")
    }

    pub fn year_start(self) -> Day {
        Day::from_ymd(self.year(), 1, 1).expect("new year's day")
    }

    pub fn year_end(self) -> Day {
        Day::from_ymd(self.year(), 12, 31).expect("new year's eve")
    }

    /// Parses `YYYY-MM-DD`. The eight digits are checked together and folded into four two-digit fields with one
    /// multiply (SWAR): `d·10 + d'` for every pair at once.
    pub fn parse(text: &[u8]) -> Option<Day> {
        let s: &[u8; 10] = text.try_into().ok()?;
        if s[4] != b'-' || s[7] != b'-' {
            return None;
        }
        let w = u64::from_le_bytes([s[0], s[1], s[2], s[3], s[5], s[6], s[8], s[9]]);
        let d = w.wrapping_sub(0x3030_3030_3030_3030);
        // Every byte a digit: no byte borrowed below '0', and none above '9' once 6 is added.
        if (d | d.wrapping_add(0x0606_0606_0606_0606)) & 0xF0F0_F0F0_F0F0_F0F0 != 0 {
            return None;
        }
        let pairs = (d * 10 + (d >> 8)) & 0x00FF_00FF_00FF_00FF;
        let year = (pairs & 0xFF) * 100 + (pairs >> 16 & 0xFF);
        Day::from_ymd(year as i32, (pairs >> 32 & 0xFF) as u32, (pairs >> 48) as u32)
    }

    /// The civil date, for the calendar work that is `jiff`'s: zones, statement timestamps, formatting.
    pub fn date(self) -> Option<jiff::civil::Date> {
        let (y, m, d) = self.ymd();
        jiff::civil::Date::new(i16::try_from(y).ok()?, m as i8, d as i8).ok()
    }
}

impl From<jiff::civil::Date> for Day {
    fn from(date: jiff::civil::Date) -> Day {
        Day::from_ymd(date.year() as i32, date.month() as u32, date.day() as u32).expect("jiff's dates are days")
    }
}

/// Adds whole months, clamped to the month's end, then days. Past the calendar it panics; [`Day::checked_add`] is
/// the sum that can say so.
impl Add<Span> for Day {
    type Output = Day;
    fn add(self, span: Span) -> Day {
        self.checked_add(span).expect("the sum is a day")
    }
}

impl fmt::Display for Day {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Day::MIN => f.write_str("the beginning"),
            Day::MAX => f.write_str("the end"),
            _ => {
                let (y, m, d) = self.ymd();
                write!(f, "{y:04}-{m:02}-{d:02}")
            }
        }
    }
}

/// A legal holiday of the District of Columbia: the federal ones (5 U.S.C. §6103(a), (c)) and its own Emancipation Day
/// (D.C. Official Code §1-612.02(a)). A deadline under the internal revenue laws that falls on one moves to the next day
/// that is not a Saturday, a Sunday or one of these (IRC §7503, which takes "legal holiday" to mean a legal holiday in the
/// District of Columbia).
///
/// The rules are those since the Uniform Monday Holiday Act took effect in 1971, with the holidays added since: Martin
/// Luther King Jr.'s birthday from 1986 and Juneteenth from 2021 (Emancipation Day from 2005, Inauguration Day from 1969).
/// A holiday on a Saturday is kept on the Friday before and one on a Sunday on the Monday after (5 U.S.C. §6103(b),
/// Executive Order 11582 §3, D.C. Official Code §1-612.02(b)), which is why Tax Day was Monday April 18 in 2022: Emancipation
/// Day, a Saturday, was kept on Friday April 15. A holiday only some states keep (Patriots' Day, Maine's and
/// Massachusetts') is not here: §7503 adds those only for an office in that state.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Holiday {
    NewYear,
    KingBirthday,
    Inauguration,
    WashingtonBirthday,
    Emancipation,
    Memorial,
    Juneteenth,
    Independence,
    Labor,
    Columbus,
    Veterans,
    Thanksgiving,
    Christmas,
}

impl Holiday {
    pub const ALL: [Holiday; 13] = [
        Holiday::NewYear,
        Holiday::KingBirthday,
        Holiday::Inauguration,
        Holiday::WashingtonBirthday,
        Holiday::Emancipation,
        Holiday::Memorial,
        Holiday::Juneteenth,
        Holiday::Independence,
        Holiday::Labor,
        Holiday::Columbus,
        Holiday::Veterans,
        Holiday::Thanksgiving,
        Holiday::Christmas,
    ];

    /// The day the holiday falls on in `year`, before it is moved off a weekend; none in a year it is not kept.
    pub fn falls(self, year: i32) -> Option<Day> {
        let monday = |month, nth| nth_weekday(year, month, 0, nth);
        match self {
            Holiday::NewYear => Day::from_ymd(year, 1, 1),
            Holiday::KingBirthday => monday(1, 3).filter(|_| year >= 1986),
            // Each fourth year after 1965: the year after a presidential election.
            Holiday::Inauguration => Day::from_ymd(year, 1, 20).filter(|_| year >= 1969 && (year - 1969) % 4 == 0),
            Holiday::WashingtonBirthday => monday(2, 3),
            Holiday::Emancipation => Day::from_ymd(year, 4, 16).filter(|_| year >= 2005),
            Holiday::Memorial => last_monday(year, 5),
            Holiday::Juneteenth => Day::from_ymd(year, 6, 19).filter(|_| year >= 2021),
            Holiday::Independence => Day::from_ymd(year, 7, 4),
            Holiday::Labor => monday(9, 1),
            Holiday::Columbus => monday(10, 2),
            Holiday::Veterans => Day::from_ymd(year, 11, 11),
            Holiday::Thanksgiving => nth_weekday(year, 11, 3, 4),
            Holiday::Christmas => Day::from_ymd(year, 12, 25),
        }
    }

    /// The day the holiday is kept in `year`: the Friday before one that falls on a Saturday, the Monday after one that
    /// falls on a Sunday. New Year's Day on a Saturday is kept on the last day of the year before.
    pub fn kept(self, year: i32) -> Option<Day> {
        let day = self.falls(year)?;
        Some(match day.weekday() {
            5 => day.add_days(-1),
            6 => day.add_days(1),
            _ => day,
        })
    }
}

/// The `nth` (from 1) day of the week (Monday = 0) in a month.
fn nth_weekday(year: i32, month: u32, weekday: u32, nth: i32) -> Option<Day> {
    let first = Day::from_ymd(year, month, 1)?;
    let ahead = (weekday as i32 - first.weekday() as i32).rem_euclid(7);
    Some(first.add_days(ahead + 7 * (nth - 1)))
}

/// The last Monday of a month.
fn last_monday(year: i32, month: u32) -> Option<Day> {
    let last = Day::from_ymd(year, month, days_in_month(year, month))?;
    Some(last.add_days(-(last.weekday() as i32)))
}

impl Day {
    /// Whether a legal holiday of the District of Columbia is kept on this day (see [`Holiday`]).
    pub fn is_holiday(self) -> bool {
        let year = self.year();
        // A New Year's Day on a Saturday is kept on the Friday before it, in the year before.
        Holiday::ALL.iter().any(|holiday| holiday.kept(year) == Some(self) || (self.ymd() == (year, 12, 31) && holiday.kept(year + 1) == Some(self)))
    }

    /// Whether a deadline can fall on this day: not a Saturday, a Sunday or a legal holiday (IRC §7503).
    pub fn is_business_day(self) -> bool {
        self.weekday() < 5 && !self.is_holiday()
    }

    /// The day a deadline falling on this day is due: this day, or the next that is a business day (IRC §7503).
    pub fn business_day(self) -> Day {
        let mut day = self;
        while !day.is_business_day() {
            day = day.add_days(1);
        }
        day
    }
}

pub const fn is_leap(year: i32) -> bool {
    // Divisible by 4, and by 400 when by 100: for multiples of 100, "by 400" is "by 16".
    let mask = if year % 100 == 0 { 15 } else { 3 };
    year & mask == 0
}

pub const fn days_in_month(year: i32, month: u32) -> u32 {
    if month == 2 {
        28 + is_leap(year) as u32
    } else {
        // 31 for odd months through July and even months from August.
        30 | (month ^ month >> 3)
    }
}

/// A calendar length: whole months, then days. `59y6m` is 714 months; `2w` is 14 days. Spans compare months first,
/// which is exact for spans [`Day::since`] makes, whose days never fill a month.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Span {
    pub months: i32,
    pub days: i32,
}

impl Span {
    pub const fn months(months: i32) -> Span {
        Span { months, days: 0 }
    }

    pub const fn days(days: i32) -> Span {
        Span { months: 0, days }
    }

    /// Parses `(digits [ymwd])+`: `59y6m`, `2w`, `60d`.
    pub fn parse(text: &[u8]) -> Option<Span> {
        let (mut span, mut n, mut digits) = (Span::default(), 0i32, false);
        for &b in text {
            match b {
                b'0'..=b'9' => {
                    n = n.checked_mul(10)?.checked_add((b - b'0') as i32)?;
                    digits = true;
                }
                b'y' | b'm' | b'w' | b'd' if digits => {
                    match b {
                        b'y' => span.months = span.months.checked_add(n.checked_mul(12)?)?,
                        b'm' => span.months = span.months.checked_add(n)?,
                        b'w' => span.days = span.days.checked_add(n.checked_mul(7)?)?,
                        _ => span.days = span.days.checked_add(n)?,
                    }
                    (n, digits) = (0, false);
                }
                _ => return None,
            }
        }
        (!digits && !text.is_empty()).then_some(span)
    }
}

impl fmt::Display for Span {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let parts = [(self.months / 12, "y"), (self.months % 12, "m"), (self.days, "d")];
        let mut wrote = false;
        for (n, unit) in parts.into_iter().filter(|&(n, _)| n != 0) {
            write!(f, "{n}{unit}")?;
            wrote = true;
        }
        if !wrote {
            f.write_str("0d")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joffe_agrees_with_jiff_over_all_of_jiffs_calendar() {
        let first = Day::from(jiff::civil::Date::MIN).0;
        let last = Day::from(jiff::civil::Date::MAX).0;
        let mut date = jiff::civil::Date::MIN;
        for z in first..=last {
            let day = Day(z);
            let (y, m, d) = day.ymd();
            assert_eq!((y, m, d), (date.year() as i32, date.month() as u32, date.day() as u32), "day {z}");
            assert_eq!(Day::from_ymd(y, m, d), Some(day));
            assert_eq!(day.weekday(), date.weekday().to_monday_zero_offset() as u32, "weekday of {date}");
            assert_eq!(day.date(), Some(date));
            if z < last {
                date = date.tomorrow().unwrap();
            }
        }
    }

    #[test]
    fn parsing_is_strict() {
        assert_eq!(Day::parse(b"1970-01-01"), Some(Day(0)));
        assert_eq!(Day::parse(b"2024-02-29").map(|d| d.to_string()).as_deref(), Some("2024-02-29"));
        for bad in [&b"2023-02-29"[..], b"2026-13-01", b"2026-00-10", b"2026/01/01", b"2026-1-011", b"20a6-01-01"] {
            assert_eq!(Day::parse(bad), None, "{}", String::from_utf8_lossy(bad));
        }
        for bad in [&b"2026-01-32"[..], b"2026-01-:1", b"2026-01-/1", b"\x7f026-01-01"] {
            assert_eq!(Day::parse(bad), None, "{}", String::from_utf8_lossy(bad));
        }
    }

    fn kept(year: i32) -> Vec<String> {
        let mut days: Vec<Day> = Holiday::ALL.iter().filter_map(|h| h.kept(year)).collect();
        days.sort();
        days.dedup();
        days.iter().map(|d| d.to_string()).collect()
    }

    #[test]
    fn the_holidays_of_the_years_the_laws_cover_are_kept_on_the_days_the_government_keeps_them() {
        // 5 U.S.C. §6103 and D.C. Official Code §1-612.02, against the Office of Personnel Management's calendars.
        assert_eq!(
            kept(2024),
            ["2024-01-01", "2024-01-15", "2024-02-19", "2024-04-16", "2024-05-27", "2024-06-19", "2024-07-04", "2024-09-02", "2024-10-14", "2024-11-11", "2024-11-28", "2024-12-25"]
        );
        // Inauguration Day, January 20, is also the third Monday.
        assert_eq!(
            kept(2025),
            ["2025-01-01", "2025-01-20", "2025-02-17", "2025-04-16", "2025-05-26", "2025-06-19", "2025-07-04", "2025-09-01", "2025-10-13", "2025-11-11", "2025-11-27", "2025-12-25"]
        );
        // July 4 is a Saturday: kept on Friday the 3rd.
        assert_eq!(
            kept(2026),
            ["2026-01-01", "2026-01-19", "2026-02-16", "2026-04-16", "2026-05-25", "2026-06-19", "2026-07-03", "2026-09-07", "2026-10-12", "2026-11-11", "2026-11-26", "2026-12-25"]
        );
    }

    #[test]
    fn a_holiday_on_a_weekend_is_kept_beside_it_even_across_the_new_year() {
        let day = |text: &str| Day::parse(text.as_bytes()).unwrap();
        // New Year's Day 2022 was a Saturday: the Friday before, in 2021, was the holiday.
        assert!(day("2021-12-31").is_holiday() && !day("2022-01-01").is_business_day() && !day("2022-01-03").is_holiday());
        // 2023: January 1 a Sunday, kept Monday the 2nd; Emancipation Day, April 16 a Sunday, kept Monday the 17th.
        assert!(day("2023-01-02").is_holiday() && day("2023-04-17").is_holiday());
        // 2022: Emancipation Day, a Saturday, kept on Friday April 15.
        assert!(day("2022-04-15").is_holiday());
        // Juneteenth is no holiday before 2021; Emancipation Day none before 2005; Martin Luther King Jr. Day none before 1986.
        assert!(!day("2020-06-19").is_holiday() && !day("2004-04-16").is_holiday() && !day("1984-01-16").is_holiday() && day("1986-01-20").is_holiday());
        // Inauguration Day: 2029 (a Saturday, kept Friday the 19th), none in 2026; in 2013 it was a Sunday, kept Monday.
        assert!(day("2029-01-19").is_holiday() && !day("2026-01-20").is_holiday() && Holiday::Inauguration.kept(2013) == Some(day("2013-01-21")));
        // Columbus Day is the second Monday, Memorial Day the last.
        assert!(day("2026-10-12").is_holiday() && day("2025-05-26").is_holiday() && !day("2025-05-19").is_holiday());
    }

    #[test]
    fn a_deadline_moves_to_the_next_business_day() {
        let due = |text: &str| Day::parse(text.as_bytes()).unwrap().business_day().to_string();
        // Tax Day: 2025 a Tuesday, 2022 held back by Emancipation Day, 2023 a Saturday and then the holiday on Monday.
        assert_eq!([due("2025-04-15"), due("2022-04-15"), due("2023-04-15")], ["2025-04-15", "2022-04-18", "2023-04-18"]);
        // The 1040-ES days: June 15, 2025 a Sunday; January 15, 2024 a holiday; September 15, 2026 a Tuesday; January 15, 2027 a Friday.
        assert_eq!([due("2025-06-15"), due("2024-01-15"), due("2026-09-15"), due("2027-01-15")], ["2025-06-16", "2024-01-16", "2026-09-15", "2027-01-15"]);
    }

    #[test]
    fn calendar_arithmetic() {
        let jan31 = Day::parse(b"2026-01-31").unwrap();
        assert_eq!((jan31 + Span::months(1)).to_string(), "2026-02-28");
        let born = Day::parse(b"1966-08-15").unwrap();
        let age = Day::parse(b"2026-02-14").unwrap().since(born);
        assert_eq!(age, Span { months: 59 * 12 + 5, days: 30 });
        assert!(age < Span::parse(b"59y6m").unwrap());
        assert!(Day::parse(b"2026-02-15").unwrap().since(born) >= Span::parse(b"59y6m").unwrap());
        assert_eq!(Span::parse(b"2w"), Some(Span::days(14)));
        assert_eq!(Day::MAX.checked_add(Span::days(1)), None);
        assert_eq!([days_in_month(2026, 7), days_in_month(2026, 9), days_in_month(1900, 2)], [31, 30, 28]);
    }
}
