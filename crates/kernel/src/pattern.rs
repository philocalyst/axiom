//! Compiled, borrowed PEG programs for authored statement recognition.
//! Choice commits and repetitions are possessive. Scratch owns capture history;
//! neither a memo nor a program is copied during execution.
use crate::{Location, Sym};
use std::{collections::BTreeMap, ops::Range};
pub(crate) mod source;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct PatternId(pub u32);
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Capture {
    Payee,
    Code,
    Amount,
    Original,
    Date,
    Named(Sym),
}
impl Capture {
    pub const BUILTINS: [Self; 5] = [
        Self::Payee,
        Self::Code,
        Self::Amount,
        Self::Original,
        Self::Date,
    ];
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Class {
    Digit,
    Letter,
    Space,
    Alnum,
    Any,
    Rest,
    Start,
    End,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Op {
    Literal(Sym),
    Class(Class),
    Call(PatternId),
    Choice { len: u32 },
    Repeat { min: u8, max: Option<u8>, len: u32 },
    Capture { name: Capture, len: u32 },
}
#[derive(Clone, Debug)]
pub struct Pattern {
    pub name: Option<Sym>,
    pub location: Location,
    body: Range<usize>,
}
#[derive(Clone, Debug, Default)]
pub struct Programs {
    ops: Vec<Op>,
    rows: Vec<Pattern>,
    named: BTreeMap<Sym, PatternId>,
    pub owners: Vec<(Sym, PatternId)>,
}
impl Programs {
    pub fn named(&self, name: Sym) -> Option<PatternId> {
        self.named.get(&name).copied()
    }
    pub fn get(&self, id: PatternId) -> Option<&Pattern> {
        self.rows.get(id.0 as usize)
    }
    pub fn body(&self, id: PatternId) -> &[Op] {
        self.get(id).map_or(&[], |p| &self.ops[p.body.clone()])
    }
    pub fn iter(&self) -> impl Iterator<Item = (PatternId, &Pattern)> {
        self.rows
            .iter()
            .enumerate()
            .map(|(i, p)| (PatternId(i as u32), p))
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Found {
    pub start: usize,
    pub end: usize,
    pub literal: usize,
}
#[derive(Default)]
pub struct Scratch {
    literal: usize,
    captures: Vec<(Capture, Range<usize>)>,
}
impl Scratch {
    pub fn capture(&self, kind: Capture) -> Option<Range<usize>> {
        self.captures
            .iter()
            .rev()
            .find(|(k, _)| *k == kind)
            .map(|(_, r)| r.clone())
    }
    pub fn captures(&self) -> impl Iterator<Item = (Capture, Range<usize>)> + '_ {
        self.captures.iter().map(|(k, r)| (*k, r.clone()))
    }
    pub fn match_at(
        &mut self,
        book: &crate::Book,
        id: PatternId,
        text: &str,
        at: usize,
    ) -> Option<Found> {
        self.literal = 0;
        self.captures.clear();
        if !text.is_char_boundary(at) || book.patterns.get(id).is_none() {
            return None;
        }
        let end = Matcher {
            book,
            text,
            scratch: self,
        }
        .body(book.patterns.body(id), at, 0)?;
        Some(Found {
            start: at,
            end,
            literal: self.literal,
        })
    }
    pub fn find(
        &mut self,
        book: &crate::Book,
        id: PatternId,
        text: &str,
        from: usize,
    ) -> Option<Found> {
        let from = from.min(text.len());
        text.char_indices()
            .map(|(at, _)| at)
            .chain(std::iter::once(text.len()))
            .filter(|&at| at >= from)
            .find_map(|at| self.match_at(book, id, text, at))
    }
}
struct Matcher<'a, 's> {
    book: &'a crate::Book,
    text: &'a str,
    scratch: &'s mut Scratch,
}
impl Matcher<'_, '_> {
    fn body(&mut self, ops: &[Op], at: usize, depth: usize) -> Option<usize> {
        if depth > 64 {
            return None;
        }
        let (literal, captures) = (self.scratch.literal, self.scratch.captures.len());
        let result = self.sequence(ops, at, depth);
        if result.is_none() {
            self.scratch.literal = literal;
            self.scratch.captures.truncate(captures);
        }
        result
    }
    fn sequence(&mut self, ops: &[Op], mut pos: usize, depth: usize) -> Option<usize> {
        let mut at = 0;
        while let Some(op) = ops.get(at) {
            at += 1;
            pos = match *op {
                Op::Literal(sym) => {
                    let literal = self.book.text(sym);
                    let end = pos.checked_add(literal.len())?;
                    if !self.text.get(pos..end)?.eq_ignore_ascii_case(literal) {
                        return None;
                    }
                    self.scratch.literal += literal.len();
                    end
                }
                Op::Class(class) => step(class, self.text, pos)?,
                Op::Call(id) => self.body(self.book.patterns.body(id), pos, depth + 1)?,
                Op::Choice { len } => {
                    let mut ways = ops.get(at..)?;
                    let mut len = len as usize;
                    loop {
                        let (way, rest) = ways.split_at_checked(len)?;
                        if let Some(end) = self.body(way, pos, depth + 1) {
                            return Some(end);
                        }
                        match rest {
                            [Op::Choice { len: next }, tail @ ..] => {
                                len = *next as usize;
                                ways = tail;
                            }
                            last => return self.body(last, pos, depth + 1),
                        }
                    }
                }
                Op::Repeat { min, max, len } => {
                    let inner = ops.get(at..at + len as usize)?;
                    at += len as usize;
                    let (mut end, mut count) = (pos, 0u32);
                    while max.is_none_or(|max| count < u32::from(max)) {
                        let Some(next) = self.body(inner, end, depth + 1) else {
                            break;
                        };
                        count += 1;
                        if next == end {
                            count = count.max(u32::from(min));
                            break;
                        }
                        end = next;
                    }
                    if count < u32::from(min) {
                        return None;
                    }
                    end
                }
                Op::Capture { name, len } => {
                    let inner = ops.get(at..at + len as usize)?;
                    at += len as usize;
                    let end = self.body(inner, pos, depth + 1)?;
                    self.scratch.captures.push((name, pos..end));
                    end
                }
            };
        }
        Some(pos)
    }
}
fn step(class: Class, text: &str, at: usize) -> Option<usize> {
    match class {
        Class::Start => (at == 0).then_some(at),
        Class::End => (at == text.len()).then_some(at),
        Class::Rest => Some(text.len()),
        other => {
            let c = text.get(at..)?.chars().next()?;
            match other {
                Class::Digit => c.is_ascii_digit(),
                Class::Space => c.is_ascii_whitespace(),
                Class::Letter => c.is_alphabetic(),
                Class::Alnum => c.is_alphanumeric(),
                Class::Any => true,
                _ => false,
            }
            .then_some(at + c.len_utf8())
        }
    }
}
