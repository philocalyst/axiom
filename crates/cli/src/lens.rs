//! The views that carry their sources. `why` follows one name (or `^code`) to everything the book knows of it, `agenda` lists what
//! falls due, and `parts` lays out what an asset cost, part by part. Every figure comes with the line it is written
//! on (`journal/2026/03.ax:9`), so a person can go from a number to the text that made it: a tally is its list of
//! counts, and each count points to the flow or the sale it came from (DESIGN §2.7).

use std::collections::{BTreeMap, BTreeSet};

use axiom_core::{Day, Every, Id, On, Qty, Ratio};
use axiom_engine::{Admit, Modality, Place, Positions, Purpose, Unit};
use axiom_laws::{Law, Laws, Outcome, Owner, TallyId};
use axiom_model::{Assert, At, Book, Cadence, Class, Contract, Occurrence, Particle, State, Term, Value, Verdict, Weekday, ME};
use axiom_syntax::Vocabulary;

use crate::error::Error;
use crate::render::Files;
use crate::views::{Table, budgets, crossing, shown};

/// Where something is written: its file and line.
fn written(book: &Book, at: At) -> String {
    let (line, _, _) = Files { files: &book.sources }.line_of(at.file, at.span.start);
    format!("{}:{line}", book.path(at.file))
}

/// One fact of a heading, a label and what it says.
fn fact(out: &mut String, label: &str, text: impl std::fmt::Display) {
    // The labels line up in a column of twelve; a longer one (a slot's name) keeps a space before what it says.
    let width = (label.len() + 1).max(12);
    out.push_str(&format!("  {label:<width$}{text}\n"));
}

/// A ratio as a decimal to six places, without the zeros that end it: 9/200 is `4.5` as a percent.
fn decimal(ratio: Ratio, percent: bool) -> String {
    let scaled = axiom_core::qty::div_half_even(ratio.num as i128 * 1_000_000 * if percent { 100 } else { 1 }, ratio.den as i128).expect("a ratio's denominator is positive");
    let text = Qty(i64::try_from(scaled).unwrap_or(i64::MAX)).display(6).to_string();
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// What a slot holds, as it was typed.
fn value(book: &Book, value: &Value) -> String {
    match *value {
        Value::Day(day) => day.to_string(),
        Value::Number(ratio) => decimal(ratio, false),
        Value::Bool(yes) => if yes { "yes" } else { "no" }.to_owned(),
        Value::Percent(ratio) => format!("{}%", decimal(ratio, true)),
        Value::Amount(amount, unit) | Value::Measure(amount, unit) => book.show(amount, unit),
        Value::Purpose(purpose) => format!("#{}", book.purpose_name(purpose)),
        Value::Choice(word) => book.word_name(word).to_owned(),
        Value::Entity(place) => book.place_name(place).to_owned(),
        Value::System(system) => book.systems()[system].name.clone(),
    }
}

/// The laws of `laws` that `which` says, by name and system, with the line each is written on.
fn governing(book: &Book, laws: &Laws, which: impl Fn(&Law) -> bool) -> String {
    let mut t = Table::new(&["law", "system", "written"], &[false, false, false]);
    for law in laws.laws.iter().filter(|law| which(law)) {
        t.row(vec![law.name.clone(), laws.system_name(law.system).to_owned(), written(book, law.at)]);
    }
    if t.is_empty() { String::new() } else { format!("\nLaws\n\n{}", t.show()) }
}

/// Everything the book knows of `name` on `on`: for each thing it names (a place, a purpose, a tally, a contract, a
/// commodity, or a `^code`) a section, and, if it names none, the nearest names there are.
pub fn why(book: &Book, laws: &Laws, outcome: &Outcome, name: &str, year: i32, on: Day) -> Result<String, Error> {
    let mut sections = Vec::new();
    if let Some(code) = name.strip_prefix('^').and_then(|written| book.codes.iter().position(|c| c == written)) {
        sections.push(code_section(book, code as u32, on));
    }
    let name = name.trim_start_matches('#');
    if let Some(place) = book.place(name) {
        sections.push(place_section(book, laws, place, on, year));
    }
    if let Some(purpose) = book.purpose(name) {
        sections.push(purpose_section(book, laws, purpose, on, year));
    }
    if let Some(tally) = outcome.tallies.id(name) {
        sections.push(tally_section(book, laws, outcome, tally, year));
    }
    if let Some(contract) = book.contract(name) {
        sections.push(contract_section(book, contract, on));
    }
    if let Some(unit) = book.unit(name) {
        sections.push(unit_section(book, unit, on));
    }
    if sections.is_empty() {
        let places = book.places.iter().map(|p| p.name.as_str());
        let units = book.units.iter().map(|u| u.name.as_str());
        let purposes = book.purposes.iter().map(|(_, p)| p.name.as_str()).filter(|n| !n.is_empty());
        let contracts = book.contracts.iter().map(|(_, c)| c.name.as_str());
        let known = places.chain(units).chain(purposes).chain(outcome.tallies.names.iter().map(String::as_str)).chain(contracts);
        let near: Vec<String> = axiom_syntax::nearest(name, known).iter().map(|n| (*n).to_owned()).collect();
        return Err(Error::Nothing { name: name.to_owned(), near });
    }
    Ok(format!("{}\n", sections.join("\n")))
}

/// Whether the books agreed with a statement of a place: a disagreement is said by `check` on the statement's line.
fn agreement(book: &Book, a: &Assert, verdict: Verdict) -> String {
    match verdict {
        Verdict::Agreed => "agreed".to_owned(),
        Verdict::Accepted { by } => format!("agreed, with the difference of {} accepted", book.show(by, a.unit)),
        Verdict::Disagreed { by } => format!("disagreed by {}", book.show(by, a.unit)),
        Verdict::Unsolved => "not judged: a `?` on its stretch is unsolved".to_owned(),
    }
}

/// How a flow is known, as a word.
fn modality_word(modality: Modality) -> &'static str {
    match modality {
        Modality::Actual => "actual",
        Modality::Maybe => "maybe",
        Modality::Planned => "planned",
        Modality::Hypothetical => "hypothetical",
    }
}

