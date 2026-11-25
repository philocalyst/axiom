//! Statements and the amounts written `?`, as one system of equations.
//!
//! Between two statements of a place (or the beginning of the books and its first), what the books moved must be
//! what the statements moved. Every flow on that stretch whose amount is `?` is an unknown in that equation, and a
//! statement accepting its difference (`!`, `via market`) adds one more, the gap, which takes whatever is left. So:
//!
//! * a stretch with exactly one unknown hole solves it, and the hole's other end, if it is the owner's, has one
//!   unknown fewer: solving is unit propagation over stretches, each solved once;
//! * a stretch with no unknowns left and a residual is a mismatch, said on that stretch alone, counted from the
//!   statement before it as if that one were right, so a mistake never runs on into every later statement;
//! * a stretch whose only unknown is its gap books the residual to `?` (or the market) and is said as a note;
//! * a hole that no stretch narrows to alone is said, with the statements that would settle it.
//!
//! The known part of every equation is a difference of two prefix sums, so the whole system is read in one pass over
//! the statements, after one build of the positions.

use std::collections::HashMap;

use axiom_core::{Day, Qty, par};
use axiom_engine::{Admit, Flows, Modality, Place, Positions, Purpose, Row, Unit};
use axiom_syntax::{Code, Diagnostic, Edit, Span};

use crate::journal::Journal;
use crate::lower::Lowered;
use crate::{Assert, At, Facts, Gap, Line, Lines, MARKET, UNKNOWN, Verdict};

/// The equation of the stretch ending at a statement (stretch `s` ends at statement `s`): what is left to explain,
/// in the place's own sign (what must still arrive), and the holes on it not solved, each with the sign it moves the
/// place by.
struct Stretch {
    /// The statement before, on this position: where the stretch begins.
    prev: Option<usize>,
    residual: i64,
    unknowns: Vec<(usize, i64)>,
}

/// The equations of the stretches of one position, whose statements are `position` in the order of their days, the first
/// of them statement number `first` of all: the known part of each is what the statements moved less what the books did,
/// read from `positions`. A position's stretches are its own, so those of different positions share nothing.
fn equations(facts: &Facts, positions: &Positions<Qty>, position: &[Assert], first: usize) -> Vec<Stretch> {
    position
        .iter()
        .enumerate()
        .map(|(k, a)| {
            let sign = facts.places[a.place.0 as usize].class.sign();
            let before = k.checked_sub(1).map(|p| &position[p]);
            let (said, held) = (a.amount.0 * sign, positions.balance(a.place, a.unit, a.day).0);
            let (said_before, held_before) = before.map_or((0, 0), |b| (b.amount.0 * sign, positions.balance(a.place, a.unit, b.day).0));
            Stretch { prev: before.map(|_| first + k - 1), residual: (said - said_before) - (held - held_before), unknowns: Vec::new() }
        })
        .collect()
}

