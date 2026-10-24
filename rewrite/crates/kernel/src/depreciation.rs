//! A straight-line service life is a cumulative weight measure over calendar
//! boundaries. Integer weights preserve partial-month fractions until the
//! reporting quantum; adjacent windows telescope without daily allocations.
use crate::{Code, Day, Money, allocation::Shares, scalar::Span};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Convention {
    Actual,
    MidMonth,
}

pub struct StraightLine {
    cost: Money,
    first_month: i64,
    months: i64,
    denominator: i64,
    first_weight: i64,
    precision: u32,
    convention: Convention,
}
fn month_index(day: Day) -> i64 {
    i64::from(day.year()) * 12 + i64::from(day.month()) - 1
}
impl StraightLine {
    pub fn new(
        cost: Money,
        life: Span,
        service: Day,
        convention: Convention,
        precision: u32,
    ) -> Result<Self, Code> {
        if life.months <= 0 || life.days != 0 || cost < Money::ZERO || precision > 28 {
            return Err(Code::InvalidAmount);
        }
        let last = service
            .month_start()
            .add_months(1)
            .and_then(|day| day.add_days(-1))
            .unwrap_or(Day::MAX);
        let (denominator, first_weight) = match convention {
            Convention::MidMonth => (2, 1),
            Convention::Actual => (
                i64::from(last.day()),
                i64::from(last.day() - service.day() + 1),
            ),
        };
        Ok(Self {
            cost,
            first_month: month_index(service),
            months: i64::from(life.months),
            denominator,
            first_weight,
            precision,
            convention,
        })
    }
    fn cumulative(&self, day: Day, terminal: Option<i64>) -> Result<Money, Code> {
        let offset = month_index(day) - self.first_month;
        if offset < 0 {
            return Ok(Money::ZERO);
        }
        let whole = self.months * self.denominator;
        let mut weight = if offset < self.months {
            self.first_weight + offset * self.denominator
        } else {
            whole
        };
        if terminal == Some(month_index(day)) && offset > 0 && offset < self.months {
            weight -= self.denominator / 2;
        }
        Shares::new(self.cost, Money::from(whole), self.precision)?.take(Money::from(weight))
    }
    /// `terminal` takes half of the sale month under the mid-month convention.
    pub fn over(&self, from: Day, until: Day, terminal: bool) -> Result<Money, Code> {
        if until < from {
            return Err(Code::InvalidDate);
        }
        let terminal =
            (terminal && self.convention == Convention::MidMonth).then_some(month_index(until));
        let through = self.cumulative(until, terminal)?;
        let before = from
            .add_days(-1)
            .map_or(Ok(Money::ZERO), |day| self.cumulative(day, terminal))?;
        through.checked_sub(before).ok_or(Code::Overflow)
    }
}
