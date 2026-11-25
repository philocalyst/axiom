//! Reading a CSV export by its declared [`Format`].
//!
//! The header is read once and every column the format names is resolved to a position before the first row, so a
//! misspelt column is one error at the top ("no column is called `Amunt`; did you mean `Amount`?") and not a failure
//! on every row. After that a row is a handful of indexed cells. The first row that cannot be read stops the import:
//! evidence that is half read is worse than evidence not read, and the error names the row, the column and the cell.

use axiom_core::Qty;
use axiom_syntax::nearest;
use csv::StringRecord;

use crate::amount::amount;
use crate::format::{Amount, Column, Format};
use crate::{Observation, ReadError};

/// A column resolved against the header: where it is, and how to call it in an error.
struct Spot {
    index: usize,
    /// `"Amount"` (quoted) for a header name, `3` for a place.
    label: String,
}

enum Source {
    Signed { spot: Spot, flipped: bool },
    Directed { spot: Spot, direction: Spot, arrives: String },
    Split { debit: Spot, credit: Spot },
}

struct Plan {
    date: Spot,
    amount: Source,
    payee: Vec<Spot>,
    memo: Vec<Spot>,
    balance: Option<Spot>,
    id: Option<Spot>,
}

/// Every row of `text` as an observation, in file order, amounts exact at `scale` decimals.
pub fn read_csv(format: &Format, text: &str, scale: u8) -> Result<Vec<Observation>, ReadError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let body = skip_lines(text, format.skip);
    let mut reader = csv::ReaderBuilder::new().has_headers(false).flexible(true).delimiter(format.delimiter).from_reader(body.as_bytes());
    let mut plan = None;
    let mut out = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| {
            let row = e.position().map_or(0, |p| p.line() as u32 + format.skip);
            ReadError { row, column: String::new(), cell: String::new(), message: format!("row {row}: {e}") }
        })?;
        let row = record.position().map_or(0, |p| p.line() as u32) + format.skip;
        if plan.is_none() {
            plan = Some(Plan::of(format, format.header.then_some(&record), row)?);
            if format.header {
                continue;
            }
        }
        if record.iter().all(|cell| cell.trim().is_empty()) {
            continue;
        }
        out.push(observation(format, plan.as_ref().expect("planned above"), &record, row, scale)?);
    }
    Ok(out)
}

/// `text` without its first `n` lines.
fn skip_lines(text: &str, n: u32) -> &str {
    let mut rest = text;
    for _ in 0..n {
        rest = rest.split_once('\n').map_or("", |(_, after)| after);
    }
    rest
}

impl Plan {
    fn of(format: &Format, header: Option<&StringRecord>, row: u32) -> Result<Plan, ReadError> {
        let find = |column: &Column| spot(column, header, row);
        let all = |columns: &[Column]| columns.iter().map(find).collect::<Result<Vec<_>, _>>();
        let amount = match &format.amount {
            Amount::Signed { column, flipped } => Source::Signed { spot: find(column)?, flipped: *flipped },
            Amount::Directed { column, direction, arrives } => {
                Source::Directed { spot: find(column)?, direction: find(direction)?, arrives: arrives.clone() }
            }
            Amount::Split { debit, credit } => Source::Split { debit: find(debit)?, credit: find(credit)? },
        };
        Ok(Plan {
            date: find(&format.date)?,
            amount,
            payee: all(&format.payee)?,
            memo: all(&format.memo)?,
            balance: format.balance.as_ref().map(find).transpose()?,
            id: format.id.as_ref().map(find).transpose()?,
        })
    }
}

/// Where `column` is. A name is looked up in the header ignoring case and edge space; when it is not there the
/// error shows the header and the nearest name.
fn spot(column: &Column, header: Option<&StringRecord>, row: u32) -> Result<Spot, ReadError> {
    match column {
        Column::Index(n) => Ok(Spot { index: *n as usize - 1, label: n.to_string() }),
        Column::Name(name) => {
            let names: Vec<&str> = header.map(|h| h.iter().map(str::trim).collect()).unwrap_or_default();
            if let Some(index) = names.iter().position(|h| h.eq_ignore_ascii_case(name.trim())) {
                return Ok(Spot { index, label: format!("\"{name}\"") });
            }
            let lower: Vec<String> = names.iter().map(|n| n.to_lowercase()).collect();
            let near = nearest(&name.to_lowercase(), lower.iter().map(String::as_str)).first().and_then(|n| lower.iter().position(|l| l == n)).map(|i| names[i]);
            let mut message = format!("row {row}: no column is called \"{name}\"");
            if let Some(near) = near {
                message.push_str(&format!("; did you mean \"{near}\"?"));
            }
            message.push_str(&format!(" The header has: {}", names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ")));
            Err(ReadError { row, column: name.clone(), cell: String::new(), message })
        }
    }
}

/// The trimmed text of a cell; empty when the row is too short to have it.
fn cell<'r>(record: &'r StringRecord, spot: &Spot) -> &'r str {
    record.get(spot.index).map_or("", str::trim)
}

