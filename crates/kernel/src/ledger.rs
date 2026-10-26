//! The causal fold. It alone moves parcels; reports only read its result.
use crate::{
    allocation::Shares,
    journal::Journal,
    model::*,
    provenance::{
        RuleStepId, SourceCodes, SourceInstance, SourceInstanceId, SourceLeafId, SourceRef,
        SourceSite, SourceSiteId, SourceTemplate, SourceUse,
    },
    scalar::{Day, Money, Quantity},
};
pub use claim_metadata::ClaimTerms;
use serde::{Deserialize, Serialize};
use smallvec::SmallVec;
use std::{collections::BTreeMap, num::NonZeroU32, sync::Arc};

fn cost_order(
    a_basis: Money,
    a_quantity: Money,
    b_basis: Money,
    b_quantity: Money,
) -> std::cmp::Ordering {
    fn product(a: Money, b: Money) -> Option<Money> {
        let scale = a.scale().checked_add(b.scale())?;
        if scale > 28 {
            return None;
        }
        Money::try_from_i128_with_scale(a.mantissa().checked_mul(b.mantissa())?, scale).ok()
    }
    if let (Some(a), Some(b)) = (product(a_basis, b_quantity), product(b_basis, a_quantity)) {
        return a.cmp(&b);
    }
    fn exact(n: Money) -> num_rational::BigRational {
        num_rational::BigRational::new(
            num_bigint::BigInt::from(n.mantissa()),
            num_bigint::BigInt::from(10_u32).pow(n.scale()),
        )
    }
    (exact(a_basis) * exact(b_quantity)).cmp(&(exact(b_basis) * exact(a_quantity)))
}
mod amount;
pub use amount::{Amount, Amounts, BasisKnowledge, End};
use amount::{Counterpart, MotionDetail};
mod assets;
mod calendar;
pub use assets::{AssetPart, Consumption, PartKind};
mod carry;
pub use carry::{BasisAdjustment, PendingCarry};
mod claim_metadata;
mod fulfillment;
mod holdings;
mod inventory;
mod motion_history;
pub use motion_history::MotionHistory;
mod laws;
pub(crate) use laws::BudgetReader;
mod loans;
pub use holdings::{Holding, HoldingKind};
pub(crate) use loans::LoanSchedules;
pub(crate) use loans::compile as compile_loans;
pub use loans::{LoanEntry, LoanEntryKind, LoanSchedule};
mod payment;
mod program;
mod purpose;
pub(crate) use payment::Controls;
use program::Observations;
pub use program::Selection as EventSelection;
pub(crate) use program::{EventProgram, Projection, ScheduledEvents, Selection};
#[cfg(test)]
mod overdue_probe;
#[cfg(test)]
mod overdue_tests;
mod realization;
mod reconciliation;
mod returns;
#[cfg(test)]
mod selection_tests;
#[cfg(test)]
mod source_leaf_tests;
#[cfg(test)]
mod source_proof;
#[cfg(test)]
mod split_tests;
mod transition;
pub use reconciliation::{Disposition, Statement};

const NONE: u32 = u32::MAX;
/// A financial inventory address; a claim tab does not create a cash role.
pub type Place = crate::recognition::CountedAt;
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct PositionKey {
    pub place: Place,
    pub unit: Sym,
}
#[derive(Clone, Debug)]
pub struct Position {
    pub key: PositionKey,
    pub balance: Money,
    contents: Contents,
}
#[derive(Clone, Copy, Debug)]
enum Contents {
    Cash(Option<Cash>),
    Lots(Links),
}
/// Unrestricted quantity has no lot provenance. Base cash is at face; plain
/// value outside money (including claim-tab credit) carries no tax basis.
#[derive(Clone, Copy, Debug)]
struct Cash {
    quantity: Money,
    basis: PlainBasis,
}
#[derive(Clone, Copy, Debug)]
enum PlainBasis {
    Face(u8),
    Zero(u8),
}
impl Cash {
    fn new(quantity: Money, basis: Money) -> Self {
        let scale = basis.scale() as u8;
        let basis = if basis == quantity {
            PlainBasis::Face(scale)
        } else {
            debug_assert!(basis.is_zero());
            PlainBasis::Zero(scale)
        };
        Self { quantity, basis }
    }
    fn basis(self) -> Money {
        let (mut value, scale) = match self.basis {
            PlainBasis::Face(scale) => (self.quantity, scale),
            PlainBasis::Zero(scale) => (Money::ZERO, scale),
        };
        value.rescale(u32::from(scale));
        debug_assert_eq!(value.scale(), u32::from(scale));
        value
    }
}
#[derive(Clone, Copy, Debug)]
struct Links {
    head: u32,
    plain: u32,
}
impl Position {
    fn head(&self) -> u32 {
        match self.contents {
            Contents::Cash(_) => NONE,
            Contents::Lots(links) => links.head,
        }
    }
    fn plain(&self) -> u32 {
        match self.contents {
            Contents::Cash(_) => NONE,
            Contents::Lots(links) => links.plain,
        }
    }
    fn links_mut(&mut self) -> &mut Links {
        match &mut self.contents {
            Contents::Lots(links) => links,
            Contents::Cash(_) => unreachable!("parcel position must be promoted"),
        }
    }
}
/// Structure of arrays: relief reads quantity, basis and date without touching
/// provenance or ties unless the selected policy needs them. Empty slots recycle.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Serialize)]
pub enum Carriage {
    /// Rematerialized plain value has neither a source part nor carried codes.
    #[default]
    Plain,
    /// A shortfall carries the current flow's codes, but no source part.
    Fresh,
    /// An acquired resource retains its actual source part and code carriage.
    Part,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize)]
