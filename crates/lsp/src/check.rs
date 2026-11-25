//! The checker: reading the book, the laws and the importer's declarations, off the thread that answers requests.
//!
//! The request thread hands the checker the texts as they stand (an [`Edit`], numbered) and takes back a [`Snapshot`]:
//! the book as `axiom check` reads it, the laws compiled from it, what it declares for the importer, and the
//! diagnostics to publish, as one owned value. Both go through a [`Mailbox`], so neither thread waits for the other
//! and only the newest of either matters: an edit the checker did not get to is displaced by the next, and a snapshot
//! the request thread did not get to is displaced by the one that follows.
//!
//! A check is a run of phases that cannot be interrupted from outside (the model reads a whole book, the laws
//! evaluate a whole run), so the checker looks between them. The number of the newest edit is an atomic that the
//! request thread advances *before* it publishes the edit; a check whose number is no longer the newest is abandoned
//! at the next look, and the checker takes the newer edit. Advancing first matters: were the edit published first, a
//! checker that took it could find its number ahead of the atomic and take it for stale.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::{self, Thread};

use axiom_import::Declared;
use axiom_laws::Laws;
use axiom_model::{Book, Source};

use crate::json::Json;
use crate::mailbox::{Publisher, Taker};

/// The number of the newest edit, and whether the session is over. Written by the request thread alone.
pub(crate) struct Newest(AtomicU64);

/// What the number is once the session is over: no edit is ever numbered so, and no check is for it.
const OVER: u64 = u64::MAX;

impl Newest {
    pub(crate) const fn new() -> Newest {
        Newest(AtomicU64::new(0))
    }

    /// The number of the newest edit.
    pub(crate) fn get(&self) -> u64 {
        self.0.load(Ordering::Acquire)
    }

    /// Whether `generation` is still the newest.
    fn holds(&self, generation: u64) -> bool {
        self.get() == generation
    }

    fn advance(&self) -> u64 {
        let generation = self.get() + 1;
        self.0.store(generation, Ordering::Release);
        generation
    }

    /// Ends the session: every check in flight is stale, and the threads waiting on one another stop.
    pub(crate) fn end(&self) {
        self.0.store(OVER, Ordering::Release);
    }

    pub(crate) fn ended(&self) -> bool {
        self.get() == OVER
    }
}

/// The texts a check reads, as they stand when it is asked for.
pub(crate) struct Edit {
    generation: u64,
    root: Option<PathBuf>,
    /// Open documents, by path relative to the root: what the editor holds, unsaved.
    open: HashMap<String, String>,
}

/// A finished check.
pub(crate) struct Snapshot {
    /// The number of the edit it was read from.
    pub generation: u64,
    pub book: Book,
    /// The laws compiled from the book, and what it declares for the importer: read with it, and kept for the requests.
    pub laws: Laws,
    pub declared: Declared,
    /// For each file the book was read from, in order: its path and the diagnostics to publish for it.
    pub diagnostics: Vec<(String, Vec<Json>)>,
}

/// The request thread's end: asks for checks and takes what they find.
pub(crate) struct Line<'a> {
    edits: Publisher<'a, Edit>,
    snapshots: Taker<'a, Snapshot>,
    newest: &'a Newest,
    /// The checker's thread, woken by an edit.
    checker: Thread,
}

impl<'a> Line<'a> {
    pub(crate) fn new(edits: Publisher<'a, Edit>, snapshots: Taker<'a, Snapshot>, newest: &'a Newest, checker: Thread) -> Line<'a> {
        Line { edits, snapshots, newest, checker }
    }

    /// Asks for the book to be read again from the files under `root` and the documents `open` over them.
    pub(crate) fn ask(&mut self, root: Option<PathBuf>, open: HashMap<String, String>) {
        let generation = self.newest.advance();
        self.edits.publish(Box::new(Edit { generation, root, open }));
        self.checker.unpark();
    }

    /// The newest snapshot the checker has finished since the last call, which is the request thread's from here.
    pub(crate) fn arrived(&mut self) -> Option<Box<Snapshot>> {
        self.snapshots.take()
    }

    /// The number of the newest edit asked for.
    pub(crate) fn newest(&self) -> u64 {
        self.newest.get()
    }
}

/// The checker's end: takes edits, checks them, and publishes what it finds.
pub(crate) struct Checker<'a> {
    edits: Taker<'a, Edit>,
    snapshots: Publisher<'a, Snapshot>,
    newest: &'a Newest,
    /// The request thread, woken by a snapshot.
    requests: Thread,
    /// How many checks were abandoned for a newer edit.
    #[cfg(test)]
    pub(crate) abandoned: usize,
}

