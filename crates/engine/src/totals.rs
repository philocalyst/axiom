//! Running sums: window totals per subject, and tallies.
//!
//! Both are kept in the base currency, and both follow a flow's *recognition*
//! (the days it belongs to), not the day it moved. A flow recognized over a
//! range counts in each window its days touch, in proportion to the days: the
//! share falling in the current window at once, and the rest as the fold
//! reaches later windows. Windows roll: each remembers the days it covers, and
//! a read from another window finds only what was recognized into it. The fold
//! visits days in order, so nothing is ever recomputed.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::hash::{Hash, Hasher};

use axiom_core::calendar;
use axiom_core::{Day, Days, Groups, Id, Map, Period, Qty, Set, Sym, spread};
use axiom_model::{Book, Dir, Entity, Fault, Place, Purpose, Subject, Table, Window};

use crate::facts::{LawFacts, TotalsRead};
use crate::state::unordered;
use crate::within::Within;

/// `amount` cut by the calendar years `over` touches: the first day of each
/// year's part, and its share.
pub(crate) fn by_year(amount: Qty, over: Days) -> impl Iterator<Item = (Day, Qty)> {
    // A flow that belongs to one day belongs to one year: no calendar to consult.
    let one_day = over.single().map(|day| (day, amount));
    let years = one_day.map_or_else(|| Some(calendar::Window::covering(Period::Year, over)), |_| None);
    let cut = years.into_iter().flatten().map(move |year| {
        let part = year.days();
        (part.first().max(over.first()), spread(amount, over, part))
    });
    one_day.into_iter().chain(cut)
}

/// Value that entered and left, over one window.
#[derive(Clone, Copy, Default, Hash)]
struct Flowed {
    values: [i128; 2],
}

fn direction_index(dir: Dir) -> usize {
    match dir {
        Dir::In => 0,
        Dir::Out => 1,
    }
}

impl Flowed {
    fn side(&mut self, dir: Dir) -> &mut i128 {
        &mut self.values[direction_index(dir)]
    }

    fn value(&self, dir: Dir) -> i128 {
        self.values[direction_index(dir)]
    }
}

/// One window's sums, and the days they belong to.
#[derive(Clone, Copy, Hash)]
struct Rolling {
    days: Days,
    flowed: Flowed,
}

impl Rolling {
    /// The window before the first: no day a flow can be on is in it, so the
    /// first flow rolls the subject into a real one.
    const NEVER: Rolling = Rolling { days: Days::on(Day::MIN), flowed: Flowed { values: [0; 2] } };

    /// The window `days`, holding what earlier flows recognized into it.
    fn of(days: Days, ahead: &[Accrual]) -> Rolling {
        let mut flowed = Flowed::default();
        for accrual in ahead {
            *flowed.side(accrual.dir) += i128::from(spread(accrual.amount, accrual.over, days).0);
        }
        Rolling { days, flowed }
    }
}

/// Value recognized over days that had not come when its flow was counted.
#[derive(Clone, Copy, Hash)]
struct Accrual {
    dir: Dir,
    amount: Qty,
    over: Days,
}

/// One subject's windows. `closed` is the year that just ended, kept for the
/// laws that close it late.
#[derive(Clone, Hash)]
struct Windows {
    month: Rolling,
    year: Rolling,
    closed: Rolling,
    ever: Flowed,
    ahead: Vec<Accrual>,
    /// The subject waits in [`Reaching`] for the next month, which value recognized ahead of time has reached.
    reaching: bool,
}

impl Windows {
    const NONE: Windows = Windows {
        month: Rolling::NEVER,
        year: Rolling::NEVER,
        closed: Rolling::NEVER,
        ever: Flowed { values: [0; 2] },
        ahead: Vec::new(),
        reaching: false,
    };

    /// Moves the current windows on to the ones containing `day`. Once a month
    /// or year, and kept out of line so that its calendar arithmetic is not
    /// worked out ahead of time on every flow.
    #[cold]
    #[inline(never)]
    fn roll(&mut self, day: Day) {
        if !self.month.days.contains(day) {
            self.month = Rolling::of(Window::Month.around(day), &self.ahead);
        }
        if !self.year.days.contains(day) {
            let year = Rolling::of(Window::Year.around(day), &self.ahead);
            let old = std::mem::replace(&mut self.year, year);
            self.closed = if old.days.last().add_days(1) == year.days.first() { old } else { Rolling::NEVER };
        }
        self.ahead.retain(|accrual| accrual.over.last() >= self.month.days.first());
    }

    /// Counts a flow. Returns whether some of it was recognized after the
    /// month it moved in, and so is now waiting for the windows ahead.
    fn add(&mut self, day: Day, dir: Dir, amount: Qty, over: Days) -> bool {
        *self.ever.side(dir) += i128::from(amount.0);
        if !self.month.days.contains(day) || !self.year.days.contains(day) {
            self.roll(day);
        }
        // Counted on the day it moved, in the windows that day is in: nearly every flow.
        if over.single() == Some(day) {
            *self.month.flowed.side(dir) += i128::from(amount.0);
            *self.year.flowed.side(dir) += i128::from(amount.0);
            return false;
        }
        for rolling in [&mut self.month, &mut self.year, &mut self.closed] {
            *rolling.flowed.side(dir) += i128::from(spread(amount, over, rolling.days).0);
        }
        let ahead = over.last() > self.month.days.last();
        if ahead {
            self.ahead.push(Accrual { dir, amount, over });
        }
        ahead
    }