/// Solves the holes of `low` from the statements of `journal`, and returns the statements, in the order of their stretches,
/// and what the books made of each.
///
/// The equations are built position by position, on at most `workers` threads, and joined in the order of the positions.
/// Solving them is one pass that goes where the holes lead, a hole to the stretches of both its ends, and judging them is
/// another that mints the lines of the gaps it books in the order of the stretches and judges each after the one before
/// it: those are ordered. The rows are put in day order once, for the positions; the mismatches, once judged, are each
/// told side by side from the rows as the holes left them, in day order again.
pub(crate) fn solve(workers: usize, facts: &Facts, lines: &mut Lines, found: &mut Vec<Diagnostic>, journal: &Journal, low: &mut Lowered) -> (Vec<Assert>, Vec<Verdict>) {
    let mut asserts = journal.statements.clone();
    asserts.sort_by_key(|a| (a.place, a.unit, a.day, a.at.file, a.at.span.start));
    let positions = Positions::new(&Flows::of_on(workers, &low.rows), Admit::ACTUAL);
    let mut first = 0;
    let by_position: Vec<(&[Assert], usize)> = asserts
        .chunk_by(|a, b| (a.place, a.unit) == (b.place, b.unit))
        .map(|position| {
            first += position.len();
            (position, first - position.len())
        })
        .collect();
    let built = par::map_on(workers.min(by_position.len()), &by_position, |&(position, first)| equations(facts, &positions, position, first));
    let mut stretches: Vec<Stretch> = built.into_iter().flatten().collect();
    // Each hole sits in the stretch of each owned end whose days hold its day.
    let mut sits: Vec<Vec<usize>> = vec![Vec::new(); low.holes.len()];
    for (h, hole) in low.holes.iter().enumerate() {
        let r = low.rows[hole.row];
        if r.modality != Modality::Actual {
            continue;
        }
        for (place, moves) in [(r.to, 1), (r.from, -1)] {
            if let Some(s) = stretch_of(&asserts, place, r.unit, r.day) {
                stretches[s].unknowns.push((h, moves * facts.places[place.0 as usize].class.sign().signum()));
                sits[h].push(s);
            }
        }
    }
    // Unit propagation: a stretch left with one unknown, and no gap to take the rest, gives it its amount.
    let gap = |s: usize| asserts[s].gap != Gap::None;
    let mut solved: Vec<Option<(i64, usize)>> = vec![None; low.holes.len()];
    let mut queue: Vec<usize> = (0..stretches.len()).filter(|&s| stretches[s].unknowns.len() == 1 && !gap(s)).collect();
    while let Some(s) = queue.pop() {
        let [(h, moves)] = stretches[s].unknowns[..] else { continue };
        if gap(s) {
            continue;
        }
        let value = stretches[s].residual * moves;
        solved[h] = Some((value, s));
        for &t in &sits[h] {
            let Some(k) = stretches[t].unknowns.iter().position(|&(x, _)| x == h) else { continue };
            let (_, m) = stretches[t].unknowns.swap_remove(k);
            stretches[t].residual -= m * value;
            if stretches[t].unknowns.len() == 1 && !gap(t) {
                queue.push(t);
            }
        }
    }
    for (h, value) in solved.iter().enumerate() {
        if let Some((value, s)) = *value {
            let hole = low.holes[h];
            if value < 0 {
                let r = low.rows[hole.row];
                let d = Diagnostic::error(Code::UnknownAmount, format!("the statements give {}: money moved the other way", facts.show(Qty(value), r.unit)))
                    .at(hole.at.file, hole.at.span, format!("from {} to {}", facts.place_name(r.from), facts.place_name(r.to)))
                    .with(asserts[s].at.file, asserts[s].at.span, "solved from this statement")
                    .help("turn the arrow, if it went the other way; else a flow is missing beside it");
                found.push(d);
            }
            low.rows[hole.row].amount = Qty(value.abs());
        }
    }
    let unsolved: Vec<usize> = (0..low.holes.len()).filter(|&h| solved[h].is_none()).collect();
    for &h in &unsolved {
        found.push(unknown_amount(facts, low, &asserts, &stretches, &sits, h));
    }
    // Which place's statements solved each hole: a story for a stretch of the other end that then disagrees.
    let solved_by: HashMap<u32, Place> = solved.iter().enumerate().filter_map(|(h, s)| s.map(|(_, s)| (low.rows[low.holes[h].row].source, asserts[s].place))).collect();
    // What is left: gaps booked, and mismatches said. A mismatch is told from the rows as the holes left them, before the
    // gaps below were booked.
    let made = low.rows.len();
    let mut told: Vec<Told> = Vec::new();
    let mut verdicts: Vec<Verdict> = Vec::with_capacity(stretches.len());
    for s in 0..stretches.len() {
        let st = &stretches[s];
        let a = asserts[s];
        if !st.unknowns.is_empty() {
            verdicts.push(Verdict::Unsolved); // its holes are said above
            continue;
        }
        if st.residual == 0 {
            verdicts.push(Verdict::Agreed);
            continue;
        }
        let sign = facts.places[a.place.0 as usize].class.sign();
        let difference = Qty(-st.residual * sign);
        verdicts.push(match a.gap {
            Gap::Accepted | Gap::Market => {
                let other = if a.gap == Gap::Market { MARKET } else { UNKNOWN };
                let (from, to) = if st.residual > 0 { (other, a.place) } else { (a.place, other) };
                let line = lines.add(Line::new(a.at));
                low.rows.push(Row { day: a.day, from, to, unit: a.unit, purpose: Purpose(0), modality: Modality::Actual, amount: Qty(st.residual.abs()), tie: Place::NONE, source: line.raw() });
                if a.gap == Gap::Accepted {
                    let moved = if st.residual > 0 { "came from `?`" } else { "went to `?`" };
                    let shown = facts.show(Qty(difference.0.abs()), a.unit);
                    let d = Diagnostic::note(Code::Gap, format!("{} differs from its statement by {shown}, accepted with `!`", facts.place_name(a.place))).at(a.at.file, a.at.span, format!("{shown} {moved}"));
                    told.push(Told::Said(d));
                }
                Verdict::Accepted { by: difference }
            }
            // The position is first moved by the first day it has a step.
            Gap::None if st.prev.is_none() && positions.history(a.place, a.unit).next().is_none_or(|(day, _)| day > a.day) => {
                told.push(Told::Said(unopened(facts, &a)));
                Verdict::Disagreed { by: difference }
            }
            Gap::None => {
                // Stretches are in statement order, so the one before has been judged.
                told.push(Told::Mismatch(Disagreement { statement: a, difference, prev: st.prev.map(|p| (asserts[p], verdicts[p].agrees())) }));
                Verdict::Disagreed { by: difference }
            }
        });
    }
    // Each story is told from the rows in day order and nothing else, so they are told side by side, and the rows are put
    // in day order only if there is a mismatch to tell one of.
    let mismatches: Vec<&Disagreement> = told.iter().filter_map(|told| if let Told::Mismatch(disagreement) = told { Some(disagreement) } else { None }).collect();
    let mut stories = Vec::new();
    if !mismatches.is_empty() {
        let flows = Flows::of_on(workers, &low.rows[..made]);
        let evidence = Evidence { facts, lines, journal, flows: &flows, solved_by: &solved_by };
        stories = par::map_on(workers.min(mismatches.len()), &mismatches, |disagreement| mismatch(&evidence, &disagreement.statement, disagreement.difference, disagreement.prev));
    }
    let mut stories = stories.into_iter();
    found.extend(told.into_iter().filter_map(|told| match told {
        Told::Said(d) => Some(d),
        Told::Mismatch(_) => stories.next(),
    }));
    (asserts, verdicts)
}

