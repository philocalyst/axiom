//! The written lines of a book: every line flows come from, numbered as `Row::source` numbers them.

use std::ops::{Index, IndexMut};

use axiom_core::{Arena, Day, Id};
use axiom_engine::Place;

use crate::{At, TermId};

/// A written line that flows come from: `flows.source` is its number, and every row it made shares it.
#[derive(Clone, Copy, Debug)]
pub struct Line {
    pub at: At,
    /// The `^code` the line carries, as an index into [`crate::Book::codes`].
    pub code: Option<u32>,
    /// `covers the year`, `for 2026`: the days its flows pay for, recognized as they pass.
    pub covers: Option<(Day, Day)>,
    /// Whether the line says what it is for: what it settles then does not say it for it.
    pub said_purpose: bool,
    /// `#repair of house`: the asset the line is about. A line says its own, so a leg is of an asset only when it says so.
    pub of: Option<Place>,
    /// `!` on the line: a law it would break is waived for it (an exception the line knows of, like an early
    /// withdrawal for a disability), and the law's price is not owed.
    pub waived: bool,
    /// The term of a contract whose occurrence the line is, or whose `also` it is: a planned flow is of it.
    pub term: Option<TermId>,
}

impl Line {
    /// A line at `at` that says nothing more of itself.
    pub const fn new(at: At) -> Line {
        Line { at, code: None, covers: None, said_purpose: false, of: None, waived: false, term: None }
    }
}

/// Every written line of a book, by the number its rows carry.
#[derive(Default)]
pub struct Lines(Arena<Line>);

impl Lines {
    /// A new written line, for the rows it will make.
    pub(crate) fn add(&mut self, line: Line) -> Id<Line> {
        self.0.push(line)
    }

    /// The line a row's `source` number names.
    pub fn id(source: u32) -> Id<Line> {
        Id::new(source)
    }

    /// Room for `more` lines beyond these.
    pub(crate) fn reserve(&mut self, more: usize) {
        self.0.reserve(more);
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }

    /// The lines of another table, numbered after these: what was line `n` of `other` is line `n` of the run this adds.
    pub(crate) fn append(&mut self, other: Lines) {
        self.0.append(other.0);
    }

    /// Every `^code` the lines carry, as `code` renumbers it.
    pub(crate) fn recode(&mut self, code: impl Fn(u32) -> u32) {
        for line in self.0.as_mut_slice() {
            line.code = line.code.map(&code);
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = &Line> {
        self.0.as_slice().iter()
    }
}

impl Index<Id<Line>> for Lines {
    type Output = Line;
    fn index(&self, id: Id<Line>) -> &Line {
        &self.0[id]
    }
}

impl IndexMut<Id<Line>> for Lines {
    fn index_mut(&mut self, id: Id<Line>) -> &mut Line {
        &mut self.0[id]
    }
}
