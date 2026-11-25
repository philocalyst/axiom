//! Params: the figures of the law, dated, in the system that published them.
//!
//! `param standard-deduction` followed by rows `2026 single 16_100 USD` is a table of figures that change by year and
//! by status. A row is one optional leading year (or date), key names, and a value: an amount, a number, or a
//! schedule of brackets. Every row of a param has the same shape, which the checker holds it to.
//!
//! A lookup `p[year, status]` takes the latest row on or before the day with exactly those keys. A year with no row of
//! its own therefore uses the last published one, which is what the tax tables in `us.ax` say; a lookup before the
//! first row is a [`Fault`](crate::value::Fault), reported once with what the param does have.

use axiom_core::{Day, Qty, Ratio};
use axiom_engine::Unit;
use axiom_model::Book;
use axiom_syntax::{Code, Diagnostic, Span, nearest};

use crate::ir::{Laws, Origin, Sym};
use crate::scan::{RawParam, RawValue};
use crate::value::Miss;

/// One bracket of a schedule: the marginal rate above a threshold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Bracket {
    pub from: Qty,
    pub rate: Ratio,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Value {
    Money(Qty, Unit),
    /// What one unit of something is worth, in a unit of money: `0.70 USD per MI`. Exact, like a price.
    Rate(Ratio, Unit, Unit),
    Num(Ratio),
    Schedule(Vec<Bracket>, Unit),
}

#[derive(Clone, Debug)]
pub(crate) struct Row {
    /// The day it takes effect: none for a row with no year.
    pub from: Option<Day>,
    pub keys: Vec<Sym>,
    pub value: Value,
    pub at: Span,
}

#[derive(Clone, Debug)]
pub struct Param {
    pub name: String,
    pub system: Origin,
    pub file: u32,
    pub at: Span,
    /// Whether its rows begin with a year.
    pub years: bool,
    /// How many key names follow the year.
    pub keys: usize,
    pub(crate) rows: Vec<Row>,
}

pub(crate) struct Found {
    pub row: u32,
    /// The row used begins in an earlier year than the one asked.
    pub stale: Option<i32>,
}

impl Param {
    /// The row for `keys` on `day`: the latest row on or before it.
    pub(crate) fn find(&self, keys: &[Sym], day: Day) -> Result<Found, Miss> {
        let mut best: Option<(Day, u32)> = None;
        let mut earliest: Option<Day> = None;
        for (i, row) in self.rows.iter().enumerate() {
            if row.keys != keys {
                continue;
            }
            let from = row.from.unwrap_or(Day::MIN);
            earliest = Some(earliest.map_or(from, |e| e.min(from)));
            if from <= day && best.is_none_or(|(b, _)| from >= b) {
                best = Some((from, i as u32));
            }
        }
        match (best, earliest) {
            (Some((from, row)), _) => {
                let stale = (self.years && from != Day::MIN && from.year() < day.year()).then(|| from.year());
                Ok(Found { row, stale })
            }
            (None, Some(e)) => Err(Miss::Early(e.year())),
            (None, None) => Err(Miss::Keys),
        }
    }

    pub(crate) fn row(&self, row: u32) -> &Row {
        &self.rows[row as usize]
    }

    /// The key sets that have rows, for a message about a miss.
    pub(crate) fn key_sets(&self) -> Vec<Vec<Sym>> {
        let mut sets: Vec<Vec<Sym>> = Vec::new();
        for row in &self.rows {
            if !sets.contains(&row.keys) {
                sets.push(row.keys.clone());
            }
        }
        sets
    }
}

/// Each slice between thresholds at its rate, each rounded half to even to the quantum: 0 for an amount of nothing or
/// less. Rounding each slice, not the sum, is what a return does line by line.
pub(crate) fn progressive(brackets: &[Bracket], x: Qty) -> Option<Qty> {
    if x.0 <= 0 {
        return Some(Qty::ZERO);
    }
    let mut tax = Qty::ZERO;
    for (i, b) in brackets.iter().enumerate() {
        if x <= b.from {
            break;
        }
        let top = brackets.get(i + 1).map_or(x, |next| next.from.min(x));
        tax = tax.checked_add((top - b.from).times(b.rate)?)?;
    }
    Some(tax)
}

