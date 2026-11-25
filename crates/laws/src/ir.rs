//! Laws once they are checked: names resolved, expressions in a flat arena.
//!
//! An expression is a run of [`Node`]s in one vector per law, children before parents, so a node refers to its
//! operands by index and evaluating one is a recursion over small `Copy` values. Everything a name could mean has been
//! decided by then (a variable, a tally, a place, a unit, a param), so the evaluator matches on tags and looks
//! nothing up by string.

use std::collections::HashMap;
use std::ops::Range;

use axiom_core::{Day, Id, Qty, Ratio, Span};
use axiom_engine::{Place, Purpose, Unit};
use axiom_model::{At, KindInfo, Period, SystemInfo, Taking};
use axiom_syntax::{Span as Text, vocabulary};

use crate::params::Param;
use crate::scan::Doc;
use crate::words::{Reach, Way};

/// An interned name: a filing status, a slot, an obligation's name.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Sym(pub u32);

/// A tally's name, as a number.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct TallyId(pub u32);

/// Whose rules a law, a param or a tally belongs to: a system's, or the project's own (the files that say no `system`).
/// The project is a case of its own rather than a system among them: it has no name a book could write, no `lives` can
/// name it, and every question about the systems (which govern, which a file declares) has a different answer for it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Origin {
    Project,
    System(Id<SystemInfo>),
}

/// A law, by its place in [`Laws`].
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct LawId(pub u32);

pub(crate) type NodeId = u32;

vocabulary! {
    /// What a law talks about as it fires.
    pub enum Var {
        Amount = "amount",
        /// The sales tax the flow holds, in the unit of its amount: `empty` for a flow that holds none.
        SalesTax = "sales-tax",
        /// The thing the flow is `of` (`#purchase of laptop`, `#repair of condo`): the asset a payment bought, improved or
        /// kept up, `empty` for a flow that is of none. Tested by kind, as a place is: `of is rental-home`.
        Of = "of",
        From = "from",
        To = "to",
        Purpose = "purpose",
        /// The `^code` the line the flow was written on carries: `empty` for a line that carries none.
        Code = "code",
        Date = "date",
        Year = "year",
        Gain = "gain",
        Proceeds = "proceeds",
        /// What the laws had taken from the basis of the asset sold, part by part, by the day of the sale: the depreciation it
        /// had. Known only to the sale of an asset, not to a lot sold from a place that holds a commodity.
        Depreciation = "depreciation",
        Held = "held",
        /// What took the gain out: units sold, money paid for what the account pays, or money withdrawn.
        Taking = "taking",
        Owner = "owner",
        /// Whose the flow is when it is not the owner's own: the entity its money is tied to (`for studio`), else the owner.
        /// A kind of entity is asked of it, as of a place: `tie is sole-proprietorship`.
        Tie = "tie",
        /// The entity the owner owns that carries on the trade the occasion is about: the flow's tie when that is one, else
        /// the only one the owner has. Its slots are read as a place's are: `business.specified-service`.
        Business = "business",
        Subject = "self",
        /// What the subject holds on the day, valued in the base currency.
        Balance = "balance",
        /// What of a restricted subject's money is still unspent on the day.
        Remaining = "remaining",
        /// The days of the year the reading system governs the resident by a residence: its laws' own part of the year.
        DaysHome = "days-home",
        /// The calendar months of the year in which the reading system is home for 15 days or more (New Jersey's rule that
        /// "15 days or more is considered a month").
        MonthsHome = "months-home",
        /// The days in the calendar year being figured: 365, or 366.
        DaysInYear = "days-in-year",
    }
}