/// What judging a stretch has to say: a diagnostic ready, or a mismatch whose story is told once every stretch is judged.
enum Told {
    Said(Diagnostic),
    Mismatch(Disagreement),
}

/// A statement that disagrees with the books, the books' difference from it, and the statement before it on its position
/// with whether that one agreed.
struct Disagreement {
    statement: Assert,
    difference: Qty,
    prev: Option<(Assert, bool)>,
}

/// The stretch of a position whose days hold `day`: the first of its statements on or after it.
fn stretch_of(asserts: &[Assert], place: Place, unit: Unit, day: Day) -> Option<usize> {
    let i = asserts.partition_point(|a| (a.place, a.unit, a.day) < (place, unit, day));
    asserts.get(i).filter(|a| a.place == place && a.unit == unit).map(|_| i)
}

/// A hole no stretch narrows to alone.
fn unknown_amount(facts: &Facts, low: &Lowered, asserts: &[Assert], stretches: &[Stretch], sits: &[Vec<usize>], h: usize) -> Diagnostic {
    let hole = low.holes[h];
    let r = low.rows[hole.row];
    let mut d = Diagnostic::error(Code::UnknownAmount, format!("nothing says how much moved from {} to {}", facts.place_name(r.from), facts.place_name(r.to)))
        .at(hole.at.file, hole.at.span, "`?` is solved from statements, and none settle it");
    for &s in &sits[h] {
        let st = &stretches[s];
        let a = asserts[s];
        let others = st.unknowns.len().saturating_sub(1);
        if a.gap != Gap::None {
            d = d.with(a.at.file, a.at.span, "accepts its difference, so pins nothing exact");
        } else if others > 0 {
            d = d.with(a.at.file, a.at.span, format!("{others} other unknown{} share{} this stretch: one statement settles one unknown", if others == 1 { "" } else { "s" }, if others == 1 { "s" } else { "" }));
        }
    }
    for place in [r.from, r.to].into_iter().filter(|&p| facts.owned(p)) {
        if !sits[h].iter().any(|&s| asserts[s].place == place) {
            d = d.help(format!("write what {} held after this day: `{} {} = AMOUNT {}`", facts.place_name(place), r.day, facts.place_name(place), facts.unit_name(r.unit)));
        }
    }
    d
}

