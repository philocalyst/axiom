//! Checking one law: names become things, and mistakes become diagnostics with a nearest guess.
//!
//! The scan left a law as written. Here every name is resolved against the book, in the one order the language has:
//! what the law bound itself (`let`), what it can see as it fires (`amount`, `from`, `gain`, ...), the literals
//! (`empty`, `59y6m`), then the book's own names (units, entities). A name that is none of those is an error that names
//! the nearest ones, and so is a tally nobody declares or counts, a param nobody wrote, a key it has no row for, and a slot no
//! kind declares. A law with an error is dropped, so that one typo is one diagnostic and not a cascade at run time.

use axiom_core::{Day, Qty, Ratio, Span};
use axiom_model::{At, Book, Claimed, Particle, SlotType, Taking, Truth, Word};
use axiom_syntax::{Code, Diagnostic, Edit, Vocabulary, nearest};

use crate::ir::{Carry, Cmp, ConstVal, Count, Counters, Declared, Effect, Func, Laws, Matcher, Node, NodeId, Origin, Owe, Portion, Quantity, Rounding, Slot, Step, StepKind, Sym, TallyId, Var};
use crate::scan::{RawEffect, RawLaw, RawStep, RawStepKind};
use crate::syntax::{Expr, ExprKind, Op};
use crate::words::{Convention, Each, Field, Function, Holds, Reach, Way};

pub(crate) struct Lowered {
    pub nodes: Vec<Node>,
    pub args: Vec<NodeId>,
    pub matchers: Vec<Matcher>,
    pub steps: Vec<Step>,
    pub locals: u16,
    pub lets: Vec<NodeId>,
    pub by: Option<NodeId>,
    pub reads: Vec<TallyId>,
    pub writes: Vec<TallyId>,
}

pub(crate) struct Lowerer<'a> {
    pub book: &'a Book,
    pub laws: &'a mut Laws,
    pub law: &'a RawLaw,
    pub chain: &'a [Origin],
    pub trigger: crate::ir::Trigger,
    pub diagnostics: &'a mut Vec<Diagnostic>,
    nodes: Vec<Node>,
    args: Vec<NodeId>,
    matchers: Vec<Matcher>,
    locals: Vec<(String, u16)>,
    /// What each local is defined as, by its number.
    let_exprs: Vec<NodeId>,
    /// What each local is, when that is known before the law runs (see [`Lowerer::quantity`]).
    local_quantities: Vec<Option<Quantity>>,
    reads: Vec<TallyId>,
    failed: bool,
}

