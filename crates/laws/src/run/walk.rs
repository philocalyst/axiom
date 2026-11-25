//! One component of a stratum, asked about the occasions its laws watch, in the order of the days.
//!
//! A walk is the whole of what one thread does with its laws: it goes through the flows its laws admit, and the
//! gains, the uses of assets, the sales and the ends of days they are also asked about, in the order those come, and asks
//! each law of each, as a single walk of every law would. The order is the walk's whole point. A law that reads a tally
//! reads what was counted before the occasion, by the laws below it from the [`Ledger`] and by the laws it shares a
//! component with from the running sums the walk keeps; a law that consumes or watches a sale reads what the assets
//! have left, which the walk keeps for its own consuming laws and the walks above read from the stratum that consumed.
//!
//! A walk changes nothing it shares. It owns what it counts, what it has to say, its running sums and its copy of the
//! assets, and returns them; the run puts the counts and the sayings of all the walks in the order of firing before it
//! says anything.

use std::collections::{HashMap, HashSet};
use std::iter::Peekable;

use axiom_core::{Bits, Id, Qty};
use axiom_engine::{Place, Purpose};
use axiom_model::{Book, Gain, Line, Lines, ME};
use axiom_syntax::Span;

use super::effects::{Item, Say, Told};
use super::{FROM, Later, Moment, OF, PURPOSE, SYSTEM, Shared, TO, row_when, slices};
use crate::assets::{Assets, Consumed, Sale};
use crate::depreciation::Over;
use crate::eval::{Effects, Eval, Occasion, Sight, base_qty};
use crate::ir::{LawId, Laws, Owner, Sym, Trigger};
use crate::outcome::Reading;
use crate::tally::{Count, Key, Ledger, Pos, Reads};
use crate::value::{Fault, Val};
use crate::view::{Sum, View};

/// What a walk leaves.
pub(super) struct Walked {
    pub counts: Vec<(Pos, Count)>,
    pub items: Vec<Item>,
    /// What the assets have left, if the walk's laws are the ones that consume.
    pub assets: Option<Assets>,
}

/// The laws of a component by who they govern, and each one's rank among the laws of a kind of occasion.
struct Lists {
    system: Vec<(LawId, u32)>,
    purpose: Vec<(LawId, u32)>,
    place: Vec<Vec<LawId>>,
}

/// A law admitted for a row: its rank among the laws that fire for it, whose it fires for, and the rows it admits.
type Fire<'a> = (u32, LawId, Place, &'a View);

/// One component of a stratum, on its way through the occasions its laws watch.
pub(super) struct Walk<'a> {
    shared: &'a Shared<'a>,
    book: &'a Book,
    laws: &'a Laws,
    /// What the strata below counted.
    ledger: &'a Ledger,
    /// The walk's laws, by number.
    active: Vec<bool>,
    lists: Lists,
    /// Whether some law of the walk watches gains, or spending.
    gains: bool,
    spends: bool,
    /// The assets as the strata below left them, and as the walk's own laws leave them.
    assets: Assets,
    /// Whether the walk's laws consume, so that the assets it leaves are not the ones it was given.
    consumes: bool,
    /// What the walk's own laws have counted so far, kept when some of them read it.
    own: HashMap<Key, Qty>,
    reads_own: bool,
    told: Told,
    counts: Vec<(Pos, Count)>,
    items: Vec<Item>,
    /// The last comparison each requirement made, and where: it is the only one of them that is said.
    readings: HashMap<(LawId, u32, Place, i32), (Pos, Reading)>,
    /// The figures from an earlier year's row that the walk has said so already.
    stale: HashSet<(u32, i32, [Option<Sym>; 3])>,
    /// Where the fire being made stands, and how many counts and sayings it has made.
    at: Pos,
    made: u32,
    said: u32,
    /// Scratch for the laws admitted for the flow being walked.
    fires: Vec<Fire<'a>>,
}

