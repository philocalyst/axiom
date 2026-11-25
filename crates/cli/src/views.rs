//! What the books say, as tables. Every view is a read of the columns the engine keeps: balances are prefix sums,
//! a purpose's total is a filtered sum, and nothing here walks the journal to rebuild state (`lots` asks the model for
//! the walk of a commodity's lots, which is the one thing that is not a column).

use std::collections::{BTreeSet, HashSet};
use std::fmt::Write;

use axiom_core::{Day, Id, Qty, Ratio, Span as Length};
use axiom_engine::forecast::{MIN_HISTORY_MONTHS, Names, Outlook, PATHS, Spec};
use axiom_engine::{Admit, Modality, Place, Positions, Purpose, Unit};
use axiom_laws::Outcome;
use axiom_model::{At, Book, Budget, Class, Gain, Known, MARKET, OPENING, PurposeInfo, State, Taking, UNKNOWN, Valued};

/// Columns of text, the amounts right-aligned; a row of one cell is a heading across the table.
pub(crate) struct Table {
    rows: Vec<Vec<String>>,
    right: Vec<bool>,
    rules: Vec<usize>,
}

impl Table {
    pub(crate) fn new(header: &[&str], right: &[bool]) -> Table {
        Table { rows: vec![header.iter().map(|s| s.to_string()).collect()], right: right.to_vec(), rules: vec![1] }
    }
    pub(crate) fn row(&mut self, cells: Vec<String>) {
        self.rows.push(cells);
    }
    /// A rule above the next row.
    pub(crate) fn rule(&mut self) {
        self.rules.push(self.rows.len());
    }
    /// Whether nothing but the header is in it.
    pub(crate) fn is_empty(&self) -> bool {
        self.rows.len() == 1
    }
    pub(crate) fn show(&self) -> String {
        let columns = self.rows.iter().map(Vec::len).max().unwrap_or(0);
        let width: Vec<usize> = (0..columns).map(|c| self.rows.iter().filter(|r| r.len() > 1 || c > 0).filter_map(|r| r.get(c)).map(|s| s.chars().count()).max().unwrap_or(0)).collect();
        let total = width.iter().sum::<usize>() + 2 * columns.saturating_sub(1);
        let mut out = String::new();
        for (i, row) in self.rows.iter().enumerate() {
            if self.rules.contains(&i) {
                out.push_str(&"─".repeat(total));
                out.push('\n');
            }
            let mut line = String::new();
            for (c, cell) in row.iter().enumerate() {
                let w = width[c];
                if row.len() == 1 {
                    line.push_str(cell);
                } else if self.right.get(c).copied().unwrap_or(false) {
                    write!(line, "{cell:>w$}  ").expect("a String takes every write");
                } else {
                    write!(line, "{cell:<w$}  ").expect("a String takes every write");
                }
            }
            out.push_str(line.trim_end());
            out.push('\n');
        }
        out
    }
}

pub fn summary(book: &Book, errors: usize, warnings: usize) -> String {
    let flows = (0..book.flows.len()).filter(|&i| book.flows.modality[i] != Modality::Planned).count();
    let planned = book.flows.len() - flows;
    let ahead = if planned > 0 { format!(", {planned} planned after") } else { String::new() };
    let plural = |n: usize, word: &str| format!("{n} {word}{}", if n == 1 { "" } else { "s" });
    match (errors, warnings) {
        (0, 0) => format!("{flows} flows through {} read cleanly{ahead}.", book.frontier),
        _ => format!("{}, {} in {flows} flows through {}{ahead}.", plural(errors, "error"), plural(warnings, "warning"), book.frontier),
    }
}

/// An amount with its sign as people read it, and no `-0`.
pub(crate) fn shown(book: &Book, amount: Qty, unit: Unit) -> String {
    if amount.is_zero() { String::new() } else { book.show(amount, unit) }
}

/// Every owned place's holdings on a day, grouped by where they are held, each with its worth, and the net worth.
pub fn balance(book: &Book, on: Day) -> String {
    let p = Positions::new(&book.flows, Admit::ACTUAL);
    let mut t = Table::new(&["place", "balance", "worth"], &[false, true, true]);
    let mut keys: Vec<_> = p.keys().iter().filter(|k| book.places[k.place.0 as usize].class != Class::Outside).copied().collect();
    let holder = |place: Place| book.places[place.0 as usize].at.map(|a| book.place_name(a).to_owned()).unwrap_or_else(|| book.place_name(place).to_owned());
    keys.sort_by_key(|k| (holder(k.place), k.place, k.unit));
    let mut group = String::new();
    for key in keys {
        let info = &book.places[key.place.0 as usize];
        let held = p.balance(key.place, key.unit, on);
        if held.is_zero() {
            continue;
        }
        let at = holder(key.place);
        if at != group {
            t.row(vec![at.clone()]);
            group = at;
        }
        let read = Qty(held.0 * info.class.sign());
        let label = if info.class == Class::Debt { format!("{} owed", book.show(read, key.unit)) } else { book.show(read, key.unit) };
        let value_cell = match book.value(held, key.unit, on) {
            Some(v) if key.unit != book.base => book.show(v, book.base),
            Some(_) => String::new(),
            None => "no price".into(),
        };
        t.row(vec![format!("  {}", info.name), label, value_cell]);
    }
    // Each commodity is valued once, all places together: the worths above are each rounded, and may not add to it.
    let worth = book.net_worth(&p, on);
    t.rule();
    if !worth.claims.is_zero() || !worth.things.is_empty() {
        t.row(vec!["held in places".into(), String::new(), book.show(worth.held, book.base)]);
    }
    if !worth.claims.is_zero() {
        t.row(vec!["claims, net".into(), String::new(), book.show(worth.claims, book.base)]);
    }
    if !worth.things.is_empty() {
        t.row(vec!["things".into()]);
        for thing in &worth.things {
            let by = match thing.by {
                Valued::Price => "at its price",
                Valued::Cost => "at cost",
            };
            t.row(vec![format!("  {}", book.place_name(thing.place)), by.into(), book.show(thing.value, book.base)]);
        }
        t.rule();
    }
    t.row(vec!["net worth".into(), String::new(), book.show(worth.total(), book.base)]);
    let mut out = format!("Balances at the end of {on}\n\n{}", t.show());
    let held: Vec<Unit> = (0..book.units.len() as u16).map(Unit).filter(|&u| u != book.base && p.keys().iter().any(|k| k.unit == u)).collect();
    for unit in held {
        // A unit's price, rounded to the base currency's quantum.
        if let Some(per) = book.value(Qty(10i64.pow(u32::from(book.scale(unit)))), unit, on) {
            out.push_str(&format!("  {} at {}\n", book.unit_name(unit), book.show(per, book.base)));
        }
    }
    if worth.things.iter().any(|thing| thing.by == Valued::Cost) {
        out.push_str("  a thing at cost is counted at what was paid for it, before depreciation: that is no market value\n");
    }
    if !worth.unpriced.is_empty() {
        let names: Vec<&str> = worth.unpriced.iter().map(|&u| book.unit_name(u)).collect();
        out.push_str(&format!("  no price for {}: left out of net worth\n", names.join(", ")));
    }
    out
}

