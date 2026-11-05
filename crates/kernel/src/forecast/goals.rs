//! Source-owned intent observes the existing forecast; it never posts or reserves.
use super::*;
use crate::expr::Value;
use axiom_syntax::{Cancelled, Control};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalMetric {
    Liquid,
    Worth,
    Account,
    Invested,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalCoverage {
    /// The actual deadline is one of the unchanged forecast checkpoints.
    Deadline,
    /// Observed through the last checkpoint before an off-grid deadline.
    OffGrid,
    Horizon,
    Cancelled,
    Unavailable(Code),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct GoalObservation {
    pub day: Day,
    pub value: Option<Money>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct GoalSamples {
    /// Stock at this row's last observed checkpoint, not an earlier crossing.
    pub attained: u32,
    pub ever_observed: u32,
    /// Actual lanes, including those below the target; absent without sampling.
    pub evaluated: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GoalRow {
    pub name: String,
    /// Resolved before a scenario-local Book is dropped.
    pub path: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub caption: Option<String>,
    pub location: Location,
    pub anchor: Anchor,
    pub metric: GoalMetric,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub withdrawal: Option<Money>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub planned_monthly: Option<Money>,
    pub target: Money,
    pub due: Day,
    pub observed: Option<GoalObservation>,
    /// Committed stock met the target at this checkpoint; it can later fall.
    pub first_observed: Option<Day>,
    pub coverage: GoalCoverage,
    /// Only meaningful at an exactly observed deadline.
    pub attained: Option<bool>,
    /// Worth has no separately sampled state in the current forecast model.
    pub samples: Option<GoalSamples>,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct GoalTable {
    pub rows: Vec<GoalRow>,
    pub diagnostics: Vec<GoalDiagnostic>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GoalDiagnostic {
    pub path: String,
    #[serde(flatten)]
    pub diagnostic: Diagnostic,
}
impl GoalTable {
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty() && self.diagnostics.is_empty()
    }
}

pub(super) struct Observations {
    table: GoalTable,
    hits: Vec<bool>,
    paths: usize,
}
impl Observations {
    pub fn new(
        book: &Book,
        run: &Run,
        origin: Day,
        scope: crate::ownership::Scope<'_>,
        control: &impl Control,
    ) -> Self {
        let mut table = GoalTable::default();
        if !control.cancelled() {
            for definition in book.definitions().values() {
                if control.cancelled() {
                    break;
                }
                if definition.sort == Sort::Kind
                    || !(book.is_a(definition.name, "forecast-goal")
                        || book.is_a(definition.name, "forecast-fi-goal"))
                    || !book.active_at(definition.name, origin)
                {
                    continue;
                }
                match row(book, run, definition, origin, scope, control) {
                    Ok(Ok(row)) => table.rows.push(row),
                    Ok(Err(diagnostic)) => table.diagnostics.push(GoalDiagnostic {
                        path: book
                            .source(diagnostic.location.file)
                            .map_or("", Source::path)
                            .to_owned(),
                        diagnostic,
                    }),
                    Err(Cancelled) => break,
                }
            }
        }
        Self {
            table,
            hits: Vec::new(),
            paths: 0,
        }
    }
    pub fn observes(&self, metric: GoalMetric) -> bool {
        self.table.rows.iter().any(|row| row.metric == metric)
    }
    pub fn selected(
        &self,
        position: projection::Position<'_>,
        run: &Run,
        day: Day,
    ) -> Vec<projection::Valuation> {
        self.table
            .rows
            .iter()
            .filter(|row| matches!(row.metric, GoalMetric::Account | GoalMetric::Invested))
            .map(|row| {
                let account = row
                    .account
                    .as_deref()
                    .and_then(|name| position.book.names().get_in(Namespace::Value, name));
                position
                    .at_selected(run, day, row.metric, true, account)
                    .unwrap_or_else(|code| projection::Valuation {
                        value: Money::ZERO,
                        unavailable: Some(code),
                    })
            })
            .collect()
    }
    pub fn sampling(&mut self, paths: usize) {
        self.paths = paths;
        let liquid = self
            .table
            .rows
            .iter()
            .filter(|row| row.metric == GoalMetric::Liquid)
            .count();
        self.hits.resize(liquid * paths, false);
    }
    pub fn observe(
        &mut self,
        day: Day,
        liquid: projection::Valuation,
        worth: projection::Valuation,
        values: &[Money],
        selected: &[projection::Valuation],
    ) {
        let mut offset = 0;
        let mut selection = selected.iter();
        for row in &mut self.table.rows {
            let hits = if row.metric == GoalMetric::Liquid {
                let start = offset;
                offset += self.paths;
                &mut self.hits[start..offset]
            } else {
                &mut [][..]
            };
            let value = match row.metric {
                GoalMetric::Liquid => liquid,
                GoalMetric::Worth => worth,
                GoalMetric::Account | GoalMetric::Invested => {
                    *selection.next().expect("one selected valuation per goal")
                }
            };
            if day > row.due {
                continue;
            }
            row.observed = Some(GoalObservation {
                day,
                value: value.unavailable.is_none().then_some(value.value),
            });
            row.samples = None;
            if let Some(code) = value.unavailable {
                row.coverage = GoalCoverage::Unavailable(code);
                continue;
            }
            row.coverage = GoalCoverage::Horizon;
            if value.value >= row.target && row.first_observed.is_none() {
                row.first_observed = Some(day);
            }
            if !hits.is_empty() {
                let mut attained = 0;
                for (hit, value) in hits.iter_mut().zip(values) {
                    let reached = *value >= row.target;
                    attained += u32::from(reached);
                    *hit |= reached;
                }
                row.samples = Some(GoalSamples {
                    attained,
                    ever_observed: hits.iter().filter(|hit| **hit).count() as u32,
                    evaluated: self.paths as u32,
                });
            }
        }
    }
    pub fn finish(
        mut self,
        through: Option<Day>,
        cancelled: bool,
        failure: Option<Code>,
    ) -> GoalTable {
        for row in &mut self.table.rows {
            if matches!(row.coverage, GoalCoverage::Unavailable(_)) {
                continue;
            }
            row.coverage = if through.is_some_and(|through| through >= row.due) {
                if row
                    .observed
                    .is_some_and(|observation| observation.day == row.due)
                {
                    row.attained = row
                        .observed
                        .and_then(|observation| observation.value)
                        .map(|value| value >= row.target);
                    GoalCoverage::Deadline
                } else {
                    GoalCoverage::OffGrid
                }
            } else if let Some(code) = failure {
                GoalCoverage::Unavailable(code)
            } else if cancelled {
                GoalCoverage::Cancelled
            } else {
                GoalCoverage::Horizon
            };
        }
        self.table
    }
}

fn row(
    book: &Book,
    run: &Run,
    definition: &Definition,
    origin: Day,
    scope: crate::ownership::Scope<'_>,
    control: &impl Control,
) -> Result<Result<GoalRow, Diagnostic>, Cancelled> {
    // Schema admission belongs to the compiler; cancellation is administrative.
    let mut current = Some(definition);
    for _ in 0..=book.definitions().len() {
        control.checkpoint()?;
        let Some(parent) = current else { break };
        for diagnostic in book.diagnostics() {
            control.checkpoint()?;
            let contains = |location: Location| {
                location.file == diagnostic.location.file
                    && location.span.start <= diagnostic.location.span.start
                    && diagnostic.location.span.end <= location.span.end
            };
            if diagnostic.severity == Severity::Error
                && (contains(parent.location)
                    || parent.slots.iter().any(|slot| contains(slot.location))
                    || book
                        .properties(parent.name)
                        .any(|(_, property)| contains(property.location)))
            {
                control.checkpoint()?;
                return Ok(Err(diagnostic.clone()));
            }
        }
        current = book.definitions().get(&parent.kind);
    }
    let result = (|| {
        if definition.sort != Sort::Entity {
            return Err(Diagnostic::error(
                Code::WrongKind,
                definition.location,
                "a forecast goal uses an entity declaration",
            ));
        }
        let read = |field: &str| {
            let property = book
                .property_at_source(definition.name, field, origin)
                .ok_or_else(|| {
                    Diagnostic::error(
                        Code::MissingRole,
                        definition.location,
                        format!("forecast goal needs `{field}`"),
                    )
                })?;
            let value = match property.value {
                PropertyRef::Value(value) => Ok(value),
                PropertyRef::Expression(id) => run.expression_value(book, origin, id, control),
            }
            .map_err(|failure| {
                Diagnostic::error(Code::WrongKind, property.location, failure.to_string())
            })?;
            Ok((value, property.location))
        };
        let fi = book.is_a(definition.name, "forecast-fi-goal");
        let mut withdrawal = None;
        let mut planned_monthly = None;
        let (value, location) = if fi {
            let (fraction, location) = read("withdrawal")?;
            let fraction = fraction.quantity(Sym(0), 28).map_err(|error| {
                Diagnostic::error(Code::InvalidAmount, location, error.to_string())
            })?;
            if fraction.unit != Sym(0)
                || fraction.value <= Money::ZERO
                || fraction.value > Money::ONE
            {
                return Err(Diagnostic::error(
                    Code::InvalidAmount,
                    location,
                    "withdrawal fraction must be greater than zero and at most 100%",
                ));
            }
            let mut monthly = Money::ZERO;
            for line in book.definitions().values().filter(|line| {
                line.sort == Sort::Entity && book.is_a(line.name, "forecast-plan-line")
            }) {
                if control.cancelled() {
                    return Err(Diagnostic::error(
                        Code::Unsupported,
                        line.location,
                        "goal discovery cancelled",
                    ));
                }
                let lane = book.property_at(line.name, "lane", origin);
                if !matches!(lane, Some(PropertyRef::Value(Value::Name(lane))) if book.text(lane) == "spend")
                {
                    continue;
                }
                let contract = book
                    .promises()
                    .iter()
                    .find(|contract| {
                        book.text(contract.name).strip_suffix("/payment")
                            == Some(book.text(line.name))
                    })
                    .ok_or_else(|| {
                        Diagnostic::error(
                            Code::MissingRole,
                            line.location,
                            "Spend line needs an ordinary <line>/payment contract",
                        )
                    })?;
                let holding = book
                    .promises()
                    .streams(contract)
                    .next()
                    .map(|(_, stream)| stream.header.holding)
                    .ok_or_else(|| {
                        Diagnostic::error(
                            Code::MissingRole,
                            line.location,
                            "Spend line needs an ordinary payment stream",
                        )
                    })?;
                if !scope.owns(holding) {
                    continue;
                }
                let property = book
                    .property_at_source(line.name, "monthly", origin)
                    .ok_or_else(|| {
                        Diagnostic::error(
                            Code::MissingRole,
                            line.location,
                            "Spend line needs a configured monthly amount",
                        )
                    })?;
                let amount = match property.value {
                    PropertyRef::Value(value) => Ok(value),
                    PropertyRef::Expression(id) => run.expression_value(book, origin, id, control),
                }
                .and_then(|value| value.quantity(book.base(), book.precision(book.base()) as u8))
                .map_err(|error| {
                    Diagnostic::error(Code::InvalidAmount, property.location, error.to_string())
                })?;
                if amount.unit != book.base() || amount.value < Money::ZERO {
                    return Err(Diagnostic::error(
                        Code::InvalidAmount,
                        property.location,
                        "Spend amount needs a nonnegative base-currency amount",
                    ));
                }
                let amount = scope.quantity(holding, amount).map_err(|code| {
                    Diagnostic::error(
                        code,
                        property.location,
                        "configured Spend cannot be allocated to the financial scope",
                    )
                })?;
                monthly = monthly.checked_add(amount.value).ok_or_else(|| {
                    Diagnostic::error(
                        Code::Overflow,
                        property.location,
                        "planned spending exceeds decimal capacity",
                    )
                })?;
            }
            let target = monthly
                .checked_mul(Money::from(12))
                .and_then(|annual| annual.checked_div(fraction.value))
                .ok_or_else(|| {
                    Diagnostic::error(
                        Code::Overflow,
                        location,
                        "FI target exceeds decimal capacity",
                    )
                })?;
            withdrawal = Some(fraction.value);
            planned_monthly = Some(monthly);
            (
                Value::amount(
                    Quantity::new(target, book.base()).rounded(book.precision(book.base())),
                    book.precision(book.base()) as u8,
                ),
                location,
            )
        } else {
            read("target")?
        };
        let target = value
            .quantity(book.base(), book.precision(book.base()) as u8)
            .map_err(|failure| {
                Diagnostic::error(Code::InvalidAmount, location, failure.to_string())
            })?;
        if target.unit != book.base() {
            return Err(Diagnostic::error(
                Code::UnitMismatch,
                location,
                "forecast goal target must use the forecast base unit",
            ));
        }
        let (due, location) = read("due")?;
        let Value::Date(due) = due else {
            return Err(Diagnostic::error(
                Code::InvalidDate,
                location,
                "forecast goal due needs a date",
            ));
        };
        if due < origin {
            return Err(Diagnostic::error(
                Code::InvalidDate,
                location,
                "forecast goal due precedes the forecast origin",
            ));
        }
        let metric = if fi {
            GoalMetric::Invested
        } else {
            let (metric, location) = read("metric")?;
            match metric {
                Value::Name(name) if book.text(name) == "liquid" => GoalMetric::Liquid,
                Value::Name(name) if book.text(name) == "worth" => GoalMetric::Worth,
                Value::Name(name) if book.text(name) == "account" => GoalMetric::Account,
                Value::Name(name) if book.text(name) == "invested" => GoalMetric::Invested,
                _ => {
                    return Err(Diagnostic::error(
                        Code::WrongKind,
                        location,
                        "forecast goal metric needs liquid, worth, account or invested",
                    ));
                }
            }
        };
        let account = if book
            .property_at(definition.name, "account", origin)
            .is_some()
        {
            let (value, location) = read("account")?;
            match value {
                Value::Name(name) | Value::Subject(name)
                    if book
                        .definitions()
                        .get(&name)
                        .is_some_and(|definition| definition.sort == Sort::Account)
                        && book.is_a(name, "asset") =>
                {
                    Some(book.text(name).to_owned())
                }
                _ => {
                    return Err(Diagnostic::error(
                        Code::WrongKind,
                        location,
                        "account goal needs a selected asset account",
                    ));
                }
            }
        } else if metric == GoalMetric::Account {
            return Err(Diagnostic::error(
                Code::MissingRole,
                definition.location,
                "account goal needs a selected asset account",
            ));
        } else {
            None
        };
        let caption = book
            .property_at(definition.name, "name", origin)
            .and_then(|value| {
                let value = match value {
                    PropertyRef::Value(value) => value,
                    PropertyRef::Expression(id) => {
                        run.expression_value(book, origin, id, control).ok()?
                    }
                };
                match value {
                    Value::Text(name) => Some(book.text(name).to_owned()),
                    _ => None,
                }
            });
        Ok(GoalRow {
            name: book.text(definition.name).to_owned(),
            path: book
                .source(definition.location.file)
                .map_or("", Source::path)
                .to_owned(),
            caption,
            location: definition.location,
            anchor: definition.anchor,
            metric,
            account,
            withdrawal,
            planned_monthly,
            target: target.value,
            due,
            observed: None,
            first_observed: None,
            coverage: GoalCoverage::Horizon,
            attained: None,
            samples: None,
        })
    })();
    control.checkpoint()?;
    Ok(result)
}
