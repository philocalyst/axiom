//! What an expression is worth.
//!
//! Evaluation is total (LANGUAGE §8): a figure that is missing is a [`Fault`], not an early exit, and what depends on
//! it faults too. A value is small and `Copy`, so the evaluator allocates nothing per flow: names are interned
//! ([`Sym`]), and a schedule is a reference to a param row, not a copy of its brackets.
//!
//! Amounts carry their unit. `empty` is the polymorphic zero: it adds to anything and compares as the zero of what it
//! meets, so `max(x, empty)` needs no unit written.

use std::cmp::Ordering;

use axiom_core::{Day, Id, Qty, Ratio, Span};
use axiom_engine::{Place, Purpose, Unit};
use axiom_model::{SystemInfo, Taking};

use crate::ir::{Rounding, Sym};

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Val {
    /// `empty`.
    Zero,
    Money(Qty, Unit),
    /// What one unit of something is worth in a unit of money (`0.70 USD per MI`): the rate, the money, the unit it is per.
    Rate(Ratio, Unit, Unit),
    /// A pure number: a rate, a count, a year.
    Num(Ratio),
    Span(Span),
    Day(Day),
    Bool(bool),
    /// A name used as a value: a filing status, `single`.
    Word(Sym),
    Unit(Unit),
    Place(Place),
    Purpose(Purpose),
    /// A `^code`, as a position in the book's codes.
    Code(u32),
    /// What took a gain out.
    Taking(Taking),
    /// A system, as a slot names it: where an employer works.
    System(Id<SystemInfo>),
    /// Row `row` of param `param`, a progressive schedule.
    Schedule(u32, u32),
}

/// Why a value could not be had.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Fault {
    /// No row of a param serves this lookup: the param, the year asked, the keys, and what is there instead.
    Row { param: u32, year: i32, keys: [Option<Sym>; 3], miss: Miss },
    /// A property the thing does not have, and no kind gives a default for.
    Unset { place: Place, slot: Sym },
    /// `business` asked of an owner who owns none: as unknown as an unset slot, so `known(business)` is false.
    NoBusiness,
    /// No price to convert a unit to the base currency.
    Price { unit: Unit, day: Day },
    /// Operands that do not go together.
    Type(&'static str),
    /// A construct whose value lives in a stage this crate does not run.
    Unmodelled(&'static str),
}

/// How a param lookup missed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Miss {
    /// Rows exist for these keys, but all begin after the day asked: the earliest begins in this year.
    Early(i32),
    /// No row has these keys.
    Keys,
}

pub(crate) type Got = Result<Val, Fault>;

impl Val {
    pub fn ratio(n: i64) -> Val {
        Val::Num(Ratio { num: n, den: 1 })
    }

    pub fn truth(self) -> Result<bool, Fault> {
        match self {
            Val::Bool(b) => Ok(b),
            _ => Err(Fault::Type("a condition must be true or false")),
        }
    }
}

fn units_agree(a: Unit, b: Unit) -> Result<Unit, Fault> {
    if a == b { Ok(a) } else { Err(Fault::Type("amounts of different units")) }
}

fn overflow() -> Fault {
    Fault::Type("an amount too large to count exactly")
}

fn checked(q: Option<Qty>) -> Result<Qty, Fault> {
    q.ok_or_else(overflow)
}

pub(crate) fn add(a: Val, b: Val) -> Got {
    match (a, b) {
        (Val::Zero, x) | (x, Val::Zero) => Ok(x),
        (Val::Money(p, u), Val::Money(q, v)) => Ok(Val::Money(checked(p.checked_add(q))?, units_agree(u, v)?)),
        (Val::Num(p), Val::Num(q)) => ratio_add(p, q, 1),
        (Val::Day(d), Val::Span(s)) | (Val::Span(s), Val::Day(d)) => {
            d.checked_add(s).map(Val::Day).ok_or(Fault::Type("a date past the calendar"))
        }
        (Val::Span(p), Val::Span(q)) => Ok(Val::Span(Span { months: p.months + q.months, days: p.days + q.days })),
        _ => Err(Fault::Type("these cannot be added")),
    }
}

