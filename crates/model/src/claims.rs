//! Claims: what one side owes the other, before any money moves.
//!
//! ```text
//! 2025-03-01 ben owes me 1_050.00 USD #rent ^rent-2025-03 due 2025-03-08
//! 2025-03-12 me owes ben 29.47 USD #utilities ^power-2025-03 due 2025-04-11
//! 2025-03-05 checking <- ben 1_050.00 USD ^rent-2025-03
//! ```
//!
//! A claim moves no money, so it is not a flow: it is the evidence a flow is due. A payment between the owner and the
//! party settles the party's open claims, chosen by narrowing (`axiom_core::narrow`): those carrying the payment's
//! code, if any do; of those, the one whose open amount is exactly the payment, if one is; and of what is left, the
//! oldest first. A payment takes the purpose of what it settles, unless its line says its own, so a roommate's share
//! of the rent arrives `#rent` and takes it off the owner's, and the asset a claim is `of` (a roofer's bill for the
//! house); a payment settling claims of two purposes, or of two assets, is two flows.
//!
//! An entity the owner owns (`entity studio : sole-proprietorship` with `owner me`) is the owner's side of a claim: what a
//! client owes the studio is owed to the owner, settled by what the client pays, and what the studio owes is the owner's
//! to pay. Claims are made against the owner's pocket (`Book::pocket`), so everything after this reads one owner.
//!
//! A deposit the owner holds for a party is a claim of the party's on the place it is held in. The owner may keep it
//! (a deposit forfeited for damage): that is written as a release out of that place, `deposit-bank -> rental-bank 350
//! USD for me`, and what is owed back of it falls by what was released.

use axiom_core::{Bits, Cascade, Day, Narrowed, Qty, Step, par};
use axiom_engine::{Flows, Modality, Place, Purpose, Row, Unit};
use axiom_syntax::{Code, Diagnostic};

use crate::{At, Facts, Line, Lines, ME};

#[derive(Clone, Debug)]
pub struct Claim {
    pub day: Day,
    pub debtor: Place,
    pub creditor: Place,
    pub unit: Unit,
    pub amount: Qty,
    pub purpose: Purpose,
    /// `#improvement of house`: the asset what pays it is for.
    pub of: Option<Place>,
    pub code: Option<u32>,
    pub due: Option<Day>,
    /// The owner's place the money it is owed back from is held in (a deposit): a release out of it `for me` forfeits
    /// what is owed.
    pub held: Option<Place>,
    pub at: At,
    /// What paid it: when, how much, and the line.
    pub settled: Vec<(Day, Qty, At)>,
    /// `^code waived`: what was forgiven, when, and the line.
    pub waived: Option<(Day, Qty, At)>,
}

impl Claim {
    /// What is still owed at the end of a day: nothing before the claim was made.
    pub fn open(&self, on: Day) -> Qty {
        if on < self.day {
            return Qty::ZERO;
        }
        let paid: Qty = self.settled.iter().filter(|(d, _, _)| *d <= on).map(|(_, q, _)| *q).sum();
        let waived = self.waived.filter(|(d, _, _)| *d <= on).map_or(Qty::ZERO, |(_, q, _)| q);
        self.amount - paid - waived
    }

    /// The party: whichever side is not the owner.
    pub fn party(&self, facts: &Facts) -> Place {
        if facts.owned(self.debtor) { self.creditor } else { self.debtor }
    }

    /// Whether the owner is owed (a receivable) rather than owing.
    pub fn owed_to_owner(&self, facts: &Facts) -> bool {
        facts.owned(self.creditor)
    }
}

/// `^code waived "reason"`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Waiver {
    pub code: u32,
    pub day: Day,
    pub at: At,
}

/// `me owes tenant-a = 2_400 USD`: what a statement says is owed between the owner and a party at a day's end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ClaimAssert {
    pub day: Day,
    pub debtor: Place,
    pub creditor: Place,
    pub unit: Unit,
    pub amount: Qty,
    pub at: At,
}

