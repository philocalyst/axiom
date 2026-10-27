//! Source-owned intent observes the existing forecast; it never posts or reserves.
use super::*;
use crate::expr::{self, Constant, Environment, Value};
use axiom_syntax::{Cancelled, Control};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalMetric {
    Liquid,
    Worth,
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
    pub fn new(book: &Book, origin: Day, control: &impl Control) -> Self {
        let mut table = GoalTable::default();
        if !control.cancelled()
            && let Some(kind) = book.names().get_in(Namespace::Kind, "forecast-goal")
        {
            for definition in book.definitions().values() {
                if control.cancelled() {
                    break;
                }
                if definition.sort == Sort::Kind
                    || !book.is_a_sym(definition.name, kind)
                    || !book.active_at(definition.name, origin)
                {
                    continue;
                }
                match row(book, definition, origin, control) {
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
    ) {
        let mut offset = 0;
        for row in &mut self.table.rows {
            let hits = if row.metric == GoalMetric::Liquid {
                let start = offset;
                offset += self.paths;
                &mut self.hits[start..offset]
            } else {
                &mut [][..]
            };
            if day > row.due {
                continue;
            }
            let value = match row.metric {
                GoalMetric::Liquid => liquid,
                GoalMetric::Worth => worth,
            };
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
    definition: &Definition,
    origin: Day,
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
    let constant = Closed {
        inner: Constant(book),
        control,
    };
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
                PropertyRef::Expression(id) => book.expression(id).evaluate(&constant),
            }
            .map_err(|failure| {
                Diagnostic::error(Code::WrongKind, property.location, failure.to_string())
            })?;
            Ok((value, property.location))
        };
        let (value, location) = read("target")?;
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
        let (metric, location) = read("metric")?;
        let metric = match metric {
            Value::Name(name) if book.text(name) == "liquid" => GoalMetric::Liquid,
            Value::Name(name) if book.text(name) == "worth" => GoalMetric::Worth,
            _ => {
                return Err(Diagnostic::error(
                    Code::WrongKind,
                    location,
                    "forecast goal metric needs liquid or worth",
                ));
            }
        };
        let caption = book
            .property_at(definition.name, "name", origin)
            .and_then(|value| {
                let value = match value {
                    PropertyRef::Value(value) => value,
                    PropertyRef::Expression(id) => book.expression(id).evaluate(&constant).ok()?,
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

/// The existing evaluator checks Environment::cancelled at each parsed node.
struct Closed<'a, C> {
    inner: Constant<'a>,
    control: &'a C,
}
impl<C: Control> Environment for Closed<'_, C> {
    fn cancelled(&self) -> bool {
        self.control.cancelled()
    }
    fn lookup(&self, text: &str, role: expr::NameRole) -> Result<Option<Value>, expr::Error> {
        self.inner.lookup(text, role)
    }
    fn call(&self, callee: expr::Callee<'_>, args: &[Value]) -> Result<Value, expr::Error> {
        self.inner.call(callee, args)
    }
    fn symbol(&self, text: &str) -> Option<Sym> {
        self.inner.symbol(text)
    }
    fn is_a(&self, name: Sym, kind: Sym) -> bool {
        self.inner.is_a(name, kind)
    }
}
