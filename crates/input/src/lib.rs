//! External syntax becomes typed observations before any journal text is written.
//! A statement observes a signed flow; an unrecognized party stays `?`.
use anyhow::{Context, Result, bail, ensure};
use axiom_kernel::{Action, Day, Mode, Money, Snapshot, Sort};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};
pub mod document;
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
    #[serde(skip)]
    pub categories: Vec<(String, String)>,
    /// Bank identifiers are observations, never implicitly Axiom account names.
    pub account: Option<Cow<'a, str>>,
    pub unit: Option<Cow<'a, str>>,
    pub records: Records<'a>,
}
mod records;
pub use records::{Original, Record, Records, Row};

impl Statement<'_> {
    pub fn into_owned(self) -> Statement<'static> {
        Statement {
            format: self.format,
            date_layout: self.date_layout,
            categories: self.categories,
            account: self.account.map(|text| Cow::Owned(text.into_owned())),
            unit: self.unit.map(|text| Cow::Owned(text.into_owned())),
            records: self.records.into_owned(),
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
    let mut records = Records::default();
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
            .with_context(|| format!("CSV row {row}"))?,
        )?;
    }
    Ok(Statement {
        format: format.name.clone(),
        date_layout: format.date_layout().map(str::to_owned),
        categories: format.categories.clone(),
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
        .definitions()
        .values()
        .filter(|definition| definition.sort == Sort::Account)
        .map(|definition| book.text(definition.name))
        .collect();
    accounts.sort_unstable();
    let mut formats: Vec<&'a str> = builtin_formats().collect();
    formats.extend(book.formats().keys().map(|name| book.text(*name)));
    formats.sort_unstable();
    formats.dedup();
    ImportOptions { accounts, formats }
}