    /// What was recognized into the window containing `day`, which may be
    /// the year that just closed.
    fn read(&self, dir: Dir, window: Window, day: Day) -> Result<Qty, Fault> {
        let rolling = match window {
            Window::Ever => return qty(self.ever.value(dir)),
            Window::Month => &self.month,
            Window::Year if self.closed.days.contains(day) => &self.closed,
            Window::Year => &self.year,
        };
        // A window nothing was counted into yet holds only what was recognized ahead of it.
        let flowed = if rolling.days.contains(day) {
            rolling.flowed
        } else {
            Rolling::of(window.around(day), &self.ahead).flowed
        };
        qty(flowed.value(dir))
    }
}

/// The subjects some law reads flow totals of, and for each place the ones it
/// lies within: fixed by the book's laws, so worked out once, in the plan. A
/// book whose laws never read `total(…)` watches nothing, and a subject nobody
/// reads costs nothing.
pub(crate) struct Watch {
    /// The watched subjects each place lies within: the only ones a flow at
    /// that place can enter or leave.
    through: Groups<Place, Subject>,
    /// Sparse index into `Totals::windows`; most subjects have no law that
    /// reads a flow total and need no rolling state.
    slots: Box<[u32]>,
    subjects: Box<[Subject]>,
    /// The ancestors of flow purposes that some law reads.
    purpose_through: Option<Groups<Purpose, Id<Purpose>>>,
    /// The budget-relevant purpose ancestors whose recognized history is
    /// retained for carry calculations.
    budget_through: Option<Groups<Purpose, Id<Purpose>>>,
    /// Slots whose history a computed budget `total(in|out, …)` may read.
    /// Empty unless a budget formula has a non-purpose total expression.
    budget_total_slots: Box<[bool]>,
    numbering: Numbering,
}

/// How the subjects of a book are numbered: its places, then its entities, assets and contracts.
#[derive(Clone, Copy)]
struct Numbering {
    places: usize,
    entities: usize,
    assets: usize,
    contracts: usize,
}

impl Numbering {
    fn of(book: &Book) -> Numbering {
        let (places, entities) = (book.places.len(), book.entities.len());
        Numbering { places, entities, assets: book.assets.len(), contracts: book.contracts.len() }
    }

    fn len(self) -> usize {
        self.places + self.entities + self.assets + self.contracts
    }

    fn slot(self, subject: Subject) -> usize {
        match subject {
            Subject::Place(place) => place.index(),
            Subject::Entity(entity) => self.places + entity.index(),
            Subject::Asset(asset) => self.places + self.entities + asset.index(),
            Subject::Contract(contract) => self.places + self.entities + self.assets + contract.index(),
        }
    }

    /// The subject whose totals are kept at `slot`.
    fn subject(self, slot: usize) -> Subject {
        let Numbering { places, entities, assets, .. } = self;
        match slot {
            at if at < places => Subject::Place(Id::new(at as u32)),
            at if at < places + entities => Subject::Entity(Id::new((at - places) as u32)),
            at if at < places + entities + assets => Subject::Asset(Id::new((at - places - entities) as u32)),
            at => Subject::Contract(Id::new((at - places - entities - assets) as u32)),
        }
    }
}

impl Watch {
    pub fn of(book: &Book, laws: &[LawFacts], within: &Within) -> Watch {
        let numbering = Numbering::of(book);
        let watched = watched_slots(book, laws, numbering);
        let mut slots = vec![u32::MAX; watched.len()];
        let mut subjects = Vec::new();
        for (at, _) in watched.iter().enumerate().filter(|(_, yes)| **yes) {
            slots[at] = subjects.len() as u32;
            subjects.push(numbering.subject(at));
        }
        let budget_reads_total = book.laws.values().any(|law| {
            law.budget.is_some()
                && law
                    .nodes
                    .values()
                    .any(|node| matches!(node.op, axiom_model::Op::Call(axiom_model::Func::Total(..), _)))
        });
        let budget_total_slots = subjects
            .iter()
            .map(|subject| budget_reads_total && matches!(subject, Subject::Place(_) | Subject::Entity(_)))
            .collect::<Vec<_>>()
            .into_boxed_slice();
        let (purpose_reads, budget_purposes) = purposes_read(book);
        Watch {
            through: Groups::build(
                numbering.places,
                (0..numbering.places as u32).flat_map(|place| {
                    within
                        .subjects(Id::new(place))
                        .iter()
                        .copied()
                        .filter(|&subject| watched[numbering.slot(subject)])
                        .map(move |subject| (Id::new(place), subject))
                }),
            ),
            slots: slots.into(),
            subjects: subjects.into(),
            purpose_through: lineage_groups(book, &purpose_reads),
            budget_through: lineage_groups(book, &budget_purposes),
            budget_total_slots,
            numbering,
        }
    }

    fn slot(&self, subject: Subject) -> Option<usize> {
        let slot = *self.slots.get(self.numbering.slot(subject))?;
        (slot != u32::MAX).then_some(slot as usize)
    }

    pub(crate) fn subjects(&self) -> &[Subject] {
        &self.subjects
    }

    fn stores_budget_total(&self, at: usize) -> bool {
        self.budget_total_slots.get(at).copied().unwrap_or(false)
    }

