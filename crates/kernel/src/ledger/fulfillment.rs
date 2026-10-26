//! Recipient support belongs to the source boundary; only realized amounts
//! relieve claims. These transient groups share the ordinary relief transition.
use super::*;

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    fn recipient(&self, leg: &PaymentLeg) -> Option<Sym> {
        (self.book.owned(leg.target)
            && !self.book.is_claim(leg.target)
            && !self.book.is_debt(leg.target))
        .then(|| self.book.owner(leg.target))
    }
    pub(super) fn payment_leg(
        &self,
        event: &Event,
        source_ends: bool,
    ) -> Result<PaymentLeg, Fault> {
        let mut source = std::borrow::Cow::Borrowed(event);
        let template = self
            .state
            .run
            .source_template(self.book, event.source.reference());
        let mut order = usize::MAX;
        if let Some(SourceTemplate::Part { site, part, .. }) = template {
            order = site
                .and_then(|site| match self.book.source_site(site) {
                    Some(crate::provenance::SourceSite::Part { part, .. }) => Some(part.index()),
                    _ => None,
                })
                .unwrap_or(usize::MAX);
            if source_ends {
                let event = source.to_mut();
                event.from = part.from;
                event.to = part.to;
            }
        } else if source_ends && let Some(SourceTemplate::Event(original)) = template {
            let event = source.to_mut();
            event.from = original.from;
            event.to = original.to;
        }
        let (physical, _) = self.motion(&source)?;
        let quantity = event
            .quantity
            .unwrap_or(Quantity::new(Money::ZERO, self.book.base));
        Ok(PaymentLeg {
            group: self
                .state
                .run
                .source_group(self.book, event.source.reference()),
            party: physical.from,
            target: physical.to,
            quantity,
            realized: event.mode == Mode::Posted
                && event.action != Action::Exchange
                && !event.unknown.contains(QuantitySlot::Main)
                && quantity.value > Money::ZERO,
            order,
        })
    }
    pub(super) fn source_recipient_support(
        &self,
        header: &Event,
        recipients: &mut SmallVec<[RecipientSupport; 4]>,
    ) -> Result<(), Fault> {
        let Action::Compound(id) = header.action else {
            return Ok(());
        };
        let group = self
            .state
            .run
            .source_group(self.book, header.source.reference());
        for order in self.book.flows[id as usize].parts.clone() {
            let part = &self.book.parts[order];
            if part.role == crate::flow::Role::Discount {
                continue;
            }
            let party = self
                .book
                .custody(part.from)
                .map_err(|code| Fault::new(code, "invalid fulfillment source"))?;
            let target = self
                .book
                .custody(part.to)
                .map_err(|code| Fault::new(code, "invalid fulfillment target"))?;
            if self.book.owned(target) && !self.book.is_claim(target) && !self.book.is_debt(target)
            {
                recipients.push(RecipientSupport {
                    group,
                    party,
                    owner: self.book.owner(target),
                    order,
                });
            }
        }
        Ok(())
    }
    pub(super) fn payment_groups(
        &self,
        legs: &[PaymentLeg],
        recipients: &mut SmallVec<[RecipientSupport; 4]>,
    ) -> Result<SmallVec<[PaymentRemainder; 8]>, Fault> {
        for leg in legs {
            if let Some(owner) = self.recipient(leg) {
                recipients.push(RecipientSupport {
                    group: leg.group,
                    party: leg.party,
                    owner,
                    order: leg.order,
                });
            }
        }
        recipients
            .sort_unstable_by_key(|recipient| (recipient.group, recipient.party, recipient.order));
        recipients.dedup_by_key(|recipient| (recipient.group, recipient.party));
        let mut payments = SmallVec::<[PaymentRemainder; 8]>::new();
        for leg in legs {
            if self.book.owned(leg.party) {
                continue;
            }
            let recipient = recipients
                .binary_search_by_key(&(leg.group, leg.party), |recipient| {
                    (recipient.group, recipient.party)
                })
                .ok()
                .map(|index| recipients[index].owner);
            let payment = PaymentRemainder {
                group: leg.group,
                party: leg.party,
                unit: leg.quantity.unit,
                owner: None,
                recipient,
                amount: crate::allocation::Exact::new(Money::ZERO),
            };
            payments.push(payment);
            if let Some(owner) = self.recipient(leg) {
                payments.push(PaymentRemainder {
                    owner: Some(owner),
                    ..payment
                });
            }
        }
        payments.sort_unstable_by_key(PaymentRemainder::key);
        payments.dedup_by_key(|payment| payment.key());
        for leg in legs {
            if leg.realized {
                self.change_payment(&mut payments, leg, Money::ONE)?;
            }
        }
        Ok(payments)
    }
    fn change_payment(
        &self,
        payments: &mut [PaymentRemainder],
        leg: &PaymentLeg,
        sign: Money,
    ) -> Result<(), Fault> {
        let owner = self.recipient(leg);
        if self.book.owned(leg.target) && owner.is_none() {
            return Ok(());
        }
        let key = (leg.group, leg.party, leg.quantity.unit, owner);
        if let Ok(index) = payments.binary_search_by_key(&key, PaymentRemainder::key) {
            payments[index]
                .amount
                .add(leg.quantity.value * sign)
                .ok_or_else(Fault::overflow)?;
        }
        Ok(())
    }
    pub(super) fn reduce_payment(
        &self,
        payments: &mut [PaymentRemainder],
        leg: &PaymentLeg,
    ) -> Result<(), Fault> {
        if leg.realized {
            self.change_payment(payments, leg, -Money::ONE)?;
        }
        Ok(())
    }
    pub(super) fn match_payment(
        &self,
        header: Anchor,
        leg: &PaymentLeg,
        payments: &[PaymentRemainder],
    ) -> Result<Option<PaymentMatch>, Fault> {
        if self.book.owned(leg.party) {
            return Ok(None);
        }
        let key = |owner| (leg.group, leg.party, leg.quantity.unit, owner);
        let outside = payments
            .binary_search_by_key(&key(None), PaymentRemainder::key)
            .ok()
            .map(|index| &payments[index]);
        let owner = if self.book.owned(leg.target) {
            self.recipient(leg)
        } else {
            outside.and_then(|payment| payment.recipient)
        };
        let mut remaining = outside.map_or(crate::allocation::Exact::new(Money::ZERO), |payment| {
            payment.amount
        });
        if let Some(owner) = owner
            && let Ok(index) =
                payments.binary_search_by_key(&key(Some(owner)), PaymentRemainder::key)
        {
            remaining
                .add_exact(payments[index].amount)
                .ok_or_else(Fault::overflow)?;
        }
        Ok(Some(PaymentMatch {
            header,
            party: leg.party,
            remaining: remaining.into_money(),
            unit: leg.quantity.unit,
            owner,
        }))
    }
    pub(super) fn controlled_payment_groups(
        &self,
        control: &Event,
    ) -> Result<SmallVec<[PaymentRemainder; 8]>, Fault> {
        if control.action != Action::Settle {
            return Ok(SmallVec::new());
        }
        let run = &self.state.run;
        let mut groups = SmallVec::<[SourceRef; 4]>::new();
        for payment in &run.payments {
            if payment.targeted_by(control) {
                groups.push(run.source_group(self.book, payment.event.source.reference()));
            }
        }
        groups.sort_unstable();
        groups.dedup();
        if groups.is_empty() {
            return Ok(SmallVec::new());
        }
        let mut legs = SmallVec::<[PaymentLeg; 8]>::new();
        let mut headers = SmallVec::<[(SourceRef, &Event); 4]>::new();
        let mut recipients = SmallVec::<[RecipientSupport; 4]>::new();
        for payment in &run.payments {
            let group = run.source_group(self.book, payment.event.source.reference());
            if groups.binary_search(&group).is_err() {
                continue;
            }
            let mut leg = self.payment_leg(&payment.event, true)?;
            leg.realized = false;
            legs.push(leg);
            if let Some(SourceTemplate::Part {
                header: crate::provenance::TemplateHeader::Event(header),
                ..
            }) = run.source_template(self.book, payment.event.source.reference())
            {
                headers.push((group, header));
            }
            if payment.targeted_by(control) {
                let mut preview = payment.clone();
                if let Ok(Some(posted)) = preview.apply(control, |unit| self.book.precision(unit)) {
                    let leg = self.payment_leg(&posted, true)?;
                    if posted.from == leg.party {
                        legs.push(leg);
                    }
                }
            }
        }
        for posting in &run.postings {
            let group = run.source_group(self.book, posting.provenance);
            if groups.binary_search(&group).is_err() {
                continue;
            }
            let Some(quantity) = posting
                .incoming(run)
                .known()
                .or_else(|| posting.outgoing(run).known())
            else {
                continue;
            };
            let template = run.source_template(self.book, posting.provenance);
            let (from, to, order) = match template {
                Some(SourceTemplate::Part { part, site, .. }) => (
                    part.from,
                    part.to,
                    site.and_then(|site| match self.book.source_site(site) {
                        Some(crate::provenance::SourceSite::Part { part, .. }) => {
                            Some(part.index())
                        }
                        _ => None,
                    })
                    .unwrap_or(usize::MAX),
                ),
                Some(SourceTemplate::Event(event)) => (event.from, event.to, usize::MAX),
                _ => continue,
            };
            legs.push(PaymentLeg {
                group,
                party: self
                    .book
                    .custody(from)
                    .map_err(|code| Fault::new(code, "invalid fulfillment source"))?,
                target: self
                    .book
                    .custody(to)
                    .map_err(|code| Fault::new(code, "invalid fulfillment target"))?,
                quantity,
                realized: false,
                order,
            });
        }
        headers.sort_unstable_by_key(|(group, _)| *group);
        headers.dedup_by_key(|(group, _)| *group);
        for (group, header) in headers {
            let first = recipients.len();
            self.source_recipient_support(header, &mut recipients)?;
            for recipient in &mut recipients[first..] {
                recipient.group = group;
            }
        }
        self.payment_groups(&legs, &mut recipients)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_forward_settlement_builds_controlled_fulfillment_groups() {
        let book = crate::compile(vec![Source::new(
            "control.ax",
            "base USD\nentity ann\naccount checking\n2026-01-02 ann owes me 300 USD ^invoice\n2026-01-20 checking <- ann (100 USD) ^payment\n2026-01-25 ^payment settled 40 USD\n",
        )]);
        let at = "2026-01-24".parse().unwrap();
        let mut fold = initialize(&book, Selection::all(&book), at, &[], None, true);
        let split = book.events.partition_point(|event| event.day <= at);
        fold.advance(book.events[..split].iter(), at, false, true);
        assert!(
            !fold.state.run.has_errors(),
            "{:?}",
            fold.state.run.diagnostics
        );
        assert_eq!(fold.state.run.payments.len(), 1);
        let mut control = book.events[split].clone();
        let before = format!("{:?}", fold.state.run);
        assert!(!fold.controlled_payment_groups(&control).unwrap().is_empty());
        for action in [Action::Void, Action::Returned] {
            control.action = action;
            assert!(fold.controlled_payment_groups(&control).unwrap().is_empty());
        }
        assert_eq!(format!("{:?}", fold.state.run), before);
    }

    #[test]
    fn a_wide_preference_keeps_eligibility_and_a_finite_suffix() {
        let book = crate::compile(vec![Source::new(
            "wide.ax",
            "base USD\nentity ann\nentity stripe\naccount checking\naccount other\n",
        )]);
        let at = "2026-03-01".parse().unwrap();
        let fold = initialize(&book, Selection::all(&book), at, &[], None, true);
        let party = book.names().get("ann").unwrap();
        let checking = book.names().get("checking").unwrap();
        for target in [
            book.names().get("other").unwrap(),
            book.names().get("stripe").unwrap(),
        ] {
            let legs = [
                PaymentLeg {
                    group: SourceRef::Plain,
                    party,
                    target: checking,
                    quantity: Quantity::new(Money::MAX, book.base),
                    realized: true,
                    order: 0,
                },
                PaymentLeg {
                    group: SourceRef::Plain,
                    party,
                    target,
                    quantity: Quantity::new(Money::ONE, book.base),
                    realized: true,
                    order: 1,
                },
            ];
            let mut recipients = SmallVec::new();
            let mut payments = fold.payment_groups(&legs, &mut recipients).unwrap();
            let first = fold
                .match_payment(Anchor::default(), &legs[0], &payments)
                .unwrap()
                .unwrap();
            assert_eq!(first.remaining, None);
            assert_eq!(first.unit, book.base);
            assert_eq!(first.owner, Some(book.owner(checking)));
            fold.reduce_payment(&mut payments, &legs[0]).unwrap();
            let suffix = fold
                .match_payment(Anchor::default(), &legs[1], &payments)
                .unwrap()
                .unwrap();
            assert_eq!(suffix.remaining, Some(Money::ONE));
            assert_eq!(suffix.owner, first.owner);
        }
    }
}
