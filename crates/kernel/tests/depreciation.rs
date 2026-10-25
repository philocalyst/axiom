use axiom_kernel::{
    depreciation::{Convention, StraightLine},
    scalar::Span,
    *,
};
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn money(text: &str) -> Money {
    scalar::decimal(text).unwrap()
}

#[test]
fn long_service_lives_keep_the_reference_cent_boundaries_and_terminal_half_month() {
    // Independent numerical expectations from reference engine/calc.rs.
    let schedule = StraightLine::new(
        money("282000"),
        Span {
            months: 330,
            days: 0,
        },
        day("2024-03-01"),
        Convention::MidMonth,
        2,
    )
    .unwrap();
    assert_eq!(
        schedule.over(day("2024-03-01"), day("2025-12-31"), false),
        Ok(money("18372.73"))
    );
    let mut quarter = Money::ZERO;
    for (first, until, expected) in [
        ("2026-01-01", "2026-01-31", "854.54"),
        ("2026-02-01", "2026-02-28", "854.55"),
        ("2026-03-01", "2026-03-31", "854.54"),
    ] {
        let value = schedule.over(day(first), day(until), false).unwrap();
        assert_eq!(value, money(expected));
        quarter += value;
    }
    assert_eq!(quarter, money("2563.63"));
    assert_eq!(
        schedule.over(day("2026-01-01"), day("2026-03-31"), false),
        Ok(quarter)
    );
    assert_eq!(
        schedule.over(day("2026-02-01"), day("2026-02-15"), true),
        Ok(money("427.28"))
    );
}

#[test]
fn partial_calendar_months_do_not_round_the_service_fraction_before_money() {
    let schedule = StraightLine::new(
        money("1.01"),
        Span { months: 3, days: 0 },
        day("2026-01-15"),
        Convention::Actual,
        2,
    )
    .unwrap();
    let mut sum = Money::ZERO;
    for (first, until, expected) in [
        ("2026-01-01", "2026-01-31", "0.18"),
        ("2026-02-01", "2026-02-28", "0.34"),
        ("2026-03-01", "2026-03-31", "0.34"),
        ("2026-04-01", "2026-04-30", "0.15"),
    ] {
        let value = schedule.over(day(first), day(until), false).unwrap();
        assert_eq!(value, money(expected));
        sum += value;
    }
    assert_eq!(sum, money("1.01"));
    assert_eq!(schedule.over(Day::MIN, Day::MAX, false), Ok(sum));
}
