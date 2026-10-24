//! One transition engine for deferred and controlled posted source motions.
//! The fold witnesses successful source posting; inference carries its affine column.
use super::*;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("deferred amount must be positive and fit its commodity precision")]
    Amount,
    #[error("a return reverses the full payment; do not supply an amount")]
    ReturnAmount,
    #[error("settlement unit differs from the source payment")]
    Unit,
    #[error("a settled payment must be returned before it can be voided")]
    Settled,
    #[error("a void payment cannot settle")]
    Voided,
    #[error("settlement exceeds the deferred remainder")]
    Remainder,
    #[error("only a settled amount can return")]
    Unsettled,
    #[error("this posted payment has already been returned")]
    Repeated,
    #[error("only a deferred payment can be settled or voided")]
    PostedControl,
    #[error("returning an exchange requires explicit reverse legs")]
    ExchangeReturn,
    #[error("payment arithmetic exceeds decimal capacity")]
    Overflow,
    #[error("expected settled, returned or void")]
    Action,
}
impl Error {
    pub(crate) const fn code(&self) -> Code {
        match self {
            Self::Amount | Self::Remainder | Self::ReturnAmount => Code::InvalidAmount,
            Self::Unit => Code::UnitMismatch,
            Self::ExchangeReturn => Code::Unsupported,
            Self::Overflow => Code::Overflow,
            Self::Action | Self::PostedControl => Code::WrongKind,
            Self::Repeated => Code::Duplicate,
            _ => Code::Assertion,
        }
    }
}
fn full_return(quantity: Option<Quantity>) -> Result<(), Error> {
    if quantity.is_some() {
        Err(Error::ReturnAmount)
    } else {
        Ok(())
    }
}
impl Payment {
    pub(crate) fn new(event: Event, precision: impl Fn(Sym) -> u32) -> Result<Self, Error> {
        let state = match event.mode {
            Mode::Pending => {
                let amount = event.quantity.ok_or(Error::Amount)?;
                if amount.value <= Money::ZERO || amount.rounded(precision(amount.unit)) != amount {
                    return Err(Error::Amount);
                }
                PaymentState::Deferred {
                    remaining: amount.value,
                    settled: Money::ZERO,
                }
            }
            // Successful posted motions and affine source variables need no deferred reserve.
            Mode::Posted => PaymentState::Posted,
            _ => return Err(Error::Action),
        };
        Ok(Self { event, state })
    }
    pub(crate) fn apply(
        &mut self,
        control: &Event,
        precision: impl Fn(Sym) -> u32,
    ) -> Result<Option<Event>, Error> {
        if control
            .quantity
            .zip(self.event.quantity)
            .is_some_and(|(a, b)| a.unit != b.unit)
        {
            return Err(Error::Unit);
        }
        if control.action == Action::Returned {
            full_return(control.quantity)?;
        }
        if self.event.mode == Mode::Posted {
            if control.action != Action::Returned {
                return Err(Error::PostedControl);
            }
            if !matches!(self.state, PaymentState::Posted) {
                return Err(Error::Repeated);
            }
            // Reference actual flows returned on/before their own day never happened.
            if control.day <= self.event.day {
                self.state = PaymentState::Voided;
                return Ok(None);
            }
        }
        let quantity = self.event.quantity.ok_or(Error::Amount)?;
        let mut posted = self.event.clone();
        posted.day = control.day;
        posted.mode = Mode::Posted;
        posted.anchor = control.anchor;
        posted.cause = Some(self.event.anchor);
        match control.action {
            Action::Void => {
                if self.settled() > Money::ZERO {
                    return Err(Error::Settled);
                }
                self.state = PaymentState::Voided;
                return Ok(None);
            }
            Action::Settle => {
                if self.voided() {
                    return Err(Error::Voided);
                }
                let amount = control
                    .quantity
                    .map_or(self.remaining(), |amount| amount.value);
                if amount <= Money::ZERO || amount > self.remaining() {
                    return Err(Error::Remainder);
                }
                posted.quantity = Some(Quantity::new(amount, quantity.unit));
                if let Some(received) = self.event.received {
                    let mut shares =
                        Shares::new(received.value, quantity.value, precision(received.unit))
                            .map_err(|_| Error::Overflow)?;
                    shares.take(self.settled()).map_err(|_| Error::Overflow)?;
                    posted.received = Some(Quantity::new(
                        shares.take(amount).map_err(|_| Error::Overflow)?,
                        received.unit,
                    ));
                }
                let remaining = self
                    .remaining()
                    .checked_sub(amount)
                    .ok_or(Error::Overflow)?;
                let settled = self.settled().checked_add(amount).ok_or(Error::Overflow)?;
                self.state = PaymentState::Deferred { remaining, settled };
            }
            Action::Returned => {
                if self.event.action == Action::Exchange {
                    return Err(Error::ExchangeReturn);
                }
                let settled = self.settled();
                if self.event.mode == Mode::Pending && settled <= Money::ZERO {
                    return Err(Error::Unsettled);
                }
                posted.quantity = Some(Quantity::new(settled, quantity.unit));
                std::mem::swap(&mut posted.from, &mut posted.to);
                posted.reversal = true;
                self.state = if self.event.mode == Mode::Posted {
                    PaymentState::Returned
                } else {
                    PaymentState::Deferred {
                        remaining: self
                            .remaining()
                            .checked_add(settled)
                            .ok_or(Error::Overflow)?,
                        settled: Money::ZERO,
                    }
                };
            }
            _ => return Err(Error::Action),
        }
        Ok(Some(posted))
    }
}

