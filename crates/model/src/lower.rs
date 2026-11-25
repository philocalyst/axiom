//! The third phase: the journal, to rows.
//!
//! A flow's line is one row; its legs are rows carved on from where it arrived (or gathered into where it left); a
//! trade is two rows through the market, and a lot or a disposal; a contract's occurrence is the rows its term says
//! (`dues::keep`); and an event moves what its code names: a pending check settled is its doubt taken back and its
//! money moved, a return is the flow turned round. Amounts written `?` are rows of nothing, until the statements
//! around them say (`stretch`).

use std::collections::HashSet;

use axiom_core::{Bits, Cascade, Day, Id, Narrowed, Qty, Ratio, par};
use axiom_engine::{Modality, Place, Purpose, Row, Unit};
use axiom_syntax::{Code, Diagnostic, Edit};

use crate::claims::Claim;
use crate::dues::Unfolds;
use crate::journal::{Cash, Event, FlowLine, Journal, Leg, Outcome, Paid, Quote, Side, Size, Trade};
use crate::{Acquisition, At, Disposal, Facts, Gain, Holding, Line, Lines, MARKET, OPENING, Price, Shift, Transfer, convert, group};

/// What lowering reads and adds to while it makes rows: the facts, the table of written lines and the diagnostics, the
/// prices lines wrote (a price looked up meanwhile is a written one), and the day the books begin.
pub(crate) struct Lowering<'a> {
    pub facts: &'a Facts,
    pub lines: &'a mut Lines,
    pub found: &'a mut Vec<Diagnostic>,
    pub prices: &'a [Price],
    pub begins: Day,
}

impl Lowering<'_> {
    /// What lowering a flow looks at, for as long as nothing else is done with the lowering.
    pub fn looking(&mut self) -> Looking<'_> {
        Looking { facts: self.facts, lines: self.lines, found: self.found, prices: self.prices }
    }
}

/// What lowering one flow looks at and says: the facts, the written lines and the prices, which it only reads, and the
/// diagnostics it adds. A flow's rows are a function of these and the flow alone, so flows are lowered side by side,
/// each worker saying into diagnostics of its own.
pub(crate) struct Looking<'a> {
    pub facts: &'a Facts,
    pub lines: &'a Lines,
    pub found: &'a mut Vec<Diagnostic>,
    pub prices: &'a [Price],
}

/// What lowering makes: rows, and what the lines say that is not a row.
#[derive(Default)]
pub(crate) struct Lowered {
    pub rows: Vec<Row<Qty>>,
    /// Rows whose amount is `?`.
    pub holes: Vec<Hole>,
    /// Each written flow that carries a `^code`, by its line, and the rows it made: its legs move with it, and a code
    /// is what a pending line is settled by.
    pub items: Vec<(Id<Line>, std::ops::Range<usize>)>,
    /// What lowering owes: the deposits a contract holds, paid back when they fall due.
    pub claims: Vec<Claim>,
    /// The prices the trades imply, kept apart from the written ones: a price looked up while lowering is a written one.
    pub quotes: Vec<Price>,
    pub acquisitions: Vec<Acquisition>,
    pub disposals: Vec<Disposal>,
    pub transfers: Vec<Transfer>,
    /// What the sales realized, and what the moves and splits did to the lots, as the walk of the lots has it.
    pub gains: Vec<Gain>,
    pub shifts: Vec<Shift>,
    /// What the dated lines make of each contract.
    pub unfolds: Unfolds,
}

