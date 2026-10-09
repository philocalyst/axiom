//! What happened, as posted: the journal's flows with their solved quantities and settlement, in the order the journal
//! has them, and the flows laws derived from them.
//!
//! This is the stream the flow views walk. A flow is a [`Posting`] once the run has said how it came out: what left,
//! what arrived, whether it stands, and which claims it settled. What the postings add up to on a day is not read from
//! here: the fold records every balance as it changes (`Run::histories`), and [`crate::balances`] reads those.
//!
//! A flow a law derived (a card's cash back) is no line of the journal, and is a posting like any other. A kept contract
//! line is read from its materialized occurrence, which has the solved amounts the written placeholders do not carry.
//! [`postings`] stays the journal's; [`all_postings`] inserts those occurrence flows in transaction order and each
//! derived flow after its root, for views that list what moved.

use std::ops::Range;

use axiom_core::{Day, Id};
use axiom_engine::{Cause, Pad, Posted, Run, Settlement, State};
use axiom_model::{Amount, Book, End, Flow, Offspring, Place, RuntimeFlow, Txn};

const BEFORE_SOURCE: i64 = -(1 << 32);
const AFTER_SOURCE: i64 = 1 << 32;
const AFTER_DERIVED: i64 = 2 << 32;
const AFTER_TXN: i64 = 3 << 32;

/// What a posting is of: a line of the journal, or a flow a law derived.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PostingId {
    Journal(Id<Flow>),
    /// A kept contract occurrence's materialized flow, and its written row if
    /// this occurrence flow still corresponds to one.
    Occurrence {
        transaction: Id<Txn>,
        flow: Id<RuntimeFlow>,
        ordinal: u32,
        source: Option<Id<Flow>>,
    },
    Derived(Id<Offspring>),
}

impl PostingId {
    /// The flow of the journal, if it is one.
    pub fn journal(self) -> Option<Id<Flow>> {
        match self {
            PostingId::Journal(flow) => Some(flow),
            PostingId::Occurrence { source, .. } => source,
            PostingId::Derived(_) => None,
        }
    }
}

/// A flow together with what the run made of it.
#[derive(Clone, Copy)]
pub struct Posting<'a> {
    pub id: PostingId,
    pub flow: &'a Flow,
    pub posted: Posted,
    /// The claims the flow settled, if it settled any.
    pub settlement: Option<&'a Settlement>,
    pub(crate) runtime: Option<&'a RuntimeFlow>,
    pub(crate) order: Option<(u32, i64)>,
}

