//! Loans: the payment, and how each payment splits, follow from the terms.
//!
//! ```text
//! contract mortgage with rocket
//!   loan 320_000 USD on 2024-02-20 at 5.875% over 30y for condo
//!   monthly on 1 from checking
//! ```
//!
//! Nobody writes a payment: it is the annuity of the terms (`annuity`), and each one is its interest (to the lender,
//! `#interest` of the asset the loan is `for`) and the rest, which pays down the loan's own debt place. What the book says
//! of the loan besides (a rate the lender changed, principal paid beyond a payment) changes the payments after it, so the
//! schedule is worked out once the journal is read, as one walk over the days things happen in.

use std::ops::Deref;

use axiom_core::{Day, Every, Qty, Ratio, Span as Length};
use axiom_engine::{Place, Unit};
use axiom_syntax::{Code, Diagnostic, Edit, Kind as Tok, Line as Syntax, Span, Token, Vocabulary};

use crate::annuity::{State, payment};
use crate::contracts::Term;
use crate::reader::Reader;
use crate::{At, Facts, Particle};

/// The most payments a loan may have: the payment is worked out in whole numbers as large as the payments are many.
const MOST_PAYMENTS: u32 = 5_000;

const FORM: &str = "loan AMOUNT UNIT on DAY at RATE over SPAN [for ASSET]";

/// One payment of a loan: when it falls due, what it pays of interest and of principal, and what is owed after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Payment {
    pub due: Day,
    pub interest: Qty,
    pub principal: Qty,
    pub owed: Qty,
}

impl Payment {
    pub fn total(&self) -> Qty {
        self.interest + self.principal
    }
}

/// Every payment of a loan due, once the book is read: the schedule, with what the book says of the loan in it.
#[derive(Clone, Debug, Default)]
pub struct Payments(Vec<Payment>);

impl Payments {
    /// The payment due on `due`, if the loan has one: none after it is paid off, or off the schedule.
    pub fn on(&self, due: Day) -> Option<&Payment> {
        self.0.binary_search_by_key(&due, |p| p.due).ok().map(|at| &self.0[at])
    }
}

impl Deref for Payments {
    type Target = [Payment];

    fn deref(&self) -> &[Payment] {
        &self.0
    }
}

/// A loan as its line and schedule declare it. What the book says of it besides (a rate the lender changed, principal
/// paid ahead) is in the [`Payments`] that walking it makes.
#[derive(Clone, Debug)]
pub struct Loan {
    pub principal: Qty,
    pub unit: Unit,
    /// The day it was made: its first payment is the first due day after it.
    pub on: Day,
    /// The yearly rate it was made at.
    pub rate: Ratio,
    /// `for house`: the asset the interest is of.
    pub asset: Option<Place>,
    /// The loan's own place, where what is owed is kept.
    pub debt: Place,
    /// How many payments the term holds.
    pub count: u32,
    /// The payment of the terms, before anything the book says changes it.
    pub payment: Qty,
    /// The part of a year one payment is, which turns a yearly rate into a payment's.
    per_year: Ratio,
    pub at: At,
}

/// What a `loan` line says, before the contract's schedule says how often it is paid.
pub(crate) struct LoanLine {
    principal: Qty,
    pub(crate) unit: Unit,
    on: Day,
    rate: Ratio,
    term: Length,
    asset: Option<Place>,
    pub(crate) at: At,
}

/// What the book says happens to a loan besides its payments falling due.
pub(crate) struct Said {
    /// A yearly rate the lender changed to, from a day.
    pub rates: Vec<(Day, Ratio)>,
    /// Principal paid beyond a payment.
    pub prepaid: Vec<(Day, Qty)>,
}

/// What happens on a day, in the order it takes effect: a new rate, then the payment, then what is paid beyond it.
enum Event {
    Rate(Ratio),
    Pay,
    Prepay(Qty),
}