impl Var {
    /// Whether only the sale that made a gain knows it: the gain, its proceeds, how long it was held, what took it out and
    /// the depreciation of an asset.
    pub(crate) const fn of_gain(self) -> bool {
        matches!(self, Var::Gain | Var::Proceeds | Var::Depreciation | Var::Held | Var::Taking)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Func {
    Value,
    Min,
    Max,
    Abs,
    Date,
    Progressive,
    /// `total(in, year)`: what arrived at, or left, the subject over the month or year of the day, or ever.
    Total(Way, Reach),
    /// `straight-line(basis, life, start, month, mid-month)`: the part of a basis recovered in the period an `each`
    /// law is asked about. The period and the convention are words the lowering checks, not arguments.
    StraightLine,
    /// `filers(self.blind)`: how many of the people a return is filed for the condition holds of, each read as `self`.
    Filers,
    /// `filers-total(min(tally(x), cap))`: an amount worked out for each of the people a return is filed for, each read as
    /// `self`, added up.
    FilersTotal,
    /// `filers-least(tally(wages))`: the least of what an expression comes to for each of the people a return is filed for,
    /// each read as `self` (the earned income of the spouse who earned less).
    FilersLeast,
    /// `known(self.adoption-final)`: whether the expression can be figured, which it cannot when a slot it reads is unset.
    /// Any other fault is still a fault.
    Known,
    /// `dependents(self.born > date(year - 17, 12, 31))`: how many of the people claimed on the return the condition
    /// holds of, each read as `self`.
    Dependents,
    /// `dependents-total(min(tally(x), cap))`: an amount worked out for each of the people claimed on the return, each
    /// read as `self`, added up.
    DependentsTotal,
    /// `people-total(...)`: the same for the filers and the dependents together, the people a return is about (a student
    /// is one or the other).
    PeopleTotal,
    /// `round-down(x, 1 USD)`: `x` to a multiple of the step.
    Round(Rounding),
    /// `business-day(date(year, 6, 15))`: the day itself, or the next that is no Saturday, Sunday or legal holiday.
    BusinessDay,
}

/// Which multiple of the step a `round` function takes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Rounding {
    /// The multiple at or below, toward minus infinity.
    Down,
    /// The multiple at or above, toward plus infinity.
    Up,
    /// The nearest multiple, a half going away from zero as the IRS rounds to whole dollars.
    Nearest,
}

/// What a tally holds: money in the base currency, or plain numbers (how many filers are 65 or older). It holds one of
/// them, never both.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Quantity {
    Money,
    Number,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Slot {
    Unit,
    Age,
    Balance,
    /// What a part of an asset cost, in the base currency.
    Cost,
    /// The day a part of an asset went into service: for the purchase, the property of that name if it is written.
    InService(Sym),
    /// The calendar year of a date.
    Year,
    /// What the things an entity owns cost, bought by the end of the year and within ten years of it.
    Property,
    /// A property of the thing, or its kind's default.
    Prop(Sym),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Cmp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

/// The right side of an `is`, resolved.
#[derive(Clone, Debug)]
pub(crate) enum Matcher {
    /// The kind of a place or a unit is this kind or under it.
    Kind(Id<KindInfo>),
    /// The purpose lies in this subtree (its pre-order range).
    Purpose(Range<u32>),
    /// A place is this entity, or is held at it.
    Place(Place),
    Unit(Unit),
    /// The `^code` a line carries (`code is ^invoice-12`), as a position in [`axiom_model::Book::codes`].
    Code(u32),
    /// A purpose the subject names in one of its slots (`is self.grant-purpose`): its subtree, read when it is asked.
    Slot(Sym),
    /// What took a gain out: `taking is paid`.
    Taking(Taking),
    /// An option of the one-of slot the left side reads: `owner.filing is separate`.
    Choice(Sym),
}

#[derive(Clone, Debug)]
pub(crate) enum Node {
    Const(ConstVal),
    Var(Var),
    Local(u16),
    Field(NodeId, Slot),
    Neg(NodeId),
    Not(NodeId),
    Bin(Cmp, NodeId, NodeId),
    And(NodeId, NodeId),
    Or(NodeId, NodeId),
    If(NodeId, NodeId, NodeId),
    /// `let x = A in B`: `A` figured once into local `slot`, then `B`.
    Let(u16, NodeId, NodeId),
    /// `x is A | B`: the matchers are `matchers[range]`.
    Is(NodeId, Range<u32>),
    /// A function of the arguments `args[range]`.
    Call(Func, Range<u32>),
    /// `param[args]`.
    Param(u32, Range<u32>),
    /// `tally(name)` or `tally(name, year)`.
    Tally(TallyId, Option<NodeId>),
    /// `here(expr)`, `home(expr)`, `sourced(expr, us/ny)`: the expression, with every tally in it, and in the locals it uses,
    /// read in a portion of the year's counts.
    Within(Portion, NodeId),
}

/// Which of the year's counts of a tally a reading adds up, told by where the count fell and where its income is sourced.
/// The reading system is the system of the law that reads. It applies to an expression, which is read once in each portion
/// that is asked.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Portion {
    /// The counts on the days the reading system is home, and those sourced to it on any day: the income a return of a
    /// part-year resident or a nonresident is made of.
    Here,
    /// The counts on the days the reading system is home, whatever their source: the income of a residence period.
    Home,
    /// The counts on the days the reading system is home that are sourced to another system: the income a credit for the
    /// tax of that system is figured on.
    Sourced(Id<SystemInfo>),
}

/// A literal, with no reference into the book to resolve at run time.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum ConstVal {
    Zero,
    Money(Qty, Unit),
    Num(Ratio),
    Span(Span),
    Bool(bool),
    Day(Day),
    Word(Sym),
    Unit(Unit),
    Place(Place),
    Purpose(Purpose),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Owe {
    pub amount: NodeId,
    pub to: Place,
    pub by: Option<NodeId>,
    pub name: Sym,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Count {
    pub amount: NodeId,
    pub tally: TallyId,
}

/// `carry -gain to amount.unit within 30d`: a loss sent into the basis of the lots of a commodity bought that near the sale.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Carry {
    pub amount: NodeId,
    pub to: NodeId,
    pub within: NodeId,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Effect {
    Count(Count),
    Owe(Owe),
    /// `consume amount`: basis taken from the part of the asset the law is asked about.
    Consume(NodeId),
    Carry(Carry),
}

#[derive(Clone, Debug)]
pub(crate) enum StepKind {
    When(NodeId),
    Unless(NodeId),
    Let(u16, NodeId),
    Effect(Effect),
    Require { cond: NodeId, otherwise: Vec<Effect>, message: Option<String>, warn: bool },
}

#[derive(Clone, Debug)]
pub(crate) struct Step {
    pub span: Text,
    pub kind: StepKind,
}

/// When a law runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Trigger {
    /// Value arriving at a place.
    In,
    /// Value leaving a place.
    Out,
    /// A parcel relieved by a sale.
    Gain,
    /// A flow of a purpose, or touching a place.
    Flow,
    /// `each year closing MM-DD`: on that day of the year after, for the year.
    Closing { month: u32, day: u32 },
    /// `each year by EXPRESSION`: on the day the expression names for the year, which it reads as `year`, for that year.
    Annual,
    /// After every day the subject's balance changes.
    Always,
    /// Restricted money of the subject spent, by the flow that spent it.
    Spend,
    /// On the day the law's `by` expression names for the subject.
    By,
    /// On the last day of every month or year.
    Each(Period),
}

impl Trigger {
    /// Whether the law fires on a flow, so that `amount`, `from`, `to` and `purpose` say something.
    pub fn has_row(self) -> bool {
        matches!(self, Trigger::In | Trigger::Out | Trigger::Gain | Trigger::Flow | Trigger::Spend)
    }

