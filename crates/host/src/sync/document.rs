use super::*;
use anyhow::ensure;
use axiom_input::document::{declaration, preview_source, project_path};
use axiom_kernel::{Session, Snapshot};
use std::{
    fs,
    io::Write,
    path::{Component, PathBuf},
    time::Duration,
};

/// Explicit source invocation is the only command-execution entry point.
pub fn source_proposal(
    snapshot: &Snapshot,
    root: &Path,
    name: &str,
    input: Option<&Path>,
) -> Result<SourceProposal> {
    let inputs = source_inputs(snapshot, root, name, input)?;
    let outputs = inputs.into_iter().map(|(_, text)| text).collect::<Vec<_>>();
    preview_source(snapshot, name, &outputs)
}

/// Merge native documents before feeds so the existing reconciliation engine
/// sees document flows when it recognizes the bank's records in the same batch.
pub fn source_proposals(
    snapshot: &Snapshot,
    root: &Path,
    names: &[String],
) -> Result<SourceProposal> {
    let mut inputs = names
        .iter()
        .map(|name| {
            let spec = declaration(snapshot, name)?;
            Ok((
                spec.fields.contains_key("format"),
                name,
                source_inputs(snapshot, root, name, None)?,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    inputs.sort_by_key(|(feed, _, _)| *feed);
    let mut current = snapshot.on(snapshot.at());
    let mut proposal = SourceProposal {
        revision: snapshot.revision().into(),
        source: names.join(", "),
        added: 0,
        duplicates: 0,
        changes: Vec::new(),
    };
    for (_, name, inputs) in inputs {
        let output = inputs.into_iter().map(|(_, text)| text).collect::<Vec<_>>();
        let next = preview_source(&current, name, &output)?;
        proposal.added += next.added;
        proposal.duplicates += next.duplicates;
        current = axiom_input::document::preview(&current, &next);
    }
    for source in current.book().sources() {
        let before = snapshot
            .book()
            .sources()
            .iter()
            .find(|s| s.path() == source.path())
            .map(|s| s.text());
        if before != Some(source.text()) {
            proposal.changes.push(axiom_kernel::session::ProjectEdit {
                path: source.path().into(),
                before: before.map(str::to_owned),
                after: source.text().into(),
            });
        }
    }
    Ok(proposal)
}

pub(super) fn source_inputs(
    snapshot: &Snapshot,
    root: &Path,
    name: &str,
    input: Option<&Path>,
) -> Result<Vec<(Option<String>, String)>> {
    let spec = declaration(snapshot, name)?;
    ensure!(
        !(spec.fields.contains_key("run") && spec.fields.contains_key("read")),
        "source must select either read or run"
    );
    if let Some(input) = input {
        Ok(vec![(
            Some(input.display().to_string()),
            fs::read_to_string(input).context("read source input as UTF-8")?,
        )])
    } else if let Some(command) = spec.fields.get("run") {
        Ok(vec![(
            None,
            super::command::run(snapshot, name, command, root, Duration::from_secs(60))?,
        )])
    } else {
        let pattern = spec
            .fields
            .get("read")
            .context("source needs read or run")?;
        let pattern: String = serde_json::from_str(pattern).context("read glob must be quoted")?;
        read_files(root, &pattern)
    }
}

fn read_files(root: &Path, pattern: &str) -> Result<Vec<(Option<String>, String)>> {
    ensure!(
        project_path(pattern),
        "read glob must stay within the project"
    );
    let matcher = globset::Glob::new(pattern)?.compile_matcher();
    let root = root.canonicalize()?;
    let mut folders = vec![root.clone()];
    let mut paths = Vec::new();
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let path = entry.path();
            let kind = entry.file_type()?;
            if entry.file_name() == ".git" {
                continue;
            }
            if kind.is_symlink() {
                ensure!(
                    !matcher.is_match(path.strip_prefix(&root)?),
                    "read source cannot follow symlink {}",
                    path.display()
                );
            } else if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() && matcher.is_match(path.strip_prefix(&root)?) {
                paths.push(path);
            }
        }
    }
    paths.sort();
    ensure!(!paths.is_empty(), "read source matched no files");
    paths
        .iter()
        .map(|path| {
            fs::read_to_string(path)
                .map(|text| (Some(path.display().to_string()), text))
                .with_context(|| format!("read {} as UTF-8", path.display()))
        })
        .collect()
}

/// Validate every path, baseline and complete project before staging any file.
/// Sibling temporary files avoid partial file contents; rollback restores the
/// complete previous batch if a later rename fails.
pub fn apply_source(
    root: &Path,
    session: &mut Session,
    proposal: &SourceProposal,
) -> Result<axiom_kernel::session::Change> {
    ensure!(
        session.snapshot().revision() == proposal.revision,
        "source proposal is stale; reload before applying"
    );
    let root = root.canonicalize()?;
    let disk = crate::project::source_files(&root)?;
    let current_snapshot = session.snapshot();
    ensure!(
        disk.len() == current_snapshot.book().sources().len()
            && disk
                .iter()
                .zip(current_snapshot.book().sources())
                .all(|(disk, source)| disk.path() == source.path() && disk.text() == source.text()),
        "project changed on disk; reload before applying source proposal"
    );
    let mut prepared = Vec::new();
    for change in &proposal.changes {
        ensure!(
            project_path(&change.path)
                && Path::new(&change.path)
                    .components()
                    .all(|c| matches!(c, Component::Normal(_))),
            "source target must stay within the project"
        );
        let path = root.join(&change.path);
        check_contained(&root, &path)?;
        ensure!(
            current(&path)? == change.before,
            "{} changed on disk; reload before applying",
            change.path
        );
        prepared.push((path, change));
    }
    // Validate through the same shared Session API without mutating the caller.
    let snapshot = session.snapshot();
    let mut validation = Session::from_snapshot(snapshot);
    validation.replace_project_checked(&proposal.revision, &proposal.changes)?;
    let mut staged = Vec::new();
    for (path, change) in &prepared {
        fs::create_dir_all(path.parent().unwrap())?;
        check_contained(&root, path)?;
        let mut temporary = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
        temporary.write_all(change.after.as_bytes())?;
        temporary.as_file().sync_all()?;
        staged.push(temporary);
    }
    for (path, change) in &prepared {
        ensure!(
            current(path)? == change.before,
            "{} changed while staging",
            change.path
        );
    }
    for (index, temporary) in staged.into_iter().enumerate() {
        if let Err(error) = temporary.persist(&prepared[index].0) {
            for (path, change) in prepared[..index].iter().rev() {
                if let Some(before) = &change.before {
                    fs::write(path, before).context("rollback source batch")?;
                } else {
                    fs::remove_file(path).context("rollback new source document")?;
                }
            }
            return Err(error.error).context("replace source document");
        }
    }
    session
        .adopt_checked(&proposal.revision, &validation.snapshot())
        .map_err(Into::into)
}

fn current(path: &Path) -> Result<Option<String>> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn check_contained(root: &Path, path: &Path) -> Result<()> {
    let mut existing: PathBuf = path.into();
    loop {
        match fs::symlink_metadata(&existing) {
            Ok(metadata) => {
                ensure!(
                    !metadata.file_type().is_symlink(),
                    "source paths cannot follow symlinks"
                );
                ensure!(
                    existing.canonicalize()?.starts_with(root),
                    "source path leaves project"
                );
                return Ok(());
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                ensure!(existing.pop(), "source path has no project ancestor");
            }
            Err(error) => return Err(error.into()),
        }
    }
}