impl Event {
    const fn rank(&self) -> u8 {
        match self {
            Event::Rate(_) => 0,
            Event::Pay => 1,
            Event::Prepay(_) => 2,
        }
    }
}

impl Loan {
    /// The rate of one payment at a yearly rate; none if it cannot be counted.
    pub(crate) fn per_payment(&self, yearly: Ratio) -> Option<Ratio> {
        yearly.checked_mul(self.per_year)
    }

    /// What is owed when `day` begins, after every payment of `payments` due before it.
    pub fn owed_before(&self, payments: &Payments, day: Day) -> Qty {
        let paid = payments.partition_point(|p| p.due < day);
        paid.checked_sub(1).map_or(self.principal, |last| payments[last].owed)
    }

    /// The day the schedule of the payments counts from: the day the loan was made, or, when payments fall on days of the
    /// month, the start of that month, so that the first month's day is not lost to a loan made later in it.
    pub(crate) fn anchor(&self, term: &Term) -> Day {
        if matches!(term.every, Every::Months(_)) && term.on != [None, None] { self.on.month_start() } else { self.on }
    }

    /// The days payments of the schedule `dues` could fall on: after the loan was made, as many as its term has.
    pub(crate) fn dues(&self, dues: impl Iterator<Item = Day>) -> impl Iterator<Item = Day> {
        dues.filter(|&due| due > self.on).take(self.count as usize)
    }

    /// Walks the loan over every day something happens to it, in order, and keeps what each payment paid. A rate refigures
    /// the payment over what is left; a prepayment ends the loan sooner; and nothing happens once nothing is owed.
    pub(crate) fn amortize(&self, dues: impl Iterator<Item = Day>, said: &Said) -> Payments {
        let rate = self.per_payment(self.rate).expect("the loan's own rate was checked when it was read");
        let mut state = State::start(self.principal, rate, self.count).expect("the loan's payment was checked when it was read");
        let mut falls: Vec<(Day, Event)> = self.dues(dues).map(|due| (due, Event::Pay)).collect();
        falls.extend(said.rates.iter().filter(|(day, _)| *day >= self.on).map(|&(day, yearly)| (day, Event::Rate(yearly))));
        falls.extend(said.prepaid.iter().filter(|(day, _)| *day >= self.on).map(|&(day, amount)| (day, Event::Prepay(amount))));
        falls.sort_by_key(|(day, event)| (*day, event.rank()));
        let mut payments = Vec::new();
        for (day, event) in falls {
            if state.open.is_zero() {
                break;
            }
            match event {
                Event::Rate(yearly) => state = state.rerate(self.per_payment(yearly).expect("a rate was checked when it was read")),
                Event::Prepay(amount) => state = state.prepay(amount),
                Event::Pay => {
                    let (next, paid) = state.pay();
                    state = next;
                    payments.push(Payment { due: day, interest: paid.interest, principal: paid.principal, owed: state.open });
                }
            }
        }
        Payments(payments)
    }
}

/// `loan AMOUNT UNIT on DAY at RATE over SPAN [for ASSET]`, the line whose tokens are `t`.
pub(crate) fn read(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token]) -> Option<LoanLine> {
    let at = r.at(line.span);
    let a = r.amount(&t[1..], line)?;
    let principal = a.value.filter(|q| q.0 > 0).or_else(|| {
        r.error(Diagnostic::error(Code::Loan, "a loan is for a known, positive amount").at(r.file, t[1].span, "this amount").help(format!("`{FORM}`")));
        None
    })?;
    let mut i = 1 + a.used;
    let day = after(r, line, t, &mut i, Particle::On)?;
    let on = r.day(day)?;
    let rate_token = after(r, line, t, &mut i, Particle::At)?;
    let rate = rate(r, rate_token)?;
    let term_token = after(r, line, t, &mut i, Particle::Over)?;
    let term = length(r, term_token)?;
    let asset = match t.get(i) {
        Some(&k) if r.is(k, Particle::For) => {
            let name = t.get(i + 1).copied().or_else(|| {
                r.error(Diagnostic::error(Code::Loan, "`for` what?").at(r.file, k.span, "an asset goes after this").help(format!("`{FORM}`: `for house`")));
                None
            })?;
            i += 2;
            Some(r.asset(name, "`for` names the asset the loan bought, one declared `asset NAME : KIND`")?)
        }
        _ => None,
    };
    if let Some(&k) = t.get(i) {
        let word = r.text(k).to_owned();
        r.error(Diagnostic::error(Code::Syntax, format!("`{word}` is not read after a loan")).at(r.file, k.span, "not read").help(format!("`{FORM}`")));
        return None;
    }
    Some(LoanLine { principal, unit: a.unit, on, rate, term, asset, at })
}

