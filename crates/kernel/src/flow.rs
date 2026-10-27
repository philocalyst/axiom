//! A conserved compound flow, partially evaluated for authored constants and
//! bound at execution for balances and contract occurrences. Parsing and hosts
//! do not have separate split, fee, discount or paycheck arithmetic.
use crate::{
    Action, Anchor, Attribution, Book, Code, Codes, Day, Event, ExchangeKind, ExprId, Location,
    Mode, Money, PartId, Quantity, Sym, Unknown,
};
use axiom_syntax::{Control, Never};
use smallvec::SmallVec;
use std::ops::Range;

#[derive(Clone, Copy, Debug)]
pub enum Amount {
    Exact(Quantity),
    /// An observed amount, requiring external evidence rather than a budget guess.
    Hole(Sym),
    Expression(ExprId),
    Share {
        ratio: crate::expr::Scalar,
        of: Option<Quantity>,
    },
    Target(Quantity),
    All(Option<Sym>),
    Remainder,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Role {
    /// `<-` names a source, `->` a destination, after canonicalizing the header.
    Leg {
        incoming: bool,
    },
    Carve,
    Add,
    Deduct,
    Discount,
}
#[derive(Clone, Debug)]
pub struct Part {
    /// The canonical header; runtime invocations retain their own occurrence separately.
    pub source_parent: Option<crate::provenance::SourceSiteId>,
    pub from: Sym,
    pub to: Sym,
    pub amount: Amount,
    pub role: Role,
    pub basis: Option<Quantity>,
    pub acquired: Option<Day>,
    pub attribution: Attribution,
    pub purpose_from: crate::PurposeFrom,
    pub tie: Sym,
    pub codes: Codes,
    pub due: Option<Day>,
    pub covers: Option<(Day, Day)>,
    pub selector: Sym,
    pub location: Location,
    pub anchor: Anchor,
    pub waived: bool,
    pub mode: Option<Mode>,
}
impl Part {
    /// Tail parsing uses a full draft; the stored program retains only fields
    /// that can differ from an occurrence's runtime header.
    pub(crate) fn new(event: Event, amount: Amount, role: Role) -> Self {
        Self {
            source_parent: None,
            from: event.from,
            to: event.to,
            amount,
            role,
            basis: event.basis,
            acquired: event.acquired,
            attribution: event.attribution,
            purpose_from: event.purpose_from,
            tie: event.tie,
            codes: event.codes,
            due: event.due,
            covers: event.covers,
            selector: event.selector,
            location: event.location,
            anchor: event.anchor,
            waived: event.waived,
            mode: None,
        }
    }
}
#[derive(Clone, Debug)]
pub struct Flow {
    pub parts: Range<usize>,
    /// A contract's unallocated amount goes to its ordinary counterparty.
    pub implicit_remainder: bool,
    pub valid: bool,
    pub total: Option<Amount>,
    pub(crate) has_targets: bool,
    pub(crate) has_legs: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Bound<'a> {
    pub site: Option<crate::provenance::SourceSiteId>,
    pub part: Option<&'a Part>,
    pub quantity: Quantity,
    pub received: Option<Quantity>,
    pub from: Sym,
    pub to: Sym,
}
/// A partial binding retains observed operands separately from numeric motions.
/// The residual is affine in those holes, and is never posted until materialized.
pub(crate) struct Binding<'a> {
    pub motions: SmallVec<[Bound<'a>; 8]>,
    pub holes: SmallVec<[(PartId, &'a Part); 4]>,
    pub residual: Option<Bound<'a>>,
}
pub(crate) struct Operands<L, H, C = Never> {
    pub control: C,
    pub literal: L,
    pub hole: H,
}
impl Bound<'_> {
    pub fn event(self, header: &Event, book: &Book) -> Event {
        let codes = self.part.map_or(&header.codes, |part| &part.codes).clone();
        let mut event = Event { codes, ..*header };
        if let Some(part) = self.part {
            event.source = crate::provenance::SourceUse::part(self.site, header.source.reference());
            event.mode = part.mode.unwrap_or(header.mode);
            event.basis = part.basis;
            event.acquired = part.acquired;
            event.attribution = part.attribution;
            event.purpose_from = part.purpose_from;
            event.tie = if part.tie == Sym(0) && book.owners.contains(&header.tie) {
                header.tie
            } else {
                part.tie
            };
            if event.attribution.owner == Sym(0) {
                event.attribution.owner = if book.owners.contains(&event.tie) {
                    event.tie
                } else {
                    header.attribution.owner
                };
            }
            if event.attribution.payee == Sym(0) {
                event.attribution.payee = header.attribution.payee;
            }
            event.due = part.due.or(header.due);
            event.covers = part.covers.or(header.covers);
            event.selector = part.selector;
            event.location = part.location;
            event.anchor = part.anchor;
            event.waived = part.waived;
        }
        event.received = if self.part.is_some() {
            self.received
        } else {
            self.received.or(header.received)
        };
        if self.part.is_some() {
            event.price = None;
        }
        if self.received.is_some() {
            event.exchange = ExchangeKind::Direct;
        }
        event.action = if event.price.is_some() || event.received.is_some() {
            Action::Exchange
        } else {
            Action::Transfer
        };
        event.from = self.from;
        event.to = self.to;
        if event.attribution.owner == Sym(0) {
            event.attribution.owner = book.flow_owner(&event);
        }
        event.quantity = Some(self.quantity);
        event.unknown = Unknown::default();
        if self
            .part
            .is_some_and(|part| matches!(part.amount, Amount::Hole(_)))
        {
            event.unknown.insert(crate::QuantitySlot::Main);
            event.unknown.remove(crate::QuantitySlot::Main);
        }
        event.cause = Some(header.anchor);
        let mut hash = blake3::Hasher::new();
        hash.update(&header.anchor.0);
        hash.update(&event.anchor.0);
        event
            .anchor
            .0
            .copy_from_slice(&hash.finalize().as_bytes()[..16]);
        event
    }
}
impl Event {
    /// Resolve only authored knowledge. Unknown placeholders are never numeric operands.
    pub fn amounts(&self, precision: impl Fn(Sym) -> u32) -> Result<crate::ledger::Amounts, Code> {
        use crate::{
            QuantitySlot,
            ledger::{Amount, Amounts},
        };
        if self.unknown.is_empty() {
            let (out, incoming) = self.quantities(precision)?;
            return Ok(Amounts::known(out, incoming));
        }
        let operand = |quantity: Option<Quantity>, slot| -> Result<Amount, Code> {
            let quantity = quantity.ok_or(Code::InvalidAmount)?;
            if self.unknown.contains(slot) {
                return Ok(Amount::Unknown(quantity.unit));
            }
            if quantity.value < Money::ZERO
                || quantity.rounded(precision(quantity.unit)) != quantity
            {
                return Err(Code::InvalidAmount);
            }
            Ok(Amount::Known(quantity))
        };
        let main = operand(self.quantity, QuantitySlot::Main)?;
        if let Some(price) = self.price {
            if price.value <= Money::ZERO {
                return Err(Code::InvalidAmount);
            }
            if let Some(received) = self.received
                && price.unit != main.unit()
                && price.unit != received.unit
            {
                return Err(Code::UnitMismatch);
            }
        }
        let incoming = if self.received.is_some() {
            operand(self.received, QuantitySlot::Received)?
        } else if self.action != Action::Exchange {
            main
        } else {
            let price = self.price.ok_or(Code::MissingPrice)?;
            if price.value <= Money::ZERO {
                return Err(Code::InvalidAmount);
            }
            // With no independent observed end, price alone cannot determine a hole.
            Amount::Unknown(price.unit)
        };
        Ok(
            if self.action == Action::Exchange
                && self.received.is_none()
                && self.exchange == ExchangeKind::Buy
            {
                Amounts {
                    outgoing: incoming,
                    incoming: main,
                }
            } else {
                Amounts {
                    outgoing: main,
                    incoming,
                }
            },
        )
    }
    /// The two conserved commodity quantities, independent of inventory relief
    /// or reporting. Inference and actual posting use the same exchange math.
    pub fn quantities(&self, precision: impl Fn(Sym) -> u32) -> Result<(Quantity, Quantity), Code> {
        let quantity = self.quantity.ok_or(Code::InvalidAmount)?;
        if quantity.rounded(precision(quantity.unit)) != quantity {
            return Err(Code::InvalidAmount);
        }
        if let Some(received) = self.received {
            if received.value < Money::ZERO
                || received.rounded(precision(received.unit)) != received
            {
                return Err(Code::InvalidAmount);
            }
            if quantity.unit == received.unit && quantity.value != received.value {
                return Err(Code::Assertion);
            }
            if let Some(price) = self.price {
                if price.value <= Money::ZERO {
                    return Err(Code::InvalidAmount);
                }
                let (base, expected) = if price.unit == quantity.unit {
                    (received, quantity)
                } else if price.unit == received.unit {
                    (quantity, received)
                } else {
                    return Err(Code::UnitMismatch);
                };
                let value = base.value.checked_mul(price.value).ok_or(Code::Overflow)?;
                if Quantity::new(value, price.unit).rounded(precision(price.unit)) != expected {
                    return Err(Code::Assertion);
                }
            }
            return Ok((quantity, received));
        }
        if self.action != Action::Exchange {
            return Ok((quantity, quantity));
        }
        let price = self.price.ok_or(Code::MissingPrice)?;
        if price.value <= Money::ZERO || quantity.value < Money::ZERO {
            return Err(Code::InvalidAmount);
        }
        let paid = Quantity::new(
            quantity
                .value
                .checked_mul(price.value)
                .ok_or(Code::Overflow)?,
            price.unit,
        )
        .rounded(precision(price.unit));
        if self.exchange == ExchangeKind::Buy {
            Ok((paid, quantity))
        } else {
            Ok((quantity, paid))
        }
    }
}
/// One pre-post inventory read: targets use net balance, `all` uses positive
/// parcels, and endpoint identity keeps aliases in the same conservation row.
#[derive(Clone, Copy, Debug)]
pub struct Inventory {
    pub account: Sym,
    pub balance: Money,
    pub available: Money,
}
#[derive(Clone, Debug, thiserror::Error)]
pub enum Error {
    #[error("an entity's via must name one physical account")]
    Inventory(Code),
    #[error("a required occurrence input is missing")]
    Omitted(crate::InputId),
    #[error("the compound flow contains an invalid component")]
    Invalid,
    #[error("{0}")]
    Inference(&'static str),
    #[error("the compound flow needs a total to resolve its remainder or share")]
    MissingTotal,
    #[error("only one leg can receive the remainder")]
    MultipleRemainders,
    #[error("the split's legs and carved items do not conserve its stated total")]
    Imbalance,
    #[error("compound legs use different units; state an explicit exchange")]
    UnitMismatch,
    #[error("the balance target would require a flow in the opposite direction")]
    TargetDirection,
    #[error("an item under a split needs a remainder leg to name its other end")]
    MissingRemainder,
    #[error("decimal capacity exceeded while binding the compound flow")]
    Overflow,
    #[error("all needs one unambiguous commodity held at its source")]
    AmbiguousUnit,
    #[error("{message}")]
    Expression { code: Code, message: String },
}
impl Error {
    pub fn code(&self) -> Code {
        match self {
            Self::Inventory(code) | Self::Expression { code, .. } => *code,
            Self::UnitMismatch => Code::UnitMismatch,
            Self::Overflow => Code::Overflow,
            Self::MissingTotal | Self::AmbiguousUnit | Self::Inference(_) => Code::Inference,
            _ => Code::Assertion,
        }
    }
}
impl Flow {
    /// Capture every balance-dependent input before any posting. The usual
    /// program fits on the stack; only unusually wide splits spill scratch.
    pub fn bind<'a>(
        &self,
        header: &Event,
        book: &'a Book,
        inventory: impl Fn(Sym, Sym) -> Result<Inventory, Error>,
        all_unit: impl Fn(Sym) -> Option<Sym>,
        evaluate: impl Fn(ExprId, Option<&Part>) -> Result<Quantity, Error>,
    ) -> Result<SmallVec<[Bound<'a>; 8]>, Error> {
        self.bind_reading(
            header,
            book,
            inventory,
            all_unit,
            |id, part| evaluate(id, part.map(|(_, p)| p)),
            |q, _| Ok(q),
        )
    }
    pub(crate) fn bind_reading<'a>(
        &self,
        header: &Event,
        book: &'a Book,
        inventory: impl Fn(Sym, Sym) -> Result<Inventory, Error>,
        all_unit: impl Fn(Sym) -> Option<Sym>,
        evaluate: impl Fn(ExprId, Option<(usize, &Part)>) -> Result<Quantity, Error>,
        literal: impl Fn(Quantity, Option<usize>) -> Result<Quantity, Error>,
    ) -> Result<SmallVec<[Bound<'a>; 8]>, Error> {
        Ok(self
            .bind_operands(
                header,
                book,
                inventory,
                all_unit,
                evaluate,
                Operands {
                    control: Never,
                    literal,
                    hole: |_, _| None,
                },
            )?
            .motions)
    }
    pub(crate) fn bind_operands<'a>(
        &self,
        header: &Event,
        book: &'a Book,
        inventory: impl Fn(Sym, Sym) -> Result<Inventory, Error>,
        all_unit: impl Fn(Sym) -> Option<Sym>,
        evaluate: impl Fn(ExprId, Option<(usize, &Part)>) -> Result<Quantity, Error>,
        operands: Operands<
            impl Fn(Quantity, Option<usize>) -> Result<Quantity, Error>,
            impl Fn(PartId, Sym) -> Option<Quantity>,
            impl Control,
        >,
    ) -> Result<Binding<'a>, Error> {
        if operands.control.cancelled() {
            return Err(Error::Invalid);
        }
        if !self.valid {
            return Err(Error::Invalid);
        }
        let precision = |unit| book.precision(unit);
        let signed_target = |account, value: Money| {
            if book.is_debt(account) { -value } else { value }
        };
        let mut holes: SmallVec<[(PartId, &Part); 4]> = SmallVec::new();
        let quantity = if let Some(total) = self.total {
            Some(match total {
                Amount::Exact(quantity) => (operands.literal)(quantity, None)?,
                Amount::Expression(expression) => evaluate(expression, None)?,
                Amount::All(requested) => {
                    let unit = requested
                        .or_else(|| all_unit(header.from))
                        .ok_or(Error::AmbiguousUnit)?;
                    Quantity::new(inventory(header.from, unit)?.available, unit)
                }
                Amount::Share {
                    ratio,
                    of: Some(quantity),
                } => Quantity::new(
                    ratio
                        .scale(quantity.value, precision(quantity.unit))
                        .ok_or(Error::Overflow)?,
                    quantity.unit,
                )
                .rounded(precision(quantity.unit)),
                _ => return Err(Error::MissingTotal),
            })
        } else {
            header
                .quantity
                .filter(|_| !header.unknown.contains(crate::QuantitySlot::Main))
        };
        let has_total = quantity.is_some();
        let parts = &book.parts[self.parts.clone()];
        // Resolve every operand against the same pre-post reading. A missing
        // input omits only its dependent component; no zero amount is invented.
        let resolved: SmallVec<[Option<Amount>; 8]> = parts
            .iter()
            .enumerate()
            .map(|(offset, part)| {
                let index = self.parts.start + offset;
                let amount = match part.amount {
                    Amount::Hole(unit) => {
                        let id = PartId::new(index).map_err(|_| Error::Overflow)?;
                        match (operands.hole)(id, unit) {
                            Some(quantity) => Amount::Exact(quantity),
                            None => {
                                holes.push((id, part));
                                return Ok(None);
                            }
                        }
                    }
                    Amount::Expression(id) => match evaluate(id, Some((index, part))) {
                        Ok(q) => Amount::Exact(q),
                        Err(Error::Omitted(_)) => return Ok(None),
                        Err(e) => return Err(e),
                    },
                    Amount::Exact(q) => Amount::Exact((operands.literal)(q, Some(index))?),
                    Amount::Share { ratio, of: Some(q) } => Amount::Share {
                        ratio,
                        of: Some((operands.literal)(q, Some(index))?),
                    },
                    amount => amount,
                };
                Ok(Some(amount))
            })
            .collect::<Result<_, Error>>()?;
        let incomplete = !holes.is_empty();
        let amounts = || {
            parts
                .iter()
                .enumerate()
                .zip(&resolved)
                .filter_map(|((offset, part), amount)| {
                    amount.map(|amount| (self.parts.start + offset, part, amount))
                })
        };
        let unit = quantity
            .map(|q| q.unit)
            .or_else(|| {
                amounts().find_map(|(_, part, amount)| match amount {
                    Amount::Exact(q) | Amount::Target(q) => Some(q.unit),
                    Amount::Share { of: Some(q), .. } => Some(q.unit),
                    Amount::All(unit) => unit.or_else(|| all_unit(part.from)),
                    _ => None,
                })
            })
            .or_else(|| {
                holes.first().and_then(|(_, part)| {
                    if let Amount::Hole(unit) = part.amount {
                        Some(unit)
                    } else {
                        None
                    }
                })
            })
            .ok_or(Error::AmbiguousUnit)?;
        let dynamic = self.has_targets;
        let mut bound = SmallVec::<[Bound<'a>; 8]>::new();
        let mut remainder = None;
        let mut exchange = None;
        let mut legs = Money::ZERO;
        let mut carved = Money::ZERO;
        let mut discount = Money::ZERO;
        let has_legs = self.has_legs;
        for (index, part, amount) in amounts() {
            let site = book.part_source(index);
            if matches!(amount, Amount::Remainder) {
                if remainder.replace((site, part)).is_some() {
                    return Err(Error::MultipleRemainders);
                }
                continue;
            }
            let quantity = match amount {
                Amount::Exact(q) => q,
                Amount::Share { ratio, of } => {
                    let base = of.or(quantity).ok_or(Error::MissingTotal)?;
                    Quantity::new(
                        ratio
                            .scale(base.value, precision(base.unit))
                            .ok_or(Error::Overflow)?,
                        base.unit,
                    )
                    .rounded(precision(base.unit))
                }
                // These become exact affine constraints on the final balances.
                Amount::Target(q) => Quantity::new(Money::ZERO, q.unit),
                Amount::All(requested) => {
                    let unit = requested.unwrap_or(unit);
                    Quantity::new(inventory(part.from, unit)?.available, unit)
                }
                Amount::Remainder | Amount::Hole(_) => unreachable!(),
                Amount::Expression(_) => {
                    unreachable!("computed operands were captured before binding")
                }
            };
            if quantity.value < Money::ZERO {
                return Err(Error::Imbalance);
            }
            let headed_exchange = header.received.is_some() || header.price.is_some();
            if headed_exchange && !matches!(part.role, Role::Leg { .. } | Role::Discount) {
                bound.push(Bound {
                    site,
                    part: Some(part),
                    quantity,
                    received: None,
                    from: part.from,
                    to: part.to,
                });
                continue;
            }
            if quantity.unit != unit {
                // Without an explicit aggregate, each commodity is conserved
                // independently; a multi-unit split is not an implicit exchange.
                if !has_total && matches!(part.role, Role::Leg { .. }) {
                    bound.push(Bound {
                        site,
                        part: Some(part),
                        quantity,
                        received: None,
                        from: part.from,
                        to: part.to,
                    });
                    continue;
                }
                if matches!(part.role, Role::Leg { .. })
                    && matches!(amount, Amount::Exact(_))
                    && has_total
                {
                    if exchange.replace((site, part, quantity)).is_some() {
                        return Err(Error::MultipleRemainders);
                    }
                    continue;
                }
                return Err(Error::UnitMismatch);
            }
            let total = match part.role {
                Role::Leg { .. } => &mut legs,
                Role::Carve => &mut carved,
                Role::Discount => &mut discount,
                _ => {
                    bound.push(Bound {
                        site,
                        part: Some(part),
                        quantity,
                        received: None,
                        from: part.from,
                        to: part.to,
                    });
                    continue;
                }
            };
            *total = total.checked_add(quantity.value).ok_or(Error::Overflow)?;
            if part.role != Role::Discount {
                bound.push(Bound {
                    site,
                    part: Some(part),
                    quantity,
                    received: None,
                    from: part.from,
                    to: part.to,
                });
            }
        }
        if exchange.is_some() && remainder.is_some() {
            return Err(Error::MultipleRemainders);
        }
        if exchange.is_some() && dynamic {
            return Err(Error::Inference(
                "a foreign-currency leg cannot share a balance target; state the exchange separately",
            ));
        }
        if remainder.is_some() && quantity.is_none() {
            return Err(Error::MissingTotal);
        }
        let total = quantity
            .map_or_else(|| legs.checked_add(carved), |q| Some(q.value))
            .ok_or(Error::Overflow)?;
        let rest = total
            .checked_sub(legs)
            .and_then(|n| n.checked_sub(carved))
            .and_then(|n| n.checked_sub(discount))
            .ok_or(Error::Overflow)?;
        if !incomplete && rest < Money::ZERO {
            return Err(Error::Imbalance);
        }
        if let Some((site, part, own)) = exchange {
            if rest <= Money::ZERO {
                return Err(Error::Imbalance);
            }
            let rest = Quantity::new(rest, unit);
            let incoming = matches!(part.role, Role::Leg { incoming: true });
            let item = Bound {
                site,
                part: Some(part),
                quantity: if incoming { own } else { rest },
                received: Some(if incoming { rest } else { own }),
                from: part.from,
                to: part.to,
            };
            let at = bound
                .iter()
                .position(|b| b.part.unwrap().location.span.start > part.location.span.start)
                .unwrap_or(bound.len());
            bound.insert(at, item);
        }
        if has_legs && remainder.is_none() && exchange.is_none() && !self.implicit_remainder {
            if bound
                .iter()
                .any(|b| !matches!(b.part.unwrap().role, Role::Leg { .. }))
            {
                return Err(Error::MissingRemainder);
            }
            if !incomplete && !dynamic && !rest.is_zero() {
                return Err(Error::Imbalance);
            }
        }
        let (from, to) = remainder.map_or((header.from, header.to), |(_, p)| (p.from, p.to));
        for item in &mut bound {
            match item.part.unwrap().role {
                Role::Carve | Role::Add | Role::Deduct => {
                    item.from = from;
                    item.to = to;
                    if item.part.unwrap().role == Role::Deduct {
                        std::mem::swap(&mut item.from, &mut item.to)
                    }
                }
                _ => {}
            }
        }
        let mut residual = None;
        if (!rest.is_zero() || dynamic)
            && (!has_legs || remainder.is_some() || self.implicit_remainder)
            && quantity.is_some()
        {
            let value = Bound {
                site: remainder.and_then(|(site, _)| site),
                part: remainder.map(|(_, part)| part),
                quantity: Quantity::new(rest, unit),
                received: None,
                from,
                to,
            };
            // A base flow/remainder precedes its items, as in the authored program.
            let at = if let Some((_, part)) = remainder {
                bound
                    .iter()
                    .position(|b| b.part.unwrap().location.span.start > part.location.span.start)
                    .unwrap_or(bound.len())
            } else if has_legs {
                bound
                    .iter()
                    .position(|b| !matches!(b.part.unwrap().role, Role::Leg { .. }))
                    .unwrap_or(bound.len())
            } else {
                0
            };
            if incomplete {
                residual = Some(value);
            } else {
                bound.insert(at, value);
            }
        }
        if dynamic {
            bind_targets(
                &mut bound,
                quantity.filter(|_| !incomplete),
                discount,
                inventory,
                signed_target,
                precision(unit),
                &operands.control,
            )?;
        }
        bound.retain(|value| {
            !value.quantity.value.is_zero()
                || value
                    .part
                    .is_some_and(|part| matches!(part.amount, Amount::Hole(_)))
        });
        Ok(Binding {
            motions: bound,
            holes,
            residual,
        })
    }
}

