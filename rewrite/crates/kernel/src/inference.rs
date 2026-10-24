//! Sparse incidence equations, only for explicitly unknown amounts. Normal books
//! never enter this module. Exact rational elimination cannot turn a cycle into
//! an invented balancing entry; a free variable remains a diagnostic.
use crate::ledger::{Controls, Payment};
use crate::linear::{Equation, add_term, rational};
use crate::{Action, Book, Code, Day, Diagnostic, Event, Gap, Keeps, Mode, Money, Quantity, Sym};
use num_bigint::BigInt;
use num_rational::BigRational as Rational;
use std::{collections::BTreeMap, ops::Range, sync::Arc};
/// An authored program with immutable replacements for successfully solved holes.
/// Unchanged and unresolved events stay borrowed; clones share only the sparse block.
#[derive(Clone, Debug)]
pub struct ResolvedProgram<'a> {
    authored: &'a [Event],
    replacements: Option<Arc<[Replacement]>>,
}
#[derive(Debug)]
struct Replacement {
    index: usize,
    event: Event,
}
impl ResolvedProgram<'_> {
    pub fn len(&self) -> usize {
        self.authored.len()
    }
    pub fn is_empty(&self) -> bool {
        self.authored.is_empty()
    }
    pub fn solved(&self) -> impl ExactSizeIterator<Item = (usize, &Event)> {
        self.replacements
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .map(|replacement| (replacement.index, &replacement.event))
    }
    pub fn get(&self, index: usize) -> Option<&Event> {
        let original = self.authored.get(index)?;
        let replacements = self.replacements.as_deref().unwrap_or(&[]);
        Some(
            replacements
                .binary_search_by_key(&index, |replacement| replacement.index)
                .map_or(original, |at| &replacements[at].event),
        )
    }
    pub fn iter(&self) -> Events<'_> {
        self.iter_range(0..self.len())
    }
    /// Start directly at the requested suffix, without walking a historical prefix.
    pub fn iter_range(&self, range: Range<usize>) -> Events<'_> {
        let replacements = self.replacements.as_deref().unwrap_or(&[]);
        let first = replacements.partition_point(|replacement| replacement.index < range.start);
        let last = replacements.partition_point(|replacement| replacement.index < range.end);
        Events {
            authored: self.authored[range.clone()].iter().enumerate(),
            replacements: replacements[first..last].iter(),
            offset: range.start,
        }
    }
    pub(crate) fn has_replacements(&self) -> bool {
        self.replacements.is_some()
    }
}
/// A zero-allocation, ordered view yielding the canonical event references.
#[derive(Clone)]
pub struct Events<'a> {
    authored: std::iter::Enumerate<std::slice::Iter<'a, Event>>,
    replacements: std::slice::Iter<'a, Replacement>,
    offset: usize,
}
impl<'a> Iterator for Events<'a> {
    type Item = &'a Event;
    fn next(&mut self) -> Option<Self::Item> {
        let (index, original) = self.authored.next()?;
        if self
            .replacements
            .as_slice()
            .first()
            .is_some_and(|replacement| replacement.index == self.offset + index)
        {
            Some(&self.replacements.next().unwrap().event)
        } else {
            Some(original)
        }
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.authored.size_hint()
    }
}
impl ExactSizeIterator for Events<'_> {}
impl std::iter::FusedIterator for Events<'_> {}

