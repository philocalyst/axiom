//! Pure source-output merging. Hosts obtain bytes; this module only proposes
//! authored document edits against the shared compiled snapshot.
use crate::{StatementFormat, preview_statements, read_statement};
use anyhow::{Context, Result, ensure};
use axiom_kernel::{
    Day, Severity, Snapshot, Source, SourceFormat, Sym, compile::dates::DateContext,
    session::ProjectEdit,
};
use axiom_syntax::{Document, Edit, Span};
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SourceProposal {
    pub revision: String,
    pub source: String,
    pub added: usize,
    pub duplicates: usize,
    pub changes: Vec<ProjectEdit>,
}

/// A complete unified diff, including both versions so deletions or changed
/// authored values cannot be hidden by a preview renderer.
pub fn diff(change: &ProjectEdit) -> String {
    let old = change.before.as_deref().unwrap_or_default();
    if old == change.after {
        return String::new();
    }
    let from = change
        .before
        .as_ref()
        .map_or_else(|| "/dev/null".into(), |_| format!("a/{}", change.path));
    let mut diff = format!(
        "--- {from}\n+++ b/{}\n@@ -{},{} +{},{} @@\n",
        change.path,
        usize::from(!old.is_empty()),
        old.lines().count(),
        usize::from(!change.after.is_empty()),
        change.after.lines().count()
    );
    for (marker, text) in [('-', old), ('+', change.after.as_str())] {
        for line in text.lines() {
            diff.push(marker);
            diff.push_str(line);
            diff.push('\n');
        }
        if !text.is_empty() && !text.ends_with('\n') {
            diff += "\\ No newline at end of file\n";
        }
    }
    diff
}

pub fn declaration<'a>(snapshot: &'a Snapshot, name: &str) -> Result<&'a SourceFormat> {
    let book = snapshot.book();
    if let Some(source) = book
        .names()
        .get(name)
        .and_then(|name| book.source_specs().get(&name))
    {
        return Ok(source);
    }
    if name.contains("::")
        && let Some(source) = book
            .names()
            .get(&format!("@system/{name}"))
            .and_then(|name| book.source_specs().get(&name))
    {
        return Ok(source);
    }
    let suffix = format!("::{name}");
    let mut matching = book
        .source_specs()
        .iter()
        .filter(|(key, _)| book.text(**key).ends_with(&suffix));
    let source = matching
        .next()
        .map(|(_, source)| source)
        .with_context(|| format!("unknown source `{name}`"))?;
    ensure!(
        matching.next().is_none(),
        "source `{name}` is ambiguous between imported systems; qualify its system"
    );
    Ok(source)
}