/// A statement of a place nothing has moved into yet: the books begin here, and what it held before them is its
/// opening, not a difference.
fn unopened(facts: &Facts, a: &Assert) -> Diagnostic {
    let name = facts.place_name(a.place);
    let amount = facts.show(a.amount, a.unit);
    let source = &facts.sources[a.at.file as usize].1;
    let start = source[..a.at.span.start as usize].rfind('\n').map_or(0, |i| i as u32 + 1);
    let day = facts.text(a.at).split_whitespace().next().unwrap_or("");
    Diagnostic::error(Code::Unopened, format!("nothing has moved into {name} by {}, and its statement says {amount}", a.day))
        .at(a.at.file, a.at.span, format!("the first word of {name}"))
        .note_that("what a place held before the books begin is its opening: written once, it counts toward no law, budget or flow of income")
        .choice(format!("open {name} here, with {amount}"), vec![Edit { file: a.at.file, span: Span { start, end: start }, text: format!("opening {day}\n  {name} {amount}\n") }])
}

/// Whether a line's text names a place, as a word of its own.
fn mentions(text: &str, name: &str) -> bool {
    text.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')')).any(|w| w == name)
}

/// The amounts `q` becomes with two adjacent digits exchanged: 84.20 is 48.20, 82.40 and 84.02.
fn swapped(q: i64) -> Vec<i64> {
    let digits = q.to_string().into_bytes();
    (0..digits.len().saturating_sub(1))
        .filter(|&i| digits[i] != digits[i + 1])
        .filter_map(|i| {
            let mut d = digits.clone();
            d.swap(i, i + 1);
            String::from_utf8(d).ok()?.parse().ok()
        })
        .collect()
}

/// What a mismatch is told from: the books as the rows make them, and which place's statements solved which `?`.
struct Evidence<'a> {
    facts: &'a Facts,
    lines: &'a Lines,
    journal: &'a Journal,
    flows: &'a Flows<Qty>,
    solved_by: &'a HashMap<u32, Place>,
}

