use axiom_kernel::{
    provenance::{SourceRef, SourceTemplate, TemplateHeader},
    *,
};
fn snapshot(text: &str, at: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new("main.ax", format!("use std\nbase USD\n{text}"))],
        at.parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}
#[test]
fn written_invoice_parts_borrow_header_and_local_codes_and_share_one_transaction() {
    let snapshot = snapshot(
        "entity client\npurpose work : income\n2026-01-02 client owes me ^invoice\n  100 USD #work ^first\n  50 USD #work ^second\n",
        "2026-01-03",
    );
    let book = snapshot.book();
    let run = snapshot.run();
    assert_eq!(run.claims.len(), 2);
    let mut groups = Vec::new();
    for claim in &run.claims {
        let source = run.parcels.provenance[claim.parcel.index()];
        let Some(SourceTemplate::Part {
            header: TemplateHeader::Event(header),
            part,
            ..
        }) = run.source_template(book, source)
        else {
            panic!("part must retain borrowed header and clause")
        };
        assert_eq!(header.codes.len(), 1);
        assert!(run.claim_codes(book, claim).contains(&header.codes[0]));
        assert!(!part.codes.is_empty());
        groups.push(run.source_group(book, source));
    }
    assert_eq!(groups[0], groups[1]);
    assert!(run.source_instances.is_empty());
}
#[test]
fn repeated_contract_occurrences_have_distinct_runtime_groups_and_one_template() {
    let snapshot = snapshot(
        "account checking : bank\nentity client\ncontract fee with client\n  100 USD monthly on 1 into checking\n  from 2026-01-01\n2026-01-01 fee\n2026-02-01 fee\n",
        "2026-02-02",
    );
    let book = snapshot.book();
    let run = snapshot.run();
    assert_eq!(run.postings.len(), 2);
    let sources: Vec<_> = run.postings.iter().map(|post| post.provenance).collect();
    assert!(
        sources
            .iter()
            .all(|source| matches!(source, SourceRef::Instance(_)))
    );
    assert_ne!(
        run.source_group(book, sources[0]),
        run.source_group(book, sources[1])
    );
    for source in sources {
        let Some(SourceTemplate::Stream { contract, stream }) = run.source_template(book, source)
        else {
            panic!("contract template must be borrowed")
        };
        assert_eq!(book.text(contract.name), "fee");
        assert_eq!(stream.contract, contract.name);
    }
}
#[test]
fn generated_claims_borrow_codes_from_their_stable_source_row() {
    let snapshot = snapshot(
        "account checking : bank\nentity client\ncontract fee with client\n  100 USD monthly on 1 into checking\n  from 2026-01-01\n  due 5d\nopening 2026-01-01\n  checking 0 USD\n",
        "2026-01-20",
    );
    let book = snapshot.book();
    let run = snapshot.run();
    assert_eq!(run.claims.len(), 1);
    let claim = &run.claims[0];
    assert!(matches!(
        run.parcels.provenance[claim.parcel.index()],
        SourceRef::Claim(_)
    ));
    let code = claim.source.codes[0];
    assert!(run.claim_codes(book, claim).contains(&code));
    assert!(matches!(
        run.source_template(book, claim.source.provenance),
        Some(SourceTemplate::Stream { .. })
    ));
}
#[test]
fn sorted_multi_file_events_keep_their_exact_templates() {
    let sources = vec![
        Source::new(
            "late.ax",
            "use std\nbase USD\nentity client\npurpose work : income\n2026-03-04 client owes me 30 USD #work ^late\n",
        ),
        Source::new(
            "early.ax",
            "2026-01-02 client owes me 10 USD #work ^early\n",
        ),
    ];
    let snapshot = Snapshot::new(sources, "2026-03-05".parse().unwrap());
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    for claim in &snapshot.run().claims {
        let Some(SourceTemplate::Event(event)) = snapshot
            .run()
            .source_template(snapshot.book(), claim.source.provenance)
        else {
            panic!("written claim source must resolve to its exact event")
        };
        assert_eq!(event.anchor, claim.source.anchor);
        assert_eq!(event.day, claim.source.made);
        assert_eq!(event.location, claim.source.location);
        assert_eq!(event.quantity, Some(claim.source.amount));
    }
}

