use axiom::{project, sync};
use axiom_kernel::{Snapshot, Source};
use git2::{Repository, Signature};
fn commit(repo: &Repository, text: &str, message: &str) -> git2::Oid {
    let path = repo.workdir().unwrap().join("axiom.ax");
    std::fs::write(path, text).unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("axiom.ax")).unwrap();
    let tree = index.write_tree().unwrap();
    let tree = repo.find_tree(tree).unwrap();
    let sig = Signature::now("Axiom Test", "axiom@example.invalid").unwrap();
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    repo.commit(
        Some("HEAD"),
        &sig,
        &sig,
        message,
        &tree,
        &parent.iter().collect::<Vec<_>>(),
    )
    .unwrap()
}
#[test]
fn git_fast_forward_uses_a_real_local_remote_and_rejects_dirty_state() {
    let temp = tempfile::tempdir().unwrap();
    let origin = Repository::init(temp.path().join("origin")).unwrap();
    commit(&origin, "account checking : bank\n", "initial");
    let clone = Repository::clone(
        origin.workdir().unwrap().to_str().unwrap(),
        temp.path().join("clone"),
    )
    .unwrap();
    let wanted = commit(&origin, "account checking : bank\n// changed\n", "change");
    let state = sync::synchronize(clone.workdir().unwrap(), false).unwrap();
    assert_eq!(state.head, wanted.to_string());
    assert!(state.dirty.is_empty());
    std::fs::write(clone.workdir().unwrap().join("axiom.ax"), "local work").unwrap();
    assert!(sync::synchronize(clone.workdir().unwrap(), false).is_err());
    assert_eq!(
        std::fs::read_to_string(clone.workdir().unwrap().join("axiom.ax")).unwrap(),
        "local work"
    );
}
#[test]
fn csv_handles_quoted_newlines_and_is_idempotent() {
    let s = Snapshot::new(
        vec![Source::new("axiom.ax", "account checking : bank\n")],
        "2026-01-31".parse().unwrap(),
    );
    let csv = "date,payee,amount,unit,account,memo\r\n2026-01-02,Client,100,USD,checking,\"first\nsecond\"\r\n";
    let imported = sync::import_csv(&s, csv.as_bytes()).unwrap();
    assert_eq!(imported.added, 1);
    assert!(imported.text.contains("first\\nsecond"));
    let mut sources = s.book().sources.clone();
    sources.push(Source::new("bank.ax", imported.text));
    let next = Snapshot::new(sources, s.at());
    let again = sync::import_csv(&next, csv.as_bytes()).unwrap();
    assert_eq!(again.added, 0);
    assert_eq!(again.duplicates, 1);
}
#[test]
fn checked_saves_reject_external_edits() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.ax");
    std::fs::write(&path, "old").unwrap();
    project::write_checked(&path, "old", "new").unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    assert!(project::write_checked(&path, "old", "lost").is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
}

#[test]
fn csv_preserves_equal_purchases_and_stable_external_identity() {
    let s = Snapshot::new(
        vec![Source::new("axiom.ax", "account checking : bank\n")],
        "2026-01-31".parse().unwrap(),
    );
    let csv =
        "date,payee,amount,account\n2026-01-02,Shop,-1,checking\n2026-01-02,Shop,-1,checking\n";
    let imported = sync::import_csv(&s, csv.as_bytes()).unwrap();
    assert_eq!(imported.added, 2);
    let next = s.preview("bank.ax", &imported.text);
    assert_eq!(
        sync::import_csv(&next, csv.as_bytes()).unwrap().duplicates,
        2
    );
    let identified = "id,date,payee,amount,account\na,2026-01-02,Shop,-1,checking\nb,2026-01-02,Shop,-1,checking\n";
    let imported = sync::import_csv(&s, identified.as_bytes()).unwrap();
    let next = s.preview("bank.ax", &imported.text);
    let overlap = "account,amount,payee,date,id\nchecking,-1.00,Shop,2026-01-02,b\n";
    assert_eq!(
        sync::import_csv(&next, overlap.as_bytes())
            .unwrap()
            .duplicates,
        1
    );
}
