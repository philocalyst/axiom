//! `area` and `share`: the part of what a contract moves that is another entity's.
//!
//! ```text
//! contract flat with greystar
//!   2_900 USD monthly on 1 from checking
//!   area 1_000 SQFT
//!   share 120 SQFT for studio
//! ```
//!
//! A share is a percentage of the whole (`share 60% for studio`) or a part of the contract's area, counted in the measure
//! the area is: 120 of 1,000 square feet is 12%. In every occurrence the share is a row of its own, tied to the entity as
//! `for studio` ties a flow, and what is left stays the owner's. The shares are cut off the term's amount on the
//! cumulative curve, rounded once, half to even, so the rows add back to the amount exactly.

use axiom_core::{Qty, Ratio};
use axiom_engine::{Place, Row, Unit};
use axiom_syntax::{Code, Diagnostic, Edit, Kind as Tok, Line as Syntax, Span, Token};

use super::Contract;
use crate::{At, Particle};
use crate::reader::Reader;

const AREA: &str = "area AMOUNT MEASURE";
const SHARE: &str = "share RATE for ENTITY";

/// `area 1_000 SQFT`: the whole a share counted in a measure is a part of.
#[derive(Clone, Copy, Debug)]
pub struct Area {
    pub amount: Qty,
    pub unit: Unit,
    pub at: At,
}

/// `share 60% for studio`: the part of each occurrence's amount that is `entity`'s.
#[derive(Clone, Copy, Debug)]
pub struct Share {
    pub entity: Place,
    pub part: Ratio,
    pub at: At,
}

/// `area 1_000 SQFT`, the line whose tokens are `t`.
pub(super) fn area(r: &mut Reader<'_, '_>, c: &mut Contract, line: &Syntax, t: &[Token]) {
    if let Some(first) = c.area {
        let d = Diagnostic::error(Code::Area, format!("`{}` has an area already", c.name)).at(r.file, t[0].span, "a second `area`").with(first.at.file, first.at.span, "the first").help("a contract is about one space, and its shares are parts of it");
        return r.error(d);
    }
    let Some((amount, unit, used)) = measured(r, line, t, "an area", AREA) else { return };
    if r.ends("an area", &t[used..], AREA) {
        c.area = Some(Area { amount, unit, at: r.at(line.span) });
    }
}

/// The measure a line counts, written after its keyword: a known amount above nothing, of a measure. Says how many of the
/// line's tokens it took, the keyword included. `what` is what the line is, `form` how it is written.
fn measured(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token], what: &str, form: &str) -> Option<(Qty, Unit, usize)> {
    let a = r.amount(&t[1..], line)?;
    let amount = a.value.filter(|q| q.0 > 0 && !a.maybe).or_else(|| {
        r.error(Diagnostic::error(Code::Measure, format!("{what} is a known amount above nothing")).at(r.file, t[1].span, "this amount").help(format!("`{form}`")));
        None
    })?;
    r.measure(t[2], a.unit, &format!("{what} is counted in one")).then_some((amount, a.unit, 1 + a.used))
}

/// Every `share` line of a contract, read once its area is known; the shares together are at most the whole.
pub(super) fn read(r: &mut Reader<'_, '_>, c: &mut Contract, lines: &[&Syntax]) {
    let doc = r.doc;
    let mut whole = Ratio::ZERO;
    for &line in lines {
        let Some(share) = share(r, c, line, doc.tokens(line)) else { continue };
        let Some(next) = plus(whole, share.part).filter(|next| next.num <= next.den) else {
            let mut d = Diagnostic::error(Code::Share, format!("the shares of `{}` add up to more than the whole", c.name)).at(share.at.file, share.at.span, "this one takes them past all of it");
            for earlier in &c.shares {
                d = d.with(earlier.at.file, earlier.at.span, "after this");
            }
            r.error(d.help("a contract's shares are parts of one whole: lower one"));
            continue;
        };
        whole = next;
        c.shares.push(share);
    }
}