/// The token after the keyword `word` at `t[*i]`, which is stepped past both.
fn after(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token], i: &mut usize, particle: Particle) -> Option<Token> {
    let (end, word) = (Span { start: line.span.end, end: line.span.end }, particle.word());
    match t.get(*i) {
        Some(&k) if r.is(k, particle) => {}
        found => {
            let (at, saw) = found.map_or((end, "the line ends".to_owned()), |k| (k.span, format!("`{}`", r.text(*k))));
            r.error(Diagnostic::error(Code::Loan, format!("a loan says `{word}` here")).at(r.file, at, format!("expected `{word}`, and {saw}")).help(format!("`{FORM}`")));
            return None;
        }
    }
    let value = t.get(*i + 1).copied().or_else(|| {
        r.error(Diagnostic::error(Code::Loan, format!("`{word}` what?")).at(r.file, t[*i].span, "a value goes after this").help(format!("`{FORM}`")));
        None
    })?;
    *i += 2;
    Some(value)
}

/// A yearly rate, written as a percentage: `5.875%`.
pub(crate) fn rate(r: &mut Reader<'_, '_>, k: Token) -> Option<Ratio> {
    let text = r.text(k).replace('_', "");
    let found = (k.kind == Tok::Number).then(|| Ratio::parse(&text)).flatten().filter(|rate| text.ends_with('%') && (0..=rate.den).contains(&rate.num) && rate.den <= 100_000_000);
    if found.is_none() {
        let mut d = Diagnostic::error(Code::Loan, format!("`{text}` is not a rate")).at(r.file, k.span, "a yearly rate between 0% and 100%, to six places");
        if k.kind == Tok::Number && !text.ends_with('%') {
            d = d.fix("a rate is a percentage", vec![Edit { file: r.file, span: Span { start: k.span.end, end: k.span.end }, text: "%".into() }]);
        }
        r.error(d.help(format!("`{FORM}`: `at 5.875%`")));
    }
    found
}

/// A length of years and months, or of days: `30y`, `27y6m`, `90d`.
fn length(r: &mut Reader<'_, '_>, k: Token) -> Option<Length> {
    let text = r.text(k).to_owned();
    let found = Length::parse(text.as_bytes()).filter(|s| s.months > 0 || s.days > 0);
    if found.is_none() {
        r.error(Diagnostic::error(Code::Loan, format!("`{text}` is not a length of time")).at(r.file, k.span, "years, months or days").help(format!("`{FORM}`: `over 30y`, `over 27y6m`, `over 90d`")));
    }
    found
}

