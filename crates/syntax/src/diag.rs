//! What a book says when something is wrong, as data.
//!
//! A diagnostic is built where the problem is found, from what is known there, and nothing is formatted until a
//! client asks: the command line renders it with the source around it, an editor turns its labels into ranges and its
//! fixes into code actions. Building one costs a few small allocations on a path that only runs when something is
//! wrong; a book with no problems pays nothing.
//!
//! The shape is what a reader needs, in the order they need it:
//!
//! 1. **what** is wrong, in one sentence that names the thing (`message`);
//! 2. **where**, as the spans of source it is about, each with what that span contributes (`labels`);
//! 3. **why it matters** or what was found instead, as plain facts (`notes`);
//! 4. **how to fix it**, each fix an edit that can be applied as written (`helps`).

use crate::{Code, Span};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Severity {
    /// The books cannot be read as written, or a law that binds was broken.
    Error,
    /// True, and worth knowing: a budget overspent, a gap accepted.
    Warning,
    /// Said for completeness: what was inferred, and from what.
    Note,
}

/// A span of one file, and what it says in this diagnostic.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Label {
    pub file: u32,
    pub span: Span,
    pub text: String,
    /// The one place the diagnostic is about; others are context.
    pub primary: bool,
}

/// A change to the source: replace `span` of `file` with `text`. An insertion is an empty span.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Edit {
    pub file: u32,
    pub span: Span,
    pub text: String,
}

/// A way to fix the problem: what it does, in words, and the edits that do it, if it can be done mechanically.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Help {
    pub message: String,
    pub edits: Vec<Edit>,
    /// Whether the edits only correct what was evidently meant (a misspelt name with one candidate, a missing
    /// parenthesis), so `axiom fix` may write them unasked. A fix that decides something (accepting a difference
    /// from a statement, recording a payment) is a choice: written only when its code is named, `axiom fix owed`.
    pub sure: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Diagnostic {
    pub severity: Severity,
    /// The kind of problem: `unknown-name`, `statement`, `budget`.
    pub code: Code,
    pub message: String,
    pub labels: Vec<Label>,
    pub notes: Vec<String>,
    pub helps: Vec<Help>,
}

impl Diagnostic {
    pub fn error(code: Code, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Error, code, message: message.into(), labels: Vec::new(), notes: Vec::new(), helps: Vec::new() }
    }

    pub fn warning(code: Code, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Warning, ..Diagnostic::error(code, message) }
    }

    pub fn note(code: Code, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Note, ..Diagnostic::error(code, message) }
    }

    /// The place the diagnostic is about.
    pub fn at(mut self, file: u32, span: Span, text: impl Into<String>) -> Diagnostic {
        self.labels.push(Label { file, span, text: text.into(), primary: true });
        self
    }

    /// Another place that explains it.
    pub fn with(mut self, file: u32, span: Span, text: impl Into<String>) -> Diagnostic {
        self.labels.push(Label { file, span, text: text.into(), primary: false });
        self
    }

    pub fn note_that(mut self, note: impl Into<String>) -> Diagnostic {
        self.notes.push(note.into());
        self
    }

    pub fn help(mut self, message: impl Into<String>) -> Diagnostic {
        self.helps.push(Help { message: message.into(), edits: Vec::new(), sure: false });
        self
    }

    /// A correction of what was evidently meant.
    pub fn fix(mut self, message: impl Into<String>, edits: Vec<Edit>) -> Diagnostic {
        self.helps.push(Help { message: message.into(), edits, sure: true });
        self
    }

    /// An edit that decides something: offered, and written only when asked for by the diagnostic's code.
    pub fn choice(mut self, message: impl Into<String>, edits: Vec<Edit>) -> Diagnostic {
        self.helps.push(Help { message: message.into(), edits, sure: false });
        self
    }

    /// The one edit `axiom fix` would write: a diagnostic with several fixes leaves the choice to the reader.
    pub fn applicable(&self, named: bool) -> Option<&Help> {
        let mut with_edits = self.helps.iter().filter(|h| !h.edits.is_empty());
        let only = with_edits.next()?;
        (with_edits.next().is_none() && (only.sure || named)).then_some(only)
    }

    pub fn primary(&self) -> Option<&Label> {
        self.labels.iter().find(|l| l.primary)
    }
}

/// The names nearest `wanted` among `known`, for "did you mean": Damerau–Levenshtein distance within a third of the
/// name's length, closest first. Only run on the error path.
pub fn nearest<'a>(wanted: &str, known: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let limit = (wanted.chars().count() / 3).max(1);
    let mut found: Vec<(usize, &str)> = known
        .into_iter()
        .filter_map(|name| {
            let d = distance(wanted, name);
            (d <= limit || name.starts_with(wanted) && wanted.len() >= 3).then_some((d, name))
        })
        .collect();
    found.sort();
    found.dedup_by_key(|(_, name)| *name);
    found.into_iter().map(|(_, name)| name).take(3).collect()
}

fn distance(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for (j, cell) in rows[0].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = (a[i - 1] != b[j - 1]) as usize;
            let mut d = (rows[i - 1][j] + 1).min(rows[i][j - 1] + 1).min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = d;
        }
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn did_you_mean() {
        let known = ["trader-joes", "checking", "savings", "kroger"];
        assert_eq!(nearest("trader-joe", known), ["trader-joes"]);
        assert_eq!(nearest("chekcing", known), ["checking"]);
        assert!(nearest("landlord", known).is_empty());
    }
}
