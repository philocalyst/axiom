//! The words of a book that the model reads from closed sets, each an enum read once where its line is, and matched as the
//! enum after.
//!
//! A word nobody handles is a compile error, and the same table gives the editor what to offer ([`Offered`]) and a
//! mistaken word its "did you mean" ([`Vocabulary::nearest`]). Names a book declares (places, purposes, commodities,
//! contracts) are data and are not here.

use axiom_core::Every;
use axiom_syntax::{Vocabulary, vocabulary};

use crate::SlotType;

vocabulary! {
    /// The keyword that begins an item, in column 0.
    pub enum Item {
        Base = "base",
        Use = "use",
        System = "system",
        Kind = "kind",
        Purpose = "purpose",
        Commodity = "commodity",
        Currency = "currency",
        Entity = "entity",
        Account = "account",
        Asset = "asset",
        Budget = "budget",
        Code = "code",
        Contract = "contract",
        Law = "law",
        Extend = "extend",
        Param = "param",
        Tally = "tally",
        Rates = "rates",
        Format = "format",
        Sync = "sync",
        Opening = "opening",
    }
}

vocabulary! {
    /// The small words that are neither a name nor a number inside a line: those that join its parts (`takes
    /// pre-tax-deferral from wages`, `code check-* on deposit`, `#repair of house`, `deposit 2_400 USD due 2025-09-30`,
    /// `5 VTI for 500 USD`, `opening … since 2019-01-01`, `checking = 9 USD via market`) and the amount of nothing.
    pub enum Particle {
        All = "all",
        At = "at",
        Basis = "basis",
        Due = "due",
        Empty = "empty",
        For = "for",
        From = "from",
        Into = "into",
        Last = "last",
        Of = "of",
        On = "on",
        Optional = "optional",
        Over = "over",
        Since = "since",
        The = "the",
        Until = "until",
        Via = "via",
        With = "with",
    }
}

vocabulary! {
    /// `true` and `false`: how a book writes a yes or a no.
    pub enum Truth {
        True = "true",
        False = "false",
    }
}

impl Truth {
    pub const fn value(self) -> bool {
        matches!(self, Truth::True)
    }
}

vocabulary! {
    /// Lines of an earlier Axiom this one does not read yet: said so, never dropped in silence.
    pub(crate) enum Unread {
        Share = "share",
        Rates = "rates",
        Area = "area",
    }
}

vocabulary! {
    /// Words that are the line of another declaration, and say where it goes when written here: `claim` is a dated
    /// line, `budget` goes under the purpose it limits.
    pub(crate) enum Elsewhere {
        Claim = "claim",
        Budget = "budget",
    }
}

vocabulary! {
    /// Slots of an earlier Axiom that are people now: a book that sets one is told which lines declare what it counted.
    pub(crate) enum Retired {
        Children = "children",
    }
}

vocabulary! {
    /// The filing statuses the Rust code itself tests, by the words `std.ax` declares them with: the others are only
    /// compared by the laws.
    pub(crate) enum Filing {
        Joint = "joint",
    }
}

vocabulary! {
    /// What may be written under a kind, besides a value for one of its slots.
    pub enum KindLine {
        Purpose = "purpose" => "what flows to its things are for",
        Pays = "pays" => "what flows from its things are for",
        Restricted = "restricted" => "money from its things stays theirs until spent as they allow",
        Has = "has" => "a property its things have, and its type",
        Basis = "basis" => "what money put into its things cost: zero or cost",
        Select = "select" => "which lots a sale or a withdrawal relieves",
        Liquidity = "liquidity" => "how long its things take to turn into money",
        SalesTax = "sales-tax" => "the sales tax a price paid to its things includes",
        Deferred = "deferred" => "gains are not realized inside its things, only when money leaves them",
        Owner = "owner" => "the kinds of entity that may own its things",
        Takes = "takes" => "what arrives at its things from outside becomes another purpose",
        Law = "law" => "a law that governs every thing of the kind",
    }
}

impl KindLine {
    /// Whether a kind may say it once only.
    pub const fn once(self) -> bool {
        !matches!(self, KindLine::Has | KindLine::Takes | KindLine::Law)
    }
}

