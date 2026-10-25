//! Compiled clause identity and runtime transaction identity are separate.
//! Templates are borrowed; dynamic instances retain only causal metadata.
use crate::flow::Part;
use crate::{Anchor, Book, Code, Codes, Contract, Event, Rule, RuleStep, StreamId, Sym};
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;
mod bindings;
mod materialize;
pub use bindings::{AuthoredId, SourceIndex, TouchKey};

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
        }
    }
}
#[derive(Clone, Debug, Serialize)]
pub struct SourceInstance {
    pub site: Option<SourceSiteId>,
    pub anchor: Anchor,
    pub day: crate::Day,
    pub parent: SourceRef,
    pub group: SourceRef,
    pub codes: Codes,
}
#[derive(Clone, Copy, Debug)]
pub enum SourceSite {
    Event(EventId),
    Part {
        parent: Option<SourceSiteId>,
        part: PartId,
    },
    RuleStep {
        rule: u32,
        step: u32,
    },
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
    pub fn metadata(self) -> Option<SourceMetadata<'a>> {
        let (attribution, due, covers, location) = match self {
            Self::Event(event) => (event.attribution, event.due, event.covers, event.location),
            Self::Part {
                header: TemplateHeader::Event(header),
                part,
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
                part,
            } => {
                let SourceRef::Compiled(header) = header.source.reference() else {
                    return None;
                };
                Some(SourceUse::projected(part.source?, header))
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
            Self::Part { header, part } => SourceCodes {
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
    pub fn source_site(&self, site: SourceSiteId) -> Option<&SourceSite> {
        self.source_sites.get(site.index())
    }
    pub fn source_template(&self, site: SourceSiteId) -> Option<SourceTemplate<'_>> {
        Some(match *self.source_site(site)? {
            SourceSite::Event(event) => SourceTemplate::Event(self.events.get(event.index())?),
            SourceSite::Stream(id) => {
                let stream = self.stream(id);
                SourceTemplate::Stream {
                    contract: self.stream_contract(stream),
                    stream,
                }
            }
            SourceSite::RuleStep { rule, step } => {
                let rule = self.rules.get(rule as usize)?;
                SourceTemplate::RuleStep {
                    rule,
                    step: rule.steps.get(step as usize)?,
                }
            }
            SourceSite::Part { parent, part } => SourceTemplate::Part {
                header: self.source_header(parent?)?,
                part: self.parts.get(part.index())?,
            },
        })
    }
    fn source_header(&self, mut site: SourceSiteId) -> Option<TemplateHeader<'_>> {
        for _ in 0..self.source_sites.len() {
            return match *self.source_site(site)? {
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
                SourceSite::RuleStep { rule, step } => {
                    let rule = self.rules.get(rule as usize)?;
                    Some(TemplateHeader::RuleStep {
                        rule,
                        step: rule.steps.get(step as usize)?,
                    })
                }
                SourceSite::Part { parent, .. } => {
                    site = parent?;
                    continue;
                }
            };
        }
        None
    }
    pub fn rule_source(&self, rule: usize, step: usize) -> Option<SourceSiteId> {
        let rule = self.rules.get(rule)?;
        if step >= rule.steps.len() {
            return None;
        }
        SourceSiteId::new(rule.source?.index().checked_add(step)?).ok()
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
    ]
    .into_iter()
    .chain(book.rules.iter().map(|rule| rule.steps.len()))
    .try_fold(0_usize, |sum, size| sum.checked_add(size))
    .ok_or(Code::Overflow)?;
    SourceSiteId::new(count)?;
    let mut sites = Vec::with_capacity(count);
    let mut parents = vec![None; book.parts.len()];
    let push = |sites: &mut Vec<SourceSite>, site| -> Result<SourceSiteId, Code> {
        let id = SourceSiteId::new(sites.len())?;
        sites.push(site);
        Ok(id)
    };
    for (index, event) in book.events.iter_mut().enumerate() {
        let site = push(&mut sites, SourceSite::Event(EventId::new(index)?))?;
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
                parents[part] = Some(site);
            }
        }
    }
    for (index, stream) in book.promises.streams.iter().enumerate() {
        let id = StreamId(index.try_into().map_err(|_| Code::Overflow)?);
        let site = push(&mut sites, SourceSite::Stream(id))?;
        if let Some(flow) = stream.body {
            for part in book.flows[flow.index() as usize].parts.clone() {
                parents[part] = Some(site);
            }
        }
    }
    for (rule_index, rule) in book.rules.iter_mut().enumerate() {
        rule.source = None;
        for step in 0..rule.steps.len() {
            let site = push(
                &mut sites,
                SourceSite::RuleStep {
                    rule: rule_index.try_into().map_err(|_| Code::Overflow)?,
                    step: step.try_into().map_err(|_| Code::Overflow)?,
                },
            )?;
            rule.source.get_or_insert(site);
        }
    }
    for (index, part) in book.parts.iter_mut().enumerate() {
        part.source = Some(push(
            &mut sites,
            SourceSite::Part {
                parent: parents[index],
                part: PartId::new(index)?,
            },
        )?);
    }
    book.source_sites = sites;
    Ok(())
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
            | crate::Action::Opening => true,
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
