//! The timeline: a book folded through time.
//!
//! A [`Ledger`] is the book's state on some day: parcels at rest in every
//! place, flow totals, tallies, and obligations. It is a state machine: it
//! advances through the journal one fact at a time, and it can be cloned and
//! driven further with flows the journal never recorded. That one mechanism
//! serves the journal itself ([`run`]), forecasts (planned flows), and "what
//! would I net if I draw this account down today" (a hypothetical withdrawal
//! run through the same laws).
//!
//! # How a fold is arranged
//!
//! Before it starts, the book's loose ends are solved into a [`Plan`]: `events`
//! turns settlement events into flow states, and `infer` solves `? USD`
//! amounts from the assertions around them, one place per thread. The plan is
//! immutable and shared: every ledger, fork and thread borrows the one, and
//! `facts` holds what is true of each law whatever runs it, and `traits` what the
//! fold asks of each place, resolved from the book's facts. `timeline` then
//! orders every fact into one total order of moments, and `ledger` consumes
//! them.
//!
//! For each flow, `post` moves value: `lots` keeps what rests where and chooses
//! which parcels leave, `totals` keeps the windowed sums laws
//! read, `fire` runs the laws that watch the flow, `eval` (with `calc`)
//! evaluates a law, and `explain` (with `show`) turns a failure into a
//! diagnostic. `reconcile` checks balance assertions and `scope` says whose
//! value a flow enters or leaves. Contract occurrences use the same ledger
//! path as journal and hypothetical flows, with their monitor state reported
//! separately from physical holdings.
//!
//! The fold itself is sequential, because each flow's relief, totals and laws
//! depend on every flow before it. Everything around it is not: the plan is
//! solved place by place, forks run side by side, and a [`Checkpoint`] at a
//! month's end lets an edit refold only what it touched.

#![forbid(unsafe_code)]

mod assets;
mod budget;
mod calc;
mod checkpoint;
mod claims;
mod eval;
mod evaluate;
mod events;
mod explain;
mod facts;
mod fire;
mod histories;
mod infer;
mod ledger;
mod loan_balance;
mod lots;
mod monitor;
mod motion;
mod occurrence;
mod offspring;
mod owners;
mod plan;
mod post;
mod promising;
mod recognition;
mod reconcile;
mod scope;
mod settle;
mod show;
mod sides;
mod state;
mod statement;
mod streams;
mod temporal;
mod timeline;
mod totals;
mod traits;
mod within;

#[cfg(test)]
mod claim_tests;
#[cfg(test)]
mod debt_tests;
#[cfg(test)]
mod fixture;
#[cfg(test)]
mod gross_paystub_tests;
#[cfg(test)]
mod histories_tests;
#[cfg(test)]
mod loan_opening_tests;
#[cfg(test)]
mod loan_tests;
#[cfg(test)]
mod measure_tests;
#[cfg(test)]
mod offspring_tests;
#[cfg(test)]
mod payment_tests;
#[cfg(test)]
mod rates_tests;
#[cfg(test)]
mod recognition_tests;
#[cfg(test)]
mod source_tests;
#[cfg(test)]
mod split_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod us_paystub_tests;

use std::hash::Hash;

use axiom_core::{Arena, Day, Days, Diagnostic, Id, Qty, Ratio, Sym};
use axiom_model::{
    Amount, Asset, Commodity, Contract, Dir, Entity, Flow, FlowCodes, Law, Offspring, Place, PurposeRoot,
    RuntimeDetail, RuntimeFlow, RuntimeTxn, ScheduleKind, Subject, System, Txn, Waive,
};

pub use assets::{
    AssetError, AssetState, Assets, Disposal, DisposalBoundary, EventKey, Part, PartId, PartKind, PendingCarry,
};
pub use axiom_model::Cause;
pub use checkpoint::Checkpoint;
pub use histories::{Extremes, Histories, Position, Steps};
pub use ledger::{FoldEvent, Ledger};
pub use occurrence::{OccurrenceOutput, TemplateError};
pub use plan::{Known, Plan, run};
pub use recognition::{AccrualAt, Counting, Counts, Dealing, Piece, Reaches, Settlement, Share, through_claimed};
pub use sides::Sides;

