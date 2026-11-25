//! Lots and what selling them realized.
//!
//! A purchase with a price (`checking -> brokerage 7 VTI @ 285.70 USD`) is a lot: units, what they cost, and when. A
//! sale (`brokerage 8 VTI -> checking @ 304.10 USD`) relieves lots, a move (`coinbase -> wallet 6 ETH`) carries them to
//! another of the owner's places with the cost and the day they have, and a split (`FAST split 2 for 1`) multiplies
//! them. Each slice of a lot gets its part of the proceeds on the cumulative curve, so the parts add back to the
//! proceeds exactly, and it is long-term when it was held more than a year (IRC §1222: sold after the anniversary of
//! the day it was bought).
//!
//! Lots are per place and commodity, but a move joins places, so a commodity is relieved in one walk over all its
//! events in day order (`axiom_engine::relief::Lots`: each place keeps its open lots in the order its policy relieves
//! them). A place that is only bought into and sold from, first in first out, needs no walk: its sales are the rank
//! query of `axiom_engine::relief` (DESIGN §2.5), which holds no lots at all.
//!
//! A sale that could take from lots whose gains differ, in a place whose policy nobody wrote, is not guessed: it is
//! said, with what each lot would realize, and relieves nothing.
//!
//! A walk may be given a rule that says, of a loss, what it carries into other lots (a wash sale, IRC §1091). The
//! effect belongs inside the walk, in day order: a lot's basis decides which lot a place relieves next, and a lot that
//! took a loss may itself be sold at one. Each unit bought within the window, before the sale or after it, takes the
//! loss of one unit sold, the lots in the order they were bought; a unit takes one loss only, and a lot the sale
//! relieved is never a replacement for it. The units of a lot that take a loss become a lot of their own, with the loss
//! added to their basis and held as long again before the day they were bought as the units sold were (IRC §1223(3));
//! the rest of the lot stays as it was. A lot has the `acquired` day people see and the `held_since` its term is judged
//! from. The loss stays beside the sale's proceeds and basis, as its `adjustment`.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use axiom_core::spread::{Shares, cumulative};
use axiom_core::{Day, Id, Qty, Span as Length, par};
use axiom_engine::relief::{Lot, Lots, Open, Order, Position, Slice, relieve_fifo};
use axiom_engine::{Flows, Modality, Place, Purpose, Row, Unit};
use axiom_syntax::{Code, Diagnostic, Edit, Span, vocabulary};

use crate::lower::Lowered;
use crate::{Acquisition, At, Basis, Book, Disposal, Facts, Holding, Line, Lines, MARKET, Named, Select, Split, Transfer};

vocabulary! {
    /// What took a slice of a lot out, by the word a law tests it with (`when taking is withdrawn`).
    pub enum Taking {
        /// Units sold: a capital gain.
        Sale = "sold",
        /// Money paid out of an account that keeps its basis for what its kind `pays` (a 529's tuition, an HSA's
        /// medical bill), or for a purpose under that: the lots are relieved, but nothing is taken out of the account.
        Paid = "paid",
        /// Money taken out of an account that keeps its basis for anything else (a 529's earnings moved to checking):
        /// a distribution, not a capital gain, though both realize what they take beyond their basis.
        Withdrawn = "withdrawn",
    }
}

/// One slice of one lot, relieved by one sale or taken out by one payment or withdrawal.
#[derive(Clone, Copy, Debug)]
pub struct Gain {
    pub place: Place,
    pub unit: Unit,
    pub acquired: Day,
    pub sold: Day,
    pub units: Qty,
    pub basis: Qty,
    pub proceeds: Qty,
    /// The day its holding period counts from: the day the lot was acquired, or earlier if it replaced a loss.
    pub held_since: Day,
    /// Held more than a year, counting from `held_since`.
    pub long: bool,
    /// What took it out.
    pub taking: Taking,
    /// The line the sale or withdrawal was written on: its rows share it.
    pub line: Id<Line>,
    /// The sale's line and the purchase's.
    pub sale: At,
    pub purchase: At,
    /// The part of a loss that was carried into other lots instead of taken (the form's column g, code W): the
    /// proceeds and the basis stay as the sale had them.
    pub adjustment: Qty,
}

impl Gain {
    /// What the sale realized, as its proceeds and basis say.
    pub fn gain(&self) -> Qty {
        self.proceeds - self.basis
    }

    /// What is taxed: the gain, less the loss that was carried into other lots.
    pub fn taxable(&self) -> Qty {
        self.gain() + self.adjustment
    }
}

/// What a loss carries into the lots of its commodity bought within `within` of the sale, before it or after: the part
/// of the loss they take is added to their basis.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Carry {
    pub amount: Qty,
    pub within: Length,
}

/// Says what a slice sold at a loss carries, if anything: `carry -gain to amount.unit within 30d`.
pub type Rule<'r> = &'r dyn Fn(&Gain) -> Option<Carry>;

/// Units of a lot a place still holds after a walk, with the basis and the days they have.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unsold {
    pub place: Place,
    pub unit: Unit,
    pub units: Qty,
    pub basis: Qty,
    pub acquired: Day,
    pub held_since: Day,
}

