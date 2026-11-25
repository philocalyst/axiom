//! A law's view of the flow columns: the rows it admits, and what it counts from them (DESIGN §2.7).
//!
//! A law that watches flows begins with `when` and `unless` steps about what a row *is*: the subtree its purpose lies
//! in, whether it leaves or reaches a place of some kind or held at some entity, the kind of its unit. Each of those is
//! one scan of a column against a table built once per place, unit or purpose, so a conjunction of them is a few
//! [`Bits`] intersected, and the rows a law admits are known before the first row is visited.
//!
//! Only a prefix of the steps is hoisted. A step that reads a tally, a param, a slot or the amount ends it and stays
//! per row, with everything after it: it can fault, and moving a later condition before it would silence a fault the
//! row-by-row walk reports. A condition on the row alone cannot fault, so the prefix is exactly the rows the walk would
//! have let through.
//!
//! When all that is left after the prefix is counts of the row's amount, scaled by a constant (`amount`, `-amount`,
//! `amount * 3.8%`), the law is a filtered sum and needs no evaluator at all: each admitted row adds its recognized
//! slice to (owner, year, tally), and its provenance is the row. Anything else, a `require` over the running tally
//! included, is walked per row, but only over the rows admitted.

use std::ops::Range;

use axiom_core::{Bits, Ratio};
use axiom_engine::{Place, Purpose, Unit};
use axiom_model::Book;
use axiom_syntax::Span as Text;

use crate::eval::matches;
use crate::ir::{Cmp, ConstVal, Effect, Law, Laws, Matcher, Node, NodeId, Slot, StepKind, TallyId, Var};
use crate::value::{self, Got, Val};

/// The rows a law admits, and how it is run over them.
pub(crate) struct View {
    /// The rows its leading conditions let through.
    pub rows: Bits,
    /// How many steps those conditions were: the walk of a row starts after them.
    pub steps: usize,
    /// What it counts, when that is all it does after the conditions.
    pub sums: Option<Vec<Sum>>,
}

/// A `count` of the row's amount, scaled.
pub(crate) struct Sum {
    pub tally: TallyId,
    pub scaled: Scaled,
    /// The step, for naming a fault.
    pub span: Text,
}

/// An expression that is the amount of a row times a constant: evaluated with the arithmetic the evaluator uses.
pub(crate) enum Scaled {
    Amount,
    Number(Ratio),
    Neg(Box<Scaled>),
    Times(Box<Scaled>, Box<Scaled>),
}

impl Scaled {
    fn of(law: &Law, node: NodeId) -> Option<Scaled> {
        match &law.nodes[node as usize] {
            Node::Var(Var::Amount) => Some(Scaled::Amount),
            Node::Const(ConstVal::Num(r)) => Some(Scaled::Number(*r)),
            Node::Neg(a) => Some(Scaled::Neg(Box::new(Scaled::of(law, *a)?))),
            Node::Bin(Cmp::Mul, a, b) => Some(Scaled::Times(Box::new(Scaled::of(law, *a)?), Box::new(Scaled::of(law, *b)?))),
            _ => None,
        }
    }

    /// The value for a row whose amount is `amount`.
    pub fn at(&self, amount: Val) -> Got {
        match self {
            Scaled::Amount => Ok(amount),
            Scaled::Number(r) => Ok(Val::Num(*r)),
            Scaled::Neg(a) => value::neg(a.at(amount)?),
            Scaled::Times(a, b) => value::mul(a.at(amount)?, b.at(amount)?),
        }
    }
}

/// What it takes to turn a question about a row into a scan: the book, its laws, and whose books these are.
pub(crate) struct Columns<'a> {
    pub book: &'a Book,
    pub laws: &'a Laws,
    pub owner: Place,
}

