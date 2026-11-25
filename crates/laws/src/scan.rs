//! Finding laws and params in the sources of a book.
//!
//! The model reads a book's declarations; the laws are read here, from the same documents, so the model need not
//! carry them. A source file is a flat table of lines (`axiom_syntax::Document`): an item in column 0, its body
//! indented under it. This module walks that table and keeps, for every `law`, its trigger and steps as written
//! (`syntax::Expr`), and for every `param` its rows.
//!
//! A law is found wherever it is written: at the top of a file, in a kind, in a purpose, or under a place (an account
//! or an entity), where it governs that place alone.

use std::collections::HashSet;

use axiom_core::{Day, Id};
use axiom_model::{Book, Item, Period, SystemInfo};
use axiom_syntax::{Code, Diagnostic, Document, Kind, Span, Token, Vocabulary};

use crate::ir::{Origin, Quantity};
use crate::syntax::{Cursor, Expr, ExprKind, Parsed};
use crate::words::{Each, Holds, Keyword, Occasion, StepWord, TriggerWord, Unmodelled};

/// The text of the `///` block above a law, with the two paragraphs that matter pulled out.
#[derive(Clone, Debug, Default)]
pub struct Doc {
    pub text: String,
}

impl Doc {
    fn paragraphs(&self) -> impl Iterator<Item = &str> {
        self.text.split("\n\n").map(str::trim).filter(|p| !p.is_empty())
    }

    /// The first paragraph: what the law says and why, for a note under a violation.
    pub fn note(&self) -> Option<&str> {
        self.paragraphs().next().filter(|p| !p.starts_with("To fix:"))
    }

    /// The paragraph that begins `To fix:`, for the help under a violation.
    pub fn fix(&self) -> Option<&str> {
        self.paragraphs().find(|p| p.starts_with("To fix:"))
    }
}

pub(crate) enum RawOwner {
    System,
    Kind(String),
    Purpose(String),
    /// A law written under this place.
    Place(String),
}

pub(crate) enum RawTrigger {
    In,
    Out,
    Gain,
    Flow,
    Closing { month: u32, day: u32 },
    /// `always`: after every day the subject changes.
    Always,
    /// `on spend`: when restricted money of the subject is spent.
    Spend,
    /// `by EXPRESSION`: on the day the expression names, for each subject it names one.
    By(Expr),
    /// `each year by EXPRESSION`: for each year, on the day the expression names with `year` that year.
    Annual(Expr),
    /// `each year`, `each month`: on the last day of every period.
    Each(Period),
}

pub(crate) enum RawEffect {
    Count { amount: Expr, name: (String, Span) },
    Owe { amount: Expr, to: (String, Span), by: Option<Expr>, name: Option<(String, Span)> },
}

pub(crate) enum RawStepKind {
    When(Expr),
    Unless(Expr),
    Let(String, Expr),
    Effect(RawEffect),
    Require { cond: Expr, otherwise: Vec<RawEffect>, message: Option<String>, warn: bool },
    /// `consume AMOUNT`: basis taken from an asset.
    Consume(Expr),
    /// `carry AMOUNT to UNIT within SPAN`: a loss carried into the basis of the lots of a commodity bought around the sale.
    Carry { amount: Expr, to: Expr, within: Expr },
    /// `derive`: an effect on lots, which the lots stage owns.
    Unmodelled(String),
}

pub(crate) struct RawStep {
    pub span: Span,
    pub kind: RawStepKind,
}

pub(crate) struct RawLaw {
    pub file: u32,
    pub system: Origin,
    pub name: String,
    pub name_span: Span,
    pub overrides: Option<(String, Span)>,
    pub doc: Doc,
    pub owner: RawOwner,
    /// Written under `extend KIND` by a system that does not declare the kind.
    pub extends: bool,
    pub trigger: RawTrigger,
    pub trigger_span: Span,
    pub steps: Vec<RawStep>,
}