/// A place's flows from `from` (its first, if none) through `on`, each with the balance after it, which counts the flows
/// before `from` too, and the sales tax the price of one includes.
pub fn register(book: &Book, place: Place, from: Option<Day>, on: Day) -> String {
    let sign = book.places[place.0 as usize].class.sign();
    let mut t = Table::new(&["day", "other end", "for", "amount", "balance"], &[false, false, false, true, true]);
    let mut running: Vec<(Unit, i64)> = Vec::new();
    let flows = &book.flows;
    let start = from.unwrap_or(Day::MIN);
    for i in flows.window(Day::MIN, on) {
        if flows.modality[i] == Modality::Planned || (flows.from[i] != place && flows.to[i] != place) {
            continue;
        }
        let maybe = flows.modality[i] == Modality::Maybe;
        let unit = flows.unit[i];
        let arriving = flows.to[i] == place;
        let delta = if arriving { flows.amount[i].0 } else { -flows.amount[i].0 } * sign;
        let other = if arriving { flows.from[i] } else { flows.to[i] };
        let slot = match running.iter().position(|(u, _)| *u == unit) {
            Some(s) => s,
            None => {
                running.push((unit, 0));
                running.len() - 1
            }
        };
        let purpose = if flows.purpose[i].0 == 0 { String::new() } else { format!("#{}", book.purpose_name(flows.purpose[i])) };
        let tax = book.sales_tax(i).map_or_else(String::new, |tax| format!(" ({} sales tax)", axiom_model::group(&tax.display(book.scale(unit)).to_string())));
        // Before `from` a flow only moves the balance; pending ones are shown where they were written, in parentheses,
        // and are not in the balance until they clear.
        let listed = flows.day[i] >= start;
        if maybe {
            if listed && flows.amount[i].0 > 0 {
                t.row(vec![flows.day[i].to_string(), book.place_name(other).to_owned(), purpose, format!("({}{tax})", book.show(Qty(delta), unit)), String::new()]);
            }
            continue;
        }
        running[slot].1 += delta;
        if listed {
            t.row(vec![flows.day[i].to_string(), book.place_name(other).to_owned(), purpose, format!("{}{tax}", book.show(Qty(delta), unit)), book.show(Qty(running[slot].1), unit)]);
        }
    }
    let since = from.map_or_else(String::new, |from| format!(" from {from}"));
    format!("{}{since} through {on}\n\n{}", book.place_name(place), t.show())
}

/// Which side of the owner a flow crosses: in (income), out (spending), or neither (a move between the owner's own
/// places, a trade through the market, an opening).
pub(crate) fn crossing(book: &Book, i: usize) -> Option<bool> {
    let f = &book.flows;
    let (from, to) = (f.from[i], f.to[i]);
    let skip = |p: Place| p == MARKET || p == OPENING;
    if skip(from) || skip(to) {
        return None;
    }
    match (book.owned(from), book.owned(to)) {
        (false, true) => Some(true),
        (true, false) => Some(false),
        _ => None,
    }
}

/// The part of flow `i` that falls in `from ..= until`: all of it on its day, or, for a flow that `covers` days, its
/// share of the days covered, on the cumulative curve so the parts add up to it exactly.
fn recognized(book: &Book, i: usize, from: Day, until: Day) -> Qty {
    let f = &book.flows;
    let amount = f.amount[i];
    match book.line(i).covers {
        Some((a, b)) => {
            let whole = b.days_since(a) as i64 + 1;
            let lo = (from.max(a).days_since(a) as i64).clamp(0, whole);
            let hi = (until.min(b).days_since(a) as i64 + 1).clamp(0, whole);
            if hi <= lo { Qty::ZERO } else { axiom_core::spread::between(amount, lo, hi, whole) }
        }
        None if f.day[i] >= from && f.day[i] <= until => amount,
        None => Qty::ZERO,
    }
}

/// The purpose directly under the root that `purpose` is or lies beneath: its category, or 0 for no purpose.
fn category(book: &Book, purpose: Id<PurposeInfo>) -> u32 {
    book.purposes.ancestry(purpose).filter(|q| q.raw() != 0).last().map_or(0, |q| q.raw())
}

