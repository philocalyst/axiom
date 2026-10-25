//! Law-directed loss matching changes the authoritative parcels. Only a loss
//! waiting for a future acquisition has separate state; it is never a holding.
use super::*;
use crate::scalar::Span as CalendarSpan;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct PendingCarry {
    pub owner: Sym,
    pub unit: Sym,
    pub sold: Day,
    pub held_since: Day,
    pub within: CalendarSpan,
    pub quantity: Money,
    pub amount: Money,
    pub from: Anchor,
    pub law: Anchor,
    pub cause: Anchor,
    pub location: Location,
    order: usize,
}
#[derive(Clone, Debug, Serialize)]
pub struct BasisAdjustment {
    pub day: Day,
    pub owner: Sym,
    pub from: Anchor,
    pub to: Anchor,
    pub quantity: Quantity,
    pub amount: Quantity,
    pub law: Anchor,
    pub cause: Anchor,
    pub location: Location,
}
pub(super) struct Loss {
    pub realized: usize,
    pub amount: Quantity,
    pub unit: Sym,
    pub within: CalendarSpan,
}
struct Replacement {
    acquired: Day,
    origin: Anchor,
    whole: Money,
    quantity: Money,
    amount: Money,
}
fn within(left: Day, right: Day, span: CalendarSpan) -> bool {
    span.after(left).is_none_or(|last| right <= last)
        && span.after(right).is_none_or(|last| left <= last)
}

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn carry_loss(
        &mut self,
        rule: &Rule,
        event: &Event,
        step: usize,
        loss: Loss,
    ) -> Result<(), Fault> {
        let Loss {
            realized,
            amount,
            unit,
            within: span,
        } = loss;
        let slice = &self.state.run.realizations[realized];
        let amount = self.value(amount, event.day)?;
        let gain = slice.gain.ok_or_else(|| {
            Fault::new(Code::Inference, "loss carry needs known basis and proceeds")
        })?;
        if gain >= Money::ZERO
            || amount <= Money::ZERO
            || amount > -gain
            || unit != slice.quantity.unit
            || span.months < 0
            || span.days < 0
        {
            return Err(Fault::new(
                Code::InvalidAmount,
                "carry needs a positive part of this parcel's loss, its commodity and a nonnegative window",
            ));
        }
        let mut request = PendingCarry {
            owner: self.book.owner(slice.from),
            unit,
            sold: event.day,
            held_since: slice.held_since,
            within: span,
            quantity: slice.quantity.value,
            amount,
            from: slice.origin,
            law: rule.anchor,
            cause: event.anchor,
            location: rule.steps(self.book)[step].location,
            order: realized,
        };
        let mut hash = blake3::Hasher::new();
        hash.update(&slice.anchor.0);
        hash.update(&rule.anchor.0);
        hash.update(&(step as u64).to_le_bytes());
        let mut key = Anchor::default();
        key.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
        self.match_carry(&mut request, event.day, false)?;
        if request.quantity > Money::ZERO && request.amount > Money::ZERO {
            let old = self.state.run.pending_carries.insert(key, request);
            self.state.memory.undo.push(Undo::Carry(key, old));
        }
        Ok(())
    }

    /// Group by acquisition identity before allocating a matched portion over
    /// parcels. Moving part of an acquisition to another account cannot make
    /// it additional replacement capacity or change its proportion of cost.
    fn match_carry(
        &mut self,
        request: &mut PendingCarry,
        day: Day,
        future: bool,
    ) -> Result<(), Fault> {
        let mut groups = SmallVec::<[(Day, Anchor, Money); 8]>::new();
        for index in self.state.run.parcels.live() {
            let lots = &self.state.run.parcels;
            let position = &self.state.run.positions[lots.position[index] as usize];
            let acquired = lots.acquired[index];
            if position.key.unit != request.unit
                || position.key.place.owner(self.book) != request.owner
                || lots.origin[index] == request.from
                || lots.origin[index] == Anchor::default()
                || lots.metadata[index].status.wash_matched()
                || acquired > day
                || future && acquired < request.sold
                || !within(acquired, request.sold, request.within)
            {
                continue;
            }
            if let Some((_, _, quantity)) = groups
                .iter_mut()
                .find(|(date, origin, _)| *date == acquired && *origin == lots.origin[index])
            {
                *quantity = quantity
                    .checked_add(lots.quantity[index])
                    .ok_or_else(Fault::overflow)?;
            } else {
                groups.push((acquired, lots.origin[index], lots.quantity[index]));
            }
        }
        groups.sort_by_key(|&(date, _, _)| std::cmp::Reverse(date));
        let mut losses = Shares::new(
            request.amount,
            request.quantity,
            self.book.precision(self.book.base),
        )?;
        let mut left = request.quantity;
        let mut carried = Money::ZERO;
        for (acquired, origin, whole) in groups {
            if left.is_zero() {
                break;
            }
            let quantity = left.min(whole);
            let amount = losses.take(quantity)?;
            self.match_acquisition(
                request,
                day,
                Replacement {
                    acquired,
                    origin,
                    whole,
                    quantity,
                    amount,
                },
            )?;
            left = left.checked_sub(quantity).ok_or_else(Fault::overflow)?;
            carried = carried.checked_add(amount).ok_or_else(Fault::overflow)?;
        }
        request.quantity = left;
        request.amount = request
            .amount
            .checked_sub(carried)
            .ok_or_else(Fault::overflow)?;
        Ok(())
    }

    fn match_acquisition(
        &mut self,
        request: &PendingCarry,
        day: Day,
        replacement: Replacement,
    ) -> Result<(), Fault> {
        let Replacement {
            acquired,
            origin,
            whole,
            quantity,
            amount,
        } = replacement;
        let candidates: SmallVec<[usize; 8]> = self
            .state
            .run
            .parcels
            .live()
            .filter(|&index| {
                let lots = &self.state.run.parcels;
                let position = &self.state.run.positions[lots.position[index] as usize];
                lots.origin[index] == origin
                    && lots.acquired[index] == acquired
                    && !lots.metadata[index].status.wash_matched()
                    && position.key.unit == request.unit
                    && position.key.place.owner(self.book) == request.owner
            })
            .collect();
        let mut quantities = Shares::new(quantity, whole, self.book.precision(request.unit))?;
        let mut amounts = Shares::new(amount, quantity, self.book.precision(self.book.base))?;
        for index in candidates {
            let matched = quantities.take(self.state.run.parcels.quantity[index])?;
            if matched.is_zero() {
                continue;
            }
            let old = self.state.run.parcels.state(index);
            let basis = Shares::new(old.basis, old.quantity, self.book.precision(self.book.base))?
                .take(matched)?;
            let seed = ParcelSeed {
                position: old.position,
                quantity: matched,
                basis: basis
                    .checked_add(amounts.take(matched)?)
                    .ok_or_else(Fault::overflow)?,
                acquired,
                held_since: old.held_since.min(request.held_since),
                status: old.status.with_match(),
                carriage: old.carriage,
                origin,
                provenance: old.provenance,
                tie: old.tie,
            };
            self.state.memory.undo.push(Undo::Parcel(index, old));
            if matched == old.quantity {
                self.state.run.parcels.basis[index] = seed.basis;
                self.state.run.parcels.held_since[index] = seed.held_since;
                self.state.run.parcels.metadata[index].status = old.status.with_match();
            } else {
                self.state.run.parcels.quantity[index] = old
                    .quantity
                    .checked_sub(matched)
                    .ok_or_else(Fault::overflow)?;
                self.state.run.parcels.basis[index] =
                    old.basis.checked_sub(basis).ok_or_else(Fault::overflow)?;
                self.state.run.parcels.push(
                    &mut self.state.run.positions,
                    seed,
                    &mut self.state.memory.undo,
                )?;
            }
        }
        self.state.run.adjustments.push(BasisAdjustment {
            day,
            owner: request.owner,
            from: request.from,
            to: origin,
            quantity: Quantity::new(quantity, request.unit),
            amount: Quantity::new(amount, self.book.base),
            law: request.law,
            cause: request.cause,
            location: request.location,
        });
        Ok(())
    }

    pub(super) fn match_pending_carries(
        &mut self,
        account: Sym,
        unit: Sym,
        day: Day,
    ) -> Result<(), Fault> {
        let owner = self.book.owner(account);
        let mut waiting: SmallVec<[(Day, usize, Anchor); 8]> = self
            .state
            .run
            .pending_carries
            .iter()
            .filter(|(_, request)| {
                request.owner == owner
                    && request.unit == unit
                    && request.sold <= day
                    && within(request.sold, day, request.within)
            })
            .map(|(&key, request)| (request.sold, request.order, key))
            .collect();
        waiting.sort_unstable();
        for (_, _, key) in waiting {
            let old = self.state.run.pending_carries[&key];
            let mut request = old;
            self.match_carry(&mut request, day, true)?;
            self.state.memory.undo.push(Undo::Carry(key, Some(old)));
            if request.quantity.is_zero() || request.amount.is_zero() {
                self.state.run.pending_carries.remove(&key);
            } else {
                self.state.run.pending_carries.insert(key, request);
            }
        }
        Ok(())
    }

    pub(super) fn expire_carries(&mut self, day: Day) {
        let expired: SmallVec<[Anchor; 8]> = self
            .state
            .run
            .pending_carries
            .iter()
            .filter(|(_, carry)| {
                carry
                    .within
                    .after(carry.sold)
                    .is_some_and(|last| last <= day)
            })
            .map(|(&key, _)| key)
            .collect();
        for key in expired {
            self.state.memory.undo.push(Undo::Carry(
                key,
                self.state.run.pending_carries.remove(&key),
            ));
        }
    }
}
