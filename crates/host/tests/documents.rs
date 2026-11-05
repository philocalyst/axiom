use axiom::{project, sync};
use axiom_kernel::{Session, Snapshot, Source};

fn fixture(extra: &str) -> (tempfile::TempDir, Snapshot) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("book.ax"),
        format!("commodity VTI\naccount checking\n{extra}"),
    )
    .unwrap();
    let snapshot = Snapshot::new(
        project::load(dir.path()).unwrap(),
        "2026-03-31".parse().unwrap(),
    );
    (dir, snapshot)
}

#[test]
fn explicit_command_reads_owned_fixture_from_project_root_and_applies_atomically() {
    let (dir, snapshot) = fixture("sync quotes\n  run cat quotes.txt\n  into prices/{year}.ax\n");
    std::fs::write(
        dir.path().join("quotes.txt"),
        "2026-12-30 VTI = 280 USD\n2027-01-02 VTI = 301 USD\n",
    )
    .unwrap();
    let proposal = sync::source_proposal(&snapshot, dir.path(), "quotes", None).unwrap();
    assert!(
        !dir.path().join("prices").exists(),
        "preview does not persist any target"
    );
    let mut session = Session::new(snapshot.book().sources().to_vec(), snapshot.at());
    sync::apply_source(dir.path(), &mut session, &proposal).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.path().join("prices/2026.ax")).unwrap(),
        "12-30 VTI = 280 USD\n"
    );
    assert_eq!(
        std::fs::read_to_string(dir.path().join("prices/2027.ax")).unwrap(),
        "01-02 VTI = 301 USD\n"
    );
    assert!(
        sync::source_proposal(&session.snapshot(), dir.path(), "quotes", None)
            .unwrap()
            .changes
            .is_empty()
    );
    assert!(
        sync::apply_source(dir.path(), &mut session, &proposal).is_err(),
        "old proposal is stale"
    );
}

