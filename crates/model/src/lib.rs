//! Reading a book: declarations become typed facts, dated lines become evidence, and evidence becomes flows in
//! columns.
//!
//! Each phase is a function of the [`Facts`] and the types the phases before it made, and returns a type of its own;
//! nothing later reaches back to write an earlier one, and every phase says what is wrong into the one list of
//! diagnostics it is handed. The written lines are one table ([`Lines`]) that the phases which make rows add to:
//!
//! 1. **declare**, the contracts and `standing`: every declaration, in any file, to [`Facts`]: kinds (their purposes,
//!    basis and slots resolved and inherited down the tree once), purposes, commodities, places and contracts, each by
//!    a dense id. After `standing` the facts are frozen;
//! 2. **journal**: every dated line, read against the facts, to a [`journal::Journal`] of typed lists (flows,
//!    statements, prices, occurrences, claims, events), each line given its [`Line`];
//! 3. **lower**: the journal to a [`lower::Lowered`] of rows, in day order, whatever file a line is in: legs carved,
//!    trades through the market, contract occurrences matched to their due days (a loan's payments worked out from its
//!    terms: each contract's [`Unfold`]), pending checks settled, the lots walked;
//! 4. **stretch**: what the statements say, as one system of equations over the stretches between them: amounts
//!    written `?` are solved where a stretch leaves one unknown, accepted gaps take what is left, and a stretch that
//!    still disagrees is a mismatch, said once, on the stretch it is on. Each statement is given its [`Verdict`];
//! 5. **claims**, then **dues**: payments settle what parties owe, and, once the frontier is known, what is still
//!    promised when the books end is planned for the forecast and, if past due, said, and each occurrence is given its
//!    [`State`]: kept (and what it moved), pending, waived, owed or planned. What was paid for an asset
//!    (`#improvement of house`) is then a lot of it;
//! 6. **ties**: restricted money after it arrives, which spending drew whose and what is left of it;
//! 7. **verify**: the finished [`Book`], held to the rules it declares for itself.
//!
//! The facts are read by `&` and written by no one after `standing`, so any number of workers may read them at once.
//! What a phase writes it owns: its output is made in place and handed on by move, and a phase that adds to a shared
//! table (the lines, the diagnostics) is given `&mut` to that table and nothing else. Work that is one file's, one
//! commodity's or one position's is written as a function of the facts and that key's own inputs that returns that key's
//! own output, joined in key order afterwards: the files are parsed, searched for the contracts they declare, their
//! declarations read and their dated lines read (each into fragments of its own, numbered afresh and renumbered as they
//! join, see `journal`), the flows are lowered in stretches into rows of their own (numbered afresh and moved to where
//! they land as they join, see `lower`), the lots are walked per commodity, restricted money per commodity, the equations
//! of the statements are built per position, the rows each kept line made are indexed in chunks, and the rows are put in
//! day order by a counting sort each worker writes its share of. Reading a contract, claims and planning mint lines in
//! order, and claims settle across parties that share a holding place, so they are one ordered pass each, over what was
//! found side by side (the headings of the contracts, the rows that can settle a claim). The book is the same, to the
//! byte, on one thread or sixty-four.
//!
//! What a line leaves unsaid is inferred by narrowing (DESIGN §2.4, `axiom_core::narrow`), never by a default nobody
//! wrote; where narrowing does not leave one answer, the book says so and names the candidates.

mod also;
mod annuity;
mod changes;
mod claims;
mod contracts;
mod declare;
mod deposit;
mod dues;
mod journal;
mod lines;
mod loans;
mod lots;
mod lower;
mod mistakes;
mod people;
mod reader;
mod sales_tax;
mod stretch;
mod ties;
pub mod verify;
mod words;
mod worth;

use std::collections::HashMap;
use std::ops::Deref;

use axiom_core::{Arena, Day, Id, Qty, Ratio, Span as Length, Tree, par};
use axiom_engine::{Flows, Modality, Order, Place, Purpose, Unit};
use axiom_syntax::{Diagnostic, Document, Span, Vocabulary, vocabulary};

pub use also::{Also, Sum};
pub use changes::Changes;
pub use claims::Claim;
pub use contracts::{Add, Area, Buy, Contract, Input, Occurrence, Share, State, Term, TermId};
pub use declare::{ONE_OF, is_entity, line_at};
pub use deposit::Deposit;
pub use dues::{Roll, Unfold, Unfolds};
pub use lines::{Line, Lines};
pub use loans::{Loan, Payment, Payments};
pub use lots::{Carry, Gain, Realized, Rule, Shift, Taking, Unsold, long_term};
pub use reader::month_of;
pub use sales_tax::{Included, tax_in};
pub use ties::Draw;
pub use worth::{Taken, Thing, Valued, Worth};
pub use words::{Cadence, Claimed, Item, KindLine, Particle, PlaceLine, Plain, Truth, Weekday, Whose};
use words::{Calendar, Clause, CommodityLine, Elsewhere, Filing, PurposeLine, Retired, Unread, UnreadClause};

