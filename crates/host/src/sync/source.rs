use super::*;
use anyhow::ensure;
use axiom_kernel::Snapshot;

/// A read source selects its account and compiles either a named or inline format.
/// Files are read in stable path order; the whole batch shares one identity set.
pub fn import_source(
    snapshot: &Snapshot,
    root: &Path,
    name: &str,
    input: Option<&Path>,
) -> Result<Import> {
    let declaration = axiom_input::document::declaration(snapshot, name)?;
    ensure!(
        !declaration.fields.contains_key("into"),
        "document sources use `axiom source NAME`; statement feeds use --write"
    );
    let format_name = declaration
        .fields
        .get("format")
        .context("source needs a format")?;
    let mut format = StatementFormat::named(snapshot, format_name)?;
    if let Some(inline) = &declaration.inline {
        format = StatementFormat::authored(snapshot, format_name, inline)?;
    }
    let texts = super::document::source_inputs(snapshot, root, name, input)?;
    let statements = texts
        .iter()
        .map(|(path, text)| {
            read_statement(text, &format)
                .with_context(|| format!("statement {}", path.as_deref().unwrap_or(name)))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut imported = preview_statements(
        snapshot,
        statements,
        Some(snapshot.book().text(declaration.name)),
    )?;
    for (input, (path, _)) in imported.inputs.iter_mut().zip(&texts) {
        input.path = path.clone();
    }
    Ok(imported)
}
