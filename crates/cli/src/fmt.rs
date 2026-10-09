//! `axiom fmt`: lay out only the requested source files using the syntax
//! crate's formatter. Formatting is planned for every selected file before a write
//! begins, so a bad path or a source outside the project cannot leave a
//! partially selected set behind.
//!
use std::fs;
use std::path::Path;

use axiom_core::Diagnostic;
use axiom_session::{Options, Sources};

use crate::Outcome;
use crate::args::{Effect, Format};
use crate::style::{Ink, Line, Terminal};

/// Formats every project source, or only the named sources.
pub fn execute(
    sources: &Sources<'_>,
    root: &Path,
    format: &Format<'_>,
    options: Options,
    terminal: Terminal,
) -> Outcome {
    let _ = options;
    match plan(sources, format) {
        Ok(planned) => apply(sources, root, planned, format.effect, terminal),
        Err(problem) => Outcome {
            answer: String::new(),
            diagnostics: crate::render::Renderer::new(sources, terminal).diagnostic(&problem),
            failed: true,
        },
    }
}

struct Change<'a> {
    path: &'a str,
    output: String,
}

/// What a request comes to: the files that change.
struct Planned<'a> {
    changes: Vec<Change<'a>>,
    refused: Vec<Diagnostic>,
}

fn plan<'a>(sources: &'a Sources<'_>, format: &Format<'_>) -> Result<Planned<'a>, Diagnostic> {
    let selected = selected(sources, &format.files)?;
    let (parsed, _) = sources.parse();
    let mut planned = Planned { changes: Vec::new(), refused: Vec::new() };
    for path in selected {
        let source = parsed
            .iter()
            .find(|source| source.path == path)
            .ok_or_else(|| Diagnostic::error("missing-source", format!("could not parse project source `{path}`")))?;
        planned.changes.push(Change { path, output: source.file.format() });
    }
    Ok(planned)
}

/// The project sources `wanted` names, once each, or all of them when none is named.
fn selected<'a>(sources: &'a Sources<'_>, wanted: &[&str]) -> Result<Vec<&'a str>, Diagnostic> {
    let paths: Vec<&str> = sources.project_paths().collect();
    fn normalize(path: &str) -> &str {
        path.strip_prefix("./").unwrap_or(path)
    }
    if let Some(&unknown) = wanted.iter().find(|&&path| !paths.contains(&normalize(path))) {
        let error = Diagnostic::error("no-source", format!("no project source named `{unknown}`"));
        let near = axiom_core::diag::closest(unknown, paths.iter().copied());
        return Err(match near {
            Some(near) => error.help(format!("did you mean `{near}`?")),
            None => error,
        });
    }
    if wanted.is_empty() {
        return Ok(paths);
    }
    let named = wanted.iter().map(|path| {
        let name = normalize(path);
        paths.iter().copied().find(|candidate| *candidate == name).expect("requested source was checked above")
    });
    Ok(named.fold(Vec::new(), |mut selected, path| {
        if !selected.contains(&path) {
            selected.push(path);
        }
        selected
    }))
}

fn apply(sources: &Sources<'_>, root: &Path, planned: Planned<'_>, effect: Effect, terminal: Terminal) -> Outcome {
    let Planned { changes, refused } = planned;
    let renderer = crate::render::Renderer::new(sources, terminal);
    let mut changed = Vec::new();
    for change in changes {
        let Some(source) = sources.find(change.path) else {
            continue;
        };
        if change.output == source.text {
            continue;
        }
        let target = root.join(change.path);
        if let Err(problem) = ensure_inside(root, &target) {
            return Outcome { answer: String::new(), diagnostics: renderer.diagnostic(&problem), failed: true };
        }
        changed.push((change.path, target, change.output));
    }
    let said: String = refused.iter().map(|line| renderer.diagnostic(line)).collect();
    let failed = !refused.is_empty();

    if effect == Effect::Check {
        if changed.is_empty() && !failed {
            return Outcome::ok(terminal.painter.paint(&[Line::text("all selected files are formatted", Ink::GREEN)]));
        }
        let lines: Vec<_> =
            changed.iter().map(|(path, _, _)| Line::text(&format!("would format {path}"), Ink::YELLOW)).collect();
        return Outcome { answer: terminal.painter.paint(&lines), diagnostics: said, failed: true };
    }

    for (_, target, output) in &changed {
        if let Err(error) = fs::write(target, output) {
            let problem = Diagnostic::error("write-failed", format!("could not format {}: {error}", target.display()));
            return Outcome { answer: String::new(), diagnostics: renderer.diagnostic(&problem), failed: true };
        }
    }
    let lines: Vec<_> = match changed.is_empty() {
        true => vec![Line::text("all selected files are formatted", Ink::GREEN)],
        false => changed.iter().map(|(path, _, _)| Line::text(&format!("formatted {path}"), Ink::GREEN)).collect(),
    };
    Outcome { answer: terminal.painter.paint(&lines), diagnostics: said, failed }
}