impl<'a> Posting<'a> {
    pub fn at(book: &'a Book, run: &'a Run, id: Id<Flow>) -> Posting<'a> {
        if let Some(promise) =
            run.promises.iter().find(|promise| promise.kept.is_some_and(|(_, txn)| txn == book.flows[id].txn))
        {
            let transaction = book.flows[id].txn;
            let state = run.posted[id.index()].state;
            if let Some(runtime_id) = promise
                .flows
                .ids()
                .find(|&runtime_id| source_flow(book, transaction, &run.promised_flows[runtime_id.index()]) == Some(id))
            {
                return Posting::promised(book, run, transaction, runtime_id, state);
            }
        }
        let settled = run.settlements.binary_search_by_key(&id, |&(flow, _)| flow);
        let settlement = settled.ok().map(|at| &run.settlements[at].1);
        let (id, flow, posted) = (PostingId::Journal(id), &book.flows[id], run.posted[id.index()]);
        Posting { id, flow, posted, settlement, runtime: None, order: None }
    }

    /// A flow a law derived. It stands as the flow it descends from does: returned with it, and real from the day it
    /// posted. It settles nothing.
    pub fn derived(run: &'a Run, id: Id<Offspring>) -> Posting<'a> {
        let flow = &run.offspring[id.index()].flow;
        let state = match run.offspring[id.index()].root {
            Cause::Flow(root) => match run.posted[root.index()].state {
                State::Returned(on) => State::Returned(on),
                _ => State::Actual,
            },
            _ => State::Actual,
        };
        let posted = Posted { out: flow.out.qty, arrive: flow.arrive.qty, state };
        Posting { id: PostingId::Derived(id), flow, posted, settlement: None, runtime: None, order: None }
    }

    fn promised(book: &'a Book, run: &'a Run, transaction: Id<Txn>, id: Id<RuntimeFlow>, state: State) -> Posting<'a> {
        let runtime = &run.promised_flows[id.index()];
        let source = source_flow(book, transaction, runtime);
        let settlement = source.and_then(|source| {
            run.settlements.binary_search_by_key(&source, |&(flow, _)| flow).ok().map(|at| &run.settlements[at].1)
        });
        Posting {
            id: PostingId::Occurrence { transaction, flow: id, ordinal: runtime.ordinal, source },
            flow: &runtime.flow,
            posted: Posted { out: runtime.flow.out.qty, arrive: runtime.flow.arrive.qty, state },
            settlement,
            runtime: Some(runtime),
            order: Some(source.map_or(
                (
                    (book.txns[transaction].flows.start().index()
                        + source_len(book, transaction).saturating_sub(1) as usize) as u32,
                    AFTER_TXN + id.index() as i64,
                ),
                |source| (source.index() as u32, AFTER_SOURCE + id.index() as i64),
            )),
        }
    }

    /// Where it stands among the postings of its day: a line by its number, and a flow a law derived right after the line it
    /// came from, in the order it posted. What no line began comes after every line, and nothing comes after a pad.
    pub fn sequence(&self, run: &Run) -> (u32, i64) {
        match self.id {
            PostingId::Journal(id) => (id.index() as u32, 0),
            PostingId::Occurrence { flow, .. } => self.order.unwrap_or((u32::MAX - 1, flow.index() as i64)),
            PostingId::Derived(id) => match run.offspring[id.index()].root {
                Cause::Flow(root) => (root.index() as u32, AFTER_DERIVED + id.index() as i64),
                _ => (u32::MAX - 1, id.index() as i64),
            },
        }
    }

    /// The offspring record behind a derived posting.
    pub fn offspring(&self, run: &'a Run) -> Option<&'a Offspring> {
        match self.id {
            PostingId::Derived(id) => run.offspring.get(id.index()),
            PostingId::Journal(_) | PostingId::Occurrence { .. } => None,
        }
    }

    /// The flow's pooled metadata, including any runtime override on a kept occurrence.
    pub fn flow_ref(&self, book: &'a Book, run: &'a Run) -> axiom_model::FlowRef<'a> {
        self.runtime
            .map_or_else(|| book.flow_ref(self.flow), |runtime| book.runtime_flow_ref(runtime, &run.runtime_details))
    }

    /// What left `flow.from`, as solved.
    pub fn out(&self) -> Amount {
        Amount::new(self.posted.out, self.flow.out.unit)
    }

    /// What reached `flow.to`, as solved.
    pub fn arrive(&self) -> Amount {
        Amount::new(self.posted.arrive, self.flow.arrive.unit)
    }

    /// Whether the flow has happened, and stands, at the end of `day`.
    pub fn is_real_on(&self, day: Day) -> bool {
        self.flow.day <= day && self.posted.state.is_real_on(day)
    }

    /// Whether the flow is written but not yet real at the end of `day`.
    pub fn is_pending_on(&self, day: Day) -> bool {
        self.flow.day <= day && self.posted.state.is_pending_on(day)
    }

    /// The other end of the flow, seen from `place`.
    pub fn counterparty(&self, place: Id<Place>) -> Id<Place> {
        if self.flow.from == place { self.flow.to } else { self.flow.from }
    }

    /// The place at one end of the flow.
    pub fn place(&self, end: End) -> Id<Place> {
        match end {
            End::From => self.flow.from,
            End::To => self.flow.to,
        }
    }

    /// What the flow did at `end`, as solved: what the place lost (negative) or gained (positive).
    pub fn change(&self, end: End) -> Amount {
        match end {
            End::From => Amount::new(-self.posted.out, self.flow.out.unit),
            End::To => self.arrive(),
        }
    }

    /// What happened at `place`: once for each end of the flow that is there.
    pub fn changes_at(self, place: Id<Place>) -> impl Iterator<Item = Amount> {
        [End::From, End::To].into_iter().filter(move |&end| self.place(end) == place).map(move |end| self.change(end))
    }
}