/// A `^code`: the claim it names, if there is one, and every flow of the lines written with it.
fn code_section(book: &Book, code: u32, on: Day) -> String {
    let mut out = format!("^{}, a code\n", book.codes[code as usize]);
    for c in book.claims.iter().filter(|c| c.code == Some(code)) {
        let party = book.place_name(c.party(book));
        let owes = if c.owed_to_owner(book) { format!("{party} owes you") } else { format!("you owe {party}") };
        let due = c.due.map_or(String::new(), |day| format!(", due {day}"));
        fact(&mut out, "claim", format!("{owes} {}{due}; {} open at the end of {on}  ({})", book.show(c.amount, c.unit), book.show(c.open(on), c.unit), written(book, c.at)));
        if let Some((day, forgiven, at)) = c.waived {
            fact(&mut out, "waived", format!("{} on {day}  ({})", book.show(forgiven, c.unit), written(book, at)));
        }
    }
    let f = &book.flows;
    let mut t = Table::new(&["day", "flow", "amount", "state", "written"], &[false, false, true, false, false]);
    for i in (0..f.len()).filter(|&i| book.line(i).code == Some(code)) {
        t.row(vec![f.day[i].to_string(), format!("{} -> {}", book.place_name(f.from[i]), book.place_name(f.to[i])), book.show(f.amount[i], f.unit[i]), modality_word(f.modality[i]).to_owned(), written(book, book.line(i).at)]);
    }
    if !t.is_empty() {
        out.push_str(&format!("\nFlows\n\n{}", t.show()));
    }
    out
}

fn place_section(book: &Book, laws: &Laws, place: Place, on: Day, year: i32) -> String {
    let info = &book.places[place.0 as usize];
    let mut out = format!("{}, a place\n", info.name);
    let class = match info.class {
        Class::Asset => "asset: the owner holds it",
        Class::Debt => "debt: the owner owes it",
        Class::Outside => "outside: another party's",
    };
    fact(&mut out, "class", class);
    if let Some(kind) = book.kind_of(place) {
        fact(&mut out, "kind", &kind.name);
    }
    if let Some(at) = info.at {
        fact(&mut out, "held at", book.place_name(at));
    }
    match info.said.owner {
        Some((owner, at)) => fact(&mut out, "owner", format!("{}  ({})", book.place_name(owner), written(book, at))),
        None if book.owner(place) != place => fact(&mut out, "owner", book.place_name(book.owner(place))),
        None => {}
    }
    if let Some(household) = book.household(place) {
        fact(&mut out, "member of", book.place_name(household));
    }
    if let Some(claimer) = book.claimed_by(place) {
        fact(&mut out, "claimed by", book.place_name(claimer));
    }
    if let Some(via) = info.via {
        fact(&mut out, "via", format!("{}: its money sits there", book.place_name(via)));
    }
    if let Some(purpose) = info.purpose {
        fact(&mut out, "for", format!("#{}", book.purpose_name(purpose)));
    }
    if let Some(select) = info.select {
        fact(&mut out, "select", select.word());
    }
    if let Some(takes) = book.liquidity(place) {
        fact(&mut out, "liquidity", takes);
    }
    if let Some((units, at)) = &info.said.holds {
        let names: Vec<&str> = units.iter().map(|&u| book.unit_name(u)).collect();
        fact(&mut out, "holds", format!("{}  ({})", names.join(", "), written(book, *at)));
    }
    for stay in book.residences(place) {
        let (from, until) = (stay.from.map_or(String::new(), |d| format!(" from {d}")), stay.until.map_or(String::new(), |d| format!(" until {d}")));
        fact(&mut out, "lives", format!("{}{from}{until}  ({})", book.systems()[stay.system].name, written(book, stay.at)));
    }
    for slot in book.kind_of(place).iter().flat_map(|k| &k.slots) {
        if let Some(prop) = book.slot(place, slot.name) {
            fact(&mut out, book.word_name(slot.name), format!("{}  ({})", value(book, &prop.value), written(book, prop.at)));
        }
    }
    fact(&mut out, "declared", if place.0 <= ME.0 { "built in".to_owned() } else { written(book, info.declared) });
    if info.class != Class::Outside {
        out.push_str(&holdings(book, place, on));
    }
    out.push_str(&statements(book, place, on));
    out.push_str(&governing(book, laws, |law| match law.owner {
        Owner::Place(p) => p == place,
        Owner::Kind(kind) => info.kind.is_some_and(|k| book.kinds.is_a(k, kind)),
        _ => false,
    }));
    if info.class == Class::Outside && place.0 > ME.0 {
        out.push_str(&dealings(book, place, on, year));
        out.push_str(&open_claims(book, place, on));
    }
    out
}

/// What a place holds at the end of `on`, in each commodity, and what that is worth.
fn holdings(book: &Book, place: Place, on: Day) -> String {
    let positions = Positions::new(&book.flows, Admit::ACTUAL);
    let sign = book.places[place.0 as usize].class.sign();
    let mut t = Table::new(&["commodity", "held", "worth"], &[false, true, true]);
    for key in positions.keys().iter().filter(|k| k.place == place) {
        let held = positions.balance(place, key.unit, on);
        if held.is_zero() {
            continue;
        }
        let worth = match book.value(held, key.unit, on) {
            Some(v) if key.unit != book.base => book.show(Qty(v.0 * sign), book.base),
            Some(_) => String::new(),
            None => "no price".into(),
        };
        let owed = if sign < 0 { " owed" } else { "" };
        t.row(vec![book.unit_name(key.unit).to_owned(), format!("{}{owed}", book.show(Qty(held.0 * sign), key.unit)), worth]);
    }
    if t.is_empty() { format!("\nHolds nothing at the end of {on}\n") } else { format!("\nHolds at the end of {on}\n\n{}", t.show()) }
}