vocabulary! {
    /// What may be written under an entity or account, besides values for its kind's slots and accounts held at it.
    pub enum PlaceLine {
        Via = "via" => "where an envelope's money sits",
        Purpose = "purpose" => "what flows with this party are for",
        Lives = "lives" => "a system the entity lives under, and the days",
        Owner = "owner" => "whose it is",
        Member = "member" => "the household it is a member of",
        ClaimedBy = "claimed-by" => "the taxpayer whose return claims it as a dependent",
        Liquidity = "liquidity" => "how long it takes to turn into money",
        Holds = "holds" => "the commodities an account may hold",
        SalesTax = "sales-tax" => "the sales tax a price paid to this party includes",
        Law = "law" => "a law that governs this place alone",
        Select = "select" => "which lots a sale or a withdrawal relieves",
        KnownAs = "known-as" => "how a bank's memo spells this party",
    }
}

impl PlaceLine {
    /// Whether a place may say it once only.
    pub const fn once(self) -> bool {
        !matches!(self, PlaceLine::Lives | PlaceLine::Law | PlaceLine::KnownAs)
    }

    /// Whose the line is: an entity's, an account's or a thing's, or any place's.
    pub const fn whose(self) -> Whose {
        match self {
            PlaceLine::Lives | PlaceLine::Member | PlaceLine::ClaimedBy | PlaceLine::SalesTax => Whose::Entity,
            PlaceLine::Liquidity | PlaceLine::Holds => Whose::Account,
            PlaceLine::Via | PlaceLine::Purpose | PlaceLine::Owner | PlaceLine::Law | PlaceLine::Select | PlaceLine::KnownAs => Whose::Anyone,
        }
    }
}

/// Whose a line under a place may be: any place's, an entity's (a party, or the owner), or an account's or a thing's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Whose {
    Anyone,
    Entity,
    Account,
}

impl Whose {
    /// Whether a place may have the line, given whether it is an entity.
    pub const fn admits(self, entity: bool) -> bool {
        match self {
            Whose::Anyone => true,
            Whose::Entity => entity,
            Whose::Account => !entity,
        }
    }
}

vocabulary! {
    /// What may be written under a purpose.
    pub(crate) enum PurposeLine {
        Law = "law",
        Budget = "budget",
        /// `of asset`: what a flow for it may be `of`.
        Of = "of",
    }
}

vocabulary! {
    /// What may be written under a commodity.
    pub(crate) enum CommodityLine {
        Precision = "precision",
        Liquidity = "liquidity",
        /// What it is called, for people: nothing is counted by it.
        Name = "name",
    }
}

vocabulary! {
    /// The types of a slot that are one word, as `has NAME TYPE` writes them. The others are `one of A | B`, a kind (an
    /// entity of it) and a commodity (an amount of it).
    pub enum Plain {
        Date = "date",
        Number = "number",
        Bool = "bool",
        Percent = "percent",
        Amount = "amount",
        Purpose = "purpose",
        System = "system",
    }
}

impl Plain {
    /// The type of a slot it names.
    pub const fn slot_type(self) -> SlotType {
        match self {
            Plain::Date => SlotType::Date,
            Plain::Number => SlotType::Number,
            Plain::Bool => SlotType::Bool,
            Plain::Percent => SlotType::Percent,
            Plain::Amount => SlotType::Amount,
            Plain::Purpose => SlotType::Purpose,
            Plain::System => SlotType::System,
        }
    }

    /// The word-sized type a slot of this type is written with, if it is one.
    pub const fn of_type(ty: &SlotType) -> Option<Plain> {
        Some(match ty {
            SlotType::Date => Plain::Date,
            SlotType::Number => Plain::Number,
            SlotType::Bool => Plain::Bool,
            SlotType::Percent => Plain::Percent,
            SlotType::Amount => Plain::Amount,
            SlotType::Purpose => Plain::Purpose,
            SlotType::System => Plain::System,
            SlotType::OneOf(_) | SlotType::Entity(_) | SlotType::Measure(_) => return None,
        })
    }
}

vocabulary! {
    /// What a `code` rule may be given on besides a place or a kind: a claim, whichever way it is owed.
    pub enum Claimed {
        Claim = "claim",
        DebtClaim = "debt-claim",
    }
}

vocabulary! {
    /// How often a term falls due, as a contract writes it. `twice` (`twice monthly`) and `every` (`every 2 weeks`) begin
    /// a longer phrase, which the term reads.
    pub enum Cadence {
        Daily = "daily",
        Weekly = "weekly",
        Biweekly = "biweekly",
        Fortnightly = "fortnightly",
        Monthly = "monthly",
        Bimonthly = "bimonthly",
        Quarterly = "quarterly",
        Semiannually = "semiannually",
        Yearly = "yearly",
        Annually = "annually",
        Twice = "twice",
        Every = "every",
    }
}

