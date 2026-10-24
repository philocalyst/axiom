use anyhow::{Context, Result, bail};
use axiom_kernel::{Severity, Snapshot, Source};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub fn load(path: &Path) -> Result<Vec<Source>> {
    let sources = source_files(path)?;
    if sources.is_empty() {
        bail!("{} contains no .ax source files", path.display());
    }
    Ok(sources)
}
/// Unlike the CLI loader, an editor workspace may temporarily contain no files.
pub fn source_files(path: &Path) -> Result<Vec<Source>> {
    source_files_excluding(path, &[])
}
/// Read a workspace's sources while pruning independently rooted child projects.
pub fn source_files_excluding(path: &Path, excluded: &[PathBuf]) -> Result<Vec<Source>> {
    if path.is_file() {
        return Ok(vec![read(
            path,
            path.file_name().unwrap().to_string_lossy().into_owned(),
        )?]);
    }
    let excluded = excluded.to_vec();
    let mut out = Vec::new();
    for entry in ignore::WalkBuilder::new(path)
        .hidden(false)
        .git_ignore(true)
        .filter_entry(move |e| {
            !matches!(
                e.file_name().to_str(),
                Some(".git" | "target" | "node_modules")
            ) && !excluded.iter().any(|root| e.path().starts_with(root))
        })
        .build()
    {
        let entry = entry?;
        if entry.file_type().is_some_and(|t| t.is_file())
            && entry.path().extension().is_some_and(|e| e == "ax")
        {
            let relative = entry
                .path()
                .strip_prefix(path)?
                .to_string_lossy()
                .replace('\\', "/");
            out.push(read(entry.path(), relative)?);
        }
    }
    out.sort_by(|a, b| a.path().cmp(b.path()));
    Ok(out)
}
fn read(path: &Path, name: String) -> Result<Source> {
    Ok(Source::new(
        name,
        fs::read_to_string(path).with_context(|| format!("read {} as UTF-8", path.display()))?,
    ))
}
pub fn source_path(root: &Path, path: &str) -> PathBuf {
    if root.is_file() {
        root.to_path_buf()
    } else {
        root.join(path)
    }
}
pub fn render_diagnostics(
    snapshot: &Snapshot,
    diagnostics: &[axiom_kernel::Diagnostic],
    color: bool,
) {
    use ariadne::{Config, Label, Report, ReportKind};
    let mut cache = ariadne::sources(
        snapshot
            .book()
            .all_sources()
            .map(|s| (s.path().to_owned(), s.text().to_string())),
    );
    for d in diagnostics {
        let Some(source) = snapshot.book().source(d.location.file) else {
            continue;
        };
        let span = (source.path().to_owned(), d.location.span.range());
        let kind = match d.severity {
            Severity::Error => ReportKind::Error,
            Severity::Warning => ReportKind::Warning,
            Severity::Information => ReportKind::Advice,
        };
        let mut report = Report::build(kind, span.clone())
            .with_config(
                Config::default()
                    .with_color(color)
                    .with_index_type(ariadne::IndexType::Byte),
            )
            .with_code(format!("{:?}", d.code))
            .with_message(&d.message)
            .with_label(Label::new(span).with_message(&d.message));
        for related in &d.related {
            if let Some(source) = snapshot.book().source(related.file) {
                report = report.with_label(
                    Label::new((source.path().to_owned(), related.span.range()))
                        .with_message("defined here"),
                );
            }
        }
        for fix in &d.fixes {
            report = report.with_help(&fix.title);
        }
        let _ = report.finish().eprint(&mut cache);
    }
}
/// Write one validated source through a sibling temporary file. Content is
/// compared again just before replacement to reject outside edits.
pub fn write_checked(path: &Path, before: &str, after: &str) -> Result<()> {
    if fs::read_to_string(path).unwrap_or_default() != before {
        bail!("{} changed on disk; reload before saving", path.display());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = path.with_extension(format!("ax.tmp-{}", std::process::id()));
    let result = (|| {
        use std::io::Write;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(after.as_bytes())?;
        file.sync_all()?;
        if fs::read_to_string(path).unwrap_or_default() != before {
            bail!("{} changed while preparing save", path.display());
        }
        fs::rename(&temporary, path)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}
pub fn format(source: &str) -> String {
    let newline = if source.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    let mut out = String::with_capacity(source.len() + 1);
    for line in source.lines() {
        out.push_str(line.trim_end());
        out.push_str(newline);
    }
    out
}
