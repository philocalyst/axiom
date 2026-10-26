//! Independent source-graph checks for replay/continuation fixtures.
use super::*;
use crate::provenance::TemplateHeader;

fn location(book: &Book, at: Location) {
    let source = book
        .source(at.file)
        .expect("source location retains its authored file");
    assert!(
        source.text().get(at.span.range()).is_some(),
        "source span stays within its original bytes"
    );
}
fn site(book: &Book, id: SourceSiteId) {
    let template = book
        .source_template(id)
        .expect("source site resolves through the intact canonical arena");
    match (book.source_site(id).unwrap(), template) {
        (SourceSite::Event(index), SourceTemplate::Event(event)) => {
            assert!(std::ptr::eq(event, &book.events[index.index()]));
            assert!(matches!(event.source, SourceUse::Compiled(actual) if actual == id));
            location(book, event.location);
            for code in event.codes.iter() {
                assert!(!book.text(*code).is_empty());
            }
        }
        (
            SourceSite::Part {
                parent,
                part: index,
            },
            SourceTemplate::Part { header, part, .. },
        ) => {
            assert!(std::ptr::eq(part, &book.parts[index.index()]));
            assert_eq!(book.part_source(index.index()), Some(id));
            location(book, part.location);
            let parent = parent.expect("reachable part retains its authored header");
            match (book.source_template(parent).unwrap(), header) {
                (SourceTemplate::Event(expected), TemplateHeader::Event(actual)) => {
                    assert!(std::ptr::eq(expected, actual))
                }
                (
                    SourceTemplate::RuleStep { step: expected, .. },
                    TemplateHeader::RuleStep { step: actual, .. },
                ) => assert!(std::ptr::eq(expected, actual)),
                (
                    SourceTemplate::Stream {
                        stream: expected, ..
                    },
                    TemplateHeader::Stream { stream: actual, .. },
                ) => assert!(std::ptr::eq(expected, actual)),
                _ => panic!("part header resolves to its original declaration kind"),
            }
        }
        (
            SourceSite::RuleStep(id),
            SourceTemplate::RuleStep {
                rule: actual,
                step: actual_step,
            },
        ) => {
            assert!(actual.steps.contains(&id.index()));
            assert!(std::ptr::eq(actual_step, &book.steps[id.index()]));
        }
        (SourceSite::Stream(index), SourceTemplate::Stream { contract, stream }) => {
            assert!(std::ptr::eq(stream, book.stream(index)));
            assert!(std::ptr::eq(contract, book.stream_contract(stream)));
            location(book, contract.location);
        }
        _ => panic!("source site retains its canonical declaration kind"),
    }
}
fn reference(book: &Book, run: &Run, source: SourceRef, path: &mut Vec<SourceRef>) {
    assert!(
        !path.contains(&source),
        "source causality must be acyclic: {path:?} -> {source:?}"
    );
    path.push(source);
    match source {
        SourceRef::Plain => {}
        SourceRef::Compiled(id) => site(book, id),
        SourceRef::Instance(id) => {
            let instance = run
                .source_instances
                .get(id.index())
                .expect("runtime source instance remains addressable");
            if let Some(site_id) = instance.site {
                site(book, site_id);
            }
            reference(book, run, instance.parent, path);
            let group = run.source_group(book, source);
            if group != source {
                reference(book, run, group, path);
            }
            assert_eq!(run.source_day(book, source), Some(instance.day));
        }
        SourceRef::Part(id) | SourceRef::PartWithoutLocalCodes(id) => {
            let (group, instance, primary) = run
                .source_leaf(book, id)
                .expect("virtual source retains actual group and primary part");
            let site_id = book.part_source(primary).unwrap();
            let part = &book.parts[primary];
            site(book, site_id);
            let Some(SourceSite::Part { part: primary, .. }) = book.source_site(site_id) else {
                unreachable!()
            };
            assert!(
                run.source_body(book, instance)
                    .unwrap()
                    .contains(&primary.index()),
                "an accepted virtual source belongs to its actual invocation body"
            );
            reference(book, run, SourceRef::Instance(group), path);
            assert_eq!(run.source_day(book, source), Some(instance.day));
            let codes = run.source_codes(book, source);
            assert_eq!(codes.header, &instance.codes[..]);
            assert_eq!(
                codes.local,
                if matches!(source, SourceRef::Part(_)) {
                    &part.codes[..]
                } else {
                    &[]
                }
            );
        }
        SourceRef::Claim(id) => {
            let claim = run
                .claims
                .get(id.get() as usize - 1)
                .expect("generated source retains its claim");
            let ClaimOrigin::Generated { stream, recognized } = claim.source.origin else {
                panic!("claim-owned source retains its generated stream origin")
            };
            assert_eq!(claim.source.provenance, source);
            let site_id = book
                .stream_source(stream)
                .expect("generated claim retains its original stream site");
            site(book, site_id);
            let contract = book.stream_contract(book.stream(stream));
            let mut hash = blake3::Hasher::new();
            hash.update(&contract.anchor.0);
            hash.update(&recognized.epoch_days().to_le_bytes());
            assert_eq!(&claim.source.anchor.0, &hash.finalize().as_bytes()[..16]);
            assert_eq!(claim.source.location, contract.location);
            assert!(claim.source.codes.contains(&contract.name));
            assert_eq!(run.source_day(book, source), Some(claim.source.made));
        }
        SourceRef::Posting(id) => {
            let posting = run
                .postings
                .get(id.get() as usize - 1)
                .expect("actual source retains its posting");
            reference(book, run, posting.provenance, path);
        }
    }
    path.pop();
}
fn derived(header: Anchor, clause: Anchor) -> Anchor {
    let mut hash = blake3::Hasher::new();
    hash.update(&header.0);
    hash.update(&clause.0);
    let mut anchor = Anchor::default();
    anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
    anchor
}
fn anchor(book: &Book, run: &Run, source: SourceRef) -> Option<Anchor> {
    match source {
        SourceRef::Compiled(id) => match book.source_template(id).unwrap() {
            SourceTemplate::Event(event) => Some(event.anchor),
            SourceTemplate::Part {
                header: TemplateHeader::Event(header),
                part,
                ..
            } => Some(derived(header.anchor, part.anchor)),
            _ => None,
        },
        SourceRef::Instance(id) => Some(run.source_instances[id.index()].anchor),
        SourceRef::Part(id) | SourceRef::PartWithoutLocalCodes(id) => {
            let (_, group, primary) = run.source_leaf(book, id)?;
            Some(derived(group.anchor, book.parts[primary].anchor))
        }
        SourceRef::Claim(id) => Some(run.claims[id.get() as usize - 1].source.anchor),
        SourceRef::Posting(id) => Some(run.postings[id.get() as usize - 1].anchor),
        SourceRef::Plain => None,
    }
}
pub(super) fn assert_provenance(book: &Book, run: &Run) {
    // This also checks unexecuted future sites. A drained suffix or shifted
    // middle event fails here even if both financial paths fail identically.
    for index in 0..book.source_sites().len() {
        site(book, SourceSiteId::new(index).unwrap());
    }
    let check = |source| reference(book, run, source, &mut Vec::new());
    for (index, posting) in run.postings.iter().enumerate() {
        check(posting.provenance);
        location(book, posting.location);
        if let PostingCause::Reversed(original) = posting.cause {
            let original = original.get() as usize - 1;
            assert!(original < index, "a reversal follows its actual original");
            let original = &run.postings[original];
            assert!(matches!(original.cause, PostingCause::Derived(_)));
            assert_eq!(posting.provenance, original.provenance);
            assert_eq!(posting.amounts(run), original.amounts(run).reversed());
            assert_eq!((posting.from, posting.to), (original.to, original.from));
        }
        if !matches!(
            posting.cause,
            PostingCause::Settled(_) | PostingCause::Returned(_) | PostingCause::Reversed(_)
        ) && let Some(expected) = anchor(book, run, posting.provenance)
        {
            assert_eq!(posting.anchor, expected);
        }
        if let Some(metadata) = run
            .source_template(book, posting.provenance)
            .and_then(SourceTemplate::metadata)
        {
            assert_eq!(posting.location, metadata.location);
        }
    }
    for claim in &run.claims {
        check(claim.source.provenance);
        check(run.parcels.provenance[claim.parcel.index()]);
        location(book, claim.source.location);
        if let Some(expected) = anchor(book, run, claim.source.provenance) {
            assert_eq!(claim.source.anchor, expected);
        }
        if let Some(metadata) = run
            .source_template(book, claim.source.provenance)
            .and_then(SourceTemplate::metadata)
        {
            assert_eq!(claim.source.location, metadata.location);
        }
        assert_eq!(
            run.source_day(book, claim.source.provenance),
            Some(claim.source.made)
        );
    }
    for payment in &run.payments {
        let source = payment.event.source.reference();
        check(source);
        if let Some(expected) = anchor(book, run, source) {
            assert_eq!(payment.event.anchor, expected);
        }
        let mut expected: Vec<_> = run.source_codes(book, source).iter().copied().collect();
        expected.sort_unstable();
        expected.dedup();
        let mut actual: Vec<_> = payment.event.codes.iter().copied().collect();
        actual.sort_unstable();
        actual.dedup();
        assert_eq!(actual, expected);
        assert_eq!(
            run.source_day(book, payment.event.source.reference()),
            Some(payment.event.day)
        );
    }
    for index in run.parcels.live() {
        check(run.parcels.provenance[index]);
    }
    for index in 0..run.source_instances.len() {
        check(SourceRef::Instance(SourceInstanceId::new(index).unwrap()));
    }
    for change in run.histories.changes() {
        match change.step.origin {
            HistoryOrigin::Posting(index) => check(run.postings[index].provenance),
            HistoryOrigin::Source(anchor) => {
                assert!(
                    book.events.iter().any(|event| event.anchor == anchor)
                        || run.postings.iter().any(|posting| {
                            matches!(
                                posting.provenance,
                                SourceRef::Part(_) | SourceRef::PartWithoutLocalCodes(_)
                            ) && self::anchor(book, run, posting.provenance) == Some(anchor)
                        })
                        || run.claims.iter().any(|claim| claim.source.anchor == anchor)
                        || run
                            .source_instances
                            .iter()
                            .any(|source| source.anchor == anchor)
                        || book
                            .promises
                            .iter()
                            .any(|contract| contract.anchor == anchor),
                    "history retains an authored or generated causal anchor {anchor}"
                );
            }
        }
    }
}
