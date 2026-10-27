//! Compiled clause identity and runtime transaction identity are separate.
//! Templates are borrowed; dynamic instances retain only causal metadata.
use crate::flow::Part;
use crate::{Anchor, Book, Code, Codes, Contract, Event, Rule, RuleStep, StreamId, Sym};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;
mod bindings;
mod materialize;
#[cfg(test)]
mod ranges_tests;
pub use bindings::{AuthoredId, SourceIndex, TouchKey};

/// The existing writer's 96-bit digest prefix, without a rendered map key.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct BankId(u128);
impl From<blake3::Hash> for BankId {
    fn from(hash: blake3::Hash) -> Self {
        let mut bytes = [0; 16];
        bytes[4..].copy_from_slice(&hash.as_bytes()[..12]);
        Self(u128::from_be_bytes(bytes))
    }
}
impl std::fmt::Display for BankId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "^bank/{:024x}", self.0)
    }
}
impl std::str::FromStr for BankId {
    type Err = &'static str;
    fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
        let hex = text
            .strip_prefix("^bank/")
            .ok_or("not a generated bank ID")?;
        if hex.len() != 24 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err("not a canonical 96-bit bank ID");
        }
        u128::from_str_radix(hex, 16)
            .map(Self)
            .map_err(|_| "invalid bank ID")
    }
}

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
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct RuleStepId(u32);
impl RuleStepId {
    pub(crate) fn new(index: usize) -> Result<Self, Code> {
        Ok(Self(index.try_into().map_err(|_| Code::Overflow)?))
    }
    pub fn index(self) -> usize {
        self.0 as usize
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct SourceSiteId(NonZeroU32);
impl SourceSiteId {
    pub(crate) fn new(index: usize) -> Result<Self, Code> {
        let value = u32::try_from(index)
            .ok()
            .and_then(|index| index.checked_add(1))
            .and_then(NonZeroU32::new)
            .ok_or(Code::Overflow)?;
        Ok(Self(value))
    }
    pub fn index(self) -> usize {
        self.0.get() as usize - 1
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct SourceInstanceId(NonZeroU32);
impl SourceInstanceId {
    pub(crate) fn new(index: usize) -> Result<Self, Code> {
        let value = u32::try_from(index)
            .ok()
            .and_then(|index| index.checked_add(1))
            .and_then(NonZeroU32::new)
            .ok_or(Code::Overflow)?;
        Ok(Self(value))
    }
    pub fn index(self) -> usize {
        self.0.get() as usize - 1
    }
}
/// A checked address of a primary part in one actual invocation.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct SourceLeafId(NonZeroU32);
impl SourceLeafId {
    pub(crate) fn part(group: SourceInstanceId, part: PartId, stride: usize) -> Option<Self> {
        if part.index() >= stride {
            return None;
        }
        Self::new(
            group
                .index()
                .checked_mul(stride)?
                .checked_add(part.index())?,
        )
    }
    pub(crate) fn new(index: usize) -> Option<Self> {
        u32::try_from(index)
            .ok()?
            .checked_add(1)
            .and_then(NonZeroU32::new)
            .map(Self)
    }
    pub fn index(self) -> usize {
        self.0.get() as usize - 1
    }
}
#[derive(
    Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize,
)]
pub enum SourceRef {
    #[default]
    Plain,
    Compiled(SourceSiteId),
    Instance(SourceInstanceId),
    Claim(NonZeroU32),
    /// Exact resolved metadata of an accepted motion; its plan source never
    /// points back to a Posting, so this resource edge is acyclic.
    Posting(NonZeroU32),
    /// Authored local codes; the actual header owns the remaining metadata.
    Part(SourceLeafId),
    /// Forecasts deliberately erase local codes, independently of header codes.
    PartWithoutLocalCodes(SourceLeafId),
}
impl SourceRef {
    pub(crate) fn posting(index: usize) -> Result<Self, Code> {
        let id = u32::try_from(index)
            .ok()
            .and_then(|index| index.checked_add(1))
            .and_then(NonZeroU32::new)
            .ok_or(Code::Overflow)?;
        Ok(Self::Posting(id))
    }
    pub(crate) fn claim(index: usize) -> Result<Self, Code> {
        let id = u32::try_from(index)
            .ok()
            .and_then(|index| index.checked_add(1))
            .and_then(NonZeroU32::new)
            .ok_or(Code::Overflow)?;
        Ok(Self::Claim(id))
    }
}
/// A binding recipe lives on a draft/resolved Event, not on a financial row.
/// Its retained Event cost is measured alongside the final SourceRef cost.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub enum SourceUse {
    #[default]
    Unspecified,
    Compiled(SourceSiteId),
    Bound {
        site: Option<SourceSiteId>,
        parent: SourceRef,
    },
    Projected {
        site: SourceSiteId,
        header: SourceSiteId,
    },
    Instance(SourceInstanceId),
    Claim(NonZeroU32),
    Part(SourceLeafId),
    PartWithoutLocalCodes(SourceLeafId),
}
impl SourceUse {
    pub fn compiled(site: SourceSiteId) -> Self {
        Self::Compiled(site)
    }
    pub fn part(site: Option<SourceSiteId>, parent: SourceRef) -> Self {
        Self::Bound { site, parent }
    }
    pub fn projected(site: SourceSiteId, header: SourceSiteId) -> Self {
        Self::Projected { site, header }
    }
    pub fn reference(self) -> SourceRef {
        match self {
            Self::Unspecified => SourceRef::Plain,
            Self::Compiled(site) => SourceRef::Compiled(site),
            Self::Bound { site, .. } => site.map_or(SourceRef::Plain, SourceRef::Compiled),
            Self::Projected { site, .. } => SourceRef::Compiled(site),
            Self::Instance(id) => SourceRef::Instance(id),
            Self::Claim(id) => SourceRef::Claim(id),
            Self::Part(id) => SourceRef::Part(id),
            Self::PartWithoutLocalCodes(id) => SourceRef::PartWithoutLocalCodes(id),
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct SourceInstance {
    pub site: Option<SourceSiteId>,
    pub anchor: Anchor,
    pub day: crate::Day,
    pub parent: SourceRef,
    pub codes: Codes,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceSite {
    Event(EventId),
    Part {
        parent: Option<SourceSiteId>,
        part: PartId,
    },
    RuleStep(RuleStepId),
    Stream(StreamId),
}
#[derive(Clone, Copy, Debug)]
pub enum TemplateHeader<'a> {
    Event(&'a Event),
    RuleStep {
        rule: &'a Rule,
        step: &'a RuleStep,
    },
    Stream {
        contract: &'a Contract,
        stream: &'a crate::model::Stream,
    },
}
#[derive(Clone, Copy, Debug)]
pub enum SourceTemplate<'a> {
    Event(&'a Event),
    Part {
        site: Option<SourceSiteId>,
        header: TemplateHeader<'a>,
        part: &'a Part,
    },
    RuleStep {
        rule: &'a Rule,
        step: &'a RuleStep,
    },
    Stream {
        contract: &'a Contract,
        stream: &'a crate::model::Stream,
    },
}
#[derive(Clone, Copy, Debug, Default)]
pub struct SourceCodes<'a> {
    pub header: &'a [Sym],
    pub local: &'a [Sym],
}
impl<'a> SourceCodes<'a> {
    pub fn iter(self) -> impl Iterator<Item = &'a Sym> {
        self.header.iter().chain(self.local)
    }
    pub fn contains(&self, code: &Sym) -> bool {
        self.header.contains(code) || self.local.contains(code)
    }
    pub fn is_empty(&self) -> bool {
        self.header.is_empty() && self.local.is_empty()
    }
}
/// Borrowed acquisition metadata. Aliases describe the source; whether a lot
/// actually carries those codes is a separate parcel property.
#[derive(Clone, Copy, Debug)]
pub struct SourceMetadata<'a> {
    pub attribution: crate::Attribution,
    pub due: Option<crate::Day>,
    pub covers: Option<(crate::Day, crate::Day)>,
    pub codes: SourceCodes<'a>,
    pub location: crate::Location,
}
impl<'a> SourceTemplate<'a> {
    /// Classification retained by this compiled source. A runtime derive which
    /// inherits a dynamically selected Focus still belongs to its actual parent.
    pub fn purposed(self) -> Option<crate::Purposed> {
        match self {
            Self::Event(event) => event.attribution.purposed(event.purpose_from),
            Self::Part { part, .. } => part.attribution.purposed(part.purpose_from),
            Self::Stream { stream, .. } => stream
                .header
                .attribution
                .purposed(stream.header.purpose_from),
            Self::RuleStep { step, .. } => match &step.kind {
                crate::Instruction::Derive(flow) if flow.purpose != Sym(0) => {
                    Some(crate::Purposed {
                        purpose: flow.purpose,
                        object: flow.object,
                        provenance: crate::PurposeFrom::Written,
                    })
                }
                _ => None, // An inherited purpose belongs to the actual parent.
            },
        }
    }
    pub fn metadata(self) -> Option<SourceMetadata<'a>> {
        let (attribution, due, covers, location) = match self {
            Self::Event(event) => (event.attribution, event.due, event.covers, event.location),
            Self::Part {
                header: TemplateHeader::Event(header),
                part,
                ..
            } => (
                crate::Attribution {
                    owner: header.attribution.owner,
                    purpose: part.attribution.purpose,
                    object: part.attribution.object,
                    payee: if part.attribution.payee == Sym(0) {
                        header.attribution.payee
                    } else {
                        part.attribution.payee
                    },
                    description: part.attribution.description,
                },
                part.due,
                part.covers,
                part.location,
            ),
            _ => return None,
        };
        Some(SourceMetadata {
            attribution,
            due,
            covers,
            codes: self.codes(),
            location,
        })
    }

