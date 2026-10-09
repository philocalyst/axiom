//! What the journal records: flows grouped into transactions, balance
//! assertions, measures, settlement events, prices, and returns as filed.

use axiom_core::{Arena, Day, Days, Id, Loc, Qty, Ratio, Run, Sym};
use std::hash::{Hash, Hasher};

use crate::book::{
    Amount, Asset, Commodity, Contract, Entity, EventState, Kind, Place, Policy, Purpose, ScheduleKind, System, Text,
};
use crate::law::{Law, Node, NodeId, Subject};
use crate::split::{Expr, Made};

/// What a written contract occurrence changed of one template group, with the
/// template leg each written leg replaces. `None` marks a new leg appended to
/// the group. Keeping this match with the written lines lets materialization
/// preserve their resolved meaning without comparing flow ends again.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OccurrenceGroup {
    pub group: Made,
    /// Aligned with `group.legs`; indices refer to the template's legs.
    pub template_legs: Box<[Option<u32>]>,
}

impl std::ops::Deref for OccurrenceGroup {
    type Target = Made;

    fn deref(&self) -> &Self::Target {
        &self.group
    }
}

/// Value moving once, from one place to another. Balanced by construction.
#[derive(Clone, PartialEq, Debug)]
pub struct Flow {
    /// The day value moves: balances, relief and settlement follow it.
    pub day: Day,
    /// The period the flow belongs to: tallies, window totals, budgets and
    /// every report about a period follow it. `day..=day` unless the flow is
    /// spread (`DATE..DATE`) or says `for PERIOD`.
    pub recognized: Days,
    pub from: Id<Place>,
    pub to: Id<Place>,
    /// What leaves `from`.
    pub out: Amount,
    /// What arrives at `to`: the same as `out` for a transfer, another
    /// commodity for an exchange.
    pub arrive: Amount,
    pub mode: Mode,
    /// Whether the quantities are known yet, or still to be solved.
    pub infer: Infer,
    pub txn: Id<Txn>,
    pub payee: Option<Id<Entity>>,
    /// Who bears it, or earns it: tallies and budgets follow this. The owner
    /// of the flow's account ends by default; a share makes it another.
    pub owner: Id<Entity>,
    /// What it is for, and why the book thinks so.
    pub purpose: Option<Purposed>,
    /// `"food for the routine"`.
    pub description: Option<Text>,
    /// Written, an occurrence of a contract, or derived.
    pub origin: Origin,
    /// Lot selectors applied when relieving parcels at `from`.
    pub select: Run<Select>,
    /// The transaction header's codes. This is stored on the flow so forecast
    /// and derived flows retain metadata even when their transaction identity
    /// is synthetic.
    pub header_codes: Run<Sym>,
    /// Codes written on the leg or item. Transaction codes are shared by all
    /// its flows and are read through [`FlowRef::codes`].
    pub codes: Run<Sym>,
    /// The leg, or the header for a flow without legs.
    pub loc: Loc,
    /// The `!` that covers this flow: its leg's own, else the transaction's.
    /// Law violations it raises, priced ones included, are accepted and
    /// reported.
    pub waive: Option<Waive>,
    /// An id in the book's rare-detail pool; most flows say nothing here.
    pub detail: Option<Id<Detail>>,
}

impl Flow {
    pub fn is_exchange(&self) -> bool {
        self.out.unit != self.arrive.unit
    }

    /// The amount that moves at `end`: what leaves the `from` place, or arrives at `to`.
    pub fn amount_at(&self, end: End) -> Amount {
        match end {
            End::From => self.out,
            End::To => self.arrive,
        }
    }

    pub fn amount_at_mut(&mut self, end: End) -> &mut Amount {
        match end {
            End::From => &mut self.out,
            End::To => &mut self.arrive,
        }
    }

    /// The immutable pooled identity used to match selectors against source
    /// transaction and local codes, including after a flow is forecast.
    pub fn code_runs(&self) -> FlowCodes {
        FlowCodes { header: self.header_codes, local: self.codes }
    }
}

/// Two ranges in the book-wide code arena: transaction header first, then the
/// originating flow's own codes. Copying this value never copies code text.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub struct FlowCodes {
    pub header: Run<Sym>,
    pub local: Run<Sym>,
}

impl Hash for FlowCodes {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.header.start().hash(state);
        self.header.len().hash(state);
        self.local.start().hash(state);
        self.local.len().hash(state);
    }
}

