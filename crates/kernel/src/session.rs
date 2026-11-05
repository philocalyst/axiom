//! Snapshots own their inputs. Borrowing is confined to construction, so editors
//! never require a self-referential Book or a fabricated 'static lifetime.
use crate::{
    Anchor, Book, Code, Day, FileEdit, Run, Severity, Source, compile, evaluate,
    query::{Query, Table},
};
use axiom_syntax::Control;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::{Arc, OnceLock},
};

#[derive(Debug)]
struct CompiledProgram {
    book: Book,
    revision: String,
}
#[derive(Debug)]
pub struct Snapshot {
    program: Arc<CompiledProgram>,
    at: Day,
    run: OnceLock<crate::ledger::CachedExecution>,
}
impl Snapshot {
    pub fn book(&self) -> &Book {
        &self.program.book
    }
    pub const fn at(&self) -> Day {
        self.at
    }
    pub fn revision(&self) -> &str {
        &self.program.revision
    }
    pub fn new(sources: Vec<Source>, at: Day) -> Self {
        let book = compile(sources);
        Self::from_book(book, at)
    }
    pub fn try_new(
        sources: Vec<Source>,
        at: Day,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Self, axiom_syntax::Cancelled> {
        let control = axiom_syntax::Cancellation::new(cancelled);
        let book = crate::compile::compile_controlled(sources, &control)?;
        control.checkpoint()?;
        Ok(Self::from_book(book, at))
    }
    pub(crate) fn from_book(book: Book, at: Day) -> Self {
        let revision = book.revision();
        Self {
            program: Arc::new(CompiledProgram { book, revision }),
            at,
            run: OnceLock::new(),
        }
    }
    /// A new dated view of the same source revision, with its own execution cache.
    pub fn on(&self, at: Day) -> Self {
        Self {
            program: Arc::clone(&self.program),
            at,
            run: OnceLock::new(),
        }
    }
    pub fn run(&self) -> &Run {
        self.run
            .get_or_init(|| crate::ledger::CachedExecution::minimal(evaluate(self.book(), self.at)))
            .run()
    }
    pub fn try_run(
        &self,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<&Run, axiom_syntax::Cancelled> {
        let control = axiom_syntax::Cancellation::new(cancelled);
        self.run_controlled(&control)
    }
    pub(crate) fn run_controlled(
        &self,
        control: impl axiom_syntax::Control + Copy,
    ) -> Result<&Run, axiom_syntax::Cancelled> {
        control.checkpoint()?;
        if self.run.get().is_none() {
            let run = crate::ledger::evaluate_controlled(self.book(), self.at, control)?;
            control.checkpoint()?;
            let _ = self.run.set(crate::ledger::CachedExecution::minimal(run));
        }
        Ok(self.run.get().unwrap().run())
    }
    /// Select prepared retention only when a projection is the first consumer.
    /// A prior minimal Run stays valid and uses the existing cold fallback.
    pub(crate) fn prepare_controlled(
        &self,
        control: impl axiom_syntax::Control + Copy,
    ) -> Result<(), axiom_syntax::Cancelled> {
        control.checkpoint()?;
        if self.run.get().is_none() {
            let completed = crate::ledger::Completed::controlled(
                self.book(),
                self.at,
                self.revision(),
                control,
            )?;
            control.checkpoint()?;
            let _ = self
                .run
                .set(crate::ledger::CachedExecution::prepared(completed));
        }
        Ok(())
    }
    pub(crate) fn continuation<'a>(
        &self,
        start: Day,
        at: Day,
        additional: impl crate::ledger::EventProgram<'a>,
        closed: bool,
    ) -> crate::ledger::Continuation<'_> {
        if let Some(completed) = self.run.get() {
            return completed.continuation(
                self.book(),
                self.revision(),
                start,
                at,
                additional,
                closed,
            );
        }
        if closed {
            crate::ledger::Continuation::new(self.book(), start, at, additional)
        } else {
            crate::ledger::Continuation::capture(
                crate::ledger::Selection::all(self.book()),
                start,
                at,
                additional,
                false,
            )
        }
    }
    pub fn query(&self, query: &Query) -> Table<'_> {
        crate::query::query(self, query)
    }
    pub fn preview(&self, path: &str, text: &str) -> Self {
        let mut sources = self.book().sources.clone();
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
/// One complete authored document in an atomic, revision-checked project edit.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProjectEdit {
    pub path: String,
    pub before: Option<String>,
    pub after: String,
}
#[derive(Debug)]
pub struct Session {
    current: Arc<Snapshot>,
    undo: VecDeque<Arc<Snapshot>>,
    redo: VecDeque<Arc<Snapshot>>,
}
impl Session {
    pub fn new(sources: Vec<Source>, at: Day) -> Self {
        Self::from_snapshot(Arc::new(Snapshot::new(sources, at)))
    }
    /// Fork an immutable compiled snapshot without recompiling its sources.
    /// The new session starts with independent, empty editor history.
    pub fn from_snapshot(snapshot: Arc<Snapshot>) -> Self {
        Self {
            current: snapshot,
            undo: VecDeque::new(),
            redo: VecDeque::new(),
        }
    }
    /// Install a validated candidate without recompiling it. Its financial date
    /// follows this session; all authored changes occupy one undo step.
    pub fn adopt_checked(
        &mut self,
        expected: &str,
        candidate: &Snapshot,
    ) -> Result<Change, EditError> {
        self.check_revision(expected)?;
        if candidate
            .book()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Syntax && d.severity == Severity::Error)
        {
            return Err(EditError::Syntax);
        }
        if candidate.revision() == self.current.revision() {
            return Ok(Change {
                before: expected.into(),
                after: expected.into(),
                remap: Vec::new(),
            });
        }
        Ok(self.install(candidate.on(self.current.at)))
    }
    pub fn snapshot(&self) -> Arc<Snapshot> {
        Arc::clone(&self.current)
    }
    /// Change the financial date without changing source revision or editor history.
    pub fn set_date(&mut self, at: Day) {
        if at != self.current.at {
            self.current = Arc::new(self.current.on(at));
        }
    }
    fn dated(&self, snapshot: Arc<Snapshot>) -> Arc<Snapshot> {
        if snapshot.at == self.current.at {
            snapshot
        } else {
            Arc::new(snapshot.on(self.current.at))
        }
    }
    /// File edits use UTF-8 byte coordinates and an optimistic revision check.
    /// Every file is validated before the new snapshot becomes visible.
    pub fn apply(&mut self, expected: &str, edits: &[FileEdit]) -> Result<Change, EditError> {
        self.check_revision(expected)?;
        let mut files = BTreeMap::<u32, Vec<_>>::new();
        for edit in edits {
            files.entry(edit.file).or_default().push(edit.edit.clone());
        }
        let mut sources = self.current.book().sources.clone();
        for (file, edits) in files {
            let source = sources
                .get_mut(file as usize)
                .ok_or(EditError::Invalid("unknown file"))?;
            source
                .set_text(axiom_syntax::apply(source.text(), &edits).map_err(EditError::Invalid)?);
        }
        let next = Snapshot::new(sources, self.current.at);
        if next
            .book()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Syntax && d.severity == Severity::Error)
        {
            return Err(EditError::Syntax);
        }
        Ok(self.install(next))
    }
    fn check_revision(&self, expected: &str) -> Result<(), EditError> {
        if expected != self.current.revision() {
            return Err(EditError::Stale {
                expected: expected.into(),
                actual: self.current.revision().to_owned(),
            });
        }
        Ok(())
    }
    /// Replace or create every document together, validating before installation.
    /// The complete operation occupies one undo step.
    pub fn replace_project_checked(
        &mut self,
        expected: &str,
        edits: &[ProjectEdit],
    ) -> Result<Change, EditError> {
        self.check_revision(expected)?;
        if edits.is_empty() {
            return Ok(Change {
                before: expected.into(),
                after: expected.into(),
                remap: Vec::new(),
            });
        }
        let mut seen = BTreeSet::new();
        let mut sources = self.current.book().sources.clone();
        for edit in edits {
            if !seen.insert(&edit.path) {
                return Err(EditError::Invalid("duplicate project edit path"));
            }
            let existing = sources.iter_mut().find(|s| s.path() == edit.path);
            if existing.as_ref().map(|s| s.text()) != edit.before.as_deref() {
                return Err(EditError::Invalid("project document changed since preview"));
            }
            if let Some(source) = existing {
                source.set_text(edit.after.as_str());
            } else {
                sources.push(Source::new(edit.path.as_str(), edit.after.as_str()));
            }
        }
        let next = Snapshot::new(sources, self.current.at);
        if next
            .book()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::Syntax && d.severity == Severity::Error)
        {
            return Err(EditError::Syntax);
        }
        Ok(self.install(next))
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
        let mut sources = self.current.book().sources.clone();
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
        let mut sources = self.current.book().sources.clone();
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
            source.reuse_from(&self.current.book().sources);
        }
        self.current = Arc::new(Snapshot::new(sources, self.current.at));
        self.undo.clear();
        self.redo.clear();
    }
    fn install(&mut self, next: Snapshot) -> Change {
        let anchors: BTreeSet<_> = next.book().events.iter().map(|e| e.anchor).collect();
        let mut unique = BTreeMap::new();
        for event in &next.book().events {
            let key = (
                next.book().sources[event.location.file as usize].path(),
                event.day,
                event.action,
                next.book().text(event.from),
            );
            unique
                .entry(key)
                .and_modify(|value| *value = None)
                .or_insert(Some(event.anchor));
        }
        let remap = self
            .current
            .book()
            .events
            .iter()
            .filter_map(|old| {
                if anchors.contains(&old.anchor) {
                    return Some((old.anchor, old.anchor));
                }
                let key = (
                    self.current.book().sources[old.location.file as usize].path(),
                    old.day,
                    old.action,
                    self.current.book().text(old.from),
                );
                unique
                    .get(&key)
                    .copied()
                    .flatten()
                    .map(|anchor| (old.anchor, anchor))
            })
            .collect();
        let change = Change {
            before: self.current.revision().to_owned(),
            after: next.revision().to_owned(),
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
            let previous = self.dated(previous);
            self.redo
                .push_back(std::mem::replace(&mut self.current, previous));
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.redo.pop_back() {
            let next = self.dated(next);
            self.undo
                .push_back(std::mem::replace(&mut self.current, next));
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod lots_ordering_tests {
    use super::*;
    use crate::{
        Money, Quantity,
        query::{Cell, View},
    };

    #[test]
    fn lots_order_equal_numbers_by_their_visible_scale_and_sign() {
        for zero_basis in [false, true] {
            let source = format!(
                "commodity LOT\n  precision 3\naccount broker : brokerage\nopening 2026-01-01\n{}",
                "  broker 20 LOT basis 20 USD\n".repeat(21)
            );
            let mut book = compile(vec![Source::new("book.ax", source)]);
            let unit = book.events[0].quantity.unwrap().unit;
            let shared = Anchor([1; 16]);
            let mut dice = 1_u64;
            let mut next = || {
                dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1);
                (dice >> 32) as u32
            };
            for event in &mut book.events {
                let acquired = Day::from_epoch_days((next() % 5) as i32 + 1).unwrap();
                let quantity_scale = next() % 4;
                let basis_scale = next() % 4;
                let quantity = Money::new(20 * 10_i64.pow(quantity_scale), quantity_scale);
                let mut basis = Money::new(
                    if zero_basis {
                        0
                    } else {
                        20 * 10_i64.pow(basis_scale)
                    },
                    basis_scale,
                );
                if zero_basis {
                    basis.set_sign_negative(next() % 2 == 0);
                }
                event.quantity = Some(Quantity::new(quantity, unit));
                event.basis = Some(Quantity::new(basis, book.base));
                event.acquired = Some(acquired);
                event.anchor = shared;
            }
            let snapshot = Snapshot::from_book(book, "2026-01-31".parse().unwrap());
            assert!(
                !snapshot.run().has_errors(),
                "{:?}",
                snapshot.run().diagnostics
            );
            let table = snapshot.query(&Query {
                view: View::Lots,
                ..Query::default()
            });
            assert_eq!(table.rows.len(), 21);
            assert!(table.rows.iter().all(|row| row.anchor == Some(shared)));
            let mut visible = Vec::new();
            for i in 0..table.rows.len() {
                let [
                    _,
                    Cell::Amount {
                        value: quantity, ..
                    },
                    Cell::Amount { value: basis, .. },
                    Cell::Date(acquired),
                    _,
                    ..,
                ] = table.row(i).unwrap()
                else {
                    panic!("expected a lot row")
                };
                assert_eq!(*quantity, Money::from(20));
                assert_eq!(
                    *basis,
                    if zero_basis {
                        Money::ZERO
                    } else {
                        Money::from(20)
                    }
                );
                visible.push((
                    *acquired,
                    quantity.scale(),
                    quantity.is_sign_negative(),
                    basis.scale(),
                    basis.is_sign_negative(),
                ));
            }
            assert!(
                visible.windows(2).all(|pair| pair[0] <= pair[1]),
                "{visible:?}"
            );
        }
    }
}

#[cfg(test)]
mod execution_cache_tests {
    use super::*;
    use crate::{ledger::continuation_tests::checked, query::View};
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[test]
    fn cache_retention_follows_the_first_consumer_without_changing_available() {
        let sources = || {
            vec![Source::new(
                "book.ax",
                include_str!("../tests/fixtures/available-tax.ax"),
            )]
        };
        let at = "2026-12-31".parse().unwrap();
        let ordinary = Snapshot::new(sources(), at);
        ordinary.run();
        assert!(matches!(ordinary.run.get(),Some(cache) if !cache.retains_preparation()));
        let prepared = Snapshot::new(sources(), at);
        prepared.prepare_controlled(axiom_syntax::Never).unwrap();
        assert!(matches!(prepared.run.get(),Some(cache) if cache.retains_preparation()));
        assert_eq!(
            checked(ordinary.book(), ordinary.run()),
            checked(prepared.book(), prepared.run())
        );
        let query = Query {
            view: View::Available,
            ..Query::default()
        };
        assert_eq!(
            serde_json::to_value(ordinary.query(&query)).unwrap(),
            serde_json::to_value(prepared.query(&query)).unwrap()
        );
        assert!(matches!(ordinary.run.get(),Some(cache) if !cache.retains_preparation()));
        assert!(matches!(prepared.run.get(),Some(cache) if cache.retains_preparation()));
    }
    struct Quota {
        seen: AtomicUsize,
        stop: usize,
    }
    impl axiom_syntax::Control for Quota {
        fn cancelled(&self) -> bool {
            self.seen.fetch_add(1, Ordering::Relaxed) + 1 >= self.stop
        }
    }
    #[test]
    fn interrupted_preparation_never_publishes_partial_owned_execution() {
        let mut text = String::from(
            "base USD\naccount checking\nentity client\nopening 2026-01-01\n  checking 100 USD\n",
        );
        for _ in 0..400 {
            text.push_str("2026-01-02 client -> checking 1 USD\n");
        }
        let source = Source::new("book.ax", text);
        let at = "2026-01-31".parse().unwrap();
        let reference = Snapshot::new(vec![source.clone()], at);
        let count = Quota {
            seen: AtomicUsize::new(0),
            stop: usize::MAX,
        };
        reference.prepare_controlled(&count).unwrap();
        let total = count.seen.load(Ordering::Relaxed);
        assert!(total > 400);
        for stop in [1, total / 2, total - 1] {
            let snapshot = Snapshot::new(vec![source.clone()], at);
            let control = Quota {
                seen: AtomicUsize::new(0),
                stop,
            };
            assert_eq!(
                snapshot.prepare_controlled(&control),
                Err(axiom_syntax::Cancelled)
            );
            assert!(snapshot.run.get().is_none());
            assert_eq!(
                checked(snapshot.book(), snapshot.run()),
                checked(reference.book(), reference.run())
            );
            assert!(matches!(snapshot.run.get(),Some(cache) if !cache.retains_preparation()));
        }
    }
}

#[cfg(test)]
mod cancellation_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn interrupted_started_run_never_populates_the_completed_cache() {
        let source = format!(
            "use std\naccount cash : bank\n{}",
            "2026-01-01 cash <- client 1 USD\n".repeat(2_000)
        );
        let at = "2026-01-31".parse().unwrap();
        let snapshot = Snapshot::new(vec![Source::new("book.ax", source.clone())], at);
        let calls = AtomicUsize::new(0);
        assert!(
            snapshot
                .try_run(&|| calls.fetch_add(1, Ordering::Relaxed) >= 256)
                .is_err()
        );
        assert!(calls.load(Ordering::Relaxed) > 256);
        assert!(snapshot.run.get().is_none());
        let run = snapshot.run();
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let reference = Snapshot::new(vec![Source::new("book.ax", source)], at);
        assert_eq!(
            format!("{:?}", run.positions),
            format!("{:?}", reference.run().positions)
        );
        assert!(snapshot.run.get().is_some());
    }
}
