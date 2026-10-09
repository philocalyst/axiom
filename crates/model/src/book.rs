//! The book: everything the sources declare and record, resolved and typed.
//!
//! Names are interned [`Sym`]s and references are typed ids, so nothing below
//! carries a lifetime except the [`Book`] itself, which owns the interner that
//! borrows the source text. Every hierarchy is a pre-ordered [`Tree`]: "is this
//! place under that one", "is this kind a 401k", and "does this jurisdiction
//! include that one" are all interval tests.

use std::cmp::Ordering;

use axiom_core::{
    Arena, Day, DaySet, Days, Dim, Facts, Groups, Id, Interner, Loc, Map, Qty, Ratio, Run, Span, Sym, Timeline, Tree,
};
use std::borrow::Cow;

use crate::addresses::Addresses;
use crate::holders::HolderIndex;
use crate::journal::{
    Assert, ClaimChange, Derivation, Detail, EndEvent, Event, Filed, Flow, FlowRef, Infer, Measure, Origin, Prices,
    Program, Purposed, Reading, RuntimeDetail, RuntimeFlow, RuntimeTxn, Select, Split, Txn, Waive, WrittenOccurrence,
};
use crate::law::{Fault, Law, Owner, Rules, Value};
use crate::names::{Found, Names, Scoped};
use crate::slots::{Schema, Slot};
use crate::split::{Item, Promised, Says, Sign};
use crate::sync::{Format, Pattern, Source};

pub use axiom_core::{Cadence, On, Period};
pub use axiom_syntax::{EventState, Policy};

pub struct Book<'s> {
    pub names: Interner<'s>,
    /// Decoded escaped strings. Unescaped source strings stay as interned
    /// symbols; only text whose meaning differs from its source bytes enters
    /// this compact pool.
    pub text_values: Arena<TextString>,
    /// The currency that basis, totals and net worth are counted in.
    pub base: Id<Commodity>,
    /// `relaxed`: law violations are warnings.
    pub relaxed: bool,
    pub roots: Roots,

    pub places: Tree<Place>,
    /// Sparse outside endpoints for commodities whose kind chain declares
    /// `pays`, keyed by commodity id.
    pub issuer_places: Map<Id<Commodity>, Id<Place>>,
    pub entities: Tree<Entity>,
    pub kinds: Tree<Kind>,
    /// What every kind's things have, and what each takes.
    pub schema: Schema,
    /// The things above, numbered for the facts.
    pub holders: HolderIndex,
    /// Everything the book says of its things, as steps on days: the values of the slots.
    pub facts: Facts,
    /// Where the lines of the language that a diagnostic points back to were written, by the number of the thing, the
    /// number of the slot and, for a slot of several, the member: see [`Book::site`].
    pub sites: Map<(u32, u32, u32), Loc>,
    /// What flows are for: `income`, `spending`, `capital` and the tree beneath
    /// them, pre-ordered so "is groceries food" is an interval test.
    pub purposes: Tree<Purpose>,
    pub systems: Tree<System>,
    pub commodities: Arena<Commodity>,
    /// Identified things: `condo`, `laptop`.
    pub assets: Arena<Asset>,
    /// Promises of flows: `phone with mint`, `mortgage with rocket`.
    pub contracts: Arena<Contract>,
    /// What each contract promises, compiled once when the book is built: its terms and the schedules they fall due on.
    pub promises: crate::promise::Promises,
    /// What each `derive` step makes, apart from how much: one per step of a law.
    pub derived: Arena<Derived>,

    pub laws: Arena<Law>,
    pub rules: Rules,
    /// `budget food 900 USD monthly`, one per budgeted purpose.
    pub budgets: Arena<Budget>,
    pub params: Arena<Param>,
    pub schedules: Arena<Schedule>,
    /// Code placement rules declared by the book. Flow codes live in the
    /// separate flat `codes` arena below.
    pub code_rules: Vec<CodeRule>,
    /// Flow codes, shared by ranges so cloning a forecast flow copies no text.
    pub codes: Arena<Sym>,
    /// Resolved lot selectors used by flows, in one flat arena.
    pub selectors: Arena<Select>,
    /// Rare per-flow facts. Empty details are represented by `None`.
    pub details: Arena<Detail>,
    /// Every pattern that recognizes a memo: named ones (`pattern ach = …`) and
    /// the `known-as` of things.
    pub patterns: Arena<Pattern>,
    /// `format NAME`: how a source's records read.
    pub formats: Arena<Format>,

    pub txns: Arena<Txn>,
    /// Computed journal expressions and grouped line items. Only transactions
    /// that need them have a program handle in `Txn`.
    pub journal_programs: Arena<Program>,
    /// Exact scheduled identities for written contract occurrences. Ordinary
    /// transactions allocate nothing in this sparse pool.
    pub written_occurrences: Arena<WrittenOccurrence>,
    /// Occurrence inputs in the order of the contract terms' `inputs` list.
    /// Each transaction stores a range so the common case of no named inputs
    /// does not allocate, and forecasts can borrow the bindings directly.
    pub input_values: Arena<Option<Amount>>,
    /// Sorted by day; within a day, in declaration order (files in path order,
    /// then source order). Order of declaration decides ties.
    pub flows: Arena<Flow>,
    /// Every flow touching each place (as source or target), in flow order.
    pub touching: Groups<Place, Id<Flow>>,
    /// Sorted by day, then declaration order.
    pub asserts: Vec<Assert>,
    /// Sparse typed expression programs retained by computed value assertions.
    /// Most assertions are written literals and allocate no program.
    pub assertion_programs: Arena<Program>,
    /// Sorted by day, then declaration order.
    pub events: Vec<Event>,
    /// Sorted by day, then source order. Includes promise/place ends and asset
    /// disposals; assets are consumed by the engine without a synthetic flow.
    pub endings: Vec<EndEvent>,
    /// Sorted by day and source order. Claim changes target the source
    /// transaction so itemized claims remain one atomic reference.
    pub claim_changes: Vec<ClaimChange>,
    pub prices: Prices,
    /// Sorted by day, then declaration order.
    pub splits: Vec<Split>,
    /// Work done and things used, sorted by day, then declaration order.
    pub measures: Arena<Measure>,
    /// Named values, sorted by code, then day.
    pub readings: Vec<Reading>,
    /// Returns as filed, in the order they were written.
    pub filed: Vec<Filed>,
    /// The `sync` declarations: where facts from outside come from.
    pub sources: Vec<Source>,
    /// How names are found. [`build`](crate::build) fills it; in a book made by
    /// hand it is empty, and `Book::place` and its siblings find nothing.
    pub lookup: Lookup,
}

/// A string stored only when source escapes were decoded.
#[derive(Debug)]
pub struct TextString(Box<str>);

/// A model string: borrowed source text or an id in the book's decoded-text
/// pool. The handle is `Copy`, so values and journal records stay allocation
/// free after lowering.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Text {
    Borrowed(Sym),
    Owned(Id<TextString>),
}

/// Every way of finding a thing by name: each name and each of its `/`
/// suffixes, mapped to what they may mean.
#[derive(Default)]
pub struct Lookup {
    pub(crate) places: Names<Place>,
    pub(crate) entities: Scoped<Entity>,
    pub(crate) kinds: Scoped<Kind>,
    pub(crate) purposes: Scoped<Purpose>,
    pub(crate) assets: Map<Sym, Id<Asset>>,
    pub(crate) contracts: Map<Sym, Id<Contract>>,
    pub(crate) params: Scoped<Param>,
    pub(crate) laws: Names<Law>,
    pub(crate) commodities: Map<Sym, Id<Commodity>>,
    /// The accounts, by the entities that fill their slots: made once the facts are frozen.
    pub(crate) addresses: Addresses,
}

/// Built-in things every book has.
#[derive(Clone, Copy, Debug)]
pub struct Roots {
    /// The person keeping the book. Owns every place by default.
    pub me: Id<Entity>,
    /// `?`: the unknown party. Value of unknown origin comes from it and
    /// unexplained value goes to it.
    pub unknown: Id<Entity>,
    /// Where `opening` holdings come from: an outside place no law watches.
    pub opening: Id<Entity>,
    /// The market, a party: flows with it are revaluations. A flow between an
    /// asset place and the market's place changes quantity and keeps basis: it
    /// realizes nothing.
    pub market: Id<Entity>,
    /// Root kinds of accounts, by class.
    pub kinds: KindRoots,
    /// The roots of the purpose tree.
    pub purposes: PurposeRoots,
}