/// A changed detail owned by an engine's runtime arena, such as a contract
/// occurrence's shifted due day or prorated basis.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct RuntimeDetail(pub Detail);

/// A forecast or derived flow and its optional runtime detail override. With
/// no override, its `Flow::detail` handle still names the source Book detail.
#[derive(Clone, PartialEq, Debug)]
pub struct RuntimeFlow {
    pub flow: Flow,
    pub detail: Option<Id<RuntimeDetail>>,
    /// Stable source-order index among this runtime transaction's flows.
    /// Unlike `RuntimeTxn`'s occurrence ordinal, this distinguishes grouped
    /// headers, legs, and items within one occurrence.
    pub ordinal: u32,
    /// Identity of the transaction in the runtime. `Flow::txn` is source
    /// metadata and is never used as a Book transaction index for a runtime
    /// flow.
    pub txn: RuntimeTxn,
}

impl RuntimeFlow {
    pub fn source_at(flow: Flow, ordinal: u32) -> RuntimeFlow {
        let txn =
            RuntimeTxn::journal(flow.txn).expect("a source flow must not carry the template transaction sentinel");
        RuntimeFlow { txn, flow, detail: None, ordinal }
    }
}

/// Transaction identity for a flow applied through the runtime interface.
///
/// Contract occurrence identity is stable whether or not a journal
/// transaction later keeps it. Its optional source transaction is provenance
/// only, not part of the key used to merge lots or deduplicate occurrences.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct JournalTxn(Id<Txn>);

impl JournalTxn {
    /// A source transaction may be wrapped only when it is a real journal
    /// transaction, never the template sentinel. This does not check Book bounds.
    pub fn new(txn: Id<Txn>) -> Option<JournalTxn> {
        (txn != TEMPLATE_TXN).then_some(JournalTxn(txn))
    }

    pub fn id(self) -> Id<Txn> {
        self.0
    }
}

#[derive(Clone, Copy, Debug)]
pub enum RuntimeTxn {
    /// A transaction recorded in the Book.
    Journal(JournalTxn),
    /// One occurrence from a contract schedule. The same key is shared by all
    /// grouped headers, legs, and items in that occurrence.
    ContractOccurrence {
        contract: Id<Contract>,
        schedule: ScheduleKind,
        day: Day,
        ordinal: u32,
        source: Option<JournalTxn>,
    },
    /// A balance-closing or other runtime adjustment with no journal source.
    /// It is local to a place and day, so it cannot masquerade as a Book ID.
    Adjustment { place: Id<Place>, day: Day },
    /// A flow a law derived from one that had posted: a transaction of its own, whose parcels and parts are its.
    Derived(Id<Offspring>),
}

impl RuntimeTxn {
    pub fn journal(txn: Id<Txn>) -> Option<RuntimeTxn> {
        JournalTxn::new(txn).map(RuntimeTxn::Journal)
    }

    pub fn contract_occurrence(
        contract: Id<Contract>,
        schedule: ScheduleKind,
        day: Day,
        ordinal: u32,
        source: Option<Id<Txn>>,
    ) -> RuntimeTxn {
        RuntimeTxn::ContractOccurrence { contract, schedule, day, ordinal, source: source.and_then(JournalTxn::new) }
    }

    /// The actual Book transaction that supplies source location/codes, if
    /// this runtime flow came from one.
    pub fn source_txn(self) -> Option<Id<Txn>> {
        match self {
            RuntimeTxn::Journal(txn) => Some(txn.id()),
            RuntimeTxn::ContractOccurrence { source, .. } => source.map(JournalTxn::id),
            RuntimeTxn::Adjustment { .. } | RuntimeTxn::Derived(_) => None,
        }
    }
}