    pub(crate) fn reads_purpose(&self, purpose: Id<Purpose>) -> bool {
        self.purpose_through.as_ref().is_some_and(|through| !through[purpose].is_empty())
    }

    /// The watched subjects that contain `here` but not `there`: a flow from
    /// `here` to `there` leaves them, and one from `there` to `here` enters them.
    fn crossed(&self, here: Id<Place>, there: Id<Place>) -> impl Iterator<Item = Subject> + '_ {
        let beyond = &self.through[there];
        self.through[here].iter().copied().filter(move |subject| !beyond.contains(subject))
    }

    /// Whether a flow from `from` to `to` leaves, and whether it enters, any
    /// subject a law reads: only then is its value worth computing.
    pub fn sides(&self, from: Id<Place>, to: Id<Place>) -> (bool, bool) {
        (self.crossed(from, to).next().is_some(), self.crossed(to, from).next().is_some())
    }
}

/// Which subjects some law reads a flow total of, by slot.
fn watched_slots(book: &Book, laws: &[LawFacts], numbering: Numbering) -> Vec<bool> {
    let mut watched = vec![false; numbering.len()];
    let (places, entities) = (numbering.places, numbering.entities);
    for rule in book.rules.all() {
        match laws[rule.law.index()].totals {
            TotalsRead::Nothing => {}
            TotalsRead::Subject => watched[numbering.slot(rule.subject)] = true,
            // A kind-wide total reads every place of that kind.
            TotalsRead::Kind => watched[..places].fill(true),
        }
    }
    // Purpose rules are evaluated once for each flow owner at run time;
    // their stored subject is only a placeholder. Reserve owner slots for
    // each such read so a non-placeholder owner's total is never missing.
    for rule in book.rules.table(Table::Purpose) {
        match laws[rule.law.index()].totals {
            TotalsRead::Nothing => {}
            TotalsRead::Subject => watched[places..places + entities].fill(true),
            TotalsRead::Kind => watched[..places].fill(true),
        }
    }
    watched
}

/// The purposes some law reads a total of, and of those the ones a budget needs the history of.
fn purposes_read(book: &Book) -> (Set<Id<Purpose>>, Set<Id<Purpose>>) {
    let mut budget_purposes = Set::default();
    for (_, budget) in book.budgets.iter() {
        budget_purposes.insert(budget.purpose);
        for (_, terms) in budget.terms.within(Days::ALWAYS) {
            if let axiom_model::Limit::Share { of, .. } = terms.limit {
                budget_purposes.insert(of);
            }
        }
    }
    let mut purpose_reads: Set<Id<Purpose>> = Set::default();
    purpose_reads.extend(budget_purposes.iter().copied());
    for law in book.laws.values() {
        for node in law.nodes.values() {
            let axiom_model::Op::Call(axiom_model::Func::PurposeTotal { purpose, .. }, _) = &node.op else {
                continue;
            };
            let purpose = purpose.or_else(|| match law.owner {
                axiom_model::Owner::Purpose(purpose) => Some(purpose),
                _ => None,
            });
            if let Some(purpose) = purpose {
                purpose_reads.insert(purpose);
                if law.budget.is_some() {
                    budget_purposes.insert(purpose);
                }
            }
        }
    }
    (purpose_reads, budget_purposes)
}

/// Each purpose with its ancestors that are in `wanted`, or nothing when none is wanted.
fn lineage_groups(book: &Book, wanted: &Set<Id<Purpose>>) -> Option<Groups<Purpose, Id<Purpose>>> {
    if wanted.is_empty() {
        return None;
    }
    let within = book.purposes.ids().flat_map(|actual| {
        book.purposes
            .lineage(actual)
            .filter(|ancestor| wanted.contains(ancestor))
            .map(move |ancestor| (actual, ancestor))
    });
    Some(Groups::build(book.purposes.len(), within))
}

/// Running flow totals for the subjects a [`Watch`] names.
#[derive(Clone)]
pub(crate) struct Totals {
    windows: Vec<Series>,
    reaching: Reaching,
    purpose: Map<(Id<Entity>, Id<Purpose>), Series>,
}

/// One recognized series for a key. The rolling windows are the hot read
/// cache; the sparse index is retained on the same series only when a budget
/// asks for arbitrary historical spans.
#[derive(Clone, Hash)]
struct Series {
    windows: Windows,
    history: History,
    keeps_history: bool,
}

impl Series {
    fn new(keeps_history: bool) -> Series {
        Series { windows: Windows::NONE.clone(), history: History::default(), keeps_history }
    }

    fn record(&mut self, day: Day, over: Days, dir: Dir, amount: Qty) -> bool {
        if self.keeps_history && !amount.is_zero() {
            self.history.record(over, dir, amount);
        }
        self.windows.add(day, dir, amount, over)
    }

    fn read(&self, dir: Dir, window: Window, day: Day) -> Result<Qty, Fault> {
        self.windows.read(dir, window, day)
    }

    fn read_between(&self, span: Days) -> Result<(Qty, Qty), Fault> {
        if self.keeps_history { self.history.read(span) } else { Ok((Qty::ZERO, Qty::ZERO)) }
    }
}

/// Sparse recognition history. Ordinary single-day facts arrive in journal
/// order and are folded into compact block-prefix summaries. Ranged and
/// out-of-order facts stay on a retained slow path; neither requires a
/// per-flow scratch Vec.
const HISTORY_BLOCK: usize = 64;