/// The params of every file, checked: one shape per param, no row twice, values the unit can hold.
pub(crate) fn build(book: &Book, laws: &mut Laws, raw: Vec<RawParam>, diagnostics: &mut Vec<Diagnostic>) {
    for r in raw {
        let mut param = Param { name: r.name.clone(), system: r.system, file: r.file, at: r.name_span, years: false, keys: 0, rows: Vec::new() };
        let mut first: Option<&crate::scan::RawRow> = None;
        for row in &r.rows {
            match first {
                None => {
                    (param.years, param.keys) = (row.from.is_some(), row.keys.len());
                    first = Some(row);
                }
                Some(f) if f.from.is_some() != row.from.is_some() || f.keys.len() != row.keys.len() => {
                    diagnostics.push(
                        Diagnostic::error(Code::ParamShape, format!("a row of `{}` has a different shape from the first", r.name))
                            .at(r.file, row.span, format!("{} here", shape(row.from.is_some(), row.keys.len())))
                            .with(r.file, f.span, format!("{} here", shape(f.from.is_some(), f.keys.len())))
                            .help("every row of a param is `[YEAR] KEY... VALUE` with the same keys"),
                    );
                    continue;
                }
                Some(_) => {}
            }
            let Some(value) = value(book, &r, row, diagnostics) else { continue };
            let keys: Vec<Sym> = row.keys.iter().map(|k| laws.intern(k)).collect();
            if let Some(earlier) = param.rows.iter().find(|e| e.from == row.from && e.keys == keys) {
                diagnostics.push(
                    Diagnostic::error(Code::DuplicateRow, format!("`{}` has two rows for {}", r.name, describe(row.from, &row.keys)))
                        .at(r.file, row.span, "this row repeats one above")
                        .with(r.file, earlier.at, "the first")
                        .help("keep one row, or give them different years"),
                );
                continue;
            }
            param.rows.push(Row { from: row.from, keys, value, at: row.span });
        }
        if let Some(clash) = laws.params.iter().find(|p| p.name == param.name && p.system == param.system) {
            diagnostics.push(
                Diagnostic::error(Code::Duplicate, format!("`{}` is declared twice in {}", param.name, laws.system_name(param.system)))
                    .at(param.file, param.at, "declared again here")
                    .with(clash.file, clash.at, "first declared here"),
            );
            continue;
        }
        laws.params.push(param);
    }
}

fn shape(years: bool, keys: usize) -> String {
    format!("{}{} key{}", if years { "a year and " } else { "no year, " }, keys, if keys == 1 { "" } else { "s" })
}

fn describe(from: Option<Day>, keys: &[String]) -> String {
    let mut parts: Vec<String> = from.map(|d| d.year().to_string()).into_iter().collect();
    parts.extend(keys.iter().cloned());
    parts.join(" ")
}

fn unit_of(book: &Book, r: &RawParam, name: &str, row: &crate::scan::RawRow, diagnostics: &mut Vec<Diagnostic>) -> Option<(Unit, u8)> {
    match book.unit(name) {
        Some(u) => Some((u, book.units[u.0 as usize].scale)),
        None => {
            let mut d = Diagnostic::error(Code::UnknownName, format!("no commodity is called `{name}`")).at(r.file, row.span, "in this row");
            for near in nearest(name, book.units.iter().map(|u| u.name.as_str())) {
                d = d.help(format!("did you mean `{near}`?"));
            }
            diagnostics.push(d);
            None
        }
    }
}