    /// Whether the law fires on a whole flow, which has a price and the sales tax inside it.
    pub fn has_price(self) -> bool {
        matches!(self, Trigger::In | Trigger::Out | Trigger::Flow)
    }

    /// Whether the law is judged on the days things happen, as opposed to a day it is set for.
    pub fn on_flows(self) -> bool {
        self.has_row() || self == Trigger::Always
    }
}

/// Who a law governs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Owner {
    /// The resident entity, under each system of its residence.
    System,
    /// Every place of this kind, or under it.
    Kind(Id<KindInfo>),
    /// Every flow of this purpose, or under it.
    Purpose(Purpose),
    /// This place alone: the law was written under it.
    Place(Place),
}

pub struct Law {
    pub name: String,
    /// The system that declared it: params it reads and tallies it counts are scoped there.
    pub system: Origin,
    pub owner: Owner,
    /// Written under `extend KIND` in a system that does not declare the kind: it governs the places of the kind only on
    /// the days the system governs the return.
    pub extension: bool,
    pub trigger: Trigger,
    pub overrides: Option<String>,
    pub doc: Doc,
    /// The law's name, for a label.
    pub at: At,
    pub(crate) nodes: Vec<Node>,
    pub(crate) args: Vec<NodeId>,
    pub(crate) matchers: Vec<Matcher>,
    pub(crate) steps: Vec<Step>,
    pub(crate) locals: u16,
    /// What each local is defined as, by its number: a portion reads the definition again, in the portion.
    pub(crate) lets: Vec<NodeId>,
    /// For a `by` law, the day it names for its subject.
    pub(crate) by: Option<NodeId>,
    /// The tallies it reads this year, for the order closings run in, and those it writes.
    pub reads: Vec<TallyId>,
    pub writes: Vec<TallyId>,
}