/// The last three statements of a place by `on`, and whether the books agreed with each.
fn statements(book: &Book, place: Place, on: Day) -> String {
    let mut said: Vec<(&Assert, Verdict)> = book.asserts.iter().zip(book.verdicts.iter().copied()).filter(|(a, _)| a.place == place && a.day <= on).collect();
    said.sort_by_key(|(a, _)| (a.day, a.at.file, a.at.span.start));
    let mut t = Table::new(&["day", "said", "books", "written"], &[false, true, false, false]);
    for &(a, verdict) in said.iter().rev().take(3).rev() {
        t.row(vec![a.day.to_string(), book.show(a.amount, a.unit), agreement(book, a, verdict), written(book, a.at)]);
    }
    if t.is_empty() { String::new() } else { format!("\nLast statements\n\n{}", t.show()) }
}

/// What a party was paid and what it paid, by purpose: all through `on`, and in `year`.
fn dealings(book: &Book, party: Place, on: Day, year: i32) -> String {
    let f = &book.flows;
    // Keyed by whether the owner paid, then the purpose and the commodity: all time, and the year.
    let mut sums: BTreeMap<(bool, u32, Unit), [Qty; 2]> = BTreeMap::new();
    for i in f.window(Day::MIN, on).filter(|&i| f.modality[i] == Modality::Actual) {
        let paid = match (f.from[i] == party && book.owned(f.to[i]), f.to[i] == party && book.owned(f.from[i])) {
            (true, _) => false,
            (_, true) => true,
            _ => continue,
        };
        let sum = sums.entry((paid, f.purpose[i].0, f.unit[i])).or_default();
        sum[0] += f.amount[i];
        if f.day[i].year() == year {
            sum[1] += f.amount[i];
        }
    }
    let mut t = Table::new(&["", "all time", &year.to_string()], &[false, true, true]);
    for (paid, title) in [(true, "you paid"), (false, "you were paid")] {
        let mut rows = sums.iter().filter(|((p, _, _), _)| *p == paid).peekable();
        if rows.peek().is_some() {
            t.row(vec![title.to_owned()]);
        }
        for ((_, purpose, unit), [all, this]) in rows {
            let purpose = if *purpose == 0 { "(no purpose said)".to_owned() } else { format!("#{}", book.purpose_name(Purpose(*purpose))) };
            t.row(vec![format!("  {purpose}"), book.show(*all, *unit), shown(book, *this, *unit)]);
        }
    }
    if t.is_empty() { String::new() } else { format!("\nMoney between you and {}\n\n{}", book.place_name(party), t.show()) }
}

/// The claims a party has open at the end of `on`, either way.
fn open_claims(book: &Book, party: Place, on: Day) -> String {
    let mut t = Table::new(&["claim", "who owes", "open", "due", "written"], &[false, false, true, false, false]);
    for c in book.claims.iter().filter(|c| c.day <= on && c.party(book) == party && c.open(on).0 > 0) {
        let code = c.code.map(|i| format!("^{}", book.codes[i as usize])).unwrap_or_default();
        let owes = if c.owed_to_owner(book) { format!("{} owes you", book.place_name(party)) } else { format!("you owe {}", book.place_name(party)) };
        t.row(vec![code, owes, book.show(c.open(on), c.unit), c.due.map_or("—".to_owned(), |d| d.to_string()), written(book, c.at)]);
    }
    if t.is_empty() { String::new() } else { format!("\nOpen claims at the end of {on}\n\n{}", t.show()) }
}

fn purpose_section(book: &Book, laws: &Laws, purpose: Purpose, on: Day, year: i32) -> String {
    let id = Id::new(purpose.0);
    let mut path: Vec<&str> = book.purposes.ancestry(id).filter(|q| q.raw() != 0).map(|q| book.purposes[q].name.as_str()).collect();
    path.reverse();
    let mut out = format!("#{}, a purpose\n", book.purpose_name(purpose));
    fact(&mut out, "path", path.join("/"));
    let under: Vec<&str> = book.purposes.iter().filter(|(child, _)| book.purposes.parent(*child) == Some(id)).map(|(_, p)| p.name.as_str()).collect();
    if !under.is_empty() {
        fact(&mut out, "under it", under.join(", "));
    }
    fact(&mut out, "declared", written(book, book.purposes[id].declared));
    // What came in and went out in each month: a flow that covers days counts where they fall.
    let (f, range) = (&book.flows, book.purpose_range(purpose));
    let months: Vec<(Day, Day)> = (1..=12).filter_map(|m| Day::from_ymd(year, m, 1)).map(|first| (first, first.month_end())).collect();
    let mut totals = vec![[Qty::ZERO; 2]; months.len()];
    for i in (0..f.len()).filter(|&i| f.modality[i] == Modality::Actual && f.unit[i] == book.base && range.contains(&f.purpose[i].0)) {
        let Some(arriving) = crossing(book, i) else { continue };
        for (total, (lo, hi)) in totals.iter_mut().zip(&months) {
            total[usize::from(!arriving)] += book.recognized(i, *lo, *hi);
        }
    }
    let mut t = Table::new(&["month", "came in", "went out"], &[false, true, true]);
    for ((first, _), [came, went]) in months.iter().zip(&totals).filter(|(_, [came, went])| !(came.is_zero() && went.is_zero())) {
        t.row(vec![format!("{}-{:02}", year, first.ymd().1), shown(book, *came, book.base), shown(book, *went, book.base)]);
    }
    if t.is_empty() {
        out.push_str(&format!("\nNothing came in or went out under it in {year}\n"));
    } else {
        t.rule();
        t.row(vec!["total".into(), book.show(totals.iter().map(|x| x[0]).sum(), book.base), book.show(totals.iter().map(|x| x[1]).sum(), book.base)]);
        out.push_str(&format!("\nIn {year}, by month\n\n{}", t.show()));
    }
    // A budget on this purpose or on one above it counts what is under it.
    let table = budgets(book, on, |b| book.purpose_range(b.purpose).contains(&purpose.0));
    if !table.is_empty() {
        out.push_str(&format!("\nBudgets on {on}\n\n{}", table.show()));
    }
    out.push_str(&governing(book, laws, |law| matches!(law.owner, Owner::Purpose(p) if book.purpose_range(p).contains(&purpose.0)) || law.watches(purpose)));
    out
}