impl<'a> Lowerer<'a> {
    pub fn new(
        book: &'a Book,
        laws: &'a mut Laws,
        law: &'a RawLaw,
        chain: &'a [Origin],
        trigger: crate::ir::Trigger,
        diagnostics: &'a mut Vec<Diagnostic>,
    ) -> Lowerer<'a> {
        Lowerer {
            book,
            laws,
            law,
            chain,
            trigger,
            diagnostics,
            nodes: Vec::new(),
            args: Vec::new(),
            matchers: Vec::new(),
            locals: Vec::new(),
            let_exprs: Vec::new(),
            local_quantities: Vec::new(),
            reads: Vec::new(),
            failed: false,
        }
    }

    fn error(&mut self, d: Diagnostic) -> Option<NodeId> {
        self.failed = true;
        self.diagnostics.push(d);
        None
    }

    fn push(&mut self, node: Node) -> NodeId {
        self.nodes.push(node);
        (self.nodes.len() - 1) as NodeId
    }

    fn sym(&mut self, word: &str) -> Sym {
        self.laws.intern(word)
    }

    fn unknown(&mut self, what: &str, word: &str, span: axiom_syntax::Span, known: Vec<&str>) -> Option<NodeId> {
        let mut d = Diagnostic::error(Code::UnknownName, format!("no {what} is called `{word}`")).at(self.law.file, span, format!("in law `{}`", self.law.name));
        for near in nearest(word, known) {
            d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: self.law.file, span, text: near.to_owned() }]);
        }
        self.error(d)
    }

    // ── Steps ────────────────────────────────────────────────────────────

    pub fn steps(mut self, raw: &[RawStep], by: Option<&Expr>) -> Option<Lowered> {
        let by = by.and_then(|day| self.expr(day));
        let mut steps = Vec::new();
        let mut writes = Vec::new();
        for step in raw {
            let kind = match &step.kind {
                RawStepKind::When(e) => self.expr(e).map(StepKind::When),
                RawStepKind::Unless(e) => self.expr(e).map(StepKind::Unless),
                RawStepKind::Let(name, e) => {
                    let value = self.expr(e);
                    let slot = self.locals.len() as u16;
                    self.locals.push((name.clone(), slot));
                    self.local_quantities.push(value.and_then(|v| self.quantity(v)));
                    // A local that failed to lower fails the law, which is dropped: its place is never read.
                    self.let_exprs.push(value.unwrap_or(NodeId::MAX));
                    value.map(|v| StepKind::Let(slot, v))
                }
                RawStepKind::Effect(effect) => self.effect(effect, &mut writes).map(StepKind::Effect),
                RawStepKind::Consume(amount) => self.expr(amount).map(|amount| StepKind::Effect(Effect::Consume(amount))),
                RawStepKind::Carry { amount, to, within } => self.carry(amount, to, within).map(|c| StepKind::Effect(Effect::Carry(c))),
                RawStepKind::Require { cond, otherwise, message, warn } => {
                    let cond = self.expr(cond);
                    let otherwise: Vec<Option<Effect>> = otherwise.iter().map(|e| self.effect(e, &mut writes)).collect();
                    match cond {
                        Some(cond) if otherwise.iter().all(Option::is_some) => Some(StepKind::Require {
                            cond,
                            otherwise: otherwise.into_iter().flatten().collect(),
                            message: message.clone(),
                            warn: *warn,
                        }),
                        _ => None,
                    }
                }
                RawStepKind::Unmodelled(_) => None,
            };
            if let Some(kind) = kind {
                steps.push(Step { span: step.span, kind });
            }
        }
        if self.failed {
            return None;
        }
        writes.sort();
        writes.dedup();
        self.reads.sort();
        self.reads.dedup();
        Some(Lowered {
            nodes: self.nodes,
            args: self.args,
            matchers: self.matchers,
            steps,
            locals: self.locals.len() as u16,
            lets: self.let_exprs,
            by,
            reads: self.reads,
            writes,
        })
    }

    fn effect(&mut self, effect: &RawEffect, writes: &mut Vec<TallyId>) -> Option<Effect> {
        match effect {
            RawEffect::Count { amount: written, name } => {
                let amount = self.expr(written);
                let tally = self.laws.tally_id(&name.0).expect("every counted name was collected");
                writes.push(tally);
                if let Some(counted) = amount {
                    self.counts_as(tally, counted, written.span);
                }
                amount.map(|amount| Effect::Count(Count { amount, tally }))
            }
            RawEffect::Owe { amount, to, by, name } => {
                let amount = self.expr(amount);
                let by = by.as_ref().map(|e| self.expr(e));
                let place = match self.book.place(&to.0) {
                    Some(p) => Some(p),
                    None => {
                        let names: Vec<&str> = self.book.places.iter().map(|p| p.name.as_str()).collect();
                        self.unknown("entity", &to.0, to.1, names);
                        None
                    }
                };
                let name = self.sym(name.as_ref().map_or(self.law.name.as_str(), |n| n.0.as_str()));
                match (amount, place, by) {
                    (Some(amount), Some(to), None) => Some(Effect::Owe(Owe { amount, to, by: None, name })),
                    (Some(amount), Some(to), Some(Some(by))) => Some(Effect::Owe(Owe { amount, to, by: Some(by), name })),
                    _ => None,
                }
            }
        }
    }

    /// What a tally holds is what its declaration says, and a count of the other type is an error at that count, whatever
    /// order the laws are read in. A tally nobody declared holds what the counts of its home system are: the first count
    /// of a known type fixes it, and a count of the other type, in a law of a system, is an error there. A project's count
    /// into a system's tally decides nothing: it is held to what the system says, and the system's laws stand. (A count of
    /// a type that only the run knows is a fault there if it is the other.)
    fn counts_as(&mut self, tally: TallyId, amount: NodeId, span: axiom_syntax::Span) {
        let Some(quantity) = self.quantity(amount) else { return };
        let here = At { file: self.law.file, span };
        let Some((first, there)) = self.laws.tally_kinds[tally.0 as usize] else {
            if self.law.system == Origin::Project && self.laws.tally_home[tally.0 as usize] != Origin::Project {
                return;
            }
            self.laws.tally_kinds[tally.0 as usize] = Some((quantity, here));
            return;
        };
        if first == quantity {
            return;
        }
        let name = self.laws.tally_name(tally).to_owned();
        let d = match self.laws.declaration(tally) {
            Some(declared) => self.against_declaration(&name, quantity, declared, here),
            None => Diagnostic::error(Code::Tally, format!("`{name}` is counted as {} here, and as {} elsewhere", quantity.noun(), first.noun()))
                .at(here.file, here.span, format!("this counts {}", quantity.noun()))
                .with(there.file, there.span, format!("this counts {}", first.noun()))
                .help(format!("a tally holds numbers or amounts, never both: count the {} under a name of its own, or declare the tally with `tally {name}`", quantity.noun())),
        };
        self.error(d);
    }

    /// A count of the other type than the declaration says: where the declaration is, and the two ways out, which are to
    /// count what it holds or to declare that it holds what is counted.
    fn against_declaration(&self, name: &str, counted: Quantity, declared: &Declared, here: At) -> Diagnostic {
        let held = declared.quantity;
        let home = self.laws.system_name(declared.system);
        let mut d = Diagnostic::error(Code::Tally, format!("`{name}` is declared to hold {}, and this counts {}", held.noun(), counted.noun()))
            .at(here.file, here.span, format!("this counts {}", counted.noun()))
            .with(declared.at.file, declared.at.span, format!("declared to hold {} in {home}", held.noun()))
            .help(format!("count {} into `{name}`, or count the {} under a name of its own", held.noun(), counted.noun()));
        // Declaring it the other way is an edit of the declaration alone: the word after the name, or one added.
        let word = Holds::of_quantity(counted).word();
        let edit = match declared.holds {
            Some(span) => Some(Edit { file: declared.at.file, span, text: word.to_owned() }),
            None => (counted == Quantity::Number).then(|| Edit { file: declared.at.file, span: declared.at.span, text: format!("{name} {word}") }),
        };
        if let Some(edit) = edit {
            d = d.choice(format!("declare that `{name}` holds {}, if every count into it is {}", counted.noun(), counted.noun()), vec![edit]);
        }
        d
    }

    /// What an expression is worth when that is known before the law runs: an amount, or a plain number. None when it
    /// is not known (a slot of several types, `empty`, a day) and the run finds out.
    fn quantity(&self, id: NodeId) -> Option<Quantity> {
        let (money, number) = (Some(Quantity::Money), Some(Quantity::Number));
        match &self.nodes[id as usize] {
            Node::Const(ConstVal::Money(..)) => money,
            Node::Const(ConstVal::Num(_)) => number,
            Node::Const(_) | Node::Not(_) | Node::And(..) | Node::Or(..) | Node::Is(..) => None,
            Node::Var(Var::Amount | Var::SalesTax | Var::Gain | Var::Proceeds | Var::Depreciation | Var::Balance | Var::Remaining) => money,
            Node::Var(Var::Year | Var::DaysHome | Var::MonthsHome | Var::DaysInYear) => number,
            Node::Var(_) => None,
            Node::Local(slot) => self.local_quantities[*slot as usize],
            Node::Field(_, Slot::Balance | Slot::Cost) => money,
            Node::Field(_, Slot::Prop(name)) => self.slot_quantity(*name),
            Node::Field(..) => None,
            Node::Neg(a) => self.quantity(*a),
            Node::Bin(Cmp::Add | Cmp::Sub, a, b) | Node::If(_, a, b) => self.quantity(*a).or(self.quantity(*b)),
            Node::Let(_, _, body) => self.quantity(*body),
            Node::Bin(Cmp::Mul, a, b) => match (self.quantity(*a), self.quantity(*b)) {
                (Some(Quantity::Number), Some(Quantity::Number)) => number,
                (Some(x), Some(y)) if x != y => money,
                _ => None,
            },
            Node::Bin(Cmp::Div, a, b) => match (self.quantity(*a), self.quantity(*b)) {
                (Some(x), Some(Quantity::Number)) => Some(x),
                _ => None,
            },
            Node::Bin(..) => None,
            Node::Call(func, range) => {
                let args = &self.args[range.start as usize..range.end as usize];
                match func {
                    Func::Value | Func::Progressive | Func::Total(..) | Func::StraightLine => money,
                    Func::Filers | Func::Dependents => number,
                    Func::Known => None,
                    Func::Date | Func::BusinessDay => None,
                    Func::Min | Func::Max | Func::Abs | Func::Round(_) | Func::FilersTotal | Func::FilersLeast | Func::DependentsTotal | Func::PeopleTotal => args.iter().find_map(|&a| self.quantity(a)),
                }
            }
            Node::Param(param, _) => match self.laws.params[*param as usize].rows.first().map(|row| &row.value) {
                Some(crate::params::Value::Money(..)) => money,
                Some(crate::params::Value::Num(_)) => number,
                _ => None,
            },
            Node::Tally(tally, _) => self.laws.tally_kinds[tally.0 as usize].map(|(quantity, _)| quantity),
            Node::Within(_, expr) => self.quantity(*expr),
        }
    }

    /// What a slot is worth, if every kind that declares one of its name agrees: a number or a percentage, or an amount.
    fn slot_quantity(&self, name: Sym) -> Option<Quantity> {
        let mut found = None;
        for slot in self.book.kinds.iter().flat_map(|(_, kind)| &kind.slots).filter(|slot| slot.name.0 == name.0) {
            let quantity = match slot.ty {
                SlotType::Number | SlotType::Percent => Quantity::Number,
                SlotType::Amount | SlotType::Measure(_) => Quantity::Money,
                _ => return None,
            };
            if found.is_some_and(|earlier| earlier != quantity) {
                return None;
            }
            found = Some(quantity);
        }
        found
    }

    /// `carry AMOUNT to UNIT within SPAN`, every part lowered so that a mistake in each is said.
    fn carry(&mut self, amount: &Expr, to: &Expr, within: &Expr) -> Option<Carry> {
        let (amount, to, within) = (self.expr(amount), self.expr(to), self.expr(within));
        Some(Carry { amount: amount?, to: to?, within: within? })
    }

    // ── Expressions ──────────────────────────────────────────────────────

    pub fn expr(&mut self, e: &Expr) -> Option<NodeId> {
        match &e.kind {
            ExprKind::Number(text) => match Ratio::parse(text) {
                Some(r) => Some(self.push(Node::Const(ConstVal::Num(r)))),
                None => self.error(Diagnostic::error(Code::Syntax, format!("`{text}` is not a number")).at(self.law.file, e.span, "here")),
            },
            ExprKind::Quantity(text, unit) => {
                let unit_id = self.book.unit(unit)?;
                let scale = self.book.units[unit_id.0 as usize].scale;
                match Qty::parse(text, scale) {
                    Ok(q) => Some(self.push(Node::Const(ConstVal::Money(q, unit_id)))),
                    Err(err) => self.error(Diagnostic::error(Code::Syntax, format!("`{text} {unit}` {err}")).at(self.law.file, e.span, "here")),
                }
            }
            ExprKind::Text(t) => self.error(Diagnostic::error(Code::Syntax, format!("\"{t}\" is only a message, after a `require` or `warn`")).at(self.law.file, e.span, "here")),
            ExprKind::Code(c) => self.error(Diagnostic::error(Code::Syntax, format!("`{c}` is a code, which is only named after `is`")).at(self.law.file, e.span, "here").help(format!("to test a line's code, write `code is {c}`"))),
            ExprKind::Word(w) => self.word(w, e.span),
            ExprKind::Date(text) => match Day::parse(text.as_bytes()) {
                Some(day) => Some(self.push(Node::Const(ConstVal::Day(day)))),
                None => self.error(Diagnostic::error(Code::Syntax, format!("`{text}` is not a day of the calendar")).at(self.law.file, e.span, "here")),
            },
            ExprKind::Purpose(p) => self.purpose_node(p, e.span),
            ExprKind::Call(f, args) => self.call(f, args, e.span),
            ExprKind::Index(p, args) => self.index(p, args, e.span),
            ExprKind::Neg(a) => {
                let a = self.expr(a)?;
                Some(self.push(Node::Neg(a)))
            }
            ExprKind::Not(a) => {
                let a = self.expr(a)?;
                Some(self.push(Node::Not(a)))
            }
            ExprKind::Binary(op, a, b) => {
                let (a, b) = if matches!(op, Op::Eq | Op::Ne) { self.compared(a, b) } else { (self.expr(a), self.expr(b)) };
                let cmp = match op {
                    Op::Add => Cmp::Add,
                    Op::Sub => Cmp::Sub,
                    Op::Mul => Cmp::Mul,
                    Op::Div => Cmp::Div,
                    Op::Eq => Cmp::Eq,
                    Op::Ne => Cmp::Ne,
                    Op::Lt => Cmp::Lt,
                    Op::Le => Cmp::Le,
                    Op::Gt => Cmp::Gt,
                    Op::Ge => Cmp::Ge,
                };
                Some(self.push(Node::Bin(cmp, a?, b?)))
            }
            ExprKind::And(a, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                Some(self.push(Node::And(a?, b?)))
            }
            ExprKind::Or(a, b) => {
                let (a, b) = (self.expr(a), self.expr(b));
                Some(self.push(Node::Or(a?, b?)))
            }
            ExprKind::If(c, a, b) => {
                let (c, a, b) = (self.expr(c), self.expr(a), self.expr(b));
                Some(self.push(Node::If(c?, a?, b?)))
            }
            ExprKind::Let(name, value, body) => {
                let value = self.expr(value);
                let slot = self.locals.len() as u16;
                self.locals.push((name.clone(), slot));
                self.local_quantities.push(value.and_then(|v| self.quantity(v)));
                let body = self.expr(body);
                // The name is the body's alone: it is hidden from what follows, and its slot is kept.
                self.locals[slot as usize].0.clear();
                Some(self.push(Node::Let(slot, value?, body?)))
            }
            ExprKind::Is(left, alternatives) => {
                let left = self.expr(left);
                let takes = left.is_some_and(|l| matches!(self.nodes[l as usize], Node::Var(Var::Taking)));
                let choices = left.and_then(|l| self.options_of(l));
                let start = self.matchers.len() as u32;
                let found: Vec<bool> = alternatives
                    .iter()
                    .map(|a| match &choices {
                        Some(choices) => self.choice_matcher(a, choices),
                        None if takes => self.taking_matcher(a),
                        None => self.matcher(a),
                    })
                    .collect();
                let end = self.matchers.len() as u32;
                (found.iter().all(|&f| f)).then_some(())?;
                Some(self.push(Node::Is(left?, start..end)))
            }
        }
    }

    fn purpose_node(&mut self, text: &str, span: axiom_syntax::Span) -> Option<NodeId> {
        let name = text.trim_start_matches('#');
        match self.book.purpose(name) {
            Some(p) => Some(self.push(Node::Const(ConstVal::Purpose(p)))),
            None => {
                let names: Vec<&str> = self.book.purposes.iter().map(|(_, p)| p.name.as_str()).filter(|n| !n.is_empty()).collect();
                self.unknown("purpose", name, span, names)
            }
        }
    }

    /// One alternative of an `is`: a kind, an entity, a unit, a purpose. Returns whether it resolved.
    fn matcher(&mut self, alt: &Expr) -> bool {
        let (word, span) = match &alt.kind {
            ExprKind::Purpose(p) => {
                let name = p.trim_start_matches('#');
                return match self.book.purpose(name) {
                    Some(p) => {
                        self.matchers.push(Matcher::Purpose(self.book.purpose_range(p)));
                        true
                    }
                    None => {
                        let names: Vec<&str> = self.book.purposes.iter().map(|(_, p)| p.name.as_str()).filter(|n| !n.is_empty()).collect();
                        self.unknown("purpose", name, alt.span, names);
                        false
                    }
                };
            }
            ExprKind::Code(written) => {
                let name = written.trim_start_matches('^');
                return match self.book.codes.iter().position(|code| code == name) {
                    Some(at) => {
                        self.matchers.push(Matcher::Code(at as u32));
                        true
                    }
                    None => {
                        let names: Vec<&str> = self.book.codes.iter().map(String::as_str).collect();
                        let mut d = Diagnostic::error(Code::UnknownName, format!("no line carries the code `^{name}`"))
                            .at(self.law.file, alt.span, format!("in law `{}`", self.law.name))
                            .help("a code is written at the end of a line: `2026-01-02 checking -> vendor 100 USD ^invoice-12`");
                        for near in nearest(name, names) {
                            d = d.fix(format!("did you mean `^{near}`?"), vec![Edit { file: self.law.file, span: alt.span, text: format!("^{near}") }]);
                        }
                        self.error(d);
                        false
                    }
                };
            }
            ExprKind::Word(w) => (w.as_str(), alt.span),
            _ => {
                self.error(Diagnostic::error(Code::Syntax, "`is` takes names, kinds, purposes or codes").at(self.law.file, alt.span, "here"));
                return false;
            }
        };
        if let Some(slot) = word.strip_prefix(Var::Subject.word()).and_then(|rest| rest.strip_prefix('.')) {
            return self.slot_matcher(slot, span);
        }
        if word.contains('.') {
            self.error(
                Diagnostic::error(Code::Unsupported, format!("`is {word}` compares with a slot of another thing, which this version does not evaluate"))
                    .at(self.law.file, span, "here")
                    .help("name a kind, entity or purpose, or a slot of `self`"),
            );
            return false;
        }
        if let Some(k) = self.book.kind(word) {
            self.matchers.push(Matcher::Kind(k));
        } else if let Some(p) = self.book.place(word) {
            self.matchers.push(Matcher::Place(p));
        } else if let Some(u) = self.book.unit(word) {
            self.matchers.push(Matcher::Unit(u));
        } else if let Some(p) = self.book.purpose(word) {
            self.matchers.push(Matcher::Purpose(self.book.purpose_range(p)));
        } else if Claimed::of(word).is_some() {
            // A kind of place this version of the model does not have: nothing is one.
        } else {
            let mut known: Vec<&str> = self.book.kinds.iter().map(|(_, k)| k.name.as_str()).collect();
            known.extend(self.book.places.iter().map(|p| p.name.as_str()));
            known.extend(self.book.units.iter().map(|u| u.name.as_str()));
            self.unknown("kind, entity or unit", word, span, known);
            return false;
        }
        true
    }

    /// One alternative of `taking is`: the word of what took the gain out. Returns whether it resolved.
    fn taking_matcher(&mut self, alt: &Expr) -> bool {
        let ExprKind::Word(word) = &alt.kind else {
            self.error(Diagnostic::error(Code::Syntax, "`taking is` takes the words of what took the gain out").at(self.law.file, alt.span, "here").help(format!("one of {}", Taking::words().collect::<Vec<_>>().join(", "))));
            return false;
        };
        let Some(taking) = Taking::of(word) else {
            self.unknown("taking", word, alt.span, Taking::words().collect());
            return false;
        };
        self.matchers.push(Matcher::Taking(taking));
        true
    }

    /// The two sides of `==` or `!=`. A bare word beside a one-of slot is one of that slot's options, and nothing else
    /// the book calls by the name; beside anything else it is lowered as a name is.
    fn compared(&mut self, a: &Expr, b: &Expr) -> (Option<NodeId>, Option<NodeId>) {
        match (bare(a), bare(b)) {
            (None, Some(word)) => {
                let Some(left) = self.expr(a) else { return (None, None) };
                let right = match self.options_of(left) {
                    Some(choices) => self.choice_node(word, b.span, &choices),
                    None => self.expr(b),
                };
                (Some(left), right)
            }
            (Some(word), None) => {
                let Some(right) = self.expr(b) else { return (None, None) };
                let left = match self.options_of(right) {
                    Some(choices) => self.choice_node(word, a.span, &choices),
                    None => self.expr(a),
                };
                (left, Some(right))
            }
            _ => (self.expr(a), self.expr(b)),
        }
    }

    /// The one-of slot a node reads, with the options every kind that declares the slot offers: none if it reads
    /// anything else.
    fn options_of(&self, node: NodeId) -> Option<Choices> {
        let Node::Field(_, Slot::Prop(slot)) = self.nodes[node as usize] else { return None };
        let mut options: Vec<Word> = Vec::new();
        for declared in self.book.kinds.iter().flat_map(|(_, kind)| &kind.slots).filter(|declared| declared.name.0 == slot.0) {
            if let SlotType::OneOf(offered) = &declared.ty {
                for &option in offered {
                    if !options.contains(&option) {
                        options.push(option);
                    }
                }
            }
        }
        (!options.is_empty()).then_some(Choices { slot, options })
    }

    /// A word written beside a one-of slot, as the option it names. A word that is none is an error that says which
    /// there are, and the nearest of them.
    fn option(&mut self, word: &str, span: axiom_syntax::Span, choices: &Choices) -> Option<Sym> {
        let book = self.book;
        if let Some(&found) = choices.options.iter().find(|&&o| book.word_name(o) == word) {
            return Some(Sym(found.0));
        }
        let slot = self.laws.sym(choices.slot).to_owned();
        let names: Vec<&str> = choices.options.iter().map(|&o| book.word_name(o)).collect();
        let mut d = Diagnostic::error(Code::UnknownName, format!("no option of `{slot}` is called `{word}`")).at(self.law.file, span, format!("in law `{}`", self.law.name));
        for near in nearest(word, names.iter().copied()) {
            d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: self.law.file, span, text: near.to_owned() }]);
        }
        self.error(d.help(format!("`{slot}` is one of {}", names.join(" | "))));
        None
    }

    /// A word beside a one-of slot in `==` or `!=`, as the constant of its option.
    fn choice_node(&mut self, word: &str, span: axiom_syntax::Span, choices: &Choices) -> Option<NodeId> {
        let option = self.option(word, span, choices)?;
        Some(self.push(Node::Const(ConstVal::Word(option))))
    }

    /// One alternative of an `is` whose left side is a one-of slot: an option of that slot. Returns whether it resolved.
    fn choice_matcher(&mut self, alt: &Expr, choices: &Choices) -> bool {
        let Some(word) = bare(alt) else {
            let book = self.book;
            let slot = self.laws.sym(choices.slot).to_owned();
            let names: Vec<&str> = choices.options.iter().map(|&o| book.word_name(o)).collect();
            self.error(Diagnostic::error(Code::Syntax, format!("`{slot} is` takes the options of `{slot}`")).at(self.law.file, alt.span, "not an option").help(format!("`{slot}` is one of {}", names.join(" | "))));
            return false;
        };
        let Some(option) = self.option(word, alt.span, choices) else { return false };
        self.matchers.push(Matcher::Choice(option));
        true
    }

    /// `is self.grant-purpose`: the purpose a slot of the subject names, read when the law is asked.
    fn slot_matcher(&mut self, slot: &str, span: axiom_syntax::Span) -> bool {
        if self.declared_slot(slot).is_none() {
            let field = axiom_syntax::Span { start: span.start + Var::Subject.word().len() as u32 + 1, end: span.end };
            self.unknown("slot", slot, field, self.slot_names());
            return false;
        }
        let sym = self.sym(slot);
        self.matchers.push(Matcher::Slot(sym));
        true
    }

    /// The word a slot goes by, if some kind declares a slot of that name.
    fn declared_slot(&self, name: &str) -> Option<Word> {
        let word = self.book.word(name)?;
        self.book.kinds.iter().any(|(_, kind)| kind.slots.iter().any(|slot| slot.name == word)).then_some(word)
    }

    /// The names of the slots the kinds declare, for saying which there are.
    fn slot_names(&self) -> Vec<&'a str> {
        let book = self.book;
        book.kinds.iter().flat_map(|(_, kind)| &kind.slots).map(|slot| book.word_name(slot.name)).collect()
    }

    fn var_for(&self, w: &str) -> Option<Var> {
        use crate::ir::Trigger::Gain;
        let var = Var::of(w)?;
        let gain_only = var.of_gain();
        let row_only = matches!(var, Var::Amount | Var::From | Var::To | Var::Purpose | Var::Code | Var::Tie);
        let priced = matches!(var, Var::SalesTax | Var::Of);
        let ok = (!gain_only || self.trigger == Gain) && (!row_only || self.trigger.has_row()) && (!priced || self.trigger.has_price());
        ok.then_some(var)
    }

    fn word(&mut self, w: &str, span: axiom_syntax::Span) -> Option<NodeId> {
        if let Some(life) = years(w) {
            return Some(self.push(Node::Const(ConstVal::Span(life))));
        }
        if let Some((base, field)) = w.rsplit_once('.')
            && !base.is_empty() && !field.is_empty() {
                return self.field(base, field, span);
            }
        self.simple(w, span)
    }

    fn simple(&mut self, w: &str, span: axiom_syntax::Span) -> Option<NodeId> {
        if let Some(&(_, slot)) = self.locals.iter().rev().find(|(n, _)| n == w) {
            return Some(self.push(Node::Local(slot)));
        }
        if let Some(v) = self.var_for(w) {
            return Some(self.push(Node::Var(v)));
        }
        let literal = match (Particle::of(w), Truth::of(w)) {
            (Some(Particle::Empty), _) => Some(ConstVal::Zero),
            (_, Some(truth)) => Some(ConstVal::Bool(truth.value())),
            _ => w.bytes().next().filter(u8::is_ascii_digit).and_then(|_| Span::parse(w.as_bytes())).map(ConstVal::Span),
        };
        if let Some(c) = literal {
            return Some(self.push(Node::Const(c)));
        }
        if let Some(u) = self.book.unit(w) {
            return Some(self.push(Node::Const(ConstVal::Unit(u))));
        }
        if let Some(p) = self.book.place(w) {
            return Some(self.push(Node::Const(ConstVal::Place(p))));
        }
        if self.is_gain_var_elsewhere(w) {
            return self.error(
                Diagnostic::error(Code::UnknownName, format!("`{w}` is known only to `on gain` laws"))
                    .at(self.law.file, span, format!("in law `{}`", self.law.name))
                    .help("a gain, its proceeds, its depreciation and how long it was held belong to the sale that made them"),
            );
        }
        if Var::of(w) == Some(Var::SalesTax) {
            return self.error(
                Diagnostic::error(Code::UnknownName, "`sales-tax` is known only to laws that fire on a flow")
                    .at(self.law.file, span, format!("in law `{}`", self.law.name))
                    .help("the tax inside a price belongs to the flow that paid it: `on in`, `on out` or `on flow`"),
            );
        }
        if Var::of(w) == Some(Var::Of) {
            return self.error(
                Diagnostic::error(Code::UnknownName, "`of` is known only to laws that fire on a flow")
                    .at(self.law.file, span, format!("in law `{}`", self.law.name))
                    .help("the thing a payment is `of` belongs to the flow that paid it: `on in`, `on out` or `on flow`"),
            );
        }
        if self.is_param(w) {
            return self.error(
                Diagnostic::error(Code::ParamKey, format!("`{w}` is a param and needs its keys: `{w}[year, ...]`"))
                    .at(self.law.file, span, "written without keys"),
            );
        }
        let mut known: Vec<&str> = [Var::Amount, Var::From, Var::To, Var::Purpose, Var::Code, Var::Date, Var::Year, Var::Owner, Var::Tie, Var::Business, Var::Subject, Var::DaysHome, Var::MonthsHome, Var::DaysInYear].map(Var::word).into();
        known.push(Particle::Empty.word());
        let book = self.book;
        let locals: Vec<String> = self.locals.iter().map(|(n, _)| n.clone()).collect();
        known.extend(locals.iter().map(String::as_str));
        known.extend(book.units.iter().map(|u| u.name.as_str()));
        known.extend(book.places.iter().map(|p| p.name.as_str()));
        self.unknown("name", w, span, known)
    }

    fn is_gain_var_elsewhere(&self, w: &str) -> bool {
        Var::of(w).is_some_and(Var::of_gain)
    }

    fn is_param(&self, w: &str) -> bool {
        self.visible_param(w).is_some()
    }

    fn visible_param(&self, name: &str) -> Option<u32> {
        self.chain.iter().find_map(|&s| self.laws.params.iter().position(|p| p.system == s && p.name == name).map(|i| i as u32))
    }

    fn field(&mut self, base: &str, field: &str, span: axiom_syntax::Span) -> Option<NodeId> {
        let base_span = axiom_syntax::Span { start: span.start, end: span.start + base.len() as u32 };
        let base_id = self.word(base, base_span)?;
        let slot = match Field::of(field) {
            Some(Field::Unit) => Slot::Unit,
            Some(Field::Age) => Slot::Age,
            Some(Field::Balance) => Slot::Balance,
            Some(Field::Cost) => Slot::Cost,
            Some(Field::InService) => Slot::InService(self.sym(field)),
            Some(Field::Year) => Slot::Year,
            Some(Field::Property) => Slot::Property,
            // What kind a place is, is asked of the place: `owner is sole-proprietorship`.
            Some(Field::Kind) => {
                let dot = axiom_syntax::Span { start: base_span.end, end: span.end };
                let d = Diagnostic::error(Code::UnknownName, format!("`{base}.kind`: a place's kind is not a slot")).at(self.law.file, dot, "asked of the place itself");
                let d = d.choice(format!("ask it of `{base}`: `{base} is KIND`"), vec![Edit { file: self.law.file, span: dot, text: String::new() }]);
                return self.error(d.help(format!("`{base} is sole-proprietorship` is true of a place of that kind or of a kind under it")));
            }
            None => {
                if self.declared_slot(field).is_none() {
                    let field_span = axiom_syntax::Span { start: base_span.end + 1, end: span.end };
                    let known: Vec<&str> = self.slot_names().into_iter().chain([Field::Unit, Field::Age, Field::Balance, Field::Cost].map(Field::word)).collect();
                    return self.unknown("slot", field, field_span, known);
                }
                Slot::Prop(self.sym(field))
            }
        };
        Some(self.push(Node::Field(base_id, slot)))
    }

    fn call(&mut self, f: &str, args: &[Expr], span: axiom_syntax::Span) -> Option<NodeId> {
        let Some(function) = Function::of(f) else {
            return self.unknown("function", f, span, Function::words().collect());
        };
        let (func, arity): (Func, Range) = match function {
            Function::Tally => return self.tally(args, span),
            Function::Here => return self.within(Portion::Here, f, args, span),
            Function::Home => return self.within(Portion::Home, f, args, span),
            Function::Sourced => return self.sourced(args, span),
            Function::Value => (Func::Value, Range::Exactly(2)),
            Function::Min => (Func::Min, Range::AtLeast(2)),
            Function::Max => (Func::Max, Range::AtLeast(2)),
            Function::Abs => (Func::Abs, Range::Exactly(1)),
            Function::Date => (Func::Date, Range::Exactly(3)),
            Function::Progressive => (Func::Progressive, Range::Exactly(2)),
            Function::Total => return self.total(args, span),
            Function::StraightLine => return self.straight_line(args, span),
            Function::Filers => (Func::Filers, Range::Exactly(1)),
            Function::FilersTotal => (Func::FilersTotal, Range::Exactly(1)),
            Function::FilersLeast => (Func::FilersLeast, Range::Exactly(1)),
            Function::Known => (Func::Known, Range::Exactly(1)),
            Function::Dependents => (Func::Dependents, Range::Exactly(1)),
            Function::DependentsTotal => (Func::DependentsTotal, Range::Exactly(1)),
            Function::PeopleTotal => (Func::PeopleTotal, Range::Exactly(1)),
            Function::RoundDown => (Func::Round(Rounding::Down), Range::Exactly(2)),
            Function::RoundUp => (Func::Round(Rounding::Up), Range::Exactly(2)),
            Function::Round => (Func::Round(Rounding::Nearest), Range::Exactly(2)),
            Function::BusinessDay => (Func::BusinessDay, Range::Exactly(1)),
        };
        if !arity.accepts(args.len()) {
            return self.error(
                Diagnostic::error(Code::Arity, format!("`{f}` takes {}, found {}", arity.words(), args.len()))
                    .at(self.law.file, span, "here"),
            );
        }
        self.call_of(func, args)
    }

    /// A call of `func` on the arguments, each lowered.
    fn call_of(&mut self, func: Func, args: &[Expr]) -> Option<NodeId> {
        let lowered: Vec<Option<NodeId>> = args.iter().map(|a| self.expr(a)).collect();
        let ids: Option<Vec<NodeId>> = lowered.into_iter().collect();
        let ids = ids?;
        let start = self.args.len() as u32;
        self.args.extend(ids);
        Some(self.push(Node::Call(func, start..self.args.len() as u32)))
    }

    /// `straight-line(basis, life, start, month, mid-month)`: what is recovered in the period an `each` law is asked
    /// about. The last two say which period that is and how it is counted, so they are words to check here, not values.
    fn straight_line(&mut self, args: &[Expr], span: axiom_syntax::Span) -> Option<NodeId> {
        let crate::ir::Trigger::Each(period) = self.trigger else {
            return self.error(
                Diagnostic::error(Code::StraightLine, "`straight-line` is what is recovered in one period, so it belongs to an `each month` or `each year` law")
                    .at(self.law.file, span, format!("in law `{}`", self.law.name))
                    .help("start the law with `each month`"),
            );
        };
        let [_, _, _, per, convention] = args else {
            return self.error(
                Diagnostic::error(Code::Arity, format!("`straight-line` takes 5 arguments, found {}", args.len()))
                    .at(self.law.file, span, "here")
                    .help("for example `straight-line(self.cost, 27.5y, self.in-service, month, mid-month)`"),
            );
        };
        let each = Each::of_period(period);
        self.keyword(per, each, &format!("the period of an `each {}` law", each.word()));
        self.keyword(convention, Convention::MidMonth, "the one convention this version counts by");
        self.call_of(Func::StraightLine, &args[..3])
    }

    /// An argument that must be one word, such as the `month` of `straight-line`; an error with the fix if it is not.
    fn keyword<V: Vocabulary + PartialEq>(&mut self, arg: &Expr, wanted: V, why: &str) {
        if !matches!(&arg.kind, ExprKind::Word(w) if V::of(w) == Some(wanted)) {
            let wanted = wanted.word();
            let fix = Edit { file: self.law.file, span: arg.span, text: wanted.to_owned() };
            self.error(Diagnostic::error(Code::StraightLine, format!("`straight-line` takes `{wanted}` here, {why}")).at(self.law.file, arg.span, "this").fix(format!("write `{wanted}`"), vec![fix]));
        }
    }

    /// `total(out, year)`: which way the value went and over what, two words that mean nothing of their own.
    fn total(&mut self, args: &[Expr], span: axiom_syntax::Span) -> Option<NodeId> {
        let words: Option<Vec<&str>> = args.iter().map(|a| if let ExprKind::Word(w) = &a.kind { Some(w.as_str()) } else { None }).collect();
        let Some((way, over)) = words.as_deref().and_then(|words| match words {
            [way, over] => Some((Way::of(way)?, Reach::of(over)?)),
            _ => None,
        }) else {
            return self.error(
                Diagnostic::error(Code::Arity, "`total` takes `in` or `out`, then `month`, `year` or `ever`").at(self.law.file, span, "here").help("for example `total(out, year)`"),
            );
        };
        let start = self.args.len() as u32;
        Some(self.push(Node::Call(Func::Total(way, over), start..start)))
    }

    fn tally(&mut self, args: &[Expr], span: axiom_syntax::Span) -> Option<NodeId> {
        let Some(first) = args.first().filter(|_| (1..=2).contains(&args.len())) else {
            return self.error(Diagnostic::error(Code::Arity, "`tally` takes a name and optionally a year").at(self.law.file, span, "here"));
        };
        let ExprKind::Word(name) = &first.kind else {
            return self.error(Diagnostic::error(Code::Syntax, "`tally` takes the name of a tally").at(self.law.file, first.span, "write a name such as `tally(wages)`"));
        };
        let Some(id) = self.laws.tally_id(name) else {
            let known: Vec<&str> = self.laws.tallies.iter().map(String::as_str).collect();
            let mut d = Diagnostic::error(Code::UnknownTally, format!("no tally is called `{name}`: none is declared, and no law counts it")).at(self.law.file, first.span, format!("read by law `{}`", self.law.name));
            let near = nearest(name, known);
            for n in &near {
                d = d.fix(format!("did you mean `{n}`?"), vec![Edit { file: self.law.file, span: first.span, text: (*n).to_owned() }]);
            }
            d = d.note_that("a tally exists once a `tally NAME` line declares it or some law says `count ... as NAME`");
            d = d.help(format!("to read a tally nothing counts into yet, declare it in the system it belongs to, with a doc comment above saying what it holds: `tally {name}`, or `tally {name} number` for plain numbers; it reads as empty until a law counts into it"));
            return self.error(d);
        };
        if let Some(second) = args.get(1)
            && let ExprKind::Word(portion) = &second.kind
            && matches!(Function::of(portion), Some(Function::Here | Function::Home))
        {
            let d = Diagnostic::error(Code::Portion, format!("a portion is not the second word of `tally`: `tally({name}, {portion})`"))
                .at(self.law.file, second.span, "not a year")
                .help(format!("a portion applies to an expression: write `{portion}(tally({name}))`"))
                .fix(format!("write `{portion}(tally({name}))`"), vec![Edit { file: self.law.file, span, text: format!("{portion}(tally({name}))") }]);
            return self.error(d);
        }
        let year = match args.get(1) {
            Some(y) => Some(self.expr(y)?),
            None => {
                self.reads.push(id);
                None
            }
        };
        Some(self.push(Node::Tally(id, year)))
    }

    /// `sourced(lines, us/ny)`: the expression, read in the counts on the days the reading system is home that are sourced to
    /// another system.
    fn sourced(&mut self, args: &[Expr], span: axiom_syntax::Span) -> Option<NodeId> {
        let [inner, system] = args else {
            return self.error(Diagnostic::error(Code::Arity, format!("`sourced` takes an expression and a system, found {} arguments", args.len())).at(self.law.file, span, "here").help("for example `sourced(lines, us/ny)`"));
        };
        let Some(written) = system_path(system) else {
            return self.error(Diagnostic::error(Code::Syntax, "`sourced` takes the system second, written as it is `use`d").at(self.law.file, system.span, "not a system").help("for example `sourced(lines, us/ny)`"));
        };
        let Some(sourced) = self.book.system(&written) else {
            let book = self.book;
            return self.unknown("system", &written, system.span, book.systems().iter().map(|(_, system)| system.name.as_str()).collect());
        };
        self.portion(Portion::Sourced(sourced), "sourced", inner, span)
    }

    /// `here(lines)` and `home(lines)`: the expression, read in a portion of the year's counts.
    fn within(&mut self, portion: Portion, f: &str, args: &[Expr], span: axiom_syntax::Span) -> Option<NodeId> {
        let [inner] = args else {
            return self.error(Diagnostic::error(Code::Arity, format!("`{f}` takes 1 argument, found {}", args.len())).at(self.law.file, span, "here").help(format!("for example `{f}(lines)`")));
        };
        self.portion(portion, f, inner, span)
    }

    /// An expression read in a portion of the year's counts: every tally in it, and in the locals it uses, is read in the
    /// portion, and a local is read again from its definition, so that `let lines = tally(a) - tally(b)` once serves `lines`,
    /// `here(lines)` and `home(lines)`. Only a law of the year can tell a portion, and only a tally some law asked on days
    /// counts has any (a closing law's counts are of the year, in no portion of it).
    fn portion(&mut self, portion: Portion, f: &str, inner: &Expr, span: axiom_syntax::Span) -> Option<NodeId> {
        if self.trigger.on_flows() {
            let d = Diagnostic::error(Code::Portion, format!("`{f}(...)` reads the days the counts fell on, which a law of flows cannot tell"))
                .at(self.law.file, span, format!("in law `{}`, asked on each flow", self.law.name))
                .note_that("a law of flows reads a running sum of what was counted before it, which keeps nothing of where each count fell or where it was sourced")
                .help("read it in a law that closes a year (`each year closing 04-15`), or in one asked on a day");
            return self.error(d);
        }
        let id = self.expr(inner)?;
        let mut found = Found::default();
        self.reads_of(id, &mut found);
        if let Some(inner_portion) = found.nested {
            let d = Diagnostic::error(Code::Portion, format!("`{f}(...)` reads inside `{inner_portion}(...)`: a portion of a portion"))
                .at(self.law.file, span, "this portion")
                .with(self.law.file, inner.span, format!("holds `{inner_portion}(...)`, directly or in a local it uses"))
                .help("read the lines whole inside, and apply one portion outside");
            return self.error(d);
        }
        if found.tallies.is_empty() {
            let d = Diagnostic::error(Code::Portion, format!("`{f}(...)` reads no tally, so it has no counts to take a portion of"))
                .at(self.law.file, inner.span, "no tally in this")
                .help(format!("put the tallies inside: `{f}(value(tally(wages), USD))`"));
            return self.error(d);
        }
        for &tally in &found.tallies {
            if self.laws.tally_counters[tally.0 as usize] == Counters::Closings {
                let name = self.laws.tally_name(tally).to_owned();
                let d = Diagnostic::error(Code::Portion, format!("`{name}` is counted only by laws that close a year, and their counts are of the year, in no portion of it"))
                    .at(self.law.file, inner.span, format!("`{f}(...)` would always read it as empty"))
                    .help(format!("read the lines `{name}` is made of, which flows count, and put them together here, as the form does"));
                return self.error(d);
            }
        }
        Some(self.push(Node::Within(portion, id)))
    }

    /// The tallies an expression reads, and the first portion it already names, looking through the locals it uses.
    fn reads_of(&self, id: NodeId, found: &mut Found) {
        let range = |r: &std::ops::Range<u32>| self.args[r.start as usize..r.end as usize].to_vec();
        match &self.nodes[id as usize] {
            Node::Const(_) | Node::Var(_) => {}
            Node::Local(slot) => {
                if let Some(&defined) = self.let_exprs.get(*slot as usize).filter(|&&d| d != NodeId::MAX) {
                    self.reads_of(defined, found);
                }
            }
            Node::Field(a, _) | Node::Neg(a) | Node::Not(a) | Node::Is(a, _) => self.reads_of(*a, found),
            Node::Bin(_, a, b) | Node::And(a, b) | Node::Or(a, b) | Node::Let(_, a, b) => {
                self.reads_of(*a, found);
                self.reads_of(*b, found);
            }
            Node::If(c, a, b) => {
                for part in [c, a, b] {
                    self.reads_of(*part, found);
                }
            }
            Node::Call(_, r) | Node::Param(_, r) => range(r).into_iter().for_each(|arg| self.reads_of(arg, found)),
            Node::Tally(tally, year) => {
                found.tallies.push(*tally);
                if let Some(year) = year {
                    self.reads_of(*year, found);
                }
            }
            Node::Within(portion, _) => {
                found.nested.get_or_insert(match portion {
                    Portion::Here => "here",
                    Portion::Home => "home",
                    Portion::Sourced(_) => "sourced",
                });
            }
        }
    }

    fn index(&mut self, name: &str, args: &[Expr], span: axiom_syntax::Span) -> Option<NodeId> {
        let Some(param) = self.visible_param(name) else {
            let owned: Vec<String> = self.chain.iter().flat_map(|&s| self.laws.params.iter().filter(move |p| p.system == s).map(|p| p.name.clone())).collect();
            let known: Vec<&str> = owned.iter().map(String::as_str).collect();
            return self.unknown("param", name, span, known);
        };
        let p = &self.laws.params[param as usize];
        let want = p.years as usize + p.keys;
        if args.len() != want {
            let shape = if p.years { format!("`{name}[year{}]`", ", key".repeat(p.keys)) } else { format!("`{name}[{}]`", vec!["key"; p.keys].join(", ")) };
            return self.error(
                Diagnostic::error(Code::ParamKey, format!("`{name}` takes {want} key{}, found {}", if want == 1 { "" } else { "s" }, args.len()))
                    .at(self.law.file, span, format!("written with {}", args.len()))
                    .with(p.file, p.at, format!("`{name}` is declared here"))
                    .help(format!("write it as {shape}")),
            );
        }
        // A key written as a bare word that no row has is a mistake we can name now.
        for (i, a) in args.iter().enumerate().skip(p.years as usize) {
            let ExprKind::Word(w) = &a.kind else { continue };
            if w.contains('.') || self.var_for(w).is_some() || self.locals.iter().any(|(n, _)| n == w) {
                continue;
            }
            let column = i - p.years as usize;
            let seen: Vec<&str> = p.rows.iter().filter_map(|r| r.keys.get(column)).map(|&s| self.laws.sym(s)).collect();
            if !seen.contains(&w.as_str()) {
                let near = nearest(w, seen.iter().copied());
                let mut d = Diagnostic::error(Code::ParamKey, format!("no row of `{name}` has the key `{w}`")).at(self.law.file, a.span, "this key").with(p.file, p.at, format!("`{name}` has rows for: {}", dedup(&seen).join(", ")));
                for n in near {
                    d = d.fix(format!("did you mean `{n}`?"), vec![Edit { file: self.law.file, span: a.span, text: n.to_owned() }]);
                }
                return self.error(d);
            }
        }
        // A key is the variable or the local it names, else the key word of the param's rows, which no name of the book can
        // take: an entity called `door` leaves `energy-limit[door]` the row of doors.
        let keys: Vec<Vec<Sym>> = (0..p.keys).map(|column| p.rows.iter().filter_map(|r| r.keys.get(column).copied()).collect()).collect();
        let years = p.years as usize;
        let lowered: Vec<Option<NodeId>> = args.iter().enumerate().map(|(i, a)| if i < years { self.expr(a) } else { self.keyed(a, &keys[i - years]) }).collect();
        let ids: Option<Vec<NodeId>> = lowered.into_iter().collect();
        let ids = ids?;
        let start = self.args.len() as u32;
        self.args.extend(ids);
        Some(self.push(Node::Param(param, start..self.args.len() as u32)))
    }

    /// A param key: an expression, or a bare word naming a row (`single`).
    /// A key of a param: a bare word that is no variable and no local of the law is the key word of the param's rows
    /// (`keys`, the words of its column) when it is one, and anything else is an expression, read when the law is asked.
    fn keyed(&mut self, a: &Expr, keys: &[Sym]) -> Option<NodeId> {
        if let ExprKind::Word(w) = &a.kind
            && !w.contains('.')
            && self.var_for(w).is_none()
            && !self.locals.iter().any(|(n, _)| n == w)
            && let Some(&key) = keys.iter().find(|&&k| self.laws.sym(k) == w)
        {
            return Some(self.push(Node::Const(ConstVal::Word(key))));
        }
        self.expr(a)
    }
}