#[test]
fn preflight_refuses_complete_batch_when_one_file_changed_or_a_symlink_escapes() {
    let (dir, snapshot) = fixture(
        "sync quotes\n  run printf '2026-12-30 VTI = 280 USD\\n2027-01-02 VTI = 301 USD\\n'\n  into prices/{year}.ax\n",
    );
    let proposal = sync::source_proposal(&snapshot, dir.path(), "quotes", None).unwrap();
    std::fs::create_dir(dir.path().join("prices")).unwrap();
    std::fs::write(dir.path().join("prices/2027.ax"), "outside edit\n").unwrap();
    let mut session = Session::new(snapshot.book().sources().to_vec(), snapshot.at());
    assert!(sync::apply_source(dir.path(), &mut session, &proposal).is_err());
    assert!(!dir.path().join("prices/2026.ax").exists());
    assert_eq!(session.snapshot().revision(), snapshot.revision());
    #[cfg(unix)]
    {
        let outside = tempfile::tempdir().unwrap();
        std::fs::remove_dir_all(dir.path().join("prices")).unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join("prices")).unwrap();
        assert!(sync::apply_source(dir.path(), &mut session, &proposal).is_err());
        assert_eq!(std::fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}

#[test]
fn commands_use_argv_and_expand_only_known_placeholders() {
    let (dir, snapshot) = fixture(
        "opening 2026-01-01\n  checking 2 VTI\nsync checking\n  run printf 'Date,Amount,Memo\\n{since},1,{today}-{year}-{units}\\n'\n  format csv\n",
    );
    let proposal = sync::source_proposal(&snapshot, dir.path(), "checking", None).unwrap();
    assert_eq!(proposal.added, 1);
    assert!(proposal.changes[0].after.contains("2026-03-31-2026-VTI"));
    let imported = sync::import_source(&snapshot, dir.path(), "checking", None).unwrap();
    assert_eq!(imported.added, 1);
    let (dir, snapshot) = fixture(
        "sync quotes\n  run printf '2026-01-02 VTI = 2 USD; touch unasked.ax\\n'\n  into prices/{year}.ax\n",
    );
    let _ = sync::source_proposal(&snapshot, dir.path(), "quotes", None);
    assert!(
        !dir.path().join("unasked.ax").exists(),
        "shell metacharacters are ordinary argv text"
    );
}

#[test]
fn declared_local_native_globs_and_parameter_rows_share_pure_proposals() {
    let (dir, snapshot) = fixture(
        "param rates USD\n  2025 1 USD\nsync rates\n  read \"imports/*.txt\"\n  into param rates\n",
    );
    std::fs::create_dir(dir.path().join("imports")).unwrap();
    std::fs::write(dir.path().join("imports/a.txt"), "2026 2 USD\n").unwrap();
    let proposal = sync::source_proposal(&snapshot, dir.path(), "rates", None).unwrap();
    assert!(proposal.changes[0].after.contains("  2026 2 USD\n"));
    assert_eq!(proposal.added, 1);
    let mut session = Session::new(snapshot.book().sources().to_vec(), snapshot.at());
    sync::apply_source(dir.path(), &mut session, &proposal).unwrap();
    assert!(
        sync::source_proposal(&session.snapshot(), dir.path(), "rates", None)
            .unwrap()
            .changes
            .is_empty()
    );
}

#[test]
fn failed_or_non_utf8_commands_do_not_propose_writes_and_compile_never_runs_commands() {
    let (dir, snapshot) = fixture("sync quotes\n  run sh fixture.sh\n  into prices/{year}.ax\n");
    std::fs::write(
        dir.path().join("fixture.sh"),
        "printf 'fixture failed' >&2\nexit 7\n",
    )
    .unwrap();
    let error = sync::source_proposal(&snapshot, dir.path(), "quotes", None).unwrap_err();
    assert!(error.to_string().contains("fixture failed"));
    assert!(!dir.path().join("prices").exists());
    std::fs::write(dir.path().join("fixture.sh"), "printf '\\377'\n").unwrap();
    assert!(sync::source_proposal(&snapshot, dir.path(), "quotes", None).is_err());
    std::fs::write(dir.path().join("fixture.sh"), "printf invoked > marker\n").unwrap();
    let _ = snapshot.run();
    assert!(!dir.path().join("marker").exists());
    let _ = Snapshot::new(
        vec![Source::new("book.ax", snapshot.book().sources()[0].text())],
        snapshot.at(),
    );
    assert!(!dir.path().join("marker").exists());
}

#[test]
fn documents_are_reconciled_before_bank_feeds_in_one_atomic_batch() {
    let (dir, snapshot) = fixture(
        "entity client\nsync documents\n  read \"document.txt\"\nsync checking\n  read \"bank.csv\"\n  format csv\n",
    );
    std::fs::write(
        dir.path().join("document.txt"),
        "2026-01-05 client -> checking 10 USD ^pay-1\n",
    )
    .unwrap();
    std::fs::write(
        dir.path().join("bank.csv"),
        "Date,Amount,Memo\n2026-01-05,10,client\n",
    )
    .unwrap();
    let proposal = sync::source_proposals(
        &snapshot,
        dir.path(),
        &["checking".into(), "documents".into()],
    )
    .unwrap();
    assert_eq!((proposal.added, proposal.duplicates), (1, 1));
    assert_eq!(proposal.changes.len(), 1);
    assert_eq!(
        proposal.changes[0].after,
        "05 client -> checking 10 USD ^pay-1\n"
    );
}

#[test]
fn since_fallback_matches_authored_flows_including_openings_but_excludes_prices_and_assertions() {
    for (old, expected) in [
        ("2020-01-01 VTI = 1 USD\n", "2026-01-05"),
        ("opening 2021-01-01\n  checking 100 USD\n", "2021-01-01"),
        ("2022-01-01 checking = 0 USD\n", "2026-01-05"),
        (
            "2020-01-01 VTI = 1 USD\nopening 2021-01-01\n  checking 100 USD\n2022-01-01 checking = 100 USD\n",
            "2021-01-01",
        ),
    ] {
        let (dir, snapshot) = fixture(&format!(
            "entity client\n{old}2026-01-05 client -> checking 1 USD\nsync generated\n  run printf '{since} VTI = 2 USD\\n'\n  into output.ax\n",
            since = "{since}"
        ));
        let proposal = sync::source_proposal(&snapshot, dir.path(), "generated", None).unwrap();
        assert_eq!(
            proposal.changes[0].after,
            format!("{expected} VTI = 2 USD\n")
        );
    }
}