/// One entity's effective financial share in a place or entity after
/// following its declared ownership chain.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct OwnerShare {
    pub owner: Id<Entity>,
    pub share: Ratio,
}

/// Classifies a purpose flow by whether it crosses the owner's boundary.
/// Internal transfers have no income/spending direction; a capital-purpose
/// acquisition between owned places is the one internal movement counted as
/// outgoing capital.
pub fn purpose_direction(source_owned: bool, target_owned: bool, root: PurposeRoot) -> Option<Dir> {
    match (source_owned, target_owned) {
        (true, false) => Some(Dir::Out),
        (false, true) => Some(Dir::In),
        (true, true) if root == PurposeRoot::Capital => Some(Dir::Out),
        (true, true) | (false, false) => None,
    }
}

/// What each phase hands on is shared by reference between threads: the plan
/// every fold reads, the ledgers and checkpoints forked from it, and the run.
const _: () = {
    const fn is_sync<T: Sync>() {}
    is_sync::<Plan<'static, 'static>>();
    is_sync::<Ledger<'static, 'static, 'static>>();
    is_sync::<Checkpoint>();
    is_sync::<Run>();
};

/// How to run.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Laws with deadlines (`by`, `each`) fire once the journal reaches them,
    /// and never past this day, or past the journal's last fact if that is
    /// later: a deadline the journal itself reaches has been reached.
    pub today: Day,
    /// Law violations are warnings (also set by `relaxed` in the book).
    pub relaxed: bool,
}

/// Everything a fold produced. Indices in [`Cause`] and [`Applied`] point into
/// the records it owns.
pub struct Run {
    pub today: Day,
    /// The last day the fold reached: `today`, or the journal's last fact if
    /// that is later. Periods close and deadlines fire up to here and no
    /// further, so a law with a deadline after it has not run.
    pub horizon: Day,
    /// Parallel to `Book::flows`: each journal flow as solved and settled.
    pub posted: Box<[Posted]>,
    /// The final state, by place then commodity.
    pub holdings: Vec<Holding>,
    /// What every position held on every day, as the fold recorded it. A fold resumed from a checkpoint (the forecast's) records
    /// from the checkpoint on, so before it a position holds nothing: ask of the run a fold made from its first day.
    pub histories: Histories,
    /// The append-only lists produced by the fold.
    pub records: Records,
    /// Every asset's parts at the end of the fold, by asset.
    pub assets: Vec<AssetState>,
    /// Claims still open after all settlements: one for each open parcel of a claim place.
    pub open_claims: Box<[OpenClaim]>,
    /// Whether the fold monitored contract occurrences and claims: it always does.
    pub monitor_complete: bool,
    /// Carry losses whose statutory replacement window is still open at the
    /// run horizon. Matched and expired requests are removed from this list.
    pub pending_carries: Vec<PendingCarry>,
}

/// The append-only lists a fold records. The ledger lends this same collection
/// to readers and moves it into the final [`Run`].
#[derive(Clone, Default)]
pub struct Records {
    pub gains: Vec<Gain>,
    pub effects: Vec<Effect>,
    /// Basis changes caused by timed asset laws and deferred-loss matching.
    pub adjustments: Vec<Adjustment>,
    pub violations: Vec<Violation>,
    pub diagnostics: Vec<Diagnostic>,
    /// The last reading of every limit, per law step, subject and window.
    pub headroom: Vec<Headroom>,
    pub pads: Vec<Pad>,
    /// The claims `waived` statements forgave, one row for each parcel that was still open.
    pub written_off: Vec<WriteOff>,
    /// What each journal flow settled of claims, by flow.
    pub settlements: Vec<(Id<Flow>, Settlement)>,
    /// Native contract occurrences already kept by a journal transaction.
    pub promises: Vec<Promise>,
    /// The occurrences a forecast ledger posted as they fell due.
    pub planned: Vec<Planned>,
    /// Shared item-level flows for promise ranges.
    pub promised_flows: Vec<RuntimeFlow>,
    /// The flows laws derived from flows that had posted, in posting order.
    pub offspring: Vec<Offspring>,
    /// The first offspring ordinal, including what preceded a fork.
    pub first_offspring: u32,
    /// Runtime detail overrides referenced by `promised_flows`.
    pub runtime_details: Arena<RuntimeDetail>,
    /// Missing required template inputs, in declaration order within each promise.
    pub missing_inputs: Vec<u16>,
    /// How many times each law ran past its `when` filters, by law id.
    pub checks: Vec<u32>,
    /// Structured evidence that a loan assertion disagreed with its schedule.
    pub loan_disagreements: Vec<LoanDisagreement>,
}

