//! What is promised, kept, and still owed.
//!
//! A dated line naming a contract (`01 apartment-rent`) keeps one of its due days, chosen by narrowing (DESIGN §2.4):
//! the one due that very day, else the oldest still open before it (paid late), else the nearest coming (paid early).
//! The flow it posts is the term's, legs and all, and what the term `also` moves; a term written `about` says its amount
//! on each occurrence, or, kept without one, is a hole the statements around it solve. The legs written under the line
//! are its own, in place of the term's; the part of the flow the contract shares is a row of its own, and the inputs
//! the line gives add what the term's `+` lines say (`contracts::shares`, `contracts::inputs`). A standing order's
//! occurrence is a purchase of the units the line says (`contracts::standing`). A line may forgive the due day instead
//! (`03 figma waived "a month free"`): kept at nothing, so neither late nor owed.
//!
//! A loan's term has no amount: each due day pays what the loan's schedule says it does, in interest and in principal
//! (`loans`). The line on the day the loan was made is the loan itself, the principal arriving where it is paid from.
//! A loan made before the books begin opens owing what its terms say is owed then.
//!
//! The contract stays as it was declared. What the dated lines make of it (how far it reaches, which due days they
//! kept, a loan's payments) is its [`Unfold`], made beside it.
//!
//! When the books end, every promise still open (a contract's due day no line kept, a claim not paid) is planned for
//! the forecast, on its day or the day after the books end if that has passed, and one past due, and past its grace, is
//! said.

use std::collections::{HashMap, HashSet};
use std::ops::Index;

use axiom_core::{Bits, Cascade, Day, Id, Narrowed, Qty, Schedule, Step, par};
use axiom_engine::{Modality, Place, Purpose, Row};
use axiom_syntax::{Code, Diagnostic, Edit, Span};

use crate::claims::Claim;
use crate::contracts::inputs::Given;
use crate::contracts::{Buy, Contract, Occurrence, Term, covered_until, shares, standing};
use crate::deposit;
use crate::journal::{Journal, Keeping, Kept, Leg};
use crate::loans::{self, Loan, Payment, Payments, Said};
use crate::lower::{Hole, Lowered, Lowering, carve};
use crate::reader::month_of;
use crate::{Acquisition, Assert, At, Facts, Line, Lines, MARKET, OPENING, Price, State, TermId};

/// How far past the books' end the forecast's planned occurrences reach.
pub const HORIZON_DAYS: i32 = 730;

/// What the dated lines make of a term: the schedule its due days follow, once its anchor is known (the contract's
/// `from`, else its first kept occurrence), and the due days kept.
#[derive(Clone, Debug, Default)]
pub struct Roll {
    pub schedule: Option<Schedule>,
    kept: Vec<Keep>,
}

/// A due day a line kept: the day it was due, the day the line is dated, the line, and how it kept it.
#[derive(Clone, Copy, Debug)]
struct Keep {
    due: Day,
    day: Day,
    line: Id<Line>,
    keeping: Keeping,
}

/// What the dated lines make of a contract, beside the contract as declared: the last day its occurrences are due (its
/// `until`, or the day a line said it ends), a loan's payments, and what became of each term.
#[derive(Clone, Debug)]
pub struct Unfold {
    pub until: Option<Day>,
    /// Every payment of the contract's loan, with what the book says of the loan in it; none for a contract of no loan.
    pub payments: Option<Payments>,
    /// By term.
    pub terms: Vec<Roll>,
}

impl Unfold {
    /// Whether the contract still owes something on `due`: it has not ended, and a loan has not been paid off.
    pub(crate) fn owes_on(&self, due: Day) -> bool {
        self.until.is_none_or(|until| due <= until) && self.payments.as_ref().is_none_or(|paid| paid.on(due).is_some())
    }
}

/// The [`Unfold`] of every contract, by the contract's id.
#[derive(Clone, Debug, Default)]
pub struct Unfolds(Vec<Unfold>);

impl Index<Id<Contract>> for Unfolds {
    type Output = Unfold;

    fn index(&self, contract: Id<Contract>) -> &Unfold {
        &self.0[contract.index()]
    }
}

/// What the books say once they end, that the promises still open are planned from.
pub(crate) struct Ending<'a> {
    /// The latest day an actual flow or a statement is dated.
    pub frontier: Day,
    pub unfolds: &'a Unfolds,
    pub claims: &'a [Claim],
    pub asserts: &'a [Assert],
    pub codes: &'a [String],
}

/// What an occurrence moves.
#[derive(Clone, Copy)]
enum Owing {
    /// The term's amount, or the amount a line says; none is a hole the statements around it solve.
    Amount(Option<Qty>),
    /// A loan's payment that day.
    Loan(Payment),
    /// The units a standing order's cash bought; none when they are not known (a commodity with no price), and then
    /// nothing is bought.
    Bought(Option<Qty>),
}