impl PartialEq for RuntimeTxn {
    fn eq(&self, other: &Self) -> bool {
        match (*self, *other) {
            (RuntimeTxn::Journal(a), RuntimeTxn::Journal(b)) => a == b,
            (
                RuntimeTxn::ContractOccurrence { contract: ac, schedule: as_, day: ad, ordinal: ao, .. },
                RuntimeTxn::ContractOccurrence { contract: bc, schedule: bs, day: bd, ordinal: bo, .. },
            ) => (ac, as_, ad, ao) == (bc, bs, bd, bo),
            (RuntimeTxn::Adjustment { place: ap, day: ad }, RuntimeTxn::Adjustment { place: bp, day: bd }) => {
                (ap, ad) == (bp, bd)
            }
            (RuntimeTxn::Derived(a), RuntimeTxn::Derived(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for RuntimeTxn {}

impl Hash for RuntimeTxn {
    fn hash<H: Hasher>(&self, state: &mut H) {
        match *self {
            RuntimeTxn::Journal(txn) => {
                0u8.hash(state);
                txn.hash(state);
            }
            RuntimeTxn::ContractOccurrence { contract, schedule, day, ordinal, .. } => {
                1u8.hash(state);
                contract.hash(state);
                schedule.hash(state);
                day.hash(state);
                ordinal.hash(state);
            }
            RuntimeTxn::Adjustment { place, day } => {
                2u8.hash(state);
                place.hash(state);
                day.hash(state);
            }
            RuntimeTxn::Derived(offspring) => {
                3u8.hash(state);
                offspring.hash(state);
            }
        }
    }
}

#[cfg(test)]
mod runtime_txn_tests {
    use super::*;

    #[test]
    fn contract_identity_is_stable_when_a_journal_transaction_keeps_it() {
        let key = |source| RuntimeTxn::contract_occurrence(Id::new(2), ScheduleKind::Standing, Day(42), 3, source);
        assert_eq!(key(None), key(Some(Id::new(9))));
        assert_eq!(key(None).source_txn(), None);
        assert_eq!(key(Some(Id::new(9))).source_txn(), Some(Id::new(9)));
    }

    #[test]
    fn occurrence_keys_include_schedule_and_ordinal_but_not_source_provenance() {
        let occurrence =
            |schedule, ordinal| RuntimeTxn::contract_occurrence(Id::new(2), schedule, Day(42), ordinal, None);
        let base = occurrence(ScheduleKind::Regular, 3);
        let kept = RuntimeTxn::contract_occurrence(Id::new(2), ScheduleKind::Regular, Day(42), 3, Some(Id::new(9)));
        let standing = occurrence(ScheduleKind::Standing, 3);
        let next = occurrence(ScheduleKind::Regular, 4);
        assert_eq!(base, kept);
        assert_ne!(base, standing);
        assert_ne!(base, next);
        let hash = |txn: RuntimeTxn| {
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            txn.hash(&mut hasher);
            hasher.finish()
        };
        assert_eq!(hash(base), hash(kept));
        assert_ne!(hash(base), hash(standing));
        assert_eq!(base.source_txn(), None);
        assert_eq!(RuntimeTxn::Adjustment { place: Id::new(4), day: Day(42) }.source_txn(), None);
        assert!(JournalTxn::new(TEMPLATE_TXN).is_none());
        assert_eq!(
            RuntimeTxn::contract_occurrence(Id::new(2), ScheduleKind::Regular, Day(42), 3, Some(TEMPLATE_TXN),)
                .source_txn(),
            None
        );
    }
}

/// A borrowed flow and its pooled metadata. This gives readers the original
/// codes, selectors and rare detail without allocating or copying them.
#[derive(Clone, Copy)]
pub struct FlowRef<'a> {
    flow: &'a Flow,
    transaction_codes: &'a [Sym],
    local_codes: &'a [Sym],
    selectors: &'a [Select],
    detail: &'a Detail,
}

impl<'a> FlowRef<'a> {
    pub(crate) fn new(
        flow: &'a Flow,
        transaction_codes: &'a [Sym],
        local_codes: &'a [Sym],
        selectors: &'a [Select],
        detail: &'a Detail,
    ) -> FlowRef<'a> {
        FlowRef { flow, transaction_codes, local_codes, selectors, detail }
    }

    /// Codes in source order: transaction header first, then this leg or item.
    pub fn codes(self) -> impl Iterator<Item = Sym> + 'a {
        self.transaction_codes.iter().chain(self.local_codes).copied()
    }

    /// The two pooled ranges in source order, suitable for a compact parcel
    /// selector key.
    pub fn code_runs(self) -> FlowCodes {
        self.flow.code_runs()
    }

    /// The resolved selectors applied at the flow's source.
    pub fn select(self) -> &'a [Select] {
        self.selectors
    }

    /// The flow's rare facts, or the shared empty value.
    pub fn detail(self) -> &'a Detail {
        self.detail
    }
}

impl std::ops::Deref for FlowRef<'_> {
    type Target = Flow;
    fn deref(&self) -> &Flow {
        self.flow
    }
}

#[cfg(test)]
mod flow_ref_tests {
    use super::*;
    use crate::book::Amount;