/// What walking the lots of some commodities through a day realized, and what it left.
#[derive(Clone, Debug, Default)]
pub struct Realized {
    /// In the order of the days, then of the lines.
    pub gains: Vec<Gain>,
    pub unsold: Vec<Unsold>,
}

impl Book {
    /// The lots of `units` walked through `through`, keeping what each place still holds. `Book::read` has walked
    /// them already, with no rule, to make [`Book::gains`]; a walk given a rule makes the gains the rule changes. The
    /// commodities are walked in turn: the laws, which ask, already walk their components side by side.
    pub fn walk(&self, through: Day, units: &[Unit], carry: Option<Rule<'_>>) -> Realized {
        let walked = relieve_all(1, &self.facts, self.dealings(), units, Ask { through, ranked: false }, carry);
        Realized { gains: walked.gains, unsold: walked.unsold }
    }

    /// What has happened to the lots of every commodity.
    fn dealings(&self) -> Dealings<'_> {
        Dealings { splits: &self.splits, acquisitions: &self.acquisitions, transfers: &self.transfers, disposals: &self.disposals }
    }
}

/// What happens to lots, as the lines say it: the splits, the lots arriving, the moves and the sales.
#[derive(Clone, Copy)]
struct Dealings<'a> {
    splits: &'a [Split],
    acquisitions: &'a [Acquisition],
    transfers: &'a [Transfer],
    disposals: &'a [Disposal],
}

/// What a move or a split did to the lots one place holds, one lot at a time: units and basis put in (positive) or taken
/// out (negative), with the day the lot was bought. A move takes a lot out of one place and puts it into another, and a
/// split takes each lot out and puts it back as more units; nothing is realized by either.
#[derive(Clone, Copy, Debug)]
pub struct Shift {
    pub place: Place,
    pub unit: Unit,
    pub acquired: Day,
    pub units: Qty,
    pub basis: Qty,
    /// The line that moved or split them: its rows share it.
    pub line: Id<Line>,
}

impl Shift {
    /// What is left of an open lot, going out of `place` (`sign` -1) or coming into it (1).
    fn of(lot: &Open, place: Place, unit: Unit, line: Id<Line>, sign: i64) -> Shift {
        Shift { place, unit, acquired: lot.acquired, units: Qty(sign * lot.left()), basis: Qty(sign * lot.basis_of(lot.left()).0), line }
    }
}

/// Whether a lot bought on `acquired` and sold on `sold` was held long-term: more than a year.
pub fn long_term(acquired: Day, sold: Day) -> bool {
    acquired.checked_add(Length::months(12)).is_some_and(|anniversary| sold > anniversary)
}

/// What walking the commodities left: what the sales realized, what the splits give each place, and what was said.
#[derive(Default)]
struct Walked {
    gains: Vec<Gain>,
    shifts: Vec<Shift>,
    /// What each split gives each place that holds the commodity.
    rows: Vec<Row<Qty>>,
    /// How many units an `all` flow moved, for the row it made.
    patches: Vec<(usize, Qty)>,
    diagnostics: Vec<Diagnostic>,
    /// What the places still hold, when the walk kept lots to say.
    unsold: Vec<Unsold>,
}

impl Walked {
    /// Adds what another walk made after what this one has.
    fn append(&mut self, mut other: Walked) {
        self.gains.append(&mut other.gains);
        self.shifts.append(&mut other.shifts);
        self.rows.append(&mut other.rows);
        self.patches.append(&mut other.patches);
        self.diagnostics.append(&mut other.diagnostics);
        self.unsold.append(&mut other.unsold);
    }
}

/// What a walk is asked to do. What a loss carries into other lots (a [`Rule`]) is asked beside it: it needs the lots, so
/// it is never asked of a ranked walk, and being any closure its caller wrote it is not shared among workers.
#[derive(Clone, Copy)]
struct Ask {
    /// Events after this day have not happened.
    through: Day,
    /// Whether a place that is only bought into and sold from is relieved by the rank query, which keeps no lots.
    ranked: bool,
}