/// The systems the language ships, written in it: `std` is read by every book, the others by `use NAME`.
pub const SYSTEMS: &[(&str, &str)] = &[
    ("std", include_str!("../systems/std.ax")),
    ("us", include_str!("../systems/us.ax")),
    ("us/yearly-rates", include_str!("../systems/us/yearly-rates.ax")),
    ("us/401k", include_str!("../systems/us/401k.ax")),
    ("us/529", include_str!("../systems/us/529.ax")),
    ("us/rental", include_str!("../systems/us/rental.ax")),
    ("us/business", include_str!("../systems/us/business.ax")),
    ("us/savers", include_str!("../systems/us/savers.ax")),
    ("us/securities", include_str!("../systems/us/securities.ax")),
    ("us/states", include_str!("../systems/us/states.ax")),
    ("us/ak", include_str!("../systems/us/ak.ax")),
    ("us/al", include_str!("../systems/us/al.ax")),
    ("us/ar", include_str!("../systems/us/ar.ax")),
    ("us/az", include_str!("../systems/us/az.ax")),
    ("us/ca", include_str!("../systems/us/ca.ax")),
    ("us/ca/san-francisco", include_str!("../systems/us/ca/san-francisco.ax")),
    ("us/co", include_str!("../systems/us/co.ax")),
    ("us/ct", include_str!("../systems/us/ct.ax")),
    ("us/dc", include_str!("../systems/us/dc.ax")),
    ("us/de", include_str!("../systems/us/de.ax")),
    ("us/fl", include_str!("../systems/us/fl.ax")),
    ("us/ga", include_str!("../systems/us/ga.ax")),
    ("us/hi", include_str!("../systems/us/hi.ax")),
    ("us/ia", include_str!("../systems/us/ia.ax")),
    ("us/il", include_str!("../systems/us/il.ax")),
    ("us/in", include_str!("../systems/us/in.ax")),
    ("us/ks", include_str!("../systems/us/ks.ax")),
    ("us/mi", include_str!("../systems/us/mi.ax")),
    ("us/mn", include_str!("../systems/us/mn.ax")),
    ("us/mo", include_str!("../systems/us/mo.ax")),
    ("us/nd", include_str!("../systems/us/nd.ax")),
    ("us/ne", include_str!("../systems/us/ne.ax")),
    ("us/hsa", include_str!("../systems/us/hsa.ax")),
    ("us/id", include_str!("../systems/us/id.ax")),
    ("us/ira", include_str!("../systems/us/ira.ax")),
    ("us/ky", include_str!("../systems/us/ky.ax")),
    ("us/la", include_str!("../systems/us/la.ax")),
    ("us/ma", include_str!("../systems/us/ma.ax")),
    ("us/md", include_str!("../systems/us/md.ax")),
    ("us/me", include_str!("../systems/us/me.ax")),
    ("us/ms", include_str!("../systems/us/ms.ax")),
    ("us/mt", include_str!("../systems/us/mt.ax")),
    ("us/nc", include_str!("../systems/us/nc.ax")),
    ("us/nh", include_str!("../systems/us/nh.ax")),
    ("us/nj", include_str!("../systems/us/nj.ax")),
    ("us/nm", include_str!("../systems/us/nm.ax")),
    ("us/nv", include_str!("../systems/us/nv.ax")),
    ("us/ny", include_str!("../systems/us/ny.ax")),
    ("us/ny/nyc", include_str!("../systems/us/ny/nyc.ax")),
    ("us/oh", include_str!("../systems/us/oh.ax")),
    ("us/ok", include_str!("../systems/us/ok.ax")),
    ("us/or", include_str!("../systems/us/or.ax")),
    ("us/pa", include_str!("../systems/us/pa.ax")),
    ("us/ri", include_str!("../systems/us/ri.ax")),
    ("us/sc", include_str!("../systems/us/sc.ax")),
    ("us/sd", include_str!("../systems/us/sd.ax")),
    ("us/tn", include_str!("../systems/us/tn.ax")),
    ("us/tx", include_str!("../systems/us/tx.ax")),
    ("us/ut", include_str!("../systems/us/ut.ax")),
    ("us/va", include_str!("../systems/us/va.ax")),
    ("us/vt", include_str!("../systems/us/vt.ax")),
    ("us/wa", include_str!("../systems/us/wa.ax")),
    ("us/wi", include_str!("../systems/us/wi.ax")),
    ("us/wv", include_str!("../systems/us/wv.ax")),
    ("us/wy", include_str!("../systems/us/wy.ax")),
];

/// Bytes of source a worker should have at least when a book is read: reading costs about 8ms a megabyte (parsing two of
/// them, the journal most of the rest), and starting and joining a worker about 50µs, so a worker repays itself from
/// about 64KB, which keeps the books of a few small files on one thread.
const READ_GRAIN: usize = 64 * 1024;

/// The places every book has, at fixed numbers: the party nobody named, the market every trade passes through, where
/// openings come from, and the owner's own pocket (what arrives for the owner before it settles into an account: a
/// paycheck's gross, before withholding).
pub const UNKNOWN: Place = Place(0);
pub const MARKET: Place = Place(1);
pub const OPENING: Place = Place(2);
pub const ME: Place = Place(3);

/// A file of a book: where it is (its folder can date its lines) and what it says.
#[derive(Clone, Copy, Debug)]
pub struct Source<'s> {
    pub path: &'s str,
    pub text: &'s str,
}

/// Where a place sits: in the owner's hands, owed by the owner, or outside the owner's books.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Asset,
    Debt,
    Outside,
}

impl Class {
    /// Balances are what arrived less what left; a debt's is negative, and people read it positive.
    pub const fn sign(self) -> i64 {
        match self {
            Class::Debt => -1,
            _ => 1,
        }
    }
}

/// Where in the sources something was said: a file and a span of it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default, Debug)]
pub struct At {
    pub file: u32,
    pub span: Span,
}

#[derive(Clone, Debug)]
pub struct PlaceInfo {
    pub name: String,
    pub class: Class,
    pub kind: Option<Id<KindInfo>>,
    /// The entity an account is held at (`entity chase : bank` above it).
    pub at: Option<Place>,
    /// `via savings`: an envelope's money sits in another place, tied to it.
    pub via: Option<Place>,
    /// `entity utility #utilities`: what flows with this party are for.
    pub purpose: Option<Purpose>,
    /// How it chooses among lots to sell or move: its own `select`, else its kind's.
    pub select: Option<Select>,
    /// The values written under it for its kind's slots, each of the slot's type: `born 1988-04-12`, `filing single`.
    pub props: Vec<Prop>,
    /// What it says of itself beside its kind's slots.
    pub said: Said,
    pub declared: At,
}

/// What a place says of itself beside its kind's slots, resolved once every place is declared: whose it is, the
/// household it is a member of, how long it takes to turn into money, and where it lives.
#[derive(Clone, Debug, Default)]
pub struct Said {
    /// `owner family`, and the line that says it.
    pub owner: Option<(Place, At)>,
    /// `member family`.
    pub member: Option<Place>,
    /// `claimed-by family`: a dependent, claimed on the return of a household or a person.
    pub claimed_by: Option<Place>,
    /// `liquidity 5d`.
    pub liquidity: Option<Length>,
    /// `holds EUR, USD`: the commodities an account may hold, and the line; none says it may hold any.
    pub holds: Option<(Vec<Unit>, At)>,
    /// `sales-tax 8.625%`: the share of a price paid to it that is tax, as a rate on the price without the tax.
    pub sales_tax: Option<Ratio>,
    /// `lives us/ca until 2025-06-30`, in the order written.
    pub residences: Vec<Residence>,
}

/// The kinds the Rust code itself tests places and commodities against. The first six are the language's root kinds;
/// the others `std.ax` declares. A name written in a book (a law's `is grocer`) is looked up with [`Book::kind`]; these
/// are resolved once, when the kinds are, and a place's membership is a bit ([`Traits`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Known {
    Asset,
    Debt,
    Thing,
    Commodity,
    Measure,
    Entity,
    Currency,
    Taxpayer,
    Deposit,
    Card,
    Brokerage,
    Loan,
}

impl Known {
    pub const ALL: [Known; 12] = [Known::Asset, Known::Debt, Known::Thing, Known::Commodity, Known::Measure, Known::Entity, Known::Currency, Known::Taxpayer, Known::Deposit, Known::Card, Known::Brokerage, Known::Loan];
    /// The kinds the language itself declares, under which `std.ax` and every book put the rest.
    pub const ROOTS: [Known; 6] = [Known::Asset, Known::Debt, Known::Thing, Known::Commodity, Known::Measure, Known::Entity];

    /// The kind's name, as it is declared.
    pub const fn name(self) -> &'static str {
        match self {
            Known::Asset => "asset",
            Known::Debt => "debt",
            Known::Thing => "thing",
            Known::Commodity => "commodity",
            Known::Measure => "measure",
            Known::Entity => "entity",
            Known::Currency => "currency",
            Known::Taxpayer => "taxpayer",
            Known::Deposit => "deposit",
            Known::Card => "card",
            Known::Brokerage => "brokerage",
            Known::Loan => "loan",
        }
    }
}