impl Records {
    fn applied_lengths(&self) -> [usize; 5] {
        [self.gains.len(), self.effects.len(), self.adjustments.len(), self.violations.len(), self.diagnostics.len()]
    }
}

impl std::ops::Deref for Run {
    type Target = Records;

    fn deref(&self) -> &Self::Target {
        &self.records
    }
}

impl std::ops::DerefMut for Run {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.records
    }
}

/// What one occurrence instantiated: a stretch of [`Run::promised_flows`].
pub type PromisedFlows = axiom_core::Run<RuntimeFlow>;

/// The inputs one occurrence left out, in declaration order: a stretch of [`Run::missing_inputs`].
pub type OmittedInputs = axiom_core::Run<u16>;

/// One expected occurrence of a contract.
#[derive(Clone, Copy, Debug)]
pub struct Promise {
    pub contract: Id<Contract>,
    pub schedule: ScheduleKind,
    /// Stable ordinal within this contract schedule.
    pub ordinal: u32,
    pub due: Day,
    /// The occurrence that kept it (its transaction), or `None` if the journal
    /// has not written it by the horizon.
    pub kept: Option<(Day, Id<Txn>)>,
    /// The contract occurrence was explicitly waived by the active terms.
    pub waived: bool,
    /// The party owed it, nothing kept it, and what it owed was posted as a claim.
    pub claimed: bool,
    /// Runtime flow and omitted-input ranges in the parent Run's pools.
    pub flows: PromisedFlows,
    pub missing_inputs: OmittedInputs,
}

impl Promise {
    /// Days late: kept after `due`, or still missing at `horizon`.
    pub fn late(&self, horizon: Day) -> i32 {
        let seen = self.kept.map_or(horizon, |(day, _)| day);
        (seen.0 - self.due.0).max(0)
    }
}

/// The values one loan schedule and a balance assertion found at odds.
#[derive(Clone, Debug)]
pub struct LoanDisagreement {
    /// Index into `Book::asserts`.
    pub assert: u32,
    pub contract: Id<Contract>,
    pub found: axiom_model::promise::Disagreement,
}

/// One occurrence a forecast posted as it fell due: what it made, or why it could not be made. The ranges are those of
/// [`Recorded::promised_flows`] and [`Recorded::promised_inputs`] on the ledger that promised it.
#[derive(Clone, Copy, Debug)]
pub struct Planned {
    pub contract: Id<Contract>,
    pub schedule: ScheduleKind,
    /// The occurrence's index in its schedule: the one a line that kept it would have.
    pub ordinal: u32,
    pub due: Day,
    pub made: Result<OccurrenceOutput, TemplateError>,
}

impl Run {
    /// Instantiated item flows for one expected occurrence, borrowed from the
    /// shared run pool. Group order and source order are preserved.
    pub fn promise_flows(&self, promise: &Promise) -> &[RuntimeFlow] {
        promise.flows.get(&self.promised_flows).expect("promise flow range belongs to this Run")
    }

    /// Input declaration indices omitted from one expected occurrence.
    pub fn promise_missing_inputs(&self, promise: &Promise) -> &[u16] {
        promise.missing_inputs.get(&self.missing_inputs).expect("promise input range belongs to this Run")
    }
}

