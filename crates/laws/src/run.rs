//! Evaluating the strata, in order.
//!
//! 1. **Tallies.** Each law that watches a flow admits the rows its leading conditions let through, found once by
//!    scanning the columns ([`crate::view`]), and is asked about those rows in the order of the days, interleaved with
//!    the gains and with what happens to assets ([`assets`]). A law that only counts the amount is a filtered sum; a
//!    count lands in (owner, year, tally), the year taken from the days the flow pays for, split across years by day with
//!    the cumulative rounding of [`Book::recognized`]. A law that watches a balance (`always`) is asked at the end of
//!    each day its place changed, and one that watches restricted money (`on spend`) when a flow spends it.
//! 2. **Limits.** A `require` or `warn` in those laws reads the running tally, so the first row that makes it fail is
//!    its first crossing. It is reported once per (law, step, subject, window), and the last comparison it made is
//!    the window's reading.
//! 3. **Days set for laws.** A `by` law on the day it names, an `each` law at the end of every month or year, each
//!    over the tallies as they stood that day ([`timed`]).
//! 4. **Closings.** For each year with anything counted, and each closing day on or before `through`, the closing laws
//!    run in the order of what they read and write, over the tallies as they stood that day.
//!
//! Stages 1 and 2 are not one walk over the flows. The laws are in strata ([`crate::strata`]), and the laws of a stratum
//! that do not read what one another count are asked apart, each component of them on a thread of its own ([`walk`]),
//! every one of them reading what the strata below it counted and what it has counted itself, as of the place in the
//! order of firing it is asked at. What each leaves (its counts, and what is to be said) is put back in that order
//! ([`merge`]) before anything is said, so that the counts, the diagnostics and the figures are those of a single walk.
//! What stays in order is stages 3 and 4, which read all that was counted and count into it for the laws after them.
//!
//! Nothing here reads a clock: `through` is the horizon, and a day after it has not happened.

mod assets;
mod effects;
mod merge;
mod said;
mod timed;
mod walk;

use std::collections::{HashMap, HashSet};

use axiom_core::{Bits, Day, Id, Qty, par};
use axiom_engine::{Modality, Place, Unit};
use axiom_model::{At, Book, Carry, Class, Gain, Line, Lines, OPENING, Rule, Taking, Unsold};
use axiom_syntax::{Code, Diagnostic};

use crate::assets::{Assets, Consumed, Realization, Sale};
use crate::depreciation::Over;
use crate::eval::{Eval, Occasion, Sight};
use crate::held::Held;
use crate::ir::{Law, LawId, Laws, Origin, Owner, Resident, Trigger};
use crate::outcome::{Closing, Outcome, Owed, Reading, Tallies, TallyTotal};
use crate::sourcing::Sourcing;
use crate::tally::{Count, Ledger, Pos, Store};
use crate::value::Val;
use crate::view::{Columns, View};

use effects::{Say, Told};
use walk::Walk;

/// Evaluates the book's laws over its flows and gains, up to and including `through`.
pub fn evaluate(book: &Book, laws: &Laws, through: Day) -> Outcome {
    evaluate_on(par::available(), book, laws, through)
}

/// [`evaluate`] on at most `workers` threads: the outcome is the same on any number.
pub(crate) fn evaluate_on(workers: usize, book: &Book, laws: &Laws, through: Day) -> Outcome {
    let Some(resident) = laws.resident.clone() else { return unresident(book, laws, through) };
    let shared = Shared::new(workers, book, laws, through, resident);
    let mut streams: Vec<Vec<(Pos, Count)>> = Vec::new();
    let mut items: Vec<effects::Item> = Vec::new();
    let mut assets = shared.assets.clone();
    for stratum in &laws.strata {
        // A stratum reads the tallies its laws read, from what the strata below counted.
        let read: HashSet<u32> = stratum.iter().flatten().flat_map(|&law| laws.law(law).reads.iter().map(|tally| tally.0)).collect();
        let ledger = Ledger::new(&streams, |tally| read.contains(&tally.0));
        let components = shared.by_weight(stratum);
        for walked in par::map_on(workers.min(components.len()), &components, |component| Walk::new(&shared, component, &ledger, &assets).run()) {
            streams.push(walked.counts);
            items.extend(walked.items);
            // Only the component that consumes changes what the assets have left, and the strata above read it from here.
            assets = walked.assets.unwrap_or(assets);
        }
    }
    items.sort_unstable_by_key(|item| item.at);
    let counts = merge::counts(workers, streams);
    let mut run = Run::new(&shared, assets, Store::from_counts(workers, counts));
    items.into_iter().for_each(|item| run.say(item.said));
    run.realize();
    run.timed();
    run.closings();
    run.finish()
}

