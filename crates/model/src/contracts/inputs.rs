//! `input` and `+`: a value an occurrence supplies, and what is added to it.
//!
//! ```text
//! contract flat with greystar
//!   2_900 USD monthly on 1 from checking
//!   input water USD
//!   + 12% of water #utilities
//!
//! 2026-03-01 flat
//!   -> water = 155.00 USD
//! ```
//!
//! An `input` names a value the contract asks each occurrence for. A `+` line adds a share of it to the occurrence, for
//! its own purpose. An occurrence that gives no value for an input adds nothing for it, which is not an error: the water
//! bill comes on the months it comes.

use axiom_core::{Id, Qty, Ratio};
use axiom_engine::{Purpose, Unit};
use axiom_syntax::{Code, Diagnostic, Edit, Kind as Tok, Line as Syntax, Span, Token, nearest};

use super::Contract;
use crate::declare::{Noun, unknown};
use crate::reader::Reader;
use crate::{At, Facts, Line, Particle};

const INPUT: &str = "input NAME UNIT";
const ADD: &str = "+ RATE of INPUT [#purpose]";
const GIVEN: &str = "-> INPUT = AMOUNT UNIT";

/// `input water USD`: a value an occurrence supplies.
#[derive(Clone, Debug)]
pub struct Input {
    pub name: String,
    pub unit: Unit,
    pub at: At,
}

/// `+ 12% of water #utilities`: a share of an input, added to every occurrence that gives it.
#[derive(Clone, Copy, Debug)]
pub struct Add {
    pub rate: Ratio,
    /// The input, by its place among the contract's.
    pub input: usize,
    pub purpose: Option<Purpose>,
    /// The line the flow it makes is of.
    pub line: Id<Line>,
    pub at: At,
}

impl Add {
    /// What the line adds to an occurrence that gave `value` for its input.
    pub(crate) fn amount(&self, value: Qty) -> Qty {
        value.times(self.rate).expect("a share of at most one of an amount is within it")
    }
}

/// `-> water = 155.00 USD`: a value an occurrence gives for one of its contract's inputs.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Given {
    pub input: usize,
    pub amount: Qty,
    pub at: At,
}

/// `input NAME UNIT`, the line whose tokens are `t`.
pub(super) fn declare(r: &mut Reader<'_, '_>, c: &mut Contract, line: &Syntax, t: &[Token]) {
    let [_, name, unit] = t else {
        r.error(Diagnostic::error(Code::Input, "an input has a name and a commodity").at(r.file, line.span, "this line").help(format!("`{INPUT}`: `input water USD`")));
        return;
    };
    let text = r.text(*name).to_owned();
    let unit_text = r.text(*unit).to_owned();
    let Some(unit) = r.facts.unit(&unit_text) else {
        let d = unknown(r.facts, Noun::Commodity, &unit_text, r.at(unit.span), r.facts.units.iter().map(|u| u.name.as_str()));
        return r.error(d);
    };
    if let Some(first) = c.inputs.iter().find(|i| i.name == text) {
        let d = Diagnostic::error(Code::Duplicate, format!("`{}` declares the input `{text}` twice", c.name)).at(r.file, name.span, "declared again here").with(first.at.file, first.at.span, "first declared here").help("an input is one value; rename one of them");
        return r.error(d);
    }
    c.inputs.push(Input { name: text, unit, at: r.at(line.span) });
}

/// The `+` lines of a contract, each with the term it adds to, read once every input is declared.
pub(super) fn adds(r: &mut Reader<'_, '_>, c: &mut Contract, lines: &[(usize, &Syntax)]) {
    let doc = r.doc;
    for &(term, line) in lines {
        if let Some(add) = add(r, c, line, doc.tokens(line)) {
            c.terms[term].adds.push(add);
        }
    }
}

