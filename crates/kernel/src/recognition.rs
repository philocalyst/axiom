//! Recognition is a projection of a fact, not a second kind of cash movement.
//! Currency allocation uses differences of one cumulative function; adjacent
//! windows therefore telescope, including refunds and one-quantum amounts.
use crate::allocation::money;
use crate::{Code, Day, Money, Quantity};
use num_bigint::BigInt;
use num_traits::{Signed, ToPrimitive, Zero};
use serde::{Deserialize, Serialize};
use std::str::FromStr;

#[derive(
    Clone, Copy, Debug, Default, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize,
)]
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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Support {
    On(Day),
    Over { from: Day, until: Day },
}
#[derive(Clone, Copy, Debug)]
pub struct Measure<Q = Quantity> {
    pub occurred: Day,
    pub quantity: Q,
    pub support: Support,
}
impl<Q> Measure<Q> {
    pub const fn impulse(day: Day, quantity: Q) -> Self {
        Self {
            occurred: day,
            quantity,
            support: Support::On(day),
        }
    }
    pub fn covered(day: Day, quantity: Q, covers: Option<(Day, Day)>) -> Self {
        Self {
            occurred: day,
            quantity,
            support: covers.map_or(Support::On(day), |(from, until)| Support::Over {
                from,
                until,
            }),
        }
    }
    pub fn map_quantity<T>(self, map: impl FnOnce(Q) -> T) -> Measure<T> {
        Measure {
            occurred: self.occurred,
            quantity: map(self.quantity),
            support: self.support,
        }
    }
    pub fn try_map_quantity<T, E>(
        self,
        map: impl FnOnce(Q) -> Result<T, E>,
    ) -> Result<Measure<T>, E> {
        Ok(Measure {
            occurred: self.occurred,
            quantity: map(self.quantity)?,
            support: self.support,
        })
    }
    /// Clip before valuation. Unrelated out-of-window facts need no FX quote.
    /// Conversion is always dated by occurrence, never by a report boundary.
    pub fn recognize_with(
        self,
        from: Day,
        until: Day,
        policy: Recognition,
        precision: u32,
        value: impl FnOnce(Q, Day) -> Result<Money, Code>,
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
        let total = value(self.quantity, self.occurred)?;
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
impl Measure<Quantity> {
    pub fn recognize(
        self,
        from: Day,
        until: Day,
        policy: Recognition,
        precision: u32,
        value: impl FnOnce(Quantity, Day) -> Option<Money>,
    ) -> Result<Money, Code> {
        self.recognize_with(from, until, policy, precision, |quantity, day| {
            value(quantity, day).ok_or(Code::MissingPrice)
        })
    }
}
impl Measure<crate::ledger::Amount> {
    pub fn recognize(
        self,
        from: Day,
        until: Day,
        policy: Recognition,
        precision: u32,
        value: impl FnOnce(Quantity, Day) -> Option<Money>,
    ) -> Result<Money, Code> {
        self.recognize_with(from, until, policy, precision, |amount, day| {
            value(amount.known().ok_or(Code::Inference)?, day).ok_or(Code::MissingPrice)
        })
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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fact {
    Posted(crate::ledger::PostId),
    Claim(crate::ledger::ClaimId),
    WrittenOff(usize),
}
impl Fact {
    /// Actual endpoints; writing off a claim does not move it between places.
    pub(crate) fn places(self, run: &crate::Run) -> Option<(CountedAt, CountedAt)> {
        match self {
            Self::Posted(id) => {
                let post = &run.postings[id.0];
                (!matches!(post.cause, crate::ledger::PostingCause::Measured(_)))
                    .then_some((post.from, post.to))
            }
            Self::Claim(id) => Some(run.claims[id.0].source_ends(run)),
            Self::WrittenOff(_) => None,
        }
    }

    pub(crate) fn has_purpose(self, book: &crate::Book, run: &crate::Run) -> bool {
        match self {
            Self::Posted(id) => {
                let post = &run.postings[id.0];
                post.attribution.purpose != crate::Sym(0)
                    || post.attribution.object != crate::Sym(0)
                    || !run.settlements.is_empty() && run.settlements_for(id).next().is_some()
            }
            Self::Claim(id) => run.claims[id.0]
                .part(book, run)
                .is_some_and(|part| part.attribution.purpose != crate::Sym(0)),
            Self::WrittenOff(index) => run.written_off[index]
                .claim(run)
                .part(book, run)
                .is_some_and(|part| part.attribution.purpose != crate::Sym(0)),
        }
    }
    fn location(self, run: &crate::Run) -> crate::Location {
        match self {
            Self::Posted(id) => run.postings[id.0].location,
            Self::Claim(id) => run.claims[id.0].source.location,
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
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Origin {
    Claim(crate::ledger::ClaimId),
    Cash {
        post: crate::ledger::PostId,
        claim: crate::ledger::ClaimId,
    },
    Posting(crate::ledger::PostId),
    Off(usize),
}
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub origin: Origin,
    pub purpose: crate::Sym,
    pub object: crate::Sym,
    pub owner: crate::Sym,
    pub measure: Measure<crate::ledger::Amount>,
    pub direction: Option<Direction>,
    pub change: Change,
    pub anchor: crate::Anchor,
    pub location: crate::Location,
}
pub type Pieces = smallvec::SmallVec<[Piece; 4]>;
/// Legal purpose readers count one occasion before FX or window rounding.
/// Canonical projection retains atomic claims; only this caller's scratch changes.
pub(crate) fn coalesce_occasions(pieces: &mut Pieces) -> Result<(), Code> {
    let mut len = 0;
    for index in 0..pieces.len() {
        let piece = pieces[index];
        if let Some(previous) = pieces[..len].iter_mut().find(|p| p.same_occasion(piece)) {
            previous.measure.quantity = previous
                .measure
                .quantity
                .checked_add(piece.measure.quantity)
                .ok_or(Code::Overflow)?;
        } else {
            pieces[len] = piece;
            len += 1;
        }
    }
    pieces.truncate(len);
    Ok(())
}
impl Piece {
    /// The physical operand required by this legal occasion. A known opposite
    /// end cannot fill an unavailable amount merely because it shares a source.
    pub fn occasion_amount(self, run: &crate::Run) -> crate::ledger::Amount {
        if let Origin::Posting(id) = self.origin {
            let post = &run.postings[id.0];
            match self.direction {
                Some(Direction::Out) => post.outgoing(run),
                Some(Direction::In) => post.incoming(run),
                None => crate::ledger::Amount::Known(post.known_amount()),
            }
        } else {
            self.measure.quantity
        }
    }

    pub(crate) fn same_occasion(self, other: Self) -> bool {
        self.has_claim() == other.has_claim()
            && self.purpose == other.purpose
            && self.object == other.object
            && self.owner == other.owner
            && self.direction == other.direction
            && self.change == other.change
            && self.measure.quantity.unit() == other.measure.quantity.unit()
            && self.covers() == other.covers()
    }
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
                if (direction == Direction::Out)
                    == (book.is_a(self.purpose, "spending") || book.is_a(self.purpose, "capital"))
                {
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
pub(crate) fn claim_direction(
    book: &crate::Book,
    run: &crate::Run,
    claim: &crate::ledger::Claim,
) -> Direction {
    if claim.is_receivable(book, run) {
        Direction::In
    } else {
        Direction::Out
    }
}
fn push(out: &mut Pieces, piece: Piece) -> Result<(), Code> {
    if let Some(previous) = out.iter_mut().find(|previous| {
        previous.origin == piece.origin
            && previous.purpose == piece.purpose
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
    let made = |claim: &crate::ledger::Claim, id| {
        let part = claim.part(book, run)?;
        (part.attribution.purpose != crate::Sym(0)).then(|| Piece {
            origin: Origin::Claim(id),
            purpose: part.attribution.purpose,
            object: part.attribution.object,
            owner: part.attribution.owner,
            measure: claim
                .retained_measure(book, run)
                .map_quantity(crate::ledger::Amount::Known),
            direction: Some(claim_direction(book, run, claim)),
            change: Change::Recognize,
            anchor: claim.source.anchor,
            location: part.location,
        })
    };
    match fact {
        Fact::Claim(id) => {
            if let Some(piece) =
                made(&run.claims[id.0], id).filter(|piece| accrual(book, piece.owner))
            {
                out.push(piece);
            }
        }
        Fact::WrittenOff(index) => {
            let off = &run.written_off[index];
            if let Some(mut piece) =
                made(off.claim(run), off.claim).filter(|piece| accrual(book, piece.owner))
            {
                piece.measure =
                    Measure::impulse(off.day, crate::ledger::Amount::Known(off.quantity));
                piece.direction = piece.direction.map(Direction::reversed);
                piece.change = Change::TakeBack;
                piece.origin = Origin::Off(index);
                piece.anchor = off.anchor;
                piece.location = off.location;
                out.push(piece);
            }
        }
        Fact::Posted(id) => {
            let post = &run.postings[id.0];
            if matches!(post.cause, PostingCause::Measured(_)) {
                out.push(Piece {
                    origin: Origin::Posting(id),
                    purpose: post.attribution.purpose,
                    object: post.attribution.object,
                    owner: post.attribution.owner,
                    measure: Measure::impulse(
                        post.day,
                        crate::ledger::Amount::Known(post.known_amount()),
                    ),
                    direction: None,
                    change: Change::Recognize,
                    anchor: post.anchor,
                    location: post.location,
                });
                return Ok(());
            }
            // Making a claim is value between a claim place and an outside
            // party. Funding or moving a claim is an ordinary physical motion.
            let making = post.from.is_claim(book) && !post.to.owned(book)
                || post.to.is_claim(book) && !post.from.owned(book);
            if making && let PostingCause::Issued(rows) = post.cause {
                for index in rows.indices() {
                    if let Some(piece) = made(&run.claims[index], crate::ledger::ClaimId(index))
                        .filter(|piece| accrual(book, piece.owner))
                    {
                        push(out, piece)?;
                    }
                }
                return Ok(());
            }
            let owner = if post.attribution.owner != crate::Sym(0) {
                post.attribution.owner
            } else {
                if post.from.owned(book) {
                    post.from
                } else {
                    post.to
                }
                .owner(book)
            };
            let from = post.from.owned(book) && post.from.owner(book) == owner;
            let to = post.to.owned(book) && post.to.owner(book) == owner;
            let direction = match (from, to) {
                (true, false) => Some(Direction::Out),
                (false, true) => Some(Direction::In),
                (true, true) if book.is_a(post.attribution.purpose, "capital") => {
                    Some(if post.is_return() {
                        Direction::In
                    } else {
                        Direction::Out
                    })
                }
                (false, false)
                    if !post.from.owned(book)
                        && !post.to.owned(book)
                        && crate::model::PURPOSE_ROOTS
                            .iter()
                            .any(|root| book.is_a(post.attribution.purpose, root)) =>
                {
                    // Outside activity is attributed to its owner without moving their cash.
                    Some(if post.is_return() {
                        Direction::In
                    } else {
                        Direction::Out
                    })
                }
                _ => None,
            };
            let change = if post.is_return() {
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
                let Some(mut piece) = made(claim, settlement.claim) else {
                    continue;
                };
                let amount = settlement.amount.abs();
                let incoming = claim_direction(book, run, claim) == Direction::In;
                // A payment to the owner's cash replaces its own purpose. A
                // third-party cost keeps its own purpose alongside the claim.
                if if incoming == (change == Change::Recognize) {
                    to && !post.to.is_claim(book) && !post.to.is_debt(book)
                } else {
                    from && !post.from.is_claim(book) && !post.from.is_debt(book)
                } {
                    replaced = replaced.checked_add(amount).ok_or(Code::Overflow)?;
                }
                if !accrual(book, piece.owner) {
                    piece.measure = Measure::covered(
                        post.day,
                        crate::ledger::Amount::Known(Quantity::new(
                            amount,
                            claim.source.amount.unit,
                        )),
                        post.covers,
                    );
                    if settlement.amount < Money::ZERO {
                        piece.direction = piece.direction.map(Direction::reversed);
                    }
                    piece.change = change;
                    piece.origin = Origin::Cash {
                        post: id,
                        claim: settlement.claim,
                    };
                    piece.anchor = post.anchor;
                    piece.location = post.location;
                    push(out, piece)?;
                }
            }
            let original = run.original_motion(book, id).posting;
            let end = if original.from.owned(book) == post.is_return() {
                crate::ledger::End::Incoming
            } else {
                crate::ledger::End::Outgoing
            };
            let amount = post.amounts(run).at(end);
            let residual = amount.checked_sub(replaced).ok_or(Code::Overflow)?;
            if residual
                .known()
                .is_none_or(|quantity| quantity.value > Money::ZERO)
                || !settled
            {
                out.insert(
                    0,
                    Piece {
                        origin: Origin::Posting(id),
                        purpose: post.attribution.purpose,
                        object: post.attribution.object,
                        owner,
                        measure: Measure::covered(post.day, residual, post.covers),
                        direction,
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
    fn purpose_ids(&self) -> impl Iterator<Item = Fact> + '_ {
        Cursor::default().facts(self)
    }
    fn standalone_claims_from(&self, start: Cursor) -> impl Iterator<Item = Fact> + '_ {
        // Issued ranges are appended in claim order. Their physical postings
        // already represent the occasion; they do not recognize income again.
        let mut issued = self
            .postings
            .since(start.postings)
            .filter_map(|post| match post.cause {
                crate::ledger::PostingCause::Issued(rows) => Some(rows.indices()),
                _ => None,
            })
            .flatten()
            .peekable();
        (start.claims..self.claims.len())
            .filter(move |index| {
                if issued.peek() == Some(index) {
                    issued.next();
                    false
                } else {
                    true
                }
            })
            .map(|index| Fact::Claim(crate::ledger::ClaimId(index)))
    }
    fn purpose_ids_from(&self, start: Cursor) -> impl Iterator<Item = Fact> + '_ {
        self.standalone_claims_from(start)
            .chain(
                (start.postings..self.postings.len())
                    .map(|index| Fact::Posted(crate::ledger::PostId(index))),
            )
            .chain((start.written_off..self.written_off.len()).map(Fact::WrittenOff))
    }
    pub fn purpose_pieces<'a>(
        &'a self,
        book: &'a crate::Book,
    ) -> impl Iterator<Item = Result<Piece, (Code, crate::Location)>> + 'a {
        self.projected_pieces(book, self.purpose_ids(), |_| Ok(()))
    }
    pub(crate) fn purpose_occasions<'a>(
        &'a self,
        book: &'a crate::Book,
    ) -> impl Iterator<Item = Result<Piece, (Code, crate::Location)>> + 'a {
        self.projected_pieces(book, self.purpose_ids(), coalesce_occasions)
    }
    pub(crate) fn measured_pieces<'a>(
        &'a self,
        book: &'a crate::Book,
    ) -> impl Iterator<Item = Result<Piece, (Code, crate::Location)>> + 'a {
        let facts = self
            .postings
            .iter()
            .enumerate()
            .filter_map(|(index, post)| {
                matches!(post.cause, crate::ledger::PostingCause::Measured(_))
                    .then_some(Fact::Posted(crate::ledger::PostId(index)))
            });
        self.projected_pieces(book, facts, |_| Ok(()))
    }
    fn projected_pieces<'a>(
        &'a self,
        book: &'a crate::Book,
        mut facts: impl Iterator<Item = Fact> + 'a,
        finish: impl Fn(&mut Pieces) -> Result<(), Code> + 'a,
    ) -> impl Iterator<Item = Result<Piece, (Code, crate::Location)>> + 'a {
        let mut out = Pieces::new();
        let mut at = 0;
        std::iter::from_fn(move || {
            loop {
                if let Some(piece) = out.get(at).copied() {
                    at += 1;
                    return Some(Ok(piece));
                }
                let fact = facts.next()?;
                at = 0;
                if let Err(code) =
                    project(book, self, fact, &mut out).and_then(|_| finish(&mut out))
                {
                    out.clear();
                    return Some(Err((code, fact.location(self))));
                }
            }
        })
    }
}

/// A frontier over the canonical fact streams. Claim issuance is represented
/// by its physical posting; standalone opening and monitoring claims remain facts.
#[derive(Clone, Copy, Default, Eq, PartialEq)]
pub(crate) struct Cursor {
    claims: usize,
    postings: usize,
    written_off: usize,
}
impl Cursor {
    /// Physical operands keep posting-then-standalone-claim order. The issuing
    /// posting already represents its claim movement.
    pub(crate) fn motions(self, run: &crate::Run) -> impl Iterator<Item = Fact> + '_ {
        (self.postings..run.postings.len())
            .map(|index| Fact::Posted(crate::ledger::PostId(index)))
            .chain(run.standalone_claims_from(self))
    }
    pub fn now(run: &crate::Run) -> Self {
        Self {
            claims: run.claims.len(),
            postings: run.postings.len(),
            written_off: run.written_off.len(),
        }
    }
    pub fn facts(self, run: &crate::Run) -> impl Iterator<Item = Fact> + '_ {
        run.purpose_ids_from(self)
    }
}

/// Financial counting places are identities, not interned synthetic accounts.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub enum CountedAt {
    Account(crate::Sym),
    Claim {
        owner: crate::Sym,
        party: crate::Sym,
        incoming: bool,
    },
}
impl CountedAt {
    pub(crate) fn claim_incoming(
        book: &crate::Book,
        debtor: crate::Sym,
        creditor: crate::Sym,
        owner: crate::Sym,
    ) -> bool {
        if book.is_claim(creditor) {
            !book.is_debt(creditor)
        } else if book.is_claim(debtor) {
            !book.is_debt(debtor)
        } else {
            creditor == owner || book.owned(creditor) && book.owner(creditor) == owner
        }
    }
    pub(crate) fn for_claim(
        book: &crate::Book,
        debtor: crate::Sym,
        creditor: crate::Sym,
        owner: crate::Sym,
    ) -> Self {
        let incoming = Self::claim_incoming(book, debtor, creditor, owner);
        let (endpoint, party) = if incoming {
            (creditor, debtor)
        } else {
            (debtor, creditor)
        };
        if book.is_claim(endpoint) {
            Self::Account(endpoint)
        } else {
            Self::Claim {
                owner,
                party,
                incoming,
            }
        }
    }
    pub(crate) fn source_ends(self, debtor: crate::Sym, creditor: crate::Sym) -> (Self, Self) {
        match self {
            Self::Claim { incoming: true, .. } => (Self::Account(debtor), self),
            Self::Claim {
                incoming: false, ..
            } => (self, Self::Account(creditor)),
            Self::Account(_) => (Self::Account(debtor), Self::Account(creditor)),
        }
    }