/// What a run says when no entity lives in a system: nothing is counted, and why.
fn unresident(book: &Book, laws: &Laws, through: Day) -> Outcome {
    let said = Diagnostic::note(Code::NoResident, "no entity lives in a system, so no system's laws apply").help("write `lives us` under the entity whose return this is");
    Outcome {
        through,
        owner: None,
        tallies: Tallies::of(laws, Vec::new()),
        counts: Vec::new(),
        readings: Vec::new(),
        owed: Vec::new(),
        consumed: Vec::new(),
        assets: Assets::bought(book, through).report(),
        gains: book.gains.clone(),
        carried: Vec::new(),
        unsold: Vec::new(),
        sales: Vec::new(),
        closings: Vec::new(),
        laws: laws.laws.iter().map(|l| (l.name.clone(), laws.system_name(l.system).to_owned())).collect(),
        diagnostics: vec![said],
    }
}

/// When and where a law fired: the day, the year it counts toward, and the flow, gain and line behind it.
#[derive(Clone, Copy)]
struct Moment {
    day: Day,
    year: i32,
    row: Option<u32>,
    gain: Option<u32>,
    at: Option<At>,
}

impl Moment {
    /// A day a law was set for: nothing on the books caused it.
    fn on(day: Day, year: i32) -> Moment {
        Moment { day, year, row: None, gain: None, at: None }
    }
}

/// What is asked at the end of a day, once its flows are in.
#[derive(Clone, Copy)]
enum Later {
    /// The laws that watch gains, asked about a lot a sale relieved.
    Gain(usize),
    /// The laws of a purpose, asked about a use of an asset.
    Measure(usize),
    /// A law that consumes, asked about one part of an asset (by its place in the assets) over `over`.
    Consume { law: LawId, asset: usize, part: usize, over: Over },
    /// The laws that watch gains, asked about an asset sold.
    Sale { asset: usize, sale: Sale },
}

/// A `Later`, with the day it is asked after and its place among the occasions of the walk.
struct Event {
    what: Later,
    when: u64,
}

/// The places among the laws of a kind of occasion: which list a law was found in, and where in it.
const SYSTEM: u32 = 0;
const PURPOSE: u32 = 1 << 21;
const TO: u32 = 2 << 21;
const FROM: u32 = 3 << 21;
const OF: u32 = 4 << 21;

/// The occasion a flow is, among the occasions of a walk: after everything asked before the flows of its row.
fn row_when(row: usize) -> u64 {
    (row as u64) << 32 | 0xFFFF_FFFF
}

/// The end of a day on which a place changed, where the laws that watch its balance are asked.
struct Settle {
    day: Day,
    place: Place,
    /// The last flow of the day to change it.
    row: usize,
    when: u64,
}

/// The laws that watch flows, indexed once, each with the rows it admits.
struct Index {
    system: Vec<LawId>,
    place: Vec<Vec<LawId>>,
    purpose: Vec<LawId>,
    views: Vec<Option<View>>,
}