pub enum ParcelStatus {
    #[default]
    Known,
    KnownMatched,
    Unknown,
    UnknownMatched,
}
impl ParcelStatus {
    pub fn basis_known(self) -> bool {
        matches!(self, Self::Known | Self::KnownMatched)
    }
    pub fn wash_matched(self) -> bool {
        matches!(self, Self::KnownMatched | Self::UnknownMatched)
    }
    fn from_known(known: bool) -> Self {
        if known { Self::Known } else { Self::Unknown }
    }
    fn with_match(self) -> Self {
        if self.basis_known() {
            Self::KnownMatched
        } else {
            Self::UnknownMatched
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ParcelMetadata {
    pub status: ParcelStatus,
    pub carriage: Carriage,
}
#[derive(Clone, Debug, Default)]
pub struct Parcels {
    pub position: Vec<u32>,
    pub quantity: Vec<Money>,
    pub(crate) basis: Vec<Money>,
    pub acquired: Vec<Day>,
    pub held_since: Vec<Day>,
    pub metadata: Vec<ParcelMetadata>,
    pub origin: Vec<Anchor>,
    pub provenance: Vec<SourceRef>,
    pub tie: Vec<Sym>,
    next: Vec<u32>,
    prev: Vec<u32>,
    free: Vec<u32>,
    // Absent in books without claims. Claim-owned slots retain their identity
    // after closing, so a dated return can revive the same financial parcel.
    claim: Vec<Option<NonZeroU32>>,
    capacity: usize,
}
/// A storage-independent parcel view. Ordinary money has epoch/default provenance.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Lot {
    pub position: u32,
    pub quantity: Money,
    #[serde(skip)]
    pub(crate) basis: Money,
    pub acquired: Day,
    pub held_since: Day,
    pub status: ParcelStatus,
    pub carriage: Carriage,
    pub origin: Anchor,
    pub provenance: SourceRef,
    pub tie: Sym,
}
impl Lot {
    pub fn basis(&self) -> Option<Money> {
        self.status.basis_known().then_some(self.basis)
    }
    fn cash(position: u32, quantity: Money) -> Self {
        Self {
            position,
            quantity,
            basis: quantity,
            acquired: Day::EPOCH,
            held_since: Day::EPOCH,
            status: ParcelStatus::Known,
            carriage: Carriage::Plain,
            origin: Anchor::default(),
            provenance: SourceRef::Plain,
            tie: Sym(0),
        }
    }
    fn is_plain(&self) -> bool {
        self.origin == Anchor::default()
            && self.acquired == Day::EPOCH
            && self.tie == Sym(0)
            && (self.basis == self.quantity || self.basis.is_zero())
            && self.status == ParcelStatus::Known
            && self.carriage == Carriage::Plain
            && self.provenance == SourceRef::Plain
    }
}
type ParcelSeed = Lot;
pub type Quote = (Day, Money, Anchor);
pub type Rates = BTreeMap<(Sym, Sym), Vec<Quote>>;
impl Parcels {
    pub fn basis(&self, index: usize) -> Option<Money> {
        self.metadata[index]
            .status
            .basis_known()
            .then_some(self.basis[index])
    }
    fn with_capacity(capacity: usize) -> Self {
        Self {
            capacity,
            ..Self::default()
        }
    }
    fn reserve(&mut self) {
        if self.capacity == 0 {
            return;
        }
        let capacity = std::mem::take(&mut self.capacity);
        self.position.reserve_exact(capacity);
        self.quantity.reserve_exact(capacity);
        self.basis.reserve_exact(capacity);
        self.acquired.reserve_exact(capacity);
        self.held_since.reserve_exact(capacity);
        self.metadata.reserve_exact(capacity);
        self.origin.reserve_exact(capacity);
        self.provenance.reserve_exact(capacity);
        self.tie.reserve_exact(capacity);
        self.next.reserve_exact(capacity);
        self.prev.reserve_exact(capacity);
    }
    fn promote(
        &mut self,
        positions: &mut [Position],
        p: usize,
        undo: &mut Vec<Undo>,
    ) -> Result<(), Fault> {
        if let Contents::Cash(cash) = positions[p].contents {
            undo.push(Undo::Position(p, positions[p].clone()));
            positions[p].contents = Contents::Lots(Links {
                head: NONE,
                plain: NONE,
            });
            if let Some(cash) = cash {
                self.insert(
                    positions,
                    Lot {
                        basis: cash.basis(),
                        ..Lot::cash(p as u32, cash.quantity)
                    },
                    true,
                    undo,
                )?;
            }
        }
        Ok(())
    }
    fn push(
        &mut self,
        positions: &mut [Position],
        seed: ParcelSeed,
        undo: &mut Vec<Undo>,
    ) -> Result<(), Fault> {
        if seed.quantity.is_zero() {
            return Ok(());
        }
        let p = seed.position as usize;
        let plain = seed.is_plain();
        if plain && let Contents::Cash(cash) = positions[p].contents {
            let quantity = cash
                .map_or(Money::ZERO, |cash| cash.quantity)
                .checked_add(seed.quantity)
                .ok_or_else(Fault::overflow)?;
            let basis = cash
                .map_or(Money::ZERO, Cash::basis)
                .checked_add(seed.basis)
                .ok_or_else(Fault::overflow)?;
            undo.push(Undo::Position(p, positions[p].clone()));
            positions[p].contents = Contents::Cash(Some(Cash::new(quantity, basis)));
            return Ok(());
        }
        self.promote(positions, p, undo)?;
        let index = positions[p].plain();
        if plain && index != NONE {
            let i = index as usize;
            undo.push(Undo::Parcel(i, self.state(i)));
            self.quantity[i] = self.quantity[i]
                .checked_add(seed.quantity)
                .ok_or_else(Fault::overflow)?;
            self.basis[i] = self.basis[i]
                .checked_add(seed.basis)
                .ok_or_else(Fault::overflow)?;
            return Ok(());
        }
        self.insert(positions, seed, plain, undo).map(|_| ())
    }
    fn insert(
        &mut self,
        positions: &mut [Position],
        seed: ParcelSeed,
        plain: bool,
        undo: &mut Vec<Undo>,
    ) -> Result<u32, Fault> {
        self.reserve();
        let ParcelSeed {
            position: p,
            quantity,
            basis,
            acquired: day,
            held_since,
            status,
            carriage,
            origin,
            provenance,
            tie,
        } = seed;
        undo.push(Undo::Position(p as usize, positions[p as usize].clone()));
        let position = positions[p as usize].links_mut();
        let i = if let Some(i) = self.free.pop() {
            undo.push(Undo::RestoreFree(i));
            let at = i as usize;
            undo.push(Undo::Parcel(at, self.state(at)));
            self.position[at] = p;
            self.quantity[at] = quantity;
            self.basis[at] = basis;
            self.acquired[at] = day;
            self.held_since[at] = held_since;
            self.metadata[at] = ParcelMetadata { status, carriage };
            self.origin[at] = origin;
            self.provenance[at] = provenance;
            self.tie[at] = tie;
            self.next[at] = position.head;
            self.prev[at] = NONE;
            i
        } else {
            let i = u32::try_from(self.quantity.len())
                .ok()
                .filter(|&i| i != NONE)
                .ok_or_else(Fault::overflow)?;
            self.position.push(p);
            self.quantity.push(quantity);
            self.basis.push(basis);
            self.acquired.push(day);
            self.held_since.push(held_since);
            self.metadata.push(ParcelMetadata { status, carriage });
            self.origin.push(origin);
            self.provenance.push(provenance);
            self.tie.push(tie);
            self.next.push(position.head);
            self.prev.push(NONE);
            i
        };
        if !self.claim.is_empty() {
            self.claim.resize(self.quantity.len(), None);
            self.claim[i as usize] = None;
        }
        if position.head != NONE {
            undo.push(Undo::Parcel(
                position.head as usize,
                self.state(position.head as usize),
            ));
            self.prev[position.head as usize] = i;
        }
        position.head = i;
        if plain {
            position.plain = i;
        }
        Ok(i)
    }
    fn revive(&mut self, positions: &mut [Position], i: usize, undo: &mut Vec<Undo>) {
        debug_assert!(self.quantity[i].is_zero() && self.claim(i).is_some());
        let p = self.position[i] as usize;
        undo.push(Undo::Position(p, positions[p].clone()));
        undo.push(Undo::Parcel(i, self.state(i)));
        let head = positions[p].links_mut().head;
        if head != NONE {
            undo.push(Undo::Parcel(head as usize, self.state(head as usize)));
            self.prev[head as usize] = i as u32;
        }
        self.prev[i] = NONE;
        self.next[i] = head;
        positions[p].links_mut().head = i as u32;
    }
    fn claim(&self, index: usize) -> Option<ClaimId> {
        self.claim
            .get(index)
            .copied()
            .flatten()
            .map(|id| ClaimId(id.get() as usize - 1))
    }
    fn push_claim(
        &mut self,
        positions: &mut [Position],
        seed: ParcelSeed,
        claim: ClaimId,
        undo: &mut Vec<Undo>,
    ) -> Result<ParcelId, Fault> {
        let id = u32::try_from(claim.0)
            .ok()
            .and_then(|id| id.checked_add(1))
            .and_then(NonZeroU32::new)
            .ok_or_else(Fault::overflow)?;
        self.promote(positions, seed.position as usize, undo)?;
        let index = self.insert(positions, seed, false, undo)?;
        self.claim.resize(self.quantity.len(), None);
        self.claim[index as usize] = Some(id);
        Ok(ParcelId(index))
    }
    fn remove(&mut self, positions: &mut [Position], i: usize, undo: &mut Vec<Undo>) {
        undo.push(Undo::Parcel(i, self.state(i)));
        undo.push(Undo::Position(
            self.position[i] as usize,
            positions[self.position[i] as usize].clone(),
        ));
        if self.prev[i] != NONE {
            undo.push(Undo::Parcel(
                self.prev[i] as usize,
                self.state(self.prev[i] as usize),
            ));
        }
        if self.next[i] != NONE {
            undo.push(Undo::Parcel(
                self.next[i] as usize,
                self.state(self.next[i] as usize),
            ));
        }
        let p = positions[self.position[i] as usize].links_mut();
        if self.prev[i] == NONE {
            p.head = self.next[i];
        } else {
            self.next[self.prev[i] as usize] = self.next[i];
        }
        if self.next[i] != NONE {
            self.prev[self.next[i] as usize] = self.prev[i];
        }
        if p.plain == i as u32 {
            p.plain = NONE;
        }
        self.quantity[i] = Money::ZERO;
        self.basis[i] = Money::ZERO;
        if self.claim(i).is_none() {
            self.free.push(i as u32);
            undo.push(Undo::RemoveFree);
        }
    }
    fn lot(&self, i: usize) -> Lot {
        Lot {
            position: self.position[i],
            quantity: self.quantity[i],
            basis: self.basis[i],
            acquired: self.acquired[i],
            held_since: self.held_since[i],
            status: self.metadata[i].status,
            carriage: self.metadata[i].carriage,
            origin: self.origin[i],
            provenance: self.provenance[i],
            tie: self.tie[i],
        }
    }
    fn state(&self, i: usize) -> ParcelState {
        ParcelState {
            position: self.position[i],
            quantity: self.quantity[i],
            basis: self.basis[i],
            acquired: self.acquired[i],
            held_since: self.held_since[i],
            status: self.metadata[i].status,
            carriage: self.metadata[i].carriage,
            origin: self.origin[i],
            provenance: self.provenance[i],
            tie: self.tie[i],
            next: self.next[i],
            prev: self.prev[i],
            claim: self.claim.get(i).copied().flatten(),
        }
    }
    fn restore(&mut self, i: usize, s: ParcelState) {
        self.position[i] = s.position;
        self.quantity[i] = s.quantity;
        self.basis[i] = s.basis;
        self.acquired[i] = s.acquired;
        self.held_since[i] = s.held_since;
        self.metadata[i] = ParcelMetadata {
            status: s.status,
            carriage: s.carriage,
        };
        self.origin[i] = s.origin;
        self.provenance[i] = s.provenance;
        self.tie[i] = s.tie;
        self.next[i] = s.next;
        self.prev[i] = s.prev;
        if !self.claim.is_empty() {
            self.claim[i] = s.claim;
        }
    }
    fn truncate(&mut self, len: usize) {
        self.position.truncate(len);
        self.quantity.truncate(len);
        self.basis.truncate(len);
        self.acquired.truncate(len);
        self.held_since.truncate(len);
        self.metadata.truncate(len);
        self.origin.truncate(len);
        self.provenance.truncate(len);
        self.tie.truncate(len);
        self.next.truncate(len);
        self.prev.truncate(len);
        self.claim.truncate(len);
    }
    fn linked_quantities(&self, mut next: u32) -> impl Iterator<Item = Money> + '_ {
        std::iter::from_fn(move || {
            if next == NONE {
                return None;
            }
            let at = next as usize;
            next = self.next[at];
            Some(self.quantity[at])
        })
    }
    pub fn live(&self) -> impl Iterator<Item = usize> + '_ {
        self.quantity
            .iter()
            .enumerate()
            .filter_map(|(i, q)| (!q.is_zero()).then_some(i))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
struct DetailId(NonZeroU32);
impl DetailId {
    fn new(index: usize) -> Result<Self, Fault> {
        let id = u32::try_from(index)
            .ok()
            .and_then(|index| index.checked_add(1))
            .and_then(NonZeroU32::new)
            .ok_or_else(Fault::overflow)?;
        Ok(Self(id))
    }
    fn index(self) -> usize {
        self.0.get() as usize - 1
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct Posting {
    pub day: Day,
    pub from: Place,
    pub to: Place,
    primary: Quantity,
    pub anchor: Anchor,
    pub cause: PostingCause,
    pub location: Location,
    #[serde(skip)]
    pub(crate) gain: Money,
    #[serde(skip)]
    pub(crate) basis: Money,
    pub covers: Option<(Day, Day)>,
    pub attribution: Attribution,
    pub provenance: SourceRef,
    detail: Option<DetailId>,
}
/// A borrowed actual motion and its immutable source template. Actual posting
/// time and authored occurrence time are distinct for deferred payments.
#[derive(Clone, Copy, Debug)]
pub struct MotionRef<'a> {
    pub id: PostId,
    pub posting: &'a Posting,
    detail: Option<&'a MotionDetail>,
    pub template: Option<SourceTemplate<'a>>,
    pub authored_day: Day,
}
/// One authored motion that stands in this frozen Run. Partial deferred
/// settlements share their original identity and contribute one net observation.
#[derive(Clone, Copy, Debug)]
pub struct AuthoredMotion<'a> {
    pub source: MotionRef<'a>,
    pub quantity: Quantity,
    pub received: Amount,
}
impl Posting {
    /// Ordinary authored source, including a motion issuing claim parcels.
    pub fn authored_source(&self) -> bool {
        matches!(
            self.cause,
            PostingCause::Source
                | PostingCause::Controlled(_)
                | PostingCause::Issued(ClaimIssue {
                    course: Course::Forward,
                    ..
                })
        )
    }
    pub fn is_return(&self) -> bool {
        matches!(
            self.cause,
            PostingCause::Returned(_)
                | PostingCause::Reversed(_)
                | PostingCause::Issued(ClaimIssue {
                    course: Course::Back,
                    ..
                })
        )
    }
    pub fn payment(&self) -> Option<PaymentId> {
        match self.cause {
            PostingCause::Controlled(id)
            | PostingCause::Settled(id)
            | PostingCause::Returned(id) => Some(id),
            PostingCause::Issued(issue) => issue.payment,
            PostingCause::Source
            | PostingCause::Derived(_)
            | PostingCause::Measured(_)
            | PostingCause::Reversed(_) => None,
        }
    }
    pub fn parent(&self, run: &Run) -> Option<Anchor> {
        match self.cause {
            PostingCause::Settled(id) | PostingCause::Returned(id) => {
                Some(run.payments[id.index()].event.anchor)
            }
            PostingCause::Derived(anchor) => Some(anchor),
            PostingCause::Reversed(id) => Some(run.postings[id.get() as usize - 1].anchor),
            PostingCause::Issued(issue) if issue.course == Course::Back => issue
                .payment
                .map(|id| run.payments[id.index()].event.anchor),
            _ => self
                .payment()
                .and_then(|id| run.payments[id.index()].event.cause),
        }
    }
    pub fn source(&self, run: &Run) -> Anchor {
        self.payment()
            .map_or(self.anchor, |id| run.payments[id.index()].event.anchor)
    }
    pub fn measure(&self, run: &Run, end: End) -> crate::recognition::Measure<Amount> {
        crate::recognition::Measure::covered(self.day, self.amounts(run).at(end), self.covers)
    }
}
/// One disposed parcel slice. Acquisition and holding-period dates differ when
/// a tax rule carries a loss into a replacement; the physical inventory is shared.
#[derive(Clone, Debug, Serialize)]
pub struct Realization {
    pub day: Day,
    pub from: Sym,
    pub to: Sym,
    pub quantity: Quantity,
    pub basis: Option<Money>,
    pub proceeds: Option<Money>,
    pub gain: Option<Money>,
    pub acquired: Day,
    pub held_since: Day,
    pub origin: Anchor,
    pub anchor: Anchor,
    pub cause: Anchor,
    pub location: Location,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct ClaimId(pub usize);
/// A stable claim-owned parcel slot. Closed claims are never recycled.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct ParcelId(u32);
impl ParcelId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct PostId(pub usize);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct PaymentId(NonZeroU32);
impl PaymentId {
    fn new(index: usize) -> Result<Self, Fault> {
        u32::try_from(index)
            .ok()
            .and_then(|index| index.checked_add(1))
            .and_then(NonZeroU32::new)
            .map(Self)
            .ok_or_else(Fault::overflow)
    }
    pub fn index(self) -> usize {
        self.0.get() as usize - 1
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ClaimOrigin {
    Source { covers: Option<(Day, Day)> },
    Opening,
    Generated { stream: StreamId, recognized: Day },
}
/// Appended claim rows made by one funded motion. The checked compact range
/// fits the existing posting cause without widening every cash posting.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ClaimRange {
    first: u32,
    end: u32,
}
impl ClaimRange {
    fn new(first: usize, end: usize) -> Result<Self, Fault> {
        Ok(Self {
            first: first.try_into().map_err(|_| Fault::overflow())?,
            end: end.try_into().map_err(|_| Fault::overflow())?,
        })
    }
    pub fn indices(self) -> std::ops::Range<usize> {
        self.first as usize..self.end as usize
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct ClaimIssue {
    pub claims: ClaimRange,
    pub payment: Option<PaymentId>,
    pub course: Course,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Course {
    Forward,
    Back,
}
impl ClaimIssue {
    pub fn indices(self) -> std::ops::Range<usize> {
        self.claims.indices()
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum PostingCause {
    Source,
    /// A native-unit observation, with no financial inventory movement.
    Measured(MeasureAction),
    Controlled(PaymentId),
    Issued(ClaimIssue),
    Derived(Anchor),
    Settled(PaymentId),
    Returned(PaymentId),
    /// The exact accepted derived motion, reversed without re-evaluation.
    Reversed(NonZeroU32),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ClaimSource {
    pub anchor: Anchor,
    pub debtor: Sym,
    pub creditor: Sym,
    pub amount: Quantity,
    pub due: Option<Day>,
    pub made: Day,
    pub origin: ClaimOrigin,
    pub codes: Codes,
    pub location: Location,
    pub attribution: Attribution,
    pub provenance: SourceRef,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Claim {
    pub source: ClaimSource,
    pub parcel: ParcelId,
}
impl Claim {
    pub fn remaining(&self, run: &Run) -> Money {
        run.parcels.quantity[self.parcel.index()].abs()
    }
    pub fn quantity(&self, run: &Run) -> Quantity {
        let position = run.parcels.position[self.parcel.index()] as usize;
        Quantity::new(self.remaining(run), run.positions[position].key.unit)
    }
    /// The parcel slot and its original position survive complete relief.
    pub fn place(&self, run: &Run) -> Place {
        run.positions[run.parcels.position[self.parcel.index()] as usize]
            .key
            .place
    }
    pub fn source_ends(&self, run: &Run) -> (Place, Place) {
        self.source.ends_at(self.place(run))
    }
    pub fn is_receivable(&self, book: &Book, run: &Run) -> bool {
        !self.place(run).is_debt(book)
    }
    pub fn measure(&self) -> crate::recognition::Measure {
        self.source.measure()
    }
}
impl ClaimSource {
    fn event(event: &Event, owner: Sym, amount: Quantity) -> Self {
        Self {
            anchor: event.anchor,
            provenance: event.source.reference(),
            debtor: event.from,
            creditor: event.to,
            attribution: event.attribution.with_owner(owner),
            amount,
            due: event.due,
            made: event.day,
            origin: if event.mode == Mode::Opening {
                ClaimOrigin::Opening
            } else {
                ClaimOrigin::Source {
                    covers: event.covers,
                }
            },
            codes: event.codes.clone(),
            location: event.location,
        }
    }
    fn ends_at(&self, place: Place) -> (Place, Place) {
        place.source_ends(self.debtor, self.creditor)
    }
    fn initial_place(&self, book: &Book) -> Place {
        Place::for_claim(book, self.debtor, self.creditor, self.attribution.owner)
    }
    fn initial_receivable(&self, book: &Book) -> bool {
        Place::claim_incoming(book, self.debtor, self.creditor, self.attribution.owner)
    }
    pub fn measure(&self) -> crate::recognition::Measure {
        use crate::recognition::{Measure, Support};
        let support = match self.origin {
            ClaimOrigin::Generated { recognized, .. } => Support::On(recognized),
            ClaimOrigin::Source {
                covers: Some((from, until)),
            } => Support::Over { from, until },
            _ => Support::On(self.made),
        };
        Measure {
            occurred: self.made,
            quantity: self.amount,
            support,
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct WriteOff {
    pub day: Day,
    pub claim: ClaimId,
    pub quantity: Quantity,
    pub anchor: Anchor,
    pub description: Sym,
    pub location: Location,
}
impl WriteOff {
    pub fn claim<'a>(&self, run: &'a Run) -> &'a Claim {
        &run.claims[self.claim.0]
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settlement {
    pub claim: ClaimId,
    pub posting: PostId,
    pub amount: Money,
    pub basis: Option<Money>,
}
impl Settlement {
    pub fn claim<'a>(&self, run: &'a Run) -> &'a Claim {
        &run.claims[self.claim.0]
    }
    pub fn posting<'a>(&self, run: &'a Run) -> &'a Posting {
        &run.postings[self.posting.0]
    }
    pub fn source(&self, run: &Run) -> Anchor {
        self.posting(run).source(run)
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Kept {
    pub stream: StreamId,
    pub due: Day,
    pub day: Day,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Effect {
    pub anchor: Anchor,
    pub cause: Option<Anchor>,
    pub day: Day,
    pub occurred: Day,
    pub year: i32,
    pub owner: Sym,
    pub scope: Sym,
    pub kind: EffectKind,
    pub law: Anchor,
    pub step: u32,
    pub rule: Sym,
    pub quantity: Quantity,
    pub to: Sym,
    pub due: Option<Day>,
    pub purpose: Sym,
    pub location: Location,
}
impl Effect {
    pub(crate) fn owed(&self) -> Option<(Sym, Day)> {
        if matches!(self.kind, EffectKind::Owe | EffectKind::Penalty) && self.to != Sym(0) {
            self.due.map(|due| (self.to, due))
        } else {
            None
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectKind {
    Count,
    Penalty,
    Owe,
}
pub type LimitKey = (RuleStepId, Sym, Day);
#[derive(Clone, Copy, Debug)]
pub struct LimitRead {
    pub owner: Sym,
    pub day: Day,
    pub until: Day,
    pub comparison: crate::expr::Comparison,
    /// A native budget warns once per observed window, even after recovery.
    pub reported: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize, Deserialize)]
pub struct TallyKey {
    pub owner: Sym,
    pub year: i32,
    pub line: Sym,
    pub scope: Sym,
}
/// Provenance is a direct relation: immutable source identity or a posting's
/// logical index, including its shared Journal prefix.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistoryOrigin {
    Source(Anchor),
    Posting(usize),
}
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub day: Day,
    pub value: Money,
    pub origin: HistoryOrigin,
}
/// Logical series stay stable when a branch appends inventory positions. Rows
/// are packed only at freeze; a parent's claim prefix has its own row offset.
#[derive(Clone, Copy, Debug)]
struct Series(usize);
impl Series {
    fn position(index: usize) -> Self {
        Self(index * 2)
    }
    fn claim(index: usize) -> Self {
        Self(index * 2 + 1)
    }
    fn row(self, positions: usize) -> usize {
        self.0 / 2 + if self.0 & 1 == 1 { positions } else { 0 }
    }
    fn subject(self) -> HistorySubject {
        if self.0 & 1 == 0 {
            HistorySubject::Position(self.0 / 2)
        } else {
            HistorySubject::Claim(self.0 / 2)
        }
    }
}
const NO_RECORD: usize = usize::MAX;
#[derive(Clone, Copy, Debug)]
struct HistoryRecord {
    series: Series,
    previous: usize,
    step: Step,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HistorySubject {
    Position(usize),
    Claim(usize),
}
/// A canonical intraday state transition, borrowing its retained history row.
#[derive(Clone, Copy, Debug)]
pub struct HistoryChange<'a> {
    pub subject: HistorySubject,
    pub step: &'a Step,
    pub before: Money,
}
#[derive(Clone, Debug, Default)]
pub struct Histories {
    offsets: Vec<usize>,
    daily: Vec<usize>,
    records: Vec<HistoryRecord>,
    /// A forecast branch stores only changes after this immutable prefix.
    pub parent: Option<Arc<Histories>>,
    positions: usize,
}
impl Histories {
    pub fn at(&self, position: usize, day: Day) -> Money {
        position
            .checked_mul(2)
            .map_or(Money::ZERO, |index| self.lookup(Series(index), day))
    }
    pub fn claim_at(&self, claim: usize, day: Day) -> Money {
        claim
            .checked_mul(2)
            .and_then(|index| index.checked_add(1))
            .map_or(Money::ZERO, |index| self.lookup(Series(index), day))
    }
    fn lookup(&self, series: Series, day: Day) -> Money {
        let row = series.row(self.positions);
        let exists = if series.0 & 1 == 0 {
            series.0 / 2 < self.positions
        } else {
            row < self.offsets.len().saturating_sub(1)
        };
        let local = exists
            .then(|| self.offsets.get(row..=row + 1))
            .flatten()
            .and_then(|range| {
                let indices = &self.daily[range[0]..range[1]];
                indices
                    .partition_point(|&index| self.records[index].step.day <= day)
                    .checked_sub(1)
                    .map(|index| self.records[indices[index]].step.value)
            });
        local.unwrap_or_else(|| {
            self.parent
                .as_ref()
                .map_or(Money::ZERO, |parent| parent.lookup(series, day))
        })
    }
    /// Prefixes are traversed oldest first without allocating an iterator stack.
    pub fn changes(&self) -> HistoryChanges<'_> {
        let mut current = self;
        let mut depth = 0;
        while let Some(parent) = current.parent.as_deref() {
            current = parent;
            depth += 1;
        }
        HistoryChanges {
            root: self,
            current,
            depth,
            next: 0,
        }
    }
    fn change(&self, index: usize) -> HistoryChange<'_> {
        let record = &self.records[index];
        let before = if record.previous != NO_RECORD {
            self.records[record.previous].step.value
        } else {
            self.parent.as_ref().map_or(Money::ZERO, |parent| {
                parent.lookup(record.series, record.step.day)
            })
        };
        HistoryChange {
            subject: record.series.subject(),
            step: &record.step,
            before,
        }
    }
}
pub struct HistoryChanges<'a> {
    root: &'a Histories,
    current: &'a Histories,
    depth: usize,
    next: usize,
}
impl<'a> Iterator for HistoryChanges<'a> {
    type Item = HistoryChange<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if self.next < self.current.records.len() {
                let index = self.next;
                self.next += 1;
                return Some(self.current.change(index));
            }
            if self.depth == 0 {
                return None;
            }
            self.depth -= 1;
            self.current = self.root;
            for _ in 0..self.depth {
                self.current = self.current.parent.as_deref().unwrap();
            }
            self.next = 0;
        }
    }
}
#[derive(Clone, Debug)]
pub struct Payment {
    event: Event,
    state: PaymentState,
    first_post: Option<PostId>,
}
#[derive(Clone, Copy)]
struct PaymentMark {
    state: PaymentState,
    first_post: Option<PostId>,
}
/// A payment's committed lifecycle; observing it cannot mutate the source motion.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PaymentState {
    Deferred { remaining: Money, settled: Money },
    Posted,
    Returned,
    Voided,
}
impl Payment {
    pub fn event(&self) -> &Event {
        &self.event
    }
    pub fn remaining(&self) -> Money {
        match self.state {
            PaymentState::Deferred { remaining, .. } => remaining,
            _ => Money::ZERO,
        }
    }
    pub fn settled(&self) -> Money {
        match self.state {
            PaymentState::Deferred { settled, .. } => settled,
            PaymentState::Posted => {
                Self::budget(&self.event).map_or(Money::ZERO, |quantity| quantity.value)
            }
            _ => Money::ZERO,
        }
    }
    pub fn voided(&self) -> bool {
        matches!(self.state, PaymentState::Voided)
    }
    pub const fn state(&self) -> PaymentState {
        self.state
    }
    pub fn first_post(&self) -> Option<PostId> {
        self.first_post
    }
    fn checkpoint(&self) -> PaymentMark {
        PaymentMark {
            state: self.state,
            first_post: self.first_post,
        }
    }
    fn restore(&mut self, mark: PaymentMark) {
        self.state = mark.state;
        self.first_post = mark.first_post;
    }
}
#[derive(Clone, Copy, Debug)]
pub struct LoanState {
    pub payments: u32,
    pub rate: Money,
    pub payment: Money,
}
impl LoanState {
    fn initial(loan: &Loan, cadence: Cadence, precision: u32) -> Result<Self, Fault> {
        let rate = Loan::period_rate(loan.annual_rate, cadence).ok_or_else(Fault::overflow)?;
        let payment = annuity(loan.principal.value, rate, loan.payments)
            .ok_or_else(Fault::overflow)?
            .round_dp(precision);
        Ok(Self {
            payments: 0,
            rate: loan.annual_rate,
            payment,
        })
    }
    fn reprice(
        mut self,
        owed: Money,
        annual_rate: Money,
        cadence: Cadence,
        precision: u32,
        limit: u32,
    ) -> Result<Self, Fault> {
        let rate = Loan::period_rate(annual_rate, cadence).ok_or_else(Fault::overflow)?;
        self.payment = annuity(owed, rate, limit.saturating_sub(self.payments).max(1))
            .ok_or_else(Fault::overflow)?
            .round_dp(precision);
        self.rate = annual_rate;
        Ok(self)
    }
    /// One normative payment. The finite expected support supplies its limit.
    fn advance(
        mut self,
        owed: Money,
        cadence: Cadence,
        precision: u32,
        limit: u32,
    ) -> Result<(Self, Money, Money), Fault> {
        let rate = Loan::period_rate(self.rate, cadence).ok_or_else(Fault::overflow)?;
        let interest = owed
            .checked_mul(rate)
            .ok_or_else(Fault::overflow)?
            .round_dp(precision);
        let total = if self.payments + 1 >= limit {
            owed.checked_add(interest).ok_or_else(Fault::overflow)?
        } else {
            self.payment
                .min(owed.checked_add(interest).ok_or_else(Fault::overflow)?)
        };
        let principal = total.checked_sub(interest).ok_or_else(Fault::overflow)?;
        if principal < Money::ZERO {
            return Err(Fault::new(
                Code::InvalidAmount,
                "payment does not cover interest",
            ));
        }
        self.payments = self.payments.saturating_add(1);
        Ok((self, interest, principal))
    }
}
#[derive(Clone, Debug)]
pub struct Run {
    observation_start: Option<Day>,
    pub at: Day,
    pub base: Sym,
    pub positions: Vec<Position>,
    pub index: BTreeMap<PositionKey, usize>,
    pub parcels: Parcels,
    pub asset_parts: Vec<AssetPart>,
    pub consumptions: Journal<Consumption>,
    pub postings: Journal<Posting>,
    pub statements: Journal<Statement>,
    pub realizations: Journal<Realization>,
    pub adjustments: Journal<BasisAdjustment>,
    pub pending_carries: BTreeMap<Anchor, PendingCarry>,
    pub claims: Vec<Claim>,
    pub settlements: Journal<Settlement>,
    pub written_off: Journal<WriteOff>,
    pub effects: Journal<Effect>,
    pub limits: BTreeMap<LimitKey, LimitRead>,
    pub diagnostics: Vec<Diagnostic>,
    pub histories: Histories,
    pub payments: Vec<Payment>,
    pub rates: Rates,
    pub tallies: BTreeMap<TallyKey, Money>,
    pub kept: Journal<Kept>,
    pub omitted_inputs: Journal<InputOmission>,
    pub loans: BTreeMap<Sym, LoanState>,
    pub source_instances: Journal<SourceInstance>,
    amount_details: Journal<MotionDetail>,
}
impl Run {
    pub fn motion<'a>(&'a self, book: &'a Book, id: PostId) -> MotionRef<'a> {
        let posting = &self.postings[id.0];
        MotionRef {
            id,
            posting,
            detail: posting.detail.map(|id| &self.amount_details[id.index()]),
            template: self.source_template(book, posting.provenance),
            authored_day: self
                .source_day(book, posting.provenance)
                .unwrap_or(posting.day),
        }
    }
    /// The original concrete motion remains borrowable after a return; current
    /// eligibility is a separate projection over the payment's lifecycle.
    pub fn original_motion<'a>(&'a self, book: &'a Book, id: PostId) -> MotionRef<'a> {
        let original = match self.postings[id.0].cause {
            PostingCause::Reversed(original) => PostId(original.get() as usize - 1),
            _ => self.postings[id.0]
                .payment()
                .and_then(|id| self.payments[id.index()].first_post)
                .unwrap_or(id),
        };
        self.motion(book, original)
    }
    pub fn motions<'a>(&'a self, book: &'a Book) -> impl Iterator<Item = MotionRef<'a>> + 'a {
        (0..self.postings.len()).map(move |index| self.motion(book, PostId(index)))
    }
    fn plan_source(&self, source: SourceRef) -> Option<SourceRef> {
        match source {
            SourceRef::Posting(id) => {
                let source = self.postings.get(id.get() as usize - 1)?.provenance;
                (!matches!(source, SourceRef::Posting(_))).then_some(source)
            }
            source => Some(source),
        }
    }
    pub fn source_metadata<'a>(
        &'a self,
        book: &'a Book,
        source: SourceRef,
    ) -> Option<crate::provenance::SourceMetadata<'a>> {
        use crate::provenance::SourceMetadata;
        if let SourceRef::Posting(id) = source {
            let post = self.postings.get(id.get() as usize - 1)?;
            let plan = self.plan_source(source)?;
            // Every row issued by this one actual motion copies its deadline;
            // this is the source clause's due, not a (transaction, place) query.
            let due = match post.cause {
                PostingCause::Issued(issue) => self.claims.get(issue.indices().start)?.source.due,
                _ => match self.source_template(book, plan) {
                    Some(SourceTemplate::Event(event)) => event.due,
                    Some(SourceTemplate::Part { part, .. }) => part.due,
                    Some(SourceTemplate::Stream { .. }) => match plan {
                        SourceRef::Instance(id) => self
                            .source_template(book, self.source_instances.get(id.index())?.parent)
                            .and_then(SourceTemplate::metadata)
                            .and_then(|metadata| metadata.due),
                        _ => None,
                    },
                    Some(SourceTemplate::RuleStep { .. }) | None => None,
                },
            };
            return Some(SourceMetadata {
                attribution: post.attribution,
                due,
                covers: post.covers,
                codes: self.source_codes(book, plan),
                location: post.location,
            });
        }
        let mut metadata = self.source_template(book, source)?.metadata()?;
        metadata.codes = self.source_codes(book, source);
        Some(metadata)
    }
    /// The body actually chosen for this invocation, not an emitted-part order.
    fn source_body(&self, book: &Book, source: &SourceInstance) -> Option<std::ops::Range<usize>> {
        let body = match book.source_template(source.site?)? {
            SourceTemplate::Event(event) => book.authored_body(event)?,
            SourceTemplate::Stream { stream, .. } => book
                .promises
                .written(source.anchor)
                .and_then(|written| written.body)
                .or(stream.body)?
                .index() as usize,
            _ => return None,
        };
        Some(book.flows.get(body)?.parts.clone())
    }
    /// A checked linear address in (actual invocation, primary part), using
    /// the immutable Book's existing part arena as the stride. No emitted-part
    /// ordinal, packed bits, or retained leaf table is involved.
    fn source_leaf<'a>(
        &'a self,
        book: &Book,
        id: SourceLeafId,
    ) -> Option<(SourceInstanceId, &'a SourceInstance, usize)> {
        let group = id.index().checked_div(book.parts.len())?;
        Some((
            SourceInstanceId::new(group).ok()?,
            self.source_instances.get(group)?,
            id.index() % book.parts.len(),
        ))
    }
    pub fn source_day(&self, book: &Book, source: SourceRef) -> Option<Day> {
        match self.plan_source(source)? {
            SourceRef::Instance(id) => Some(self.source_instances.get(id.index())?.day),
            SourceRef::Part(id) | SourceRef::PartWithoutLocalCodes(id) => {
                Some(self.source_leaf(book, id)?.1.day)
            }
            SourceRef::Claim(id) => Some(self.claims.get(id.get() as usize - 1)?.source.made),
            SourceRef::Compiled(site) => match book.source_template(site)? {
                SourceTemplate::Event(event) => Some(event.day),
                SourceTemplate::Part {
                    header: crate::provenance::TemplateHeader::Event(header),
                    ..
                } => Some(header.day),
                _ => None,
            },
            SourceRef::Plain | SourceRef::Posting(_) => None,
        }
    }
    pub fn source_template<'a>(
        &'a self,
        book: &'a Book,
        source: SourceRef,
    ) -> Option<SourceTemplate<'a>> {
        let site = match self.plan_source(source)? {
            SourceRef::Compiled(site) => Some(site),
            SourceRef::Instance(id) => self.source_instances.get(id.index())?.site,
            SourceRef::Part(id) | SourceRef::PartWithoutLocalCodes(id) => {
                book.part_source(self.source_leaf(book, id)?.2)
            }
            SourceRef::Claim(id) => match self.claims.get(id.get() as usize - 1)?.source.origin {
                ClaimOrigin::Generated { stream, .. } => book.stream_source(stream),
                _ => None,
            },
            SourceRef::Plain | SourceRef::Posting(_) => None,
        }?;
        book.source_template(site)
    }
    fn source_local_codes<'a>(&'a self, book: &'a Book, source: SourceRef) -> &'a [Sym] {
        let Some(source) = self.plan_source(source) else {
            return &[];
        };
        match source {
            SourceRef::Compiled(site) => match book.source_template(site) {
                Some(SourceTemplate::Event(event)) => &event.codes,
                Some(SourceTemplate::Part { part, .. }) => &part.codes,
                _ => &[],
            },
            SourceRef::Instance(id) => self
                .source_instances
                .get(id.index())
                .map_or(&[], |source| &source.codes),
            SourceRef::Part(id) => self
                .source_leaf(book, id)
                .map_or(&[], |(_, _, part)| &book.parts[part].codes),
            SourceRef::PartWithoutLocalCodes(_) => &[],
            SourceRef::Claim(id) => self
                .claims
                .get(id.get() as usize - 1)
                .map_or(&[], |claim| &claim.source.codes),
            SourceRef::Plain | SourceRef::Posting(_) => &[],
        }
    }
    pub fn source_codes<'a>(&'a self, book: &'a Book, source: SourceRef) -> SourceCodes<'a> {
        let Some(source) = self.plan_source(source) else {
            return SourceCodes::default();
        };
        match source {
            SourceRef::Compiled(site) => book
                .source_template(site)
                .map_or_else(SourceCodes::default, SourceTemplate::codes),
            SourceRef::Instance(id) => {
                let Some(instance) = self.source_instances.get(id.index()) else {
                    return SourceCodes::default();
                };
                if matches!(
                    instance.site.and_then(|site| book.source_site(site)),
                    Some(SourceSite::Part { .. })
                ) {
                    SourceCodes {
                        header: self.source_local_codes(book, instance.parent),
                        local: &instance.codes,
                    }
                } else {
                    SourceCodes {
                        header: &instance.codes,
                        local: &[],
                    }
                }
            }
            SourceRef::Part(id) | SourceRef::PartWithoutLocalCodes(id) => {
                let Some((_, group, part)) = self.source_leaf(book, id) else {
                    return SourceCodes::default();
                };
                SourceCodes {
                    header: &group.codes,
                    local: if matches!(source, SourceRef::Part(_)) {
                        &book.parts[part].codes
                    } else {
                        &[]
                    },
                }
            }
            source => SourceCodes {
                header: self.source_local_codes(book, source),
                local: &[],
            },
        }
    }
    pub fn source_group(&self, book: &Book, source: SourceRef) -> SourceRef {
        let mut source = source;
        // Accepted parents are causal. A bounded walk also rejects malformed
        // externally supplied references without recursive stack growth.
        for _ in 0..self
            .source_instances
            .len()
            .saturating_add(book.source_sites().len())
            .saturating_add(2)
        {
            let Some(plan) = self.plan_source(source) else {
                return SourceRef::Plain;
            };
            source = match plan {
                SourceRef::Compiled(site) => match book.source_site(site) {
                    Some(SourceSite::Part {
                        parent: Some(parent),
                        ..
                    }) => SourceRef::Compiled(parent),
                    _ => return plan,
                },
                SourceRef::Instance(id) => {
                    let Some(instance) = self.source_instances.get(id.index()) else {
                        return SourceRef::Plain;
                    };
                    if matches!(
                        instance.site.and_then(|site| book.source_site(site)),
                        Some(SourceSite::Part { .. })
                    ) {
                        instance.parent
                    } else {
                        return plan;
                    }
                }
                SourceRef::Part(id) | SourceRef::PartWithoutLocalCodes(id) => {
                    return self
                        .source_leaf(book, id)
                        .map_or(SourceRef::Plain, |(group, _, _)| SourceRef::Instance(group));
                }
                SourceRef::Claim(_) | SourceRef::Plain => return plan,
                SourceRef::Posting(_) => return SourceRef::Plain,
            };
        }
        SourceRef::Plain
    }
    pub fn claim_codes<'a>(&'a self, book: &'a Book, claim: &Claim) -> SourceCodes<'a> {
        let index = claim.parcel.index();
        if self.parcels.metadata[index].carriage == Carriage::Plain {
            SourceCodes::default()
        } else {
            self.source_codes(book, self.parcels.provenance[index])
        }
    }
    pub fn parcel_codes<'a>(&'a self, book: &'a Book, index: usize) -> SourceCodes<'a> {
        if self.parcels.metadata[index].carriage == Carriage::Plain {
            SourceCodes::default()
        } else {
            self.source_codes(book, self.parcels.provenance[index])
        }
    }
    fn parcel_group(&self, book: &Book, index: usize) -> SourceRef {
        self.source_group(book, self.parcels.provenance[index])
    }

    pub(crate) fn observation_start(&self, _book: &Book) -> Option<Day> {
        self.observation_start
            .into_iter()
            .chain(
                self.histories
                    .changes()
                    .next()
                    .map(|change| change.step.day),
            )
            .min()
    }
    pub fn plain_cash(&self, position: usize) -> Money {
        match self.positions[position].contents {
            Contents::Cash(cash) => cash.map_or(Money::ZERO, |cash| cash.quantity),
            Contents::Lots(links) => {
                if links.plain == NONE {
                    Money::ZERO
                } else {
                    self.parcels.quantity[links.plain as usize]
                }
            }
        }
    }

    /// Current money not tied to another entity, before title allocation.
    pub(crate) fn free_quantity(&self, position: usize) -> Result<Money, Code> {
        if matches!(self.positions[position].contents, Contents::Cash(_)) {
            return Ok(self.plain_cash(position));
        }
        let mut quantity = Money::ZERO;
        let mut next = self.positions[position].head();
        while next != NONE {
            let index = next as usize;
            if self.parcels.tie[index] == Sym(0) {
                quantity = quantity
                    .checked_add(self.parcels.quantity[index])
                    .ok_or(Code::Overflow)?;
            }
            next = self.parcels.next[index];
        }
        Ok(quantity)
    }

    pub(crate) fn lot_indices(&self) -> impl Iterator<Item = usize> + '_ {
        self.parcels
            .live()
            .filter(|&i| self.positions[self.parcels.position[i] as usize].plain() != i as u32)
    }
    pub fn lots(&self) -> impl Iterator<Item = Lot> + '_ {
        self.lot_indices().map(|i| self.parcels.lot(i))
    }

    pub fn history_anchor(&self, origin: HistoryOrigin) -> Option<Anchor> {
        match origin {
            HistoryOrigin::Source(anchor) => Some(anchor),
            HistoryOrigin::Posting(index) => self.postings.get(index).map(|posting| posting.anchor),
        }
    }
    pub fn claim_remaining(&self, index: usize, day: Day) -> Money {
        self.histories.claim_at(index, day)
    }
    pub fn tally_values(&self, owner: Sym, line: Sym, year: i32) -> impl Iterator<Item = &Money> {
        let first = TallyKey {
            owner,
            line,
            year,
            scope: Sym(0),
        };
        let last = TallyKey {
            scope: Sym(u32::MAX),
            ..first
        };
        self.tallies.range(first..=last).map(|(_, value)| value)
    }
    /// A legal line for exactly one owner, across the systems that contributed.
    pub fn tally(&self, owner: Sym, line: Sym, year: i32) -> Option<Money> {
        self.tally_values(owner, line, year)
            .try_fold(Money::ZERO, |sum, value| sum.checked_add(*value))
    }
    /// Sum primary count effects. Household mirrors are excluded; legal
    /// calculations use `tally` with an explicit owner instead.
    pub fn counted(&self, line: Sym, year: i32) -> Option<Money> {
        self.effects
            .iter()
            .filter(|effect| {
                effect.kind == EffectKind::Count && effect.purpose == line && effect.year == year
            })
            .try_fold(Money::ZERO, |sum, effect| {
                sum.checked_add(effect.quantity.value)
            })
    }
    pub fn balance(&self, account: Sym, unit: Sym, at: Day) -> Money {
        self.index
            .get(&PositionKey {
                place: Place::Account(account),
                unit,
            })
            .map_or(Money::ZERO, |&p| self.histories.at(p, at))
    }
    pub fn convert(&self, value: Quantity, to: Sym, day: Day) -> Option<Money> {
        if value.value.is_zero() {
            return Some(Money::ZERO);
        }
        if value.unit == to || value.value.is_zero() {
            return Some(value.value);
        }
        fn rate(run: &Run, from: Sym, to: Sym, day: Day) -> Option<Money> {
            if from == to {
                return Some(Money::ONE);
            }
            if let Some(rates) = run.rates.get(&(from, to)) {
                let end = rates.partition_point(|r| r.0 <= day);
                if end > 0 {
                    return Some(rates[end - 1].1);
                }
            }
            let rates = run.rates.get(&(to, from))?;
            let end = rates.partition_point(|r| r.0 <= day);
            if end == 0 {
                return None;
            }
            Money::ONE.checked_div(rates[end - 1].1)
        }
        if let Some(rate) = rate(self, value.unit, to, day) {
            return value.value.checked_mul(rate);
        }
        // Reporting currency is the only triangulation bridge. Unrelated
        // commodity prices cannot silently choose a conversion route.
        if value.unit != self.base && to != self.base {
            let a = rate(self, value.unit, self.base, day)?;
            let b = rate(self, self.base, to, day)?;
            return value.value.checked_mul(a)?.checked_mul(b);
        }
        None
    }
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}
#[derive(Debug)]
struct Fault {
    code: Code,
    message: String,
}
impl From<crate::flow::Error> for Fault {
    fn from(error: crate::flow::Error) -> Self {
        Self::new(error.code(), error.to_string())
    }
}
impl From<Code> for Fault {
    fn from(code: Code) -> Self {
        if code == Code::Overflow {
            Self::overflow()
        } else {
            Self::new(
                code,
                "allocation needs nonnegative weights within a positive total",
            )
        }
    }
}
impl Fault {
    fn overflow() -> Self {
        Self {
            code: Code::Overflow,
            message: "decimal capacity exceeded; no value was rounded into an unrelated amount"
                .into(),
        }
    }
    fn new(code: Code, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}
#[derive(Clone, Copy)]
struct Take {
    index: usize,
    quantity: Money,
    basis: Money,
    acquired: Day,
    held_since: Day,
    status: ParcelStatus,
    carriage: Carriage,
    origin: Anchor,
    provenance: SourceRef,
    tie: Sym,
    plain: bool,
}
impl Take {
    fn lot(&self, position: u32) -> Lot {
        Lot {
            position,
            quantity: self.quantity,
            basis: self.basis,
            acquired: self.acquired,
            held_since: self.held_since,
            status: self.status,
            carriage: self.carriage,
            origin: self.origin,
            provenance: self.provenance,
            tie: self.tie,
        }
    }
}
#[derive(Default)]
struct ReliefPlan {
    cash: Money,
    takes: SmallVec<[Take; 4]>,
    quantity: Money,
    basis: Money,
}
impl ReliefPlan {
    fn basis_known(&self) -> bool {
        self.takes.iter().all(|take| take.status.basis_known())
    }
    fn slices(&self, position: u32) -> impl Iterator<Item = (Lot, bool)> + '_ {
        let cash = (!self.cash.is_zero()).then_some((
            Lot {
                basis: self.basis,
                ..Lot::cash(position, self.cash)
            },
            true,
        ));
        self.takes
            .iter()
            .map(move |take| (take.lot(position), take.plain))
            .chain(cash)
    }
}
struct Movement {
    before: Option<inventory::Mark>,
    fact: crate::recognition::Fact,
    quantities: Amounts,
    gain: Option<Money>,
    spent: SmallVec<[(Sym, Quantity); 2]>,
    realizations: std::ops::Range<usize>,
}
impl Movement {
    fn new(
        out: Quantity,
        incoming: Quantity,
        realized: usize,
        fact: crate::recognition::Fact,
    ) -> Self {
        Self::with_amounts(Amounts::known(out, incoming), realized, fact)
    }
    fn with_amounts(quantities: Amounts, realized: usize, fact: crate::recognition::Fact) -> Self {
        Self {
            before: None,
            fact,
            quantities,
            gain: Some(Money::ZERO),
            spent: SmallVec::new(),
            realizations: realized..realized,
        }
    }
}
#[derive(Clone, Copy)]
struct ParcelState {
    position: u32,
    quantity: Money,
    basis: Money,
    acquired: Day,
    held_since: Day,
    status: ParcelStatus,
    carriage: Carriage,
    origin: Anchor,
    provenance: SourceRef,
    tie: Sym,
    next: u32,
    prev: u32,
    claim: Option<NonZeroU32>,
}
#[derive(Clone)]
enum Undo {
    Reach(laws::ReachKey, Option<Arc<laws::Subscription>>),
    Position(usize, Position),
    Parcel(usize, ParcelState),
    RestoreFree(u32),
    RemoveFree,
    Payment(usize, PaymentMark),
    Rate((Sym, Sym), usize),
    Tally(TallyKey, Option<Money>),
    Loan(Sym, Option<LoanState>),
    Check(PositionKey, Option<reconciliation::LastCheck>),
    Carry(Anchor, Option<PendingCarry>),
    Stream(usize, StreamProgress),
    AssetPart(usize, AssetPart),
    Limit(LimitKey, Option<LimitRead>),
}
#[derive(Clone, Copy)]
struct Checkpoint {
    blocked: Option<usize>,
    watches: Option<crate::watch::Mark>,
    undo: usize,
    purpose: usize,
    agenda: usize,
    reach_order: usize,
    positions: usize,
    parcels: usize,
    postings: usize,
    statements: usize,
    realizations: usize,
    adjustments: usize,
    claims: usize,
    payments: usize,
    effects: usize,
    settlements: usize,
    written_off: usize,
    changes: usize,
    diagnostics: usize,
    kept: usize,
    omitted_inputs: usize,
    asset_parts: usize,
    consumptions: usize,
    source_instances: usize,
    amount_details: usize,
}
/// Adjudicated occurrences are immutable: a later accepted keep cannot select
/// a due at or behind the frontier. Diagnostics retain only the missed prefix.
#[derive(Clone, Copy, Default)]
struct StreamProgress {
    through: Option<Day>,
    missed: usize,
    first: Option<Day>,
}
#[derive(Clone, Copy)]
struct PaymentMatch {
    header: Anchor,
    party: Sym,
    remaining: Option<Money>,
    unit: Sym,
    owner: Option<Sym>,
}
struct PaymentLeg {
    group: SourceRef,
    party: Sym,
    target: Sym,
    quantity: Quantity,
    realized: bool,
    order: usize,
}
struct RecipientSupport {
    group: SourceRef,
    party: Sym,
    owner: Sym,
    order: usize,
}
#[derive(Clone, Copy)]
struct PaymentRemainder {
    group: SourceRef,
    party: Sym,
    unit: Sym,
    owner: Option<Sym>,
    recipient: Option<Sym>,
    amount: crate::allocation::Exact,
}
impl PaymentRemainder {
    fn key(&self) -> (SourceRef, Sym, Sym, Option<Sym>) {
        (self.group, self.party, self.unit, self.owner)
    }
}
#[derive(Clone, Copy)]
struct OccurrenceReading<'a> {
    stream: &'a crate::model::Stream,
    due: Day,
    source: Anchor,
    values: &'a [InputValue],
    factor: crate::expr::Scalar,
    omitted: &'a std::cell::RefCell<SmallVec<[InputId; 4]>>,
    template_end: Option<usize>,
}
impl OccurrenceReading<'_> {
    fn at_part(self, index: Option<usize>) -> Self {
        if index
            .zip(self.template_end)
            .is_some_and(|(index, end)| index >= end)
        {
            Self {
                factor: crate::expr::Scalar::from_integer(1),
                ..self
            }
        } else {
            self
        }
    }
    fn scale(self, q: Quantity, book: &Book) -> Result<Quantity, crate::flow::Error> {
        if self.factor == crate::expr::Scalar::from_integer(1) {
            return Ok(q);
        }
        let value = self
            .factor
            .scale(q.value, book.precision(q.unit))
            .ok_or(crate::flow::Error::Overflow)?;
        Ok(Quantity::new(value, q.unit))
    }
    fn finish(self, run: &mut Run) {
        let mut omitted = self.omitted.borrow_mut();
        omitted.sort_unstable();
        omitted.dedup();
        for &input in omitted.iter() {
            run.omitted_inputs.push(InputOmission {
                occurrence: self.source,
                input,
            });
        }
    }
}
#[derive(Clone)]
struct ExecutionState {
    run: Run,
    memory: ExecutionMemory,
}
#[derive(Clone)]
struct ExecutionMemory {
    blocked: Option<usize>,
    payment_match: Option<PaymentMatch>,
    payment: Option<(PaymentId, SourceRef)>,
    returning: Option<PostId>,
    has_custody: bool,
    changes: Vec<HistoryRecord>,
    candidates: Vec<u32>,
    cursors: Vec<usize>,
    machine: laws::RuleMachine,
    purpose: Option<purpose::Totals>,
    watches: Option<crate::watch::History>,
    agenda: calendar::Agenda,
    checks: BTreeMap<PositionKey, reconciliation::LastCheck>,
    unsolved: BTreeMap<PositionKey, (Day, Location)>,
    /// Every occurrence up to this frontier has been adjudicated once.
    progress: Vec<StreamProgress>,
    undo: Vec<Undo>,
    controls: payment::Controls,
    occurrences: std::collections::HashMap<(SourceSiteId, Day), SourceInstanceId>,
    solutions: Option<std::sync::Arc<[crate::inference::SolvedOperand]>>,
}
#[derive(Clone)]
struct Fold<'b, C: axiom_syntax::Control + Copy = axiom_syntax::Never> {
    control: C,
    book: &'b Book,
    selected: Selection<'b>,
    state: ExecutionState,
}
fn oriented(event: &Event) -> Result<std::borrow::Cow<'_, Event>, Fault> {
    if let Some(quantity) = event
        .quantity
        .filter(|quantity| quantity.value < Money::ZERO)
    {
        if event.action == Action::Exchange {
            return Err(Fault::new(
                Code::InvalidAmount,
                "an exchange needs positive quantities; write the reverse exchange explicitly",
            ));
        }
        let mut reverse = event.clone();
        std::mem::swap(&mut reverse.from, &mut reverse.to);
        reverse.quantity = Some(Quantity::new(-quantity.value, quantity.unit));
        Ok(std::borrow::Cow::Owned(reverse))
    } else {
        Ok(std::borrow::Cow::Borrowed(event))
    }
}