/// Built-in kind roots, named so callers never rely on arena positions.
#[derive(Clone, Copy, Debug)]
pub struct KindRoots {
    pub asset: Id<Kind>,
    pub debt: Id<Kind>,
    pub thing: Id<Kind>,
    pub commodity: Id<Kind>,
    pub measure: Id<Kind>,
    pub entity: Id<Kind>,
    /// What a party owes an owner: the kind of an `Asset`-class tab, which says `claim`, so that its parcels stay apart.
    pub claim: Id<Kind>,
    /// What an owner owes a party: the kind of a `Debt`-class tab, which says `claim` as well.
    pub debt_claim: Id<Kind>,
    /// The promises between an owner and a party that have a shape of their own (`employment`, `lease`): the kinds a
    /// contract may be `: KIND` of.
    pub contract: Id<Kind>,
}

/// The roots of the purpose tree. Ordinary purposes have no named root.
#[derive(Clone, Copy, Debug)]
pub struct PurposeRoots {
    pub capital: Id<Purpose>,
    pub transfer: Id<Purpose>,
}

/// Where a place sits: what the owners hold, what they owe, or outside them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Class {
    /// Held by an owner: parcels with basis. Accounts of `asset` kinds,
    /// owners' own holdings, assets, and claims a party owes an owner.
    Asset,
    /// Owed by an owner: a plain balance, or, in a place that says `claim`, parcels of what is owed (negative, as a liability's
    /// balance is). Accounts of `debt` kinds, and claims a party holds on an owner.
    Debt,
    /// Everyone else: parties, `?`, and where openings come from. Value that
    /// reaches one has left the owners; value from one is new to them.
    Outside,
}

impl Class {
    /// Balances are inflow minus outflow. Debts are naturally negative; this
    /// sign shows them the way people read them.
    pub fn display_sign(self) -> i64 {
        match self {
            Class::Asset | Class::Outside => 1,
            Class::Debt => -1,
        }
    }
}

/// A place value can be: `assets/bank/checking`, `expenses/food`, `income/salary`.
#[derive(Debug)]
pub struct Place {
    /// The full path.
    pub path: Sym,
    pub class: Class,
    pub role: Role,
    pub kind: Id<Kind>,
    pub owner: Id<Entity>,
    /// `owner me 50%, jordan 50%`: who owns it, in what shares. Empty for one
    /// owner, which is `owner`.
    pub shares: Box<[Share]>,
    /// `known-as PATTERN, …`: what recognizes it in a statement's memo (§14).
    pub known_as: Box<[Id<Pattern>]>,
    pub doc: Option<Sym>,
    /// `None` for places opened implicitly by a full path.
    pub loc: Option<Loc>,
}

/// Where a report lists a place. The places the book declares come in the tree's order, which is by path. The claim tabs
/// come after them, and the tree has them in the order their claims were first recorded, which nothing a reader sees
/// says: a reader finds a claim by whom it is with, so they are listed by that party's name, what is owed to the owner
/// before what the owner owes, then by owner.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Listing<'s> {
    /// The place's number in the tree, and past every one of them for a tab.
    at: u32,
    with: &'s str,
    class: Class,
    owner: Option<Id<Entity>>,
}

/// What a place is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Role {
    /// A position with an institution: `checking : deposit at chase`.
    Account { institution: Option<Id<Entity>> },
    /// What an owner holds with no institution: cash in hand, and the one
    /// place every owner has.
    Holding(Id<Entity>),
    /// A party as a flow's end. `None` for `?`, the opening, and (until the v4
    /// model lands) v3's income, expense and equity places.
    Outside(Option<Id<Entity>>),
    /// A commodity issuer is a party in its own right, distinct for each
    /// commodity even when several commodities share the same kind.
    Issuer(Id<Commodity>),
    /// Claims between a party and an owner: an `Asset`-class tab holds what the
    /// party owes, a `Debt`-class tab what the owner owes it. Tabs are `claim`
    /// places: each claim stays its own parcel. A tab is not declared: the first claim or loan that
    /// needs it makes it, as the last root of the tree, and `Book::listing` says where reports list it.
    Tab(Id<Entity>),
    /// An identified thing's place: its one unit, and its parts' basis.
    Asset(Id<Asset>),
}

/// Someone: `me`, `acme`, `landlord`, `irs`, `paypal/john`.
#[derive(Debug)]
pub struct Entity {
    pub path: Sym,
    pub kind: Id<Kind>,
    /// Its place as a flow's end: an owner's `Holding`, a party's `Outside`.
    pub place: Option<Id<Place>>,
    /// `owner me` on a business: it is one of the owners, owned by that one.
    pub owner: Option<Id<Entity>>,
    /// `of studio` on a client: what it pays is that owner's.
    pub client_of: Option<Id<Entity>>,
    /// `owner me 60%, theo 40%` on a business: its tallies reach them in these
    /// shares. Empty for a sole owner (`owner`).
    pub owned_by: Box<[Share]>,
    /// `known-as PATTERN, …`: what recognizes it in a statement's memo (§14).
    pub known_as: Box<[Id<Pattern>]>,
    pub doc: Option<Sym>,
    pub loc: Option<Loc>,
}

/// `books cash|accrual`: when a claim counts as income or spending.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Books {
    /// When it is settled.
    #[default]
    Cash,
    /// When it is made (LANGUAGE section 7: "when invoiced").
    Accrual,
}

/// What basis value arriving from outside the owner's asset places takes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Basis {
    /// Its face value in the base currency, or its `@` price: money already
    /// taxed, a purchase.
    #[default]
    Cost,
    /// Nothing: pre-tax deferrals, deducted contributions. All of it is gain
    /// when it leaves.
    Zero,
}

/// What something is: `bank`, `401k`, `stock`, `grant`, `person`.
#[derive(Debug, Clone)]
pub struct Kind {
    pub name: Sym,
    pub sort: Sort,
    /// The system that declared it; `None` for built-ins and project kinds.
    pub system: Option<Id<System>>,
    /// The slots this kind declares itself, a run of [`Schema`]'s: its things have these and its ancestors'.
    pub slots: Run<Slot>,
    /// Only this kind's own laws; ancestors' laws are found through the tree.
    pub laws: Box<[Id<Law>]>,
    /// The kinds of entity that may own what this kind of account classifies (`owner taxpayer`); none says nothing of it.
    pub owners: Box<[Id<Kind>]>,
    pub doc: Option<Sym>,
    pub loc: Option<Loc>,
}

/// What a kind classifies. `Place` covers accounts (`Asset`, `Debt`) and, for
/// the v3 model, `Outside`; `Thing` is for asset kinds.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Sort {
    Place(Class),
    Thing,
    Commodity,
    Entity,
    /// A relator: what two or more entities have between them, and what that says of the flows between them.
    Contract,
}

/// A declared relationship together with the line that established it.
/// Keeping the source beside its resolved value lets diagnostics identify the
/// actual setting even after declarations have been lowered.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct At<T> {
    pub value: T,
    pub loc: Loc,
}

/// A unit of account: `USD`, `VTI`, `BTC`, `HOUSE`.
#[derive(Debug)]
pub struct Commodity {
    pub symbol: Sym,
    pub kind: Id<Kind>,
    /// Decimal places: declared, or the most seen in any written amount.
    pub scale: u8,
    pub doc: Option<Sym>,
    pub loc: Option<Loc>,
}

/// A node of the purpose tree: `groceries : food`.
#[derive(Debug)]
pub struct Purpose {
    pub name: Sym,
    /// Which named root it descends from, or ordinary when it has none.
    pub root: PurposeRoot,
    pub system: Option<Id<System>>,
    /// `of KIND`: it takes an object of this kind (`improvement of thing`).
    pub of: Option<At<Id<Kind>>>,
    /// Only this purpose's own laws; ancestors' laws are found through the tree.
    pub laws: Box<[Id<Law>]>,
    pub doc: Option<Sym>,
    pub loc: Option<Loc>,
}

