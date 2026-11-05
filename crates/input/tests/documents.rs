use axiom_input::document::{preview, preview_source};
use axiom_kernel::{Session, Snapshot, Source};
fn snapshot(extra: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!("commodity VTI\nentity studio\nentity client\naccount checking\n{extra}"),
        )],
        "2026-03-31".parse().unwrap(),
    )
}

#[test]
fn native_documents_split_by_year_preserve_existing_and_are_idempotent() {
    let book = snapshot("sync quotes\n  run printf ignored\n  into prices/{year}.ax\n");
    let outputs = vec!["2026-12-30 VTI = 280.14 USD\n2027-01-02 VTI = 301 USD\n".into()];
    let proposal = preview_source(&book, "quotes", &outputs).unwrap();
    assert_eq!(proposal.added, 2);
    assert_eq!(proposal.changes.len(), 2);
    assert_eq!(proposal.changes[0].path, "prices/2026.ax");
    assert_eq!(proposal.changes[0].after, "12-30 VTI = 280.14 USD\n");
    let next = preview(&book, &proposal);
    let repeated = preview_source(&next, "quotes", &outputs).unwrap();
    assert_eq!((repeated.added, repeated.duplicates), (0, 2));
    assert!(repeated.changes.is_empty());
    let changed = preview_source(&next, "quotes", &["2026-12-30 VTI = 999 USD\n".into()]).unwrap();
    assert!(
        changed.changes.is_empty(),
        "authored value wins when the subject exists"
    );
}

#[test]
fn native_journal_items_keep_children_and_follow_project_calendar_layout() {
    let book = snapshot("sync invoices\n  read \"imports/*.txt\"\n")
        .preview("journal/2026/03.ax", "30 client -> checking 9 USD\n");
    let proposal = preview_source(&book, "invoices", &["2026-03-27 client owes studio 3800 USD due 30d ^inv-01\n  3000 USD \"brand\"\n  800 USD \"icons\"\n2026-04-02 client owes studio 900 USD ^inv-02\n".into()]).unwrap();
    assert_eq!(proposal.added, 2);
    assert!(
        proposal.changes[0]
            .after
            .starts_with("27 client owes studio")
    );
    assert!(proposal.changes[0].after.contains("  3000 USD \"brand\""));
    assert!(
        proposal.changes[0]
            .after
            .ends_with("30 client -> checking 9 USD\n")
    );
    assert_eq!(proposal.changes[1].path, "journal/2026/04.ax");
}

#[test]
fn param_rows_are_ordered_and_existing_keys_are_preserved() {
    let book = snapshot(
        "param cpi USD\n  2025 single 315.6 USD\n  2027 single 330 USD\nsync index\n  read \"index.txt\"\n  into param cpi\n",
    );
    let proposal = preview_source(
        &book,
        "index",
        &["2025 single 999 USD\n2026 single 320.9 USD\n2026-07-01 single 322.1 USD\n".into()],
    )
    .unwrap();
    assert_eq!((proposal.added, proposal.duplicates), (2, 1));
    let after = &proposal.changes[0].after;
    assert!(after.contains(
        "2025 single 315.6 USD\n  2026 single 320.9 USD\n  2026-07-01 single 322.1 USD\n  2027"
    ));
    assert!(
        preview_source(
            &preview(&book, &proposal),
            "index",
            &["2026 single 320.9 USD\n".into()]
        )
        .unwrap()
        .changes
        .is_empty()
    );
}

#[test]
fn malformed_or_unsafe_outputs_never_produce_partial_project_changes() {
    let book = snapshot("sync invoices\n  read \"invoices.txt\"\n");
    for output in [
        "2026-03-27 client -> checking 1 USD\nentity surprise\n",
        "2026-03-27 someone owes 3 USD\n",
        "2026-02-30 client -> checking 1 USD\n",
    ] {
        assert!(
            preview_source(&book, "invoices", &[output.into()]).is_err(),
            "{output}"
        );
    }
    let bad = snapshot("sync invoices\n  read \"invoices.txt\"\n  into ../outside/{year}.ax\n");
    assert!(
        preview_source(
            &bad,
            "invoices",
            &["2026-03-27 client -> checking 1 USD\n".into()]
        )
        .is_err()
    );
}

#[test]
fn raw_source_fields_preserve_urls_slashes_punctuation_and_comment_boundary() {
    let book = snapshot(
        "sync raw\n  run printf 'https://host/a//b' --filter='[' // explanation\n  into imports/a//b.ax // explanation\n",
    );
    let fields = &axiom_input::document::declaration(&book, "raw")
        .unwrap()
        .fields;
    assert_eq!(fields["run"], "printf 'https://host/a//b' --filter='['");
    assert_eq!(fields["into"], "imports/a//b.ax");
    assert!(
        book.book().diagnostics().is_empty(),
        "{:?}",
        book.book().diagnostics()
    );
}