fn bind_targets(
    bound: &mut [Bound<'_>],
    total: Option<Quantity>,
    discount: Money,
    inventory: impl Fn(Sym, Sym) -> Result<Inventory, Error>,
    signed_target: impl Fn(Sym, Money) -> Money,
    precision: u32,
    control: impl Control + Copy,
) -> Result<(), Error> {
    use crate::linear::{Equation, add_term, rational};
    let variables: SmallVec<[usize; 8]> = bound
        .iter()
        .enumerate()
        .filter(|(_, value)| {
            value
                .part
                .is_none_or(|part| matches!(part.amount, Amount::Target(_) | Amount::Remainder))
        })
        .map(|(index, _)| index)
        .collect();
    let endpoints: SmallVec<[(Sym, Sym); 8]> = bound
        .iter()
        .map(|value| {
            Ok((
                inventory(value.from, value.quantity.unit)?.account,
                inventory(value.to, value.quantity.unit)?.account,
            ))
        })
        .collect::<Result<_, Error>>()?;
    let equation = |expected: Money, coefficient: &dyn Fn(usize, &Bound<'_>) -> i32| {
        let mut row = Equation {
            value: rational(expected),
            ..Equation::default()
        };
        for (index, value) in bound.iter().enumerate() {
            let factor = coefficient(index, value);
            if factor == 0 {
                continue;
            }
            if let Ok(column) = variables.binary_search(&index) {
                add_term(&mut row.terms, column, rational(Money::from(factor)));
            } else {
                row.value -= rational(value.quantity.value) * rational(Money::from(factor));
            }
        }
        row
    };
    let mut rows = Vec::with_capacity(variables.len() + 1);
    for value in bound.iter() {
        let Some(part) = value.part else { continue };
        let (account, target) = match part.amount {
            Amount::Target(q) => {
                let account = if matches!(part.role, Role::Leg { incoming: true }) {
                    value.from
                } else {
                    value.to
                };
                let account = inventory(account, q.unit)?.account;
                (account, signed_target(account, q.value))
            }
            _ => continue,
        };
        let expected = target
            .checked_sub(inventory(account, value.quantity.unit)?.balance)
            .ok_or(Error::Overflow)?;
        rows.push(equation(expected, &|index, _| {
            i32::from(endpoints[index].1 == account) - i32::from(endpoints[index].0 == account)
        }));
    }
    if let Some(total) = total {
        rows.push(equation(
            total.value.checked_sub(discount).ok_or(Error::Overflow)?,
            &|_, value| {
                i32::from(
                    value
                        .part
                        .is_none_or(|part| matches!(part.role, Role::Leg { .. } | Role::Carve)),
                )
            },
        ));
    }
    let solved = crate::linear::solve_controlled(rows, variables.len(), precision, control);
    if control.cancelled() {
        return Err(Error::Invalid);
    }
    for (index, value) in variables.into_iter().zip(solved) {
        let value = value.map_err(Error::Inference)?;
        if value < Money::ZERO {
            return Err(Error::TargetDirection);
        }
        bound[index].quantity.value = value;
    }
    Ok(())
}