impl Purpose {
    /// The two named purpose roots, in stable declaration order.
    pub fn roots<'s>(names: &mut Interner<'s>) -> (Tree<Purpose>, [Id<Purpose>; 2]) {
        // The empty first node is the taxonomy's unattached-purpose parent. It is never nameable in source.
        let roots =
            [("", PurposeRoot::Ordinary), ("capital", PurposeRoot::Capital), ("transfer", PurposeRoot::Transfer)];
        let items = roots.map(|(name, root)| Purpose {
            name: names.intern(name),
            root,
            system: None,
            of: None,
            laws: Box::default(),
            doc: None,
            loc: None,
        });
        let (tree, ids) = Tree::build(items.into(), &[None; 3]).expect("roots have no parents");
        (tree, [ids[1], ids[2]])
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum PurposeRoot {
    /// A purpose that does not descend from a named root.
    Ordinary,
    /// Value that joins something they keep: an improvement, a purchase of a
    /// thing. A flow of a capital purpose with an object adds a part to it.
    Capital,
    /// What only passes through the owners: a gift received, tax withheld, a
    /// distribution, a reimbursement.
    Transfer,
}

/// `share 60% for studio`: that share of each flow. A weight is resolved to a
/// rate at build time; `measure` keeps what it was written as, for `why`
/// (`120 SQFT` of `1,000 SQFT`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Share {
    pub rate: Ratio,
    /// An owner bears it (an allocation); a party owes it (a claim).
    pub entity: Id<Entity>,
    pub measure: Option<(Amount, Amount)>,
    pub loc: Loc,
}

/// An identified thing: `asset condo : rental-home`.
#[derive(Debug)]
pub struct Asset {
    pub name: Sym,
    pub kind: Id<Kind>,
    pub owner: Id<Entity>,
    /// Where its one unit sits (`Role::Asset`), unless `at ACCOUNT` names an
    /// institution's place.
    pub place: Id<Place>,
    /// Its own commodity: one unit, precision 0, named after it.
    pub unit: Id<Commodity>,
    /// `part of building`: a unit of it, a room of it. What is `of` the whole is
    /// shared among its parts by their measures (`area`), which are slots.
    pub part_of: Option<At<Id<Asset>>>,
    pub doc: Option<Sym>,
    pub loc: Loc,
}

/// One slot of a contract's kind, filled: `employer acme`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Filler {
    /// The slot's name, as its kind declares it.
    pub slot: Sym,
    pub entity: Id<Entity>,
    /// The line that fills it.
    pub loc: Loc,
}

/// A promise of flows with one party.
#[derive(Debug)]
pub struct Contract {
    pub name: Sym,
    /// `contract NAME : KIND`: what the two sides are to each other, whose legs it writes once.
    pub kind: Option<Id<Kind>>,
    /// Who fills the slots of that kind.
    pub fillers: Box<[Filler]>,
    pub party: Id<Entity>,
    /// Whose promise: the owner of the holding it pays from or into.
    pub owner: Id<Entity>,
    /// The purpose inferred for each promised flow, when declared.
    pub purpose: Option<At<crate::journal::Purposed>>,
    /// The promised flow's description.
    pub description: Option<Text>,
    /// `area 1_000 SQFT`: the denominator for measured contract shares.
    pub area: Option<Amount>,
    /// `from … until …`, cut short by `ends` or extended by a statement: the
    /// days anything is expected at all.
    pub days: Days,
    /// The regular payment schedule, as declared. Absent for a standing-order-only contract; no schedule is
    /// represented by invented active or waived terms.
    pub terms: Option<Terms>,
    /// An optional standing `buy` order, as declared. Its cadence is independent of the regular schedule's.
    pub standing: Option<Terms>,
    /// What statements waived (`DATE NAME waived [until DATE]`): on each stretch, the statement that waived it, or `None`
    /// where the contract is promised. A waiver is a hole in the schedule and changes no term, and it takes the due days of
    /// both schedules at once. It is the only thing that makes a contract differ from one day to the next (LANGUAGE §5 also
    /// has `now 3_050 USD monthly`, and nothing lowers it), so a contract holds its declared terms once and has no stretch of
    /// terms that could differ from them.
    pub waived: Timeline<Option<Change>>,
    /// `buy VTI for 500 USD`: occurrences say how much was bought.
    pub buys: Option<Id<Commodity>>,
    /// `deposit 2_350 USD`: a claim the party holds, and money held for it,
    /// over `days`.
    pub deposit: Option<Amount>,
    /// The holding account named by `deposit ... into HOLDING`.
    pub deposit_holding: Option<Id<Place>>,
    /// When a deposit is due back; defaults to the contract's last day.
    pub deposit_due: Option<Day>,
    /// The owner-side tab that holds the deposit claim until it is returned.
    pub deposit_tab: Option<Id<Place>>,
    pub loan: Option<Loan>,
    /// `DATE NAME now at 6.25%`: what statements say the lender's rate is from a day, in the order of their days. Like a
    /// waiver, a statement about a contract and not a term of its schedule.
    pub rates: Vec<RateChange>,
    /// `DATE NAME ends`: the statement that cut `days` short.
    pub ended: Option<Loc>,
    pub laws: Box<[Id<Law>]>,
    pub doc: Option<Sym>,
    pub loc: Loc,
}

/// What one of a contract's schedules says: when it falls due and what it pays. Declared once; a waiver takes due days
/// out of the schedule (`Contract::waived`) and changes none of this.
#[derive(Clone, Debug)]
pub struct Terms {
    /// `monthly` is one month, `twice monthly` is `TwiceMonthly`, `every 2w` 14 days.
    pub every: Cadence,
    /// Several days are each due (`yearly on 04-15, 06-15, 09-15, 01-15`).
    pub on: Box<[On]>,
    /// One occurrence's typed flow groups, dated the contract's first day. Each group retains its header, split legs,
    /// and line items. Computed amounts point into `program`; the engine evaluates them with this occurrence's inputs.
    pub template: Box<[Promised]>,
    /// Shared law IR for the computed sides of this term's flow templates.
    pub program: Program,
    /// `input water USD`: names occurrences may state (`water = 155.00 USD`).
    pub inputs: Box<[Input]>,
    /// `about`: each occurrence states its own amount; the template's is the
    /// forecast's estimate, and promises do not compare amounts.
    pub estimate: bool,
    /// `due 5d else + 5% #late-fee`.
    pub due: Option<Deadline>,
    /// `grace SPAN`: how far from a due day a line may be dated and still keep it. `None` is half a cadence.
    pub grace: Option<Span>,
    /// `for last month`: each occurrence recognized over a period relative to
    /// its day.
    pub period: Option<Relative>,
    pub covers: Option<Coverage>,
    /// `prorated`: an occurrence that starts or ends inside its period is that
    /// share of it, by days.
    pub prorated: bool,
    /// `rising 3% yearly`, `indexed to cpi yearly`.
    pub escalation: Option<Escalation>,
    /// A loan's yearly rate.
    pub rate: Option<Ratio>,
}

/// A name an occurrence may state: `water = 155.00 USD`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Input {
    pub name: Sym,
    pub unit: Option<Id<Commodity>>,
    pub loc: Loc,
}

/// A deadline after the due day, and what its passing adds.
#[derive(Clone, PartialEq, Debug)]
pub struct Deadline {
    pub after: Span,
    /// The `else` item, compiled into the enclosing term's shared program;
    /// `None` if the deadline only makes the claim late.
    pub otherwise: Option<Item<Says>>,
}

/// What a claim says of itself: the counterparty, the day it was due, where it came from and the line it was written on.
#[derive(Clone, Copy, Debug)]
pub struct Claim {
    pub payee: Option<Id<Entity>>,
    pub due: Option<Day>,
    /// The party's place: where the value came from, or, for a bill, where it went.
    pub from: Id<Place>,
    pub loc: Loc,
    /// The flow of a line that made it, if a line did, and its place among the flows of its transaction.
    pub source: Option<Id<Flow>>,
    pub ordinal: u32,
}

/// Which of a contract's independent schedules an occurrence names.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum ScheduleKind {
    Regular,
    Standing,
    /// The one occurrence that returns a contract's deposit on its last day.
    DepositReturn,
}

/// `for last month|last quarter|last year`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relative {
    Last(Period),
    LastQuarter,
}

