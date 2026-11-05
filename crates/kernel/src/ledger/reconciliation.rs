//! Statements observe the ledger. Only an explicit `!` or `via` authorizes
//! changing it; those changes use the ordinary parcel and law machinery.
use super::*;
mod loan;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum Disposition {
    Matched,
    Refused,
    Unchecked,
    Adjusted { counter: Sym },
}

/// Both balances use the account's display sign (a debt is positive owed).
/// `previous` links the statement window without copying its postings.
#[derive(Clone, Debug, Serialize)]
pub struct Statement {
    pub day: Day,
    pub account: Sym,
    pub expected: Quantity,
    pub actual: Money,
    pub difference: Money,
    pub previous: Option<usize>,
    pub disposition: Disposition,
    pub anchor: Anchor,
    pub location: Location,
}
impl Statement {
    fn carried(&self) -> Money {
        if matches!(self.disposition, Disposition::Adjusted { .. }) {
            Money::ZERO
        } else {
            self.difference
        }
    }
}
#[derive(Clone, Copy)]
pub(super) struct LastCheck {
    index: usize,
    unsolved_said: bool,
}

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    /// Revaluation changes quantity without spending its basis. The relieved
    /// basis follows the surviving parcels, with cumulative currency rounding.
    pub(super) fn rebase(
        &mut self,
        position: usize,
        amount: Money,
        event: &Event,
    ) -> Result<(), Fault> {
        if self.state.run.plain_cash(position) > Money::ZERO && !amount.is_zero() {
            self.state.run.parcels.promote(
                &mut self.state.run.positions,
                position,
                &mut self.state.memory.undo,
            )?;
        }
        let lots = &self.state.run.parcels;
        let mut index = self.state.run.positions[position].head();
        let mut whole = Money::ZERO;
        while index != NONE {
            if lots.quantity[index as usize] > Money::ZERO {
                whole = whole
                    .checked_add(lots.quantity[index as usize])
                    .ok_or_else(Fault::overflow)?;
            }
            index = lots.next[index as usize];
        }
        if whole.is_zero() || amount.is_zero() {
            return Ok(());
        }
        let mut shares = Shares::new(amount, whole, self.book.precision(self.book.base))?;
        index = self.state.run.positions[position].head();
        while index != NONE {
            let at = index as usize;
            if self.state.run.parcels.quantity[at] <= Money::ZERO {
                index = self.state.run.parcels.next[at];
                continue;
            }
            let share = shares.take(self.state.run.parcels.quantity[at])?;
            self.state
                .memory
                .undo
                .push(Undo::Parcel(at, self.state.run.parcels.state(at)));
            self.state.run.parcels.basis[at] = self.state.run.parcels.basis[at]
                .checked_add(share)
                .ok_or_else(Fault::overflow)?;
            // A formerly plain cash parcel now carries a different cost.
            if self.state.run.positions[position].plain() == index {
                self.state.save_position(position);
                self.state.run.positions[position].links_mut().plain = NONE;
                self.state.run.parcels.acquired[at] = event.day;
                self.state.run.parcels.held_since[at] = event.day;
                self.state.run.parcels.origin[at] = event.anchor;
            }
            index = self.state.run.parcels.next[at];
        }
        Ok(())
    }

    pub(super) fn assert(&mut self, event: &Event) -> Result<(), Fault> {
        let expected = event
            .quantity
            .ok_or_else(|| Fault::new(Code::InvalidAmount, "assertion needs an amount"))?;
        if self.book.is_a(event.from, "gauge") {
            let position = self.position(event.from, expected.unit);
            self.state.save_position(position);
            self.state.run.positions[position].balance = expected.value;
            self.state
                .record(position, event.day, HistoryOrigin::Source(event.anchor));
            return Ok(());
        }
        let key = PositionKey {
            place: Place::Account(event.from),
            unit: expected.unit,
        };
        let raw = self
            .state
            .run
            .index
            .get(&key)
            .map_or(Money::ZERO, |&position| {
                self.state.run.positions[position].balance
            });
        let debt = self.book.is_debt(event.from);
        let actual = if debt { -raw } else { raw };
        let difference = expected
            .value
            .checked_sub(actual)
            .ok_or_else(Fault::overflow)?;
        let last = self.state.memory.checks.get(&key).copied();
        let previous = last.map(|last| &self.state.run.statements[last.index]);
        let carried = previous.map_or(Money::ZERO, Statement::carried);
        let mut unsolved_said = last.is_some_and(|last| last.unsolved_said);
        let unresolved = self
            .state
            .memory
            .unsolved
            .get(&key)
            .filter(|(day, _)| *day <= event.day);
        let loan = self.loan_disagreement(event, expected)?;
        let disposition = if event.gap == Gap::Refused
            && let Some(&(_, location)) = unresolved
        {
            if !unsolved_said {
                let mut note = Diagnostic::error(
                    Code::Inference,
                    event.location,
                    "statement not checked: an earlier flow has an unresolved amount",
                );
                note.severity = Severity::Information;
                note.related.push(location);
                self.state.run.diagnostics.push(note);
                unsolved_said = true;
            }
            Disposition::Unchecked
        } else if difference.is_zero() {
            Disposition::Matched
        } else if event.gap != Gap::Refused {
            let counter = match event.gap {
                Gap::Via(counter) => counter,
                _ => Sym(0),
            };
            if counter == event.from {
                return Err(Fault::new(
                    Code::Assertion,
                    "a statement cannot book its gap to itself",
                ));
            }
            let moved = if debt { -difference } else { difference };
            let (from, to) = if moved < Money::ZERO {
                (event.from, counter)
            } else {
                (counter, event.from)
            };
            let mut adjustment = Event::at(
                event.day,
                from,
                Action::Transfer,
                event.location,
                event.anchor,
            );
            adjustment.to = to;
            adjustment.quantity = Some(Quantity::new(moved.abs(), expected.unit));
            adjustment.attribution.owner = self.book.owner(event.from);
            adjustment.cause = Some(event.anchor);
            adjustment.waived = event.waived;
            self.post(&adjustment, Money::ZERO)?;
            if event.gap == Gap::Unexplained {
                let mut note = Diagnostic::error(
                    Code::Assertion,
                    event.location,
                    format!(
                        "accepted unexplained gap of {difference} {} in {}",
                        self.book.text(expected.unit),
                        self.book.text(event.from)
                    ),
                );
                note.severity = Severity::Information;
                self.state.run.diagnostics.push(note);
            }
            Disposition::Adjusted { counter }
        } else {
            if difference != carried && loan.as_ref().is_none_or(|(gap, _)| *gap != difference) {
                let new = difference
                    .checked_sub(carried)
                    .ok_or_else(Fault::overflow)?;
                let mut diagnostic = Diagnostic::error(
                    Code::Assertion,
                    event.location,
                    format!(
                        "{} is {actual} {}; statement says {} (new difference {new}; total difference {difference})",
                        self.book.text(event.from),
                        self.book.text(expected.unit),
                        expected.value
                    ),
                );
                if let Some(previous) = previous {
                    diagnostic.related.push(previous.location);
                }
                diagnostic.related.extend(
                    self.state
                        .run
                        .postings
                        .iter()
                        .filter(|posting| {
                            (posting.from == Place::Account(event.from)
                                || posting.to == Place::Account(event.from))
                                && posting.day <= event.day
                                && previous.is_none_or(|previous| posting.day > previous.day)
                        })
                        .map(|posting| posting.location),
                );
                diagnostic
                    .related
                    .sort_by_key(|location| (location.file, location.span.start));
                diagnostic.related.dedup();
                self.state.run.diagnostics.push(diagnostic);
            }
            Disposition::Refused
        };
        if let Some((_, diagnostic)) = loan {
            self.state.run.diagnostics.push(diagnostic);
        }
        let index = self.state.run.statements.len();
        self.state.run.statements.push(Statement {
            day: event.day,
            account: event.from,
            expected,
            actual,
            difference,
            previous: last.map(|last| last.index),
            disposition,
            anchor: event.anchor,
            location: event.location,
        });
        self.state.memory.undo.push(Undo::Check(key, last));
        self.state.memory.checks.insert(
            key,
            LastCheck {
                index,
                unsolved_said,
            },
        );
        Ok(())
    }
}