fn ensure_inside(root: &Path, target: &Path) -> Result<(), Diagnostic> {
    let canonical = fs::canonicalize(target)
        .map_err(|error| Diagnostic::error("write-failed", format!("cannot open {}: {error}", target.display())))?;
    if !canonical.starts_with(root) {
        return Err(Diagnostic::error(
            "outside-project",
            format!("refusing to format `{}` because it resolves outside the project", target.display()),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use axiom_core::Day;
    use axiom_session::Texts;

    use super::*;
    use crate::project::Project;
    use crate::style::Terminal;
    use crate::testing::TempDir;

    fn options() -> Options {
        Options { today: Day::from_ymd(2026, 6, 30).unwrap(), relaxed: false }
    }

    fn layout<'a>(files: &[&'a str], effect: Effect) -> Format<'a> {
        Format { files: files.to_vec(), effect }
    }

    #[test]
    fn check_is_idempotent_and_only_targets_named_project_files() {
        let dir = TempDir::new("fmt");
        dir.write("axiom.ax", "base USD\n");
        let source = "2026-01-05   checking   12.5 USD   ->   food\n";
        let (file, diagnostics) =
            axiom_syntax::parse(axiom_core::FileId(0), source, axiom_syntax::Folder::of("journal/2026.ax"));
        assert!(diagnostics.is_empty(), "fixture must parse as native v4 syntax");
        assert_ne!(file.format(), source, "the formatter must change this input");
        assert_eq!(file.format(), "2026-01-05 checking 12.5 USD -> food\n");
        dir.write("journal/2026.ax", source);
        let project = Project::find(dir.path()).unwrap();
        let texts = Texts::default();
        let sources = project.load(&texts).unwrap();
        let check = layout(&["journal/2026.ax"], Effect::Check);
        let checked = execute(&sources, &project.root, &check, options(), Terminal::plain(80));
        assert!(checked.failed, "unformatted selected file is reported");
        assert_eq!(fs::read_to_string(dir.path().join("axiom.ax")).unwrap(), "base USD\n");
        assert_eq!(fs::read_to_string(dir.path().join("journal/2026.ax")).unwrap(), source);

        let write = layout(&["journal/2026.ax"], Effect::Write);
        let formatted = execute(&sources, &project.root, &write, options(), Terminal::plain(80));
        assert!(!formatted.failed);
        let first = fs::read_to_string(dir.path().join("journal/2026.ax")).unwrap();
        assert_eq!(first, "2026-01-05 checking 12.5 USD -> food\n");
        let sources = project.load(&texts).unwrap();
        let checked = execute(&sources, &project.root, &check, options(), Terminal::plain(80));
        assert!(!checked.failed);
        assert_eq!(fs::read_to_string(dir.path().join("journal/2026.ax")).unwrap(), first);
        assert_eq!(fs::read_to_string(dir.path().join("axiom.ax")).unwrap(), "base USD\n");
    }

    #[test]
    fn fmt_rejects_unknown_and_out_of_project_file_targets() {
        let dir = TempDir::new("fmt-path");
        dir.write("axiom.ax", "base USD\n");
        let project = Project::find(dir.path()).unwrap();
        let texts = Texts::default();
        let sources = project.load(&texts).unwrap();
        assert!(plan(&sources, &layout(&["missing.ax"], Effect::Write)).is_err());
        let outside = dir.path().parent().unwrap().join("elsewhere.ax");
        fs::write(&outside, "base USD\n").unwrap();
        let error = ensure_inside(&project.root, &outside).unwrap_err();
        assert_eq!(error.code, "outside-project");
        let _ = fs::remove_file(outside);
    }
}