impl Index {
    /// The laws that watch flows, by who they govern, and the rows each admits. The views are the heavy part (a scan of
    /// the columns for each law), and each is made on a thread of its own.
    fn new(workers: usize, book: &Book, laws: &Laws, resident: &Resident) -> Index {
        let watching = |l: &Law| l.trigger.on_flows();
        let mut system = Vec::new();
        for g in &resident.governing {
            for (i, l) in laws.laws.iter().enumerate() {
                if l.system == g.system && l.owner == Owner::System && watching(l) {
                    system.push(LawId(i as u32));
                }
            }
        }
        let mut place = vec![Vec::new(); book.places.len()];
        for (i, l) in laws.laws.iter().enumerate().filter(|(_, l)| watching(l) && matches!(l.owner, Owner::Kind(_) | Owner::Place(_))) {
            for p in subjects(book, resident, l) {
                place[p.0 as usize].push(LawId(i as u32));
            }
        }
        let purpose: Vec<LawId> = (0..laws.laws.len()).filter(|&i| matches!(laws.laws[i].owner, Owner::Purpose(_))).map(|i| LawId(i as u32)).collect();
        let columns = Columns { book, laws, owner: resident.place };
        let mut watched: Vec<LawId> = system.iter().chain(&purpose).chain(place.iter().flatten()).copied().collect();
        watched.sort();
        watched.dedup();
        watched.retain(|&id| matches!(laws.law(id).trigger, Trigger::In | Trigger::Out | Trigger::Flow));
        let mut views: Vec<Option<View>> = laws.laws.iter().map(|_| None).collect();
        for (&id, view) in watched.iter().zip(par::map_on(workers.min(watched.len()), &watched, |&id| columns.view(laws.law(id)))) {
            views[id.0 as usize] = Some(view);
        }
        Index { system, place, purpose, views }
    }

    /// The view of a law that watches flows; none for a law that waits for a sale, a balance or a day.
    fn view(&self, law: LawId) -> Option<&View> {
        self.views[law.0 as usize].as_ref()
    }
}

/// The rows each sale wrote, by the line the sale was written on: where a gain finds what it was sold for.
struct Sales {
    rows: HashMap<Id<Line>, Vec<usize>>,
}

impl Sales {
    fn new(book: &Book, through: Day) -> Sales {
        let mut rows: HashMap<Id<Line>, Vec<usize>> = book.gains.iter().map(|g| (g.line, Vec::new())).collect();
        let f = &book.flows;
        for i in 0..f.len() {
            if f.modality[i] == Modality::Actual
                && f.day[i] <= through
                && let Some(written) = rows.get_mut(&Lines::id(f.source[i]))
            {
                written.push(i);
            }
        }
        Sales { rows }
    }

    /// The rows of the line a sale was written on.
    fn of(&self, line: Id<Line>) -> &[usize] {
        self.rows.get(&line).map_or(&[], Vec::as_slice)
    }
}

/// What every walk reads and none changes: built once, before any law is asked, and shared by all of them at once.
struct Shared<'a> {
    book: &'a Book,
    laws: &'a Laws,
    through: Day,
    resident: Resident,
    /// Whether a place is the household's: the resident's, or a member's, and not a party's.
    mine: Vec<bool>,
    held: Held,
    /// Where the income of each flow and each gain is sourced.
    sourcing: Sourcing,
    index: Index,
    sales: Sales,
    /// The assets as they were bought, before any law has taken from them.
    assets: Assets,
    /// The gains the laws are asked about: the book's, until a walk of the lots that a law carries a loss into replaces some.
    gains: Vec<Gain>,
    /// The commodities that walk was of, and what the places held of them at the horizon.
    carried: Vec<Unit>,
    unsold: Vec<Unsold>,
    /// What is asked after the flows of each day, in order, and the places the balances are asked at.
    events: Vec<Event>,
    settles: Vec<Settle>,
    /// The flows the laws are asked about: actual, and not an opening, by the horizon.
    eligible: Bits,
    /// The eligible flows that spent restricted money, when a law watches that.
    spending: Bits,
    /// What was wrong with the sales of assets.
    diagnostics: Vec<Diagnostic>,
}