/// All outputs are merged as one batch; no partial proposal escapes on failure.
pub fn preview_source(
    snapshot: &Snapshot,
    name: &str,
    outputs: &[String],
) -> Result<SourceProposal> {
    let source = declaration(snapshot, name)?;
    let mut result = SourceProposal {
        revision: snapshot.revision().into(),
        source: name.into(),
        added: 0,
        duplicates: 0,
        changes: Vec::new(),
    };
    let mut texts: BTreeMap<Cow<'_, str>, Cow<'_, str>> = snapshot
        .book()
        .sources()
        .iter()
        .map(|s| (Cow::Borrowed(s.path()), Cow::Borrowed(s.text())))
        .collect();
    let sink = source.fields.get("into").map(String::as_str);
    if let Some(param) = sink.and_then(|sink| sink.strip_prefix("param ")) {
        ensure!(
            !source.fields.contains_key("format"),
            "param sources print native parameter rows"
        );
        merge_rows(
            snapshot,
            source,
            param.trim(),
            outputs,
            &mut texts,
            &mut result,
        )?;
    } else {
        let native;
        let outputs = if let Some(format) = source.fields.get("format") {
            ensure!(sink.is_none(), "statement feeds write to the journal");
            let format = if let Some(inline) = &source.inline {
                StatementFormat::authored(snapshot, format, inline)?
            } else {
                StatementFormat::named(snapshot, format)?
            };
            let statements = outputs
                .iter()
                .map(|text| read_statement(text, &format))
                .collect::<Result<Vec<_>>>()?;
            let imported = preview_statements(
                snapshot,
                statements,
                Some(snapshot.book().text(source.name)),
            )?;
            result.duplicates += imported.duplicates;
            native = vec![imported.text];
            &native
        } else {
            outputs
        };
        let mut targets = BTreeMap::<String, Vec<(Day, &str)>>::new();
        for output in outputs {
            let doc = Document::parse(output);
            ensure!(
                doc.issues.is_empty(),
                "source output has invalid syntax: {:?}",
                doc.issues
            );
            for node in doc.roots() {
                let words = doc.words(node);
                let first = words.at(0).text;
                ensure!(
                    first.len() == 10,
                    "source output needs full dates, found `{first}`"
                );
                let day: Day = first
                    .parse()
                    .map_err(anyhow::Error::msg)
                    .context("source output needs a valid date")?;
                let path = match sink {
                    Some(path) => path
                        .replace("{year}", &format!("{:04}", day.year()))
                        .replace("{month}", &format!("{:02}", day.month())),
                    None => journal_path(texts.keys().map(|path| path.as_ref()), day),
                };
                ensure!(
                    project_path(&path) && path.ends_with(".ax"),
                    "source target `{path}` must be a project-relative .ax file"
                );
                let end = doc.nodes[doc.nodes[node].subtree_end() - 1].span.end as usize;
                let body = output[words.at(0).span.end as usize..end]
                    .trim_start()
                    .trim_end();
                targets.entry(path).or_default().push((day, body));
            }
        }
        for (path, incoming) in targets {
            let text = texts
                .entry(Cow::Owned(path.clone()))
                .or_insert(Cow::Borrowed(""));
            merge_items(text, &path, &incoming, &mut result)?;
        }
    }
    for (path, after) in texts {
        let before = snapshot
            .book()
            .sources()
            .iter()
            .find(|s| s.path() == path.as_ref())
            .map(|s| s.text());
        if before != Some(after.as_ref()) {
            result.changes.push(ProjectEdit {
                path: path.into_owned(),
                before: before.map(str::to_owned),
                after: after.into_owned(),
            });
        }
    }
    // Use the real compiler for complete native-item and parameter validation.
    // Existing diagnostics may remain; source output cannot introduce errors.
    let draft = preview(snapshot, &result);
    let existing: BTreeSet<_> = snapshot
        .book()
        .diagnostics()
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| (format!("{:?}", d.code), d.message.as_str()))
        .collect();
    for d in draft
        .book()
        .diagnostics()
        .iter()
        .filter(|d| d.severity == Severity::Error)
    {
        ensure!(
            existing.contains(&(format!("{:?}", d.code), d.message.as_str())),
            "source output is invalid: {}",
            d.message
        );
    }
    Ok(result)
}

pub fn preview(snapshot: &Snapshot, proposal: &SourceProposal) -> Snapshot {
    let mut sources = snapshot.book().sources().to_vec();
    for change in &proposal.changes {
        if let Some(source) = sources.iter_mut().find(|s| s.path() == change.path) {
            source.set_text(change.after.as_str());
        } else {
            sources.push(Source::new(change.path.as_str(), change.after.as_str()));
        }
    }
    Snapshot::new(sources, snapshot.at())
}

/// Portable path policy shared by pure proposals and the native IO adapter.
pub fn project_path(path: &str) -> bool {
    !path.is_empty()
        && !path.contains('\\')
        && !path.contains(':')
        && path
            .split('/')
            .all(|s| !s.is_empty() && s != "." && s != "..")
}

fn journal_path<'a>(paths: impl Iterator<Item = &'a str>, day: Day) -> String {
    let mut dated = paths
        .filter(|path| stamp(path).is_some())
        .collect::<Vec<_>>();
    dated.sort_by_key(|path| (stamp(path).unwrap(), *path));
    if let Some(path) = dated
        .iter()
        .find(|p| stamp(p) == Some((day.year(), Some(day.month()))))
    {
        return path.to_string();
    }
    if let Some(path) = dated.iter().find(|p| stamp(p) == Some((day.year(), None))) {
        return path.to_string();
    }
    if let Some(path) = dated.last() {
        let stem = path.trim_end_matches(".ax");
        let parts = stem
            .split('/')
            .map(|part| {
                if part.len() == 4 && part.parse::<i32>().is_ok() {
                    format!("{:04}", day.year())
                } else if part.len() == 2
                    && part
                        .parse::<u8>()
                        .ok()
                        .is_some_and(|n| (1..=12).contains(&n))
                {
                    format!("{:02}", day.month())
                } else {
                    part.into()
                }
            })
            .collect::<Vec<_>>();
        return parts.join("/") + ".ax";
    }
    format!("journal/{:04}/{:02}.ax", day.year(), day.month())
}