impl Owing {
    /// What it is worth: a loan's payment, or the term's amount, which is the cash a standing order spends.
    fn worth(self, term: &Term) -> Qty {
        match self {
            Owing::Loan(payment) => payment.total(),
            Owing::Amount(_) | Owing::Bought(_) => term.amount,
        }
    }
}

/// One occurrence of a term to post: on `day`, as `modality`, of the written `line`, with the `legs` that carve it and the
/// inputs it was `given`.
#[derive(Clone, Copy)]
struct Posting<'a> {
    c: &'a Contract,
    term: &'a Term,
    day: Day,
    modality: Modality,
    line: Id<Line>,
    legs: &'a [Leg],
    given: &'a [Given],
}

/// Where a place's money is paid from and what it is tied to: an envelope is paid from where its money sits.
pub(crate) fn holding(facts: &Facts, place: Place) -> (Place, Place) {
    match facts.places[place.0 as usize].via {
        Some(via) => (via, place),
        None => (place, Place::NONE),
    }
}

fn modality(keeping: Keeping) -> Modality {
    if keeping == Keeping::Pending { Modality::Maybe } else { Modality::Actual }
}

/// Posts every kept occurrence, matched to the due day it keeps.
pub(crate) fn keep(lw: &mut Lowering<'_>, j: &Journal, out: &mut Lowered) -> Unfolds {
    let facts = lw.facts;
    let mut unfolds = Vec::with_capacity(facts.contracts.len());
    for (ci, c) in facts.contracts.iter() {
        let mut mine: Vec<&Kept> = j.occurrences.iter().filter(|k| k.contract == ci).collect();
        mine.sort_by_key(|k| (k.day, k.at.file, k.at.span.start));
        let until = j.reaches.iter().filter(|x| x.contract == ci).max_by_key(|x| (x.said, x.at.file, x.at.span.start)).map(|x| x.until).or(c.until);
        let mut unfold = Unfold { until, payments: c.loan.as_ref().map(|_| Payments::default()), terms: vec![Roll::default(); c.terms.len()] };
        if c.terms.len() > 1
            && let Some(k) = mine.iter().find(|k| k.amount.is_some() || k.legs.is_some())
        {
            let what = if k.amount.is_some() { "an amount" } else { "legs" };
            let d = Diagnostic::error(Code::Contract, format!("`{}` has {} terms: which does this keep?", c.name, c.terms.len())).at(k.at.file, k.at.span, format!("{what} for one of them"));
            lw.found.push(d.help("give a term that varies a contract of its own"));
        } else {
            keep_contract(lw, out, j, (ci, c), &mut unfold, &mine);
        }
        unfolds.push(unfold);
    }
    Unfolds(unfolds)
}

fn keep_contract(lw: &mut Lowering<'_>, out: &mut Lowered, j: &Journal, (ci, c): (Id<Contract>, &Contract), unfold: &mut Unfold, mine: &[&Kept]) {
    let first = mine.first().map(|k| k.day);
    for ti in 0..c.terms.len() {
        let anchor = c.from.or_else(|| c.loan.as_ref().map(|loan| loan.anchor(&c.terms[ti])));
        unfold.terms[ti].schedule = schedule_of(&c.terms[ti], anchor, first);
        let Some(schedule) = unfold.terms[ti].schedule else { continue };
        if c.loan.is_some() {
            lend(lw, out, j, (ci, c), unfold, &schedule, mine);
        }
        for k in mine {
            keep_one(lw, out, c, unfold, ti, &schedule, k);
        }
        if ti == 0 {
            owed_from_before(lw, out, c, unfold, &schedule);
        }
    }
}

/// A deposit paid in before the books began is owed back from the day they begin, unless a line of theirs brought it.
fn owed_from_before(lw: &Lowering<'_>, out: &mut Lowered, c: &Contract, unfold: &Unfold, schedule: &Schedule) {
    let Some(deposit) = c.deposit else { return };
    let first = schedule.between(schedule.anchor, unfold.until.unwrap_or(Day::MAX)).next();
    if first.is_some_and(|first| first < lw.begins && !unfold.terms[0].kept.iter().any(|k| k.due == first)) {
        out.claims.push(deposit::owed_back(lw.facts, c, unfold.until, &deposit, lw.begins));
    }
}

/// Works out a loan's schedule from what the book says of it: the lender's rates, and principal paid into its debt
/// beyond the payments. A loan made before the books begin, that nothing in them opens or makes, opens owing what the
/// schedule says is owed on the day they begin.
fn lend(lw: &mut Lowering<'_>, out: &mut Lowered, j: &Journal, (ci, c): (Id<Contract>, &Contract), unfold: &mut Unfold, schedule: &Schedule, mine: &[&Kept]) {
    let Some(loan) = c.loan.as_ref() else { return };
    let said = Said {
        rates: j.rates.iter().filter(|x| x.contract == ci).map(|x| (x.day, x.rate)).collect(),
        prepaid: out.rows.iter().filter(|r| r.modality == Modality::Actual && r.to == loan.debt && r.from != loan.debt && r.from != OPENING && r.unit == loan.unit).map(|r| (r.day, r.amount)).collect(),
    };
    let payments = loan.amortize(schedule.between(schedule.anchor, unfold.until.unwrap_or(Day::MAX)), &said);
    let named = j.openings.iter().any(|o| o.place == loan.debt) || mine.iter().any(|k| k.day == loan.on);
    let first = lw.begins;
    let owed = loan.owed_before(&payments, first);
    unfold.payments = Some(payments);
    if named || loan.on >= first || owed.is_zero() {
        return;
    }
    let line = lw.lines.add(Line::new(loan.at));
    out.rows.push(Row { day: first, from: OPENING, to: loan.debt, unit: loan.unit, purpose: Purpose(0), modality: Modality::Actual, amount: -owed, tie: Place::NONE, source: line.raw() });
    lw.found.push(loans::opening_note(lw.facts, loan, &c.name, owed, first));
}

