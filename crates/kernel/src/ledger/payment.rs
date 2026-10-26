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
    #[error("this payment has already been fully settled")]
    SettledAgain,
    #[error("only a settled amount can return")]
    Unsettled,
    #[error("this posted payment has already been returned")]
    Repeated,
    #[error("only a deferred payment can be settled or voided")]
    PostedControl,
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
            Self::Overflow => Code::Overflow,
            Self::Action | Self::PostedControl => Code::WrongKind,
            Self::Repeated | Self::SettledAgain => Code::Duplicate,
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
fn eligible(mode: Mode, action: Action) -> bool {
    mode == Mode::Pending || action == Action::Returned
}
impl Payment {
    pub(super) fn budget(event: &Event) -> Result<Quantity, Error> {
        // Resolving a source hole cannot change which authored scalar was
        // deferred, or the unit accepted by its later settlement controls.
        if event.unknown.authored(QuantitySlot::Main)
            && !event.unknown.authored(QuantitySlot::Received)
            && !event.unknown.contains(QuantitySlot::Received)
            && let Some(quantity) = event.received
        {
            return Ok(quantity);
        }
        if !event.unknown.contains(QuantitySlot::Main)
            && let Some(quantity) = event.quantity
        {
            return Ok(quantity);
        }
        if !event.unknown.contains(QuantitySlot::Received)
            && let Some(quantity) = event.received
        {
            return Ok(quantity);
        }
        Err(Error::Amount)
    }
    pub fn remaining_quantity(&self) -> Option<Quantity> {
        Some(Quantity::new(
            self.remaining(),
            Self::budget(&self.event).ok()?.unit,
        ))
    }
    /// Remaining reserve at the physical source. An incoming budget cannot be
    /// relabelled as outgoing currency when that consideration is unresolved.
    pub fn pending_outgoing(&self, precision: impl Fn(Sym) -> u32) -> Result<Amount, Code> {
        let amounts = self.event.amounts(&precision)?;
        let budget = Self::budget(&self.event).map_err(|_| Code::Inference)?;
        Ok(match amounts.outgoing {
            Amount::Known(quantity) if self.remaining().is_zero() => {
                Amount::Known(Quantity::new(Money::ZERO, quantity.unit))
            }
            Amount::Known(quantity) => Amount::Known(Quantity::new(
                {
                    let mut shares =
                        Shares::new(quantity.value, budget.value, precision(quantity.unit))?;
                    shares.take(self.settled())?;
                    shares.take(self.remaining())?
                },
                quantity.unit,
            )),
            unknown => unknown,
        })
    }