pub(crate) fn sub(a: Val, b: Val) -> Got {
    match (a, b) {
        (x, Val::Zero) => Ok(x),
        (Val::Zero, x) => neg(x),
        (Val::Money(p, u), Val::Money(q, v)) => Ok(Val::Money(checked(p.checked_add(-q))?, units_agree(u, v)?)),
        (Val::Num(p), Val::Num(q)) => ratio_add(p, q, -1),
        (Val::Day(d), Val::Span(s)) => {
            let back = Span { months: -s.months, days: -s.days };
            d.checked_add(back).map(Val::Day).ok_or(Fault::Type("a date past the calendar"))
        }
        (Val::Day(d), Val::Day(e)) => Ok(Val::Span(d.since(e))),
        _ => Err(Fault::Type("these cannot be subtracted")),
    }
}

fn ratio_add(p: Ratio, q: Ratio, sign: i64) -> Got {
    let num = p.num.checked_mul(q.den).zip(q.num.checked_mul(p.den)).and_then(|(a, b)| a.checked_add(sign * b));
    let den = p.den.checked_mul(q.den);
    num.zip(den).and_then(|(n, d)| Ratio::new(n, d)).map(Val::Num).ok_or_else(overflow)
}

pub(crate) fn neg(a: Val) -> Got {
    match a {
        Val::Zero => Ok(Val::Zero),
        Val::Money(q, u) => Ok(Val::Money(-q, u)),
        Val::Num(r) => Ok(Val::Num(Ratio { num: -r.num, den: r.den })),
        _ => Err(Fault::Type("only an amount or a number has a negative")),
    }
}

pub(crate) fn mul(a: Val, b: Val) -> Got {
    match (a, b) {
        (Val::Zero, _) | (_, Val::Zero) => Ok(Val::Zero),
        (Val::Money(q, u), Val::Num(r)) | (Val::Num(r), Val::Money(q, u)) => Ok(Val::Money(checked(q.times(r))?, u)),
        (Val::Num(p), Val::Num(q)) => p.checked_mul(q).map(Val::Num).ok_or_else(overflow),
        _ => Err(Fault::Type("an amount times an amount means nothing; scale an amount by a number")),
    }
}

pub(crate) fn div(a: Val, b: Val) -> Got {
    match (a, b) {
        (Val::Zero, _) => Ok(Val::Zero),
        (_, Val::Zero) => Err(Fault::Type("division by zero")),
        (x, Val::Num(r)) if r.num != 0 => mul(x, Val::Num(Ratio::new(r.den, r.num).ok_or_else(overflow)?)),
        // How much of one amount another is: a share, exactly, to scale a third amount by (Form 1116's fraction).
        (Val::Money(p, u), Val::Money(q, v)) if q.0 != 0 => units_agree(u, v).and_then(|_| Ratio::new(p.0, q.0).map(Val::Num).ok_or_else(overflow)),
        _ => Err(Fault::Type("only division by a number, or by an amount of the same unit, is defined")),
    }
}

/// `x` to a multiple of `step`, exactly (the work of `round-down`, `round-up` and `round`): amounts of one unit, or two
/// numbers. `empty` is the zero of either, and a step is above nothing.
pub(crate) fn round(mode: Rounding, x: Val, step: Val) -> Got {
    let nothing = || Fault::Type("a step to round to is above nothing");
    match (x, step) {
        (Val::Zero, Val::Money(s, _)) if s.0 > 0 => Ok(Val::Zero),
        (Val::Zero, Val::Num(s)) if s.num > 0 => Ok(Val::Zero),
        (_, Val::Zero) => Err(nothing()),
        (Val::Money(q, u), Val::Money(s, v)) => {
            units_agree(u, v)?;
            if s.0 <= 0 {
                return Err(nothing());
            }
            let rounded = multiples(mode, i128::from(q.0), i128::from(s.0)) * i128::from(s.0);
            i64::try_from(rounded).ok().filter(|n| n.abs() <= Qty::LIMIT).map(|n| Val::Money(Qty(n), u)).ok_or_else(overflow)
        }
        (Val::Num(r), Val::Num(s)) => {
            if s.num <= 0 {
                return Err(nothing());
            }
            let rounded = multiples(mode, i128::from(r.num) * i128::from(s.den), i128::from(r.den) * i128::from(s.num)) * i128::from(s.num);
            i64::try_from(rounded).ok().and_then(|n| Ratio::new(n, s.den)).map(Val::Num).ok_or_else(overflow)
        }
        _ => Err(Fault::Type("`round` takes an amount and a step of the same unit, or two numbers")),
    }
}