/// Income and spending by purpose, over one window or month by month, each purpose with the total of its subtree.
pub fn flow(book: &Book, from: Day, until: Day, by_month: bool) -> String {
    let base = book.base;
    let mut periods: Vec<(Day, Day)> = Vec::new();
    if by_month {
        let mut start = from.month_start();
        while start <= until {
            periods.push((start.max(from), start.month_end().min(until)));
            start = start.month_end().add_days(1);
        }
    } else {
        periods.push((from, until));
    }
    let labels: Vec<String> = periods.iter().map(|(a, _)| if by_month { format!("{}-{:02}", a.year(), a.ymd().1) } else { "amount".into() }).collect();
    // Per purpose and period, what came in and what went out; a flow covering days counts where they fall.
    let count = book.purposes.len();
    let mut totals = vec![[vec![Qty::ZERO; periods.len()], vec![Qty::ZERO; periods.len()]]; count];
    let mut unknown = [vec![Qty::ZERO; periods.len()], vec![Qty::ZERO; periods.len()]];
    let f = &book.flows;
    let reach = |i: usize| book.line(i).covers.unwrap_or((f.day[i], f.day[i]));
    for i in 0..f.len() {
        if f.modality[i] != Modality::Actual || f.unit[i] != base {
            continue;
        }
        let Some(arriving) = crossing(book, i) else { continue };
        let (a, b) = reach(i);
        if b < from || a > until {
            continue;
        }
        let side = if arriving { 0 } else { 1 };
        let party_unknown = (if arriving { f.from[i] } else { f.to[i] }) == UNKNOWN && f.purpose[i].0 == 0;
        for (k, (lo, hi)) in periods.iter().enumerate() {
            let part = recognized(book, i, *lo, *hi);
            if party_unknown {
                unknown[side][k] += part;
            } else {
                totals[f.purpose[i].0 as usize][side][k] += part;
            }
        }
    }
    let mut out = format!("Income and spending, {from} to {until}\n\n");
    let mut net = vec![Qty::ZERO; periods.len()];
    let mut header: Vec<&str> = vec![""];
    header.extend(labels.iter().map(String::as_str));
    if by_month {
        header.push("total");
    }
    let right: Vec<bool> = std::iter::once(false).chain(std::iter::repeat(true)).take(header.len()).collect();
    let mut t = Table::new(&header, &right);
    let row = |t: &mut Table, name: String, values: &[Qty], blank_zero: bool| {
        let mut cells = vec![name];
        cells.extend(values.iter().map(|q| if blank_zero { shown(book, *q, base) } else { book.show(*q, base) }));
        if by_month {
            cells.push(book.show(values.iter().copied().sum(), base));
        }
        t.row(cells);
    };
    // A purpose is income or spending by what its whole tree did over the window, and each shows what it netted: a
    // roommate's share of the rent arriving `#rent` takes it off the rent, and a refund off what it refunds.
    let top = |id| category(book, id);
    let mut income = vec![false; count];
    for (id, _) in book.purposes.iter() {
        if id.raw() != 0 && top(id) != id.raw() {
            continue;
        }
        let span = if id.raw() == 0 { 0..1 } else { let s = book.purposes.span(id); s.at..s.end };
        let net: i64 = span.map(|p| (0..periods.len()).map(|k| totals[p as usize][0][k].0 - totals[p as usize][1][k].0).sum::<i64>()).sum();
        income[id.raw() as usize] = net > 0;
    }
    let netted = |p: u32, k: usize, side: usize| -> Qty {
        let (inn, out) = (totals[p as usize][0][k], totals[p as usize][1][k]);
        if side == 0 { inn - out } else { out - inn }
    };
    for (title, side) in [("income", 0usize), ("spending", 1)] {
        t.row(vec![title.to_owned()]);
        let mut sum = vec![Qty::ZERO; periods.len()];
        for (id, info) in book.purposes.iter() {
            let root = if id.raw() == 0 { 0 } else { top(id) };
            if income[root as usize] != (side == 0) {
                continue;
            }
            let span = book.purposes.span(id);
            let range = if id.raw() == 0 { 0..1 } else { span.at..span.end };
            let subtree: Vec<Qty> = (0..periods.len()).map(|k| range.clone().map(|p| netted(p, k, side)).sum()).collect();
            if subtree.iter().all(|q| q.is_zero()) {
                continue;
            }
            let depth = book.purposes.ancestry(id).filter(|q| q.raw() != 0).count();
            let name = if id.raw() == 0 { "  (no purpose said)".to_owned() } else { format!("{}#{}", "  ".repeat(depth), info.name) };
            row(&mut t, name, &subtree, true);
            // A purpose with flows of its own and under it: what is its own, so the parts add up on the page.
            let own: Vec<Qty> = (0..periods.len()).map(|k| netted(id.raw(), k, side)).collect();
            if id.raw() != 0 && span.end - span.at > 1 && own.iter().any(|q| !q.is_zero()) && own != subtree {
                row(&mut t, format!("{}  #{} itself", "  ".repeat(depth), info.name), &own, true);
            }
            let top = id.raw() == 0 || book.purposes.parent(id).is_none_or(|p| p.raw() == 0);
            if top {
                for (s, q) in sum.iter_mut().zip(&subtree) {
                    *s += *q;
                }
            }
        }
        if unknown[side].iter().any(|q| !q.is_zero()) {
            row(&mut t, if side == 0 { "  from `?`".to_owned() } else { "  to `?`".to_owned() }, &unknown[side], true);
            for (s, q) in sum.iter_mut().zip(&unknown[side]) {
                *s += *q;
            }
        }
        row(&mut t, format!("total {title}"), &sum, false);
        for (n, q) in net.iter_mut().zip(&sum) {
            *n = if side == 0 { *n + *q } else { *n - *q };
        }
    }
    t.rule();
    row(&mut t, "net".into(), &net, false);
    out.push_str(&t.show());
    if (0..f.len()).any(|i| book.line(i).covers.is_some() && f.modality[i] == Modality::Actual) {
        out.push_str("flows that cover days (`covers the year`) count a little on each day they cover\n");
    }
    out
}

/// Every budget in the period containing `day`: what it allows, what it took, and what is left.
pub fn budget(book: &Book, day: Day) -> String {
    format!("Budgets on {day}\n\n{}", budgets(book, day, |_| true).show())
}

/// The table of the budgets `wanted` says, in the period containing `day`, each counting what flowed for its purpose in any
/// commodity, valued in its own. A flow with no price in it by its day is counted as nothing, and named beneath.
pub(crate) fn budgets(book: &Book, day: Day, wanted: impl Fn(&Budget) -> bool) -> Table {
    let mut t = Table::new(&["budget", "period", "allows", "took", "left", "used"], &[false, false, true, true, true, true]);
    let mut unvalued = BTreeSet::new();
    for b in book.budgets.iter().filter(|b| wanted(b)) {
        let (from, until) = b.period.window(day);
        let taken = book.taken(b, &book.counted(b), from, until);
        unvalued.extend(taken.unvalued.iter().map(|&row| (row, b.unit)));
        let took = taken.total();
        let left = b.limit - took;
        let used = if b.limit.0 > 0 { took.0 * 100 / b.limit.0 } else { 0 };
        let period = match b.period {
            axiom_model::Period::Month => format!("{}-{:02}", from.year(), from.ymd().1),
            axiom_model::Period::Year => from.year().to_string(),
        };
        let bar = "█".repeat((used.clamp(0, 100) / 10) as usize) + &"░".repeat(10 - (used.clamp(0, 100) / 10) as usize);
        let used = if used > 100 { format!("{bar} {used}% over") } else { format!("{bar} {used}%") };
        t.row(vec![format!("#{}", book.purpose_name(b.purpose)), period, book.show(b.limit, b.unit), book.show(took, b.unit), book.show(left, b.unit), used]);
    }
    if !unvalued.is_empty() {
        t.rule();
    }
    for (row, quote) in unvalued {
        let (amount, unit, day) = (book.flows.amount[row], book.flows.unit[row], book.flows.day[row]);
        t.row(vec![format!("not counted: {} on {day} has no price in {} by then", book.show(amount, unit), book.unit_name(quote))]);
    }
    t
}