fn fail(row: u32, spot: &Spot, cell: &str, what: String) -> ReadError {
    ReadError { row, column: spot.label.trim_matches('"').to_owned(), cell: cell.to_owned(), message: format!("row {row}, column {}: {what}", spot.label) }
}

/// `cell` of a column that must have one.
fn required<'r>(record: &'r StringRecord, spot: &Spot, row: u32, expected: &str) -> Result<&'r str, ReadError> {
    let text = cell(record, spot);
    if !text.is_empty() {
        return Ok(text);
    }
    let what = match record.get(spot.index) {
        None => format!("this row has {} cells, so there is no cell here; expected {expected}", record.len()),
        Some(_) => format!("the cell is empty; expected {expected}"),
    };
    Err(fail(row, spot, "", what))
}

fn money(record: &StringRecord, spot: &Spot, row: u32, format: &Format, scale: u8) -> Result<Qty, ReadError> {
    let text = required(record, spot, row, "an amount")?;
    qty(text, spot, row, format, scale)
}

fn qty(text: &str, spot: &Spot, row: u32, format: &Format, scale: u8) -> Result<Qty, ReadError> {
    amount(text, format.decimal, scale).map_err(|p| fail(row, spot, text, format!("`{text}` {}", p.clause(format.decimal, scale))))
}

fn observation(format: &Format, plan: &Plan, record: &StringRecord, row: u32, scale: u8) -> Result<Observation, ReadError> {
    let expected = format!("a date like {} ({})", format.pattern.example(), format.pattern.spelling());
    let text = required(record, &plan.date, row, &expected)?;
    let day = format.pattern.read(text).ok_or_else(|| fail(row, &plan.date, text, not_a_date(format, text, &expected)))?;
    let amount = match &plan.amount {
        Source::Signed { spot, flipped } => {
            let q = money(record, spot, row, format, scale)?;
            if *flipped { -q } else { q }
        }
        Source::Directed { spot, direction, arrives } => {
            let q = money(record, spot, row, format, scale)?;
            let toward = cell(record, direction).eq_ignore_ascii_case(arrives);
            if toward { Qty(q.0.abs()) } else { -Qty(q.0.abs()) }
        }
        Source::Split { debit, credit } => {
            let side = |spot: &Spot| match cell(record, spot) {
                "" => Ok(Qty::ZERO),
                text => qty(text, spot, row, format, scale).map(|q| Qty(q.0.abs())),
            };
            let (out, arriving) = (side(debit)?, side(credit)?);
            if cell(record, debit).is_empty() && cell(record, credit).is_empty() {
                return Err(fail(row, credit, "", format!("both {} and {} are empty; expected an amount in one of them", debit.label, credit.label)));
            }
            arriving - out
        }
    };
    let balance = match &plan.balance {
        Some(spot) => match cell(record, spot) {
            "" => None,
            text => Some(qty(text, spot, row, format, scale)?),
        },
        None => None,
    };
    let id = plan.id.as_ref().map(|s| cell(record, s)).filter(|c| !c.is_empty()).map(str::to_owned);
    Ok(Observation { day, amount, payee: words(record, &plan.payee), memo: words(record, &plan.memo), id, balance, line: row })
}

fn not_a_date(format: &Format, text: &str, expected: &str) -> String {
    let mut what = format!("`{text}` is not a date; expected {expected}");
    let swapped = format.pattern.swapped();
    if swapped.read(text).is_some() {
        what.push_str(&format!(". It reads as a date with the day and month the other way round: if so, the pattern is \"{}\"", swapped.spelling()));
    } else if format.pattern.fields(text).is_some() {
        what.push_str(". There is no such day in the calendar");
    }
    what
}

/// The non-empty cells joined by a space, with runs of whitespace collapsed (banks pad with spaces).
fn words(record: &StringRecord, spots: &[Spot]) -> String {
    let parts: Vec<&str> = spots.iter().flat_map(|s| cell(record, s).split_whitespace()).collect();
    parts.join(" ")
}
