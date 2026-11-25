//! Running one law on one occasion.
//!
//! An occasion is a flow (or a slice of it recognized in one year), a relieved parcel, restricted money spent, a place
//! at the end of a day, or a day a law was set for (a deadline, the end of a year, a closing). [`fire`] walks the law's
//! steps in order. A `when` that is false or faults ends the law; a `let` that faults poisons what
//! reads it; an effect that faults is skipped and the fault is reported. Counts take effect after the law ends, but
//! later steps of the same law see them, so a `require` after a `count` judges the running total that includes this
//! flow. Nothing here mutates the book or the store: the effects are returned for the caller to apply.

use axiom_core::{Day, Qty, Span};
use axiom_engine::{Place, Purpose};
use axiom_model::{Book, Carry, Class, KnownSlot, Taking, Value as Given, Word};

use crate::assets::{Part, PartKind};
use crate::depreciation::{self, Over};
use crate::held::Held;
use crate::ir::{Cmp, ConstVal, Effect, Func, Law, Laws, Matcher, Node, NodeId, Portion, Quantity, Slot, StepKind, Sym, TallyId, Trigger, Var};
use crate::params::Value;
use crate::sourcing::Sourcing;
use crate::tally::{self, Counted, Key, Side};
use crate::value::{self, Fault, Got, Val};
use crate::words::{Reach, Way};

/// What a law can see of the occasion it fired on.
#[derive(Clone, Copy, Default)]
pub(crate) struct Occasion {
    pub from: Option<Place>,
    pub to: Option<Place>,
    pub purpose: Option<Purpose>,
    /// The `^code` of the line the flow was written on, if it carries one.
    pub code: Option<u32>,
    /// What the flow's money is tied to, or none.
    pub tie: Option<Place>,
    pub amount: Option<Val>,
    /// The sales tax the flow holds, in the unit of its amount; none for a flow that holds none.
    pub sales_tax: Option<Val>,
    /// The asset the flow is `of`, if it is of one.
    pub of: Option<Place>,
    pub gain: Option<Qty>,
    pub proceeds: Option<Qty>,
    /// What the laws had taken from the basis of the asset sold by the day of its sale.
    pub depreciation: Option<Qty>,
    pub held: Option<Span>,
    pub taking: Option<Taking>,
    /// The part of an asset a law that consumes is asked about.
    pub part: Option<Part>,
    /// The days an `each` law is asked about.
    pub over: Option<Over>,
}

/// What a law can look at: the book, the laws, what has been counted so far and what the places hold.
#[derive(Clone, Copy)]
pub(crate) struct Sight<'a> {
    pub book: &'a Book,
    pub laws: &'a Laws,
    pub store: &'a dyn Counted,
    pub held: &'a Held,
    /// Where the income of each flow is sourced, for the portions of a tally.
    pub sourcing: &'a Sourcing,
}

/// An obligation a law created.
#[derive(Clone, Debug)]
pub(crate) struct OweOut {
    pub amount: Qty,
    pub to: Place,
    pub due: Day,
    pub name: Sym,
    pub penalty: bool,
    /// For a penalty, what the requirement it stood in for says.
    pub message: Option<String>,
}

/// What a requirement compared: the figure counted, the one it is held to, and whether that one is a floor.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bound {
    pub counted: Qty,
    pub limit: Qty,
    pub floor: bool,
}

/// A `require` or `warn` that did not hold.
pub(crate) struct Violation {
    pub step: usize,
    pub warn: bool,
    pub message: Option<String>,
    /// The two sides of the comparison that failed, when it was one.
    pub reading: Option<Bound>,
    /// The amount that was not nothing, or fell short of it: `900 USD` for `remaining == empty`.
    pub found: Option<Qty>,
}

#[derive(Default)]
pub(crate) struct Effects {
    pub counts: Vec<(TallyId, Qty)>,
    pub owes: Vec<OweOut>,
    /// Basis to take from the part, each with the step that took it.
    pub consumes: Vec<(Qty, axiom_syntax::Span)>,
    /// Losses to send into the lots bought near the sale.
    pub carries: Vec<Carry>,
    pub violations: Vec<Violation>,
    /// The last comparison each `require` or `warn` made, by step.
    pub readings: Vec<(usize, Bound)>,
    pub faults: Vec<(axiom_syntax::Span, Fault)>,
    /// Param lookups that used an earlier year's row: param, the year asked, keys, the year used.
    pub stale: Vec<(u32, i32, [Option<Sym>; 3], i32)>,
}