#[test]
fn project_edits_create_every_document_in_one_revision_and_one_undo() {
    let book = snapshot("sync quotes\n  read \"quotes.txt\"\n  into prices/{year}.ax\n");
    let proposal = preview_source(
        &book,
        "quotes",
        &["2026-12-30 VTI = 280 USD\n2027-01-02 VTI = 301 USD\n".into()],
    )
    .unwrap();
    let mut session = Session::new(book.book().sources().to_vec(), book.at());
    session
        .replace_project_checked(&proposal.revision, &proposal.changes)
        .unwrap();
    assert_eq!(session.snapshot().book().sources().len(), 3);
    assert!(
        session
            .replace_project_checked(&proposal.revision, &proposal.changes)
            .is_err()
    );
    assert!(session.undo());
    assert_eq!(session.snapshot().revision(), proposal.revision);
    assert!(session.redo());
    assert_eq!(session.snapshot().book().sources().len(), 3);
    let revision = session.snapshot().revision().to_owned();
    let mut invalid = proposal.changes.clone();
    invalid[0].before = Some(invalid[0].after.clone());
    invalid[0].after = "bad syntax".into();
    invalid[1].before = Some(invalid[1].after.clone());
    assert!(
        session
            .replace_project_checked(&revision, &invalid)
            .is_err()
    );
    assert_eq!(session.snapshot().revision(), revision);
}

#[test]
fn inherited_providers_resolve_their_parameter_scope_and_keep_qualified_sources_distinct() {
    let book = Snapshot::new(
        vec![
            Source::new("book.ax", "use alpha\nuse gamma\n"),
            Source::new(
                "systems/alpha.ax",
                "system alpha\nuse beta\nsync fetch\n  read \"fixture.txt\"\n  into param rates\n",
            ),
            Source::new(
                "systems/beta.ax",
                "system beta\nparam rates USD\n  2025 1 USD\n",
            ),
            Source::new(
                "systems/gamma.ax",
                "system gamma\nparam rates USD\n  2025 9 USD\nsync fetch\n  read \"fixture.txt\"\n  into param rates\n",
            ),
        ],
        "2026-03-31".parse().unwrap(),
    );
    assert!(
        preview_source(&book, "fetch", &["2026 2 USD\n".into()]).is_err(),
        "unqualified imported sources are ambiguous"
    );
    let alpha = preview_source(&book, "alpha::fetch", &["2026 2 USD\n".into()]).unwrap();
    assert_eq!(alpha.changes[0].path, "systems/beta.ax");
    assert!(alpha.changes[0].after.contains("2026 2 USD"));
    let gamma = preview_source(&book, "gamma::fetch", &["2026 3 USD\n".into()]).unwrap();
    assert_eq!(gamma.changes[0].path, "systems/gamma.ax");
}

#[test]
fn a_large_native_batch_is_sorted_once_and_repeats_without_new_documents() {
    let book = snapshot("sync quotes\n  read \"quotes.txt\"\n  into quotes.ax\n");
    let start: axiom_kernel::Day = "2020-01-01".parse().unwrap();
    let output = (0..2000)
        .rev()
        .map(|n| format!("{} VTI = {} USD\n", start.add_days(n).unwrap(), n + 1))
        .collect::<String>();
    let proposal = preview_source(&book, "quotes", &[output.clone()]).unwrap();
    assert_eq!(proposal.added, 2000);
    assert_eq!(proposal.changes.len(), 1);
    assert!(
        proposal.changes[0]
            .after
            .starts_with("2020-01-01 VTI = 1 USD\n")
    );
    let next = preview(&book, &proposal);
    let repeated = preview_source(&next, "quotes", &[output]).unwrap();
    assert_eq!((repeated.added, repeated.duplicates), (0, 2000));
    assert!(repeated.changes.is_empty());
}

#[test]
fn session_forks_and_adopts_compiled_source_proofs_without_recompilation() {
    use axiom_kernel::session::ProjectEdit;
    use std::sync::Arc;
    let base = Arc::new(snapshot(""));
    let mut validation = Session::from_snapshot(Arc::clone(&base));
    assert!(Arc::ptr_eq(&base, &validation.snapshot()));
    validation
        .replace_project_checked(
            base.revision(),
            &[ProjectEdit {
                path: "receipt.ax".into(),
                before: None,
                after: "2026-03-01 client -> checking 10 USD ^source-proof\n".into(),
            }],
        )
        .unwrap();
    let candidate = validation.snapshot();
    let proof = candidate.run().postings[0].provenance;
    let anchor = candidate.run().postings[0].anchor;
    assert!(
        candidate
            .run()
            .source_template(candidate.book(), proof)
            .is_some()
    );
    let mut session = Session::from_snapshot(Arc::clone(&base));
    let current_date = "2026-04-30".parse().unwrap();
    session.set_date(current_date);
    let change = session.adopt_checked(base.revision(), &candidate).unwrap();
    let adopted = session.snapshot();
    assert!(
        std::ptr::eq(candidate.book(), adopted.book()),
        "the compiled program is shared"
    );
    assert_eq!(adopted.at(), current_date);
    assert_eq!(candidate.at(), base.at());
    assert_eq!(adopted.run().postings[0].provenance, proof);
    assert_eq!(adopted.run().postings[0].anchor, anchor);
    assert!(
        adopted
            .run()
            .source_template(adopted.book(), proof)
            .is_some()
    );
    assert!(base.run().postings.is_empty());
    assert!(
        session.adopt_checked(base.revision(), &candidate).is_err(),
        "stale adoption is refused"
    );
    let invalid = candidate.preview("bad.ax", "invalid syntax\n");
    assert!(session.adopt_checked(&change.after, &invalid).is_err());
    session.adopt_checked(&change.after, &adopted).unwrap();
    assert!(session.undo(), "the complete adoption is one undo step");
    assert_eq!(session.snapshot().revision(), base.revision());
    assert_eq!(session.snapshot().at(), current_date);
    assert!(session.redo());
    assert!(std::ptr::eq(candidate.book(), session.snapshot().book()));
    assert_eq!(session.snapshot().at(), current_date);
}
