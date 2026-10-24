//! Checked compiled operand identities; event indexes follow canonical sort.
use crate::Code;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct EventId(u32);
impl EventId {
    pub(crate) fn new(index: usize) -> Result<Self, Code> {
        Ok(Self(index.try_into().map_err(|_| Code::Overflow)?))
    }
    pub fn index(self) -> usize {
        self.0 as usize
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct PartId(u32);
impl PartId {
    pub(crate) fn new(index: usize) -> Result<Self, Code> {
        Ok(Self(index.try_into().map_err(|_| Code::Overflow)?))
    }
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// One actual written source clause. Idle contract templates never appear here.
#[derive(Clone, Copy)]
pub struct AuthoredSource<'a> {
    pub event: EventId,
    pub header: &'a crate::Event,
    pub part: Option<(PartId, &'a crate::flow::Part)>,
}
impl<'a> AuthoredSource<'a> {
    pub fn codes(self) -> &'a crate::Codes {
        self.part.map_or(&self.header.codes, |(_, p)| &p.codes)
    }
    pub fn mode(self) -> crate::Mode {
        self.part
            .and_then(|(_, p)| p.mode)
            .unwrap_or(self.header.mode)
    }
    pub fn is_payment(self) -> bool {
        matches!(
            self.header.action,
            crate::Action::Transfer
                | crate::Action::Exchange
                | crate::Action::Compound(_)
                | crate::Action::Keep
                | crate::Action::Installment(_)
        )
    }
    /// Materialize only the clause an early return will suppress. Binding the
    /// eventual monetary movement remains the conserved Flow program’s job.
    /// An unknown/computed operand remains absent; it is never a zero fact.
    pub(crate) fn early_source(self) -> std::borrow::Cow<'a, crate::Event> {
        let Some((_, part)) = self.part else {
            return std::borrow::Cow::Borrowed(self.header);
        };
        let quantity = match part.amount {
            crate::flow::Amount::Exact(q) => Some(q),
            _ => None,
        };
        let mut event = crate::flow::Bound {
            part: Some(part),
            quantity: quantity.unwrap_or(crate::Quantity::new(crate::Money::ZERO, crate::Sym(0))),
            received: None,
            from: part.from,
            to: part.to,
        }
        .event(self.header);
        event.quantity = quantity;
        if matches!(part.amount, crate::flow::Amount::Hole(_)) {
            event.unknown.insert(crate::QuantitySlot::Main);
        }
        std::borrow::Cow::Owned(event)
    }
}
impl crate::Book {
    /// Canonical event indexes are assigned after sort. Both provenance and
    /// lifecycle classification consume these same borrowed source clauses.
    pub fn authored_sources(&self) -> impl Iterator<Item = AuthoredSource<'_>> {
        self.events
            .iter()
            .enumerate()
            .flat_map(move |(index, header)| {
                let event =
                    EventId::new(index).expect("compiled event index fits its checked identity");
                let body = match header.action {
                    crate::Action::Compound(id) | crate::Action::ClaimItems(id) => {
                        Some(id as usize)
                    }
                    crate::Action::Keep => self.promises.get(header.from).and_then(|contract| {
                        let crate::Keeps::Occurrence { stream, .. } =
                            self.keeps(contract, header.day)
                        else {
                            return None;
                        };
                        self.promises
                            .written(header.anchor)
                            .and_then(|w| w.body)
                            .or(self.stream(stream).body)
                            .map(|id| id.index() as usize)
                    }),
                    _ => None,
                };
                let parts = body.map_or(0..0, |id| self.flows[id].parts.clone());
                std::iter::once(AuthoredSource {
                    event,
                    header,
                    part: None,
                })
                .chain(parts.map(move |index| AuthoredSource {
                    event,
                    header,
                    part: Some((
                        PartId::new(index).expect("compiled part index fits its checked identity"),
                        &self.parts[index],
                    )),
                }))
            })
    }
}