pub(crate) enum RawValue {
    Money(String, String),
    /// `0.70 USD per MI`: an amount a unit of something is worth.
    Rate(String, String, String),
    Number(String),
    Schedule(Vec<(String, String, String)>),
}

pub(crate) struct RawRow {
    pub span: Span,
    pub from: Option<Day>,
    pub keys: Vec<String>,
    pub value: RawValue,
}

pub(crate) struct RawParam {
    pub file: u32,
    pub system: Origin,
    pub name: String,
    pub name_span: Span,
    pub rows: Vec<RawRow>,
}

/// A `tally NAME` line: a tally said to exist before any law counts into it, and what it holds.
pub(crate) struct RawTally {
    pub file: u32,
    pub system: Origin,
    pub name: String,
    pub name_span: Span,
    /// The whole line, for the fix that takes it out.
    pub line: Span,
    pub holds: Quantity,
    /// The word after the name that says what it holds, when the line has one.
    pub holds_span: Option<Span>,
    pub doc: Doc,
}

/// `use NAME` lines: the name and where it was written.
pub(crate) type Uses = Vec<(String, u32, Span)>;

/// A system a file declares, with what it uses.
pub(crate) struct SystemDef {
    pub system: Id<SystemInfo>,
    pub file: u32,
    pub uses: Uses,
}

/// Everything found in the sources.
#[derive(Default)]
pub(crate) struct Scan {
    /// What the files that say no `system` use.
    pub project: Uses,
    pub systems: Vec<SystemDef>,
    pub laws: Vec<RawLaw>,
    pub params: Vec<RawParam>,
    pub tallies: Vec<RawTally>,
    pub diagnostics: Vec<Diagnostic>,
}

pub(crate) fn scan(book: &Book, units: &HashSet<String>) -> Scan {
    let mut out = Scan::default();
    let docs: Vec<Document<'_>> = book.sources.iter().map(|(_, text)| Document::parse(text)).collect();
    for (file, doc) in docs.iter().enumerate() {
        let system = system_of(&mut out, book, file as u32, doc);
        Reader { doc, file: file as u32, system, units, out: &mut out }.items();
    }
    out
}

/// The system a file declares, or the project when it declares none; its `use` lines either way. The model has read
/// every name a `system` line gives, so the id is the one it minted.
fn system_of(out: &mut Scan, book: &Book, file: u32, doc: &Document<'_>) -> Origin {
    let line_of = |item: Item| doc.items().filter_map(move |(_, line)| match doc.tokens(line) {
        [first, name, ..] if Item::of(doc.text(first.span)) == Some(item) => Some(name),
        _ => None,
    });
    let uses: Uses = line_of(Item::Use).map(|name| (doc.text(name.span).to_owned(), file, name.span)).collect();
    match line_of(Item::System).find_map(|name| book.system(doc.text(name.span))) {
        Some(system) => {
            out.systems.push(SystemDef { system, file, uses });
            Origin::System(system)
        }
        None => {
            out.project.extend(uses);
            Origin::Project
        }
    }
}

struct Reader<'a, 's> {
    doc: &'a Document<'s>,
    file: u32,
    system: Origin,
    units: &'a HashSet<String>,
    out: &'a mut Scan,
}

impl<'a, 's> Reader<'a, 's> {
    fn cursor(&self, tokens: &'a [Token]) -> Cursor<'a, 's> {
        Cursor::new(self.doc, self.file, tokens, self.units)
    }

    fn items(&mut self) {
        let doc = self.doc;
        for (index, line) in doc.items() {
            let t = doc.tokens(line);
            let Some(first) = t.first().filter(|t| t.kind == Kind::Word) else { continue };
            match Item::of(doc.text(first.span)) {
                Some(Item::Law) => self.law(index, RawOwner::System, false),
                Some(Item::Param) => self.param(index),
                Some(Item::Tally) => self.tally(index),
                Some(Item::Kind) => self.kind(index, false),
                Some(Item::Extend) => self.kind(index, true),
                Some(Item::Purpose) => self.purpose(index),
                Some(Item::Entity | Item::Account | Item::Asset) => self.place(index),
                _ => {}
            }
        }
    }