/// Every actual flow between the owner and a party settles the party's open claims; waivers forgive what is left.
/// Runs once amounts are known (holes solved), in day order, and returns the claims as they stand: `codes` are the
/// names of the `^code`s the waivers and lines carry.
pub(crate) fn settle(facts: &Facts, lines: &mut Lines, found: &mut Vec<Diagnostic>, mut claims: Vec<Claim>, waivers: &[Waiver], codes: &[String], rows: &mut Vec<Row<Qty>>) -> Vec<Claim> {
    for c in &mut claims {
        (c.debtor, c.creditor) = (facts.pocket(c.debtor), facts.pocket(c.creditor));
    }
    // The rows in day order that can settle a claim: an actual flow between the owner and a party, or the owner's release
    // of a deposit, found in stretches side by side.
    let in_order = Flows::by_day(rows);
    let workers = par::workers(rows.len());
    let settling = |r: &Row<Qty>| r.modality == Modality::Actual && (facts.owned(r.from) != facts.owned(r.to) || facts.owned(r.from) && r.tie == ME);
    let order: Vec<usize> = par::map_on(workers, &par::split(in_order.len(), workers), |stretch| in_order[stretch.clone()].iter().map(|&i| i as usize).filter(|&i| settling(&rows[i])).collect::<Vec<_>>()).concat();
    let mut waivers = waivers.to_vec();
    waivers.sort_by_key(|w| w.day);
    let mut next_waiver = 0;
    for i in order {
        while next_waiver < waivers.len() && waivers[next_waiver].day < rows[i].day {
            waive(found, codes, &mut claims, waivers[next_waiver]);
            next_waiver += 1;
        }
        let r = rows[i];
        let (party, paying_owner) = match (facts.owned(r.from), facts.owned(r.to)) {
            (false, true) => (r.from, true),
            (true, false) => (r.to, false),
            (true, true) if r.tie == ME => {
                forfeit(&mut claims, &r, lines[Lines::id(r.source)].at);
                continue;
            }
            _ => continue,
        };
        let open = |c: &Claim| c.unit == r.unit && c.day <= r.day && c.open(r.day).0 > 0 && if paying_owner { c.debtor == party } else { c.creditor == party };
        if !claims.iter().any(open) {
            continue;
        }
        let line = lines[Lines::id(r.source)];
        let candidates = Bits::from_fn(claims.len(), |c| open(&claims[c]));
        let coded = line.code.map(|code| Bits::from_fn(claims.len(), |c| claims[c].code == Some(code)));
        let exact = Bits::from_fn(claims.len(), |c| claims[c].open(r.day) == r.amount);
        let chosen: Vec<usize> = match Cascade::new(candidates).run([coded.as_ref().map(Step::Prefer), Some(Step::Prefer(&exact))]) {
            Narrowed::One { candidate, .. } => vec![candidate],
            // Several are left: the oldest first, each paid in full before the next.
            Narrowed::Many(left) => left.iter().collect(),
            Narrowed::None { .. } => continue,
        };
        let mut left = r.amount;
        let mut parts: Vec<(Purpose, Option<Place>, Qty)> = Vec::new();
        for c in chosen {
            if left.is_zero() {
                break;
            }
            let take = claims[c].open(r.day).min(left);
            claims[c].settled.push((r.day, take, line.at));
            left -= take;
            // A claim of no purpose leaves the payment its own.
            let purpose = if claims[c].purpose.0 == 0 { r.purpose } else { claims[c].purpose };
            let of = claims[c].of.or(line.of);
            match parts.iter_mut().find(|(p, o, _)| (*p, *o) == (purpose, of)) {
                Some((_, _, q)) => *q += take,
                None => parts.push((purpose, of, take)),
            }
        }
        if line.said_purpose || parts.is_empty() {
            continue;
        }
        // One flow for each purpose it settled; what it paid beyond them keeps what it was for.
        if !left.is_zero() {
            match parts.iter_mut().find(|(p, o, _)| (*p, *o) == (r.purpose, line.of)) {
                Some((_, _, q)) => *q += left,
                None => parts.push((r.purpose, line.of, left)),
            }
        }
        // A part of another asset than the line's is a line of its own, so the asset is a fact of the row's line.
        let mut flows = parts.into_iter().map(|(purpose, of, amount)| {
            let source = if of == line.of { r.source } else { lines.add(Line { of, ..line }).raw() };
            Row { purpose, amount, source, ..r }
        });
        rows[i] = flows.next().expect("a payment settled something");
        rows.extend(flows);
    }
    for w in &waivers[next_waiver..] {
        waive(found, codes, &mut claims, *w);
    }
    claims
}