pub(crate) struct Eval<'a> {
    pub book: &'a Book,
    pub laws: &'a Laws,
    pub law: &'a Law,
    pub owner: Place,
    pub subject: Place,
    /// Whose tallies `tally` reads: the owner's, except while `filers` asks about one of the people a return is filed for.
    reading: Place,
    pub day: Day,
    pub year: i32,
    pub occ: Occasion,
    pub store: &'a dyn Counted,
    pub held: &'a Held,
    sourcing: &'a Sourcing,
    /// The portion of the year's counts being read, inside `here(...)`, `home(...)` and `sourced(...)`.
    within: Option<Portion>,
    /// `None` while flows are being counted (read the running sums); a day for a closing law (what had been counted).
    pub asof: Option<Day>,
    /// The occasion is marked `!`: a requirement is waived.
    pub waived: bool,
    /// The steps before this one were decided for every row at once (see [`crate::view`]); the walk starts here.
    pub first: usize,
    pending: Vec<(Key, Qty)>,
    locals: Vec<Got>,
    recording: bool,
    noted: Option<Bound>,
    found: Option<Qty>,
    stale: Vec<(u32, i32, [Option<Sym>; 3], i32)>,
}

impl<'a> Eval<'a> {
    pub fn new(sight: Sight<'a>, law: &'a Law, owner: Place, subject: Place, (day, year): (Day, i32), occ: Occasion) -> Eval<'a> {
        let Sight { book, laws, store, held, sourcing } = sight;
        Eval {
            book,
            laws,
            law,
            owner,
            subject,
            reading: owner,
            day,
            year,
            occ,
            store,
            held,
            sourcing,
            within: None,
            asof: None,
            waived: false,
            first: 0,
            pending: Vec::new(),
            locals: vec![Err(Fault::Type("a name read before it was bound")); law.locals as usize],
            recording: false,
            noted: None,
            found: None,
            stale: Vec::new(),
        }
    }

    // ── Steps ────────────────────────────────────────────────────────────

    pub fn fire(mut self) -> Effects {
        let mut out = Effects::default();
        let law = self.law;
        for (index, step) in law.steps.iter().enumerate().skip(self.first) {
            match &step.kind {
                StepKind::When(n) | StepKind::Unless(n) => {
                    let negate = matches!(step.kind, StepKind::Unless(_));
                    match self.get(*n).and_then(Val::truth) {
                        Ok(b) if b != negate => {}
                        Ok(_) => break,
                        Err(f) => {
                            out.faults.push((step.span, f));
                            break;
                        }
                    }
                }
                StepKind::Let(slot, n) => self.locals[*slot as usize] = self.get(*n),
                StepKind::Effect(e) => self.effect(e, step.span, false, &mut out),
                StepKind::Require { cond, otherwise, message, warn } => {
                    self.recording = true;
                    (self.noted, self.found) = (None, None);
                    let verdict = self.get(*cond).and_then(Val::truth);
                    self.recording = false;
                    let (reading, found) = (self.noted.take(), self.found.take());
                    if let Some(bound) = reading {
                        out.readings.retain(|(s, _)| *s != index);
                        out.readings.push((index, bound));
                    }
                    match verdict {
                        Ok(true) => {}
                        Ok(false) if self.waived => {}
                        Ok(false) if !otherwise.is_empty() => {
                            let priced = out.owes.len();
                            for e in otherwise {
                                self.effect(e, step.span, true, &mut out);
                            }
                            out.owes[priced..].iter_mut().for_each(|o| o.message.clone_from(message));
                        }
                        Ok(false) => out.violations.push(Violation { step: index, warn: *warn, message: message.clone(), reading, found }),
                        Err(f) => out.faults.push((step.span, f)),
                    }
                }
            }
        }
        out.stale = std::mem::take(&mut self.stale);
        out
    }

    fn effect(&mut self, effect: &Effect, span: axiom_syntax::Span, penalty: bool, out: &mut Effects) {
        match effect {
            Effect::Count(c) => match self.get(c.amount).and_then(|v| self.counted(v, c.tally)) {
                Ok(q) if q.is_zero() => {}
                Ok(q) => {
                    let key = (self.owner, self.year, c.tally);
                    self.pending.push((key, q));
                    out.counts.push((c.tally, q));
                }
                Err(f) => out.faults.push((span, f)),
            },
            Effect::Owe(o) => {
                let amount = self.get(o.amount).and_then(|v| base_qty(self.book, v, self.day));
                let due = match o.by {
                    Some(by) => self.get(by).and_then(|v| match v {
                        Val::Day(d) => Ok(d),
                        _ => Err(Fault::Type("`by` takes a date")),
                    }),
                    None => Ok(self.day),
                };
                match (amount, due) {
                    (Ok(q), _) if q.is_zero() => {}
                    (Ok(amount), Ok(due)) => out.owes.push(OweOut { amount, to: o.to, due, name: o.name, penalty, message: None }),
                    (Err(f), _) | (_, Err(f)) => out.faults.push((span, f)),
                }
            }
            Effect::Consume(amount) => match self.get(*amount).and_then(|v| base_qty(self.book, v, self.day)) {
                Ok(q) if q.is_zero() => {}
                Ok(q) if q < Qty::ZERO => out.faults.push((span, Fault::Type("`consume` takes basis away, so it cannot take a negative amount"))),
                Ok(q) => out.consumes.push((q, span)),
                Err(f) => out.faults.push((span, f)),
            },
            Effect::Carry(c) => {
                let amount = self.get(c.amount).and_then(|v| base_qty(self.book, v, self.day));
                match (amount, self.get(c.to), self.get(c.within), self.occ.amount) {
                    (Ok(q), ..) if q <= Qty::ZERO => {}
                    (Ok(amount), Ok(Val::Unit(to)), Ok(Val::Span(within)), Some(Val::Money(_, sold))) if to == sold => out.carries.push(Carry { amount, within }),
                    (Ok(_), Ok(Val::Unit(_)), Ok(Val::Span(_)), _) => out.faults.push((span, Fault::Unmodelled("a loss carried to another commodity than the one sold"))),
                    (Err(f), ..) | (_, Err(f), ..) | (_, _, Err(f), _) => out.faults.push((span, f)),
                    _ => out.faults.push((span, Fault::Type("`carry` takes an amount, the commodity it goes to and how near the sale"))),
                }
            }
        }
    }

    /// What a count adds to its tally: an amount in the base currency, or a number kept as the tally of numbers keeps it.
    /// A tally holds one or the other, so a count of the other is a fault (when both were known, the law did not compile).
    fn counted(&self, v: Val, tally: TallyId) -> Result<Qty, Fault> {
        match (v, self.laws.quantity(tally)) {
            (Val::Zero, _) => Ok(Qty::ZERO),
            (Val::Num(number), Quantity::Number) => tally::kept(number).ok_or(Fault::Type("a number counted is exact to six places")),
            (Val::Num(_), Quantity::Money) => Err(Fault::Type("a tally holds amounts, and this counts a number")),
            (Val::Money(..), Quantity::Number) => Err(Fault::Type("a tally holds numbers, and this counts an amount")),
            (v, _) => base_qty(self.book, v, self.day),
        }
    }

    /// The day the facts of a place are read as of: the day of the occasion, except for a closing law, which figures a
    /// year and reads what holds at its close, December 31 (the code fixes marital status, blindness and age there).
    fn as_of(&self) -> Day {
        match self.law.trigger {
            Trigger::Closing { .. } => Day::from_ymd(self.year, 12, 31).unwrap_or(self.day),
            _ => self.day,
        }
    }

    // ── Expressions ──────────────────────────────────────────────────────

    pub fn get(&mut self, id: NodeId) -> Got {
        let node = &self.law.nodes[id as usize];
        match node {
            Node::Const(c) => Ok(constant(*c)),
            Node::Var(v) => self.var(*v),
            // Inside a portion a local is read again from its definition: what it read of the tallies is of the portion.
            Node::Local(slot) => match self.within {
                Some(_) => self.get(self.law.lets[*slot as usize]),
                None => self.locals[*slot as usize],
            },
            Node::Field(base, slot) => {
                let b = self.get(*base)?;
                self.field(b, *slot)
            }
            Node::Neg(a) => value::neg(self.get(*a)?),
            Node::Not(a) => Ok(Val::Bool(!self.get(*a)?.truth()?)),
            Node::Bin(op, a, b) => self.binary(*op, *a, *b),
            Node::And(a, b) => {
                if !self.get(*a)?.truth()? {
                    return Ok(Val::Bool(false));
                }
                Ok(Val::Bool(self.get(*b)?.truth()?))
            }
            Node::Or(a, b) => {
                if self.get(*a)?.truth()? {
                    return Ok(Val::Bool(true));
                }
                Ok(Val::Bool(self.get(*b)?.truth()?))
            }
            Node::If(c, a, b) => {
                let pick = if self.get(*c)?.truth()? { *a } else { *b };
                self.get(pick)
            }
            Node::Is(left, range) => {
                let v = self.get(*left)?;
                for m in &self.law.matchers[range.start as usize..range.end as usize] {
                    if self.matched(v, m)? {
                        return Ok(Val::Bool(true));
                    }
                }
                Ok(Val::Bool(false))
            }
            Node::Let(slot, value, body) => {
                self.locals[*slot as usize] = self.get(*value);
                self.get(*body)
            }
            Node::Call(f, range) => self.call(*f, range.clone()),
            Node::Param(p, range) => self.param(*p, range.clone()),
            Node::Tally(t, year) => self.tally(*t, *year),
            Node::Within(portion, expr) => {
                let outside = self.within.replace(*portion);
                let got = self.get(*expr);
                self.within = outside;
                got
            }
        }
    }

    fn var(&self, v: Var) -> Got {
        let missing = || Fault::Type("this is not known on this occasion");
        match v {
            Var::Amount => self.occ.amount.ok_or_else(missing),
            Var::SalesTax => self.occ.amount.map(|_| self.occ.sales_tax.unwrap_or(Val::Zero)).ok_or_else(missing),
            Var::Of => self.occ.amount.map(|_| self.occ.of.map_or(Val::Zero, Val::Place)).ok_or_else(missing),
            Var::From => self.occ.from.map(Val::Place).ok_or_else(missing),
            Var::To => self.occ.to.map(Val::Place).ok_or_else(missing),
            Var::Purpose => self.occ.purpose.map(Val::Purpose).ok_or_else(missing),
            Var::Code => self.occ.amount.map(|_| self.occ.code.map_or(Val::Zero, Val::Code)).ok_or_else(missing),
            Var::Date => Ok(Val::Day(self.day)),
            Var::Year => Ok(Val::ratio(self.year as i64)),
            Var::Gain => self.occ.gain.map(|q| Val::Money(q, self.book.base)).ok_or_else(missing),
            Var::Proceeds => self.occ.proceeds.map(|q| Val::Money(q, self.book.base)).ok_or_else(missing),
            Var::Depreciation => self.occ.depreciation.map(|q| Val::Money(q, self.book.base)).ok_or_else(missing),
            Var::Held => self.occ.held.map(Val::Span).ok_or_else(missing),
            Var::Taking => self.occ.taking.map(Val::Taking).ok_or_else(missing),
            Var::Owner => Ok(Val::Place(self.owner)),
            Var::Tie => Ok(Val::Place(self.occ.tie.filter(|&tie| tie != Place::NONE).unwrap_or(self.owner))),
            Var::Business => self.business().map(Val::Place),
            Var::Subject => Ok(Val::Place(self.subject)),
            Var::Balance => self.balance(self.subject),
            Var::Remaining => crate::held::remaining(self.book, self.subject, self.day).map(|q| Val::Money(q, self.book.base)),
            Var::DaysHome => self.days(|resident, system, year| resident.days_home(system, year)),
            Var::MonthsHome => self.days(|resident, system, year| resident.months_home(system, year)),
            Var::DaysInYear => Ok(Val::ratio(if axiom_core::day::is_leap(self.year) { 366 } else { 365 })),
        }
    }

    /// A number of the year being figured that the resident's stays in the reading system decide.
    fn days(&self, of: impl Fn(&crate::ir::Resident, crate::ir::Origin, i32) -> u32) -> Got {
        let resident = self.laws.resident.as_ref().ok_or(Fault::Type("no entity lives in a system"))?;
        Ok(Val::ratio(i64::from(of(resident, self.law.system, self.year))))
    }

    /// The entity the owner owns that the occasion's trade is: the flow's tie when it is one, else the only one the owner
    /// has. Two businesses and a flow tied to neither is a question the flow cannot answer.
    fn business(&self) -> Result<Place, Fault> {
        let owned = |place: Place| place != self.owner && self.book.pocket(place) == self.owner;
        if let Some(tie) = self.occ.tie.filter(|&tie| tie != Place::NONE && owned(tie)) {
            return Ok(tie);
        }
        let mut found = (0..self.book.places.len() as u32).map(Place).filter(|&place| owned(place));
        match (found.next(), found.next()) {
            (Some(only), None) => Ok(only),
            (None, _) => Err(Fault::NoBusiness),
            _ => Err(Fault::Type("the owner owns more than one business, and this flow is `for` none of them")),
        }
    }

    /// What the things an entity owns cost, bought by the end of the year and no more than ten years before it (the
    /// unadjusted basis immediately after acquisition of qualified property, IRC §199A(b)(6)): the purchases and the
    /// improvements the model read, whatever has been taken from them since.
    fn property(&self, owner: Place) -> Got {
        let end = Day::from_ymd(self.year, 12, 31).ok_or(Fault::Type("that is not a year"))?;
        let start = end.checked_add(Span::months(-120)).ok_or(Fault::Type("a date past the calendar"))?;
        let cost: Qty = self.book.acquisitions.iter().filter(|a| a.day > start && a.day <= end && self.book.is_asset(a.place) && self.book.owner(a.place) == owner).map(|a| a.basis).sum();
        Ok(Val::Money(cost, self.book.base))
    }

    fn balance(&self, place: Place) -> Got {
        self.held.balance(self.book, place, self.day).map(|q| Val::Money(q, self.book.base))
    }

    fn field(&self, base: Val, slot: Slot) -> Got {
        match (slot, base) {
            (Slot::Unit, Val::Money(_, u)) => Ok(Val::Unit(u)),
            (Slot::Unit, _) => Err(Fault::Type("only an amount has a unit")),
            (Slot::Balance, Val::Place(p)) => self.balance(p),
            (Slot::Balance, _) => Err(Fault::Type("only a place has a balance")),
            (Slot::Age, Val::Place(p)) => {
                let born = self.slot_value(p, self.book.known_slot(KnownSlot::Born).map(|word| Sym(word.0)).ok_or(Fault::Type("no `born` slot is declared"))?)?;
                match born {
                    Val::Day(d) => Ok(Val::Span(self.as_of().since(d))),
                    _ => Err(Fault::Type("`born` is a date")),
                }
            }
            (Slot::Age, _) => Err(Fault::Type("only a person has an age")),
            (Slot::Cost, Val::Place(p)) => {
                let part = self.part_of(p).ok_or(Fault::Type("only a part of an asset has a cost, and this law is not asked about one"))?;
                Ok(Val::Money(part.cost, self.book.base))
            }
            (Slot::InService(slot), Val::Place(p)) => match self.part_of(p) {
                Some(part) => Ok(Val::Day(part.in_service)),
                None => self.slot_value(p, slot),
            },
            (Slot::Year, Val::Day(day)) => Ok(Val::ratio(i64::from(day.year()))),
            (Slot::Year, _) => Err(Fault::Type("only a date has a year")),
            (Slot::Cost | Slot::InService(_), _) => Err(Fault::Type("only a thing has a cost or a day it went into service")),
            (Slot::Property, Val::Place(p)) => self.property(p),
            (Slot::Property, _) => Err(Fault::Type("only an entity has property")),
            // What the asset's own amounts say (its land, its area) are of what was bought, not of what was added; what it is
            // (a fact such as whether the owner takes part in it) is of the asset and of every part.
            (Slot::Prop(name), Val::Place(p)) if self.part_of(p).is_some_and(|part| part.kind == PartKind::Improvement) => match self.slot_value(p, name) {
                Ok(fact) if !matches!(fact, Val::Money(..)) => Ok(fact),
                _ => Ok(Val::Zero),
            },
            (Slot::Prop(name), Val::Place(p)) => self.slot_value(p, name),
            (Slot::Prop(_), _) => Err(Fault::Type("only a thing has slots")),
        }
    }

    /// The part of an asset the law is asked about, if `place` is that asset.
    fn part_of(&self, place: Place) -> Option<Part> {
        self.occ.part.filter(|_| place == self.subject)
    }

    /// A slot of a place as of the occasion: the last value a dated line gave it by then, else what is written under it,
    /// else the nearest default up its kinds, as the value of its type. A symbol is the book's word of the same number
    /// (`Laws::syms`).
    fn slot_value(&self, place: Place, slot: Sym) -> Got {
        let value = self.book.slot_on(place, Word(slot.0), self.as_of()).ok_or(Fault::Unset { place, slot })?;
        Ok(match value {
            Given::Day(day) => Val::Day(day),
            Given::Number(ratio) | Given::Percent(ratio) => Val::Num(ratio),
            Given::Bool(flag) => Val::Bool(flag),
            Given::Amount(qty, unit) | Given::Measure(qty, unit) => Val::Money(qty, unit),
            Given::Purpose(purpose) => Val::Purpose(purpose),
            Given::Choice(word) => Val::Word(Sym(word.0)),
            Given::Entity(place) => Val::Place(place),
            Given::System(system) => Val::System(system),
        })
    }

    /// Whether the value is what the matcher names; a matcher that names a slot reads the subject's.
    fn matched(&self, v: Val, m: &Matcher) -> Result<bool, Fault> {
        let Matcher::Slot(slot) = m else { return Ok(matches(self.book, self.laws, self.owner, v, m)) };
        let Val::Purpose(purpose) = self.slot_value(self.subject, *slot)? else { return Err(Fault::Type("a slot read by `is` names a purpose")) };
        Ok(matches!(v, Val::Purpose(p) if self.book.purpose_range(purpose).contains(&p.0)))
    }

    fn binary(&mut self, op: Cmp, a: NodeId, b: NodeId) -> Got {
        let (x, y) = (self.get(a)?, self.get(b)?);
        match op {
            Cmp::Add => value::add(x, y),
            Cmp::Sub => value::sub(x, y),
            Cmp::Mul => self.times(x, y),
            Cmp::Div => value::div(x, y),
            Cmp::Eq | Cmp::Ne => {
                let same = value::same(x, y)?;
                if self.recording {
                    self.note(op, x, y);
                }
                Ok(Val::Bool(same == (op == Cmp::Eq)))
            }
            Cmp::Lt | Cmp::Le | Cmp::Gt | Cmp::Ge => {
                let ord = value::order(x, y)?;
                if self.recording {
                    self.note(op, x, y);
                }
                Ok(Val::Bool(match op {
                    Cmp::Lt => ord.is_lt(),
                    Cmp::Le => ord.is_le(),
                    Cmp::Gt => ord.is_gt(),
                    _ => ord.is_ge(),
                }))
            }
        }
    }

    /// A product: an amount scaled by a number, or an amount of something times what a unit of it is worth, which is an
    /// amount of money (`miles * mileage-rate[year]`), rounded once, half to even, as a price is.
    fn times(&self, x: Val, y: Val) -> Got {
        match (x, y) {
            (Val::Zero, _) | (_, Val::Zero) => Ok(Val::Zero),
            (Val::Money(q, unit), Val::Rate(rate, money, per)) | (Val::Rate(rate, money, per), Val::Money(q, unit)) if unit == per => {
                Ok(Val::Money(axiom_model::convert(q, self.book.scale(unit), rate, self.book.scale(money)), money))
            }
            (Val::Rate(..), _) | (_, Val::Rate(..)) => Err(Fault::Type("a rate is multiplied by an amount of what it is per")),
            _ => value::mul(x, y),
        }
    }

    /// What a comparison in a requirement leaves to say if it fails. Two amounts in order are a reading: the figure
    /// on the left, counted, against the one on the right, a ceiling for `<` and `<=` and a floor for `>` and `>=`.
    /// An amount against `empty` is the amount that was found.
    fn note(&mut self, op: Cmp, x: Val, y: Val) {
        match (x, y) {
            (Val::Money(p, _), Val::Money(q, _)) if !matches!(op, Cmp::Eq | Cmp::Ne) => {
                self.noted = Some(Bound { counted: p, limit: q, floor: matches!(op, Cmp::Gt | Cmp::Ge) });
            }
            (Val::Money(found, _), Val::Zero) | (Val::Zero, Val::Money(found, _)) => self.found = Some(found),
            _ => {}
        }
    }

    fn args(&self, range: &std::ops::Range<u32>) -> Vec<NodeId> {
        self.law.args[range.start as usize..range.end as usize].to_vec()
    }

    fn call(&mut self, f: Func, range: std::ops::Range<u32>) -> Got {
        let args = self.args(&range);
        match f {
            Func::StraightLine => {
                let over = self.occ.over.ok_or(Fault::Type("this is not known on this occasion"))?;
                match (self.get(args[0])?, self.get(args[1])?, self.get(args[2])?) {
                    (Val::Money(basis, unit), Val::Span(life), Val::Day(start)) => depreciation::straight_line(basis, life, start, over).map(|q| Val::Money(q, unit)),
                    _ => Err(Fault::Type("`straight-line` takes a basis, a life and the day it begins")),
                }
            }
            Func::Total(way, over) => self.total(way == Way::In, over),
            Func::Filers => self.count_of(self.filers(), args[0]),
            Func::Dependents => self.count_of(self.dependents(), args[0]),
            Func::FilersTotal => self.total_of(self.filers(), args[0]),
            Func::FilersLeast => self.least_of(self.filers(), args[0]),
            Func::Known => match self.get(args[0]) {
                Ok(_) => Ok(Val::Bool(true)),
                Err(Fault::Unset { .. } | Fault::NoBusiness) => Ok(Val::Bool(false)),
                Err(other) => Err(other),
            },
            Func::DependentsTotal => self.total_of(self.dependents(), args[0]),
            Func::PeopleTotal => {
                let filers = self.total_of(self.filers(), args[0])?;
                value::add(filers, self.total_of(self.dependents(), args[0])?)
            }
            Func::Round(mode) => value::round(mode, self.get(args[0])?, self.get(args[1])?),
            Func::BusinessDay => match self.get(args[0])? {
                Val::Day(day) => Ok(Val::Day(day.business_day())),
                _ => Err(Fault::Type("`business-day` takes a date")),
            },
            Func::Value => {
                let x = self.get(args[0])?;
                let Val::Unit(target) = self.get(args[1])? else {
                    return Err(Fault::Type("`value` takes the unit to convert to"));
                };
                match x {
                    Val::Zero => Ok(Val::Zero),
                    Val::Money(q, u) if u == target => Ok(Val::Money(q, u)),
                    Val::Money(q, u) if target == self.book.base => {
                        self.book.value(q, u, self.day).map(|q| Val::Money(q, target)).ok_or(Fault::Price { unit: u, day: self.day })
                    }
                    Val::Money(..) => Err(Fault::Unmodelled("conversion to a currency other than the base")),
                    _ => Err(Fault::Type("`value` converts an amount")),
                }
            }
            Func::Min | Func::Max => {
                let mut best = self.get(args[0])?;
                for &a in &args[1..] {
                    let next = self.get(a)?;
                    let ord = value::order(next, best)?;
                    if (f == Func::Min && ord.is_lt()) || (f == Func::Max && ord.is_gt()) {
                        best = next;
                    }
                }
                Ok(best)
            }
            Func::Abs => {
                let x = self.get(args[0])?;
                if value::order(x, Val::Zero)?.is_lt() { value::neg(x) } else { Ok(x) }
            }
            Func::Date => {
                let mut parts = [0i32; 3];
                for (slot, &a) in parts.iter_mut().zip(&args) {
                    match self.get(a)? {
                        Val::Num(r) if r.den == 1 => *slot = i32::try_from(r.num).map_err(|_| Fault::Type("a date part too large"))?,
                        _ => return Err(Fault::Type("`date` takes a year, a month and a day")),
                    }
                }
                Day::from_ymd(parts[0], parts[1] as u32, parts[2] as u32).map(Val::Day).ok_or(Fault::Type("that is not a day of the calendar"))
            }
            Func::Progressive => {
                let Val::Schedule(p, r) = self.get(args[0])? else {
                    return Err(Fault::Type("`progressive` takes a schedule"));
                };
                let x = self.get(args[1])?;
                let Value::Schedule(brackets, unit) = &self.laws.param(p).row(r).value else {
                    return Err(Fault::Type("`progressive` takes a schedule"));
                };
                let q = match x {
                    Val::Zero => Qty::ZERO,
                    Val::Money(q, u) if u == *unit => q,
                    _ => return Err(Fault::Type("a schedule is applied to an amount of its own unit")),
                };
                crate::params::progressive(brackets, q).map(|t| Val::Money(t, *unit)).ok_or(Fault::Type("a tax too large to count exactly"))
            }
        }
    }

    /// An expression read for one of the people of a return, a filer or a dependent: `self` is the person, and `tally`
    /// reads the person's own tallies, those the laws written for a kind of place counted into the owner of the place.
    fn as_person(&mut self, person: Place, expr: NodeId) -> Got {
        let (subject, reading) = (self.subject, self.reading);
        (self.subject, self.reading) = (person, person);
        let got = self.get(expr);
        (self.subject, self.reading) = (subject, reading);
        got
    }

    /// What the expression comes to for each of `people`, each read as `self`, added up.
    fn total_of(&mut self, people: &[Place], expr: NodeId) -> Got {
        let mut total = Val::Zero;
        for &person in people {
            total = value::add(total, self.as_person(person, expr)?)?;
        }
        Ok(total)
    }

    /// The least of what the expression comes to for each of `people`, each read as `self`.
    fn least_of(&mut self, people: &[Place], expr: NodeId) -> Got {
        let mut least: Option<Val> = None;
        for &person in people {
            let next = self.as_person(person, expr)?;
            least = Some(match least {
                Some(best) if !value::order(next, best)?.is_lt() => best,
                _ => next,
            });
        }
        least.ok_or(Fault::Type("a return with no people has no least of them"))
    }

    /// How many of `people` the condition holds of, each read as `self`.
    fn count_of(&mut self, people: &[Place], condition: NodeId) -> Got {
        let mut held = 0;
        for &person in people {
            held += i64::from(self.as_person(person, condition).and_then(Val::truth)?);
        }
        Ok(Val::ratio(held))
    }

    /// The people claimed on the return: those claimed by the owner or by one of the return's filers. They are no filers:
    /// their own places and income are not the return's. They were found once for the whole run, with the resident
    /// (`Resident::dependents`).
    fn dependents(&self) -> &'a [Place] {
        self.laws.resident.as_ref().map_or(&[], |resident| resident.dependents(self.owner))
    }

    /// The people a return is filed for: the members of the household the owner is, else the owner alone. They were
    /// found once for the whole run, with the resident (`Resident::filers`).
    fn filers(&self) -> &'a [Place] {
        self.laws.resident.as_ref().map_or(&[], |resident| resident.filers(self.owner))
    }

    /// What arrived at the subject, or left it, over the month or year of the day (to the day), or ever.
    fn total(&self, arriving: bool, over: Reach) -> Got {
        let from = match over {
            Reach::Month => self.day.month_start(),
            Reach::Year => self.day.year_start(),
            Reach::Ever => Day::MIN,
        };
        self.held.total(self.book, self.subject, arriving, from, self.day).map(|sum| Val::Money(sum, self.book.base))
    }

    fn param(&mut self, p: u32, range: std::ops::Range<u32>) -> Got {
        let args = self.args(&range);
        let param = self.laws.param(p);
        let mut at = 0;
        let mut day = Day::MIN;
        let mut year = self.year;
        if param.years {
            day = match self.get(args[0])? {
                Val::Num(r) if r.den == 1 => {
                    year = r.num as i32;
                    Day::from_ymd(year, 1, 1).ok_or(Fault::Type("that is not a year"))?
                }
                Val::Day(d) => {
                    year = d.year();
                    d
                }
                _ => return Err(Fault::Type("a param is looked up by a year or a date")),
            };
            at = 1;
        }
        let mut keys = [None; 3];
        let mut words: Vec<Sym> = Vec::new();
        for (i, &a) in args[at..].iter().enumerate() {
            let sym = match self.get(a)? {
                Val::Word(s) => s,
                Val::Unit(u) => self.laws.find_sym(self.book.unit_name(u)).ok_or(Fault::Type("a key no row has"))?,
                _ => return Err(Fault::Type("a param key is a name")),
            };
            if i < 3 {
                keys[i] = Some(sym);
            }
            words.push(sym);
        }
        match param.find(&words, day) {
            Ok(found) => {
                if let Some(used) = found.stale {
                    self.stale.push((p, year, keys, used));
                }
                Ok(match &param.row(found.row).value {
                    Value::Money(q, u) => Val::Money(*q, *u),
                    Value::Rate(rate, money, per) => Val::Rate(*rate, *money, *per),
                    Value::Num(r) => Val::Num(*r),
                    Value::Schedule(..) => Val::Schedule(p, found.row),
                })
            }
            Err(miss) => Err(Fault::Row { param: p, year, keys, miss }),
        }
    }

    fn tally(&mut self, t: TallyId, year: Option<NodeId>) -> Got {
        let year = match year {
            Some(y) => match self.get(y)? {
                Val::Num(r) if r.den == 1 => r.num as i32,
                _ => return Err(Fault::Type("a tally is read for a year")),
            },
            None => self.year,
        };
        let key = (self.reading, year, t);
        if let Some(portion) = self.within {
            return self.portion(key, portion);
        }
        let counted = self.store.counted(key, self.asof);
        let pending: Qty = self.pending.iter().filter(|(k, _)| *k == key).map(|(_, q)| *q).sum();
        Ok(match self.laws.quantity(t) {
            Quantity::Money => Val::Money(counted + pending, self.book.base),
            Quantity::Number => Val::Num(tally::number(counted + pending)),
        })
    }
}

