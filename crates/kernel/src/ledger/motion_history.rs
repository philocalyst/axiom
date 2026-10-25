//! A borrowed history projection. Deferred portions are combined once per
//! reader; repeated template/statistical lookups never rescan the journal.
use super::*;
use std::collections::HashMap;

pub struct MotionHistory<'a> {
    book: &'a Book,
    run: &'a Run,
    deferred: HashMap<PaymentId, (Quantity, Quantity)>,
}
impl<'a> MotionHistory<'a> {
    fn new(book: &'a Book, run: &'a Run) -> Result<Self, Code> {
        let mut deferred = HashMap::new();
        if run.payments.iter().any(|payment| matches!(payment.state, PaymentState::Deferred { settled, .. } if settled > Money::ZERO)) {
            for post in &run.postings {
                let Some(id) = post.payment() else { continue };
                if !matches!(run.payments[id.index()].state, PaymentState::Deferred { settled, .. } if settled > Money::ZERO) { continue; }
                let arrive = post.received(run);
                let (out, received) = deferred.entry(id).or_insert_with(|| (
                    Quantity::new(Money::ZERO, post.quantity.unit), Quantity::new(Money::ZERO, arrive.unit)));
                if out.unit != post.quantity.unit || received.unit != arrive.unit { return Err(Code::UnitMismatch); }
                let sign = if post.is_return() { -Money::ONE } else { Money::ONE };
                out.value = out.value.checked_add(post.quantity.value * sign).ok_or(Code::Overflow)?;
                received.value = received.value.checked_add(arrive.value * sign).ok_or(Code::Overflow)?;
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
        let mut quantity = source.posting.quantity;
        let mut received = *source.received;
        if let Some(id) = source.posting.payment() {
            let payment = &self.run.payments[id.index()];
            if payment.first_post != Some(source.id) {
                return None;
            }
            match payment.state {
                PaymentState::Returned | PaymentState::Voided => return None,
                PaymentState::Posted => {}
                PaymentState::Deferred { settled, .. } if settled <= Money::ZERO => return None,
                PaymentState::Deferred { settled, .. } => {
                    (quantity, received) = *self.deferred.get(&id)?;
                    debug_assert_eq!(quantity.value, settled);
                }
            }
        }
        Some(AuthoredMotion {
            source,
            quantity,
            received,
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
