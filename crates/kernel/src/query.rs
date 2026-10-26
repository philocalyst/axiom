//! Typed, linkable results. Cells are flat, with a range per row, so a report
//! does not allocate one vector for each row. All money crosses hosts as text.
mod available;
mod budgets;
mod claim_rows;
mod limits;

use crate::{
    ledger::{HoldingKind, Run},
    model::*,
    scalar::{Day, Money, Quantity},
    session::Snapshot,
};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::BTreeMap, ops::Range};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    #[default]
    Balance,
    Register,
    Flow,
    Available,
    Budget,
    Limits,
    Tax,
    Lots,
    Parts,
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
    /// Select the exact full name in one namespace; absent keeps ordinary search behavior.
    pub target_namespace: Option<Namespace>,
    pub from: Option<Day>,
    pub until: Option<Day>,
    pub at: Option<Day>,
    pub pixels: Option<u32>,
    pub value: bool,
    pub owner: Option<String>,
    pub recognition: crate::recognition::Recognition,
}
/// Cell input rejects unknown fields, including extensions that are not declared here.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "type",
    content = "value",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum Cell<'a> {
    Text(Cow<'a, str>),
    Amount {
        value: Money,
        unit: Cow<'a, str>,
    },
    Date(#[serde(with = "date_text")] Day),
    Number(i64),
    Empty,
    #[serde(untagged)]
    Name(LinkedName<'a>),
}
/// A noun's exact full name is its displayed value; the link supplies its namespace.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LinkedName<'a> {
    #[serde(rename = "type")]
    tag: TextTag,
    #[serde(rename = "value")]
    pub name: Cow<'a, str>,
    #[serde(rename = "link")]
    pub namespace: Namespace,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
enum TextTag {
    #[serde(rename = "text")]
    Text,
}
impl<'a> Cell<'a> {
    pub fn name(namespace: Namespace, name: impl Into<Cow<'a, str>>) -> Self {
        Self::Name(LinkedName {
            tag: TextTag::Text,
            name: name.into(),
            namespace,
        })
    }
    fn into_owned(self) -> Cell<'static> {
        match self {
            Self::Text(text) => Cell::Text(Cow::Owned(text.into_owned())),
            Self::Name(name) => Cell::name(name.namespace, Cow::Owned(name.name.into_owned())),
            Self::Amount { value, unit } => Cell::Amount {
                value,
                unit: Cow::Owned(unit.into_owned()),
            },
            Self::Date(day) => Cell::Date(day),
            Self::Number(value) => Cell::Number(value),
            Self::Empty => Cell::Empty,
        }
    }
}
impl std::fmt::Display for Cell<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Text(text) | Self::Name(LinkedName { name: text, .. }) => f.write_str(text),
            Self::Amount { value, unit } => write!(f, "{value} {unit}"),
            Self::Date(day) => write!(f, "{day}"),
            Self::Number(value) => write!(f, "{value}"),
            Self::Empty => Ok(()),
        }
    }
}
impl<'a> From<&'a str> for Cell<'a> {
    fn from(s: &'a str) -> Self {
        Self::Text(s.into())
    }
}
impl From<String> for Cell<'_> {
    fn from(s: String) -> Self {
        Self::Text(s.into())
    }
}
mod date_text {
    use super::Day;
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(day: &Day, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(day)
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Day, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(D::Error::custom)
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Row {
    pub cells: Range<u32>,
    pub anchor: Option<Anchor>,
    pub location: Option<Location>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Table<'a> {
    pub revision: Cow<'a, str>,
    pub title: Cow<'a, str>,
    pub columns: Vec<Cow<'a, str>>,
    pub cells: Vec<Cell<'a>>,
    pub rows: Vec<Row>,
    pub diagnostics: Vec<Diagnostic>,
}
impl<'a> Table<'a> {
    /// Detach a report when it must outlive its source snapshot. Serialization
    /// and ordinary inspection can keep borrowing names without this copy.
    pub fn into_owned(self) -> Table<'static> {
        Table {
            revision: Cow::Owned(self.revision.into_owned()),
            title: Cow::Owned(self.title.into_owned()),
            columns: self
                .columns
                .into_iter()
                .map(|name| Cow::Owned(name.into_owned()))
                .collect(),
            cells: self.cells.into_iter().map(Cell::into_owned).collect(),
            rows: self.rows,
            diagnostics: self.diagnostics,
        }
    }
    fn new(snapshot: &'a Snapshot, title: &'static str, columns: &[&'static str]) -> Self {
        Self {
            revision: Cow::Borrowed(snapshot.revision()),
            title: title.into(),
            columns: columns.iter().copied().map(Cow::Borrowed).collect(),
            cells: Vec::new(),
            rows: Vec::new(),
            diagnostics: Vec::new(),
        }
    }
    fn project<const N: usize>(
        &mut self,
        scope: crate::ownership::Scope<'_>,
        title: Sym,
        mut quantities: [Quantity; N],
        location: Location,
    ) -> Option<[Quantity; N]> {
        for quantity in &mut quantities {
            match scope.quantity(title, *quantity) {
                Ok(value) => *quantity = value,
                Err(code) => {
                    self.diagnostics.push(report_error(code, location));
                    return None;
                }
            }
        }
        Some(quantities)
    }
    fn push<const N: usize>(
        &mut self,
        cells: [Cell<'a>; N],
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
    pub fn row(&self, index: usize) -> Option<&[Cell<'a>]> {
        let row = self.rows.get(index)?;
        Some(&self.cells[row.cells.start as usize..row.cells.end as usize])
    }
}
fn amount(book: &Book, q: Quantity) -> Cell<'_> {
    Cell::Amount {
        value: q.value,
        unit: book.text(q.unit).into(),
    }
}
fn date(day: Day) -> Cell<'static> {
    Cell::Date(day)
}
fn text(book: &Book, sym: Sym) -> Cell<'_> {
    if sym == Sym(0) {
        "".into()
    } else {
        Cell::name(sym.namespace(), book.text(sym))
    }
}
pub fn query<'a>(snapshot: &'a Snapshot, q: &Query) -> Table<'a> {
    let book = &snapshot.book();
    let computed;
    let at = q.at.unwrap_or(snapshot.at());
    if q.view == View::Available && at == snapshot.at() {
        snapshot
            .prepare_controlled(axiom_syntax::Never)
            .expect("uncancellable preparation");
    }
    let run = if at == snapshot.at() {
        snapshot.run()
    } else {
        computed = crate::evaluate(book, at);
        &computed
    };
    let owner = if let Some(name) = &q.owner {
        let Some(owner) = book.names.get_in(Namespace::Value, name).filter(|s| {
            book.definitions
                .get(s)
                .is_some_and(|d| d.sort == Sort::Entity)
        }) else {
            return failure(
                snapshot,
                Code::UnknownName,
                Location::default(),
                "query owner is not a declared entity",
            );
        };
        if !matches!(
            q.view,
            View::Balance
                | View::Register
                | View::Flow
                | View::Available
                | View::Lots
                | View::Parts
                | View::Gains
                | View::Timeline
                | View::Tax
                | View::Why
                | View::Limits
                | View::Budget
                | View::Claims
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
    let scope = crate::ownership::Scope { book, owner };
    let belongs = |account| book.owned(account) && scope.owns(account);
    let target = if let Some(namespace) = q.target_namespace {
        let Some(target) = q
            .target
            .as_deref()
            .and_then(|name| book.names.get_in(namespace, name))
            .filter(|&name| name != Sym(0))
        else {
            return failure(
                snapshot,
                Code::UnknownName,
                Location::default(),
                "query noun is not known in its namespace",
            );
        };
        Some(target)
    } else {
        match q
            .target
            .as_deref()
            .filter(|text| !text.contains(['*', '?']))
            .map(|text| book.resolve_name(text, None))
            .transpose()
        {
            Ok(target) => target.flatten(),
            Err(code) => {
                return failure(
                    snapshot,
                    code,
                    Location::default(),
                    "query name is unknown or ambiguous",
                );
            }
        }
    };
    let range = (q.from.unwrap_or(Day::MIN), q.until.unwrap_or(at));
    let matches = |name: Sym| {
        if let Some(namespace) = q.target_namespace {
            return target == Some(name)
                || namespace == Namespace::Kind
                    && target.is_some_and(|kind| book.is_a_sym(name, kind));
        }
        q.target
            .as_deref()
            .is_none_or(|t| glob(t, book.text(name)) || Some(name) == target)
    };
    match q.view {
        View::Limits => limits::report(snapshot, run, q, at, owner),
        View::Balance => {
            let mut table = Table::new(
                snapshot,
                "Balances",
                &["Account", "Balance", "Owner", "Kind"],
            );
            let groups = match crate::ownership::group_holdings(scope, run, at, |holding| {
                matches(holding.account)
                    && (holding.kind == HoldingKind::Inventory || !holding.quantity.value.is_zero())
            }) {
                Ok(groups) => groups,
                Err((code, location)) => {
                    table.diagnostics.push(report_error(code, location));
                    return table;
                }
            };
            table.rows.reserve_exact(groups.len());
            table
                .cells
                .reserve_exact(groups.len() * table.columns.len());
            for holding in groups.into_values() {
                let quantity = holding.quantity;
                if owner.is_some() && quantity.value.is_zero() {
                    continue;
                }
                let quantity = if q.value {
                    match run.convert(quantity, book.base, at) {
                        Some(n) => Quantity::new(n, book.base),
                        None => {
                            table.diagnostics.push(Diagnostic::error(
                                Code::MissingPrice,
                                Location::default(),
                                format!("no price for {}", book.text(quantity.unit)),
                            ));
                            quantity
                        }
                    }
                } else {
                    quantity
                };
                table.push(
                    [
                        text(book, holding.account),
                        amount(book, quantity),
                        text(book, owner.unwrap_or(holding.owner)),
                        match holding.kind {
                            HoldingKind::Inventory => "inventory",
                            HoldingKind::Receivable => "receivable",
                            HoldingKind::Payable => "payable",
                        }
                        .into(),
                    ],
                    holding.anchor,
                    holding.location,
                );
            }
            table
        }
        View::Register => inventory_rows(
            snapshot,
            run,
            InventoryView::Register,
            range,
            owner,
            matches,
        ),
        View::Flow => {
            let mut table = Table::new(snapshot, "Flow", &["Purpose", "Amount"]);
            let mut totals = BTreeMap::<Sym, Money>::new();
            for piece in crate::ownership::counted(scope, run, |_| true) {
                let p = match piece {
                    Ok(piece) => piece,
                    Err((code, location)) => {
                        table.diagnostics.push(report_error(code, location));
                        continue;
                    }
                };
                if !matches(p.purpose) {
                    continue;
                }
                let mut measure = p.measure;
                let value = p.signed().and_then(|signed| {
                    measure.quantity = signed;
                    if book.purpose_roots(p.purpose).transfer() {
                        measure.quantity.value = signed.value.abs() * Money::from(p.sign);
                    }
                    measure.recognize(
                        range.0,
                        range.1,
                        q.recognition,
                        book.precision(book.base),
                        |quantity, day| run.convert(quantity, book.base, day),
                    )
                });
                match value {
                    Ok(value) => {
                        let current = totals.entry(p.purpose).or_default();
                        if let Some(sum) = current.checked_add(value) {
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
            let mut measures = BTreeMap::<(MeasureAction, Sym, Sym, Sym, Sym), Money>::new();
            for piece in run.measured_pieces(book) {
                let piece = match piece {
                    Ok(piece) => piece,
                    Err((code, location)) => {
                        table.diagnostics.push(report_error(code, location));
                        continue;
                    }
                };
                let Some(action) = piece.measure_action(run) else {
                    continue;
                };
                if !matches(piece.purpose)
                    || !scope.owns(piece.owner)
                    || !(range.0..=range.1).contains(&piece.measure.occurred)
                {
                    continue;
                }
                let quantity = piece.measure.quantity.known().expect("measures are known");
                let current = measures
                    .entry((
                        action,
                        piece.purpose,
                        piece.owner,
                        piece.object,
                        quantity.unit,
                    ))
                    .or_default();
                let Some(sum) = current.checked_add(quantity.value) else {
                    table
                        .diagnostics
                        .push(report_error(Code::Overflow, piece.location));
                    return table;
                };
                *current = sum;
            }
            let has_measures = !measures.is_empty();
            if has_measures {
                table
                    .columns
                    .extend(["Action", "Owner", "Object"].map(Cow::Borrowed));
            }
            for (purpose, value) in totals {
                let purpose = text(book, purpose);
                let amount = amount(book, Quantity::new(value, book.base));
                if has_measures {
                    table.push(
                        [purpose, amount, Cell::Empty, Cell::Empty, Cell::Empty],
                        None,
                        None,
                    );
                } else {
                    table.push([purpose, amount], None, None);
                }
            }
            for ((action, purpose, owner, object, unit), value) in measures {
                table.push(
                    [
                        text(book, purpose),
                        amount(book, Quantity::new(value, unit)),
                        action.word().into(),
                        text(book, owner),
                        text(book, object),
                    ],
                    None,
                    None,
                );
            }
            table
        }
        View::Available => available::table(snapshot, run, scope, at, matches),
        View::Lots => inventory_rows(snapshot, run, InventoryView::Lots, range, owner, matches),
        View::Parts => {
            let mut table = Table::new(
                snapshot,
                "Asset cost components",
                &[
                    "Asset",
                    "Component",
                    "Recorded",
                    "Acquired",
                    "Cost",
                    "Basis",
                ],
            );
            for part in &run.asset_parts {
                if !matches(part.asset) || !belongs(part.asset) {
                    continue;
                }
                let mut project = |value: Option<Money>| {
                    value.and_then(|value| {
                        table
                            .project(
                                scope,
                                part.asset,
                                [Quantity::new(value, book.base)],
                                part.location,
                            )
                            .map(|[quantity]| quantity)
                    })
                };
                let cost = project(part.cost);
                let basis = project(part.basis);
                table.push(
                    [
                        text(book, part.asset),
                        match part.kind {
                            crate::ledger::PartKind::Acquisition => "acquisition",
                            crate::ledger::PartKind::Improvement => "improvement",
                        }
                        .into(),
                        date(part.recorded),
                        date(part.acquired),
                        cost.map_or(Cell::Empty, |cost| amount(book, cost)),
                        basis.map_or(Cell::Empty, |basis| amount(book, basis)),
                    ],
                    Some(part.source),
                    Some(part.location),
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
                    || !(crate::ownership::Scope { book, owner }).owns(slice.from)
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
                        slice.basis.map_or(Cell::Empty, base),
                        slice.proceeds.map_or(Cell::Empty, base),
                        slice.gain.map_or(Cell::Empty, base),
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
                &[
                    "Debtor",
                    "Creditor",
                    "Due",
                    "Original",
                    "Remaining",
                    "Made",
                    "Age (days)",
                    "Status",
                ],
            );
            for row in claim_rows::iter(scope, run) {
                let row = match row {
                    Ok(row) => row,
                    Err((code, location)) => {
                        table.diagnostics.push(report_error(code, location));
                        continue;
                    }
                };
                let c = row.claim;
                let place = row.place;
                let party = row.party;
                let terms = row.terms;
                let original = row.original;
                let remaining = row.remaining;
                if !(matches(party) || matches(place.label()) || matches(place.owner(book))) {
                    continue;
                }
                let (debtor, creditor) = if place.is_debt(book) {
                    (place.owner(book), party)
                } else {
                    (party, place.owner(book))
                };
                let due = terms.and_then(|terms| terms.due);
                table.push(
                    [
                        text(book, debtor),
                        text(book, creditor),
                        due.map_or(Cell::Empty, date),
                        amount(book, original),
                        amount(book, remaining),
                        date(c.acquired(run)),
                        Cell::Number(
                            i64::from(at.epoch_days()) - i64::from(c.acquired(run).epoch_days()),
                        ),
                        if due.is_some_and(|due| due < at) {
                            "overdue"
                        } else {
                            "owed"
                        }
                        .into(),
                    ],
                    Some(run.parcels.origin[c.parcel.index()]),
                    Some(
                        run.source_metadata(book, c.provenance(run))
                            .map_or(c.source.location, |metadata| metadata.location),
                    ),
                );
            }
            table
        }
        View::Budget => budgets::report(snapshot, run, q, at, owner),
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
                &["Name", "Party", "Next amount", "Next due", "Starts", "Ends"],
            );
            for p in &book.promises {
                for (_, stream) in book.promises.streams(p) {
                    if !matches(p.name) || !belongs(stream.header.holding) {
                        continue;
                    }
                    let next = at
                        .add_days(1)
                        .and_then(|from| book.occurrence_days(stream, from, Day::MAX).next());
                    let scheduled = match next.map(|day| scheduled_amount(book, stream, day)) {
                        Some(Ok(cell)) => cell,
                        Some(Err(code)) => {
                            table.diagnostics.push(report_error(code, p.location));
                            Cell::Empty
                        }
                        None => Cell::Empty,
                    };
                    table.push(
                        [
                            text(book, p.name),
                            text(book, p.party),
                            scheduled,
                            next.map_or(Cell::Empty, date),
                            date(p.start),
                            date(p.end),
                        ],
                        Some(p.anchor),
                        Some(p.location),
                    );
                }
            }
            table
        }
        View::Agenda => {
            let mut table = Table::new(snapshot, "Agenda", &["Date", "Subject", "Amount", "State"]);
            for p in &book.promises {
                for (_, stream) in book.promises.streams(p) {
                    for day in book.occurrence_days(
                        stream,
                        range.0.max(at),
                        range.1.max(at.add_months(1).unwrap_or(at)),
                    ) {
                        let scheduled = match scheduled_amount(book, stream, day) {
                            Ok(cell) => cell,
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
            }
            for c in &run.claims {
                if c.remaining(run) > Money::ZERO {
                    let terms = c.terms(book, run);
                    let due = terms.and_then(|terms| terms.due);
                    table.push(
                        [
                            due.map_or(Cell::Empty, date),
                            text(
                                book,
                                terms
                                    .and_then(|terms| terms.payee)
                                    .unwrap_or(c.place(run).label()),
                            ),
                            amount(book, Quantity::new(c.remaining(run), c.source.amount.unit)),
                            if due.is_some_and(|due| due < at) {
                                "overdue".into()
                            } else {
                                "owed".into()
                            },
                        ],
                        Some(c.source.anchor),
                        Some(c.source.location),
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
            if let Some(name) = target.filter(|_| q.target_namespace.is_some())
                && let Some(declaration) = book
                    .declaration(Binding::Global(name))
                    .or_else(|| book.declaration(Binding::Parameter(name)))
                && declaration.is_authored()
                && let Some(identifier) = declaration.identifier(book)
            {
                let (kind, anchor) = match declaration {
                    Declaration::Definition(definition) => {
                        (text(book, definition.kind), Some(definition.anchor))
                    }
                    _ => ("parameter".into(), None),
                };
                table.push(
                    [Cell::Empty, text(book, name), Cell::Empty, kind],
                    anchor,
                    Some(identifier),
                );
            }
            for filed in &book.filed {
                if owner.is_some_and(|owner| !book.contains(owner, filed.owner, filed.day)) {
                    continue;
                }
                let selected = if q.target_namespace.is_some() {
                    matches(filed.owner) || matches(filed.system)
                } else {
                    q.target.as_deref().is_none_or(|target| {
                        target == filed.anchor.to_string()
                            || source_line(book, filed.location, target)
                    })
                };
                if selected {
                    table.push(
                        [
                            date(filed.day),
                            format!(
                                "filed: {} for {} by {}",
                                filed.year,
                                book.text(filed.system).trim_start_matches("@system/"),
                                book.text(filed.owner)
                            )
                            .into(),
                            Cell::Empty,
                            "authored return".into(),
                        ],
                        Some(filed.anchor),
                        Some(filed.location),
                    );
                }
            }
            for off in &run.written_off {
                let claim = Some(off.claim(run));
                if let Some(claim) = claim
                    && (owner.is_some_and(|owner| {
                        !book.contains(owner, claim.source.creditor, off.day)
                            && !book.contains(owner, claim.source.debtor, off.day)
                    }) || !(matches(claim.source.creditor)
                        || matches(claim.source.debtor)
                        || claim.source.codes.iter().any(|&code| matches(code))))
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
                        off.claim(run).source.anchor.to_string().into(),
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
            for consumption in &run.consumptions {
                let part = &run.asset_parts[consumption.part];
                if !matches(part.asset) || !belongs(part.asset) {
                    continue;
                }
                table.push(
                    [
                        date(consumption.day),
                        "component basis consumed".into(),
                        amount(book, consumption.amount),
                        part.source.to_string().into(),
                    ],
                    Some(part.source),
                    Some(consumption.location),
                );
            }
            for statement in &run.statements {
                if owner
                    .is_some_and(|owner| !book.contains(owner, statement.account, statement.day))
                    || !(matches(statement.account)
                        || q.target_namespace.is_none()
                            && q.target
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
                    || q.target_namespace.is_none()
                        && q.target.as_deref().is_some_and(|target| {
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
            if target.is_some_and(|target| target.namespace() == Namespace::Purpose) {
                for piece in crate::ownership::counted(scope, run, |_| true) {
                    let piece = match piece {
                        Ok(piece) => piece,
                        Err((code, location)) => {
                            table.diagnostics.push(report_error(code, location));
                            continue;
                        }
                    };
                    if !matches(piece.purpose) {
                        continue;
                    }
                    let sign = piece.sign;
                    if sign == 0 {
                        continue;
                    }
                    let quantity = Quantity::new(
                        piece.measure.quantity.value * Money::from(sign),
                        piece.measure.quantity.unit,
                    );
                    table.push(
                        [
                            date(match piece.measure.support {
                                crate::recognition::Support::On(day) => day,
                                crate::recognition::Support::Over { from, .. } => from,
                            }),
                            format!("recognized {}", book.text(piece.purpose)).into(),
                            amount(book, quantity),
                            piece.anchor.to_string().into(),
                        ],
                        Some(piece.anchor),
                        Some(piece.location),
                    );
                }
            }
            for p in run
                .postings
                .iter()
                .filter(|_| !target.is_some_and(|target| target.namespace() == Namespace::Purpose))
            {
                let scope = crate::ownership::Scope { book, owner };
                let title = if p.from.owned(book) { p.from } else { p.to }.title();
                if !scope.owns(title) {
                    continue;
                }
                if matches(p.from.label())
                    || matches(p.to.label())
                    || matches(p.attribution.purpose)
                    || q.target_namespace.is_none()
                        && q.target
                            .as_deref()
                            .is_some_and(|t| p.anchor.to_string() == t)
                {
                    let Some([quantity]) =
                        table.project(scope, title, [p.known_amount()], p.location)
                    else {
                        continue;
                    };
                    table.push(
                        [
                            date(p.day),
                            format!(
                                "{} → {}",
                                book.text(p.from.label()),
                                book.text(p.to.label())
                            )
                            .into(),
                            amount(book, quantity),
                            p.parent(run).map_or(Cell::Empty, |a| a.to_string().into()),
                        ],
                        Some(p.anchor),
                        Some(p.location),
                    );
                }
            }
            for e in target
                .into_iter()
                .flat_map(|target| book.code_events(target))
            {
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
            for s in crate::forecast::streams(book, run).unwrap_or_default() {
                table.push(
                    [
                        text(book, s.from.label()),
                        text(book, s.to.label()),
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
fn source_line(book: &Book, location: Location, target: &str) -> bool {
    let Some((path, line)) = target.rsplit_once(':') else {
        return false;
    };
    let Some(source) = book.source(location.file) else {
        return false;
    };
    if source.path() != path {
        return false;
    }
    let Some(before) = source.text().as_bytes().get(..location.span.start as usize) else {
        return false;
    };
    line.parse::<usize>().ok() == Some(before.iter().filter(|&&byte| byte == b'\n').count() + 1)
}
fn failure<'a>(snapshot: &'a Snapshot, code: Code, location: Location, message: &str) -> Table<'a> {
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
fn timeline<'a>(snapshot: &'a Snapshot, run: &Run, q: &Query, owner: Option<Sym>) -> Table<'a> {
    let book = &snapshot.book();
    let mut table = Table::new(snapshot, "Timeline", &["From", "Until", "Net worth"]);
    let from = q
        .from
        .unwrap_or_else(|| book.events.first().map_or(snapshot.at(), |e| e.day));
    let until = q.until.unwrap_or(snapshot.at());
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
        let scope = crate::ownership::Scope { book, owner };
        let total = if owner.is_none() {
            run.net_worth(book, end)
        } else {
            crate::ownership::group_holdings(scope, run, end, |_| true)
                .map_err(|(code, _)| code)
                .and_then(|groups| run.value_holdings(book, end, groups.into_values()))
        };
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

#[derive(Clone, Copy)]
enum InventoryView {
    Register,
    Lots,
}

trait Projection: Copy {
    fn owns(self, name: Sym) -> bool;
    fn quantity(self, name: Sym, quantity: Quantity) -> Result<Quantity, Code>;
    fn change(
        self,
        name: Sym,
        unit: Sym,
        before: Money,
        after: Money,
    ) -> Result<(Money, Money), Code> {
        let balance = self.quantity(name, Quantity::new(after, unit))?.value;
        let before = self.quantity(name, Quantity::new(before, unit))?.value;
        balance
            .checked_sub(before)
            .map(|delta| (delta, balance))
            .ok_or(Code::Overflow)
    }
}
#[derive(Clone, Copy)]
struct Identity;
impl Projection for Identity {
    fn owns(self, _: Sym) -> bool {
        true
    }
    fn quantity(self, _: Sym, quantity: Quantity) -> Result<Quantity, Code> {
        Ok(quantity)
    }
    fn change(self, _: Sym, _: Sym, before: Money, after: Money) -> Result<(Money, Money), Code> {
        after
            .checked_sub(before)
            .map(|delta| (delta, after))
            .ok_or(Code::Overflow)
    }
}
#[derive(Clone, Copy)]
struct Selected<'a> {
    book: &'a Book,
    owner: Sym,
}
impl Projection for Selected<'_> {
    fn owns(self, name: Sym) -> bool {
        crate::ownership::Scope {
            book: self.book,
            owner: Some(self.owner),
        }
        .owns(name)
    }
    fn quantity(self, name: Sym, quantity: Quantity) -> Result<Quantity, Code> {
        crate::ownership::Scope {
            book: self.book,
            owner: Some(self.owner),
        }
        .quantity(name, quantity)
    }
}
fn inventory_rows<'a>(
    snapshot: &'a Snapshot,
    run: &Run,
    view: InventoryView,
    range: (Day, Day),
    owner: Option<Sym>,
    matches: impl Fn(Sym) -> bool,
) -> Table<'a> {
    fn render<'a, P: Projection>(
        snapshot: &'a Snapshot,
        run: &Run,
        view: InventoryView,
        range: (Day, Day),
        projection: P,
        matches: impl Fn(Sym) -> bool,
    ) -> Table<'a> {
        match view {
            InventoryView::Register => register(snapshot, run, range, projection, matches),
            InventoryView::Lots => lots(snapshot, run, projection, matches),
        }
    }
    match owner {
        None => render(snapshot, run, view, range, Identity, matches),
        Some(owner) => render(
            snapshot,
            run,
            view,
            range,
            Selected {
                book: snapshot.book(),
                owner,
            },
            matches,
        ),
    }
}

fn lots<'a, P: Projection>(
    snapshot: &'a Snapshot,
    run: &Run,
    projection: P,
    matches: impl Fn(Sym) -> bool,
) -> Table<'a> {
    let book = snapshot.book();
    let mut table = Table::new(
        snapshot,
        "Parcels",
        &["Account", "Quantity", "Basis", "Acquired", "Held for"],
    );
    // Report order is semantic, independent of recycled storage slots.
    let parcels = &run.parcels;
    let mut lots: Vec<_> = run.lot_indices().collect();
    let position_key = |i: usize| {
        let p = &run.positions[parcels.position[i] as usize];
        (book.text(p.key.place.label()), book.text(p.key.unit))
    };
    lots.sort_unstable_by(|&a, &b| {
        position_key(a)
            .cmp(&position_key(b))
            .then_with(|| parcels.acquired[a].cmp(&parcels.acquired[b]))
            .then_with(|| parcels.origin[a].cmp(&parcels.origin[b]))
            .then_with(|| parcels.tie[a].cmp(&parcels.tie[b]))
            .then_with(|| parcels.held_since[a].cmp(&parcels.held_since[b]))
            .then_with(|| {
                parcels.metadata[a]
                    .status
                    .wash_matched()
                    .cmp(&parcels.metadata[b].status.wash_matched())
            })
            .then_with(|| {
                let (qa, ba) = (parcels.quantity[a], parcels.basis[a]);
                let (qb, bb) = (parcels.quantity[b], parcels.basis[b]);
                (qa, ba).cmp(&(qb, bb)).then_with(|| {
                    (
                        qa.scale(),
                        qa.is_sign_negative(),
                        ba.scale(),
                        ba.is_sign_negative(),
                    )
                        .cmp(&(
                            qb.scale(),
                            qb.is_sign_negative(),
                            bb.scale(),
                            bb.is_sign_negative(),
                        ))
                })
            })
    });
    for i in lots {
        let p = &run.positions[parcels.position[i] as usize];
        if !matches(p.key.place.label()) || !projection.owns(p.key.place.title()) {
            continue;
        }
        let quantity = match projection.quantity(
            p.key.place.title(),
            Quantity::new(parcels.quantity[i], p.key.unit),
        ) {
            Ok(quantity) => quantity,
            Err(code) => {
                table
                    .diagnostics
                    .push(report_error(code, Location::default()));
                continue;
            }
        };
        let basis = parcels
            .basis(i)
            .map(|basis| projection.quantity(p.key.place.label(), Quantity::new(basis, book.base)))
            .transpose();
        let basis = match basis {
            Ok(basis) => basis,
            Err(code) => {
                table
                    .diagnostics
                    .push(report_error(code, Location::default()));
                None
            }
        };
        if quantity.value.is_zero() && basis.is_none_or(|basis| basis.value.is_zero()) {
            continue;
        }
        table.push(
            [
                text(book, p.key.place.label()),
                amount(book, quantity),
                basis.map_or(Cell::Empty, |basis| amount(book, basis)),
                date(parcels.acquired[i]),
                text(book, parcels.tie[i]),
            ],
            Some(parcels.origin[i]),
            None,
        );
    }
    table
}

fn register<'a, P: Projection>(
    snapshot: &'a Snapshot,
    run: &Run,
    range: (Day, Day),
    projection: P,
    matches: impl Fn(Sym) -> bool,
) -> Table<'a> {
    use crate::ledger::{HistoryOrigin, HistorySubject};
    let book = &snapshot.book();
    struct PositionView {
        selected: bool,
        debt: bool,
    }
    let positions: smallvec::SmallVec<[PositionView; 8]> = run
        .positions
        .iter()
        .map(|p| PositionView {
            selected: matches(p.key.place.label()),
            debt: p.key.place.is_debt(book),
        })
        .collect();
    let self_amount = |origin| {
        let HistoryOrigin::Posting(index) = origin else {
            return None;
        };
        let post = &run.postings[index];
        let (out, incoming) = post.amounts(run).complete()?;
        (post.from == post.to && out == incoming).then_some(out)
    };
    let visible = |c: &crate::ledger::HistoryChange<'_>| {
        let HistorySubject::Position(i) = c.subject else {
            return false;
        };
        c.step.day >= range.0
            && c.step.day <= range.1
            && (c.step.value != c.before
                || self_amount(c.step.origin).is_some()
                || matches!(c.step.origin, HistoryOrigin::Posting(index) if run.postings[index].known_amount().value.is_zero()))
            && positions[i].selected
            && projection.owns(run.positions[i].key.place.title())
    };
    let mut rows = 0;
    let mut anchors: smallvec::SmallVec<[Anchor; 8]> = smallvec::SmallVec::new();
    for change in run.histories.changes().filter(visible) {
        rows += 1;
        if let HistoryOrigin::Source(anchor) = change.step.origin {
            anchors.push(anchor);
        }
    }
    let changes = run.histories.changes().filter(visible);
    // Only source origins need an index. Posted changes carry their exact
    // logical Journal index, including an immutable prefix.
    anchors.sort_unstable();
    anchors.dedup();
    let mut sources: smallvec::SmallVec<[RegisterSource<'_>; 8]> = smallvec::SmallVec::new();
    if !anchors.is_empty() {
        sources.extend(
            book.events
                .iter()
                .filter(|e| anchors.binary_search(&e.anchor).is_ok())
                .map(RegisterSource::Event),
        );
        sources.extend(
            book.definitions
                .values()
                .filter(|d| anchors.binary_search(&d.anchor).is_ok())
                .map(RegisterSource::Definition),
        );
        sources.sort_unstable_by_key(|source| source.anchor());
    }
    let mut table = Table::new(
        snapshot,
        "Register",
        &[
            "Date", "From", "To", "Amount", "Balance", "Account", "Purpose", "Gain", "Note",
        ],
    );
    table.rows.reserve(rows);
    table.cells.reserve(rows * table.columns.len());
    for change in changes {
        let HistorySubject::Position(index) = change.subject else {
            unreachable!()
        };
        let key = run.positions[index].key;
        // Register legs describe the posting; canonical history retains the net state.
        let legs = if let Some(quantity) = self_amount(change.step.origin) {
            let Some(debit) = change.before.checked_sub(quantity.value) else {
                table.diagnostics.push(Diagnostic::error(
                    Code::Overflow,
                    Location::default(),
                    "register self-transfer exceeds decimal capacity",
                ));
                continue;
            };
            [
                Some((change.before, debit)),
                Some((debit, change.step.value)),
            ]
        } else {
            [Some((change.before, change.step.value)), None]
        };
        for (before, after) in legs.into_iter().flatten() {
            let shown = projection.change(key.place.title(), key.unit, before, after);
            let Ok((delta, balance)) = shown else {
                table.diagnostics.push(Diagnostic::error(
                    Code::Overflow,
                    Location::default(),
                    "register change exceeds decimal capacity",
                ));
                continue;
            };
            let post = match change.step.origin {
                HistoryOrigin::Posting(index) => Some(&run.postings[index]),
                _ => None,
            };
            let anchor = run
                .history_anchor(change.step.origin)
                .expect("history origin is retained by its Run");
            let source = post
                .is_none()
                .then(|| {
                    sources
                        .binary_search_by_key(&anchor, |source| source.anchor())
                        .ok()
                        .map(|index| sources[index])
                })
                .flatten();
            let event = source.and_then(RegisterSource::event);
            let location = post
                .map(|p| p.location)
                .or_else(|| source.map(RegisterSource::location));
            let (from, to, purpose, note) = post
                .map(|p| {
                    (
                        p.from.label(),
                        p.to.label(),
                        p.attribution.purpose,
                        p.attribution.description,
                    )
                })
                .or_else(|| {
                    event.map(|e| {
                        (
                            e.from,
                            e.to,
                            e.attribution.purpose,
                            e.attribution.description,
                        )
                    })
                })
                .unwrap_or_default();
            let from = if event.is_some_and(|e| {
                e.action == Action::Opening
                    || e.action == Action::Acquire && e.mode == Mode::Opening
            }) {
                "opening".into()
            } else {
                text(book, from)
            };
            let gain = post
                .filter(|p| {
                    p.from == key.place
                        || p.attribution.object == key.place.label() && delta < Money::ZERO
                })
                .map_or(Some(Money::ZERO), |p| p.gain(run));
            let (delta, balance) = if positions[index].debt {
                (-delta, -balance)
            } else {
                (delta, balance)
            };
            table.push(
                [
                    date(change.step.day),
                    from,
                    text(book, to),
                    amount(book, Quantity::new(delta, key.unit)),
                    amount(book, Quantity::new(balance, key.unit)),
                    text(book, key.place.label()),
                    text(book, purpose),
                    gain.map_or(Cell::Empty, |gain| {
                        amount(book, Quantity::new(gain, book.base))
                    }),
                    book.text(note).into(),
                ],
                Some(anchor),
                location,
            );
        }
    }
    table
}
#[derive(Clone, Copy)]
enum RegisterSource<'a> {
    Event(&'a Event),
    Definition(&'a Definition),
}
impl<'a> RegisterSource<'a> {
    fn anchor(self) -> Anchor {
        match self {
            Self::Event(e) => e.anchor,
            Self::Definition(d) => d.anchor,
        }
    }
    fn location(self) -> Location {
        match self {
            Self::Event(e) => e.location,
            Self::Definition(d) => d.location,
        }
    }
    fn event(self) -> Option<&'a Event> {
        match self {
            Self::Event(e) => Some(e),
            Self::Definition(_) => None,
        }
    }
}

fn scheduled_amount<'a>(
    book: &'a Book,
    stream: &crate::model::Stream,
    day: Day,
) -> Result<Cell<'a>, Code> {
    match stream.header.payment {
        crate::model::Payment::Computed(_) => Ok("computed per occurrence".into()),
        _ => book.stream_amount(stream, day).map(|q| amount(book, q)),
    }
}
