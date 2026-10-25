//! A borrowed history projection. Deferred portions are combined once per
//! reader; repeated template/statistical lookups never rescan the journal.
use super::*;
use std::collections::HashMap;

pub struct MotionHistory<'a> {
    book: &'a Book,
    run: &'a Run,
    deferred: HashMap<PaymentId, Amounts>,
}
impl<'a> MotionHistory<'a> {
    fn new(book: &'a Book, run: &'a Run) -> Result<Self, Code> {
        let mut deferred = HashMap::<PaymentId, Amounts>::new();
        if run.payments.iter().any(|payment| matches!(payment.state, PaymentState::Deferred { settled, .. } if settled > Money::ZERO)) {
            for post in &run.postings {
                let Some(id) = post.payment() else { continue };
                if !matches!(run.payments[id.index()].state, PaymentState::Deferred { settled, .. } if settled > Money::ZERO) { continue; }
                let amounts = post.amounts(run);
                let (amounts, subtract) = if post.is_return() { (amounts.reversed(), true) } else { (amounts, false) };
                if let Some(total) = deferred.get_mut(&id) {
                    let add = |left: Amount, right: Amount| -> Result<Amount, Code> {
                        if left.unit() != right.unit() { return Err(Code::UnitMismatch); }
                        Ok(match (left, right) {
                            (Amount::Known(left), Amount::Known(right)) => Amount::Known(Quantity::new(
                                if subtract { left.value.checked_sub(right.value) } else { left.value.checked_add(right.value) }.ok_or(Code::Overflow)?, left.unit)),
                            _ => Amount::Unknown(left.unit()),
                        })
                    };
                    *total = Amounts { outgoing: add(total.outgoing, amounts.outgoing)?, incoming: add(total.incoming, amounts.incoming)? };
                } else { deferred.insert(id, amounts); }
            }
        }
        Ok(Self {
            book,
            run,
            deferred,
        })
    }
    pub fn get(&self, id: PostId) -> Option<AuthoredMotion<'a>> {
        let source = self.run.motion(self.book, id);
        let written = match source.template {
            Some(SourceTemplate::Event(event)) => {
                event.mode != Mode::Planned
                    && matches!(
                        event.action,
                        Action::Transfer | Action::Exchange | Action::Claim
                    )
            }
            Some(SourceTemplate::Part {
                header: crate::provenance::TemplateHeader::Event(header),
                ..
            }) => {
                header.mode != Mode::Planned
                    && matches!(header.action, Action::Compound(_) | Action::ClaimItems(_))
            }
            _ => false,
        };
        if !written || source.posting.is_return() {
            return None;
        }
        let mut amounts = source.amounts();
        if let Some(id) = source.posting.payment() {
            let payment = &self.run.payments[id.index()];
            if payment.first_post != Some(source.id) {
                return None;
            }
            match payment.state {
                PaymentState::Returned | PaymentState::Voided => return None,
                PaymentState::Posted => {}
                PaymentState::Deferred { settled, .. } if settled <= Money::ZERO => return None,
                PaymentState::Deferred { .. } => {
                    amounts = *self.deferred.get(&id)?;
                }
            }
        }
        Some(AuthoredMotion {
            source,
            quantity: amounts.outgoing.known()?,
            received: amounts.incoming,
        })
    }
    pub fn iter(&self) -> impl Iterator<Item = AuthoredMotion<'a>> + '_ {
        (0..self.run.postings.len()).filter_map(|index| self.get(PostId(index)))
    }
}
impl Run {
    pub fn motion_history<'a>(&'a self, book: &'a Book) -> Result<MotionHistory<'a>, Code> {
        MotionHistory::new(book, self)
    }
    /// One-off inspection. Repeated readers retain motion_history() once.
    pub fn authored_motion<'a>(
        &'a self,
        book: &'a Book,
        id: PostId,
    ) -> Result<Option<AuthoredMotion<'a>>, Code> {
        Ok(self.motion_history(book)?.get(id))
    }
    pub fn authored_motions<'a>(
        &'a self,
        book: &'a Book,
    ) -> impl Iterator<Item = Result<AuthoredMotion<'a>, Code>> + 'a {
        let history = self.motion_history(book);
        let mut error = history.as_ref().err().copied();
        let mut ids = 0..self.postings.len();
        std::iter::from_fn(move || {
            if let Some(error) = error.take() {
                return Some(Err(error));
            }
            let history = history.as_ref().ok()?;
            ids.find_map(|index| history.get(PostId(index))).map(Ok)
        })
    }
}