/// A runtime flow retains a written-row identity only when its source location
/// and structural metadata identify a row in the kept journal transaction.
/// Runtime ordinals order the occurrence's flows; they do not stand in for
/// journal offsets. Additional template rows remain occurrence-only.
fn source_flow(book: &Book<'_>, transaction: Id<Txn>, runtime: &RuntimeFlow) -> Option<Id<Flow>> {
    if runtime.txn.source_txn() != Some(transaction) {
        return None;
    }
    let txn = book.txns.get(transaction)?;
    txn.flows.ids().find(|&source| {
        let written = &book.flows[source];
        let same_purpose =
            written.purpose.map(|p| (p.purpose, p.of)) == runtime.flow.purpose.map(|p| (p.purpose, p.of));
        written.txn == transaction
            && written.loc == runtime.flow.loc
            && written.from == runtime.flow.from
            && written.to == runtime.flow.to
            && same_purpose
    })
}

fn source_len(book: &Book<'_>, transaction: Id<Txn>) -> u32 {
    book.txns[transaction].flows.len()
}

/// A pad, seen as the flow it stands for: from its counter place into the
/// place the assertion is about (or out of it, for a negative gap).
pub fn pad_ends(pad: &Pad) -> [(Id<Place>, Amount); 2] {
    let (gain, loss) = (pad.amount, Amount::new(-pad.amount.qty, pad.amount.unit));
    [(pad.place, gain), (pad.counter, loss)]
}

/// Every journal flow with its posting, in journal order.
pub fn postings<'a>(book: &'a Book, run: &'a Run) -> impl Iterator<Item = Posting<'a>> {
    // The settlements are by flow, as the flows are: one walk through both.
    let mut settlements = run.settlements.iter().peekable();
    book.flows.iter().zip(run.posted.iter()).map(move |((id, flow), &posted)| {
        let settlement = settlements.next_if(|&&(found, _)| found == id).map(|(_, settlement)| settlement);
        Posting { id: PostingId::Journal(id), flow, posted, settlement, runtime: None, order: None }
    })
}

/// The journal flow that began what `cause` says: the flow itself, or the one a chain of derived flows started from.
pub fn journal_root(run: &Run, cause: Cause) -> Option<Id<Flow>> {
    match cause {
        Cause::Derived(offspring) => run.offspring.get(offspring.index()).and_then(|offspring| offspring.root.flow()),
        cause => cause.flow(),
    }
}

/// What laws derived from each journal flow: runs of the run's offspring, by the flow they started from. A flow is
/// posted once, and what it derives is posted right after it, so each flow's offspring are one run.
pub struct Derivatives<'a> {
    run: &'a Run,
    /// The runs, by journal flow.
    groups: Vec<(Id<Flow>, Range<usize>)>,
}

impl<'a> Derivatives<'a> {
    pub fn of(run: &'a Run) -> Derivatives<'a> {
        let mut groups: Vec<(Id<Flow>, Range<usize>)> = Vec::new();
        for (at, offspring) in run.offspring.iter().enumerate() {
            let Cause::Flow(root) = offspring.root else { continue };
            match groups.last_mut() {
                Some((last, range)) if *last == root => range.end = at + 1,
                _ => groups.push((root, at..at + 1)),
            }
        }
        groups.sort_unstable_by_key(|(root, _)| *root);
        Derivatives { run, groups }
    }

    /// What was derived from journal flow `flow`, in the order it posted.
    pub fn after(&self, flow: Id<Flow>) -> impl Iterator<Item = Posting<'a>> {
        let found = self.groups.binary_search_by_key(&flow, |(root, _)| *root).ok();
        let run = self.run;
        found
            .into_iter()
            .flat_map(move |at| self.groups[at].1.clone())
            .map(move |at| Posting::derived(run, Id::new(at as u32)))
    }

    /// What was derived from flows that are no line of the journal (an occurrence's, a hypothetical flow), in the order it posted.
    pub fn apart(&self) -> Vec<Posting<'a>> {
        let run = self.run;
        let apart = run.offspring.iter().enumerate().filter(|(_, offspring)| !matches!(offspring.root, Cause::Flow(_)));
        apart.map(|(at, _)| Posting::derived(run, Id::new(at as u32))).collect()
    }
}