/// `covers the month` (the calendar period containing the due day) or
/// `covers 6m` (a span from it).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Coverage {
    Calendar(Period),
    Quarter,
    Span(Span),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Escalation {
    /// `rising 3% yearly`: from each anniversary of `Contract.days.first()`.
    Rising(Ratio),
    /// `indexed to cpi yearly`: scaled by the param's ratio between anniversaries.
    Indexed(Id<Param>),
}

/// Whether a contract covers a typed flow on a particular date.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ContractCoverage {
    None,
    Active,
    Waived,
}

/// Why a contract's forecast amount could not be derived for a day.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ForecastError {
    OutsideContract(Day),
    Waived(Day),
    MissingIndex {
        param: Id<Param>,
        day: Day,
    },
    InvalidIndex {
        param: Id<Param>,
        day: Day,
    },
    IndexFault {
        param: Id<Param>,
        day: Day,
        fault: Fault,
    },
    InvalidRate,
    ConflictingRecognition(Day),
    InvalidCoverage(Day),
    UnsupportedProration(Day),
    UnsupportedLoan(Day),
    /// A ratio past what `Ratio` holds (an escalation compounded over more years than it has room for), or a span that
    /// runs off the calendar.
    Overflow,
}

/// A statement that changed something from a day (LANGUAGE §3): kept with
/// what it set, so `why` and diagnostics can point at it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Change {
    /// The days it holds, as written: from its day, or through its `until`.
    pub days: Days,
    pub description: Option<Text>,
    /// The code that names it, so a later statement can extend or release it.
    pub code: Option<Sym>,
    pub loc: Loc,
}

impl Contract {
    /// The terms of one of the contract's schedules, as declared.
    pub fn terms_of(&self, schedule: ScheduleKind) -> Option<&Terms> {
        match schedule {
            ScheduleKind::Regular => self.terms.as_ref(),
            ScheduleKind::Standing => self.standing.as_ref(),
            ScheduleKind::DepositReturn => None,
        }
    }

    /// The statement that waived the contract on `day`, if one did.
    pub fn waiver_on(&self, day: Day) -> Option<&Change> {
        self.waived.at(day).as_ref()
    }

    /// The stretches of the contract's life, each promised (`None`) or waived by a statement, in order. The first may
    /// begin before the contract does and the last end after it.
    pub fn stretches(&self) -> impl Iterator<Item = (Days, Option<&Change>)> {
        self.waived.within(self.days).map(|(days, waiver)| (days, waiver.as_ref()))
    }

    /// The days a waiver takes out of both schedules.
    pub fn waived_days(&self) -> DaySet {
        self.waived.within(Days::ALWAYS).filter_map(|(days, waiver)| waiver.is_some().then_some(days)).collect()
    }

    /// Whether the contract's terms cover a typed flow on `day`, independently of its own due date. This lets an
    /// explicit contract cadence replace a learned or v3 schedule for the same movement throughout its term, and keeps a
    /// suspension from reviving a fallback schedule for the promise those terms identify.
    #[inline]
    pub fn covers(&self, template: &Flow, day: Day) -> ContractCoverage {
        if !self.days.contains(day) {
            return ContractCoverage::None;
        }
        let terms = [&self.terms, &self.standing].into_iter().flatten();
        match (terms.into_iter().any(|terms| template_covers_flow(terms, template)), self.waiver_on(day)) {
            (false, _) => ContractCoverage::None,
            (true, None) => ContractCoverage::Active,
            (true, Some(_)) => ContractCoverage::Waived,
        }
    }
}

fn template_covers_flow(terms: &Terms, template: &Flow) -> bool {
    terms.template.iter().any(|candidate| {
        same_flow_kind(template, &candidate.header.flow)
            || candidate.legs.iter().any(|leg| same_flow_kind(template, &leg.flow))
    })
}

fn same_flow_kind(a: &Flow, b: &Flow) -> bool {
    let same_purpose = match (a.purpose, b.purpose) {
        (Some(a), Some(b)) => a.purpose == b.purpose && a.of == b.of,
        (None, None) => true,
        _ => false,
    };
    (a.from, a.to, a.out.unit, a.arrive.unit, a.owner, a.payee)
        == (b.from, b.to, b.out.unit, b.arrive.unit, b.owner, b.payee)
        && same_purpose
}

/// `loan 320_000 USD on 2024-02-20 at 5.875% over 30y for condo`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Loan {
    pub principal: Amount,
    pub on: Day,
    pub term: Span,
    /// The asset it financed: interest is `#interest of` it.
    pub asset: Option<Id<Asset>>,
    /// The owner's debt to the party: a loan position, or the tab of a standalone loan contract.
    pub debt: Id<Place>,
    /// `resets yearly from 2029-03-01 to sofr + 2.75% cap 2% life 5%`.
    pub resets: Option<Reset>,
    /// What a flow to the contract does: the default `Shortens`.
    pub prepay: Prepay,
}

/// `2029-03-01 mortgage now at 6.25%`: from its day the lender's yearly rate is this.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RateChange {
    pub day: Day,
    pub rate: Ratio,
    pub loc: Loc,
}

/// A loan's rate follows an index.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reset {
    pub every: Span,
    pub from: Day,
    pub index: Id<Param>,
    pub margin: Ratio,
    /// Largest change at one reset, and over the life, as rates.
    pub cap: Option<Ratio>,
    pub life: Option<Ratio>,
}

/// What a flow to a loan's contract does.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Prepay {
    /// The loan ends sooner and the payment stays.
    #[default]
    Shortens,
    /// The payment is lowered.
    Recasts,
}

/// What a `derive` step makes when its law fires (LANGUAGE §10): an item of the flow that fired it, or a flow of its own.
/// How much is the step's own, an expression of the law; this is everything else, and what `also` and `share` lower to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Derived {
    pub shape: Shape,
    /// What it is for; where it says none, a flow it makes is for what its header is.
    pub purpose: Option<Purposed>,
    /// Who bears it where that is not the header's owner: the entity a `share` is for.
    pub owner: Option<Id<Entity>>,
    pub description: Option<Text>,
    /// Pooled metadata written on the derived flow.
    pub codes: Run<Sym>,
    pub select: Run<Select>,
    pub detail: Option<Id<Detail>>,
    pub waive: Option<Waive>,
    pub loc: Loc,
}

impl Derived {
    /// Whether it makes a flow. A flow of its own does, and an item does when it has something to tell it from its
    /// header (a purpose, another owner); any other item only changes what the header comes to.
    pub fn makes_flow(&self) -> bool {
        matches!(self.shape, Shape::Flow { .. }) || self.purpose.is_some() || self.owner.is_some()
    }

    /// Whether it can be made of a flow that has already moved: a flow of its own, or an item that is a flow along
    /// the header's ends or back. An item that takes from the header, or is a part of it, is an allocation, and the
    /// header's value is gone.
    pub fn follows_a_posted_flow(&self) -> bool {
        match self.shape {
            Shape::Flow { .. } => true,
            Shape::Item(Sign::Add | Sign::Less) => self.makes_flow(),
            Shape::Item(Sign::Carve) => false,
        }
    }

    /// The flow this makes of `amount`, for the law `law` that fired for `header`: along the header's ends (reversed for
    /// a `-` item) or the ends it names, the amount the law came to, and what the line says of it. What it does not
    /// say is the header's, as for a leg or an item the template writes (the contract's party is its payee, whatever
    /// end it is paid to). A header carries no waiver, so there is none to keep. `subject` is the place `self` stands
    /// for, for a law that has one: a contract's has none, and its `self` is the header's own end.
    pub fn flow_from(&self, header: &Flow, law: Id<Law>, amount: Amount, subject: Option<Id<Place>>) -> Flow {
        let (from, to) = match self.shape {
            Shape::Flow { from, to } => (from.at(header.from, subject), to.at(header.to, subject)),
            Shape::Item(Sign::Less) => (header.to, header.from),
            Shape::Item(Sign::Add | Sign::Carve) => (header.from, header.to),
        };
        Flow {
            from,
            to,
            out: amount,
            arrive: amount,
            infer: Infer::Known,
            owner: self.owner.unwrap_or(header.owner),
            purpose: self.purpose.or(header.purpose),
            description: self.description.or(header.description),
            codes: self.codes,
            select: self.select,
            detail: self.detail,
            waive: self.waive,
            loc: self.loc,
            origin: Origin::Derived(Derivation::Law(law)),
            ..header.clone()
        }
    }
}