impl<'a> Checker<'a> {
    pub(crate) fn new(edits: Taker<'a, Edit>, snapshots: Publisher<'a, Snapshot>, newest: &'a Newest, requests: Thread) -> Checker<'a> {
        Checker {
            edits,
            snapshots,
            newest,
            requests,
            #[cfg(test)]
            abandoned: 0,
        }
    }

    /// Checks edits as they come until the session is over, waiting for the next when there is none.
    pub(crate) fn run(mut self) {
        while !self.newest.ended() {
            if self.step() {
                self.requests.unpark();
            } else {
                thread::park();
            }
        }
    }

    /// Checks the newest edit there is, if any, and publishes its snapshot unless the check was abandoned. Says whether
    /// there was an edit to check.
    pub(crate) fn step(&mut self) -> bool {
        let Some(edit) = self.edits.take() else { return false };
        if let Some(snapshot) = self.check(*edit) {
            self.snapshots.publish(Box::new(snapshot));
        }
        true
    }

    /// Reads the book from an edit's texts, or gives the check up when a newer edit has been asked for.
    ///
    /// It looks after each phase, and only there: once the files are gathered (they come from disk), once the book is
    /// read, once the laws are compiled and evaluated, and once the importer's declarations are read. A check that is
    /// abandoned has cost no more than the phase it was in.
    pub(crate) fn check(&mut self, edit: Edit) -> Option<Snapshot> {
        let snapshot = self.read(edit);
        #[cfg(test)]
        if snapshot.is_none() {
            self.abandoned += 1;
        }
        snapshot
    }

    fn read(&self, edit: Edit) -> Option<Snapshot> {
        let generation = edit.generation;
        let live = || self.newest.holds(generation).then_some(());
        let files = files(edit);
        live()?;
        let list: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
        let mut book = Book::read(&list);
        live()?;
        // What `axiom check` says, the laws included: as the books stand at their end.
        let (laws, compiled) = axiom_laws::compile(&book);
        let outcome = axiom_laws::evaluate(&book, &laws, book.frontier);
        book.diagnostics.extend(compiled);
        book.diagnostics.extend(outcome.diagnostics);
        live()?;
        let mut declared = Declared::of(&book);
        book.diagnostics.extend(std::mem::take(&mut declared.diagnostics));
        live()?;
        let mut by_file: HashMap<u32, Vec<Json>> = HashMap::new();
        for d in &book.diagnostics {
            let Some(primary) = d.primary() else { continue };
            if (primary.file as usize) >= files.len() {
                continue;
            }
            by_file.entry(primary.file).or_default().push(crate::diagnostic(&book, d));
        }
        let diagnostics = files.into_iter().enumerate().map(|(file, (path, _))| (path, by_file.remove(&(file as u32)).unwrap_or_default())).collect();
        Some(Snapshot { generation, book, laws, declared, diagnostics })
    }
}

/// The files of the book, sorted: those under the root on disk, with the open documents over them.
fn files(edit: Edit) -> Vec<(String, String)> {
    let mut files = match &edit.root {
        Some(root) => axiom_model::project(root).unwrap_or_default(),
        None => Vec::new(),
    };
    for (path, text) in edit.open {
        match files.iter_mut().find(|(p, _)| *p == path) {
            Some(slot) => slot.1 = text,
            None => files.push((path, text)),
        }
    }
    files.sort();
    files
}

#[cfg(test)]
mod tests {
    use std::thread;

    use super::*;
    use crate::mailbox::Mailbox;

    fn open(text: &str) -> HashMap<String, String> {
        HashMap::from([("main.ax".to_owned(), text.to_owned())])
    }

    #[test]
    fn a_check_for_an_edit_that_is_no_longer_the_newest_is_abandoned_and_the_newer_is_checked() {
        let (mut edits, mut snapshots, newest) = (Mailbox::new(), Mailbox::new(), Newest::new());
        let (edit_in, edit_out) = edits.split();
        let (snapshot_in, snapshot_out) = snapshots.split();
        let mut line = Line::new(edit_in, snapshot_out, &newest, thread::current());
        let mut checker = Checker::new(edit_out, snapshot_in, &newest, thread::current());

        line.ask(None, open("base USD\n"));
        let first = checker.edits.take().expect("the first edit");
        line.ask(None, open("base EUR\n"));
        assert!(checker.check(*first).is_none(), "the first edit is stale once the second is asked for");
        assert_eq!(checker.abandoned, 1);
        assert!(line.arrived().is_none(), "an abandoned check publishes nothing");

        assert!(checker.step(), "the second edit is checked");
        assert!(!checker.step(), "and there is no third");
        assert_eq!(checker.abandoned, 1, "a check of the newest edit is not abandoned");
        let snapshot = line.arrived().expect("the second edit's snapshot");
        assert_eq!((snapshot.generation, line.newest()), (2, 2));
        assert_eq!(snapshot.book.sources[0].1, "base EUR\n");
    }

    #[test]
    fn an_edit_that_is_displaced_before_the_checker_takes_it_is_never_checked() {
        let (mut edits, mut snapshots, newest) = (Mailbox::new(), Mailbox::new(), Newest::new());
        let (edit_in, edit_out) = edits.split();
        let (snapshot_in, snapshot_out) = snapshots.split();
        let mut line = Line::new(edit_in, snapshot_out, &newest, thread::current());
        let mut checker = Checker::new(edit_out, snapshot_in, &newest, thread::current());
        for text in ["base USD\n", "base EUR\n", "base GBP\n"] {
            line.ask(None, open(text));
        }
        assert!(checker.step() && !checker.step(), "one check for the three edits");
        assert_eq!(checker.abandoned, 0);
        let snapshot = line.arrived().expect("a snapshot");
        assert_eq!((snapshot.generation, snapshot.book.sources[0].1.as_str()), (3, "base GBP\n"));
    }

    #[test]
    fn a_session_that_is_over_ends_the_checker() {
        let (mut edits, mut snapshots, newest) = (Mailbox::new(), Mailbox::new(), Newest::new());
        let (edit_in, edit_out) = edits.split();
        let (snapshot_in, snapshot_out) = snapshots.split();
        let mut line = Line::new(edit_in, snapshot_out, &newest, thread::current());
        let mut checker = Checker::new(edit_out, snapshot_in, &newest, thread::current());
        line.ask(None, open("base USD\n"));
        newest.end();
        assert!(checker.step(), "the edit is taken, and stale as soon as the session is over");
        assert_eq!(checker.abandoned, 1);
        checker.run(); // returns, instead of parking for an edit that will never come
        assert!(line.arrived().is_none());
    }
}