impl Lowered {
    /// What another lowering made, after what this one has: its rows come after these, and everything of its that
    /// points at a row of its own points at the same row here.
    fn append(&mut self, other: Lowered) {
        let Lowered { rows, holes, items, claims, quotes, acquisitions, disposals, transfers, gains, shifts, unfolds: _ } = other;
        let by = self.rows.len();
        self.rows.extend(rows);
        self.holes.extend(holes.into_iter().map(|hole| Hole { row: hole.row + by, ..hole }));
        self.items.extend(items.into_iter().map(|(line, rows)| (line, rows.start + by..rows.end + by)));
        self.claims.extend(claims);
        self.quotes.extend(quotes);
        self.acquisitions.extend(acquisitions);
        self.disposals.extend(disposals);
        self.transfers.extend(transfers.into_iter().map(|transfer| Transfer { row: transfer.row + by, ..transfer }));
        self.gains.extend(gains);
        self.shifts.extend(shifts);
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hole {
    pub row: usize,
    pub at: At,
}

/// The rows of the journal, in the order of its lines. A row is numbered by its place among those made before it, and the
/// holes, the items and the moves of lots point at their rows by that number. A flow's rows are its own, so the flows are
/// lowered side by side, in stretches on at most `workers` threads, and joined in order, each stretch's numbers moved to
/// where its rows land. The rest is one ordered pass: the contracts mint lines of their own as they post (`dues::keep`),
/// and an event settles the pending rows made before it. What is made commodity by commodity is the walk of the lots, on
/// at most `workers` threads.
pub(crate) fn lower(workers: usize, facts: &Facts, lines: &mut Lines, found: &mut Vec<Diagnostic>, j: &Journal, begins: Day) -> Lowered {
    let mut lw = Lowering { facts, lines, found, prices: &j.prices, begins };
    let mut out = Lowered::default();
    for o in &j.openings {
        let signed = Qty(o.amount.0 * facts.places[o.place.0 as usize].class.sign());
        out.rows.push(Row { day: o.day, from: OPENING, to: o.place, unit: o.unit, purpose: Purpose(0), modality: Modality::Actual, amount: signed, tie: Place::NONE, source: o.line.raw() });
        if o.unit != facts.base || o.basis.is_some() || o.since.is_some() {
            let at = lw.lines[o.line].at;
            out.acquisitions.push(Acquisition { day: o.since.unwrap_or(o.day), place: o.place, unit: o.unit, units: o.amount, basis: o.basis.unwrap_or(o.amount), at });
        }
    }
    for c in &j.costs {
        if let Some(basis) = base_cost(&mut lw.looking(), c.basis, c.unit, c.since, c.at) {
            out.acquisitions.push(Acquisition { day: c.since, place: c.asset, unit: c.unit, units: c.basis, basis, at: c.at });
        }
    }
    journal_flows(workers, &mut lw, &mut out, j);
    out.unfolds = crate::dues::keep(&mut lw, j, &mut out);
    let mut events: Vec<&Event> = j.events.iter().collect();
    events.sort_by_key(|e| (e.day, e.at.file, e.at.span.start));
    let mut pending = Pending::new(&out, lw.lines);
    for e in events {
        event(&mut lw, &j.codes, &mut out, &mut pending, e);
    }
    crate::lots::walk(workers, facts, lw.found, &j.splits, &mut out);
    out
}

/// Flows a worker should have at least when the journal's flows are lowered: starting and joining a worker takes about
/// 50µs and lowering a flow about 25ns, so a worker repays itself from about 2,000.
const FLOWS_PER_WORKER: usize = 2_048;

/// The stretches the journal's flows are lowered in for each worker: more than one, so that a worker that draws light
/// ones claims more of them.
const STRETCHES: usize = 4;

/// The rows of the journal's flows, added to `out` after what it has: each stretch of the flows is lowered into rows and
/// diagnostics of its own, and they are joined in the order of the stretches.
fn journal_flows(workers: usize, lw: &mut Lowering<'_>, out: &mut Lowered, j: &Journal) {
    let workers = workers.min(par::workers_of(j.flows.len(), FLOWS_PER_WORKER));
    let stretches = j.flows.stretches(workers * STRETCHES);
    let (facts, lines, prices) = (lw.facts, &*lw.lines, lw.prices);
    let made = par::map_on(workers, &stretches, |stretch| {
        let mut part = Lowered { rows: Vec::with_capacity(2 * stretch.iter().map(|run| run.len()).sum::<usize>()), ..Lowered::default() };
        let mut found = Vec::new();
        let mut looking = Looking { facts, lines, found: &mut found, prices };
        for f in stretch.iter().copied().flatten() {
            let start = part.rows.len();
            flow(&mut looking, &mut part, f);
            if lines[f.line].code.is_some() {
                part.items.push((f.line, start..part.rows.len()));
            }
        }
        (part, found)
    });
    out.rows.reserve(made.iter().map(|(part, _)| part.rows.len()).sum());
    for (part, found) in made {
        out.append(part);
        lw.found.extend(found);
    }
}

/// What `amount` of `unit` is worth in the base currency on `day`; said if the commodity has no price by then. `what`
/// says what the worth is of.
fn worth(lw: &mut Looking<'_>, amount: Qty, unit: Unit, day: Day, at: At, what: &str) -> Option<Qty> {
    let value = lw.facts.value(lw.prices, amount, unit, day);
    if value.is_none() {
        let (unit, base) = (lw.facts.unit_name(unit).to_owned(), lw.facts.unit_name(lw.facts.base).to_owned());
        let d = Diagnostic::error(Code::Price, format!("{unit} has no price in {base} by {day}, so {what} is unknown"))
            .at(at.file, at.span, format!("worth {base} in {unit}"))
            .help(format!("price it on or before {day}: `{day} {unit} = PRICE {base}`"));
        lw.found.push(d);
    }
    value
}

/// What `amount` of `unit` cost in the base currency on `day`; said if the commodity has no price by then.
fn base_cost(lw: &mut Looking<'_>, amount: Qty, unit: Unit, day: Day, at: At) -> Option<Qty> {
    worth(lw, amount, unit, day, at, "what it cost the asset")
}

/// What the owner pays for an asset for a purpose under `capital` (`#improvement of house`) is part of what it cost:
/// a lot of the asset, so a later sale and the laws read its basis. What comes in for it (`#sale of house`) is the
/// other end of that, and is not a cost. A bill for it (`me owes summit-roofing` with `14_200 USD #improvement of
/// house`) is part of what it cost the day it is owed, the day the work was done, whenever it is paid; the payment
/// that settles the bill is not a second part. Read once the claims have settled, and makes the lots they come to.
///
/// Few rows are paid for an asset, and a row says nearly all of it itself: the written line of only the rows that pass the
/// row's own tests is read.
pub(crate) fn capital(lw: &mut Lowering<'_>, claims: &[Claim], rows: &[Row<Qty>]) -> Vec<Acquisition> {
    let facts = lw.facts;
    let Some(capital) = facts.purpose("capital") else { return Vec::new() };
    let capital = facts.purpose_range(capital);
    let bills: Vec<(Place, Day, Unit, Qty, At)> = claims
        .iter()
        .filter(|c| capital.contains(&c.purpose.0) && facts.owned(c.debtor) && !facts.owned(c.creditor))
        .filter_map(|c| Some((c.of?, c.day, c.unit, c.amount, c.at)))
        .collect();
    let settling: HashSet<At> = claims.iter().filter(|c| c.of.is_some() && capital.contains(&c.purpose.0)).flat_map(|c| c.settled.iter().map(|&(_, _, at)| at)).collect();
    let mut lots = Vec::new();
    for (asset, day, unit, amount, at) in bills {
        if let Some(basis) = base_cost(&mut lw.looking(), amount, unit, day, at) {
            lots.push(Acquisition { day, place: asset, unit, units: amount, basis, at });
        }
    }
    let paid = |row: &&Row<Qty>| row.modality == Modality::Actual && row.amount.0 > 0 && capital.contains(&row.purpose.0) && facts.owned(row.from) && !facts.owned(row.to);
    for row in rows.iter().filter(paid) {
        let line = lw.lines[Lines::id(row.source)];
        let Some(asset) = line.of else { continue };
        if settling.contains(&line.at) {
            continue;
        }
        if let Some(basis) = base_cost(&mut lw.looking(), row.amount, row.unit, row.day, line.at) {
            lots.push(Acquisition { day: row.day, place: asset, unit: row.unit, units: row.amount, basis, at: line.at });
        }
    }
    lots
}

/// What an arrival of `purpose` from outside the owner's books becomes at `place`: a kind that `takes pre-tax-deferral
/// from wages` makes something else of what arrives at its places, as pay set aside before tax is not pay, whoever wrote
/// the line. Only an arrival is re-purposed; what the owner moves in from their own pocket says its own purpose.
///
/// A leg of a line is part of the flow its head brought in, so a leg carved on from an arrival (`me <- acme 8_000 USD`
/// with `-> retirement 800 USD` under it) arrives at its place as the head did, from outside and for what the head was
/// for: a stub's leg to the 401(k) is the deferral, as the flow `acme -> retirement 800 USD` is. A leg that says its
/// own purpose keeps it.
fn taken(facts: &Facts, place: Place, purpose: Purpose) -> Purpose {
    let Some(kind) = facts.kind_of(place) else { return purpose };
    kind.takes.iter().find(|take| facts.purpose_range(take.from).contains(&purpose.0)).map_or(purpose, |take| take.to)
}

/// Every arrival from outside made what its place takes it for. Read once the rows are all made, so every row, a planned
/// one too, has the purpose the laws and the views should see.
pub(crate) fn takes(workers: usize, facts: &Facts, rows: &mut [Row<Qty>]) {
    par::fill_on(par::enough(workers, rows.len()), rows, |_, row| {
        if !facts.owned(row.from) {
            row.purpose = taken(facts, row.to, row.purpose);
        }
    });
}

fn flow(lw: &mut Looking<'_>, out: &mut Lowered, f: &FlowLine) {
    let at = lw.lines[f.line].at;
    let amount = match f.amount {
        Size::Known(amount) => amount,
        Size::Hole | Size::All => Qty::ZERO,
    };
    let head = Row { day: f.day, from: f.from, to: f.to, unit: f.unit, purpose: f.purpose, modality: f.modality, amount, tie: f.tie, source: f.line.raw() };
    match f.amount {
        Size::Hole => {
            out.holes.push(Hole { row: out.rows.len(), at });
            out.rows.push(head);
        }
        // How many it is, only the lots can say: the walk writes it in.
        Size::All => transfer(out, f, head, None, at),
        Size::Known(units) => match f.trade {
            Some(trade) => trading(lw, out, f, trade, head, at),
            None if f.headless => headless(lw, out, head, &f.legs),
            None if f.legs.is_empty() && lw.facts.holds_lots(f.unit) && lw.facts.owned(f.from) => {
                if lw.facts.owned(f.to) {
                    transfer(out, f, head, Some(units), at);
                } else {
                    payment(lw, out, f, head, at);
                }
            }
            None => carve(lw, out, head, &f.legs),
        },
    }
}

/// The place a flow takes units from, and the lots it names.
fn holding(f: &FlowLine) -> Holding {
    Holding { place: f.from, at: f.from_at, lots: f.lots.clone() }
}

/// Units moving between two of the owner's places: their lots go with them, and nothing is realized.
fn transfer(out: &mut Lowered, f: &FlowLine, head: Row<Qty>, units: Option<Qty>, at: At) {
    out.rows.push(head);
    out.transfers.push(Transfer { day: f.day, line: f.line, from: holding(f), to: f.to, unit: f.unit, units, row: out.rows.len() - 1, at });
}

/// Units paid to a party in kind, a network fee: a disposal at what they were worth that day.
fn payment(lw: &mut Looking<'_>, out: &mut Lowered, f: &FlowLine, head: Row<Qty>, at: At) {
    out.rows.push(head);
    if let Some(proceeds) = worth(lw, head.amount, f.unit, f.day, at, "what they fetched") {
        out.disposals.push(Disposal { day: f.day, line: f.line, from: holding(f), unit: f.unit, units: head.amount, proceeds, at });
    }
}

/// A flow that exchanges units for cash: through the market, and a lot or a disposal.
fn trading(lw: &mut Looking<'_>, out: &mut Lowered, f: &FlowLine, trade: Trade, head: Row<Qty>, at: At) {
    let facts = lw.facts;
    let units = head.amount;
    let (cost, quote) = settle(lw, f, trade.cash, units, at);
    if let Some(per) = rate(facts, f, trade.cash, cost, units) {
        out.quotes.push(Price { day: f.day, unit: f.unit, quote, per, written: false });
    }
    let leg = |from, to, unit, amount| Row { from, to, unit, amount, ..head };
    match trade.side {
        Side::Buy => {
            out.rows.extend([leg(f.from, MARKET, quote, cost), leg(MARKET, f.to, f.unit, units)]);
            arrival(lw, out, f, units, trade, cost, at);
        }
        Side::Sell => {
            if facts.owned(f.to) {
                out.rows.extend([leg(f.from, MARKET, f.unit, units), leg(MARKET, f.to, quote, cost)]);
            } else {
                // Units sold to pay a party (shares sold to cover the tax on a vest): the place sells them, and pays what
                // they fetched, so the payment is the cash and the sale is no payment.
                let sold = Row { purpose: Purpose(0), ..head };
                out.rows.extend([Row { to: MARKET, ..sold }, Row { from: MARKET, to: f.from, unit: quote, amount: cost, ..sold }, leg(f.from, f.to, quote, cost)]);
            }
            out.disposals.push(Disposal { day: f.day, line: f.line, from: holding(f), unit: f.unit, units, proceeds: cost, at });
        }
        Side::InKind => {
            out.rows.push(head);
            arrival(lw, out, f, units, trade, cost, at);
        }
        Side::Swap => {
            out.rows.extend([leg(f.from, MARKET, f.unit, units), leg(MARKET, f.from, quote, cost)]);
            // What the units fetched is what the money says if one side is money, else what the units given were worth
            // that day, or failing a price for them, what came back. What came back is then a lot, at that cost.
            let fetched = if quote == facts.base { Some(cost) } else { facts.value(lw.prices, units, f.unit, f.day).or_else(|| facts.value(lw.prices, cost, quote, f.day)) };
            let Some(proceeds) = fetched.or_else(|| worth(lw, units, f.unit, f.day, at, "what the units fetched")) else { return };
            out.disposals.push(Disposal { day: f.day, line: f.line, from: holding(f), unit: f.unit, units, proceeds, at });
            if facts.holds_lots(quote) {
                out.acquisitions.push(Acquisition { day: f.day, place: f.from, unit: quote, units: cost, basis: proceeds, at });
            }
        }
    }
}

/// A lot arriving where the flow goes: it cost what the trade says, or what the line states as its `basis`.
fn arrival(lw: &mut Looking<'_>, out: &mut Lowered, f: &FlowLine, units: Qty, trade: Trade, cost: Qty, at: At) {
    let basis = match trade.basis {
        Some((amount, in_unit)) => worth(lw, amount, in_unit, f.day, at, "what the units cost"),
        None => Some(cost),
    };
    if let Some(basis) = basis {
        out.acquisitions.push(Acquisition { day: f.day, place: f.to, unit: f.unit, units, basis, at });
    }
}

/// What changes hands for `units`, and in what: the cash the line states, else what its price makes of them. A stated
/// cash the price does not make is said, and the trade posts with the cash.
fn settle(lw: &mut Looking<'_>, f: &FlowLine, cash: Cash, units: Qty, at: At) -> (Qty, Unit) {
    let facts = lw.facts;
    let quoted = |q: Quote| convert(units, facts.scale(f.unit), q.per, facts.scale(q.unit));
    match cash {
        Cash::Quoted(q) => (quoted(q), q.unit),
        Cash::Stated(p) => (p.amount, p.unit),
        Cash::Both(p, q) => {
            let made = quoted(q);
            if made != p.amount {
                mismatch(lw, f, units, p, q, made, at);
            }
            (p.amount, p.unit)
        }
    }
}

/// What one unit was worth, as a rate: the price the line quotes, else the one its cash implies.
fn rate(facts: &Facts, f: &FlowLine, cash: Cash, paid: Qty, units: Qty) -> Option<Ratio> {
    match cash {
        Cash::Quoted(q) | Cash::Both(_, q) => Some(q.per),
        Cash::Stated(p) => {
            let num = paid.0 as i128 * 10i128.pow(facts.scale(f.unit) as u32);
            let den = units.0 as i128 * 10i128.pow(facts.scale(p.unit) as u32);
            Ratio::new(i64::try_from(num).ok()?, i64::try_from(den).ok()?)
        }
    }
}

/// A line states its cash and quotes a price, and they do not agree: the price makes the units cost something else.
fn mismatch(lw: &mut Looking<'_>, f: &FlowLine, units: Qty, paid: Paid, quote: Quote, made: Qty, at: At) {
    let facts = lw.facts;
    let price = format!("{} {}", facts.text(At { file: at.file, span: quote.at }), facts.unit_name(quote.unit));
    let (shown_units, shown_made, shown_paid) = (facts.show(units, f.unit), facts.show(made, quote.unit), facts.show(paid.amount, paid.unit));
    let mut d = Diagnostic::error(Code::Price, format!("{shown_units} at {price} cost {shown_made}, and the line says {shown_paid}"))
        .at(at.file, paid.at, format!("the line says {shown_paid}"))
        .with(at.file, quote.at, "the price")
        .note_that("the trade posts with the cash the line states")
        .choice(format!("the amount is {shown_made}"), vec![Edit { file: at.file, span: paid.at, text: shown_made }]);
    // The price at which the units cost exactly what the line says, when there is one.
    let exact = paid.amount.0 as i128 * 10i128.pow(facts.scale(f.unit) as u32);
    if units.0 > 0 && exact % units.0 as i128 == 0 {
        let per = group(&Qty((exact / units.0 as i128) as i64).display(facts.scale(quote.unit)).to_string());
        d = d.choice(format!("the price is {per} {}", facts.unit_name(quote.unit)), vec![Edit { file: at.file, span: quote.at, text: per }]);
    }
    lw.found.push(d);
}

/// What the legs of each set take, and what is left for the one that takes the rest; an error if they take more
/// than the whole.
fn rests(lw: &mut Looking<'_>, head: &Row<Qty>, legs: &[Leg]) -> Option<[Qty; 2]> {
    let mut left = [head.amount, head.amount];
    for leg in legs {
        left[leg.gather as usize] -= leg.takes(head.amount).unwrap_or(Qty::ZERO);
    }
    for (gather, rest) in left.iter().enumerate() {
        if rest.0 < 0 {
            let at = lw.lines[Lines::id(head.source)].at;
            let took = head.amount - *rest;
            let d = Diagnostic::error(Code::Split, format!("the legs {} {} of {}", if gather == 1 { "bring" } else { "take" }, lw.facts.show(took, head.unit), lw.facts.show(head.amount, head.unit)))
                .at(at.file, at.span, format!("{} more than the whole", lw.facts.show(-*rest, head.unit)))
                .help("lower a leg, or raise the total");
            lw.found.push(d);
            return None;
        }
    }
    Some(left)
}

/// A flow and its legs: the whole reaches `to`, each carving leg moves its part on, and each gathering leg brings
/// its part into `from`. An envelope as a leg's place is paid into, or from, where its money sits.
pub(crate) fn carve(lw: &mut Looking<'_>, out: &mut Lowered, head: Row<Qty>, legs: &[Leg]) {
    let Some(left) = rests(lw, &head, legs) else { return };
    let facts = lw.facts;
    out.rows.push(head);
    for leg in legs {
        let (place, tie) = match facts.places[leg.target.0 as usize].via {
            Some(via) => (via, leg.target),
            None => (leg.target, leg.tie.unwrap_or(head.tie)),
        };
        let end = if leg.gather { head.from } else { head.to };
        let (from, to) = if leg.gather { (place, end) } else { (end, place) };
        let arrived = !leg.gather && !facts.owned(head.from);
        let purpose = leg.purpose.unwrap_or_else(|| match facts.owned(place) {
            true if arrived => taken(facts, place, head.purpose),
            true => head.purpose,
            false => facts.inferred_purpose(from, to),
        });
        let row = Row { from, to, purpose, tie, amount: leg.takes(head.amount).unwrap_or(left[leg.gather as usize]), source: leg.line.raw(), ..head };
        part(facts, out, row, leg);
    }
}

/// `us-checking -> 420 USD` with legs: the whole leaves `from` in parts, each a flow of its own, with nothing left.
fn headless(lw: &mut Looking<'_>, out: &mut Lowered, head: Row<Qty>, legs: &[Leg]) {
    let Some(left) = rests(lw, &head, legs) else { return };
    let facts = lw.facts;
    let rest = left[0];
    if !rest.is_zero() && legs.iter().all(|l| !l.rest()) {
        let at = lw.lines[Lines::id(head.source)].at;
        let d = Diagnostic::error(Code::Split, format!("the legs carve {} of {}", facts.show(head.amount - rest, head.unit), facts.show(head.amount, head.unit)))
            .at(at.file, at.span, format!("{} left over", facts.show(rest, head.unit)))
            .help("make the legs add up to the whole, or let one take the rest with `...`");
        lw.found.push(d);
        return;
    }
    for leg in legs {
        let (from, to) = if leg.gather { (leg.target, head.from) } else { (head.from, leg.target) };
        let purpose = leg.purpose.unwrap_or_else(|| if head.purpose.0 != 0 { head.purpose } else { facts.inferred_purpose(from, to) });
        let row = Row { from, to, purpose, tie: leg.tie.unwrap_or(head.tie), amount: leg.takes(head.amount).unwrap_or(rest), source: leg.line.raw(), ..head };
        part(facts, out, row, leg);
    }
}

/// One leg's row; a leg in another commodity arrives exchanged, through the market, at the rate the amounts imply.
fn part(facts: &Facts, out: &mut Lowered, row: Row<Qty>, leg: &Leg) {
    let Some((got, quote)) = leg.exchange else {
        out.rows.push(row);
        return;
    };
    out.rows.extend([Row { to: MARKET, ..row }, Row { from: MARKET, unit: quote, amount: got, ..row }]);
    let (s1, s2) = (facts.scale(row.unit) as u32, facts.scale(quote) as u32);
    if let Some(per) = Ratio::new((got.0 as i128 * 10i128.pow(s1)) as i64, (row.amount.0 as i128 * 10i128.pow(s2)) as i64) {
        out.quotes.push(Price { day: row.day, unit: row.unit, quote, per, written: false });
    }
}

/// The pending lines each code names: rows written `( … )`, by the line they are on, with what is still in doubt.
struct Pending {
    lines: Vec<Doubt>,
}

/// A line written `( … )` that carries a code: its rows, and what each has still in doubt.
struct Doubt {
    code: u32,
    line: Id<Line>,
    rows: Vec<usize>,
    left: Vec<Qty>,
}

impl Pending {
    fn new(out: &Lowered, written: &Lines) -> Pending {
        let lines = out
            .items
            .iter()
            .filter_map(|(line, rows)| {
                let code = written[*line].code?;
                let maybe: Vec<usize> = rows.clone().filter(|&i| out.rows[i].modality == Modality::Maybe).collect();
                (!maybe.is_empty()).then(|| Doubt { code, line: *line, left: maybe.iter().map(|&i| out.rows[i].amount).collect(), rows: maybe })
            })
            .collect();
        Pending { lines }
    }
}

/// `^code settled`, `void`, `returned`.
fn event(lw: &mut Lowering<'_>, codes: &[String], out: &mut Lowered, pending: &mut Pending, e: &Event) {
    let code = codes[e.code as usize].clone();
    if e.verb == Outcome::Returned {
        let actual: Vec<usize> = (0..out.rows.len()).filter(|&i| out.rows[i].modality == Modality::Actual && out.rows[i].amount.0 > 0 && lw.lines[Lines::id(out.rows[i].source)].code == Some(e.code) && out.rows[i].day <= e.day).collect();
        if actual.is_empty() {
            let d = Diagnostic::error(Code::Settle, format!("nothing carrying `^{code}` moved, to be returned")).at(e.at.file, e.at.span, "returned here");
            return lw.found.push(d);
        }
        for i in actual {
            let r = out.rows[i];
            out.rows.push(Row { day: e.day, from: r.to, to: r.from, source: e.line.raw(), ..r });
        }
        return;
    }
    let verb = if e.verb == Outcome::Settled { "settled" } else { "void" };
    // The candidates: lines carrying the code, written before, with something still in doubt.
    let lines = &pending.lines;
    let candidates = Bits::from_fn(lines.len(), |l| lines[l].code == e.code && out.rows[lines[l].rows[0]].day <= e.day && lines[l].left.iter().any(|q| q.0 > 0));
    let chosen = match Cascade::new(candidates).run([]) {
        Narrowed::One { candidate, .. } => candidate,
        Narrowed::None { .. } => {
            let written = (0..out.rows.len()).find(|&i| lw.lines[Lines::id(out.rows[i].source)].code == Some(e.code)).map(|i| lw.lines[Lines::id(out.rows[i].source)].at);
            let mut d = Diagnostic::error(Code::Settle, format!("nothing carrying `^{code}` is in doubt to be {verb}")).at(e.at.file, e.at.span, format!("{verb} here"));
            d = match written {
                Some(at) => d.with(at.file, at.span, "written as actual, or settled already").help("write the amount in parentheses where it was written, `(350 USD)`, if it was pending"),
                None => d.help("a pending line is written with its amount in parentheses and a code: `05 checking -> plumber (350 USD) ^check-1041`"),
            };
            return lw.found.push(d);
        }
        Narrowed::Many(left) => {
            let mut d = Diagnostic::error(Code::Settle, format!("`^{code}` names {} pending lines: which is {verb}?", left.count())).at(e.at.file, e.at.span, format!("{verb} here"));
            for l in left.iter() {
                let at = lw.lines[lines[l].line].at;
                d = d.with(at.file, at.span, "pending");
            }
            return lw.found.push(d.help("give each check its own code, `^check-1041`, `^check-1042`"));
        }
    };
    // What the pending line said of itself (what it is `of`, the days it pays for) is said of what clears it.
    let written = lw.lines[pending.lines[chosen].line];
    let event_line = &mut lw.lines[e.line];
    (event_line.of, event_line.covers, event_line.said_purpose) = (written.of, written.covers, written.said_purpose);
    let Doubt { rows, left, .. } = &mut pending.lines[chosen];
    for (k, &i) in rows.iter().enumerate() {
        let doubt = left[k];
        let amount = e.amount.unwrap_or(doubt);
        if amount > doubt {
            let r = out.rows[i];
            let d = Diagnostic::error(Code::Settle, format!("`^{code}` settles {} but only {} is in doubt", lw.facts.show(amount, r.unit), lw.facts.show(doubt, r.unit))).at(e.at.file, e.at.span, "this settlement");
            return lw.found.push(d);
        }
        left[k] -= amount;
        let r = out.rows[i];
        // Settled, the doubt ends on the day it cleared, and the money moves then. Void, it never was: the doubt is
        // taken back from the day it was written, so no period counts what never happened.
        let retract = if e.verb == Outcome::Void { r.day } else { e.day };
        out.rows.push(Row { day: retract, amount: -amount, source: e.line.raw(), ..r });
        if e.verb == Outcome::Settled {
            out.rows.push(Row { day: e.day, modality: Modality::Actual, amount, source: e.line.raw(), ..r });
        }
    }
}