/// What can actually be spent on a day: money in deposit accounts and cash, less what is held for envelopes and
/// grants, written and not yet cashed, owed on cards, and due in the next thirty days. Then the rest of what the
/// owner holds, and how long each holding takes to reach. Money in any currency is in hand, valued in the base currency
/// at the day's price, each currency once; a currency with no price by the day is said, and left out.
pub fn available(book: &Book, on: Day) -> String {
    let base = book.base;
    let actual = Positions::new(&book.flows, Admit::ACTUAL);
    let mut t = Table::new(&["", "amount"], &[false, true]);
    let mut in_hand = Vec::new();
    let mut cards = Vec::new();
    for key in actual.keys() {
        let held = actual.balance(key.place, key.unit, on);
        if held.is_zero() {
            continue;
        }
        if is_card(book, key.place) {
            cards.push((key.place, key.unit, held));
        } else if hand(book, key.place) {
            in_hand.push((key.place, key.unit, held));
        }
    }
    let mut unpriced: BTreeSet<Unit> = BTreeSet::new();
    let mut valued = |holdings: Vec<(Unit, Qty)>| {
        let (worth, missing) = book.valued(holdings, on);
        unpriced.extend(missing);
        worth
    };
    // The rows are each valued and rounded, and may not add to the total, which values a currency once.
    let total = valued(in_hand.iter().map(|&(_, unit, q)| (unit, q)).collect());
    t.row(vec!["money in hand".into(), book.show(total, base)]);
    for &(place, unit, q) in &in_hand {
        t.row(vec![format!("  {}", holding(book, place, unit, q)), in_base(book, q, unit, on)]);
    }
    let mut left = total;
    let held: Vec<(Place, Qty)> = book.held(on).into_iter().filter(|(_, q)| q.0 > 0).collect();
    if !held.is_empty() {
        let sum: Qty = held.iter().map(|(_, q)| *q).sum();
        t.row(vec!["held back".into(), book.show(-sum, base)]);
        for (tie, q) in &held {
            t.row(vec![format!("  for {}", book.place_name(*tie)), book.show(-*q, base)]);
        }
        left -= sum;
    }
    // Written and not yet cashed: maybe-flows out, less what has settled or been voided.
    let f = &book.flows;
    let mut pending: Vec<(Day, Place, Unit, Qty)> = Vec::new();
    for i in f.window(Day::MIN, on) {
        if f.modality[i] != Modality::Maybe || !book.owned(f.from[i]) || book.owned(f.to[i]) {
            continue;
        }
        match pending.iter_mut().find(|(_, to, unit, _)| (*to, *unit) == (f.to[i], f.unit[i])) {
            Some((_, _, _, q)) => *q += f.amount[i],
            None => pending.push((f.day[i], f.to[i], f.unit[i], f.amount[i])),
        }
    }
    pending.retain(|(_, _, _, q)| q.0 > 0);
    if !pending.is_empty() {
        let sum = valued(pending.iter().map(|&(_, _, unit, q)| (unit, q)).collect());
        t.row(vec!["written, not yet cashed".into(), book.show(-sum, base)]);
        for &(day, to, unit, q) in &pending {
            t.row(vec![format!("  {day} to {}", holding(book, to, unit, q)), in_base(book, -q, unit, on)]);
        }
        left -= sum;
    }
    if !cards.is_empty() {
        let sum = valued(cards.iter().map(|&(_, unit, q)| (unit, -q)).collect());
        t.row(vec!["owed on cards".into(), book.show(-sum, base)]);
        for &(place, unit, q) in &cards {
            t.row(vec![format!("  {}", holding(book, place, unit, q)), in_base(book, q, unit, on)]);
        }
        left -= sum;
    }
    // Due in the next thirty days (and anything due already and not kept), paid from money in hand.
    let soon = on.add_days(30);
    let mut due: Vec<(Day, String, Unit, Qty)> = Vec::new();
    for i in 0..f.len() {
        if f.modality[i] != Modality::Planned || f.day[i] > soon || f.day[i] <= on.min(book.frontier) && on > book.frontier {
            continue;
        }
        // Paid from money in hand; what an envelope pays is already held back above.
        if !book.is(f.from[i], Known::Deposit) || f.tie[i] != Place::NONE || book.owned(f.to[i]) && !book.is(f.to[i], Known::Card) {
            continue;
        }
        let what = book.occurrence_name(i).unwrap_or_else(|| book.place_name(f.to[i])).to_owned();
        due.push((f.day[i], what, f.unit[i], f.amount[i]));
    }
    if !due.is_empty() {
        let sum = valued(due.iter().map(|&(_, _, unit, q)| (unit, q)).collect());
        t.row(vec![format!("due by {soon}"), book.show(-sum, base)]);
        for (day, what, unit, q) in &due {
            t.row(vec![format!("  {day} {what}"), in_base(book, -*q, *unit, on)]);
        }
        left -= sum;
    }
    t.rule();
    t.row(vec!["available to spend".into(), book.show(left, base)]);
    let missing = if unpriced.is_empty() { String::new() } else { format!("  no price for {}: left out of what is available\n", unpriced.iter().map(|&u| book.unit_name(u)).collect::<Vec<_>>().join(", ")) };
    format!("Available on {on}\n\n{}{missing}{}", t.show(), reach(book, &actual, on))
}

/// A holding's name as a row says it: the place, and, in another currency than the base, what it holds.
fn holding(book: &Book, place: Place, unit: Unit, held: Qty) -> String {
    if unit == book.base { book.place_name(place).to_owned() } else { format!("{} ({})", book.place_name(place), book.show(held, unit)) }
}

/// What `held` of `unit` is worth in the base currency on a day, as a row says it: `no price` if it has none.
fn in_base(book: &Book, held: Qty, unit: Unit, on: Day) -> String {
    book.value(held, unit, on).map_or("no price".to_owned(), |q| book.show(q, book.base))
}

