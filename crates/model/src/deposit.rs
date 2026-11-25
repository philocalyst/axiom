//! `deposit`: money held for a contract and owed back.
//!
//! ```text
//! contract rent-a with tenant-a
//!   2_400 USD monthly on 1 into rental-bank #rent of house
//!   deposit 2_400 USD into deposit-bank due 2025-09-30
//! ```
//!
//! With the contract's first occurrence the party pays the deposit into the holding it names (the term's own place if
//! it names none), and the one who holds it owes it back: a claim, due on the day the deposit says or when the
//! contract ends. While it is held it is the party's, not the owner's to spend, so the money is tied to them. A contract
//! the owner pays (`from`) is the other way round: the owner puts the deposit up, and the party owes it back. The
//! deposit is paid with the contract's first occurrence, so it is held where the first term's place says.

use axiom_core::{Day, Id, Qty};
use axiom_engine::{Modality, Place, Row, Unit};
use axiom_syntax::{Code, Diagnostic, Line as Syntax, Token, Vocabulary};

use crate::claims::Claim;
use crate::contracts::{Contract, Term};
use crate::dues::holding;
use crate::lower::{Lowered, Lowering};
use crate::reader::Reader;
use crate::{At, Facts, Line, ME, Particle};

const FORM: &str = "deposit AMOUNT UNIT [into PLACE] [due DAY]";

#[derive(Clone, Copy, Debug)]
pub struct Deposit {
    pub amount: Qty,
    pub unit: Unit,
    /// `into deposit-bank`: where it is held; the term's place if the line names none.
    pub into: Option<Place>,
    /// `due 2025-09-30`: when it is owed back; the day the contract ends if the line names none.
    pub due: Option<Day>,
    pub at: At,
}

/// `deposit AMOUNT UNIT [into PLACE] [due DAY]`, the line whose tokens are `t`.
pub(crate) fn read(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token]) -> Option<Deposit> {
    let a = r.amount(&t[1..], line)?;
    let amount = a.value.filter(|q| q.0 > 0).or_else(|| {
        r.error(Diagnostic::error(Code::Deposit, "a deposit is a known, positive amount").at(r.file, t[1].span, "this amount").help(format!("`{FORM}`")));
        None
    })?;
    let (mut into, mut due) = (None, None);
    let mut i = 1 + a.used;
    while let Some(&k) = t.get(i) {
        let word = r.text(k).to_owned();
        let clause = Particle::of(&word).filter(|p| matches!(p, Particle::Into | Particle::Due));
        let Some(&value) = t.get(i + 1).filter(|_| clause.is_some()) else {
            let d = match clause {
                Some(_) => Diagnostic::error(Code::Deposit, format!("`{word}` what?")).at(r.file, k.span, "a value goes after this"),
                None => Diagnostic::error(Code::Syntax, format!("`{word}` is not read after a deposit")).at(r.file, k.span, "not read"),
            };
            r.error(d.help(format!("`{FORM}`")));
            return None;
        };
        match clause {
            Some(Particle::Into) => into = Some(r.place(value)?),
            _ => due = Some(r.day(value)?),
        }
        i += 2;
    }
    Some(Deposit { amount, unit: a.unit, into, due, at: r.at(line.span) })
}

impl Deposit {
    /// Where it is held.
    fn held(&self, term: &Term) -> Place {
        self.into.unwrap_or(term.place)
    }

    /// The day it is owed back: its own, else the day the contract ends (`until`).
    pub(crate) fn owed_on(&self, until: Option<Day>) -> Option<Day> {
        self.due.or(until)
    }
}

/// The deposit paid in with an occurrence on `day`: the cash between the party and the holding, tied to the party while
/// it is held. Returns the line it is of, which is its own: a deposit is not what the occurrence is about.
pub(crate) fn pay_in(lw: &mut Lowering<'_>, out: &mut Lowered, c: &Contract, d: &Deposit, day: Day, modality: Modality) -> Id<Line> {
    let term = &c.terms[0];
    let held = holding(lw.facts, d.held(term)).0;
    let (from, to, tie) = if term.pays { (held, c.party, Place::NONE) } else { (c.party, held, c.party) };
    let purpose = lw.facts.purpose("transfer").expect("transfer is a root purpose");
    let line = lw.lines.add(Line { said_purpose: true, ..Line::new(d.at) });
    out.rows.push(Row { day, from, to, unit: d.unit, purpose, modality, amount: d.amount, tie, source: line.raw() });
    line
}

/// What is owed back for a deposit paid in on `day`: the claim of whoever holds it, due when the deposit says, or when
/// the contract ends (`until`).
pub(crate) fn owed_back(facts: &Facts, c: &Contract, until: Option<Day>, d: &Deposit, day: Day) -> Claim {
    let term = &c.terms[0];
    let (debtor, creditor) = if term.pays { (c.party, ME) } else { (ME, c.party) };
    let purpose = facts.purpose("transfer").expect("transfer is a root purpose");
    let due = d.owed_on(until).expect("a deposit's due day was checked when the contract was read");
    let held = (!term.pays).then(|| holding(facts, d.held(term)).0);
    Claim { day, debtor, creditor, unit: d.unit, amount: d.amount, purpose, of: None, code: None, due: Some(due), held, at: d.at, settled: Vec::new(), waived: None }
}

/// The return of a deposit still to be paid in, planned for its due day or the day after the books end.
pub(crate) fn plan_return(lw: &Lowering<'_>, out: &mut Lowered, c: &Contract, until: Option<Day>, d: &Deposit, after: Day, line: Id<Line>) {
    let term = &c.terms[0];
    let held = holding(lw.facts, d.held(term)).0;
    let (from, to) = if term.pays { (c.party, held) } else { (held, c.party) };
    let purpose = lw.facts.purpose("transfer").expect("transfer is a root purpose");
    let due = d.owed_on(until).expect("a deposit's due day was checked when the contract was read").max(after);
    out.rows.push(Row { day: due, from, to, unit: d.unit, purpose, modality: Modality::Planned, amount: d.amount, tie: Place::NONE, source: line.raw() });
}
