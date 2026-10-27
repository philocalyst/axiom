//! A link names one earlier compiled transaction, independently of cash,
//! recognition, carried codes and payment/claim matching.
use crate::provenance::{AuthoredId, SourceRef, SourceSiteId, SourceTemplate, SourceUse};
use crate::{Book, Code, Diagnostic, EventId, Location, Sym};
use axiom_syntax::{Cancelled, Control};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Against {
    pub source: SourceSiteId,
    pub target: EventId,
    /// The exact authored code token, shared with the canonical reference tape.
    pub location: Location,
}
pub(crate) struct Written {
    pub owner: Location,
    pub location: Location,
    pub name: Sym,
}
#[derive(Clone, Copy)]
enum Carrier {
    Unique(EventId),
    Ambiguous(EventId, EventId),
}
impl Book {
    pub fn against(&self) -> &[Against] {
        &self.against
    }
    pub fn against_at(&self, at: Location) -> Option<&Against> {
        self.against.iter().find(|link| {
            link.location.file == at.file && link.location.span.contains(at.span.start)
        })
    }
    pub fn against_source(&self, source: SourceSiteId) -> Option<&Against> {
        let index = self.against.partition_point(|link| link.source < source);
        self.against.get(index).filter(|link| link.source == source)
    }
}

fn unresolve(references: &mut [crate::Reference], location: Location) {
    if let Some(reference) = references.iter_mut().find(|r| r.location == location)
        && let Some(name) = reference.symbol()
    {
        reference.target = crate::ReferenceTarget::Unresolved(name);
    }
}

/// Resolution uses chronological authored order, not the ledger's execution
/// phases. The temporary carrier index is discarded after this one pass.
pub(crate) fn resolve(
    book: &mut Book,
    written: Vec<Written>,
    control: &impl Control,
) -> Result<Vec<Resolved>, Cancelled> {
    if written.is_empty() {
        return Ok(Vec::new());
    }
    let mut sites = BTreeMap::new();
    for source in book.authored_sources() {
        control.checkpoint()?;
        if source.part.is_some() && !source.is_flow_declaration(book) {
            continue; // An inherited template clause has no authored journal day.
        }
        let location = source
            .part
            .map_or(source.header.location, |(_, p)| p.location);
        sites.insert((location.file, location.span.start), source.id());
    }
    let mut clauses = BTreeMap::<EventId, Vec<(AuthoredId, Written)>>::new();
    for clause in written {
        control.checkpoint()?;
        if let Some(&source) = sites.get(&(clause.owner.file, clause.owner.span.start)) {
            clauses
                .entry(source.event)
                .or_default()
                .push((source, clause));
        } else {
            unresolve(&mut book.references, clause.location);
            if !book.diagnostics.iter().any(|d| {
                d.severity == crate::Severity::Error
                    && d.location.file == clause.owner.file
                    && clause.owner.span.start <= d.location.span.start
                    && d.location.span.end <= clause.owner.span.end
            }) {
                book.diagnostics.push(Diagnostic::error(
                    Code::Unsupported,
                    clause.location,
                    "against belongs to a dated flow or measure, not a schedule or derived clause",
                ));
            }
        }
    }
    let mut events: Vec<_> = (0..book.events.len()).collect();
    events.sort_unstable_by_key(|&index| {
        let event = &book.events[index];
        (event.day, event.location.file, event.location.span.start)
    });
    let mut carriers = BTreeMap::<Sym, Carrier>::new();
    let mut resolved = Vec::new();
    let mut rejected = Vec::new();
    for index in events {
        control.checkpoint()?;
        let event = EventId::new(index).expect("source compilation checked event indexes");
        let header = &book.events[index];
        // Linking can reject a child after Flow.valid was fixed at lowering.
        let mut valid = !book.event_sources(event, header).any(|source| {
            let location = source
                .part
                .map_or(header.location, |(_, part)| part.location);
            book.diagnostics.iter().any(|d| {
                d.severity == crate::Severity::Error
                    && d.location.file == location.file
                    && location.span.start <= d.location.span.start
                    && d.location.span.end <= location.span.end
            })
        });
        valid &= book
            .authored_body(header)
            .is_none_or(|id| book.flows[id].valid);
        let mut links = Vec::new();
        let written = clauses.remove(&event).unwrap_or_default();
        let has_link = !written.is_empty();
        for (source, clause) in written {
            control.checkpoint()?;
            match carriers.get(&clause.name).copied() {
                Some(Carrier::Unique(target)) => links.push(Resolved {
                    source,
                    target,
                    location: clause.location,
                }),
                carrier => {
                    valid = false;
                    unresolve(&mut book.references, clause.location);
                    let mut error = Diagnostic::error(
                        if carrier.is_some() {
                            Code::AmbiguousName
                        } else {
                            Code::UnknownName
                        },
                        clause.location,
                        if carrier.is_some() {
                            "against code identifies more than one earlier transaction"
                        } else {
                            "against code has no earlier transaction"
                        },
                    );
                    if let Some(Carrier::Ambiguous(first, second)) = carrier {
                        error.related.extend([
                            book.events[first.index()].location,
                            book.events[second.index()].location,
                        ]);
                    }
                    book.diagnostics.push(error);
                }
            }
        }
        if !valid {
            if has_link {
                for link in links {
                    control.checkpoint()?;
                    unresolve(&mut book.references, link.location);
                }
                rejected.push(index);
            }
            continue;
        }
        resolved.extend(links);
        // A measure may use a link but never introduces a transaction carrier.
        if matches!(header.action, crate::Action::Measure(_)) {
            continue;
        }
        for code in book
            .event_sources(event, header)
            .flat_map(|source| source.codes().iter().copied())
        {
            carriers
                .entry(code)
                .and_modify(|carrier| {
                    if let Carrier::Unique(first) = *carrier
                        && first != event
                    {
                        *carrier = Carrier::Ambiguous(first, event);
                    }
                })
                .or_insert(Carrier::Unique(event));
        }
    }
    // Invalid whole transactions never enter the financial prefix. Stable
    // source IDs are assigned only after removing these rejected records.
    rejected.sort_unstable();
    let removed_parts = reject(book, &rejected);
    let remap = |event: EventId| {
        EventId::new(event.index() - rejected.partition_point(|&index| index < event.index()))
            .expect("removing rows cannot overflow event indexes")
    };
    for link in &mut resolved {
        link.source.event = remap(link.source.event);
        link.source.part = link.source.part.map(|part| {
            crate::PartId::new(lower(part.index(), &removed_parts))
                .expect("removing rows cannot overflow part indexes")
        });
        link.target = remap(link.target);
    }
    Ok(resolved)
}