pub(crate) const fn event_phase(action: Action, mode: Mode, from: Sym) -> u8 {
    match (action, mode) {
        (Action::Split(_), _) => 0,
        (Action::Opening | Action::Price, _) => 1,
        // A deferred source and its controls precede ordinary same-day flows.
        (Action::Transfer | Action::Exchange | Action::Compound(_), Mode::Pending) => 2,
        (Action::Settle | Action::Void | Action::Returned, _) => 3,
        (Action::Installment(_), _) => 5,
        (Action::Waive, _) if !matches!(from.namespace(), Namespace::Contract) => 6,
        (Action::Assert, _) => 7,
        _ => 4,
    }
}
pub(crate) const fn event_order(event: &Event) -> (Day, u8, u32, u32) {
    (
        event.day,
        event_phase(event.action, event.mode, event.from),
        event.location.file,
        event.location.span.start,
    )
}
/// Merge ordered borrowed or generated programs without retaining their events.
fn merge_events<'a>(
    left: impl Iterator<Item = std::borrow::Cow<'a, Event>>,
    right: impl Iterator<Item = std::borrow::Cow<'a, Event>>,
) -> impl Iterator<Item = std::borrow::Cow<'a, Event>> {
    let mut left = left.peekable();
    let mut right = right.peekable();
    let mut previous = None;
    std::iter::from_fn(move || match (left.peek(), right.peek()) {
        (Some(a), Some(b)) if event_order(a) <= event_order(b) => left.next(),
        (Some(_), Some(_)) | (None, Some(_)) => right.next(),
        (Some(_), None) => left.next(),
        (None, None) => None,
    })
    .inspect(move |event| {
        let order = event_order(event);
        debug_assert!(previous.is_none_or(|previous| previous <= order));
        previous = Some(order);
    })
}

pub fn evaluate(book: &Book, at: Day) -> Run {
    evaluate_events(book, at, &[], false)
}
/// Borrowed overlays and lazy projections advance precisely the same fold.
pub(crate) fn evaluate_events<'a>(
    book: &'a Book,
    at: Day,
    additional: impl EventProgram<'a>,
    plans: bool,
) -> Run {
    evaluate_selected(Selection::all(book), at, additional, plans)
}
pub(crate) fn evaluate_selected<'a>(
    selected: Selection<'a>,
    at: Day,
    additional: impl EventProgram<'a>,
    plans: bool,
) -> Run {
    evaluate_selected_controlled(selected, at, additional, plans, axiom_syntax::Never)
        .expect("uncancellable evaluation")
}
pub(crate) fn evaluate_controlled(
    book: &Book,
    at: Day,
    control: impl axiom_syntax::Control + Copy,
) -> Result<Run, axiom_syntax::Cancelled> {
    evaluate_selected_controlled(Selection::all(book), at, &[], false, control)
}
fn evaluate_selected_controlled<'a, C: axiom_syntax::Control + Copy>(
    selected: Selection<'a>,
    at: Day,
    additional: impl EventProgram<'a>,
    plans: bool,
    control: C,
) -> Result<Run, axiom_syntax::Cancelled> {
    control.checkpoint()?;
    let book = selected.book();
    let (mut fold, resolved) = prepare_controlled(
        book,
        selected,
        at,
        additional.control_sources(),
        None,
        plans,
        control,
    );
    fold.control.checkpoint()?;
    let (projected, mut observations) = additional.parts();
    if let Some(program) = &resolved {
        fold.execute(
            merge_events(program.iter(), projected),
            at,
            plans,
            false,
            &mut observations,
        );
    } else {
        fold.execute(
            merge_events(selected.iter().map(std::borrow::Cow::Borrowed), projected),
            at,
            plans,
            false,
            &mut observations,
        );
    }
    fold.control.checkpoint()?;
    fold.monitor();
    fold.report_overdue();
    fold.control.checkpoint()?;
    fold.freeze();
    fold.control.checkpoint()?;
    Ok(fold.state.run)
}

/// A dynamic quantity may inspect inventory only after its affine source is
/// known. Reuse the numeric fold, leaving every unresolved motion unapplied.
pub(crate) fn inventory_before_controlled(
    selected: Selection<'_>,
    before: Anchor,
    account: Sym,
    unit: Sym,
    day: Day,
    control: impl axiom_syntax::Control + Copy,
) -> Result<Result<crate::flow::Inventory, crate::flow::Error>, axiom_syntax::Cancelled> {
    let book = selected.book();
    control.checkpoint()?;
    for (id, event) in selected
        .indexed()
        .take_while(|(_, event)| event.anchor != before)
    {
        control.checkpoint()?;
        for source in book.event_sources(id, event) {
            control.checkpoint()?;
            if source.mode() != Mode::Planned
                && match source.part {
                    Some((_, part)) => matches!(part.amount, crate::flow::Amount::Hole(_)),
                    None => {
                        matches!(source.header.action, Action::Transfer | Action::Exchange)
                            && !source.header.unknown.is_empty()
                    }
                }
            {
                return Ok(Err(crate::flow::Error::Inference(
                    "source inventory follows an unresolved amount",
                )));
            }
        }
    }
    let mut fold = initialize_controlled(
        book,
        selected,
        day,
        &[],
        ExecutionCapacity::Run(None),
        false,
        control,
    );
    control.checkpoint()?;
    fold.advance_until(selected.iter(), day, false, false, Some(before));
    control.checkpoint()?;
    Ok(fold.inventory(account, unit))
}

#[cfg(test)]
fn initialize<'b>(
    book: &'b Book,
    selected: Selection<'b>,
    at: Day,
    additional: &[Event],
    prefix: Option<Day>,
    plans: bool,
) -> Fold<'b> {
    initialize_controlled(
        book,
        selected,
        at,
        additional,
        ExecutionCapacity::Run(prefix),
        plans,
        axiom_syntax::Never,
    )
}
fn initialize_controlled<'b, C: axiom_syntax::Control + Copy>(
    book: &'b Book,
    selected: Selection<'b>,
    at: Day,
    additional: &[Event],
    storage: ExecutionCapacity,
    plans: bool,
    control: C,
) -> Fold<'b, C> {
    let (capacity, history_capacity) = match storage {
        ExecutionCapacity::Run(prefix) => {
            let capacity = selected.len().saturating_add(additional.len());
            (
                capacity,
                prefix.map_or(capacity, |through| {
                    selected.partition_point(|event| event.day <= through)
                }),
            )
        }
        ExecutionCapacity::Preparation => (0, 0),
    };
    let mut f = Fold {
        book,
        selected,
        control,
        state: ExecutionState {
            run: Run {
                observation_start: selected.observation_start(),
                at,
                base: book.base,
                positions: Vec::new(),
                index: BTreeMap::new(),
                parcels: Parcels::with_capacity(capacity.min(65_536)),
                asset_parts: Vec::new(),
                consumptions: Journal::default(),
                postings: Journal::with_capacity(capacity),
                statements: Journal::default(),
                source_instances: Journal::default(),
                amount_details: Journal::default(),
                realizations: Journal::default(),
                adjustments: Journal::default(),
                pending_carries: BTreeMap::new(),
                claims: Vec::new(),
                settlements: Journal::default(),
                written_off: Journal::default(),
                effects: Journal::default(),
                limits: BTreeMap::new(),
                diagnostics: book.diagnostics.clone(),
                histories: Histories::default(),
                payments: Vec::new(),
                rates: BTreeMap::new(),
                tallies: BTreeMap::new(),
                kept: Journal::default(),
                omitted_inputs: Journal::default(),
                loans: BTreeMap::new(),
            },
            memory: ExecutionMemory {
                blocked: None,
                payment_match: None,
                payment: None,
                returning: None,
                occurrences: Default::default(),
                solutions: None,
                // Book is immutably borrowed throughout this fold. Additional motions
                // cannot introduce declarations or change the reference's static via binding.
                has_custody: book.names.get("via").is_some(),

                changes: Vec::with_capacity(history_capacity.saturating_mul(2)),
                candidates: Vec::new(),
                cursors: Vec::new(),
                machine: laws::RuleMachine::default(),
                purpose: (!book.budgets.is_empty()
                    || book.expressions().any(|expression| {
                        expression
                            .program()
                            .is_ok_and(|program| program.reads_total())
                    }))
                .then(purpose::Totals::default),
                watches: crate::watch::History::compile(selected),
                agenda: calendar::Agenda::default(),
                checks: BTreeMap::new(),
                unsolved: BTreeMap::new(),
                progress: vec![StreamProgress::default(); book.promises.streams.len()],
                undo: Vec::with_capacity(32),
                controls: payment::Controls::new(selected.iter(), additional, plans),
            },
        },
    };
    if f.control.cancelled() {
        return f;
    }
    f.state
        .memory
        .controls
        .compounds(book, selected, additional);
    for event in selected.iter() {
        if f.control.cancelled() {
            return f;
        }
        if event.action == Action::Price
            && let Some(q) = event.quantity.filter(|q| q.value > Money::ZERO)
        {
            f.state
                .run
                .rates
                .entry((event.from, q.unit))
                .or_default()
                .push((event.day, q.value, event.anchor));
        }
    }
    for rates in f.state.run.rates.values_mut() {
        rates.sort_by_key(|r| r.0);
    }
    let (agenda, diagnostics) = calendar::Agenda::compile(
        book,
        selected,
        additional,
        at,
        f.control,
        |binding, expression| f.deadline_day(binding, expression),
    );
    f.state.memory.agenda = agenda;
    f.state.run.diagnostics.extend(diagnostics);
    f.state.memory.undo.clear();
    f
}

fn prepare_controlled<'b, C: axiom_syntax::Control + Copy>(
    book: &'b Book,
    selected: Selection<'b>,
    at: Day,
    additional: &[Event],
    prefix: Option<Day>,
    plans: bool,
    control: C,
) -> (Fold<'b, C>, Option<crate::inference::ResolvedProgram<'b>>) {
    prepare_reserved(
        book,
        selected,
        at,
        additional,
        ExecutionCapacity::Run(prefix),
        plans,
        control,
    )
}
fn prepare_reserved<'b, C: axiom_syntax::Control + Copy>(
    book: &'b Book,
    selected: Selection<'b>,
    at: Day,
    additional: &[Event],
    storage: ExecutionCapacity,
    plans: bool,
    control: C,
) -> (Fold<'b, C>, Option<crate::inference::ResolvedProgram<'b>>) {
    let mut f = initialize_controlled(book, selected, at, additional, storage, plans, control);
    if f.control.cancelled() {
        return (f, None);
    }
    let resolved = crate::inference::resolve_with_controls_controlled(
        book,
        selected,
        at,
        &f.state.memory.controls,
        f.control,
    )
    .map(|(program, diagnostics)| {
        f.state.run.diagnostics.extend(diagnostics);
        program
    });
    if let Some(program) = &resolved {
        f.state.memory.solutions = program.solutions.clone();
        f.remember_unknowns(program.iter());
    } else {
        f.remember_unknowns(selected.iter());
    }
    (f, resolved.filter(|program| program.has_replacements()))
}

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    fn bind_occurrence(
        &mut self,
        header: SourceSiteId,
        day: Day,
    ) -> Result<SourceInstanceId, Fault> {
        if let Some(&source) = self.state.memory.occurrences.get(&(header, day)) {
            return Ok(source);
        }
        let Some(SourceTemplate::Event(event)) = self.book.source_template(header) else {
            return Err(Fault::new(
                Code::WrongKind,
                "a projected source needs a written header",
            ));
        };
        let id = SourceInstanceId::new(self.state.run.source_instances.len())
            .map_err(|code| Fault::new(code, "source instance table exceeds compact domain"))?;
        let mut hash = blake3::Hasher::new();
        hash.update(&event.anchor.0);
        hash.update(&day.0.to_le_bytes());
        let mut anchor = Anchor::default();
        anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
        let instance = SourceInstance {
            site: Some(header),
            anchor,
            day,
            parent: SourceRef::Compiled(header),
            codes: event.codes.clone(),
        };
        self.state.run.source_instances.push(instance);
        self.state.memory.occurrences.insert((header, day), id);
        Ok(id)
    }
    fn source_event<'a>(&mut self, event: &'a Event) -> Result<std::borrow::Cow<'a, Event>, Fault> {
        let projected = match event.source {
            SourceUse::Projected { site, header } => {
                let parent = self.bind_occurrence(header, event.day)?;
                if site == header {
                    let mut resolved = event.clone();
                    resolved.source = SourceUse::Instance(parent);
                    resolved.anchor = self.state.run.source_instances[parent.index()].anchor;
                    return Ok(std::borrow::Cow::Owned(resolved));
                }
                let Some(SourceSite::Part { part, .. }) = self.book.source_site(site) else {
                    return Err(Fault::new(
                        Code::WrongKind,
                        "a projected child needs a written part",
                    ));
                };
                let mut hash = blake3::Hasher::new();
                hash.update(&self.state.run.source_instances[parent.index()].anchor.0);
                hash.update(&self.book.parts[part.index()].anchor.0);
                let mut anchor = Anchor::default();
                anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
                Some((site, SourceRef::Instance(parent), anchor))
            }
            _ => None,
        };
        let (site, parent) = match event.source {
            SourceUse::Instance(_)
            | SourceUse::Claim(_)
            | SourceUse::Part(_)
            | SourceUse::PartWithoutLocalCodes(_) => {
                return Ok(std::borrow::Cow::Borrowed(event));
            }
            SourceUse::Compiled(site) => (Some(site), SourceRef::Compiled(site)),
            SourceUse::Bound { site, parent } => (site, parent),
            SourceUse::Unspecified => (None, SourceRef::Plain),
            SourceUse::Projected { .. } => {
                let (site, parent, _) = projected.unwrap();
                (Some(site), parent)
            }
        };
        let compiled = match site.and_then(|site| self.book.source_site(site)) {
            Some(SourceSite::Event(id)) => {
                self.book.events.get(id.index()).is_some()
                    && matches!(event.source, SourceUse::Compiled(_))
            }
            Some(SourceSite::Part {
                parent: Some(header),
                ..
            }) => {
                parent == SourceRef::Compiled(header)
                    && matches!(
                        self.book.source_template(header),
                        Some(SourceTemplate::Event(_))
                    )
            }
            _ => false,
        };
        if compiled {
            return Ok(std::borrow::Cow::Borrowed(event));
        }
        let anchor = projected.map_or(event.anchor, |(_, _, anchor)| anchor);
        if let (Some(SourceSite::Part { part, .. }), SourceRef::Instance(group_id)) =
            (site.and_then(|site| self.book.source_site(site)), parent)
            && let Some(group) = self.state.run.source_instances.get(group_id.index())
            && let Some(parts) = self.state.run.source_body(self.book, group)
        {
            let anchored = projected.is_some() || {
                let mut hash = blake3::Hasher::new();
                hash.update(&group.anchor.0);
                hash.update(&self.book.parts[part.index()].anchor.0);
                anchor.0 == hash.finalize().as_bytes()[..16]
            };
            if parts.contains(&part.index()) && event.day == group.day && anchored {
                let leaf = SourceLeafId::part(group_id, part, self.book.parts.len());
                let source = if event.codes.as_ref() == self.book.parts[part.index()].codes.as_ref()
                {
                    leaf.map(SourceUse::Part)
                } else if event.codes.is_empty() {
                    leaf.map(SourceUse::PartWithoutLocalCodes)
                } else {
                    None
                };
                if let Some(source) = source {
                    let mut resolved = event.clone();
                    resolved.source = source;
                    resolved.anchor = anchor;
                    return Ok(std::borrow::Cow::Owned(resolved));
                }
            }
        }
        let id = SourceInstanceId::new(self.state.run.source_instances.len())
            .map_err(|code| Fault::new(code, "source instance table exceeds compact domain"))?;
        let instance = SourceInstance {
            site,
            anchor,
            day: event.day,
            parent,
            codes: event.codes.clone(),
        };
        self.state.run.source_instances.push(instance);
        let mut resolved = event.clone();
        resolved.source = SourceUse::Instance(id);
        resolved.anchor = anchor;
        Ok(std::borrow::Cow::Owned(resolved))
    }

    fn remember_unknowns<E: std::borrow::Borrow<Event>>(
        &mut self,
        events: impl Iterator<Item = E>,
    ) {
        for source in events {
            if self.control.cancelled() {
                return;
            }
            let event = source.borrow();
            if self.state.memory.controls.voids(event) || event.mode == Mode::Planned {
                continue;
            }
            if matches!(event.action, Action::Transfer | Action::Exchange)
                && !event.unknown.is_empty()
            {
                for quantity in [event.quantity, event.received, event.price]
                    .into_iter()
                    .flatten()
                {
                    self.remember_hole(event, quantity.unit, [event.from, event.to]);
                }
            }
            if let Action::Compound(id) = event.action {
                for index in self.book.flows[id as usize].parts.clone() {
                    let part = &self.book.parts[index];
                    if let crate::flow::Amount::Hole(unit) = part.amount {
                        let id = crate::PartId::new(index).expect("checked part index");
                        if crate::inference::solution(
                            self.state.memory.solutions.as_deref().unwrap_or(&[]),
                            crate::inference::Operand::Part(id),
                        )
                        .is_none()
                        {
                            let source = crate::flow::Bound {
                                site: self.book.part_source(index),
                                part: Some(part),
                                quantity: Quantity::new(Money::ZERO, unit),
                                received: None,
                                from: part.from,
                                to: part.to,
                            }
                            .event(event);
                            if !self.state.memory.controls.voids(&source) {
                                self.remember_hole(&source, unit, [source.from, source.to]);
                            }
                        }
                    }
                }
            }
        }
    }
    fn remember_hole(&mut self, event: &Event, unit: Sym, ends: [Sym; 2]) {
        for account in ends {
            let account = self.book.custody(account).unwrap_or(account);
            if self.book.owned(account) {
                self.state
                    .memory
                    .unsolved
                    .entry(PositionKey {
                        place: Place::Account(account),
                        unit,
                    })
                    .or_insert((event.day, event.location));
            }
        }
    }
}