/// How a derived flow lies against the flow that fired its law.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// `+ 5%`, `- 2.9% + 0.30 USD`: an item of the flow, between its ends.
    Item(Sign),
    /// `-> escrow 410 USD`, `lumen -> retirement 50% of …`: a flow of its own.
    Flow { from: Stand, to: Stand },
}

/// Where one end of a derived flow stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stand {
    /// Nothing is written: where the flow that fired the law has its own end at this position.
    Flow,
    /// `self`, in a law whose `self` is a place or an entity: the end of the flow that the law governs, so that a card's
    /// `issuer -> self` credits the card.
    Subject,
    /// A place the line names.
    At(Id<Place>),
}

impl Stand {
    /// The place this end stands at, given the header's own end at its position and the place `self` stands for, if the
    /// law has one. An end that is `self` where nothing does is the header's own.
    pub fn at(self, own: Id<Place>, subject: Option<Id<Place>>) -> Id<Place> {
        match self {
            Stand::Flow => own,
            Stand::Subject => subject.unwrap_or(own),
            Stand::At(place) => place,
        }
    }
}

/// `budget food 900 USD monthly [carries]` (LANGUAGE §4): a warning when the
/// purpose's total for a window passes the limit in force in it.
#[derive(Debug)]
pub struct Budget {
    pub purpose: Id<Purpose>,
    /// The first day this budget has an active allowance. Earlier dates have
    /// no budget, rather than an implicit zero or unlimited allowance.
    pub starts: Day,
    /// The complete terms in force, with date changes restoring the preceding
    /// terms after a bounded `until` interval.
    pub terms: Timeline<BudgetTerms>,
    /// The law that reports it (`warn total(window) <= limit`), so violations,
    /// headroom and `why` treat a budget as every other cap. Its `Law::budget`
    /// points back here.
    pub law: Id<Law>,
    pub loc: Loc,
}

/// The effective allowance and policy at one date.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BudgetTerms {
    pub limit: Limit,
    pub period: Period,
    /// Judged on the total since it began against its limits summed through
    /// the window: an unspent month lends to the next, an overspent one borrows.
    pub carries: bool,
    /// `funded from HOLDING into HOLDING`: its limit moves each window into
    /// money held for it, which what the purpose spends is drawn from first.
    pub funded: Option<(Id<Place>, Id<Place>)>,
}

/// What a budget allows in a window.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Limit {
    Amount(Amount),
    /// `10% of #income`: that share of another purpose's total, same window.
    Share {
        rate: Ratio,
        of: Id<Purpose>,
    },
    /// A law expression, compiled into the node arena of `Budget::law`.
    Computed(crate::law::NodeId),
}

/// A body of kinds, params and laws: `us`, `us/ca`, `us/401k`. Children
/// include their ancestors: `us/ca/san-francisco` is governed by all three.
#[derive(Debug)]
pub struct System {
    pub path: Sym,
    /// Top-level laws, which govern residents and every place they own.
    pub laws: Box<[Id<Law>]>,
    /// `currency UNIT`: what its laws count in.
    pub currency: Option<Id<Commodity>>,
    /// `rates POLICY`: how it converts.
    pub rates: Option<RatePolicy>,
    pub doc: Option<Sym>,
    /// `None` for an ancestor implied by a deeper path.
    pub loc: Option<Loc>,
}

/// How a system converts between commodities.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RatePolicy {
    /// The day's price.
    Spot,
    /// A param's rates, such as the IRS's yearly averages.
    Param(Id<Param>),
}

/// A conversion together with the exact evidence used to obtain its rate.
/// The variants make it impossible to attach quote evidence to a zero amount
/// or to mistake that amount for a cross-commodity identity rate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Conversion {
    Identity {
        amount: Amount,
    },
    /// A zero amount converted across commodities without requiring a quote.
    Zero {
        amount: Amount,
    },
    Rates {
        amount: Amount,
        rate: Ratio,
        path: RatePath,
    },
}

impl Conversion {
    pub const fn amount(self) -> Amount {
        match self {
            Self::Identity { amount } | Self::Zero { amount } | Self::Rates { amount, .. } => amount,
        }
    }

    pub const fn rate(self) -> Option<Ratio> {
        match self {
            Self::Identity { .. } => Some(Ratio::ONE),
            Self::Zero { .. } => None,
            Self::Rates { rate, .. } => Some(rate),
        }
    }

    pub const fn path(self) -> Option<RatePath> {
        match self {
            Self::Rates { path, .. } => Some(path),
            Self::Identity { .. } | Self::Zero { .. } => None,
        }
    }
}

/// One direct or inverse rate, or the two rates used through the base unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RatePath {
    pub first: RateUse,
    pub second: Option<RateUse>,
}

/// A rate applied from one commodity to another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RateUse {
    pub from: Id<Commodity>,
    pub to: Id<Commodity>,
    pub rate: Ratio,
    pub source: RateSource,
}

/// The declaration selected for one rate leg, kept typed for `why`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RateSource {
    Spot { quoted: Id<Commodity>, quote: Id<Commodity>, as_of: Day, inverted: bool, implied: bool, loc: Loc },
    Param { param: Id<Param>, row: u32, since: Option<Day>, inverted: bool, loc: Loc },
}

/// Why a requested conversion failed.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ConversionError {
    Missing {
        from: Id<Commodity>,
        to: Id<Commodity>,
        day: Day,
        policy: RatePolicy,
    },
    /// Two simultaneously active, unrelated residences select different
    /// policies. Their stable ids let diagnostics point at both declarations.
    PolicyConflict {
        first: Id<System>,
        second: Id<System>,
    },
    Overflow,
}

/// `param limit`: values by time and name keys.
#[derive(Debug)]
pub struct Param {
    pub name: Sym,
    /// `param mileage-rate USD/MI`: what its values are counted in.
    pub unit: Option<Dim<Id<Commodity>>>,
    pub system: Option<Id<System>>,
    /// Sorted by names, then `since`.
    pub rows: Box<[ParamRow]>,
    pub loc: Loc,
}

#[derive(Debug)]
pub struct ParamRow {
    /// A year key `2026` means from 2026-01-01; a date key means from that
    /// day. Lookup takes the latest row at or before the day asked for.
    pub since: Option<Day>,
    pub names: Box<[Sym]>,
    pub value: Value,
    pub loc: Loc,
}

impl Param {
    /// The row with exactly `keys` whose date is latest at or before `day`.
    /// Rows are grouped by their complete name-key tuple, then by date.
    pub fn row(&self, day: Day, keys: &[Sym]) -> Option<&ParamRow> {
        self.row_index(day, keys).map(|(_, row)| row)
    }

    /// The stable index and row with exactly `keys` whose date is latest at
    /// or before `day`. Complete key tuples and then dates must be sorted.
    /// Both tuple bounds and the dated row are found by binary search.
    pub fn row_index(&self, day: Day, keys: &[Sym]) -> Option<(u32, &ParamRow)> {
        self.row_index_by(day, |row_keys| row_keys.cmp(keys))
    }

    /// The stable index and row using an allocation-free comparison against a
    /// caller's typed key source. The comparator orders a row's full name
    /// tuple against the requested tuple.
    pub fn row_index_by(&self, day: Day, mut compare_keys: impl FnMut(&[Sym]) -> Ordering) -> Option<(u32, &ParamRow)> {
        let first = self.rows.partition_point(|row| compare_keys(&row.names) == Ordering::Less);
        if first == self.rows.len() || compare_keys(&self.rows[first].names) != Ordering::Equal {
            return None;
        }
        let after = first + self.rows[first..].partition_point(|row| compare_keys(&row.names) != Ordering::Greater);
        let matching = &self.rows[first..after];
        let upto = matching.partition_point(|row| row.since.is_none_or(|since| since <= day));
        let local_index = upto.checked_sub(1)?;
        let index = first + local_index;
        Some((u32::try_from(index).ok()?, &self.rows[index]))
    }
}

#[cfg(test)]
mod param_lookup_tests {
    use super::*;