/// How many steps of `m` the multiple of `m` that `mode` takes is from zero, for `n`: `n` over `m` to a whole number.
fn multiples(mode: Rounding, n: i128, m: i128) -> i128 {
    let (below, rest) = (n.div_euclid(m), n.rem_euclid(m));
    match mode {
        Rounding::Down => below,
        Rounding::Up => below + i128::from(rest > 0),
        // A half goes away from zero: up for a positive, down for a negative.
        Rounding::Nearest => below + i128::from(2 * rest > m || (2 * rest == m && n > 0)),
    }
}

/// The order of two values that have one: amounts, numbers, spans, days. `empty` is zero of what it meets.
pub(crate) fn order(a: Val, b: Val) -> Result<Ordering, Fault> {
    match (a, b) {
        (Val::Zero, Val::Zero) => Ok(Ordering::Equal),
        (Val::Zero, Val::Money(q, _)) => Ok(0.cmp(&q.0)),
        (Val::Money(q, _), Val::Zero) => Ok(q.0.cmp(&0)),
        (Val::Money(p, u), Val::Money(q, v)) => units_agree(u, v).map(|_| p.cmp(&q)),
        (Val::Zero, Val::Num(r)) => Ok(0.cmp(&r.num)),
        (Val::Num(r), Val::Zero) => Ok(r.num.cmp(&0)),
        (Val::Num(p), Val::Num(q)) => Ok((p.num as i128 * q.den as i128).cmp(&(q.num as i128 * p.den as i128))),
        (Val::Span(p), Val::Span(q)) => Ok(p.cmp(&q)),
        (Val::Day(p), Val::Day(q)) => Ok(p.cmp(&q)),
        _ => Err(Fault::Type("these cannot be compared in size")),
    }
}