impl Law {
    /// For a law that takes basis from the parts of an asset, the period at the end of which it is asked about each
    /// part on its own.
    pub(crate) fn consumes(&self) -> Option<Period> {
        match self.trigger {
            Trigger::Each(period) if self.steps.iter().any(|s| matches!(s.kind, StepKind::Effect(Effect::Consume(_)))) => Some(period),
            _ => None,
        }
    }

    /// Whether one of the law's `is` tests names the purpose, or one above it (`when purpose is #rent` watches
    /// `#rent/late`): the flows of that purpose are the ones it may count, although it is written under none. A purpose
    /// read from a slot (`is self.grant-purpose`) is known only when the law is asked, and is not among them.
    pub fn watches(&self, purpose: Purpose) -> bool {
        self.matchers.iter().any(|m| matches!(m, Matcher::Purpose(range) if range.contains(&purpose.0)))
    }

    /// Whether the law, asked about a slice sold, can send its loss into the lots of the commodity.
    pub(crate) fn carries(&self) -> bool {
        self.steps.iter().any(|s| matches!(s.kind, StepKind::Effect(Effect::Carry(_))))
    }
}

pub struct System {
    /// How a report says it.
    pub name: String,
    /// The file that declares it; none for the project, and for a system no source of the book uses.
    pub file: Option<u32>,
    /// This system and the systems it uses, nearest first, transitively.
    pub chain: Vec<Origin>,
}

/// Who counts into a tally, which decides whether a portion of it can be read.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Counters {
    /// No law counts into it: it reads as empty.
    Nobody,
    /// Only laws that close a year do, and what they count is of the year.
    Closings,
    /// Some law asked on days does: a flow, a balance, the end of a month.
    Days,
}

/// A tally as a `tally` line declared it: what it holds, who it belongs to and what it is.
#[derive(Clone, Debug)]
pub struct Declared {
    pub quantity: Quantity,
    /// The system whose tally it is: where a report lists it.
    pub system: Origin,
    /// The tally's name on the line.
    pub at: At,
    /// The word after the name that says what it holds, when the line has one.
    pub(crate) holds: Option<Text>,
    /// The `///` block above the line.
    pub doc: Doc,
}

/// The laws and params of a book, checked.
pub struct Laws {
    pub project: System,
    /// By the model's id of the system, for every system the book can name.
    pub systems: Vec<System>,
    pub laws: Vec<Law>,
    pub(crate) params: Vec<Param>,
    pub tallies: Vec<String>,
    pub(crate) tally_ids: HashMap<String, TallyId>,
    /// For each tally, what it holds and the line that says so: its declaration, or else the first count of a known
    /// type; none while neither exists (such a tally holds money, which is what a count of an unknown type was before
    /// numbers).
    pub(crate) tally_kinds: Vec<Option<(Quantity, At)>>,
    /// For each tally, its declaration, if it has one.
    pub tally_declared: Vec<Option<Declared>>,
    /// For each tally, the system that declares it, else the first that counts it: where a report lists it.
    pub tally_home: Vec<Origin>,
    /// For each tally, who counts into it: the counts of a portion of the year are those of laws asked on days.
    pub(crate) tally_counters: Vec<Counters>,
    /// Every interned name. The first are the book's words (`Book::words`) in the book's order, so `Sym(n)` is the
    /// book's `Word(n)` for every word it has; the names only a law says follow.
    pub(crate) syms: Vec<String>,
    pub(crate) sym_ids: HashMap<String, Sym>,
    /// The resident entity, and the systems it lives under, widest first.
    pub resident: Option<Resident>,
    /// The laws asked in the course of the flows, by stratum, lowest first, and in each stratum by component: the laws
    /// that must be evaluated together (see [`crate::strata`]).
    pub(crate) strata: Vec<Vec<Vec<LawId>>>,
    pub asset_kind: Option<Id<KindInfo>>,
    pub debt_kind: Option<Id<KindInfo>>,
}

/// The days a residence covers, both ends included.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stay {
    /// The first day the laws govern: the day the residence names, else the day the books begin, for a year the books
    /// never saw is not filed for.
    pub from: Day,
    pub until: Day,
    /// The first day the resident was home: the day the residence names, else the first there is, for a residence that
    /// names no `from` has always been, though the books see it only from `from`. A return that prorates by days counts
    /// the first year of such a book as a whole year.
    pub since: Day,
}

