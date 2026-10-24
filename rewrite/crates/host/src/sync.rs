//! Transport is outside the kernel. Git conflicts and statement differences are
//! exposed to the caller; neither remote history nor authored facts are invented.
use anyhow::{Context, Result, bail};
use axiom_kernel::{Snapshot, Source};
use git2::{Cred, FetchOptions, RemoteCallbacks, Repository, StatusOptions};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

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
#[derive(serde::Serialize)]
pub struct Import {
    pub added: usize,
    pub duplicates: usize,
    pub text: String,
}
/// Bank CSV: date, payee, amount, unit, account, memo (header order is free).
/// csv handles quoting, embedded newlines, CRLF and unequal record errors.
pub fn import_csv(snapshot: &Snapshot, input: impl std::io::Read) -> Result<Import> {
    let mut reader = csv::ReaderBuilder::new()
        .trim(csv::Trim::All)
        .from_reader(input);
    let headers = reader.headers()?.clone();
    let column = |name: &str| headers.iter().position(|h| h.eq_ignore_ascii_case(name));
    let date = column("date").context("CSV needs a date column")?;
    let payee = column("payee").context("CSV needs a payee column")?;
    let amount = column("amount").context("CSV needs an amount column")?;
    let account = column("account").context("CSV needs an account column")?;
    let unit = column("unit");
    let memo = column("memo");
    let external_id = column("id");
    let mut occurrences = BTreeMap::<[u8; 32], u32>::new();
    let mut known: BTreeSet<String> = snapshot
        .book()
        .events
        .iter()
        .flat_map(|e| e.codes.iter().map(|s| snapshot.book().text(*s).to_string()))
        .collect();
    let mut out = Import {
        added: 0,
        duplicates: 0,
        text: String::new(),
    };
    let identifier = regex::Regex::new(r"^[a-z0-9][a-z0-9_/-]*$")?;
    for record in reader.records() {
        let record = record?;
        let day: axiom_kernel::Day = record
            .get(date)
            .context("missing date")?
            .parse()
            .map_err(anyhow::Error::msg)?;
        let n = axiom_kernel::scalar::decimal(record.get(amount).context("missing amount")?)
            .map_err(anyhow::Error::msg)?;
        let place = record.get(account).context("missing account")?;
        if !identifier.is_match(place) {
            bail!("invalid account `{place}`");
        }
        let party = record
            .get(payee)
            .context("missing payee")?
            .to_lowercase()
            .replace(' ', "-");
        if !identifier.is_match(&party) {
            bail!("payee needs an identifier: `{party}`");
        }
        let unit = unit
            .and_then(|i| record.get(i))
            .unwrap_or(snapshot.book().text(snapshot.book().base));
        if !unit
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'.')
        {
            bail!("invalid unit `{unit}`");
        }
        let description = memo.and_then(|i| record.get(i)).unwrap_or("");
        let mut hash = blake3::Hasher::new();
        let date_text = day.to_string();
        let amount_text = n.normalize().to_string();
        let external_id = external_id
            .and_then(|i| record.get(i))
            .filter(|id| !id.is_empty());
        let fields = if let Some(id) = external_id {
            ["id", place, id, "", "", "", ""]
        } else {
            [
                "row",
                place,
                &date_text,
                &party,
                &amount_text,
                unit,
                description,
            ]
        };
        for value in fields {
            hash.update(&(value.len() as u64).to_le_bytes());
            hash.update(value.as_bytes());
        }
        if external_id.is_none() {
            // Equal rows can represent two real purchases. Preserve their
            // multiplicity while reimporting the same statement stays stable.
            let ordinal = occurrences.entry(*hash.finalize().as_bytes()).or_default();
            hash.update(&ordinal.to_le_bytes());
            *ordinal += 1;
        }
        let code = format!("^bank/{}", &hash.finalize().to_hex()[..24]);
        if !known.insert(code.clone()) {
            out.duplicates += 1;
            continue;
        }
        let arrow = if n.is_sign_negative() { "->" } else { "<-" };
        let description = serde_json::to_string(description)?;
        out.text.push_str(&format!(
            "{day} {place} {arrow} {party} {} {unit} {description} {code}\n",
            n.abs()
        ));
        out.added += 1;
    }
    let mut sources = snapshot.book().sources.clone();
    sources.push(Source::new("__import__.ax", out.text.clone()));
    let candidate = Snapshot::new(sources, snapshot.at());
    if candidate
        .book()
        .diagnostics
        .iter()
        .any(|d| d.severity == axiom_kernel::Severity::Error)
    {
        bail!("imported source did not compile");
    }
    Ok(out)
}