    pub fn projected_source(self) -> Option<SourceUse> {
        match self {
            Self::Event(event) => {
                let SourceRef::Compiled(site) = event.source.reference() else {
                    return None;
                };
                Some(SourceUse::projected(site, site))
            }
            Self::Part {
                header: TemplateHeader::Event(header),
                site,
                ..
            } => {
                let SourceRef::Compiled(header) = header.source.reference() else {
                    return None;
                };
                Some(SourceUse::projected(site?, header))
            }
            _ => None,
        }
    }
    pub fn codes(self) -> SourceCodes<'a> {
        match self {
            Self::Event(event) => SourceCodes {
                header: &event.codes,
                local: &[],
            },
            Self::Part { header, part, .. } => SourceCodes {
                header: match header {
                    TemplateHeader::Event(event) => &event.codes,
                    _ => &[],
                },
                local: &part.codes,
            },
            Self::RuleStep { .. } | Self::Stream { .. } => SourceCodes::default(),
        }
    }
}
impl Book {
    fn part_source_start(&self) -> usize {
        self.source_parts.start as usize
    }
    fn source_count(&self) -> usize {
        self.source_parts.end as usize
    }
    /// Derive source descriptions from the borrowed canonical arenas, in their
    /// original Event/Stream/RuleStep/Part order, without allocating a table.
    pub fn source_sites(&self) -> impl ExactSizeIterator<Item = SourceSite> + '_ {
        (0..self.source_count()).map(|index| {
            self.source_site(
                SourceSiteId::new(index).expect("compiled source range fits its identity"),
            )
            .unwrap()
        })
    }
    /// Borrow primary source data through a small description returned by value.
    pub fn source_site(&self, site: SourceSiteId) -> Option<SourceSite> {
        let index = site.index();
        if index >= self.source_count() {
            return None;
        }
        if index < self.events.len() {
            return Some(SourceSite::Event(EventId::new(index).ok()?));
        }
        let stream = index - self.events.len();
        if stream < self.promises.streams.len() {
            return Some(SourceSite::Stream(StreamId(stream.try_into().ok()?)));
        }
        let parts = self.part_source_start();
        if index < parts {
            let step = index.checked_sub(self.events.len() + self.promises.streams.len())?;
            self.steps.get(step)?;
            return Some(SourceSite::RuleStep(RuleStepId::new(step).ok()?));
        }
        let part = PartId::new(index.checked_sub(parts)?).ok()?;
        let parent = self.parts.get(part.index())?.source_parent;
        Some(SourceSite::Part { part, parent })
    }
    /// The compiled source identity of a canonical part at this primary index.
    pub fn part_source(&self, index: usize) -> Option<SourceSiteId> {
        self.parts.get(index)?;
        let site = self.part_source_start().checked_add(index)?;
        (site < self.source_count())
            .then(|| SourceSiteId::new(site).ok())
            .flatten()
    }
    pub fn source_template(&self, site: SourceSiteId) -> Option<SourceTemplate<'_>> {
        Some(match self.source_site(site)? {
            SourceSite::Event(event) => SourceTemplate::Event(self.events.get(event.index())?),
            SourceSite::Stream(id) => {
                let stream = self.stream(id);
                SourceTemplate::Stream {
                    contract: self.stream_contract(stream),
                    stream,
                }
            }
            SourceSite::RuleStep(id) => {
                let (rule, step) = self.step(id)?;
                SourceTemplate::RuleStep { rule, step }
            }
            SourceSite::Part { parent, part } => SourceTemplate::Part {
                site: Some(site),
                header: self.source_header(parent?)?,
                part: self.parts.get(part.index())?,
            },
        })
    }
    fn source_header(&self, mut site: SourceSiteId) -> Option<TemplateHeader<'_>> {
        for _ in 0..self.source_count() {
            return match self.source_site(site)? {
                SourceSite::Event(event) => {
                    Some(TemplateHeader::Event(self.events.get(event.index())?))
                }
                SourceSite::Stream(id) => {
                    let stream = self.stream(id);
                    Some(TemplateHeader::Stream {
                        contract: self.stream_contract(stream),
                        stream,
                    })
                }
                SourceSite::RuleStep(id) => {
                    let (rule, step) = self.step(id)?;
                    Some(TemplateHeader::RuleStep { rule, step })
                }
                SourceSite::Part { parent, .. } => {
                    site = parent?;
                    continue;
                }
            };
        }
        None
    }
    pub fn step_source(&self, step: RuleStepId) -> Option<SourceSiteId> {
        self.steps.get(step.index())?;
        if self.source_count() == 0 {
            return None;
        }
        SourceSiteId::new(
            self.events
                .len()
                .checked_add(self.promises.streams.len())?
                .checked_add(step.index())?,
        )
        .ok()
    }
    pub fn rule_source(&self, rule: usize, step: usize) -> Option<SourceSiteId> {
        self.step_source(self.rules.get(rule)?.step_id(step)?)
    }
    pub fn stream_source(&self, stream: StreamId) -> Option<SourceSiteId> {
        self.promises.streams.get(stream.index())?;
        SourceSiteId::new(self.events.len().checked_add(stream.index())?).ok()
    }
}

