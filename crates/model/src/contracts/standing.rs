//! `buy`: a standing order, a term that spends cash on a commodity.
//!
//! ```text
//! contract vti-monthly with fidelity
//!   buy VTI for 500 USD monthly on 20 from chase/checking
//!
//! 2026-01-20 vti-monthly 1.620 VTI
//! ```
//!
//! Each occurrence is a purchase: the cash leaves the place the term names for the market, and the units arrive from it
//! in the account the party holds them in, which is the party's own account of the `brokerage` kind, or the account the
//! contract's party names (`with fidelity/brokerage`). The line that keeps an occurrence says how many units the cash
//! bought; the two imply the price, and the units are a lot that cost the cash. An occurrence still to come buys at the
//! last price.

use axiom_core::{Bits, Cascade, Day, Narrowed, Qty, Ratio};
use axiom_engine::{Place, Unit};
use axiom_syntax::{Code, Diagnostic, Edit, Line as Syntax, Span, Token};

use super::{Contract, Term};
use crate::declare::{Noun, unknown};
use crate::journal::Kept;
use crate::lower::Lowering;
use crate::reader::Reader;
use crate::{Facts, Known, Particle, Price, convert};

const FORM: &str = "buy COMMODITY for AMOUNT UNIT CADENCE [on DAYS] from PLACE";

/// `buy VTI`: the commodity a term buys, and the account of the party it arrives in.
#[derive(Clone, Copy, Debug)]
pub struct Buy {
    pub unit: Unit,
    pub into: Place,
}

/// What the start of a `buy` term says: what it buys, the cash it spends, and how many of the line's tokens that took.
pub(super) struct Order {
    pub buy: Buy,
    pub cash: Qty,
    pub unit: Unit,
    pub used: usize,
}

/// `buy COMMODITY for AMOUNT UNIT`, the start of the term line whose tokens are `t`.
pub(super) fn order(r: &mut Reader<'_, '_>, c: &Contract, line: &Syntax, t: &[Token]) -> Option<Order> {
    let Some(&name) = t.get(1) else {
        r.error(Diagnostic::error(Code::Buy, "buy what?").at(r.file, t[0].span, "a commodity goes after this").help(format!("`{FORM}`")));
        return None;
    };
    let text = r.text(name).to_owned();
    let Some(bought) = r.facts.unit(&text) else {
        let d = unknown(r.facts, Noun::Commodity, &text, r.at(name.span), r.facts.units.iter().map(|u| u.name.as_str()));
        r.error(d);
        return None;
    };
    if !r.facts.holds_lots(bought) {
        let d = Diagnostic::error(Code::Buy, format!("`{text}` is not held as lots, and a standing order buys lots")).at(r.file, name.span, "the base currency and the currencies are spent at their face");
        r.error(d);
        return None;
    }
    if t.get(2).is_none_or(|k| !r.is(*k, Particle::For)) {
        let at = t.get(2).map_or(Span { start: line.span.end, end: line.span.end }, |k| k.span);
        r.error(Diagnostic::error(Code::Buy, format!("buy {text} for how much?")).at(r.file, at, "`for AMOUNT UNIT` goes here").help(format!("`{FORM}`")));
        return None;
    }
    let a = r.amount(&t[3..], line)?;
    let Some(cash) = a.value.filter(|q| q.0 > 0 && !a.maybe) else {
        r.error(Diagnostic::error(Code::Buy, "a standing order spends a known amount above nothing").at(r.file, t[3].span, "this amount").help(format!("`{FORM}`")));
        return None;
    };
    if a.unit != r.facts.base {
        let base = r.facts.unit_name(r.facts.base).to_owned();
        let d = Diagnostic::error(Code::Buy, format!("a standing order spends the base currency, {base}")).at(r.file, t[4].span, format!("not {base}")).choice(format!("spend {base}"), vec![Edit { file: r.file, span: t[4].span, text: base }]);
        r.error(d);
        return None;
    }
    let into = held_by_party(r, c, name, bought)?;
    Some(Order { buy: Buy { unit: bought, into }, cash, unit: a.unit, used: 3 + a.used })
}