fn stamp(path: &str) -> Option<(i32, Option<u8>)> {
    let parts = path.strip_suffix(".ax")?.split('/').collect::<Vec<_>>();
    let year_at = parts.iter().position(|p| {
        p.len() == 4
            && p.parse::<i32>()
                .ok()
                .is_some_and(|n| (1000..=9999).contains(&n))
    })?;
    let year = parts[year_at].parse().ok()?;
    let month = parts
        .get(year_at + 1)
        .and_then(|p| p.parse::<u8>().ok())
        .filter(|n| (1..=12).contains(n));
    (month.is_some() || year_at + 1 == parts.len()).then_some((year, month))
}

fn subject(body: &str) -> String {
    let words = body
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>();
    words
        .iter()
        .take_while(|word| {
            !word.starts_with(|c: char| {
                c.is_ascii_digit() || matches!(c, '(' | '=' | '"' | '#' | '^')
            })
        })
        .chain(words.iter().filter(|w| w.starts_with('^')))
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Existing lexical items borrow the lossless Document. Date completion uses
/// exactly the compiler's calendar cursor, including calendar headings.
fn items<'a>(
    text: &'a str,
    path: &str,
    doc: &Document<'a>,
) -> Vec<(Day, usize, usize, DateContext, &'a str)> {
    let mut context = DateContext::from_path(path);
    let mut items = Vec::new();
    for node in doc.roots() {
        let words = doc.words(node);
        let first = words.at(0).text;
        if words.len() == 1
            && let Some(heading) = DateContext::heading(first)
        {
            context = heading;
            continue;
        }
        if let Some(day) = context.point(first) {
            let start = doc.nodes[node].span.start as usize;
            let end = doc.nodes[doc.nodes[node].subtree_end() - 1].span.end as usize;
            let body = text[words.at(0).span.end as usize..end]
                .trim_start()
                .trim_end();
            items.push((day, start, end, context, body));
        }
    }
    items
}

fn merge_items(
    text: &mut Cow<'_, str>,
    path: &str,
    incoming: &[(Day, &str)],
    result: &mut SourceProposal,
) -> Result<()> {
    let doc = Document::parse(text);
    let mut existing = items(text, path, &doc);
    existing.sort_by_key(|item| item.0);
    let mut present = BTreeMap::new();
    for item in &existing {
        *present.entry((item.0, subject(item.4))).or_insert(0usize) += 1;
    }
    let mut additions = BTreeMap::<usize, Vec<(Day, usize, String)>>::new();
    for (order, &(day, body)) in incoming.iter().enumerate() {
        let key = (day, subject(body));
        if let Some(count) = present.get_mut(&key)
            && *count > 0
        {
            *count -= 1;
            result.duplicates += 1;
            continue;
        }
        let cut = existing.partition_point(|item| item.0 <= day);
        let prior = cut.checked_sub(1).map(|at| &existing[at]);
        let later = existing.get(cut);
        let (at, context) = if let Some(prior) = prior {
            (prior.2, prior.3)
        } else if let Some(later) = later {
            (later.1, later.3)
        } else {
            (text.len(), DateContext::from_path(path))
        };
        let full = day.to_string();
        let date = [&full[8..], &full[5..], full.as_str()]
            .into_iter()
            .find(|date| context.point(date) == Some(day))
            .unwrap();
        additions
            .entry(at)
            .or_default()
            .push((day, order, format!("{date} {body}\n")));
        result.added += 1;
    }
    if !additions.is_empty() {
        *text = Cow::Owned(splice(text, additions)?);
    }
    Ok(())
}