/// A tally's year, owner by owner: the total, and every count that made it, with the line the count came from.
fn tally_section(book: &Book, laws: &Laws, outcome: &Outcome, id: TallyId, year: i32) -> String {
    let mut out = format!("{}, a tally of the `{}` system\n", outcome.tallies.name(id), outcome.tallies.home_names[id.0 as usize]);
    fact(&mut out, "holds", laws.quantity(id).noun());
    match laws.declaration(id) {
        Some(declared) => {
            fact(&mut out, "declared", written(book, declared.at));
            for paragraph in declared.doc.text.split("\n\n").filter(|p| !p.is_empty()) {
                out.push_str(&format!("\n{paragraph}\n"));
            }
        }
        None => fact(&mut out, "declared", "no `tally` line: a law counts it"),
    }
    let totals: Vec<_> = outcome.tallies.entries.iter().filter(|e| e.tally == id && e.year == year).collect();
    if totals.is_empty() {
        let years: BTreeSet<i32> = outcome.tallies.entries.iter().filter(|e| e.tally == id).map(|e| e.year).collect();
        let said = if years.is_empty() { "in no year".to_owned() } else { format!("only in {}", years.iter().map(i32::to_string).collect::<Vec<_>>().join(", ")) };
        out.push_str(&format!("\nNothing was counted in {year}; it was counted {said}\n"));
        return out;
    }
    for total in totals {
        out.push_str(&format!("\n{} in {year}: {}\n\n", book.place_name(total.owner), outcome.tallies.show(book, id, total.total)));
        let mut t = Table::new(&["day", "amount", "law", "system", "counted from", "written"], &[false, true, false, false, false, false]);
        let mut counts: Vec<_> = outcome.counts.iter().filter(|c| c.tally == id && c.year == year && c.owner == total.owner).collect();
        counts.sort_by_key(|c| c.day);
        for c in counts {
            let (law, system) = &outcome.laws[c.law.0 as usize];
            let (from, source) = match (c.gain, c.row) {
                (Some(gain), _) => {
                    let g = &outcome.gains[gain as usize];
                    (format!("{} sold from {}, bought {}", book.show(g.units, g.unit), book.place_name(g.place), g.acquired), written(book, g.sale))
                }
                (None, Some(row)) => {
                    let row = row as usize;
                    (format!("{} -> {}", book.place_name(book.flows.from[row]), book.place_name(book.flows.to[row])), written(book, book.line(row).at))
                }
                (None, None) => {
                    let read: Vec<&str> = laws.law(c.law).reads.iter().map(|&r| laws.tally_name(r)).collect();
                    (format!("closing: read {}", read.join(", ")), written(book, laws.law(c.law).at))
                }
            };
            t.row(vec![c.day.to_string(), outcome.tallies.show(book, id, c.amount), law.clone(), system.clone(), from, source]);
        }
        out.push_str(&t.show());
    }
    out
}

/// A term as it is written: `2_850 USD monthly on 1 from checking #rent of house`.
fn term_line(book: &Book, term: &Term) -> String {
    let every = match (Cadence::of_every(term.every), term.every) {
        (Some(cadence), _) => cadence.word().to_owned(),
        (None, Every::Days(n)) => format!("every {n} days"),
        (None, Every::Months(n)) => format!("every {n} months"),
    };
    let on: Vec<String> = term
        .on
        .iter()
        .flatten()
        .map(|on| match *on {
            On::MonthDay(day) => day.to_string(),
            On::Last => Particle::Last.word().to_owned(),
            On::YearDay(month, day) => format!("{month:02}-{day:02}"),
            On::Weekday(day) => Weekday::at(day).expect("a term's weekday is a place in the week").word().to_owned(),
        })
        .collect();
    let on = if on.is_empty() { String::new() } else { format!(" on {}", on.join(", ")) };
    let about = if term.about { "about " } else { "" };
    let purpose = term.purpose.map_or(String::new(), |p| format!(" #{}", book.purpose_name(p)));
    let of = term.of.map_or(String::new(), |a| format!(" of {}", book.place_name(a)));
    format!("{about}{} {every}{on} {} {}{purpose}{of}", book.show(term.amount, term.unit), if term.pays { "from" } else { "into" }, book.place_name(term.place))
}

/// What became of an occurrence, as it is told: kept, pending or waived by the line it is written on, owed since the day
/// it was due, or still to come.
fn told(book: &Book, state: State, due: Day) -> String {
    let by = |line| written(book, book.lines[line].at);
    match state {
        State::Kept { day, line, .. } => format!("kept {day} by {}", by(line)),
        State::Pending { day, line, .. } => format!("pending {day} by {}", by(line)),
        State::Waived { day, line } => format!("waived {day} by {}", by(line)),
        State::Owed => format!("owed since {due}"),
        State::Planned => "planned".to_owned(),
    }
}

/// An occurrence on a day: what became of it, and what it moves for the owner, negative when the owner pays. A kept
/// one moved what its line moved through the term's place; one not kept is the term's amount, or the loan's payment
/// that day; one waived moved nothing. Nothing is judged owed past the day the books end, for the books say nothing of
/// what came after.
fn occurrence(book: &Book, c: &Contract, o: &Occurrence, on: Day) -> (State, Option<Qty>) {
    let term = &c.terms[o.term as usize];
    let sign = if term.pays { -1 } else { 1 };
    let state = o.as_of(on, book.frontier);
    let amount = match state {
        State::Kept { moved, .. } | State::Pending { moved, .. } => Some(moved),
        State::Waived { .. } => None,
        State::Owed | State::Planned => Some(book.unfolds[o.contract].payments.as_ref().and_then(|paid| paid.on(o.due)).map_or(term.amount, |payment| payment.total())),
    };
    (state, amount.map(|q| Qty(q.0 * sign)))
}

