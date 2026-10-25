use super::*;
use anyhow::ensure;
use axiom_kernel::Snapshot;
use std::collections::BTreeMap;

/// A read source selects its account and compiles either a named or inline format.
/// Files are read in stable path order; the whole batch shares one identity set.
pub fn import_source(
    snapshot: &Snapshot,
    root: &Path,
    name: &str,
    input: Option<&Path>,
) -> Result<Import> {
    let declaration = snapshot
        .book()
        .names()
        .get(name)
        .and_then(|n| snapshot.book().source_specs().get(&n))
        .with_context(|| format!("unknown read source `{name}`"))?;
    ensure!(
        !declaration.fields.contains_key("run"),
        "this statement importer reads local files; `run` sources require document synchronization"
    );
    ensure!(
        !declaration.fields.contains_key("into"),
        "statement feeds use --write; document `into` sources require document synchronization"
    );
    let format_name = declaration
        .fields
        .get("format")
        .context("source needs a format")?;
    let mut format = StatementFormat::named(snapshot, format_name)?;
    let source = snapshot
        .book()
        .source(declaration.location.file)
        .context("source declaration has no input")?;
    let doc = source.document();
    if let Some(node) = doc
        .nodes
        .iter()
        .position(|node| node.span.start == declaration.location.span.start)
        .and_then(|node| {
            doc.children(node)
                .find(|&child| doc.words(child).at(0).text == "format")
        })
    {
        let fields: BTreeMap<_, _> = doc
            .children(node)
            .map(|child| {
                let words = doc.words(child);
                (
                    words.at(0).text.to_owned(),
                    words
                        .iter()
                        .skip(1)
                        .map(|w| w.text)
                        .collect::<Vec<_>>()
                        .join(" "),
                )
            })
            .collect();
        if !fields.is_empty() {
            format = StatementFormat::compile(format_name, &fields)?;
        }
    }
    let paths = if let Some(input) = input {
        vec![input.to_owned()]
    } else {
        let pattern = declaration
            .fields
            .get("read")
            .context("source needs a read glob")?;
        let pattern: String = serde_json::from_str(pattern).context("read glob must be quoted")?;
        ensure!(
            !Path::new(&pattern).is_absolute()
                && !Path::new(&pattern)
                    .components()
                    .any(|part| part == std::path::Component::ParentDir),
            "read glob must stay within the project"
        );
        let matcher = globset::Glob::new(&pattern)?.compile_matcher();
        let mut paths = Vec::new();
        let root = root.canonicalize()?;
        let mut folders = vec![root.clone()];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(folder)? {
                let entry = entry?;
                if entry.file_name() == ".git" {
                    continue;
                }
                let path = entry.path();
                let kind = entry.file_type()?;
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
        ensure!(!paths.is_empty(), "read source `{name}` matched no files");
        paths
    };
    let texts = paths
        .iter()
        .map(|path| {
            std::fs::read_to_string(path)
                .with_context(|| format!("read {} as UTF-8", path.display()))
        })
        .collect::<Result<Vec<_>>>()?;
    let statements = texts
        .iter()
        .zip(&paths)
        .map(|(text, path)| {
            read_statement(text, &format).with_context(|| format!("statement {}", path.display()))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut imported = preview_statements(snapshot, statements, Some(name))?;
    for (input, path) in imported.inputs.iter_mut().zip(&paths) {
        input.path = Some(path.display().to_string());
    }
    Ok(imported)
}