impl<'a> Walk<'a> {
    pub fn new(shared: &'a Shared<'a>, component: &[LawId], ledger: &'a Ledger, assets: &Assets) -> Walk<'a> {
        let laws = shared.laws;
        let mut active = vec![false; laws.laws.len()];
        component.iter().for_each(|law| active[law.0 as usize] = true);
        let keep = |law: &LawId| active[law.0 as usize];
        let ranked = |laws: &[LawId]| -> Vec<(LawId, u32)> { laws.iter().enumerate().filter(|(_, law)| keep(law)).map(|(at, &law)| (law, at as u32)).collect() };
        let lists = Lists {
            system: ranked(&shared.index.system).into_iter().map(|(law, at)| (law, SYSTEM + at)).collect(),
            purpose: ranked(&shared.index.purpose).into_iter().map(|(law, at)| (law, PURPOSE + at)).collect(),
            place: shared.index.place.iter().map(|laws| laws.iter().copied().filter(keep).collect()).collect(),
        };
        let writes: Vec<_> = component.iter().flat_map(|&law| laws.law(law).writes.iter().copied()).collect();
        let reads_own = component.iter().any(|&law| laws.law(law).reads.iter().any(|tally| writes.contains(tally)));
        let watching = |trigger| component.iter().any(|&law| laws.law(law).trigger == trigger);
        Walk {
            shared,
            book: shared.book,
            laws,
            ledger,
            consumes: component.iter().any(|&law| laws.law(law).consumes().is_some()),
            active,
            lists,
            gains: watching(Trigger::Gain),
            spends: watching(Trigger::Spend),
            assets: assets.clone(),
            own: HashMap::new(),
            reads_own,
            told: Told::default(),
            counts: Vec::new(),
            items: Vec::new(),
            readings: HashMap::new(),
            stale: HashSet::new(),
            at: Pos::new(0, 0, 0),
            made: 0,
            said: 0,
            fires: Vec::new(),
        }
    }

    /// The flows the walk's laws admit, in the order of the rows.
    fn rows(&self) -> Bits {
        let (shared, book) = (self.shared, self.book);
        let asked = |law: LawId| self.laws.law(law).trigger;
        let watching = |law: &LawId| matches!(asked(*law), Trigger::In | Trigger::Out | Trigger::Flow);
        let mut rows = Bits::none(book.flows.len());
        for (i, _) in self.active.iter().enumerate().filter(|&(_, &active)| active) {
            if let Some(view) = shared.index.view(LawId(i as u32)) {
                rows.or(&view.rows);
            }
        }
        rows.and(&shared.eligible);
        // Laws written for places are asked only about the flows that touch those places, or are of them.
        let everywhere = self.lists.system.iter().chain(&self.lists.purpose).any(|(law, _)| watching(law));
        if !everywhere && rows.count() > 0 {
            let f = &book.flows;
            let has: Vec<bool> = self.lists.place.iter().map(|laws| !laws.is_empty()).collect();
            let of = self.lists.place.iter().flatten().any(|&law| asked(law) == Trigger::Flow);
            let at = |place: Place| has[place.0 as usize];
            rows.and(&Bits::from_fn(f.len(), |i| at(f.from[i]) || at(f.to[i]) || (of && book.line(i).of.is_some_and(at))));
        }
        // A law that watches spending is asked about the flows that spent restricted money, and which they are is the
        // book's to say, whatever places the flow touched.
        if self.spends {
            rows.or(&shared.spending);
        }
        rows
    }

    /// Whether the walk's laws are asked about what happens at the end of a day.
    fn wants(&self, later: Later) -> bool {
        match later {
            Later::Gain(_) | Later::Sale { .. } => self.gains,
            Later::Measure(_) => self.lists.purpose.iter().any(|&(law, _)| self.laws.law(law).trigger == Trigger::Flow),
            Later::Consume { law, .. } => self.active[law.0 as usize],
        }
    }

    /// Asks the walk's laws about every occasion they watch, in order: the end of a day, then what is asked after it, then
    /// the flows of the next.
    pub fn run(mut self) -> Walked {
        let shared = self.shared;
        let admitted = self.rows();
        let mut rows = admitted.iter().peekable();
        let mut events = (0..shared.events.len()).filter(|&k| self.wants(shared.events[k].what)).collect::<Vec<_>>().into_iter().peekable();
        let watches = |place: Place| self.lists.place[place.0 as usize].iter().any(|&law| self.laws.law(law).trigger == Trigger::Always);
        let mut settles = (0..shared.settles.len()).filter(|&s| watches(shared.settles[s].place)).collect::<Vec<_>>().into_iter().peekable();
        loop {
            let (row, event, settle) = (next(&mut rows, row_when), next(&mut events, |k| shared.events[k].when), next(&mut settles, |s| shared.settles[s].when));
            let Some(first) = [row, event, settle].into_iter().flatten().min() else { break };
            if settle == Some(first) {
                let s = settles.next().expect("a settle was peeked");
                self.settle(s);
            } else if event == Some(first) {
                let k = events.next().expect("an event was peeked");
                self.occur(shared.events[k].what, first);
            } else {
                let i = rows.next().expect("a row was peeked");
                self.row(i, first);
            }
        }
        let readings = std::mem::take(&mut self.readings);
        self.items.extend(readings.into_values().map(|(at, reading)| Item { at, said: Say::Reading(reading) }));
        Walked { counts: self.counts, items: self.items, assets: self.consumes.then_some(self.assets) }
    }

    // ── Counting and saying ──────────────────────────────────────────────

    /// Begins a fire of the law of rank `rank` at occasion `when`, in the flow's slice `slice`.
    fn begin(&mut self, when: u64, slice: u32, rank: u32) {
        self.at = Pos::new(when, slice, rank);
        (self.made, self.said) = (0, 0);
    }

    fn push(&mut self, count: Count) {
        if self.reads_own {
            *self.own.entry(count.key()).or_default() += count.amount;
        }
        self.counts.push((self.at.nth(self.made), count));
        self.made += 1;
    }

    /// Adds a count to its owner's tally, and a member's own to the household's too.
    fn count(&mut self, count: Count) {
        self.push(count);
        if let Some(house) = self.shared.house(&count) {
            self.push(Count { owner: house, ..count });
        }
        if let Some(person) = self.shared.attributed(&count) {
            self.push(Count { owner: person, ..count });
        }
    }

    fn say(&mut self, say: Say) {
        let at = self.at.nth(self.said);
        self.said += 1;
        match say {
            Say::Reading(reading) => {
                self.readings.insert((reading.law, reading.step, reading.subject, reading.year), (at, reading));
            }
            Say::Stale { param, asked, keys, .. } if !self.stale.insert((param, asked, keys)) => {}
            said => self.items.push(Item { at, said }),
        }
    }

    fn fault(&mut self, law: LawId, year: i32, span: Span, fault: Fault) {
        if let Some(d) = self.shared.fault(&mut self.told, law, year, span, fault) {
            self.say(Say::Diagnostic(d));
        }
    }

    /// Runs `law` for `subject` on the occasion, from its step `first`, and counts and says what it leaves.
    fn fire(&mut self, law: LawId, subject: Place, moment: Moment, occ: Occasion, waived: bool, first: usize) {
        let l = self.laws.law(law);
        let owner = self.shared.owner_for(l, subject);
        let reads = Reads { ledger: self.ledger, own: &self.own, at: self.at };
        let sight = Sight { book: self.book, laws: self.laws, store: &reads, held: &self.shared.held, sourcing: &self.shared.sourcing };
        let mut eval = Eval::new(sight, l, owner, subject, (moment.day, moment.year), occ);
        eval.waived = waived;
        eval.first = first;
        eval.asof = (!l.trigger.on_flows()).then_some(moment.day);
        let effects = eval.fire();
        self.apply(law, subject, moment, effects);
    }

    fn apply(&mut self, law: LawId, subject: Place, moment: Moment, effects: Effects) {
        let (counts, says) = self.shared.settle(&mut self.told, law, subject, moment, effects);
        counts.into_iter().for_each(|count| self.push(count));
        says.into_iter().for_each(|say| self.say(say));
    }

    // ── Flows ────────────────────────────────────────────────────────────

    fn row(&mut self, i: usize, when: u64) {
        let (shared, book) = (self.shared, self.book);
        let f = &book.flows;
        let (from, to, unit, day) = (f.from[i], f.to[i], f.unit[i], f.day[i]);
        let purpose = f.purpose[i];
        let (mine_from, mine_to) = (shared.mine[from.0 as usize], shared.mine[to.0 as usize]);
        // Money moved between the places of one return, the household's and its members', pockets included, earns and
        // costs nothing to the return's laws, unless it is released to the owner (`for me`): what was held for another,
        // a tenant's deposit kept, becomes the owner's there. A member's pay is counted once, where it arrives from the
        // employer, and moving it on to the household's shared account is not more of it. The laws of a place still see
        // what arrives at it (below): a contribution to the household's 529 is one.
        let internal = f.tie[i] != ME && [from, to].iter().all(|&p| shared.mine[p.0 as usize]);
        let owner = shared.resident.place;
        let mut fires = std::mem::take(&mut self.fires);
        fires.clear();
        let mut admit = |rank: u32, law: LawId, subject: Place| {
            if let Some(view) = shared.index.view(law)
                && view.rows.contains(i)
                && shared.in_force(law, day)
            {
                fires.push((rank, law, subject, view));
            }
        };
        if (mine_from || mine_to) && !internal {
            for &(law, rank) in &self.lists.system {
                if shared.resident.governs(self.laws.law(law).system, day) {
                    admit(rank, law, owner);
                }
            }
        }
        // A law of a purpose watches the flows written for it: every one across the return, and a move inside it whose own
        // line says the purpose (`joint-checking -> hsa 250 USD #household-pre-tax` is what such a law is for). A leg
        // moving a stub's pay on (`fernhill -> me` then `-> business-checking …`) only carries its head's purpose, which
        // was counted where the pay arrived.
        if (mine_from || mine_to) && (!internal || book.line(i).said_purpose) {
            for &(law, rank) in &self.lists.purpose {
                if let Owner::Purpose(p) = self.laws.law(law).owner
                    && book.purpose_range(p).contains(&purpose.0)
                {
                    admit(rank, law, owner);
                }
            }
        }
        if from != to {
            for &law in &self.lists.place[to.0 as usize] {
                if matches!(self.laws.law(law).trigger, Trigger::In | Trigger::Flow) && !shared.within(from, to) {
                    admit(TO + law.0, law, to);
                }
            }
            for &law in &self.lists.place[from.0 as usize] {
                if matches!(self.laws.law(law).trigger, Trigger::Out | Trigger::Flow) && !shared.within(to, from) {
                    admit(FROM + law.0, law, from);
                }
            }
        }
        // A flow `of` an asset is a flow of the asset's kind and of the asset itself.
        if let Some(asset) = book.line(i).of {
            for &law in self.lists.place[asset.0 as usize].iter().filter(|&&l| self.laws.law(l).trigger == Trigger::Flow) {
                admit(OF + law.0, law, asset);
            }
        }
        let (at, code) = (book.line(i).at, book.line(i).code);
        let fired = !fires.is_empty();
        let in_each_year = |slice, year, amount| {
            let money = Val::Money(amount, unit);
            // What a law is told of the slice, made for the first law that is not a filtered sum, which needs none of it.
            let mut told = None;
            for &(rank, law, subject, view) in &fires {
                self.begin(when, slice, rank);
                match &view.sums {
                    Some(sums) => self.sum(law, subject, i, year, money, sums),
                    None => {
                        let (occ, moment) = *told.get_or_insert_with(|| {
                            let sales_tax = self.book.sales_tax_in(i, year).map(|tax| Val::Money(tax, unit));
                            (Occasion { from: Some(from), to: Some(to), purpose: Some(purpose), code, tie: Some(f.tie[i]), amount: Some(money), sales_tax, of: self.book.line(i).of, ..Occasion::default() }, Moment { day, year, row: Some(i as u32), gain: None, at: Some(at) })
                        });
                        let waived = shared.has_requirement(self.laws.law(law)) && shared.waived(Lines::id(f.source[i]));
                        self.fire(law, subject, moment, occ, waived, view.steps);
                    }
                }
            }
        };
        if fired {
            slices(book, i, in_each_year);
        }
        self.fires = fires;
        if self.spends {
            self.spend(i, when, purpose);
        }
    }

    /// The laws of the grants whose money flow `i` spent, each asked about the part that was the grant's.
    fn spend(&mut self, i: usize, when: u64, purpose: Purpose) {
        let (shared, book) = (self.shared, self.book);
        let f = &book.flows;
        let (from, to, unit, day) = (f.from[i], f.to[i], f.unit[i], f.day[i]);
        let moment = Moment { day, year: day.year(), row: Some(i as u32), gain: None, at: Some(book.line(i).at) };
        for (n, spend) in book.draws(i).iter().enumerate() {
            let occ = Occasion { from: Some(from), to: Some(to), purpose: Some(purpose), code: book.line(i).code, amount: Some(Val::Money(spend.amount, unit)), ..Occasion::default() };
            let laws: Vec<LawId> = self.lists.place[spend.tie.0 as usize].iter().copied().filter(|&l| self.laws.law(l).trigger == Trigger::Spend && shared.in_force(l, day)).collect();
            for law in laws {
                // After every slice of the flow, for no flow pays for so many years as that.
                self.begin(when, (1 << 23) + n as u32, TO + law.0);
                let waived = shared.waived(Lines::id(f.source[i]));
                self.fire(law, spend.tie, moment, occ, waived, 0);
            }
        }
    }

    /// A filtered sum: each count adds the row's slice, scaled, to (owner, year, tally), as the evaluator would.
    fn sum(&mut self, law: LawId, subject: Place, i: usize, year: i32, amount: Val, sums: &[Sum]) {
        let day = self.book.flows.day[i];
        let owner = self.shared.owner_for(self.laws.law(law), subject);
        for sum in sums {
            match sum.scaled.at(amount).and_then(|v| base_qty(self.book, v, day)) {
                Ok(q) if q.is_zero() => {}
                Ok(q) => self.count(Count { law, subject, owner, row: Some(i as u32), gain: None, day, year, tally: sum.tally, amount: q, closing: false }),
                Err(fault) => self.fault(law, year, sum.span, fault),
            }
        }
    }

    // ── What is asked after the flows of a day ───────────────────────────

    /// Asks the `always` laws of a place that changed on a day, now that the day's flows are in.
    fn settle(&mut self, s: usize) {
        let shared = self.shared;
        let settle = &shared.settles[s];
        let (place, day, row, when) = (settle.place, settle.day, settle.row, settle.when);
        let moment = Moment { day, year: day.year(), row: Some(row as u32), gain: None, at: Some(self.book.line(row).at) };
        let laws: Vec<LawId> = self.lists.place[place.0 as usize].iter().copied().filter(|&l| self.laws.law(l).trigger == Trigger::Always && shared.in_force(l, day)).collect();
        for law in laws {
            self.begin(when, place.0, TO + law.0);
            let l = self.laws.law(law);
            let owner = self.shared.owner_for(l, place);
            let reads = Reads { ledger: self.ledger, own: &self.own, at: self.at };
            let sight = Sight { book: self.book, laws: self.laws, store: &reads, held: &self.shared.held, sourcing: &self.shared.sourcing };
            let effects = Eval::new(sight, l, owner, place, (day, moment.year), Occasion::default()).fire();
            self.apply(law, place, moment, effects);
        }
    }

    fn occur(&mut self, later: Later, when: u64) {
        match later {
            Later::Gain(g) => self.gain(g, when),
            Later::Measure(m) => self.measure(m, when),
            Later::Consume { law, asset, part, over } => self.consume(law, asset, part, over, when),
            Later::Sale { asset, sale } => self.sell(asset, sale, when),
        }
    }

    /// A measure (`2025-03-04 car used 34 MI #business-mile`) moves nothing, but the laws of its purpose that watch
    /// flows are asked about it, with what was used as the amount and no place it went from or to: a mileage law
    /// values the miles.
    fn measure(&mut self, m: usize, when: u64) {
        let book = self.book;
        let measure = &book.measures[m];
        let occ = Occasion { purpose: Some(measure.purpose), amount: Some(Val::Money(measure.units, measure.unit)), ..Occasion::default() };
        let moment = Moment { day: measure.day, year: measure.day.year(), row: None, gain: None, at: Some(measure.at) };
        let laws: Vec<(LawId, u32)> = self.lists.purpose.clone();
        for (law, rank) in laws {
            let l = self.laws.law(law);
            if l.trigger == Trigger::Flow
                && let Owner::Purpose(p) = l.owner
                && self.book.purpose_range(p).contains(&measure.purpose.0)
            {
                self.begin(when, 0, rank);
                self.fire(law, self.shared.resident.place, moment, occ, false, 0);
            }
        }
    }

    fn gain(&mut self, g: usize, when: u64) {
        let gain: Gain = self.shared.gains[g];
        let (occ, row) = self.shared.occasion(&gain);
        let moment = Moment { day: gain.sold, year: gain.sold.year(), row: row.map(|r| r as u32), gain: Some(g as u32), at: Some(gain.sale) };
        self.realize(gain.place, occ, moment, gain.line, when);
    }

    /// Asks the laws that watch gains about what `place` realized on the day of `moment`, written on `line`.
    fn realize(&mut self, place: Place, occ: Occasion, moment: Moment, line: Id<Line>, when: u64) {
        for (law, subject, rank) in self.shared.gain_laws(place, moment.day) {
            if self.active[law.0 as usize] {
                self.begin(when, 0, rank);
                let waived = self.shared.has_requirement(self.laws.law(law)) && self.shared.waived(line);
                self.fire(law, subject, moment, occ, waived, 0);
            }
        }
    }

    /// Asks a law that consumes about one part of an asset, and takes what it consumes from the part's basis.
    fn consume(&mut self, law: LawId, asset: usize, part: usize, over: Over, when: u64) {
        let held = &self.assets.held[asset];
        let (place, bought) = (held.place, held.parts[part]);
        let (l, day) = (self.laws.law(law), over.last);
        self.begin(when, 0, TO + law.0);
        let occ = Occasion { part: Some(bought), over: Some(over), ..Occasion::default() };
        let owner = self.shared.owner_for(l, place);
        let reads = Reads { ledger: self.ledger, own: &self.own, at: self.at };
        let sight = Sight { book: self.book, laws: self.laws, store: &reads, held: &self.shared.held, sourcing: &self.shared.sourcing };
        let mut eval = Eval::new(sight, l, owner, place, (day, day.year()), occ);
        eval.asof = Some(day);
        let effects = eval.fire();
        for &(amount, span) in &effects.consumes {
            let taken = self.assets.consume(asset, part, amount);
            if !taken.is_zero() {
                self.say(Say::Consumed(Consumed { asset: place, part: part as u32, day, law, amount: taken }));
            }
            if taken < amount && self.told.overdrawn.insert((law, asset, part)) {
                let d = self.shared.exhausted(law, (asset, part), span, (amount, taken));
                self.say(Say::Diagnostic(d));
            }
        }
        self.apply(law, place, Moment::on(day, day.year()), effects);
    }

    /// Asks the laws that watch gains about an asset that was sold, with the basis it had left that day.
    fn sell(&mut self, asset: usize, sale: Sale, when: u64) {
        let acquired = self.assets.held[asset].parts[0].day;
        let basis = self.assets.basis(asset, sale.day);
        let row = sale.row as usize;
        let f = &self.book.flows;
        // What it fetched stands for the amount: an asset is sold whole, in the base currency its basis is in.
        let realized = sale.realized();
        let occ = Occasion {
            from: Some(sale.asset),
            to: Some(f.to[row]),
            purpose: Some(f.purpose[row]),
            code: self.book.line(row).code,
            amount: Some(Val::Money(realized, self.book.base)),
            gain: Some(realized - basis),
            proceeds: Some(realized),
            depreciation: Some(self.assets.consumed(asset, sale.day)),
            held: Some(sale.day.since(acquired)),
            ..Occasion::default()
        };
        let moment = Moment { day: sale.day, year: sale.day.year(), row: Some(sale.row), gain: None, at: Some(self.book.line(row).at) };
        self.realize(sale.asset, occ, moment, Lines::id(f.source[row]), when);
    }
}

/// The occasion of the next item of an iterator, if there is one.
fn next<T: Copy, I: Iterator<Item = T>>(items: &mut Peekable<I>, when: impl Fn(T) -> u64) -> Option<u64> {
    items.peek().map(|&item| when(item))
}