    pub(crate) fn targeted_by(&self, control: &Event) -> bool {
        eligible(self.event.mode, control.action) && self.event.codes.contains(&control.from)
    }
    pub(crate) fn new(event: Event, precision: impl Fn(Sym) -> u32) -> Result<Self, Error> {
        let state = match event.mode {
            Mode::Pending => {
                let amount = Self::budget(&event)?;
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
        Ok(Self {
            event,
            state,
            first_post: None,
        })
    }
    pub(crate) fn apply(
        &mut self,
        control: &Event,
        precision: impl Fn(Sym) -> u32,
    ) -> Result<Option<Event>, Error> {
        if let Some(quantity) = control.quantity
            && let Ok(budget) = Self::budget(&self.event)
            && quantity.unit != budget.unit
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
        if control.action != Action::Returned
            && matches!(self.state, PaymentState::Deferred { remaining, settled }
                if remaining.is_zero() && settled > Money::ZERO)
        {
            return Err(Error::SettledAgain);
        }

        let budget = Self::budget(&self.event).ok();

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
                let budget = budget.ok_or(Error::Amount)?;
                if self.voided() {
                    return Err(Error::Voided);
                }
                let amount = control
                    .quantity
                    .map_or(self.remaining(), |amount| amount.value);
                if amount <= Money::ZERO || amount > self.remaining() {
                    return Err(Error::Remainder);
                }
                let original = self.event.amounts(&precision).map_err(|code| match code {
                    Code::Overflow => Error::Overflow,
                    Code::UnitMismatch => Error::Unit,
                    _ => Error::Amount,
                })?;
                let allocate = |quantity: Quantity| -> Result<Quantity, Error> {
                    if quantity.value < Money::ZERO {
                        return Err(Error::Amount);
                    }
                    let mut shares =
                        Shares::new(quantity.value, budget.value, precision(quantity.unit))
                            .map_err(|_| Error::Overflow)?;
                    shares.take(self.settled()).map_err(|_| Error::Overflow)?;
                    Ok(Quantity::new(
                        shares.take(amount).map_err(|_| Error::Overflow)?,
                        quantity.unit,
                    ))
                };
                let portion = |operand: Amount| -> Result<Amount, Error> {
                    match operand {
                        Amount::Known(quantity) => allocate(quantity).map(Amount::Known),
                        unknown => Ok(unknown),
                    }
                };
                posted.set_amounts(Amounts {
                    outgoing: portion(original.outgoing)?,
                    incoming: portion(original.incoming)?,
                });
                posted.basis = self.event.basis.map(allocate).transpose()?;
                let remaining = self
                    .remaining()
                    .checked_sub(amount)
                    .ok_or(Error::Overflow)?;
                let settled = self.settled().checked_add(amount).ok_or(Error::Overflow)?;
                self.state = PaymentState::Deferred { remaining, settled };
            }
            Action::Returned => {
                let settled = self.settled();
                if self.event.mode == Mode::Pending && settled <= Money::ZERO {
                    return Err(Error::Unsettled);
                }
                let mut amounts = self.event.amounts(&precision).map_err(|code| match code {
                    Code::Overflow => Error::Overflow,
                    Code::UnitMismatch => Error::Unit,
                    _ => Error::Amount,
                })?;
                if self.event.mode == Mode::Pending {
                    let budget = budget.ok_or(Error::Amount)?;
                    let scale = |amount: Amount| -> Result<Amount, Error> {
                        Ok(match amount {
                            Amount::Known(quantity) => Amount::Known(Quantity::new(
                                Shares::new(quantity.value, budget.value, precision(quantity.unit))
                                    .map_err(|_| Error::Overflow)?
                                    .take(settled)
                                    .map_err(|_| Error::Overflow)?,
                                quantity.unit,
                            )),
                            unknown => unknown,
                        })
                    };
                    amounts = Amounts {
                        outgoing: scale(amounts.outgoing)?,
                        incoming: scale(amounts.incoming)?,
                    };
                }
                posted.set_amounts(amounts.reversed());
                // Forward acquisition overrides cannot revalue a physical return.
                posted.basis = None;
                posted.acquired = None;
                std::mem::swap(&mut posted.from, &mut posted.to);
                posted.reversal = true;
                posted.selector = Sym(0);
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
    source_additional: bool,
    posted_codes: Vec<Sym>,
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
    pub(crate) fn new<'a>(
        events: impl Iterator<Item = &'a Event> + Clone,
        additional: &'a [Event],
        plans: bool,
    ) -> Self {
        let mut entries: Vec<_> = events
            .clone()
            .filter_map(|e| Control::of(e, plans))
            .collect();
        let authored = entries.len();
        entries.extend(additional.iter().filter_map(|e| Control::of(e, plans)));
        let mut controls = Self {
            entries,
            authored,
            early: Vec::new(),
            plans,
            source_additional: false,
            posted_codes: Vec::new(),
        };
        if !controls.entries.is_empty() {
            // Ineligible posted sources need only their relevant codes, not full
            // Payment state. They still distinguish wrong-kind from unknown code.
            controls.posted_codes = events
                .clone()
                .chain(additional)
                .filter(|event| controls.posted_mismatch(event))
                .flat_map(|event| event.codes.iter().copied())
                .filter(|code| {
                    controls
                        .entries
                        .iter()
                        .any(|control| control.code == *code && control.action != Action::Returned)
                })
                .collect();
            controls.posted_codes.sort_unstable();
            controls.posted_codes.dedup();
            controls.early = events
                .clone()
                .chain(additional)
                .filter(|event| controls.early_candidate(event))
                .cloned()
                .collect();
        }
        controls.source_additional = additional
            .iter()
            .any(|event| controls.voids(event) || controls.posted_mismatch(event));
        controls
    }
    /// Only actual child declarations enter control classification. The borrowed
    /// traversal is also the compiler/provenance view of authored source clauses.
    pub(crate) fn compounds(&mut self, book: &Book, selected: Selection<'_>, additional: &[Event]) {
        if self.entries.is_empty() {
            return;
        }
        let overlay = additional.iter().filter_map(|header| {
            let SourceRef::Compiled(site) = header.source.reference() else {
                return None;
            };
            let SourceSite::Event(id) = book.source_site(site)? else {
                return None;
            };
            Some((id, header))
        });
        for source in selected
            .indexed()
            .chain(overlay)
            .flat_map(|(id, header)| book.event_sources(id, header))
            .filter(|source| source.part.is_some())
        {
            let codes = source.codes();
            if !source.is_payment() || source.mode() != Mode::Posted {
                continue;
            }
            if self.entries.iter().any(|control| {
                control.action == Action::Returned
                    && control.day <= source.header.day
                    && codes.contains(&control.code)
            }) {
                self.early.push(source.early_source(book).into_owned());
            }
            self.posted_codes
                .extend(codes.iter().copied().filter(|code| {
                    self.entries
                        .iter()
                        .any(|control| control.code == *code && control.action != Action::Returned)
                }));
        }
        self.source_additional |= additional
            .iter()
            .any(|event| self.compound_dependency(book, event));
        self.posted_codes.sort_unstable();
        self.posted_codes.dedup();
    }
    fn compound_dependency(&self, book: &Book, event: &Event) -> bool {
        book.authored_body(event).is_some_and(|flow| {
            book.parts[book.flows[flow].parts.clone()]
                .iter()
                .any(|part| {
                    self.entries
                        .iter()
                        .any(|control| part.codes.contains(&control.code))
                })
        })
    }
    pub(crate) fn tracks(&self, event: &Event) -> bool {
        self.entries.iter().any(|control| {
            eligible(event.mode, control.action) && event.codes.contains(&control.code)
        })
    }
    pub(super) fn names_posted(&self, code: Sym) -> bool {
        self.posted_codes.binary_search(&code).is_ok()
    }
    fn posted_mismatch(&self, event: &Event) -> bool {
        event.mode == Mode::Posted
            && matches!(
                event.action,
                Action::Transfer
                    | Action::Exchange
                    | Action::Compound(_)
                    | Action::Keep
                    | Action::Installment(_)
            )
            && self.entries.iter().any(|control| {
                control.action != Action::Returned && event.codes.contains(&control.code)
            })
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
        self.early.iter().filter(move |source| {
            control.action == Action::Returned
                && source.codes.contains(&control.from)
                && control.day <= source.day
        })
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
    pub(super) fn matches_additional(&self, book: &Book, events: &[Event]) -> bool {
        // Source-sensitive classification is not part of the authored prefix.
        if self.source_additional
            || events.iter().any(|event| {
                self.voids(event)
                    || self.posted_mismatch(event)
                    || self.compound_dependency(book, event)
            })
        {
            return false;
        }
        self.entries[self.authored..]
            .iter()
            .copied()
            .eq(events.iter().filter_map(|e| Control::of(e, self.plans)))
    }
}

impl Controls {
    pub(super) fn same_preparation(&self, other: &Self) -> bool {
        !self.source_additional
            && !other.source_additional
            && self.entries == other.entries
            && self.posted_codes == other.posted_codes
            && self
                .early
                .iter()
                .map(|event| event.anchor)
                .eq(other.early.iter().map(|event| event.anchor))
    }
}