pub(crate) fn compile(book: &mut Book) -> Result<(), Code> {
    let count = [
        book.events.len(),
        book.parts.len(),
        book.promises.streams.len(),
        book.steps.len(),
    ]
    .into_iter()
    .try_fold(0_usize, |sum, size| sum.checked_add(size))
    .ok_or(Code::Overflow)?;
    SourceSiteId::new(count)?;
    book.source_parts = 0..0;
    for part in &mut book.parts {
        part.source_parent = None;
    }

    for (index, event) in book.events.iter_mut().enumerate() {
        let site = SourceSiteId::new(index)?;
        event.source = SourceUse::compiled(site);
        let body = match event.action {
            crate::Action::Compound(flow) | crate::Action::ClaimItems(flow) => Some(flow),
            crate::Action::Keep => book
                .promises
                .written(event.anchor)
                .and_then(|written| written.body)
                .map(|body| body.index()),
            _ => None,
        };
        if let Some(flow) = body {
            for part in book.flows[flow as usize].parts.clone() {
                book.parts[part].source_parent = Some(site);
            }
        }
    }
    for (index, stream) in book.promises.streams.iter().enumerate() {
        let site = SourceSiteId::new(book.events.len() + index)?;
        if let Some(flow) = stream.body {
            for part in book.flows[flow.index() as usize].parts.clone() {
                book.parts[part].source_parent = Some(site);
            }
        }
    }
    for (index, rule) in book.rules.iter().enumerate() {
        if !rule.steps.is_empty() {
            u32::try_from(index).map_err(|_| Code::Overflow)?;
        }
    }
    let next = book.events.len() + book.promises.streams.len() + book.steps.len();
    book.source_parts = next.try_into().map_err(|_| Code::Overflow)?
        ..count.try_into().map_err(|_| Code::Overflow)?;

    Ok(())
}