#[derive(Clone, Default, Hash)]
struct History {
    days: Vec<DayFact>,
    blocks: Vec<BlockPrefix>,
    slow: Vec<RecognitionFact>,
    overflowed: bool,
}

#[derive(Clone, Copy, Hash)]
struct DayFact {
    day: Day,
    values: [i64; 2],
}

#[derive(Clone, Copy, Hash)]
struct BlockPrefix {
    values: [i128; 2],
}

#[derive(Clone, Copy, Hash)]
struct RecognitionFact {
    over: Days,
    dir: Dir,
    amount: Qty,
}

impl History {
    fn record(&mut self, over: Days, dir: Dir, amount: Qty) {
        let Some(day) = over.single() else {
            self.slow.push(RecognitionFact { over, dir, amount });
            return;
        };
        let Some(last_index) = self.days.len().checked_sub(1) else {
            let mut fact = DayFact { day, values: [0; 2] };
            *fact.side_mut(dir) = amount.0;
            self.days.push(fact);
            return;
        };
        let last_day = self.days[last_index].day;
        if day < last_day {
            self.slow.push(RecognitionFact { over, dir, amount });
            return;
        }
        if day == last_day {
            let Some(next) = self.days[last_index].value(dir).checked_add(amount.0) else {
                self.slow.push(RecognitionFact { over, dir, amount });
                return;
            };
            *self.days[last_index].side_mut(dir) = next;
            if (last_index + 1) % HISTORY_BLOCK == 0 {
                let Some(prefix) = self.blocks.last_mut() else {
                    self.overflowed = true;
                    return;
                };
                let Some(next) = prefix.value(dir).checked_add(i128::from(amount.0)) else {
                    self.overflowed = true;
                    return;
                };
                *prefix.side_mut(dir) = next;
            }
            return;
        }

        let mut fact = DayFact { day, values: [0; 2] };
        *fact.side_mut(dir) = amount.0;
        self.days.push(fact);
        if self.days.len().is_multiple_of(HISTORY_BLOCK) {
            let previous = self.blocks.last().copied().unwrap_or(BlockPrefix { values: [0; 2] });
            let first = self.days.len() - HISTORY_BLOCK;
            let mut block = BlockPrefix { values: [0; 2] };
            for fact in &self.days[first..] {
                for (value, &fact_value) in block.values.iter_mut().zip(&fact.values) {
                    let Some(next) = value.checked_add(i128::from(fact_value)) else {
                        self.overflowed = true;
                        return;
                    };
                    *value = next;
                }
            }
            let mut values = [0; 2];
            for ((value, &previous), &block) in values.iter_mut().zip(&previous.values).zip(&block.values) {
                let Some(next) = previous.checked_add(block) else {
                    self.overflowed = true;
                    return;
                };
                *value = next;
            }
            self.blocks.push(BlockPrefix { values });
        }
    }

    /// Prefix through the first `count` chronological day buckets. A fixed
    /// block edge scan keeps retained storage near one fact per date while
    /// range reads remain O(log n) in history length.
    fn prefix(&self, count: usize) -> Result<[i128; 2], Fault> {
        let complete = count / HISTORY_BLOCK;
        let mut sums =
            complete.checked_sub(1).and_then(|index| self.blocks.get(index)).map_or([0, 0], |prefix| prefix.values);
        let edge_start = complete * HISTORY_BLOCK;
        for fact in &self.days[edge_start..count] {
            for (sum, &value) in sums.iter_mut().zip(&fact.values) {
                *sum = sum.checked_add(i128::from(value)).ok_or(Fault::Overflow)?;
            }
        }
        Ok(sums)
    }

    fn read(&self, span: Days) -> Result<(Qty, Qty), Fault> {
        if self.overflowed {
            return Err(Fault::Overflow);
        }
        let start = self.days.partition_point(|fact| fact.day < span.first());
        let end = self.days.partition_point(|fact| fact.day <= span.last());
        let upper = self.prefix(end)?;
        let lower = self.prefix(start)?;
        let mut values = [0; 2];
        for index in 0..2 {
            values[index] = upper[index].checked_sub(lower[index]).ok_or(Fault::Overflow)?;
        }
        for fact in &self.slow {
            let Some(overlap) = fact.over.intersect(span) else { continue };
            let amount = i128::from(spread(fact.amount, fact.over, overlap).0);
            let total = &mut values[direction_index(fact.dir)];
            *total = total.checked_add(amount).ok_or(Fault::Overflow)?;
        }
        Ok((qty(values[direction_index(Dir::In)])?, qty(values[direction_index(Dir::Out)])?))
    }
}

fn qty(value: i128) -> Result<Qty, Fault> {
    i64::try_from(value).map(Qty).map_err(|_| Fault::Overflow)
}

impl DayFact {
    fn value(&self, dir: Dir) -> &i64 {
        &self.values[direction_index(dir)]
    }

    fn side_mut(&mut self, dir: Dir) -> &mut i64 {
        &mut self.values[direction_index(dir)]
    }
}

impl BlockPrefix {
    fn value(&self, dir: Dir) -> &i128 {
        &self.values[direction_index(dir)]
    }

    fn side_mut(&mut self, dir: Dir) -> &mut i128 {
        &mut self.values[direction_index(dir)]
    }
}

