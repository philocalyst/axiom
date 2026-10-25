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
    pub cost: Money,
    pub basis: Money,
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
impl Fold<'_> {
    pub(super) fn capital_asset(&self, event: &Event) -> Option<(Sym, bool)> {
        if !self.book.is_asset(event.attribution.object)
            || !self.book.is_a(event.attribution.purpose, "capital")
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
            .run
            .index
            .get(&PositionKey {
                place: Place::Account(asset),
                unit: asset,
            })
            .copied()
            .ok_or_else(|| Fault::new(Code::Insufficient, "asset has not been acquired"))?;
        let parcel = self.run.positions[position].head();
        if self.run.positions[position].balance != Money::ONE || parcel == NONE {
            return Err(Fault::new(Code::Insufficient, "asset is no longer held"));
        }
        Ok((position, parcel as usize))
    }
    pub(super) fn add_asset_part(
        &mut self,
        asset: Sym,
        event: &Event,
        cost: Money,
        acquired: Day,
        kind: PartKind,
    ) -> Result<(), Fault> {
        let original = self.run.parts(asset).next();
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
        if cost < Money::ZERO {
            return Err(Fault::new(
                Code::InvalidAmount,
                "asset cost cannot be negative",
            ));
        }
        self.run.asset_parts.push(AssetPart {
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
    pub(super) fn capitalize_asset(
        &mut self,
        asset: Sym,
        event: &Event,
        posting: usize,
    ) -> Result<(), Fault> {
        let quantity = event
            .quantity
            .ok_or_else(|| Fault::new(Code::InvalidAmount, "capital payment needs an amount"))?;
        let cost = self.value(quantity, event.day)?;
        if self.run.parts(asset).next().is_some() {
            let (_, parcel) = self.asset_parcel(asset)?;
            let basis = self.run.parcels.basis[parcel]
                .checked_add(cost)
                .ok_or_else(Fault::overflow)?;
            self.add_asset_part(asset, event, cost, event.day, PartKind::Improvement)?;
            self.undo
                .push(Undo::Parcel(parcel, self.run.parcels.state(parcel)));
            self.run.parcels.basis[parcel] = basis;
        } else {
            let mut opening = event.clone();
            opening.action = Action::Opening;
            opening.to = asset;
            opening.quantity = Some(Quantity::new(Money::ONE, asset));
            opening.basis = Some(Quantity::new(cost, self.book.base));
            opening.acquired = Some(event.day);
            self.opening(&opening, HistoryOrigin::Posting(posting))?;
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
        let proceeds = self.value(
            event
                .quantity
                .ok_or_else(|| Fault::new(Code::InvalidAmount, "asset sale needs proceeds"))?,
            event.day,
        )?;
        self.realize(
            &disposal,
            Quantity::new(Money::ONE, asset),
            proceeds,
            &plan.takes,
            movement,
        )?;
        self.consume(position, &plan)?;
        self.save_position(position);
        self.run.positions[position].balance = Money::ZERO;
        self.record(position, event.day, HistoryOrigin::Posting(posting));
        self.rate((asset, self.book.base), event.day, proceeds, event.anchor);
        self.run
            .postings
            .get_mut(posting)
            .expect("the asset's new posting is mutable")
            .gain = movement.gain;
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
        let part = self.run.asset_parts[index];
        let (_, parcel) = self.asset_parcel(part.asset)?;
        let applied = requested.min(part.basis);
        let basis = self.run.parcels.basis[parcel]
            .checked_sub(applied)
            .ok_or_else(Fault::overflow)?;
        if !applied.is_zero() {
            self.undo
                .push(Undo::Parcel(parcel, self.run.parcels.state(parcel)));
            self.undo.push(Undo::AssetPart(index, part));
            self.run.parcels.basis[parcel] = basis;
            self.run.asset_parts[index].basis = part
                .basis
                .checked_sub(applied)
                .ok_or_else(Fault::overflow)?;
            self.run.consumptions.push(Consumption {
                day,
                part: index,
                amount: Quantity::new(applied, self.book.base),
                law: rule.anchor,
                cause,
                location: rule.location,
            });
        }
        if applied < requested {
            self.run.diagnostics.push(Diagnostic::error(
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
                    .steps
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