/// An immutable historical prefix with a reusable transactional branch. Workers
/// copy live state once per batch; each path then rewinds only its own writes.
/// Historical postings and parcel relief are never replayed for another path.
#[derive(Clone)]
pub(crate) struct Continuation<'b, C: axiom_syntax::Control + Copy = axiom_syntax::Never> {
    fold: Fold<'b, C>,
    resolved: Option<crate::inference::ResolvedProgram<'b>>,
    split: usize,
    mark: Checkpoint,
    change_capacity: usize,
    through: Day,
    prepared_diagnostics: usize,
}
#[derive(Debug)]
pub(crate) enum TrialError {
    Blocked(Diagnostic),
    Unavailable(Diagnostic),
}
impl TrialError {
    fn unavailable(diagnostics: &[Diagnostic]) -> Option<Self> {
        diagnostics
            .iter()
            .find(|diagnostic| {
                diagnostic.severity == Severity::Error && diagnostic.code == Code::Inference
            })
            .cloned()
            .map(Self::Unavailable)
    }
}
impl<'b> Continuation<'b> {
    pub fn new<'a>(book: &'b Book, start: Day, at: Day, additional: impl EventProgram<'a>) -> Self {
        Self::selected(Selection::all(book), start, at, additional)
    }
    pub fn selected<'a>(
        selected: Selection<'b>,
        start: Day,
        at: Day,
        additional: impl EventProgram<'a>,
    ) -> Self {
        Self::capture(selected, start, at, additional, true)
    }
    /// Today's authored state before today's closing laws, over the same arena.
    pub fn open(book: &'b Book, start: Day, at: Day) -> Self {
        Self::capture(Selection::all(book), start, at, &[], false)
    }
    pub(crate) fn capture<'a>(
        selected: Selection<'b>,
        start: Day,
        at: Day,
        additional: impl EventProgram<'a>,
        closed: bool,
    ) -> Self {
        Self::capture_controlled(
            selected,
            start,
            at,
            additional,
            closed,
            true,
            axiom_syntax::Never,
        )
        .expect("uncancellable capture")
    }
    pub fn prefix(&self) -> &Run {
        &self.fold.state.run
    }
    /// Apply one current-day trial before closings, judge the same suffix, and
    /// roll back to the shared prefix. Only immediate blocking checks veto it.
    pub fn with_movement<R>(
        &mut self,
        movement: Option<&Event>,
        read: impl FnOnce(&Run) -> R,
    ) -> Result<R, TrialError> {
        debug_assert!(
            self.fold
                .state
                .memory
                .controls
                .matches_additional(self.fold.book, &[])
        );
        self.fold.state.memory.blocked = None;
        let diagnostic_start = self.fold.state.run.diagnostics.len();
        if let Some(event) = movement {
            debug_assert_eq!(event.day, self.through);
            debug_assert!(matches!(event.action, Action::Transfer | Action::Exchange));
            self.fold
                .advance_open(std::iter::once(event), event.day, true, true, None);
            if let Some(index) = self.fold.state.memory.blocked {
                let failure = self.fold.state.run.diagnostics[index].clone();
                self.fold.freeze();
                self.rewind();
                return Err(TrialError::Blocked(failure));
            }
            if let Some(failure) =
                TrialError::unavailable(&self.fold.state.run.diagnostics[diagnostic_start..])
            {
                self.fold.freeze();
                self.rewind();
                return Err(failure);
            }
        }
        self.with_events(&[], |run| {
            match TrialError::unavailable(&run.diagnostics[diagnostic_start..]) {
                Some(failure) => Err(failure),
                None => Ok(read(run)),
            }
        })
    }
    pub fn with_events<'a, R>(
        &mut self,
        additional: impl EventProgram<'a>,
        read: impl FnOnce(&Run) -> R,
    ) -> R
    where
        'b: 'a,
    {
        let sources = additional.control_sources();
        // A newly introduced control can target an untracked historical source.
        // Changed/removed same-day controls can also invalidate the prefix.
        let budget_start_changed = !self.fold.book.budgets.is_empty()
            && sources
                .iter()
                .filter(|event| event.establishes_observation())
                .any(|event| {
                    self.fold
                        .selected
                        .observation_start()
                        .is_none_or(|first| event.day < first)
                });
        let changes_prefix = sources
            .iter()
            .any(|event| event.day <= self.through || event.action == Action::Price);
        if budget_start_changed
            || changes_prefix
            || additional.after().is_some_and(|after| after < self.through)
            || !self
                .fold
                .state
                .memory
                .controls
                .matches_additional(self.fold.book, sources)
        {
            return read(&evaluate_selected(
                self.fold.selected,
                self.fold.state.run.at,
                additional,
                true,
            ));
        }
        let (projected, mut observations) = additional.parts();
        // Empty branch buffers clone without allocating; each worker reserves
        // its suffix once, rather than pinning future capacity in the prefix.
        self.fold.state.memory.changes.reserve(self.change_capacity);
        let at = self.fold.state.run.at;
        if let Some(program) = &self.resolved {
            self.fold.execute(
                merge_events(program.iter_range(self.split..program.len()), projected),
                at,
                true,
                true,
                &mut observations,
            );
        } else {
            self.fold.execute(
                merge_events(
                    self.fold
                        .selected
                        .iter_range(self.split..self.fold.selected.len())
                        .map(std::borrow::Cow::Borrowed),
                    projected,
                ),
                at,
                true,
                true,
                &mut observations,
            );
        }
        self.fold.monitor();
        self.fold.freeze();
        let value = read(&self.fold.state.run);
        self.rewind();
        value
    }
    fn rewind(&mut self) {
        self.fold.state.rewind(self.mark);
    }
}
impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    fn execute<E: std::borrow::Borrow<Event>>(
        &mut self,
        events: impl Iterator<Item = E>,
        at: Day,
        plans: bool,
        retain_undo: bool,
        observations: &mut impl Observations,
    ) {
        let mut events = events.peekable();
        for index in 0..observations.checkpoints().len() {
            let day = observations.checkpoints()[index];
            while let Some(due) = observations.next_day().filter(|due| *due <= day) {
                self.advance_open(
                    std::iter::from_fn(|| events.next_if(|e| e.borrow().day <= due)),
                    due,
                    plans,
                    retain_undo,
                    None,
                );
                match observations.materialize(&self.state.run) {
                    Ok(Some(event)) => {
                        self.advance_open(std::iter::once(&event), due, plans, retain_undo, None);
                    }
                    Ok(None) => {}
                    Err(code) => self.state.run.diagnostics.push(Diagnostic::error(
                        code,
                        Location::default(),
                        "planned movement cannot be materialized",
                    )),
                }
            }
            self.advance(
                std::iter::from_fn(|| events.next_if(|e| e.borrow().day <= day)),
                day,
                plans,
                retain_undo,
            );
            observations.observe(&self.state.run, day);
        }
        self.advance(events, at, plans, retain_undo);
    }
    /// Nested marks let a failed compound roll back within a speculative path,
    /// and let the entire path rewind without discarding the historical prefix.
    fn advance<E: std::borrow::Borrow<Event>>(
        &mut self,
        events: impl Iterator<Item = E>,
        at: Day,
        plans: bool,
        retain_undo: bool,
    ) {
        self.advance_until(events, at, plans, retain_undo, None);
    }
    fn advance_until<E: std::borrow::Borrow<Event>>(
        &mut self,
        events: impl Iterator<Item = E>,
        at: Day,
        plans: bool,
        retain_undo: bool,
        before: Option<Anchor>,
    ) {
        if self.advance_open(events, at, plans, retain_undo, before) {
            self.close_through(at, true);
            self.sample_watches_through(at);
        }
    }
    fn advance_open<E: std::borrow::Borrow<Event>>(
        &mut self,
        events: impl Iterator<Item = E>,
        at: Day,
        plans: bool,
        retain_undo: bool,
        before: Option<Anchor>,
    ) -> bool {
        let mut events = events.peekable();
        while let Some(mut source) = events.next() {
            if self.control.cancelled() {
                return false;
            }
            let mut event: &Event = source.borrow();
            if event.day > at {
                break;
            }
            if !plans && event.mode == Mode::Planned {
                continue;
            }
            self.close_through(event.day, false);
            self.sample_watches_through(event.day);
            if self.control.cancelled() {
                return false;
            }
            if before == Some(event.anchor) {
                return false;
            }

            let key = (event.day, event.cause.unwrap_or(event.anchor));
            let mark = self.checkpoint();
            let mut failure = None;
            loop {
                if failure.is_none()
                    && (plans || event.mode != Mode::Planned)
                    && let Err(fault) = self.event(event)
                {
                    failure = Some((event.location, fault));
                }
                self.sample_watches(event.day);
                if events.peek().is_none_or(|next| {
                    let next: &Event = next.borrow();
                    (next.day, next.cause.unwrap_or(next.anchor)) != key
                }) {
                    break;
                }
                source = events.next().unwrap();
                event = source.borrow();
            }
            if let Some((location, fault)) = failure {
                self.rollback(mark);
                self.state.run.diagnostics.push(Diagnostic::error(
                    fault.code,
                    location,
                    fault.message,
                ));
            }
            if !retain_undo {
                self.state.memory.undo.clear();
                if let Some(purpose) = &self.state.memory.purpose {
                    purpose.commit();
                }
            }
        }
        self.close_through(at, false);
        true
    }
}
impl<'book, C: axiom_syntax::Control + Copy> Fold<'book, C> {
    fn checkpoint(&self) -> Checkpoint {
        self.state.checkpoint()
    }
    fn rollback(&mut self, mark: Checkpoint) {
        self.state.rollback(mark)
    }
    fn rate(&mut self, key: (Sym, Sym), day: Day, value: Money, anchor: Anchor) {
        let rates = self.state.run.rates.entry(key).or_default();
        if rates.iter().any(|r| r.0 == day) {
            return;
        }
        let at = rates.partition_point(|r| r.0 < day);
        self.state.memory.undo.push(Undo::Rate(key, at));
        rates.insert(at, (day, value, anchor));
        if let Some(purpose) = &self.state.memory.purpose {
            purpose.invalidate(day);
        }
    }
    fn property(&self, name: Sym, key: &str, day: Day) -> Option<&str> {
        self.book.property_at(name, key, day)?.text(self.book)
    }
    fn arrival_tie(&self, event: &Event, carried: Sym) -> Sym {
        if event.tie == Sym(0) {
            return carried;
        }
        let owner = self.book.owner(event.to);
        if event.tie == owner || Some(event.tie) == self.book.governance.member(owner, event.day) {
            Sym(0)
        } else {
            event.tie
        }
    }
    fn position(&mut self, account: Sym, unit: Sym) -> usize {
        self.place_position(Place::Account(account), unit)
    }
    fn place_position(&mut self, place: Place, unit: Sym) -> usize {
        let key = PositionKey { place, unit };
        if let Some(&i) = self.state.run.index.get(&key) {
            return i;
        }
        let i = self.state.run.positions.len();
        self.state.run.positions.push(Position {
            key,
            balance: Money::ZERO,
            contents: Contents::Cash(None),
        });
        self.state.run.index.insert(key, i);
        i
    }
    fn attach_claim(
        &mut self,
        source: ClaimSource,
        seed: ParcelSeed,
        origin: HistoryOrigin,
    ) -> Result<ClaimId, Fault> {
        let id = ClaimId(self.state.run.claims.len());
        let day = source.made;
        let parcel = self.state.run.parcels.push_claim(
            &mut self.state.run.positions,
            seed,
            id,
            &mut self.state.memory.undo,
        )?;
        self.state.run.claims.push(Claim { source, parcel });
        self.state.record_claim(id.0, day, origin);
        Ok(id)
    }
    fn land(
        &mut self,
        seed: ParcelSeed,
        event: &Event,
        origin: HistoryOrigin,
    ) -> Result<(), Fault> {
        let place = self.state.run.positions[seed.position as usize].key.place;
        let tracked = if place.is_debt(self.book) {
            seed.quantity < Money::ZERO
        } else {
            seed.quantity > Money::ZERO
        };
        if place.is_claim(self.book) && tracked {
            let source = ClaimSource::event(
                event,
                place.owner(self.book),
                Quantity::new(
                    seed.quantity.abs(),
                    self.state.run.positions[seed.position as usize].key.unit,
                ),
            );

            self.attach_claim(source, seed, origin)?;
            Ok(())
        } else {
            self.state.run.parcels.push(
                &mut self.state.run.positions,
                seed,
                &mut self.state.memory.undo,
            )
        }
    }
    fn add_claim(&mut self, source: ClaimSource, origin: HistoryOrigin) -> Result<ClaimId, Fault> {
        let day = source.made;
        let provenance = source.provenance;
        let incoming = source.initial_receivable(self.book);
        let p = self.place_position(source.initial_place(self.book), source.amount.unit);
        let quantity = if incoming {
            source.amount.value
        } else {
            -source.amount.value
        };
        let basis = self.state.run.convert(source.amount, self.book.base, day);
        let id = self.attach_claim(
            source,
            ParcelSeed {
                position: u32::try_from(p).map_err(|_| Fault::overflow())?,
                quantity,
                basis: if incoming {
                    basis.unwrap_or(Money::ZERO)
                } else {
                    Money::ZERO
                },
                acquired: day,
                held_since: day,
                status: ParcelStatus::from_known(!incoming || basis.is_some()),
                carriage: Carriage::Part,
                origin: match origin {
                    HistoryOrigin::Source(anchor) => anchor,
                    HistoryOrigin::Posting(post) => self.state.run.postings[post].anchor,
                },
                provenance,
                tie: Sym(0),
            },
            origin,
        )?;
        self.state.save_position(p);
        self.state.run.positions[p].balance = self.state.run.positions[p]
            .balance
            .checked_add(quantity)
            .ok_or_else(Fault::overflow)?;
        self.state.record(p, day, origin);
        Ok(id)
    }
    fn event(&mut self, e: &Event) -> Result<(), Fault> {
        // Suppression is a committed transition, never a prediction from a code.
        if self.state.run.payments.iter().any(|payment| {
            payment.event.anchor == e.anchor
                && payment.event.mode == Mode::Posted
                && payment.voided()
        }) {
            return Ok(());
        }
        let sourced = self.source_event(e)?;
        let e = sourced.as_ref();
        let computed = self.computed_event(e)?;
        let e = computed.as_ref();
        match e.action {
            Action::Opening => {
                match self
                    .book
                    .promises
                    .index_of(e.to)
                    .filter(|&index| self.book.promises[index].loan.is_some())
                {
                    Some(index) => self.begin_loan(index, loans::LoanStart::Written(e)),
                    None => self.opening(e, HistoryOrigin::Source(e.anchor)),
                }
            }
            Action::Compound(id) | Action::ClaimItems(id) => self.compound(e, id),
            Action::Transfer | Action::Exchange => {
                if e.mode == Mode::Pending {
                    self.state.run.payments.push(
                        Payment::new(e.clone(), |unit| self.book.precision(unit))
                            .map_err(|error| Fault::new(error.code(), error.to_string()))?,
                    );
                    Ok(())
                } else {
                    self.post_controlled(e, Money::ZERO)
                }
            }
            Action::Price => {
                let q = e
                    .quantity
                    .ok_or_else(|| Fault::new(Code::InvalidAmount, "price needs an amount"))?;
                if q.value <= Money::ZERO {
                    return Err(Fault::new(Code::InvalidAmount, "a price must be positive"));
                }
                self.rate((e.from, q.unit), e.day, q.value, e.anchor);
                Ok(())
            }
            Action::Assert => self.assert(e),
            Action::Claim => self.claim(e, HistoryOrigin::Source(e.anchor)),
            Action::Measure(action) => {
                let q = e
                    .quantity
                    .ok_or_else(|| Fault::new(Code::InvalidAmount, "measure needs a quantity"))?;
                self.state.run.postings.push(Posting {
                    day: e.day,
                    provenance: e.source.reference(),
                    from: Place::Account(e.from),
                    to: Place::Account(e.to),
                    primary: q,
                    detail: None,
                    attribution: e.attribution,
                    anchor: e.anchor,
                    cause: PostingCause::Measured(action),
                    location: e.location,
                    gain: Money::ZERO,
                    basis: Money::ZERO,
                    covers: e.covers,
                });
                Ok(())
            }
            Action::Settle | Action::Void | Action::Returned => self.lifecycle(e),
            Action::Keep | Action::Installment(_) => self.keep(e),
            Action::Split(index) => self.split(e, index),
            Action::Waive if self.book.text(e.from).starts_with('^') => self.write_off(e),
            Action::Change | Action::End | Action::Waive => Ok(()),
        }
    }
    fn computed_event<'e>(&self, event: &'e Event) -> Result<std::borrow::Cow<'e, Event>, Fault> {
        // Derived movements already carry their resolved operands. Reusing a
        // source anchor for provenance must not re-run its authored expression.
        if event.cause.is_some() {
            return Ok(std::borrow::Cow::Borrowed(event));
        }
        let mut bound = std::borrow::Cow::Borrowed(event);
        for operand in self.book.computed_amounts(event.anchor) {
            let quantity = self.expression_quantity(operand.expression, bound.as_ref())?;
            let event = bound.to_mut();
            match operand.slot {
                QuantitySlot::Main => event.quantity = Some(quantity),
                QuantitySlot::Received => event.received = Some(quantity),
            }
        }
        Ok(bound)
    }
    fn inventory(
        &self,
        account: Sym,
        unit: Sym,
    ) -> Result<crate::flow::Inventory, crate::flow::Error> {
        let account = self
            .book
            .custody(account)
            .map_err(crate::flow::Error::Inventory)?;
        let Some(&index) = self.state.run.index.get(&PositionKey {
            place: Place::Account(account),
            unit,
        }) else {
            return Ok(crate::flow::Inventory {
                account,
                balance: Money::ZERO,
                available: Money::ZERO,
            });
        };
        let position = &self.state.run.positions[index];
        let plain = self.state.run.plain_cash(index);
        Ok(crate::flow::Inventory {
            account,
            balance: position.balance,
            available: position
                .balance
                .checked_sub(plain.min(Money::ZERO))
                .ok_or(crate::flow::Error::Overflow)?
                .max(Money::ZERO),
        })
    }
    fn bind_flow(
        &self,
        header: &Event,
        flow: &crate::flow::Flow,
        reading: Option<OccurrenceReading<'_>>,
    ) -> Result<SmallVec<[crate::flow::Bound<'book>; 8]>, crate::flow::Error> {
        let book = self.book;
        flow.bind_operands(
            header,
            book,
            |account, unit| self.inventory(account, unit),
            |account| {
                let account = book.custody(account).ok()?;
                let mut unit = None;
                for holding in self.state.run.holdings(book) {
                    if holding.account == account
                        && self
                            .inventory(account, holding.quantity.unit)
                            .is_ok_and(|inventory| inventory.available > Money::ZERO)
                    {
                        if unit.is_some_and(|unit| unit != holding.quantity.unit) {
                            return None;
                        }
                        unit = Some(holding.quantity.unit);
                    }
                }
                unit
            },
            |expression, part| {
                let part_index = part.map(|(index, _)| index);
                let draft = part.map(|(index, part)| {
                    crate::flow::Bound {
                        site: book.part_source(index),
                        part: Some(part),
                        quantity: header
                            .quantity
                            .unwrap_or(Quantity::new(Money::ZERO, book.base)),
                        received: None,
                        from: part.from,
                        to: part.to,
                    }
                    .event(header)
                });
                let event = draft.as_ref().unwrap_or(header);
                if let Some(reading) = reading {
                    self.occurrence_quantity(expression, event, reading.at_part(part_index))
                } else {
                    self.expression_quantity(expression, event)
                        .map_err(|fault| crate::flow::Error::Expression {
                            code: fault.code,
                            message: fault.message,
                        })
                }
            },
            crate::flow::Operands {
                control: self.control,
                literal: |quantity, index| {
                    reading.map_or(Ok(quantity), |r| r.at_part(index).scale(quantity, book))
                },
                hole: |id, _| {
                    crate::inference::solution(
                        self.state.memory.solutions.as_deref().unwrap_or(&[]),
                        crate::inference::Operand::Part(id),
                    )
                },
            },
        )
        .map(|binding| binding.motions)
    }
    fn compound(&mut self, header: &Event, id: u32) -> Result<(), Fault> {
        self.compound_reading(header, id, None)
    }
    fn compound_reading(
        &mut self,
        header: &Event,
        id: u32,
        reading: Option<OccurrenceReading<'_>>,
    ) -> Result<(), Fault> {
        let sourced = self.source_event(header)?;
        let header = sourced.as_ref();
        let book = self.book;
        let flow = &book.flows[id as usize];
        // The compiler already located an invalid component.
        if !flow.valid {
            return Ok(());
        }
        let mut bound = SmallVec::new();
        if matches!(header.action, Action::ClaimItems(_))
            && header.quantity.is_none()
            && book.parts[flow.parts.clone()].iter().all(|part| {
                part.role == crate::flow::Role::Carve
                    && matches!(part.amount, crate::flow::Amount::Exact(_))
            })
        {
            for at in flow.parts.clone() {
                let single = crate::flow::Flow {
                    parts: at..at + 1,
                    ..flow.clone()
                };
                bound.extend(self.bind_flow(header, &single, reading)?);
            }
        } else {
            bound = match self.bind_flow(header, flow, reading) {
                Ok(b) => b,
                Err(crate::flow::Error::Omitted(_)) => return Ok(()),
                Err(e) => return Err(e.into()),
            };
        }
        // A contract instantiates its header, then its explicit legs and items.
        if reading.is_some()
            && let Some(header) = bound.iter().position(|b| b.part.is_none())
        {
            bound[..=header].rotate_right(1);
        }
        // Cash conservation and economic costs are separate: a cost leg still
        // posts once, while its value also qualifies the paired exchange.
        let exchange = bound.iter().position(|value| {
            value.received.is_some()
                || value.part.is_none() && (header.received.is_some() || header.price.is_some())
        });
        let mut exchange_cost = Money::ZERO;
        if exchange.is_some() {
            for (index, value) in bound.iter().enumerate() {
                let Some(part) = value.part else { continue };
                let attributed = match part.role {
                    crate::flow::Role::Leg { incoming } => !incoming,
                    crate::flow::Role::Deduct => {
                        header.received.is_some() || header.price.is_some()
                    }
                    _ => false,
                };
                if Some(index) != exchange
                    && attributed
                    && book.is_a(part.attribution.purpose, "spending")
                {
                    exchange_cost = exchange_cost
                        .checked_add(self.value(value.quantity, header.day)?)
                        .ok_or_else(Fault::overflow)?;
                }
            }
        }
        let previous = self.state.memory.payment_match;
        let mut legs = SmallVec::<[PaymentLeg; 8]>::new();
        let mut recipients = SmallVec::<[RecipientSupport; 4]>::new();
        if !matches!(header.action, Action::ClaimItems(_))
            && bound.iter().any(|value| !book.owned(value.from))
        {
            for value in &bound {
                let event = value.event(header);
                legs.push(self.payment_leg(&event, false)?);
            }
            self.source_recipient_support(header, &mut recipients)?;
        }
        let mut payments = self.payment_groups(&legs, &mut recipients)?;
        let result = (|| {
            for (index, value) in bound.iter().copied().enumerate() {
                let mut event = value.event(header);
                if matches!(header.action, Action::ClaimItems(_)) {
                    event.action = Action::Claim;
                    self.claim(&event, HistoryOrigin::Source(event.anchor))?;
                    continue;
                }
                let (physical, _) = self.motion(&event)?;
                self.state.memory.payment_match = if let Some(leg) = legs.get(index) {
                    let matching = self.match_payment(header.anchor, leg, &payments)?;
                    self.reduce_payment(&mut payments, leg)?;
                    matching
                } else {
                    None
                };
                let outside = !book.owned(physical.from) && !book.owned(physical.to);
                if outside {
                    // A party-to-party leg passes through this transaction's owner.
                    // Cash at its holding changes only by the net leg.
                    let owner = if header.attribution.owner != Sym(0) {
                        header.attribution.owner
                    } else {
                        book.owner(header.from)
                    };
                    let mut arrival = event.clone();
                    arrival.to = owner;
                    arrival.attribution.purpose = header.attribution.purpose;
                    self.post_controlled(&arrival, Money::ZERO)?;
                    event.from = owner;
                }
                if Some(index) == exchange && event.mode != Mode::Pending {
                    self.post_controlled(&event, exchange_cost)?;
                } else if Some(index) == exchange && !exchange_cost.is_zero() {
                    return Err(Fault::new(
                        Code::Unsupported,
                        "pending compound exchange cost attribution needs lifecycle semantics",
                    ));
                } else {
                    self.event(&event)?;
                }
            }
            Ok(())
        })();
        self.state.memory.payment_match = previous;
        result
    }
    fn opening(&mut self, e: &Event, origin: HistoryOrigin) -> Result<(), Fault> {
        let quantity = e
            .quantity
            .ok_or_else(|| Fault::new(Code::InvalidAmount, "opening needs a quantity"))?;
        let debt = self.book.is_debt(e.to);
        let basis = if let Some(basis) = e.basis {
            if basis.unit != self.book.base || basis.value < Money::ZERO {
                return Err(Fault::new(
                    Code::UnitMismatch,
                    "opening basis must be nonnegative and in the reporting currency",
                ));
            }
            Some(basis.value)
        } else if debt {
            Some(Money::ZERO)
        } else {
            self.observed_value(quantity, e)
        };
        self.opening_with_basis(e, origin, basis)
    }
    fn opening_with_basis(
        &mut self,
        e: &Event,
        origin: HistoryOrigin,
        basis: Option<Money>,
    ) -> Result<(), Fault> {
        let quantity = e
            .quantity
            .ok_or_else(|| Fault::new(Code::InvalidAmount, "opening needs a quantity"))?;
        if self.book.is_claim(e.to) && quantity.value < Money::ZERO {
            return Err(Fault::new(
                Code::InvalidAmount,
                "claim openings need a nonnegative amount",
            ));
        }
        if !self.book.owned(e.to) {
            return Err(Fault::new(
                Code::Unsupported,
                "opening holdings need an account, asset or owner",
            ));
        }
        if quantity.rounded(self.book.precision(quantity.unit)) != quantity {
            return Err(Fault::new(
                Code::InvalidAmount,
                "opening exceeds the commodity precision",
            ));
        }
        let acquired = e.acquired.unwrap_or(e.day);
        if acquired > e.day {
            return Err(Fault::new(
                Code::InvalidDate,
                "opening acquisition date is after the opening",
            ));
        }
        let debt = self.book.is_debt(e.to);
        let value = if debt {
            -quantity.value
        } else {
            quantity.value
        };
        let basis_known = basis.is_some();
        let basis = basis.unwrap_or(Money::ZERO);
        let position = self.position(e.to, quantity.unit);
        let before = self.state.run.positions[position].balance;
        if value < Money::ZERO && !debt {
            let plan = if before > Money::ZERO {
                self.relief(position, (-value).min(before), e, Sym(0))?
            } else {
                ReliefPlan::default()
            };
            self.consume(position, &plan)?;
            let shortfall = (-value)
                .checked_sub(plan.quantity)
                .ok_or_else(Fault::overflow)?;
            if quantity.unit == self.book.base && shortfall > Money::ZERO {
                self.borrow_plain(position, shortfall)?;
            }
        }
        self.state.save_position(position);
        self.state.run.positions[position].balance = self.state.run.positions[position]
            .balance
            .checked_add(value)
            .ok_or_else(Fault::overflow)?;
        let delivered = if self.state.run.plain_cash(position) < Money::ZERO {
            value.max(Money::ZERO)
        } else {
            value
                .max(Money::ZERO)
                .min(self.state.run.positions[position].balance.max(Money::ZERO))
        };
        if delivered > Money::ZERO && !debt {
            let basis = if delivered == value {
                basis
            } else {
                basis
                    .checked_mul(delivered)
                    .and_then(|v| v.checked_div(value))
                    .ok_or_else(Fault::overflow)?
            };
            let plain = basis_known
                && quantity.unit == self.book.base
                && basis == delivered
                && e.tie == Sym(0)
                && !self.book.is_claim(e.to);
            let seed = ParcelSeed {
                position: position as u32,
                quantity: delivered,
                basis,
                acquired: if plain { Day::EPOCH } else { acquired },
                held_since: if plain { Day::EPOCH } else { acquired },
                status: ParcelStatus::from_known(basis_known),
                carriage: if plain {
                    Carriage::Plain
                } else {
                    Carriage::Part
                },
                origin: if plain { Anchor::default() } else { e.anchor },
                provenance: if plain {
                    SourceRef::Plain
                } else {
                    e.source.reference()
                },
                tie: e.tie,
            };
            self.land(seed, e, origin)?;
        }
        if debt && !self.book.is_claim(e.to) && value < Money::ZERO {
            self.borrow_plain(position, -value)?;
        }
        if debt && self.book.is_claim(e.to) && value < Money::ZERO {
            self.land(
                ParcelSeed {
                    position: u32::try_from(position).map_err(|_| Fault::overflow())?,
                    quantity: value,
                    basis: Money::ZERO,
                    acquired,
                    held_since: acquired,
                    status: ParcelStatus::Known,
                    carriage: Carriage::Part,
                    origin: e.anchor,
                    provenance: e.source.reference(),
                    tie: e.tie,
                },
                e,
                origin,
            )?;
        }
        self.state.record(position, e.day, origin);
        if self.book.is_asset(e.to) {
            if quantity.unit != e.to || quantity.value != Money::ONE {
                return Err(Fault::new(
                    Code::InvalidAmount,
                    "an asset opening holds one unit in its own commodity",
                ));
            }
            self.add_asset_part(
                e.to,
                e,
                basis_known.then_some(basis),
                acquired,
                PartKind::Acquisition,
            )?;
        }
        Ok(())
    }
    fn relief(
        &mut self,
        p: usize,
        amount: Money,
        e: &Event,
        spender: Sym,
    ) -> Result<ReliefPlan, Fault> {
        let place = self.state.run.positions[p].key.place;
        let selector = self.book.text(e.selector);
        let override_policy = match selector {
            "fifo" => Some(Relief::Fifo),
            "lifo" => Some(Relief::Lifo),
            "hifo" => Some(Relief::Hifo),
            "prorata" => Some(Relief::ProRata),
            "exact" => Some(Relief::Exact),
            _ => None,
        };
        let constrained = !selector.is_empty() && override_policy.is_none();
        let debt = place.is_debt(self.book);
        let signed = |value: Money| if debt { -value } else { value };
        if let Contents::Cash(cash) = self.state.run.positions[p].contents {
            let selector = self.book.text(e.selector);
            let selected = !constrained
                || selector == "1970"
                || selector.parse::<Day>().ok() == Some(Day::EPOCH);
            let quantity = if selected {
                amount.min(
                    cash.map_or(Money::ZERO, |cash| signed(cash.quantity))
                        .max(Money::ZERO),
                )
            } else {
                Money::ZERO
            };
            return Ok(ReliefPlan {
                cash: quantity,
                quantity,
                basis: if quantity == cash.map_or(Money::ZERO, |cash| signed(cash.quantity)) {
                    cash.map_or(Money::ZERO, |cash| signed(cash.basis()))
                        .round_dp(self.book.precision(self.book.base))
                } else if cash.is_some_and(|cash| matches!(cash.basis, PlainBasis::Face(_))) {
                    quantity.normalize()
                } else {
                    Money::ZERO
                },
                ..ReliefPlan::default()
            });
        }
        self.state.memory.candidates.clear();
        let internal = self.book.owned(e.to) && self.book.owner(e.from) == self.book.owner(e.to);
        let mut permissions = SmallVec::<[(Sym, bool); 4]>::new();
        let selector = self.book.text(e.selector);
        let selected_day = selector.parse::<Day>().ok();
        let selected_year = if selector.len() == 4 {
            selector.parse::<i32>().ok()
        } else {
            None
        };
        let mut i = self.state.run.positions[p].head();
        while i != NONE {
            let at = i as usize;
            let selected = !constrained
                || selected_year == Some(self.state.run.parcels.acquired[at].year())
                || selected_day == Some(self.state.run.parcels.acquired[at])
                || self
                    .state
                    .run
                    .parcel_codes(self.book, at)
                    .iter()
                    .any(|code| self.book.text(*code) == selector);
            if selected
                && signed(self.state.run.parcels.quantity[at]) > Money::ZERO
                && (spender == Sym(0)
                    || self.state.run.parcels.tie[at] == Sym(0)
                    || self.state.run.parcels.tie[at] == spender)
            {
                self.state.memory.candidates.push(i);
                let tie = self.state.run.parcels.tie[at];
                if tie != Sym(0) && !permissions.iter().any(|&(known, _)| known == tie) {
                    permissions.push((tie, false));
                }
            }
            i = self.state.run.parcels.next[at];
        }
        if place.is_claim(self.book) && !constrained {
            let codes = self.state.run.source_codes(self.book, e.source.reference());
            let named = |&index: &u32| {
                self.state
                    .run
                    .parcel_codes(self.book, index as usize)
                    .iter()
                    .any(|code| codes.contains(code))
            };
            if self.state.memory.candidates.iter().any(named) {
                self.state.memory.candidates.retain(named);
            }
        }
        if !internal && spender == Sym(0) {
            for (subject, allowed) in &mut permissions {
                *allowed = self.permits_spend(*subject, e)?;
            }
        }
        let lots = &self.state.run.parcels;
        let policy = override_policy.unwrap_or_else(|| {
            if place.is_claim(self.book) && self.book.property(place.label(), "select").is_none() {
                Relief::Exact
            } else {
                self.book.relief(place.label())
            }
        });
        if policy == Relief::Hifo
            && self
                .state
                .memory
                .candidates
                .iter()
                .any(|&index| !lots.metadata[index as usize].status.basis_known())
        {
            return Err(Fault::new(
                Code::Inference,
                "highest-cost selection needs known parcel basis",
            ));
        }
        let colour = |index: usize| {
            let tie = lots.tie[index];
            if tie == spender && spender != Sym(0) {
                0_u8
            } else if permissions.contains(&(tie, true)) {
                1
            } else if tie == Sym(0) {
                2
            } else {
                3
            }
        };
        let mut claims = std::collections::HashMap::<(SourceRef, u8), Money>::new();
        if policy == Relief::Exact && self.state.memory.candidates.len() > 1 {
            for &index in &self.state.memory.candidates {
                let index = index as usize;
                let quantity = claims
                    .entry((self.state.run.parcel_group(self.book, index), colour(index)))
                    .or_default();
                *quantity = quantity
                    .checked_add(signed(lots.quantity[index]))
                    .ok_or_else(Fault::overflow)?;
            }
        }
        let exact = self
            .state
            .memory
            .payment_match
            .filter(|payment| {
                e.cause == Some(payment.header)
                    && e.from == payment.party
                    && self.state.run.positions[p].key.unit == payment.unit
            })
            .map_or(Some(amount), |payment| payment.remaining);
        self.state.memory.candidates.sort_unstable_by(|&a, &b| {
            let (a, b) = (a as usize, b as usize);
            let whole = |index: usize| {
                claims
                    .get(&(self.state.run.parcel_group(self.book, index), colour(index)))
                    .copied()
                    .unwrap_or(signed(lots.quantity[index]))
            };
            let exact = |index: usize| {
                policy == Relief::Exact
                    && self.state.run.positions[p].plain() != index as u32
                    && Some(whole(index)) == exact
            };
            let order = match policy {
                Relief::Fifo | Relief::Exact | Relief::ProRata => {
                    lots.acquired[a].cmp(&lots.acquired[b])
                }
                Relief::Lifo => lots.acquired[b].cmp(&lots.acquired[a]),
                Relief::Hifo => cost_order(
                    signed(lots.basis[b]),
                    signed(lots.quantity[b]),
                    signed(lots.basis[a]),
                    signed(lots.quantity[a]),
                ),
            };
            colour(a)
                .cmp(&colour(b))
                .then_with(|| exact(b).cmp(&exact(a)))
                .then(order)
                .then_with(|| lots.origin[a].cmp(&lots.origin[b]))
        });
        let total = self
            .state
            .memory
            .candidates
            .iter()
            .try_fold(Money::ZERO, |sum, &i| {
                sum.checked_add(signed(lots.quantity[i as usize]))
            })
            .ok_or_else(Fault::overflow)?;
        let amount = amount.min(total);
        if amount.is_zero() {
            return Ok(ReliefPlan::default());
        }
        let precision = self.book.precision(self.state.run.positions[p].key.unit);
        let mut left = amount;
        let mut takes = SmallVec::new();
        let mut relieved_basis = Money::ZERO;
        for group in self
            .state
            .memory
            .candidates
            .chunk_by(|a, b| colour(*a as usize) == colour(*b as usize))
        {
            if left.is_zero() {
                break;
            }
            let total = group
                .iter()
                .try_fold(Money::ZERO, |sum, &index| {
                    sum.checked_add(signed(lots.quantity[index as usize]))
                })
                .ok_or_else(Fault::overflow)?;
            let mut shares = Shares::new(left.min(total), total, precision)?;
            for &index in group {
                if left.is_zero() {
                    break;
                }
                let i = index as usize;
                let quantity = if policy == Relief::ProRata {
                    shares.take(signed(lots.quantity[i]))?
                } else {
                    left.min(signed(lots.quantity[i]))
                };
                if quantity.is_zero() {
                    continue;
                }
                let basis = if !lots.metadata[i].status.basis_known() {
                    Money::ZERO
                } else {
                    Shares::new(
                        signed(lots.basis[i]),
                        signed(lots.quantity[i]),
                        self.book.precision(self.book.base),
                    )?
                    .take(quantity)?
                };
                relieved_basis = relieved_basis
                    .checked_add(basis)
                    .ok_or_else(Fault::overflow)?;
                takes.push(Take {
                    index: i,
                    quantity,
                    basis,
                    acquired: lots.acquired[i],
                    held_since: lots.held_since[i],
                    status: lots.metadata[i].status,
                    carriage: lots.metadata[i].carriage,
                    origin: lots.origin[i],
                    provenance: lots.provenance[i],
                    tie: lots.tie[i],
                    plain: self.state.run.positions[p].plain() == i as u32,
                });
                left = left.checked_sub(quantity).ok_or_else(Fault::overflow)?;
            }
        }
        if !left.is_zero() {
            return Err(Fault::new(
                Code::Insufficient,
                "selected parcels do not cover the amount",
            ));
        }
        Ok(ReliefPlan {
            cash: Money::ZERO,
            takes,
            quantity: amount,
            basis: relieved_basis,
        })
    }
    /// Shortfall is signed plain value at the actual custody position. It is
    /// repaid by plain arrivals without changing restricted parcel ownership.
    fn borrow_plain(&mut self, position: usize, amount: Money) -> Result<(), Fault> {
        let key = self.state.run.positions[position].key;
        let basis = if key.unit == self.book.base
            && !key.place.is_claim(self.book)
            && !key.place.is_debt(self.book)
        {
            -amount
        } else {
            Money::ZERO
        };
        self.state.run.parcels.push(
            &mut self.state.run.positions,
            ParcelSeed {
                position: position as u32,
                quantity: -amount,
                basis,
                acquired: Day::EPOCH,
                held_since: Day::EPOCH,
                status: ParcelStatus::Known,
                carriage: Carriage::Plain,
                origin: Anchor::default(),
                provenance: SourceRef::Plain,
                tie: Sym(0),
            },
            &mut self.state.memory.undo,
        )
    }
    fn consume(&mut self, position: usize, plan: &ReliefPlan) -> Result<(), Fault> {
        let sign = if self.state.run.positions[position]
            .key
            .place
            .is_debt(self.book)
        {
            -Money::ONE
        } else {
            Money::ONE
        };
        if !plan.cash.is_zero() {
            let Contents::Cash(Some(cash)) = self.state.run.positions[position].contents else {
                unreachable!("scalar relief requires cash")
            };
            let quantity = cash
                .quantity
                .checked_sub(plan.cash * sign)
                .ok_or_else(Fault::overflow)?;
            let basis = cash
                .basis()
                .checked_sub(plan.basis * sign)
                .ok_or_else(Fault::overflow)?;
            self.state.save_position(position);
            self.state.run.positions[position].contents =
                Contents::Cash((!quantity.is_zero()).then_some(Cash::new(quantity, basis)));
        }
        for take in &plan.takes {
            self.state.memory.undo.push(Undo::Parcel(
                take.index,
                self.state.run.parcels.state(take.index),
            ));
            self.state.run.parcels.quantity[take.index] = self.state.run.parcels.quantity
                [take.index]
                .checked_sub(take.quantity * sign)
                .ok_or_else(Fault::overflow)?;
            self.state.run.parcels.basis[take.index] = self.state.run.parcels.basis[take.index]
                .checked_sub(take.basis * sign)
                .ok_or_else(Fault::overflow)?;
            if self.state.run.parcels.quantity[take.index].is_zero() {
                self.state.run.parcels.remove(
                    &mut self.state.run.positions,
                    take.index,
                    &mut self.state.memory.undo,
                );
            }
        }
        Ok(())
    }
    fn consume_motion(
        &mut self,
        position: usize,
        plan: &ReliefPlan,
        day: Day,
        posting: usize,
    ) -> Result<(), Fault> {
        self.consume(position, plan)?;
        for take in &plan.takes {
            if let Some(claim) = self.state.run.parcels.claim(take.index) {
                self.state
                    .record_claim(claim.0, day, HistoryOrigin::Posting(posting));
                self.state.run.settlements.push(Settlement {
                    claim,
                    posting: PostId(posting),
                    amount: take.quantity,
                    basis: take.status.basis_known().then_some(take.basis),
                });
            }
        }
        Ok(())
    }
    fn motion<'a>(&self, event: &'a Event) -> Result<(std::borrow::Cow<'a, Event>, Sym), Fault> {
        if !self.state.memory.has_custody {
            return Ok((std::borrow::Cow::Borrowed(event), Sym(0)));
        }
        self.book
            .motion(event)
            .map_err(|code| Fault::new(code, "an entity's via must name one physical account"))
    }
    fn post_controlled(&mut self, e: &Event, cost: Money) -> Result<(), Fault> {
        if e.mode != Mode::Posted || !self.state.memory.controls.tracks(e) {
            return self.post(e, cost);
        }
        let sourced = self.source_event(e)?;
        let source = oriented(sourced.as_ref())?;
        let id = PaymentId::new(self.state.run.payments.len())?;
        let (physical, _) = self.motion(&source)?;
        self.state.run.payments.push(
            Payment::new(physical.into_owned(), |unit| self.book.precision(unit))
                .map_err(|error| Fault::new(error.code(), error.to_string()))?,
        );
        let before = self.state.run.postings.len();
        let previous = self
            .state
            .memory
            .payment
            .replace((id, source.source.reference()));
        let result = self.post(&source, cost);
        self.state.memory.payment = previous;
        result?;
        if self.state.run.postings.len() == before
            && let Some((out, incoming)) = source
                .amounts(|unit| self.book.precision(unit))
                .map_err(|code| Fault::new(code, "invalid controlled source amounts"))?
                .complete()
            && !out.value.is_zero()
            && !incoming.value.is_zero()
        {
            self.state.run.payments.pop();
        }
        Ok(())
    }
    fn post(&mut self, e: &Event, cost: Money) -> Result<(), Fault> {
        let sourced = self.source_event(e)?;
        let e = sourced.as_ref();
        let oriented = oriented(e)?;
        let e = &*oriented;
        let (event, spender) = self.motion(e)?;
        if let Some(movement) = self.post_movement(&event, cost, spender)? {
            self.rules(&event, movement)?;
        }
        Ok(())
    }
    fn post_movement(
        &mut self,
        e: &Event,
        cost: Money,
        spender: Sym,
    ) -> Result<Option<Movement>, Fault> {
        self.sample_watches(e.day);
        let amounts = e
            .amounts(|unit| self.book.precision(unit))
            .map_err(|code| {
                Fault::new(
                    code,
                    "flow operands must conserve value and fit their commodity precision",
                )
            })?;
        if amounts.outgoing.known().is_none() && amounts.incoming.known().is_none() {
            return Ok(None);
        }
        let capital = self.capital_asset(e);
        if let Some((asset, true)) = capital {
            self.pre_disposal(asset, e.day)?;
        }
        let before = inventory::Mark::at(self);
        let posting = self.state.run.postings.len();
        let Some(mut movement) = self.move_inventory(e, amounts, cost, posting, spender)? else {
            return Ok(None);
        };
        if let Some((asset, incoming)) = capital {
            if incoming {
                self.sell_asset(asset, e, &mut movement, posting)?;
            } else {
                self.capitalize_asset(asset, e, posting)?;
            }
        }
        movement.before = Some(before.finish(self));
        Ok(Some(movement))
    }
    fn amount_detail(
        &mut self,
        amounts: Amounts,
        basis: [BasisKnowledge; 2],
        gain_known: bool,
    ) -> Result<(Quantity, Option<DetailId>), Fault> {
        let (primary, counterpart) = match (amounts.outgoing, amounts.incoming) {
            (Amount::Known(out), Amount::Known(received)) => (
                out,
                if out.same_representation(received) {
                    Counterpart::Same
                } else {
                    Counterpart::Known(received)
                },
            ),
            (Amount::Known(primary), Amount::Unknown(unit)) => (
                primary,
                Counterpart::Unknown {
                    end: End::Incoming,
                    unit,
                },
            ),
            (Amount::Unknown(unit), Amount::Known(primary)) => (
                primary,
                Counterpart::Unknown {
                    end: End::Outgoing,
                    unit,
                },
            ),
            (Amount::Unknown(_), Amount::Unknown(_)) => {
                return Err(Fault::new(
                    Code::Inference,
                    "this motion has no known amount",
                ));
            }
        };
        if matches!(counterpart, Counterpart::Same)
            && basis == [BasisKnowledge::Known; 2]
            && gain_known
        {
            return Ok((primary, None));
        }
        let id = DetailId::new(self.state.run.amount_details.len())?;
        self.state.run.amount_details.push(MotionDetail {
            counterpart,
            basis,
            gain_known,
        });
        Ok((primary, Some(id)))
    }
    fn financial_places(&self, event: &Event) -> (Place, Place) {
        if event.reversal
            && let Some(post) = self.returned_post(event)
        {
            let post = &self.state.run.postings[post.0];
            return (post.to, post.from);
        }
        if event.action == Action::Claim
            && !self.book.is_claim(event.from)
            && !self.book.is_claim(event.to)
        {
            Place::for_claim(
                self.book,
                event.from,
                event.to,
                self.book.claim_owner(event.from, event.to),
            )
            .source_ends(event.from, event.to)
        } else {
            (Place::Account(event.from), Place::Account(event.to))
        }
    }
    /// Resolve source and payment identity once when a physical result is emitted.
    fn posting(
        &mut self,
        event: &Event,
        ends: (Place, Place),
        quantities: Amounts,
        basis: [BasisKnowledge; 2],
        gain_known: bool,
    ) -> Result<Posting, Fault> {
        let payment = self
            .state
            .memory
            .payment
            .filter(|(_, source)| *source == event.source.reference())
            .map(|(id, _)| id);
        let cause = if event.reversal
            && let Some(original) = self.state.memory.returning
        {
            let SourceRef::Posting(original) = SourceRef::posting(original.0)? else {
                unreachable!("a compact posting reference")
            };
            PostingCause::Reversed(original)
        } else if event.reversal || self.state.memory.controls.settlement_cause(event).is_some() {
            let id = payment.ok_or_else(|| {
                Fault::new(
                    Code::Assertion,
                    "a payment control needs its source identity",
                )
            })?;
            if event.reversal {
                PostingCause::Returned(id)
            } else {
                PostingCause::Settled(id)
            }
        } else if let Some(id) = payment {
            PostingCause::Controlled(id)
        } else {
            event
                .cause
                .map_or(PostingCause::Source, PostingCause::Derived)
        };
        let (primary, detail) = self.amount_detail(quantities, basis, gain_known)?;
        Ok(Posting {
            primary,
            detail,
            day: event.day,
            provenance: event.source.reference(),
            from: ends.0,
            to: ends.1,
            attribution: event.attribution,
            anchor: event.anchor,
            cause,
            location: event.location,
            gain: Money::ZERO,
            basis: Money::ZERO,
            covers: event.covers,
        })
    }
    fn append_posting(&mut self, row: Posting) {
        if let Some(payment) = row.payment() {
            self.state.run.payments[payment.index()]
                .first_post
                .get_or_insert(PostId(self.state.run.postings.len()));
        }
        self.state.run.postings.push(row);
    }
    /// Pricing is observational: a missing quote is diagnosed and remains
    /// unknown. It cannot erase an accepted native quantity from inventory.
    fn observed_value(&mut self, quantity: Quantity, event: &Event) -> Option<Money> {
        match self.value(quantity, event.day) {
            Ok(value) => Some(value),
            Err(error) => {
                self.state.run.diagnostics.push(Diagnostic::error(
                    error.code,
                    event.location,
                    error.message,
                ));
                None
            }
        }
    }
    fn value(&self, q: Quantity, day: Day) -> Result<Money, Fault> {
        self.state
            .run
            .convert(q, self.book.base, day)
            .map(|v| v.round_dp(self.book.precision(self.book.base)))
            .ok_or_else(|| {
                Fault::new(
                    Code::MissingPrice,
                    format!(
                        "no {} price for {} on {day}",
                        self.book.text(self.book.base),
                        self.book.text(q.unit)
                    ),
                )
            })
    }
    fn relieve_claim(
        &mut self,
        id: ClaimId,
        amount: Money,
        day: Day,
        origin: HistoryOrigin,
    ) -> Result<Money, Fault> {
        let i = self.state.run.claims[id.0].parcel.index();
        let lot = self.state.run.parcels.lot(i);
        let basis = Shares::new(
            lot.basis.abs(),
            lot.quantity.abs(),
            self.book.precision(self.book.base),
        )?
        .take(amount)?;
        let plan = ReliefPlan {
            takes: smallvec::smallvec![Take {
                index: i,
                quantity: amount,
                basis,
                acquired: lot.acquired,
                held_since: lot.held_since,
                status: lot.status,
                carriage: lot.carriage,
                origin: lot.origin,
                provenance: lot.provenance,
                tie: lot.tie,
                plain: false,
            }],
            quantity: amount,
            basis,
            cash: Money::ZERO,
        };
        let p = lot.position as usize;
        self.consume(p, &plan)?;
        let change = if self.state.run.positions[p].key.place.is_debt(self.book) {
            amount
        } else {
            -amount
        };
        self.state.save_position(p);
        self.state.run.positions[p].balance = self.state.run.positions[p]
            .balance
            .checked_add(change)
            .ok_or_else(Fault::overflow)?;
        self.state.record(p, day, origin);
        self.state.record_claim(id.0, day, origin);
        Ok(basis)
    }
    fn write_off(&mut self, event: &Event) -> Result<(), Fault> {
        let mut found = false;
        let start = self.state.run.written_off.len();
        for index in 0..self.state.run.claims.len() {
            let claim = &self.state.run.claims[index];
            if !claim.source.codes.contains(&event.from) {
                continue;
            }
            found = true;
            if claim.remaining(&self.state.run).is_zero() {
                continue;
            }
            let off = WriteOff {
                day: event.day,
                claim: ClaimId(index),
                quantity: Quantity::new(claim.remaining(&self.state.run), claim.source.amount.unit),
                anchor: event.anchor,
                description: event.attribution.description,
                location: event.location,
            };
            self.relieve_claim(
                ClaimId(index),
                off.quantity.value,
                event.day,
                HistoryOrigin::Source(event.anchor),
            )?;
            self.state.run.written_off.push(off);
        }
        if !found {
            return Err(Fault::new(
                Code::UnknownName,
                "no earlier claim has this code",
            ));
        }
        if self.state.run.written_off.len() == start {
            self.state.run.diagnostics.push(
                Diagnostic::error(
                    Code::Assertion,
                    event.location,
                    "nothing remains of this claim to forgive",
                )
                .warning(),
            );
        }
        Ok(())
    }
    fn claim(&mut self, e: &Event, origin: HistoryOrigin) -> Result<(), Fault> {
        let q = e.quantity.ok_or_else(|| {
            Fault::new(
                Code::InvalidAmount,
                "claim needs an amount or invoice items",
            )
        })?;
        if q.value < Money::ZERO || q.rounded(self.book.precision(q.unit)) != q {
            return Err(Fault::new(
                Code::InvalidAmount,
                "claim amount must be nonnegative and fit its commodity precision",
            ));
        }
        if e.mode == Mode::Opening {
            self.add_claim(
                ClaimSource::event(e, self.book.claim_owner(e.from, e.to), q),
                origin,
            )?;
        } else {
            let mut motion = e.clone();
            motion.action = Action::Claim;
            self.post_controlled(&motion, Money::ZERO)?;
        }
        Ok(())
    }
    fn pay_claims(&mut self, e: &Event, q: Quantity, origin: HistoryOrigin) -> Result<(), Fault> {
        if matches!(e.action, Action::Exchange | Action::Claim) {
            return Ok(());
        }
        let compound = self
            .state
            .memory
            .payment_match
            .filter(|payment| e.cause == Some(payment.header));
        if compound.is_some_and(|payment| payment.owner.is_none() || e.from != payment.party) {
            return Ok(());
        }
        let matching = compound.filter(|payment| q.unit == payment.unit);
        let from_owned = self.book.owned(e.from);
        let to_owned = self.book.owned(e.to);
        if from_owned == to_owned {
            return Ok(());
        }
        let party = if from_owned { e.to } else { e.from };
        let owner = matching
            .and_then(|payment| payment.owner)
            .unwrap_or_else(|| self.book.owner(if from_owned { e.from } else { e.to }));
        let place = Place::Claim {
            owner,
            party,
            incoming: !from_owned,
        };
        if let Some(&position) = self.state.run.index.get(&PositionKey {
            place,
            unit: q.unit,
        }) {
            let sign = if place.is_debt(self.book) {
                -Money::ONE
            } else {
                Money::ONE
            };
            let plain = self.state.run.plain_cash(position) * sign;
            let open = (self.state.run.positions[position].balance * sign)
                .checked_sub(plain.min(Money::ZERO))
                .ok_or_else(Fault::overflow)?;
            let plan = self.relief(position, q.value.min(open.max(Money::ZERO)), e, Sym(0))?;
            let posting = match origin {
                HistoryOrigin::Posting(index) => index,
                _ => unreachable!("a settlement has a posting"),
            };
            self.consume_motion(position, &plan, e.day, posting)?;
            self.state.save_position(position);
            self.state.run.positions[position].balance = self.state.run.positions[position]
                .balance
                .checked_sub(plan.quantity * sign)
                .ok_or_else(Fault::overflow)?;
            self.state.record(position, e.day, origin);
        }
        Ok(())
    }
    fn post_payment(
        &mut self,
        id: PaymentId,
        posted: Option<Event>,
        payments: &mut [PaymentRemainder],
    ) -> Result<(), Fault> {
        if let Some(posted) = posted {
            let previous_match = self.state.memory.payment_match;
            let leg = self.payment_leg(&posted, true)?;
            self.state.memory.payment_match =
                self.match_payment(posted.cause.unwrap_or(posted.anchor), &leg, payments)?;
            if posted.from == leg.party {
                self.reduce_payment(payments, &leg)?;
            }
            let previous = self
                .state
                .memory
                .payment
                .replace((id, posted.source.reference()));
            let result = self.post(&posted, Money::ZERO);
            self.state.memory.payment = previous;
            self.state.memory.payment_match = previous_match;
            result?;
            if posted.reversal {
                self.return_derivations(id, &posted)?;
            }
        }
        Ok(())
    }
    fn lifecycle(&mut self, e: &Event) -> Result<(), Fault> {
        let book = self.book;
        let existing = self.state.run.payments.len();
        let mut payments = self.controlled_payment_groups(e)?;
        let mut found = false;
        let mut invalid = None;
        for source in self.state.memory.controls.early(e) {
            if self
                .state
                .run
                .payments
                .iter()
                .any(|payment| payment.event.anchor == source.anchor)
            {
                continue;
            }
            found = true;
            let mut payment = Payment::new(self.motion(source)?.0.into_owned(), |unit| {
                book.precision(unit)
            })
            .map_err(|error| Fault::new(error.code(), error.to_string()))?;
            match payment.apply(e, |unit| book.precision(unit)) {
                Ok(None) => self.state.run.payments.push(payment),
                // early() proves a posted return dated on/before its source:
                // Payment.apply can only void it, never emit a movement.
                Ok(Some(_)) => unreachable!("an early return cannot move value"),
                Err(error) => {
                    invalid.get_or_insert(error);
                }
            }
        }
        for index in 0..existing {
            if !self.state.run.payments[index].targeted_by(e) {
                continue;
            }
            found = true;
            self.state.memory.undo.push(Undo::Payment(
                index,
                self.state.run.payments[index].checkpoint(),
            ));
            match self.state.run.payments[index].apply(e, |unit| book.precision(unit)) {
                Ok(posted) => self.post_payment(PaymentId::new(index)?, posted, &mut payments)?,
                Err(error) => {
                    invalid.get_or_insert(error);
                }
            }
        }
        // A control can name several sources. Validation rejects only its
        // ineligible source; an actual posting fault still escapes to group undo.
        if let Some(error) = invalid {
            self.state.run.diagnostics.push(Diagnostic::error(
                error.code(),
                e.location,
                error.to_string(),
            ));
        }
        if !found {
            return Err(if self.state.memory.controls.names_posted(e.from) {
                Fault::new(
                    Code::WrongKind,
                    "only a deferred payment can be settled or voided",
                )
            } else {
                Fault::new(
                    Code::UnknownName,
                    "this code does not name an earlier successful payment",
                )
            });
        }
        Ok(())
    }
    fn keep(&mut self, e: &Event) -> Result<(), Fault> {
        let supplied_from = self.state.run.postings.len();
        let index = self.book.promises.index_of(e.from).ok_or_else(|| {
            Fault::new(
                Code::UnknownName,
                format!("`{}` is not a contract", self.book.text(e.from)),
            )
        })?;
        let p = &self.book.promises[index];
        let (stream_id, due) = match loans::ContractAction::resolve(self.book, p, e)? {
            loans::ContractAction::Start(start) => return self.begin_loan(index, start),
            loans::ContractAction::Installment { stream, due } => (stream, due),
        };
        let stream = self.book.stream(stream_id);
        if !self.book.valid_stream(stream) {
            return Ok(());
        }
        let written = self.book.promises.written(e.anchor);
        if written
            .and_then(|w| w.body)
            .is_some_and(|id| !self.book.flows[id.index() as usize].valid)
        {
            return Ok(());
        }
        let schedule = (stream.kind == StreamKind::Regular)
            .then(|| self.book.loan_schedule(p.name))
            .flatten();
        if let Some(schedule) = schedule {
            schedule.check(self.book, due)?;
        }
        if schedule.is_some_and(|schedule| schedule.payment(due).is_none()) {
            return Ok(()); // An exhausted stream cannot post another installment.
        }
        self.resolve_stream(stream_id.index(), due, e.day, true)?;
        self.state.run.kept.push(Kept {
            stream: stream_id,
            due,
            day: e.day,
        });
        let mut event = e.clone();
        event.source = SourceUse::part(self.book.stream_source(stream_id), e.source.reference());
        event.action = Action::Transfer;
        if event.attribution.purpose == Sym(0) {
            event.attribution.purpose = stream.header.attribution.purpose;
            event.attribution.object = stream.header.attribution.object;
        }
        event.attribution.owner = self.book.owner(stream.header.holding);
        if event.attribution.payee == Sym(0) {
            event.attribution.payee = p.party;
        }
        event.from = if stream.header.incoming {
            p.party
        } else {
            stream.header.holding
        };
        event.to = if stream.header.incoming {
            stream.header.holding
        } else {
            p.party
        };
        if !self.book.active_at(p.name, e.day) {
            return Err(Fault::new(
                Code::Assertion,
                "contract occurrence is waived or the contract has ended",
            ));
        }
        if event.covers.is_none() {
            event.covers = Some(
                self.book
                    .recognized(stream, due)
                    .map_err(|code| Fault::new(code, "contract recognition period is invalid"))?,
            );
        }
        let omitted = std::cell::RefCell::new(SmallVec::new());
        let written = self.book.promises.written(e.anchor);
        let reading = OccurrenceReading {
            stream,
            due,
            source: e.anchor,
            values: self.book.promises.values(written),
            factor: self
                .book
                .stream_factor(stream, due)
                .map_err(|code| Fault::new(code, "contract scaling is invalid"))?,
            omitted: &omitted,
            template_end: written
                .filter(|w| w.body.is_some())
                .map(|w| w.template_end as usize),
        };
        let default = match stream.header.payment {
            crate::model::Payment::Computed(id) => {
                match self.occurrence_quantity(id, &event, reading) {
                    Ok(q) => q,
                    Err(crate::flow::Error::Omitted(_)) => {
                        reading.finish(&mut self.state.run);
                        return Ok(());
                    }
                    Err(e) => return Err(e.into()),
                }
            }
            _ => self
                .book
                .stream_amount(stream, due)
                .map_err(|code| Fault::new(code, "contract amount exceeds decimal capacity"))?,
        };
        let amount = if let StreamKind::Standing(bought) = stream.kind {
            let convert = |q: Quantity, to: Sym| {
                self.state
                    .run
                    .convert(q, to, due)
                    .map(|value| Quantity::new(value, to).rounded(self.book.precision(to)))
                    .ok_or_else(|| {
                        Fault::new(
                            Code::MissingPrice,
                            "standing buy needs a quote on its due day",
                        )
                    })
            };
            let spend = match e.quantity {
                Some(q) if q.unit == bought => convert(q, default.unit)?,
                Some(q) if q.unit == default.unit => q,
                Some(_) => {
                    return Err(Fault::new(
                        Code::UnitMismatch,
                        "standing buy override is neither spending nor bought commodity",
                    ));
                }
                None => default,
            };
            event.action = Action::Exchange;
            event.exchange = ExchangeKind::Direct;
            event.received = Some(convert(spend, bought)?);
            spend
        } else {
            if e.quantity
                .is_some_and(|quantity| quantity.unit != default.unit)
            {
                return Err(Fault::new(
                    Code::UnitMismatch,
                    "contract occurrence amount differs from its declared commodity",
                ));
            }
            e.quantity.unwrap_or(default)
        };
        event.quantity = Some(amount);
        let mut event = self.source_event(&event)?.into_owned();
        if let Some(schedule) = schedule {
            self.state.memory.undo.push(Undo::Loan(
                p.name,
                self.state.run.loans.get(&p.name).copied(),
            ));
            let expected = *schedule.payment(due).unwrap();
            if e.quantity
                .is_some_and(|q| q.unit != p.loan.as_ref().unwrap().principal.unit)
            {
                return Err(Fault::new(
                    Code::UnitMismatch,
                    "loan payment unit differs from its principal",
                ));
            }
            let total = e
                .quantity
                .map(|q| q.value)
                .unwrap_or(expected.interest + expected.principal);
            if total < Money::ZERO {
                return Err(Fault::new(
                    Code::InvalidAmount,
                    "loan payment must be nonnegative",
                ));
            }
            let interest = expected.interest.min(total);
            let principal = total.checked_sub(interest).ok_or_else(Fault::overflow)?;
            let state = schedule
                .before(self.book, p, due.add_days(1).unwrap_or(Day::MAX))?
                .1;
            let mut charge = event.clone();
            charge.to = p.party;
            charge.quantity = Some(Quantity::new(
                interest,
                p.loan.as_ref().unwrap().principal.unit,
            ));
            charge.attribution.purpose = self
                .book
                .names
                .get_in(Namespace::Purpose, "interest")
                .unwrap_or(Sym(0));
            event.to = p.name;
            event.quantity = Some(Quantity::new(
                principal,
                p.loan.as_ref().unwrap().principal.unit,
            ));
            event.attribution.purpose = self
                .book
                .names
                .get_in(Namespace::Purpose, "principal")
                .unwrap_or(Sym(0));
            // A zero-rate installment has no interest component to post.
            if !interest.is_zero() {
                self.post(&charge, Money::ZERO)?;
            }
            if !principal.is_zero() {
                self.post(&event, Money::ZERO)?;
            }
            self.state.run.loans.insert(p.name, state);
            event.to = p.party;
            event.attribution.purpose = stream.header.attribution.purpose;
            event.attribution.object = stream.header.attribution.object;
            event.quantity = Some(Quantity::new(
                principal
                    .checked_add(interest)
                    .ok_or_else(Fault::overflow)?,
                p.loan.as_ref().unwrap().principal.unit,
            ));
            self.contract_rules(p, stream, &event, supplied_from)?;
            return Ok(());
        }
        match written.and_then(|w| w.body).or(stream.body) {
            Some(id) => self.compound_reading(&event, id.index(), Some(reading)),
            None => self.post_controlled(&event, Money::ZERO),
        }?;
        reading.finish(&mut self.state.run);
        self.contract_rules(p, stream, &event, supplied_from)?;
        Ok(())
    }
    fn split(&mut self, e: &Event, index: u32) -> Result<(), Fault> {
        if self.book.is_asset(e.from) {
            return Err(Fault::new(
                Code::WrongKind,
                "a unique physical asset cannot undergo a stock split",
            ));
        }
        let ratio = *self
            .book
            .split_ratios()
            .get(index as usize)
            .ok_or_else(|| Fault::new(Code::InvalidAmount, "split ratio is not in this book"))?;
        let precision = self.book.precision(e.from);
        let supported = |was_zero: bool, is_zero: bool| -> Result<(), Fault> {
            if !was_zero && is_zero {
                Err(Fault::new(
                    Code::Unsupported,
                    "split needs finer commodity precision or an explicit fractional disposition",
                ))
            } else {
                Ok(())
            }
        };
        let present = |value: Money, original_scale: u32| {
            let mut value = value.normalize();
            let preferred = (original_scale + u32::from(ratio.presentation_scale)).min(28);
            value.rescale(preferred.max(value.scale()));
            value
        };
        let scale = |quantity: Money| -> Result<Money, Fault> {
            let scaled = present(
                crate::allocation::cut(quantity, ratio.numerator, ratio.denominator, precision)?,
                quantity.scale(),
            );
            supported(quantity.is_zero(), scaled.is_zero())?;
            Ok(scaled)
        };
        for i in 0..self.state.run.positions.len() {
            if self.control.cancelled() {
                return Ok(());
            }
            let p = &self.state.run.positions[i];
            if p.key.unit != e.from {
                continue;
            }
            let balance_scale = p.balance.scale();
            let head = p.head();
            let cash = match p.contents {
                Contents::Cash(cash) => cash,
                _ => None,
            };
            let scalar = scale(cash.map_or(Money::ZERO, |cash| cash.quantity))?;
            let mut residual = crate::allocation::Exact::new(p.balance);
            residual
                .add(-cash.map_or(Money::ZERO, |cash| cash.quantity))
                .ok_or_else(Fault::overflow)?;
            for quantity in self.state.run.parcels.linked_quantities(head) {
                if self.control.cancelled() {
                    return Ok(());
                }
                residual.add(-quantity).ok_or_else(Fault::overflow)?;
            }
            let was_zero = residual.is_zero();
            let mut total = residual
                .quantized_ratio(
                    ratio.numerator,
                    ratio.denominator,
                    precision,
                    ratio.presentation_scale,
                )
                .ok_or_else(Fault::overflow)?;
            supported(was_zero, total.is_zero())?;
            total.add(scalar).ok_or_else(Fault::overflow)?;
            let mut next = head;
            while next != NONE {
                if self.control.cancelled() {
                    return Ok(());
                }
                let at = next as usize;
                next = self.state.run.parcels.next[at];
                let scaled = scale(self.state.run.parcels.quantity[at])?;
                total.add(scaled).ok_or_else(Fault::overflow)?;
                self.state
                    .memory
                    .undo
                    .push(Undo::Parcel(at, self.state.run.parcels.state(at)));
                self.state.run.parcels.quantity[at] = scaled;
                if self.state.run.positions[i].plain() == at as u32 && e.from == self.book.base {
                    self.state.run.parcels.basis[at] = scaled;
                }
                if let Some(claim) = self.state.run.parcels.claim(at) {
                    self.state
                        .record_claim(claim.0, e.day, HistoryOrigin::Source(e.anchor));
                }
            }
            if self.control.cancelled() {
                return Ok(());
            }
            let balance = present(
                total.into_money().ok_or_else(Fault::overflow)?,
                balance_scale,
            );
            self.state.save_position(i);
            self.state.run.positions[i].balance = balance;
            if let Some(cash) = cash
                && !cash.quantity.is_zero()
            {
                self.state.run.positions[i].contents = Contents::Cash(Some(Cash::new(
                    scalar,
                    match cash.basis {
                        PlainBasis::Face(_) => scalar,
                        PlainBasis::Zero(_) => cash.basis(),
                    },
                )));
            }
            self.state.record(i, e.day, HistoryOrigin::Source(e.anchor));
        }
        Ok(())
    }
    fn resolve_stream(
        &mut self,
        promise: usize,
        due: Day,
        found: Day,
        kept: bool,
    ) -> Result<(), Fault> {
        let previous = self.state.memory.progress[promise];
        if previous.through.is_some_and(|previous| previous >= due) {
            return Ok(());
        }
        let book = self.book;
        let stream = &book.promises.streams[promise];
        let terms = book.stream_contract(stream);
        let claim_from = previous
            .through
            .and_then(|day| day.add_days(1))
            .unwrap_or_else(|| {
                self.selected
                    .observation_start()
                    .unwrap_or(found)
                    .max(terms.start)
            });
        // A reconstructed loan can start diagnostics before the first cash
        // observation. Conversely, a forecast with no observations starts its
        // diagnostics at the final horizon. Neither changes the claim window.
        let monitor_from = self
            .state
            .memory
            .agenda
            .observation_start
            .unwrap_or(self.state.run.at)
            .max(terms.start);
        let from = if previous.through.is_none() {
            claim_from.min(monitor_from)
        } else {
            claim_from
        };
        let mut next = previous;
        for owed in book.occurrence_days(stream, from, due) {
            if kept && owed == due {
                continue;
            }
            if owed >= monitor_from {
                next.missed += 1;
                next.first.get_or_insert(owed);
            }
            if owed >= claim_from
                && stream.header.incoming
                && book.stream_policy(stream).deadline.is_some()
            {
                self.claim_missed(promise, owed, found)?;
            }
        }
        next.through = Some(due);
        self.state.memory.undo.push(Undo::Stream(promise, previous));
        self.state.memory.progress[promise] = next;
        Ok(())
    }
    fn claim_missed(&mut self, promise: usize, due: Day, found: Day) -> Result<(), Fault> {
        let stream = &self.book.promises.streams[promise];
        let terms = self.book.stream_contract(stream);
        let amount = self
            .book
            .stream_amount(stream, due)
            .map_err(|code| Fault::new(code, "missed contract amount exceeds decimal capacity"))?;
        if amount.value <= Money::ZERO {
            return Ok(());
        }
        let mut hash = blake3::Hasher::new();
        hash.update(&terms.anchor.0);
        hash.update(&due.epoch_days().to_le_bytes());
        let mut anchor = Anchor::default();
        anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
        let id = self.add_claim(
            ClaimSource {
                anchor,
                provenance: SourceRef::claim(self.state.run.claims.len())
                    .map_err(|code| Fault::new(code, "claim source exceeds compact domain"))?,
                debtor: terms.party,
                creditor: self.book.owner(stream.header.holding),
                origin: ClaimOrigin::Generated {
                    stream: StreamId(u32::try_from(promise).expect("compiled stream index")),
                    recognized: due,
                },
                amount,

                due: Some(due),
                made: found,
                attribution: stream
                    .header
                    .attribution
                    .with_owner(self.book.owner(stream.header.holding)),
                codes: Codes::One(terms.name),
                location: terms.location,
            },
            HistoryOrigin::Source(anchor),
        )?;
        let mut event = Event::at(found, terms.party, Action::Claim, terms.location, anchor);
        if let SourceRef::Claim(source) = self.state.run.claims[id.0].source.provenance {
            event.source = SourceUse::Claim(source);
        }
        event.to = self.book.owner(stream.header.holding);
        event.attribution.owner = event.to;
        event.quantity = Some(amount);
        event.attribution.purpose = stream.header.attribution.purpose;
        event.attribution.object = stream.header.attribution.object;
        event.covers = Some((due, due));
        self.rules(
            &event,
            Movement::new(
                amount,
                amount,
                self.state.run.realizations.len(),
                crate::recognition::Fact::Claim(id),
            ),
        )?;
        Ok(())
    }
    fn monitor(&mut self) {
        let at = self.state.run.at;
        self.state.expire_carries(at);
        if self.book.promises.streams.is_empty() {
            return;
        }
        let start = self.state.memory.agenda.observation_start.unwrap_or(at);
        // Generated issuance is the conversion proof, even after full relief.
        let mut claimed = SmallVec::<[(StreamId, Day); 4]>::new();
        for claim in &self.state.run.claims {
            if self.control.cancelled() {
                return;
            }
            if let ClaimOrigin::Generated { stream, recognized } = claim.source.origin {
                claimed.push((stream, recognized));
            }
        }
        claimed.sort_unstable();
        claimed.dedup();
        let mut kept = None;
        for (index, stream) in self.book.promises.streams.iter().enumerate() {
            if self.control.cancelled() {
                return;
            }
            let p = self.book.stream_contract(stream);
            let progress = self.state.memory.progress[index];
            let from = progress
                .through
                .map_or(start, |day| day.add_days(1).unwrap_or(Day::MAX))
                .max(start)
                .max(p.start);
            let mut missed = progress.missed;
            let mut since = progress.first;
            let id = StreamId(index as u32);
            if let Some(through) = progress.through.filter(|day| *day >= start.max(p.start)) {
                let from = claimed.partition_point(|entry| *entry < (id, start.max(p.start)));
                let until = claimed.partition_point(|entry| *entry <= (id, through));
                let converted = until - from;
                missed -= converted;
                if missed == 0 {
                    since = None;
                } else if since.is_some_and(|due| claimed.binary_search(&(id, due)).is_ok()) {
                    let kept = kept.get_or_insert_with(|| {
                        let mut kept: SmallVec<[(StreamId, Day); 4]> = self
                            .state
                            .run
                            .kept
                            .iter()
                            .map(|k| (k.stream, k.due))
                            .collect();
                        kept.sort_unstable();
                        kept.dedup();
                        kept
                    });
                    since = self
                        .book
                        .occurrence_days(stream, since.unwrap(), through)
                        .take_while(|_| !self.control.cancelled())
                        .find(|due| {
                            claimed.binary_search(&(id, *due)).is_err()
                                && kept.binary_search(&(id, *due)).is_err()
                        });
                }
            }
            if self.control.cancelled() {
                return;
            }
            for due in self.book.occurrence_days(stream, from, at) {
                if self.control.cancelled() {
                    return;
                }
                if self
                    .book
                    .missed_on(stream, due)
                    .is_some_and(|found| found <= at)
                {
                    missed += 1;
                    since.get_or_insert(due);
                }
            }
            if missed > 0 {
                self.state.run.diagnostics.push(
                    Diagnostic::error(
                        Code::Missed,
                        p.location,
                        format!(
                            "{} has {missed} missed occurrences since {}",
                            self.book.text(p.name),
                            since.unwrap()
                        ),
                    )
                    .warning(),
                );
            }
        }
    }
    fn freeze(&mut self) {
        self.state.freeze(self.control)
    }
}
/// Level payment; a zero-rate loan has the continuous limiting value P / n.
pub fn annuity(principal: Money, rate: Money, payments: u32) -> Option<Money> {
    if payments == 0 {
        return None;
    }
    if rate.is_zero() {
        return principal.checked_div(Money::from(payments));
    }
    let mut base = Money::ONE.checked_add(rate)?;
    let mut n = payments;
    let mut power = Money::ONE;
    while n > 0 {
        if n & 1 != 0 {
            power = power.checked_mul(base)?;
        }
        n >>= 1;
        if n > 0 {
            base = base.checked_mul(base)?;
        }
    }
    principal
        .checked_mul(rate)?
        .checked_div(Money::ONE.checked_sub(Money::ONE.checked_div(power)?)?)
}