#[test]
fn actual_motion_borrows_both_commodity_operands_and_keeps_deferred_source_day() {
    let snapshot = snapshot(
        "account checking : bank\naccount foreign : bank\nentity client\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking 10 USD -> foreign 8 EUR ^exchange\n2026-01-06 checking <- client (20 USD) ^pending\n2026-01-09 ^pending settled\n",
        "2026-01-10",
    );
    let book = snapshot.book();
    let run = snapshot.run();
    let motions: Vec<_> = run.motions(book).collect();
    assert_eq!(motions.len(), 2);
    assert_eq!(book.text(motions[0].posting.known_amount().unit), "USD");
    assert_eq!(book.text(motions[0].incoming().unit()), "EUR");
    assert_eq!(motions[0].incoming().known().unwrap().value, Money::from(8));
    assert_eq!(motions[1].posting.day, "2026-01-09".parse().unwrap());
    assert_eq!(motions[1].authored_day, "2026-01-06".parse().unwrap());
    assert!(
        motions[1]
            .outgoing()
            .known()
            .unwrap()
            .same_representation(motions[1].incoming().known().unwrap())
    );
}
#[test]
fn actual_motion_distinguishes_a_claim_tab_from_physical_cash_with_the_same_name() {
    let snapshot = snapshot(
        "entity client\n2026-01-02 client owes me 100 USD\n",
        "2026-01-03",
    );
    let motion = snapshot.run().motions(snapshot.book()).next().unwrap();
    assert!(matches!(
        motion.posting.from,
        axiom_kernel::ledger::Place::Account(_)
    ));
    assert!(matches!(
        motion.posting.to,
        axiom_kernel::ledger::Place::Claim { incoming: true, .. }
    ));
}
#[test]
fn authored_history_excludes_returned_originals_and_coalesces_partial_pending_payments() {
    let snapshot = snapshot(
        "account checking : bank\nentity client\n2026-01-01 checking <- client 100 USD ^returned\n2026-01-02 ^returned returned\n2026-01-03 checking <- client (20 USD) ^pending\n2026-01-04 ^pending settled 5 USD\n2026-01-05 ^pending settled 7 USD\n",
        "2026-01-06",
    );
    let observations = snapshot
        .run()
        .authored_motions(snapshot.book())
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(observations.len(), 1);
    assert_eq!(observations[0].quantity.value, Money::from(12));
    assert_eq!(
        observations[0].received.known().unwrap().value,
        Money::from(12)
    );
    assert_eq!(
        observations[0].source.authored_day.to_string(),
        "2026-01-03"
    );
    assert_eq!(observations[0].source.id, axiom_kernel::ledger::PostId(2));
    assert!(
        snapshot
            .run()
            .authored_motion(snapshot.book(), axiom_kernel::ledger::PostId(3))
            .unwrap()
            .is_none()
    );
}

#[test]
fn owned_books_keep_warmed_source_indexes_and_templates_across_clone_and_recompile() {
    use axiom_kernel::ledger::Place;
    let (book, authored, checking) = {
        let book = compile(vec![
            Source::new("late.ax", "2026-03-04 checking <- client 30 USD ^late\n"),
            Source::new(
                "early.ax",
                "use std\nbase USD\naccount checking : bank\nentity client\n2026-01-02 checking <- client 10 USD ^early\n",
            ),
        ]);
        assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
        let checking = Place::Account(book.names().get("checking").unwrap());
        // Warm the OnceLock before cloning; the original owner then goes away.
        let authored = book.last_touching(checking).unwrap().id();
        (book.clone(), authored, checking)
    };
    let original = book.last_touching(checking).unwrap();
    assert_eq!(original.id(), authored);
    assert_eq!(original.header.day, "2026-03-04".parse().unwrap());
    assert!(
        book.source(original.header.location.file)
            .unwrap()
            .text()
            .contains("^late")
    );
    let SourceRef::Compiled(site) = original.header.source.reference() else {
        panic!("authored event must carry its compiled source site")
    };
    let Some(SourceTemplate::Event(template)) = book.source_template(site) else {
        panic!("canonical event site must survive an owned clone")
    };
    assert!(std::ptr::eq(template, original.header));

    let mut edited_sources = book.sources().to_vec();
    edited_sources
        .iter_mut()
        .find(|s| s.path() == "late.ax")
        .unwrap()
        .set_text("2026-02-03 checking <- client 20 USD ^edited\n");
    let edited = compile(edited_sources);
    let edited_place = Place::Account(edited.names().get("checking").unwrap());
    assert_eq!(
        edited.last_touching(edited_place).unwrap().header.day,
        "2026-02-03".parse().unwrap()
    );
    assert_eq!(
        book.last_touching(checking).unwrap().header.day,
        "2026-03-04".parse().unwrap()
    );
    let run = evaluate(&book, "2026-03-05".parse().unwrap());
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.postings.len(), 2);
    for posting in &run.postings {
        let Some(SourceTemplate::Event(event)) = run.source_template(&book, posting.provenance)
        else {
            panic!("each posting must retain its exact canonical authored event")
        };
        assert_eq!(event.day, posting.day);
        assert_eq!(event.quantity, posting.outgoing(&run).known());
    }
}