/// Every flow that moved, in journal order, each flow a law derived right after the flow it came from. Kept contract
/// rows are replaced by their materialized occurrence flows where source identity is known; other occurrence flows have
/// their own typed identity and do not claim a journal row. A book with no kept occurrence and no derived flows has
/// exactly the journal's [`postings`].
pub fn all_postings<'a>(book: &'a Book, run: &'a Run) -> impl Iterator<Item = Posting<'a>> {
    let derivatives = Derivatives::of(run);
    let apart = derivatives.apart();
    let occurrence_rows = kept_occurrence_rows(book, run);
    let mut occurrence_at = 0;
    let mut all = Vec::new();
    for posting in postings(book, run) {
        let id = posting.id.journal().expect("journal iterator yields journal postings");
        if !occurrence_rows.get(occurrence_at).is_some_and(|row| row.anchor == id.index() as u32) {
            all.push(posting);
            all.extend(derivatives.after(id));
            continue;
        }
        let mut replaced = false;
        let start = occurrence_at;
        while occurrence_rows.get(occurrence_at).is_some_and(|row| row.anchor == id.index() as u32) {
            let row = occurrence_rows[occurrence_at];
            occurrence_at += 1;
            if row.position == OccurrencePosition::Trailing {
                continue;
            }
            replaced |= row.position == OccurrencePosition::Replace;
            let mut occurrence =
                Posting::promised(book, run, row.transaction, row.id, row.state.unwrap_or(posting.posted.state));
            if row.position == OccurrencePosition::Before {
                occurrence.order = Some((row.anchor, BEFORE_SOURCE + row.ordinal as i64));
            }
            all.push(occurrence);
        }
        if !replaced {
            all.push(posting);
        }
        all.extend(derivatives.after(id));
        for row in
            occurrence_rows[start..occurrence_at].iter().filter(|row| row.position == OccurrencePosition::Trailing)
        {
            let mut occurrence =
                Posting::promised(book, run, row.transaction, row.id, row.state.unwrap_or(posting.posted.state));
            occurrence.order = Some((row.anchor, AFTER_TXN + row.id.index() as i64));
            all.push(occurrence);
        }
    }
    for row in &occurrence_rows[occurrence_at..] {
        all.push(Posting::promised(book, run, row.transaction, row.id, row.state.unwrap_or(State::Actual)));
    }
    all.extend(apart);
    all.into_iter()
}

#[derive(Clone, Copy)]
struct OccurrenceFlow {
    id: Id<RuntimeFlow>,
    ordinal: u32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OccurrencePosition {
    Before,
    Replace,
    Trailing,
}

#[derive(Clone, Copy)]
struct OccurrenceRow {
    id: Id<RuntimeFlow>,
    transaction: Id<Txn>,
    ordinal: u32,
    anchor: u32,
    position: OccurrencePosition,
    state: Option<State>,
}

fn kept_occurrence_rows(book: &Book<'_>, run: &Run) -> Vec<OccurrenceRow> {
    let mut rows = Vec::new();
    for promise in &run.promises {
        let Some((_, txn)) = promise.kept else { continue };
        let flows = &book.txns[txn].flows;
        let empty = flows.is_empty();
        let flow_start = flows.start().index() as u32;
        let trailing = (flows.start().index() + flows.len().saturating_sub(1) as usize) as u32;
        let mut flows: Vec<_> = promise
            .flows
            .ids()
            .map(|id| {
                let runtime = &run.promised_flows[id.index()];
                (OccurrenceFlow { id, ordinal: runtime.ordinal }, source_flow(book, txn, runtime))
            })
            .collect();
        flows.sort_by_key(|(flow, _)| flow.ordinal);
        let mut next_source = None;
        for (flow, source) in flows.into_iter().rev() {
            let (anchor, position) = if let Some(source) = source {
                next_source = Some(source);
                (source.index() as u32, OccurrencePosition::Replace)
            } else if let Some(source) = next_source {
                (source.index() as u32, OccurrencePosition::Before)
            } else if empty {
                (flow_start, OccurrencePosition::Before)
            } else {
                (trailing, OccurrencePosition::Trailing)
            };
            rows.push(OccurrenceRow {
                id: flow.id,
                transaction: txn,
                ordinal: flow.ordinal,
                anchor,
                position,
                state: empty.then_some(State::Actual),
            });
        }
    }
    rows.sort_by_key(|row| (row.anchor, row.position.sort_rank(), row.transaction, row.ordinal, row.id));
    rows
}

impl OccurrencePosition {
    fn sort_rank(self) -> u8 {
        match self {
            OccurrencePosition::Before => 0,
            OccurrencePosition::Replace => 1,
            OccurrencePosition::Trailing => 2,
        }
    }
}