/// `+ RATE of INPUT [#purpose]`, the line whose tokens are `t`.
fn add(r: &mut Reader<'_, '_>, c: &Contract, line: &Syntax, t: &[Token]) -> Option<Add> {
    let (Some(&rate), Some(&of), Some(&name)) = (t.get(1), t.get(2), t.get(3)) else {
        let end = Span { start: line.span.end, end: line.span.end };
        r.error(Diagnostic::error(Code::Input, "a `+` adds a share of an input").at(r.file, end, "the line ends").help(format!("`{ADD}`: `+ 12% of water #utilities`")));
        return None;
    };
    let rate = r.share(rate)?;
    if !r.is(of, Particle::Of) {
        let found = r.text(of).to_owned();
        r.error(Diagnostic::error(Code::Input, format!("a `+` is a share `of` an input, and this says `{found}`")).at(r.file, of.span, "expected `of`").fix("write `of`", vec![Edit { file: r.file, span: of.span, text: "of".into() }]));
        return None;
    }
    let text = r.text(name).to_owned();
    let Some(input) = c.inputs.iter().position(|i| i.name == text) else {
        let d = no_input(r.facts, r.file, c, &text, name.span);
        r.error(d);
        return None;
    };
    let (purposes, rest): (Vec<Token>, Vec<Token>) = t[4..].iter().partition(|k| k.kind == Tok::Purpose);
    if !r.ends("a `+`", &rest, ADD) {
        return None;
    }
    let purpose = match purposes.first() {
        Some(&k) => Some(r.purpose(k)?),
        None => None,
    };
    let line_of = r.line(Line { said_purpose: purpose.is_some(), ..Line::new(r.at(line.span)) });
    Some(Add { rate, input, purpose, line: line_of, at: r.at(line.span) })
}

/// Whether a line under an occurrence, whose tokens are `t`, gives an input: `-> water = 155.00 USD`.
pub(crate) fn gives(r: &Reader<'_, '_>, t: &[Token]) -> bool {
    t[0].kind == Tok::To && t.get(2).is_some_and(|k| r.text(*k) == "=")
}

/// The value an occurrence of `contract` gives for an input, `-> water = 155.00 USD`; the line's tokens are `t`.
pub(crate) fn given(r: &mut Reader<'_, '_>, contract: Id<Contract>, line: &Syntax, t: &[Token]) -> Option<Given> {
    let name = r.text(t[1]).to_owned();
    let Some(input) = r.facts.contracts[contract].inputs.iter().position(|i| i.name == name) else {
        let d = no_input(r.facts, r.file, &r.facts.contracts[contract], &name, t[1].span);
        r.error(d);
        return None;
    };
    let a = r.amount(&t[3..], line)?;
    let wanted = r.facts.contracts[contract].inputs[input].unit;
    let Some(amount) = a.value.filter(|_| !a.maybe) else {
        r.error(Diagnostic::error(Code::Input, "an input is given its value, not solved or pending").at(r.file, t[3].span, "this amount").help(format!("`{GIVEN}`: `-> water = 155.00 USD`")));
        return None;
    };
    if a.unit != wanted {
        let (found, counted) = (r.facts.unit_name(a.unit).to_owned(), r.facts.unit_name(wanted).to_owned());
        let d = Diagnostic::error(Code::Input, format!("`{name}` is counted in {counted}, and this is {found}")).at(r.file, t[4].span, format!("not {counted}"))
            .choice(format!("write it in {counted}"), vec![Edit { file: r.file, span: t[4].span, text: counted }]);
        r.error(d);
        return None;
    }
    r.ends("an input", &t[3 + a.used..], GIVEN).then(|| Given { input, amount, at: r.at(line.span) })
}

/// A contract has no input of this name: the nearest it does have, and which those are.
fn no_input(facts: &Facts, file: u32, c: &Contract, name: &str, span: Span) -> Diagnostic {
    let mut d = Diagnostic::error(Code::Input, format!("`{}` declares no input called `{name}`", c.name)).at(file, span, "not an input of this contract");
    let known: Vec<&str> = c.inputs.iter().map(|i| i.name.as_str()).collect();
    for near in nearest(name, known.iter().copied()) {
        d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file, span, text: near.to_owned() }]);
    }
    if known.is_empty() {
        let unit = facts.unit_name(facts.base);
        d.help(format!("declare it in the contract, above the lines that use it: `input {name} {unit}`"))
    } else {
        d.help(format!("the inputs of `{}` are {}", c.name, known.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")))
    }
}