    /// The laws written in a kind govern every place of it, and so do those another system adds with `extend KIND`.
    fn kind(&mut self, index: u32, extends: bool) {
        let doc = self.doc;
        let t = doc.tokens(&doc.lines[index as usize]);
        let Some(name) = t.get(1).map(|t| doc.text(t.span).to_owned()) else { return };
        for (child, line) in doc.children(index) {
            if doc.tokens(line).first().is_some_and(|t| Item::of(doc.text(t.span)) == Some(Item::Law)) {
                self.law(child, RawOwner::Kind(name.clone()), extends);
            }
        }
    }

    fn purpose(&mut self, index: u32) {
        let doc = self.doc;
        let t = doc.tokens(&doc.lines[index as usize]);
        let Some(name) = t.get(1).map(|t| doc.text(t.span).to_owned()) else { return };
        for (child, line) in doc.children(index) {
            if doc.tokens(line).first().is_some_and(|t| Item::of(doc.text(t.span)) == Some(Item::Law)) {
                self.law(child, RawOwner::Purpose(name.clone()), false);
            }
        }
    }

    /// The laws written under a place declaration (`entity me : person`, `girokonto : deposit`, `asset house : home`),
    /// and under the accounts nested in it. A law there governs that place alone.
    fn place(&mut self, index: u32) {
        let doc = self.doc;
        let names = place_names(doc, index);
        for (child, line) in doc.children(index) {
            let t = doc.tokens(line);
            match t.first().and_then(|t| Item::of(doc.text(t.span))) {
                Some(Item::Law) => names.iter().for_each(|name| self.law(child, RawOwner::Place(name.clone()), false)),
                _ if t.get(1).is_some_and(|colon| doc.text(colon.span) == ":") => self.place(child),
                _ => {}
            }
        }
    }

    /// The `///` block directly above line `index`, at its indentation, with no blank line between.
    fn doc_above(&self, index: u32) -> Doc {
        let doc = self.doc;
        let line = &doc.lines[index as usize];
        let mut lines: Vec<&str> = Vec::new();
        let (mut at, mut next_start) = (index as usize, line.span.start as usize);
        while at > 0 {
            let prev = &doc.lines[at - 1];
            let t = doc.tokens(prev);
            let gap = &doc.source[prev.span.end as usize..next_start];
            if prev.indent != line.indent || t.len() != 1 || t[0].kind != Kind::Doc || gap.matches('\n').count() > 1 {
                break;
            }
            let text = doc.text(t[0].span).trim_start_matches('/').trim();
            lines.push(text);
            (at, next_start) = (at - 1, prev.span.start as usize);
        }
        lines.reverse();
        let paragraphs: Vec<String> = lines.split(|l| l.is_empty()).map(|p| p.join(" ")).filter(|p| !p.is_empty()).collect();
        Doc { text: paragraphs.join("\n\n") }
    }

