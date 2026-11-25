//! What a place has from a day on.
//!
//! A slot is declared with a value (`blind false`), and a dated line changes it from a day: `2026-03-01 me now blind true`.
//! The same line sets a party's `sales-tax`: `2026-07-01 best-buy now sales-tax 9.125%`. The declared value holds from
//! the start and each change from its day; nothing is copied for a day. The changes of one place and slot are a run,
//! sorted by day, after the declared value, and a value on a day is found by binary search.
//!
//! The runs are one list each, sorted by place, then slot, then day, so a lookup is a `partition_point` on that key and
//! a change is only compared with its neighbours. Membership (`member`, `claimed-by`) and `owner` are not dated: a
//! marriage in the middle of a year is a new household from a day.

use axiom_core::{Day, Ratio};
use axiom_engine::Place;
use axiom_syntax::{Code, Diagnostic};

use crate::declare::remove_line;
use crate::{At, Facts, Value, Word};

/// `2026-03-01 me now blind true`: from `day`, a slot of `place` is `value`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Change {
    pub place: Place,
    pub slot: Word,
    pub day: Day,
    pub value: Value,
    /// The line that says it.
    pub at: At,
}

/// `2026-07-01 best-buy now sales-tax 9.125%`: from `day`, the sales tax a price paid to `place` includes is `rate`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Levy {
    pub place: Place,
    pub day: Day,
    pub rate: Ratio,
    pub at: At,
}

/// Every change the dated lines of a book make, after the values places and kinds declare.
#[derive(Default, Debug)]
pub struct Changes {
    changes: Vec<Change>,
    levies: Vec<Levy>,
}

impl Changes {
    pub(crate) fn push(&mut self, change: Change) {
        self.changes.push(change);
    }

    pub(crate) fn levy(&mut self, levy: Levy) {
        self.levies.push(levy);
    }

    /// What another file's lines say, after what this one does.
    pub(crate) fn append(&mut self, part: Changes) {
        self.changes.extend(part.changes);
        self.levies.extend(part.levies);
    }

    /// Puts the changes in the order they are read in, and says the second of two that set one thing on one day: neither
    /// is more recent than the other, so the later line is not kept, and the line that says it is the one to remove.
    pub(crate) fn settle(&mut self, facts: &Facts, found: &mut Vec<Diagnostic>) {
        self.changes.sort_by_key(|c| (c.place, c.slot, c.day));
        self.changes.dedup_by(|later, first| {
            let same = (later.place, later.slot, later.day) == (first.place, first.slot, first.day);
            if same {
                found.push(twice(facts, &format!("`{}` of `{}`", facts.word_name(later.slot), facts.place_name(later.place)), (later.day, later.at), first.at));
            }
            same
        });
        self.levies.sort_by_key(|l| (l.place, l.day));
        self.levies.dedup_by(|later, first| {
            let same = (later.place, later.day) == (first.place, first.day);
            if same {
                found.push(twice(facts, &format!("the `sales-tax` of `{}`", facts.place_name(later.place)), (later.day, later.at), first.at));
            }
            same
        });
    }

    /// The value a place's slot was given by the last change on or before `day`; none if no change is that early.
    pub fn slot(&self, place: Place, slot: Word, day: Day) -> Option<Value> {
        let end = self.changes.partition_point(|c| (c.place, c.slot, c.day) <= (place, slot, day));
        self.changes[..end].last().filter(|c| (c.place, c.slot) == (place, slot)).map(|c| c.value)
    }

    /// The rate a place's sales tax was given by the last change on or before `day`; none if no change is that early.
    pub fn sales_tax(&self, place: Place, day: Day) -> Option<Ratio> {
        let end = self.levies.partition_point(|l| (l.place, l.day) <= (place, day));
        self.levies[..end].last().filter(|l| l.place == place).map(|l| l.rate)
    }

    /// The changes of a place's slot, by day.
    pub(crate) fn of(&self, place: Place, slot: Word) -> impl Iterator<Item = &Change> {
        let start = self.changes.partition_point(|c| (c.place, c.slot) < (place, slot));
        self.changes[start..].iter().take_while(move |c| (c.place, c.slot) == (place, slot))
    }
}

/// The error for a thing set twice on one day, with the choice of which line to remove.
fn twice(facts: &Facts, what: &str, (day, later): (Day, At), first: At) -> Diagnostic {
    Diagnostic::error(Code::Duplicate, format!("{what} is set twice on {day}"))
        .at(later.file, later.span, "set again here")
        .with(first.file, first.span, "first set here")
        .choice("remove this line", vec![remove_line(facts, later)])
        .choice("remove the first line", vec![remove_line(facts, first)])
        .help("a day gives a thing one value: keep the line that is right, or give the other a day of its own")
}
