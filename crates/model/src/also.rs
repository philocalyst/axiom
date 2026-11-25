//! `also`: a flow a contract's term adds to each of its occurrences, besides the term's own amount and its legs.
//!
//! ```text
//! contract mortgage with lender
//!   loan 406_692.02 USD on 2025-12-31 at 5.875% over 27y6m for house
//!   monthly on 1 from joint-checking
//!   also -> escrow 705 USD #contribution
//!
//! contract alex-pay with acme
//!   5_750 USD twice monthly on 15, last into joint-checking #wages
//!   -> alex-401k 575 USD #household-deferral
//!   also acme -> alex-401k 40% of ([alex-401k] up to 10% of amount) #contribution
//! ```
//!
//! The first adds a fixed flow to every payment, from where the term is paid unless the line names a source. The second
//! is an employer's match: the employer puts in 40% of what the paycheck put into the 401(k), counting no more of it
//! than 10% of the paycheck. `[alex-401k]` is what the occurrence's own flows carried into that place, so the match
//! follows the deferral whether it is written as an amount or as a share.

use axiom_core::{Id, Qty, Ratio};
use axiom_engine::{Place, Purpose, Row, Unit};
use axiom_syntax::{Code, Diagnostic, Kind as Tok, Line as Syntax, Span, Token};

use crate::reader::Reader;
use crate::{At, Line, TermId};

const FORM: &str = "also [SOURCE] -> TARGET AMOUNT UNIT [#purpose], or an employer's match: also acme -> alex-401k 40% of ([alex-401k] up to 10% of amount)";

/// What an `also` moves.
#[derive(Clone, Copy, Debug)]
pub enum Sum {
    Fixed(Qty),
    /// `rate` of what the occurrence put into `into`, counting at most `up_to` of its amount.
    Match { rate: Ratio, into: Place, up_to: Ratio },
}

#[derive(Clone, Copy, Debug)]
pub struct Also {
    /// None: from where the term is paid.
    pub source: Option<Place>,
    pub target: Place,
    pub sum: Sum,
    pub purpose: Option<Purpose>,
    /// The line the flow it makes is of.
    pub line: Id<Line>,
    pub at: At,
}

impl Also {
    /// What the flow is in an occurrence of `gross`, which has made `made` so far: nothing when a match has nothing to
    /// match.
    pub(crate) fn amount(&self, unit: Unit, gross: Qty, made: &[Row<Qty>]) -> Qty {
        match self.sum {
            Sum::Fixed(amount) => amount,
            Sum::Match { rate, into, up_to } => {
                let put: Qty = made.iter().filter(|row| row.to == into && row.unit == unit).map(|row| row.amount).sum();
                let counted = put.min(gross.times(up_to).expect("a share of at most one of an amount is within it"));
                counted.times(rate).expect("a share of at most one of an amount is within it")
            }
        }
    }
}

/// `also [SOURCE] -> TARGET AMOUNT UNIT [#purpose]` or the match form, the line whose tokens are `t`; `unit` is the
/// commodity of the term it belongs to, and `term` the term.
pub(crate) fn read(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token], unit: Unit, term: TermId) -> Option<Also> {
    let arrow = t.iter().position(|k| k.kind == Tok::To);
    let Some(arrow) = arrow.filter(|&at| at <= 2) else {
        let d = Diagnostic::error(Code::Also, "an `also` flows somewhere").at(r.file, t[0].span, "no `->` after it").help(format!("`{FORM}`"));
        r.error(d);
        return None;
    };
    let source = match arrow {
        2 => Some(r.place(t[1])?),
        _ => None,
    };
    let Some(&target) = t.get(arrow + 1) else {
        r.error(Diagnostic::error(Code::Also, "an arrow points at nothing").at(r.file, t[arrow].span, "to where?").help(format!("`{FORM}`")));
        return None;
    };
    let target = r.place(target)?;
    let rest = &t[arrow + 2..];
    let (sum, used) = match rest.first() {
        Some(&k) if k.kind == Tok::Number && r.text(k).ends_with('%') => matched(r, line, rest)?,
        _ => fixed(r, line, rest, unit)?,
    };
    let mut purpose = None;
    for &k in &rest[used..] {
        match k.kind {
            Tok::Purpose => purpose = Some(r.purpose(k)?),
            Tok::Text => {}
            _ => {
                let word = r.text(k).to_owned();
                r.error(Diagnostic::error(Code::Syntax, format!("`{word}` is not read after an `also`")).at(r.file, k.span, "not read").help("an `also` ends with its amount and, if the party's is not the purpose, a `#purpose`"));
                return None;
            }
        }
    }
    let made = r.line(Line { said_purpose: purpose.is_some(), term: Some(term), ..Line::new(r.at(line.span)) });
    Some(Also { source, target, sum, purpose, line: made, at: r.at(line.span) })
}

/// `410 USD`: a fixed amount of the term's commodity.
fn fixed(r: &mut Reader<'_, '_>, line: &Syntax, rest: &[Token], unit: Unit) -> Option<(Sum, usize)> {
    let a = r.amount(rest, line)?;
    let amount = a.value.filter(|q| q.0 > 0).or_else(|| {
        r.error(Diagnostic::error(Code::Also, "an `also` moves a known, positive amount").at(r.file, rest[0].span, "this amount").help(format!("`{FORM}`")));
        None
    })?;
    if a.unit != unit {
        let (this, term) = (r.facts.unit_name(a.unit).to_owned(), r.facts.unit_name(unit).to_owned());
        r.error(Diagnostic::error(Code::Also, format!("an `also` is in the term's commodity, {term}, and this is {this}")).at(r.file, rest[1].span, this).help(format!("write the amount in {term}")));
        return None;
    }
    Some((Sum::Fixed(amount), a.used))
}

/// `40% of ([alex-401k] up to 10% of amount)`: the tokens, in this order, and nothing else.
fn matched(r: &mut Reader<'_, '_>, line: &Syntax, rest: &[Token]) -> Option<(Sum, usize)> {
    const SHAPE: [&str; 12] = ["%", "of", "(", "[", "PLACE", "]", "up", "to", "%", "of", "amount", ")"];
    let end = Span { start: line.span.end, end: line.span.end };
    for (i, &want) in SHAPE.iter().enumerate() {
        let found = rest.get(i);
        let fits = found.is_some_and(|&k| match want {
            "%" => k.kind == Tok::Number && r.text(k).ends_with('%'),
            "PLACE" => k.kind == Tok::Word,
            word => r.text(k) == word,
        });
        if !fits {
            let (at, saw) = found.map_or((end, "the line ends".to_owned()), |&k| (k.span, format!("`{}`", r.text(k))));
            let wanted = if want == "%" { "a percentage".to_owned() } else if want == "PLACE" { "a place".to_owned() } else { format!("`{want}`") };
            r.error(Diagnostic::error(Code::Also, "a match is written `40% of ([alex-401k] up to 10% of amount)`").at(r.file, at, format!("expected {wanted}, and {saw}")).help(format!("`{FORM}`")));
            return None;
        }
    }
    let (rate, up_to) = (r.share(rest[0])?, r.share(rest[8])?);
    let into = r.place(rest[4])?;
    Some((Sum::Match { rate, into, up_to }, SHAPE.len()))
}