    fn law(&mut self, index: u32, owner: RawOwner, extends: bool) {
        let doc = self.doc;
        let line = &doc.lines[index as usize];
        let tokens = doc.tokens(line);
        let mut c = self.cursor(tokens);
        c.pos = 1;
        let Ok((name, name_span)) = c.name("a law name") else {
            self.out.diagnostics.push(c.error("a law needs a name", "write `law NAME`"));
            return;
        };
        let overrides = if c.eat(Keyword::Overrides) { c.name("the law it wins over").ok() } else { None };
        let doc_text = self.doc_above(index);
        let mut law = RawLaw {
            file: self.file,
            system: self.system,
            name,
            name_span,
            overrides,
            doc: doc_text,
            owner,
            extends,
            trigger: RawTrigger::In,
            trigger_span: line.span,
            steps: Vec::new(),
        };
        let mut children = doc.children(index);
        let Some((_, trigger_line)) = children.next() else {
            self.out.diagnostics.push(no_trigger(self.file, &law));
            return;
        };
        let (trigger, filter) = match self.trigger(trigger_line) {
            Ok(found) => found,
            Err(d) => {
                self.out.diagnostics.push(d);
                return;
            }
        };
        law.trigger = trigger;
        law.trigger_span = trigger_line.span;
        if let Some(filter) = filter {
            law.steps.push(RawStep { span: trigger_line.span, kind: RawStepKind::When(filter) });
        }
        let mut damaged = false;
        for (step_index, step_line) in children {
            match self.step(step_index, step_line) {
                Ok(step) => law.steps.push(step),
                Err(d) => {
                    self.out.diagnostics.push(d);
                    damaged = true;
                }
            }
        }
        if !damaged {
            self.out.laws.push(law);
        }
    }

    /// A trigger line, and the `when from is X | Y` it implies.
    fn trigger(&self, line: &'a axiom_syntax::Line) -> Parsed<(RawTrigger, Option<Expr>)> {
        let doc = self.doc;
        let tokens = doc.tokens(line);
        let mut c = self.cursor(tokens);
        let word = c.word().unwrap_or("");
        match TriggerWord::of(word) {
            Some(TriggerWord::On) => {
                c.pos = 1;
                let (which, span) = c.name("a trigger: `in`, `out`, `gain`, `flow` or `spend`")?;
                let Some(occasion) = Occasion::of(&which) else {
                    let mut d = Diagnostic::error(Code::UnknownTrigger, format!("`on {which}` is not a trigger")).at(self.file, span, "not a trigger");
                    for near in Occasion::nearest(&which) {
                        d = d.fix(format!("did you mean `{}`?", near.word()), vec![axiom_syntax::Edit { file: self.file, span, text: near.word().to_owned() }]);
                    }
                    return Err(d.help("triggers are `on in`, `on out`, `on gain`, `on flow`, `on spend`, `always`, `by DATE`, `each month`, `each year`, `each year closing MM-DD`, `each year by DAY`"));
                };
                let trigger = occasion.trigger();
                let filter = if c.is(Keyword::From) || c.is(Keyword::To) {
                    let start = c.pos;
                    let side = c.bump().map(|t| (c.text(t).to_owned(), t.span)).expect("a word was there");
                    let alternatives = c.alternatives()?;
                    let subject = Expr { span: side.1, kind: ExprKind::Word(side.0) };
                    Some(Expr { span: c.since(start), kind: ExprKind::Is(Box::new(subject), alternatives) })
                } else {
                    None
                };
                Ok((trigger, filter))
            }
            Some(TriggerWord::Each) => {
                c.pos = 1;
                let (period, _) = c.name("`month` or `year`")?;
                match Each::of(&period) {
                    Some(Each::Year) if c.eat(Keyword::By) => Ok((RawTrigger::Annual(c.expr()?), None)),
                    Some(Each::Year) if c.eat(Keyword::Closing) => {
                        let t = c.bump().ok_or_else(|| c.error("expected a day such as `04-15`", "the line ends here"))?;
                        let text = c.text(t);
                        let day = text.split_once('-').and_then(|(m, d)| Some((m.parse().ok()?, d.parse().ok()?)));
                        match day {
                            Some((month, day)) if (1..=12).contains(&month) && (1..=31).contains(&day) => Ok((RawTrigger::Closing { month, day }, None)),
                            _ => Err(Diagnostic::error(Code::Syntax, format!("`{text}` is not a month and day")).at(self.file, t.span, "write it as `04-15`")),
                        }
                    }
                    Some(each) => Ok((RawTrigger::Each(each.period()), None)),
                    None => Err(Diagnostic::error(Code::UnknownPeriod, format!("`each {period}` is not a period"))
                        .at(self.file, c.here(), "`month` or `year`")
                        .help("write `each month`, `each year`, `each year closing MM-DD` or `each year by DAY`")),
                }
            }
            Some(TriggerWord::Always) => Ok((RawTrigger::Always, None)),
            Some(TriggerWord::By) => {
                c.pos = 1;
                Ok((RawTrigger::By(c.expr()?), None))
            }
            None => Err(Diagnostic::error(Code::ExpectedTrigger, "a law begins with its trigger")
                .at(self.file, line.span, "expected `on in`, `on gain`, `each year closing MM-DD`, ...")
                .help("start the body with a trigger line")),
        }
    }