/// An evaluation-local specialization: only controls retain payment state.
/// It is rebuilt from current event slices, never cached in mutable Book indexes.
#[derive(Clone, Default)]
pub(crate) struct Controls {
    entries: Vec<Control>,
    authored: usize,
    early: Vec<Event>,
    plans: bool,
    early_additional: bool,
}
#[derive(Clone, Copy, Eq, PartialEq)]
struct Control {
    day: Day,
    action: Action,
    code: Sym,
    quantity: Option<Quantity>,
    mode: Mode,
    anchor: Anchor,
    cause: Option<Anchor>,
    location: Location,
}
impl Control {
    fn of(event: &Event, plans: bool) -> Option<Self> {
        (matches!(
            event.action,
            Action::Settle | Action::Void | Action::Returned
        ) && (plans || event.mode != Mode::Planned))
            .then_some(Self {
                day: event.day,
                action: event.action,
                code: event.from,
                quantity: event.quantity,
                mode: event.mode,
                anchor: event.anchor,
                cause: event.cause,
                location: event.location,
            })
    }
}
impl Controls {
    pub(crate) fn new(events: &[Event], additional: &[Event], plans: bool) -> Self {
        let mut entries: Vec<_> = events
            .iter()
            .filter_map(|e| Control::of(e, plans))
            .collect();
        let authored = entries.len();
        entries.extend(additional.iter().filter_map(|e| Control::of(e, plans)));
        let mut controls = Self {
            entries,
            authored,
            early: Vec::new(),
            plans,
            early_additional: false,
        };
        if !controls.entries.is_empty() {
            controls.early = events
                .iter()
                .chain(additional)
                .filter(|event| controls.early_candidate(event))
                .cloned()
                .collect();
        }
        controls.early_additional = additional.iter().any(|event| controls.voids(event));
        controls
    }
    pub(crate) fn tracks(&self, event: &Event) -> bool {
        self.entries
            .iter()
            .any(|control| event.codes.contains(&control.code))
    }
    fn early_candidate(&self, event: &Event) -> bool {
        event.mode == Mode::Posted
            && matches!(
                event.action,
                Action::Transfer | Action::Exchange | Action::Compound(_) | Action::Keep
            )
            && self.entries.iter().any(|control| {
                control.action == Action::Returned
                    && control.day <= event.day
                    && event.codes.contains(&control.code)
            })
    }
    pub(crate) fn voids(&self, event: &Event) -> bool {
        self.early_candidate(event)
            && self.entries.iter().any(|control| {
                control.action == Action::Returned
                    && full_return(control.quantity).is_ok()
                    && control.day <= event.day
                    && event.codes.contains(&control.code)
            })
    }
    pub(super) fn early(&self, control: &Event) -> impl Iterator<Item = &Event> {
        self.early
            .iter()
            .filter(move |source| source.codes.contains(&control.from) && control.day <= source.day)
    }
    pub(super) fn settlement_cause(&self, event: &Event) -> Option<Anchor> {
        // General law causality is not payment ownership. Only an applied
        // settlement control connects its posted motion to a deferred source.
        event.cause.filter(|_| {
            self.entries
                .iter()
                .any(|control| control.action == Action::Settle && control.anchor == event.anchor)
        })
    }
    pub(super) fn matches_additional(&self, events: &[Event]) -> bool {
        // Early additional sources are not part of the immutable authored prefix.
        if self.early_additional || events.iter().any(|event| self.voids(event)) {
            return false;
        }
        self.entries[self.authored..]
            .iter()
            .copied()
            .eq(events.iter().filter_map(|e| Control::of(e, self.plans)))
    }
}