#[cfg(test)]
pub(crate) mod continuation_tests {
    pub(super) use super::source_proof::assert_provenance;
    use super::*;
    pub(crate) fn checked(book: &Book, run: &Run) -> serde_json::Value {
        assert_provenance(book, run);
        observable(run)
    }
    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }
    #[test]
    fn quantized_splits_rewind_after_success_zero_quantity_and_overflow_faults() {
        let mut source = String::from(
            "commodity ZZZ : security\n  precision 0\naccount broker : brokerage\naccount other : brokerage\nentity ann\n2025-12-31 ZZZ = 1 USD\nopening 2026-01-01\n",
        );
        for _ in 0..64 {
            source.push_str("  broker 3 ZZZ basis 30 USD since 2025-01-01\n");
        }
        source.push_str(&format!("  other {} ZZZ basis 0 USD\n", Money::MAX));
        source.push_str("2026-01-02 ann owes me 3 ZZZ ^invoice\n2026-01-10 ZZZ split 1 for 2\n2026-01-10 ZZZ split 2 for 1\n2026-01-10 ZZZ split 1 for 10\n2026-01-10 ZZZ split 1 for 1\n");
        let book = crate::compile(vec![Source::new("split.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let split = book
            .events
            .partition_point(|event| event.day <= day("2026-01-09"));
        let alternatives = book.events[split..].to_vec();
        let mut future = vec![alternatives[0].clone()];
        let selected = Selection::all(&book).prefix(split);
        let mut branch =
            Continuation::selected(selected, day("2026-01-09"), day("2026-01-31"), &future);
        for choice in [0, 1, 2, 3, 0] {
            future[0] = alternatives[choice].clone();
            let expected = evaluate_selected(selected, day("2026-01-31"), &future, true);
            assert_eq!(
                branch.with_events(&future, |run| {
                    assert_eq!(
                        run.claims[0].remaining(run),
                        run.claim_remaining(0, day("2026-01-31"))
                    );
                    checked(&book, run)
                }),
                checked(&book, &expected)
            );
        }
    }
    #[test]
    fn split_public_claim_dates_and_scalar_components() {
        let claim = crate::Snapshot::new(
            vec![Source::new(
                "claim.ax",
                "commodity ZZZ : security\n  precision 0\nentity ann\n2026-01-01 ZZZ = 10 USD\n2026-01-05 ann owes me 3 ZZZ ^invoice\n2026-01-10 ZZZ split 2 for 1\n",
            )],
            day("2026-01-31"),
        );
        assert!(!claim.run().has_errors(), "{:?}", claim.run().diagnostics);
        let live = claim.run().claims[0].remaining(claim.run());
        let dated = claim.run().claim_remaining(0, day("2026-01-31"));
        println!(
            "claim live={live}, public dated={dated}, history={}",
            claim.run().histories.claim_at(0, day("2026-01-31"))
        );
        assert_eq!(live, Money::from(6));
        assert_eq!(dated, Money::from(6));
        let source = "base USD\ncommodity EUR\n  precision 0\naccount broker : bank\nentity vendor\n2025-12-31 EUR = 1 USD\nopening 2026-01-01\n  broker -3 EUR\n2026-01-02 broker -> vendor 2 EUR\n";
        let cash = crate::Snapshot::new(vec![Source::new("cash.ax", source)], day("2026-01-09"));
        let p = &cash.run().positions[0];
        let Contents::Cash(Some(component)) = p.contents else {
            panic!("scalar cash");
        };
        println!(
            "scalar cash={}, position={}, diagnostics={:?}",
            component.quantity,
            p.balance,
            cash.run().diagnostics
        );
        assert_eq!(component.quantity, -Money::from(2));
        assert_eq!(p.balance, -Money::from(5));
        assert_eq!(cash.run().diagnostics.len(), 1);
        assert_eq!(cash.run().diagnostics[0].code, Code::Insufficient);
    }
    #[test]
    fn appended_positions_cannot_alias_a_parents_claim_rows() {
        let source = "account checking : bank\naccount reserve : bank\nopening 2026-01-01\n  checking 1000 USD\n2026-01-01 ann owes me 100 USD ^invoice\n2026-02-01 checking -> reserve 20 USD\n2026-02-02 checking <- ann 40 USD ^invoice\n";
        let book = crate::compile(vec![Source::new("axiom.ax", source)]);
        let split = book
            .events
            .partition_point(|event| event.day <= day("2026-01-31"));
        let mut future: Vec<_> = book.events[split..].to_vec();
        let selected = Selection::all(&book).prefix(split);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let mut branch =
            Continuation::selected(selected, day("2026-01-31"), day("2026-03-31"), &future);
        for amount in [20, 70, 20] {
            future[0].quantity.as_mut().unwrap().value = Money::from(amount);
            let expected = evaluate_selected(selected, day("2026-03-31"), &future, true);
            let expected = (
                observable(&expected),
                ["2026-01-01", "2026-02-03"].map(|date| expected.claim_remaining(0, day(date))),
            );
            let actual = branch.with_events(&future, |run| {
                (
                    observable(run),
                    ["2026-01-01", "2026-02-03"].map(|date| run.claim_remaining(0, day(date))),
                )
            });
            assert_eq!(actual, expected);
        }
    }
    pub(crate) fn observable(run: &Run) -> serde_json::Value {
        let balances: Vec<_> = run
            .positions
            .iter()
            .map(|position| {
                let history: Vec<_> = [
                    "2026-01-01",
                    "2026-01-31",
                    "2026-02-01",
                    "2026-02-03",
                    "2026-03-31",
                ]
                .map(|date| run.balance(position.key.place.label(), position.key.unit, day(date)))
                .into_iter()
                .collect();
                (position.key, position.balance, history)
            })
            .collect();
        let parcels: Vec<_> = run
            .parcels
            .live()
            .map(|at| {
                (
                    run.parcels.position[at],
                    run.parcels.quantity[at],
                    run.parcels.basis[at],
                    run.parcels.acquired[at],
                    run.parcels.held_since[at],
                    run.parcels.metadata[at].status,
                    run.parcels.origin[at],
                    run.parcels.tie[at],
                )
            })
            .collect();
        let loans: Vec<_> = run
            .loans
            .iter()
            .map(|(name, state)| (name, state.payments, state.rate, state.payment))
            .collect();
        let pending: Vec<_> = run
            .payments
            .iter()
            .map(|value| {
                (
                    value.event.anchor,
                    value.remaining(),
                    value.settled(),
                    value.voided(),
                )
            })
            .collect();
        let history: Vec<_> = run
            .histories
            .changes()
            .map(|change| {
                let subject = match change.subject {
                    HistorySubject::Position(i) => (false, i),
                    HistorySubject::Claim(i) => (true, i),
                };
                (
                    subject,
                    change.step.day,
                    change.step.value,
                    change.before,
                    run.history_anchor(change.step.origin).unwrap(),
                    match change.step.origin {
                        HistoryOrigin::Source(_) => None,
                        HistoryOrigin::Posting(index) => Some(index),
                    },
                )
            })
            .collect();
        let postings: Vec<_> = run.postings.iter().map(|post| serde_json::json!({"row":post,"amounts":post.amounts(run),"basis":post.basis(run),"gain":post.gain(run)})).collect();
        serde_json::json!({"limits":format!("{:?}", run.limits),"history":history,"balances":balances,"parcels":parcels,"postings":postings,
            "claims":run.claims,"settlements":run.settlements,"written_off":run.written_off,"effects":run.effects,"statements":run.statements,"realizations":run.realizations,"adjustments":run.adjustments,"carries":run.pending_carries.iter().collect::<Vec<_>>(),
            "diagnostics":run.diagnostics,"pending":pending,"rates":run.rates.iter().collect::<Vec<_>>(),
            "tallies":run.tallies.iter().collect::<Vec<_>>(),"kept":run.kept,"loans":loans,
            "parts":run.asset_parts,"consumptions":run.consumptions,
            "source_instances":run.source_instances,"amount_details":run.amount_details,
            "omitted_inputs":run.omitted_inputs})
    }
    #[test]
    fn reused_branches_match_full_replay_after_success_and_nested_failure() {
        let source = "account checking : bank\naccount broker : brokerage\ncommodity ABC : security\nlaw wash\n  on gain\n  when gain < empty\n  carry -gain to amount.unit within 30d\nopening 2026-01-01\n  checking 1000 USD\n  broker 10 ABC basis 100 USD since 2025-01-01\ncontract rent with landlord\n  10 USD monthly on 1 from checking\n  from 2026-01-01\ncontract loan with lender\n  loan 300 USD on 2026-01-01 at 12% over 3m\n  monthly on 1 from checking\nlaw month\n  each month\n  count total(out, month) as spent\n2026-01-01 loan\n2026-01-02 me owes vendor 100 USD ^bill\n2026-01-03 checking -> vendor (100 USD) ^check\n2026-02-01 rent\n2026-02-01 loan\n2026-02-02 ^check settled 40 USD\n2026-02-03 broker -> 14 ABC\n  -> one 4 ABC\n  -> two 10 ABC\n2026-02-04 checking <- client 20 USD\n2026-02-05 ^check returned\n2026-02-10 broker 5 ABC -> checking @ 5 USD\n2026-02-15 checking -> broker 2 ABC @ 5 USD\n2026-03-01 rent\n2026-03-01 loan\n";
        let book = crate::compile(vec![Source::new("axiom.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let split = book
            .events
            .partition_point(|event| event.day <= day("2026-01-31"));
        let program: Vec<_> = book.events[split..].to_vec();
        let selected = Selection::all(&book).prefix(split);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let mut continuation =
            Continuation::selected(selected, day("2026-01-31"), day("2026-03-31"), &program);
        for amount in [20, 70, 20, 5, 70] {
            let mut branch = program.clone();
            branch
                .iter_mut()
                .find(|event| event.day == day("2026-02-04"))
                .unwrap()
                .quantity
                .as_mut()
                .unwrap()
                .value = Money::from(amount);
            let expected = observable(&evaluate_selected(
                selected,
                day("2026-03-31"),
                &branch,
                true,
            ));
            let actual = continuation.with_events(&branch, observable);
            assert_eq!(actual, expected, "path with income {amount}");
        }
    }

    #[test]
    fn component_cost_consumption_and_disposal_rewind_with_reused_forecast_branches() {
        let book = crate::compile(vec![Source::new(
            "axiom.ax",
            include_str!("../tests/fixtures/asset-parts.ax"),
        )]);
        let split = book
            .events
            .partition_point(|event| event.day <= day("2025-01-31"));
        let program: Vec<_> = book.events[split..].to_vec();
        let selected = Selection::all(&book).prefix(split);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let mut continuation =
            Continuation::selected(selected, day("2025-01-31"), day("2025-03-31"), &program);
        for cost in [120, 60, 120, 240, 60] {
            let mut branch = program.clone();
            branch
                .iter_mut()
                .find(|event| event.day == day("2025-02-15"))
                .unwrap()
                .quantity
                .as_mut()
                .unwrap()
                .value = Money::from(cost);
            let expected = observable(&evaluate_selected(
                selected,
                day("2025-03-31"),
                &branch,
                true,
            ));
            assert_eq!(
                continuation.with_events(&branch, observable),
                expected,
                "improvement cost {cost}"
            );
        }
    }
    #[test]
    fn missed_monitor_and_claim_windows_remain_independent_without_source_facts() {
        for loan in [false, true] {
            let terms = if loan {
                "contract mortgage with lender\n  loan 300 USD on 2026-01-01 at 0% over 3m\n  monthly on 1 from checking\n"
            } else {
                ""
            };
            let source = format!(
                "account checking : bank\n{terms}contract rent with tenant\n  100 USD monthly on 1 into checking\n  from 2026-01-01\n  grace 60d\n  due 1d\n2026-03-01 rent\n2026-03-01 rent\n"
            );
            let book = crate::compile(vec![Source::new("book.ax", source)]);
            assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
            let program = book.events.clone();
            let selected = Selection::all(&book).prefix(0);
            let observable = |run: &Run| continuation_tests::checked(&book, run);
            assert_eq!(selected.observation_start(), None);
            for horizon in ["2026-03-02", "2026-03-31", "2026-04-02"] {
                let at = day(horizon);
                let expected = evaluate_selected(selected, at, &program, true);
                let rent = book
                    .promises
                    .iter()
                    .find(|p| book.text(p.name) == "rent")
                    .unwrap();
                let misses: Vec<_> = expected
                    .diagnostics
                    .iter()
                    .filter(|d| d.code == Code::Missed && d.location == rent.location)
                    .collect();
                if horizon == "2026-03-02" {
                    assert_eq!(misses.len(), usize::from(loan));
                    if loan {
                        assert!(
                            misses[0]
                                .message
                                .contains("2 missed occurrences since 2026-01-01")
                        );
                    }
                    assert!(
                        expected.claims.is_empty(),
                        "diagnostic prefix must not create receivables"
                    );
                }
                for cutoff in ["2025-12-31", "2026-02-28"] {
                    let mut continuation =
                        Continuation::selected(selected, day(cutoff), at, &program);
                    for branch in [&program[..], &program[..0], &program[..1], &program[..]] {
                        let replay = evaluate_selected(selected, at, branch, true);
                        assert_eq!(
                            continuation.with_events(branch, observable),
                            observable(&replay),
                            "loan={loan}, at={at}, cutoff={cutoff}, keeps={}",
                            branch.len()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn missed_progress_rewinds_after_rejected_keep_and_reused_branches() {
        let source = "account checking : bank\ncontract rent with landlord\n  100 USD monthly on 1 into checking\n  from 2026-01-01\n  grace 60d\nopening 2026-01-01\n  checking 10000 USD\n2026-03-01 rent\n2026-03-01 rent\n2026-04-01 rent\n";
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let split = book.events.partition_point(|e| e.day <= day("2026-01-31"));
        let program: Vec<_> = book.events[split..].to_vec();
        let selected = Selection::all(&book).prefix(split);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let mut branch =
            Continuation::selected(selected, day("2026-01-31"), day("2026-04-02"), &program);
        for amount in [100, 1000, 100, 1000, 100] {
            let mut extra = program.clone();
            // A foreign amount fails the contract's declared commodity.
            // The next keep must recover the earlier frontier exactly once.
            extra[0].quantity = Some(Quantity::new(
                Money::from(amount),
                if amount == 1000 {
                    book.names.get("EUR").unwrap()
                } else {
                    book.base
                },
            ));
            let expected = evaluate_selected(selected, day("2026-04-02"), &extra, true);
            assert_eq!(
                branch.with_events(&extra, observable),
                observable(&expected)
            );
            assert_eq!(expected.kept.len(), if amount == 1000 { 2 } else { 3 });
            assert_eq!(
                expected
                    .diagnostics
                    .iter()
                    .filter(|d| d.code == Code::UnitMismatch)
                    .count(),
                usize::from(amount == 1000)
            );
        }
    }
    #[test]
    fn new_removed_and_changed_controls_cannot_reuse_an_incomplete_prefix() {
        let source = "account checking : bank\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-03 checking <- client 100 USD ^receipt\n2026-01-05 ^receipt returned\n";
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        let index = book
            .events
            .iter()
            .position(|e| e.action == Action::Returned)
            .unwrap();
        let returned = book.events[index].clone();
        let ids: Vec<_> = (0..book.events.len())
            .filter(|&i| i != index)
            .map(|i| crate::EventId::new(i).unwrap())
            .collect();
        let selected = Selection::from_ids(&book, &ids);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let expected = evaluate_selected(
            selected,
            day("2026-01-31"),
            std::slice::from_ref(&returned),
            true,
        );
        let unchanged = evaluate_selected(selected, day("2026-01-31"), &[], true);
        let mut cold = Continuation::selected(selected, day("2026-01-04"), day("2026-01-31"), &[]);
        assert!(cold.fold.state.run.payments.is_empty());
        for _ in 0..2 {
            assert_eq!(
                cold.with_events(std::slice::from_ref(&returned), observable),
                observable(&expected)
            );
            assert_eq!(cold.with_events(&[], observable), observable(&unchanged));
        }
        let mut prepared = Continuation::selected(
            selected,
            day("2026-01-04"),
            day("2026-01-31"),
            std::slice::from_ref(&returned),
        );
        assert_eq!(
            prepared.with_events(&[], observable),
            observable(&unchanged)
        );
        assert_eq!(
            prepared.with_events(std::slice::from_ref(&returned), observable),
            observable(&expected)
        );
        let mut early = returned.clone();
        early.day = day("2026-01-03");
        let voided = evaluate_selected(
            selected,
            day("2026-01-31"),
            std::slice::from_ref(&early),
            true,
        );
        assert_eq!(
            prepared.with_events(std::slice::from_ref(&early), observable),
            observable(&voided)
        );
        assert_eq!(
            prepared.with_events(std::slice::from_ref(&returned), observable),
            observable(&expected)
        );
    }

    #[test]
    fn additional_posted_sources_rebuild_control_kind_classification() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            "account checking : bank\nentity client\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking -> client 12 USD ^posted\n2026-01-06 ^posted settled\n",
        )]);
        let index = book
            .events
            .iter()
            .position(|event| event.action == Action::Transfer)
            .unwrap();
        let source = book.events[index].clone();
        let ids: Vec<_> = (0..book.events.len())
            .filter(|&i| i != index)
            .map(|i| crate::EventId::new(i).unwrap())
            .collect();
        let selected = Selection::from_ids(&book, &ids);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let at = day("2026-01-31");
        let supplied = std::slice::from_ref(&source);
        let mut empty = Continuation::selected(selected, day("2026-01-04"), at, &[]);
        let mut prepared = Continuation::selected(selected, day("2026-01-04"), at, supplied);
        for extra in [supplied, &[], supplied, &[]] {
            let expected = evaluate_selected(selected, at, extra, true);
            assert_eq!(empty.with_events(extra, observable), observable(&expected));
            assert_eq!(
                prepared.with_events(extra, observable),
                observable(&expected)
            );
            assert_eq!(
                expected.diagnostics[0].code,
                if extra.is_empty() {
                    Code::UnknownName
                } else {
                    Code::WrongKind
                }
            );
        }
    }

    #[test]
    fn controlled_split_return_restores_raw_history_and_claims_between_branches() {
        let source = "account checking : bank\npurpose fees : spending\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-20 me <- client 100 USD ^payment\n  -> checking 60 USD\n  -> vendor 40 USD #fees\n2026-01-25 ^payment returned\n";
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        let split = book.events.partition_point(|e| e.day <= day("2026-01-21"));
        let program: Vec<_> = book.events[split..].to_vec();
        let selected = Selection::all(&book).prefix(split);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let mut branch =
            Continuation::selected(selected, day("2026-01-21"), day("2026-01-31"), &program);
        for events in [&program[..], &[][..], &program[..], &[][..]] {
            let expected = evaluate_selected(selected, day("2026-01-31"), events, true);
            assert_eq!(
                branch.with_events(events, observable),
                observable(&expected)
            );
        }
    }
    #[test]
    fn outside_fulfillment_rewinds_deferred_controls_and_returns() {
        for receipt in ["vendor", "checking"] {
            let source = format!(
                "account checking : bank\nentity client\nentity vendor\nentity stripe\n2026-01-02 client owes me 300 USD ^invoice\n2026-01-20 me <- client 200 USD ^pay\n  -> {receipt} 80 USD\n  -> stripe (120 USD) ^fee\n2026-01-25 ^fee settled\n2026-01-27 ^pay returned\n"
            );
            let book = crate::compile(vec![Source::new("book.ax", source)]);
            let split = book.events.partition_point(|e| e.day <= day("2026-01-21"));
            let program: Vec<_> = book.events[split..].to_vec();
            let selected = Selection::all(&book).prefix(split);
            let observable = |run: &Run| continuation_tests::checked(&book, run);
            let mut branch =
                Continuation::selected(selected, day("2026-01-21"), day("2026-01-31"), &program);
            for events in [&program[..], &program[..1], &[][..], &program[..]] {
                let expected = evaluate_selected(selected, day("2026-01-31"), events, true);
                assert_eq!(
                    branch.with_events(events, observable),
                    observable(&expected)
                );
            }
        }
    }
    #[test]
    fn envelope_continuation_rewinds_parcels_claims_and_controlled_returns() {
        let source = "use std\naccount savings : bank\naccount checking : bank\nentity fund : envelope\n  via savings\nentity vendor\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 checking -> savings 200 USD for fund\n2026-01-03 me owes vendor 100 USD ^bill\n2026-01-04 fund -> vendor 100 USD ^pay\n2026-01-05 ^pay returned\n";
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        let split = book
            .events
            .partition_point(|event| event.day <= day("2026-01-03"));
        let program: Vec<_> = book.events[split..].to_vec();
        let selected = Selection::all(&book).prefix(split);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let mut continuation =
            Continuation::selected(selected, day("2026-01-03"), day("2026-01-06"), &program);
        for events in [&program[..], &program[..1], &program[..0], &program[..]] {
            let replay = evaluate_selected(selected, day("2026-01-06"), events, true);
            assert_eq!(
                continuation.with_events(events, observable),
                observable(&replay)
            );
        }
    }
    #[test]
    fn additional_envelope_events_share_custody_capability_and_replay() {
        for inherited in [false, true] {
            let source = "use std\naccount savings : bank\naccount checking : bank\nentity fund : envelope\n  via savings\nentity vendor\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 checking -> savings 200 USD for fund\n2026-01-04 fund -> vendor 100 USD ^pay\n2026-01-05 ^pay returned\n";
            let source = if inherited {
                source.replace(
                    "entity fund : envelope\n  via savings",
                    "kind saved : envelope\n  via savings\nentity fund : saved",
                )
            } else {
                source.into()
            };
            let book = crate::compile(vec![Source::new("book.ax", source)]);
            let split = book
                .events
                .partition_point(|event| event.day <= day("2026-01-03"));
            let program: Vec<_> = book.events[split..].to_vec();
            let selected = Selection::all(&book).prefix(split);
            let observable = |run: &Run| continuation_tests::checked(&book, run);
            let mut branch =
                Continuation::selected(selected, day("2026-01-03"), day("2026-01-06"), &[]);
            for events in [&program[..], &program[..1], &program[..0], &program[..]] {
                let replay = evaluate_selected(selected, day("2026-01-06"), events, true);
                assert_eq!(branch.with_events(events, observable), observable(&replay));
            }
        }
    }
    #[test]
    fn sparse_resolution_is_shared_and_suffixes_replay_exactly() {
        let source = "use std\naccount checking : bank\naccount euros : bank\nentity client\nentity vendor\n2026-01-01 EUR = 1.2 USD\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 euros <- client ? EUR ^eur\n2026-01-03 euros = 25 EUR\n2026-01-04 checking <- client ? USD ^usd\n2026-01-05 checking = 1100 USD\n2026-02-01 checking -> vendor 10 USD\n";
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        let split = book.events.partition_point(|e| e.day <= day("2026-01-31"));
        let program: Vec<_> = book.events[split..].to_vec();
        let selected = Selection::all(&book).prefix(split);
        let observable = |run: &Run| continuation_tests::checked(&book, run);
        let mut branch =
            Continuation::selected(selected, day("2026-01-03"), day("2026-02-28"), &program);
        let clone = branch.clone();
        let solved = branch.resolved.as_ref().unwrap();
        assert_eq!(solved.solved().len(), 2);
        assert!(std::ptr::eq(
            solved.solved().as_slice(),
            clone.resolved.as_ref().unwrap().solved().as_slice()
        ));
        for events in [&program[..], &program[..0], &program[..]] {
            let replay = evaluate_selected(selected, day("2026-02-28"), events, true);
            assert_eq!(branch.with_events(events, observable), observable(&replay));
        }
    }
}

#[cfg(test)]
mod tape_tests {
    use super::*;
    fn day(s: &str) -> Day {
        s.parse().unwrap()
    }
    fn record(series: usize, date: &str, value: i32) -> HistoryRecord {
        HistoryRecord {
            series: Series(series),
            previous: NO_RECORD,
            step: Step {
                day: day(date),
                value: Money::from(value),
                origin: HistoryOrigin::Source(Anchor([value as u8; 16])),
            },
        }
    }
    #[test]
    fn deep_prefixes_keep_logical_claim_identity_and_first_local_baselines() {
        let root = Histories {
            positions: 1,
            offsets: vec![0, 1, 2],
            daily: vec![0, 1],
            records: vec![record(0, "2025-01-01", 100), record(1, "2025-01-01", 300)],
            parent: None,
        };
        let middle = Histories {
            positions: 2,
            offsets: vec![0, 0, 1, 2],
            daily: vec![0, 1],
            records: vec![record(2, "2025-02-01", 20), record(1, "2025-02-02", 250)],
            parent: Some(Arc::new(root)),
        };
        let leaf = Histories {
            positions: 3,
            offsets: vec![0, 0, 0, 1, 2],
            daily: vec![0, 1],
            records: vec![record(4, "2025-03-01", 10), record(1, "2025-03-02", 200)],
            parent: Some(Arc::new(middle)),
        };
        for (date, value) in [
            ("2025-01-01", 300),
            ("2025-02-03", 250),
            ("2025-03-03", 200),
        ] {
            assert_eq!(leaf.claim_at(0, day(date)), Money::from(value));
        }
        assert_eq!(leaf.at(0, day("2025-03-03")), Money::from(100));
        let claims: Vec<_> = leaf
            .changes()
            .filter(|c| matches!(c.subject, HistorySubject::Claim(0)))
            .map(|c| (c.before, c.step.value))
            .collect();
        assert_eq!(
            claims,
            [
                (Money::ZERO, Money::from(300)),
                (Money::from(300), Money::from(250)),
                (Money::from(250), Money::from(200))
            ]
        );
        assert_eq!(leaf.changes().count(), 6);
    }
    #[test]
    fn future_history_capacity_is_reserved_by_the_worker_not_the_immutable_prefix() {
        let mut text = String::from(
            "account checking : bank\naccount savings : bank\nopening 2025-01-01\n  checking 1000 USD\n",
        );
        for i in 0..10_000 {
            text.push_str(&format!(
                "2025-02-01 checking -> savings 0.01 USD ^future-{i}\n"
            ));
        }
        let book = crate::compile(vec![Source::new("axiom.ax", text)]);
        let program: Vec<_> = book.events[1..].to_vec();
        let selected = Selection::all(&book).prefix(1);
        let mut branch =
            Continuation::selected(selected, day("2025-01-31"), day("2025-02-28"), &program);
        let prefix = branch.fold.state.run.histories.parent.as_ref().unwrap();
        assert_eq!(prefix.records.len(), 1);
        assert!(prefix.records.capacity() <= 2);
        assert_eq!(branch.fold.state.memory.changes.capacity(), 0);
        let original = branch.with_events(&program, |run| {
            continuation_tests::assert_provenance(&book, run);
            (
                run.histories.records.as_ptr(),
                run.histories.records.capacity(),
            )
        });
        assert!(original.1 >= 20_000);
        println!(
            "{}",
            serde_json::json!({"variant":"tape_usize","record_bytes":std::mem::size_of::<HistoryRecord>(),"parent_records_capacity":branch.fold.state.run.histories.parent.as_ref().unwrap().records.capacity(),"parent_daily_capacity":branch.fold.state.run.histories.parent.as_ref().unwrap().daily.capacity(),"branch_records_capacity":branch.fold.state.memory.changes.capacity(),"branch_daily_capacity":branch.fold.state.run.histories.daily.capacity()})
        );
        assert_eq!(
            branch.with_events(&program, |run| {
                continuation_tests::assert_provenance(&book, run);
                (
                    run.histories.records.as_ptr(),
                    run.histories.records.capacity(),
                )
            }),
            original
        );
    }
    #[test]
    fn forecast_tape_returns_to_branch_storage_and_reuses_capacity() {
        let book = crate::compile(vec![Source::new(
            "axiom.ax",
            "account checking : bank\nopening 2025-01-01\n  checking 100 USD\n2025-02-01 checking -> vendor 10 USD\n",
        )]);
        let program: Vec<_> = book.events[1..].to_vec();
        let selected = Selection::all(&book).prefix(1);
        let mut branch =
            Continuation::selected(selected, day("2025-01-31"), day("2025-02-28"), &program);
        let parent = Arc::as_ptr(branch.fold.state.run.histories.parent.as_ref().unwrap());
        let first = branch.with_events(&program, |run| {
            continuation_tests::assert_provenance(&book, run);
            (
                run.histories.records.as_ptr(),
                run.histories.records.capacity(),
                run.histories.changes().count(),
            )
        });
        assert_eq!(branch.fold.state.memory.changes.as_ptr(), first.0);
        assert_eq!(branch.fold.state.memory.changes.capacity(), first.1);
        assert!(branch.fold.state.memory.changes.is_empty());
        let second = branch.with_events(&program, |run| {
            continuation_tests::assert_provenance(&book, run);
            (
                run.histories.records.as_ptr(),
                run.histories.records.capacity(),
                run.histories.changes().count(),
            )
        });
        assert_eq!(first, second);
        assert_eq!(
            Arc::as_ptr(branch.fold.state.run.histories.parent.as_ref().unwrap()),
            parent
        );
    }
    #[test]
    fn recognition_ids_and_history_survive_shared_prefix_and_repeated_branches() {
        let source = "use std\nbase USD\npurpose design : income\n  law income\n    on flow\n    count amount as receipts\nentity me\n  books accrual\naccount checking : bank\nopening 2026-01-01\n  checking 1000 USD\n2026-01-02 ann owes me 300 USD #design ^i1\n2026-01-20 ann -> checking 100 USD ^pay\n2026-01-25 ^pay returned\n2026-02-01 ann -> checking 50 USD #design\n2026-02-15 ^i1 waived \"not collected\"\n";
        let book = crate::compile(vec![Source::new("recognition.ax", source)]);
        let at = day("2026-01-15");
        let until = day("2026-03-01");
        let mut continuation = Continuation::new(&book, at, until, &[]);
        let mut worker = continuation.clone();
        let full = evaluate(&book, until);
        assert!(!full.has_errors(), "{:?}", full.diagnostics);
        let expected = super::continuation_tests::observable(&full);
        assert_eq!(
            continuation.with_events(&[], super::continuation_tests::observable),
            expected
        );
        assert_eq!(
            worker.with_events(&[], super::continuation_tests::observable),
            expected
        );
        assert_eq!(
            worker.with_events(&[], super::continuation_tests::observable),
            expected
        );
    }
}

#[cfg(test)]
mod fungibility_tests {
    use super::*;
    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }
    const PRESENT: &str = include_str!("../tests/fixtures/fungible-zero-present.ax");
    const ABSENT: &str = include_str!("../tests/fixtures/fungible-zero-absent.ax");
    const EXHAUSTED: &str = include_str!("../tests/fixtures/fungible-zero-exhausted.ax");
    #[test]
    fn canonical_row_layout() {
        assert_eq!(size_of::<Cash>(), 20);
        assert_eq!(size_of::<Position>(), 52);
        assert_eq!(size_of::<ParcelMetadata>(), 2);
        assert_eq!(size_of::<SourceRef>(), 8);
        assert_eq!(size_of::<Posting>(), 172);
        assert_eq!(size_of::<PostingCause>(), 20);
        println!(
            "Cash={} PlainBasis={} Position={} Posting={} Claim={} ClaimIssue={} Payment={} PaymentMark={} Undo={} Take={} ParcelState={}",
            size_of::<Cash>(),
            size_of::<PlainBasis>(),
            size_of::<Position>(),
            size_of::<Posting>(),
            size_of::<Claim>(),
            size_of::<ClaimIssue>(),
            size_of::<Payment>(),
            size_of::<PaymentMark>(),
            size_of::<Undo>(),
            size_of::<Take>(),
            size_of::<ParcelState>()
        );
    }
    #[test]
    fn ordinary_cash_leaves_all_parcel_columns_unallocated() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            "account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> savings 25 USD\n",
        )]);
        let run = evaluate(&book, day("2026-01-31"));
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        assert!(
            run.positions
                .iter()
                .all(|p| matches!(p.contents, Contents::Cash(Some(_))))
        );
        let p = &run.parcels;
        assert_eq!(
            [
                p.position.capacity(),
                p.quantity.capacity(),
                p.basis.capacity(),
                p.acquired.capacity(),
                p.held_since.capacity(),
                p.metadata.capacity(),
                p.origin.capacity(),
                p.provenance.capacity(),
                p.claim.capacity(),
                p.tie.capacity(),
                p.next.capacity(),
                p.prev.capacity()
            ],
            [0; 12]
        );
    }
    #[test]
    fn historically_present_zero_preserves_rounding_position_on_promotion() {
        for (source, expected) in [
            (PRESENT, Money::ZERO),
            (ABSENT, Money::new(1, 2)),
            (EXHAUSTED, Money::new(1, 2)),
        ] {
            let book = crate::compile(vec![Source::new("book.ax", source)]);
            let run = evaluate(&book, day("2026-01-31"));
            assert!(!run.has_errors(), "{:?}", run.diagnostics);
            let old = run
                .lots()
                .find(|lot| lot.acquired == day("2026-01-03"))
                .unwrap();
            assert_eq!(old.quantity, Money::new(1, 2));
            assert_eq!(old.basis, expected);
            assert_eq!(
                run.lots().map(|lot| lot.basis).sum::<Money>(),
                Money::new(2, 2)
            );
        }
    }
    #[test]
    fn continuation_restores_promotion_and_zero_presence_for_each_branch() {
        for source in [PRESENT, ABSENT, EXHAUSTED] {
            let book = crate::compile(vec![Source::new("book.ax", source)]);
            let split = book.events.partition_point(|e| e.day <= day("2026-01-02"));
            let mut future: Vec<_> = book.events[split..].to_vec();
            let selected = Selection::all(&book).prefix(split);
            let observable = |run: &Run| continuation_tests::checked(&book, run);
            let mut branch =
                Continuation::selected(selected, day("2026-01-02"), day("2026-01-31"), &future);
            for cents in [2, 5, 2] {
                future[1].quantity.as_mut().unwrap().value = Money::new(cents, 2);
                let expected = evaluate_selected(selected, day("2026-01-31"), &future, true);
                let actual = branch.with_events(&future, observable);
                assert_eq!(actual, observable(&expected));
            }
        }
    }
    #[test]
    fn scalar_selectors_preserve_epoch_identity_under_every_policy() {
        for policy in ["fifo", "lifo", "hifo", "exact", "prorata"] {
            for (selector, expected) in [
                ("", 90),
                ("1970", 90),
                ("1970-01-01", 90),
                ("2026", 90),
                ("missing", 90),
            ] {
                let text = format!(
                    "account cash : bank\n  select {policy}\nopening 2026-01-01\n  cash 100 USD\n2026-01-02 cash [{selector}] -> vendor 10 USD\n"
                );
                let book = crate::compile(vec![Source::new("book.ax", text)]);
                let run = evaluate(&book, day("2026-01-31"));
                assert!(!run.has_errors(), "{:?}", run.diagnostics);
                assert_eq!(run.positions[0].balance, Money::from(expected));
                assert_eq!(run.plain_cash(0), Money::from(expected));
                assert!(run.parcels.quantity.is_empty());
            }
        }
    }
}

#[cfg(test)]
mod computed_source_tests {
    use super::*;

    #[test]
    fn a_derived_motion_preserves_its_concrete_amount_when_reusing_a_source_anchor() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            "account checking\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> vendor 25% of checking.balance\n",
        )]);
        let source = book
            .events
            .iter()
            .find(|e| e.action == Action::Transfer)
            .unwrap();
        let mut planned = source.clone();
        planned.day = "2026-01-03".parse().unwrap();
        planned.mode = Mode::Planned;
        planned.quantity = Some(Quantity::new(Money::from(10), book.base));
        planned.cause = Some(source.anchor);
        let run = evaluate_events(&book, planned.day, &[planned], true);
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        assert_eq!(
            run.balance(book.names.get("checking").unwrap(), book.base, run.at),
            Money::from(65)
        );
    }
}

