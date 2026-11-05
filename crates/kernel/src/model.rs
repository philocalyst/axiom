pub(crate) const PURPOSE_ROOTS: [&str; 4] = ["income", "spending", "capital", "transfer"];

pub use crate::expr::ExprId;
use crate::scalar::{Day, DayRange, Money, Quantity, Span as CalendarSpan};
use axiom_syntax::Span;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use string_interner::{DefaultStringInterner, Symbol, symbol::SymbolU32};
mod contracts;
pub use contracts::*;

#[derive(
    Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize,
)]
pub struct Sym(pub u32);
/// The tag is part of identity: a party, purpose, kind and promise may share
/// their spelling without aliasing one another. Each namespace owns one packed
/// string arena; looking up a symbol allocates nothing.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u32)]
pub enum Namespace {
    Value = 0,
    Kind = 1,
    Purpose = 2,
    Contract = 3,
    Pattern = 4,
}
impl Sym {
    const fn index(self) -> usize {
        (self.0 & 0x1fff_ffff) as usize
    }
    pub const fn namespace(self) -> Namespace {
        match self.0 >> 29 {
            0 => Namespace::Value,
            1 => Namespace::Kind,
            2 => Namespace::Purpose,
            3 => Namespace::Contract,
            _ => Namespace::Pattern,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Names {
    spaces: [DefaultStringInterner; 5],
}
impl Default for Names {
    fn default() -> Self {
        let mut names = Self {
            spaces: std::array::from_fn(|_| DefaultStringInterner::default()),
        };
        names.intern("");
        names
    }
}
impl Names {
    pub fn intern(&mut self, text: &str) -> Sym {
        self.intern_in(Namespace::Value, text)
    }
    pub fn intern_in(&mut self, namespace: Namespace, text: &str) -> Sym {
        let index = self.spaces[namespace as usize]
            .get_or_intern(text)
            .to_usize();
        assert!(index < (1 << 29), "symbol arena exhausted");
        Sym((namespace as u32) << 29 | index as u32)
    }
    pub fn get_in(&self, namespace: Namespace, text: &str) -> Option<Sym> {
        self.spaces[namespace as usize]
            .get(text)
            .map(|s| Sym((namespace as u32) << 29 | s.to_usize() as u32))
    }
    pub fn get(&self, text: &str) -> Option<Sym> {
        [
            Namespace::Value,
            Namespace::Kind,
            Namespace::Purpose,
            Namespace::Contract,
        ]
        .into_iter()
        .find_map(|namespace| self.get_in(namespace, text))
    }
    pub fn text(&self, sym: Sym) -> &str {
        self.spaces
            .get((sym.0 >> 29) as usize)
            .and_then(|space| space.resolve(SymbolU32::try_from_usize(sym.index()).unwrap()))
            .unwrap_or("")
    }
    pub fn iter(&self) -> impl Iterator<Item = (Sym, &str)> {
        self.spaces
            .iter()
            .enumerate()
            .flat_map(|(namespace, space)| {
                space
                    .iter()
                    .map(move |(s, t)| (Sym((namespace as u32) << 29 | s.to_usize() as u32), t))
            })
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    path: Arc<str>,
    #[serde(rename = "text")]
    data: Arc<axiom_syntax::OwnedDocument>,
}
impl Source {
    pub fn new(path: impl Into<Arc<str>>, text: impl Into<Arc<str>>) -> Self {
        Self {
            path: path.into(),
            data: Arc::new(axiom_syntax::OwnedDocument::new(text.into())),
        }
    }
    pub fn path(&self) -> &str {
        &self.path
    }
    pub fn text(&self) -> &str {
        self.data.source()
    }
    pub fn document(&self) -> axiom_syntax::Document<'_> {
        self.data.view()
    }
    pub(crate) fn document_controlled(
        &self,
        control: &impl axiom_syntax::Control,
    ) -> Result<axiom_syntax::Document<'_>, axiom_syntax::Cancelled> {
        self.data.view_controlled(control)
    }
    pub fn with_text(&self, text: impl Into<Arc<str>>) -> Self {
        Self::new(Arc::clone(&self.path), text)
    }
    pub fn set_text(&mut self, text: impl Into<Arc<str>>) {
        let text = text.into();
        if self.text() != text.as_ref() {
            self.data = Arc::new(axiom_syntax::OwnedDocument::new(text));
        }
    }
    /// Reuse a matching owner from sources sorted by path, including its lazy parse.
    pub fn reuse_from(&mut self, previous: &[Self]) {
        if let Ok(at) = previous.binary_search_by(|old| old.path().cmp(self.path()))
            && previous[at].text() == self.text()
        {
            *self = previous[at].clone();
        }
    }
}
impl std::fmt::Debug for Source {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Source")
            .field("path", &self.path())
            .field("text", &self.text())
            .finish()
    }
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct Location {
    pub file: u32,
    pub span: Span,
}
#[derive(
    Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize,
)]
pub struct Anchor(pub [u8; 16]);
impl std::fmt::Display for Anchor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for b in self.0 {
            write!(f, "{b:02x}")?;
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Error,
    Warning,
    Information,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    Syntax,
    Duplicate,
    UnknownName,
    AmbiguousName,
    UnknownProperty,
    InvalidDate,
    InvalidAmount,
    UnitMismatch,
    MissingPrice,
    Overflow,
    Insufficient,
    AmbiguousLot,
    Assertion,
    LoanBalance,
    Inference,
    Law,
    Cycle,
    Missed,
    Overdue,
    OverBudget,
    Restricted,
    StaleEdit,
    Unsupported,
    WrongKind,
    MissingRole,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Fix {
    pub title: String,
    pub edits: Vec<FileEdit>,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct FileEdit {
    pub file: u32,
    #[serde(flatten)]
    pub edit: axiom_syntax::Edit,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Diagnostic {
    pub code: Code,
    pub severity: Severity,
    pub message: String,
    pub location: Location,
    pub related: Vec<Location>,
    pub fixes: Vec<Fix>,
}
impl Diagnostic {
    pub fn error(code: Code, location: Location, message: impl Into<String>) -> Self {
        Self {
            code,
            severity: Severity::Error,
            message: message.into(),
            location,
            related: Vec::new(),
            fixes: Vec::new(),
        }
    }
    pub fn warning(mut self) -> Self {
        self.severity = Severity::Warning;
        self
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Sort {
    Pattern,
    Account,
    Entity,
    Asset,
    Commodity,
    Measure,
    Purpose,
    Kind,
    Contract,
    Gauge,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum MeasureAction {
    Work,
    Use,
}
impl MeasureAction {
    pub const fn word(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Use => "use",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Relief {
    #[default]
    Fifo,
    Lifo,
    Hifo,
    ProRata,
    Exact,
}
/// Independent nominal memberships; arbitrary Kind trees may overlap roots.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PurposeRoots(u8);
impl PurposeRoots {
    pub(crate) fn classify(book: &Book, name: Sym) -> Self {
        let mut bits = 0;
        for (bit, root) in PURPOSE_ROOTS.iter().enumerate() {
            if book.is_a(name, root) {
                bits |= 1 << bit;
            }
        }
        Self(bits)
    }
    fn from_spelling(text: &str) -> Self {
        Self(
            PURPOSE_ROOTS
                .iter()
                .position(|&root| root == text)
                .map_or(0, |bit| 1 << bit),
        )
    }
    pub(crate) fn any(self) -> bool {
        self.0 != 0
    }
    pub(crate) fn spending(self) -> bool {
        self.0 & (1 << 1) != 0
    }
    pub(crate) fn capital(self) -> bool {
        self.0 & (1 << 2) != 0
    }
    pub(crate) fn transfer(self) -> bool {
        self.0 & (1 << 3) != 0
    }
}
#[derive(Clone, Debug)]
pub struct Definition {
    pub name: Sym,
    pub kind: Sym,
    pub sort: Sort,
    pub location: Location,
    pub anchor: Anchor,
    pub(crate) properties: std::ops::Range<u32>,
    pub(crate) is_claim: bool,
    pub(crate) is_debt: bool,
    pub(crate) purposes: PurposeRoots,
    pub slots: Vec<crate::schema::Slot>,
}
#[derive(Clone, Debug)]
pub struct Property {
    pub value: ExprId,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub(crate) struct PropertyRow {
    pub subject: Sym,
    pub key: Sym,
    pub record: Property,
}
impl Definition {
    fn property_rows<'a>(&self, rows: &'a [PropertyRow]) -> &'a [PropertyRow] {
        &rows[self.properties.start as usize..self.properties.end as usize]
    }
    pub(crate) fn own_property_rows<'a>(
        &self,
        rows: &'a [PropertyRow],
        key: Sym,
    ) -> &'a [PropertyRow] {
        let rows = self.property_rows(rows);
        let first = rows.partition_point(|row| row.key < key);
        let end = rows.partition_point(|row| row.key <= key);
        &rows[first..end]
    }
    pub(crate) fn own_property<'a>(
        &self,
        rows: &'a [PropertyRow],
        key: Sym,
    ) -> Option<&'a Property> {
        let rows = self.property_rows(rows);
        rows.binary_search_by_key(&key, |row| row.key)
            .ok()
            .map(|index| &rows[index].record)
    }
}
#[derive(Clone, Debug)]
pub struct Commodity {
    pub name: Sym,
    pub precision: u32,
    pub measure: bool,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    Opening,
    Posted,
    Pending,
    Planned,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum Action {
    Opening,
    /// One whole physical asset, with its own acquisition clock and cost.
    Acquire,
    Transfer,
    Compound(u32),
    Exchange,
    Assert,
    Price,
    Measure(MeasureAction),
    Claim,
    ClaimItems(u32),
    Settle,
    Void,
    Returned,
    Split(u32),
    Keep,
    /// Generated occurrence intent; it can never become a loan advance.
    Installment(StreamId),
    Change,
    End,
    Waive,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum ExchangeKind {
    #[default]
    Sell,
    Buy,
    Direct,
}
/// Authored split counts stay exact; the quotient scale is presentation only.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SplitRatio {
    pub(crate) numerator: Money,
    pub(crate) denominator: Money,
    pub(crate) presentation_scale: u8,
}
impl SplitRatio {
    pub(crate) fn new(numerator: Money, denominator: Money) -> Option<Self> {
        if numerator <= Money::ZERO || denominator <= Money::ZERO {
            return None;
        }
        Some(Self {
            numerator,
            denominator,
            presentation_scale: numerator
                .checked_div(denominator)
                .map_or(28, |ratio| ratio.scale() as u8),
        })
    }
    pub const fn numerator(&self) -> Money {
        self.numerator
    }
    pub const fn denominator(&self) -> Money {
        self.denominator
    }
    pub const fn presentation_scale(&self) -> u8 {
        self.presentation_scale
    }
}
/// What a statement authorizes when the observed balance differs from the book.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum Gap {
    #[default]
    Refused,
    Unexplained,
    Via(Sym),
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub enum Codes {
    #[default]
    None,
    One(Sym),
    Many(Arc<[Sym]>),
}
impl Codes {
    pub fn push(&mut self, code: Sym) {
        *self = match self {
            Self::None => Self::One(code),
            Self::One(first) => Self::Many(Arc::from([*first, code])),
            Self::Many(codes) => Self::Many(codes.iter().copied().chain([code]).collect()),
        };
    }
}
impl std::ops::Deref for Codes {
    type Target = [Sym];
    fn deref(&self) -> &[Sym] {
        match self {
            Self::None => &[],
            Self::One(code) => std::slice::from_ref(code),
            Self::Many(codes) => codes,
        }
    }
}
/// Only source amounts that read live state retain an expression operand.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum QuantitySlot {
    Main,
    Received,
}
/// A source hole stays distinguishable from an authored zero after resolution.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum HoleState {
    #[default]
    Absent,
    Unresolved,
    Resolved,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Unknown([HoleState; 2]);
impl Unknown {
    pub fn is_empty(self) -> bool {
        !self.0.contains(&HoleState::Unresolved)
    }
    pub fn contains(self, slot: QuantitySlot) -> bool {
        self.0[slot as usize] == HoleState::Unresolved
    }
    pub fn authored(self, slot: QuantitySlot) -> bool {
        self.0[slot as usize] != HoleState::Absent
    }
    pub(crate) fn insert(&mut self, slot: QuantitySlot) {
        self.0[slot as usize] = HoleState::Unresolved;
    }
    pub(crate) fn remove(&mut self, slot: QuantitySlot) {
        if self.contains(slot) {
            self.0[slot as usize] = HoleState::Resolved;
        }
    }
    pub(crate) fn reverse(&mut self) {
        self.0.swap(0, 1);
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AmountTarget {
    Quantity(QuantitySlot),
    Basis,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct ComputedAmount {
    pub anchor: Anchor,
    pub target: AmountTarget,
    pub expression: ExprId,
}
/// Codes are built by the compiler and shared by every occurrence. The usual
/// zero/one case owns no allocation; cloning even a long list only shares it.
/// Immutable economic attribution shared by source events and conserved parts.
/// An unspecified owner follows the runtime header or the physical endpoints.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Attribution {
    pub owner: Sym,
    pub purpose: Sym,
    pub object: Sym,
    pub payee: Sym,
    pub description: Sym,
}
impl Attribution {
    /// Borrow the meaning of this canonical source's purpose. The origin is
    /// source metadata; ordinary postings/claims deliberately do not own it.
    pub fn purposed(self, provenance: crate::PurposeFrom) -> Option<crate::Purposed> {
        (self.purpose != Sym(0)).then_some(crate::Purposed {
            purpose: self.purpose,
            object: self.object,
            provenance,
        })
    }
    pub fn with_owner(self, owner: Sym) -> Self {
        Self { owner, ..self }
    }
}
#[derive(Clone, Debug)]
pub struct Event {
    pub day: Day,
    pub action: Action,
    pub from: Sym,
    pub to: Sym,
    pub quantity: Option<Quantity>,
    pub received: Option<Quantity>,
    pub price: Option<Quantity>,
    pub basis: Option<Quantity>,
    pub acquired: Option<Day>,
    pub attribution: Attribution,
    pub purpose_from: crate::PurposeFrom,
    pub tie: Sym,
    pub codes: Codes,
    pub mode: Mode,
    pub due: Option<Day>,
    pub covers: Option<(Day, Day)>,
    pub selector: Sym,
    pub location: Location,
    pub anchor: Anchor,
    pub source: crate::provenance::SourceUse,
    pub cause: Option<Anchor>,
    pub exchange: ExchangeKind,
    pub gap: Gap,
    pub unknown: Unknown,
    pub reversal: bool,
    pub waived: bool,
    pub period_end: bool,
}
impl Event {
    pub(crate) fn establishes_observation(&self) -> bool {
        matches!(
            self.action,
            Action::Opening
                | Action::Acquire
                | Action::Transfer
                | Action::Compound(_)
                | Action::Exchange
                | Action::Assert
                | Action::Keep
                | Action::Claim
                | Action::ClaimItems(_)
        )
    }

    pub fn at(day: Day, from: Sym, action: Action, location: Location, anchor: Anchor) -> Self {
        Self {
            day,
            action,
            from,
            to: Sym(0),
            quantity: None,
            received: None,
            price: None,
            basis: None,
            acquired: None,
            attribution: Attribution::default(),
            purpose_from: crate::PurposeFrom::Written,
            tie: Sym(0),
            codes: Codes::default(),
            mode: Mode::Posted,
            due: None,
            covers: None,
            selector: Sym(0),
            location,
            anchor,
            source: Default::default(),
            cause: None,
            exchange: ExchangeKind::Sell,
            gap: Gap::Refused,
            unknown: Unknown::default(),
            reversal: false,
            waived: false,
            period_end: false,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Cadence {
    Days(u32),
    Months(u32),
    TwiceMonthly,
}
impl Cadence {
    /// Seek from the original anchor; month-end clamping never shifts later bases.
    fn seek(self, anchor: Day, from: Day) -> Option<Day> {
        let from = from.max(anchor);
        let months = match self {
            Self::Days(0) => return None,
            Self::Days(step) => {
                let elapsed = i64::from(from.days_since(anchor));
                let step = i64::from(step);
                return anchor.add_days((elapsed + step - 1) / step * step);
            }
            Self::Months(step) => i64::from(step.max(1)),
            Self::TwiceMonthly => 1,
        };
        let elapsed = i64::from(from.year() - anchor.year()) * 12 + i64::from(from.month())
            - i64::from(anchor.month());
        let count = (elapsed + months - 1) / months;
        let at = |count| anchor.add_months(i32::try_from(count * months).ok()?);
        let day = at(count)?;
        if day < from { at(count + 1) } else { Some(day) }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Landing {
    Day(u8),
    Annual { month: u8, day: u8 },
    Weekday(u8),
}
impl Landing {
    pub fn parse(text: &str) -> Option<Self> {
        if text == "last" {
            return Some(Self::Day(0));
        }
        if let Ok(day @ 1..=31) = text.parse() {
            return Some(Self::Day(day));
        }
        if let Some((month, day)) = text.split_once('-') {
            let (month, day) = (month.parse().ok()?, day.parse().ok()?);
            Day::ymd(2000, month, day)?;
            return Some(Self::Annual { month, day });
        }
        [
            "monday",
            "tuesday",
            "wednesday",
            "thursday",
            "friday",
            "saturday",
            "sunday",
        ]
        .iter()
        .position(|&day| day == text)
        .map(|day| Self::Weekday(day as u8))
    }
    pub fn order(self) -> (u8, u8) {
        match self {
            Self::Day(day) => (0, if day == 0 { 32 } else { day }),
            Self::Annual { month, day } => (month, day),
            Self::Weekday(day) => (0, day),
        }
    }
    fn land(self, base: Day) -> Option<Day> {
        let (month, raw) = match self {
            Self::Day(day) => (base.month(), day),
            Self::Annual { month, day } => (month, day),
            Self::Weekday(weekday) => {
                let offset = (i32::from(weekday) - i32::from(base.weekday())).rem_euclid(7);
                return base.add_days(i64::from(offset));
            }
        };
        let last = DayRange::month(Day::ymd(base.year(), month, 1)?)
            .bounds()
            .1
            .day();
        Day::ymd(
            base.year(),
            month,
            if raw == 0 { last } else { raw.min(last) },
        )
    }
    /// Every cadence base in this interval maps to the same due day.
    fn preimage(self, due: Day) -> DayRange {
        match self {
            Self::Day(_) => DayRange::month(due),
            Self::Annual { .. } => DayRange::year(due),
            Self::Weekday(_) => DayRange::week_ending(due),
        }
    }
    fn next_due(self, cadence: Cadence, anchor: Day, from: Day) -> Option<Day> {
        let mut due = self.land(from)?;
        if due < from {
            // The next bucket starts past all duplicate cadence ticks for this due.
            due = self.land(self.preimage(due).bounds().1.add_days(1)?)?;
        }
        let base = cadence.seek(anchor, self.preimage(due).bounds().0)?;
        self.land(base).filter(|due| *due >= from)
    }
}
/// The same calendar iterator serves written contracts and inferred habits.
pub fn calendar_days(
    cadence: Cadence,
    on: &[Landing],
    anchor: Day,
    from: Day,
    until: Day,
) -> Occurrences<'_> {
    Occurrences::new(cadence, on, anchor, from, until)
}
#[derive(Clone)]
pub struct Occurrences<'a> {
    cadence: Cadence,
    on: &'a [Landing],
    anchor: Day,
    until: Day,
    next: Option<Day>,
}
impl<'a> Occurrences<'a> {
    fn new(cadence: Cadence, on: &'a [Landing], anchor: Day, from: Day, until: Day) -> Self {
        Self {
            cadence,
            on,
            anchor,
            until,
            next: Some(from.max(anchor)),
        }
    }
}
impl Iterator for Occurrences<'_> {
    type Item = Day;
    fn next(&mut self) -> Option<Day> {
        let from = self.next.filter(|from| *from <= self.until)?;
        let due = if self.on.is_empty() {
            self.cadence.seek(self.anchor, from)
        } else {
            self.on
                .iter()
                .filter_map(|landing| landing.next_due(self.cadence, self.anchor, from))
                .min()
        };
        let day = due.filter(|day| *day <= self.until)?;
        self.next = day.add_days(1);
        Some(day)
    }
}
#[derive(Clone, Debug)]
pub struct Loan {
    pub principal: Quantity,
    pub annual_rate: Money,
    pub payments: u32,
    pub originated: Day,
    pub recast: bool,
    pub reset: Option<LoanReset>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoanReset {
    pub every: CalendarSpan,
    pub from: Day,
    pub index: Sym,
    pub margin: Money,
    pub cap: Option<Money>,
    pub life: Option<Money>,
}
impl LoanReset {
    pub fn days(self) -> impl Iterator<Item = Day> {
        (0_i32..).map_while(move |number| {
            CalendarSpan {
                months: self.every.months.checked_mul(number)?,
                days: self.every.days.checked_mul(number)?,
            }
            .after(self.from)
        })
    }
    pub fn rate(self, initial: Money, previous: Money, index: Money) -> Option<Money> {
        let hold = |rate: Money, center: Money, limit: Option<Money>| {
            Some(match limit {
                Some(limit) => rate.clamp(center.checked_sub(limit)?, center.checked_add(limit)?),
                None => rate,
            })
        };
        hold(
            hold(index.checked_add(self.margin)?, previous, self.cap)?,
            initial,
            self.life,
        )
    }
}
impl Loan {
    pub(crate) fn period_rate(annual: Money, cadence: Cadence) -> Option<Money> {
        let (numerator, denominator) = match cadence {
            Cadence::Months(months) => (months, 12),
            Cadence::Days(days) => (days, 365),
            Cadence::TwiceMonthly => (1, 24),
        };
        annual
            .checked_mul(Money::from(numerator))?
            .checked_div(Money::from(denominator))
    }
    pub(crate) fn payment_count(term: CalendarSpan, cadence: Cadence) -> Option<u32> {
        let count = match cadence {
            Cadence::Months(months) => u32::try_from(term.months)
                .ok()?
                .checked_add(months.checked_sub(1)?)?
                .checked_div(months)?,
            Cadence::Days(days) => u32::try_from(term.days)
                .ok()?
                .checked_add(days.checked_sub(1)?)?
                .checked_div(days)?,
            Cadence::TwiceMonthly => u32::try_from(term.months).ok()?.checked_mul(2)?,
        };
        (1..=100_000).contains(&count).then_some(count)
    }
    pub fn rate_at(&self, book: &Book, name: Sym, day: Day) -> Money {
        match book.property_at(name, "at", day) {
            Some(PropertyRef::Value(value @ crate::expr::Value::Scalar(_))) => {
                value.decimal().unwrap_or(self.annual_rate)
            }
            _ => self.annual_rate,
        }
    }
}
#[derive(Clone, Debug)]
pub struct FiledLine {
    pub name: Sym,
    pub quantity: Quantity,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub struct Filed {
    pub day: Day,
    pub system: Sym,
    pub year: i32,
    pub owner: Sym,
    pub lines: Box<[FiledLine]>,
    pub anchor: Anchor,
    pub location: Location,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BudgetPeriod {
    Month,
    Year,
}
impl BudgetPeriod {
    pub fn window(self, day: Day) -> (Day, Day) {
        match self {
            Self::Month => crate::expr::ReadPeriod::Month.window(day),
            Self::Year => crate::expr::ReadPeriod::Year.window(day),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Allowance {
    Amount(Quantity),
    Share { rate: Money, purpose: Sym },
    Expression(ExprId),
}
#[derive(Clone, Copy, Debug)]
pub struct BudgetTerms {
    pub allowance: Allowance,
    pub period: BudgetPeriod,
    pub carries: bool,
}
#[derive(Clone, Debug)]
pub struct Budget {
    pub purpose: Sym,
    pub starts: Day,
    pub terms: crate::temporal::Temporal<BudgetTerms>,
    pub anchor: Anchor,
    pub location: Location,
    pub(crate) recurrence: Option<crate::budget::Plan>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Trigger {
    In,
    Out,
    Gain,
    Spend,
    Post,
    Month,
    Year,
    Always,
    Date(Day),
    By(ExprId),
}
#[derive(Clone, Copy, Debug)]
pub struct Closing {
    month: u8,
    day: u8,
}
impl Closing {
    pub fn parse(text: &str) -> Option<Self> {
        let (month, day) = text.split_once('-')?;
        let closing = Self {
            month: month.parse().ok()?,
            day: day.parse().ok()?,
        };
        Day::ymd(2000, closing.month, closing.day)?;
        Some(closing)
    }
    pub fn after_year(self, year: i32) -> Option<Day> {
        let year = year.checked_add(1)?;
        Day::ymd(year, self.month, self.day).or_else(|| Day::ymd(year, self.month, 28))
    }
}
#[derive(Clone, Debug)]
pub struct Rule {
    pub scope: Sym,
    pub anchor: Anchor,
    pub name: Sym,
    pub subject: Sym,
    pub trigger: Trigger,
    pub closing: Option<Closing>,
    pub(crate) steps: std::ops::Range<usize>,
    pub location: Location,
}
impl Rule {
    /// Borrow this compiled rule's instructions from their primary arena.
    pub fn steps<'a>(&self, book: &'a Book) -> &'a [RuleStep] {
        &book.steps[self.steps.clone()]
    }
    pub fn step_id(&self, offset: usize) -> Option<crate::RuleStepId> {
        (offset < self.steps.len())
            .then(|| crate::RuleStepId::new(self.steps.start + offset).ok())
            .flatten()
    }
}

#[derive(Clone, Debug)]
pub struct RuleStep {
    pub kind: Instruction,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub enum Instruction {
    When {
        test: ExprId,
        unless: bool,
    },
    Let {
        name: Sym,
        expression: ExprId,
    },
    Budget(u32),
    Check {
        test: ExprId,
        read_period: crate::expr::ReadPeriod,
        message: Option<Sym>,
        warning: bool,
        otherwise: std::ops::Range<usize>,
    },
    Count {
        expression: ExprId,
        name: Sym,
    },
    Owe {
        expression: ExprId,
        to: Sym,
        purpose: Sym,
        due: Option<ExprId>,
        penalty: bool,
    },
    Derive(DerivedFlow),
    Consume(ExprId),
    Carry {
        expression: ExprId,
        unit: ExprId,
        within: CalendarSpan,
    },
}
impl Instruction {
    /// One expression traversal serves compilation and legal dependency order.
    pub fn expressions(&self) -> impl Iterator<Item = ExprId> {
        match self {
            Self::When { test, .. } => [Some(*test), None],
            Self::Check { test, .. } => [Some(*test), None],
            Self::Budget(_) => [None, None],
            Self::Let { expression, .. }
            | Self::Count { expression, .. }
            | Self::Consume(expression) => [Some(*expression), None],
            Self::Owe {
                expression, due, ..
            } => [Some(*expression), *due],
            Self::Derive(flow) => [Some(flow.amount), None],
            Self::Carry {
                expression, unit, ..
            } => [Some(*expression), Some(*unit)],
        }
        .into_iter()
        .flatten()
    }
}
#[derive(Clone, Debug)]
pub struct DerivedFlow {
    pub from: DerivedEnd,
    pub to: DerivedEnd,
    pub amount: ExprId,
    pub purpose: Sym,
    pub object: Sym,
    pub location: Location,
}
/// A derived movement inherits canonical parent ends or resolves an authored name.
#[derive(Clone, Copy, Debug)]
pub enum DerivedEnd {
    ParentFrom,
    ParentTo,
    Named(Sym),
}
/// Whether lookup keys begin with a date/year or directly with exact names.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParameterShape {
    Dated,
    Undated,
}
impl ParameterShape {
    pub const fn timed(self) -> bool {
        matches!(self, Self::Dated)
    }
    pub const fn is_time_key(self, index: usize) -> bool {
        self.timed() && index == 0
    }
    /// Separate the temporal argument from the exact name tuple once, using
    /// the declaration's validated shape. Empty dated calls use their context.
    pub fn arguments(
        self,
        args: &[crate::expr::Value],
        context: Day,
    ) -> Result<(Day, &[crate::expr::Value]), crate::expr::Error> {
        use crate::expr::{Error, Value};
        if !self.timed() {
            return Ok((context, args));
        }
        let day = match args.first() {
            Some(Value::Date(day)) => *day,
            Some(value) => Day::ymd(
                i32::try_from(value.integer()?).map_err(|_| Error::Arithmetic)?,
                1,
                1,
            )
            .ok_or(Error::Arithmetic)?,
            None => context,
        };
        Ok((day, args.get(1..).unwrap_or_default()))
    }
}
pub type ParameterVersions = Vec<(Option<Day>, u32)>;
#[derive(Clone, Debug)]
pub struct Parameter {
    pub name: Sym,
    pub dimension: Option<crate::dimension::Dim<Sym>>,
    pub rows: Vec<ParameterValue>,
    pub shape: ParameterShape,
    /// Exact name keys select a day-sorted version run. Equal days retain
    /// source order, so a later restatement replaces the earlier value.
    pub variants: BTreeMap<Box<[Sym]>, ParameterVersions>,
    pub location: Location,
}
impl Parameter {
    pub fn changes(&self) -> impl Iterator<Item = Day> + '_ {
        self.variants.values().flatten().filter_map(|entry| entry.0)
    }
    pub fn row_at(&self, day: Day, keys: &[Sym]) -> Option<(u32, &ParameterValue)> {
        let versions = self.variants.get(keys)?;
        let selected = versions
            .partition_point(|version| version.0.is_none_or(|since| since <= day))
            .checked_sub(1)?;
        let row = versions[selected].1;
        Some((row, &self.rows[row as usize]))
    }
}
/// A view of a declaration already owned by the book. Parameters and ordinary
/// values have distinct bindings even when their interned spellings coincide.
#[derive(Clone, Copy, Debug)]
pub enum Declaration<'a> {
    Definition(&'a Definition),
    Parameter(&'a Parameter),
    Input(InputId, &'a Input),
}
impl Declaration<'_> {
    pub fn binding(self) -> Binding {
        match self {
            Self::Definition(d) => Binding::Global(d.name),
            Self::Parameter(p) => Binding::Parameter(p.name),
            Self::Input(id, _) => Binding::Input(id),
        }
    }
    pub fn name(self) -> Sym {
        match self {
            Self::Definition(d) => d.name,
            Self::Parameter(p) => p.name,
            Self::Input(_, i) => i.name,
        }
    }
    pub fn location(self) -> Location {
        match self {
            Self::Definition(d) => d.location,
            Self::Parameter(p) => p.location,
            Self::Input(_, i) => i.location,
        }
    }
    pub fn is_authored(self) -> bool {
        match self {
            Self::Definition(d) => d.anchor != Anchor::default(),
            Self::Parameter(_) | Self::Input(..) => true,
        }
    }
    pub fn identifier(self, book: &Book) -> Option<Location> {
        let location = self.location();
        if matches!(self, Self::Input(..)) {
            return Some(location);
        }
        let source = book.source(location.file)?;
        let doc = source.document();
        let node = doc
            .nodes
            .partition_point(|node| node.span.start <= location.span.start)
            .checked_sub(1)?;
        if doc.nodes[node].span == location.span {
            Some(Location {
                file: location.file,
                span: doc.words(node).get(1)?.span,
            })
        } else {
            let token = doc
                .lexemes
                .partition_point(|token| token.span.start < location.span.start);
            (doc.tokens().get(token)?.span == location.span).then_some(location)
        }
    }
}
#[derive(Clone, Debug)]
pub enum ParameterValue {
    Scalar(Term),
    Schedule(Schedule),
}
pub use crate::schedule::Schedule;
#[derive(Clone, Debug)]
pub struct SourceFormat {
    pub name: Sym,
    pub fields: BTreeMap<String, String>,
    pub categories: Vec<(String, Sym)>,
    pub inline: Option<Box<SourceFormat>>,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub enum CodeScope {
    Kind(Sym),
    Place(Sym),
    PlacesGlob(String),
}
#[derive(Clone, Debug)]
pub struct CodeRule {
    pub known_as: Vec<crate::pattern::PatternId>,
    pub on: Vec<CodeScope>,
    /// The complete authored glob list; its words borrow the source owner.
    pub location: Location,
}
impl CodeRule {
    pub fn patterns<'a>(&self, book: &'a Book) -> std::str::SplitWhitespace<'a> {
        book.sources[self.location.file as usize].text()[self.location.span.range()]
            .split_whitespace()
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ReferenceKind {
    Declaration,
    Use,
    Qualifier,
    ImplicitKind,
    ImplicitParty,
    Local,
    Parameter,
    Input,
    Literal,
    LateBound,
    Unresolved,
}
impl ReferenceKind {
    pub const fn is_declaration(self) -> bool {
        matches!(self, Self::Declaration)
    }
    pub const fn is_symbol(self) -> bool {
        matches!(
            self,
            Self::Declaration
                | Self::Use
                | Self::Qualifier
                | Self::ImplicitKind
                | Self::ImplicitParty
        )
    }
    pub const fn is_cursor(self) -> bool {
        !matches!(self, Self::ImplicitKind | Self::ImplicitParty)
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LocalOrigin {
    pub file: u32,
    pub declaration: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum Binding {
    Global(Sym),
    Local(LocalOrigin),
    Parameter(Sym),
    Input(InputId),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReferenceTarget {
    InputDeclaration(InputId),
    InputUse(InputId),
    ParameterDeclaration(Sym),
    ParameterUse(Sym),
    ParameterLateBound,
    ParameterUnresolved,
    Declaration(Sym),
    Use(Sym),
    Qualifier(Sym),
    ImplicitKind(Sym),
    ImplicitParty(Sym),
    /// A law local belongs to the occurrence's file. The payload selects the
    /// declaration name's byte start; an initializer still sees earlier lets.
    LocalDeclaration(u32),
    LocalUse(u32),
    Literal,
    LateBound(Sym),
    Unresolved(Sym),
}
#[derive(Clone, Copy, Debug)]
pub struct Reference {
    pub target: ReferenceTarget,
    pub location: Location,
}
impl Reference {
    /// The global symbol, if any. Use binding() for local and parameter identity.
    pub fn symbol(&self) -> Option<Sym> {
        use ReferenceTarget::*;
        match self.target {
            Declaration(name) | Use(name) | Qualifier(name) | ImplicitKind(name)
            | ImplicitParty(name) | LateBound(name) | Unresolved(name) => Some(name),
            _ => None,
        }
    }
    pub fn kind(&self) -> ReferenceKind {
        use ReferenceTarget::*;
        match self.target {
            Declaration(_) => ReferenceKind::Declaration,
            Use(_) => ReferenceKind::Use,
            ParameterDeclaration(_) | ParameterUse(_) => ReferenceKind::Parameter,
            InputDeclaration(_) | InputUse(_) => ReferenceKind::Input,
            Qualifier(_) => ReferenceKind::Qualifier,
            ImplicitKind(_) => ReferenceKind::ImplicitKind,
            ImplicitParty(_) => ReferenceKind::ImplicitParty,
            LocalDeclaration(_) | LocalUse(_) => ReferenceKind::Local,
            Literal => ReferenceKind::Literal,
            LateBound(_) | ParameterLateBound => ReferenceKind::LateBound,
            Unresolved(_) | ParameterUnresolved => ReferenceKind::Unresolved,
        }
    }
    pub fn is_declaration(&self) -> bool {
        matches!(
            self.target,
            ReferenceTarget::Declaration(_)
                | ReferenceTarget::LocalDeclaration(_)
                | ReferenceTarget::ParameterDeclaration(_)
                | ReferenceTarget::InputDeclaration(_)
        )
    }
    pub fn binding(&self) -> Option<Binding> {
        use ReferenceTarget::*;
        match self.target {
            ParameterDeclaration(name) | ParameterUse(name) => Some(Binding::Parameter(name)),
            InputDeclaration(id) | InputUse(id) => Some(Binding::Input(id)),
            Declaration(name) | Use(name) | Qualifier(name) | ImplicitKind(name)
            | ImplicitParty(name) => Some(Binding::Global(name)),
            LocalDeclaration(declaration) | LocalUse(declaration) => {
                Some(Binding::Local(LocalOrigin {
                    file: self.location.file,
                    declaration,
                }))
            }
            _ => None,
        }
    }
}
/// A changed term is elaborated once; ordinary numeric/date/name terms are Copy
/// values, while compound property expressions retain their compiled handle.
#[derive(Clone, Debug)]
pub enum Term {
    Value(crate::expr::Value),
    Expression(ExprId),
}
#[derive(Clone, Copy, Debug)]
pub enum PropertyRef {
    Value(crate::expr::Value),
    Expression(ExprId),
}
/// An effective property and the canonical source that supplied its value.
#[derive(Clone, Copy, Debug)]
pub struct PropertyView {
    pub value: PropertyRef,
    pub location: Location,
}
impl PropertyRef {
    fn inactive(self, book: &Book) -> bool {
        match self {
            Self::Value(crate::expr::Value::Bool(false)) => true,
            Self::Expression(id) => book.expression_text(id) == "false",
            _ => false,
        }
    }
    pub fn text(self, book: &Book) -> Option<&str> {
        match self {
            Self::Expression(id) => Some(book.expression_text(id)),
            Self::Value(
                crate::expr::Value::Name(name)
                | crate::expr::Value::Subject(name)
                | crate::expr::Value::Unit(name, _),
            ) => Some(book.text(name)),
            _ => None,
        }
    }
}
/// An owned, compiled source graph. Construct it with [`crate::compile`].
///
/// Collections are borrowed so source-site indexes and lazy source lookups keep
/// their canonical identities for the lifetime of the book, including its clones.
/// Recompile edited [`Source`] values to change the graph. Compile independent
/// query programs with [`crate::expr::Program::compile`] or
/// [`crate::expr::Expression::compile`].
///
/// Even an owned book cannot reorder its canonical events:
/// ```compile_fail,E0596
/// let mut book = axiom_kernel::compile(Vec::new());
/// book.events().swap(0, 1);
/// ```
/// Parts and their source metadata are also borrowed:
/// ```compile_fail,E0594
/// let mut book = axiom_kernel::compile(Vec::new());
/// book.parts()[0].source = None;
/// ```
/// Definitions cannot be replaced after dependent indexes are compiled:
/// ```compile_fail,E0596
/// let mut book = axiom_kernel::compile(Vec::new());
/// book.definitions().clear();
/// ```
/// Names cannot be interned into the compiled graph:
/// ```compile_fail,E0596
/// let mut book = axiom_kernel::compile(Vec::new());
/// book.names().intern("new-name");
/// ```
/// Source bytes remain consistent with compiled spans:
/// ```compile_fail,E0596
/// let mut book = axiom_kernel::compile(vec![axiom_kernel::Source::new("book.ax", "")]);
/// book.sources()[0].set_text("changed");
/// ```
/// Canonical storage cannot be replaced through fields:
/// ```compile_fail,E0616
/// let mut book = axiom_kernel::compile(Vec::new());
/// book.events = Vec::new();
/// ```
/// Expression handles belong to compilation, not a mutable public arena:
/// ```compile_fail,E0624
/// let mut book = axiom_kernel::compile(Vec::new());
/// book.store_expression(axiom_kernel::expr::Expression::compile("1 + 2"));
/// ```
/// Construction belongs to the compiler:
/// ```compile_fail,E0451
/// let book = axiom_kernel::Book { ..axiom_kernel::compile(Vec::new()) };
/// ```
#[derive(Debug, Clone)]
pub struct Book {
    pub(crate) address_names: crate::addresses::Index,
    pub(crate) sources: Vec<Source>,
    pub(crate) libraries: Vec<&'static Source>,
    pub(crate) scopes: Vec<Sym>,
    pub(crate) imports: BTreeMap<Sym, Vec<Sym>>,
    pub(crate) parameter_scope: BTreeMap<(Sym, Sym), Option<Sym>>,
    pub(crate) formats: BTreeMap<Sym, SourceFormat>,
    pub(crate) source_specs: BTreeMap<Sym, SourceFormat>,
    pub(crate) code_rules: Vec<CodeRule>,
    pub(crate) patterns: crate::pattern::Programs,
    pub(crate) names: Names,
    pub(crate) base: Sym,
    pub(crate) definitions: BTreeMap<Sym, Definition>,
    pub(crate) properties: Vec<PropertyRow>,
    pub(crate) commodities: BTreeMap<Sym, Commodity>,
    pub(crate) events: Vec<Event>,
    pub(crate) split_ratios: Vec<SplitRatio>,
    pub(crate) source_parts: std::ops::Range<u32>,
    pub(crate) source_index: std::sync::OnceLock<crate::provenance::SourceIndex>,
    pub(crate) against: Vec<crate::against::Against>,
    pub(crate) computed_amounts: Vec<ComputedAmount>,
    pub(crate) flows: Vec<crate::flow::Flow>,
    pub(crate) parts: Vec<crate::flow::Part>,
    pub(crate) promises: Contracts,
    pub(crate) loan_schedules: crate::ledger::LoanSchedules,
    pub(crate) budgets: Vec<Budget>,
    pub(crate) filed: Vec<Filed>,
    pub(crate) rules: Vec<Rule>,
    pub(crate) steps: Vec<RuleStep>,
    pub(crate) parameters: BTreeMap<Sym, Parameter>,
    pub(crate) references: Vec<Reference>,
    pub(crate) lexical_scopes: Vec<crate::lexical::LexicalScope>,
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) relaxed: bool,
    pub(crate) expressions: Vec<crate::expr::Record>,
    pub(crate) code: crate::expr::Arena,
    pub(crate) taxonomy: BTreeMap<Sym, std::ops::Range<u32>>,
    pub(crate) owners: BTreeSet<Sym>,
    pub(crate) ownership: crate::ownership::Ownership,
    pub(crate) residences: Vec<crate::governance::Residence>,
    pub(crate) governance: crate::governance::Index,
    pub(crate) terms: BTreeMap<(Sym, Sym), crate::temporal::Temporal<Term>>,
}
impl Book {
    pub fn sources(&self) -> &[Source] {
        &self.sources
    }
    pub fn libraries(&self) -> &[&'static Source] {
        &self.libraries
    }
    pub fn scopes(&self) -> &[Sym] {
        &self.scopes
    }
    pub fn imports(&self) -> &BTreeMap<Sym, Vec<Sym>> {
        &self.imports
    }
    pub fn parameter_scope(&self) -> &BTreeMap<(Sym, Sym), Option<Sym>> {
        &self.parameter_scope
    }
    pub fn formats(&self) -> &BTreeMap<Sym, SourceFormat> {
        &self.formats
    }
    pub fn source_specs(&self) -> &BTreeMap<Sym, SourceFormat> {
        &self.source_specs
    }
    pub fn code_rules(&self) -> &[CodeRule] {
        &self.code_rules
    }
    pub fn patterns(&self) -> &crate::pattern::Programs {
        &self.patterns
    }
    pub fn names(&self) -> &Names {
        &self.names
    }
    pub fn base(&self) -> Sym {
        self.base
    }
    pub fn definitions(&self) -> &BTreeMap<Sym, Definition> {
        &self.definitions
    }
    pub fn commodities(&self) -> &BTreeMap<Sym, Commodity> {
        &self.commodities
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn split_ratios(&self) -> &[SplitRatio] {
        &self.split_ratios
    }
    pub fn flows(&self) -> &[crate::flow::Flow] {
        &self.flows
    }
    pub fn parts(&self) -> &[crate::flow::Part] {
        &self.parts
    }
    pub fn promises(&self) -> &Contracts {
        &self.promises
    }
    pub fn budgets(&self) -> &[Budget] {
        &self.budgets
    }
    pub fn filed(&self) -> &[Filed] {
        &self.filed
    }
    /// All canonical instructions, in rule/source order.
    pub fn steps(&self) -> &[RuleStep] {
        &self.steps
    }
    /// Resolve one canonical instruction together with its owning rule.
    pub fn step(&self, id: crate::RuleStepId) -> Option<(&Rule, &RuleStep)> {
        let rule = self.step_rule(id)?;
        Some((self.rules.get(rule)?, self.steps.get(id.index())?))
    }
    pub(crate) fn step_rule(&self, id: crate::RuleStepId) -> Option<usize> {
        self.steps.get(id.index())?;
        let rule = self
            .rules
            .partition_point(|rule| rule.steps.start <= id.index())
            .checked_sub(1)?;
        self.rules[rule].steps.contains(&id.index()).then_some(rule)
    }
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }
    pub fn parameters(&self) -> &BTreeMap<Sym, Parameter> {
        &self.parameters
    }
    pub fn references(&self) -> &[Reference] {
        &self.references
    }
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
    pub fn relaxed(&self) -> bool {
        self.relaxed
    }
    pub fn expressions(
        &self,
    ) -> impl ExactSizeIterator<Item = crate::expr::ExpressionView<'_>> + DoubleEndedIterator {
        self.expressions
            .iter()
            .map(|record| record.view(&self.code, &self.sources, &self.libraries))
    }
    /// Preorder intervals for inheritance. Within a tree, children follow
    /// builtin, imported and project declaration order.
    pub fn taxonomy(&self) -> &BTreeMap<Sym, std::ops::Range<u32>> {
        &self.taxonomy
    }
    pub fn owners(&self) -> &BTreeSet<Sym> {
        &self.owners
    }
    pub fn ownership(&self) -> &crate::ownership::Ownership {
        &self.ownership
    }
    pub fn residences(&self) -> &[crate::governance::Residence] {
        &self.residences
    }
    pub fn governance(&self) -> &crate::governance::Index {
        &self.governance
    }
    pub fn terms(&self) -> &BTreeMap<(Sym, Sym), crate::temporal::Temporal<Term>> {
        &self.terms
    }

    pub(crate) fn computed_amounts(&self, anchor: Anchor) -> &[ComputedAmount] {
        let start = self
            .computed_amounts
            .partition_point(|value| value.anchor < anchor);
        let rest = &self.computed_amounts[start..];
        &rest[..rest.partition_point(|value| value.anchor == anchor)]
    }
    pub fn reference_at(&self, file: u32, offset: u32) -> Option<&Reference> {
        self.references
            .iter()
            .filter(|reference| {
                reference.kind().is_cursor()
                    && reference.location.file == file
                    && reference.location.span.contains(offset)
            })
            .min_by_key(|reference| reference.location.span.end - reference.location.span.start)
    }
    /// Authored motions carrying an exact fact/code label, as used by Why.
    pub fn code_events(&self, code: Sym) -> impl Iterator<Item = &Event> {
        self.events
            .iter()
            .filter(move |event| event.codes.contains(&code))
    }
    pub fn references_to(&self, binding: Binding) -> impl Iterator<Item = &Reference> {
        self.references
            .iter()
            .filter(move |r| r.binding() == Some(binding))
    }
    /// Borrow the existing canonical declaration; no second symbol store is built.
    pub fn declaration(&self, binding: Binding) -> Option<Declaration<'_>> {
        match binding {
            Binding::Global(name) => self.definitions.get(&name).map(Declaration::Definition),
            Binding::Parameter(name) => self.parameters.get(&name).map(Declaration::Parameter),
            Binding::Local(_) => None,
            Binding::Input(id) => self
                .promises
                .inputs
                .get(id.index())
                .map(|i| Declaration::Input(id, i)),
        }
    }
    pub fn declarations(&self) -> impl Iterator<Item = Declaration<'_>> {
        self.definitions
            .values()
            .map(Declaration::Definition)
            .chain(self.parameters.values().map(Declaration::Parameter))
            .chain(
                self.promises
                    .inputs
                    .iter()
                    .enumerate()
                    .map(|(i, v)| Declaration::Input(InputId(i as u32), v)),
            )
            .filter(|declaration| declaration.is_authored())
    }
    pub fn binding_declaration(&self, binding: Binding) -> Option<Location> {
        if let Binding::Local(_) = binding {
            return self
                .references_to(binding)
                .find(|r| r.is_declaration())
                .map(|r| r.location);
        }
        self.declaration(binding)
            .filter(|d| d.is_authored())
            .map(|d| d.location())
    }
    /// Systems have their own declared module namespace, independent of values.
    pub(crate) fn system_named(&self, text: &str) -> Option<Sym> {
        self.scopes
            .iter()
            .copied()
            .find(|&system| self.text(system).strip_prefix("@system/") == Some(text))
    }
    /// Find a table in the caller's scope. Absence is ordinary; imported
    /// ambiguity remains an error even when a global spelling also exists.
    pub fn find_parameter(
        &self,
        scope: Sym,
        name: &str,
    ) -> Result<Option<&Parameter>, crate::expr::Error> {
        let Some(plain) = self.names.get(name) else {
            return Ok(None);
        };
        let sym = match self.parameter_scope.get(&(scope, plain)) {
            Some(Some(name)) => *name,
            Some(None) => {
                return Err(crate::expr::Error::Type(
                    "parameter name is ambiguous between imported systems",
                ));
            }
            None => plain,
        };
        Ok(self.parameters.get(&sym))
    }
    /// Resolve a requested table, preserving the authored spelling on a miss.
    pub fn parameter_in(&self, scope: Sym, name: &str) -> Result<&Parameter, crate::expr::Error> {
        self.find_parameter(scope, name)?
            .ok_or_else(|| crate::expr::Error::Unknown(name.into()))
    }
    /// A literal key belongs to the scope-selected table. A call position
    /// additionally excludes the temporal slot; bare value admission has none.
    pub(crate) fn parameter_word(
        &self,
        scope: Sym,
        callee: &str,
        index: Option<usize>,
        word: &str,
    ) -> Option<Sym> {
        let parameter = self.find_parameter(scope, callee).ok()??;
        if index.is_some_and(|index| parameter.shape.is_time_key(index)) {
            return None;
        }
        let word = self.names.get_in(Namespace::Value, word)?;
        parameter
            .variants
            .keys()
            .any(|keys| keys.contains(&word))
            .then_some(word)
    }
    /// Resolve a written call through its canonical reference, or its surviving
    /// law/source occasion while an editor is completing the arguments.
    pub fn parameter_at(&self, at: Location) -> Option<&Parameter> {
        if let Some(reference) = self.reference_at(at.file, at.span.start) {
            match reference.target {
                ReferenceTarget::ParameterDeclaration(name)
                | ReferenceTarget::ParameterUse(name) => return self.parameters.get(&name),
                ReferenceTarget::ParameterLateBound | ReferenceTarget::ParameterUnresolved => {
                    return None;
                }
                _ => {}
            }
        }
        let source = self.source(at.file)?;
        let name = source.text().get(at.span.range())?;
        let doc = source.document();
        let mut node = doc
            .nodes
            .partition_point(|node| node.span.start <= at.span.start)
            .checked_sub(1)?;
        loop {
            let start = doc.nodes[node].span.start;
            if let Some(rule) = self
                .rules
                .iter()
                .find(|rule| rule.location.file == at.file && rule.location.span.start == start)
            {
                return self.find_parameter(rule.scope, name).ok().flatten();
            }
            if self
                .events
                .iter()
                .any(|event| event.location.file == at.file && event.location.span.start == start)
            {
                return self
                    .find_parameter(*self.scopes.get(at.file as usize)?, name)
                    .ok()
                    .flatten();
            }
            node = doc.nodes[node].parent_index()?;
        }
    }
    pub(crate) fn bound_name(&self, text: &str, day: Option<Day>) -> Result<Option<Sym>, Code> {
        self.address_names.bound(&self.names, text, day)
    }
    /// Resolve a constant in an expression after its lexical and contextual names.
    /// Endpoint grammar keeps its separate value/address resolution boundary.
    pub fn constant_name(&self, text: &str, day: Option<Day>) -> Result<Option<Sym>, Code> {
        if let Some(kind) = self.names.get_in(Namespace::Kind, text)
            && self.definitions.contains_key(&kind)
        {
            return Ok(Some(kind));
        }
        Ok(self
            .bound_name(text, day)?
            .filter(|name| self.definitions.contains_key(name) || text.starts_with('^')))
    }

    /// Bind a new input such as a query target once, before evaluating its rows.
    pub fn resolve_name(&self, text: &str, day: Option<Day>) -> Result<Option<Sym>, Code> {
        self.address_names.resolve(self, text, day)
    }
    pub fn loan_schedule(&self, contract: Sym) -> Option<crate::ledger::LoanSchedule<'_>> {
        let index = self.promises.index_of(contract)?;
        self.promises[index].loan.as_ref()?;
        Some(self.loan_schedules.get(index))
    }
    pub(crate) fn store_expression(
        &mut self,
        source: crate::expr::ExpressionSource,
        text: &str,
        code: Result<crate::expr::Parsed, crate::expr::Error>,
    ) -> ExprId {
        let id = ExprId(u32::try_from(self.expressions.len()).expect("expression arena exhausted"));
        if let Ok(parsed) = &code {
            self.code.bind(parsed, text, &mut self.names);
        }
        self.expressions.push(crate::expr::Record { source, code });
        id
    }
    pub fn expression(&self, id: ExprId) -> crate::expr::ExpressionView<'_> {
        self.expressions[id.0 as usize].view(&self.code, &self.sources, &self.libraries)
    }
    pub(crate) fn arguments(
        &self,
        id: ExprId,
    ) -> Result<crate::expr::Arguments<'_>, &crate::expr::Error> {
        self.expressions[id.0 as usize].arguments(&self.code, &self.sources, &self.libraries)
    }
    pub fn expression_text(&self, id: ExprId) -> &str {
        self.expressions[id.0 as usize]
            .source
            .text(&self.code, &self.sources, &self.libraries)
    }

    pub fn source(&self, file: u32) -> Option<&Source> {
        let file = file as usize;
        self.sources.get(file).or_else(|| {
            self.libraries
                .get(file.checked_sub(self.sources.len())?)
                .copied()
        })
    }
    pub fn all_sources(&self) -> impl Iterator<Item = &Source> {
        self.sources.iter().chain(self.libraries.iter().copied())
    }
    pub fn text(&self, name: Sym) -> &str {
        self.names.text(name)
    }
    /// A scalar property's source. Repeating slots are read with `filling_at`.
    pub fn property(&self, name: Sym, key: &str) -> Option<&str> {
        self.property_record(name, self.names.get(key)?)
            .map(|property| self.expression_text(property.value))
    }
    /// Written records belonging to this declaration, in property-key order.
    pub fn properties(
        &self,
        name: Sym,
    ) -> impl DoubleEndedIterator<Item = (Sym, &Property)> + ExactSizeIterator + Clone {
        self.definitions
            .get(&name)
            .map_or(&[][..], |definition| {
                definition.property_rows(&self.properties)
            })
            .iter()
            .map(|row| (row.key, &row.record))
    }
    /// Borrow an own record without following inheritance or dated amendments.
    pub fn own_property(&self, name: Sym, key: Sym) -> Option<&Property> {
        self.definitions
            .get(&name)?
            .own_property(&self.properties, key)
    }
    pub(crate) fn push_property(&mut self, subject: Sym, key: Sym, record: Property) {
        self.properties.push(PropertyRow {
            subject,
            key,
            record,
        });
    }
    /// Compiler writes batch before readers resume. Ranges index these same rows.
    pub(crate) fn normalize_properties(&mut self) {
        let mut rows = std::mem::take(&mut self.properties);
        rows.sort_by_key(|row| (row.subject, row.key));
        rows.dedup_by(|later, earlier| {
            if later.subject == earlier.subject
                && later.key == earlier.key
                && !crate::schema::slot(self, earlier.subject, earlier.key)
                    .is_some_and(|slot| slot.cardinality.repeating())
            {
                std::mem::swap(later, earlier);
                true
            } else {
                false
            }
        });
        self.properties = rows;
        let mut at = 0;
        for (&name, definition) in &mut self.definitions {
            let start = at;
            while self
                .properties
                .get(at)
                .is_some_and(|row| row.subject == name)
            {
                at += 1;
            }
            definition.properties = u32::try_from(start).expect("property row limit")
                ..u32::try_from(at).expect("property row limit");
        }
        assert_eq!(at, self.properties.len(), "property without a definition");
    }
    pub(crate) fn property_records(&self, name: Sym, key: Sym) -> Option<&[PropertyRow]> {
        let mut current = name;
        for _ in 0..=self.definitions.len() {
            let definition = self.definitions.get(&current)?;
            let rows = definition.own_property_rows(&self.properties, key);
            if !rows.is_empty() {
                return Some(rows);
            }
            if definition.kind == current || definition.kind == Sym(0) {
                break;
            }
            current = definition.kind;
        }
        None
    }
    pub(crate) fn property_record(&self, name: Sym, key: Sym) -> Option<&Property> {
        // A repeating slot has a row run, not a representative scalar record.
        if crate::schema::slot(self, name, key).is_some_and(|slot| slot.cardinality.repeating()) {
            return None;
        }
        self.property_records(name, key)?
            .last()
            .map(|row| &row.record)
    }
    pub fn property_at(&self, name: Sym, key: &str, day: Day) -> Option<PropertyRef> {
        self.property_at_source(name, key, day)
            .map(|property| property.value)
    }
    /// Borrow the same dated winner with its declaration or amendment source.
    pub fn property_at_source(&self, name: Sym, key: &str, day: Day) -> Option<PropertyView> {
        let key = self.names.get(key)?;
        if crate::schema::slot(self, name, key).is_some_and(|slot| slot.cardinality.repeating()) {
            return None;
        }
        self.property_run(name, Some(key), day).1
    }
    pub(crate) fn property_expression(
        &self,
        subject: Sym,
        key: Sym,
        id: ExprId,
        day: Day,
    ) -> PropertyRef {
        let literal = crate::schema::slot(self, subject, key)
            .filter(|slot| !slot.cardinality.repeating())
            .and_then(|slot| {
                let arguments = self.arguments(id).ok()?;
                if arguments.len() != 1 {
                    return None;
                }
                let word = arguments.get(0)?.atom_name()?;
                crate::schema::literal(self, &slot.range, word).or_else(|| match &slot.range {
                    crate::schema::Range::Kinds(kinds)
                        if kinds.iter().all(|&kind| self.is_a(kind, "entity")) =>
                    {
                        self.bound_name(word, Some(day))
                            .ok()
                            .flatten()
                            .map(crate::expr::Value::Name)
                    }
                    _ => None,
                })
            });
        literal.map_or(PropertyRef::Expression(id), PropertyRef::Value)
    }
    fn property_run(&self, name: Sym, key: Option<Sym>, day: Day) -> (Day, Option<PropertyView>) {
        let Some(key) = key else {
            return (Day::MAX, None);
        };
        let mut through = Day::MAX;
        let mut current = name;
        for _ in 0..=self.definitions.len() {
            if let Some(field) = self.terms.get(&(current, key)) {
                let (end, value) = field.run_at(day);
                through = through.min(end);
                if let Some(layer) = value {
                    return (
                        through,
                        Some(PropertyView {
                            value: match &layer.value {
                                Term::Value(value) => PropertyRef::Value(*value),
                                Term::Expression(id) => {
                                    self.property_expression(current, key, *id, day)
                                }
                            },
                            location: layer.location,
                        }),
                    );
                }
            }
            let Some(definition) = self.definitions.get(&current) else {
                break;
            };
            if let Some(property) = definition.own_property(&self.properties, key) {
                return (
                    through,
                    Some(PropertyView {
                        value: self.property_expression(current, key, property.value, day),
                        location: property.location,
                    }),
                );
            }

            if definition.kind == current || definition.kind == Sym(0) {
                break;
            }
            current = definition.kind;
        }
        (through, None)
    }
    /// Effective constant runs across inherited and local terms. Hidden parent
    /// changes do not split a run; a future local override still bounds a gap.
    pub fn property_segments<'a>(
        &'a self,
        name: Sym,
        key: &str,
        from: Day,
        until: Day,
    ) -> impl Iterator<Item = (Day, Day, Option<PropertyRef>)> + Clone + 'a {
        let key = self.names.get(key).filter(|key| {
            !crate::schema::slot(self, name, *key).is_some_and(|slot| slot.cardinality.repeating())
        });
        let mut next = Some(from).filter(|day| *day <= until);
        std::iter::from_fn(move || {
            let from = next?;
            let (through, value) = self.property_run(name, key, from);
            let through = through.min(until);
            next = through.add_days(1).filter(|day| *day <= until);
            Some((from, through, value.map(|property| property.value)))
        })
    }
    pub fn active_at(&self, subject: Sym, day: Day) -> bool {
        !self
            .property_at(subject, "active", day)
            .is_some_and(|value| value.inactive(self))
    }
    /// Temporal control facts do not establish the journal's observation window.
    pub fn observation_start(&self) -> Option<Day> {
        self.events
            .iter()
            .find(|event| event.establishes_observation())
            .map(|event| event.day)
    }
    pub fn is_a(&self, name: Sym, ancestor: &str) -> bool {
        if self.text(name) == ancestor {
            return true;
        }
        let space = if name.namespace() == Namespace::Purpose {
            Namespace::Purpose
        } else {
            Namespace::Kind
        };
        let target = self
            .names
            .get_in(space, ancestor)
            .or_else(|| self.names.get_in(Namespace::Kind, ancestor));
        target.is_some_and(|target| self.is_a_sym(name, target))
    }
    /// Membership in an already resolved kind or purpose, without spelling fallbacks.
    pub fn is_a_sym(&self, name: Sym, ancestor: Sym) -> bool {
        let Some(target) = self.taxonomy.get(&ancestor) else {
            return false;
        };
        let kind = self.definitions.get(&name).map(|d| {
            if matches!(d.sort, Sort::Kind | Sort::Purpose) {
                name
            } else {
                d.kind
            }
        });
        kind.and_then(|k| self.taxonomy.get(&k))
            .is_some_and(|r| target.contains(&r.start))
    }
    pub fn precision(&self, unit: Sym) -> u32 {
        self.commodities.get(&unit).map_or(2, |u| u.precision)
    }
    pub fn relief(&self, name: Sym) -> Relief {
        match self.property(name, "select") {
            Some("lifo") => Relief::Lifo,
            Some("hifo") => Relief::Hifo,
            Some("prorata") => Relief::ProRata,
            Some("exact") => Relief::Exact,
            _ => Relief::Fifo,
        }
    }
    pub fn is_claim(&self, name: Sym) -> bool {
        self.definitions
            .get(&name)
            .map_or_else(|| self.text(name) == "claim", |d| d.is_claim)
    }
    pub(crate) fn purpose_roots(&self, name: Sym) -> PurposeRoots {
        self.definitions.get(&name).map_or_else(
            || PurposeRoots::from_spelling(self.text(name)),
            |d| d.purposes,
        )
    }
    pub fn owner(&self, name: Sym) -> Sym {
        if self.owners.contains(&name) {
            return name;
        }
        self.names
            .get("owner")
            .and_then(|key| self.property_record(name, key))
            .and_then(|property| self.arguments(property.value).ok())
            .and_then(|arguments| arguments.get(0))
            .and_then(|argument| argument.atom_name())
            .and_then(|name| self.names.get_in(Namespace::Value, name))
            .unwrap_or_else(|| self.names.get_in(Namespace::Value, "me").unwrap())
    }
    pub(crate) fn flow_owner(&self, event: &Event) -> Sym {
        if self.owners.contains(&event.tie) {
            event.tie
        } else if self.owned(event.from) {
            self.owner(event.from)
        } else if self.owned(event.to) {
            self.owner(event.to)
        } else {
            self.names.get_in(Namespace::Value, "me").unwrap()
        }
    }
    /// A claim prefers the creditor's holding, then the debtor's. With neither
    /// holding, the named creditor owns the obligation without acquiring cash.
    pub(crate) fn claim_owner(&self, debtor: Sym, creditor: Sym) -> Sym {
        if self.owned(creditor) {
            self.owner(creditor)
        } else if self.owned(debtor) {
            self.owner(debtor)
        } else {
            creditor
        }
    }
    /// An entity names the physical account declared by `via`; its parcels stay
    /// in that account. Custody binds the declared fact, like the reference
    /// endpoint linker; dated property amendments do not relocate past/future flows.
    /// Names without a custody declaration remain counterparties.
    pub(crate) fn custody(&self, name: Sym) -> Result<Sym, Code> {
        if !self
            .definitions
            .get(&name)
            .is_some_and(|d| d.sort == Sort::Entity)
        {
            return Ok(name);
        }
        let Some(text) = self.property(name, "via") else {
            return Ok(name);
        };
        let account = self.resolve_name(text, None)?.ok_or(Code::UnknownName)?;
        if !self
            .definitions
            .get(&account)
            .is_some_and(|d| d.sort == Sort::Account)
        {
            return Err(Code::WrongKind);
        }
        Ok(account)
    }
    /// The executable view uses custody endpoints; the source anchor still names
    /// the authored event. The optional spender selects its parcels at the source.
    pub(crate) fn motion<'a>(
        &self,
        source: &'a Event,
    ) -> Result<(std::borrow::Cow<'a, Event>, Sym), Code> {
        let from = self.custody(source.from)?;
        let to = self.custody(source.to)?;
        let spender = if from != source.from {
            source.from
        } else {
            Sym(0)
        };
        let mut event = std::borrow::Cow::Borrowed(source);
        if from != source.from || to != source.to {
            let event = event.to_mut();
            event.from = from;
            event.to = to;
            event.attribution.owner = if self.owners.contains(&event.tie) {
                event.tie
            } else if self.owned(from) {
                self.owner(from)
            } else if self.owned(to) {
                self.owner(to)
            } else {
                event.attribution.owner
            };
        }
        Ok((event, spender))
    }
    pub fn owned(&self, name: Sym) -> bool {
        self.definitions
            .get(&name)
            .is_some_and(|d| matches!(d.sort, Sort::Account | Sort::Asset | Sort::Gauge))
            || self.is_loan(name)
            || self.owners.contains(&name)
    }
    pub fn is_asset(&self, name: Sym) -> bool {
        self.definitions
            .get(&name)
            .is_some_and(|definition| definition.sort == Sort::Asset)
    }
    pub fn is_loan(&self, name: Sym) -> bool {
        self.promises
            .get(name)
            .is_some_and(|promise| promise.loan.is_some())
    }
    pub fn is_debt(&self, name: Sym) -> bool {
        self.definitions.get(&name).map_or_else(
            || self.is_loan(name) || self.text(name) == "debt",
            |d| d.is_debt,
        )
    }
    pub fn revision(&self) -> String {
        let mut hash = blake3::Hasher::new();
        for source in &self.sources {
            hash.update(&(source.path.len() as u64).to_le_bytes());
            hash.update(source.path.as_bytes());
            hash.update(&(source.text().len() as u64).to_le_bytes());
            hash.update(source.text().as_bytes());
        }
        hash.finalize().to_hex().to_string()
    }
}

#[cfg(test)]
mod tests;