/// One line that keeps a contract's term.
fn keep_one(lw: &mut Lowering<'_>, out: &mut Lowered, c: &Contract, unfold: &mut Unfold, ti: usize, schedule: &Schedule, k: &Kept) {
    if let Some(loan) = c.loan.as_ref().filter(|l| l.on == k.day) {
        return originate(lw, out, c, loan, k);
    }
    if let Some(from) = c.from
        && k.day < from
    {
        let d = Diagnostic::error(Code::Contract, format!("`{}` is kept on {}, and starts {from}", c.name, k.day)).at(k.at.file, k.at.span, "before it starts").with(c.declared.file, c.declared.span, format!("from {from}"));
        return lw.found.push(d.help("a flow before the contract is written as a flow: `DAY FROM -> TO AMOUNT UNIT`"));
    }
    let term = &c.terms[ti];
    let Some(due) = choose(c, unfold, ti, schedule, k.day) else {
        return lw.found.push(not_due(c, unfold, ti, schedule, (k, lw.lines)));
    };
    if k.keeping == Keeping::Waived {
        if c.loan.is_some() {
            let d = Diagnostic::error(Code::Loan, format!("a payment of `{}` is not waived: what it owes is still owed", c.name)).at(k.at.file, k.at.span, "waived").help(format!("keep it, `{} {}`, if it was paid; a payment skipped is not a line, and is owed until one keeps it", k.day, c.name));
            return lw.found.push(d);
        }
        unfold.terms[ti].kept.push(Keep { due, day: k.day, line: k.line, keeping: k.keeping });
        return;
    }
    let Some(owing) = owing_of(lw, c, unfold, term, k, due) else { return };
    if matches!(owing, Owing::Amount(None)) && !c.shares.is_empty() {
        let d = Diagnostic::error(Code::Share, format!("`{}` is shared, and this occurrence does not say how much it was", c.name)).at(k.at.file, k.at.span, "no amount to share")
            .help(format!("write what it was: `{} {} AMOUNT {}`", k.day, c.name, lw.facts.unit_name(term.unit)));
        return lw.found.push(d);
    }
    if let Some(every) = c.covers {
        lw.lines[k.line].covers = Some((due, covered_until(due, every)));
    }
    lw.lines[k.line].of = term.of;
    let at = Posting { c, term, day: k.day, modality: modality(k.keeping), line: k.line, legs: k.legs.as_deref().unwrap_or(&term.legs), given: &k.given };
    post(lw, out, &at, owing);
    if ti == 0
        && let Some(d) = c.deposit.filter(|_| schedule.between(schedule.anchor, due).next() == Some(due))
    {
        deposit::pay_in(lw, out, c, &d, k.day, at.modality);
        if at.modality == Modality::Actual {
            out.claims.push(deposit::owed_back(lw.facts, c, unfold.until, &d, k.day));
        }
    }
    unfold.terms[ti].kept.push(Keep { due, day: k.day, line: k.line, keeping: k.keeping });
}

/// The line on the day a loan was made: the principal arrives where the loan is paid from.
fn originate(lw: &mut Lowering<'_>, out: &mut Lowered, c: &Contract, loan: &Loan, k: &Kept) {
    let facts = lw.facts;
    if k.amount.is_some() || k.keeping == Keeping::Waived {
        let d = Diagnostic::error(Code::Loan, format!("`{}` was made on {}: this line is the loan, and says no amount", c.name, k.day)).at(k.at.file, k.at.span, "an amount or a waiver").help(format!("`{} {}` borrows the principal the loan says, {}", k.day, c.name, facts.show(loan.principal, loan.unit)));
        return lw.found.push(d);
    }
    let (to, tie) = holding(facts, c.terms[0].place);
    let purpose = facts.inferred_purpose(loan.debt, to);
    out.rows.push(Row { day: k.day, from: loan.debt, to, unit: loan.unit, purpose, modality: modality(k.keeping), amount: loan.principal, tie, source: k.line.raw() });
}