vocabulary! {
    /// The slots the Rust code itself reads, by the name a book declares them with. They are resolved to their [`Word`]s
    /// once, when the facts are made ([`Facts::known_slot`]), and never looked up by name after.
    pub enum KnownSlot {
        /// The day an asset's purchase went into service.
        InService = "in-service",
        /// The purpose a grant allows its money to be spent on.
        GrantPurpose = "grant-purpose",
        /// The day a person was born, which `age` is counted from.
        Born = "born",
        /// The status a taxpayer's return is made under.
        Filing = "filing",
        /// The system an employer or a business carries on its work in: where the pay and the profit are sourced.
        WorksIn = "works-in",
        /// The system a piece of property is in: where its rent and the gain on its sale are sourced.
        LocatedIn = "located-in",
    }
}

/// Which [`Known`] kinds a place's kind is, or is under: one bit each, so that `is(place, Known::Deposit)` is a test.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct Traits(u16);

impl Traits {
    pub const fn contains(self, kind: Known) -> bool {
        self.0 >> kind as u16 & 1 == 1
    }

    const fn with(self, kind: Known) -> Traits {
        Traits(self.0 | 1 << kind as u16)
    }
}

/// A name a slot or one of its options goes by, as a number: `born`, `single`. The book keeps each once.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Word(pub u32);

/// What a slot holds: the value written, read by the slot's type.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Value {
    Day(Day),
    Number(Ratio),
    Bool(bool),
    /// `4.5%`, as the ratio it is: 9/200.
    Percent(Ratio),
    /// `1_000 USD`.
    Amount(Qty, Unit),
    Purpose(Purpose),
    /// One of a slot's options.
    Choice(Word),
    /// A place of the kind the slot names.
    Entity(Place),
    /// A system: `works-in us/ny`.
    System(Id<SystemInfo>),
    /// An amount of the commodity the slot is a measure of: `1_200 SQFT`.
    Measure(Qty, Unit),
}

/// A value given to a slot, and where its line is written.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Prop {
    pub slot: Word,
    pub value: Value,
    pub at: At,
}

vocabulary! {
    /// What money put into an account cost, for what taking it out realizes: `basis zero` (a 401(k): all of it), or
    /// `basis cost` (a 529: what was put in).
    pub enum Basis {
        Zero = "zero",
        Cost = "cost",
    }
}

vocabulary! {
    /// Which lots a withdrawal or a sale relieves, by the word a `select` line names it with.
    pub enum Select {
        Fifo = "fifo",
        Lifo = "lifo",
        Hifo = "hifo",
        ProRata = "prorata",
    }
}

impl Select {
    /// The order lots are relieved in. A withdrawal's share of every lot (`prorata`) is not an order among them.
    pub const fn order(self) -> Option<Order> {
        match self {
            Select::Fifo => Some(Order::Fifo),
            Select::Lifo => Some(Order::Lifo),
            Select::Hifo => Some(Order::Hifo),
            Select::ProRata => None,
        }
    }
}

/// A kind, with what it says resolved, and what it does not say inherited from the kinds above it: the tree is
/// walked once, in pre-order, so every kind's facts are its own or its nearest ancestor's.
#[derive(Clone, Debug, Default)]
pub struct KindInfo {
    pub name: String,
    /// `purpose groceries`: what flows to its things are for.
    pub purpose: Option<Purpose>,
    /// `pays wages`: what flows from its things are for.
    pub pays: Option<Purpose>,
    /// `restricted`: money from its things stays theirs until spent as they allow.
    pub restricted: bool,
    /// What money put into its things cost: its own, its nearest ancestor's, else `zero` if it is `deferred`.
    pub basis: Option<Basis>,
    pub select: Option<Select>,
    /// `deferred`: gains are not realized inside its things, only when money leaves them.
    pub deferred: bool,
    /// `liquidity 5d`: how long its things take to turn into money.
    pub liquidity: Option<Length>,
    /// `sales-tax 8.625%`: the rate its things' prices include, its own or its nearest ancestor's.
    pub sales_tax: Option<Ratio>,
    /// `owner taxpayer`: the kinds of entity that may own its things; none says any may.
    pub owners: Vec<Id<KindInfo>>,
    /// `takes pre-tax-deferral from wages`: what arrives at its things from outside becomes, nearest kind first.
    pub takes: Vec<Take>,
    /// `has born date optional`: the properties its things may have, its own and inherited.
    pub slots: Vec<Slot>,
    /// `children 0`: a value for a slot, for every thing of this kind that does not say its own. Its own come first,
    /// then those it inherits.
    pub defaults: Vec<Prop>,
    pub declared: At,
}

/// `takes pre-tax-deferral from wages`: what arrives from outside for `from`, or a purpose under it, is for `to` instead.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Take {
    pub from: Purpose,
    pub to: Purpose,
}

/// `has coverage one of self-only | family`: a property a kind's things have, and its type.
#[derive(Clone, Debug)]
pub struct Slot {
    pub name: Word,
    pub ty: SlotType,
    pub optional: bool,
    pub at: At,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum SlotType {
    Date,
    Number,
    Bool,
    Percent,
    Amount,
    Purpose,
    OneOf(Vec<Word>),
    /// An entity of a kind: `has beneficiary person`.
    Entity(Id<KindInfo>),
    /// A system, by the name it is `use`d with: `has works-in system`.
    System,
    /// An amount of a commodity: `has area SQFT`.
    Measure(Unit),
}

#[derive(Clone, Debug)]
pub struct UnitInfo {
    pub name: String,
    pub scale: u8,
    /// `commodity VTI : fund`.
    pub kind: Option<Id<KindInfo>>,
    /// How lots of it are chosen, when its kind says (`kind currency` has `select fifo`).
    pub select: Option<Select>,
    /// How long it takes to turn into money: its own `liquidity`, else its kind's.
    pub liquidity: Option<Length>,
}

#[derive(Clone, Debug)]
pub struct PurposeInfo {
    pub name: String,
    pub declared: At,
}

/// A system a `use` or a `lives` may name: one Axiom ships, or one the project writes. Its name is how text says it;
/// everything after the book is read says it by its [`Id`].
#[derive(Clone, Debug)]
pub struct SystemInfo {
    pub name: String,
}

/// `lives us/ca from 2025-01-01 until 2025-06-30`: a system an entity lives under, and the days it does, both ends
/// included; a side left out is open. The system is used by the book as if a `use` line named it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Residence {
    pub system: Id<SystemInfo>,
    pub from: Option<Day>,
    pub until: Option<Day>,
    pub at: At,
}

/// What a place's [`Said`] and its kind settle together: whose it is, how long it takes to turn into money, and what
/// tax the prices paid to it include.
struct Standing {
    owner: Place,
    liquidity: Option<Length>,
    sales_tax: Option<Ratio>,
}

/// `code check-* on deposit`: a shape a `^code` may take, and what it is given on.
#[derive(Clone, Debug)]
pub struct CodeRule {
    /// The words before `on`, `*` standing for any run of characters.
    pub pattern: String,
    pub on: Option<On>,
    pub at: At,
}

