//! Cost components explain one physical parcel. Improvements add basis, never
//! quantity. Every write to a component and the parcel's cached sum shares the
//! fold's transaction, including a speculative forecast or a failed sale.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PartKind {
    Acquisition,
    Improvement,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct AssetPart {
    pub asset: Sym,
    pub source: Anchor,
    pub kind: PartKind,
    pub recorded: Day,
    pub acquired: Day,
    pub cost: Option<Money>,
    pub basis: Option<Money>,
    pub location: Location,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Consumption {
    pub day: Day,
    pub part: usize,
    pub amount: Quantity,
    pub law: Anchor,
    pub cause: Anchor,
    pub location: Location,
}
impl Run {
    pub fn parts(&self, asset: Sym) -> impl Iterator<Item = &AssetPart> {
        self.asset_parts
            .iter()
            .filter(move |part| part.asset == asset)
    }
}
impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn capital_asset(&self, event: &Event) -> Option<(Sym, bool)> {
        if !self.book.is_asset(event.attribution.object)
            || !self.book.purpose_roots(event.attribution.purpose).capital()
        {
            return None;
        }
        let asset_side = |account| self.book.owned(account) && !self.book.is_debt(account);
        let from = asset_side(event.from);
        let to = asset_side(event.to);
        let holding = if to { event.to } else { event.from };
        (from != to && self.book.owner(holding) == self.book.owner(event.attribution.object))
            .then_some((event.attribution.object, to))
    }
    pub(super) fn asset_parcel(&self, asset: Sym) -> Result<(usize, usize), Fault> {
        let position = self
            .state
            .run
            .index
            .get(&PositionKey {
                place: Place::Account(asset),
                unit: asset,
            })
            .copied()
            .ok_or_else(|| Fault::new(Code::Insufficient, "asset has not been acquired"))?;
        let parcel = self.state.run.positions[position].head();
        if self.state.run.positions[position].balance != Money::ONE || parcel == NONE {
            return Err(Fault::new(Code::Insufficient, "asset is no longer held"));
        }
        Ok((position, parcel as usize))
    }
    pub(super) fn add_asset_part(
        &mut self,
        asset: Sym,
        event: &Event,
        cost: Option<Money>,
        acquired: Day,
        kind: PartKind,
    ) -> Result<(), Fault> {
        let original = self.state.run.parts(asset).next();
        if kind == PartKind::Acquisition && original.is_some() {
            return Err(Fault::new(
                Code::Duplicate,
                "asset acquisition was already recorded",
            ));
        }
        if kind == PartKind::Improvement && original.is_none() {
            return Err(Fault::new(
                Code::Insufficient,
                "an improvement needs an acquired asset",
            ));
        }
        if cost.is_some_and(|cost| cost < Money::ZERO) {
            return Err(Fault::new(
                Code::InvalidAmount,
                "asset cost cannot be negative",
            ));
        }
        self.state.run.asset_parts.push(AssetPart {
            asset,
            source: event.anchor,
            kind,
            recorded: event.day,
            acquired,
            cost,
            basis: cost,
            location: event.location,
        });
        Ok(())
    }
    pub(super) fn acquire_asset(
        &mut self,
        event: &Event,
        origin: HistoryOrigin,
        basis: Option<Money>,
    ) -> Result<(), Fault> {
        if !self.book.is_asset(event.to) || !self.book.owned(event.to) {
            return Err(Fault::new(
                Code::WrongKind,
                "an acquisition needs an owned physical asset",
            ));
        }
        if event.quantity != Some(Quantity::new(Money::ONE, event.to)) {
            return Err(Fault::new(
                Code::InvalidAmount,
                "an asset acquisition holds one unit in its own commodity",
            ));
        }
        let acquired = event.acquired.unwrap_or(event.day);
        if acquired > event.day {
            return Err(Fault::new(
                Code::InvalidDate,
                "asset acquisition date is after its recording",
            ));
        }
        self.add_asset_part(event.to, event, basis, acquired, PartKind::Acquisition)?;
        self.opening_with_basis(event, origin, basis)
    }
    pub(super) fn capitalize_asset(
        &mut self,
        asset: Sym,
        event: &Event,
        posting: usize,
    ) -> Result<(), Fault> {
        let quantity = self.state.run.postings[posting]
            .outgoing(&self.state.run)
            .known();
        let cost = if let Some(basis) = event.basis {
            self.observed_value(basis, event)
        } else {
            quantity.and_then(|quantity| self.observed_value(quantity, event))
        };
        if self.state.run.parts(asset).next().is_some() {
            let (_, parcel) = self.asset_parcel(asset)?;
            let basis = self
                .state
                .run
                .parcels
                .basis(parcel)
                .zip(cost)
                .map(|(basis, cost)| basis.checked_add(cost).ok_or_else(Fault::overflow))
                .transpose()?;
            self.add_asset_part(asset, event, cost, event.day, PartKind::Improvement)?;
            self.state
                .memory
                .undo
                .push(Undo::Parcel(parcel, self.state.run.parcels.state(parcel)));
            self.state.run.parcels.basis[parcel] = basis.unwrap_or(Money::ZERO);
            self.state.run.parcels.metadata[parcel].status =
                ParcelStatus::from_known(basis.is_some());
        } else {
            let mut opening = event.clone();
            opening.action = Action::Acquire;
            opening.to = asset;
            opening.quantity = Some(Quantity::new(Money::ONE, asset));
            opening.basis = cost.map(|cost| Quantity::new(cost, self.book.base));
            opening.acquired = Some(event.day);
            self.acquire_asset(&opening, HistoryOrigin::Posting(posting), cost)?;
        }
        Ok(())
    }
    pub(super) fn sell_asset(
        &mut self,
        asset: Sym,
        event: &Event,
        movement: &mut Movement,
        posting: usize,
    ) -> Result<(), Fault> {
        let (position, _) = self.asset_parcel(asset)?;
        let mut disposal = event.clone();
        disposal.from = asset;
        let plan = self.relief(position, Money::ONE, &disposal, Sym(0))?;
        let proceeds = movement
            .quantities
            .incoming
            .known()
            .and_then(|quantity| self.observed_value(quantity, event));
        self.realize(
            &disposal,
            Quantity::new(Money::ONE, asset),
            proceeds,
            &plan.takes,
            movement,
        )?;
        self.consume(position, &plan)?;
        self.state.save_position(position);
        self.state.run.positions[position].balance = Money::ZERO;
        self.state
            .record(position, event.day, HistoryOrigin::Posting(posting));
        if let Some(proceeds) = proceeds {
            self.rate((asset, self.book.base), event.day, proceeds, event.anchor);
        }
        if movement.gain.is_none() {
            if let Some(id) = self.state.run.postings[posting].detail {
                self.state
                    .run
                    .amount_details
                    .get_mut(id.index())
                    .expect("new motion detail is mutable")
                    .gain_known = false;
            } else {
                let amounts = self.state.run.postings[posting].amounts(&self.state.run);
                let (_, detail) = self.amount_detail(amounts, [BasisKnowledge::Known; 2], false)?;
                self.state
                    .run
                    .postings
                    .get_mut(posting)
                    .expect("new posting is mutable")
                    .detail = detail;
            }
        }
        self.state
            .run
            .postings
            .get_mut(posting)
            .expect("the asset's new posting is mutable")
            .gain = movement.gain.unwrap_or(Money::ZERO);
        Ok(())
    }
    pub(super) fn consume_asset_part(
        &mut self,
        index: usize,
        quantity: Quantity,
        rule: &Rule,
        day: Day,
        cause: Anchor,
    ) -> Result<(), Fault> {
        let requested = self.value(quantity, day)?;
        if requested < Money::ZERO {
            return Err(Fault::new(
                Code::InvalidAmount,
                "basis consumption cannot be negative",
            ));
        }
        let part = self.state.run.asset_parts[index];
        let (_, parcel) = self.asset_parcel(part.asset)?;
        let part_basis = part.basis.ok_or_else(|| {
            Fault::new(
                Code::Inference,
                "basis consumption needs a known component cost",
            )
        })?;
        let applied = requested.min(part_basis);
        let basis = self.state.run.parcels.basis[parcel]
            .checked_sub(applied)
            .ok_or_else(Fault::overflow)?;
        if !applied.is_zero() {
            self.state
                .memory
                .undo
                .push(Undo::Parcel(parcel, self.state.run.parcels.state(parcel)));
            self.state.memory.undo.push(Undo::AssetPart(index, part));
            self.state.run.parcels.basis[parcel] = basis;
            self.state.run.asset_parts[index].basis = Some(
                part_basis
                    .checked_sub(applied)
                    .ok_or_else(Fault::overflow)?,
            );
            self.state.run.consumptions.push(Consumption {
                day,
                part: index,
                amount: Quantity::new(applied, self.book.base),
                law: rule.anchor,
                cause,
                location: rule.location,
            });
        }
        if applied < requested {
            self.state.run.diagnostics.push(Diagnostic::error(
                Code::Law,
                rule.location,
                "asset consumption is limited to this component's remaining basis",
            ));
        }
        Ok(())
    }
    pub(super) fn pre_disposal(&mut self, asset: Sym, day: Day) -> Result<(), Fault> {
        let book = self.book;
        for &binding in &book.governance.timed {
            let rule = &book.rules[binding.rule];
            if binding.subject != asset
                || !rule
                    .steps(book)
                    .iter()
                    .any(|step| matches!(step.kind, Instruction::Consume(_)))
            {
                continue;
            }
            let first = match rule.trigger {
                Trigger::Month => day.month_start(),
                Trigger::Year => day.year_start(),
                _ => continue,
            };
            if binding.overlaps(first, day) {
                let event = super::calendar::occasion(book, binding, (first, day), day);
                self.timed_rule(&event, binding, true)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "acquisitions_tests.rs"]
mod tests;