    fn step(&self, index: u32, line: &'a axiom_syntax::Line) -> Parsed<RawStep> {
        let doc = self.doc;
        let tokens = doc.tokens(line);
        let mut c = self.cursor(tokens);
        let Some(first) = c.bump().filter(|t| t.kind == Kind::Word) else {
            return Err(c.error("expected a step", "a step begins with `when`, `let`, `count`, ..."));
        };
        let word = c.text(first);
        let kind = match StepWord::of(word) {
            Some(StepWord::When) => RawStepKind::When(c.expr()?),
            Some(StepWord::Unless) => RawStepKind::Unless(c.expr()?),
            Some(StepWord::Let) => {
                let (name, _) = c.name("a name to bind")?;
                c.expect_mark("=", "`let NAME = EXPRESSION`")?;
                RawStepKind::Let(name, c.expr()?)
            }
            Some(step @ (StepWord::Count | StepWord::Owe)) => RawStepKind::Effect(self.effect(&mut c, step)?),
            Some(StepWord::Warn) => {
                let cond = c.expr()?;
                let message = c.message();
                RawStepKind::Require { cond, otherwise: Vec::new(), message, warn: true }
            }
            Some(StepWord::Require) => {
                let cond = c.expr()?;
                let mut otherwise = Vec::new();
                while c.eat(Keyword::Else) {
                    otherwise.push(self.else_effect(&mut c)?);
                }
                let mut message = c.message();
                for (_, child) in doc.children(index) {
                    let mut cc = self.cursor(doc.tokens(child));
                    cc.expect(Keyword::Else, "only `else EFFECT` goes under a `require`")?;
                    otherwise.push(self.else_effect(&mut cc)?);
                    message = cc.message().or(message);
                }
                RawStepKind::Require { cond, otherwise, message, warn: false }
            }
            Some(StepWord::Consume) => RawStepKind::Consume(c.expr()?),
            Some(StepWord::Carry) => {
                let amount = c.expr()?;
                c.expect(Keyword::To, "`carry` names the commodity its loss goes to: `carry -gain to amount.unit within 30d`")?;
                let to = c.expr()?;
                c.expect(Keyword::Within, "`carry` names how near the sale the lots were bought: `within 30d`")?;
                RawStepKind::Carry { amount, to, within: c.expr()? }
            }
            None if Unmodelled::of(word).is_some() => return Ok(RawStep { span: line.span, kind: RawStepKind::Unmodelled(word.to_owned()) }),
            None => {
                let mut d = Diagnostic::error(Code::UnknownStep, format!("unknown step `{word}`")).at(self.file, first.span, "not a step of a law");
                for near in StepWord::nearest(word) {
                    d = d.fix(format!("did you mean `{}`?", near.word()), vec![axiom_syntax::Edit { file: self.file, span: first.span, text: near.word().to_owned() }]);
                }
                return Err(d.help("steps are `when`, `unless`, `let`, `count`, `owe`, `consume`, `carry`, `require` and `warn`"));
            }
        };
        if !c.done() {
            return Err(c.error(format!("`{}` does not belong here", c.text(c.peek().expect("not done"))), "this ends the step").with(self.file, first.span, format!("`{word}` ends before it")));
        }
        Ok(RawStep { span: line.span, kind })
    }

