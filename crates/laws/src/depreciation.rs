//! Straight-line recovery of a cost over a life, in the residential mid-month convention.
//!
//! A part placed in service in a month is recovered for half of it, each month after for the whole of it, and the
//! month it is sold in for half again. So the recovery is counted in half-months, and what has been recovered by the
//! end of any month is a share of the basis on the cumulative curve ([`axiom_core::spread`]): a period's recovery is
//! the rounded cumulative amount at its end less the rounded cumulative amount before it. Months, years and any
//! grouping of them add up to the same figures, and over the whole life to the basis exactly (DESIGN §3).

use axiom_core::{Day, Qty, Span, spread};

use crate::value::Fault;

/// The days an `each` law is asked about: a whole period, or the part of it before the thing was sold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Over {
    pub first: Day,
    pub last: Day,
    /// The thing was sold on `last`, so the month it ends in counts half.
    pub sold: bool,
}

/// The part of `basis` recovered over `over`, for a life of whole months that begins in the month of `start`.
pub(crate) fn straight_line(basis: Qty, life: Span, start: Day, over: Over) -> Result<Qty, Fault> {
    if life.days != 0 || life.months <= 0 {
        return Err(Fault::Type("a life is a whole number of months, such as `27.5y`"));
    }
    let before = halves(start, life.months, over.first.add_days(-1), false);
    let through = halves(start, life.months, over.last, over.sold);
    Ok(spread::between(basis, before, through, 2 * i64::from(life.months)))
}

/// The half-months recovered by the end of the month `last` falls in. A part sold in the month it was placed in
/// service has had the half month, no less; one sold after the life has run out has had all of it.
fn halves(start: Day, life: i32, last: Day, sold: bool) -> i64 {
    let month = |day: Day| i64::from(day.year()) * 12 + i64::from(day.ymd().1);
    let (elapsed, life) = (month(last) - month(start), i64::from(life));
    match elapsed {
        ..0 => 0,
        0 => 1,
        _ if elapsed >= life => 2 * life,
        _ => 2 * elapsed + 1 - i64::from(sold),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIFE: Span = Span::months(330);

    fn day(y: i32, m: u32, d: u32) -> Day {
        Day::from_ymd(y, m, d).unwrap()
    }

    fn month(y: i32, m: u32) -> Over {
        Over { first: day(y, m, 1), last: day(y, m, 1).month_end(), sold: false }
    }

    /// 301,480.00 USD in cents: the 07 house less its land.
    const BUILDING: Qty = Qty(30_148_000);

    #[test]
    fn the_month_placed_in_service_counts_half() {
        let jan = straight_line(BUILDING, LIFE, day(2025, 1, 15), month(2025, 1)).unwrap();
        let feb = straight_line(BUILDING, LIFE, day(2025, 1, 15), month(2025, 2)).unwrap();
        assert_eq!((jan, feb), (Qty(45_679), Qty(91_357)), "456.79 USD, then 913.57 USD: a half month, a whole one");
        assert_eq!(straight_line(BUILDING, LIFE, day(2025, 1, 15), month(2024, 12)).unwrap(), Qty::ZERO, "nothing before it");
    }

    #[test]
    fn months_add_up_to_the_basis_over_the_whole_life() {
        let start = day(2025, 1, 15);
        // Two years past the end of the life: nothing is recovered once it has run out.
        let total: Qty = (0..354).map(|k| straight_line(BUILDING, LIFE, start, month(2025 + k / 12, 1 + k as u32 % 12)).unwrap()).sum();
        assert_eq!(total, BUILDING);
        let last = straight_line(BUILDING, LIFE, start, month(2052, 7)).unwrap();
        assert_eq!(last, Qty(45_679), "the half month left at the end of the 330th month");
        assert_eq!(straight_line(BUILDING, LIFE, start, month(2052, 8)).unwrap(), Qty::ZERO);
        // A year is the same cumulative curve as its twelve months.
        let year = Over { first: day(2026, 1, 1), last: day(2026, 12, 31), sold: false };
        let months: Qty = (1..=12).map(|m| straight_line(BUILDING, LIFE, start, month(2026, m)).unwrap()).sum();
        assert_eq!(straight_line(BUILDING, LIFE, start, year).unwrap(), months);
    }

    #[test]
    fn a_part_placed_in_service_mid_year_runs_from_its_own_day() {
        let roof = Qty(1_420_000);
        let start = day(2025, 9, 15);
        let recovered = |over| straight_line(roof, LIFE, start, over).unwrap();
        assert_eq!(recovered(month(2025, 8)), Qty::ZERO);
        let through_november: Qty = (9..=11).map(|m| recovered(month(2025, m))).sum();
        assert_eq!(through_november, Qty(10_758), "two and a half months, rounded once, at the end");
        let year = Over { first: day(2025, 1, 1), last: day(2025, 12, 31), sold: false };
        assert_eq!(recovered(year), Qty(15_061), "three and a half months to the end of December");
    }

    #[test]
    fn the_month_of_the_sale_counts_half_again() {
        let sold = Over { first: day(2025, 12, 1), last: day(2025, 12, 29), sold: true };
        let through_november: Qty = (1..=11).map(|m| straight_line(BUILDING, LIFE, day(2025, 1, 15), month(2025, m)).unwrap()).sum();
        let december = straight_line(BUILDING, LIFE, day(2025, 1, 15), sold).unwrap();
        assert_eq!(through_november + december, Qty(1_004_933), "11 months in all: 10,049.33 USD");
        let roof: Qty = [month(2025, 9), month(2025, 10), month(2025, 11), sold].into_iter().map(|over| straight_line(Qty(1_420_000), LIFE, day(2025, 9, 15), over).unwrap()).sum();
        assert_eq!(roof, Qty(12_909), "3 months in all: 129.09 USD");
        // Sold in the month it began: the half month it was in service, not nothing.
        let same_month = Over { first: day(2025, 1, 1), last: day(2025, 1, 20), sold: true };
        assert_eq!(straight_line(BUILDING, LIFE, day(2025, 1, 15), same_month).unwrap(), Qty(45_679));
    }

    #[test]
    fn a_life_is_whole_months() {
        let odd = Span { months: 12, days: 3 };
        assert!(straight_line(BUILDING, odd, day(2025, 1, 1), month(2025, 1)).is_err());
        assert!(straight_line(BUILDING, Span::months(0), day(2025, 1, 1), month(2025, 1)).is_err());
    }
}