/// The loan a `loan` line and a schedule make: how many payments the term holds and what a payment is of a year, which
/// need the schedule. Said where the two do not fit.
pub(crate) fn make(r: &mut Reader<'_, '_>, line: LoanLine, term: &Term, debt: Place) -> Option<Loan> {
    let landings = term.on.iter().flatten().count().max(1) as u64;
    let counted = match term.every {
        Every::Months(m) if line.term.days == 0 => Some((line.term.months as u64, m as u64, Ratio::new(m as i64, 12 * landings as i64))),
        Every::Days(d) if line.term.months == 0 => Some((line.term.days as u64, d as u64, Ratio::new(d as i64, 365 * landings as i64))),
        _ => None,
    };
    let Some((length, every, Some(per_year))) = counted else {
        let (term_in, paid_in) = if matches!(term.every, Every::Months(_)) { ("days", "months") } else { ("months", "days") };
        let d = Diagnostic::error(Code::Loan, format!("the loan's term is in {term_in}, and its payments are every few {paid_in}"))
            .at(line.at.file, line.at.span, format!("over {}", line.term))
            .with(term.at.file, term.at.span, "the payments")
            .help(format!("count the term in {paid_in} like the payments: a loan paid monthly is `over 30y`, one paid every 14 days is `over 420d`"));
        r.error(d);
        return None;
    };
    let count = u32::try_from(length.div_ceil(every) * landings).ok().filter(|&n| n <= MOST_PAYMENTS);
    let Some(count) = count else {
        let d = Diagnostic::error(Code::Loan, format!("a loan of more than {MOST_PAYMENTS} payments is not counted")).at(line.at.file, line.at.span, format!("over {}", line.term)).help("a payment is worked out in whole numbers as large as the payments are many: write a shorter term, or fewer payments");
        r.error(d);
        return None;
    };
    let mut loan = Loan { principal: line.principal, unit: line.unit, on: line.on, rate: line.rate, asset: line.asset, debt, count, payment: Qty::ZERO, per_year, at: line.at };
    let payment = loan.per_payment(loan.rate).and_then(|rate| payment(loan.principal, rate, count));
    let Some(payment) = payment else {
        let d = Diagnostic::error(Code::Loan, "the payment of this loan is too large to count").at(line.at.file, line.at.span, "these terms").help("check the amount, the rate and the term");
        r.error(d);
        return None;
    };
    loan.payment = payment;
    Some(loan)
}

/// What the loan of a contract owes before the books begin: a loan made before its book's first fact has had payments
/// the book never wrote, and its debt opens with what its terms say is owed.
pub(crate) fn opening_note(facts: &Facts, loan: &Loan, name: &str, owed: Qty, day: Day) -> Diagnostic {
    Diagnostic::note(Code::LoanOpening, format!("`{name}` opens owing {}, what its terms say on {day}", facts.show(owed, loan.unit)))
        .at(loan.at.file, loan.at.span, format!("made on {}, before the books begin", loan.on))
        .note_that("the payments due since are not in the books, so the debt opens after them")
        .help(format!("if the lender says another number, write it in an opening: `opening {day}` with `{name} {}` under it", facts.show(owed, loan.unit)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loan(count: u32) -> Loan {
        Loan { principal: Qty(1_200_000), unit: Unit(0), on: Day(0), rate: Ratio::ZERO, asset: None, debt: Place(0), count, payment: Qty(100_000), per_year: Ratio::new(1, 12).unwrap(), at: At::default() }
    }

    #[test]
    fn a_rate_a_prepayment_and_the_end_are_in_the_walk_in_the_order_the_days_put_them() {
        let l = loan(12);
        let dues = (1..=12).map(|m| Day(m * 30));
        let said = Said { rates: vec![(Day(90), Ratio::new(12, 100).unwrap())], prepaid: vec![(Day(150), Qty(300_000))] };
        let paid = l.amortize(dues, &said);
        assert!(paid.len() < 12, "the prepayment ends it sooner");
        assert_eq!(paid.last().unwrap().owed, Qty::ZERO);
        // Payments before the new rate pay no interest; the one on the day of the rate is at the new rate.
        assert_eq!(paid[1].interest, Qty::ZERO);
        assert_eq!(paid[2].interest, Qty(paid[1].owed.0 / 100), "1% a payment on what was owed");
        assert_eq!(l.owed_before(&paid, Day(30)), Qty(1_200_000));
        assert_eq!(l.owed_before(&paid, Day(61)), paid[1].owed);
        assert_eq!(paid.on(Day(60)).map(|p| p.due), Some(Day(60)));
        assert_eq!(paid.on(Day(61)), None);
    }
}