impl Stay {
    pub fn contains(self, day: Day) -> bool {
        self.from <= day && day <= self.until
    }

    /// Whether any day of the year is covered.
    pub fn touches(self, year: i32) -> bool {
        let (start, end) = (Day::from_ymd(year, 1, 1), Day::from_ymd(year, 12, 31));
        start.zip(end).is_some_and(|(start, end)| self.from <= end && start <= self.until)
    }
}

/// How a system governs the resident, for some days.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// By a residence: the resident lives under the system, and its laws govern on the days of the stay, for all the
    /// resident's income of those days.
    Residence(Stay),
    /// By a source: income of the year is sourced to the system (a wage of an employer that works in it, the rent of a
    /// property in it), so it files a nonresident's return for the year, over that income, on any day of it.
    Source(i32),
}

impl Mode {
    /// Whether the system governs on the day by this mode.
    pub fn governs(self, day: Day) -> bool {
        match self {
            Mode::Residence(stay) => stay.contains(day),
            Mode::Source(year) => day.year() == year,
        }
    }

    /// Whether the system files for the year by this mode.
    pub fn touches(self, year: i32) -> bool {
        match self {
            Mode::Residence(stay) => stay.touches(year),
            Mode::Source(of) => of == year,
        }
    }
}

/// A system that governs the resident, and how: the system a residence names and every system that one uses, for the
/// days of that residence, and a system some income is sourced to, for the years of that income. A system two residences
/// name governs on the days of both.
#[derive(Clone, Debug)]
pub struct Governing {
    pub system: Origin,
    pub modes: Vec<Mode>,
}

#[derive(Clone, Debug)]
pub struct Resident {
    pub place: Place,
    /// Every system that governs it, widest first and the project last.
    pub governing: Vec<Governing>,
    /// The resident and the members of its household (`member family`): whose places the return counts.
    pub household: Vec<Place>,
    /// By place, the people a return counted for it is filed for: the members of the household it is, else itself. They
    /// are found once, in one pass over the places, so that asking for them costs nothing (`filers(...)`).
    filers: Vec<Vec<Place>>,
    /// By place, the people a return counted for it claims: those `claimed-by` it or by one of its filers. Made in the
    /// same pass (`dependents(...)`).
    dependents: Vec<Vec<Place>>,
}

impl Resident {
    /// A resident, with the people each place files for and the people it claims.
    pub fn new(place: Place, governing: Vec<Governing>, household: Vec<Place>, filers: Vec<Vec<Place>>, dependents: Vec<Vec<Place>>) -> Resident {
        Resident { place, governing, household, filers, dependents }
    }

    /// The people a return counted for `owner` is filed for: the members of the household it is, else itself alone.
    pub fn filers(&self, owner: Place) -> &[Place] {
        &self.filers[owner.0 as usize]
    }

    /// The people claimed on a return counted for `owner`: those claimed by it or by one of its filers.
    pub fn dependents(&self, owner: Place) -> &[Place] {
        &self.dependents[owner.0 as usize]
    }

    fn modes(&self, system: Origin) -> &[Mode] {
        self.governing.iter().find(|g| g.system == system).map_or(&[], |g| &g.modes)
    }