impl Eval<'_> {
    /// The part of the year's counts of a tally that the reading system's days and the sources of the income pick out. Only
    /// a law of the year can ask: a law of flows reads a running sum, which does not keep what each count came from.
    fn portion(&mut self, key: Key, portion: Portion) -> Got {
        let t = key.2;
        let resident = self.laws.resident.as_ref().ok_or(Fault::Type("no entity lives in a system"))?;
        let side = Side { book: self.book, resident, sourcing: self.sourcing, system: self.law.system };
        let counted = self.store.counted_in(key, portion, &side, self.asof).ok_or(Fault::Type("a portion of a tally is read by the laws of the year, not by a law of flows"))?;
        Ok(match self.laws.quantity(t) {
            Quantity::Money => Val::Money(counted, self.book.base),
            Quantity::Number => Val::Num(tally::number(counted)),
        })
    }
}

/// An amount in the base currency: converted at the price of the day if it is another unit.
pub(crate) fn base_qty(book: &Book, v: Val, day: Day) -> Result<Qty, Fault> {
    match v {
        Val::Zero => Ok(Qty::ZERO),
        Val::Money(q, u) if u == book.base => Ok(q),
        Val::Money(q, u) => book.value(q, u, day).ok_or(Fault::Price { unit: u, day }),
        _ => Err(Fault::Type("a tally, an obligation or a consumption takes an amount")),
    }
}

