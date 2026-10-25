//! Sparse incidence equations, only for explicitly unknown amounts. Normal books
//! never enter this module. Exact rational elimination cannot turn a cycle into
//! an invented balancing entry; a free variable remains a diagnostic.
use crate::ledger::{Controls, Payment};
use crate::linear::{Equation, add_term, rational};
use crate::{Action, Book, Code, Day, Diagnostic, Event, Gap, Keeps, Mode, Money, Quantity, Sym};
use crate::{EventId, PartId, QuantitySlot};
use num_bigint::BigInt;
use num_rational::BigRational as Rational;
use std::{collections::BTreeMap, ops::Range, sync::Arc};
/// A field address in the canonically sorted authored program, or its flat part arena.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Operand {
    Header(crate::EventId, crate::QuantitySlot),
    Part(crate::PartId),
}
#[derive(Clone, Copy, Debug)]
pub struct SolvedOperand {
    pub operand: Operand,
    pub quantity: Quantity,
}
pub(crate) fn solution(values: &[SolvedOperand], operand: Operand) -> Option<Quantity> {
    values
        .binary_search_by_key(&operand, |v| v.operand)
        .ok()
        .map(|at| values[at].quantity)
}
/// Only solved monetary fields are retained. Header compatibility views own an
/// ephemeral clone; parts read the same immutable sparse block directly.
#[derive(Clone, Debug)]
pub struct ResolvedProgram<'a> {
    authored: &'a [Event],
    pub(crate) solutions: Option<Arc<[SolvedOperand]>>,
}
impl<'a> ResolvedProgram<'a> {
    pub fn len(&self) -> usize {
        self.authored.len()
    }
    pub fn is_empty(&self) -> bool {
        self.authored.is_empty()
    }
    pub fn solved(&self) -> std::slice::Iter<'_, SolvedOperand> {
        self.solutions.as_deref().unwrap_or(&[]).iter()
    }
    pub fn get(&self, index: usize) -> Option<std::borrow::Cow<'a, Event>> {
        let original = self.authored.get(index)?;
        let id = crate::EventId::new(index).ok()?;
        let mut event = std::borrow::Cow::Borrowed(original);
        for slot in [crate::QuantitySlot::Main, crate::QuantitySlot::Received] {
            if let Some(quantity) = solution(
                self.solutions.as_deref().unwrap_or(&[]),
                Operand::Header(id, slot),
            ) {
                let event = event.to_mut();
                match slot {
                    crate::QuantitySlot::Main => event.quantity = Some(quantity),
                    crate::QuantitySlot::Received => event.received = Some(quantity),
                }
                event.unknown.remove(slot);
            }
        }
        Some(event)
    }
    pub fn iter(&self) -> impl ExactSizeIterator<Item = std::borrow::Cow<'a, Event>> + '_ {
        self.iter_range(0..self.len())
    }
    /// Start at the suffix without walking a historical prefix or cloning parts.
    pub fn iter_range(
        &self,
        range: Range<usize>,
    ) -> impl ExactSizeIterator<Item = std::borrow::Cow<'a, Event>> + '_ {
        range.map(|index| {
            self.get(index)
                .expect("event range belongs to this program")
        })
    }
    pub(crate) fn has_replacements(&self) -> bool {
        self.solutions.is_some()
    }
}
/// Compatibility adapter for callers that explicitly need an owned event array.
pub fn resolve(book: &Book, at: Day) -> Option<(Vec<Event>, Vec<Diagnostic>)> {
    resolve_program(book, at).map(|(program, diagnostics)| {
        (
            program.iter().map(std::borrow::Cow::into_owned).collect(),
            diagnostics,
        )
    })
}
pub fn resolve_program(book: &Book, at: Day) -> Option<(ResolvedProgram<'_>, Vec<Diagnostic>)> {
    let mut controls = Controls::new(&book.events, &[], false);
    controls.compounds(book);
    resolve_with_controls(book, at, &controls)
}
pub(crate) fn resolve_with_controls<'a>(
    book: &'a Book,
    at: Day,
    controls: &Controls,
) -> Option<(ResolvedProgram<'a>, Vec<Diagnostic>)> {
    let mut units = BTreeMap::<Sym, Vec<Operand>>::new();
    for (index, event) in book.events.iter().enumerate() {
        if event.day > at || event.mode == Mode::Planned || controls.voids(event) {
            continue;
        }
        let id = EventId::new(index).expect("compiled event index fits its checked identity");
        if matches!(event.action, Action::Transfer | Action::Exchange) {
            for (slot, q) in [
                (QuantitySlot::Main, event.quantity),
                (QuantitySlot::Received, event.received),
            ] {
                if event.unknown.contains(slot)
                    && let Some(q) = q
                {
                    units
                        .entry(q.unit)
                        .or_default()
                        .push(Operand::Header(id, slot));
                }
            }
        }
        if let Action::Compound(flow) = event.action {
            for index in book.flows[flow as usize].parts.clone() {
                let part = &book.parts[index];
                if let crate::flow::Amount::Hole(unit) = part.amount {
                    let source = crate::flow::Bound {
                        part: Some(part),
                        quantity: Quantity::new(Money::ZERO, unit),
                        received: None,
                        from: part.from,
                        to: part.to,
                    }
                    .event(event);
                    if !controls.voids(&source) {
                        units.entry(unit).or_default().push(Operand::Part(
                            PartId::new(index)
                                .expect("compiled part index fits its checked identity"),
                        ));
                    }
                }
            }
        }
    }
    if units.is_empty() {
        return None;
    }
    let units: Vec<_> = units.into_iter().collect();
    let solved = crate::map(&units, |(unit, variables)| {
        solve_unit(book, *unit, variables, at, controls)
    });
    let mut solutions = Vec::new();
    let mut diagnostics = Vec::new();
    for ((unit, _), results) in units.iter().zip(solved) {
        for (operand, result) in results {
            match result.and_then(|value| {
                if value < Money::ZERO {
                    Err("an inferred payment cannot be negative; reverse its arrow explicitly")
                } else {
                    Ok(value)
                }
            }) {
                Ok(value) => solutions.push(SolvedOperand {
                    operand,
                    quantity: Quantity::new(value, *unit),
                }),
                Err(message) => {
                    let location = match operand {
                        Operand::Header(id, _) => book.events[id.index()].location,
                        Operand::Part(id) => book.parts[id.index()].location,
                    };
                    diagnostics.push(Diagnostic::error(Code::Inference, location, message));
                }
            }
        }
    }
    solutions.sort_unstable_by_key(|value| value.operand);
    let solutions = (!solutions.is_empty()).then(|| Arc::from(solutions));
    Some((
        ResolvedProgram {
            authored: &book.events,
            solutions,
        },
        diagnostics,
    ))
}