fn lower(index: usize, removed: &[usize]) -> usize {
    index - removed.partition_point(|&gone| gone < index)
}
fn retain<T>(rows: &mut Vec<T>, removed: &[usize]) {
    let mut index = 0;
    rows.retain(|_| {
        let keep = removed.binary_search(&index).is_err();
        index += 1;
        keep
    });
}
/// Drop only arenas owned by rejected source transactions. A written keep's
/// selected stream template is shared; only its explicit body/input values go.
fn reject(book: &mut Book, events: &[usize]) -> Vec<usize> {
    if events.is_empty() {
        return Vec::new();
    }
    let anchors: std::collections::BTreeSet<_> =
        events.iter().map(|&i| book.events[i].anchor).collect();
    let mut flows: std::collections::BTreeSet<usize> = events
        .iter()
        .filter_map(|&i| match book.events[i].action {
            crate::Action::Compound(id) | crate::Action::ClaimItems(id) => Some(id as usize),
            _ => None,
        })
        .collect();
    let mut values = Vec::new();
    for written in &book.promises.written {
        if anchors.contains(&written.anchor) {
            flows.extend(written.body.map(|id| id.index() as usize));
            values.extend(written.values.clone().map(|i| i as usize));
        }
    }
    values.sort_unstable();
    let flows: Vec<_> = flows.into_iter().collect();
    let mut parts: Vec<_> = flows
        .iter()
        .flat_map(|&i| book.flows[i].parts.clone())
        .collect();
    parts.sort_unstable();
    parts.dedup();
    let flow = |id: crate::FlowId| crate::FlowId::new(lower(id.index() as usize, &flows) as u32);
    for (index, event) in book.events.iter_mut().enumerate() {
        if events.binary_search(&index).is_ok() {
            continue;
        }
        match &mut event.action {
            crate::Action::Compound(id) | crate::Action::ClaimItems(id) => {
                *id = lower(*id as usize, &flows) as u32
            }
            _ => {}
        }
    }
    for stream in &mut book.promises.streams {
        stream.body = stream.body.map(flow);
    }
    book.promises
        .written
        .retain(|written| !anchors.contains(&written.anchor));
    for written in &mut book.promises.written {
        written.body = written.body.map(flow);
        written.template_end = lower(written.template_end as usize, &parts) as u32;
        written.values = lower(written.values.start as usize, &values) as u32
            ..lower(written.values.end as usize, &values) as u32;
    }
    for flow in &mut book.flows {
        flow.parts = lower(flow.parts.start, &parts)..lower(flow.parts.end, &parts);
    }
    retain(&mut book.events, events);
    retain(&mut book.flows, &flows);
    retain(&mut book.parts, &parts);
    retain(&mut book.promises.values, &values);
    book.computed_amounts
        .retain(|operand| !anchors.contains(&operand.anchor));
    parts
}