#[cfg(test)]
mod limits_tests {
    use super::*;
    #[test]
    fn limit_witnesses_include_shortfalls_and_survive_worker_reuse() {
        let source = "commodity ABC : security\naccount checking : bank\n  law ceiling\n    on out\n    warn total(out, month) <= 100 USD\nopening 2026-01-01\n  checking 100 ABC basis 100 USD\n2026-01-01 ABC = 1 USD\n2026-01-02 checking -> vendor 10 ABC\n2026-01-03 checking -> 260 ABC\n  -> vendor 20 ABC\n  -> other 240 ABC\n2026-02-01 checking -> vendor 20 ABC\n";
        let book = crate::compile(vec![Source::new("limits.ax", source)]);
        let at = "2026-01-02".parse().unwrap();
        let until = "2026-02-02".parse().unwrap();
        let full = evaluate(&book, until);
        assert_eq!(full.limits.len(), 2);
        assert_eq!(
            full.limits
                .values()
                .map(|read| read.comparison.counted.value)
                .collect::<Vec<_>>(),
            [Money::from(270), Money::from(20)]
        );
        let expected = format!("{:?}", full.limits);
        let mut prefix = Continuation::new(&book, at, until, &[]);
        let mut worker = prefix.clone();
        assert_eq!(
            prefix.with_events(&[], |run| format!("{:?}", run.limits)),
            expected
        );
        assert_eq!(
            worker.with_events(&[], |run| format!("{:?}", run.limits)),
            expected
        );
        assert_eq!(
            worker.with_events(&[], |run| format!("{:?}", run.limits)),
            expected
        );
    }
    #[test]
    fn a_worker_keeps_the_normalized_same_day_witness() {
        let book = crate::compile(vec![Source::new(
            "limits-fx.ax",
            include_str!("../tests/fixtures/limits-fx.ax"),
        )]);
        let at = "2026-01-01".parse().unwrap();
        let until = "2026-01-31".parse().unwrap();
        let expected = format!("{:?}", evaluate(&book, until).limits);
        let mut prefix = Continuation::new(&book, at, until, &[]);
        let mut worker = prefix.clone();
        for _ in 0..2 {
            assert_eq!(
                worker.with_events(&[], |run| {
                    assert_eq!(
                        run.limits.values().next().unwrap().comparison.counted.value,
                        Money::from(3)
                    );
                    format!("{:?}", run.limits)
                }),
                expected
            );
        }
        assert_eq!(
            prefix.with_events(&[], |run| format!("{:?}", run.limits)),
            expected
        );
    }
}