    fn else_effect(&self, c: &mut Cursor<'a, 's>) -> Parsed<RawEffect> {
        let (word, span) = c.name("`owe` or `count` after `else`")?;
        match StepWord::of(&word) {
            Some(step @ (StepWord::Owe | StepWord::Count)) => self.effect(c, step),
            _ => Err(Diagnostic::error(Code::UnknownStep, format!("`else {word}` is not an effect")).at(self.file, span, "`owe` or `count` here")),
        }
    }

    /// `count EXPR as NAME`, or `owe EXPR to ENTITY [by EXPR] [as NAME]`, after the word.
    fn effect(&self, c: &mut Cursor<'a, 's>, step: StepWord) -> Parsed<RawEffect> {
        let amount = c.expr()?;
        if step == StepWord::Count {
            c.expect(Keyword::As, "`count` names the tally it adds to: `count amount as wages`")?;
            let name = c.name("the tally's name")?;
            return Ok(RawEffect::Count { amount, name });
        }
        c.expect(Keyword::To, "`owe` names who is owed: `owe 10% * gain to irs`")?;
        let to = c.name("the entity owed")?;
        let by = if c.eat(Keyword::By) { Some(c.expr()?) } else { None };
        let name = if c.eat(Keyword::As) { Some(c.name("a name for the obligation")?) } else { None };
        Ok(RawEffect::Owe { amount, to, by, name })
    }

    /// `tally NAME` or `tally NAME number`, with the doc above it.
    fn tally(&mut self, index: u32) {
        let doc = self.doc;
        let line = &doc.lines[index as usize];
        let mut c = self.cursor(doc.tokens(line));
        c.pos = 1;
        let (name, name_span) = match c.name("the name of a tally") {
            Ok(found) => found,
            Err(d) => {
                self.out.diagnostics.push(d.help("write `tally NAME`, or `tally NAME number` for a tally of plain numbers"));
                return;
            }
        };
        let (holds, holds_span) = match c.bump() {
            None => (Quantity::Money, None),
            Some(t) => match Holds::of(c.text(t)).filter(|_| t.kind == Kind::Word) {
                Some(holds) => (holds.quantity(), Some(t.span)),
                None => {
                    let word = c.text(t);
                    let mut d = Diagnostic::error(Code::Syntax, format!("a tally holds `amount` or `number`, not `{word}`")).at(self.file, t.span, "not what a tally holds");
                    for near in Holds::nearest(word) {
                        d = d.fix(format!("did you mean `{}`?", near.word()), vec![axiom_syntax::Edit { file: self.file, span: t.span, text: near.word().to_owned() }]);
                    }
                    self.out.diagnostics.push(d.help("write `tally NAME` for amounts, or `tally NAME number` for plain numbers"));
                    return;
                }
            },
        };
        if let Some(extra) = c.peek() {
            let d = Diagnostic::error(Code::Syntax, format!("`{}` does not belong on a `tally` line", c.text(extra))).at(self.file, extra.span, "this ends the line");
            self.out.diagnostics.push(d.help("a tally line is `tally NAME` or `tally NAME number`; what the tally is goes in the doc comment above it"));
            return;
        }
        let tally = RawTally { file: self.file, system: self.system, name, name_span, line: line.span, holds, holds_span, doc: self.doc_above(index) };
        self.out.tallies.push(tally);
    }

    fn param(&mut self, index: u32) {
        let doc = self.doc;
        let t = doc.tokens(&doc.lines[index as usize]);
        let Some(name) = t.get(1).filter(|t| t.kind == Kind::Word) else { return };
        let mut param = RawParam { file: self.file, system: self.system, name: doc.text(name.span).to_owned(), name_span: name.span, rows: Vec::new() };
        for (_, line) in doc.children(index) {
            match self.row(line) {
                Ok(row) => param.rows.push(row),
                Err(d) => self.out.diagnostics.push(d),
            }
        }
        self.out.params.push(param);
    }

