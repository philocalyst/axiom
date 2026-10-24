//! Typed, linkable results. Cells are flat, with a range per row, so a report
//! does not allocate one vector for each row. All money crosses hosts as text.
use crate::{
    ledger::Run,
    model::*,
    scalar::{Day, Money, Quantity},
    session::Snapshot,
};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, ops::Range};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Balance,
    Register,
    Flow,
    Available,
    Budget,
    Tax,
    Lots,
    Gains,
    Claims,
    Agenda,
    Contracts,
    Why,
    Diagnostics,
    Timeline,
    Streams,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Query {
    pub view: View,
    pub target: Option<String>,
    pub from: Option<Day>,
    pub until: Option<Day>,
    pub at: Option<Day>,
    pub pixels: Option<u32>,
    pub value: bool,
    pub owner: Option<String>,
    pub recognition: crate::recognition::Recognition,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum Cell {
    Text(String),
    Amount { value: Money, unit: String },
    Date(String),
    Number(i64),
    Empty,
}
impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        Self::Text(s.into())
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub cells: Range<u32>,
    pub anchor: Option<Anchor>,
    pub location: Option<Location>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Table {
    pub revision: String,
    pub title: String,
    pub columns: Vec<String>,
    pub cells: Vec<Cell>,
    pub rows: Vec<Row>,
    pub diagnostics: Vec<Diagnostic>,
}
impl Table {
    fn new(snapshot: &Snapshot, title: &str, columns: &[&str]) -> Self {
        Self {
            revision: snapshot.revision.clone(),
            title: title.into(),
            columns: columns.iter().map(|s| s.to_string()).collect(),
            cells: Vec::new(),
            rows: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
    fn push<const N: usize>(
        &mut self,
        cells: [Cell; N],
        anchor: Option<Anchor>,
        location: Option<Location>,
    ) {
        let start = self.cells.len() as u32;
        self.cells.extend(cells);
        self.rows.push(Row {
            cells: start..self.cells.len() as u32,
            anchor,
            location,
        });
    }
    pub fn row(&self, index: usize) -> Option<&[Cell]> {
        let row = self.rows.get(index)?;
        Some(&self.cells[row.cells.start as usize..row.cells.end as usize])
    }
}
fn amount(book: &Book, q: Quantity) -> Cell {
    Cell::Amount {
        value: q.value,
        unit: book.text(q.unit).into(),
    }
}
fn date(day: Day) -> Cell {
    Cell::Date(day.to_string())
}
fn text(book: &Book, sym: Sym) -> Cell {
    book.text(sym).into()
}
pub fn query(snapshot: &Snapshot, q: &Query) -> Table {
    let book = &snapshot.book;
    let computed;
    let at = q.at.unwrap_or(snapshot.at);
    let run = if at == snapshot.at {
        snapshot.run()
    } else {
        computed = crate::evaluate(book, at);
        &computed
    };
    let owner = if let Some(name) = &q.owner {
        let Some(owner) = book
            .names
            .get_in(Namespace::Value, name)
            .filter(|s| book.owners.contains(s))
        else {
            return failure(
                snapshot,
                Code::UnknownName,
                Location::default(),
                "query owner is not a declared owner",
            );
        };
        if !matches!(
            q.view,
            View::Balance
                | View::Register
                | View::Flow
                | View::Available
                | View::Lots
                | View::Gains
                | View::Timeline
                | View::Tax
                | View::Why
        ) {
            return failure(
                snapshot,
                Code::Unsupported,
                Location::default(),
                "owner filtering is not implemented for this view",
            );
        }
        Some(owner)
    } else {
        None
    };
    let belongs = |account| {
        book.owned(account) && owner.is_none_or(|owner| book.contains(owner, account, at))
    };
    let target = q.target.as_deref().and_then(|t| book.names.get(t));
    let range = (q.from.unwrap_or(Day::MIN), q.until.unwrap_or(at));
    let matches = |name: Sym| {
        q.target
            .as_deref()
            .is_none_or(|t| glob(t, book.text(name)) || Some(name) == target)
    };
    match q.view {
        View::Balance => {
            let mut table = Table::new(snapshot, "Balances", &["Account", "Balance"]);
            for p in &run.positions {
                if !matches(p.key.account) || !belongs(p.key.account) {
                    continue;
                }
                let value = run.balance(p.key.account, p.key.unit, at);
                let quantity = Quantity::new(value, p.key.unit);
                let quantity = if q.value {
                    match run.convert(quantity, book.base, at) {
                        Some(n) => Quantity::new(n, book.base),
                        None => {
                            table.diagnostics.push(Diagnostic::error(
                                Code::MissingPrice,
                                Location::default(),
                                format!("no price for {}", book.text(p.key.unit)),
                            ));
                            quantity
                        }
                    }
                } else {
                    quantity
                };
                table.push(
                    [text(book, p.key.account), amount(book, quantity)],
                    book.definitions.get(&p.key.account).map(|d| d.anchor),
                    book.definitions.get(&p.key.account).map(|d| d.location),
                );
            }
            table
        }
        View::Register => {
            let mut table = Table::new(
                snapshot,
                "Register",
                &["Date", "From", "To", "Amount", "Purpose", "Gain"],
            );
            for p in &run.postings {
                if p.day < range.0
                    || p.day > range.1
                    || !(matches(p.from) || matches(p.to))
                    || !(belongs(p.from) || belongs(p.to))
                {
                    continue;
                }
                table.push(
                    [
                        date(p.day),
                        text(book, p.from),
                        text(book, p.to),
                        amount(book, p.quantity),
                        text(book, p.purpose),
                        amount(book, Quantity::new(p.gain, book.base)),
                    ],
                    Some(p.anchor),
                    Some(p.location),
                );
            }
            table
        }
        View::Flow => {
            let mut table = Table::new(snapshot, "Flow", &["Purpose", "Amount"]);
            let mut totals = BTreeMap::<Sym, Money>::new();
            for p in &run.postings {
                if !matches(p.purpose) || belongs(p.from) == belongs(p.to) {
                    continue;
                }
                let value = p.measure().recognize(
                    range.0,
                    range.1,
                    q.recognition,
                    book.precision(book.base),
                    |quantity, day| run.convert(quantity, book.base, day),
                );
                match value {
                    Ok(value) => {
                        let signed = if belongs(p.from) { -value } else { value };
                        let current = totals.entry(p.purpose).or_default();
                        if let Some(sum) = current.checked_add(signed) {
                            *current = sum;
                        } else {
                            table
                                .diagnostics
                                .push(report_error(Code::Overflow, p.location));
                            return table;
                        }
                    }
                    Err(code) => table.diagnostics.push(report_error(code, p.location)),
                }
            }
            for (purpose, value) in totals {
                table.push(
                    [
                        text(book, purpose),
                        amount(book, Quantity::new(value, book.base)),
                    ],
                    None,
                    None,
                );
            }
            table
        }
        View::Available => {
            let mut table = Table::new(
                snapshot,
                "Available to spend",
                &["Account", "Balance", "Restricted", "Pending", "Available"],
            );
            for p in &run.positions {
                if !matches(p.key.account)
                    || !belongs(p.key.account)
                    || p.key.unit != book.base
                    || book.is_a(p.key.account, "debt")
                {
                    continue;
                }
                let tied = run
                    .parcels
                    .live()
                    .filter(|&i| {
                        run.parcels.tie[i] != Sym(0)
                            && run.positions[run.parcels.position[i] as usize].key == p.key
                    })
                    .try_fold(Money::ZERO, |sum, i| {
                        sum.checked_add(run.parcels.quantity[i])
                    });
                let pending = run
                    .pending
                    .iter()
                    .filter(|pending| {
                        pending.event.from == p.key.account
                            && !pending.voided
                            && pending.event.quantity.is_some_and(|q| q.unit == p.key.unit)
                    })
                    .try_fold(Money::ZERO, |sum, p| sum.checked_add(p.remaining));
                let available = tied
                    .zip(pending)
                    .and_then(|(tied, pending)| p.balance.checked_sub(tied)?.checked_sub(pending));
                if available.is_none() {
                    table
                        .diagnostics
                        .push(report_error(Code::Overflow, Location::default()));
                }
                let a = |value| amount(book, Quantity::new(value, p.key.unit));
                table.push(
                    [
                        text(book, p.key.account),
                        a(p.balance),
                        tied.map_or(Cell::Empty, a),
                        pending.map_or(Cell::Empty, a),
                        available.map_or(Cell::Empty, a),
                    ],
                    None,
                    None,
                );
            }
            table
        }
        View::Lots => {
            let mut table = Table::new(
                snapshot,
                "Parcels",
                &["Account", "Quantity", "Basis", "Acquired", "Held for"],
            );
            for i in run.parcels.live() {
                let p = &run.positions[run.parcels.position[i] as usize];
                if !matches(p.key.account) || !belongs(p.key.account) {
                    continue;
                }
                table.push(
                    [
                        text(book, p.key.account),
                        amount(book, Quantity::new(run.parcels.quantity[i], p.key.unit)),
                        amount(book, Quantity::new(run.parcels.basis[i], book.base)),
                        date(run.parcels.acquired[i]),
                        text(book, run.parcels.tie[i]),
                    ],
                    Some(run.parcels.origin[i]),
                    None,
                );
            }
            table
        }
        View::Gains => {
            let mut table = Table::new(
                snapshot,
                "Realized gains",
                &[
                    "Date", "Account", "Quantity", "Acquired", "Basis", "Proceeds", "Gain",
                ],
            );
            for slice in &run.realizations {
                if slice.day < range.0
                    || slice.day > range.1
                    || !matches(slice.from)
                    || owner.is_some_and(|owner| !book.contains(owner, slice.from, slice.day))
                {
                    continue;
                }
                let base = |value| amount(book, Quantity::new(value, book.base));
                table.push(
                    [
                        date(slice.day),
                        text(book, slice.from),
                        amount(book, slice.quantity),
                        date(slice.acquired),
                        base(slice.basis),
                        base(slice.proceeds),
                        base(slice.gain),
                    ],
                    Some(slice.anchor),
                    Some(slice.location),
                );
            }
            table
        }
        View::Claims => {
            let mut table = Table::new(
                snapshot,
                "Claims",
                &["Debtor", "Creditor", "Due", "Original", "Remaining"],
            );
            for c in &run.claims {
                if c.remaining.is_zero() || !(matches(c.debtor) || matches(c.creditor)) {
                    continue;
                }
                table.push(
                    [
                        text(book, c.debtor),
                        text(book, c.creditor),
                        date(c.due),
                        amount(book, c.amount),
                        amount(book, Quantity::new(c.remaining, c.amount.unit)),
                    ],
                    Some(c.anchor),
                    Some(c.location),
                );
            }
            table
        }
        View::Budget => budget(snapshot, run, at, q.recognition),
        View::Tax => {
            let mut table = Table::new(
                snapshot,
                "Tax tallies and obligations",
                &["Year", "Owner", "System", "Line", "Amount"],
            );
            for (&key, &value) in &run.tallies {
                if key.year < range.0.year()
                    || key.year > range.1.year()
                    || owner.is_some_and(|owner| owner != key.owner)
                {
                    continue;
                }
                table.push(
                    [
                        Cell::Number(key.year as i64),
                        text(book, key.owner),
                        if key.scope == Sym(0) {
                            "project".into()
                        } else {
                            book.text(key.scope).trim_start_matches("@system/").into()
                        },
                        text(book, key.line),
                        amount(book, Quantity::new(value, book.base)),
                    ],
                    None,
                    None,
                );
            }
            for e in &run.effects {
                if e.kind == crate::ledger::EffectKind::Count
                    || e.year < range.0.year()
                    || e.year > range.1.year()
                    || owner.is_some_and(|owner| owner != e.owner)
                {
                    continue;
                }
                table.push(
                    [
                        Cell::Number(e.year as i64),
                        text(book, e.owner),
                        if e.scope == Sym(0) {
                            "project".into()
                        } else {
                            book.text(e.scope).trim_start_matches("@system/").into()
                        },
                        text(book, e.purpose),
                        amount(book, e.quantity),
                    ],
                    Some(e.anchor),
                    Some(e.location),
                );
            }
            table
        }
        View::Contracts => {
            let mut table = Table::new(
                snapshot,
                "Commitments",
                &["Name", "Party", "Amount", "Starts", "Ends"],
            );
            for p in &book.promises {
                if !matches(p.name) {
                    continue;
                }
                table.push(
                    [
                        text(book, p.name),
                        text(book, p.party),
                        amount(book, p.amount),
                        date(p.start),
                        date(p.end),
                    ],
                    Some(p.anchor),
                    Some(p.location),
                );
            }
            table
        }
        View::Agenda => {
            let mut table = Table::new(snapshot, "Agenda", &["Date", "Subject", "Amount", "State"]);
            for p in &book.promises {
                for day in book.scheduled_days(
                    p,
                    range.0.max(at),
                    range.1.max(at.add_months(1).unwrap_or(at)),
                ) {
                    let scheduled = match book.promise_amount(p, day) {
                        Ok(quantity) => amount(book, quantity),
                        Err(code) => {
                            table.diagnostics.push(report_error(code, p.location));
                            Cell::Empty
                        }
                    };
                    table.push(
                        [date(day), text(book, p.name), scheduled, "expected".into()],
                        Some(p.anchor),
                        Some(p.location),
                    );
                }
            }
            for c in &run.claims {
                if c.remaining > Money::ZERO {
                    table.push(
                        [
                            date(c.due),
                            text(book, c.debtor),
                            amount(book, Quantity::new(c.remaining, c.amount.unit)),
                            if c.due < at {
                                "overdue".into()
                            } else {
                                "owed".into()
                            },
                        ],
                        Some(c.anchor),
                        Some(c.location),
                    );
                }
            }
            table
        }
        View::Why => {
            let mut table = Table::new(
                snapshot,
                "Explanation",
                &["Date", "Fact", "Amount", "Cause"],
            );
            for off in &run.written_off {
                let claim = run.claims.iter().find(|claim| claim.anchor == off.claim);
                if let Some(claim) = claim
                    && (owner.is_some_and(|owner| {
                        !book.contains(owner, claim.creditor, off.day)
                            && !book.contains(owner, claim.debtor, off.day)
                    }) || !(matches(claim.creditor)
                        || matches(claim.debtor)
                        || claim.codes.iter().any(|&code| matches(code))))
                {
                    continue;
                }
                let description = if off.description == Sym(0) {
                    "claim forgiven".to_string()
                } else {
                    format!("claim forgiven: {}", book.text(off.description))
                };
                table.push(
                    [
                        date(off.day),
                        description.into(),
                        amount(book, off.quantity),
                        off.claim.to_string().into(),
                    ],
                    Some(off.anchor),
                    Some(off.location),
                );
            }
            for adjustment in &run.adjustments {
                let rule = book.rules.iter().find(|rule| rule.anchor == adjustment.law);
                if owner.is_some_and(|owner| owner != adjustment.owner)
                    || !(matches(adjustment.owner)
                        || rule.is_some_and(|rule| matches(rule.name))
                        || run
                            .realizations
                            .iter()
                            .any(|slice| slice.origin == adjustment.from && matches(slice.from)))
                {
                    continue;
                }
                table.push(
                    [
                        date(adjustment.day),
                        "loss carried into replacement basis".into(),
                        amount(book, adjustment.amount),
                        adjustment.cause.to_string().into(),
                    ],
                    Some(adjustment.to),
                    Some(adjustment.location),
                );
            }
            for statement in &run.statements {
                if owner
                    .is_some_and(|owner| !book.contains(owner, statement.account, statement.day))
                    || !(matches(statement.account)
                        || q.target
                            .as_deref()
                            .is_some_and(|target| statement.anchor.to_string() == target))
                {
                    continue;
                }
                let state = match statement.disposition {
                    crate::ledger::Disposition::Matched => "matches",
                    crate::ledger::Disposition::Refused => "unaccepted gap",
                    crate::ledger::Disposition::Unchecked => "unresolved earlier amount",
                    crate::ledger::Disposition::Adjusted { .. } => "gap booked",
                };
                table.push(
                    [
                        date(statement.day),
                        format!("{} statement: {state}", book.text(statement.account)).into(),
                        amount(book, statement.expected),
                        format!(
                            "ledger {}; difference {} {}",
                            statement.actual,
                            statement.difference,
                            book.text(statement.expected.unit)
                        )
                        .into(),
                    ],
                    Some(statement.anchor),
                    Some(statement.location),
                );
            }
            for effect in &run.effects {
                if owner.is_some_and(|owner| owner != effect.owner) {
                    continue;
                }
                if matches(effect.purpose)
                    || matches(effect.rule)
                    || matches(effect.owner)
                    || q.target.as_deref().is_some_and(|target| {
                        effect.anchor.to_string() == target
                            || effect
                                .cause
                                .is_some_and(|cause| cause.to_string() == target)
                    })
                {
                    table.push(
                        [
                            date(effect.day),
                            format!(
                                "{}: {:?} {} for {}",
                                book.text(effect.rule),
                                effect.kind,
                                book.text(effect.purpose),
                                book.text(effect.owner)
                            )
                            .into(),
                            amount(book, effect.quantity),
                            effect
                                .cause
                                .map_or(Cell::Empty, |cause| cause.to_string().into()),
                        ],
                        Some(effect.anchor),
                        Some(effect.location),
                    );
                }
            }
            for p in &run.postings {
                if owner.is_some_and(|owner| {
                    !book.contains(owner, p.from, p.day) && !book.contains(owner, p.to, p.day)
                }) {
                    continue;
                }
                if matches(p.from)
                    || matches(p.to)
                    || matches(p.purpose)
                    || q.target
                        .as_deref()
                        .is_some_and(|t| p.anchor.to_string() == t)
                {
                    table.push(
                        [
                            date(p.day),
                            format!("{} → {}", book.text(p.from), book.text(p.to)).into(),
                            amount(book, p.quantity),
                            p.cause.map_or(Cell::Empty, |a| a.to_string().into()),
                        ],
                        Some(p.anchor),
                        Some(p.location),
                    );
                }
            }
            for e in &book.events {
                if e.codes.iter().any(|s| Some(*s) == target) {
                    table.push(
                        [
                            date(e.day),
                            "authored event".into(),
                            e.quantity.map_or(Cell::Empty, |q| amount(book, q)),
                            "exact source".into(),
                        ],
                        Some(e.anchor),
                        Some(e.location),
                    );
                }
            }
            table
        }
        View::Diagnostics => {
            let mut table = Table::new(snapshot, "Diagnostics", &["Severity", "Code", "Message"]);
            for d in &run.diagnostics {
                table.push(
                    [
                        format!("{:?}", d.severity).into(),
                        format!("{:?}", d.code).into(),
                        d.message.clone().into(),
                    ],
                    None,
                    Some(d.location),
                );
            }
            table
        }
        View::Timeline => timeline(snapshot, run, q, owner),
        View::Streams => {
            let mut table = Table::new(
                snapshot,
                "Recurring streams",
                &["From", "To", "Cadence days", "Typical amount"],
            );
            for s in crate::forecast::streams(book, run) {
                table.push(
                    [
                        text(book, s.from),
                        text(book, s.to),
                        Cell::Number(s.interval as i64),
                        amount(book, Quantity::new(s.median, s.unit)),
                    ],
                    Some(s.anchor),
                    None,
                );
            }
            table
        }
    }
}
fn budget(
    snapshot: &Snapshot,
    run: &Run,
    at: Day,
    recognition: crate::recognition::Recognition,
) -> Table {
    let book = &snapshot.book;
    let mut table = Table::new(
        snapshot,
        "Budgets",
        &["Purpose", "Limit", "Spent", "Remaining"],
    );
    for b in &book.budgets {
        let start = if b.carries {
            book.events.first().map_or(at, |e| e.day)
        } else if b.yearly {
            at.year_start()
        } else {
            at.month_start()
        };
        let mut spent = Some(Money::ZERO);
        for p in &run.postings {
            if p.purpose != b.purpose && !book.is_a(p.purpose, book.text(b.purpose)) {
                continue;
            }
            match p.measure().recognize(
                start,
                at,
                recognition,
                book.precision(b.limit.unit),
                |quantity, day| run.convert(quantity, b.limit.unit, day),
            ) {
                Ok(value) => {
                    let signed = if book.owned(p.to) && !book.owned(p.from) {
                        -value
                    } else {
                        value
                    };
                    spent = spent.and_then(|sum| sum.checked_add(signed));
                }
                Err(code) => {
                    table.diagnostics.push(report_error(code, p.location));
                    spent = None;
                }
            }
        }
        let periods = if !b.carries {
            1
        } else if b.yearly {
            at.year() - start.year() + 1
        } else {
            (at.year() - start.year()) * 12 + at.month() as i32 - start.month() as i32 + 1
        };
        let limit = b.limit.value.checked_mul(Money::from(periods));
        let remaining = limit
            .zip(spent)
            .and_then(|(limit, spent)| limit.checked_sub(spent));
        if remaining.is_none() && table.diagnostics.is_empty() {
            table
                .diagnostics
                .push(report_error(Code::Overflow, b.location));
        }
        let a = |value| amount(book, Quantity::new(value, b.limit.unit));
        table.push(
            [
                text(book, b.purpose),
                limit.map_or(Cell::Empty, a),
                spent.map_or(Cell::Empty, a),
                remaining.map_or(Cell::Empty, a),
            ],
            None,
            Some(b.location),
        );
        if let Some((spent, limit)) = spent.zip(limit).filter(|(spent, limit)| spent > limit) {
            table.diagnostics.push(
                Diagnostic::error(
                    Code::OverBudget,
                    b.location,
                    format!(
                        "{} exceeds its budget by {}",
                        book.text(b.purpose),
                        spent.checked_sub(limit).unwrap_or(Money::ZERO)
                    ),
                )
                .warning(),
            );
        }
    }
    table
}
fn failure(snapshot: &Snapshot, code: Code, location: Location, message: &str) -> Table {
    let mut table = Table::new(snapshot, "Query error", &[]);
    table
        .diagnostics
        .push(Diagnostic::error(code, location, message));
    table
}
fn report_error(code: Code, location: Location) -> Diagnostic {
    let message = match code {
        Code::MissingPrice => "report needs a price in its reporting currency",
        Code::InvalidDate => "covered period must end on or after its first day",
        _ => "report arithmetic exceeds decimal capacity",
    };
    Diagnostic::error(code, location, message)
}
fn timeline(snapshot: &Snapshot, run: &Run, q: &Query, owner: Option<Sym>) -> Table {
    let book = &snapshot.book;
    let mut table = Table::new(snapshot, "Timeline", &["From", "Until", "Net worth"]);
    let from = q
        .from
        .unwrap_or_else(|| book.events.first().map_or(snapshot.at, |e| e.day));
    let until = q.until.unwrap_or(snapshot.at);
    if until < from {
        return table;
    }
    let count = (q.pixels.unwrap_or(1000) / 100).clamp(1, 100) as i64;
    let width = (until.0 as i64 - from.0 as i64 + 1) / count;
    let step = match width {
        ..=1 => 1,
        2..=7 => 7,
        8..=31 => 31,
        32..=93 => 93,
        _ => 366,
    };
    let mut day = from;
    while day <= until {
        let end = day.add_days(step - 1).unwrap_or(until).min(until);
        let total = run
            .positions
            .iter()
            .filter(|p| owner.is_none_or(|owner| book.contains(owner, p.key.account, end)))
            .try_fold(Money::ZERO, |sum, p| {
                let value = run
                    .convert(
                        Quantity::new(run.balance(p.key.account, p.key.unit, end), p.key.unit),
                        book.base,
                        end,
                    )
                    .ok_or(Code::MissingPrice)?;
                sum.checked_add(value).ok_or(Code::Overflow)
            });
        let cell = match total {
            Ok(value) => amount(book, Quantity::new(value, book.base)),
            Err(code) => {
                table
                    .diagnostics
                    .push(report_error(code, Location::default()));
                Cell::Empty
            }
        };
        table.push([date(day), date(end), cell], None, None);
        let Some(next) = end.add_days(1) else {
            break;
        };
        day = next;
    }
    table
}
/// Linear wildcard matcher with one remembered star; no regex compilation or
/// allocation on the query's per-row path.
pub fn glob(pattern: &str, text: &str) -> bool {
    let (p, t) = (pattern.as_bytes(), text.as_bytes());
    let (mut i, mut j, mut star, mut retry) = (0, 0, None, 0);
    while j < t.len() {
        if i < p.len() && (p[i] == b'?' || p[i] == t[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == b'*' {
            star = Some(i);
            i += 1;
            retry = j;
        } else if let Some(s) = star {
            retry += 1;
            j = retry;
            i = s + 1;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == b'*' {
        i += 1;
    }
    i == p.len()
}
