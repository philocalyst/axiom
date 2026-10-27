use axiom_kernel::{provenance::SourceTemplate, *};
fn book(body: &str) -> Book {
    let book = compile(vec![Source::new(
        "book.ax",
        format!("use std\npurpose audit-medical : spending\naccount checking : bank\n{body}"),
    )]);
    assert!(
        !book
            .diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        book.diagnostics()
    );
    book
}
fn transferred(book: &Book, recipient: &str, day: &str) -> Purposed {
    let recipient = book.names().get(recipient).unwrap();
    let event = book
        .events()
        .iter()
        .find(|event| event.to == recipient && event.day == day.parse().unwrap())
        .unwrap();
    SourceTemplate::Event(event).purposed().unwrap()
}

#[test]
fn explicit_and_inferred_equal_names_preserve_different_meanings() {
    let book = book(
        "kind audit-clinic : org\n  purpose audit-medical\nentity dentist : audit-clinic\n2026-01-02 checking -> dentist 1 USD\n2026-01-03 checking -> dentist 1 USD #audit-medical\n",
    );
    let inferred = transferred(&book, "dentist", "2026-01-02");
    let written = transferred(&book, "dentist", "2026-01-03");
    assert_eq!(
        (inferred.purpose, inferred.object),
        (written.purpose, written.object)
    );
    assert_ne!(inferred, written);
    assert_eq!(written.provenance, PurposeFrom::Written);
    assert_eq!(
        inferred.provenance,
        PurposeFrom::PartyKind(
            book.names()
                .get_in(Namespace::Kind, "audit-clinic")
                .unwrap()
        )
    );
}

#[test]
fn inherited_kind_origin_names_the_declared_kind_and_keeps_its_identity() {
    let book = book(
        "kind audit-clinic : org\n  purpose audit-medical\nkind audit-special : audit-clinic\nkind audit-other : audit-clinic\nentity first : audit-special\nentity second : audit-special\nentity third : audit-other\n2026-01-02 checking -> first 1 USD\n2026-01-02 checking -> second 1 USD\n2026-01-02 checking -> third 1 USD\n",
    );
    let first = transferred(&book, "first", "2026-01-02");
    let second = transferred(&book, "second", "2026-01-02");
    let third = transferred(&book, "third", "2026-01-02");
    assert_eq!(first, second);
    assert_ne!(first, third);
    assert_eq!(
        first.provenance,
        PurposeFrom::PartyKind(
            book.names()
                .get_in(Namespace::Kind, "audit-special")
                .unwrap()
        )
    );
}

#[test]
fn entity_and_contract_origins_retain_which_entity_and_contract() {
    let book = book(
        "entity first : org\n  purpose audit-medical\nentity second : org\n  purpose audit-medical\n2026-01-02 checking -> first 1 USD\n2026-01-02 checking -> second 1 USD\ncontract one with first\n  1 USD monthly on 2 from checking #audit-medical\n  from 2026-01-02\ncontract two with first\n  1 USD monthly on 2 from checking #audit-medical\n  from 2026-01-02\n",
    );
    let first = transferred(&book, "first", "2026-01-02");
    let second = transferred(&book, "second", "2026-01-02");
    assert_eq!(
        first.provenance,
        PurposeFrom::Entity(book.names().get("first").unwrap())
    );
    assert_ne!(first, second);
    let contracts: Vec<_> = book
        .promises()
        .iter()
        .map(|contract| {
            let (_, stream) = book.promises().streams(contract).next().unwrap();
            let purpose = stream
                .header
                .attribution
                .purposed(stream.header.purpose_from)
                .unwrap();
            assert_eq!(purpose.provenance, PurposeFrom::Contract(contract.name));
            purpose
        })
        .collect();
    assert_eq!(contracts.len(), 2);
    assert_ne!(contracts[0], contracts[1]);
}

#[test]
fn compound_children_keep_the_header_origin_through_canonical_source_views() {
    let book = book(
        "entity first\nentity second\n2026-01-02 checking -> 2 USD #audit-medical\n  -> first 1 USD\n  -> second 1 USD\n",
    );
    let parts: Vec<_> = book
        .authored_sources()
        .filter(|source| source.part.is_some())
        .map(|source| {
            let (_, part) = source.part.unwrap();
            part.attribution.purposed(part.purpose_from).unwrap()
        })
        .collect();
    assert_eq!(parts.len(), 2);
    assert_eq!(parts[0], parts[1]);
    assert_eq!(parts[0].provenance, PurposeFrom::Written);
}

#[test]
fn an_explicit_derived_clause_exposes_its_written_fact_without_extra_storage() {
    let book = book(
        "purpose audit-source : spending\n  law child\n    on flow\n    derive + 10% of amount #audit-medical\nentity first\n2026-01-02 checking -> first 10 USD #audit-source\n",
    );
    let purposes: Vec<_> = book
        .rules()
        .iter()
        .flat_map(|rule| {
            rule.steps(&book)
                .iter()
                .filter_map(|step| SourceTemplate::RuleStep { rule, step }.purposed())
        })
        .collect();
    assert_eq!(purposes.len(), 1);
    assert_eq!(purposes[0].provenance, PurposeFrom::Written);
}