/// What a code of a declared shape is given on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum On {
    /// `on tax-vault`: a line touching that place.
    Place(Place),
    /// `on deposit`: a line touching a place of that kind, or held at an entity of it.
    Kind(Id<KindInfo>),
    /// `on claim`, or `on debt-claim`: a claim, whichever way it is owed.
    Claim,
}

/// `checking = 9_399.60 USD`: what a statement says a place held at the end of a day.
#[derive(Clone, Copy, Debug)]
pub struct Assert {
    pub day: Day,
    pub place: Place,
    pub unit: Unit,
    /// As the statement reads it: what a card owes is positive.
    pub amount: Qty,
    pub gap: Gap,
    pub at: At,
}

/// What a statement says of a difference from the books.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gap {
    /// Nothing: a difference is a mistake.
    None,
    /// `!`: accepted, from or to `?`.
    Accepted,
    /// `via market`: the market's doing, growth or loss.
    Market,
}

/// What the books made of a statement: whether they held what it says.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// The books held what the statement says.
    Agreed,
    /// The books differed from the statement by `by` (the books less the statement, as the statement reads it), and the
    /// statement accepts it (`!` or `via market`): the difference is booked from or to `?` or the market.
    Accepted { by: Qty },
    /// The books differ from the statement by `by`, which nothing accepts: a mismatch, said on the statement's line.
    Disagreed { by: Qty },
    /// A `?` on the statement's stretch that no statement settles, so there is nothing to compare: said at the `?`.
    Unsolved,
}

impl Verdict {
    /// Whether the books agreed with the statement, with a difference it accepts or without one.
    pub const fn agrees(self) -> bool {
        matches!(self, Verdict::Agreed | Verdict::Accepted { .. })
    }
}

/// `VTI = 220 USD`: one unit of `unit` is worth `per` of `quote` on `day`.
#[derive(Clone, Copy, Debug)]
pub struct Price {
    pub day: Day,
    pub unit: Unit,
    pub quote: Unit,
    pub per: Ratio,
    /// Whether a line says it (`VTI = 220 USD`), or a trade at that price implies it. On a day with both, what is
    /// written is the price of the day.
    pub written: bool,
}

/// A lot arriving: units of a commodity at a place, with what they cost in the base currency.
#[derive(Clone, Copy, Debug)]
pub struct Acquisition {
    pub day: Day,
    pub place: Place,
    pub unit: Unit,
    pub units: Qty,
    pub basis: Qty,
    pub at: At,
}

/// A place as a line takes from it: `fidelity`, or `fidelity[2024-09-05, 2024-10-05]`, the lots of it bought on those days.
#[derive(Clone, Debug)]
pub struct Holding {
    pub place: Place,
    /// The place's name, where it is written.
    pub at: At,
    /// The lots named, in the order written; none leaves the choice to the place's policy.
    pub lots: Option<Vec<Named>>,
}

/// A day named in square brackets after a place, and where it is written.
#[derive(Clone, Copy, Debug)]
pub struct Named {
    pub day: Day,
    pub at: At,
}

/// Units of a commodity leaving a place, for proceeds in the base currency: a sale, or what a fee or a payment in kind
/// is worth that day.
#[derive(Clone, Debug)]
pub struct Disposal {
    pub day: Day,
    /// The sale's line.
    pub line: Id<Line>,
    pub from: Holding,
    pub unit: Unit,
    pub units: Qty,
    pub proceeds: Qty,
    pub at: At,
}

/// Units of a commodity moving between two of the owner's places, each lot with the basis and the day it has: nothing
/// is realized.
#[derive(Clone, Debug)]
pub struct Transfer {
    pub day: Day,
    pub line: Id<Line>,
    pub from: Holding,
    pub to: Place,
    pub unit: Unit,
    /// None: every unit the place holds (`fidelity all VXUS`), which is then the flow's amount.
    pub units: Option<Qty>,
    /// The row the flow made: where `all` is written in.
    pub row: usize,
    pub at: At,
}

/// `FAST split 2 for 1`: from `day`, every unit of a commodity held anywhere is `ratio` units, and a lot keeps its
/// cost and its day.
#[derive(Clone, Copy, Debug)]
pub struct Split {
    pub day: Day,
    pub unit: Unit,
    pub ratio: Ratio,
    /// The line, which the rows that give each place its new units share.
    pub line: Id<Line>,
    pub at: At,
}

/// `budget groceries 350 USD monthly`: a limit on what a purpose may take in each month or year.
#[derive(Clone, Copy, Debug)]
pub struct Budget {
    pub purpose: Purpose,
    pub limit: Qty,
    pub unit: Unit,
    pub period: Period,
    pub at: At,
}

vocabulary! {
    /// How often a budget renews, as a budget writes it: `monthly` or `yearly`.
    pub enum Period {
        Month = "monthly",
        Year = "yearly",
    }
}

impl Period {
    pub fn window(self, day: Day) -> (Day, Day) {
        match self {
            Period::Month => (day.month_start(), day.month_end()),
            Period::Year => (day.year_start(), day.year_end()),
        }
    }
}

/// `2025-01-22 car used 34 MI #business-mile for brightwave`: how much of a measure an asset was used for, on a day.
/// It moves no money; it is a fact the laws count (valued at the measure's dated rate, `MI = 0.70 USD`).
#[derive(Clone, Copy, Debug)]
pub struct Measure {
    pub day: Day,
    pub asset: Place,
    pub units: Qty,
    pub unit: Unit,
    /// What the use was for; none if the line does not say.
    pub purpose: Purpose,
    /// `for brightwave`: the party the use was done for.
    pub party: Option<Place>,
    pub at: At,
}

/// Everything the declarations of a book settle: the sources, the base currency, commodities, places, kinds, purposes and
/// contracts as declared, budgets, code shapes and names. `declare`, the contracts and `standing` build it; after them it
/// is frozen, and every later phase reads it and none writes it.
pub struct Facts {
    pub sources: Vec<(String, String)>,
    pub base: Unit,
    pub units: Vec<UnitInfo>,
    pub places: Vec<PlaceInfo>,
    pub kinds: Tree<KindInfo>,
    /// Purposes in pre-order: a purpose's number is its position, so a subtree is a range. Number 0 is "none".
    pub purposes: Tree<PurposeInfo>,
    pub budgets: Vec<Budget>,
    /// Contracts as declared. What the dated lines say of them (how far they reach, which due days were kept) is
    /// [`Unfold`].
    pub contracts: Arena<Contract>,
    /// `code check-*` with `on deposit`: the shapes a `^code` may take, and what it is given on.
    pub code_rules: Vec<CodeRule>,
    /// Every name a slot or one of a slot's options goes by, once: a [`Word`] is a position here.
    pub words: Vec<String>,
    /// By place.
    standing: Vec<Standing>,
    /// By place: which [`Known`] kinds its kind is under. Settled as each place is added, since contracts read them
    /// while they declare, before `standing`.
    traits: Vec<Traits>,
    /// By [`Known`]: the kind of that name; none if no file declares it.
    known: [Option<Id<KindInfo>>; Known::ALL.len()],
    /// By [`KnownSlot`]: the word of that name; none if no file says it.
    known_slots: [Option<Word>; <KnownSlot as Vocabulary>::ALL.len()],
    word_ids: HashMap<String, Word>,
    /// The entity that files: the one with a `lives`, `me` first.
    resident: Option<Place>,
    /// Every system a `use` or a `lives` may name: those Axiom ships, in the order of [`SYSTEMS`], then those the project
    /// writes.
    systems: Arena<SystemInfo>,
    system_ids: HashMap<String, Id<SystemInfo>>,
    names: HashMap<String, Name>,
    contract_ids: HashMap<String, Id<Contract>>,
    purpose_ids: HashMap<String, Purpose>,
    kind_ids: HashMap<String, Id<KindInfo>>,
    /// The place standing for each commodity's issuer, by unit: the other end of what it pays.
    issuers: Vec<Place>,
}