#[cfg(test)]
mod temporal_budget_tests {
    use super::*;
    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }
    #[test]
    fn budget_witnesses_keep_shortfalls_and_survive_reused_forecast_paths() {
        let source = "base USD\ncommodity ABC : security\naccount checking : bank\npurpose planned-meals : spending\nbudget planned-meals 100 USD monthly\nopening 2026-01-01\n  checking 100 ABC basis 100 USD\n2026-01-01 ABC = 1 USD\n2026-01-02 checking -> vendor 10 ABC #planned-meals\n2026-01-03 checking -> 260 ABC #planned-meals\n  -> vendor 20 ABC\n  -> other 240 ABC\n2026-02-01 checking -> vendor 20 ABC #planned-meals\n";
        let book = crate::compile(vec![Source::new("budget-rollback.ax", source)]);
        let until = day("2026-02-02");
        let full = evaluate(&book, until);
        assert_eq!(
            full.limits
                .values()
                .map(|read| read.comparison.counted.value)
                .collect::<Vec<_>>(),
            [Money::from(270), Money::from(20)]
        );
        let expected = format!("{:?}", full.limits);
        let mut prefix = Continuation::new(&book, day("2026-01-02"), until, &[]);
        let mut worker = prefix.clone();
        for branch in [&mut prefix, &mut worker] {
            for _ in 0..2 {
                assert_eq!(
                    branch.with_events(&[], |run| format!("{:?}", run.limits)),
                    expected
                );
            }
        }
    }
    #[test]
    fn a_new_earlier_observation_uses_the_sound_budget_replay_boundary() {
        let book = crate::compile(vec![Source::new(
            "budget-branch.ax",
            "base USD\naccount checking\nentity merchant\npurpose planned-meals : spending\nbudget planned-meals 100 USD monthly carries\n2026-02-01 checking -> merchant 20 USD #planned-meals\n",
        )]);
        let mut earlier = book.events[0].clone();
        earlier.day = day("2026-01-01");
        earlier.anchor = Anchor([19; 16]);
        let expected = evaluate_events(
            &book,
            day("2026-02-28"),
            std::slice::from_ref(&earlier),
            true,
        );
        let mut prefix = Continuation::new(&book, day("2026-01-31"), day("2026-02-28"), &[]);
        for _ in 0..2 {
            assert_eq!(
                prefix.with_events(std::slice::from_ref(&earlier), |run| format!(
                    "{:?}",
                    run.limits
                )),
                format!("{:?}", expected.limits)
            );
        }
    }
    #[test]
    fn a_cold_worker_reaches_future_support_from_its_first_additional_motion() {
        let book = crate::compile(vec![Source::new(
            "budget-cold-branch.ax",
            "base USD\naccount checking\nentity merchant\npurpose planned-meals : spending\nbudget planned-meals 100 USD monthly\n",
        )]);
        let mut event = Event::at(
            day("2026-01-05"),
            book.names.get("checking").unwrap(),
            Action::Transfer,
            Location::default(),
            Anchor([23; 16]),
        );
        event.to = book.names.get("merchant").unwrap();
        event.attribution.purpose = book
            .names
            .get_in(Namespace::Purpose, "planned-meals")
            .unwrap();
        event.quantity = Some(Quantity::new(Money::from(180), book.base));
        event.covers = Some((day("2026-02-01"), day("2026-02-28")));
        let additional = [event];
        let until = day("2026-02-01");
        let expected = evaluate_events(&book, until, &additional, true);
        assert_eq!(expected.limits.len(), 2);
        let expected = continuation_tests::observable(&expected);
        let mut worker = Continuation::new(&book, day("2026-01-01"), until, &[]);
        for _ in 0..2 {
            assert_eq!(
                worker.with_events(&additional, continuation_tests::observable),
                expected
            );
        }
    }
    #[test]
    fn a_branch_quote_invalidates_only_the_derived_read_and_rolls_back() {
        let book = crate::compile(vec![Source::new(
            "budget-fx-branch.ax",
            "base USD\naccount checking\nentity merchant\npurpose planned-meals : spending\nbudget planned-meals 100 USD monthly\nopening 2026-01-01\n  checking 100 EUR basis 100 USD\n2026-01-01 EUR = 1 USD\n2026-01-02 checking -> merchant 10 EUR #planned-meals\n",
        )]);
        let mut price = Event::at(
            day("2026-01-02"),
            book.names.get("EUR").unwrap(),
            Action::Price,
            Location::default(),
            Anchor([41; 16]),
        );
        price.quantity = Some(Quantity::new(Money::from(2), book.base));
        let mut motion = book
            .events
            .iter()
            .find(|event| event.action == Action::Transfer)
            .unwrap()
            .clone();
        motion.day = day("2026-01-03");
        motion.anchor = Anchor([42; 16]);
        motion.quantity.as_mut().unwrap().value = Money::from(5);
        let additional = [price, motion];
        let until = day("2026-01-31");
        let expected = evaluate_events(&book, until, &additional, true);
        assert_eq!(
            expected
                .limits
                .values()
                .next()
                .unwrap()
                .comparison
                .counted
                .value,
            Money::from(30)
        );
        let expected = continuation_tests::observable(&expected);
        let mut worker = Continuation::new(&book, day("2026-01-02"), until, &[]);
        for _ in 0..20 {
            assert_eq!(
                worker.with_events(&additional, continuation_tests::observable),
                expected
            );
        }
    }
}