    fn row(names: &[Sym], since: Option<Day>, value: i64) -> ParamRow {
        ParamRow { since, names: names.into(), value: Value::Num(Ratio::int(value)), loc: Loc::default() }
    }

    #[test]
    fn row_lookup_binary_searches_full_key_tuple_and_date() {
        let mut names = Interner::default();
        let family = names.intern("family");
        let missing_middle = names.intern("individual");
        let self_only = names.intern("self-only");
        let missing_end = names.intern("zzz");
        let (param_name, family_key) = (names.intern("limit"), [family]);
        let rows = vec![
            row(&family_key, Some(Day::from_ymd(2025, 1, 1).unwrap()), 100),
            row(&family_key, Some(Day::from_ymd(2026, 1, 1).unwrap()), 200),
            row(&[self_only], Some(Day::from_ymd(2025, 1, 1).unwrap()), 50),
        ];
        let param = Param { name: param_name, unit: None, system: None, rows: rows.into(), loc: Loc::default() };

        let day = Day::from_ymd(2026, 6, 1).unwrap();
        let (index, row) = param.row_index(day, &family_key).unwrap();
        assert_eq!(index, 1);
        assert_eq!(row.value, Value::Num(Ratio::int(200)));
        assert_eq!(
            param.row_index_by(day, |row_keys| row_keys.cmp(&family_key)).unwrap().0,
            index,
            "the borrowed comparator selects the same full tuple without a key vector"
        );
        assert_eq!(param.row_index(day, &[self_only]).unwrap().0, 2);
        assert!(param.row_index(day, &[missing_middle]).is_none());
        assert!(param.row_index(day, &[missing_end]).is_none());
        assert!(param.row_index(Day::from_ymd(2024, 12, 31).unwrap(), &[self_only]).is_none());
    }
}

/// Marginal brackets: `0 USD 10% | 12_400 USD 12% | …`.
#[derive(Debug)]
pub struct Schedule {
    pub unit: Id<Commodity>,
    /// Ascending thresholds; the first is zero.
    pub brackets: Box<[Bracket]>,
}

#[derive(Clone, Copy, Debug)]
pub struct Bracket {
    pub from: Qty,
    pub rate: Ratio,
}

/// `code trip-*` / `on expenses/travel/*`: where codes may appear.
#[derive(Debug)]
pub struct CodeRule {
    pub pattern: Sym,
    pub on: Box<[CodeScope]>,
    /// `known-as PATTERN`: how the code appears in memos (§14).
    pub known_as: Box<[Id<Pattern>]>,
    pub loc: Loc,
}

#[derive(Clone, Copy, Debug)]
pub enum CodeScope {
    Places(Sym),
    Kind(Id<Kind>),
}

/// A quantity of one commodity. 16 bytes, `Copy`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Amount {
    pub qty: Qty,
    pub unit: Id<Commodity>,
}

impl Amount {
    pub fn new(qty: Qty, unit: Id<Commodity>) -> Amount {
        Amount { qty, unit }
    }

    pub fn zero(unit: Id<Commodity>) -> Amount {
        Amount { qty: Qty::ZERO, unit }
    }
}

/// Why a written name did not resolve.
pub enum Miss<T> {
    /// Nothing by that name; perhaps the closest name was meant.
    Unknown { suggestion: Option<Sym> },
    /// Several things end with that suffix.
    Ambiguous(Box<[Id<T>]>),
}

// Written out because deriving would demand `T: Debug` of the marker type.
impl<T> std::fmt::Debug for Miss<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Miss::Unknown { suggestion } => f.debug_struct("Unknown").field("suggestion", suggestion).finish(),
            Miss::Ambiguous(ids) => f.debug_tuple("Ambiguous").field(ids).finish(),
        }
    }
}