    pub fn label(self) -> crate::Sym {
        match self {
            Self::Account(account) => account,
            Self::Claim { party, .. } => party,
        }
    }
    pub fn owned(self, book: &crate::Book) -> bool {
        match self {
            Self::Account(account) => book.owned(account),
            Self::Claim { .. } => true,
        }
    }
    /// Entity law boundaries contain asset places, never their debts or the
    /// outside world. Place subjects retain their ordinary account hierarchy.
    pub(crate) fn within_subject(self, book: &crate::Book, subject: crate::Sym, day: Day) -> bool {
        let entity = book
            .definitions
            .get(&subject)
            .is_some_and(|definition| definition.sort == crate::Sort::Entity);
        match self {
            Self::Account(account) => {
                (!entity || self.owned(book) && !self.is_debt(book))
                    && book.contains(subject, account, day)
            }
            Self::Claim {
                owner, incoming, ..
            } => entity && incoming && book.contains(subject, owner, day),
        }
    }
    pub fn owner(self, book: &crate::Book) -> crate::Sym {
        match self {
            Self::Account(account) => book.owner(account),
            Self::Claim { owner, .. } => owner,
        }
    }
    /// The declared kind of a physical account or canonical legal claim tab.
    pub fn kind(self, book: &crate::Book) -> Option<crate::Sym> {
        match self {
            Self::Account(account) => book
                .definitions
                .get(&account)
                .map(|definition| definition.kind),
            Self::Claim { incoming, .. } => book.names.get_in(
                crate::Namespace::Kind,
                if incoming { "claim" } else { "debt-claim" },
            ),
        }
    }
    pub fn is_claim(self, book: &crate::Book) -> bool {
        match self {
            Self::Account(account) => book.is_claim(account),
            Self::Claim { .. } => true,
        }
    }
    pub fn is_debt(self, book: &crate::Book) -> bool {
        match self {
            Self::Account(account) => book.is_debt(account),
            Self::Claim { incoming, .. } => !incoming,
        }
    }
    pub fn title(self) -> crate::Sym {
        match self {
            Self::Account(account) => account,
            Self::Claim { owner, .. } => owner,
        }
    }
    pub fn claim(run: &crate::Run, claim: &crate::ledger::Claim) -> Self {
        claim.place(run)
    }
}
impl Piece {
    pub fn measure_action(self, run: &crate::Run) -> Option<crate::MeasureAction> {
        match self.origin {
            Origin::Posting(id) => match run.postings[id.0].cause {
                crate::ledger::PostingCause::Measured(action) => Some(action),
                _ => None,
            },
            _ => None,
        }
    }
    pub fn has_claim(self) -> bool {
        !matches!(self.origin, Origin::Posting(_))
    }
    pub fn claim(self, run: &crate::Run) -> Option<crate::ledger::ClaimId> {
        match self.origin {
            Origin::Claim(claim) | Origin::Cash { claim, .. } => Some(claim),
            Origin::Off(index) => Some(run.written_off[index].claim),
            Origin::Posting(_) => None,
        }
    }
    /// Original claims and writeoffs use their logical tab; cash recognition
    /// borrows its actual payment pair while retaining the claim's title.
    pub fn ends(self, run: &crate::Run) -> (crate::ledger::Place, crate::ledger::Place) {
        match self.origin {
            Origin::Claim(id) => run.claims[id.0].source_ends(run),
            Origin::Off(index) => run.written_off[index].claim(run).source_ends(run),
            Origin::Cash { post, .. } | Origin::Posting(post) => {
                let posting = &run.postings[post.0];
                (posting.from, posting.to)
            }
        }
    }
    /// Returns keep their source pair for matching a habit or contract. Their
    /// physical reversal and counted sign remain on the actual posting.
    pub fn source_ends(
        self,
        book: &crate::Book,
        run: &crate::Run,
    ) -> (crate::ledger::Place, crate::ledger::Place) {
        match self.origin {
            Origin::Cash { post, .. } | Origin::Posting(post) => {
                let posting = run.original_motion(book, post).posting;
                (posting.from, posting.to)
            }
            _ => self.ends(run),
        }
    }
    pub fn counted_direction(self, book: &crate::Book, run: &crate::Run) -> Option<Direction> {
        if self.measure_action(run).is_some() {
            return None;
        }
        if self.has_claim() {
            return self.direction;
        }
        let ends = self.source_ends(book, run);
        if !ends.0.owned(book) && !ends.1.owned(book) {
            // The canonical outside direction already includes this return's course.
            return self.direction;
        }
        let direction = if ends.0.owned(book) {
            Some(Direction::Out)
        } else if ends.1.owned(book) {
            Some(Direction::In)
        } else {
            None
        };
        if self.change == Change::TakeBack {
            direction.map(Direction::reversed)
        } else {
            direction
        }
    }
    pub fn counted_sign(self, book: &crate::Book, run: &crate::Run) -> i32 {
        Self {
            direction: self.counted_direction(book, run),
            ..self
        }
        .sign(book)
    }
    pub fn counted_at(self, book: &crate::Book, run: &crate::Run) -> CountedAt {
        if let Some(id) = self.claim(run) {
            CountedAt::claim(run, &run.claims[id.0])
        } else {
            let ends = self.source_ends(book, run);
            if ends.0.owned(book) {
                ends.0
            } else if ends.1.owned(book) {
                ends.1
            } else {
                // A counting title, not an inventory position or physical endpoint.
                CountedAt::Account(self.owner)
            }
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Counted {
    pub place: CountedAt,
    pub purpose: crate::Sym,
    pub object: crate::Sym,
    pub owner: crate::Sym,
    pub measure: Measure,
    pub sign: i32,
    pub direction: Direction,
    pub anchor: crate::Anchor,
    pub location: crate::Location,
}
impl Counted {
    /// Raw movement at the counted financial place, before purpose orientation.
    pub fn signed(self) -> Result<Quantity, Code> {
        let direction = match self.direction {
            Direction::In => 1,
            Direction::Out => -1,
        };
        self.measure
            .quantity
            .value
            .checked_mul(Money::from(direction))
            .map(|value| Quantity::new(value, self.measure.quantity.unit))
            .ok_or(Code::Overflow)
    }
}
impl crate::Run {
    /// Aggregate eligible atomic pieces only within their financial tab and
    /// source occasion, before ownership allocation, FX and time recognition.
    pub fn counted_pieces<'a>(
        &'a self,
        book: &'a crate::Book,
        wanted: impl Fn(&Piece) -> bool + 'a,
    ) -> impl Iterator<Item = Result<Counted, (Code, crate::Location)>> + 'a {
        let mut facts = self.purpose_ids().filter(|fact| {
            !matches!(fact, Fact::Posted(id)
                if matches!(self.postings[id.0].cause, crate::ledger::PostingCause::Measured(_)))
        });
        let mut pieces = Pieces::new();
        let mut out = smallvec::SmallVec::<[Counted; 4]>::new();
        let mut at = 0;
        std::iter::from_fn(move || {
            loop {
                if let Some(piece) = out.get(at).copied() {
                    at += 1;
                    return Some(Ok(piece));
                }
                out.clear();
                at = 0;
                let fact = facts.next()?;
                if let Err(code) = project(book, self, fact, &mut pieces) {
                    return Some(Err((code, fact.location(self))));
                }
                for piece in pieces.iter().filter(|piece| wanted(piece)) {
                    let Some(direction) = piece.counted_direction(book, self) else {
                        continue;
                    };
                    let next = Counted {
                        place: piece.counted_at(book, self),
                        purpose: piece.purpose,
                        object: piece.object,
                        owner: piece.owner,
                        measure: match piece
                            .measure
                            .try_map_quantity(|amount| amount.known().ok_or(Code::Inference))
                        {
                            Ok(measure) => measure,
                            Err(code) => {
                                out.clear();
                                return Some(Err((code, piece.location)));
                            }
                        },
                        sign: piece.counted_sign(book, self),
                        direction,
                        anchor: piece.anchor,
                        location: piece.location,
                    };
                    if let Some(previous) = out.iter_mut().find(|previous| {
                        previous.place == next.place
                            && previous.purpose == next.purpose
                            && previous.object == next.object
                            && previous.owner == next.owner
                            && previous.sign == next.sign
                            && previous.direction == next.direction
                            && previous.measure.quantity.unit == next.measure.quantity.unit
                            && previous.measure.support == next.measure.support
                    }) {
                        let Some(quantity) =
                            previous.measure.quantity.checked_add(next.measure.quantity)
                        else {
                            out.clear();
                            return Some(Err((Code::Overflow, next.location)));
                        };
                        previous.measure.quantity = quantity;
                    } else {
                        out.push(next);
                    }
                }
            }
        })
    }
}

#[cfg(test)]
mod knowledge_tests {
    use super::*;
    use crate::ledger::Amount;

