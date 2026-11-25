//! Diagnostics for a person at a terminal.
//!
//! The order is the order a reader needs: what is wrong, the source lines it is about (the line at fault underlined
//! heavily, the lines that explain it lightly, each with what it contributes), the facts that bear on it, and then
//! each fix **as the diff it would make**, so that what `axiom fix` would write is on screen before it is written.
//!
//! ```text
//! error[statement]: checking holds 444.80 USD at the end of 2026-03-31, and the statement says 472.40 USD
//!   ┌─ journal/2026/03.ax:9
//!   │
//! 5 │ 2026-03-02 checking -> cafe 27.60 USD
//!   │ ───────────────────────────────────── 27.60 USD exactly: written twice, or not at all at the bank?
//!   ┆
//! 9 │ 2026-03-31 checking = 472.40 USD
//!   │ ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ the books are 27.60 USD below this
//!   │
//!   = it agreed with the statement of 2026-03-01: the difference arose on the 30 days since
//! help: if the difference is real and has no story, accept it: `!` books it from or to `?`
//!   ╭─ journal/2026/03.ax:9
//! 9 │- 2026-03-31 checking = 472.40 USD
//! 9 │+ 2026-03-31 checking = 472.40 USD !
//! ```

use std::fmt::Write;

/// Writes one line of the rendering; a `String` takes every write, so nothing can fail.
macro_rules! say {
    ($out:expr, $($arg:tt)*) => {
        writeln!($out, $($arg)*).expect("a String takes every write")
    };
}

use axiom_syntax::{Diagnostic, Label, Severity, Vocabulary};

/// What the text is drawn with: colour codes, or nothing when the output is not a terminal.
#[derive(Clone, Copy)]
pub struct Style {
    pub color: bool,
}

impl Style {
    fn paint(self, code: &str, text: &str) -> String {
        if self.color { format!("\x1b[{code}m{text}\x1b[0m") } else { text.to_owned() }
    }
    fn severity(self, s: Severity) -> (&'static str, &'static str) {
        match s {
            Severity::Error => ("error", "1;31"),
            Severity::Warning => ("warning", "1;33"),
            Severity::Note => ("note", "1;36"),
        }
    }
}

/// The files a book was read from: a path and its text, by file number.
pub struct Files<'a> {
    pub files: &'a [(String, String)],
}

impl Files<'_> {
    pub fn line_of(&self, file: u32, offset: u32) -> (usize, usize, &str) {
        let text = &self.files[file as usize].1;
        let offset = (offset as usize).min(text.len());
        let start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
        let end = text[offset..].find('\n').map_or(text.len(), |i| offset + i);
        let number = text[..start].bytes().filter(|&b| b == b'\n').count() + 1;
        (number, text[start..offset].chars().count(), &text[start..end])
    }
}

/// `s` unless there is exactly one.
pub fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

pub fn render(d: &Diagnostic, files: &Files<'_>, style: Style) -> String {
    let (word, color) = style.severity(d.severity);
    let mut out = String::new();
    say!(out, "{}{} {}", style.paint(color, &format!("{word}[{}]", d.code.word())), style.paint("1", ":"), style.paint("1", &d.message));
    let gutter = d
        .labels
        .iter()
        .chain(d.helps.iter().flat_map(|h| h.edits.iter()).map(|_| d.labels.first().unwrap_or(&EMPTY)))
        .filter(|l| (l.file as usize) < files.files.len())
        .map(|l| files.line_of(l.file, l.span.start).0.to_string().len())
        .max()
        .unwrap_or(1);
    let pad = " ".repeat(gutter);
    let bar = style.paint("34", "│");
    // Labels grouped by file, in source order, the primary file first.
    let mut labels: Vec<&Label> = d.labels.iter().filter(|l| (l.file as usize) < files.files.len()).collect();
    let primary_file = d.primary().map(|p| p.file);
    labels.sort_by_key(|l| (Some(l.file) != primary_file, l.file, l.span.start));
    let mut previous: Option<(u32, usize)> = None;
    for label in &labels {
        let (number, column, text) = files.line_of(label.file, label.span.start);
        if previous.map(|(f, _)| f) != Some(label.file) {
            let (path, _) = &files.files[label.file as usize];
            // The header names the line at fault when it is in this file, as a compiler's would.
            let number = labels.iter().find(|l| l.primary && l.file == label.file).map_or(number, |p| files.line_of(p.file, p.span.start).0);
            let corner = if previous.is_none() { "┌─" } else { "├─" };
            say!(out, "{pad} {} {}", style.paint("34", corner), style.paint("2", &format!("{path}:{number}")));
            say!(out, "{pad} {bar}");
        } else if let Some((_, last)) = previous
            && number > last + 1
        {
            say!(out, "{pad} {}", style.paint("34", "┆"));
        }
        if previous != Some((label.file, number)) {
            say!(out, "{} {bar} {}", style.paint("34", &format!("{number:>gutter$}")), text);
        }
        let width = label.span.end.saturating_sub(label.span.start) as usize;
        let width = text.chars().skip(column).take(width.max(1)).count().max(1);
        let (mark, mark_color) = if label.primary { ("━", color) } else { ("─", "34") };
        say!(out, "{pad} {bar} {}{} {}", " ".repeat(column), style.paint(mark_color, &mark.repeat(width)), if label.primary { style.paint("1", &label.text) } else { label.text.clone() });
        previous = Some((label.file, number));
    }
    if !labels.is_empty() && (!d.notes.is_empty() || !d.helps.is_empty()) {
        say!(out, "{pad} {bar}");
    }
    for note in &d.notes {
        say!(out, "{pad} {} {note}", style.paint("34", "="));
    }
    let sure = d.applicable(false).map(|h| h as *const _);
    let named = d.applicable(true).map(|h| h as *const _);
    for help in &d.helps {
        say!(out, "{}{} {}", style.paint("1;32", "help"), style.paint("1", ":"), help.message);
        diff(&mut out, help, files, style, gutter);
        let this = Some(help as *const _);
        if this == sure {
            say!(out, "{pad} {}", style.paint("2", "`axiom fix` writes this"));
        } else if this == named {
            say!(out, "{pad} {}", style.paint("2", &format!("`axiom fix {}` writes this", d.code.word())));
        }
    }
    out
}