/// What the running totals hold: the windows, which are all the future reads.
impl Hash for Totals {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.windows.hash(state);
        unordered(self.purpose.iter()).hash(state);
    }
}

/// The first day of the next month that some subject enters with value already
/// recognized into it, earliest first. A subject is here once, and again after
/// each month for as long as value reaches on.
#[derive(Clone)]
struct Reaching {
    months: BinaryHeap<Reverse<(Day, ReachKey)>>,
    /// The earliest of them: what every moment of the fold asks about.
    soonest: Day,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ReachKey {
    Subject(u32),
    Purpose(u32, u32),
}

pub(crate) enum Reached {
    Subject(Subject, Day),
    Purpose(Id<Entity>, Id<Purpose>, Day),
}

impl Reaching {
    fn new() -> Reaching {
        Reaching { months: BinaryHeap::new(), soonest: Day::MAX }
    }

    /// Notes that one sparse subject or purpose enters the month beginning on `from`.
    fn push(&mut self, from: Day, key: ReachKey) {
        self.months.push(Reverse((from, key)));
        self.soonest = self.soonest.min(from);
    }

    /// The earliest month that begins by `day`, and whose subject it is for.
    fn pop(&mut self, day: Day) -> Option<(Day, ReachKey)> {
        let Reverse(next) = self.months.peek().copied().filter(|&Reverse((from, _))| from <= day)?;
        self.months.pop();
        self.soonest = self.months.peek().map_or(Day::MAX, |&Reverse((from, _))| from);
        Some(next)
    }
}

impl Totals {
    pub fn new(watch: &Watch) -> Totals {
        Totals {
            windows: watch
                .subjects()
                .iter()
                .enumerate()
                .map(|(at, _)| Series::new(watch.stores_budget_total(at)))
                .collect(),
            reaching: Reaching::new(),
            purpose: Map::default(),
        }
    }

    /// Counts a flow moved on `day` and recognized over `over`: `out` leaves
    /// every watched subject containing `from` but not `to`, and `arrive`
    /// enters every watched subject containing `to` but not `from`. A side
    /// whose value is unknown (`None`) is left out.
    pub fn record(
        &mut self,
        watch: &Watch,
        (from, to): (Id<Place>, Id<Place>),
        (day, over): (Day, Days),
        out: Option<Qty>,
        arrive: Option<Qty>,
    ) {
        let sides = [(Dir::Out, from, to, out), (Dir::In, to, from, arrive)];
        for (dir, here, there, value) in sides {
            let Some(value) = value else { continue };
            for subject in watch.crossed(here, there) {
                let Some(at) = watch.slot(subject) else {
                    continue;
                };
                let series = &mut self.windows[at];
                if series.record(day, over, dir, value) && !series.windows.reaching {
                    series.windows.reaching = true;
                    self.reaching.push(series.windows.month.days.last().add_days(1), ReachKey::Subject(at as u32));
                }
            }
        }
    }

    /// Counts one contract occurrence flow for its governing contract. Unlike
    /// entity totals, this window contains only that contract's movements.
    pub fn record_contract(
        &mut self,
        watch: &Watch,
        contract: axiom_core::Id<axiom_model::Contract>,
        day: Day,
        over: Days,
        dir: Dir,
        amount: Qty,
    ) {
        let Some(at) = watch.slot(Subject::Contract(contract)) else {
            return;
        };
        self.record_slot(at, day, over, dir, amount);
    }

    fn record_slot(&mut self, at: usize, day: Day, over: Days, dir: Dir, amount: Qty) {
        if amount.is_zero() {
            return;
        }
        let series = &mut self.windows[at];
        if series.record(day, over, dir, amount) && !series.windows.reaching {
            series.windows.reaching = true;
            self.reaching.push(series.windows.month.days.last().add_days(1), ReachKey::Subject(at as u32));
        }
    }

    /// Counts a recognized flow for the purposes some law reads. A child
    /// purpose contributes to each requested ancestor, while an unrelated
    /// purpose allocates and updates no rolling state.
    pub fn record_purpose(
        &mut self,
        watch: &Watch,
        owner: Id<Entity>,
        actual: Id<Purpose>,
        (day, over): (Day, Days),
        dir: Dir,
        amount: Qty,
    ) {
        if amount.is_zero() {
            return;
        }
        let Some(purpose_through) = watch.purpose_through.as_ref() else {
            return;
        };
        for &purpose in &purpose_through[actual] {
            let keeps_history = watch.budget_through.as_ref().is_some_and(|through| through[actual].contains(&purpose));
            let from = {
                let series = self.purpose.entry((owner, purpose)).or_insert_with(|| Series::new(keeps_history));
                if keeps_history && !series.keeps_history {
                    series.keeps_history = true;
                }
                if series.record(day, over, dir, amount) && !series.windows.reaching {
                    series.windows.reaching = true;
                    Some(series.windows.month.days.last().add_days(1))
                } else {
                    None
                }
            };
            if let Some(from) = from {
                self.reaching.push(from, ReachKey::Purpose(owner.index() as u32, purpose.index() as u32));
            }
        }
    }