fn contract_section(book: &Book, contract: Id<Contract>, on: Day) -> String {
    let c = &book.contracts[contract];
    let mut out = format!("{}, a contract with {}\n", c.name, book.place_name(c.party));
    fact(&mut out, "declared", written(book, c.declared));
    for term in &c.terms {
        fact(&mut out, "term", format!("{}  ({})", term_line(book, term), written(book, term.at)));
    }
    if let Some(loan) = &c.loan {
        fact(&mut out, "loan", format!("{} on {} at {}%  ({})", book.show(loan.principal, loan.unit), loan.on, decimal(loan.rate, true), written(book, loan.at)));
    }
    if let Some(from) = c.from {
        fact(&mut out, "from", from);
    }
    if let Some(until) = book.unfolds[contract].until {
        fact(&mut out, "until", until);
    }
    if let Some(grace) = c.grace {
        fact(&mut out, "grace", format!("{grace}d"));
    }
    if !c.said.is_empty() {
        fact(&mut out, "said", &c.said);
    }
    // The three due days before `on` and the three after it.
    let mut mine: Vec<&Occurrence> = book.occurrences.iter().filter(|o| o.contract == contract).collect();
    mine.sort_by_key(|o| (o.due, o.term));
    let split = mine.partition_point(|o| o.due <= on);
    let mut t = Table::new(&["due", "amount", "state"], &[false, true, false]);
    for o in &mine[split.saturating_sub(3)..(split + 3).min(mine.len())] {
        let (state, amount) = occurrence(book, c, o, on);
        let term = &c.terms[o.term as usize];
        t.row(vec![o.due.to_string(), amount.map_or(String::new(), |q| book.show(q, term.unit)), told(book, state, o.due)]);
    }
    if !t.is_empty() {
        out.push_str(&format!("\nOccurrences around {on}\n\n{}", t.show()));
    }
    out
}

fn unit_section(book: &Book, unit: Unit, on: Day) -> String {
    let info = &book.units[unit.0 as usize];
    let mut out = format!("{}, a commodity\n", info.name);
    if unit == book.base {
        fact(&mut out, "is", "the base currency, which every other is valued in");
    }
    if let Some(kind) = info.kind {
        fact(&mut out, "kind", &book.kinds[kind].name);
    }
    fact(&mut out, "issuer", book.place_name(book.issuer(unit)));
    if let Some(select) = info.select {
        fact(&mut out, "select", select.word());
    }
    if let Some(takes) = info.liquidity {
        fact(&mut out, "liquidity", takes);
    }
    // The last price on or before `on`: of one unit, in the base currency, and the day it was said.
    let last = book.prices.iter().filter(|p| p.unit == unit && p.quote == book.base && p.day <= on).max_by_key(|p| p.day);
    if let (Some(price), Some(per)) = (last, book.value(Qty(10i64.pow(u32::from(book.scale(unit)))), unit, on)) {
        fact(&mut out, "last price", format!("{} on {}{}", book.show(per, book.base), price.day, if price.written { "" } else { ", implied by a trade" }));
    } else if unit != book.base {
        fact(&mut out, "last price", format!("none by {on}"));
    }
    let positions = Positions::new(&book.flows, Admit::ACTUAL);
    let mut t = Table::new(&["held at", "units", "worth"], &[false, true, true]);
    for key in positions.keys().iter().filter(|k| k.unit == unit && book.owned(k.place)) {
        let held = positions.balance(key.place, unit, on);
        if !held.is_zero() {
            t.row(vec![book.place_name(key.place).to_owned(), book.show(held, unit), book.value(held, unit, on).filter(|_| unit != book.base).map_or(String::new(), |v| book.show(v, book.base))]);
        }
    }
    if t.is_empty() { out.push_str(&format!("\nNobody holds any at the end of {on}\n")) } else { out.push_str(&format!("\nHeld at the end of {on}\n\n{}", t.show())) }
    out
}

/// One thing that falls due.
struct Due {
    day: Day,
    what: String,
    with: String,
    amount: Option<(Qty, Unit)>,
    state: String,
}

/// Every contract occurrence and claim due from `from` to `until`, in day order, and, first, those due before `from`
/// that are still open as of `on`: occurrences owed and claims unpaid.
pub fn agenda(book: &Book, on: Day, from: Day, until: Day) -> String {
    let mut before = Vec::new();
    let mut within = Vec::new();
    for o in &book.occurrences {
        let c = &book.contracts[o.contract];
        let (state, amount) = occurrence(book, c, o, on);
        let due = Due { day: o.due, what: c.name.clone(), with: book.place_name(c.party).to_owned(), amount: amount.map(|q| (q, c.terms[o.term as usize].unit)), state: told(book, state, o.due) };
        match state {
            State::Owed if o.due < from => before.push(due),
            _ if o.due >= from && o.due <= until => within.push(due),
            _ => {}
        }
    }
    for c in book.claims.iter().filter(|c| c.day <= on) {
        let Some(day) = c.due else { continue };
        let open = c.open(on);
        let state = match (open.0 > 0, c.settled.iter().rfind(|(d, _, _)| *d <= on), c.waived.filter(|(d, _, _)| *d <= on)) {
            (true, _, _) if day < on => format!("owed since {day}"),
            (true, _, _) => "open".to_owned(),
            (false, _, Some((d, _, at))) => format!("waived {d} by {}", written(book, at)),
            (false, Some((d, _, at)), None) => format!("kept {d} by {}", written(book, *at)),
            (false, None, None) => continue,
        };
        let what = match (c.code, c.purpose) {
            (Some(code), _) => format!("claim ^{}", book.codes[code as usize]),
            (None, Purpose(0)) => "claim".to_owned(),
            (None, purpose) => format!("claim #{}", book.purpose_name(purpose)),
        };
        let amount = if open.0 > 0 { open } else { c.amount };
        let signed = Qty(amount.0 * if c.owed_to_owner(book) { 1 } else { -1 });
        let due = Due { day, what, with: book.place_name(c.party(book)).to_owned(), amount: Some((signed, c.unit)), state };
        if open.0 > 0 && day < from {
            before.push(due);
        } else if day >= from && day <= until {
            within.push(due);
        }
    }
    let table = |mut dues: Vec<Due>| {
        dues.sort_by(|a, b| (a.day, &a.what).cmp(&(b.day, &b.what)));
        let mut t = Table::new(&["day", "what", "with", "amount", "state"], &[false, false, false, true, false]);
        for d in dues {
            t.row(vec![d.day.to_string(), d.what, d.with, d.amount.map_or(String::new(), |(q, u)| book.show(q, u)), d.state]);
        }
        t.show()
    };
    let mut out = String::new();
    if !before.is_empty() {
        out.push_str(&format!("Due before {from} and still open\n\n{}\n", table(before)));
    }
    if within.is_empty() {
        out.push_str(&format!("Nothing falls due from {from} to {until}\n"));
    } else {
        out.push_str(&format!("Due from {from} to {until}\n\n{}", table(within)));
    }
    out
}