/// `share RATE for ENTITY`, the line whose tokens are `t`.
fn share(r: &mut Reader<'_, '_>, c: &Contract, line: &Syntax, t: &[Token]) -> Option<Share> {
    let Some(&first) = t.get(1) else {
        r.error(Diagnostic::error(Code::Share, "share how much?").at(r.file, t[0].span, "a rate goes after this").help(format!("`{SHARE}`: `share 60% for studio`, or a part of the area: `share 120 SQFT for studio`")));
        return None;
    };
    let (part, used) = if first.kind == Tok::Number && r.text(first).ends_with('%') { (r.share(first)?, 2) } else { part_of_area(r, c, line, t)? };
    let (Some(&word), Some(&who)) = (t.get(used), t.get(used + 1)) else {
        let end = Span { start: line.span.end, end: line.span.end };
        r.error(Diagnostic::error(Code::Share, "whose share?").at(r.file, end, "`for ENTITY` goes here").help(format!("`{SHARE}`: `share 60% for studio`")));
        return None;
    };
    if !r.is(word, Particle::For) {
        let found = r.text(word).to_owned();
        r.error(Diagnostic::error(Code::Share, format!("a share is `for` an entity, and this says `{found}`")).at(r.file, word.span, "expected `for`").fix("write `for`", vec![Edit { file: r.file, span: word.span, text: "for".into() }]));
        return None;
    }
    let entity = r.place(who)?;
    r.ends("a share", &t[used + 2..], SHARE).then(|| Share { entity, part, at: r.at(line.span) })
}

/// `120 SQFT`: a part of the contract's area, which is that share of it.
fn part_of_area(r: &mut Reader<'_, '_>, c: &Contract, line: &Syntax, t: &[Token]) -> Option<(Ratio, usize)> {
    let (amount, unit, used) = measured(r, line, t, "a share of an area", SHARE)?;
    let counted = r.facts.unit_name(unit).to_owned();
    let written = Span { start: t[1].span.start, end: t[2].span.end };
    let part = r.doc.text(written);
    let Some(area) = c.area else {
        let d = Diagnostic::error(Code::Share, format!("`share {part}` is a part of an area, and `{}` has none", c.name)).at(r.file, written, "a part of what?")
            .help(format!("give the whole above the share: `area 1_000 {counted}`"));
        r.error(d);
        return None;
    };
    let whole = r.facts.unit_name(area.unit).to_owned();
    if unit != area.unit {
        let d = Diagnostic::error(Code::Share, format!("the area of `{}` is counted in {whole}, and this share in {counted}", c.name)).at(r.file, t[2].span, format!("not {whole}")).with(area.at.file, area.at.span, "the area")
            .choice(format!("count it in {whole}"), vec![Edit { file: r.file, span: t[2].span, text: whole }]);
        r.error(d);
        return None;
    }
    if amount > area.amount {
        let d = Diagnostic::error(Code::Share, format!("`share {part}` is more than the whole, {}", r.facts.show(area.amount, unit))).at(r.file, written, "more than the area").with(area.at.file, area.at.span, "the area")
            .help("a share of an area is a part of it, at most all of it");
        r.error(d);
        return None;
    }
    let part = Ratio::new(amount.0, area.amount.0).expect("an area is above nothing");
    Some((part, used))
}

/// `a + b`; none if the sum cannot be counted.
fn plus(a: Ratio, b: Ratio) -> Option<Ratio> {
    Ratio::new(a.num.checked_mul(b.den)?.checked_add(b.num.checked_mul(a.den)?)?, a.den.checked_mul(b.den)?)
}

/// Cuts the `shares` off the row `head`, which holds the whole amount of an occurrence: each is a row of its own, tied to
/// its entity, and the head keeps what is left. A part is the cut of the whole to the shares so far less the cut before it,
/// so the rows add to the whole exactly; a row of nothing is not made. No row moves: when the shares take all of it
/// (`share 100% for studio`), the head becomes the first of them.
pub(crate) fn cut(rows: &mut Vec<Row<Qty>>, head: usize, shares: &[Share]) {
    let whole = rows[head];
    let (mut taken, mut together) = (Qty::ZERO, Ratio::ZERO);
    let mut parts = Vec::with_capacity(shares.len());
    for share in shares {
        together = plus(together, share.part).expect("the shares were read to add up to at most the whole");
        let upto = whole.amount.times(together).expect("a share of at most one of an amount is within it");
        parts.push(Row { amount: upto - taken, tie: share.entity, ..whole });
        taken = upto;
    }
    let mut parts = parts.into_iter().filter(|part| !part.amount.is_zero());
    let rest = whole.amount - taken;
    match parts.next() {
        Some(first) if rest.is_zero() => rows[head] = first,
        Some(first) => {
            rows[head].amount = rest;
            rows.push(first);
        }
        None => {}
    }
    rows.extend(parts);
}