/// One canonical open claim parcel. `origin` is the stable runtime identity;
/// source ids are present only for journal flows, so future occurrences never
/// masquerade as Book arena indices. `codes` borrows the source's pooled code
/// ranges and does not copy strings.
#[derive(Clone, Copy, Debug)]
pub struct OpenClaim {
    pub origin: RuntimeTxn,
    pub source: Option<Id<Flow>>,
    pub ordinal: u32,
    pub due: Option<Day>,
    pub claimant: Id<Place>,
    pub counterpart: Id<Place>,
    pub debtor: Option<Id<Entity>>,
    pub creditor: Id<Entity>,
    pub owner: Id<Entity>,
    pub unit: Id<Commodity>,
    pub amount: Qty,
    pub codes: FlowCodes,
}

impl OpenClaim {
    /// Actual journal transaction provenance, if this claim came from one.
    pub fn source_txn(&self) -> Option<Id<Txn>> {
        self.origin.source_txn()
    }
}

/// A claim parcel a `waived` statement forgave: what was still open of it. The statement, with its day, its
/// description and the transaction it names, is `Book::claim_changes[change]`.
#[derive(Clone, Copy, Debug)]
pub struct WriteOff {
    pub change: u32,
    /// The line of the claim whose parcel was forgiven: what the claim was made for.
    pub claim: Id<Flow>,
    pub place: Id<Place>,
    pub unit: Id<Commodity>,
    pub qty: Qty,
    /// What had been accounted for in it, base-currency quanta.
    pub basis: Qty,
    pub acquired: Day,
}

/// Basis a law moved.
#[derive(Clone, Copy, Debug)]
pub struct Adjustment {
    pub day: Day,
    pub law: Id<Law>,
    pub kind: AdjustmentKind,
    pub amount: Qty,
}

#[derive(Clone, Copy, Debug)]
pub enum AdjustmentKind {
    /// A part's basis consumed: depreciation.
    Consumed { asset: Id<Asset>, part: PartId },
    /// A disallowed loss held from a sale and added to a later (or earlier)
    /// acquisition: a wash sale.
    Carried { from: PartId, to: Option<PartId> },
}

/// A journal flow with its quantities solved and its settlement known.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Posted {
    pub out: Qty,
    pub arrive: Qty,
    pub state: State,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Actual,
    /// Written, not yet real: counts against what can be spent only.
    Pending,
    /// Pending until this day, then actual.
    Settled(Day),
    /// Pending, and then it never happened.
    Void,
    /// Actual until this day, then reversed.
    Returned(Day),
    Planned,
}

impl State {
    /// Whether the flow moves real value on `day`.
    pub fn is_real_on(self, day: Day) -> bool {
        match self {
            State::Actual => true,
            State::Settled(on) => day >= on,
            State::Returned(on) => day < on,
            State::Pending | State::Void | State::Planned => false,
        }
    }

    /// Whether the flow still reduces what can be spent on `day` without
    /// being real yet.
    pub fn is_pending_on(self, day: Day) -> bool {
        match self {
            State::Pending => true,
            State::Settled(on) => day < on,
            _ => false,
        }
    }
}

/// What one place holds of one commodity.
///
/// Asset places hold parcels; every other class holds only `plain`.
#[derive(Clone, Hash, Debug)]
pub struct Holding {
    pub place: Id<Place>,
    pub unit: Id<Commodity>,
    /// Interchangeable value: base currency whose basis is its face, tied to
    /// nothing. Plain money never allocates. Signed: liabilities, income,
    /// expenses and equity hold only this, and an overdraft makes it negative.
    ///
    /// For a commodity other than the base, `plain` is what has no parcel
    /// behind it: the balance of a non-asset place, or, in an asset place, the
    /// unfilled shortfall of a sale of more than was held (an error the fold
    /// has already reported; a negative quantity never lives in a lot).
    pub plain: Qty,
    /// Everything that must be told apart, oldest first.
    pub lots: Vec<Parcel>,
}

impl Holding {
    pub fn qty(&self) -> Qty {
        self.plain + self.lots.iter().map(|lot| lot.qty).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.plain.is_zero() && self.lots.is_empty()
    }
}

