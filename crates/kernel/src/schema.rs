//! Kinds declare slots rather than arbitrary metadata keys. Validation happens
//! once after linking, and inherited slots can be narrowed but never widened.
use crate::{
    Day,
    model::*,
    scalar::{Span as CalendarSpan, decimal},
};
use std::collections::BTreeMap;
#[derive(Clone, Debug, PartialEq)]
pub enum Range {
    Number,
    Percent,
    Amount(Option<Sym>),
    Dimension(crate::dimension::Dim<Sym>),
    Date,
    Span,
    Text,
    Bool,
    Kinds(Vec<Sym>),
    Words(Vec<Sym>),
    Thing,
    Unit,
    Purpose,
    Kind,
}
impl Range {
    pub fn dimension(&self) -> Option<crate::dimension::Dim<Sym>> {
        use crate::dimension::Dim;
        match self {
            Self::Number | Self::Percent => Some(Dim::Number),
            Self::Amount(Some(unit)) => Some(Dim::Of(*unit)),
            Self::Amount(None) => Some(Dim::Any),
            Self::Dimension(dim) => Some(*dim),
            _ => None,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Slot {
    pub name: Sym,
    pub range: Range,
    pub min: usize,
    pub max: Option<usize>,
    pub location: Location,
}
/// One named-field selection serves execution and static property facts.
/// Fallback retains ordinary property lookup for an inapplicable intrinsic;
/// static analysis cannot assume that spelling remains ordinary on subkinds.
#[derive(Clone, Copy)]
pub(crate) enum NamedField {
    Inventory { basis: bool, debt: bool },
    Owner(Sym),
    Kind(Sym),
    Age,
    Parts,
    Property,
    Fallback,
}
pub(crate) fn named_field(book: &Book, target: Sym, field: &str) -> NamedField {
    use NamedField::*;
    let sort = book.definitions.get(&target).map(|d| d.sort);
    let entity = sort == Some(Sort::Entity);
    let place = matches!(sort, Some(Sort::Account | Sort::Gauge)) || book.is_loan(target);
    match field {
        "balance" | "basis" if place || entity => Inventory {
            basis: field == "basis",
            debt: place && book.is_debt(target),
        },
        "owner" if place || entity => Owner(if entity { target } else { book.owner(target) }),
        "kind"
            if matches!(
                sort,
                Some(Sort::Account | Sort::Gauge | Sort::Entity | Sort::Commodity | Sort::Measure)
            ) =>
        {
            Kind(book.definitions[&target].kind)
        }
        "age" if entity => Age,
        "parts" if sort == Some(Sort::Asset) => Parts,
        "balance" | "basis" | "owner" | "kind" | "age" | "parts" => Fallback,
        _ => Property,
    }
}
pub fn validate(book: &Book) -> Vec<Diagnostic> {
    validate_missing(book, &[])
}
pub(crate) fn validate_missing(book: &Book, attempted: &[(Sym, Sym)]) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for definition in book
        .definitions
        .values()
        .filter(|d| d.anchor != Anchor::default())
    {
        for slot in &definition.slots {
            use crate::dimension::Dim;
            let known = |unit| book.commodities.contains_key(&unit);
            let valid = match slot.range.dimension() {
                Some(Dim::Of(unit) | Dim::Rate(unit, _)) => known(unit),
                Some(Dim::Per(unit, per)) => known(unit) && known(per),
                _ => true,
            };
            if !valid {
                diagnostics.push(Diagnostic::error(
                    Code::UnitMismatch,
                    slot.location,
                    "a slot dimension needs declared commodities",
                ));
            }
        }
        if matches!(definition.sort, Sort::Account | Sort::Asset) {
            let allowed: Vec<_> = book
                .property(definition.kind, "owner")
                .into_iter()
                .flat_map(|range| range.split([' ', ',', '|']))
                .filter_map(|kind| book.names.get_in(Namespace::Kind, kind))
                .collect();
            if !allowed.is_empty()
                && let Some(property) = book
                    .names
                    .get_in(Namespace::Value, "owner")
                    .and_then(|owner| book.own_property(definition.name, owner))
            {
                for word in book
                    .expression_text(property.value)
                    .split(',')
                    .filter_map(|word| word.split_whitespace().next())
                {
                    if let Some(owner) = book.names.get_in(Namespace::Value, word)
                        && !allowed
                            .iter()
                            .any(|&kind| book.is_a(owner, book.text(kind)))
                    {
                        diagnostics.push(Diagnostic::error(
                            Code::WrongKind,
                            property.location,
                            format!(
                                "`{word}` cannot own an account of kind `{}`",
                                book.text(definition.kind)
                            ),
                        ));
                    }
                }
            }
        }
        let mut slots = BTreeMap::<Sym, &Slot>::new();
        let mut current = Some(definition.name);
        for _ in 0..=book.definitions.len() {
            let Some(name) = current else {
                break;
            };
            let Some(d) = book.definitions.get(&name) else {
                break;
            };
            for slot in &d.slots {
                if let Some(child) = slots.get(&slot.name) {
                    if !narrows(book, child, slot) {
                        diagnostics.push(Diagnostic::error(
                            Code::WrongKind,
                            child.location,
                            format!(
                                "slot `{}` widens its inherited range or cardinality",
                                book.text(slot.name)
                            ),
                        ));
                    }
                } else {
                    slots.insert(slot.name, slot);
                }
            }
            current = (d.kind != Sym(0)).then_some(d.kind);
        }
        for slot in slots.values() {
            let property = book.property_record(definition.name, slot.name);
            if property.is_none()
                && slot.min > 0
                && definition.sort != Sort::Kind
                && !attempted.contains(&(definition.name, slot.name))
            {
                diagnostics.push(Diagnostic::error(
                    Code::MissingRole,
                    definition.location,
                    format!(
                        "{} needs `{}` with range {:?}",
                        book.text(definition.name),
                        book.text(slot.name),
                        slot.range
                    ),
                ));
                continue;
            }
            let Some(property) = property else {
                continue;
            };
            let value = book.expression_text(property.value);
            let wrong_kind = |value: &str| {
                Diagnostic::error(
                    Code::WrongKind,
                    book.own_property(definition.name, slot.name)
                        .map_or(definition.location, |p| p.location),
                    format!(
                        "`{value}` does not satisfy slot `{}` ({:?})",
                        book.text(slot.name),
                        slot.range
                    ),
                )
            };
            let arguments = match book.arguments(property.value) {
                Ok(arguments) => arguments,
                Err(_) => {
                    diagnostics.push(wrong_kind(value));
                    continue;
                }
            };
            let values = arguments.comma_values();
            let value_count = values.clone().count();
            if value_count < slot.min || slot.max.is_some_and(|max| value_count > max) {
                diagnostics.push(Diagnostic::error(
                    Code::WrongKind,
                    definition.location,
                    format!(
                        "{} expects {}..{:?} values",
                        book.text(slot.name),
                        slot.min,
                        slot.max
                    ),
                ));
            }
            for (value, atom) in values {
                if !atom.is_some_and(|word| literal(book, &slot.range, word).is_some())
                    && !accepts(book, &slot.range, value)
                {
                    diagnostics.push(wrong_kind(value));
                }
            }
        }
    }
    diagnostics
}
fn narrows(book: &Book, child: &Slot, parent: &Slot) -> bool {
    if child.min < parent.min
        || parent
            .max
            .is_some_and(|max| child.max.is_none_or(|n| n > max))
    {
        return false;
    }
    match (&child.range, &parent.range) {
        (Range::Kinds(child), Range::Kinds(parent)) => child
            .iter()
            .all(|&c| parent.iter().any(|&p| book.is_a(c, book.text(p)))),
        (Range::Words(child), Range::Words(parent)) => child.iter().all(|c| parent.contains(c)),
        (a, b) => a == b,
    }
}
pub(crate) fn literal(book: &Book, range: &Range, word: &str) -> Option<crate::expr::Value> {
    use crate::expr::Value;
    match range {
        Range::Bool if matches!(word, "true" | "false") => Some(Value::Bool(word == "true")),
        Range::Words(words) => words
            .iter()
            .copied()
            .find(|&name| book.text(name) == word)
            .map(Value::Name),
        _ => None,
    }
}
fn grouped_literal(book: &Book, range: &Range, id: ExprId) -> bool {
    if !matches!(range, Range::Bool | Range::Words(_)) {
        return false;
    }
    let Ok(arguments) = book.arguments(id) else {
        return false;
    };
    let mut args = arguments.iter();
    let Some(argument) = args.next() else {
        return false;
    };
    args.next().is_none()
        && argument
            .atom_name()
            .is_some_and(|word| literal(book, range, word).is_some())
}

fn accepts(book: &Book, range: &Range, value: &str) -> bool {
    match range {
        Range::Dimension(_) => crate::expr::Value::parse_scalar(value).is_ok(),
        Range::Number => decimal(value).is_ok(),
        Range::Percent => value.ends_with('%') && decimal(value).is_ok(),
        Range::Date => value.parse::<Day>().is_ok(),
        Range::Span => CalendarSpan::parse(value).is_some(),
        Range::Text => serde_json::from_str::<String>(value).is_ok(),
        Range::Bool | Range::Words(_) => literal(book, range, value).is_some(),
        Range::Amount(unit) => {
            if unit.is_some() && crate::expr::Value::parse_scalar(value).is_ok() {
                return true;
            }
            let mut words = value.split_whitespace();
            let number = words.next().is_some_and(|v| decimal(v).is_ok());
            let found = words.next().and_then(|s| book.names.get(s));
            number
                && found.is_some_and(|s| {
                    book.commodities.contains_key(&s) && unit.is_none_or(|u| u == s)
                })
                && words.next().is_none()
        }
        Range::Kinds(kinds) => value
            .split_whitespace()
            .next()
            .and_then(|s| book.names.get_in(Namespace::Value, s))
            .is_some_and(|name| kinds.iter().any(|kind| book.is_a(name, book.text(*kind)))),
        Range::Thing => book
            .names
            .get_in(Namespace::Value, value)
            .is_some_and(|s| book.definitions.contains_key(&s)),
        Range::Unit => book
            .names
            .get(value)
            .is_some_and(|s| book.commodities.contains_key(&s)),
        Range::Purpose => book
            .names
            .get_in(Namespace::Purpose, value.trim_start_matches('#'))
            .is_some(),
        Range::Kind => book.names.get_in(Namespace::Kind, value).is_some(),
    }
}

/// Resolve the most specific slot without allocating an inherited schema map.
pub(crate) fn slot(book: &Book, subject: Sym, property: Sym) -> Option<&Slot> {
    let mut current = subject;
    for _ in 0..=book.definitions.len() {
        let definition = book.definitions.get(&current)?;
        if let Some(slot) = definition.slots.iter().find(|slot| slot.name == property) {
            return Some(slot);
        }
        if definition.kind == current || definition.kind == Sym(0) {
            break;
        }
        current = definition.kind;
    }
    None
}
pub(crate) fn accepts_term(book: &Book, range: &Range, term: &Term) -> bool {
    use crate::expr::Value;
    match term {
        Term::Expression(id) => {
            grouped_literal(book, range, *id) || accepts(book, range, book.expression_text(*id))
        }
        Term::Value(Value::Scalar(_)) => matches!(
            range,
            Range::Number | Range::Percent | Range::Amount(Some(_)) | Range::Dimension(_)
        ),
        Term::Value(Value::Number(_, unit, _)) => match range {
            Range::Amount(expected) => {
                book.commodities.contains_key(unit)
                    && expected.is_none_or(|expected| expected == *unit)
            }
            _ => false,
        },
        Term::Value(Value::Date(_)) => matches!(range, Range::Date),
        Term::Value(Value::Bool(_)) => matches!(range, Range::Bool),
        Term::Value(Value::Text(_)) => matches!(range, Range::Text),
        Term::Value(Value::Duration(_)) => matches!(range, Range::Span),
        Term::Value(
            Value::Flow
            | Value::Age { .. }
            | Value::Schedule { .. }
            | Value::Per(..)
            | Value::Rate(..)
            | Value::Any(..),
        ) => false,
        Term::Value(Value::Name(name) | Value::Subject(name) | Value::Unit(name, _)) => {
            accepts(book, range, book.text(*name))
        }
        Term::Value(Value::Zero) => matches!(range, Range::Amount(_) | Range::Dimension(_)),
        Term::Value(Value::Empty | Value::Place(_) | Value::UnknownAmount(_)) => false,
    }
}
