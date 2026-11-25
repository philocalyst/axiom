//! `axiom fix` and `axiom fmt`: the two commands that write a book's files.
//!
//! Both change only what the reader asked for, and check their own work: a fix is written only where its edits do
//! not overlap another's, and a formatting is written only if the book reads exactly the same after it (the same
//! flows, statements and diagnostics), so a formatter bug can cost a refusal but never a changed book.

use std::io::Write;
use std::path::Path;

use axiom_model::{Book, Source, month_of};
use axiom_syntax::{Code, Diagnostic, Edit, Vocabulary};

use crate::error::Error;
use crate::render::{self, Files, Style, plural};

/// Applies edits to the files they name: from the end of each file back, so earlier spans stay where they were.
/// Edits that overlap one already taken are skipped, and returned.
fn apply<'e>(files: &mut [(String, String)], edits: Vec<&'e Edit>) -> Vec<&'e Edit> {
    let mut edits = edits;
    edits.sort_by_key(|e| (e.file, std::cmp::Reverse(e.span.start), std::cmp::Reverse(e.span.end)));
    let mut skipped = Vec::new();
    let mut floor: Option<(u32, u32)> = None; // the file and start of the last edit applied
    for e in edits {
        if let Some((file, start)) = floor
            && file == e.file
            && e.span.end > start
        {
            skipped.push(e);
            continue;
        }
        let text = &mut files[e.file as usize].1;
        text.replace_range(e.span.range(), &e.text);
        floor = Some((e.file, e.span.start));
    }
    skipped
}

/// `axiom fix [CODE…] [--dry-run]`: writes the fixes `check` shows. Unnamed, only the sure ones (a misspelt name
/// with one candidate); named by code, every fix of that code that is the diagnostic's only one.
pub fn fix(out: &mut impl Write, dir: &Path, book: &Book, codes: &[Code], dry: bool, style: Style) -> Result<i32, Error> {
    let user_files = user_files(book);
    let chosen: Vec<&Diagnostic> = book
        .diagnostics
        .iter()
        .filter(|d| codes.is_empty() || codes.contains(&d.code))
        .filter(|d| d.applicable(!codes.is_empty()).is_some_and(|h| h.edits.iter().all(|e| (e.file as usize) < user_files)))
        .collect();
    let undecided: Vec<&Diagnostic> = book.diagnostics.iter().filter(|d| !chosen.iter().any(|c| std::ptr::eq(*c, *d)) && d.helps.iter().any(|h| !h.edits.is_empty())).collect();
    if chosen.is_empty() {
        writeln!(out, "nothing to fix{}", if codes.is_empty() { " that is sure" } else { " of those codes" })?;
        hint(out, &undecided)?;
        return Ok(0);
    }
    let shown = Files { files: &book.sources };
    for d in &chosen {
        write!(out, "{}", render::render(d, &shown, style))?;
        writeln!(out)?;
    }
    let mut files = book.sources.clone();
    let edits: Vec<&Edit> = chosen.iter().flat_map(|d| d.applicable(true).map(|h| h.edits.iter()).into_iter().flatten()).collect();
    let count = edits.len();
    let skipped = apply(&mut files, edits);
    let changed: Vec<usize> = (0..user_files).filter(|&f| files[f].1 != book.sources[f].1).collect();
    if dry {
        writeln!(out, "would write {} edit{} to {} file{} (--dry-run)", count - skipped.len(), plural(count - skipped.len()), changed.len(), plural(changed.len()))?;
        return Ok(0);
    }
    for &f in &changed {
        let path = dir.join(&files[f].0);
        std::fs::write(&path, &files[f].1).map_err(Error::unwritable(path.display()))?;
    }
    writeln!(out, "wrote {} edit{} to {} file{}", count - skipped.len(), plural(count - skipped.len()), changed.len(), plural(changed.len()))?;
    if !skipped.is_empty() {
        writeln!(out, "{} edit{} overlapped another and {} left for the next run", skipped.len(), plural(skipped.len()), if skipped.len() == 1 { "was" } else { "were" })?;
    }
    hint(out, &undecided)?;
    Ok(0)
}