/// One actual written source clause. Idle contract templates never appear here.
#[derive(Clone, Copy)]
pub struct AuthoredSource<'a> {
    pub part_site: Option<SourceSiteId>,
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
    /// Static flow declarations differ from the runtime expansion of a keep.
    /// Its inherited template clauses retain their codes and control identity,
    /// but only written body clauses enter source-context indexes.
    pub fn is_flow_declaration(self, book: &Book) -> bool {
        match self.header.action {
            crate::Action::Keep => {
                if book.promises.get(self.header.from).is_some_and(|contract| {
                    contract
                        .loan
                        .as_ref()
                        .is_some_and(|loan| loan.originated == self.header.day)
                }) {
                    return self.part.is_none();
                }
                self.part.is_some_and(|(id, _)| {
                    book.promises
                        .written(self.header.anchor)
                        .is_some_and(|written| {
                            written.body.is_some() && id.index() >= written.template_end as usize
                        })
                })
            }
            crate::Action::Transfer
            | crate::Action::Exchange
            | crate::Action::Claim
            | crate::Action::ClaimItems(_)
            | crate::Action::Compound(_)
            | crate::Action::Opening
            | crate::Action::Acquire => true,
            _ => false,
        }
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
    pub(crate) fn early_source(self, book: &Book) -> std::borrow::Cow<'a, crate::Event> {
        let Some((_, part)) = self.part else {
            return std::borrow::Cow::Borrowed(self.header);
        };
        let quantity = match part.amount {
            crate::flow::Amount::Exact(q) => Some(q),
            _ => None,
        };
        let mut event = crate::flow::Bound {
            site: self.part_site,
            part: Some(part),
            quantity: quantity.unwrap_or(crate::Quantity::new(crate::Money::ZERO, crate::Sym(0))),
            received: None,
            from: part.from,
            to: part.to,
        }
        .event(self.header, book);
        event.quantity = quantity;
        if matches!(part.amount, crate::flow::Amount::Hole(_)) {
            event.unknown.insert(crate::QuantitySlot::Main);
        }
        std::borrow::Cow::Owned(event)
    }
}
impl crate::Book {
    pub(crate) fn authored_body(&self, header: &crate::Event) -> Option<usize> {
        match header.action {
            crate::Action::Compound(id) | crate::Action::ClaimItems(id) => Some(id as usize),
            crate::Action::Keep => self.promises.get(header.from).and_then(|contract| {
                let crate::Keeps::Occurrence { stream, .. } = self.keeps(contract, header.day)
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
        }
    }

    pub(crate) fn event_sources<'a>(
        &'a self,
        event: EventId,
        header: &'a crate::Event,
    ) -> impl Iterator<Item = AuthoredSource<'a>> {
        let body = self.authored_body(header);
        let parts = body.map_or(0..0, |id| self.flows[id].parts.clone());
        std::iter::once(AuthoredSource {
            part_site: None,
            event,
            header,
            part: None,
        })
        .chain(parts.map(move |index| AuthoredSource {
            part_site: self.part_source(index),
            event,
            header,
            part: Some((
                PartId::new(index).expect("compiled part index fits its checked identity"),
                &self.parts[index],
            )),
        }))
    }

    /// Canonical event indexes are assigned after sort. Both provenance and
    /// lifecycle classification consume these same borrowed source clauses.
    pub fn authored_sources(&self) -> impl Iterator<Item = AuthoredSource<'_>> {
        self.events
            .iter()
            .enumerate()
            .flat_map(move |(index, header)| {
                let event =
                    EventId::new(index).expect("compiled event index fits its checked identity");
                self.event_sources(event, header)
            })
    }
}