    #[test]
    fn pooled_flow_metadata_stays_borrowed_and_codes_keep_source_order() {
        let mut names = axiom_core::Interner::default();
        let header = [names.intern("statement"), names.intern("tax-2026")];
        let local = [names.intern("withheld")];
        let amount = Amount::zero(Id::new(0));
        let flow = Flow {
            day: Day::MIN,
            recognized: Days::on(Day::MIN),
            from: Id::new(0),
            to: Id::new(1),
            out: amount,
            arrive: amount,
            mode: Mode::Actual,
            infer: Infer::Known,
            txn: Id::new(0),
            payee: None,
            owner: Id::new(0),
            purpose: None,
            description: None,
            origin: Origin::Written,
            select: Run::new(Id::new(0), 0),
            header_codes: Run::new(Id::new(0), 0),
            codes: Run::new(Id::new(0), 0),
            loc: Loc::default(),
            waive: None,
            detail: None,
        };

        let view = FlowRef::new(&flow, &header, &local, &[], &Detail::NONE);
        assert_eq!(view.codes().collect::<Vec<_>>(), [header[0], header[1], local[0]]);
        assert_eq!(view.code_runs(), FlowCodes { header: flow.header_codes, local: flow.codes });
        let mut by_codes = std::collections::HashMap::new();
        by_codes.insert(view.code_runs(), 1);
        assert_eq!(by_codes.get(&flow.code_runs()), Some(&1));
        assert!(view.select().is_empty());
        assert_eq!(*view.detail(), Detail::NONE);
        assert_eq!(view.from, Id::new(0));
    }
}

#[cfg(test)]
mod journal_program_tests {
    use super::{Flow, Txn};

    #[test]
    fn sparse_program_handles_do_not_grow_the_common_flow_record() {
        assert!(std::mem::size_of::<Flow>() <= 200);
        assert!(std::mem::size_of::<Txn>() <= 96);
    }
}

/// A flow's purpose, its object, and where it came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Purposed {
    pub purpose: Id<Purpose>,
    /// `of condo`.
    pub of: Option<Object>,
    pub source: Provenance,
}

/// What a purpose is `of`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Object {
    Asset(Id<Asset>),
    Place(Id<Place>),
    Entity(Id<Entity>),
}

/// Where a flow's purpose came from, first match winning (LANGUAGE §2).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Provenance {
    /// On the leg or its header: the flow's own line says where.
    Written,
    Contract(Id<Contract>),
    /// The party's own `#purpose` (`entity corner-store #groceries`).
    Entity(Id<Entity>),
    /// The kind of the party at the flow's other end.
    Party(Id<Kind>),
    /// The kind of the commodity paying, in party position.
    Commodity(Id<Kind>),
    /// A `takes … from …` of an account's kind.
    Account(Id<Kind>),
    /// A derived flow's own purpose (interest, sales tax, a match).
    Derived,
}

impl Provenance {
    /// How early LANGUAGE §2 lists the source: the smaller, the stronger, and the first match wins. A flow's own line
    /// and its promise outrank everything a party, a commodity or an account says.
    pub fn rank(self) -> u8 {
        match self {
            Provenance::Written => 0,
            Provenance::Contract(_) => 1,
            Provenance::Entity(_) => 2,
            Provenance::Party(_) => 3,
            Provenance::Commodity(_) => 4,
            Provenance::Account(_) => 5,
            Provenance::Derived => 6,
        }
    }
}

/// Which event caused something: a flow in the journal, one a contract's occurrence made, one handed to the fold that
/// the journal does not hold, a measure, the passing of time, or one a law derived from another.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Cause {
    Flow(Id<Flow>),
    /// A source transaction whose grouped contract occurrence was materialized
    /// by the engine. This keeps occurrence provenance distinct from a
    /// hypothetical `Applied` flow and from template metadata flow IDs.
    Transaction(Id<Txn>),
    /// A flow handed to the fold that the journal does not hold, numbered in the order applied.
    Applied(u32),
    /// A journal measure that fired a purpose law without moving value.
    Measure(Id<Measure>),
    /// A period ending or a deadline passing.
    Time,
    /// A flow a law derived from one that had posted: the edge from a consequence to the offspring that caused it.
    Derived(Id<Offspring>),
}

impl Cause {
    /// The journal flow that caused it, if one did directly.
    pub fn flow(self) -> Option<Id<Flow>> {
        match self {
            Cause::Flow(flow) => Some(flow),
            Cause::Transaction(_) | Cause::Applied(_) | Cause::Measure(_) | Cause::Time | Cause::Derived(_) => None,
        }
    }
}

