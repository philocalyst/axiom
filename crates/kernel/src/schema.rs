//! Kinds declare slots rather than arbitrary metadata keys. Validation happens
//! once after linking, and inherited slots can be narrowed but never widened.
use crate::{Day, model::*};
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
/// The four counts the slot grammar can declare. Arbitrary or contradictory
/// integer bounds cannot enter the schema representation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cardinality {
    One,
    Optional,
    Some,
    Many,
}
impl Cardinality {
    pub const fn min(self) -> usize {
        match self {
            Self::One | Self::Some => 1,
            Self::Optional | Self::Many => 0,
        }
    }
    pub const fn max(self) -> Option<usize> {
        match self {
            Self::One | Self::Optional => Some(1),
            Self::Some | Self::Many => None,
        }
    }
    pub const fn repeating(self) -> bool {
        matches!(self, Self::Some | Self::Many)
    }
    pub const fn accepts(self, count: usize) -> bool {
        count >= self.min() && (self.repeating() || count <= 1)
    }
    pub const fn narrows(self, parent: Self) -> bool {
        self.min() >= parent.min() && (parent.repeating() || !self.repeating())
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weight {
    pub name: Sym,
    pub unit: Option<Sym>,
}
#[derive(Clone, Debug)]
pub struct Slot {
    pub name: Sym,
    pub range: Range,
    pub cardinality: Cardinality,
    pub weight: Option<Weight>,
    pub location: Location,
}
impl Slot {
    pub const fn min(&self) -> usize {
        self.cardinality.min()
    }
    pub const fn max(&self) -> Option<usize> {
        self.cardinality.max()
    }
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
            let valid = slot
                .weight
                .is_none_or(|weight| weight.unit.is_none_or(known))
                && match slot.range.dimension() {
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
                for argument in book
                    .arguments(property.value)
                    .ok()
                    .into_iter()
                    .flat_map(|arguments| arguments.iter())
                {
                    let Some(word) = argument.atom_name() else {
                        continue;
                    };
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
            let property = book.property_records(definition.name, slot.name);
            if property.is_none()
                && slot.cardinality.min() > 0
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
            match records_filling(book, slot, property, Day::MIN) {
                Ok(values) => {
                    for value in values {
                        if let Err(error) = value {
                            diagnostics.push(error);
                        }
                    }
                }
                Err(error) => diagnostics.push(error),
            }
        }
    }
    diagnostics
}
fn narrows(book: &Book, child: &Slot, parent: &Slot) -> bool {
    if parent.weight.is_some() && child.weight != parent.weight {
        return false;
    }
    if !child.cardinality.narrows(parent.cardinality) {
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
fn accepts_value(book: &Book, range: &Range, value: crate::expr::Value) -> bool {
    use crate::expr::Value;
    match (range, value) {
        (
            Range::Number | Range::Percent | Range::Amount(Some(_)) | Range::Dimension(_),
            Value::Scalar(_),
        ) => true,
        (Range::Amount(unit), Value::Number(_, found, _)) => {
            book.commodities.contains_key(&found) && unit.is_none_or(|unit| unit == found)
        }
        (Range::Dimension(_), Value::Zero) => true,
        (Range::Dimension(expected), value) => value.dimension() == Some(*expected),
        (Range::Date, Value::Date(_))
        | (Range::Span, Value::Duration(_))
        | (Range::Text, Value::Text(_))
        | (Range::Bool, Value::Bool(_)) => true,
        (Range::Amount(_), Value::Zero) => true,
        (_, Value::Name(name) | Value::Subject(name) | Value::Unit(name, _)) => match range {
            Range::Kinds(kinds) => kinds.iter().any(|kind| book.is_a(name, book.text(*kind))),
            Range::Words(words) => words.contains(&name),
            Range::Thing => book.definitions.contains_key(&name),
            Range::Unit => book.commodities.contains_key(&name),
            Range::Kind => book
                .names
                .get_in(Namespace::Kind, book.text(name))
                .is_some(),
            Range::Purpose => book
                .names
                .get_in(Namespace::Purpose, book.text(name).trim_start_matches('#'))
                .is_some(),
            _ => false,
        },
        _ => false,
    }
}

/// One canonical property value, and its weight when the slot declares one.
/// Generic weights carry no financial ownership or normalization semantics.
#[derive(Clone, Copy, Debug)]
pub struct FilledValue {
    pub value: crate::expr::Value,
    pub weight: Option<crate::expr::Value>,
    pub location: Location,
}
#[derive(Clone)]
enum Given<'a> {
    Arguments(crate::expr::Arguments<'a>),
    Rows(&'a [PropertyRow]),
    Value(crate::expr::Value),
}
/// A borrowed filling over the existing expression roots. No parsed values,
/// secondary syntax tree or persistent index are stored alongside the Book.
#[derive(Clone)]
pub struct Filling<'a> {
    book: &'a Book,
    slot: &'a Slot,
    given: Given<'a>,
    location: Location,
    day: Day,
    next: usize,
    count: usize,
    row: usize,
    root: usize,
}
impl Iterator for Filling<'_> {
    type Item = Result<FilledValue, Diagnostic>;
    fn next(&mut self) -> Option<Self::Item> {
        if self.next == self.count {
            return None;
        }
        let index = self.next;
        self.next += 1;
        let width = 1 + usize::from(self.slot.weight.is_some());
        let (arguments, location, root) = match self.given {
            Given::Value(value) => {
                return Some(Ok(FilledValue {
                    value,
                    weight: None,
                    location: self.location,
                }));
            }
            Given::Arguments(arguments) => (arguments, self.location, index * width),
            Given::Rows(rows) => loop {
                let record = &rows[self.row].record;
                let arguments = self
                    .book
                    .arguments(record.value)
                    .expect("row formation checked by constructor");
                if self.root < arguments.len() {
                    if self.root == 0 {
                        self.location = value_location(self.book, record.value, record.location);
                    }
                    let root = self.root;
                    self.root += width;
                    break (arguments, self.location, root);
                }
                self.row += 1;
                self.root = 0;
            },
        };
        let argument = arguments.get(root).unwrap();
        let at = relative(location, argument.span());
        let result = read_value(self.book, &self.slot.range, argument, self.day)
            .ok_or_else(|| {
                Diagnostic::error(
                    Code::WrongKind,
                    at,
                    format!(
                        "`{}` does not satisfy slot `{}` ({:?})",
                        argument.text(),
                        self.book.text(self.slot.name),
                        self.slot.range
                    ),
                )
            })
            .and_then(|value| {
                let weight = if let Some(weight) = self.slot.weight {
                    let argument = arguments.get(root + 1).unwrap();
                    let measured =
                        argument
                            .literal(self.book)
                            .filter(|value| match (value, weight.unit) {
                                (crate::expr::Value::Scalar(rate), None) => {
                                    *rate >= crate::expr::Scalar::from_integer(0)
                                }
                                (crate::expr::Value::Number(amount, unit, _), Some(expected)) => {
                                    *unit == expected && *amount >= crate::scalar::Money::ZERO
                                }
                                _ => false,
                            });
                    Some(measured.ok_or_else(|| {
                        Diagnostic::error(
                            Code::WrongKind,
                            relative(location, argument.span()),
                            weight.unit.map_or_else(
                                || {
                                    format!(
                                        "`{}` needs a nonnegative scalar weight",
                                        self.book.text(self.slot.name)
                                    )
                                },
                                |unit| {
                                    format!(
                                        "`{}` needs a nonnegative weight in {}",
                                        self.book.text(self.slot.name),
                                        self.book.text(unit)
                                    )
                                },
                            ),
                        )
                    })?)
                } else {
                    None
                };
                Ok(FilledValue {
                    value,
                    weight,
                    location: at,
                })
            });
        Some(result)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.count - self.next;
        (remaining, Some(remaining))
    }
}
impl ExactSizeIterator for Filling<'_> {}
fn relative(location: Location, span: crate::Span) -> Location {
    Location {
        file: location.file,
        span: crate::Span {
            start: location.span.start + span.start,
            end: location.span.start + span.end,
        },
    }
}
/// Relocate through the actual use, including interned text written in another
/// file. Property locations cover the line; expression spans begin at its value.
pub(crate) fn value_location(book: &Book, id: ExprId, location: Location) -> Location {
    let Some(source) = book.source(location.file) else {
        return location;
    };
    let text = book.expression_text(id);
    let Ok(length) = u32::try_from(text.len()) else {
        return location;
    };
    let document = source.document();
    let first = document
        .lexemes
        .partition_point(|token| token.span.start < location.span.start);
    let end = document
        .lexemes
        .partition_point(|token| token.span.end <= location.span.end);
    if first >= end {
        return location;
    }
    let tokens = &document.lexemes[first..end];
    for token in tokens.iter().rev() {
        let Some(start) = token.span.end.checked_sub(length) else {
            continue;
        };
        if start < location.span.start
            || tokens
                .binary_search_by_key(&start, |token| token.span.start)
                .is_err()
        {
            continue;
        }
        let span = crate::Span {
            start,
            end: token.span.end,
        };
        if source.text().get(span.range()) == Some(text) {
            return Location {
                file: location.file,
                span,
            };
        }
    }
    location
}
pub(crate) fn filling<'a>(
    book: &'a Book,
    slot: &'a Slot,
    value: PropertyRef,
    location: Location,
    day: Day,
) -> Result<Filling<'a>, Diagnostic> {
    let (given, location, roots) = match value {
        PropertyRef::Expression(id) => {
            let at = value_location(book, id, location);
            let arguments = book
                .arguments(id)
                .map_err(|error| Diagnostic::error(Code::WrongKind, at, error.to_string()))?;
            (Given::Arguments(arguments), at, arguments.len())
        }
        PropertyRef::Value(value) => {
            let value = match (value, &slot.range) {
                (crate::expr::Value::Name(name), Range::Kind) => book
                    .names
                    .get_in(Namespace::Kind, book.text(name))
                    .map(crate::expr::Value::Name)
                    .unwrap_or(value),
                (crate::expr::Value::Name(name), Range::Purpose) => book
                    .names
                    .get_in(Namespace::Purpose, book.text(name).trim_start_matches('#'))
                    .map(crate::expr::Value::Name)
                    .unwrap_or(value),
                _ => value,
            };
            if slot.weight.is_some() || !accepts_value(book, &slot.range, value) {
                return Err(Diagnostic::error(
                    Code::WrongKind,
                    location,
                    "changed value does not satisfy its slot",
                ));
            }
            (Given::Value(value), location, 1)
        }
    };
    let width = 1 + usize::from(slot.weight.is_some());
    if !roots.is_multiple_of(width) {
        let Given::Arguments(arguments) = given else {
            unreachable!()
        };
        return Err(Diagnostic::error(
            Code::WrongKind,
            relative(location, arguments.get(roots - 1).unwrap().span()),
            format!(
                "`{}` is weighed by {}, and this value has no weight",
                book.text(slot.name),
                book.text(slot.weight.unwrap().name)
            ),
        ));
    }
    let count = roots / width;
    if !slot.cardinality.accepts(count) {
        return Err(Diagnostic::error(
            Code::WrongKind,
            location,
            format!(
                "{} expects {}..{:?} values",
                book.text(slot.name),
                slot.min(),
                slot.max()
            ),
        ));
    }
    Ok(Filling {
        book,
        slot,
        given,
        location,
        day,
        next: 0,
        count,
        row: 0,
        root: 0,
    })
}
pub(crate) fn records_filling<'a>(
    book: &'a Book,
    slot: &'a Slot,
    rows: &'a [PropertyRow],
    day: Day,
) -> Result<Filling<'a>, Diagnostic> {
    let mut count = 0usize;
    for row in rows {
        let parsed = filling(
            book,
            slot,
            PropertyRef::Expression(row.record.value),
            row.record.location,
            day,
        )?;
        count = count.checked_add(parsed.len()).ok_or_else(|| {
            Diagnostic::error(
                Code::Overflow,
                row.record.location,
                "property filling exceeds addressable source values",
            )
        })?;
    }
    // Each row is a complete filling of this same repeating slot. Single slots
    // have already retained their last authored row during normalization.
    let location = rows
        .first()
        .map_or(slot.location, |row| row.record.location);
    if !slot.cardinality.accepts(count) {
        return Err(Diagnostic::error(
            Code::WrongKind,
            location,
            format!(
                "{} expects {}..{:?} values",
                book.text(slot.name),
                slot.min(),
                slot.max()
            ),
        ));
    }
    Ok(Filling {
        book,
        slot,
        given: Given::Rows(rows),
        location,
        day,
        next: 0,
        count,
        row: 0,
        root: 0,
    })
}
fn read_value(
    book: &Book,
    range: &Range,
    argument: crate::expr::ArgumentView<'_>,
    day: Day,
) -> Option<crate::expr::Value> {
    use crate::expr::Value;
    if let Some(word) = argument.atom_name() {
        if let Some(value) = literal(book, range, word) {
            return Some(value);
        }
        let name = match range {
            Range::Kinds(_) | Range::Thing => book.bound_name(word, Some(day)).ok().flatten(),
            Range::Kind => book.names.get_in(Namespace::Kind, word),
            Range::Purpose => book
                .names
                .get_in(Namespace::Purpose, word.trim_start_matches('#')),
            Range::Unit => book.names.get_in(Namespace::Value, word),
            _ => None,
        };
        if let Some(name) = name {
            let valid = match range {
                Range::Kinds(kinds) => kinds.iter().any(|kind| book.is_a(name, book.text(*kind))),
                Range::Thing => book.definitions.contains_key(&name),
                Range::Kind | Range::Purpose => true,
                Range::Unit => book.commodities.contains_key(&name),
                _ => false,
            };
            if valid {
                return Some(if matches!(range, Range::Unit) {
                    Value::unit_value(name, book.precision(name) as u8)
                } else {
                    Value::Name(name)
                });
            }
        }
    }
    let value = argument.literal(book)?;
    accepts_value(book, range, value).then_some(value)
}
impl Book {
    /// Read the effective inherited or dated filling with the slot's range,
    /// multiplicity and weight semantics, borrowing the canonical roots.
    pub fn filling_at(
        &self,
        subject: Sym,
        property: &str,
        day: Day,
    ) -> Result<Option<Filling<'_>>, Diagnostic> {
        let Some(key) = self.names.get(property) else {
            return Ok(None);
        };
        let Some(slot) = slot(self, subject, key) else {
            return Ok(None);
        };
        let mut current = subject;
        for _ in 0..=self.definitions.len() {
            if let Some(layer) = self
                .terms
                .get(&(current, key))
                .and_then(|field| field.run_at(day).1)
            {
                let value = match layer.value {
                    Term::Value(value) => PropertyRef::Value(value),
                    Term::Expression(id) => PropertyRef::Expression(id),
                };
                return filling(self, slot, value, layer.location, day).map(Some);
            }
            let Some(definition) = self.definitions.get(&current) else {
                break;
            };
            let rows = definition.own_property_rows(&self.properties, key);
            if !rows.is_empty() {
                return records_filling(self, slot, rows, day).map(Some);
            }
            if definition.kind == current || definition.kind == Sym(0) {
                break;
            }
            current = definition.kind;
        }
        Ok(None)
    }
}