/// The schedule of a term with its anchor: the contract's `from`, else the due day nearest its first kept occurrence.
fn schedule_of(term: &Term, from: Option<Day>, first_kept: Option<Day>) -> Option<Schedule> {
    let at = |anchor| Schedule { every: term.every, on: term.on, anchor };
    if let Some(from) = from {
        return Some(at(from));
    }
    let first = first_kept?;
    if term.on == [None, None] {
        return Some(at(first));
    }
    let provisional = match term.every {
        axiom_core::Every::Months(_) => at(first.add_days(-31).month_start()),
        axiom_core::Every::Days(_) => at(first.add_days(-6)),
    };
    let due = provisional.nearest(first)?;
    Some(match term.every {
        axiom_core::Every::Months(_) => at(due.month_start()),
        axiom_core::Every::Days(_) => at(due),
    })
}

/// Which due day a line kept on `day` keeps: of those still open within the grace after it (a period, if the contract
/// says none) and half a period before it, the one due that day, else those due before (paid late), else those after (paid
/// early); of what is left, the first by day, which is the oldest owed or the nearest coming.
fn choose(c: &Contract, unfold: &Unfold, ti: usize, schedule: &Schedule, day: Day) -> Option<Day> {
    let period = c.terms[ti].every.days();
    let grace = c.grace.unwrap_or(period);
    let dues: Vec<Day> = schedule.between(day.add_days(-grace), day.add_days(period / 2 + 1)).filter(|&d| unfold.owes_on(d)).collect();
    let open = Bits::from_fn(dues.len(), |i| !unfold.terms[ti].kept.iter().any(|k| k.due == dues[i]));
    let that_day = Bits::from_fn(dues.len(), |i| dues[i] == day);
    let late = Bits::from_fn(dues.len(), |i| dues[i] <= day);
    match Cascade::new(open).run([Some(Step::Prefer(&that_day)), Some(Step::Prefer(&late))]) {
        Narrowed::One { candidate, .. } => Some(dues[candidate]),
        Narrowed::Many(left) => left.first().map(|i| dues[i]),
        Narrowed::None { .. } => None,
    }
}

fn not_due(c: &Contract, unfold: &Unfold, ti: usize, schedule: &Schedule, (k, lines): (&Kept, &Lines)) -> Diagnostic {
    let mut d = Diagnostic::error(Code::Contract, format!("nothing of `{}` is due near {}", c.name, k.day)).at(k.at.file, k.at.span, "keeps no occurrence");
    if let Some(due) = schedule.nearest(k.day)
        && let Some(kept) = unfold.terms[ti].kept.iter().find(|kept| kept.due == due)
    {
        let at = lines[kept.line].at;
        d = d.with(at.file, at.span, format!("{due}'s is kept here, on {}", kept.day));
    }
    if let Some(until) = unfold.until
        && k.day > until
    {
        d = d.note_that(format!("it ended {until}"));
    }
    let term = &c.terms[ti];
    d.with(term.at.file, term.at.span, "the schedule").help("a payment outside the schedule is a flow of its own: `DAY FROM -> TO AMOUNT UNIT`")
}

/// What a kept occurrence moves: the units a standing order bought, a loan's payment, or the term's own amount, or, when
/// the term is `about`, the line's.
fn owing_of(lw: &mut Lowering<'_>, c: &Contract, unfold: &Unfold, term: &Term, k: &Kept, due: Day) -> Option<Owing> {
    if let Some(buy) = &term.buys {
        return standing::bought(lw, c, buy, k).map(|units| Owing::Bought(Some(units)));
    }
    if c.loan.is_none() {
        return amount_of(lw, c, term, k).map(Owing::Amount);
    }
    if k.amount.is_some() {
        let d = Diagnostic::error(Code::Loan, format!("`{}` is a loan, and its payment follows from its terms", c.name)).at(k.at.file, k.at.span, "an amount")
            .help(format!("principal paid beyond the payment is a flow into the loan, and the schedule follows it: `{} checking -> {} AMOUNT USD`", k.day, c.name));
        lw.found.push(d);
        return None;
    }
    unfold.payments.as_ref().and_then(|paid| paid.on(due)).map(|p| Owing::Loan(*p))
}

/// What a kept occurrence moves: its own amount when the term is `about`, the term's when it is fixed, and, for an
/// `about` term kept without one, a hole (`Some(None)`). None when the line and the term disagree, which is said.
fn amount_of(lw: &mut Lowering<'_>, c: &Contract, term: &Term, k: &Kept) -> Option<Option<Qty>> {
    let facts = lw.facts;
    match (k.amount, term.about) {
        (Some((_, unit)), _) if unit != term.unit => {
            let d = Diagnostic::error(Code::Contract, format!("`{}` is paid in {}", c.name, facts.unit_name(term.unit))).at(k.at.file, k.at.span, format!("kept in {}", facts.unit_name(unit))).with(term.at.file, term.at.span, "the term");
            lw.found.push(d);
            None
        }
        (Some((amount, _)), about) if about || amount == term.amount => Some(Some(amount)),
        (Some((amount, _)), _) => {
            let d = Diagnostic::error(Code::Contract, format!("`{}` is {}, and this says {}", c.name, facts.show(term.amount, term.unit), facts.show(amount, term.unit)))
                .at(k.at.file, k.at.span, "a different amount")
                .with(term.at.file, term.at.span, "the term")
                .choice("keep the term's amount", vec![Edit { file: k.at.file, span: Span { start: k.name.end, end: k.end }, text: String::new() }])
                .help("if it varies, write the term `about`; if it changed, end the contract with `DAY NAME ends` and write a new one");
            lw.found.push(d);
            None
        }
        (None, true) if term.legs.is_empty() => Some(None),
        (None, true) => {
            let d = Diagnostic::error(Code::Contract, format!("`{}` varies, and this occurrence does not say how much", c.name))
                .at(k.at.file, k.at.span, format!("about {}", facts.show(term.amount, term.unit)))
                .choice("write what it was", vec![Edit { file: k.at.file, span: Span { start: k.name.end, end: k.name.end }, text: format!(" {}", facts.show(term.amount, term.unit)) }]);
            lw.found.push(d);
            None
        }
        (None, false) => Some(Some(term.amount)),
    }
}