/// Something that happens to the lots of one commodity.
#[derive(Clone, Copy)]
enum Event<'a> {
    Split(&'a Split),
    Arrive(&'a Acquisition),
    Move(&'a Transfer),
    Leave(&'a Disposal),
}

impl Event<'_> {
    /// When it happens: a split first on its day, being a fact about the units themselves; then what arrives, so a lot
    /// bought on the day of its sale is there to sell; then moves and sales, in the order written.
    fn when(&self) -> (Day, u8, u32, u32) {
        let (day, phase, at) = match self {
            Event::Split(s) => (s.day, 0, s.at),
            Event::Arrive(a) => (a.day, 1, a.at),
            Event::Move(t) => (t.day, 2, t.at),
            Event::Leave(d) => (d.day, 2, d.at),
        };
        (day, phase, at.file, at.span.start)
    }
}

/// What a line takes from a place: some units, by the place's policy or from the lots it names.
struct Leaving<'a> {
    day: Day,
    at: At,
    from: &'a Holding,
    units: Qty,
    /// What a sale fetched; none for a move, which realizes nothing.
    proceeds: Option<Qty>,
}

impl<'a> Leaving<'a> {
    fn sale(d: &'a Disposal) -> Leaving<'a> {
        Leaving { day: d.day, at: d.at, from: &d.from, units: d.units, proceeds: Some(d.proceeds) }
    }

    fn moving(t: &'a Transfer, units: Qty) -> Leaving<'a> {
        Leaving { day: t.day, at: t.at, from: &t.from, units, proceeds: None }
    }

    fn verb(&self) -> &'static str {
        if self.proceeds.is_some() { "sells" } else { "moves" }
    }

    /// Whether taking from one lot or the other comes to the same: they cost the same a unit and, for a sale, are held
    /// for the same term; a move carries the days on with the lot, so for a move the days are the same too.
    fn alike(&self, a: &Open, b: &Open) -> bool {
        a.costs_as_much_as(b)
            && match self.proceeds {
                Some(_) => long_term(a.held_since, self.day) == long_term(b.held_since, self.day),
                None => a.acquired == b.acquired && a.held_since == b.held_since,
            }
    }
}

/// The gain of one slice of a lot, relieved by `sale`.
fn gain(sale: &Disposal, slice: Slice, proceeds: Qty, purchase: At) -> Gain {
    Gain {
        place: sale.from.place,
        unit: sale.unit,
        acquired: slice.acquired,
        held_since: slice.held_since,
        sold: sale.day,
        units: slice.units,
        basis: slice.basis,
        proceeds,
        long: long_term(slice.held_since, sale.day),
        taking: Taking::Sale,
        line: sale.line,
        sale: sale.at,
        purchase,
        adjustment: Qty::ZERO,
    }
}

/// Relieves every commodity that has more than lots arriving, on at most `workers` threads, and fixes what the walk decides
/// in the rows: how much an `all` moved, and what a split gave each place.
pub(crate) fn walk(workers: usize, facts: &Facts, found: &mut Vec<Diagnostic>, splits: &[Split], out: &mut Lowered) {
    let units: Vec<Unit> = (0..facts.units.len() as u16).map(Unit).collect();
    let dealings = Dealings { splits, acquisitions: &out.acquisitions, transfers: &out.transfers, disposals: &out.disposals };
    let walked = relieve_all(workers, facts, dealings, &units, Ask { through: Day::MAX, ranked: true }, None);
    out.gains.extend(walked.gains);
    out.shifts.extend(walked.shifts);
    found.extend(walked.diagnostics);
    for (row, amount) in walked.patches {
        out.rows[row].amount = amount;
    }
    out.rows.extend(walked.rows);
}

/// Walks the events of each of `units`. A ranked walk leaves out the commodities that only arrive: nothing is sold.
///
/// A commodity's lots are its own: each walk reads the facts and its own events and makes its own [`Walked`], so the
/// walks of different commodities share nothing. They are made side by side, on at most `workers` threads, and joined in
/// the order of `units`, which is the order one walk after another makes them in. A walk given a `carry` rule is the
/// exception: the rule is any closure its caller wrote and cannot be shared, so those are made in turn.
fn relieve_all(workers: usize, facts: &Facts, dealings: Dealings<'_>, units: &[Unit], ask: Ask, carry: Option<Rule<'_>>) -> Walked {
    let mut by_unit: Vec<Vec<Event<'_>>> = (0..facts.units.len()).map(|_| Vec::new()).collect();
    for s in dealings.splits {
        by_unit[s.unit.0 as usize].push(Event::Split(s));
    }
    for a in dealings.acquisitions {
        by_unit[a.unit.0 as usize].push(Event::Arrive(a));
    }
    for t in dealings.transfers {
        by_unit[t.unit.0 as usize].push(Event::Move(t));
    }
    for d in dealings.disposals {
        by_unit[d.unit.0 as usize].push(Event::Leave(d));
    }
    let walks: Vec<(Unit, Vec<Event<'_>>)> = units
        .iter()
        .filter_map(|&unit| {
            let mut events = std::mem::take(&mut by_unit[unit.0 as usize]);
            events.retain(|e| e.when().0 <= ask.through);
            (!ask.ranked || events.iter().any(|e| !matches!(e, Event::Arrive(_)))).then_some((unit, events))
        })
        .collect();
    let made: Vec<Walked> = match carry {
        Some(rule) => walks.iter().map(|(unit, events)| relieve_unit(facts, *unit, events, ask, Some(rule))).collect(),
        None => par::map_on(workers.min(walks.len()), &walks, |(unit, events)| relieve_unit(facts, *unit, events, ask, None)),
    };
    let mut walked = Walked::default();
    made.into_iter().for_each(|other| walked.append(other));
    walked.gains.sort_by_key(|g| (g.sold, g.line));
    walked
}

/// What walking the events of one commodity realized, moved and left.
fn relieve_unit(facts: &Facts, unit: Unit, events: &[Event<'_>], ask: Ask, carry: Option<Rule<'_>>) -> Walked {
    let mut walked = Walked::default();
    // A ranked walk relieves a place by the rank query when its lots only arrive and are sold, first in first out:
    // nothing moves them, splits them or names them, and its policy is written.
    let splits = events.iter().any(|e| matches!(e, Event::Split(_)));
    let busy: BTreeSet<Place> = events
        .iter()
        .flat_map(|e| match e {
            Event::Move(t) => [Some(t.from.place), Some(t.to)],
            Event::Leave(d) if d.from.lots.is_some() => [Some(d.from.place), None],
            _ => [None, None],
        })
        .flatten()
        .collect();
    let plain = |place: Place| ask.ranked && !splits && !busy.contains(&place) && facts.order(place, unit) == Some(Order::Fifo);
    let mut positions: BTreeMap<Place, (Vec<&Acquisition>, Vec<&Disposal>)> = BTreeMap::new();
    let mut walking = Vec::new();
    for &e in events {
        match e {
            Event::Arrive(a) if plain(a.place) => positions.entry(a.place).or_default().0.push(a),
            Event::Leave(d) if plain(d.from.place) => positions.entry(d.from.place).or_default().1.push(d),
            other => walking.push(other),
        }
    }
    for (buys, sales) in positions.into_values() {
        fifo(facts, unit, buys, sales, &mut walked);
    }
    walking.sort_by_key(Event::when);
    let mut walk = Walk { facts, unit, carry, origins: Vec::new(), places: BTreeMap::new(), losses: Vec::new(), walked: &mut walked };
    for e in walking {
        walk.event(e);
    }
    let unsold = walk.unsold();
    walked.unsold.extend(unsold);
    walked
}

/// A place's sales by the rank query: first in, first out, and nothing else happens to its lots.
fn fifo(facts: &Facts, unit: Unit, mut buys: Vec<&Acquisition>, mut sales: Vec<&Disposal>, walked: &mut Walked) {
    buys.sort_by_key(|a| (a.day, a.at.file, a.at.span.start));
    sales.sort_by_key(|d| (d.day, d.at.file, d.at.span.start));
    let lots: Vec<Lot> = buys.iter().map(|a| Lot::bought(a.units, a.basis, a.day)).collect();
    let disposals: Vec<Qty> = sales.iter().map(|d| d.units).collect();
    // A lot bought on the day of a sale is there to sell.
    let before: Vec<u32> = sales.iter().map(|d| buys.iter().take_while(|a| a.day <= d.day).count() as u32).collect();
    let mut shares: Vec<Option<Shares>> = sales.iter().map(|d| Shares::new(d.proceeds, d.units.0)).collect();
    let result = relieve_fifo(Position { lots: &lots, disposals: &disposals, before: &before }, |j, slice| {
        let sale = sales[j as usize];
        let proceeds = shares[j as usize].as_mut().map_or(Qty::ZERO, |s| s.take(slice.units.0));
        walked.gains.push(gain(sale, slice, proceeds, buys[slice.lot as usize].at));
    });
    if let Err(short) = result {
        let sale = sales[short.disposal as usize];
        let held: Qty = buys.iter().filter(|a| a.day <= sale.day).map(|a| a.units).sum::<Qty>() - sales[..short.disposal as usize].iter().map(|d| d.units).sum::<Qty>();
        walked.diagnostics.push(shortfall(facts, unit, &Leaving::sale(sale), held, short.missing));
    }
}

/// A line asks for more units than the place holds.
fn shortfall(facts: &Facts, unit: Unit, l: &Leaving<'_>, held: Qty, missing: Qty) -> Diagnostic {
    let noun = if l.proceeds.is_some() { "sale" } else { "move" };
    Diagnostic::error(Code::Short, format!("{} {} {} it does not hold", facts.place_name(l.from.place), l.verb(), facts.show(missing, unit)))
        .at(l.at.file, l.at.span, format!("{} of {}", facts.show(l.units, unit), facts.show(held, unit)))
        .note_that(format!("a {noun} takes lots bought on or before its day, and the lots here do not reach it"))
        .help(format!("if the units were already there, say what they cost: `opening DAY` with `  {} {} basis AMOUNT {}`", facts.place_name(l.from.place), facts.show(missing, unit), facts.unit_name(facts.base)))
}

/// One commodity's lots as its events happen, each place holding its own.
struct Walk<'b> {
    facts: &'b Facts,
    unit: Unit,
    /// What a loss carries into other lots, if anything.
    carry: Option<Rule<'b>>,
    /// Where each lot was bought, by the number its acquisition was given: the number a lot keeps wherever it moves.
    origins: Vec<At>,
    places: BTreeMap<Place, Lots>,
    /// The losses carried that lots bought later may still take, the oldest sale first.
    losses: Vec<Loss>,
    walked: &'b mut Walked,
}

/// A loss sent into the lots bought around its sale, and the part of it that still waits for a lot to be bought.
struct Loss {
    /// The gain it is the adjustment of, by its place in the gains of the walk.
    gain: usize,
    /// The last day a lot may be bought to take it.
    until: Day,
    /// How many of the units sold have no replacement yet.
    waiting: i64,
    /// What the loss comes to, cut over the units sold: the next stretch of the curve is what the next units take.
    shares: Shares,
    /// For how many days the units sold had been held.
    held: i32,
}

/// A place's lots of a commodity, which it starts without.
fn lots_of<'m>(places: &'m mut BTreeMap<Place, Lots>, facts: &Facts, unit: Unit, place: Place) -> &'m mut Lots {
    places.entry(place).or_insert_with(|| Lots::new(facts.order(place, unit).unwrap_or(Order::Fifo)))
}

impl Walk<'_> {
    fn event(&mut self, e: Event<'_>) {
        match e {
            Event::Split(s) => self.split(s),
            Event::Arrive(a) => self.arrive(a),
            Event::Move(t) => self.carry(t),
            Event::Leave(d) => self.leave(d),
        }
    }

    fn arrive(&mut self, a: &Acquisition) {
        let origin = self.origins.len() as u32;
        self.origins.push(a.at);
        lots_of(&mut self.places, self.facts, self.unit, a.place).arrive(origin, Lot::bought(a.units, a.basis, a.day));
        self.fill(a, origin);
    }

    /// A lot bought within the window of a loss takes what the loss still waits for. A window that has closed is over.
    fn fill(&mut self, a: &Acquisition, origin: u32) {
        let mut losses = std::mem::take(&mut self.losses);
        losses.retain(|loss| a.day <= loss.until);
        for loss in &mut losses {
            let bought = lots_of(&mut self.places, self.facts, self.unit, a.place).open().find(|lot| lot.origin == origin).copied();
            if let Some(lot) = bought {
                self.absorb(loss, a.place, lot);
            }
        }
        losses.retain(|loss| loss.waiting > 0);
        self.losses = losses;
    }

    /// The lot takes the loss of as many of the units sold as it has free units, none if it replaced a loss already: the
    /// units that take it are a lot of their own, with their share of the loss in their basis, held since before the
    /// lot's own day as long as the units sold had been.
    fn absorb(&mut self, loss: &mut Loss, place: Place, lot: Open) {
        let units = loss.waiting.min(lot.free());
        if units == 0 {
            return;
        }
        let basis = loss.shares.take(units);
        loss.waiting -= units;
        self.walked.gains[loss.gain].adjustment += basis;
        lots_of(&mut self.places, self.facts, self.unit, place).carry(lot, units, basis, lot.acquired.add_days(-loss.held));
    }

    /// A slice sold at a loss, and what `carry` says of it: the lots open now that were bought within the window
    /// before the sale take it first, the oldest first, then it waits for those bought after. The lots the sale
    /// relieved are never a replacement for it.
    fn replace(&mut self, at: usize, slice: Slice, relieved: &[u32], carry: Carry) {
        let sale = self.walked.gains[at];
        let before = Length { months: -carry.within.months, days: -carry.within.days };
        let (Some(shares), Some(from), Some(until)) = (Shares::new(carry.amount, slice.units.0), sale.sold.checked_add(before), sale.sold.checked_add(carry.within)) else { return };
        let mut loss = Loss { gain: at, until, waiting: slice.units.0, shares, held: sale.sold.days_since(slice.held_since) };
        let mut bought: Vec<(Place, Open)> = self.places.iter().flat_map(|(&place, lots)| lots.open().map(move |lot| (place, *lot))).filter(|(_, lot)| lot.acquired >= from && lot.free() > 0 && !relieved.contains(&lot.origin)).collect();
        bought.sort_by_key(|(place, lot)| (lot.acquired, lot.origin, *place));
        for (place, lot) in bought {
            self.absorb(&mut loss, place, lot);
        }
        if loss.waiting > 0 {
            self.losses.push(loss);
        }
    }

    /// What the places hold when the events are done.
    fn unsold(&self) -> Vec<Unsold> {
        let unit = self.unit;
        let held = |place: Place, lots: &Lots| -> Vec<Unsold> {
            lots.open().map(|lot| Unsold { place, unit, units: Qty(lot.left()), basis: lot.basis_of(lot.left()), acquired: lot.acquired, held_since: lot.held_since }).collect()
        };
        self.places.iter().flat_map(|(&place, lots)| held(place, lots)).collect()
    }

    /// Every place's lots grow by the ratio, and the place is given the units: from the commodity's issuer, as a
    /// dividend of shares is, for what the lots gained in all.
    fn split(&mut self, s: &Split) {
        let issuer = self.facts.issuer(self.unit);
        for (&place, lots) in &mut self.places {
            let before = lots.held();
            let taken: Vec<Shift> = lots.open().map(|lot| Shift::of(lot, place, self.unit, s.line, -1)).collect();
            let Some(after) = lots.split(s.ratio) else {
                let d = Diagnostic::error(Code::Split, format!("{} would hold more {} than can be counted", self.facts.place_name(place), self.facts.unit_name(self.unit))).at(s.at.file, s.at.span, "this split");
                self.walked.diagnostics.push(d);
                continue;
            };
            let gained = after - before;
            if gained.is_zero() {
                continue;
            }
            self.walked.shifts.extend(taken);
            self.walked.shifts.extend(lots.open().map(|lot| Shift::of(lot, place, self.unit, s.line, 1)));
            // A split of fewer units (`1 for 10`) takes units back.
            let (from, to) = if gained.0 > 0 { (issuer, place) } else { (place, issuer) };
            let row = Row { day: s.day, from, to, unit: self.unit, purpose: Purpose(0), modality: Modality::Actual, amount: Qty(gained.0.abs()), tie: Place::NONE, source: s.line.raw() };
            self.walked.rows.push(row);
        }
    }

    fn leave(&mut self, d: &Disposal) {
        let Some(slices) = self.take(&Leaving::sale(d)) else { return };
        let Some(mut shares) = Shares::new(d.proceeds, d.units.0) else { return };
        let relieved: Vec<u32> = slices.iter().map(|s| s.lot).collect();
        for slice in slices {
            let proceeds = shares.take(slice.units.0);
            let realized = gain(d, slice, proceeds, self.origins[slice.lot as usize]);
            self.walked.gains.push(realized);
            if let Some(carry) = self.carry.filter(|_| realized.gain() < Qty::ZERO).and_then(|rule| rule(&realized)) {
                self.replace(self.walked.gains.len() - 1, slice, &relieved, carry);
            }
        }
    }

    /// The lots move, with the cost and the day they have.
    fn carry(&mut self, t: &Transfer) {
        let held = self.places.get(&t.from.place).map_or(Qty::ZERO, Lots::held);
        let units = t.units.unwrap_or(held);
        if t.units.is_none() {
            self.walked.patches.push((t.row, units));
            if held.is_zero() {
                let d = Diagnostic::error(Code::All, format!("{} holds no {} to move", self.facts.place_name(t.from.place), self.facts.unit_name(self.unit))).at(t.at.file, t.at.span, "`all` of nothing");
                return self.walked.diagnostics.push(d);
            }
        }
        let Some(slices) = self.take(&Leaving::moving(t, units)) else { return };
        let to = lots_of(&mut self.places, self.facts, self.unit, t.to);
        for slice in slices {
            to.arrive(slice.lot, Lot { units: slice.units, basis: slice.basis, acquired: slice.acquired, held_since: slice.held_since, replaced: slice.replaced });
            for (place, sign) in [(t.from.place, -1), (t.to, 1)] {
                self.walked.shifts.push(Shift { place, unit: self.unit, acquired: slice.acquired, units: Qty(sign * slice.units.0), basis: Qty(sign * slice.basis.0), line: t.line });
            }
        }
    }

    /// The slices a line takes from its place, or none if it takes nothing, which is said: the lots stay as they were.
    fn take(&mut self, l: &Leaving<'_>) -> Option<Vec<Slice>> {
        let lots = lots_of(&mut self.places, self.facts, self.unit, l.from.place);
        // The lots a line may take from: the ones it names, or all of them. The place's policy orders them.
        let days: Option<Vec<Day>> = l.from.lots.as_ref().map(|named| named.iter().map(|n| n.day).collect());
        let candidates: Vec<&Open> = match &days {
            Some(days) => lots.open_on(days).collect(),
            None => lots.open().collect(),
        };
        let reach = Qty(candidates.iter().map(|lot| lot.left()).sum());
        let problem = if let Some(n) = l.from.lots.iter().flatten().find(|n| !candidates.iter().any(|lot| lot.acquired == n.day)) {
            Some(no_lot(self.facts, self.unit, l, n, lots))
        } else if l.units > reach {
            Some(if days.is_some() { insufficient(self.facts, self.unit, l, reach) } else { shortfall(self.facts, self.unit, l, reach, l.units - reach) })
        } else if self.facts.order(l.from.place, self.unit).is_none() && l.units < reach {
            ambiguity(self.facts, self.unit, &self.origins, l, &candidates)
        } else {
            None
        };
        if let Some(d) = problem {
            self.walked.diagnostics.push(d);
            return None;
        }
        let mut slices = Vec::new();
        let taken = match &days {
            Some(days) => lots.take_among(days, l.units, |s| slices.push(s)),
            None => lots.take(l.units, |s| slices.push(s)),
        };
        taken.expect("the place holds what the line takes");
        Some(slices)
    }
}