static EMPTY: Label = Label { file: u32::MAX, span: axiom_syntax::Span { start: 0, end: 0 }, text: String::new(), primary: false };

/// A fix as the lines it changes: each line before, then after.
fn diff(out: &mut String, help: &axiom_syntax::Help, files: &Files<'_>, style: Style, gutter: usize) {
    let mut edits: Vec<&axiom_syntax::Edit> = help.edits.iter().filter(|e| (e.file as usize) < files.files.len()).collect();
    edits.sort_by_key(|e| (e.file, e.span.start));
    let mut shown_file = None;
    let mut i = 0;
    // The edits of one line are shown as one change of it: the line before, and the line (or lines) after.
    while i < edits.len() {
        let first = edits[i];
        let text = &files.files[first.file as usize].1;
        let (number, _, line) = files.line_of(first.file, first.span.start);
        let line_start = text[..first.span.start as usize].rfind('\n').map_or(0, |k| k + 1);
        let line_end = line_start + line.len();
        let mut j = i;
        while j < edits.len() && edits[j].file == first.file && (edits[j].span.start as usize) <= line_end {
            j += 1;
        }
        let mut after = line.to_owned();
        for e in edits[i..j].iter().rev() {
            let (a, b) = ((e.span.start as usize - line_start).min(after.len()), (e.span.end as usize).saturating_sub(line_start).min(line.len()));
            after.replace_range(a..b.max(a), &e.text);
        }
        if shown_file != Some(first.file) {
            say!(out, "{} {} {}", " ".repeat(gutter), style.paint("32", "╭─"), style.paint("2", &format!("{}:{number}", files.files[first.file as usize].0)));
            shown_file = Some(first.file);
        }
        let row = |out: &mut String, mark: &str, color: &str, text: &str| {
            say!(out, "{}{} {}", style.paint("34", &format!("{number:>gutter$} │")), style.paint(color, mark), style.paint(color, text));
        };
        let inserted = edits[i..j].iter().all(|e| e.span.start == e.span.end);
        let new_lines: Vec<&str> = after.trim_end_matches('\n').split('\n').collect();
        if inserted && new_lines.contains(&line) {
            // New lines around one that stays: the new ones added, the old one as it was.
            for l in new_lines {
                if l == line { row(out, " ", "2", l) } else { row(out, "+", "32", l) }
            }
        } else {
            if !line.is_empty() {
                row(out, "-", "31", line);
            }
            for l in new_lines {
                row(out, "+", "32", l);
            }
        }
        i = j;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axiom_syntax::{Code, Edit, Span};

    #[test]
    fn a_diagnostic_draws_its_lines_notes_and_fix() {
        let source = "2026-03-02 checking -> cafe 27.60 USD\n\n\n\n2026-03-31 checking = 472.40 USD\n";
        let files = [("march.ax".to_owned(), source.to_owned())];
        let span_of = |needle: &str| {
            let at = source.find(needle).unwrap() as u32;
            Span { start: at, end: at + needle.len() as u32 }
        };
        let d = Diagnostic::error(Code::Statement, "checking disagrees")
            .at(0, span_of("2026-03-31 checking = 472.40 USD"), "the books are below this")
            .with(0, span_of("2026-03-02 checking -> cafe 27.60 USD"), "written twice?")
            .note_that("it agreed before")
            .fix("accept it", vec![Edit { file: 0, span: Span { start: span_of("472.40 USD").end, end: span_of("472.40 USD").end }, text: " !".into() }]);
        let shown = render(&d, &Files { files: &files }, Style { color: false });
        let expected = "error[statement]: checking disagrees
  ┌─ march.ax:5
  │
1 │ 2026-03-02 checking -> cafe 27.60 USD
  │ ───────────────────────────────────── written twice?
  ┆
5 │ 2026-03-31 checking = 472.40 USD
  │ ━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━━ the books are below this
  │
  = it agreed before
help: accept it
  ╭─ march.ax:5
5 │- 2026-03-31 checking = 472.40 USD
5 │+ 2026-03-31 checking = 472.40 USD !
  `axiom fix` writes this
";
        assert_eq!(shown, expected, "\n{shown}");
    }
}