/// The flows an occurrence of a term makes, the part of them that is shared, what the term adds for the inputs the
/// occurrence gave, and then what the term `also` moves; an amount of none is a hole the statements solve, which moves
/// nothing besides.
fn post(lw: &mut Lowering<'_>, out: &mut Lowered, at: &Posting<'_>, owing: Owing) {
    let (c, term) = (at.c, at.term);
    let (from, to) = if term.pays { (term.place, c.party) } else { (c.party, term.place) };
    let (from, tie) = holding(lw.facts, from);
    let start = out.rows.len();
    let gross = match owing {
        Owing::Amount(amount) => {
            let purpose = term.purpose.unwrap_or_else(|| lw.facts.inferred_purpose(from, to));
            let head = Row { day: at.day, from, to, unit: term.unit, purpose, modality: at.modality, amount: amount.unwrap_or(Qty::ZERO), tie, source: at.line.raw() };
            let Some(amount) = amount else {
                out.holes.push(Hole { row: out.rows.len(), at: lw.lines[at.line].at });
                return out.rows.push(head);
            };
            carve(&mut lw.looking(), out, head, at.legs);
            // The head is the occurrence's whole amount, unless its legs were over the whole, which is said.
            if !c.shares.is_empty() && start < out.rows.len() {
                shares::cut(&mut out.rows, start, &c.shares);
            }
            amount
        }
        Owing::Loan(payment) => {
            post_loan(lw, out, at, (from, tie), &payment);
            owing.worth(term)
        }
        Owing::Bought(units) => {
            let buy = term.buys.as_ref().expect("a purchase is posted for a term that buys");
            let Some(units) = units else { return };
            post_purchase(lw, out, at, (from, tie), buy, units);
            owing.worth(term)
        }
    };
    post_adds(lw.facts, out, at, (from, to, tie));
    post_also(lw.facts, out, at, start, gross);
}

/// A purchase of a standing order: the cash leaves for the market, and the units arrive from it where the party holds
/// them. A kept one is a lot that cost the cash, and the cash and the units imply a price; a planned one is neither.
fn post_purchase(lw: &mut Lowering<'_>, out: &mut Lowered, at: &Posting<'_>, (from, tie): (Place, Place), buy: &Buy, units: Qty) {
    let term = at.term;
    let purpose = term.purpose.unwrap_or_else(|| lw.facts.inferred_purpose(from, buy.into));
    let cash = Row { day: at.day, from, to: MARKET, unit: term.unit, purpose, modality: at.modality, amount: term.amount, tie, source: at.line.raw() };
    out.rows.extend([cash, Row { from: MARKET, to: buy.into, unit: buy.unit, amount: units, tie: Place::NONE, ..cash }]);
    if at.modality == Modality::Planned {
        return;
    }
    let posted = lw.lines[at.line].at;
    out.acquisitions.push(Acquisition { day: at.day, place: buy.into, unit: buy.unit, units, basis: term.amount, at: posted });
    if let Some(per) = standing::implied(lw.facts, term.amount, term.unit, units, buy.unit) {
        out.quotes.push(Price { day: at.day, unit: buy.unit, quote: term.unit, per, written: false });
    }
}

/// What the term adds for the inputs the occurrence gave: each `+` line's share of its input, from where the term is
/// paid to the party, or the other way round. An input the occurrence did not give adds nothing.
fn post_adds(facts: &Facts, out: &mut Lowered, at: &Posting<'_>, (from, to, tie): (Place, Place, Place)) {
    for add in &at.term.adds {
        let Some(given) = at.given.iter().find(|g| g.input == add.input) else { continue };
        let amount = add.amount(given.amount);
        if amount.is_zero() {
            continue;
        }
        let purpose = add.purpose.or(at.term.purpose).unwrap_or_else(|| facts.inferred_purpose(from, to));
        out.rows.push(Row { day: at.day, from, to, unit: at.c.inputs[add.input].unit, purpose, modality: at.modality, amount, tie, source: add.line.raw() });
    }
}