/// A line names a day on which no lot of the place was bought.
fn no_lot(facts: &Facts, unit: Unit, l: &Leaving<'_>, named: &Named, lots: &Lots) -> Diagnostic {
    let (place, name) = (facts.place_name(l.from.place), facts.unit_name(unit));
    let mut d = Diagnostic::error(Code::Lot, format!("`{place}` holds no {name} bought on {}", named.day)).at(named.at.file, named.at.span, "no lot of it was bought this day");
    let mut days: Vec<Day> = lots.open().map(|lot| lot.acquired).collect();
    days.sort_by_key(|day| ((day.0 - named.day.0).abs(), *day));
    days.dedup();
    for day in days.into_iter().take(3) {
        d = d.choice(format!("the lot bought on {day}"), vec![Edit { file: named.at.file, span: named.at.span, text: day.to_string() }]);
    }
    if lots.held().is_zero() {
        d = d.note_that(format!("`{place}` holds no {name} at all"));
    }
    d
}

/// The lots a line names hold less than it takes.
fn insufficient(facts: &Facts, unit: Unit, l: &Leaving<'_>, reach: Qty) -> Diagnostic {
    let place = facts.place_name(l.from.place);
    Diagnostic::error(Code::Short, format!("the lots of `{place}` the line names hold {}, and it takes {}", facts.show(reach, unit), facts.show(l.units, unit)))
        .at(l.at.file, l.at.span, format!("{} of {}", facts.show(l.units, unit), facts.show(reach, unit)))
        .help("name more lots, or leave the brackets off and let the place's policy choose")
}