/// An asset's parts, the purchase and each improvement: what each cost, the day it went into service, what the laws
/// took from it each year, and what is left; and, if it was sold, what the sale realized.
pub fn parts(book: &Book, outcome: &Outcome, asset: Place) -> Result<String, Error> {
    let name = book.place_name(asset);
    if !book.is_asset(asset) {
        return Err(Error::NotAnAsset(name.to_owned()));
    }
    let bought = outcome.parts(asset);
    if bought.is_empty() {
        return Ok(format!("{name} has no parts by {}: nothing was bought\n", outcome.through));
    }
    let years: BTreeSet<i32> = outcome.consumed.iter().filter(|c| c.asset == asset).map(|c| c.day.year()).collect();
    let mut header = vec!["part".to_owned(), "bought".into(), "in service".into(), "cost".into()];
    header.extend(years.iter().map(i32::to_string));
    header.extend(["left".to_owned(), "written".into()]);
    let right: Vec<bool> = (0..header.len()).map(|c| (3..=header.len() - 2).contains(&c)).collect();
    let mut t = Table::new(&header.iter().map(String::as_str).collect::<Vec<_>>(), &right);
    let (mut cost, mut taken_in) = (Qty::ZERO, vec![Qty::ZERO; years.len()]);
    for (i, part) in bought.iter().enumerate() {
        let taken: Vec<Qty> = years.iter().map(|&y| outcome.consumed.iter().filter(|c| c.asset == asset && c.part == i as u32 && c.day.year() == y).map(|c| c.amount).sum()).collect();
        let left = part.cost - taken.iter().copied().sum();
        let mut row = vec![part.kind.word().to_owned(), part.day.to_string(), part.in_service.to_string(), book.show(part.cost, book.base)];
        row.extend(taken.iter().map(|q| shown(book, *q, book.base)));
        row.extend([book.show(left, book.base), written(book, part.at)]);
        t.row(row);
        cost += part.cost;
        taken_in.iter_mut().zip(&taken).for_each(|(sum, q)| *sum += *q);
    }
    t.rule();
    let mut all = vec!["all".to_owned(), String::new(), String::new(), book.show(cost, book.base)];
    all.extend(taken_in.iter().map(|q| book.show(*q, book.base)));
    all.extend([book.show(cost - taken_in.iter().copied().sum(), book.base), String::new()]);
    t.row(all);
    let mut out = format!("Parts of {name} through {}\n\n{}", outcome.through, t.show());
    let taking: BTreeSet<String> = outcome.consumed.iter().filter(|c| c.asset == asset).map(|c| format!("`{}` of {}", outcome.laws[c.law.0 as usize].0, outcome.laws[c.law.0 as usize].1)).collect();
    if !taking.is_empty() {
        out.push_str(&format!("taken from the parts' basis by {}\n", taking.into_iter().collect::<Vec<_>>().join(", ")));
    }
    if let Some(sold) = outcome.sales.iter().find(|r| r.sale.asset == asset) {
        out.push_str(&format!("\nSold on {}  ({})\n", sold.sale.day, written(book, book.line(sold.sale.row as usize).at)));
        fact(&mut out, "price", book.show(sold.sale.price, book.base));
        fact(&mut out, "selling", book.show(-sold.sale.costs, book.base));
        fact(&mut out, "realized", book.show(sold.sale.realized(), book.base));
        fact(&mut out, "basis", format!("{}, the parts' cost less what the laws had taken by then", book.show(sold.basis, book.base)));
        fact(&mut out, "gain", format!("{}, on a purchase of {}", book.show(sold.gain(), book.base), sold.acquired));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use axiom_model::Source;

    use super::*;

    /// An example's books, its laws, and what they made of the books through `on` (the frontier, if none).
    fn example(name: &str, on: Option<Day>) -> (Book, Laws, Outcome, Day) {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples").join(name);
        let files = crate::sources(&dir, None).unwrap();
        let list: Vec<Source<'_>> = files.iter().map(|(path, text)| Source { path, text }).collect();
        let book = Book::read(&list);
        let (laws, _) = axiom_laws::compile(&book);
        let on = on.unwrap_or(book.frontier);
        let outcome = axiom_laws::evaluate(&book, &laws, on);
        (book, laws, outcome, on)
    }

    fn day(y: i32, m: u32, d: u32) -> Day {
        Day::from_ymd(y, m, d).unwrap()
    }

    /// The line of `shown` with `text` in it.
    fn line<'a>(shown: &'a str, text: &str) -> &'a str {
        shown.lines().find(|l| l.contains(text)).unwrap_or_else(|| panic!("no line with {text}: {shown}"))
    }

    #[test]
    fn the_landlords_house_has_two_parts_and_the_laws_took_10_178_42_from_them() {
        let (book, _, outcome, _) = example("07-landlord", None);
        let shown = parts(&book, &outcome, book.place("house").unwrap()).unwrap();
        let purchase = line(&shown, "purchase");
        assert!(purchase.contains("2025-01-15") && purchase.contains("376_850.00 USD") && purchase.contains("10_049.33 USD") && purchase.contains("366_800.67 USD") && purchase.contains("journal/2024/12.ax:11"), "{purchase}");
        let roof = line(&shown, "improvement");
        assert!(roof.contains("14_200.00 USD") && roof.contains("129.09 USD") && roof.contains("14_070.91 USD"), "{roof}");
        let all = line(&shown, "all ");
        assert!(all.contains("10_178.42 USD") && all.contains("380_871.58 USD"), "depreciation in all, as the README says: {all}");
        assert!(line(&shown, "gain").contains("23_659.67 USD") && line(&shown, "realized").contains("404_531.25 USD"), "{shown}");
        let error = parts(&book, &outcome, book.place("checking").unwrap()).unwrap_err();
        assert!(matches!(&error, Error::NotAnAsset(name) if name == "checking"));
        assert_eq!(error.to_string(), "`checking` is not an asset (`asset house : rental-home`), so it has no parts");
    }

    #[test]
    fn a_tally_is_its_counts_each_with_the_line_it_came_from() {
        let (book, laws, outcome, on) = example("06-investor", None);
        let shown = why(&book, &laws, &outcome, "short-term-gains", 2025, on).unwrap();
        assert!(line(&shown, "me in 2025").contains("6_429.04 USD"), "{shown}");
        let unh = line(&shown, "UNH");
        assert!(unh.contains("-970.94 USD") && unh.contains("14.9072 UNH sold from fidelity") && unh.contains("journal/2025/05.ax:20") && unh.contains("count-short-term-gains"), "{unh}");
        // A closing law's count says which tallies it read.
        let (book, laws, outcome, on) = example("06-investor", Some(day(2026, 4, 16)));
        let agi = why(&book, &laws, &outcome, "agi", 2025, on).unwrap();
        let closing = line(&agi, "2026-04-15");
        assert!(closing.contains("200_506.81 USD") && closing.contains("closing: read") && closing.contains("capital-gain"), "{closing}");
        let gain = why(&book, &laws, &outcome, "capital-gain", 2025, on).unwrap();
        assert!(line(&gain, "2026-04-15").contains("short-term-gains"), "the gains are read where they are netted: {gain}");
    }

    #[test]
    fn a_tally_says_what_it_holds_where_it_is_declared_and_what_its_doc_says() {
        let (book, laws, outcome, on) = example("06-investor", None);
        let shown = why(&book, &laws, &outcome, "agi", 2025, on).unwrap();
        let declared = laws.declaration(outcome.tallies.id("agi").unwrap()).expect("`us` declares it");
        assert_eq!(book.text(declared.at), "agi");
        assert!(line(&shown, "holds").contains("amounts"), "{shown}");
        assert!(line(&shown, "declared").contains(&written(&book, declared.at)) && line(&shown, "declared").contains("<us>:"), "{shown}");
        assert!(shown.contains("\nAdjusted gross income (Form 1040, line 11): total income, the rental income, the capital gain and the taxable social security benefits, less"), "the doc, joined into its paragraph: {shown}");
        // A tally a law counts and nobody declared says so, and has no doc.
        let counted = why(&book, &laws, &outcome, "medical-paid", 2025, on).unwrap();
        assert!(line(&counted, "declared").contains("no `tally` line"), "{counted}");
        // A tally of plain numbers holds numbers.
        let aged = why(&book, &laws, &outcome, "aged-filers", 2025, on).unwrap();
        assert!(line(&aged, "holds").contains("numbers"), "{aged}");
    }

    #[test]
    fn the_agenda_lists_what_is_overdue_first_and_then_the_window_in_day_order() {
        let (book, _, _, on) = example("11-sam", Some(day(2026, 4, 16)));
        let shown = agenda(&book, on, on, day(2026, 5, 10));
        let (late, coming) = shown.split_once("Due from").expect("two sections");
        assert!(late.starts_with("Due before 2026-04-16 and still open") && line(late, "claim").contains("400.00 USD") && line(late, "claim").contains("owed since 2026-04-01"), "{late}");
        assert!(line(coming, "flat").contains("-2_900.00 USD") && line(coming, "flat").contains("planned"), "{coming}");
        assert!(line(coming, "claim ^inv-2026-02").contains("2_400.00 USD") && line(coming, "claim ^inv-2026-02").ends_with("open"), "{coming}");
        let days: Vec<&str> = coming.lines().filter(|l| l.starts_with("2026-")).map(|l| &l[..10]).collect();
        assert!(days.is_sorted() && days.first() == Some(&"2026-04-20") && days.last() == Some(&"2026-05-08"), "{days:?}");
        let (book, _, _, on) = example("05-family", None);
        let january = agenda(&book, on, on, on.add_days(30));
        assert!(line(&january, "mortgage").contains("-2_487.48 USD") && line(&january, "mortgage").contains("2026-01-01") && !january.contains("2026-02-"), "{january}");
    }

    #[test]
    fn the_agenda_says_by_which_line_an_occurrence_was_kept_and_which_was_waived() {
        let (book, _, _, on) = example("07-landlord", None);
        let shown = agenda(&book, on, day(2025, 10, 1), day(2025, 11, 30));
        let waived = line(&shown, "2025-10-05");
        assert!(waived.contains("manager-fee") && waived.contains("waived 2025-10-05 by journal/2025/10.ax:8"), "{waived}");
        let kept = line(&shown, "2025-11-05");
        assert!(kept.contains("-200.00 USD") && kept.contains("kept 2025-11-05 by journal/2025/11.ax:6"), "{kept}");
        assert_eq!(agenda(&book, on, day(2030, 1, 1), day(2030, 1, 31)), "Nothing falls due from 2030-01-01 to 2030-01-31\n");
    }

    #[test]
    fn a_place_shows_what_it_holds_its_statements_and_its_laws() {
        let (book, laws, outcome, on) = example("07-landlord", None);
        let shown = why(&book, &laws, &outcome, "checking", 2025, on).unwrap();
        assert!(line(&shown, "kind").contains("deposit") && line(&shown, "held at").contains("bank"), "{shown}");
        assert!(line(&shown, "USD ").contains("173_866.60 USD"), "{shown}");
        let statement = line(&shown, "journal/2025/12.ax:39");
        assert!(statement.contains("2025-12-31") && statement.contains("173_866.60 USD") && statement.contains("agreed"), "{statement}");
        assert!(line(&shown, "overdraft").contains("std"), "the laws of its kind govern it: {shown}");
        let party = why(&book, &laws, &outcome, "tenant-a", 2025, on).unwrap();
        assert!(line(&party, "#rent").contains("16_800.00 USD") && line(&party, "#deposit-return").contains("2_050.00 USD"), "{party}");
        let house = why(&book, &laws, &outcome, "house", 2025, on).unwrap();
        assert!(line(&house, "in-service").contains("2025-01-15") && line(&house, "in-service").contains("assets.ax:8"), "a slot, as typed and where it is written: {house}");
    }

    #[test]
    fn a_purpose_shows_its_path_its_months_and_its_budget() {
        let (book, laws, outcome, on) = example("10-budgeter", None);
        let shown = why(&book, &laws, &outcome, "#groceries", 2026, on).unwrap();
        assert!(line(&shown, "path").contains("food/groceries"), "{shown}");
        assert!(line(&shown, "2026-01").contains("228.52 USD") && line(&shown, "2026-02").contains("150.35 USD") && line(&shown, "total").contains("378.87 USD"), "{shown}");
        assert!(line(&shown, "#groceries  ").contains("350.00 USD") && line(&shown, "#groceries  ").contains("42%"), "{shown}");
    }

    #[test]
    fn a_purpose_lists_the_laws_that_watch_it_though_none_is_written_under_it() {
        let (book, laws, outcome, on) = example("07-landlord", None);
        let shown = why(&book, &laws, &outcome, "#rent", 2025, on).unwrap();
        assert!(line(&shown, "rental-income").contains("us/rental"), "a law of the rental-home kind, which tests `purpose is #rent`: {shown}");
        assert!(!shown.contains("rental-expenses"), "and not one that tests other purposes: {shown}");
    }

    #[test]
    fn a_name_that_is_two_things_shows_both_and_a_contract_its_terms_and_occurrences() {
        let (book, laws, outcome, on) = example("07-landlord", None);
        let shown = why(&book, &laws, &outcome, "home-loan", 2025, on).unwrap();
        assert!(shown.contains("home-loan, a place") && shown.contains("home-loan, a contract with lender"), "{shown}");
        assert!(line(&shown, "term").contains("1_809.59 USD monthly on 1 from rental-bank") && line(&shown, "279_000.00").contains("USD on 2024-12-18 at 6.75%"), "{shown}");
        assert!(line(&shown, "2025-12-01").contains("kept 2025-12-01 by journal/2025/12.ax:3"), "{shown}");
    }

    #[test]
    fn a_commodity_shows_its_last_price_and_who_holds_it() {
        let (book, laws, outcome, on) = example("06-investor", None);
        let shown = why(&book, &laws, &outcome, "UNH", 2025, on).unwrap();
        assert!(line(&shown, "last price").contains("319.81 USD on 2025-12-31"), "{shown}");
        assert!(line(&shown, "fidelity").contains("19.7153 UNH") && line(&shown, "fidelity").contains("6_305.15 USD"), "{shown}");
    }

    #[test]
    fn a_code_shows_its_claim_and_every_flow_written_with_it() {
        let (book, laws, outcome, on) = example("09-shared", None);
        let shown = why(&book, &laws, &outcome, "^loan-riley", 2025, on).unwrap();
        assert!(line(&shown, "claim").contains("riley owes you 2_000.00 USD, due 2025-12-15; 50.00 USD open") && line(&shown, "claim").contains("journal/2025/04.ax:27"), "{shown}");
        assert!(line(&shown, "2025-11-17").contains("500.00 USD") && line(&shown, "2025-11-17").contains("actual"), "{shown}");
        let error = why(&book, &laws, &outcome, "^loan-riely", 2025, on).unwrap_err();
        assert!(matches!(&error, Error::Nothing { name, .. } if name == "^loan-riely"));
    }

    #[test]
    fn a_name_nothing_has_gets_the_nearest_names_across_everything() {
        let (book, laws, outcome, on) = example("06-investor", None);
        let error = why(&book, &laws, &outcome, "fidelty", 2025, on).unwrap_err();
        assert!(matches!(&error, Error::Nothing { name, near } if name == "fidelty" && near == &["fidelity"]));
        assert_eq!(error.to_string(), "nothing is called `fidelty`; did you mean `fidelity`?");
        let error = why(&book, &laws, &outcome, "short-term-gain", 2025, on).unwrap_err();
        assert!(matches!(&error, Error::Nothing { near, .. } if near == &["short-term-gains", "long-term-gains"]));
        assert_eq!(error.to_string(), "nothing is called `short-term-gain`; did you mean `short-term-gains`, `long-term-gains`?");
        let error = why(&book, &laws, &outcome, "zzzz", 2025, on).unwrap_err();
        assert!(matches!(&error, Error::Nothing { near, .. } if near.is_empty()));
        assert!(error.to_string().starts_with("nothing is called `zzzz`: "));
    }
}