/// A payment of a loan: the interest to the lender, `#interest` of the asset the loan is for, and the principal to the
/// loan's own debt, which it pays down. A line of its own says the interest is of the asset.
fn post_loan(lw: &mut Lowering<'_>, out: &mut Lowered, at: &Posting<'_>, (from, tie): (Place, Place), payment: &Payment) {
    let facts = lw.facts;
    let loan = at.c.loan.as_ref().expect("a payment is posted for a loan");
    let principal = Row { day: at.day, from, to: loan.debt, unit: loan.unit, purpose: facts.inferred_purpose(from, loan.debt), modality: at.modality, amount: payment.principal, tie, source: at.line.raw() };
    let purpose = facts.purpose("interest").unwrap_or_else(|| facts.inferred_purpose(from, at.c.party));
    let posted = lw.lines[at.line];
    let line = lw.lines.add(Line { of: loan.asset, said_purpose: true, term: posted.term, ..Line::new(posted.at) });
    let interest = Row { to: at.c.party, purpose, amount: payment.interest, source: line.raw(), ..principal };
    out.rows.extend([principal, interest].into_iter().filter(|row| !row.amount.is_zero()));
}

/// What the term `also` moves, from where the term is paid unless the line names a source. `start` is where this
/// occurrence's own rows begin, which a match counts.
fn post_also(facts: &Facts, out: &mut Lowered, at: &Posting<'_>, start: usize, gross: Qty) {
    let (held, held_tie) = holding(facts, at.term.place);
    let own = start..out.rows.len();
    for also in &at.term.also {
        let amount = also.amount(at.term.unit, gross, &out.rows[own.clone()]);
        if amount.is_zero() {
            continue;
        }
        let (from, tie) = also.source.map_or((held, held_tie), |source| (source, Place::NONE));
        let purpose = also.purpose.unwrap_or_else(|| facts.inferred_purpose(from, also.target));
        out.rows.push(Row { day: at.day, from, to: also.target, unit: at.term.unit, purpose, modality: at.modality, amount, tie, source: also.line.raw() });
    }
}

/// When the books' end is known: every promise still open is planned for the forecast, and one past due is said. The
/// planned flows are added to `rows`, and every occurrence of every contract through the horizon is made.
///
/// The occurrences are made in turn, term by term and then claim by claim: each mints the lines of the rows it plans, in
/// the order the planned rows are numbered, and what a standing order buys depends on the prices of the rows before it.
/// What is looked up of the rows already made (which rows each kept line made) is indexed on at most `workers` threads
/// first, since that is a search of every row.
pub(crate) fn plan(workers: usize, lw: &mut Lowering<'_>, ending: &Ending<'_>, rows: &mut Vec<Row<Qty>>) -> Vec<Occurrence> {
    let facts = lw.facts;
    let frontier = ending.frontier;
    let after = frontier.add_days(1);
    let mut out = Lowered { rows: std::mem::take(rows), ..Lowered::default() };
    let made = Made::new(workers, lw.lines, &out.rows, ending.unfolds);
    let mut occurrences = Vec::new();
    for (ci, c) in facts.contracts.iter() {
        for ti in 0..c.terms.len() {
            plan_term(lw, ending, (&mut out, &made), &mut occurrences, ci, ti);
        }
    }
    // Claims still open are planned the same way: paid on their due day, or the day after the books end.
    let mut late: Vec<(Place, Vec<usize>)> = Vec::new();
    for (c, claim) in ending.claims.iter().enumerate() {
        let open = claim.open(frontier);
        if open.0 <= 0 {
            continue;
        }
        let day = claim.due.unwrap_or(claim.day).max(after);
        let row = Row { day, from: claim.held.unwrap_or(claim.debtor), to: claim.creditor, unit: claim.unit, purpose: claim.purpose, modality: Modality::Planned, amount: open, tie: Place::NONE, source: 0 };
        let (line, overdue, party) = (Line { code: claim.code, said_purpose: true, ..Line::new(claim.at) }, claim.due.is_some_and(|d| d < frontier), claim.party(facts));
        out.rows.push(Row { source: lw.lines.add(line).raw(), ..row });
        if overdue {
            match late.iter_mut().find(|(p, _)| *p == party) {
                Some((_, list)) => list.push(c),
                None => late.push((party, vec![c])),
            }
        }
    }
    for (party, list) in late {
        lw.found.push(overdue(facts, ending, party, &list));
    }
    *rows = out.rows;
    occurrences
}

/// The rows each written line that keeps a due day made, numbered by where the line is written: a line may mint lines of
/// its own for the rows it makes (a loan's interest), and all of them are written in the one place. No other line is
/// asked after, so no other is indexed.
struct Made(HashMap<At, Vec<usize>>);