/// A flow a law derived from one that had posted (LANGUAGE §10): a card's cash back, a processor's fee. It is made by the
/// fold and is no line of the journal, so it has the identity of its own that [`RuntimeTxn::Derived`] says, and it says where
/// it came from: the flow that fired the law, which may be another offspring, and the law.
///
/// The fold numbers offspring in the order it makes them, over its whole life and through every checkpoint and fork, so a
/// number is never two flows': the parcels of a checkpoint are named by it long after the list that recorded it is gone.
#[derive(Clone, PartialEq, Debug)]
pub struct Offspring {
    pub flow: Flow,
    /// What fired the law: the flow it was derived from.
    pub parent: Cause,
    /// The flow that started the chain: the first cause back along `parent` that is no offspring.
    pub root: Cause,
    pub law: Id<Law>,
}

/// How a flow came to be.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Origin {
    Written,
    /// An occurrence of a contract, written in the journal as `DATE NAME`.
    Occurrence(Id<Contract>),
    /// Implied by something written; never in the journal.
    Derived(Derivation),
}

/// What a derived flow is, and what it came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Derivation {
    /// A loan payment's interest, or its principal.
    Interest(Id<Contract>),
    Principal(Id<Contract>),
    /// A loan made before the book began: its debt, opened with what its terms say is owed when the book begins.
    Opening(Id<Contract>),
    /// What an exchange rate cost: what was given less what was got.
    ExchangeCost,
    /// A leg between two parties, split into its two halves through the owner.
    PassThrough,
    /// A contract deposit or a missing occurrence: a claim.
    Claim(Id<Contract>),
    /// A `derive` step of a law, made with a promise's occurrence: escrow, an employer's match, a share. A
    /// contract's `also` and `share` lines are such laws.
    Law(Id<Law>),
    /// A deadline's `else`, when it passed (a late fee).
    Otherwise(Id<Contract>),
    /// A law's reparation (`require … else …`).
    Reparation(Id<Law>),
    /// The unused part of a `covers` promise that ended early.
    Refund(Id<Contract>),
    /// `for PARTY` on a payment: the party owes it, and the payment is its,
    /// passed through the owner.
    PaidFor(Id<Entity>),
    /// `^code waived` on a claim: what remained of it is forgiven.
    WriteOff,
    /// `DATE ASSET ends`: the asset leaves the owners for nothing.
    Disposal(Id<Asset>),
}

/// What a flow says about the parcels it moves, beyond how many.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Detail {
    /// `basis 3_000 USD`: the total basis the arriving parcels take, in
    /// base-currency quanta, overriding the target kind's arrival rule.
    pub basis: Option<Qty>,
    /// `for ENTITY`: the arriving parcels are held for this entity, and its
    /// `on spend` laws govern them. The target's owner means "untie".
    pub hold: Option<Id<Entity>>,
    /// An opening line's `since`: when its parcels were acquired.
    pub since: Option<Day>,
    /// An entity written as the source (`car-fund -> car-repair 150 USD`): the
    /// parcels tied to it leave first, whatever its `on spend` laws make of
    /// the flow, since the flow says whose money it is.
    pub spender: Option<Id<Entity>>,
    /// What the legs of an exchange into expense places cost it, in what the
    /// fee is paid in (a trading fee, a sale's commission): the parcels sold
    /// fetched that much less, and the parcels bought cost that much more.
    pub cost: Option<Amount>,
    /// `due`: the flow made a claim due on this day. In a `claim` place its
    /// parcel stays apart, and it is this flow's `due` and payee that say who
    /// owes it and by when.
    pub due: Option<Day>,
    /// `against ^code`: the transaction it refunds or reimburses.
    pub against: Option<Id<Txn>>,
    /// How a computed amount was reckoned (`12% of ^bldg-water`), for `why` and
    /// hints: the share and what it was of, with where that was stated.
    pub reckoned: Option<Reckoning>,
}

/// A computed amount's arithmetic: `rate` of `of`, as stated at `from`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Reckoning {
    pub rate: Ratio,
    pub of: Amount,
    pub from: Loc,
}

impl Detail {
    pub const NONE: Detail = Detail {
        basis: None,
        hold: None,
        since: None,
        spender: None,
        cost: None,
        due: None,
        against: None,
        reckoned: None,
    };

