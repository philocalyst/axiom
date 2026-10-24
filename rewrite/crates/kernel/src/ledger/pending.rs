//! Settlement elaborates a deferred occurrence into an ordinary posted flow.
//! The numerical fold and amount inference use this same state transition.
use super::*;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("pending amount must be positive and fit its commodity precision")]
    Amount,
    #[error("settlement unit differs from the pending amount")]
    Unit,
    #[error("a settled payment must be returned before it can be voided")]
    Settled,
    #[error("a void payment cannot settle")]
    Voided,
    #[error("settlement exceeds the pending remainder")]
    Remainder,
    #[error("only a settled amount can return")]
    Unsettled,
    #[error("returning a pending exchange requires explicit reverse legs")]
    ExchangeReturn,
    #[error("pending arithmetic exceeds decimal capacity")]
    Overflow,
    #[error("expected settled, returned or void")]
    Action,
}
impl Error {
    pub(crate) const fn code(&self) -> Code {
        match self {
            Self::Amount | Self::Remainder => Code::InvalidAmount,
            Self::Unit => Code::UnitMismatch,
            Self::ExchangeReturn => Code::Unsupported,
            Self::Overflow => Code::Overflow,
            Self::Action => Code::WrongKind,
            _ => Code::Assertion,
        }
    }
}
impl Pending {
    pub(crate) fn new(event: Event, precision: impl Fn(Sym) -> u32) -> Result<Self, Error> {
        let amount = event.quantity.ok_or(Error::Amount)?;
        if amount.value <= Money::ZERO || amount.rounded(precision(amount.unit)) != amount {
            return Err(Error::Amount);
        }
        Ok(Self {
            event,
            remaining: amount.value,
            settled: Money::ZERO,
            voided: false,
        })
    }
    pub(crate) fn apply(
        &mut self,
        control: &Event,
        precision: impl Fn(Sym) -> u32,
    ) -> Result<Option<Event>, Error> {
        let quantity = self.event.quantity.ok_or(Error::Amount)?;
        if control
            .quantity
            .is_some_and(|amount| amount.unit != quantity.unit)
        {
            return Err(Error::Unit);
        }
        let mut posted = self.event.clone();
        posted.day = control.day;
        posted.mode = Mode::Posted;
        posted.anchor = control.anchor;
        posted.cause = Some(self.event.anchor);
        match control.action {
            Action::Void => {
                if self.settled > Money::ZERO {
                    return Err(Error::Settled);
                }
                self.voided = true;
                self.remaining = Money::ZERO;
                return Ok(None);
            }
            Action::Settle => {
                if self.voided {
                    return Err(Error::Voided);
                }
                let amount = control
                    .quantity
                    .map_or(self.remaining, |amount| amount.value);
                if amount <= Money::ZERO || amount > self.remaining {
                    return Err(Error::Remainder);
                }
                posted.quantity = Some(Quantity::new(amount, quantity.unit));
                if let Some(received) = self.event.received {
                    let mut shares =
                        Shares::new(received.value, quantity.value, precision(received.unit))
                            .map_err(|_| Error::Overflow)?;
                    shares.take(self.settled).map_err(|_| Error::Overflow)?;
                    posted.received = Some(Quantity::new(
                        shares.take(amount).map_err(|_| Error::Overflow)?,
                        received.unit,
                    ));
                }
                let remaining = self.remaining.checked_sub(amount).ok_or(Error::Overflow)?;
                let settled = self.settled.checked_add(amount).ok_or(Error::Overflow)?;
                self.remaining = remaining;
                self.settled = settled;
            }
            Action::Returned => {
                if self.event.action == Action::Exchange {
                    return Err(Error::ExchangeReturn);
                }
                if self.settled <= Money::ZERO {
                    return Err(Error::Unsettled);
                }
                posted.quantity = Some(Quantity::new(self.settled, quantity.unit));
                std::mem::swap(&mut posted.from, &mut posted.to);
                posted.reversal = true;
                self.remaining = self
                    .remaining
                    .checked_add(self.settled)
                    .ok_or(Error::Overflow)?;
                self.settled = Money::ZERO;
            }
            _ => return Err(Error::Action),
        }
        Ok(Some(posted))
    }
}