/// The holdings that are not in hand and say how long they take to turn into money, at their value on the day: the
/// slower of what their place and their commodity says. A holding that says nothing is not listed, for nothing says
/// it is out of reach.
fn reach(book: &Book, positions: &Positions<Qty>, on: Day) -> String {
    let slower = |a: Length, b: Length| if on.checked_add(a) >= on.checked_add(b) { a } else { b };
    let mut t = Table::new(&["holding", "value", "takes"], &[false, true, false]);
    for key in positions.keys().iter().filter(|k| book.places[k.place.0 as usize].class == Class::Asset) {
        let held = positions.balance(key.place, key.unit, on);
        let takes = match (book.liquidity(key.place), book.unit_liquidity(key.unit)) {
            (Some(place), Some(unit)) => Some(slower(place, unit)),
            (place, unit) => place.or(unit),
        };
        let Some(takes) = takes.filter(|_| !held.is_zero()) else { continue };
        t.row(vec![holding(book, key.place, key.unit, held), in_base(book, held, key.unit, on), takes.to_string()]);
    }
    if t.is_empty() { String::new() } else { format!("\nReach the rest\n\n{}", t.show()) }
}

/// Whether a place is a card: a debt that is paid off from money in hand.
fn is_card(book: &Book, place: Place) -> bool {
    book.places[place.0 as usize].class == Class::Debt && book.is(place, Known::Card)
}

/// Whether a place's money is in hand: a card, or a deposit that does not take time to turn into money (one that says
/// how long it takes, a blocked deposit, is reached instead).
fn hand(book: &Book, place: Place) -> bool {
    is_card(book, place) || book.is(place, Known::Deposit) && book.liquidity(place).is_none()
}

/// The actual flows nobody planned, by row, with their category: what came in or went out of the owner's books, other
/// than as a transfer or a capital outlay, and no contract has kept. A contract's next occurrence is planned, so
/// counting its last one as unplanned would count it twice.
fn unplanned(book: &Book) -> impl Fn(usize) -> Option<Purpose> + '_ {
    let kept: HashSet<At> = book.occurrences.iter().filter_map(|o| o.state.keeper().map(|(_, line)| book.lines[line].at)).collect();
    let set_aside = [book.purpose("capital"), book.purpose("transfer")];
    move |i| {
        if crossing(book, i).is_none() || kept.contains(&book.line(i).at) {
            return None;
        }
        let category = Purpose(category(book, Id::new(book.flows.purpose[i].0)));
        (!set_aside.contains(&Some(category))).then_some(category)
    }
}

/// The forecast of money in hand from where the books end to `until`.
fn outlook(book: &Book, until: Day) -> Outlook {
    let (places, units) = book.name_words();
    let spec = Spec { frontier: book.frontier, horizon: until, unit: book.base, names: Names { places: &places, units: &units } };
    let sits = |tie: Place| book.places[tie.0 as usize].via;
    axiom_engine::forecast::forecast(&book.flows, spec, |place| hand(book, place), unplanned(book), sits)
}

/// A number of paths as the share of all of them, to the nearest percent.
fn percent(paths: u32) -> String {
    format!("{}%", (paths as usize * 100 + PATHS / 2) / PATHS)
}

/// Where money in hand is heading, month by month, on the middle and the low and high ends of the paths; what can be
/// spent today without it going short; and whether any path overdraws.
pub fn forecast(book: &Book, until: Day) -> String {
    let outlook = outlook(book, until);
    let base = book.base;
    let mut t = Table::new(&["month end", "p10", "p50", "p90", "below zero"], &[false, true, true, true, true]);
    for month in outlook.months() {
        let [p10, p50, p90] = [month.p10, month.p50, month.p90].map(|q| book.show(q, base));
        t.row(vec![month.end.to_string(), p10, p50, p90, percent(month.overdrawn)]);
    }
    let mut out = format!("Money in hand, {} to {until}\n\n{}\n", book.frontier, t.show());
    if let Some(safe) = outlook.safe_to_spend() {
        let amount = book.show(safe.amount, base);
        out.push_str(&format!("safe to spend {amount}: spent today, nine paths in ten stay at or above zero every day (tightest on {})\n", safe.lowest));
    }
    out.push_str(&match outlook.overdraft() {
        Some(overdraft) => format!("{} of paths go below zero, the first on {}\n", percent(overdraft.paths), overdraft.first),
        None => "no path goes below zero\n".to_owned(),
    });
    out.push_str(&match outlook.history_months() {
        0 => format!("planned flows only: fewer than {MIN_HISTORY_MONTHS} months of history to resample\n"),
        months => format!("{PATHS} paths; what no contract plans, income and spending, resampled from {months} months of history\n"),
    });
    out
}

/// What every sale realized, lot by lot, and the totals by holding period; and apart, what withdrawals from
/// accounts that keep their basis took beyond it, and what they paid for what they pay (a 529's tuition, an HSA's
/// medical bills), which takes nothing out. A loss carried into other lots (`W`: a wash sale) is shown beside
/// the gain it left as it was, and the totals are of what is taxed.
pub fn gains(book: &Book, gains: &[Gain], from: Day, until: Day) -> String {
    let base = book.base;
    let mut out = format!("Gains realized, {from} to {until}\n\n");
    let within = |g: &&Gain| g.sold >= from && g.sold <= until;
    let adjusted = gains.iter().filter(within).any(|g| !g.adjustment.is_zero());
    let mut header = vec!["sold", "units", "from", "bought", "proceeds", "basis", "gain"];
    let mut right = vec![false, true, false, false, true, true, true];
    if adjusted {
        header.extend(["adjustment", "taxable"]);
        right.extend([true, true]);
    }
    header.push("held");
    right.push(false);
    let mut t = Table::new(&header, &right);
    let (mut short, mut long) = (Qty::ZERO, Qty::ZERO);
    for g in gains.iter().filter(within).filter(|g| g.taking == Taking::Sale) {
        let mut row = vec![g.sold.to_string(), book.show(g.units, g.unit), book.place_name(g.place).to_owned(), g.acquired.to_string(), book.show(g.proceeds, base), book.show(g.basis, base), book.show(g.gain(), base)];
        if adjusted {
            row.push(if g.adjustment.is_zero() { String::new() } else { format!("W {}", book.show(g.adjustment, base)) });
            row.push(book.show(g.taxable(), base));
        }
        row.push(if g.long { "long" } else { "short" }.into());
        t.row(row);
        if g.long { long += g.taxable() } else { short += g.taxable() }
    }
    t.rule();
    // The figure is in the column before `held`: the gain, or the taxable gain beside an adjustment.
    let total = |label: &str, taxed: Qty| {
        let mut row = vec![String::new(); header.len()];
        (row[0], row[header.len() - 2]) = (label.to_owned(), book.show(taxed, base));
        row
    };
    t.row(total("short-term", short));
    t.row(total("long-term", long));
    out.push_str(&t.show());
    let taken = |taking: Taking| -> Vec<&Gain> { gains.iter().filter(within).filter(|g| g.taking == taking).collect() };
    out.push_str(&takings(book, &taken(Taking::Withdrawn), ("Withdrawals from accounts that keep their basis", "taken out", "earnings taken out")));
    out.push_str(&takings(book, &taken(Taking::Paid), ("Paid for what the account pays", "paid", "earnings paid out")));
    out
}