    /// The same detail `days` later: a due day goes with the flow that carries it.
    pub fn moved(&self, days: i32) -> Detail {
        Detail { due: self.due.map(|due| due.add_days(days)), ..*self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Mode {
    /// It happened.
    Actual,
    /// `(350 USD)`: written but not yet real, like an uncashed check. It
    /// reduces what can be spent but not what the bank reports.
    Pending,
    /// Generated from a plan; exists only in forecasts.
    Planned,
    /// An `opening` line: holdings from `equity/opening` that no law sees and
    /// that start no period.
    Opening,
}

/// How a flow's quantity is known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Infer {
    Known,
    /// `? USD`: solved from the balance assertions around it.
    Unknown,
    /// `= 5_000 USD`: whatever makes this end's place hold `balance` after
    /// the flow.
    Target {
        end: End,
        balance: Qty,
    },
    /// `all`: everything the selected parcels at `from` hold.
    All,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum End {
    From,
    To,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Select {
    /// Parcels acquired within these days, inclusive.
    Range(Days),
    /// Parcels acquired by transactions marked with this code.
    Code(Sym),
    Policy(Policy),
    /// `[#purpose]`: only parcels held for this purpose.
    Purpose(Id<Purpose>),
    /// `[USD]`: only parcels of this commodity.
    Unit(Id<Commodity>),
    /// `[retirement]`: only parcels whose fact names this destination.
    End(Id<Place>),
    /// Only the parcels this transaction made: the claim a write-off forgives. No line of the language writes it; the
    /// statement already named the transaction.
    Txn(Id<Txn>),
}

/// Flows written together.
#[derive(Debug)]
pub struct Txn {
    pub day: Day,
    /// The flows it produced, in `Book::flows`.
    pub flows: Run<Flow>,
    /// Occurrence input bindings, indexed by the active terms' input order.
    /// Empty for ordinary transactions and occurrences without inputs.
    pub inputs: Run<Option<Amount>>,
    /// Sparse typed roots and grouping for a transaction with computed
    /// amounts or line items. Literal ungrouped transactions pay no program
    /// allocation and carry `None`.
    pub program: Option<Id<Program>>,
    pub codes: Run<Sym>,
    /// `!`: this transaction's law violations are accepted and reported.
    pub waive: Option<Waive>,
    /// The contract this transaction is an occurrence of (`DATE phone`).
    pub contract: Option<Id<Contract>>,
    /// Which independent contract schedule this occurrence keeps.
    pub contract_schedule: Option<ScheduleKind>,
    /// Sparse exact identity of a written occurrence. Its due day is distinct
    /// from the day it was recorded, which matters across terms restatements.
    pub occurrence: Option<Id<WrittenOccurrence>>,
    /// The source row kind. The contract ID is kept only once above.
    pub kind: TxnKind,
    pub doc: Option<Sym>,
    pub loc: Loc,
}

/// Mutually exclusive kinds of dated source rows.
#[repr(u8)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum TxnKind {
    #[default]
    Journal,
    ContractEnd,
    LoanOrigin,
}

impl Txn {
    /// Whether the transaction row ends its named contract.
    pub fn is_end(&self) -> bool {
        self.kind == TxnKind::ContractEnd
    }

    /// Where `flow` is among the transaction's own, if it is one of them.
    pub fn offset(&self, flow: Id<Flow>) -> Option<u32> {
        u32::try_from(flow.index().checked_sub(self.flows.start().index())?).ok()
    }

    /// The contract whose principal is disbursed on its loan date.
    pub fn loan_origin(&self) -> Option<Id<Contract>> {
        if self.kind == TxnKind::LoanOrigin { self.contract } else { None }
    }
}

/// The selected scheduled instance kept by one written contract occurrence.
/// The owning transaction id is the index of this handle in `Book::txns`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WrittenOccurrence {
    pub due: Day,
    pub schedule: ScheduleKind,
    /// An amount written after the contract name replaces the terms' amount
    /// for this occurrence only. Computed roots belong to `program` below.
    pub amount: Option<Expr>,
    /// Computed amount, side and basis roots for this occurrence's overrides.
    pub program: Option<Id<Program>>,
    /// What it replaces of each of the terms' template groups, by position: a group it says nothing of is `None`
    /// and inherits the terms. Offsets in a group address the source transaction's flows.
    pub groups: Box<[Option<OccurrenceGroup>]>,
    /// Partial header metadata applied to the inherited or replaced groups.
    pub tail: OccurrenceTail,
}

/// Metadata written on a contract occurrence's header.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OccurrenceTail {
    pub codes: Run<Sym>,
    pub purpose: Option<Purposed>,
    pub description: Option<Text>,
    pub payee: Option<Id<Entity>>,
    pub recognized: Option<Days>,
    pub detail: Detail,
    /// Computed `basis` root, stored in `WrittenOccurrence::program`.
    pub basis: Option<NodeId>,
    pub waive: Option<Waive>,
}

impl Default for OccurrenceTail {
    fn default() -> Self {
        Self {
            codes: Run::new(Id::new(0), 0),
            purpose: None,
            description: None,
            payee: None,
            recognized: None,
            detail: Detail::NONE,
            basis: None,
            waive: None,
        }
    }
}

/// The expressions of one source, compiled, and what a transaction's flows take from them. The nodes are
/// immutable once lowered and are evaluated with the engine's reusable scratch.
///
/// Contract terms, assertions and laws have nodes only: what they compute is named by an [`Expr`] in the template
/// or by the assertion. A transaction's flows are in the book's flow arena, which has no room for one, so what a
/// flow computes is told here, by its offset in the transaction's own flows, and so is the split it is in.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Program {
    pub nodes: Arena<Node>,
    /// The flows that compute an amount or a basis, sparse and in flow order.
    pub roots: Box<[FlowExpressions]>,
    /// The split, or the header with items, that the flows are. A transaction has at most one.
    pub group: Option<Box<Made>>,
    /// Whether the fold has the group left to solve: some amount of it is computed, or is `=`, `all` or `?`, and
    /// the flows carry the zero they carry until it lands. A group with every amount written is solved by the
    /// model, and its flows say what they come to.
    pub open: bool,
}