impl Made {
    /// The rows are searched in as many consecutive chunks as there are `workers`, each worker indexing its chunk alone,
    /// and the chunks joined in order, so a line's rows are in the order of the rows.
    fn new(workers: usize, lines: &Lines, rows: &[Row<Qty>], unfolds: &Unfolds) -> Made {
        let kept: HashSet<At> = unfolds.0.iter().flat_map(|unfold| &unfold.terms).flat_map(|roll| &roll.kept).map(|keep| lines[keep.line].at).collect();
        let chunks = par::split(rows.len(), workers);
        let indexed = par::map_on(workers, &chunks, |chunk| {
            let mut made: HashMap<At, Vec<usize>> = HashMap::new();
            for i in chunk.clone() {
                let at = lines[Lines::id(rows[i].source)].at;
                if kept.contains(&at) {
                    made.entry(at).or_default().push(i);
                }
            }
            made
        });
        let mut made: HashMap<At, Vec<usize>> = HashMap::new();
        for (at, mut found) in indexed.into_iter().flatten() {
            made.entry(at).or_default().append(&mut found);
        }
        Made(made)
    }

    /// What the line moved through the term's place, in the term's commodity: out of it when the term pays, into it
    /// when it is paid. A planned row is no money moved.
    fn moved(&self, lw: &Lowering<'_>, rows: &[Row<Qty>], term: &Term, line: Id<Line>) -> Qty {
        let place = holding(lw.facts, term.place).0;
        let made = self.0.get(&lw.lines[line].at).map_or(&[][..], Vec::as_slice);
        made.iter().map(|&i| &rows[i]).filter(|r| r.unit == term.unit && r.modality != Modality::Planned && (if term.pays { r.from } else { r.to }) == place).map(|r| r.amount).sum()
    }
}

/// A term's due days through the forecast's horizon: each is listed, and, if no line kept it, planned and, if it is past
/// due and past its grace, said.
fn plan_term(lw: &mut Lowering<'_>, ending: &Ending<'_>, (out, made): (&mut Lowered, &Made), occurrences: &mut Vec<Occurrence>, ci: Id<Contract>, ti: usize) {
    let (c, unfold) = (&lw.facts.contracts[ci], &ending.unfolds[ci]);
    let frontier = ending.frontier;
    let (after, horizon) = (frontier.add_days(1), frontier.add_days(HORIZON_DAYS));
    let fallback = Schedule { every: c.terms[ti].every, on: c.terms[ti].on, anchor: c.from.unwrap_or(after) };
    let schedule = unfold.terms[ti].schedule.unwrap_or(fallback);
    let mut dues: Vec<Day> = match &unfold.payments {
        Some(paid) => paid.iter().map(|p| p.due).take_while(|&due| due <= horizon).collect(),
        None => schedule.between(schedule.anchor, unfold.until.unwrap_or(Day::MAX).min(horizon)).collect(),
    };
    let (term, kept) = (&c.terms[ti], &unfold.terms[ti].kept);
    let first = dues.first().copied();
    dues.retain(|&due| due >= lw.begins || kept.iter().any(|k| k.due == due));
    let (mut missed, mut total) = (Vec::new(), Qty::ZERO);
    // What a standing order buys is worked out at its first planned occurrence, and is the same at every one.
    let mut bought = None;
    for &due in &dues {
        let keep = kept.iter().find(|k| k.due == due);
        let state = match keep {
            Some(&Keep { day, line, keeping: Keeping::Waived, .. }) => State::Waived { day, line },
            Some(&Keep { day, line, keeping: Keeping::Pending, .. }) => State::Pending { day, line, moved: made.moved(lw, &out.rows, term, line) },
            Some(&Keep { day, line, keeping: Keeping::Paid, .. }) => State::Kept { day, line, moved: made.moved(lw, &out.rows, term, line) },
            None if due <= frontier => State::Owed,
            None => State::Planned,
        };
        occurrences.push(Occurrence { contract: ci, term: ti as u32, due, state });
        if keep.is_some() {
            continue;
        }
        let owing = match (&term.buys, unfold.payments.as_ref().and_then(|paid| paid.on(due))) {
            (Some(buy), _) => Owing::Bought(*bought.get_or_insert_with(|| standing::planned(lw, frontier, c, term, buy))),
            (None, Some(payment)) => Owing::Loan(*payment),
            (None, None) => Owing::Amount(Some(term.amount)),
        };
        if due.add_days(c.grace.unwrap_or(0)) <= frontier {
            missed.push(due);
            total += owing.worth(term);
        }
        let covers = c.covers.map(|every| (due, covered_until(due, every)));
        let line = lw.lines.add(Line { covers, said_purpose: term.purpose.is_some(), of: term.of, term: Some(TermId { contract: ci, index: ti as u32 }), ..Line::new(term.at) });
        let at = Posting { c, term, day: due.max(after), modality: Modality::Planned, line, legs: &term.legs, given: &[] };
        post(lw, out, &at, owing);
        if ti == 0
            && Some(due) == first
            && let Some(d) = c.deposit
        {
            let paid = deposit::pay_in(lw, out, c, &d, at.day, Modality::Planned);
            deposit::plan_return(lw, out, c, unfold.until, &d, after, paid);
        }
    }
    if !missed.is_empty() {
        let d = owed(lw, ending, &out.rows, c, term, &missed, total);
        lw.found.push(d);
    }
}