/// What accounts that keep their basis gave up beyond it, row by row, under a heading, a first column and a total's
/// label; nothing if there is none.
fn takings(book: &Book, rows: &[&Gain], (heading, first, total): (&str, &str, &str)) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut t = Table::new(&[first, "of", "amount", "basis", "earnings"], &[false, false, true, true, true]);
    let mut earnings = Qty::ZERO;
    for g in rows {
        t.row(vec![g.sold.to_string(), book.place_name(g.place).to_owned(), book.show(g.proceeds, book.base), book.show(g.basis, book.base), book.show(g.gain(), book.base)]);
        earnings += g.gain();
    }
    t.rule();
    t.row(vec![total.into(), String::new(), String::new(), String::new(), book.show(earnings, book.base)]);
    format!("\n{heading}\n\n{}", t.show())
}

/// A place's open lots at the end of `on`, commodity by commodity: the units a lot has left, the day it was bought, since
/// when it is held if that is another day (a replacement for a loss is held as long as what it replaced was), its basis
/// and what a unit cost, and, where the commodity has a price, what it is worth and the gain not yet realized. The lots
/// are those the laws' walk left where a law carries a loss into them, and the book's own walk's elsewhere.
pub fn lots(book: &Book, outcome: &Outcome, place: Place, on: Day) -> String {
    let base = book.base;
    let others: Vec<Unit> = (0..book.units.len() as u16).map(Unit).filter(|&u| book.holds_lots(u) && !outcome.carried.contains(&u)).collect();
    let mut open = book.walk(on, &others, None).unsold;
    open.extend(&outcome.unsold);
    open.retain(|lot| lot.place == place);
    open.sort_by_key(|lot| (book.unit_name(lot.unit), lot.acquired, lot.held_since));
    let name = book.place_name(place);
    if open.is_empty() {
        return format!("{name} holds no lots at the end of {on}\n");
    }
    let tacked = open.iter().any(|lot| lot.held_since != lot.acquired);
    let mut header = vec!["bought", "units"];
    let mut right = vec![false, true];
    if tacked {
        header.push("held since");
        right.push(false);
    }
    header.extend(["basis", "per unit", "value", "unrealized"]);
    right.extend([true; 4]);
    let mut t = Table::new(&header, &right);
    // A row's figures: the units, their basis and what a unit cost, and, with a price, what they are worth and the gain.
    let figures = |units: Qty, basis: Qty, unit: Unit| -> [String; 5] {
        let per = Ratio::new(10i64.pow(u32::from(book.scale(unit))), units.0).and_then(|per| basis.times(per));
        let (value, unrealized) = match book.value(units, unit, on) {
            Some(worth) => (book.show(worth, base), book.show(worth - basis, base)),
            None => ("no price".into(), String::new()),
        };
        [book.show(units, unit), book.show(basis, base), per.map_or_else(String::new, |per| book.show(per, base)), value, unrealized]
    };
    let row = |label: String, since: String, [units, basis, per, value, unrealized]: [String; 5]| {
        let mut cells = vec![label, units];
        if tacked {
            cells.push(since);
        }
        cells.extend([basis, per, value, unrealized]);
        cells
    };
    let (mut cost, mut worth, mut cost_priced) = (Qty::ZERO, Qty::ZERO, Qty::ZERO);
    let mut unpriced: Vec<&str> = Vec::new();
    let commodities = open.chunk_by(|a, b| a.unit == b.unit).count();
    for lots in open.chunk_by(|a, b| a.unit == b.unit) {
        let unit = lots[0].unit;
        t.row(vec![book.unit_name(unit).to_owned()]);
        for lot in lots {
            let since = if lot.held_since == lot.acquired { String::new() } else { lot.held_since.to_string() };
            t.row(row(format!("  {}", lot.acquired), since, figures(lot.units, lot.basis, unit)));
        }
        let (units, basis) = (lots.iter().map(|lot| lot.units).sum(), lots.iter().map(|lot| lot.basis).sum());
        if lots.len() > 1 {
            t.row(row("  total".into(), String::new(), figures(units, basis, unit)));
        }
        cost += basis;
        match book.value(units, unit, on) {
            Some(value) => (worth, cost_priced) = (worth + value, cost_priced + basis),
            None => unpriced.push(book.unit_name(unit)),
        }
    }
    if commodities > 1 {
        t.rule();
        t.row(row("all".into(), String::new(), [String::new(), book.show(cost, base), String::new(), book.show(worth, base), book.show(worth - cost_priced, base)]));
    }
    let mut out = format!("Lots of {name} at the end of {on}\n\n{}", t.show());
    if !unpriced.is_empty() {
        out.push_str(&format!("  no price for {}: left out of the value\n", unpriced.join(", ")));
    }
    out
}

/// What is owed between the owner and each party on a day: both directions, each claim with its age and due day.
pub fn claims(book: &Book, on: Day) -> String {
    let mut t = Table::new(&["claim", "owes", "to", "open", "of", "since", "due"], &[false, false, false, true, true, false, false]);
    let (mut owed, mut owing) = (Qty::ZERO, Qty::ZERO);
    let mut any = false;
    for c in book.claims.iter().filter(|c| c.day <= on) {
        let open = c.open(on);
        if open.0 <= 0 {
            continue;
        }
        any = true;
        let code = c.code.map(|i| format!("^{}", book.codes[i as usize])).unwrap_or_default();
        let due = match c.due {
            Some(d) if d < on => format!("{d}, {} days late", on.days_since(d)),
            Some(d) => d.to_string(),
            None => "—".into(),
        };
        t.row(vec![code, book.place_name(c.debtor).to_owned(), book.place_name(c.creditor).to_owned(), book.show(open, c.unit), book.show(c.amount, c.unit), c.day.to_string(), due]);
        if c.owed_to_owner(book) { owed += open } else { owing += open }
    }
    if !any {
        return format!("Nothing is owed either way at the end of {on}\n");
    }
    t.rule();
    t.row(vec!["owed to you".into(), String::new(), String::new(), book.show(owed, book.base), String::new(), String::new(), String::new()]);
    t.row(vec!["you owe".into(), String::new(), String::new(), book.show(owing, book.base), String::new(), String::new(), String::new()]);
    format!("Claims open at the end of {on}\n\n{}", t.show())
}

