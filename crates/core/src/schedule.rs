//! When something falls due: the days of a schedule, in closed form.
//!
//! A schedule is a grid of periods (every `n` months or `n` days from an anchor) and, in each period, the days it
//! lands on (`on 1`, `on 15, last`, `on 04-15`, `on friday`). Period `k`'s days are computed from `k` directly, never
//! by stepping from the one before, so the occurrence nearest a day is a division away and a month-end clamp never
//! drags later months with it: `monthly on 31` is January 31, February 28, March 31.

use crate::day::{Day, days_in_month};

/// How long a period is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Every {
    Months(u16),
    Days(u16),
}

impl Every {
    /// About how many days a period lasts: what "near" means for an occurrence kept late or early.
    pub const fn days(self) -> i32 {
        match self {
            Every::Months(m) => m as i32 * 30,
            Every::Days(d) => d as i32,
        }
    }
}

/// A day within a period.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On {
    /// `on 15`: the month's 15th, its last day in a shorter month.
    MonthDay(u8),
    /// `on last`.
    Last,
    /// `on 04-15`: in a period of a year or more, that month and day of the period's first year.
    YearDay(u8, u8),
    /// `on friday`, Monday = 0: the first such weekday in the period.
    Weekday(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Schedule {
    pub every: Every,
    /// Up to two landings a period (`twice monthly on 1, 15`); none lands on the period's own first day.
    pub on: [Option<On>; 2],
    /// The first period starts here; nothing before it is due.
    pub anchor: Day,
}

const fn month_index(day: Day) -> i64 {
    let (y, m, _) = day.ymd();
    y as i64 * 12 + m as i64 - 1
}

impl Schedule {
    /// The day period `k` starts.
    fn base(&self, k: i64) -> Option<Day> {
        match self.every {
            Every::Months(m) => {
                let index = month_index(self.anchor) + k * m as i64;
                let (y, mo) = (index.div_euclid(12) as i32, (index.rem_euclid(12) + 1) as u32);
                let (_, _, d) = self.anchor.ymd();
                Day::from_ymd(y, mo, d.min(days_in_month(y, mo)))
            }
            Every::Days(d) => {
                let n = self.anchor.0 as i64 + k * d as i64;
                i32::try_from(n).ok().map(Day)
            }
        }
    }

    fn land(base: Day, on: On) -> Option<Day> {
        let (y, m, _) = base.ymd();
        match on {
            On::MonthDay(d) => Day::from_ymd(y, m, (d as u32).min(days_in_month(y, m))),
            On::Last => Day::from_ymd(y, m, days_in_month(y, m)),
            On::YearDay(month, d) => {
                let month = (month as u32).clamp(1, 12);
                // The year whose landing falls in the period: this year's, or next year's when the period starts after it.
                let this = Day::from_ymd(y, month, (d as u32).min(days_in_month(y, month)))?;
                if this >= base { Some(this) } else { Day::from_ymd(y + 1, month, (d as u32).min(days_in_month(y + 1, month))) }
            }
            On::Weekday(w) => Some(base.add_days(((w as u32 + 7 - base.weekday()) % 7) as i32)),
        }
    }

    /// The days period `k` lands on, earliest first.
    pub fn period(&self, k: i64) -> impl Iterator<Item = Day> {
        let base = if k < 0 { None } else { self.base(k) };
        let mut days = [None, None];
        if let Some(base) = base {
            match self.on {
                [None, None] => days[0] = Some(base),
                on => {
                    for (slot, o) in days.iter_mut().zip(on) {
                        *slot = o.and_then(|o| Schedule::land(base, o));
                    }
                }
            }
            if let [Some(a), Some(b)] = days {
                if a > b {
                    days = [Some(b), Some(a)];
                } else if a == b {
                    days[1] = None;
                }
            }
        }
        days.into_iter().flatten()
    }

    /// The period a day falls in (its start on or before the day); negative before the anchor.
    pub fn period_of(&self, day: Day) -> i64 {
        let k = match self.every {
            Every::Months(m) => (month_index(day) - month_index(self.anchor)).div_euclid(m as i64),
            Every::Days(d) => (day.0 as i64 - self.anchor.0 as i64).div_euclid(d as i64),
        };
        // A clamped start (anchor on the 31st) can put the day before its period's start: step back once.
        match self.base(k) {
            Some(start) if start > day => k - 1,
            _ => k,
        }
    }

    /// The due days in `from..=until`, in order. A landing can lie a period past its start (`on 04-15` in a period
    /// from July), so the walk starts one period early.
    pub fn between(&self, from: Day, until: Day) -> impl Iterator<Item = Day> + '_ {
        let start = (self.period_of(from) - 1).max(0);
        (start..)
            .map_while(move |k| self.base(k).filter(|&b| b <= until).map(|_| k))
            .flat_map(move |k| self.period(k))
            .filter(move |&d| d >= from && d <= until && d >= self.anchor)
    }

    /// The due day nearest `day`, earlier on a tie; none if nothing is due within a period of it.
    pub fn nearest(&self, day: Day) -> Option<Day> {
        let reach = self.every.days() + 31;
        let from = day.add_days(-reach).max(self.anchor);
        self.between(from, day.add_days(reach)).min_by_key(|d| (d.days_since(day).abs(), *d > day))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(s: &str) -> Day {
        Day::parse(s.as_bytes()).unwrap()
    }

    fn dues(s: Schedule, from: &str, until: &str) -> Vec<String> {
        s.between(day(from), day(until)).map(|d| d.to_string()).collect()
    }

    #[test]
    fn a_month_end_clamp_does_not_drag_later_months() {
        let s = Schedule { every: Every::Months(1), on: [Some(On::MonthDay(31)), None], anchor: day("2026-01-01") };
        assert_eq!(dues(s, "2026-01-01", "2026-04-30"), ["2026-01-31", "2026-02-28", "2026-03-31", "2026-04-30"]);
        let anchored = Schedule { every: Every::Months(1), on: [None, None], anchor: day("2026-01-31") };
        assert_eq!(dues(anchored, "2026-01-01", "2026-03-31"), ["2026-01-31", "2026-02-28", "2026-03-31"]);
    }

    #[test]
    fn twice_monthly_yearly_and_weekly() {
        let twice = Schedule { every: Every::Months(1), on: [Some(On::Last), Some(On::MonthDay(15))], anchor: day("2026-02-01") };
        assert_eq!(dues(twice, "2026-01-01", "2026-03-20"), ["2026-02-15", "2026-02-28", "2026-03-15"]);
        let yearly = Schedule { every: Every::Months(12), on: [Some(On::YearDay(4, 15)), None], anchor: day("2026-07-01") };
        assert_eq!(dues(yearly, "2026-01-01", "2028-12-31"), ["2027-04-15", "2028-04-15"], "nothing before the anchor is due");
        let fridays = Schedule { every: Every::Days(14), on: [Some(On::Weekday(4)), None], anchor: day("2026-03-02") };
        assert_eq!(dues(fridays, "2026-03-01", "2026-04-01"), ["2026-03-06", "2026-03-20"]);
    }

    #[test]
    fn the_nearest_occurrence_is_found_by_arithmetic() {
        let rent = Schedule { every: Every::Months(1), on: [Some(On::MonthDay(1)), None], anchor: day("2026-01-01") };
        assert_eq!(rent.nearest(day("2026-03-04")), Some(day("2026-03-01")));
        assert_eq!(rent.nearest(day("2026-02-27")), Some(day("2026-03-01")));
        assert_eq!(rent.nearest(day("2025-11-20")), Some(day("2026-01-01")));
        assert_eq!(rent.period_of(day("2040-06-30")), 173);
        let far = Schedule { every: Every::Months(1), on: [Some(On::MonthDay(1)), None], anchor: day("2026-01-01") };
        assert_eq!(far.between(day("2900-01-01"), day("2900-02-01")).count(), 2, "a far window starts there, not at the anchor");
    }
}