/// Value at rest, remembered: a quantity with its basis, when and how it was
/// acquired, and the restricted source it is still tied to.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Parcel {
    pub qty: Qty,
    /// Value already accounted for (cost, contributions, after-tax money), in
    /// base-currency quanta.
    pub basis: Qty,
    pub acquired: Day,
    /// Tax holding-period start. Usually equal to `acquired`; a wash-sale
    /// carry may tack an earlier holding date onto only the matched quantity.
    pub held_since: Day,
    /// This exact parcel quantity has already served as a replacement for a
    /// disallowed loss and cannot be matched again. Partial carries split the
    /// lot so this marker stays attached to the matched shares.
    pub wash_matched: bool,
    pub txn: RuntimeTxn,
    /// The canonical asset part this parcel belongs to, if it came from an
    /// identified thing. Partial relief and transfers keep this identity.
    pub part: Option<PartId>,
    /// The originating flow's pooled codes. Selectors can match a lot after
    /// it has moved or a forecast has copied its flow, without looking up a
    /// synthetic transaction id or cloning code text.
    pub codes: FlowCodes,
    pub tied: Option<Id<Entity>>,
}

impl Parcel {
    /// `qty` with `basis`, acquired by `txn` on `acquired` and held since then, of no part, code or tie: a parcel that
    /// has anything else to say says it in a struct update.
    pub(crate) fn new(qty: Qty, basis: Qty, (acquired, txn): (Day, RuntimeTxn)) -> Parcel {
        let (held_since, wash_matched, codes) = (acquired, false, FlowCodes::default());
        Parcel { qty, basis, acquired, held_since, wash_matched, txn, part: None, codes, tied: None }
    }
}

/// Parcels leaving a place and realizing a gain.
#[derive(Clone, Copy, Debug)]
pub struct Gain {
    pub cause: Cause,
    pub day: Day,
    pub from: Id<Place>,
    pub to: Id<Place>,
    pub unit: Id<Commodity>,
    pub qty: Qty,
    /// Base-currency quanta.
    pub basis: Qty,
    pub proceeds: Qty,
    pub acquired: Day,
    /// No policy decided which parcels left; FIFO was assumed.
    pub ambiguous: bool,
}

impl Gain {
    pub fn gain(&self) -> Qty {
        self.proceeds - self.basis
    }
}

/// A consequence a law recorded: a tally line, or an obligation.
#[derive(Clone, Copy, Debug)]
pub struct Effect {
    pub law: Id<Law>,
    pub subject: Subject,
    /// Who the effect belongs to: the subject's owner.
    pub owner: Id<Entity>,
    pub system: Option<Id<System>>,
    pub day: Day,
    pub name: Sym,
    pub amount: Amount,
    pub consequence: Consequence,
    pub cause: Cause,
}

impl Effect {
    /// What is owed, and to whom and by when, if this is an obligation.
    pub fn owed(&self) -> Option<Owed> {
        match self.consequence {
            Consequence::Count => None,
            Consequence::Owe(owed) | Consequence::Penalty(owed) => Some(owed),
        }
    }

    /// The price of a violated `require … else owe …`.
    pub fn is_penalty(&self) -> bool {
        matches!(self.consequence, Consequence::Penalty(_))
    }
}

/// What a law's effect does. Being a penalty implies an obligation, so it
/// cannot be one without the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Consequence {
    /// A tally line: counted, owed to no one.
    Count,
    /// `owe`: an obligation.
    Owe(Owed),
    /// The price of a violated `require … else owe …`: an obligation the same
    /// firing's violation is [`Verdict::Priced`] for.
    Penalty(Owed),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Owed {
    pub to: Id<Entity>,
    pub due: Day,
}

/// A `require` or `warn` that failed. Its diagnostic is in
/// `Run::diagnostics[diagnostic]`.
#[derive(Clone, Copy, Debug)]
pub struct Violation {
    pub law: Id<Law>,
    pub subject: Subject,
    pub day: Day,
    pub cause: Cause,
    pub verdict: Verdict,
    pub diagnostic: u32,
}