/// A stretch that disagrees with its statement, and the stories that would close it exactly. With `diff` the books
/// less the statement and `delta` what a flow did to the balance (as the statement reads it): a flow written twice
/// or never made at the bank has delta = diff; one written the wrong way round, 2·delta = diff; one with two digits
/// swapped, delta − diff is delta with two adjacent digits exchanged; a pending one that cleared, −delta = diff; one
/// written to another of the owner's places, −delta = diff as this place would read it. A line on the stretch that
/// had an error moved nothing, and is the likeliest story of all.
fn mismatch(evidence: &Evidence<'_>, a: &Assert, difference: Qty, prev: Option<(Assert, bool)>) -> Diagnostic {
    let Evidence { facts, lines, journal, flows, solved_by } = *evidence;
    let name = facts.place_name(a.place);
    let show = |q: Qty| facts.show(q, a.unit);
    let abs = Qty(difference.0.abs());
    let books = a.amount + difference;
    let mut d = Diagnostic::error(Code::Statement, format!("{name} holds {} at the end of {}, and the statement says {}", show(books), a.day, show(a.amount)))
        .at(a.at.file, a.at.span, format!("the books are {} {} this", show(abs), if difference.0 > 0 { "above" } else { "below" }));
    let from = prev.map_or(Day::MIN, |(p, _)| p.day.add_days(1));
    d = match prev {
        Some((p, true)) => d.note_that(format!("it agreed with its statement of {}: the difference arose in the {} days since", p.day, a.day.days_since(p.day))),
        Some((p, false)) => d.note_that(format!("counted from its statement of {}, {}, as if that one were right: the difference arose in the {} days since", p.day, show(p.amount), a.day.days_since(p.day))),
        None => d.note_that("this is its first statement: the difference may be anywhere before it"),
    };
    let unread: Vec<At> = journal.unread.iter().filter(|(day, at)| *day >= from && *day <= a.day && mentions(facts.text(*at), name)).map(|(_, at)| *at).collect();
    for at in unread.iter().take(3) {
        d = d.with(at.file, at.span, "has an error above, so moved nothing");
    }
    if !unread.is_empty() {
        let n = unread.len();
        d = d.note_that(format!("{n} line{} naming {name} on this stretch could not be read: fix {} first", if n == 1 { "" } else { "s" }, if n == 1 { "it" } else { "them" }));
    }
    let sign = facts.places[a.place.0 as usize].class.sign();
    let diff = difference.0;
    let mut stories: Vec<(u8, At, String)> = Vec::new();
    for i in flows.window(from, a.day) {
        if flows.unit[i] != a.unit || flows.amount[i].0 <= 0 || flows.from[i] == flows.to[i] {
            continue;
        }
        let amount = flows.amount[i];
        let line = lines[Lines::id(flows.source[i])];
        let touches = flows.from[i] == a.place || flows.to[i] == a.place;
        let delta = if flows.to[i] == a.place { amount.0 } else { -amount.0 } * sign;
        let story = match flows.modality[i] {
            // A `?` the other end's statements solved: if they are right, this stretch is missing what they say.
            _ if touches && let Some(other) = solved_by.get(&flows.source[i]).filter(|p| **p != a.place) => {
                Some((0, format!("`?`, solved as {} from {}'s statements: if those are right, the difference is here", show(amount), facts.place_name(*other))))
            }
            Modality::Maybe if touches && -delta == diff => {
                let settle = line.code.map_or_else(|| "settled".to_owned(), |c| format!("`{} ^{} settled`", a.day, journal.codes[c as usize]));
                Some((0, format!("pending, {}: if it cleared, say so: {settle}", show(amount))))
            }
            Modality::Actual if touches && delta == diff => Some((1, format!("{}: written twice, or never made at the bank?", show(amount)))),
            Modality::Actual if touches && 2 * delta == diff => Some((1, format!("{}: written the wrong way round? Turned, it closes the difference", show(amount)))),
            Modality::Actual if touches => swapped(delta.abs()).into_iter().find(|&q| q * delta.signum() == delta - diff).map(|q| (2, format!("{}: if it was {}, two digits swapped", show(amount), show(Qty(q))))),
            Modality::Actual => {
                let other = if facts.owned(flows.from[i]) { flows.from[i] } else { flows.to[i] };
                let party = if other == flows.from[i] { flows.to[i] } else { flows.from[i] };
                let here = if other == flows.to[i] { amount.0 } else { -amount.0 } * sign;
                (facts.owned(other) && !facts.owned(party) && -here == diff).then(|| (3, format!("{}, written to {}: was it {name}'s?", show(amount), facts.place_name(other))))
            }
            _ => None,
        };
        if let Some((rank, text)) = story {
            stories.push((rank, line.at, text));
        }
    }
    stories.sort_by_key(|(rank, _, _)| *rank);
    for (_, at, text) in stories.iter().take(3) {
        d = d.with(at.file, at.span, text.clone());
    }
    if stories.is_empty() && unread.is_empty() {
        d = d.note_that(format!("no flow on that stretch closes {} by being written twice, the wrong way round, with two digits swapped, or to another place", show(abs)));
    }
    let end = Span { start: a.at.span.end, end: a.at.span.end };
    d.choice("if the difference is real and has no story, accept it: `!` books it from or to `?`", vec![Edit { file: a.at.file, span: end, text: " !".into() }])
}