impl Columns<'_> {
    pub fn view(&self, law: &Law) -> View {
        let mut rows = Bits::all(self.book.flows.len());
        let mut steps = 0;
        for step in &law.steps {
            let admitted = match step.kind {
                StepKind::When(n) => self.holds(law, n, true),
                StepKind::Unless(n) => self.holds(law, n, false),
                _ => None,
            };
            let Some(admitted) = admitted else { break };
            rows.and(&admitted);
            steps += 1;
        }
        View { rows, steps, sums: sums(law, steps) }
    }

    /// The rows where the condition at `node` comes out `wanted`, if it is a question about the row alone.
    fn holds(&self, law: &Law, node: NodeId, wanted: bool) -> Option<Bits> {
        match &law.nodes[node as usize] {
            Node::Not(a) => self.holds(law, *a, !wanted),
            // Both sides true, or either side false: an intersection. Either true, or both false: a union.
            Node::And(a, b) => self.both(law, *a, *b, wanted, wanted),
            Node::Or(a, b) => self.both(law, *a, *b, wanted, !wanted),
            Node::Is(left, range) => self.is(law, *left, range, wanted),
            _ => None,
        }
    }

    fn both(&self, law: &Law, a: NodeId, b: NodeId, wanted: bool, intersect: bool) -> Option<Bits> {
        let (mut x, y) = (self.holds(law, a, wanted)?, self.holds(law, b, wanted)?);
        if intersect { x.and(&y) } else { x.or(&y) }
        Some(x)
    }

    /// The rows where `left is ...` comes out `wanted`: the column named by `left`, looked up in a table of which of
    /// its values the matchers name.
    fn is(&self, law: &Law, left: NodeId, range: &Range<u32>, wanted: bool) -> Option<Bits> {
        let book = self.book;
        let f = &book.flows;
        let matchers = &law.matchers[range.start as usize..range.end as usize];
        // What a slot names is the subject's to say, row by row.
        if matchers.iter().any(|m| matches!(m, Matcher::Slot(_))) {
            return None;
        }
        let table = |len: usize, value: fn(usize) -> Val| -> Vec<bool> {
            (0..len).map(|k| matchers.iter().any(|m| matches(book, self.laws, self.owner, value(k), m)) == wanted).collect()
        };
        let n = f.len();
        match &law.nodes[left as usize] {
            Node::Var(Var::From) => {
                let places = table(book.places.len(), |k| Val::Place(Place(k as u32)));
                Some(Bits::from_fn(n, |i| places[f.from[i].0 as usize]))
            }
            Node::Var(Var::To) => {
                let places = table(book.places.len(), |k| Val::Place(Place(k as u32)));
                Some(Bits::from_fn(n, |i| places[f.to[i].0 as usize]))
            }
            // A flow tied to nothing is the owner's own.
            Node::Var(Var::Tie) => {
                let places = table(book.places.len(), |k| Val::Place(Place(k as u32)));
                Some(Bits::from_fn(n, |i| places[if f.tie[i] == Place::NONE { self.owner } else { f.tie[i] }.0 as usize]))
            }
            Node::Var(Var::Purpose) => {
                let purposes = table(book.purposes.len(), |k| Val::Purpose(Purpose(k as u32)));
                Some(Bits::from_fn(n, |i| purposes[f.purpose[i].0 as usize]))
            }
            Node::Var(Var::Code) => {
                let codes = table(book.codes.len(), |k| Val::Code(k as u32));
                // A line that carries no code is none of the codes a matcher names.
                Some(Bits::from_fn(n, |i| book.line(i).code.map_or(!wanted, |code| codes[code as usize])))
            }
            Node::Field(of, Slot::Unit) if matches!(law.nodes[*of as usize], Node::Var(Var::Amount)) => {
                let units = table(book.units.len(), |k| Val::Unit(Unit(k as u16)));
                Some(Bits::from_fn(n, |i| units[f.unit[i].0 as usize]))
            }
            _ => None,
        }
    }
}