#[derive(Default)]
struct Position {
    equation: Equation,
    opaque: bool,
}
fn incidence(
    book: &Book,
    positions: &mut BTreeMap<Sym, Position>,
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
        let position = &mut positions.entry(account).or_default().equation;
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
    positions: &mut BTreeMap<Sym, Position>,
    unit: Sym,
    mut payments: Option<&mut Payments<'_>>,
    before: crate::Anchor,
    columns: &BTreeMap<Operand, usize>,
) -> Result<(), &'static str> {
    if event.mode != Mode::Posted {
        if let Some(payments) = payments {
            payments.record(event, None, book)?;
        }
        return Ok(());
    }
    if payments.as_ref().is_some_and(|p| p.controls.voids(event)) {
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
        // A running-balance operand obstructs only the places it touches;
        // an observation at another owned endpoint may still identify a hole.
        for part in &book.parts[flow.parts.clone()] {
            let relevant = match part.amount {
                crate::flow::Amount::Target(q) => q.unit == unit,
                crate::flow::Amount::All(requested) => requested.is_none_or(|u| u == unit),
                _ => false,
            };
            if relevant {
                for end in [part.from, part.to] {
                    let end = book.custody(end).unwrap_or(end);
                    if book.owned(end) {
                        positions.entry(end).or_default().opaque = true;
                    }
                }
            }
        }
        let bound = flow
            .bind_operands(
                &header,
                book,
                |account, commodity| {
                    let account = book
                        .custody(account)
                        .map_err(crate::flow::Error::Inventory)?;
                    if commodity != unit
                        || positions
                            .get(&account)
                            .is_some_and(|position| !position.equation.terms.is_empty())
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
                crate::flow::Operands {
                    literal: |q, _| Ok(q),
                    hole: |_, _| None,
                },
            )
            .map_err(|error| match error {
                crate::flow::Error::Inference(message) => message,
                _ => "a compound flow cannot be resolved independently of unknown balances",
            })?;
        if !valid.get() {
            return Err("a balance-dependent component reads an unresolved amount");
        }
        if let Some(total) = header.quantity.filter(|_| !header.unknown.contains(QuantitySlot::Main))
            && bound.holes.iter().any(|(_, part)| matches!(part.amount, crate::flow::Amount::Hole(unit) if unit != total.unit))
        {
            return Err("an unresolved foreign-currency leg needs independent exchange-side binding");
        }
        for (id, part) in &bound.holes {
            let crate::flow::Amount::Hole(commodity) = part.amount else {
                unreachable!()
            };
            let Some(&column) = columns.get(&Operand::Part(*id)) else {
                continue;
            };
            let source = crate::flow::Bound {
                part: Some(part),
                quantity: Quantity::new(Money::ZERO, commodity),
                received: None,
                from: part.from,
                to: part.to,
            }
            .event(&header);
            if payments.as_ref().is_some_and(|p| p.controls.voids(&source)) {
                continue;
            }
            incidence(
                book,
                positions,
                (source.from, source.to),
                Quantity::new(Money::ZERO, commodity),
                unit,
                Some(column),
            );
            if let Some(payments) = payments.as_deref_mut() {
                payments.record(&source, Some(column), book)?;
            }
        }
        // The shared binder owns the residual's constant and endpoints. Its
        // affine terms subtract only the budget-consuming observed operands.
        if let Some(residual) = bound.residual {
            let event = residual.event(&header);
            project(book, &event, positions, unit, None, before, columns)?;
            for (id, part) in &bound.holes {
                if !matches!(
                    part.role,
                    crate::flow::Role::Leg { .. } | crate::flow::Role::Carve
                ) {
                    continue;
                }
                let crate::flow::Amount::Hole(commodity) = part.amount else {
                    unreachable!()
                };
                if let Some(&column) = columns.get(&Operand::Part(*id)) {
                    incidence(
                        book,
                        positions,
                        (event.to, event.from),
                        Quantity::new(Money::ZERO, commodity),
                        unit,
                        Some(column),
                    );
                }
            }
        }
        for value in bound.motions {
            let event = value.event(&header);
            project(
                book,
                &event,
                positions,
                unit,
                payments.as_deref_mut(),
                before,
                columns,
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
    variables: &[Operand],
    at: Day,
    controls: &Controls,
) -> Vec<(Operand, Result<Money, &'static str>)> {
    let columns: BTreeMap<Operand, usize> = variables
        .iter()
        .copied()
        .enumerate()
        .map(|(column, event)| (event, column))
        .collect();
    let mut positions = BTreeMap::<Sym, Position>::new();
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
                    positions.entry(event.to).or_default().equation.value +=
                        rational(q.value) * Rational::from_integer(BigInt::from(sign));
                }
            }
            Action::Transfer | Action::Exchange if event.mode == Mode::Posted => {
                let id = EventId::new(index).expect("checked event index");
                let main = columns
                    .get(&Operand::Header(id, QuantitySlot::Main))
                    .copied();
                let arrival = columns
                    .get(&Operand::Header(id, QuantitySlot::Received))
                    .copied();
                if main.is_some() || arrival.is_some() {
                    if event.price.is_some() {
                        return variables.iter().map(|&operand| (operand, Err("a priced exchange hole needs an explicit other-side amount"))).collect();
                    }
                    if let Some(q) = event.quantity {
                        if event.action == Action::Transfer {
                            incidence(book, &mut positions, (event.from, event.to), q, unit, main);
                        } else {
                            incidence(book, &mut positions, (event.from, Sym(0)), q, unit, main);
                            if let Some(q) = event.received {
                                incidence(
                                    book,
                                    &mut positions,
                                    (Sym(0), event.to),
                                    q,
                                    unit,
                                    arrival,
                                );
                            }
                        }
                    }
                    if let Err(error) = payments.record(event, main, book) {
                        return variables
                            .iter()
                            .map(|&operand| (operand, Err(error)))
                            .collect();
                    }
                } else if let Err(error) = project(
                    book,
                    event,
                    &mut positions,
                    unit,
                    Some(&mut payments),
                    event.anchor,
                    &columns,
                ) {
                    return variables
                        .iter()
                        .map(|&operand| (operand, Err(error)))
                        .collect();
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
                if event.gap == Gap::Refused
                    && !position.opaque
                    && !position.equation.terms.is_empty()
                {
                    rows.push(Equation {
                        terms: position.equation.terms.clone(),
                        value: rational(expected) - &position.equation.value,
                    });
                }
                // Every observation starts the next inference window. A known
                // mismatch is reconciled by the fold; it must not constrain an
                // unrelated hole or make all equations inconsistent. Accepted
                // gaps end a window without determining its unknown payments.
                position.opaque = false;
                position.equation.terms.clear();
                position.equation.value = rational(expected);
            }
            Action::Compound(_) | Action::Keep => {
                if let Err(error) = project(
                    book,
                    event,
                    &mut positions,
                    unit,
                    Some(&mut payments),
                    event.anchor,
                    &columns,
                ) {
                    return variables
                        .iter()
                        .map(|&operand| (operand, Err(error)))
                        .collect();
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
                    } else if let Err(error) = project(
                        book,
                        &movement,
                        &mut positions,
                        unit,
                        None,
                        event.anchor,
                        &columns,
                    ) {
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
