//! Sparse incidence equations, only for explicitly unknown amounts. Normal books
//! never enter this module. Exact rational elimination cannot turn a cycle into
//! an invented balancing entry; a free variable remains a diagnostic.
use crate::ledger::Pending;
use crate::linear::{Equation, add_term, rational};
use crate::{Action, Book, Code, Day, Diagnostic, Event, Gap, Mode, Money, Quantity, Sym};
use num_bigint::BigInt;
use num_rational::BigRational as Rational;
use std::collections::BTreeMap;
pub fn resolve(book: &Book, at: Day) -> Option<(Vec<Event>, Vec<Diagnostic>)> {
    let mut units = BTreeMap::<Sym, Vec<usize>>::new();
    for (index, event) in book.events.iter().enumerate() {
        if event.day <= at
            && event.mode != Mode::Planned
            && event.unknown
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
        solve_unit(book, *unit, variables, at)
    });
    let mut events = book.events.clone();
    let mut diagnostics = Vec::new();
    for results in solved {
        for (index, value) in results {
            match value {
                Ok(value) => {
                    events[index].quantity.as_mut().unwrap().value = value;
                    events[index].unknown = false;
                }
                Err(message) => diagnostics.push(Diagnostic::error(
                    Code::Inference,
                    events[index].location,
                    message,
                )),
            }
        }
    }
    Some((events, diagnostics))
}
fn incidence(
    book: &Book,
    positions: &mut BTreeMap<Sym, Equation>,
    from: Sym,
    to: Sym,
    quantity: Quantity,
    unit: Sym,
    column: Option<usize>,
) {
    if quantity.unit != unit {
        return;
    }
    for (account, sign) in [(from, -1), (to, 1)] {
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
fn project(
    book: &Book,
    event: &Event,
    positions: &mut BTreeMap<Sym, Equation>,
    unit: Sym,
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
                .iter()
                .find(|p| p.name == event.from)
                .ok_or("unknown contract in inference")?;
            if promise.loan.is_some() {
                return Err("unknown amounts across loan state need a causal constraint solution");
            }
            if !book.active_at(promise.name, event.day) {
                return Ok(());
            }
            header.action = Action::Transfer;
            header.from = if promise.incoming {
                promise.party
            } else {
                promise.holding
            };
            header.to = if promise.incoming {
                promise.holding
            } else {
                promise.party
            };
            header.quantity = Some(
                event
                    .quantity
                    .map_or_else(|| book.promise_amount(promise, event.day), Ok)
                    .map_err(|_| "contract amount overflow in inference")?,
            );
            promise.template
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
                &book.parts,
                |account, commodity| {
                    if commodity != unit {
                        valid.set(false);
                        return Money::ZERO;
                    }
                    let Some(position) = positions.get(&account) else {
                        return Money::ZERO;
                    };
                    if !position.terms.is_empty() {
                        valid.set(false)
                    }
                    crate::linear::quantum(position.value.clone(), book.precision(unit))
                        .unwrap_or_else(|| {
                            valid.set(false);
                            Money::ZERO
                        })
                },
                |_| {
                    valid.set(false);
                    None
                },
                |account, value| {
                    if book.is_a(account, "debt") || book.loan_names.contains(&account) {
                        -value
                    } else {
                        value
                    }
                },
                |commodity| book.precision(commodity),
            )
            .map_err(|_| "a compound flow cannot be resolved independently of unknown balances")?;
        if !valid.get() {
            return Err("a balance-dependent component reads an unresolved amount");
        }
        for value in bound {
            let event = value.event(&header);
            project(book, &event, positions, unit)?;
        }
        return Ok(());
    }
    let (out, received) = header
        .quantities(|commodity| book.precision(commodity))
        .map_err(|_| "exchange quantities are inconsistent in the balance constraints")?;
    // Each commodity has its own incidence column; an exchange never pretends
    // that dollars and securities are the same scalar.
    incidence(book, positions, header.from, Sym(0), out, unit, None);
    incidence(book, positions, Sym(0), header.to, received, unit, None);
    Ok(())
}
fn solve_unit(
    book: &Book,
    unit: Sym,
    variables: &[usize],
    at: Day,
) -> Vec<(usize, Result<Money, &'static str>)> {
    let columns: BTreeMap<usize, usize> = variables
        .iter()
        .copied()
        .enumerate()
        .map(|(column, event)| (event, column))
        .collect();
    let mut positions = BTreeMap::<Sym, Equation>::new();
    let mut rows = Vec::new();
    let mut pending = Vec::<Pending>::new();
    for (index, event) in book.events.iter().enumerate().filter(|(_, e)| e.day <= at) {
        if event.mode == Mode::Planned {
            continue;
        }
        if matches!(event.action, Action::Transfer | Action::Exchange)
            && event.mode == Mode::Pending
        {
            match Pending::new(event.clone(), |unit| book.precision(unit)) {
                Ok(deferred) => pending.push(deferred),
                Err(_) => return variables
                    .iter()
                    .map(|&index| {
                        (
                            index,
                            Err(
                                "an unresolved pending amount needs a causal settlement constraint",
                            ),
                        )
                    })
                    .collect(),
            }
            continue;
        }
        match event.action {
            Action::Opening => {
                if let Some(q) = event.quantity.filter(|q| q.unit == unit) {
                    let sign = if book.is_a(event.to, "debt") || book.loan_names.contains(&event.to)
                    {
                        -1
                    } else {
                        1
                    };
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
                        event.from,
                        event.to,
                        quantity,
                        unit,
                        columns.get(&index).copied(),
                    );
                } else if let Err(error) = project(book, event, &mut positions, unit) {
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
                if let Err(error) = project(book, event, &mut positions, unit) {
                    return variables.iter().map(|&index| (index, Err(error))).collect();
                }
            }
            Action::Settle | Action::Returned | Action::Void => {
                let movement = pending
                    .iter_mut()
                    .find(|pending| pending.event.codes.contains(&event.from))
                    .ok_or("settlement does not name a known pending occurrence")
                    .and_then(|pending| {
                        pending.apply(event, |unit| book.precision(unit)).map_err(
                            |_| "pending settlement cannot be resolved in the amount constraints",
                        )
                    });
                match movement {
                    Ok(Some(movement)) => {
                        if let Err(error) = project(book, &movement, &mut positions, unit) {
                            return variables.iter().map(|&index| (index, Err(error))).collect();
                        }
                    }
                    Ok(None) => {}
                    Err(error) => {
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