/// Whether a line that names no lots could take from lots that differ, and the place has no policy to choose: said, with
/// what each lot would realize, and a fix to name each day, where naming it settles the choice: lots bought on one day
/// that differ (a lot that replaced a loss is a lot of its own, with the cost and the term it was given) are not told
/// apart by their day, and that is said instead.
fn ambiguity(facts: &Facts, unit: Unit, origins: &[At], l: &Leaving<'_>, open: &[&Open]) -> Option<Diagnostic> {
    if open.iter().all(|lot| l.alike(lot, open[0])) {
        return None;
    }
    let (place, name) = (facts.place_name(l.from.place), facts.unit_name(unit));
    let message = if l.proceeds.is_some() { format!("which {name} did this sell? The lots give different gains") } else { format!("which {name} did this move? The lots cost different amounts") };
    let mut d = Diagnostic::error(Code::Ambiguous, message).at(l.at.file, l.at.span, format!("{} {} from {place}", l.verb(), facts.show(l.units, unit)));
    let mut offered: Vec<Day> = Vec::new();
    for lot in open.iter().copied() {
        let take = l.units.0.min(lot.left());
        let what = match l.proceeds {
            Some(proceeds) => format!("{} would realize {}", facts.show(Qty(take), unit), facts.show(cumulative(proceeds, take, l.units.0) - lot.basis_of(take), facts.base)),
            None => format!("{} cost {}", facts.show(Qty(take), unit), facts.show(lot.basis_of(take), facts.base)),
        };
        let bought = origins[lot.origin as usize];
        let replaced = if lot.replaced { format!(" (it replaced a loss, and is held since {})", lot.held_since) } else { String::new() };
        d = d.with(bought.file, bought.span, format!("bought {}{replaced}: {what}", lot.acquired));
        if !offered.contains(&lot.acquired) {
            offered.push(lot.acquired);
            if open.iter().filter(|other| other.acquired == lot.acquired).all(|other| l.alike(lot, other)) {
                let insert = Edit { file: l.from.at.file, span: Span { start: l.from.at.span.end, end: l.from.at.span.end }, text: format!("[{}]", lot.acquired) };
                d = d.choice(format!("take it from the lot bought {}: `{place}[{}]`", lot.acquired, lot.acquired), vec![insert]);
            } else {
                d = d.help(format!("the lots bought {} differ, so `{place}[{}]` does not tell them apart", lot.acquired, lot.acquired));
            }
        }
    }
    let relieved = if l.proceeds.is_some() { "relieves nothing: its gain is unknown, not guessed" } else { "moves nothing: which lots arrive is unknown, not guessed" };
    Some(d.note_that(format!("the line {relieved}")).help(format!("to always take the oldest first, declare it on the place: `select fifo` under `{place}`; `lifo` takes the newest, `hifo` the dearest")))
}