fn splice(text: &str, additions: BTreeMap<usize, Vec<(Day, usize, String)>>) -> Result<String> {
    let eol = if text.lines().next().is_some_and(|_| {
        text.split_inclusive('\n')
            .next()
            .is_some_and(|line| line.ends_with("\r\n"))
    }) {
        "\r\n"
    } else {
        "\n"
    };
    let edits = additions
        .into_iter()
        .map(|(at, mut rows)| {
            rows.sort_by_key(|row| (row.0, row.1));
            let mut insert = if at > 0 && !text[..at].ends_with('\n') {
                eol.into()
            } else {
                String::new()
            };
            for (_, _, row) in rows {
                insert += &row.replace("\r\n", "\n").replace('\n', eol);
            }
            Edit {
                span: Span::new(at, at),
                text: insert,
            }
        })
        .collect::<Vec<_>>();
    axiom_syntax::apply(text, &edits).map_err(anyhow::Error::msg)
}

fn row_key(row: &str) -> Option<(Day, String)> {
    let mut words = row.split_whitespace();
    let date = words.next()?;
    let day = match date.len() {
        4 => Day::ymd(date.parse().ok()?, 1, 1),
        7 => format!("{date}-01").parse().ok(),
        10 => date.parse().ok(),
        _ => None,
    }?;
    Some((
        day,
        words
            .take_while(|w| {
                !w.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '(' | '"'))
            })
            .collect::<Vec<_>>()
            .join(" "),
    ))
}

fn merge_rows(
    snapshot: &Snapshot,
    source: &SourceFormat,
    name: &str,
    outputs: &[String],
    texts: &mut BTreeMap<Cow<'_, str>, Cow<'_, str>>,
    result: &mut SourceProposal,
) -> Result<()> {
    let book = snapshot.book();
    let scope = book
        .scopes()
        .get(source.location.file as usize)
        .copied()
        .unwrap_or(Sym(0));
    let parameter = book.parameter_in(scope, name)?;
    let file = book
        .sources()
        .get(parameter.location.file as usize)
        .context("cannot write parameter in a system library; declare an authored override")?;
    let text = texts.get_mut(file.path()).unwrap();
    let mut incoming = Vec::new();
    for output in outputs {
        for row in output
            .lines()
            .map(str::trim)
            .filter(|r| !r.is_empty() && !r.starts_with("//"))
        {
            let key =
                row_key(row).context("source parameter rows need a year, month or full date")?;
            incoming.push((key, row));
        }
    }
    incoming.sort_by_key(|row| row.0.0);
    let doc = Document::parse(text);
    let node = doc
        .roots()
        .find(|&n| doc.nodes[n].span == parameter.location.span)
        .or_else(|| {
            doc.roots().find(|&n| {
                let w = doc.words(n);
                w.at(0).text == "param" && w.get(1).is_some_and(|w| w.text == name)
            })
        })
        .context("parameter declaration is missing")?;
    let mut children = doc
        .children(node)
        .filter_map(|n| row_key(doc.text(doc.nodes[n].span).trim()).map(|key| (n, key)))
        .collect::<Vec<_>>();
    children.sort_by_key(|row| row.1.0);
    let mut present = BTreeMap::new();
    for (_, key) in &children {
        *present.entry(key.clone()).or_insert(0usize) += 1;
    }
    let indent =
        doc.children(node)
            .next()
            .map_or(doc.nodes[node].indent + 2, |child| doc.nodes[child].indent) as usize;
    let mut additions = BTreeMap::<usize, Vec<(Day, usize, String)>>::new();
    for (order, (key, row)) in incoming.into_iter().enumerate() {
        if let Some(count) = present.get_mut(&key)
            && *count > 0
        {
            *count -= 1;
            result.duplicates += 1;
            continue;
        }
        let at = children.iter().find(|(_, k)| k.0 > key.0).map_or_else(
            || doc.nodes[doc.nodes[node].subtree_end() - 1].span.end as usize,
            |(n, _)| doc.nodes[*n].span.start as usize,
        );
        additions.entry(at).or_default().push((
            key.0,
            order,
            format!("{}{row}\n", " ".repeat(indent)),
        ));
        result.added += 1;
    }
    if !additions.is_empty() {
        *text = Cow::Owned(splice(text, additions)?);
    }
    Ok(())
}