pub(crate) struct Resolved {
    source: AuthoredId,
    target: EventId,
    location: Location,
}
pub(crate) fn finish(book: &mut Book, resolved: Vec<Resolved>) {
    book.against = resolved
        .into_iter()
        .map(|link| Against {
            source: link
                .source
                .part
                .and_then(|part| book.part_source(part.index()))
                .unwrap_or_else(|| {
                    SourceSiteId::new(link.source.event.index())
                        .expect("canonical source compilation checked event indexes")
                }),
            target: link.target,
            location: link.location,
        })
        .collect();
    book.against.sort_unstable_by_key(|link| link.source);
}

impl Book {
    /// A named/item group retains its header flow even if balancing makes it
    /// zero. A leg group has no independent header flow. Discount items do not
    /// introduce a separately classified flow.
    pub fn transaction_purpose(&self, target: EventId) -> Option<crate::Purposed> {
        let header = self.events.get(target.index())?;
        let body = self.authored_body(header).map(|id| &self.flows[id]);
        let mut agreed = None;
        for source in self.event_sources(target, header) {
            if source.part.is_none() && body.is_some_and(|flow| flow.has_legs)
                || source
                    .part
                    .is_some_and(|(_, part)| part.role == crate::flow::Role::Discount)
            {
                continue;
            }
            let purpose = source.template().purposed().or_else(|| {
                if source.part.is_some() || header.action != crate::Action::Keep {
                    return None;
                }
                let contract = self.promises.get(header.from)?;
                let crate::Keeps::Occurrence { stream, .. } = self.keeps(contract, header.day)
                else {
                    return None;
                };
                let stream = self.stream(stream);
                stream
                    .header
                    .attribution
                    .purposed(stream.header.purpose_from)
            });
            let Some(found) = purpose else { continue };
            if agreed.is_some_and(|prior| prior != found) {
                return None;
            }
            agreed = Some(found);
        }
        agreed
    }
    fn template_against(&self, source: SourceTemplate<'_>) -> Option<&Against> {
        let site = match source {
            SourceTemplate::Event(event) => match event.source {
                SourceUse::Compiled(site) => Some(site),
                _ => None,
            },
            SourceTemplate::Part { site, .. } => site,
            _ => None,
        }?;
        self.against_source(site)
    }
}
impl crate::ledger::Run {
    /// Borrow a source's explicit link, then its actual invocation header's
    /// link. A conflicting child target falls back to its own ordinary purpose,
    /// rather than silently retrying the parent's different target.
    pub fn reimbursed_purpose(&self, book: &Book, source: SourceRef) -> Option<crate::Purposed> {
        if book.against.is_empty() {
            return None;
        }
        let mut source = source;
        for _ in 0..self
            .source_instances
            .len()
            .saturating_add(book.source_sites().len())
            .saturating_add(2)
        {
            let template = self.source_template(book, source)?;
            if let Some(link) = book.template_against(template) {
                return book.transaction_purpose(link.target);
            }
            source = match template {
                SourceTemplate::Part { .. } => self.source_group(book, source),
                SourceTemplate::Stream { .. } => match source {
                    SourceRef::Instance(id) => self.source_instances.get(id.index())?.parent,
                    _ => return None,
                },
                SourceTemplate::Event(_) | SourceTemplate::RuleStep { .. } => return None,
            };
        }
        None
    }
}