/// Gains from money taken out of accounts, after the flows are final: money in an account whose kind keeps its basis
/// (`basis zero`, a 401(k); `basis cost`, a 529) is a lot for each deposit (at its cost, or at none; what the market grew
/// it by has none either way), and a withdrawal relieves them as the kind selects (`select prorata`: its share of the
/// basis, on the balance just before; else oldest first), realizing what it takes beyond its basis. One pass over the
/// flows in day order, each account its own position. A flow for what the kind `pays`, or a purpose under it, is
/// `Paid` and the rest `Withdrawn`: both relieve the lots (a 529's pro rata needs them), but only the second takes
/// the earnings out. `acquisitions` say what the opening holdings cost and since when.
pub(crate) fn withdrawals(workers: usize, facts: &Facts, f: &Flows<Qty>, lines: &Lines, acquisitions: &[Acquisition]) -> Vec<Gain> {
    let base = facts.base;
    let rules: Vec<Option<Keeps>> = facts.places.iter().map(|p| p.kind.map(|k| &facts.kinds[k]).and_then(|k| Some(Keeps { basis: k.basis?, prorata: k.select == Some(Select::ProRata), pays: k.pays }))).collect();
    let stated: HashMap<At, (Day, Qty)> = acquisitions.iter().filter(|a| a.unit == base).map(|a| (a.at, (a.day, a.basis))).collect();
    // Each account's lots: the day, the units and basis left, and where written.
    let mut lots: Vec<Vec<(Day, Qty, Qty, At)>> = vec![Vec::new(); facts.places.len()];
    let mut gains = Vec::new();
    // Only the flows that move base money into or out of an account that keeps lots matter, and they are found in
    // stretches side by side; the accounts' lots are then walked in the order of the flows.
    let workers = par::enough(workers, f.len());
    let moving = |i: usize| f.modality[i] == Modality::Actual && f.unit[i] == base && f.from[i] != f.to[i] && (rules[f.to[i].0 as usize].is_some() || rules[f.from[i].0 as usize].is_some());
    let moves: Vec<usize> = par::map_on(workers, &par::split(f.len(), workers), |rows| rows.clone().filter(|&i| moving(i)).collect::<Vec<_>>()).concat();
    for i in moves {
        let (from, to, amount, day) = (f.from[i], f.to[i], f.amount[i], f.day[i]);
        let at = lines[Lines::id(f.source[i])].at;
        if let Some(keeps) = rules[to.0 as usize] {
            // An opening says what it cost and since when (`basis 19_850 USD since 2019-01-01`); a deposit, what it was.
            let (bought, basis) = stated.get(&at).copied().unwrap_or((day, if keeps.basis == Basis::Zero || from == MARKET { Qty::ZERO } else { amount }));
            lots[to.0 as usize].push((bought, amount, basis, at));
        }
        let Some(keeps) = rules[from.0 as usize] else { continue };
        if to == MARKET {
            continue; // bought into within the account: not taken out
        }
        let position = &mut lots[from.0 as usize];
        let held: Qty = position.iter().map(|l| l.1).sum();
        if held.0 <= 0 {
            continue;
        }
        let (acquired, purchase) = position.iter().find(|l| l.1.0 > 0).map_or((day, at), |l| (l.0, l.3));
        let taken = if keeps.prorata { relieve_prorata(position, amount.min(held), held) } else { relieve_oldest(position, amount) };
        let paid = keeps.pays.is_some_and(|pays| facts.purposes.is_a(Id::new(f.purpose[i].0), Id::new(pays.0)));
        let taking = if paid { Taking::Paid } else { Taking::Withdrawn };
        gains.push(Gain { place: from, unit: base, acquired, held_since: acquired, sold: day, units: amount, basis: taken, proceeds: amount, long: long_term(acquired, day), taking, line: Lines::id(f.source[i]), sale: at, purchase, adjustment: Qty::ZERO });
    }
    gains
}