/// What became of a failed `require` or `warn`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Verdict {
    /// An error: the flow breaks the law.
    Blocks,
    /// A `warn`: reported, and stops nothing.
    Warns,
    /// Accepted, by a `!` or by `relaxed`.
    Waived(Waiver),
    /// A `require … else owe …`: the violation was priced, and the
    /// [`Consequence::Penalty`] the same firing recorded is its price, unless a
    /// `!` waived it.
    Priced { waived: bool },
}

impl Verdict {
    /// Whether a `!` or `relaxed` accepted it.
    pub fn is_waived(self) -> bool {
        matches!(self, Verdict::Waived(_) | Verdict::Priced { waived: true })
    }
}

/// Why a violation is not an error.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Waiver {
    /// `!` on the flow's leg or transaction.
    Marked(Waive),
    /// The book or the command line is `relaxed`.
    Relaxed,
}

/// What a limit had counted and what it allowed, the last time one of its
/// comparisons ran in one window: `counted <= limit`, with the sides of a
/// `>=` swapped, so the room left is always `limit - counted`.
#[derive(Clone, Copy, Hash, Debug)]
pub struct Headroom {
    pub law: Id<Law>,
    /// The index of the `require` or `warn` step.
    pub step: u32,
    pub subject: Subject,
    pub owner: Id<Entity>,
    /// The window: the month or year of the total or tally the comparison
    /// reads, or the day itself when it reads neither.
    pub days: Days,
    pub counted: Amount,
    pub limit: Amount,
    /// When it was last read.
    pub day: Day,
    pub warn: bool,
    pub bound: Bound,
}

/// Which way a limit was written. A cap (`total <= 500 USD`) stays under what
/// it allows; a floor (`balance >= empty`) stays above what it requires, and
/// is stored with its sides swapped, so that the room is `limit - counted`
/// either way.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Bound {
    Cap,
    Floor,
}

/// An assertion's gap, accepted with `!` as a flow from `unknown`, or with
/// `via PLACE` as a flow from that place.
#[derive(Clone, Copy, Debug)]
pub struct Pad {
    /// Index into `Book::asserts`.
    pub assert: u32,
    pub place: Id<Place>,
    /// Where the gap came from: `equity/unknown`, or the `via` place.
    pub counter: Id<Place>,
    /// What moved into `place` from `unknown` (negative: out of `place`), in
    /// balance terms, not the display sign the assertion is written in.
    pub amount: Amount,
    pub day: Day,
}

/// A ledger's records so far, borrowed: what [`Ledger::recorded`] returns.
#[derive(Clone, Copy)]
pub struct Recorded<'a> {
    records: &'a Records,
    /// Kept as the reader-facing name for omitted inputs.
    pub promised_inputs: &'a [u16],
    /// Kept as the reader-facing name for pooled promise details.
    pub promised_details: &'a Arena<RuntimeDetail>,
}

impl<'a> Recorded<'a> {
    /// Effects recorded by the ledger, with the borrow tied to its records
    /// rather than to this lightweight reader wrapper.
    pub fn effects(&self) -> &'a [Effect] {
        &self.records.effects
    }
}

impl std::ops::Deref for Recorded<'_> {
    type Target = Records;

    fn deref(&self) -> &Self::Target {
        self.records
    }
}

/// What one applied flow caused: ranges into the ledger's records. The
/// diagnostic range covers everything reported while applying it, including
/// the diagnostics behind its violations.
#[derive(Clone, Debug, Default)]
pub struct Applied {
    pub gains: std::ops::Range<usize>,
    pub effects: std::ops::Range<usize>,
    pub adjustments: std::ops::Range<usize>,
    pub violations: std::ops::Range<usize>,
    pub diagnostics: std::ops::Range<usize>,
}

impl Applied {
    fn lengths(&self) -> [usize; 5] {
        [self.gains.start, self.effects.start, self.adjustments.start, self.violations.start, self.diagnostics.start]
    }

    fn from_lengths(starts: [usize; 5], ends: [usize; 5]) -> Applied {
        let [gains, effects, adjustments, violations, diagnostics] =
            std::array::from_fn(|index| starts[index]..ends[index]);
        Applied { gains, effects, adjustments, violations, diagnostics }
    }
}