impl<'a> Shared<'a> {
    fn new(workers: usize, book: &'a Book, laws: &'a Laws, through: Day, resident: Resident) -> Shared<'a> {
        let (assets, diagnostics) = Assets::new(book, through);
        let mine: Vec<bool> = book
            .places
            .iter()
            .enumerate()
            .map(|(i, p)| p.class != Class::Outside && Place(i as u32) != OPENING && resident.household.contains(&book.owner(Place(i as u32))))
            .collect();
        let f = &book.flows;
        let eligible = Bits::from_fn(f.len(), |i| f.modality[i] == Modality::Actual && f.day[i] <= through && f.from[i] != OPENING && f.to[i] != OPENING);
        // A system that income of the household is sourced to files a nonresident's return for the year, whoever the resident
        // lives under: the systems that govern are known only once the sources are.
        let sourcing = Sourcing::new(book, &book.gains);
        let earned = Bits::from_fn(f.len(), |i| eligible.contains(i) && (mine[f.from[i].0 as usize] || mine[f.to[i].0 as usize]));
        let resident = resident.sourced(sourcing.years(book, &earned, through).into_iter().map(|(system, year)| (Origin::System(system), year)));
        let spends = laws.laws.iter().any(|law| law.trigger == Trigger::Spend);
        let spending = if spends { Bits::from_fn(f.len(), |i| eligible.contains(i) && !book.draws(i).is_empty()) } else { Bits::none(f.len()) };
        // The balances and the views of the laws are built apart from one another, and from the rest.
        let (held, (index, sales)) = par::join(|| Held::new(book), || (Index::new(workers, book, laws, &resident), Sales::new(book, through)));
        let mut shared = Shared {
            book,
            laws,
            through,
            resident,
            mine,
            held,
            sourcing,
            index,
            sales,
            assets,
            gains: book.gains.clone(),
            carried: Vec::new(),
            unsold: Vec::new(),
            events: Vec::new(),
            settles: Vec::new(),
            eligible,
            spending,
            diagnostics,
        };
        shared.carry();
        shared.sourcing = std::mem::take(&mut shared.sourcing).with_gains(book, &shared.gains);
        shared.events = shared.timeline();
        shared.settles = shared.settles();
        shared
    }

    /// Whose tallies a law counts into when it fires for `subject`: the resident's, for a system's or a purpose's
    /// law, and the place's owner's for a law written for a kind of place or under one.
    fn owner_for(&self, law: &Law, subject: Place) -> Place {
        match law.owner {
            Owner::System | Owner::Purpose(_) => self.resident.place,
            Owner::Kind(_) | Owner::Place(_) => self.book.owner(subject),
        }
    }

    /// Whether a law is in force on the day: a law that extends a kind (`extend person`) governs the places of the kind
    /// only on the days its system governs the return; every other law is in force wherever it is asked.
    fn in_force(&self, law: LawId, day: Day) -> bool {
        let law = self.laws.law(law);
        !law.extension || self.resident.governs(law.system, day)
    }

    /// The places a law governs: the resident for a system's, every place of a kind, or the one place.
    fn subjects(&self, law: &Law) -> Vec<Place> {
        subjects(self.book, &self.resident, law)
    }

    /// Walks again the commodities a law carries a loss in, each asked of the laws as it is realized, and takes their
    /// gains in place of the book's. A commodity is admitted when a law carries a loss the book realized in it: a loss
    /// is carried only where one is realized, and until a first is carried the walk is the book's own. The laws are
    /// asked before any tally is counted, so a carry reads none.
    ///
    /// This is a walk of the lots in the order of the days, each lot taking the loss of the sale before it: it is the
    /// lots stage's, and the order is what it computes.
    fn carry(&mut self) {
        if !self.laws.laws.iter().any(Law::carries) {
            return;
        }
        let (units, walked) = {
            let rule: Rule<'_> = &|gain: &Gain| self.carried(gain);
            let mut units: Vec<Unit> = self.gains.iter().filter(|g| g.taking == Taking::Sale && g.sold <= self.through && g.gain() < Qty::ZERO && rule(g).is_some()).map(|g| g.unit).collect();
            units.sort();
            units.dedup();
            if units.is_empty() {
                return;
            }
            let walked = self.book.walk(self.through, &units, Some(rule));
            (units, walked)
        };
        // The sales come first and what was paid or withdrawn after, as the book has them.
        let (withdrawals, mut sold): (Vec<Gain>, Vec<Gain>) = std::mem::take(&mut self.gains).into_iter().filter(|g| g.taking != Taking::Sale || !units.contains(&g.unit)).partition(|g| g.taking != Taking::Sale);
        sold.extend(walked.gains);
        sold.sort_by_key(|g| (g.sold, g.line));
        self.gains = sold.into_iter().chain(withdrawals).collect();
        (self.carried, self.unsold) = (units, walked.unsold);
    }

    /// What the laws that carry say of a slice sold at a loss. The first law that carries anything wins: the system's
    /// laws come first, widest system first, then the laws written for the place.
    fn carried(&self, gain: &Gain) -> Option<Carry> {
        let (occ, _) = self.occasion(gain);
        let nothing = Store::default();
        let sight = Sight { book: self.book, laws: self.laws, store: &nothing, held: &self.held, sourcing: &self.sourcing };
        self.gain_laws(gain.place, gain.sold).into_iter().filter(|&(law, ..)| self.laws.law(law).carries()).find_map(|(law, subject, _)| {
            let l = self.laws.law(law);
            let eval = Eval::new(sight, l, self.owner_for(l, subject), subject, (gain.sold, gain.sold.year()), occ);
            eval.fire().carries.into_iter().next()
        })
    }

    /// What a law that watches gains is told of a slice sold: the taxable gain, how long it was held, what took it out,
    /// and the row of the sale it was a part of, which says where the proceeds went.
    fn occasion(&self, gain: &Gain) -> (Occasion, Option<usize>) {
        let f = &self.book.flows;
        let rows = self.sales.of(gain.line);
        let row = rows.iter().copied().find(|&i| f.from[i] == gain.place && f.unit[i] == gain.unit).or_else(|| rows.first().copied());
        let occ = Occasion {
            from: Some(gain.place),
            to: row.map(|i| f.to[i]),
            purpose: row.map(|i| f.purpose[i]),
            code: self.book.lines[gain.line].code,
            amount: Some(Val::Money(gain.units, gain.unit)),
            gain: Some(gain.taxable()),
            proceeds: Some(gain.proceeds),
            held: Some(gain.sold.since(gain.held_since)),
            taking: Some(gain.taking),
            ..Occasion::default()
        };
        (occ, row)
    }

    /// The laws that watch gains and govern what `place` realized on `day`, each with its rank among them: the resident's
    /// system laws if the place is the household's, and those written for the place or its kind.
    fn gain_laws(&self, place: Place, day: Day) -> Vec<(LawId, Place, u32)> {
        let mut laws: Vec<(LawId, Place, u32)> = Vec::new();
        if self.mine[place.0 as usize] {
            let governing = self.index.system.iter().enumerate().filter(|&(_, &l)| self.resident.governs(self.laws.law(l).system, day));
            laws.extend(governing.map(|(at, &l)| (l, self.resident.place, SYSTEM + at as u32)));
        }
        laws.extend(self.index.place[place.0 as usize].iter().map(|&l| (l, place, TO + l.0)));
        laws.retain(|&(law, ..)| self.laws.law(law).trigger == Trigger::Gain && self.in_force(law, day));
        laws
    }

    fn has_requirement(&self, law: &Law) -> bool {
        law.steps.iter().any(|s| matches!(s.kind, crate::ir::StepKind::Require { .. }))
    }

    /// Whether the line says `!`: a law it would break is waived for it.
    fn waived(&self, line: Id<Line>) -> bool {
        self.book.lines[line].waived
    }

    fn within(&self, mut place: Place, root: Place) -> bool {
        loop {
            if place == root {
                return true;
            }
            match self.book.places[place.0 as usize].at {
                Some(next) if next != place => place = next,
                _ => return false,
            }
        }
    }

    /// The household a member's own count is mirrored into: the joint return reads one tally that every member's pay and
    /// accounts counted into, while a limit that is the member's reads only theirs.
    fn house(&self, count: &Count) -> Option<Place> {
        let personal = matches!(self.laws.law(count.law).owner, Owner::Kind(_) | Owner::Place(_));
        self.book.household(count.owner).filter(|_| personal)
    }

    /// The person of the return a count is also counted for: the one the flow behind it is `for`, when the return is filed
    /// for them or claims them. Whose money a flow is, or who it is spent on, is told by its tie; a person's own tally is
    /// what `filers(...)`, `filers-total(...)` and `dependents-total(...)` read, so the pay written `for jordan` is
    /// Jordan's and the tuition `for riley` is Riley's, while the household's tally holds both.
    fn attributed(&self, count: &Count) -> Option<Place> {
        let tie = self.book.flows.tie[count.row? as usize];
        let person = self.resident.place;
        let theirs = |people: &[Place]| people.contains(&tie);
        (tie != Place::NONE && tie != count.owner && (theirs(self.resident.filers(person)) || theirs(self.resident.dependents(person)))).then_some(tie)
    }

    /// The components of a stratum, those with the most to do first, so that the threads that draw the last ones are the
    /// ones with the least left to wait for.
    fn by_weight<'s>(&self, stratum: &'s [Vec<LawId>]) -> Vec<&'s [LawId]> {
        let weight = |component: &[LawId]| -> u32 { component.iter().filter_map(|&law| self.index.view(law)).map(|view| view.rows.count()).sum() };
        let mut components: Vec<&[LawId]> = stratum.iter().map(Vec::as_slice).collect();
        components.sort_by_key(|component| std::cmp::Reverse(weight(component)));
        components
    }

    /// Where each question of the days sits among the flows: after the flows of every day before it and before those of
    /// any day after, which is just before the first flow dated later than it. The rows are in the order of the days, so
    /// each is found by a search.
    fn timeline(&self) -> Vec<Event> {
        let book = self.book;
        let gains = (0..self.gains.len()).filter(|&g| self.gains[g].sold <= self.through).map(|g| (self.gains[g].sold, Later::Gain(g)));
        let measures = (0..book.measures.len()).filter(|&m| book.measures[m].day <= self.through).map(|m| (book.measures[m].day, Later::Measure(m)));
        let mut later: Vec<(Day, Later)> = gains.chain(measures).chain(self.asset_schedule()).collect();
        // On the day of a sale, what the laws consume of the asset is taken before the sale reads its basis.
        later.sort_by_key(|(day, l)| (*day, matches!(l, Later::Sale { .. })));
        let days = &book.flows.day[..self.reached()];
        later.into_iter().enumerate().map(|(k, (day, what))| Event { what, when: (days.partition_point(|&d| d <= day) as u64) << 32 | (1 + k as u64) }).collect()
    }

    /// How many of the flows are dated on or before the horizon.
    fn reached(&self) -> usize {
        self.book.flows.day.partition_point(|&d| d <= self.through)
    }

    /// The end of every day on which a place with a law that watches its balance changed, in the order the days come.
    fn settles(&self) -> Vec<Settle> {
        let f = &self.book.flows;
        let watched = |place: Place| self.index.place[place.0 as usize].iter().any(|&l| self.laws.law(l).trigger == Trigger::Always);
        let mut settles = Vec::new();
        // The places whose balance changed today, and for each the flow that last changed it.
        let mut last: Vec<Option<usize>> = vec![None; self.book.places.len()];
        let mut changed: Vec<Place> = Vec::new();
        let mut settle = |day: Day, anchor: usize, changed: &mut Vec<Place>, last: &mut [Option<usize>]| {
            changed.sort();
            settles.extend(changed.drain(..).filter_map(|place| Some(Settle { day, place, row: last[place.0 as usize].take()?, when: (anchor as u64) << 32 })));
        };
        let mut today = None;
        for i in 0..self.reached() {
            if let Some(day) = today.filter(|&d| d != f.day[i]) {
                settle(day, i, &mut changed, &mut last);
            }
            today = Some(f.day[i]);
            if f.modality[i] == Modality::Actual {
                for place in [f.from[i], f.to[i]].into_iter().filter(|&p| watched(p)) {
                    if last[place.0 as usize].replace(i).is_none() {
                        changed.push(place);
                    }
                }
            }
        }
        if let Some(day) = today {
            settle(day, self.reached(), &mut changed, &mut last);
        }
        settles
    }
}

