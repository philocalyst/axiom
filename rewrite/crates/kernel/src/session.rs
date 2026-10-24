//! Snapshots own their inputs. Borrowing is confined to construction, so editors
//! never require a self-referential Book or a fabricated 'static lifetime.
use crate::{
    Anchor, Book, Code, Day, FileEdit, Run, Severity, Source, compile, evaluate,
    query::{Query, Table},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{Arc, OnceLock},
};

#[derive(Debug)]
pub struct Snapshot {
    book: Book,
    at: Day,
    revision: String,
    run: OnceLock<Run>,
}
impl Snapshot {
    pub const fn book(&self) -> &Book {
        &self.book
    }
    pub const fn at(&self) -> Day {
        self.at
    }
    pub fn revision(&self) -> &str {
        &self.revision
    }
    pub fn new(sources: Vec<Source>, at: Day) -> Self {
        let book = compile(sources);
        let revision = book.revision();
        Self {
            book,
            at,
            revision,
            run: OnceLock::new(),
        }
    }
    pub fn run(&self) -> &Run {
        self.run.get_or_init(|| evaluate(&self.book, self.at))
    }
    pub fn query(&self, query: &Query) -> Table<'_> {
        crate::query::query(self, query)
    }
    pub fn preview(&self, path: &str, text: &str) -> Self {
        let mut sources = self.book.sources.clone();
        let name = path.to_string();
        sources.retain(|s| s.path() != name);
        sources.push(Source::new(name, text));
        Self::new(sources, self.at)
    }
}
#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("snapshot changed; expected {expected}, current {actual}")]
    Stale { expected: String, actual: String },
    #[error("{0}")]
    Invalid(&'static str),
    #[error("edit introduces invalid syntax")]
    Syntax,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Change {
    pub before: String,
    pub after: String,
    pub remap: Vec<(Anchor, Anchor)>,
}
#[derive(Debug)]
pub struct Session {
    current: Arc<Snapshot>,
    undo: VecDeque<Arc<Snapshot>>,
    redo: VecDeque<Arc<Snapshot>>,
}
impl Session {
    pub fn new(sources: Vec<Source>, at: Day) -> Self {
        Self {
            current: Arc::new(Snapshot::new(sources, at)),
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        }
    }
    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.current)
    }
    /// File edits use UTF-8 byte coordinates and an optimistic revision check.
    /// Every file is validated before the new snapshot becomes visible.
    pub fn apply(&mut self, expected: &str, edits: &[FileEdit]) -> Result<Change, EditError> {
        self.check_revision(expected)?;
        let mut files = BTreeMap::<u32, Vec<_>>::new();
        for edit in edits {
            files.entry(edit.file).or_default().push(edit.edit.clone());
        }
        let mut sources = self.current.book.sources.clone();
        for (file, edits) in files {
            let source = sources
                .get_mut(file as usize)
                .ok_or(EditError::Invalid("unknown file"))?;
            source
                .set_text(axiom_syntax::apply(source.text(), &edits).map_err(EditError::Invalid)?);
        }
        let next = Snapshot::new(sources, self.current.at);
        if next
            .book
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Syntax && d.severity == Severity::Error)
        {
            return Err(EditError::Syntax);
        }
        Ok(self.install(next))
    }
    fn check_revision(&self, expected: &str) -> Result<(), EditError> {
        if expected != self.current.revision {
            return Err(EditError::Stale {
                expected: expected.into(),
                actual: self.current.revision.clone(),
            });
        }
        Ok(())
    }
    /// Replace or create one editor document only while its preview is current.
    /// Like `replace`, this permits incomplete text and records one undo step.
    pub fn replace_checked(
        &mut self,
        expected: &str,
        path: &str,
        text: impl Into<Arc<str>>,
    ) -> Result<Change, EditError> {
        self.check_revision(expected)?;
        Ok(self.replace(path, text))
    }
    /// Editors may keep incomplete buffers; immutable readers can retain the old
    /// snapshot while the replacement is parsed and compiled.
    pub fn replace(&mut self, path: &str, text: impl Into<Arc<str>>) -> Change {
        let mut sources = self.current.book.sources.clone();
        let text = text.into();
        if let Some(source) = sources.iter_mut().find(|s| s.path() == path) {
            source.set_text(text);
        } else {
            sources.push(Source::new(path, text));
        }
        self.install(Snapshot::new(sources, self.current.at))
    }
    /// The LSP client owns undo. Replacing editor buffers retains no history
    /// and does not build anchor remaps that the protocol never consumes.
    pub fn replace_buffer(&mut self, path: &str, text: impl Into<Arc<str>>) {
        let mut sources = self.current.book.sources.clone();
        let text = text.into();
        if let Some(source) = sources.iter_mut().find(|s| s.path() == path) {
            source.set_text(text);
        } else {
            sources.push(Source::new(path, text));
        }
        self.reload(sources);
    }
    pub fn reload(&mut self, mut sources: Vec<Source>) {
        for source in &mut sources {
            source.reuse_from(&self.current.book.sources);
        }
        self.current = Arc::new(Snapshot::new(sources, self.current.at));
        self.undo.clear();
        self.redo.clear();
    }
    fn install(&mut self, next: Snapshot) -> Change {
        let anchors: BTreeSet<_> = next.book.events.iter().map(|e| e.anchor).collect();
        let mut unique = BTreeMap::new();
        for event in &next.book.events {
            let key = (
                next.book.sources[event.location.file as usize].path(),
                event.day,
                event.action,
                next.book.text(event.from),
            );
            unique
                .entry(key)
                .and_modify(|value| *value = None)
                .or_insert(Some(event.anchor));
        }
        let remap = self
            .current
            .book
            .events
            .iter()
            .filter_map(|old| {
                if anchors.contains(&old.anchor) {
                    return Some((old.anchor, old.anchor));
                }
                let key = (
                    self.current.book.sources[old.location.file as usize].path(),
                    old.day,
                    old.action,
                    self.current.book.text(old.from),
                );
                unique
                    .get(&key)
                    .copied()
                    .flatten()
                    .map(|anchor| (old.anchor, anchor))
            })
            .collect();
        let change = Change {
            before: self.current.revision.clone(),
            after: next.revision.clone(),
            remap,
        };
        self.undo.push_back(Arc::clone(&self.current));
        if self.undo.len() > 64 {
            self.undo.pop_front();
        }
        self.current = Arc::new(next);
        self.redo.clear();
        change
    }
    pub fn undo(&mut self) -> bool {
        if let Some(previous) = self.undo.pop_back() {
            self.redo
                .push_back(std::mem::replace(&mut self.current, previous));
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop_back() {
            self.undo
                .push_back(std::mem::replace(&mut self.current, next));
            true
        } else {
            false
        }
    }
}
