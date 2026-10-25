//! The same quantized disposal operation serves traded and unique assets.
use super::*;

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn realize(
        &mut self,
        event: &Event,
        quantity: Quantity,
        proceeds: Option<Money>,
        takes: &[Take],
        movement: &mut Movement,
    ) -> Result<(), Fault> {
        let mut shares = Shares::new(
            proceeds.unwrap_or(Money::ZERO),
            quantity.value,
            self.book.precision(self.book.base),
        )?;
        for take in takes {
            let allocated = shares.take(take.quantity)?;
            let proceeds = proceeds.map(|_| allocated);
            if take.plain {
                continue;
            }
            let basis = take.status.basis_known().then_some(take.basis);
            let gain = proceeds
                .zip(basis)
                .map(|(proceeds, basis)| proceeds.checked_sub(basis).ok_or_else(Fault::overflow))
                .transpose()?;
            movement.gain = movement
                .gain
                .zip(gain)
                .map(|(total, gain)| total.checked_add(gain).ok_or_else(Fault::overflow))
                .transpose()?;
            let mut hash = blake3::Hasher::new();
            hash.update(&event.anchor.0);
            hash.update(&take.origin.0);
            hash.update(
                &((movement.realizations.end - movement.realizations.start) as u64).to_le_bytes(),
            );
            let mut anchor = Anchor::default();
            anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
            self.state.run.realizations.push(Realization {
                day: event.day,
                from: event.from,
                to: event.to,
                quantity: Quantity::new(take.quantity, quantity.unit),
                basis,
                proceeds,
                gain,
                acquired: take.acquired,
                held_since: take.held_since,
                origin: take.origin,
                anchor,
                cause: event.anchor,
                location: event.location,
            });
            movement.realizations.end += 1;
        }
        Ok(())
    }
}