/// Whether two values are the same: ordered ones by their order, names and things by identity.
pub(crate) fn same(a: Val, b: Val) -> Result<bool, Fault> {
    match (a, b) {
        (Val::Bool(p), Val::Bool(q)) => Ok(p == q),
        (Val::Word(p), Val::Word(q)) => Ok(p == q),
        (Val::Unit(p), Val::Unit(q)) => Ok(p == q),
        (Val::Place(p), Val::Place(q)) => Ok(p == q),
        (Val::Purpose(p), Val::Purpose(q)) => Ok(p == q),
        (Val::Code(p), Val::Code(q)) => Ok(p == q),
        (Val::Taking(p), Val::Taking(q)) => Ok(p == q),
        (Val::System(p), Val::System(q)) => Ok(p == q),
        _ => order(a, b).map(|o| o == Ordering::Equal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const USD: Unit = Unit(0);

    fn m(n: i64) -> Val {
        Val::Money(Qty(n), USD)
    }

    #[test]
    fn empty_is_the_zero_of_whatever_it_meets() {
        assert_eq!(add(Val::Zero, m(5)), Ok(m(5)));
        assert_eq!(sub(Val::Zero, m(5)), Ok(m(-5)));
        assert_eq!(order(m(-1), Val::Zero), Ok(Ordering::Less));
        assert_eq!(order(Val::Zero, Val::ratio(0)), Ok(Ordering::Equal));
        assert_eq!(mul(Val::Zero, m(3)), Ok(Val::Zero));
    }

    #[test]
    fn amounts_scale_by_numbers_half_even_and_never_by_amounts() {
        let rate = Val::Num(Ratio::parse("3.8%").unwrap());
        assert_eq!(mul(rate, m(10_000)), Ok(m(380)));
        assert_eq!(mul(m(5), Val::Num(Ratio::parse("50%").unwrap())), Ok(m(2)), "2.5 rounds to the even 2");
        assert_eq!(mul(m(15), Val::Num(Ratio::parse("50%").unwrap())), Ok(m(8)), "7.5 rounds to the even 8");
        assert!(mul(m(1), m(1)).is_err());
        assert!(add(m(1), Val::Money(Qty(1), Unit(1))).is_err(), "dollars and shares do not add");
    }

    #[test]
    fn rounding_takes_the_multiple_of_the_step_below_above_or_nearest_with_a_half_away_from_zero() {
        let usd = |n: i64| Val::Money(Qty(n), USD);
        let (down, up, near) = (Rounding::Down, Rounding::Up, Rounding::Nearest);
        // 12.34 to whole dollars (a step of 100 cents).
        assert_eq!([down, up, near].map(|mode| round(mode, usd(1_234), usd(100))), [Ok(usd(1_200)), Ok(usd(1_300)), Ok(usd(1_200))]);
        assert_eq!(round(near, usd(1_250), usd(100)), Ok(usd(1_300)), "a half goes up");
        assert_eq!(round(near, usd(-1_250), usd(100)), Ok(usd(-1_300)), "and away from zero below it");
        assert_eq!([down, up, near].map(|mode| round(mode, usd(-1_234), usd(100))), [Ok(usd(-1_300)), Ok(usd(-1_200)), Ok(usd(-1_200))]);
        assert_eq!([down, up, near].map(|mode| round(mode, usd(1_200), usd(100))), [Ok(usd(1_200)); 3], "a multiple is its own");
        assert_eq!(round(down, usd(1_234), usd(1_000)), Ok(usd(1_000)), "to a step of ten dollars");
        // Numbers: 2.7 to a multiple of 0.5, 7/3 to the whole.
        let half = Val::Num(Ratio::parse("0.5").unwrap());
        let num = |text: &str| Val::Num(Ratio::parse(text).unwrap());
        assert_eq!([down, up, near].map(|mode| round(mode, num("2.7"), half)), [Ok(num("2.5")), Ok(num("3")), Ok(num("2.5"))]);
        assert_eq!(round(near, num("2.75"), half), Ok(num("3")), "a quarter past is half a step");
        assert_eq!(round(near, num("7/3"), Val::ratio(1)), Ok(Val::ratio(2)));
        assert_eq!(round(up, num("-0.25"), half), Ok(Val::Num(Ratio::ZERO)));
        // `empty` is zero of either, and nothing else goes together.
        assert_eq!(round(near, Val::Zero, usd(100)), Ok(Val::Zero));
        assert!(round(near, usd(5), Val::Zero).is_err() && round(near, usd(5), usd(0)).is_err() && round(near, usd(5), usd(-100)).is_err(), "a step is above nothing");
        assert!(round(near, usd(5), Val::Money(Qty(100), Unit(1))).is_err(), "dollars to a step of shares");
        assert!(round(near, usd(5), Val::ratio(1)).is_err() && round(near, Val::ratio(5), usd(100)).is_err(), "an amount and a number");
    }

    #[test]
    fn an_amount_over_an_amount_of_its_unit_is_the_share_it_is_exactly() {
        let share = div(m(1_500), m(4_000)).unwrap();
        assert_eq!(share, Val::Num(Ratio::parse("37.5%").unwrap()));
        assert_eq!(mul(m(10_000), share), Ok(m(3_750)), "the share scales a third amount, rounded once");
        assert_eq!(div(m(5), Val::Zero), Err(Fault::Type("division by zero")));
        assert!(div(m(5), m(0)).is_err(), "no share of nothing");
        assert!(div(m(1), Val::Money(Qty(1), Unit(1))).is_err(), "dollars over shares is nothing");
    }

    #[test]
    fn spans_and_days_compare_and_add() {
        let day = Day::parse(b"2026-01-31").unwrap();
        assert_eq!(add(Val::Day(day), Val::Span(Span::months(1))), Ok(Val::Day(Day::parse(b"2026-02-28").unwrap())));
        assert_eq!(order(Val::Span(Span::months(13)), Val::Span(Span::months(12))), Ok(Ordering::Greater));
    }
}