/// The run once every walk is done: what has been counted, in the order the laws would have counted it, and what the
/// laws set for days and for the close of a year still add to it, one after another.
struct Run<'a> {
    shared: &'a Shared<'a>,
    book: &'a Book,
    laws: &'a Laws,
    through: Day,
    store: Store,
    owed: Vec<Owed>,
    consumed: Vec<Consumed>,
    realizations: Vec<Realization>,
    readings: HashMap<(LawId, u32, Place, i32), Reading>,
    reading_order: Vec<(LawId, u32, Place, i32)>,
    diagnostics: Vec<Diagnostic>,
    told: Told,
    /// Figures that came from an earlier year's row, said once for the param, the year and the keys.
    stale: HashSet<(u32, i32, [Option<crate::ir::Sym>; 3])>,
    closings: Vec<Closing>,
    /// What the laws left of the assets, for the sales that were realized.
    assets: Assets,
}

impl<'a> Run<'a> {
    fn new(shared: &'a Shared<'a>, assets: Assets, store: Store) -> Run<'a> {
        Run {
            shared,
            book: shared.book,
            laws: shared.laws,
            through: shared.through,
            store,
            owed: Vec::new(),
            consumed: Vec::new(),
            realizations: Vec::new(),
            readings: HashMap::new(),
            reading_order: Vec::new(),
            diagnostics: shared.diagnostics.clone(),
            told: Told::default(),
            stale: HashSet::new(),
            closings: Vec::new(),
            assets,
        }
    }

    /// What the run says of what a fire left, in the order the fires came.
    fn say(&mut self, say: Say) {
        match say {
            Say::Diagnostic(d) => self.diagnostics.push(d),
            Say::Owed(owed) => self.owed.push(owed),
            Say::Consumed(consumed) => self.consumed.push(consumed),
            Say::Reading(reading) => {
                let key = (reading.law, reading.step, reading.subject, reading.year);
                if self.readings.insert(key, reading).is_none() {
                    self.reading_order.push(key);
                }
            }
            Say::Stale { param, asked, keys, used } => {
                if self.stale.insert((param, asked, keys)) {
                    self.diagnostics.push(self.shared.stale_note(param, asked, keys, used));
                }
            }
        }
    }

    /// The assets sold, each with the basis it was sold at: what the laws had left of its parts by the day of the sale,
    /// which is what they have left, for no law consumes from an asset after it is sold.
    fn realize(&mut self) {
        for event in &self.shared.events {
            if let Later::Sale { asset, sale } = event.what {
                let acquired = self.assets.held[asset].parts[0].day;
                self.realizations.push(Realization { sale, acquired, basis: self.assets.basis(asset, sale.day) });
            }
        }
    }

    fn finish(mut self) -> Outcome {
        let mut entries: Vec<TallyTotal> = Vec::new();
        let keys: Vec<_> = self.store.keys().copied().collect();
        for key in keys {
            let (owner, year, tally) = key;
            let cutoff = self.closings.iter().find(|c| c.year == year).map_or(self.through, |c| c.day.min(self.through));
            let total = self.store.as_of(key, cutoff);
            entries.push(TallyTotal { owner, year, tally, total });
        }
        entries.sort_by_key(|e| (e.year, e.tally, e.owner));
        let mut readings: Vec<Reading> = self.reading_order.iter().map(|k| self.readings[k]).collect();
        readings.sort_by_key(|r| (r.year, r.law, r.step, r.subject));
        self.diagnostics.sort_by_key(|d| (d.severity, d.primary().map(|l| (l.file, l.span.start))));
        let shared = self.shared;
        Outcome {
            through: self.through,
            owner: Some(shared.resident.place),
            tallies: Tallies::of(self.laws, entries),
            counts: self.store.counts,
            readings,
            owed: self.owed,
            consumed: self.consumed,
            assets: shared.assets.report(),
            gains: shared.gains.clone(),
            carried: shared.carried.clone(),
            unsold: shared.unsold.clone(),
            sales: self.realizations,
            closings: self.closings,
            laws: self.laws.laws.iter().map(|l| (l.name.clone(), self.laws.system_name(l.system).to_owned())).collect(),
            diagnostics: self.diagnostics,
        }
    }
}