/// The counts of a law from step `from` on, if they are all it does.
fn sums(law: &Law, from: usize) -> Option<Vec<Sum>> {
    law.steps[from..]
        .iter()
        .map(|step| match step.kind {
            StepKind::Effect(Effect::Count(c)) => Some(Sum { tally: c.tally, scaled: Scaled::of(law, c.amount)?, span: step.span }),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use axiom_model::{Book, Source};

    use super::*;
    use crate::eval::{Eval, Occasion, Sight};
    use crate::held::Held;
    use crate::ir::Trigger;
    use crate::sourcing::Sourcing;
    use crate::tally::Store;

    /// An example book, read as `axiom` reads a project.
    fn example(dir: &str) -> Book {
        let files = axiom_model::project(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(dir)).unwrap();
        let sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
        Book::read(&sources)
    }

    /// Whether the leading `steps` of a law let row `i` through when the evaluator walks them, as it did for every row
    /// before they were scans.
    fn walked(columns: &Columns, law: &Law, steps: usize, i: usize) -> bool {
        let f = &columns.book.flows;
        let occ = Occasion {
            from: Some(f.from[i]),
            to: Some(f.to[i]),
            purpose: Some(f.purpose[i]),
            tie: Some(f.tie[i]),
            amount: Some(Val::Money(f.amount[i], f.unit[i])),
            ..Occasion::default()
        };
        let (store, held) = (Store::default(), Held::new(columns.book));
        let sight = Sight { book: columns.book, laws: columns.laws, store: &store, held: &held, sourcing: &Sourcing::default() };
        let mut eval = Eval::new(sight, law, columns.owner, columns.owner, (f.day[i], f.day[i].year()), occ);
        law.steps[..steps].iter().all(|step| match step.kind {
            StepKind::When(n) => matches!(eval.get(n).and_then(Val::truth), Ok(true)),
            StepKind::Unless(n) => matches!(eval.get(n).and_then(Val::truth), Ok(false)),
            _ => unreachable!("only conditions are hoisted"),
        })
    }

    /// Every law that watches flows, over every row of the book: its mask is the rows the walk admits. Returns how
    /// many conditions were hoisted and how many laws came out as sums, so a test can see it looked at something.
    fn masks_agree_with_the_walk(book: &Book) -> (usize, usize) {
        let (laws, compiled) = crate::compile(book);
        assert!(compiled.iter().all(|d| d.severity != axiom_syntax::Severity::Error), "the laws compile");
        let owner = laws.resident.as_ref().expect("a resident").place;
        let columns = Columns { book, laws: &laws, owner };
        let (mut hoisted, mut summed) = (0, 0);
        for law in laws.laws.iter().filter(|l| matches!(l.trigger, Trigger::In | Trigger::Out | Trigger::Flow)) {
            let view = columns.view(law);
            for i in 0..book.flows.len() {
                assert_eq!(view.rows.contains(i), walked(&columns, law, view.steps, i), "law `{}`, row {i}", law.name);
            }
            hoisted += view.steps;
            summed += usize::from(view.sums.is_some());
        }
        (hoisted, summed)
    }

    #[test]
    fn a_laws_mask_is_the_rows_the_walk_admitted_in_the_household() {
        let (hoisted, summed) = masks_agree_with_the_walk(&example("02-household"));
        assert!(hoisted > 0 && summed > 0, "{hoisted} conditions, {summed} sums");
    }

    #[test]
    fn a_laws_mask_is_the_rows_the_walk_admitted_in_the_studio_whose_costs_are_tied_to_it() {
        let (hoisted, summed) = masks_agree_with_the_walk(&example("11-sam"));
        assert!(hoisted > 0 && summed > 0, "{hoisted} conditions, {summed} sums");
    }

    #[test]
    fn a_laws_mask_is_the_rows_the_walk_admitted_in_the_budgeter() {
        let (hoisted, summed) = masks_agree_with_the_walk(&example("10-budgeter"));
        assert!(hoisted > 0 && summed > 0, "{hoisted} conditions, {summed} sums");
    }
}
