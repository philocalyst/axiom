//! The same quantized disposal operation serves traded and unique assets.
use super::*;

impl Fold<'_> {
    pub(super) fn realize(
        &mut self,
        event: &Event,
        quantity: Quantity,
        proceeds: Money,
        takes: &[Take],
        movement: &mut Movement,
    ) -> Result<(), Fault> {
        let mut shares = Shares::new(
            proceeds,
            quantity.value,
            self.book.precision(self.book.base),
        )?;
        for take in takes {
            let proceeds = shares.take(take.quantity)?;
            if take.plain {
                continue;
            }
            let gain = proceeds
                .checked_sub(take.basis)
                .ok_or_else(Fault::overflow)?;
            movement.gain = movement
                .gain
                .checked_add(gain)
                .ok_or_else(Fault::overflow)?;
            let mut hash = blake3::Hasher::new();
            hash.update(&event.anchor.0);
            hash.update(&take.origin.0);
            hash.update(
                &((movement.realizations.end - movement.realizations.start) as u64).to_le_bytes(),
            );
            let mut anchor = Anchor::default();
            anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
            self.run.realizations.push(Realization {
                day: event.day,
                from: event.from,
                to: event.to,
                quantity: Quantity::new(take.quantity, quantity.unit),
                basis: take.basis,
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