impl Program {
    /// The nodes of a source that has no flows of its own to say which computes what.
    pub fn of(nodes: Arena<Node>) -> Program {
        Program { nodes, ..Program::default() }
    }

    /// What the flow at `offset` of the transaction computes, if anything.
    pub fn roots_of(&self, offset: u32) -> Option<FlowExpressions> {
        let at = self.roots.partition_point(|roots| roots.flow < offset);
        self.roots.get(at).filter(|roots| roots.flow == offset).copied()
    }

    /// Whether the amount of the flow at `offset` is the fold's to say, though no expression of its own computes
    /// it: it is the remainder of an open split, the header an open group carves, or an item that is computed.
    pub fn folded_at(&self, offset: u32) -> bool {
        use crate::split::{Cut, Expr, Heading, Part};
        let Some(group) = self.group.as_deref().filter(|_| self.open) else { return false };
        group.header == Heading::Flow(offset)
            || group.legs.iter().any(|leg| leg.flow == offset && matches!(leg.part, Part::Rest))
            || group
                .items
                .iter()
                .any(|item| item.flow == Some(offset) && matches!(item.amount, Cut::Of(Expr::Computed(_))))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FlowExpressions {
    pub flow: u32,
    pub out: Option<NodeId>,
    pub arrive: Option<NodeId>,
    /// Computed base-currency basis attached to this flow's runtime detail.
    pub basis: Option<NodeId>,
}

/// An id used only by contract template flows before an occurrence is
/// instantiated. It is deliberately outside the transaction arena; engines
/// must replace it before flow lookup or ledger insertion.
pub const TEMPLATE_TXN: Id<Txn> = Id::new(u32::MAX);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Waive {
    pub loc: Loc,
    pub reason: Option<Text>,
}

/// `2026-01-31 checking = 7_921.30 USD`, checked at the end of the day.
#[derive(Debug)]
pub struct Assert {
    pub day: Day,
    pub place: Id<Place>,
    /// The source against which a computed amount is evaluated. Asset
    /// assertions keep their asset subject even though reconciliation posts
    /// through the asset's backing place.
    pub subject: crate::law::Subject,
    /// As written, in the place's display sign (`Class::display_sign`):
    /// `visa = 1_234.56 USD` says 1,234.56 is owed, and is stored positive; an
    /// overdrawn `checking = -42.17 USD` is stored negative. The engine applies
    /// the sign when it compares with the balance.
    pub amount: Amount,
    /// A computed amount, when written; the literal `amount` slot otherwise.
    /// The sparse program pool belongs to `Book`, so ordinary assertions keep
    /// only an empty option and no expression arena allocation.
    pub computed: Option<(Id<Program>, NodeId)>,
    /// What becomes of a difference between the balance and the statement.
    pub gap: Gap,
    pub loc: Loc,
}

/// Where an assertion's gap goes.
#[derive(Clone, Copy, Debug)]
pub enum Gap {
    /// Nowhere: a gap is an error.
    Refused,
    /// `!`: an explicit flow from `equity/unknown`.
    Unexplained(Waive),
    /// `via PLACE`: a flow from or to that place. Into a `market` place it is a
    /// revaluation, not a withdrawal.
    Via { place: Id<Place>, loc: Loc },
}

/// `2026-05-22 FAST split 2 for 1`: every parcel of `unit`, everywhere, is
/// multiplied by `ratio`, keeping its basis and acquisition day.
#[derive(Clone, Copy, Debug)]
pub struct Split {
    pub day: Day,
    pub unit: Id<Commodity>,
    /// New units per old unit: 2 for `2 for 1`, 1/10 for `1 for 10`.
    pub ratio: Ratio,
    pub loc: Loc,
}

/// `12 me worked 6.5 HR for halcyon ^inv-12`, `21 car used 44 MI
/// #business-travel for studio` (LANGUAGE §5): an event that moves nothing.
/// Purpose laws fire on it, and `total` counts it in its unit.
#[derive(Debug)]
pub struct Measure {
    pub day: Day,
    pub action: Action,
    /// Who worked, or what was used.
    pub subject: Subject,
    /// In a unit of a `measure` kind.
    pub quantity: Amount,
    /// Whom it was for: its owner, as a flow's.
    pub owner: Id<Entity>,
    /// A party it was done for (`for halcyon`).
    pub party: Option<Id<Entity>>,
    pub purpose: Option<Purposed>,
    pub description: Option<Text>,
    /// In the book's pool of codes, as a flow's.
    pub codes: Run<Sym>,
    /// The earlier transaction this work or use is about, when stated.
    pub against: Option<Id<Txn>>,
    pub loc: Loc,
}

/// What a measure records.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Work,
    Use,
}

/// `01 ^bldg-water = 155.00 USD`: a named value on a day, for references.
#[derive(Clone, Copy, Debug)]
pub struct Reading {
    pub day: Day,
    pub code: Sym,
    pub amount: Amount,
    pub loc: Loc,
}

/// `2026-04-15 us filed 2025` with its tally lines (LANGUAGE §11).
#[derive(Debug)]
pub struct Filed {
    pub day: Day,
    pub system: Id<System>,
    pub year: i32,
    pub owner: Id<Entity>,
    pub lines: Box<[(Sym, Amount, Loc)]>,
    pub loc: Loc,
}

/// `2026-02-06 #check-1041 settled`
#[derive(Debug)]
pub struct Event {
    pub day: Day,
    pub code: Sym,
    pub state: EventState,
    pub loc: Loc,
}

/// A dated end of a promise, place or asset. The resolved target is retained
/// with source metadata so the engine can schedule asset disposal without
/// inventing a monetary flow, and clients can explain the written event.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EndEvent {
    pub day: Day,
    pub target: EndTarget,
    pub codes: Run<Sym>,
    pub description: Option<Text>,
    pub loc: Loc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EndTarget {
    Contract(Id<Contract>),
    Place(Id<Place>),
    Asset(Id<Asset>),
}

/// A source event that changes an already-open claim without inventing a
/// monetary transaction.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ClaimChange {
    pub day: Day,
    pub target: Id<Txn>,
    /// Amount to forgive, or `None` to forgive the entire remaining claim.
    pub amount: Option<crate::book::Amount>,
    pub action: ClaimChangeAction,
    pub description: Option<Text>,
    pub loc: Loc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ClaimChangeAction {
    /// Forgive the remaining amount of the referenced claim.
    WriteOff,
}

/// Prices by commodity pair and day.
#[derive(Debug, Default)]
pub struct Prices {
    /// Sorted by `(unit, quote, day)`.
    pub(crate) quotes: Vec<Quote>,
}

#[derive(Clone, Copy, Debug)]
pub struct Quote {
    pub unit: Id<Commodity>,
    pub quote: Id<Commodity>,
    pub day: Day,
    /// Whole `quote` units per whole `unit`.
    pub rate: Ratio,
    /// Derived from an exchange rather than written as a price line. A
    /// written price on the same day wins.
    pub implied: bool,
    pub loc: Loc,
}

impl Prices {
    pub fn quotes(&self) -> &[Quote] {
        &self.quotes
    }
}
