//! Calendar, wire identity, and financial duration contracts.
use axiom_kernel::Day;
use std::hash::{Hash, Hasher};

#[test]
fn compact_day_keeps_the_epoch_integer_contract() {
    assert_eq!(std::mem::size_of::<Day>(), 4);
    assert_eq!(std::mem::size_of::<Option<Day>>(), 6);
    assert_eq!(Day::default(), Day::EPOCH);
    for (text, integer) in [
        ("0001-01-01", -719_162),
        ("1969-12-31", -1),
        ("1970-01-01", 0),
        ("2000-02-29", 11_016),
        ("9999-12-31", 2_932_896),
    ] {
        let day: Day = text.parse().unwrap();
        assert_eq!(day.epoch_days(), integer);
        assert_eq!(Day::from_epoch_days(integer), Some(day));
        assert_eq!(day.to_string(), text);
        assert_eq!(serde_json::to_string(&day).unwrap(), integer.to_string());
        assert_eq!(
            serde_json::from_str::<Day>(&integer.to_string()).unwrap(),
            day
        );
        assert_eq!(format!("{day:?}"), format!("Day({integer})"));
        // Keep the preexisting Hash input, independently of the new representation.
        #[derive(Default)]
        struct Bytes(Vec<u8>);
        impl Hasher for Bytes {
            fn finish(&self) -> u64 {
                0
            }
            fn write(&mut self, bytes: &[u8]) {
                self.0.extend_from_slice(bytes);
            }
        }
        let (mut actual, mut expected) = (Bytes::default(), Bytes::default());
        day.hash(&mut actual);
        integer.hash(&mut expected);
        assert_eq!(actual.0, expected.0);
    }
}

#[test]
fn checked_days_reject_every_boundary_escape() {
    for integer in [i32::MIN, -719_163, 2_932_897, i32::MAX] {
        assert!(Day::from_epoch_days(integer).is_none());
        assert!(serde_json::from_str::<Day>(&integer.to_string()).is_err());
    }
    for text in [
        "-0001-01-01",
        "0000-01-01",
        "10000-01-01",
        "1900-02-29",
        "2026-02-30",
    ] {
        assert!(text.parse::<Day>().is_err());
    }
    assert!(Day::MIN.add_days(-1).is_none());
    assert!(Day::MAX.add_days(1).is_none());
    assert!(Day::EPOCH.add_days(i64::MIN).is_none());
    assert!(Day::EPOCH.add_days(i64::MAX).is_none());
    let width = i64::from(Day::MAX.days_since(Day::MIN));
    assert_eq!(Day::MIN.add_days(width), Some(Day::MAX));
    assert_eq!(Day::MAX.add_days(-width), Some(Day::MIN));
    assert!(Day::MIN.add_days(width + 1).is_none());
    assert!(Day::MAX.add_days(-width - 1).is_none());
    assert_eq!(Day::MIN.add_days(0), Some(Day::MIN));
    assert_eq!(Day::MAX.add_days(0), Some(Day::MAX));
    // 0001-01-01 is Monday: week_start never needs an unsupported prior date.
    for offset in 0..7 {
        assert_eq!(Day::MIN.add_days(offset).unwrap().week_start(), Day::MIN);
    }
    assert!(Day::MAX.week_start() >= Day::MIN);
    assert!(Day::MAX.week_start() <= Day::MAX);
    assert_eq!(
        Day::ymd(2026, 1, 31).unwrap().add_months(1),
        Day::ymd(2026, 2, 28)
    );
    assert_eq!(
        Day::ymd(2000, 2, 29).unwrap().add_months(12),
        Day::ymd(2001, 2, 28)
    );
}

#[test]
fn every_supported_day_keeps_the_independent_calendar_and_week_bounds() {
    let mut calendar = time::Date::from_calendar_date(1, time::Month::January, 1).unwrap();
    for integer in Day::MIN.epoch_days()..=Day::MAX.epoch_days() {
        let day = Day::from_epoch_days(integer).unwrap();
        assert_eq!(day.epoch_days(), integer);
        let actual = day.date();
        assert_eq!(
            (
                i32::from(actual.year()),
                actual.month() as u8,
                actual.day() as u8
            ),
            (calendar.year(), calendar.month() as u8, calendar.day())
        );
        let monday = day.week_start();
        let distance = integer - monday.epoch_days();
        assert!((0..=6).contains(&distance));
        assert!(monday >= Day::MIN);
        assert_eq!(distance as u8, calendar.weekday().number_days_from_monday());
        if integer < Day::MAX.epoch_days() {
            calendar = calendar.next_day().unwrap();
        }
    }
    assert_eq!(
        calendar,
        time::Date::from_calendar_date(9999, time::Month::December, 31).unwrap()
    );
}

#[test]
fn financial_month_decomposition_and_sequential_spans_keep_legacy_meaning() {
    fn legacy_months(date: time::Date, delta: i32) -> Option<time::Date> {
        let month = date
            .year()
            .checked_mul(12)?
            .checked_add(date.month() as i32 - 1)?
            .checked_add(delta)?;
        let year = month.div_euclid(12);
        if !(1..=9999).contains(&year) {
            return None;
        }
        let month = time::Month::try_from((month.rem_euclid(12) + 1) as u8).ok()?;
        (1..=date.day())
            .rev()
            .find_map(|day| time::Date::from_calendar_date(year, month, day).ok())
    }
    fn native(date: time::Date) -> Day {
        Day::ymd(date.year(), date.month() as u8, date.day()).unwrap()
    }
    for year in 1600..2000 {
        for month in 1..=12 {
            let first =
                time::Date::from_calendar_date(year, time::Month::try_from(month).unwrap(), 1)
                    .unwrap();
            let last = legacy_months(first, 1).unwrap().previous_day().unwrap();
            for earlier in [first, last] {
                for offset in [-13, -12, -2, -1, 0, 1, 2, 12, 13] {
                    for tail in [-2, -1, 0, 1, 2] {
                        let later = legacy_months(earlier, offset)
                            .unwrap()
                            .checked_add(time::Duration::days(tail))
                            .unwrap();
                        let months = (later.year() - earlier.year()) * 12 + later.month() as i32
                            - earlier.month() as i32
                            - i32::from(later.day() < earlier.day());
                        let boundary = legacy_months(earlier, months).unwrap();
                        let expected = axiom_kernel::scalar::Span {
                            months,
                            days: later.to_julian_day() - boundary.to_julian_day(),
                        };
                        let actual = native(later).since(native(earlier)).unwrap();
                        assert_eq!(actual, expected, "{later} since {earlier}");
                        assert_eq!(actual.after(native(earlier)), Some(native(later)));
                    }
                }
            }
        }
    }
    let earlier = Day::ymd(2026, 2, 1).unwrap();
    let mixed = Day::ymd(2026, 1, 31).unwrap().since(earlier).unwrap();
    assert_eq!(
        mixed,
        axiom_kernel::scalar::Span {
            months: -1,
            days: 30
        }
    );
    assert_eq!(mixed.after(earlier), Day::ymd(2026, 1, 31));
    assert_eq!(std::mem::size_of::<axiom_kernel::scalar::Span>(), 8);
    assert_eq!(std::mem::size_of::<jiff::Span>(), 64);
}