#[cfg(test)]
mod available_tests;

#[cfg(test)]
mod future_check_tests {
    use super::*;
    #[test]
    fn future_window_reporting_rewinds_with_the_captured_subscription() {
        let book = crate::compile(vec![Source::new(
            "reporting.ax",
            "base USD\nentity merchant\nentity treasury\naccount checking\n  ceiling 200 USD\n  law cap\n    on out\n    let captured = 1 USD\n    count captured as once\n    require value(total(out, month), USD) <= self.ceiling else owe captured to treasury as failure\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 360 USD for 2026-02-01..2026-03-31\n2026-02-10 checking now ceiling 100 USD\n2026-02-12 checking now ceiling 200 USD\n2026-02-15 checking now ceiling 100 USD\n",
        )]);
        let until = "2026-03-01".parse().unwrap();
        let expected = continuation_tests::observable(&evaluate(&book, until));
        let mut worker = Continuation::new(&book, "2026-01-31".parse().unwrap(), until, &[]);
        for _ in 0..20 {
            assert_eq!(
                worker.with_events(&[], continuation_tests::observable),
                expected
            );
        }
    }
    #[test]
    fn unused_and_short_circuited_clocks_do_not_create_subscriptions() {
        for steps in [
            "    warn true or self.ceiling > 0 USD\n",
            "    let ignored = self.ceiling\n    warn true\n",
        ] {
            let source = format!(
                "base USD\nentity merchant\naccount checking\n  ceiling if month == 2 then 100 USD else 200 USD\n  law cap\n    on out\n{steps}opening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD\n"
            );
            let book = crate::compile(vec![Source::new("unused.ax", source)]);
            assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
            let prefix = Continuation::new(
                &book,
                "2026-01-31".parse().unwrap(),
                "2026-02-15".parse().unwrap(),
                &[],
            );
            assert!(prefix.fold.state.memory.agenda.reaching.is_empty());
        }
    }
    #[test]
    fn forecast_workers_share_and_restore_captured_check_subscriptions() {
        let book = crate::compile(vec![Source::new(
            "reach.ax",
            "base USD\naccount checking\nentity merchant\nentity treasury\npurpose fee : spending\n  law cap\n    on flow\n    let ceiling = 100 USD\n    count 1 USD as once\n    require value(total(month), USD) <= ceiling else owe 1 USD to treasury as failed\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> merchant 180 USD #fee for 2026-02\n",
        )]);
        let start = "2026-01-31".parse().unwrap();
        let until = "2026-02-02".parse().unwrap();
        let prefix = Continuation::new(&book, start, until, &[]);
        assert_eq!(prefix.fold.state.memory.agenda.reaching.len(), 1);
        let mut worker = prefix.clone();
        assert!(Arc::ptr_eq(
            prefix
                .fold
                .state
                .memory
                .agenda
                .reaching
                .first_key_value()
                .unwrap()
                .1,
            worker
                .fold
                .state
                .memory
                .agenda
                .reaching
                .first_key_value()
                .unwrap()
                .1
        ));
        let expected = continuation_tests::observable(&evaluate(&book, until));
        for _ in 0..20 {
            assert_eq!(
                worker.with_events(&[], continuation_tests::observable),
                expected
            );
            assert_eq!(worker.fold.state.memory.agenda.reaching.len(), 1);
            let (key, read) = worker
                .fold
                .state
                .memory
                .agenda
                .reaching
                .first_key_value()
                .unwrap();
            assert!(
                worker
                    .fold
                    .state
                    .memory
                    .agenda
                    .equivalent_check(*key, read)
                    .is_some()
            );
        }
    }
}

impl ExecutionState {
    fn save_position(&mut self, i: usize) {
        self.memory
            .undo
            .push(Undo::Position(i, self.run.positions[i].clone()));
    }
    fn record(&mut self, p: usize, day: Day, origin: HistoryOrigin) {
        self.memory.changes.push(HistoryRecord {
            series: Series::position(p),
            previous: NO_RECORD,
            step: Step {
                day,
                value: self.run.positions[p].balance,
                origin,
            },
        });
    }
    fn record_claim(&mut self, index: usize, day: Day, origin: HistoryOrigin) {
        self.memory.changes.push(HistoryRecord {
            series: Series::claim(index),
            previous: NO_RECORD,
            step: Step {
                day,
                value: self.run.claims[index].remaining(&self.run),
                origin,
            },
        });
    }
    fn restore_claim(
        &mut self,
        book: &Book,
        id: ClaimId,
        amount: Money,
        basis: Option<Money>,
        day: Day,
        origin: HistoryOrigin,
    ) -> Result<(), Fault> {
        let i = self.run.claims[id.0].parcel.index();
        let p = self.run.parcels.position[i] as usize;
        if self.run.parcels.quantity[i].is_zero() {
            self.run
                .parcels
                .revive(&mut self.run.positions, i, &mut self.memory.undo);
        } else {
            self.memory
                .undo
                .push(Undo::Parcel(i, self.run.parcels.state(i)));
        }
        let sign = if self.run.positions[p].key.place.is_debt(book) {
            -Money::ONE
        } else {
            Money::ONE
        };
        self.run.parcels.quantity[i] = self.run.parcels.quantity[i]
            .checked_add(amount * sign)
            .ok_or_else(Fault::overflow)?;
        if let Some(basis) = basis {
            self.run.parcels.basis[i] = self.run.parcels.basis[i]
                .checked_add(basis * sign)
                .ok_or_else(Fault::overflow)?;
        } else {
            self.run.parcels.metadata[i].status =
                if self.run.parcels.metadata[i].status.wash_matched() {
                    ParcelStatus::UnknownMatched
                } else {
                    ParcelStatus::Unknown
                };
        }
        self.save_position(p);
        self.run.positions[p].balance = self.run.positions[p]
            .balance
            .checked_add(amount * sign)
            .ok_or_else(Fault::overflow)?;
        self.record(p, day, origin);
        self.record_claim(id.0, day, origin);
        Ok(())
    }
    fn reverse_settlements(
        &mut self,
        book: &Book,
        original: PostId,
        day: Day,
        posting: PostId,
        from: Place,
        to: Place,
    ) -> Result<(Money, Money), Fault> {
        let mut restored = (Money::ZERO, Money::ZERO);
        let mut net = BTreeMap::<ClaimId, (Money, Option<Money>)>::new();
        let payment = self.run.postings[original.0].payment();
        for settlement in self.run.settlements.iter().filter(|s| {
            let post = s.posting(&self.run);
            s.posting.0 < posting.0
                && if let Some(payment) = payment {
                    post.payment() == Some(payment)
                } else {
                    s.posting == original
                        || matches!(post.cause, PostingCause::Reversed(id) if id.get() as usize - 1 == original.0)
                }
                && !(post.from.is_claim(book) && !post.from.is_debt(book))
        }) {
            let value = net
                .entry(settlement.claim)
                .or_insert((Money::ZERO, Some(Money::ZERO)));
            value.0 = value
                .0
                .checked_add(settlement.amount)
                .ok_or_else(Fault::overflow)?;
            value.1 = value
                .1
                .zip(settlement.basis)
                .map(|(left, right)| left.checked_add(right).ok_or_else(Fault::overflow))
                .transpose()?;
        }
        for (claim, (amount, basis)) in net {
            if amount <= Money::ZERO {
                continue;
            }
            let remaining = self.run.claims[claim.0]
                .remaining(&self.run)
                .checked_add(amount)
                .ok_or_else(Fault::overflow)?;
            if remaining > self.run.claims[claim.0].source.amount.value {
                return Err(Fault::new(
                    Code::Assertion,
                    "return would reopen more than the original claim",
                ));
            }
            let place = self.run.claims[claim.0].place(&self.run);
            if place == from {
                restored.0 = restored.0.checked_add(amount).ok_or_else(Fault::overflow)?;
            }
            if place == to {
                restored.1 = restored.1.checked_add(amount).ok_or_else(Fault::overflow)?;
            }
            self.restore_claim(
                book,
                claim,
                amount,
                basis,
                day,
                HistoryOrigin::Posting(posting.0),
            )?;
            self.run.settlements.push(Settlement {
                claim,
                posting,
                amount: -amount,
                basis: basis.map(|basis| -basis),
            });
        }
        Ok(restored)
    }
    fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            blocked: self.memory.blocked,
            watches: self
                .memory
                .watches
                .as_ref()
                .map(|history| history.state.lock().unwrap().mark()),
            undo: self.memory.undo.len(),
            purpose: self
                .memory
                .purpose
                .as_ref()
                .map_or(0, purpose::Totals::mark),
            agenda: self.memory.agenda.next,
            reach_order: self.memory.agenda.reach_order,
            positions: self.run.positions.len(),
            parcels: self.run.parcels.quantity.len(),
            source_instances: self.run.source_instances.len(),
            amount_details: self.run.amount_details.len(),
            postings: self.run.postings.len(),
            statements: self.run.statements.len(),
            realizations: self.run.realizations.len(),
            adjustments: self.run.adjustments.len(),
            claims: self.run.claims.len(),
            payments: self.run.payments.len(),
            effects: self.run.effects.len(),
            settlements: self.run.settlements.len(),
            written_off: self.run.written_off.len(),
            changes: self.memory.changes.len(),
            diagnostics: self.run.diagnostics.len(),
            kept: self.run.kept.len(),
            omitted_inputs: self.run.omitted_inputs.len(),
            asset_parts: self.run.asset_parts.len(),
            consumptions: self.run.consumptions.len(),
        }
    }
    fn rollback(&mut self, mark: Checkpoint) {
        self.memory.blocked = mark.blocked;
        if let Some(history) = &self.memory.watches {
            history
                .state
                .lock()
                .unwrap()
                .rollback(mark.watches.unwrap());
        }
        if let Some(purpose) = &self.memory.purpose {
            purpose.rollback(mark.purpose);
        }
        self.memory.agenda.next = mark.agenda;
        self.memory.agenda.reach_order = mark.reach_order;
        for undo in self.memory.undo.drain(mark.undo..).rev() {
            match undo {
                Undo::Reach(key, previous) => {
                    self.memory.agenda.replace_check(key, previous);
                }
                Undo::Limit(key, previous) => {
                    if let Some(previous) = previous {
                        self.run.limits.insert(key, previous);
                    } else {
                        self.run.limits.remove(&key);
                    }
                }
                Undo::Position(i, p) => self.run.positions[i] = p,
                Undo::Parcel(i, p) => self.run.parcels.restore(i, p),
                Undo::RestoreFree(i) => self.run.parcels.free.push(i),
                Undo::RemoveFree => {
                    self.run.parcels.free.pop();
                }
                Undo::Payment(i, state) => self.run.payments[i].restore(state),
                Undo::Rate(key, index) => {
                    if let Some(values) = self.run.rates.get_mut(&key) {
                        values.remove(index);
                        if values.is_empty() {
                            self.run.rates.remove(&key);
                        }
                    }
                }
                Undo::Loan(name, value) => {
                    if let Some(value) = value {
                        self.run.loans.insert(name, value);
                    } else {
                        self.run.loans.remove(&name);
                    }
                }
                Undo::Stream(index, value) => self.memory.progress[index] = value,
                Undo::AssetPart(index, value) => self.run.asset_parts[index] = value,
                Undo::Tally(key, value) => {
                    if let Some(value) = value {
                        self.run.tallies.insert(key, value);
                    } else {
                        self.run.tallies.remove(&key);
                    }
                }
                Undo::Carry(key, value) => {
                    if let Some(value) = value {
                        self.run.pending_carries.insert(key, value);
                    } else {
                        self.run.pending_carries.remove(&key);
                    }
                }
                Undo::Check(key, value) => {
                    if let Some(value) = value {
                        self.memory.checks.insert(key, value);
                    } else {
                        self.memory.checks.remove(&key);
                    }
                }
            }
        }
        self.run.positions.truncate(mark.positions);
        self.run.index.retain(|_, i| *i < mark.positions);
        self.run.parcels.truncate(mark.parcels);
        self.run.postings.truncate(mark.postings);
        self.run.source_instances.truncate(mark.source_instances);
        self.memory
            .occurrences
            .retain(|_, id| id.index() < mark.source_instances);
        self.run.amount_details.truncate(mark.amount_details);
        self.run.statements.truncate(mark.statements);
        self.run.realizations.truncate(mark.realizations);
        self.run.adjustments.truncate(mark.adjustments);
        self.run.claims.truncate(mark.claims);
        self.run.payments.truncate(mark.payments);
        self.run.effects.truncate(mark.effects);
        self.run.settlements.truncate(mark.settlements);
        self.run.written_off.truncate(mark.written_off);
        self.memory.changes.truncate(mark.changes);
        self.run.diagnostics.truncate(mark.diagnostics);
        self.run.kept.truncate(mark.kept);
        self.run.omitted_inputs.truncate(mark.omitted_inputs);
        self.run.asset_parts.truncate(mark.asset_parts);
        self.run.consumptions.truncate(mark.consumptions);
    }
    fn freeze(&mut self, control: impl axiom_syntax::Control + Copy) {
        debug_assert!(
            self.memory
                .changes
                .iter()
                .filter(|r| r.series.0 & 1 == 0)
                .map(|r| r.step.day)
                .is_sorted(),
            "canonical position changes follow the dated agenda"
        );
        let positions = self.run.positions.len();
        let count = positions + self.run.claims.len();
        let history = &mut self.run.histories;
        history.positions = positions;
        history.offsets.clear();
        history.offsets.resize(count + 1, 0);
        self.memory.cursors.clear();
        self.memory.cursors.resize(count, NO_RECORD);
        // Changes for each logical series are chronological. Link every raw
        // record, while counting just the distinct end-of-day lookup slots.
        for index in 0..self.memory.changes.len() {
            if control.cancelled() {
                return;
            }
            let record = self.memory.changes[index];
            let row = record.series.row(positions);
            let previous = self.memory.cursors[row];
            if previous == NO_RECORD || self.memory.changes[previous].step.day != record.step.day {
                history.offsets[row + 1] += 1;
            }
            self.memory.changes[index].previous = previous;
            self.memory.cursors[row] = index;
        }
        for i in 1..history.offsets.len() {
            if control.cancelled() {
                return;
            }
            history.offsets[i] += history.offsets[i - 1];
        }
        self.memory
            .cursors
            .copy_from_slice(&history.offsets[..count]);
        history.daily.resize(history.offsets[count], 0);
        for (index, record) in self.memory.changes.iter().enumerate() {
            if control.cancelled() {
                return;
            }
            let row = record.series.row(positions);
            let same_day = record.previous != NO_RECORD
                && self.memory.changes[record.previous].step.day == record.step.day;
            if !same_day {
                self.memory.cursors[row] += 1;
            }
            history.daily[self.memory.cursors[row] - 1] = index;
        }
        // The only retained Step array is the chronological tape itself.
        history.records = std::mem::take(&mut self.memory.changes);
    }
    fn seal(&mut self) {
        let parent = Arc::new(std::mem::take(&mut self.run.histories));
        self.run.histories.parent = Some(parent);
        self.run.postings.seal();
        if !self.run.source_instances.is_empty() {
            self.run.source_instances.seal();
        }
        if !self.run.amount_details.is_empty() {
            self.run.amount_details.seal();
        }
        self.run.statements.seal();
        self.run.realizations.seal();
        self.run.adjustments.seal();
        self.run.effects.seal();
        self.run.settlements.seal();
        self.run.written_off.seal();
        self.run.kept.seal();
        self.run.consumptions.seal();
        if let Some(history) = &self.memory.watches {
            history.state.lock().unwrap().seal();
        }
        self.memory.changes.clear();
        self.memory.undo.clear();
        if let Some(purpose) = &self.memory.purpose {
            purpose.seal();
        }
    }
    fn trim_scratch(&mut self) {
        self.memory.candidates = Vec::new();
        self.memory.cursors = Vec::new();
        self.memory.machine = laws::RuleMachine::default();
        if self.memory.undo.is_empty() {
            self.memory.undo = Vec::new();
        }
    }
}

impl<'b, C: axiom_syntax::Control + Copy> Continuation<'b, C> {
    fn capture_controlled<'a>(
        selected: Selection<'b>,
        start: Day,
        at: Day,
        additional: impl EventProgram<'a>,
        closed: bool,
        plans: bool,
        control: C,
    ) -> Result<Self, axiom_syntax::Cancelled> {
        control.checkpoint()?;
        let book = selected.book();
        let sources = additional.control_sources();
        let (mut fold, resolved) =
            prepare_controlled(book, selected, at, sources, Some(start), plans, control);
        control.checkpoint()?;
        let prepared_diagnostics = fold.state.run.diagnostics.len();
        let authored = selected;
        let split = authored.partition_point(|event| event.day <= start);
        let change_capacity = authored
            .len()
            .saturating_sub(split)
            .saturating_add(sources.len())
            .saturating_mul(2);
        if let Some(program) = &resolved {
            fold.advance_open(program.iter_range(0..split), start, plans, false, None);
        } else {
            fold.advance_open(authored.iter_range(0..split), start, plans, false, None);
        }
        control.checkpoint()?;
        if closed {
            fold.close_through(start, true);
            fold.sample_watches_through(start);
        }
        control.checkpoint()?;
        fold.freeze();
        control.checkpoint()?;
        fold.state.seal();
        let mark = fold.checkpoint();
        Ok(Self {
            fold,
            resolved,
            split,
            mark,
            change_capacity,
            through: start,
            prepared_diagnostics,
        })
    }
}

impl ExecutionState {
    fn rewind(&mut self, mark: Checkpoint) {
        self.memory.changes = std::mem::take(&mut self.run.histories.records);
        self.rollback(mark);
        self.run.histories.offsets.clear();
        self.run.histories.daily.clear();
    }
}

mod completed;
pub(crate) use completed::{CachedExecution, Completed};

impl ExecutionState {
    /// Keep the original shared journals; a saved closing tail is already
    /// owned by this fork and rewinds to its new checkpoint without resealing.
    fn branch_boundary(&mut self) {
        if !self.run.histories.records.is_empty() {
            let parent = Arc::new(std::mem::take(&mut self.run.histories));
            self.run.histories.parent = Some(parent);
        }
        self.memory.changes.clear();
        self.memory.undo.clear();
        if let Some(purpose) = &self.memory.purpose {
            purpose.commit();
        }
        self.trim_scratch();
    }
}

/// Witness preparation needs no financial output buffers. A cold fallback may
/// still execute this state, growing its ordinary vectors as required.
enum ExecutionCapacity {
    Run(Option<Day>),
    Preparation,
}
