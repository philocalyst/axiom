//! Transport is outside the kernel. Git conflicts and statement differences are
//! exposed to the caller; neither remote history nor authored facts are invented.
use anyhow::{Context, Result, bail};
use git2::{Cred, FetchOptions, RemoteCallbacks, Repository, StatusOptions};
use std::path::Path;
mod command;
mod document;
mod source;
pub use axiom_input::document::{SourceProposal, preview_source};
pub use axiom_input::{
    Import, ImportOptions, InputMetadata, Record, Statement, StatementFormat, builtin_formats,
    import_options, import_statement, preview_statements, read_statement,
};
pub use document::{apply_source, source_proposal, source_proposals};
pub use source::import_source;

/// Compatibility adapter for callers supplying a CSV reader.
pub fn import_csv(
    snapshot: &axiom_kernel::Snapshot,
    mut input: impl std::io::Read,
) -> Result<Import> {
    let mut text = String::new();
    input.read_to_string(&mut text)?;
    import_statement(snapshot, &text, "csv", None)
}

#[derive(Debug, serde::Serialize)]
pub struct GitState {
    pub branch: String,
    pub head: String,
    pub dirty: Vec<String>,
    pub ahead: usize,
    pub behind: usize,
}
pub fn status(path: &Path) -> Result<GitState> {
    let repo = Repository::discover(path)?;
    let head = repo.head()?;
    let mut options = StatusOptions::new();
    options.include_untracked(true).recurse_untracked_dirs(true);
    let dirty = repo
        .statuses(Some(&mut options))?
        .iter()
        .filter_map(|s| s.path().map(str::to_owned))
        .collect();
    let (ahead, behind) = head
        .shorthand()
        .and_then(|name| repo.find_branch(name, git2::BranchType::Local).ok())
        .and_then(|branch| branch.upstream().ok())
        .and_then(|b| b.get().target())
        .and_then(|upstream| repo.graph_ahead_behind(head.target()?, upstream).ok())
        .unwrap_or((0, 0));
    Ok(GitState {
        branch: head.shorthand().unwrap_or("detached").into(),
        head: head.target().context("unborn branch")?.to_string(),
        dirty,
        ahead,
        behind,
    })
}
fn callbacks<'a>(repo: &Repository) -> Result<RemoteCallbacks<'a>> {
    let config = repo.config()?;
    let mut callbacks = RemoteCallbacks::new();
    callbacks.credentials(move |url, user, allowed| {
        if allowed.contains(git2::CredentialType::USER_PASS_PLAINTEXT) {
            Cred::credential_helper(&config, url, user)
        } else if allowed.contains(git2::CredentialType::USERNAME) {
            Cred::username(user.unwrap_or("git"))
        } else {
            Cred::default()
        }
    });
    Ok(callbacks)
}
pub fn synchronize(path: &Path, push: bool) -> Result<GitState> {
    let state = status(path)?;
    if !state.dirty.is_empty() {
        bail!("commit or resolve local changes before Git synchronization");
    }
    let repo = Repository::discover(path)?;
    let mut remote = repo.find_remote("origin")?;
    let mut options = FetchOptions::new();
    options.remote_callbacks(callbacks(&repo)?).proxy_options({
        let mut proxy = git2::ProxyOptions::new();
        proxy.auto();
        proxy
    });
    remote.fetch(&[&state.branch], Some(&mut options), None)?;
    let target = repo.find_reference(&format!("refs/remotes/origin/{}", state.branch))?;
    let target = repo.reference_to_annotated_commit(&target)?;
    let (analysis, _) = repo.merge_analysis(&[&target])?;
    if analysis.is_fast_forward() {
        let mut reference = repo.find_reference(&format!("refs/heads/{}", state.branch))?;
        // Checkout against the old HEAD so libgit2 can distinguish the clean
        // baseline from the incoming tree before the branch moves.
        let object = repo.find_object(target.id(), None)?;
        repo.checkout_tree(
            &object,
            Some(git2::build::CheckoutBuilder::new().safe().dry_run()),
        )?;
        repo.checkout_tree(&object, Some(git2::build::CheckoutBuilder::new().safe()))?;
        reference.set_target(target.id(), "axiom: fast-forward sync")?;
    } else if !analysis.is_up_to_date() {
        bail!("local and remote histories diverged; resolve the merge before syncing");
    }
    if push {
        let mut options = git2::PushOptions::new();
        options.remote_callbacks(callbacks(&repo)?);
        remote.push(
            &[&format!(
                "refs/heads/{}:refs/heads/{}",
                state.branch, state.branch
            )],
            Some(&mut options),
        )?;
    }
    status(path)
}