/// A book read: its [`Facts`], and what its dated lines made of them, each result made by one phase from the facts and
/// the results before it. A book dereferences to its facts.
pub struct Book {
    pub facts: Facts,
    pub flows: Flows<Qty>,
    pub lines: Lines,
    /// Every `^code` a line carries, once: a line's `code` is a position here.
    pub codes: Vec<String>,
    pub asserts: Vec<Assert>,
    /// What the books made of each statement, by statement: `verdicts[i]` is the verdict on `asserts[i]`.
    pub verdicts: Vec<Verdict>,
    /// Sorted by commodity, quote and day, so a price on a day is a binary search.
    pub prices: Vec<Price>,
    pub acquisitions: Vec<Acquisition>,
    pub disposals: Vec<Disposal>,
    pub transfers: Vec<Transfer>,
    pub splits: Vec<Split>,
    /// What every sale and withdrawal realized, slice by lot.
    pub gains: Vec<Gain>,
    /// What every move and split did to the lots a place holds, lot by lot.
    pub shifts: Vec<Shift>,
    /// Every use of an asset, by day: money does not move, so they are in no column of flows.
    pub measures: Vec<Measure>,
    /// The sales tax the flows that hold one include, by row (see [`Book::sales_tax`]).
    sales_taxes: Vec<Included>,
    /// What places say they have from a day on (`2026-03-01 me now blind true`).
    pub changes: Changes,
    /// What the dated lines make of each contract.
    pub unfolds: Unfolds,
    /// Every occurrence of every contract through the forecast's horizon: when it was due, and what kept it.
    pub occurrences: Vec<Occurrence>,
    /// What the owner and parties owe each other, and what has paid it.
    pub claims: Vec<Claim>,
    /// The first day anything is dated: where the books begin. What was due before it is behind them: nothing in them
    /// could have kept it, and it is not owed.
    pub begins: Day,
    /// The latest day an actual flow or a statement is dated: where the books end and the forecast begins.
    pub frontier: Day,
    pub diagnostics: Vec<Diagnostic>,
    /// Restricted money after it arrives: which flows spent whose, and what is left of it.
    ties: ties::Ties,
}

impl Deref for Book {
    type Target = Facts;

    fn deref(&self) -> &Facts {
        &self.facts
    }
}

#[derive(Clone, Copy, Debug)]
enum Name {
    Place(Place),
    Unit(Unit),
}

impl Facts {
    pub fn place(&self, name: &str) -> Option<Place> {
        match self.names.get(name)? {
            Name::Place(p) => Some(*p),
            Name::Unit(_) => None,
        }
    }

    pub fn unit(&self, name: &str) -> Option<Unit> {
        match self.names.get(name)? {
            Name::Unit(u) => Some(*u),
            Name::Place(_) => None,
        }
    }

    /// The place a commodity's issuer stands as, `brokerage <- VTI 1.88 USD`.
    pub fn issuer(&self, unit: Unit) -> Place {
        self.issuers[unit.0 as usize]
    }

    /// The kind a book's text names (a law's `is grocer`). The kinds Rust code tests against are [`Known`].
    pub fn kind(&self, name: &str) -> Option<Id<KindInfo>> {
        self.kind_ids.get(name).copied()
    }

    pub fn contract(&self, name: &str) -> Option<Id<Contract>> {
        self.contract_ids.get(name).copied()
    }

    pub fn purpose(&self, name: &str) -> Option<Purpose> {
        self.purpose_ids.get(name.trim_start_matches('#')).copied()
    }

    /// The facts of a place's kind, inherited ones included; none for a place of no kind.
    pub fn kind_of(&self, place: Place) -> Option<&KindInfo> {
        self.places[place.0 as usize].kind.map(|k| &self.kinds[k])
    }

    /// The kind the Rust code names, if a file declares it: the roots always, the rest in `std.ax`.
    pub fn known(&self, kind: Known) -> Option<Id<KindInfo>> {
        self.known[kind as usize]
    }

    /// The word a slot the Rust code reads goes by, if some file says it.
    pub fn known_slot(&self, slot: KnownSlot) -> Option<Word> {
        self.known_slots[slot as usize]
    }

    /// Which [`Known`] kinds a kind is, or is under; none for a place of no kind.
    pub(crate) fn traits_of(&self, kind: Option<Id<KindInfo>>) -> Traits {
        let Some(kind) = kind else { return Traits::default() };
        Known::ALL.into_iter().filter(|&known| self.known(known).is_some_and(|of| self.kinds.is_a(kind, of))).fold(Traits::default(), Traits::with)
    }

    /// Whether a place's kind is `kind` or under it: `is(cash, Known::Deposit)`.
    pub fn is(&self, place: Place, kind: Known) -> bool {
        self.traits[place.0 as usize].contains(kind)
    }

    /// Whether a place is an identified thing of the owner's (`asset house : home`): what a flow may be `of`, and what
    /// a measure may be used on.
    pub fn is_asset(&self, place: Place) -> bool {
        self.is(place, Known::Thing)
    }

    /// Whether a commodity counts a use rather than a holding: `MI`, `HR`, `KWH`.
    pub fn is_measure(&self, unit: Unit) -> bool {
        self.is(self.issuer(unit), Known::Measure)
    }

    /// The names of the assets, for saying which there are.
    pub(crate) fn asset_names(&self) -> Vec<&str> {
        (0..self.places.len() as u32).map(Place).filter(|&p| self.is_asset(p)).map(|p| self.place_name(p)).collect()
    }

    /// The names of the measures, for saying which there are.
    pub(crate) fn measure_names(&self) -> Vec<&str> {
        (0..self.units.len() as u16).map(Unit).filter(|&u| self.is_measure(u)).map(|u| self.unit_name(u)).collect()
    }

    /// Whether money from a party stays its until spent as it allows: a grant, an envelope.
    pub fn restricted(&self, place: Place) -> bool {
        self.kind_of(place).is_some_and(|k| k.restricted)
    }

    /// The word a slot or an option goes by, if any kind has one called that.
    pub fn word(&self, name: &str) -> Option<Word> {
        self.word_ids.get(name).copied()
    }

    pub fn word_name(&self, word: Word) -> &str {
        &self.words[word.0 as usize]
    }