/// What an account's kind says of the money in it.
#[derive(Clone, Copy)]
struct Keeps {
    /// What money put in costs.
    basis: Basis,
    /// Whether a withdrawal takes its share of every lot, not the oldest first.
    prorata: bool,
    /// What the account may pay without taking anything out of it.
    pays: Option<Purpose>,
}

/// Every lot gives up the same share of itself: the units on the cumulative curve, so they add to `amount`, and the
/// basis rounded once, as the whole position's share, then handed to the lots on the curve of their bases, so the
/// parts add to it exactly. Rounding each lot's share on its own would drift from that one rounding. The basis taken.
fn relieve_prorata(lots: &mut [(Day, Qty, Qty, At)], amount: Qty, held: Qty) -> Qty {
    let whole: Qty = lots.iter().map(|l| l.2).sum();
    let taken = cumulative(whole, amount.0, held.0);
    let mut units = Shares::new(amount, held.0).expect("held is positive");
    let mut basis = Shares::new(taken, whole.0);
    for lot in lots.iter_mut().filter(|l| l.1.0 > 0) {
        let part = units.take(lot.1.0);
        let released = basis.as_mut().map_or(Qty::ZERO, |b| b.take(lot.2.0));
        (lot.1, lot.2) = (lot.1 - part, lot.2 - released);
    }
    taken
}