/// The first day of the window a violation is reported once in: the month of a law that runs each month, else the year.
fn window(trigger: Trigger, moment: Moment) -> Day {
    match trigger {
        Trigger::Each(axiom_model::Period::Month) => moment.day.month_start(),
        _ => Day::from_ymd(moment.year, 1, 1).unwrap_or(moment.day),
    }
}

/// The places a law governs: the resident for a system's, every place of a kind, or the one place.
fn subjects(book: &Book, resident: &Resident, law: &Law) -> Vec<Place> {
    match law.owner {
        Owner::System => vec![resident.place],
        Owner::Place(p) => vec![p],
        Owner::Kind(k) => (0..book.places.len() as u32).map(Place).filter(|&p| book.places[p.0 as usize].kind.is_some_and(|pk| book.kinds.is_a(pk, k))).collect(),
        Owner::Purpose(_) => Vec::new(),
    }
}

/// The calendar years a flow pays for, with the part of its amount that falls in each, in order.
fn slices(book: &Book, row: usize, mut each: impl FnMut(u32, i32, Qty)) {
    let (a, b) = book.reach(row);
    if a.year() == b.year() {
        return each(0, a.year(), book.flows.amount[row]);
    }
    let years = (a.year()..=b.year()).filter_map(|y| {
        let q = book.recognized(row, Day::from_ymd(y, 1, 1)?, Day::from_ymd(y, 12, 31)?);
        (!q.is_zero()).then_some((y, q))
    });
    for (slice, (year, amount)) in years.enumerate() {
        each(slice as u32, year, amount);
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axiom_model::Source;

    use super::*;

    fn example(dir: &str) -> Book {
        let files = axiom_model::project(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(dir)).unwrap();
        let sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
        Book::read(&sources)
    }

    /// Everything an outcome says, as lines of text, so that two outcomes can be told apart or not.
    fn said(outcome: &Outcome) -> Vec<String> {
        let mut said: Vec<String> = outcome.counts.iter().map(|c| format!("count {c:?}")).collect();
        said.extend(outcome.tallies.entries.iter().map(|e| format!("tally {e:?}")));
        said.extend(outcome.readings.iter().map(|r| format!("reading {r:?}")));
        said.extend(outcome.owed.iter().map(|o| format!("owed {o:?}")));
        said.extend(outcome.consumed.iter().map(|c| format!("consumed {c:?}")));
        said.extend(outcome.gains.iter().map(|g| format!("gain {g:?}")));
        said.extend(outcome.sales.iter().map(|s| format!("sale {s:?}")));
        said.extend(outcome.closings.iter().map(|c| format!("closing {c:?}")));
        said.extend(outcome.diagnostics.iter().map(|d| format!("diagnostic {d:?}")));
        said
    }

    #[test]
    fn the_outcome_is_the_same_on_one_thread_and_on_many() {
        for dir in ["02-household", "04-freelancer", "05-family", "06-investor", "07-landlord", "08-expat", "09-shared", "10-budgeter", "11-sam"] {
            let book = example(dir);
            let (laws, _) = crate::compile(&book);
            let through = book.frontier.add_days(400);
            let alone = said(&evaluate_on(1, &book, &laws, through));
            assert!(alone.iter().filter(|line| line.starts_with("count")).count() > 10, "{dir} counts something");
            for workers in [2, 3, 11, 64] {
                assert_eq!(said(&evaluate_on(workers, &book, &laws, through)), alone, "{dir} on {workers} threads");
            }
        }
    }
}
