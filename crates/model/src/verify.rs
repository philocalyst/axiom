//! Holding the books to the rules they declare for themselves: what their accounts hold, the shapes of their codes, and
//! their budgets.

use std::collections::BTreeSet;

use axiom_core::{Day, Id, Qty, par};
use axiom_engine::{Modality, Place};
use axiom_syntax::{Code, Diagnostic, Edit, Span, Vocabulary, nearest};

use crate::{Book, Budget, Claimed, CodeRule, KindInfo, On, Period};

/// `holds EUR`: an account that says what it holds is given nothing else, and nothing else leaves it. Each line that
/// moves another commodity in or out is said once, with the line that says what the account holds. The flows that move
/// one are found in stretches side by side, on at most `workers` threads, and said in the order of the flows.
pub(crate) fn holdings(workers: usize, book: &Book, found: &mut Vec<Diagnostic>) {
    let f = &book.flows;
    let breaks = |i: usize, place: Place| book.places[place.0 as usize].said.holds.as_ref().is_some_and(|(units, _)| !units.contains(&f.unit[i]));
    let workers = par::enough(workers, f.len());
    let wrong: Vec<usize> = par::map_on(workers, &par::split(f.len(), workers), |rows| rows.clone().filter(|&i| f.modality[i] == Modality::Actual && (breaks(i, f.to[i]) || breaks(i, f.from[i]))).collect::<Vec<_>>()).concat();
    let mut said: Vec<(u32, Place)> = Vec::new();
    for i in wrong {
        for (place, way) in [(f.to[i], "into"), (f.from[i], "out of")] {
            let Some((units, at)) = &book.places[place.0 as usize].said.holds else { continue };
            if units.contains(&f.unit[i]) || said.contains(&(f.source[i], place)) {
                continue;
            }
            said.push((f.source[i], place));
            let (name, unit) = (book.place_name(place), book.unit_name(f.unit[i]));
            let held = units.iter().map(|&u| book.unit_name(u)).collect::<Vec<_>>().join(", ");
            let line = book.line(i).at;
            let end = Span { start: at.span.end, end: at.span.end };
            let d = Diagnostic::error(Code::Holds, format!("`{name}` holds {held}, and this moves {unit} {way} it")).at(line.file, line.span, format!("{unit} {way} `{name}`")).with(at.file, at.span, "what it holds");
            found.push(d.choice(format!("let `{name}` hold {unit} too"), vec![Edit { file: at.file, span: end, text: format!(", {unit}") }]));
        }
    }
}

/// `code check-*` with `on deposit`: a code of a declared shape is given on a place of the kind it is for, and a code
/// of no declared shape that is evidently a misspelling of one (`^chek-1041`) is said with the shape it was meant to
/// be. A code of no shape at all is a code like any other: shapes say where codes of them belong, not what a code is.
pub(crate) fn codes(book: &Book, found: &mut Vec<Diagnostic>) {
    if book.code_rules.is_empty() {
        return;
    }
    let matches = |pattern: &str, code: &str| glob(pattern, code);
    // Where each code is carried: the first flow line, and the claims.
    let mut first_line: Vec<Option<usize>> = vec![None; book.codes.len()];
    for i in 0..book.flows.len() {
        if let Some(c) = book.line(i).code {
            first_line[c as usize].get_or_insert(i);
        }
    }
    for (c, code) in book.codes.iter().enumerate() {
        let claims: Vec<&crate::Claim> = book.claims.iter().filter(|cl| cl.code == Some(c as u32)).collect();
        let at = match (first_line[c], claims.first()) {
            (_, Some(claim)) => claim.at,
            (Some(row), None) => book.line(row).at,
            (None, None) => continue,
        };
        let rules: Vec<&CodeRule> = book.code_rules.iter().filter(|rule| matches(&rule.pattern, code)).collect();
        if rules.is_empty() {
            let stem = code.trim_end_matches(|ch: char| ch.is_ascii_digit());
            let shapes: Vec<String> = book.code_rules.iter().map(|rule| rule.pattern.replace('*', "")).filter(|s| s.len() > 1).collect();
            if let Some(near) = nearest(stem, shapes.iter().map(String::as_str)).first().filter(|n| **n != stem)
                && let Some(offset) = book.text(at).find(&format!("^{code}"))
            {
                let fixed = format!("^{near}{}", &code[stem.len()..]);
                let span = Span { start: at.span.start + offset as u32, end: at.span.start + (offset + code.len() + 1) as u32 };
                let d = Diagnostic::error(Code::Code, format!("`^{code}` is of no shape this book declares, and is nearly `^{near}*`")).at(at.file, at.span, "this code").fix(format!("did you mean `{fixed}`?"), vec![Edit { file: at.file, span, text: fixed.clone() }]);
                found.push(d.help(format!("if it is a code of its own, declare its shape: `code {stem}*`")));
            }
            continue;
        }
        let on: Vec<On> = rules.iter().filter_map(|rule| rule.on).collect();
        if on.is_empty() {
            continue;
        }
        // `on claim` (or `on debt-claim`): carried by a claim, whichever way it is owed; `on tax-vault`: by a line
        // touching that place; `on deposit`: by one touching a place of that kind, or held at an entity of it.
        let on_claim = !claims.is_empty() && on.contains(&On::Claim);
        let of_kind = |p: Place, kind: Id<KindInfo>| book.places[p.0 as usize].kind.is_some_and(|k| book.kinds.is_a(k, kind));
        let fits = |p: Place| {
            on.iter().any(|on| match *on {
                On::Place(place) => p == place,
                On::Kind(kind) => of_kind(p, kind) || book.places[p.0 as usize].at.is_some_and(|e| of_kind(e, kind)),
                On::Claim => false,
            })
        };
        let on_place = (0..book.flows.len()).any(|i| book.line(i).code == Some(c as u32) && (fits(book.flows.from[i]) || fits(book.flows.to[i])));
        if !on_claim && !on_place {
            let rule = rules[0];
            let names: Vec<&str> = on
                .iter()
                .map(|on| match *on {
                    On::Place(place) => book.place_name(place),
                    On::Kind(kind) => book.kinds[kind].name.as_str(),
                    On::Claim => Claimed::Claim.word(),
                })
                .collect();
            let d = Diagnostic::error(Code::Code, format!("`^{code}` is given on a line that touches no {}", names.join(" or "))).at(at.file, at.span, "this line").with(rule.at.file, rule.at.span, format!("`^{}` is for a {}", rule.pattern, names.join(" or ")));
            found.push(d);
        }
    }
}