/// The oldest lots first, each for what it has: the basis taken.
fn relieve_oldest(lots: &mut [(Day, Qty, Qty, At)], amount: Qty) -> Qty {
    let mut left = amount;
    let mut taken = Qty::ZERO;
    for lot in lots.iter_mut().filter(|l| l.1.0 > 0) {
        if left.is_zero() {
            break;
        }
        let part = lot.1.min(left);
        let basis = cumulative(lot.2, part.0, lot.1.0);
        (lot.1, lot.2) = (lot.1 - part, lot.2 - basis);
        left -= part;
        taken += basis;
    }
    taken
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Source;

    const WALLET: &str = "base USD
use std

entity me : person
  checking : deposit
  wallet : asset
commodity BTC : crypto
  precision 4

2025-01-02 checking -> wallet 1 BTC @ 100.00 USD
2025-02-01 wallet 1 BTC -> checking @ 90.00 USD
2025-02-10 checking -> wallet 3 BTC @ 95.00 USD
2025-05-01 wallet 1 BTC -> checking @ 100.00 USD
";

    #[test]
    fn pieces_of_one_purchase_are_told_apart_by_what_they_cost_and_not_by_their_day() {
        let book = Book::read(&[Source { path: "wallet.ax", text: WALLET }]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let rule: Rule<'_> = &|gain: &Gain| Some(Carry { amount: -gain.gain(), within: Length::days(30) });
        let btc = book.unit("BTC").unwrap();
        let walked = relieve_all(1, &book, book.dealings(), &[btc], Ask { through: Day::MAX, ranked: false }, Some(rule));
        // The loss of 10.00 on the one BTC sold goes to one of the three bought: the wallet has two lots, bought on one day.
        let [d] = &walked.diagnostics[..] else { panic!("one thing is said: {:?}", walked.diagnostics) };
        assert_eq!((d.code, d.message.as_str()), (Code::Ambiguous, "which BTC did this sell? The lots give different gains"));
        assert!(d.labels.iter().any(|l| l.text.starts_with("bought 2025-02-10 (it replaced a loss, and is held since 2025-01-11)")), "{:?}", d.labels);
        assert!(d.helps.iter().all(|h| h.edits.is_empty()), "no fix names the day, which names both");
        assert!(d.helps[0].message.contains("`wallet[2025-02-10]` does not tell them apart"), "{:?}", d.helps);
        assert!(walked.gains.iter().all(|g| g.sold != Day::parse(b"2025-05-01").unwrap()), "and the sale relieves nothing");
    }
}
