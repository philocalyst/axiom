//! Configured source amounts; ordinary contracts remain the only cashflow engine.
use super::*;
use crate::expr::Value;

pub(super) fn report<'a>(
    snapshot: &'a Snapshot,
    run: &Run,
    at: Day,
    matches: impl Fn(Sym) -> bool,
) -> Table<'a> {
    let book = snapshot.book();
    let mut table = Table::new(
        snapshot,
        "Spend / Keep",
        &[
            "Name",
            "Caption",
            "Lane",
            "Monthly",
            "Account",
            "Counterparty",
            "Starts",
            "Ends",
            "Policy",
            "Threshold",
            "Floor",
            "Security",
        ],
    );
    let mut totals = Some([Money::ZERO; 4]);
    table.push(
        [
            Cell::Empty,
            "Base currency".into(),
            "unit".into(),
            amount(book, Quantity::new(Money::ZERO, book.base())),
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
            Cell::Empty,
        ],
        None,
        None,
    );
    for definition in book.definitions().values().filter(|definition| {
        definition.sort == Sort::Entity
            && book.is_a(definition.name, "forecast-plan-line")
            && matches(definition.name)
    }) {
        let read = |key: &str| {
            let property = book
                .property_at_source(definition.name, key, at)
                .ok_or_else(|| {
                    Diagnostic::error(
                        Code::MissingRole,
                        definition.location,
                        format!("plan line needs `{key}`"),
                    )
                })?;
            match property.value {
                PropertyRef::Value(value) => Ok(value),
                PropertyRef::Expression(id) => run
                    .expression_value(book, at, id, axiom_syntax::Never)
                    .map_err(|error| {
                        Diagnostic::error(Code::InvalidAmount, property.location, error.to_string())
                    }),
            }
        };
        let row = (|| {
            let lane = read("lane")?;
            let Value::Name(lane) = lane else {
                return Err(Diagnostic::error(
                    Code::WrongKind,
                    definition.location,
                    "plan lane needs income, spend, keep or match",
                ));
            };
            let index = ["income", "spend", "keep", "match"]
                .iter()
                .position(|&name| name == book.text(lane))
                .ok_or_else(|| {
                    Diagnostic::error(Code::WrongKind, definition.location, "unknown plan lane")
                })?;
            let quantity = read("monthly")?
                .quantity(book.base(), book.precision(book.base()) as u8)
                .map_err(|error| {
                    Diagnostic::error(Code::InvalidAmount, definition.location, error.to_string())
                })?;
            if quantity.unit != book.base() || quantity.value < Money::ZERO {
                return Err(Diagnostic::error(
                    Code::InvalidAmount,
                    definition.location,
                    "configured monthly amount needs a nonnegative base-currency amount",
                ));
            }
            let contract = book
                .promises()
                .iter()
                .find(|contract| {
                    book.text(contract.name).strip_suffix("/payment")
                        == Some(book.text(definition.name))
                })
                .ok_or_else(|| {
                    Diagnostic::error(
                        Code::MissingRole,
                        definition.location,
                        "plan line needs an ordinary contract named <line>/payment",
                    )
                })?;
            let caption = match read("name").ok() {
                Some(Value::Text(caption)) => book.text(caption),
                _ => book.text(definition.name),
            };
            let holding = book
                .promises()
                .streams(contract)
                .next()
                .map(|(_, stream)| stream.header.holding);
            let policy = match read("policy")? {
                Value::Name(policy) => book.text(policy),
                _ => "fixed",
            };
            let limit = |key| -> Result<_, Diagnostic> {
                let value = read(key)?
                    .quantity(book.base(), book.precision(book.base()) as u8)
                    .map_err(|error| {
                        Diagnostic::error(
                            Code::InvalidAmount,
                            definition.location,
                            error.to_string(),
                        )
                    })?;
                if value.unit != book.base() || value.value < Money::ZERO {
                    return Err(Diagnostic::error(
                        Code::InvalidAmount,
                        definition.location,
                        "routing needs nonnegative base-currency amounts",
                    ));
                }
                Ok(value)
            };
            let threshold = (policy == "emergency")
                .then(|| limit("threshold"))
                .transpose()?;
            let floor = (policy != "fixed").then(|| limit("floor")).transpose()?;
            let security = match read("security").ok() {
                Some(Value::Name(name) | Value::Unit(name, _)) => Some(name),
                _ => None,
            };
            Ok((
                index, quantity, caption, contract, holding, policy, threshold, floor, security,
            ))
        })();
        match row {
            Ok((
                index,
                quantity,
                caption,
                contract,
                holding,
                policy,
                threshold,
                floor,
                security,
            )) => {
                if let Some(values) = &mut totals {
                    if let Some(total) = values[index].checked_add(quantity.value) {
                        values[index] = total;
                    } else {
                        totals = None;
                        table
                            .diagnostics
                            .push(report_error(Code::Overflow, definition.location));
                    }
                }
                table.push(
                    [
                        text(book, definition.name),
                        caption.into(),
                        ["income", "spend", "keep", "match"][index].into(),
                        amount(book, quantity),
                        holding.map_or(Cell::Empty, |name| text(book, name)),
                        text(book, contract.party),
                        date(contract.start),
                        date(contract.end),
                        policy.into(),
                        threshold.map_or(Cell::Empty, |quantity| amount(book, quantity)),
                        floor.map_or(Cell::Empty, |quantity| amount(book, quantity)),
                        security.map_or(Cell::Empty, |security| text(book, security)),
                    ],
                    Some(definition.anchor),
                    Some(definition.location),
                );
            }
            Err(error) => {
                totals = None;
                table.diagnostics.push(error);
            }
        }
    }
    if let Some([income, spend, keep, matched]) = totals {
        let residual = income
            .checked_sub(spend)
            .and_then(|value| value.checked_sub(keep));
        for (caption, value) in [
            ("Income", Some(income)),
            ("Spend", Some(spend)),
            ("Keep amounts / caps", Some(keep)),
            ("External match", Some(matched)),
            ("Unassigned before routing", residual),
        ] {
            if value.is_none() {
                table
                    .diagnostics
                    .push(report_error(Code::Overflow, Location::default()));
            }
            table.push(
                [
                    Cell::Empty,
                    caption.into(),
                    "summary".into(),
                    value.map_or(Cell::Empty, |value| {
                        amount(book, Quantity::new(value, book.base()))
                    }),
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                    Cell::Empty,
                ],
                None,
                None,
            );
        }
    }
    for definition in book.definitions().values().filter(|definition| {
        definition.sort == Sort::Commodity
            && book.is_a(definition.name, "security")
            && matches(definition.name)
    }) {
        let rate = match book.property(definition.name, "grows") {
            None => Some(Money::ZERO),
            Some(text) => text
                .strip_suffix(" yearly")
                .and_then(|text| crate::scalar::decimal(text.trim()).ok()),
        }
        .and_then(|rate| rate.checked_mul(Money::from(100)));
        let own = book
            .properties(definition.name)
            .find(|(key, _)| book.text(*key) == "grows")
            .map(|(_, property)| property.location);
        if rate.is_none() {
            table.diagnostics.push(Diagnostic::error(
                Code::InvalidAmount,
                own.unwrap_or(definition.location),
                "security growth needs an authored yearly percentage",
            ));
        }
        table.push(
            [
                text(book, definition.name),
                book.text(definition.name).into(),
                "growth".into(),
                rate.map_or(Cell::Empty, |value| Cell::Amount {
                    value,
                    unit: "%".into(),
                }),
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
                if own.is_some() {
                    "growth-present"
                } else {
                    "growth-new"
                }
                .into(),
                Cell::Empty,
                Cell::Empty,
                Cell::Empty,
            ],
            Some(definition.anchor),
            Some(own.unwrap_or(definition.location)),
        );
    }
    table
}