    /// The amount of this purpose that entered and left the owner's boundary.
    pub fn read_purpose(
        &self,
        owner: Id<Entity>,
        purpose: Id<Purpose>,
        window: Window,
        day: Day,
    ) -> Result<(Qty, Qty), Fault> {
        self.purpose.get(&(owner, purpose)).map_or(Ok((Qty::ZERO, Qty::ZERO)), |series| {
            Ok((series.read(Dir::In, window, day)?, series.read(Dir::Out, window, day)?))
        })
    }

    /// Recognized purpose movement intersecting an arbitrary budget span.
    /// This history is stored only for purposes named by a budget's own limit
    /// or by a share limit, so normal books keep the rolling-only footprint.
    pub fn read_purpose_between(
        &self,
        owner: Id<Entity>,
        purpose: Id<Purpose>,
        span: Days,
    ) -> Result<(Qty, Qty), Fault> {
        self.purpose.get(&(owner, purpose)).map_or(Ok((Qty::ZERO, Qty::ZERO)), |series| series.read_between(span))
    }

    /// Flow through a single watched subject over a historical span. This is
    /// retained only for a computed budget formula that reads entity totals.
    pub fn read_subject_between(&self, watch: &Watch, subject: Subject, dir: Dir, span: Days) -> Result<Qty, Fault> {
        watch.slot(subject).and_then(|at| self.windows.get(at)).map_or(Ok(Qty::ZERO), |series| {
            series.read_between(span).map(|(incoming, outgoing)| match dir {
                Dir::In => incoming,
                Dir::Out => outgoing,
            })
        })
    }

    /// Whether some month begins by `day` with value recognized into it ahead of time.
    #[inline]
    pub fn reaches_by(&self, day: Day) -> bool {
        self.reaching.soonest <= day
    }

    /// The next month that begins by `day` with value recognized into it ahead
    /// of time, and the subject it is for. Each month is handed out once, and
    /// the subject comes back for the month after while value still reaches it.
    pub fn reached(&mut self, watch: &Watch, day: Day) -> Option<Reached> {
        let (from, key) = self.reaching.pop(day)?;
        let month = Window::Month.around(from);
        match key {
            ReachKey::Subject(at) => {
                let series = &mut self.windows[at as usize];
                let windows = &mut series.windows;
                windows.reaching = windows.ahead.iter().any(|accrual| accrual.over.last() > month.last());
                if windows.reaching {
                    self.reaching.push(month.last().add_days(1), key);
                }
                Some(Reached::Subject(watch.subjects[at as usize], from))
            }
            ReachKey::Purpose(owner, purpose) => {
                let (owner, purpose) = (Id::new(owner), Id::new(purpose));
                let series = self.purpose.get_mut(&(owner, purpose))?;
                let windows = &mut series.windows;
                windows.reaching = windows.ahead.iter().any(|accrual| accrual.over.last() > month.last());
                if windows.reaching {
                    self.reaching.push(month.last().add_days(1), key);
                }
                Some(Reached::Purpose(owner, purpose, from))
            }
        }
    }

    /// What entered or left `subject` in the window containing `day`.
    pub fn read(&self, watch: &Watch, subject: Subject, dir: Dir, window: Window, day: Day) -> Result<Qty, Fault> {
        watch.slot(subject).map_or(Ok(Qty::ZERO), |at| self.windows[at].read(dir, window, day))
    }
}

/// What `count` effects have added up to, keyed by `(owner, year, name)`. A
/// tally is a name in a year for one owner; which system's law counted it is
/// kept on the [`Effect`](crate::Effect) for reports, not in the lookup.
#[derive(Clone, Default)]
pub(crate) struct Tallies {
    sums: Map<(Id<Entity>, i32, Sym), Qty>,
}

impl Hash for Tallies {
    fn hash<H: Hasher>(&self, state: &mut H) {
        unordered(self.sums.iter().filter(|(_, qty)| !qty.is_zero())).hash(state);
    }
}

impl Tallies {
    pub fn add(&mut self, owner: Id<Entity>, year: i32, name: Sym, qty: Qty) {
        *self.sums.entry((owner, year, name)).or_default() += qty;
    }