    /// One row: an optional year or date, key names, then a value (an amount, a number, or a schedule).
    fn row(&self, line: &axiom_syntax::Line) -> Parsed<RawRow> {
        let doc = self.doc;
        let t = doc.tokens(line);
        let mut i = 0;
        let mut from = None;
        let has_value_after = |i: usize| t[i + 1..].iter().any(|t| t.kind == Kind::Number);
        if let Some(first) = t.first() {
            let text = doc.text(first.span);
            if first.kind == Kind::Date {
                from = Day::parse(text.as_bytes());
                i = 1;
            } else if first.kind == Kind::Number && text.len() == 4 && text.bytes().all(|b| b.is_ascii_digit()) && has_value_after(0) {
                from = text.parse().ok().and_then(|y| Day::from_ymd(y, 1, 1));
                i = 1;
            }
        }
        let mut keys = Vec::new();
        while t.get(i).is_some_and(|t| t.kind == Kind::Word) {
            keys.push(doc.text(t[i].span).to_owned());
            i += 1;
        }
        let rest = &t[i..];
        let bad = |what: &str| Diagnostic::error(Code::ParamRow, what.to_owned()).at(self.file, line.span, "a row is `[YEAR] KEY... VALUE`");
        if rest.is_empty() {
            return Err(bad("this row has no value"));
        }
        let mut brackets: Vec<Vec<Token>> = vec![Vec::new()];
        for token in rest {
            if token.kind == Kind::Mark && doc.text(token.span) == "|" {
                brackets.push(Vec::new());
            } else {
                brackets.last_mut().expect("one at least").push(*token);
            }
        }
        let texts = |b: &[Token]| b.iter().map(|t| doc.text(t.span).to_owned()).collect::<Vec<_>>();
        let value = match (brackets.len(), texts(&brackets[0]).as_slice()) {
            (1, [n]) if rest[0].kind == Kind::Number => RawValue::Number(n.clone()),
            (1, [n, u]) if rest[0].kind == Kind::Number => RawValue::Money(n.clone(), u.clone()),
            (1, [n, u, per, of]) if rest[0].kind == Kind::Number && Keyword::of(per) == Some(Keyword::Per) => RawValue::Rate(n.clone(), u.clone(), of.clone()),
            _ => {
                let mut schedule = Vec::new();
                for b in &brackets {
                    match texts(b).as_slice() {
                        [n, u, r] => schedule.push((n.clone(), u.clone(), r.clone())),
                        _ => return Err(bad("a schedule is `THRESHOLD UNIT RATE | THRESHOLD UNIT RATE ...`")),
                    }
                }
                RawValue::Schedule(schedule)
            }
        };
        Ok(RawRow { span: line.span, from, keys, value })
    }
}

/// The names a declaration line gives: `entity aldi, kroger : grocer` gives both, `girokonto : deposit` one.
fn place_names(doc: &Document<'_>, index: u32) -> Vec<String> {
    let tokens = doc.tokens(&doc.lines[index as usize]);
    let keyword = tokens.first().is_some_and(|t| matches!(Item::of(doc.text(t.span)), Some(Item::Entity | Item::Account | Item::Asset)));
    tokens[usize::from(keyword)..].iter().take_while(|t| doc.text(t.span) != ":").filter(|t| t.kind == Kind::Word).map(|t| doc.text(t.span).to_owned()).collect()
}

fn no_trigger(file: u32, law: &RawLaw) -> Diagnostic {
    Diagnostic::error(Code::MissingTrigger, format!("law `{}` has no trigger", law.name))
        .at(file, law.name_span, "when does it apply?")
        .help("start the body with a trigger: `on in`, `on gain`, `each year closing MM-DD`, ...")
}
