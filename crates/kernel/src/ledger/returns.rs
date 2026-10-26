//! Return accepted financial children through their existing causal source
//! edges. Formulas and the rule machine never manufacture reversal amounts.
use super::*;

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn returned_post(&self, event: &Event) -> Option<PostId> {
        if !event.reversal {
            return None;
        }
        self.state.memory.returning.or_else(|| {
            let (id, source) = self.state.memory.payment?;
            (source == event.source.reference())
                .then(|| self.state.run.payments[id.index()].first_post)
                .flatten()
        })
    }

    fn derived_parent(&self, post: PostId) -> Option<PostId> {
        let posting = &self.state.run.postings[post.0];
        if !matches!(posting.cause, PostingCause::Derived(_)) {
            return None;
        }
        let SourceRef::Instance(id) = posting.provenance else {
            return None;
        };
        let instance = &self.state.run.source_instances[id.index()];
        if !matches!(
            instance.site.and_then(|site| self.book.source_site(site)),
            Some(SourceSite::RuleStep(_))
        ) {
            return None;
        }
        let SourceRef::Posting(parent) = instance.parent else {
            return None;
        };
        Some(PostId(parent.get() as usize - 1))
    }

    pub(super) fn return_derivations(
        &mut self,
        payment: PaymentId,
        returned: &Event,
    ) -> Result<(), Fault> {
        let Some(first) = self.state.run.payments[payment.index()].first_post else {
            return Ok(());
        };
        let end = self.state.run.postings.len() - 1;
        let pending = self.state.run.payments[payment.index()].event.mode == Mode::Pending;
        // Posted payments have one physical root. Deferred payments can have
        // several settlement chunks and later cycles; no duplicate chunk index
        // is retained beside their primary payment and actual posting journal.
        let after = if pending {
            (first.0..end)
                .rev()
                .find(|&index| {
                    let post = &self.state.run.postings[index];
                    post.payment() == Some(payment) && post.is_return()
                })
                .map_or(first.0, |index| index + 1)
        } else {
            first.0
        };
        let roots = after..if pending { end } else { first.0 + 1 };
        for root in roots {
            let posting = &self.state.run.postings[root];
            if posting.payment() != Some(payment) || posting.is_return() {
                continue;
            }
            let mut until = root + 1;
            // The rule machine emits a complete depth-first family before the
            // next authored movement. Immediate actual-parent edges prove the
            // contiguous family, including descendants and sibling laws.
            while until < end
                && self
                    .derived_parent(PostId(until))
                    .is_some_and(|parent| parent.0 >= root && parent.0 < until)
            {
                until += 1;
            }
            for index in root + 1..until {
                if self.control.cancelled() {
                    return Ok(());
                }
                self.return_derivation(PostId(index), returned)?;
            }
        }
        Ok(())
    }

    fn return_derivation(&mut self, original: PostId, returned: &Event) -> Result<(), Fault> {
        let index = original.0;
        let post = &self.state.run.postings[index];
        let mut hash = blake3::Hasher::new();
        hash.update(&returned.anchor.0);
        hash.update(&post.anchor.0);
        hash.update(&(index as u64).to_le_bytes());
        let mut anchor = Anchor::default();
        anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
        let endpoint = |place| match place {
            Place::Account(account) => account,
            Place::Claim { party, .. } => party,
        };
        let mut event = Event::at(
            returned.day,
            endpoint(post.to),
            Action::Transfer,
            post.location,
            anchor,
        );
        event.to = endpoint(post.from);
        event.set_amounts(post.amounts(&self.state.run).reversed());
        event.attribution = post.attribution;
        event.covers = post.covers;
        event.cause = Some(post.anchor);
        event.reversal = true;
        event.source = match post.provenance {
            SourceRef::Instance(id) => SourceUse::Instance(id),
            _ => {
                return Err(Fault::new(
                    Code::Assertion,
                    "a derived return needs its actual source instance",
                ));
            }
        };
        let previous = self.state.memory.returning.replace(original);
        let result = self.post(&event, Money::ZERO);
        self.state.memory.returning = previous;
        result
    }
}

#[cfg(test)]
mod tests;
