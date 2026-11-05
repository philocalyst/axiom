//! Lexical date completion and checked recognition periods share one calendar.
use crate::{Day, scalar::DayRange};

#[derive(Clone, Copy, Default)]
pub struct DateContext {
    year: Option<i32>,
    month: Option<u8>,
}
impl DateContext {
    pub fn from_path(path: &str) -> Self {
        let year = path.split('/').find_map(|part| {
            part.strip_suffix(".ax")
                .unwrap_or(part)
                .parse::<i32>()
                .ok()
                .filter(|year| (1000..=9999).contains(year))
        });
        let mut month = None;
        let segments = path.split('/');
        for (parent, child) in segments.clone().zip(segments.skip(1)) {
            if parent.parse::<i32>().ok() == year {
                month = child
                    .trim_end_matches(".ax")
                    .parse::<u8>()
                    .ok()
                    .filter(|month| (1..=12).contains(month));
            }
        }
        Self { year, month }
    }
    pub fn heading(text: &str) -> Option<Self> {
        if shape(text, &[4]) {
            return Some(Self {
                year: text.parse().ok(),
                month: None,
            });
        }
        if shape(text, &[4, 2]) {
            let day = month_start(text)?;
            return Some(Self::at(day));
        }
        None
    }
    pub fn at(day: Day) -> Self {
        Self {
            year: Some(day.year()),
            month: Some(day.month()),
        }
    }
    pub fn year(year: i32) -> Self {
        Self {
            year: Some(year),
            month: None,
        }
    }
    pub fn point(self, text: &str) -> Option<Day> {
        if text.len() == 10 {
            return text.parse().ok();
        }
        if shape(text, &[2, 2]) {
            return Day::ymd(self.year?, text[..2].parse().ok()?, text[3..].parse().ok()?);
        }
        Day::ymd(self.year?, self.month?, text.parse().ok()?)
    }
    /// Prefix ranges retain native short final-day completion from their start.
    pub(super) fn covered(self, text: &str) -> Option<DayRange> {
        let (first, last) = text.split_once("..")?;
        let first = self.point(first)?;
        DayRange::new(first, Self::at(first).point(last)?)
    }
    /// A plain name remains a beneficiary; a written calendar bound must be valid.
    pub(super) fn period(self, text: &str) -> Result<Option<DayRange>, &'static str> {
        if let Some((first, last)) = text.split_once("..") {
            return match (self.bound(first)?, self.bound(last)?) {
                (Some(first), Some(last)) => DayRange::new(first.bounds().0, last.bounds().1)
                    .map(Some)
                    .ok_or("a covered period must run from the earlier day to the later"),
                (None, None) => Ok(None),
                _ => Err("a covered period needs two valid calendar bounds"),
            };
        }
        self.bound(text)
    }
    fn bound(self, text: &str) -> Result<Option<DayRange>, &'static str> {
        let range = if shape(text, &[4]) {
            let year = text.parse().ok().and_then(|year| Day::ymd(year, 1, 1));
            year.map(DayRange::year)
        } else if shape(text, &[4, 2]) {
            month_start(text).map(DayRange::month)
        } else if shape(text, &[4, 2, 2]) || shape(text, &[2, 2]) {
            self.point(text).map(DayRange::on)
        } else {
            return Ok(None);
        };
        range
            .map(Some)
            .ok_or("a covered period needs valid dates in years 0001 through 9999")
    }
}
fn month_start(text: &str) -> Option<Day> {
    let (year, month) = text.split_once('-')?;
    Day::ymd(year.parse().ok()?, month.parse().ok()?, 1)
}
fn shape(text: &str, widths: &[usize]) -> bool {
    let mut parts = text.split('-');
    widths.iter().all(|width| {
        parts.next().is_some_and(|part| {
            part.len() == *width && part.bytes().all(|byte| byte.is_ascii_digit())
        })
    }) && parts.next().is_none()
}