/// A contract's due days no line keeps, with the lines that would keep them as the fix.
fn owed(lw: &Lowering<'_>, ending: &Ending<'_>, rows: &[Row<Qty>], c: &Contract, term: &Term, missed: &[Day], total: Qty) -> Diagnostic {
    let facts = lw.facts;
    let amount = facts.show(term.amount, term.unit);
    let message = match missed {
        [one] => format!("`{}` was due {one}, and no line keeps it", c.name),
        _ => format!("`{}` was due {} times, and no line keeps them: {}", c.name, missed.len(), missed.iter().map(Day::to_string).collect::<Vec<_>>().join(", ")),
    };
    let mut d = Diagnostic::warning(Code::Owed, message)
        .at(term.at.file, term.at.span, format!("{}{amount} each time", if term.about { "about " } else { "" }))
        .note_that(format!("{} is owed until a line keeps it: the forecast pays it after the books end, and `available` holds it back", facts.show(total, term.unit)));
    if let Some(buy) = &term.buys {
        return d.help(format!("keep it with a dated line that says the units it bought: `{} {} UNITS {}`", missed[0], c.name, facts.unit_name(buy.unit)));
    }
    let text = if term.about { format!("{} {amount}", c.name) } else { c.name.clone() };
    let edits: Vec<Edit> = missed.iter().filter_map(|&due| insertion(lw, ending, rows, due, &text)).collect();
    if edits.len() == missed.len() {
        d = d.choice(if missed.len() == 1 { "keep it" } else { "keep them" }, edits);
    } else {
        d = d.help(format!("keep it with a dated line: `{} {}`", missed[0], c.name));
    }
    d
}

/// Claims of one party past due.
fn overdue(facts: &Facts, ending: &Ending<'_>, party: Place, list: &[usize]) -> Diagnostic {
    let frontier = ending.frontier;
    let name = facts.place_name(party);
    let first = &ending.claims[list[0]];
    let total: Qty = list.iter().map(|&c| ending.claims[c].open(frontier)).sum();
    let owed_to_owner = first.owed_to_owner(facts);
    let who = if owed_to_owner { format!("{name} owes {}", facts.show(total, first.unit)) } else { format!("{} is owed to {name}", facts.show(total, first.unit)) };
    let message = match list {
        [_] => format!("{who}, due {}", first.due.expect("late claims have a due day")),
        _ => format!("{who} on {} claims past due", list.len()),
    };
    let mut d = Diagnostic::warning(Code::Overdue, message);
    for (k, &c) in list.iter().enumerate().take(4) {
        let claim = &ending.claims[c];
        let code = claim.code.map(|i| format!("`^{}` ", ending.codes[i as usize])).unwrap_or_default();
        let due = claim.due.expect("late claims have a due day");
        let text = format!("{code}{} open, {} days late", facts.show(claim.open(frontier), claim.unit), frontier.days_since(due));
        d = if k == 0 { d.at(claim.at.file, claim.at.span, text) } else { d.with(claim.at.file, claim.at.span, text) };
    }
    if list.len() > 4 {
        d = d.note_that(format!("and {} more", list.len() - 4));
    }
    let arrow = if owed_to_owner { "<-" } else { "->" };
    d.help(format!("a payment settles it: `DAY checking {arrow} {name} AMOUNT USD ^code`; or, if it will not be paid, `DAY ^code waived \"why\"`"))
}

/// Where a line dated `due` would go: in the file for its month, before the first line dated after it (and its doc
/// comment), or at the end.
fn insertion(lw: &Lowering<'_>, ending: &Ending<'_>, rows: &[Row<Qty>], due: Day, text: &str) -> Option<Edit> {
    let sources = &lw.facts.sources;
    let (y, m, day) = due.ymd();
    let file = (0..sources.len()).find(|&f| month_of(&sources[f].0) == Some((y, m)))? as u32;
    let source = &sources[file as usize].1;
    let later = rows
        .iter()
        .filter(|r| r.day > due)
        .map(|r| lw.lines[Lines::id(r.source)].at)
        .chain(ending.asserts.iter().filter(|a| a.day > due).map(|a| a.at))
        .filter(|at| at.file == file)
        .map(|at| at.span.start as usize)
        .min();
    let line = format!("{day:02} {text}\n");
    Some(match later {
        Some(start) => {
            // Back over the doc comment above that line, so the new line does not come between them.
            let mut at = start;
            while let Some(above) = source[..at].strip_suffix('\n').map(|s| s.rfind('\n').map_or(0, |i| i + 1))
                && source[above..at].trim_start().starts_with("///")
            {
                at = above;
            }
            Edit { file, span: Span { start: at as u32, end: at as u32 }, text: format!("{line}\n") }
        }
        None => {
            let end = source.len() as u32;
            let lead = if source.is_empty() || source.ends_with("\n\n") { "" } else if source.ends_with('\n') { "\n" } else { "\n\n" };
            Edit { file, span: Span { start: end, end }, text: format!("{lead}{line}") }
        }
    })
}
