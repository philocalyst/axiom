use super::*;
use crate::{
    Action, Location, Money, Quantity, Source, Sym,
    flow::{Amount, Flow, Part, Role},
};
fn book(text: &str) -> Book {
    let book = crate::compile(vec![Source::new("book.ax", text)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    book
}
#[test]
fn empty_rules_do_not_capture_the_next_rules_or_parts_source_sites() {
    let book = book(
        "base USD\naccount checking : bank\nentity client\ncontract fee with client\n  100 USD monthly on 1 into checking\n  from 2026-01-01\ncontract other with client\n  20 USD yearly on 1 into checking\n  from 2026-01-01\nopening 2026-01-01\n  checking 0 USD\nlaw empty-before\n  on in\nlaw first\n  on in\n  count 1 USD as first-line\nlaw empty-between\n  on in\nlaw second\n  on in\n  count 2 USD as second-line\n  count 3 USD as third-line\nlaw empty-after\n  on in\n",
    );
    assert_eq!(book.events.len(), 1);
    assert_eq!(book.promises.streams.len(), 2);
    assert_eq!(
        book.rules.iter().map(|r| r.steps.len()).collect::<Vec<_>>(),
        [0, 1, 0, 2, 0]
    );
    for i in [0, 2, 4] {
        assert_eq!(book.rule_source(i, 0), None);
    }
    let expected = [
        SourceSite::Event(EventId::new(0).unwrap()),
        SourceSite::Stream(StreamId(0)),
        SourceSite::Stream(StreamId(1)),
        SourceSite::RuleStep(book.rules[1].step_id(0).unwrap()),
        SourceSite::RuleStep(book.rules[3].step_id(0).unwrap()),
        SourceSite::RuleStep(book.rules[3].step_id(1).unwrap()),
    ];
    assert_eq!(book.source_sites().collect::<Vec<_>>(), expected);
    for (rule, step, index, text) in [
        (1, 0, 3, "count 1 USD as first-line"),
        (3, 0, 4, "count 2 USD as second-line"),
        (3, 1, 5, "count 3 USD as third-line"),
    ] {
        let id = book.rule_source(rule, step).unwrap();
        assert_eq!(id.index(), index);
        let Some(SourceTemplate::RuleStep {
            rule: actual,
            step: instruction,
        }) = book.source_template(id)
        else {
            panic!("instruction retains its authored rule")
        };
        assert!(std::ptr::eq(actual, &book.rules[rule]));
        assert!(std::ptr::eq(instruction, &actual.steps(&book)[step]));
        let authored = &book.source(instruction.location.file).unwrap().text()
            [instruction.location.span.range()];
        assert_eq!(authored.trim(), text);
    }
    assert!(
        book.source_site(SourceSiteId::new(expected.len()).unwrap())
            .is_none()
    );
}
#[test]
fn entirely_empty_rules_have_no_fabricated_instruction_identity() {
    let book = book("law before\n  on in\nlaw middle\n  on out\nlaw after\n  on flow\n");
    assert_eq!(book.rules.len(), 3);
    assert_eq!(book.source_sites().len(), 0);
    assert!(
        book.rules
            .iter()
            .enumerate()
            .all(|(i, _)| book.rule_source(i, 0).is_none())
    );
    assert!(book.source_site(SourceSiteId::new(0).unwrap()).is_none());
}
#[test]
fn unattached_failed_body_parts_remain_described_without_a_fabricated_header() {
    // Construct the compiler's partial-body state before assigning its sites.
    let mut book = crate::compile(Vec::new());
    for _ in 0..2 {
        book.parts.push(Part::new(
            crate::Event::at(
                "2026-01-01".parse().unwrap(),
                Sym(0),
                Action::Transfer,
                Location::default(),
                Anchor::default(),
            ),
            Amount::Exact(Quantity::new(Money::ONE, book.base)),
            Role::Carve,
        ));
    }
    book.flows.push(Flow {
        parts: 0..1,
        implicit_remainder: false,
        valid: false,
        total: None,
        has_targets: false,
        has_legs: false,
    });
    super::compile(&mut book).unwrap();
    for (index, part) in book.parts.iter().enumerate() {
        let id = book.part_source(index).unwrap();
        assert_eq!(part.source_parent, None);
        assert_eq!(id.index(), index);
        assert_eq!(
            book.source_site(id),
            Some(SourceSite::Part {
                parent: None,
                part: PartId::new(index).unwrap()
            })
        );
        assert!(book.source_template(id).is_none());
    }
}
#[test]
fn inherited_and_written_keep_parts_keep_distinct_parents_after_index_warming_and_clone() {
    let book = book(
        "base USD\nentity client\naccount checking : bank\naccount reserve : bank\ncontract fee with client\n  100 USD monthly on 1 into checking\n  -> reserve 80 USD ^shared\n  from 2026-01-01\n2026-01-01 fee ^first\n2026-02-01 fee ^second\n  -> checking 10 USD ^written\n",
    );
    let shared = book.names.get("^shared").unwrap();
    let second = book.names.get("^second").unwrap();
    let header = book
        .events
        .iter()
        .find(|e| e.codes.contains(&second))
        .unwrap();
    let parts: Vec<_> = book
        .parts
        .iter()
        .enumerate()
        .filter(|(_, p)| p.codes.contains(&shared))
        .collect();
    assert_eq!(parts.len(), 2);
    assert!(matches!(
        book.source_template(book.part_source(parts[0].0).unwrap()),
        Some(SourceTemplate::Part {
            header: TemplateHeader::Stream { .. },
            ..
        })
    ));
    assert!(
        matches!(book.source_template(book.part_source(parts[1].0).unwrap()),Some(SourceTemplate::Part {header:TemplateHeader::Event(actual),..}) if std::ptr::eq(actual,header))
    );
    assert!(
        book.last_touching(crate::ledger::Place::Account(
            book.names.get("reserve").unwrap()
        ))
        .is_none()
    );
    let checking = crate::ledger::Place::Account(book.names.get("checking").unwrap());
    let written = book.last_touching(checking).unwrap().id();
    let clone = book.clone();
    assert_eq!(clone.last_touching(checking).unwrap().id(), written);
    let run = crate::evaluate(&clone, "2026-02-02".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    for posting in &run.postings {
        assert_eq!(
            run.source_day(&clone, posting.provenance),
            Some(posting.day)
        );
        let crate::ledger::PostingCause::Derived(parent) = posting.cause else {
            panic!("bound contract motion retains its occurrence header")
        };
        let leaf = match run.source_template(&clone, posting.provenance).unwrap() {
            SourceTemplate::Part { part, .. } => {
                assert_eq!(posting.location, part.location);
                part.anchor
            }
            SourceTemplate::Stream { contract, .. } => {
                assert_eq!(clone.text(contract.name), "fee");
                parent // The implicit header motion hashes the occurrence header twice.
            }
            _ => panic!("contract body retains its original stream or written part"),
        };
        let mut hash = blake3::Hasher::new();
        hash.update(&parent.0);
        hash.update(&leaf.0);
        assert_eq!(&posting.anchor.0, &hash.finalize().as_bytes()[..16]);
    }
}