/// Every contract as it stood at the end of `on`: what it promises, what was kept, what is owed, and what is due next.
pub fn contracts(book: &Book, on: Day) -> String {
    let mut t = Table::new(&["contract", "with", "amount", "kept", "owed", "next due"], &[false, false, true, true, true, false]);
    for (ci, c) in book.contracts.iter() {
        for (ti, term) in c.terms.iter().enumerate() {
            let mine = || book.occurrences.iter().filter(|o| o.contract == ci && o.term == ti as u32).map(|o| (o.as_of(on, book.frontier), o.due));
            let kept = mine().filter(|(state, _)| state.keeper().is_some()).count();
            let owed = mine().filter(|(state, _)| *state == State::Owed).count();
            let next = mine().find(|(state, _)| *state == State::Planned).map_or_else(|| "—".into(), |(_, due)| due.to_string());
            let amount = format!("{}{}", if term.about { "about " } else { "" }, book.show(term.amount, term.unit));
            let owed = if owed > 0 { format!("{owed}") } else { String::new() };
            t.row(vec![c.name.clone(), book.place_name(c.party).to_owned(), amount, kept.to_string(), owed, next]);
        }
    }
    format!("Contracts on {on}\n\n{}", t.show())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axiom_model::Source;

    use super::*;
    use crate::error::Error;

    /// The budgeter, with or without the plans that write its June trip.
    fn budgeter(with_trip: bool) -> Book {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/10-budgeter");
        let files = crate::sources(&dir, None).unwrap();
        let list: Vec<Source<'_>> = files.iter().filter(|(path, _)| with_trip || path != "plans.ax").map(|(path, text)| Source { path, text }).collect();
        Book::read(&list)
    }

    /// An example's books.
    fn example(dir: &str) -> Book {
        let files = crate::sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(dir), None).unwrap();
        let list: Vec<Source<'_>> = files.iter().map(|(path, text)| Source { path, text }).collect();
        Book::read(&list)
    }

    #[test]
    fn money_in_hand_is_every_deposit_in_every_currency_valued_once_and_a_blocked_deposit_is_reached_instead() {
        let book = example("08-expat");
        let shown = available(&book, book.frontier);
        let line = |text: &str| shown.lines().find(|l| l.contains(text)).unwrap_or_else(|| panic!("no line with {text}: {shown}"));
        assert!(line("girokonto").contains("(7_481.00 EUR)") && line("girokonto").ends_with("8_799.90 USD"), "{shown}");
        assert!(line("money in hand").ends_with("70_259.47 USD"), "the dollars and the euros: {shown}");
        assert_eq!(shown.matches("kaution").count(), 1, "the blocked deposit takes 700 days, so it is in the second table only: {shown}");
    }

    #[test]
    fn a_budget_counts_what_was_paid_in_euros_at_the_price_of_each_day() {
        let book = example("08-expat");
        let shown = budget(&book, Day::from_ymd(2025, 12, 1).unwrap());
        assert!(shown.contains("297.62 USD") && shown.contains("54%"), "five payments, each valued on its day: {shown}");
    }

    #[test]
    fn a_budget_names_a_flow_it_cannot_value() {
        let text = "base USD\nuse std\nentity me : person\nentity chase : bank\n  wise : deposit\n    holds GBP\nentity kroger : grocer\nbudget groceries 100 USD monthly\nopening 2026-01-01\n  wise 50 GBP\n2026-01-20 wise -> kroger 10 GBP #groceries\n";
        let book = Book::read(&[Source { path: "gbp.ax", text }]);
        let shown = budget(&book, book.frontier);
        assert!(shown.contains("not counted: 10.00 GBP on 2026-01-20 has no price in USD by then"), "{shown}");
        assert!(shown.contains("0.00 USD"), "and counts nothing for it: {shown}");
    }

    #[test]
    fn the_contracts_stand_on_the_day_asked() {
        let book = example("02-household");
        let early = contracts(&book, Day::from_ymd(2026, 2, 10).unwrap());
        assert!(early.starts_with("Contracts on 2026-02-10\n"), "{early}");
        // The last two cells of the rent's row: the next due day, and before it what was kept (nothing is owed).
        let rent = |shown: &str| shown.lines().find(|l| l.starts_with("apartment-rent")).map(|l| l.split_whitespace().rev().take(2).map(str::to_owned).collect::<Vec<_>>());
        assert_eq!(rent(&early), Some(vec!["2026-03-01".to_owned(), "2".to_owned()]), "{early}");
        assert_eq!(rent(&contracts(&book, book.frontier)), Some(vec!["2026-04-01".to_owned(), "3".to_owned()]));
    }

    #[test]
    fn a_balance_says_what_is_owed_to_the_owner_and_what_things_are_counted_at() {
        let freelancer = balance(&example("04-freelancer"), Day::from_ymd(2026, 4, 16).unwrap());
        let line = |shown: &str, text: &str| shown.lines().find(|l| l.contains(text)).map(str::to_owned).unwrap_or_default();
        assert!(line(&freelancer, "held in places").ends_with("58_422.47 USD") && line(&freelancer, "claims, net").ends_with("11_800.00 USD"), "{freelancer}");
        assert!(line(&freelancer, "net worth").ends_with("70_222.47 USD"), "{freelancer}");
        let sam = balance(&example("11-sam"), Day::from_ymd(2026, 4, 16).unwrap());
        assert!(line(&sam, "condo").contains("at cost") && line(&sam, "laptop").contains("at cost"), "{sam}");
        assert!(sam.contains("no market value"), "cost is never called a worth: {sam}");
        let landlord = balance(&example("07-landlord"), Day::from_ymd(2025, 8, 31).unwrap());
        assert!(line(&landlord, "house").contains("at its price") && line(&landlord, "house").ends_with("405_000.00 USD"), "{landlord}");
    }

    /// The investor's books, and what the laws made of them at the frontier.
    fn investor() -> (Book, Outcome) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/06-investor");
        let files = crate::sources(&dir, None).unwrap();
        let list: Vec<Source<'_>> = files.iter().map(|(path, text)| Source { path, text }).collect();
        let book = Book::read(&list);
        let (laws, _) = axiom_laws::compile(&book);
        let outcome = axiom_laws::evaluate(&book, &laws, book.frontier);
        (book, outcome)
    }

    #[test]
    fn a_register_shows_the_sales_tax_a_price_includes_beside_the_amount() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/11-sam");
        let files = crate::sources(&dir, None).unwrap();
        let list: Vec<Source<'_>> = files.iter().map(|(path, text)| Source { path, text }).collect();
        let book = Book::read(&list);
        let shown = register(&book, book.place("best-buy").unwrap(), None, book.frontier);
        let line = shown.lines().find(|l| l.contains("2026-01-24")).unwrap_or_else(|| panic!("no purchase: {shown}"));
        assert!(line.contains("1_739.13 USD (138.09 sales tax)"), "{line}");
        let paid = register(&book, book.place("trader-joes").unwrap(), None, book.frontier);
        assert!(!paid.contains("sales tax"), "a party with no sales tax shows none: {paid}");
    }

    #[test]
    fn a_places_lots_show_what_the_wash_sale_carried_and_the_days_it_tacked() {
        let (book, outcome) = investor();
        let shown = lots(&book, &outcome, book.place("fidelity").unwrap(), book.frontier);
        let line = |text: &str| shown.lines().find(|l| l.contains(text)).unwrap_or_else(|| panic!("no line with {text}: {shown}"));
        let replacement = line("2025-06-10");
        assert!(replacement.contains("10.0000 UNH") && replacement.contains("2025-01-28") && replacement.contains("5_000.70 USD") && replacement.contains("500.07 USD"), "{replacement}");
        assert!(line("2020-05-11").contains("5_100.00 USD"), "a commodity no law carries is read from the book's own walk");
        assert_eq!(lots(&book, &outcome, book.place("checking").unwrap(), book.frontier), "checking holds no lots at the end of 2025-12-31\n");
        let error = crate::named(&book, "fidelty").unwrap_err();
        assert!(matches!(&error, Error::NoPlace { name, near } if name == "fidelty" && near.as_deref() == Some("fidelity")));
        assert_eq!(error.to_string(), "no place is called `fidelty`; did you mean `fidelity`?");
    }

    #[test]
    fn a_register_from_a_day_keeps_the_balance_the_earlier_flows_made() {
        let (book, _) = investor();
        let checking = book.place("checking").unwrap();
        let whole = register(&book, checking, None, book.frontier);
        let from = Day::from_ymd(2025, 12, 1).unwrap();
        let later = register(&book, checking, Some(from), book.frontier);
        assert!(later.starts_with("checking from 2025-12-01 through 2025-12-31\n"), "{later}");
        let last = |shown: &str| shown.lines().last().map(str::to_owned).unwrap_or_default();
        assert_eq!(last(&whole), last(&later), "the same last row, with the same balance");
        assert!(later.lines().count() < whole.lines().count() && !later.contains("2025-11-"), "{later}");
    }

    #[test]
    fn the_gains_show_the_adjustment_and_total_what_is_taxed() {
        let (book, outcome) = investor();
        let shown = gains(&book, &outcome.gains, Day::from_ymd(2025, 1, 1).unwrap(), book.frontier);
        let unh = shown.lines().find(|l| l.contains("UNH")).expect("the sale at a loss");
        assert!(unh.contains("-2_949.54 USD") && unh.contains("W 1_978.60 USD") && unh.contains("-970.94 USD"), "{unh}");
        let total = shown.lines().find(|l| l.starts_with("short-term")).expect("the totals");
        assert!(total.contains("6_429.04 USD"), "{total}");
        let plain = gains(&book, &book.gains, Day::from_ymd(2025, 1, 1).unwrap(), book.frontier);
        assert!(!plain.contains("adjustment") && plain.contains("4_450.44 USD"), "with nothing carried there is no column for it: {plain}");
    }

    #[test]
    fn the_gains_list_what_an_account_paid_for_apart_from_what_was_taken_out() {
        let book = example("05-family");
        let shown = gains(&book, &book.gains, Day::from_ymd(2025, 1, 1).unwrap(), Day::from_ymd(2025, 12, 31).unwrap());
        let (taken, paid) = shown.split_once("Paid for what the account pays").expect("the payments are listed apart");
        let total = |part: &str, label: &str| part.lines().find(|l| l.starts_with(label)).map(|l| l.split_whitespace().rev().take(2).map(str::to_owned).collect::<Vec<_>>());
        assert_eq!(total(taken, "earnings taken out"), Some(vec!["USD".to_owned(), "1_012.94".to_owned()]), "{taken}");
        assert_eq!(total(paid, "earnings paid out"), Some(vec!["USD".to_owned(), "6_294.86".to_owned()]), "{paid}");
        assert!(taken.contains("riley-529") && taken.contains("hsa") && !taken.contains("dcfsa"), "the October transfer and the HSA's 620.00 USD, not the bills: {taken}");
        assert!(paid.contains("dcfsa") && paid.contains("4_800.00 USD") && !paid.contains("1_500.00 USD"), "the daycare and the tuition: {paid}");
    }

    #[test]
    fn the_budgeters_forecast_is_reproducible_and_the_june_trip_lowers_june() {
        let (with, without) = (budgeter(true), budgeter(false));
        let until = Day::from_ymd(2026, 12, 31).unwrap();
        assert_eq!(forecast(&with, until), forecast(&with, until), "the same books give the same futures");
        let june = |book: &Book| outlook(book, until).months().into_iter().find(|m| m.end == Day::from_ymd(2026, 6, 30).unwrap()).unwrap();
        assert!(june(&with).p50 < june(&without).p50, "the trip is 3,000 USD out of money in hand");
    }

    #[test]
    fn a_place_declared_first_moves_the_numbers_of_the_rest_and_not_the_futures() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/10-budgeter");
        let files = crate::sources(&dir, None).unwrap();
        let read = |first: Option<&str>| {
            let list: Vec<Source<'_>> = first.map(|text| Source { path: "aaa.ax", text }).into_iter().chain(files.iter().map(|(path, text)| Source { path, text })).collect();
            Book::read(&list)
        };
        let (plain, moved) = (read(None), read(Some("entity stranger : merchant\n")));
        let checking = |book: &Book| book.place("checking").expect("the budgeter has a checking account");
        assert_ne!(checking(&plain), checking(&moved), "the stranger takes a number before the rest");
        let until = Day::from_ymd(2026, 12, 31).unwrap();
        assert_eq!(forecast(&plain, until), forecast(&moved, until), "the dice read names, not numbers");
    }
}