/// Whether a value is what a matcher of an `is` names: a place of the kind or held at the entity, a purpose in the
/// subtree, the unit or a unit of the kind. `owner` is the entity the occasion is figured for.
pub(crate) fn matches(book: &Book, laws: &Laws, owner: Place, v: Val, m: &Matcher) -> bool {
    match (v, m) {
        (Val::Place(p), Matcher::Kind(k)) => {
            let info = &book.places[p.0 as usize];
            match info.kind {
                Some(pk) => book.kinds.is_a(pk, *k),
                None => {
                    (laws.asset_kind == Some(*k) && info.class == Class::Asset && p != owner) || (laws.debt_kind == Some(*k) && info.class == Class::Debt)
                }
            }
        }
        (Val::Place(p), Matcher::Place(q)) => {
            let mut at = Some(p);
            while let Some(x) = at {
                if x == *q {
                    return true;
                }
                at = book.places[x.0 as usize].at.filter(|&n| n != x);
            }
            false
        }
        (Val::Purpose(p), Matcher::Purpose(range)) => range.contains(&p.0),
        (Val::Code(c), Matcher::Code(wanted)) => c == *wanted,
        (Val::Taking(t), Matcher::Taking(wanted)) => t == *wanted,
        (Val::Word(w), Matcher::Choice(option)) => w == *option,
        (Val::Unit(u), Matcher::Unit(w)) => u == *w,
        (Val::Unit(u), Matcher::Kind(k)) => {
            book.units[u.0 as usize].kind.is_some_and(|uk| book.kinds.is_a(uk, *k))
        }
        _ => false,
    }
}

fn constant(c: ConstVal) -> Val {
    match c {
        ConstVal::Zero => Val::Zero,
        ConstVal::Money(q, u) => Val::Money(q, u),
        ConstVal::Num(r) => Val::Num(r),
        ConstVal::Span(s) => Val::Span(s),
        ConstVal::Bool(b) => Val::Bool(b),
        ConstVal::Day(d) => Val::Day(d),
        ConstVal::Word(s) => Val::Word(s),
        ConstVal::Unit(u) => Val::Unit(u),
        ConstVal::Place(p) => Val::Place(p),
        ConstVal::Purpose(p) => Val::Purpose(p),
    }
}