/// Compatibility adapter for callers that explicitly need an owned event array.
pub fn resolve(book: &Book, at: Day) -> Option<(Vec<Event>, Vec<Diagnostic>)> {
    resolve_program(book, at)
        .map(|(program, diagnostics)| (program.iter().cloned().collect(), diagnostics))
}
pub fn resolve_program(book: &Book, at: Day) -> Option<(ResolvedProgram<'_>, Vec<Diagnostic>)> {
    let controls = Controls::new(&book.events, &[], false);
    resolve_with_controls(book, at, &controls)
}
pub(crate) fn resolve_with_controls<'a>(
    book: &'a Book,
    at: Day,
    controls: &Controls,
) -> Option<(ResolvedProgram<'a>, Vec<Diagnostic>)> {
    let mut units = BTreeMap::<Sym, Vec<usize>>::new();
    for (index, event) in book.events.iter().enumerate() {
        if event.day <= at
            && event.mode != Mode::Planned
            && event.unknown
            && !controls.voids(event)
            && let Some(q) = event.quantity
        {
            units.entry(q.unit).or_default().push(index);
        }
    }
    if units.is_empty() {
        return None;
    }
    let units: Vec<_> = units.into_iter().collect();
    let solved = crate::map(&units, |(unit, variables)| {
        solve_unit(book, *unit, variables, at, controls)
    });
    let mut replacements = Vec::new();
    let mut diagnostics = Vec::new();
    for results in solved {
        for (index, value) in results {
            match value {
                Ok(value) => {
                    let mut event = book.events[index].clone();
                    event.quantity.as_mut().unwrap().value = value;
                    event.unknown = false;
                    if replacements.is_empty() {
                        replacements.reserve_exact(1);
                    }
                    replacements.push(Replacement { index, event });
                }
                Err(message) => diagnostics.push(Diagnostic::error(
                    Code::Inference,
                    book.events[index].location,
                    message,
                )),
            }
        }
    }
    replacements.sort_unstable_by_key(|replacement| replacement.index);
    let replacements = (!replacements.is_empty()).then(|| Arc::from(replacements));
    Some((
        ResolvedProgram {
            authored: &book.events,
            replacements,
        },
        diagnostics,
    ))
}
fn incidence(
    book: &Book,
    positions: &mut BTreeMap<Sym, Equation>,
    ends: (Sym, Sym),
    quantity: Quantity,
    unit: Sym,
    column: Option<usize>,
) {
    if quantity.unit != unit {
        return;
    }
    for (account, sign) in [(ends.0, -1), (ends.1, 1)] {
        let account = book.custody(account).unwrap_or(account);
        if !book.owned(account) {
            continue;
        }
        let position = positions.entry(account).or_default();
        let sign = rational(Money::from(sign));
        if let Some(column) = column {
            add_term(&mut position.terms, column, sign)
        } else {
            position.value += rational(quantity.value) * sign
        }
    }
}
struct Payments<'a> {
    controls: &'a Controls,
    states: Vec<(Payment, Option<usize>)>,
}
impl Payments<'_> {
    fn record(
        &mut self,
        event: &Event,
        column: Option<usize>,
        book: &Book,
    ) -> Result<(), &'static str> {
        if event.mode == Mode::Pending || self.controls.tracks(event) {
            let event = if event.mode == Mode::Posted {
                book.motion(event)
                    .map_err(|_| "an entity's via must name one physical account")?
                    .0
            } else {
                std::borrow::Cow::Borrowed(event)
            };
            let payment = Payment::new(event.into_owned(), |unit| book.precision(unit))
                .map_err(|_| "an unresolved pending amount needs a causal settlement constraint")?;
            self.states.push((payment, column));
        }
        Ok(())
    }
}
fn project(
    book: &Book,
    event: &Event,
    positions: &mut BTreeMap<Sym, Equation>,
    unit: Sym,
    mut payments: Option<&mut Payments<'_>>,
    before: crate::Anchor,
) -> Result<(), &'static str> {
    if event.mode != Mode::Posted {
        return Ok(());
    }
    let mut header = event.clone();
    let program = match event.action {
        Action::Compound(id) => Some(id),
        Action::Keep => {
            let promise = book
                .promises
                .get(event.from)
                .ok_or("unknown contract in inference")?;
            if promise.loan.is_some() {
                return Err("unknown amounts across loan state need a causal constraint solution");
            }
            if !book.active_at(promise.name, event.day) {
                return Ok(());
            }
            let (stream_id, due) = match book.keeps(promise, event.day) {
                Keeps::Occurrence { stream, due } => (stream, due),
                Keeps::Outside => return Err("contract occurrence outside schedule"),
                Keeps::Ambiguous => return Err("ambiguous contract occurrence"),
            };
            let stream = book.stream(stream_id);
            header.action = Action::Transfer;
            header.from = if stream.header.incoming {
                promise.party
            } else {
                stream.header.holding
            };
            header.to = if stream.header.incoming {
                stream.header.holding
            } else {
                promise.party
            };
            header.quantity = Some(
                event
                    .quantity
                    .map_or_else(|| book.stream_amount(stream, due), Ok)
                    .map_err(|_| "contract amount overflow in inference")?,
            );
            stream.body.map(|id| id.index())
        }
        _ => None,
    };
    if let Some(id) = program {
        let valid = std::cell::Cell::new(true);
        let flow = &book.flows[id as usize];
        if header.unknown {
            return Err("an unknown compound total needs affine component bindings");
        }
        let bound = flow
            .bind(
                &header,
                book,
                |account, commodity| {
                    let account = book
                        .custody(account)
                        .map_err(crate::flow::Error::Inventory)?;
                    if commodity != unit
                        || positions
                            .get(&account)
                            .is_some_and(|position| !position.terms.is_empty())
                    {
                        valid.set(false);
                        return Err(crate::flow::Error::Inference(
                            "source inventory depends on an unresolved amount",
                        ));
                    }
                    crate::ledger::inventory_before(book, before, account, commodity, event.day)
                },
                |_| {
                    valid.set(false);
                    None
                },
                |expression, _| {
                    book.expression(expression)
                        .evaluate(&crate::expr::Constant(book))
                        .and_then(|value| {
                            value.quantity(book.base, book.precision(book.base) as u8)
                        })
                        .map_err(|_| {
                            crate::flow::Error::Inference(
                                "a computed operand reads live ledger state",
                            )
                        })
                },
            )
            .map_err(|error| match error {
                crate::flow::Error::Inference(message) => message,
                _ => "a compound flow cannot be resolved independently of unknown balances",
            })?;
        if !valid.get() {
            return Err("a balance-dependent component reads an unresolved amount");
        }
        for value in bound {
            let event = value.event(&header);
            project(
                book,
                &event,
                positions,
                unit,
                payments.as_deref_mut(),
                before,
            )?;
        }
        return Ok(());
    }
    let (out, received) = header
        .quantities(|commodity| book.precision(commodity))
        .map_err(|_| "exchange quantities are inconsistent in the balance constraints")?;
    // Each commodity has its own incidence column; an exchange never pretends
    // that dollars and securities are the same scalar.
    incidence(book, positions, (header.from, Sym(0)), out, unit, None);
    incidence(book, positions, (Sym(0), header.to), received, unit, None);
    if let Some(payments) = payments {
        payments.record(&header, None, book)?;
    }
    Ok(())
}
fn solve_unit(
    book: &Book,
    unit: Sym,
    variables: &[usize],
    at: Day,
    controls: &Controls,
) -> Vec<(usize, Result<Money, &'static str>)> {
    let columns: BTreeMap<usize, usize> = variables
        .iter()
        .copied()
        .enumerate()
        .map(|(column, event)| (event, column))
        .collect();
    let mut positions = BTreeMap::<Sym, Equation>::new();
    let mut rows = Vec::new();
    let mut payments = Payments {
        controls,
        states: Vec::new(),
    };
    for (index, event) in book.events.iter().enumerate().filter(|(_, e)| e.day <= at) {
        if event.mode == Mode::Planned || controls.voids(event) {
            continue;
        }
        if !book.computed_amounts(event.anchor).is_empty() {
            return variables
                .iter()
                .map(|&index| (index, Err("a computed operand reads live ledger state")))
                .collect();
        }
        if matches!(event.action, Action::Transfer | Action::Exchange)
            && event.mode == Mode::Pending
        {
            if let Err(error) = payments.record(event, None, book) {
                return variables.iter().map(|&index| (index, Err(error))).collect();
            }
            continue;
        }
        match event.action {
            Action::Opening => {
                if let Some(q) = event.quantity.filter(|q| q.unit == unit) {
                    let sign = if book.is_debt(event.to) { -1 } else { 1 };
                    positions.entry(event.to).or_default().value +=
                        rational(q.value) * Rational::from_integer(BigInt::from(sign));
                }
            }
            Action::Transfer if event.mode == Mode::Posted => {
                let Some(quantity) = event.quantity.filter(|q| q.unit == unit) else {
                    continue;
                };
                if columns.contains_key(&index) {
                    incidence(
                        book,
                        &mut positions,
                        (event.from, event.to),
                        quantity,
                        unit,
                        columns.get(&index).copied(),
                    );
                    if let Err(error) = payments.record(event, columns.get(&index).copied(), book) {
                        return variables.iter().map(|&index| (index, Err(error))).collect();
                    }
                } else if let Err(error) = project(
                    book,
                    event,
                    &mut positions,
                    unit,
                    Some(&mut payments),
                    event.anchor,
                ) {
                    return variables.iter().map(|&index| (index, Err(error))).collect();
                }
            }
            Action::Assert => {
                let Some(quantity) = event.quantity.filter(|q| q.unit == unit) else {
                    continue;
                };
                let position = positions.entry(event.from).or_default();
                let expected = if book.is_a(event.from, "debt") {
                    -quantity.value
                } else {
                    quantity.value
                };
                if event.gap == Gap::Refused && !position.terms.is_empty() {
                    rows.push(Equation {
                        terms: position.terms.clone(),
                        value: rational(expected) - &position.value,
                    });
                }
                // Every observation starts the next inference window. A known
                // mismatch is reconciled by the fold; it must not constrain an
                // unrelated hole or make all equations inconsistent. Accepted
                // gaps end a window without determining its unknown payments.
                position.terms.clear();
                position.value = rational(expected);
            }
            Action::Exchange | Action::Compound(_) | Action::Keep => {
                if let Err(error) = project(
                    book,
                    event,
                    &mut positions,
                    unit,
                    Some(&mut payments),
                    event.anchor,
                ) {
                    return variables.iter().map(|&index| (index, Err(error))).collect();
                }
            }
            Action::Settle | Action::Returned | Action::Void => {
                for (payment, column) in &mut payments.states {
                    if !payment.targeted_by(event) {
                        continue;
                    }
                    // Invalid controls remain fold diagnostics; they cannot poison unrelated holes.
                    let Ok(Some(movement)) = payment.apply(event, |unit| book.precision(unit))
                    else {
                        continue;
                    };
                    if column.is_some() {
                        // This is the original variable with reversed incidence, never a zero guess.
                        if let Some(quantity) = movement.quantity {
                            incidence(
                                book,
                                &mut positions,
                                (movement.from, movement.to),
                                quantity,
                                unit,
                                *column,
                            );
                        }
                    } else if let Err(error) =
                        project(book, &movement, &mut positions, unit, None, event.anchor)
                    {
                        return variables.iter().map(|&index| (index, Err(error))).collect();
                    }
                }
            }
            _ => {}
        }
    }
    variables
        .iter()
        .copied()
        .zip(crate::linear::solve(
            rows,
            variables.len(),
            book.precision(unit),
        ))
        .collect()
}