fn hint(out: &mut impl Write, undecided: &[&Diagnostic]) -> Result<(), Error> {
    let mut codes: Vec<&str> = undecided.iter().filter(|d| d.applicable(true).is_some()).map(|d| d.code.word()).collect();
    codes.sort();
    codes.dedup();
    if !codes.is_empty() {
        writeln!(out, "fixes that decide something are written only when named: {}", codes.iter().map(|c| format!("`axiom fix {c}`")).collect::<Vec<_>>().join(", "))?;
    }
    Ok(())
}

/// The files of the book itself, before the systems the language ships (which are read after them, `<std>` …).
fn user_files(book: &Book) -> usize {
    book.sources.iter().take_while(|(p, _)| !p.starts_with('<')).count()
}

/// What a book says, as a value two readings can be compared by: its flows, statements and diagnostics.
fn reading(book: &Book) -> (Vec<String>, Vec<String>, Vec<&'static str>) {
    let f = &book.flows;
    let flows = (0..f.len()).map(|i| format!("{} {} {} {} {} {:?} {} {}", f.day[i], f.from[i].0, f.to[i].0, f.unit[i].0, f.purpose[i].0, f.modality[i], f.amount[i].0, f.tie[i].0)).collect();
    let asserts = book.asserts.iter().map(|a| format!("{} {} {} {} {}", a.day, a.place.0, a.unit.0, a.amount.0, a.gap as u8)).collect();
    let mut codes: Vec<&'static str> = book.diagnostics.iter().map(|d| d.code.word()).collect();
    codes.sort();
    (flows, asserts, codes)
}

/// `axiom fmt [--check]`: writes every journal as a table. With `--check`, only says which files would change.
pub fn fmt(out: &mut impl Write, dir: &Path, files: &[(String, String)], check: bool) -> Result<i32, Error> {
    let formatted: Vec<(String, String)> = files.iter().map(|(p, t)| (p.clone(), axiom_syntax::format::format(t, month_of(p)))).collect();
    let changed: Vec<usize> = (0..files.len()).filter(|&i| formatted[i].1 != files[i].1).collect();
    if changed.is_empty() {
        writeln!(out, "{} file{} already formatted", files.len(), plural(files.len()))?;
        return Ok(0);
    }
    if check {
        for &i in &changed {
            writeln!(out, "{}", files[i].0)?;
        }
        writeln!(out, "{} of {} file{} would change", changed.len(), files.len(), plural(files.len()))?;
        return Ok(1);
    }
    let read = |fs: &[(String, String)]| {
        let list: Vec<Source<'_>> = fs.iter().map(|(p, t)| Source { path: p, text: t }).collect();
        Book::read(&list)
    };
    let (before, after) = (read(files), read(&formatted));
    if reading(&before) != reading(&after) {
        return Err(Error::FormatChangesBook);
    }
    for &i in &changed {
        let path = dir.join(&formatted[i].0);
        std::fs::write(&path, &formatted[i].1).map_err(Error::unwritable(path.display()))?;
        writeln!(out, "formatted {}", formatted[i].0)?;
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_apply_from_the_end_and_overlaps_wait() {
        let mut files = vec![("a.ax".to_owned(), "one two three".to_owned())];
        let span = |start, end| axiom_syntax::Span { start, end };
        let edits = [
            Edit { file: 0, span: span(0, 3), text: "1".into() },
            Edit { file: 0, span: span(8, 13), text: "3".into() },
            Edit { file: 0, span: span(4, 7), text: "2".into() },
            Edit { file: 0, span: span(5, 6), text: "x".into() },
        ];
        let skipped = apply(&mut files, edits.iter().collect());
        assert_eq!(files[0].1, "1 txo 3");
        assert_eq!(skipped.len(), 1);
        assert_eq!(month_of("journal/2026/03.ax"), Some((2026, 3)));
        assert_eq!(month_of("journal/2026.ax"), None);
    }
}
