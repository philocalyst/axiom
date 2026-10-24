//! Recognition is a projection of a fact, not a second kind of cash movement.
//! Currency allocation uses differences of one cumulative function; adjacent
//! windows therefore telescope, including refunds and one-quantum amounts.
use crate::allocation::money;
use crate::{Code, Day, Money, Quantity};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Recognition {
    Cash,
    /// Retain sub-quantum decimal accrual, for compatibility and legal formulas.
    #[default]
    Accrual,
    /// Allocate target-unit quanta with nearest-even cumulative boundaries.
    AccrualRounded,
}
impl FromStr for Recognition {
    type Err = &'static str;
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "cash" => Ok(Self::Cash),
            "accrual" => Ok(Self::Accrual),
            "accrual-rounded" => Ok(Self::AccrualRounded),
            _ => Err("recognition must be cash, accrual or accrual-rounded"),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub enum Support {
    On(Day),
    Over { from: Day, until: Day },
}
#[derive(Clone, Copy, Debug)]
pub struct Measure {
    pub occurred: Day,
    pub quantity: Quantity,
    pub support: Support,
}
impl Measure {
    pub const fn impulse(day: Day, quantity: Quantity) -> Self {
        Self {
            occurred: day,
            quantity,
            support: Support::On(day),
        }
    }
    pub fn covered(day: Day, quantity: Quantity, covers: Option<(Day, Day)>) -> Self {
        Self {
            occurred: day,
            quantity,
            support: covers.map_or(Support::On(day), |(from, until)| Support::Over {
                from,
                until,
            }),
        }
    }
    /// Clip before valuation. Unrelated out-of-window facts need no FX quote.
    /// Conversion is always dated by occurrence, never by a report boundary.
    pub fn recognize(
        self,
        from: Day,
        until: Day,
        policy: Recognition,
        precision: u32,
        value: impl FnOnce(Quantity, Day) -> Option<Money>,
    ) -> Result<Money, Code> {
        if from > until {
            return Ok(Money::ZERO);
        }
        let support = if policy == Recognition::Cash {
            Support::On(self.occurred)
        } else {
            self.support
        };
        let (first, last) = match support {
            Support::On(day) => (day, day),
            Support::Over { from, until } if from <= until => (from, until),
            _ => return Err(Code::InvalidDate),
        };
        let lo = first.max(from);
        let hi = last.min(until);
        if hi < lo {
            return Ok(Money::ZERO);
        }
        let total = value(self.quantity, self.occurred).ok_or(Code::MissingPrice)?;
        let count = last.epoch_days() as i64 - first.epoch_days() as i64 + 1;
        let before = lo.epoch_days() as i64 - first.epoch_days() as i64;
        let through = hi.epoch_days() as i64 - first.epoch_days() as i64 + 1;
        if policy == Recognition::AccrualRounded {
            allocated(total, before, through, count, precision)
        } else if before == 0 && through == count {
            Ok(total)
        } else {
            total
                .checked_mul(Money::from(through - before))
                .and_then(|value| value.checked_div(Money::from(count)))
                .ok_or(Code::Overflow)
        }
    }
}
/// Split once, then evaluate both cuts. q*k + r*k/n avoids multiplying a large
/// amount by a date count. Only the quotient needs wide arithmetic; the
/// remainder product is bounded by the square of the supported calendar range.
struct Allocation {
    quotient: i128,
    remainder: i64,
    days: u64,
}
impl Allocation {
    fn new(total: i128, days: i64) -> Self {
        let quotient = match i64::try_from(total) {
            Ok(total) => (total / days) as i128,
            Err(_) => total / days as i128,
        };
        Self {
            quotient,
            remainder: (total - quotient * days as i128) as i64,
            days: days as u64,
        }
    }
    fn prefix(&self, elapsed: i64) -> i128 {
        let product = self.remainder.unsigned_abs() * elapsed as u64;
        let whole = product / self.days;
        let residual = product - whole * self.days;
        let sign = self.remainder.signum() as i128;
        let quotient = self.quotient * elapsed as i128 + sign * whole as i128;
        let twice = residual * 2;
        if twice > self.days || twice == self.days && quotient & 1 != 0 {
            quotient + sign
        } else {
            quotient
        }
    }
}
fn allocated(
    value: Money,
    from: i64,
    until: i64,
    days: i64,
    precision: u32,
) -> Result<Money, Code> {
    if precision > 28 {
        return Err(Code::InvalidAmount);
    }
    let value = value.round_dp_with_strategy(
        precision,
        rust_decimal::RoundingStrategy::MidpointNearestEven,
    );
    let scale = precision - value.scale();
    if let Some(units) = value.mantissa().checked_mul(10_i128.pow(scale)) {
        let allocation = Allocation::new(units, days);
        let units = allocation.prefix(until) - allocation.prefix(from);
        return money(units, precision).ok_or(Code::Overflow);
    }
    // A rare huge-value/high-precision combination exceeds i128 quanta even
    // though Decimal can store the unscaled amount. Keep that case exact.
    fn cut(total: &BigInt, elapsed: i64, days: i64) -> BigInt {
        let product = total * elapsed;
        let quotient = &product / days;
        let remainder = &product % days;
        let twice = remainder.abs() * 2;
        if twice > BigInt::from(days)
            || twice == BigInt::from(days) && &quotient % 2 != BigInt::ZERO
        {
            quotient + remainder.signum()
        } else {
            quotient
        }
    }
    let units = BigInt::from(value.mantissa()) * BigInt::from(10).pow(scale);
    let mut result = cut(&units, until, days) - cut(&units, from, days);
    let mut precision = precision;
    while precision > 0 && (&result % 10_u32).is_zero() {
        result /= 10;
        precision -= 1;
    }
    result
        .to_i128()
        .and_then(|n| money(n, precision))
        .ok_or(Code::Overflow)
}

/// Stable canonical rows, projected without retaining another amount journal.
#[derive(Clone, Copy, Debug)]
pub enum Fact {
    Posted(crate::ledger::PostId),
    Claim(crate::ledger::ClaimId),
    WrittenOff(usize),
}
impl Fact {
    pub(crate) fn has_purpose(self, run: &crate::Run) -> bool {
        match self {
            Self::Posted(id) => {
                let post = &run.postings[id.0];
                post.purpose != crate::Sym(0)
                    || post.object != crate::Sym(0)
                    || !run.settlements.is_empty() && run.settlements_for(id).next().is_some()
            }
            Self::Claim(id) => run.claims[id.0].purpose != crate::Sym(0),
            Self::WrittenOff(index) => run.written_off[index].claim(run).purpose != crate::Sym(0),
        }
    }
    fn location(self, run: &crate::Run) -> crate::Location {
        match self {
            Self::Posted(id) => run.postings[id.0].location,
            Self::Claim(id) => run.claims[id.0].location,
            Self::WrittenOff(index) => run.written_off[index].location,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Direction {
    In,
    Out,
}
impl Direction {
    fn reversed(self) -> Self {
        match self {
            Self::In => Self::Out,
            Self::Out => Self::In,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Change {
    Recognize,
    TakeBack,
}
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub purpose: crate::Sym,
    pub object: crate::Sym,
    pub owner: crate::Sym,
    pub measure: Measure,
    pub direction: Option<Direction>,
    pub ends: (crate::Sym, crate::Sym),
    pub change: Change,
    pub anchor: crate::Anchor,
    pub location: crate::Location,
}
pub type Pieces = smallvec::SmallVec<[Piece; 4]>;
impl Piece {
    pub fn covers(self) -> Option<(Day, Day)> {
        match self.measure.support {
            Support::On(day) if day == self.measure.occurred => None,
            Support::On(day) => Some((day, day)),
            Support::Over { from, until } => Some((from, until)),
        }
    }
    /// Income enters, spending leaves, and transfer purposes count volume.
    pub fn sign(self, book: &crate::Book) -> i32 {
        match self.direction {
            None => 0,
            Some(_) if book.is_a(self.purpose, "transfer") => {
                if self.change == Change::TakeBack {
                    -1
                } else {
                    1
                }
            }
            Some(direction) => {
                if (direction == Direction::Out) == book.is_a(self.purpose, "spending") {
                    1
                } else {
                    -1
                }
            }
        }
    }
}
fn accrual(book: &crate::Book, owner: crate::Sym) -> bool {
    book.property(owner, "books") == Some("accrual")
}
fn claim_direction(book: &crate::Book, claim: &crate::ledger::Claim) -> Direction {
    if book.owned(claim.creditor) && book.owner(claim.creditor) == claim.owner {
        Direction::In
    } else {
        Direction::Out
    }
}
fn push(out: &mut Pieces, piece: Piece) -> Result<(), Code> {
    if let Some(previous) = out.iter_mut().find(|previous| {
        previous.purpose == piece.purpose
            && previous.object == piece.object
            && previous.owner == piece.owner
            && previous.direction == piece.direction
            && previous.change == piece.change
            && previous.covers() == piece.covers()
    }) {
        previous.measure.quantity = previous
            .measure
            .quantity
            .checked_add(piece.measure.quantity)
            .ok_or(Code::Overflow)?;
    } else {
        out.push(piece);
    }
    Ok(())
}
/// One rule for purpose laws and reports. The caller reuses its stack buffer.
pub fn project(
    book: &crate::Book,
    run: &crate::Run,
    fact: Fact,
    out: &mut Pieces,
) -> Result<(), Code> {
    use crate::ledger::PostingCause;
    out.clear();
    let made = |claim: &crate::ledger::Claim| Piece {
        purpose: claim.purpose,
        object: claim.object,
        owner: claim.owner,
        measure: claim.measure(),
        direction: Some(claim_direction(book, claim)),
        ends: (claim.debtor, claim.creditor),
        change: Change::Recognize,
        anchor: claim.anchor,
        location: claim.location,
    };
    match fact {
        Fact::Claim(id) => {
            let claim = &run.claims[id.0];
            if claim.purpose != crate::Sym(0) && accrual(book, claim.owner) {
                out.push(made(claim));
            }
        }
        Fact::WrittenOff(index) => {
            let off = &run.written_off[index];
            let claim = off.claim(run);
            if claim.purpose != crate::Sym(0) && accrual(book, claim.owner) {
                let mut piece = made(claim);
                piece.measure = Measure::impulse(off.day, off.quantity);
                piece.direction = piece.direction.map(Direction::reversed);
                piece.change = Change::TakeBack;
                piece.anchor = off.anchor;
                piece.location = off.location;
                out.push(piece);
            }
        }
        Fact::Posted(id) => {
            let post = &run.postings[id.0];
            let owner = if post.owner != crate::Sym(0) {
                post.owner
            } else {
                book.owner(if book.owned(post.from) {
                    post.from
                } else {
                    post.to
                })
            };
            let from = book.owned(post.from) && book.owner(post.from) == owner;
            let to = book.owned(post.to) && book.owner(post.to) == owner;
            let direction = match (from, to) {
                (true, false) => Some(Direction::Out),
                (false, true) => Some(Direction::In),
                _ => None,
            };
            let change = if matches!(post.cause, PostingCause::Returned(_)) {
                Change::TakeBack
            } else {
                Change::Recognize
            };
            let mut replaced = Money::ZERO;
            let settlements = run.settlements_for(id);
            let mut settled = false;
            for settlement in settlements {
                settled = true;
                let claim = settlement.claim(run);
                if claim.purpose == crate::Sym(0) {
                    continue;
                }
                let amount = settlement.amount.abs();
                let incoming = claim_direction(book, claim) == Direction::In;
                // A payment to the owner's cash replaces its own purpose. A
                // third-party cost keeps its own purpose alongside the claim.
                if if incoming == (change == Change::Recognize) {
                    to
                } else {
                    from
                } {
                    replaced = replaced.checked_add(amount).ok_or(Code::Overflow)?;
                }
                if !accrual(book, claim.owner) {
                    let mut piece = made(claim);
                    piece.measure = Measure::covered(
                        post.day,
                        Quantity::new(amount, claim.amount.unit),
                        post.covers,
                    );
                    if settlement.amount < Money::ZERO {
                        piece.direction = piece.direction.map(Direction::reversed);
                    }
                    piece.change = change;
                    piece.anchor = post.anchor;
                    piece.location = post.location;
                    push(out, piece)?;
                }
            }
            let residual = post
                .quantity
                .value
                .checked_sub(replaced)
                .ok_or(Code::Overflow)?;
            if residual > Money::ZERO || !settled {
                out.insert(
                    0,
                    Piece {
                        purpose: post.purpose,
                        object: post.object,
                        owner,
                        measure: Measure::covered(
                            post.day,
                            Quantity::new(residual, post.quantity.unit),
                            post.covers,
                        ),
                        direction,
                        ends: (post.from, post.to),
                        change,
                        anchor: post.anchor,
                        location: post.location,
                    },
                );
            }
        }
    }
    Ok(())
}
impl crate::Run {
    /// Settlement rows are appended before laws can derive the next posting.
    pub fn settlements_for(
        &self,
        id: crate::ledger::PostId,
    ) -> impl Iterator<Item = &crate::ledger::Settlement> {
        let first = self.settlements.partition_point(|row| row.posting.0 < id.0);
        let last = self
            .settlements
            .partition_point(|row| row.posting.0 <= id.0);
        self.settlements.since(first).take(last - first)
    }
    pub fn purpose_pieces<'a>(
        &'a self,
        book: &'a crate::Book,
    ) -> impl Iterator<Item = Result<Piece, (Code, crate::Location)>> + 'a {
        let facts = (0..self.claims.len())
            .map(|index| Fact::Claim(crate::ledger::ClaimId(index)))
            .chain((0..self.postings.len()).map(|index| Fact::Posted(crate::ledger::PostId(index))))
            .chain((0..self.written_off.len()).map(Fact::WrittenOff));
        let mut out = Pieces::new();
        let mut at = 0;
        let mut facts = facts;
        std::iter::from_fn(move || {
            loop {
                if let Some(piece) = out.get(at).copied() {
                    at += 1;
                    return Some(Ok(piece));
                }
                let fact = facts.next()?;
                at = 0;
                if let Err(code) = project(book, self, fact, &mut out) {
                    out.clear();
                    return Some(Err((code, fact.location(self))));
                }
            }
        })
    }
}
