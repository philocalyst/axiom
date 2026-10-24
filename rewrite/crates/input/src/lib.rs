//! External syntax becomes typed observations before any journal text is written.
//! A statement observes a signed flow; an unrecognized party stays `?`.
use anyhow::{Context, Result, bail, ensure};
use axiom_kernel::{Action, Day, Mode, Money, Snapshot, Sort};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};
mod format;
mod preview;
pub mod recognize;
mod tagged;
use format::{Plan, Selector};
pub use format::{StatementFormat, builtin_formats};
pub use preview::{Import, InputMetadata, preview_statements};

#[derive(Clone, Debug, serde::Serialize)]
pub struct Statement<'a> {
    pub format: String,
    /// Captures reuse the reader's adapter, including externally compiled formats.
    #[serde(skip)]
    pub date_layout: Option<String>,
    /// Bank identifiers are observations, never implicitly Axiom account names.
    pub account: Option<Cow<'a, str>>,
    pub unit: Option<Cow<'a, str>>,
    pub records: Vec<Record<'a>>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Original {
    pub amount: Money,
    pub unit: String,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Record<'a> {
    pub row: usize,
    pub date: Day,
    pub amount: Money,
    pub memo: Cow<'a, str>,
    pub party: Option<Cow<'a, str>>,
    pub via: Option<Cow<'a, str>>,
    pub id: Option<Cow<'a, str>>,
    pub code: Option<Cow<'a, str>>,
    pub unit: Option<Cow<'a, str>>,
    pub account: Option<Cow<'a, str>>,
    pub balance: Option<Money>,
    pub pending: bool,
    pub gross: Option<Money>,
    pub fee: Option<Money>,
    pub category: Option<Cow<'a, str>>,
    pub object: Option<Cow<'a, str>>,
    pub route: Option<Cow<'a, str>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub original: Option<Box<Original>>,
}
impl Statement<'_> {
    pub fn into_owned(self) -> Statement<'static> {
        Statement {
            format: self.format,
            date_layout: self.date_layout,
            account: self.account.map(|s| Cow::Owned(s.into_owned())),
            unit: self.unit.map(|s| Cow::Owned(s.into_owned())),
            records: self.records.into_iter().map(Record::into_owned).collect(),
        }
    }
}
impl Record<'_> {
    pub fn into_owned(self) -> Record<'static> {
        let own = |v: Option<Cow<'_, str>>| v.map(|s| Cow::Owned(s.into_owned()));
        Record {
            row: self.row,
            date: self.date,
            amount: self.amount,
            memo: Cow::Owned(self.memo.into_owned()),
            party: own(self.party),
            via: own(self.via),
            id: own(self.id),
            code: own(self.code),
            unit: own(self.unit),
            account: own(self.account),
            balance: self.balance,
            pending: self.pending,
            gross: self.gross,
            fee: self.fee,
            category: own(self.category),
            object: own(self.object),
            route: own(self.route),
            original: self.original,
        }
    }
}
/// CSV and tagged readers share the same field binding and normalization.
pub fn read_statement<'a>(text: &'a str, format: &StatementFormat) -> Result<Statement<'a>> {
    if format.records.is_some() {
        return tagged::read(text, format);
    }
    let has_headers = format.has_headers();
    let mut csv = csv::ReaderBuilder::new()
        .has_headers(has_headers)
        .trim(csv::Trim::Headers)
        .from_reader(text.as_bytes());
    let headers = csv.headers()?.clone();
    if has_headers {
        let mut seen = BTreeSet::new();
        ensure!(
            headers.iter().all(|h| seen.insert(h.to_ascii_lowercase())),
            "CSV has duplicate column headers"
        );
    }
    let absent = headers.len();
    let plan = Plan::bind(format, |selector, _| match selector {
        Selector::Index(index) => {
            ensure!(
                *index <= headers.len(),
                "column {index} is outside the CSV record"
            );
            Ok(index - 1)
        }
        Selector::Header { name, optional } => headers
            .iter()
            .position(|h| h.eq_ignore_ascii_case(name))
            .or_else(|| optional.then_some(absent))
            .with_context(|| format!("CSV needs column `{name}`")),
        Selector::Paths(_) => bail!("CSV format cannot select tagged paths"),
    })?;
    let mut records = Vec::new();
    let mut record = csv::StringRecord::new();
    let mut row = 0;
    while csv
        .read_record(&mut record)
        .with_context(|| format!("CSV row {}", row + 1))?
    {
        row += 1;
        records.push(
            plan.record(
                |i| record.get(i).map(|text| Cow::Borrowed(text.trim())),
                row,
            )
            .with_context(|| format!("CSV row {row}"))?
            .into_owned(),
        );
    }
    Ok(Statement {
        format: format.name.clone(),
        date_layout: format.date_layout().map(str::to_owned),
        account: None,
        unit: None,
        records,
    })
}
pub fn import_statement(
    snapshot: &Snapshot,
    text: &str,
    format: &str,
    account: Option<&str>,
) -> Result<Import> {
    let format = StatementFormat::named(snapshot, format)?;
    preview_statements(snapshot, [read_statement(text, &format)?], account)
}

/// Canonical declarations available for an import, including accounts with no flows.
#[derive(Debug, serde::Serialize)]
pub struct ImportOptions<'a> {
    pub accounts: Vec<&'a str>,
    pub formats: Vec<&'a str>,
}
pub fn import_options<'a>(snapshot: &'a Snapshot) -> ImportOptions<'a> {
    let book = snapshot.book();
    let mut accounts: Vec<_> = book
        .definitions
        .values()
        .filter(|definition| definition.sort == Sort::Account)
        .map(|definition| book.text(definition.name))
        .collect();
    accounts.sort_unstable();
    let mut formats: Vec<&'a str> = builtin_formats().collect();
    formats.extend(book.formats.keys().map(|name| book.text(*name)));
    formats.sort_unstable();
    formats.dedup();
    ImportOptions { accounts, formats }
}