    pub fn read(&self, owner: Id<Entity>, year: i32, name: Sym) -> Qty {
        self.sums.get(&(owner, year, name)).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(year: i32, month: u32, day: u32) -> Day {
        Day::from_ymd(year, month, day).unwrap()
    }

    fn days(first: Day, last: Day) -> Days {
        Days::new(first, last).unwrap()
    }

    #[test]
    fn a_range_is_cut_by_the_years_it_touches() {
        let over = days(day(2025, 11, 1), day(2026, 1, 31));
        let years: Vec<_> = by_year(Qty(12_000), over).map(|(from, part)| (from.ymd(), part.0)).collect();
        assert_eq!(years, [((2025, 11, 1), 7_957), ((2026, 1, 1), 4_043)]);
        let once: Vec<_> = by_year(Qty(12_000), Days::on(day(2026, 3, 9))).collect();
        assert_eq!(once, [(day(2026, 3, 9), Qty(12_000))]);
    }

    #[test]
    fn a_window_reads_what_was_recognized_into_it_including_ahead_of_time() {
        let mut windows = Windows::NONE;
        // 71 days: 12 in December, 31 in January, 28 in February.
        let prepaid = days(day(2025, 12, 20), day(2026, 2, 28));
        windows.add(day(2025, 12, 20), Dir::In, Qty(7_000), prepaid);
        windows.add(day(2025, 12, 21), Dir::In, Qty(500), Days::on(day(2025, 12, 21)));
        let read = |windows: &Windows, window, d| windows.read(Dir::In, window, d).unwrap().0;
        assert_eq!(read(&windows, Window::Month, day(2025, 12, 31)), 500 + 1_183);
        assert_eq!(
            read(&windows, Window::Month, day(2026, 1, 20)),
            3_056,
            "January is empty so far: only what was recognized ahead of it"
        );
        assert_eq!(read(&windows, Window::Year, day(2026, 3, 1)), 5_817);
        windows.add(day(2026, 1, 5), Dir::In, Qty(100), Days::on(day(2026, 1, 5)));
        assert_eq!(
            read(&windows, Window::Month, day(2026, 1, 20)),
            3_156,
            "the accrual joined the month that rolled in"
        );
        assert_eq!(read(&windows, Window::Year, day(2025, 12, 31)), 1_683, "the year that just closed stays readable");
        assert_eq!(read(&windows, Window::Year, day(2026, 6, 1)), 5_917);
        assert_eq!(read(&windows, Window::Ever, day(2026, 1, 20)), 7_600);
    }

    #[test]
    fn a_flow_recognized_entirely_in_a_closed_window_counts_in_no_current_one() {
        let mut windows = Windows::NONE;
        windows.add(day(2026, 1, 15), Dir::Out, Qty(300_000), days(day(2025, 1, 1), day(2025, 12, 31)));
        assert_eq!(windows.read(Dir::Out, Window::Year, day(2026, 1, 15)).unwrap(), Qty::ZERO);
        assert_eq!(windows.read(Dir::Out, Window::Ever, day(2026, 1, 15)).unwrap(), Qty(300_000));
    }

    #[test]
    fn a_running_total_that_exceeds_qty_range_is_a_fault() {
        let mut windows = Windows::NONE;
        let start = day(2026, 1, 8);
        for offset in 0..100 {
            let at = Day(start.0 + offset);
            windows.add(at, Dir::In, Qty(Qty::LIMIT), Days::on(at));
        }
        assert_eq!(windows.read(Dir::In, Window::Ever, day(2026, 4, 30)), Err(Fault::Overflow));
        assert_eq!(windows.read(Dir::In, Window::Year, day(2026, 4, 30)), Err(Fault::Overflow));
    }

    #[test]
    fn opposite_signed_direction_totals_can_overflow_when_netted() {
        let mut series = Series::new(false);
        let at = day(2026, 4, 30);
        for _ in 0..92 {
            series.record(at, Days::on(at), Dir::In, Qty(-Qty::LIMIT));
            series.record(at, Days::on(at), Dir::Out, Qty(Qty::LIMIT));
        }
        let incoming = series.read(Dir::In, Window::Ever, at).unwrap();
        let outgoing = series.read(Dir::Out, Window::Ever, at).unwrap();
        assert_eq!(incoming, Qty(-9_200_000_000_000_000_000));
        assert_eq!(outgoing, Qty(9_200_000_000_000_000_000));
        assert_eq!(outgoing.0.checked_sub(incoming.0), None);
    }

    #[test]
    fn indexed_budget_ranges_match_the_linear_recognition_scan() {
        let origin = day(2025, 1, 1);
        let mut history = History::default();
        let mut facts = Vec::new();
        // Deliberately add records in a permuted order. Single-day entries
        // include refunds; ranged records exercise the slow path and exact
        // calendar spread rounding.
        for step in 0..2_000i32 {
            let offset = if step > 13 && step % 23 == 0 { step - 13 } else { step };
            let first = Day(origin.0 + offset);
            let is_range = step % 7 == 0;
            let over = if is_range { days(first, Day(first.0 + 1 + step % 5)) } else { Days::on(first) };
            let dir = if step % 3 == 0 { Dir::In } else { Dir::Out };
            let magnitude = i64::from((step % 97) + 1) * 37;
            let amount = Qty(if step % 11 == 0 { -magnitude } else { magnitude });
            history.record(over, dir, amount);
            facts.push(RecognitionFact { over, dir, amount });
        }

        for offset in (0..2_000i32).step_by(19) {
            let first = Day(origin.0 + offset);
            let last = Day((origin.0 + offset + 143).min(origin.0 + 2_005));
            let span = days(first, last);
            let mut incoming = 0i128;
            let mut outgoing = 0i128;
            for fact in &facts {
                let Some(overlap) = fact.over.intersect(span) else { continue };
                let amount = i128::from(spread(fact.amount, fact.over, overlap).0);
                match fact.dir {
                    Dir::In => incoming += amount,
                    Dir::Out => outgoing += amount,
                }
            }
            assert_eq!(
                history.read(span),
                Ok((qty(incoming).unwrap(), qty(outgoing).unwrap())),
                "all facts span={span:?}"
            );
        }
    }

    #[test]
    fn indexed_history_checks_the_final_base_amount_range() {
        let target = day(2025, 1, 2);
        let mut history = History::default();
        history.record(Days::on(target), Dir::Out, Qty(i64::MAX));
        history.record(Days::on(target), Dir::Out, Qty(1));
        assert_eq!(history.read(Days::on(target)), Err(Fault::Overflow));

        let mut cancel = History::default();
        cancel.record(Days::on(target), Dir::Out, Qty(i64::MAX));
        cancel.record(Days::on(target), Dir::Out, Qty(1));
        cancel.record(Days::on(target), Dir::Out, Qty(-1));
        assert_eq!(cancel.read(Days::on(target)), Ok((Qty::ZERO, Qty(i64::MAX))));
    }

    #[test]
    fn one_series_matches_naive_calendar_and_arbitrary_span_totals() {
        let origin = day(2024, 1, 1);
        let mut series = Series::new(true);
        let mut facts = Vec::new();
        let mut seed = 0x9e37_79b9_u32;
        for offset in 0..900i32 {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            let moved = Day(origin.0 + offset);
            let dir = if seed & 1 == 0 { Dir::In } else { Dir::Out };
            let amount = Qty(i64::from((seed % 20_001) as i32 - 10_000));
            let width = (seed >> 4) % 75;
            let over = days(moved, Day(moved.0 + width as i32));
            series.record(moved, over, dir, amount);
            facts.push(RecognitionFact { over, dir, amount });

            let month = Window::Month.around(moved);
            let year = Window::Year.around(moved);
            let expected = |span: Days, requested: Dir| -> Qty {
                Qty(facts
                    .iter()
                    .filter(|fact| fact.dir == requested)
                    .map(|fact| {
                        fact.over.intersect(span).map_or(0, |overlap| spread(fact.amount, fact.over, overlap).0)
                    })
                    .sum())
            };
            for requested in [Dir::In, Dir::Out] {
                assert_eq!(
                    series.read(requested, Window::Month, moved).unwrap(),
                    expected(month, requested),
                    "month at {moved:?}"
                );
                assert_eq!(
                    series.read(requested, Window::Year, moved).unwrap(),
                    expected(year, requested),
                    "year at {moved:?}"
                );
                assert_eq!(
                    series.read(requested, Window::Ever, moved).unwrap(),
                    Qty(facts.iter().filter(|fact| fact.dir == requested).map(|fact| fact.amount.0).sum()),
                    "ever at {moved:?}"
                );
            }
            let range_first = Day((origin.0 + offset.saturating_sub(110)).max(origin.0));
            let span = days(range_first, moved);
            assert_eq!(
                series.read_between(span).unwrap(),
                (expected(span, Dir::In), expected(span, Dir::Out)),
                "arbitrary span {span:?}"
            );
        }
    }

    /// Manual operation-level comparison against the prior exact linear scan.
    /// Run in release mode with `cargo test -p axiom-engine budget_history_scale_check --release -- --ignored --nocapture`.
    #[test]
    #[ignore = "manual 100k/1M budget-history operation and capacity check"]
    fn budget_history_scale_check() {
        for count in [100_000usize, 1_000_000] {
            for facts_per_day in [1usize, 100] {
                let day_count = count / facts_per_day;
                let started = std::time::Instant::now();
                let mut history = History::default();
                for index in 0..count {
                    let day = Day((index / facts_per_day) as i32);
                    let dir = if index % 3 == 0 { Dir::In } else { Dir::Out };
                    let amount = Qty(if index % 11 == 0 { -2 } else { 3 });
                    history.record(Days::on(day), dir, amount);
                }
                let built = started.elapsed();

                let mut facts = Vec::with_capacity(count);
                for index in 0..count {
                    let day = Day((index / facts_per_day) as i32);
                    let dir = if index % 3 == 0 { Dir::In } else { Dir::Out };
                    let amount = Qty(if index % 11 == 0 { -2 } else { 3 });
                    facts.push(RecognitionFact { over: Days::on(day), dir, amount });
                }
                let index_bytes = history.days.capacity() * std::mem::size_of::<DayFact>()
                    + history.blocks.capacity() * std::mem::size_of::<BlockPrefix>()
                    + history.slow.capacity() * std::mem::size_of::<RecognitionFact>();
                let linear_bytes = facts.capacity() * std::mem::size_of::<RecognitionFact>();
                let max_start = day_count.saturating_sub(100).max(1) as i32;
                let query_span = |query: i32| {
                    let first = Day((query * 7_919) % max_start);
                    days(first, Day(first.0 + 99))
                };

                let index_started = std::time::Instant::now();
                let mut index_checksum = (0i128, 0i128);
                for query in 0..100i32 {
                    let (incoming, outgoing) = history.read(query_span(query)).unwrap();
                    index_checksum.0 += i128::from(incoming.0);
                    index_checksum.1 += i128::from(outgoing.0);
                }
                let index_100 = index_started.elapsed();

                let linear_started = std::time::Instant::now();
                let mut linear_checksum = (0i128, 0i128);
                for query in 0..100i32 {
                    let span = query_span(query);
                    for fact in &facts {
                        if let Some(overlap) = fact.over.intersect(span) {
                            let amount = i128::from(spread(fact.amount, fact.over, overlap).0);
                            match fact.dir {
                                Dir::In => linear_checksum.0 += amount,
                                Dir::Out => linear_checksum.1 += amount,
                            }
                        }
                    }
                }
                let linear_100 = linear_started.elapsed();

                assert_eq!(index_checksum, linear_checksum);
                eprintln!(
                    "facts={count} facts_per_day={facts_per_day} unique_days={day_count} index_retained_capacity_bytes={index_bytes} linear_fact_capacity_bytes={linear_bytes} index_build={built:?} indexed_100_queries={index_100:?} exact_linear_100_queries={linear_100:?}"
                );
            }
        }
    }
}