fn value(book: &Book, r: &RawParam, row: &crate::scan::RawRow, diagnostics: &mut Vec<Diagnostic>) -> Option<Value> {
    let bad = |what: String, diagnostics: &mut Vec<Diagnostic>| {
        diagnostics.push(Diagnostic::error(Code::ParamValue, what).at(r.file, row.span, "in this row"));
        None
    };
    match &row.value {
        RawValue::Number(n) => match Ratio::parse(n) {
            Some(x) => Some(Value::Num(x)),
            None => bad(format!("`{n}` is not a number"), diagnostics),
        },
        RawValue::Money(n, u) => {
            let (unit, scale) = unit_of(book, r, u, row, diagnostics)?;
            match Qty::parse(n, scale) {
                Ok(q) => Some(Value::Money(q, unit)),
                Err(e) => bad(format!("`{n} {u}` {e}"), diagnostics),
            }
        }
        RawValue::Rate(n, money, per) => {
            let (money, _) = unit_of(book, r, money, row, diagnostics)?;
            let (per, _) = unit_of(book, r, per, row, diagnostics)?;
            match Ratio::parse(n) {
                Some(rate) => Some(Value::Rate(rate, money, per)),
                None => bad(format!("`{n}` is not a number"), diagnostics),
            }
        }
        RawValue::Schedule(items) => {
            let mut brackets = Vec::new();
            let mut unit = None;
            for (n, u, rate) in items {
                let (found, scale) = unit_of(book, r, u, row, diagnostics)?;
                if unit.is_some_and(|x| x != found) {
                    return bad("the brackets of a schedule are in one unit".into(), diagnostics);
                }
                unit = Some(found);
                let (Ok(from), Some(rate)) = (Qty::parse(n, scale), Ratio::parse(rate)) else {
                    return bad(format!("`{n} {u} {rate}` is not a threshold and a rate"), diagnostics);
                };
                if brackets.last().is_some_and(|b: &Bracket| b.from >= from) {
                    return bad("the thresholds of a schedule rise".into(), diagnostics);
                }
                brackets.push(Bracket { from, rate });
            }
            unit.map(|u| Value::Schedule(brackets, u))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i64) -> Qty {
        Qty(n * 100)
    }

    #[test]
    fn each_slice_is_rounded_on_its_own() {
        // 10% to 11,600; 12% to 47,150; 22% above (the 2024 single brackets).
        let brackets = [
            Bracket { from: q(0), rate: Ratio::parse("10%").unwrap() },
            Bracket { from: q(11_600), rate: Ratio::parse("12%").unwrap() },
            Bracket { from: q(47_150), rate: Ratio::parse("22%").unwrap() },
        ];
        assert_eq!(progressive(&brackets, q(0)), Some(q(0)));
        assert_eq!(progressive(&brackets, Qty(-5)), Some(q(0)));
        assert_eq!(progressive(&brackets, q(10_000)), Some(q(1_000)));
        // 1,160 + 12% of 35,550 = 4,266 + 22% of 2,850 = 627
        assert_eq!(progressive(&brackets, q(50_000)), Some(q(1_160 + 4_266 + 627)));
        // 447.92 on 4,479.21: the quantum is the cent.
        assert_eq!(progressive(&brackets, Qty(447_921)), Some(Qty(44_792)));
    }

    #[test]
    fn a_lookup_takes_the_latest_row_on_or_before_the_day() {
        let k = |n: u32| Sym(n);
        let row = |year: i32, keys: &[u32], n: i64| Row {
            from: Day::from_ymd(year, 1, 1),
            keys: keys.iter().copied().map(k).collect(),
            value: Value::Num(Ratio { num: n, den: 1 }),
            at: Span::default(),
        };
        let p = Param { name: "x".into(), system: Origin::Project, file: 0, at: Span::default(), years: true, keys: 1, rows: vec![row(2024, &[1], 10), row(2026, &[1], 12), row(2025, &[2], 99)] };
        let day = |y| Day::from_ymd(y, 1, 1).unwrap();
        assert_eq!(p.find(&[k(1)], day(2025)).map(|f| (f.row, f.stale)), Ok((0, Some(2024))));
        assert_eq!(p.find(&[k(1)], day(2027)).map(|f| (f.row, f.stale)), Ok((1, Some(2026))));
        assert_eq!(p.find(&[k(1)], day(2026)).map(|f| (f.row, f.stale)), Ok((1, None)));
        assert_eq!(p.find(&[k(1)], day(2023)).err(), Some(Miss::Early(2024)));
        assert_eq!(p.find(&[k(3)], day(2026)).err(), Some(Miss::Keys));
    }
}