impl Cadence {
    /// The period one word stands for; none for the words that begin a longer phrase.
    pub const fn every(self) -> Option<Every> {
        Some(match self {
            Cadence::Daily => Every::Days(1),
            Cadence::Weekly => Every::Days(7),
            Cadence::Biweekly | Cadence::Fortnightly => Every::Days(14),
            Cadence::Monthly => Every::Months(1),
            Cadence::Bimonthly => Every::Months(2),
            Cadence::Quarterly => Every::Months(3),
            Cadence::Semiannually => Every::Months(6),
            Cadence::Yearly | Cadence::Annually => Every::Months(12),
            Cadence::Twice | Cadence::Every => return None,
        })
    }

    /// The word a period is written with, if it has one (`every 3 days` has none).
    pub const fn of_every(every: Every) -> Option<Cadence> {
        Some(match every {
            Every::Days(1) => Cadence::Daily,
            Every::Days(7) => Cadence::Weekly,
            Every::Days(14) => Cadence::Biweekly,
            Every::Months(1) => Cadence::Monthly,
            Every::Months(2) => Cadence::Bimonthly,
            Every::Months(3) => Cadence::Quarterly,
            Every::Months(6) => Cadence::Semiannually,
            Every::Months(12) => Cadence::Yearly,
            Every::Days(_) | Every::Months(_) => return None,
        })
    }
}

vocabulary! {
    /// The days of the week, written whole (`friday`) or by their first three letters (`fri`).
    pub enum Weekday {
        Monday = "monday",
        Tuesday = "tuesday",
        Wednesday = "wednesday",
        Thursday = "thursday",
        Friday = "friday",
        Saturday = "saturday",
        Sunday = "sunday",
    }
}

impl Weekday {
    /// The weekday a word names, whole or short.
    pub fn read(word: &str) -> Option<Weekday> {
        Weekday::of(word).or_else(|| Weekday::ALL.iter().copied().find(|day| day.word()[..3] == *word))
    }

    /// Its place in the week, counting from Monday: the number a term's `on` keeps.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// The weekday at a place in the week.
    pub fn at(index: u8) -> Option<Weekday> {
        Weekday::ALL.get(usize::from(index)).copied()
    }
}

vocabulary! {
    /// The lengths a contract counts in: `2 weeks`, `3 months`, `the year`.
    pub(crate) enum Calendar {
        Day = "day",
        Week = "week",
        Month = "month",
        Quarter = "quarter",
        Year = "year",
    }
}

impl Calendar {
    /// `n` of them as a period; a quarter is only ever one (`covers the quarter`).
    pub const fn times(self, n: u16) -> Option<Every> {
        match self {
            Calendar::Day => Some(Every::Days(n)),
            Calendar::Week => Some(Every::Days(n * 7)),
            Calendar::Month => Some(Every::Months(n)),
            Calendar::Year => Some(Every::Months(n * 12)),
            Calendar::Quarter => None,
        }
    }

    /// The whole of one: `the year`, `the quarter`.
    pub const fn whole(self) -> Every {
        match self {
            Calendar::Day => Every::Days(1),
            Calendar::Week => Every::Days(7),
            Calendar::Month => Every::Months(1),
            Calendar::Quarter => Every::Months(3),
            Calendar::Year => Every::Months(12),
        }
    }
}

vocabulary! {
    /// The word a line of a contract begins with, besides a term's amount and its legs.
    pub(crate) enum Clause {
        From = "from",
        Until = "until",
        Covers = "covers",
        Grace = "grace",
        Loan = "loan",
        Deposit = "deposit",
        Also = "also",
        Area = "area",
        Share = "share",
        Input = "input",
        About = "about",
        Buy = "buy",
    }
}

impl Clause {
    /// Whether the line is part of a loan when it is written under the loan's account.
    pub const fn of_loan(self) -> bool {
        matches!(self, Clause::Loan | Clause::From | Clause::Until | Clause::Grace | Clause::Covers | Clause::Also)
    }
}

vocabulary! {
    /// Lines of an earlier Axiom's contract this one does not read yet: said so, never dropped in silence.
    pub(crate) enum UnreadClause {
        Prorated = "prorated",
        Rising = "rising",
        Indexed = "indexed",
    }
}

vocabulary! {
    /// A currency sign written where a commodity's name goes, in the way other tools write an amount (`$12`).
    pub(crate) enum Sign {
        Dollar = "$",
        Euro = "€",
        Pound = "£",
        Yen = "¥",
    }
}

impl Sign {
    /// The commodity the sign stands for.
    pub(crate) const fn currency(self) -> &'static str {
        match self {
            Sign::Dollar => "USD",
            Sign::Euro => "EUR",
            Sign::Pound => "GBP",
            Sign::Yen => "JPY",
        }
    }
}