/// A release `for me` out of the place a deposit is held in: the owner keeps that much, and owes that much less back.
/// Of the deposits held there, the one the release is exactly, else the oldest, is forfeited first.
fn forfeit(claims: &mut [Claim], r: &Row<Qty>, at: At) {
    let held = Bits::from_fn(claims.len(), |c| claims[c].held == Some(r.from) && claims[c].unit == r.unit && claims[c].day <= r.day && claims[c].open(r.day).0 > 0);
    let exact = Bits::from_fn(claims.len(), |c| claims[c].open(r.day) == r.amount);
    let chosen: Vec<usize> = match Cascade::new(held).run([Some(Step::Prefer(&exact))]) {
        Narrowed::One { candidate, .. } => vec![candidate],
        Narrowed::Many(left) => left.iter().collect(),
        Narrowed::None { .. } => return,
    };
    let mut left = r.amount;
    for c in chosen {
        if left.is_zero() {
            break;
        }
        let take = claims[c].open(r.day).min(left);
        claims[c].settled.push((r.day, take, at));
        left -= take;
    }
}

fn waive(found: &mut Vec<Diagnostic>, codes: &[String], claims: &mut [Claim], w: Waiver) {
    let mut any = false;
    for c in claims.iter_mut().filter(|c| c.code == Some(w.code) && c.day <= w.day) {
        let left = c.open(w.day);
        if left.0 > 0 {
            c.waived = Some((w.day, left, w.at));
            any = true;
        }
    }
    if !any {
        let code = &codes[w.code as usize];
        let d = Diagnostic::error(Code::Waive, format!("nothing of `^{code}` is owed on {} to waive", w.day)).at(w.at.file, w.at.span, "waived here").help("a claim is written `DAY PARTY owes me AMOUNT UNIT ^code`; only what is owed is waived");
        found.push(d);
    }
}

/// Statements of what is owed between the owner and a party: `me owes tenant-a = 2_400 USD`.
pub(crate) fn check(facts: &Facts, found: &mut Vec<Diagnostic>, claims: &[Claim], statements: &[ClaimAssert]) {
    for a in statements {
        let (debtor, creditor) = (facts.pocket(a.debtor), facts.pocket(a.creditor));
        let between = |c: &&Claim| c.debtor == debtor && c.creditor == creditor && c.unit == a.unit;
        let open: Qty = claims.iter().filter(between).map(|c| c.open(a.day)).sum();
        if open == a.amount {
            continue;
        }
        let (debtor, creditor) = (facts.place_name(a.debtor), facts.place_name(a.creditor));
        let mut d = Diagnostic::error(Code::Statement, format!("{debtor} owes {creditor} {} at the end of {} by the books, and the statement says {}", facts.show(open, a.unit), a.day, facts.show(a.amount, a.unit))).at(a.at.file, a.at.span, "this statement");
        for c in claims.iter().filter(between).filter(|c| !c.open(a.day).is_zero()).take(3) {
            d = d.with(c.at.file, c.at.span, format!("{} open", facts.show(c.open(a.day), c.unit)));
        }
        found.push(d);
    }
}