/// Whether `text` fits `pattern`, where each `*` stands for any run of characters: `q*-*` fits `q1-2026`. The parts
/// between stars are found in order, the first anchored at the start and the last at the end.
pub fn glob(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let [first, middle @ .., last] = parts.as_slice() else { return pattern == text };
    let Some(mut rest) = text.strip_prefix(first) else { return false };
    for part in middle {
        let Some(at) = rest.find(part) else { return false };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last)
}

pub(crate) fn budgets(book: &Book, found: &mut Vec<Diagnostic>) {
    for b in &book.budgets {
        let rows = book.counted(b);
        let mut unvalued = BTreeSet::new();
        let Some(first) = rows.iter().map(|&i| book.reach(i).0).min() else { continue };
        let mut start = b.period.window(first).0;
        while start <= book.frontier {
            let (from, until) = b.period.window(start);
            let taken = book.taken(b, &rows, from, until);
            unvalued.extend(&taken.unvalued);
            let spent = taken.total();
            if spent > b.limit {
                found.push(overspent(book, b, from, until, &taken.parts, spent));
            }
            start = until.add_days(1);
        }
        found.extend(unvalued.into_iter().map(|row| book.unvalued(b, row)));
    }
}

fn overspent(book: &Book, b: &Budget, from: Day, until: Day, parts: &[(usize, Qty)], spent: Qty) -> Diagnostic {
    let show = |q: Qty| book.show(q, b.unit);
    let name = book.purpose_name(b.purpose);
    let span = if b.period == Period::Month { "month" } else { "year" };
    let period = match b.period {
        Period::Month => format!("{}-{:02}", from.year(), from.ymd().1),
        Period::Year => from.year().to_string(),
    };
    // The flow that crossed the limit, and the largest that made it up.
    let mut running = Qty::ZERO;
    let crossing = parts.iter().copied().find(|&(_, q)| {
        running += q;
        running > b.limit
    });
    let mut d = Diagnostic::warning(Code::Budget, format!("{name}: {} spent in {period}, {} over its budget of {}", show(spent), show(spent - b.limit), show(b.limit)));
    if let Some((i, q)) = crossing {
        let line = book.line(i);
        let day = book.flows.day[i].max(from);
        let share = if q == book.flows.amount[i] { String::new() } else { format!(" ({} of it in this {span})", show(q)) };
        d = d.at(line.at.file, line.at.span, format!("this crossed it, on {day}{share}"));
        if day < until {
            let left = until.days_since(day);
            d = d.note_that(format!("crossed with {left} day{} of the {span} still to go", if left == 1 { "" } else { "s" }));
        }
    }
    let mut largest: Vec<(usize, Qty)> = parts.iter().copied().filter(|&(i, _)| Some(i) != crossing.map(|c| c.0)).collect();
    largest.sort_by_key(|&(_, q)| std::cmp::Reverse(q));
    for &(i, q) in largest.iter().take(2) {
        let line = book.line(i);
        d = d.with(line.at.file, line.at.span, format!("{} of it", show(q)));
    }
    let whole = spent.display(book.scale(b.unit)).to_string();
    d.with(b.at.file, b.at.span, format!("{} a {span}", show(b.limit)))
        .note_that(format!("{} flows counted, from {from} to {}", parts.len(), until.min(book.frontier)))
        .help(format!("a budget only warns; to make room, raise it (`budget {name} {} {} {span}ly`) or spend less under `#{name}`", crate::group(whole.trim_end_matches(".00")), book.unit_name(b.unit)))
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_shape_with_stars_fits_any_runs_between_its_parts() {
        let fits = |p, t| super::glob(p, t);
        assert!(fits("check-*", "check-1041") && fits("q*-*", "q1-2026") && fits("rent", "rent"));
        assert!(!fits("check-*", "chek-1041") && !fits("q*-*", "q1") && !fits("a*b*c", "acb"));
        assert!(fits("a*b*c", "aXbYc") && fits("*", "anything") && !fits("ab*ba", "aba"));
    }
}