impl<'s> Book<'s> {
    pub fn name(&self, sym: Sym) -> &'s str {
        self.names.name(sym)
    }

    /// A place's stable report label. Declared positions include their owner and agent so same-named
    /// positions remain distinguishable in every view.
    pub fn place_label(&self, place: Id<Place>) -> Cow<'s, str> {
        let data = &self.places[place];
        if !matches!(data.role, Role::Account { .. }) {
            return Cow::Borrowed(self.name(data.path));
        }
        let address = self.lookup.addresses.shortest_that(place, |fillers, name| {
            matches!(self.lookup.addresses.resolve(fillers, name, None), Found::One(found) if found == place)
        });
        if address.is_empty() {
            return Cow::Borrowed(self.name(data.path));
        }
        Cow::Owned(
            address
                .iter()
                .map(|part| match *part {
                    crate::addresses::Part::Filler(entity) => self.name(self.entities[entity].path),
                    crate::addresses::Part::Name(name) => self.name(name),
                })
                .collect::<Vec<_>>()
                .join("/"),
        )
    }

    /// Where a report lists `place`, so that no report lists places in the order the model made them in.
    pub fn listing(&self, place: Id<Place>) -> Listing<'s> {
        let tab = &self.places[place];
        match tab.role {
            Role::Tab(_) => {
                Listing { at: u32::MAX, with: self.name(tab.path), class: tab.class, owner: Some(tab.owner) }
            }
            _ => Listing { at: place.index() as u32, with: "", class: Class::Asset, owner: None },
        }
    }

    /// Every place in the order a report lists them: see [`Listing`].
    pub fn listed_places(&self) -> Vec<Id<Place>> {
        let mut places: Vec<_> = self.places.ids().collect();
        places.sort_by_key(|&place| self.listing(place));
        places
    }

    /// Adds unescaped source text without an allocation.
    pub fn intern_text(&mut self, text: &'s str) -> Text {
        Text::Borrowed(self.names.intern(text))
    }

    /// Decodes the four escapes accepted by the lexer. Strings without an
    /// escape remain source-borrowed; decoded strings get one pooled allocation.
    pub fn quoted_text(&mut self, raw: &'s str) -> Text {
        if !raw.as_bytes().contains(&b'\\') {
            return self.intern_text(raw);
        }
        let decoded = decode_quoted(raw);
        if let Some(sym) = self.names.get(&decoded) {
            return Text::Borrowed(sym);
        }
        if let Some((id, _)) = self.text_values.iter().find(|(_, text)| text.0.as_ref() == decoded) {
            return Text::Owned(id);
        }
        Text::Owned(self.text_values.push(TextString(decoded.into_boxed_str())))
    }

    /// Gets text with a borrow tied to the book that owns any decoded value.
    pub fn text(&self, text: Text) -> &str {
        match text {
            Text::Borrowed(sym) => self.names.name(sym),
            Text::Owned(id) => &self.text_values[id].0,
        }
    }

    /// A place by full path or unique suffix (`checking`), by the address it is written as (`jordan/401k`), or an
    /// entity's place. A place wins over an entity of the same name.
    pub fn place(&self, text: &str) -> Result<Id<Place>, Miss<Place>> {
        let miss = match self.lookup.places.resolve(&self.names, text, |_| true) {
            Ok(place) => return Ok(place),
            Err(miss) => miss,
        };
        // The names found nothing, or several and one is written as an address: the index may tell which is meant.
        let by_address = match &miss {
            Miss::Unknown { .. } => true,
            Miss::Ambiguous(places) => places.iter().any(|&place| self.is_spelled(place)),
        };
        let address = if by_address { self.address_place(text) } else { Found::Nothing };
        match address {
            Found::One(place) => return Ok(place),
            Found::Several(places) => return Err(Miss::Ambiguous(places.into())),
            // Every account the names found is never open: there is none to mean, as for a line on any day.
            Found::Nothing if by_address && matches!(miss, Miss::Ambiguous(_)) => {
                return Err(Miss::Unknown { suggestion: None });
            }
            Found::Nothing => {}
        }
        match (&miss, self.entity(text)) {
            (Miss::Unknown { .. }, Ok(entity)) => self.entities[entity].place.ok_or(miss),
            _ => Err(miss),
        }
    }

    pub fn entity(&self, text: &str) -> Result<Id<Entity>, Miss<Entity>> {
        self.lookup.entities.names.resolve(&self.names, text, |_| true)
    }

    pub fn commodity(&self, symbol: &str) -> Option<Id<Commodity>> {
        self.names.get(symbol).and_then(|sym| self.lookup.commodities.get(&sym).copied())
    }

    /// The outside endpoint for this commodity when its kind chain declares
    /// what the issuer pays. `None` for commodities with no such rule.
    pub fn issuer_place(&self, unit: Id<Commodity>) -> Option<Id<Place>> {
        self.issuer_places.get(&unit).copied()
    }

    /// A kind by name (`401k`), qualified by its system (`us/401k/401k`), or by
    /// a system named after it (`us/401k`).
    pub fn kind(&self, text: &str) -> Result<Id<Kind>, Miss<Kind>> {
        crate::kinds::find(&self.lookup.kinds, &self.names, &self.systems, text, |_| true)
    }

    /// A purpose by name (`groceries`).
    pub fn purpose(&self, text: &str) -> Result<Id<Purpose>, Miss<Purpose>> {
        self.lookup.purposes.names.resolve(&self.names, text, |_| true)
    }

    pub fn asset(&self, name: &str) -> Option<Id<Asset>> {
        self.names.get(name).and_then(|sym| self.lookup.assets.get(&sym).copied())
    }

    pub fn contract(&self, name: &str) -> Option<Id<Contract>> {
        self.names.get(name).and_then(|sym| self.lookup.contracts.get(&sym).copied())
    }

    pub fn law(&self, name: &str) -> Result<Id<Law>, Miss<Law>> {
        self.lookup.laws.resolve(&self.names, name, |_| true)
    }

    /// The day the book begins: that of its earliest fact, which is a flow (an opening's too), a written occurrence, an assertion,
    /// a split or a claim change. None for a book that has said none yet. What its contracts promise is owed from then, and a loan
    /// made before it is opened then.
    pub fn first_fact(&self) -> Option<Day> {
        let first_flow = self.flows.as_slice().first().map(|flow| flow.day);
        let first_occurrence = self.txns.values().filter(|txn| txn.occurrence.is_some()).map(|txn| txn.day).min();
        let first_assert = self.asserts.first().map(|assert| assert.day);
        let first_split = self.splits.first().map(|split| split.day);
        let first_claim_change = self.claim_changes.first().map(|change| change.day);
        [first_flow, first_occurrence, first_assert, first_split, first_claim_change].into_iter().flatten().min()
    }

    /// Whether `kind` is `ancestor` or inherits from it.
    pub fn is_a(&self, kind: Id<Kind>, ancestor: Id<Kind>) -> bool {
        self.kinds.covers(ancestor, kind)
    }

    /// The kinds of entity that may own things of `kind`, as the nearest kind above it that says (`owner taxpayer`) says;
    /// none says any entity may.
    pub fn owners_of(&self, kind: Id<Kind>) -> &[Id<Kind>] {
        let says = self.kinds.lineage(kind).map(|above| &*self.kinds[above].owners).find(|owners| !owners.is_empty());
        says.unwrap_or_default()
    }

    /// Whether `entity` may own things of `kind`: `me` always may, being whom everything belongs to that says nothing.
    pub fn may_own(&self, kind: Id<Kind>, entity: Id<Entity>) -> bool {
        let owners = self.owners_of(kind);
        entity == self.roots.me
            || owners.is_empty()
            || owners.iter().any(|&of| self.is_a(self.entities[entity].kind, of))
    }

    /// `amount` in `unit` at the latest prices on or before `day`, rounded to
    /// `unit`'s precision. `None` without a price path.
    pub fn convert(&self, amount: Amount, unit: Id<Commodity>, day: Day) -> Option<Amount> {
        self.convert_at_rate(amount, unit, self.rate(amount.unit, unit, day)?)
    }

    /// Whole `to` units per whole `from` unit at the latest prices on or before `day`: a quote between the two, or
    /// else through the base currency.
    pub fn rate(&self, from: Id<Commodity>, to: Id<Commodity>, day: Day) -> Option<Ratio> {
        if from == to {
            return Some(Ratio::ONE);
        }
        self.conversion_path(from, to, day, RatePolicy::Spot).map(|(rate, _)| rate)
    }

    /// Applies an already selected exchange rate using the book's commodity
    /// precision and the same rounding as [`Book::convert`]. Callers that
    /// cache a typed [`RateUse`] can reuse its rate for later amounts without
    /// repeating quote or parameter lookup.
    pub fn convert_at_rate(&self, amount: Amount, unit: Id<Commodity>, rate: Ratio) -> Option<Amount> {
        if amount.unit == unit {
            return Some(amount);
        }
        let (from, to) = (self.commodities[amount.unit].scale, self.commodities[unit].scale);
        Some(Amount::new(crate::prices::rescale(amount.qty, from, to, rate)?, unit))
    }

    /// Converts an amount under an explicit policy or the effective owner's
    /// active residence policy, retaining the exact quote or parameter rows
    /// used. A system without a `rates` setting uses spot quotes.
    ///
    /// For overlapping residences, each residence inherits the nearest
    /// ancestor with a policy. Equal policies agree; different policies are
    /// an error rather than depending on declaration or tree iteration order.
    pub fn convert_for(
        &self,
        amount: Amount,
        unit: Id<Commodity>,
        owner: Id<Entity>,
        day: Day,
        explicit: Option<RatePolicy>,
    ) -> Result<Conversion, ConversionError> {
        if amount.unit == unit {
            return Ok(Conversion::Identity { amount });
        }
        if amount.qty.0 == 0 {
            return Ok(Conversion::Zero { amount: Amount::new(amount.qty, unit) });
        }
        let policy = match explicit {
            Some(policy) => policy,
            None => self.owner_rate_policy(owner, day)?.unwrap_or(RatePolicy::Spot),
        };
        let (rate, path) = self.conversion_path(amount.unit, unit, day, policy).ok_or(ConversionError::Missing {
            from: amount.unit,
            to: unit,
            day,
            policy,
        })?;
        let amount = self.convert_at_rate(amount, unit, rate).ok_or(ConversionError::Overflow)?;
        Ok(Conversion::Rates { amount, path, rate })
    }

    /// The rate policy of the systems an owner lives under on a day: the policy of a system that no other one's sits
    /// beneath, or an error if two of them say different things.
    fn owner_rate_policy(&self, owner: Id<Entity>, day: Day) -> Result<Option<RatePolicy>, ConversionError> {
        let nearest: Vec<_> = self.residing(owner, day).filter_map(|system| self.nearest_rate_policy(system)).collect();
        let sits_beneath = |system, other| other != system && self.systems.covers(system, other);
        let maximal: Vec<_> = nearest
            .iter()
            .copied()
            .filter(|&(system, _)| !nearest.iter().any(|&(other, _)| sits_beneath(system, other)))
            .collect();
        let mut conflict = None::<(Id<System>, Id<System>)>;
        for (index, &(first, policy)) in maximal.iter().enumerate() {
            for &(second, other) in &maximal[index + 1..] {
                if first != second && policy != other {
                    let pair = (first.min(second), first.max(second));
                    conflict = Some(conflict.map_or(pair, |current| current.min(pair)));
                }
            }
        }
        if let Some((first, second)) = conflict {
            return Err(ConversionError::PolicyConflict { first, second });
        }
        Ok(maximal.iter().min_by_key(|(system, _)| *system).map(|&(_, policy)| policy))
    }

    fn nearest_rate_policy(&self, mut system: Id<System>) -> Option<(Id<System>, RatePolicy)> {
        loop {
            let node = &self.systems[system];
            if let Some(policy) = node.rates {
                return Some((system, policy));
            }
            system = self.systems.parent(system)?;
        }
    }

    fn conversion_path(
        &self,
        from: Id<Commodity>,
        to: Id<Commodity>,
        day: Day,
        policy: RatePolicy,
    ) -> Option<(Ratio, RatePath)> {
        if let Some(first) = self.rate_use(from, to, day, policy) {
            return Some((first.rate, RatePath { first, second: None }));
        }
        let first = self.rate_use(from, self.base, day, policy)?;
        let second = self.rate_use(self.base, to, day, policy)?;
        let rate = first.rate.checked_mul(second.rate)?;
        Some((rate, RatePath { first, second: Some(second) }))
    }

    fn rate_use(&self, from: Id<Commodity>, to: Id<Commodity>, day: Day, policy: RatePolicy) -> Option<RateUse> {
        match policy {
            RatePolicy::Spot => self.spot_rate_use(from, to, day),
            RatePolicy::Param(param) => self.param_rate_use(param, from, to, day),
        }
    }

    fn spot_rate_use(&self, from: Id<Commodity>, to: Id<Commodity>, day: Day) -> Option<RateUse> {
        let forward = self.prices.latest(from, to, day);
        let reverse = self.prices.latest(to, from, day).and_then(|quote| Some((quote, quote.rate.recip()?)));
        let (quote, rate, inverted) = match (forward, reverse) {
            (Some(forward), Some((reverse, inverted))) if reverse.day > forward.day => (reverse, inverted, true),
            (Some(forward), _) => (forward, forward.rate, false),
            (None, Some((reverse, inverted))) => (reverse, inverted, true),
            (None, None) => return None,
        };
        (rate.num() > 0).then_some(RateUse {
            from,
            to,
            rate,
            source: RateSource::Spot {
                quoted: quote.unit,
                quote: quote.quote,
                as_of: quote.day,
                inverted,
                implied: quote.implied,
                loc: quote.loc,
            },
        })
    }

    /// A param's rate: its row for `from` and `to` if that is positive, or else the inverse of its row for `to` and
    /// `from`.
    fn param_rate_use(&self, param: Id<Param>, from: Id<Commodity>, to: Id<Commodity>, day: Day) -> Option<RateUse> {
        let table = &self.params[param];
        let symbol = |unit: Id<Commodity>| self.commodities[unit].symbol;
        let rows = [(from, to, false), (to, from, true)];
        rows.into_iter().find_map(|(of, per, inverted)| {
            if !(table.unit.is_none() || table.unit == Some(Dim::Number) || table.unit == Some(Dim::Per(per, of))) {
                return None;
            }
            let (row, value) = table.row_index(day, &[symbol(of), symbol(per)])?;
            let Value::Num(rate) = value.value else { return None };
            let rate = if inverted { rate.recip()? } else { rate };
            let source = RateSource::Param { param, row, since: value.since, inverted, loc: value.loc };
            (rate.num() > 0).then_some(RateUse { from, to, rate, source })
        })
    }

    /// Borrows a flow with the metadata its compact ranges name.
    pub fn flow_ref<'a>(&'a self, flow: &'a Flow) -> FlowRef<'a> {
        let detail = flow.detail.map_or(&Detail::NONE, |id| &self.details[id]);
        self.flow_ref_parts(flow, detail)
    }

    /// Borrows a flow with a call-local detail override. The flow's codes and
    /// selectors still resolve through the book's immutable pools; no runtime
    /// detail allocation is needed for a single computed expression.
    pub fn flow_ref_with_detail<'a>(&'a self, flow: &'a Flow, detail: &'a Detail) -> FlowRef<'a> {
        self.flow_ref_parts(flow, detail)
    }

    /// Borrows a forecast flow, resolving its optional transformed detail in
    /// the runtime pool and reusing the book's code and selector pools.
    pub fn runtime_flow_ref<'a>(&'a self, runtime: &'a RuntimeFlow, details: &'a Arena<RuntimeDetail>) -> FlowRef<'a> {
        let flow = &runtime.flow;
        let detail = runtime
            .detail
            .map(|id| &details[id].0)
            .or_else(|| flow.detail.map(|id| &self.details[id]))
            .unwrap_or(&Detail::NONE);
        self.flow_ref_parts(flow, detail)
    }

    fn flow_ref_parts<'a>(&'a self, flow: &'a Flow, detail: &'a Detail) -> FlowRef<'a> {
        let header_codes = &self.codes[flow.header_codes];
        let local_codes = &self.codes[flow.codes];
        let selectors = &self.selectors[flow.select];
        FlowRef::new(flow, header_codes, local_codes, selectors, detail)
    }

    /// Borrows the flow with its pooled metadata by id.
    pub fn flow(&self, id: Id<Flow>) -> FlowRef<'_> {
        self.flow_ref(&self.flows[id])
    }

    /// Input bindings recorded on one transaction occurrence, aligned to the
    /// active terms' `Terms::inputs` declaration order.
    pub fn txn_inputs(&self, id: Id<Txn>) -> &[Option<Amount>] {
        &self.input_values[self.txns[id].inputs]
    }

    /// What the parcel a transaction made in a claim `place` says of its claim: who owes it, when it was due, and the line to
    /// show for it. A claim a line wrote is the flow of the line that paid into the place; one the monitor made of an
    /// occurrence nothing kept is its contract's party, the occurrence's due day and the contract's own line.
    pub fn claim_of(&self, txn: RuntimeTxn, place: Id<Place>) -> Option<Claim> {
        if let RuntimeTxn::ContractOccurrence { contract, day, source: None, .. } = txn {
            let contract = self.contracts.get(contract)?;
            let from = self.entities[contract.party].place?;
            return Some(Claim {
                payee: Some(contract.party),
                due: Some(day),
                from,
                loc: contract.loc,
                source: None,
                ordinal: 0,
            });
        }
        let flows = self.txns.get(txn.source_txn()?)?.flows;
        // A bill is made by paying out of the owner's place, a claim on a party by paying into it.
        let (id, flow, party) = flows.ids().find_map(|id| {
            let flow = &self.flows[id];
            let (at, party) =
                if self.places[place].class == Class::Debt { (flow.from, flow.to) } else { (flow.to, flow.from) };
            (at == place).then_some((id, flow, party))
        })?;
        let (due, ordinal) = (self.flow_ref(flow).detail().due, (id.index() - flows.start().index()) as u32);
        Some(Claim { payee: flow.payee, due, from: party, loc: flow.loc, source: Some(id), ordinal })
    }

    /// The flow a written transaction made as its `ordinal`th: for a claim, the line that says what it is for.
    pub fn txn_flow(&self, txn: RuntimeTxn, ordinal: u32) -> Option<Id<Flow>> {
        let flows = self.txns.get(txn.source_txn()?)?.flows;
        (ordinal < flows.len()).then(|| Id::new(flows.start().index() as u32 + ordinal))
    }

    /// A law in the words of the book: the `also` of a kind, or a law by its name and where it is written.
    pub fn law_words(&self, law: Id<Law>) -> String {
        let law = &self.laws[law];
        let of = match law.owner {
            Owner::Kind(kind) => format!("kind `{}`", self.name(self.kinds[kind].name)),
            Owner::Place(place) => format!("account `{}`", self.name(self.places[place].path)),
            Owner::Entity(entity) => format!("entity `{}`", self.name(self.entities[entity].path)),
            Owner::Purpose(purpose) => format!("purpose `#{}`", self.name(self.purposes[purpose].name)),
            Owner::Asset(asset) => format!("asset `{}`", self.name(self.assets[asset].name)),
            Owner::Contract(contract) => format!("contract `{}`", self.name(self.contracts[contract].name)),
            Owner::System(_) | Owner::Book => "the project".to_owned(),
        };
        match self.name(law.name) {
            "also" => format!("the `also` of {of}"),
            name => format!("law `{name}` of {of}"),
        }
    }

    /// `1,234.56 USD`
    pub fn show(&self, amount: Amount) -> impl std::fmt::Display + '_ {
        let unit = &self.commodities[amount.unit];
        Shown { qty: amount.qty.brief(unit.scale), unit: self.name(unit.symbol) }
    }
}

fn decode_quoted(raw: &str) -> String {
    let mut decoded = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            decoded.push(ch);
            continue;
        }
        match chars.next().expect("the lexer rejects a trailing backslash") {
            'n' => decoded.push('\n'),
            't' => decoded.push('\t'),
            '"' => decoded.push('"'),
            '\\' => decoded.push('\\'),
            _ => unreachable!("the lexer validates string escapes"),
        }
    }
    decoded
}

#[cfg(test)]
mod text_tests {
    use super::decode_quoted;

    #[test]
    fn decodes_only_the_escapes_accepted_by_the_lexer() {
        assert_eq!(decode_quoted("line\\ncolumn\\tquote\\\"slash\\\\"), "line\ncolumn\tquote\"slash\\");
    }
}

struct Shown<'a> {
    qty: axiom_core::num::Shown,
    unit: &'a str,
}

impl std::fmt::Display for Shown<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.qty, self.unit)
    }
}