    /// A slot's type as the editor says it: `date`, `one of single | joint`, `a person`, `an amount of SQFT`.
    pub fn show_type(&self, ty: &SlotType) -> String {
        match ty {
            SlotType::OneOf(options) => format!("{ONE_OF} {}", options.iter().map(|&o| self.word_name(o)).collect::<Vec<_>>().join(" | ")),
            SlotType::Entity(kind) => format!("a {}", self.kinds[*kind].name),
            SlotType::Measure(unit) => format!("an amount of {}", self.unit_name(*unit)),
            plain => Plain::of_type(plain).map(|plain| plain.word().to_owned()).expect("every plain type is in the table"),
        }
    }

    /// Every system a `use` or a `lives` may name: those Axiom ships, and those the project writes.
    pub fn systems(&self) -> &Arena<SystemInfo> {
        &self.systems
    }

    /// The system a book's text names (`lives us/ca`, `use us/ca`).
    pub fn system(&self, name: &str) -> Option<Id<SystemInfo>> {
        self.system_ids.get(name).copied()
    }

    /// The word for `name`, made if it is the first time it is said.
    pub(crate) fn intern(&mut self, name: &str) -> Word {
        if let Some(word) = self.word(name) {
            return word;
        }
        let word = Word(self.words.len() as u32);
        self.words.push(name.to_owned());
        self.word_ids.insert(name.to_owned(), word);
        word
    }

    /// What a place has for a slot: the value written under it, else its kind's default (the nearest up the kinds,
    /// already inherited). None if neither says, and nothing stands in for it.
    pub fn slot(&self, place: Place, slot: Word) -> Option<&Prop> {
        let info = &self.places[place.0 as usize];
        let default = info.kind.map(|k| &self.kinds[k].defaults);
        info.props.iter().chain(default.into_iter().flatten()).find(|p| p.slot == slot)
    }

    /// Whether a place is the owner's: what a flow arriving at it brings in, and leaving it takes out.
    pub fn owned(&self, place: Place) -> bool {
        self.places[place.0 as usize].class != Class::Outside
    }

    /// What a flow is for when nothing says: the party's own `#purpose`, else what its kind is paid for (`purpose`)
    /// or pays for (`pays`). None if nothing is declared: never a guess.
    pub fn inferred_purpose(&self, from: Place, to: Place) -> Purpose {
        let (party, paying_us) = if self.owned(from) { (to, false) } else { (from, true) };
        let info = &self.places[party.0 as usize];
        let kind = info.kind.map(|k| &self.kinds[k]);
        info.purpose.or_else(|| kind.and_then(|k| if paying_us { k.pays } else { k.purpose })).unwrap_or(Purpose(0))
    }

    /// What `units` of `unit` were worth in the base currency on a day, at the last of `prices` on or before it.
    pub fn value(&self, prices: &[Price], units: Qty, unit: Unit, on: Day) -> Option<Qty> {
        if unit == self.base {
            return Some(units);
        }
        let per = Price::on(prices, unit, self.base, on)?;
        Some(convert(units, self.scale(unit), per, self.scale(self.base)))
    }

    /// Whether a commodity is held as lots, each with a cost and a day: anything but the base currency and the
    /// currencies, which are spent at their face.
    pub fn holds_lots(&self, unit: Unit) -> bool {
        unit != self.base && !self.is(self.issuer(unit), Known::Currency)
    }

    /// How a place chooses among the lots of a commodity: its own `select`, its kind's, the commodity's kind's. None if
    /// none of them says, and a sale that could take from lots of different cost is then ambiguous.
    pub fn order(&self, place: Place, unit: Unit) -> Option<Order> {
        [self.places[place.0 as usize].select, self.units[unit.0 as usize].select].into_iter().flatten().find_map(Select::order)
    }

    pub fn scale(&self, unit: Unit) -> u8 {
        self.units[unit.0 as usize].scale
    }

    /// Whose a place is: its `owner`, else the taxpayer it is held at, else the book's owner; an entity owns itself.
    pub fn owner(&self, place: Place) -> Place {
        self.standing[place.0 as usize].owner
    }

    /// The household an entity is a member of (`member family`): its return is filed with the household's.
    pub fn household(&self, entity: Place) -> Option<Place> {
        self.places[entity.0 as usize].said.member
    }

    /// The taxpayer whose return claims an entity as a dependent (`claimed-by family`).
    pub fn claimed_by(&self, entity: Place) -> Option<Place> {
        self.places[entity.0 as usize].said.claimed_by
    }

    /// Where an entity lives, in the order written: `lives us/ca until 2025-06-30`.
    pub fn residences(&self, entity: Place) -> &[Residence] {
        &self.places[entity.0 as usize].said.residences
    }

    /// The entity whose return this is: the one with a `lives`, `me` first.
    pub fn resident(&self) -> Option<Place> {
        self.resident
    }

    /// How long a place takes to turn into money: its own `liquidity`, else its kind's.
    pub fn liquidity(&self, place: Place) -> Option<Length> {
        self.standing[place.0 as usize].liquidity
    }

    /// The tax a price paid to a place includes, as a rate on the price without it: its own `sales-tax`, else its kind's.
    pub fn sales_tax_rate(&self, place: Place) -> Option<Ratio> {
        self.standing[place.0 as usize].sales_tax
    }

    /// How long a commodity takes to turn into money: its own `liquidity`, else its kind's.
    pub fn unit_liquidity(&self, unit: Unit) -> Option<Length> {
        self.units[unit.0 as usize].liquidity
    }

    /// The owner's pocket for an entity the owner owns (`entity studio : sole-proprietorship` with `owner me`): what
    /// it is owed or owes is the owner's. Any other place is itself.
    pub fn pocket(&self, place: Place) -> Place {
        if place != ME && self.is(place, Known::Entity) && self.owner(place) == ME { ME } else { place }
    }

    pub fn place_name(&self, place: Place) -> &str {
        &self.places[place.0 as usize].name
    }

    pub fn unit_name(&self, unit: Unit) -> &str {
        &self.units[unit.0 as usize].name
    }

    pub fn purpose_name(&self, purpose: Purpose) -> &str {
        &self.purposes[Id::new(purpose.0)].name
    }

    /// A purpose and everything under it, as the pre-order range a flow's purpose number is tested against.
    pub fn purpose_range(&self, purpose: Purpose) -> std::ops::Range<u32> {
        let span = self.purposes.span(Id::new(purpose.0));
        span.at..span.end
    }

    /// An amount as written: `1_234.56 USD`.
    pub fn show(&self, amount: Qty, unit: Unit) -> String {
        format!("{} {}", group(&amount.display(self.scale(unit)).to_string()), self.unit_name(unit))
    }

    pub fn path(&self, file: u32) -> &str {
        &self.sources[file as usize].0
    }

    pub fn text(&self, at: At) -> &str {
        &self.sources[at.file as usize].1[at.span.range()]
    }

    pub(crate) fn place_names(&self) -> impl Iterator<Item = &str> {
        self.places.iter().map(|p| p.name.as_str())
    }