/// The account the units arrive in: the party itself when it is an account (`with fidelity/brokerage`), else the one
/// account of the `brokerage` kind it holds, which narrowing leaves or says it cannot. `name` is the commodity, where it
/// is written.
fn held_by_party(r: &mut Reader<'_, '_>, c: &Contract, name: Token, bought: Unit) -> Option<Place> {
    if r.facts.owned(c.party) {
        return Some(c.party);
    }
    let facts = r.facts;
    let accounts = Bits::from_fn(facts.places.len(), |p| facts.places[p].at == Some(c.party) && facts.is(Place(p as u32), Known::Brokerage));
    let (party, unit) = (facts.place_name(c.party), facts.unit_name(bought));
    let d = match Cascade::new(accounts).run([]) {
        Narrowed::One { candidate, .. } => return Some(Place(candidate as u32)),
        Narrowed::None { .. } => Diagnostic::error(Code::Buy, format!("`{party}` holds no brokerage account to buy {unit} into")).at(r.file, name.span, "arrives in no account")
            .help(format!("give `{party}` an account of the brokerage kind, `  brokerage : brokerage`, or name the account the contract is with: `contract {} with {party}/ACCOUNT`", c.name)),
        Narrowed::Many(left) => {
            let mut d = Diagnostic::error(Code::Buy, format!("`{party}` holds {} brokerage accounts: which does {unit} arrive in?", left.count())).at(r.file, name.span, "arrives in one of them").with(c.party_at.file, c.party_at.span, "the party");
            for account in left.iter() {
                let path = format!("{party}/{}", facts.places[account].name);
                d = d.choice(format!("buy into `{path}`"), vec![Edit { file: c.party_at.file, span: c.party_at.span, text: path }]);
            }
            d
        }
    };
    r.error(d);
    None
}

/// The units a kept occurrence bought, as its line says them; said if it does not.
pub(crate) fn bought(lw: &mut Lowering<'_>, c: &Contract, buy: &Buy, k: &Kept) -> Option<Qty> {
    let (name, unit) = (&c.name, lw.facts.unit_name(buy.unit));
    let wrong = match k.amount {
        Some((units, found)) if found == buy.unit && units.0 > 0 => return Some(units),
        Some((_, found)) if found != buy.unit => Diagnostic::error(Code::Buy, format!("`{name}` buys {unit}, and this is {}", lw.facts.unit_name(found))).at(k.at.file, k.at.span, format!("not {unit}")),
        Some(_) => Diagnostic::error(Code::Buy, format!("`{name}` buys {unit}, and this says none of it")).at(k.at.file, k.at.span, "no units"),
        None => Diagnostic::error(Code::Buy, format!("`{name}` buys {unit}, and this occurrence does not say how many")).at(k.at.file, k.at.span, "no units"),
    };
    let d = wrong.help(format!("say the units the cash bought: `{} {name} UNITS {unit}`", k.day));
    lw.found.push(d);
    None
}

/// The units a planned occurrence of `term` buys: its cash at the last price by the day the books end (`frontier`). Said
/// if the commodity has no price yet, and then nothing is bought.
pub(crate) fn planned(lw: &mut Lowering<'_>, frontier: Day, c: &Contract, term: &Term, buy: &Buy) -> Option<Qty> {
    let facts = lw.facts;
    let Some(per) = Price::on(lw.prices, buy.unit, term.unit, frontier) else {
        let (unit, quote) = (facts.unit_name(buy.unit), facts.unit_name(term.unit));
        let d = Diagnostic::error(Code::Price, format!("{unit} has no price in {quote} by {frontier}, so what `{}` will buy is unknown", c.name))
            .at(term.at.file, term.at.span, format!("buys {unit} at the last price"))
            .help(format!("price it on or before {frontier}: `{frontier} {unit} = PRICE {quote}`"));
        lw.found.push(d);
        return None;
    };
    let units = Ratio::new(per.den, per.num).expect("a price is above nothing");
    Some(convert(term.amount, facts.scale(term.unit), units, facts.scale(buy.unit)))
}

/// What one unit cost when `cash` of `quote` bought `units` of a commodity: the price the two imply.
pub(crate) fn implied(facts: &Facts, cash: Qty, quote: Unit, units: Qty, unit: Unit) -> Option<Ratio> {
    let num = cash.0 as i128 * 10i128.pow(facts.scale(unit) as u32);
    let den = units.0 as i128 * 10i128.pow(facts.scale(quote) as u32);
    Ratio::new(i64::try_from(num).ok()?, i64::try_from(den).ok()?)
}