    /// The stays of the residences under the system, in the order they were found.
    fn stays(&self, system: Origin) -> impl Iterator<Item = Stay> + '_ {
        self.modes(system).iter().filter_map(|mode| match *mode {
            Mode::Residence(stay) => Some(stay),
            Mode::Source(_) => None,
        })
    }

    /// Whether the resident is home in the system on the day: a residence covers it.
    pub fn home(&self, system: Origin, day: Day) -> bool {
        self.stays(system).any(|stay| stay.contains(day))
    }

    /// Whether the system governs the resident on the day, by a residence or by income sourced to it in the year.
    pub fn governs(&self, system: Origin, day: Day) -> bool {
        self.modes(system).iter().any(|mode| mode.governs(day))
    }

    /// Whether the system governed the resident on some day of the year, so that its return runs for it.
    pub fn touches(&self, system: Origin, year: i32) -> bool {
        self.modes(system).iter().any(|mode| mode.touches(year))
    }

    /// Whether the system governs the resident on any day.
    pub fn lives_under(&self, system: Origin) -> bool {
        !self.modes(system).is_empty()
    }

    /// The days of the year the resident is home in the system: its stays, which may overlap, counted once.
    pub fn days_home(&self, system: Origin, year: i32) -> u32 {
        let (Some(start), Some(end)) = (Day::from_ymd(year, 1, 1), Day::from_ymd(year, 12, 31)) else { return 0 };
        self.days_between(system, start, end)
    }

    /// The calendar months of the year in which the resident is home in the system for 15 days or more.
    pub fn months_home(&self, system: Origin, year: i32) -> u32 {
        (1..=12)
            .filter_map(|month| Day::from_ymd(year, month, 1).map(|first| self.days_between(system, first, first.month_end())))
            .filter(|&days| days >= 15)
            .count() as u32
    }

    /// The days from `start` to `end`, both included, on which the resident is home in the system.
    fn days_between(&self, system: Origin, start: Day, end: Day) -> u32 {
        let mut spans: Vec<(Day, Day)> = self.stays(system).filter(|stay| stay.since <= end && start <= stay.until).map(|stay| (stay.since.max(start), stay.until.min(end))).collect();
        spans.sort();
        let mut counted = 0;
        let mut covered = Day::MIN;
        for (from, until) in spans {
            let from = if covered >= from { covered.add_days(1) } else { from };
            if from <= until {
                counted += until.days_since(from) as u32 + 1;
                covered = until;
            }
        }
        counted
    }

    /// This resident, with the years each system has income sourced to it: a system the resident does not live under is
    /// governed by that income alone, and one it does live under files for those years besides.
    pub fn sourced(mut self, sources: impl IntoIterator<Item = (Origin, i32)>) -> Resident {
        for (system, year) in sources {
            match self.governing.iter_mut().find(|g| g.system == system) {
                Some(g) => g.modes.push(Mode::Source(year)),
                None => {
                    // Before the project, whose laws are the last of all.
                    let at = self.governing.iter().position(|g| g.system == Origin::Project).unwrap_or(self.governing.len());
                    self.governing.insert(at, Governing { system, modes: vec![Mode::Source(year)] });
                }
            }
        }
        self
    }
}

impl Quantity {
    /// What a tally of this kind holds, for a message.
    pub const fn noun(self) -> &'static str {
        match self {
            Quantity::Money => "amounts",
            Quantity::Number => "numbers",
        }
    }
}

impl Laws {
    pub fn sym(&self, s: Sym) -> &str {
        &self.syms[s.0 as usize]
    }

    pub fn law(&self, id: LawId) -> &Law {
        &self.laws[id.0 as usize]
    }

    pub fn tally_name(&self, id: TallyId) -> &str {
        &self.tallies[id.0 as usize]
    }

    /// What a tally holds.
    pub fn quantity(&self, id: TallyId) -> Quantity {
        self.tally_kinds[id.0 as usize].map_or(Quantity::Money, |(quantity, _)| quantity)
    }

    /// What every tally holds, by number.
    pub fn quantities(&self) -> Vec<Quantity> {
        (0..self.tallies.len() as u32).map(|id| self.quantity(TallyId(id))).collect()
    }

    /// What the `tally` line of a tally says, if it has one.
    pub fn declaration(&self, id: TallyId) -> Option<&Declared> {
        self.tally_declared[id.0 as usize].as_ref()
    }

    pub fn tally_id(&self, name: &str) -> Option<TallyId> {
        self.tally_ids.get(name).copied()
    }

    pub fn system(&self, origin: Origin) -> &System {
        match origin {
            Origin::Project => &self.project,
            Origin::System(id) => &self.systems[id.index()],
        }
    }

    pub fn system_name(&self, origin: Origin) -> &str {
        &self.system(origin).name
    }

    pub(crate) fn intern(&mut self, s: &str) -> Sym {
        if let Some(&id) = self.sym_ids.get(s) {
            return id;
        }
        let id = Sym(self.syms.len() as u32);
        self.syms.push(s.to_owned());
        self.sym_ids.insert(s.to_owned(), id);
        id
    }

    pub(crate) fn find_sym(&self, s: &str) -> Option<Sym> {
        self.sym_ids.get(s).copied()
    }

    pub(crate) fn param(&self, id: u32) -> &Param {
        &self.params[id as usize]
    }
}