    /// For each place and each unit, by number, a word that follows from its name alone: what the forecast's dice read,
    /// so that the futures of a book stay as they were when a system declares a place and numbers the rest anew.
    pub fn name_words(&self) -> (Vec<u64>, Vec<u64>) {
        (self.places.iter().map(|p| word_of(&p.name)).collect(), self.units.iter().map(|u| word_of(&u.name)).collect())
    }
}

/// FNV-1a: a number that follows from the bytes of a name and nothing else.
fn word_of(name: &str) -> u64 {
    name.bytes().fold(0xcbf2_9ce4_8422_2325, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

impl Price {
    /// The last price of `unit` in `quote` on or before `on`, among `prices`, sorted by commodity, quote and day.
    pub fn on(prices: &[Price], unit: Unit, quote: Unit, on: Day) -> Option<Ratio> {
        let key = |p: &Price| (p.unit, p.quote, p.day);
        let end = prices.partition_point(|p| key(p) <= (unit, quote, on));
        prices[..end].last().filter(|p| p.unit == unit && p.quote == quote).map(|p| p.per)
    }
}

impl Book {
    /// The book of `sources`, after the systems they use, read on as many threads as its size repays.
    pub fn read(sources: &[Source<'_>]) -> Book {
        let bytes = sources.iter().map(|source| source.text.len()).sum();
        Book::read_on(par::workers_of(bytes, READ_GRAIN), sources)
    }

    /// [`Book::read`] on at most `workers` threads: the book is the same, to the byte, on any number.
    pub(crate) fn read_on(workers: usize, sources: &[Source<'_>]) -> Book {
        let mut docs: Vec<Document<'_>> = par::map_on(workers.min(sources.len()), sources, |source| Document::parse(source.text));
        let systems = systems_used(workers, &docs);
        let paths: Vec<String> = systems.iter().map(|(name, ..)| format!("<{name}>")).collect();
        let mut all: Vec<Source<'_>> = sources.to_vec();
        all.extend(systems.iter().zip(&paths).map(|((_, text, _), path)| Source { path, text }));
        docs.extend(systems.into_iter().map(|(.., doc)| doc));
        let mut found = Vec::new();
        let mut lines = Lines::default();
        let mut facts = declare::declare(workers, &all, &docs, &mut found);
        contracts::declare(workers, &mut facts, &mut lines, &mut found, &docs);
        declare::standing(&mut facts, &mut found);
        let facts = facts;
        let journal = journal::read(workers, &facts, &mut lines, &mut found, &all, &docs);
        people::joint(&facts, &journal.changes, &mut found);
        let begins = journal.first_day(workers).unwrap_or(Day(0));
        let mut lowered = lower::lower(workers, &facts, &mut lines, &mut found, &journal, begins);
        let (asserts, verdicts) = stretch::solve(workers, &facts, &mut lines, &mut found, &journal, &mut lowered);
        let mut claims = journal.claims;
        claims.append(&mut lowered.claims);
        let mut rows = lowered.rows;
        let claims = claims::settle(&facts, &mut lines, &mut found, claims, &journal.waivers, &journal.codes, &mut rows);
        let actual = rows.iter().filter(|r| r.modality == Modality::Actual).map(|r| r.day);
        let frontier = actual.chain(asserts.iter().map(|a| a.day)).max().unwrap_or(Day(0));
        let mut prices = journal.prices;
        prices.append(&mut lowered.quotes);
        prices.sort_by_key(|p| (p.unit, p.quote, p.day, p.written));
        let mut lw = lower::Lowering { facts: &facts, lines: &mut lines, found: &mut found, prices: &prices, begins };
        lowered.acquisitions.extend(lower::capital(&mut lw, &claims, &rows));
        claims::check(lw.facts, lw.found, &claims, &journal.claim_statements);
        let ending = dues::Ending { frontier, unfolds: &lowered.unfolds, claims: &claims, asserts: &asserts, codes: &journal.codes };
        let occurrences = dues::plan(workers, &mut lw, &ending, &mut rows);
        lower::takes(workers, &facts, &mut rows);
        let flows = Flows::of_on(workers, &rows);
        drop(rows);
        let ties = ties::walk(workers, &facts, &flows);
        let sales_taxes = sales_tax::included(workers, &facts, &journal.changes, &flows);
        let mut gains = lowered.gains;
        gains.extend(lots::withdrawals(workers, &facts, &flows, &lines, &lowered.acquisitions));
        let mut book = Book {
            facts,
            flows,
            lines,
            codes: journal.codes,
            asserts,
            verdicts,
            prices,
            acquisitions: lowered.acquisitions,
            disposals: lowered.disposals,
            transfers: lowered.transfers,
            splits: journal.splits,
            gains,
            shifts: lowered.shifts,
            measures: journal.measures,
            sales_taxes,
            changes: journal.changes,
            unfolds: lowered.unfolds,
            occurrences,
            claims,
            begins,
            frontier,
            diagnostics: Vec::new(),
            ties,
        };
        verify::holdings(workers, &book, &mut found);
        verify::codes(&book, &mut found);
        verify::budgets(&book, &mut found);
        found.sort_by_key(|d| (d.severity, d.primary().map(|l| (l.file, l.span.start))));
        book.diagnostics = found;
        book
    }

    /// What a place has for a slot on a day: the last value a `now` line gave it by then, else the one it was declared with
    /// (see [`Facts::slot`]). None if neither says.
    pub fn slot_on(&self, place: Place, slot: Word, day: Day) -> Option<Value> {
        self.changes.slot(place, slot, day).or_else(|| self.slot(place, slot).map(|prop| prop.value))
    }

    /// The tax a price paid to a place includes on a day: the last rate a `now` line gave it by then, else the one it was
    /// declared with (see [`Facts::sales_tax_rate`]).
    pub fn sales_tax_on(&self, place: Place, day: Day) -> Option<Ratio> {
        self.changes.sales_tax(place, day).or_else(|| self.sales_tax_rate(place))
    }

    /// The last price of `unit` in `quote` on or before `on`.
    pub fn price(&self, unit: Unit, quote: Unit, on: Day) -> Option<Ratio> {
        Price::on(&self.prices, unit, quote, on)
    }

    /// What `units` of `unit` were worth in the base currency on a day, at its last price.
    pub fn value(&self, units: Qty, unit: Unit, on: Day) -> Option<Qty> {
        self.facts.value(&self.prices, units, unit, on)
    }

    /// What is held back for each envelope and grant at the end of a day: money tied to it, less what it has paid, in
    /// the base currency.
    ///
    /// An envelope's money sits where its `via` says: a flow into that place `for` the envelope adds to it, a flow
    /// out of it paid from the envelope takes from it. A grant's money is its from the day it arrives, and spending
    /// the grant allows (its `grant-purpose` and what is under it) draws on it, wherever it is paid from: restricted
    /// money is a refinement of the unit, and spending it narrows which money paid (DESIGN §2.5).
    pub fn held(&self, on: Day) -> Vec<(Place, Qty)> {
        let mut held: Vec<(Place, Qty)> = self.ties.held(self.base, on).collect();
        held.sort_by(|a, b| self.place_name(a.0).cmp(self.place_name(b.0)));
        held
    }

    /// The tie's money that flow `row` spent, by tie: what drew it, and how much.
    pub fn draws(&self, row: usize) -> &[Draw] {
        self.ties.draws(row)
    }

    /// What is left of a tie's money at the end of `on`, in each commodity that has any.
    pub fn remaining(&self, tie: Place, on: Day) -> impl Iterator<Item = (Unit, Qty)> + '_ {
        self.ties.remaining(tie, on)
    }

    /// The days a flow pays for: its own day, or the days it covers.
    pub fn reach(&self, row: usize) -> (Day, Day) {
        self.line(row).covers.unwrap_or((self.flows.day[row], self.flows.day[row]))
    }

    /// The part of flow `row` that falls in `from ..= until`: all of it on its day, or, for a flow that covers days,
    /// its share of them, on the cumulative curve so the parts add back to it exactly.
    pub fn recognized(&self, row: usize, from: Day, until: Day) -> Qty {
        self.share(row, self.flows.amount[row], from, until)
    }

    /// The sales tax flow `row` holds, if it does: the price is its amount less this. A flow from the owner's places to
    /// a party whose `sales-tax` is set holds the tax its amount includes; any other holds none.
    pub fn sales_tax(&self, row: usize) -> Option<Qty> {
        let at = self.sales_taxes.binary_search_by_key(&(row as u32), |included| included.row).ok()?;
        Some(self.sales_taxes[at].tax)
    }

    /// The part of the sales tax of flow `row` that falls in `year`, shared as [`Book::recognized`] shares the amount.
    pub fn sales_tax_in(&self, row: usize, year: i32) -> Option<Qty> {
        let tax = self.sales_tax(row)?;
        Some(self.share(row, tax, Day::from_ymd(year, 1, 1)?, Day::from_ymd(year, 12, 31)?))
    }

    /// The part of `whole`, a figure of flow `row` (its amount, or the tax inside it), that falls in `from ..= until`.
    fn share(&self, row: usize, whole: Qty, from: Day, until: Day) -> Qty {
        let (a, b) = self.reach(row);
        if b < from || a > until {
            return Qty::ZERO;
        }
        if a == b {
            return whole;
        }
        let days = b.days_since(a) as i64 + 1;
        let lo = from.max(a).days_since(a) as i64;
        let hi = until.min(b).days_since(a) as i64 + 1;
        axiom_core::spread::between(whole, lo, hi, days)
    }

    /// The contract a planned flow comes from, by the term its line is.
    pub fn occurrence_name(&self, row: usize) -> Option<&str> {
        let term = self.line(row).term?;
        Some(self.contracts[term.contract].name.as_str())
    }

    /// The written line of a flow.
    pub fn line(&self, row: usize) -> Line {
        self.lines[Lines::id(self.flows.source[row])]
    }
}

/// Every `.ax` file under a project's folder, by its path from there (the folder dates a month's lines), in path
/// order: what `Book::read` reads. Hidden folders, `target` and `outputs` are not the book's.
pub fn project(dir: &std::path::Path) -> std::io::Result<Vec<(String, String)>> {
    let mut found = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at)? {
            let path = entry?.path();
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            if path.is_dir() {
                if !name.starts_with('.') && name != "target" && name != "outputs" {
                    stack.push(path);
                }
            } else if name.ends_with(".ax") {
                let relative = path.strip_prefix(dir).unwrap_or(&path).to_string_lossy().replace('\\', "/");
                found.push((relative, std::fs::read_to_string(&path)?));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The systems the documents `docs` use, with everything those use in turn, `std` first, each with its text parsed once.
/// The documents are searched for what they use side by side, on at most `workers` threads.
fn systems_used(workers: usize, docs: &[Document<'_>]) -> Vec<(&'static str, &'static str, Document<'static>)> {
    // A system is used by a `use` line, by an entity that lives in it, or by a thing that is sourced to it: an employer
    // that `works-in us/ny` (or has it from a dated line, `2026-03-01 acme now works-in us/ny`) files its pay on New
    // York's nonresident return, so the laws of New York are read.
    let uses = |doc: &Document<'_>| -> Vec<String> {
        doc.lines
            .iter()
            .filter_map(|line| {
                let tokens = doc.tokens(line);
                let word = |at: usize| tokens.get(at).map(|t| doc.text(t.span));
                let sourced = |key: Option<&str>| key.is_some_and(|key| matches!(KnownSlot::of(key), Some(KnownSlot::WorksIn | KnownSlot::LocatedIn)));
                let at = match (word(0), word(2)) {
                    (Some(first), _) if Item::of(first) == Some(Item::Use) && line.parent.is_none() => 1,
                    (Some(first), _) if PlaceLine::of(first) == Some(PlaceLine::Lives) => 1,
                    (Some(first), _) if sourced(Some(first)) => 1,
                    (_, Some(now)) if journal::Verb::of(now) == Some(journal::Verb::Now) && sourced(word(3)) => 4,
                    _ => return None,
                };
                tokens.get(at).map(|name| doc.text(name.span).to_owned())
            })
            .collect()
    };
    let parsed = |at: usize| (SYSTEMS[at].0, SYSTEMS[at].1, Document::parse(SYSTEMS[at].1));
    // Each by its place in `SYSTEMS`, which is the order they are read in.
    let mut wanted: Vec<Option<(&'static str, &'static str, Document<'static>)>> = SYSTEMS.iter().map(|_| None).collect();
    let mut queue: Vec<String> = std::iter::once("std".to_owned()).chain(par::map_on(workers.min(docs.len()), docs, uses).into_iter().flatten()).collect();
    while let Some(name) = queue.pop() {
        if let Some(at) = SYSTEMS.iter().position(|(n, _)| *n == name)
            && wanted[at].is_none()
        {
            let system = parsed(at);
            queue.extend(uses(&system.2));
            wanted[at] = Some(system);
        }
    }
    wanted.into_iter().flatten().collect()
}

/// `units` of a commodity counted at `scale`, at `per` of another a unit, in the other's quanta at its scale: rounded
/// once, half to even.
pub fn convert(units: Qty, scale: u8, per: Ratio, into: u8) -> Qty {
    let n = units.0 as i128 * per.num as i128 * 10i128.pow(into as u32);
    let value = axiom_core::qty::div_half_even(n, per.den as i128 * 10i128.pow(scale as u32)).expect("a ratio's denominator is positive");
    Qty(i64::try_from(value).unwrap_or(i64::MAX))
}

/// `1234567.89` as `1_234_567.89`: thousands grouped as the language writes them.
pub fn group(number: &str) -> String {
    let (sign, rest) = number.strip_prefix('-').map_or(("", number), |r| ("-", r));
    let (whole, fraction) = rest.split_once('.').map_or((rest, None), |(w, f)| (w, Some(f)));
    let mut out = String::with_capacity(number.len() + whole.len() / 3);
    out.push_str(sign);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('_');
        }
        out.push(c);
    }
    if let Some(f) = fraction {
        out.push('.');
        out.push_str(f);
    }
    out
}

#[cfg(test)]
mod tests;