/// What an expression read: its tallies, and the first portion it already named.
#[derive(Default)]
struct Found {
    tallies: Vec<TallyId>,
    nested: Option<&'static str>,
}

/// A system as an expression writes it: `us/ny`, a name or names joined by slashes.
fn system_path(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Word(w) if !w.contains('.') => Some(w.clone()),
        ExprKind::Binary(Op::Div, a, b) => Some(format!("{}/{}", system_path(a)?, system_path(b)?)),
        _ => None,
    }
}

/// A one-of slot a law reads, and the options it has.
struct Choices {
    slot: Sym,
    options: Vec<Word>,
}

/// A name with no dot, as an expression is written when it may be an option of a slot.
fn bare(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Word(w) if !w.contains('.') => Some(w),
        _ => None,
    }
}

/// A life in years that falls on whole months: `27.5y` is 330 months. The lexer reads it as one word.
fn years(word: &str) -> Option<Span> {
    let months = Ratio::parse(word.strip_suffix('y')?)?.checked_mul(Ratio { num: 12, den: 1 })?;
    i32::try_from(months.num).ok().filter(|_| months.den == 1).map(Span::months)
}

fn dedup<'a>(words: &[&'a str]) -> Vec<&'a str> {
    let mut out: Vec<&str> = Vec::new();
    for w in words {
        if !out.contains(w) {
            out.push(w);
        }
    }
    out
}

enum Range {
    Exactly(usize),
    AtLeast(usize),
}

impl Range {
    fn accepts(&self, n: usize) -> bool {
        match *self {
            Range::Exactly(k) => n == k,
            Range::AtLeast(k) => n >= k,
        }
    }

    fn words(&self) -> String {
        match *self {
            Range::Exactly(1) => "1 argument".into(),
            Range::Exactly(k) => format!("{k} arguments"),
            Range::AtLeast(k) => format!("at least {k} arguments"),
        }
    }
}

/// What a purpose-owned or kind-owned law's file and name look like in a label.
pub(crate) fn law_at(law: &RawLaw) -> At {
    At { file: law.file, span: law.name_span }
}