    #[test]
    fn clipping_keeps_support_independent_of_numeric_knowledge() {
        let occurred: Day = "2026-01-05".parse().unwrap();
        let first: Day = "2026-02-01".parse().unwrap();
        let last: Day = "2026-02-28".parse().unwrap();
        let measure = Measure::covered(
            occurred,
            Amount::Unknown(crate::Sym(1)),
            Some((first, last)),
        );
        let january = measure.recognize_with(
            "2026-01-01".parse().unwrap(),
            "2026-01-31".parse().unwrap(),
            Recognition::AccrualRounded,
            2,
            |_, _| panic!("out-of-window knowledge must not be requested"),
        );
        assert_eq!(january, Ok(Money::ZERO));
        assert_eq!(
            measure.recognize(first, first, Recognition::AccrualRounded, 2, |_, _| {
                panic!("unknown quantities must not reach FX")
            }),
            Err(Code::Inference),
        );
        assert_eq!(
            measure.support,
            Support::Over {
                from: first,
                until: last
            }
        );
        assert_eq!(
            measure.recognize_with(occurred, occurred, Recognition::Cash, 2, |_, day| {
                assert_eq!(day, occurred);
                Err(Code::Inference)
            },),
            Err(Code::Inference),
        );
    }

    #[test]
    fn coalescing_a_known_replacement_preserves_unknown_residual_and_support() {
        let day: Day = "2026-01-05".parse().unwrap();
        let first: Day = "2026-02-01".parse().unwrap();
        let last: Day = "2026-02-28".parse().unwrap();
        let unit = crate::Sym(1);
        let piece = Piece {
            origin: Origin::Posting(crate::ledger::PostId(0)),
            purpose: crate::Sym(2),
            object: crate::Sym(0),
            owner: crate::Sym(3),
            measure: Measure::covered(day, Amount::Unknown(unit), Some((first, last))),
            direction: Some(Direction::Out),
            change: Change::Recognize,
            anchor: crate::Anchor::default(),
            location: crate::Location::default(),
        };
        let mut pieces = Pieces::from_slice(&[
            piece,
            Piece {
                measure: piece
                    .measure
                    .map_quantity(|_| Amount::Known(Quantity::new(Money::from(3), unit))),
                ..piece
            },
        ]);
        coalesce_occasions(&mut pieces).unwrap();
        assert_eq!(pieces.len(), 1);
        assert_eq!(pieces[0].measure.quantity, Amount::Unknown(unit));
        assert_eq!(
            pieces[0].measure.support,
            Support::Over {
                from: first,
                until: last
            }
        );
    }
}
