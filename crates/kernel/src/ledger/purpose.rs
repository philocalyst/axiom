//! Memoized legal windows over canonical recognition facts. Cells contain only
//! a projection and cursors; the ledger remains the authority for every amount.
use super::*;
use crate::recognition::{Cursor as Through, Pieces, Recognition};
use std::{collections::BTreeSet, sync::Mutex};

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub(super) enum Target {
    Purpose { owner: Sym, purpose: Sym },
    In(Sym),
    Out(Sym),
    InKind { owner: Sym, kind: Sym },
    OutKind { owner: Sym, kind: Sym },
    Gain,
}
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Window {
    pub target: Target,
    pub policy: Recognition,
    pub from: Day,
    pub until: Day,
}
impl Window {
    fn earlier(self, rows: &BTreeMap<Self, Reading>) -> Option<(&Self, &Reading)> {
        rows.range(..self).next_back().filter(|(key, reading)| {
            key.target == self.target
                && key.policy == self.policy
                && reading.until.is_some_and(|day| day < self.from)
                && reading.exact.is_some()
        })
    }
    fn value(
        self,
        book: &Book,
        run: &Run,
        measure: crate::recognition::Measure<Amount>,
        sign: i32,
    ) -> Result<Money, Code> {
        if sign == 0 {
            return Ok(Money::ZERO);
        }
        measure
            .recognize_with(
                self.from,
                self.until,
                self.policy,
                book.precision(book.base),
                |amount, day| {
                    run.convert(amount.known().ok_or(Code::Inference)?, book.base, day)
                        .ok_or(Code::MissingPrice)
                },
            )?
            .checked_mul(Money::from(sign))
            .ok_or(Code::Overflow)
    }
    fn support(self, measure: crate::recognition::Measure<Amount>) -> (Day, Day) {
        use crate::recognition::Support;
        match if self.policy == Recognition::Cash {
            Support::On(measure.occurred)
        } else {
            measure.support
        } {
            Support::On(day) => (day, day),
            Support::Over { from, until } => (from, until),
        }
    }
    fn project(
        self,
        book: &Book,
        run: &Run,
        fact: crate::recognition::Fact,
        mut read: impl FnMut(crate::recognition::Measure<Amount>, i32) -> Result<(), Code>,
    ) -> Result<(), Code> {
        use crate::recognition::{Fact, Measure};
        match self.target {
            Target::Purpose { owner, purpose } => {
                let mut pieces = Pieces::new();
                crate::recognition::project(book, run, fact, &mut pieces)?;
                crate::recognition::coalesce_occasions(&mut pieces)?;
                for piece in pieces.iter().filter(|piece| {
                    piece.owner == owner
                        && (piece.purpose == purpose
                            || book.is_a(piece.purpose, book.text(purpose)))
                }) {
                    read(piece.measure, piece.sign(book))?;
                }
            }
            Target::Gain => {
                if let Fact::Posted(id) = fact {
                    let post = &run.postings[id.0];
                    read(
                        Measure::impulse(
                            post.day,
                            post.gain(run).map_or(Amount::Unknown(book.base), |gain| {
                                Amount::Known(Quantity::new(gain, book.base))
                            }),
                        ),
                        1,
                    )?;
                }
            }
            Target::In(_) | Target::Out(_) | Target::InKind { .. } | Target::OutKind { .. } => {
                let Some((from, to)) = fact.places(run) else {
                    return Ok(());
                };
                let measure = match fact {
                    Fact::Posted(id) => run.postings[id.0].measure(
                        run,
                        if matches!(self.target, Target::In(_) | Target::InKind { .. }) {
                            End::Incoming
                        } else {
                            End::Outgoing
                        },
                    ),
                    Fact::Claim(id)
                        if !matches!(run.claims[id.0].source.origin, ClaimOrigin::Opening) =>
                    {
                        run.claims[id.0].measure().map_quantity(Amount::Known)
                    }
                    _ => return Ok(()),
                };
                let incoming = matches!(self.target, Target::In(_) | Target::InKind { .. });
                let (end, other) = if incoming { (to, from) } else { (from, to) };
                let selected = match self.target {
                    Target::In(subject) | Target::Out(subject) => {
                        end.within_subject(book, subject, measure.occurred)
                            && !other.within_subject(book, subject, measure.occurred)
                    }
                    Target::InKind { owner, kind } | Target::OutKind { owner, kind } => {
                        end != other
                            && end.owner(book) == owner
                            && end
                                .kind(book)
                                .is_some_and(|found| book.is_a(found, book.text(kind)))
                    }
                    _ => unreachable!("physical total target"),
                };
                if selected {
                    read(measure, 1)?;
                }
            }
        }
        Ok(())
    }
    fn visit(
        self,
        run: &Run,
        through: Through,
        mut read: impl FnMut(crate::recognition::Fact) -> Result<(), Code>,
    ) -> Result<(), Code> {
        if matches!(self.target, Target::Purpose { .. }) {
            for fact in through.facts(run) {
                read(fact)?;
            }
        } else {
            for fact in through.motions(run) {
                read(fact)?;
            }
        }
        Ok(())
    }
}
/// A common-scale absolute bound proves every ordering of additions exact.
/// If it does not fit Decimal's 96-bit mantissa, use the original ordered read.
#[derive(Clone, Copy, Default)]
struct Exact {
    sum: i128,
    absolute: u128,
    scale: u32,
}
impl Exact {
    fn add(self, value: Money) -> Option<Self> {
        let scale = self.scale.max(value.scale());
        let existing = 10_i128.checked_pow(scale - self.scale)?;
        let added = value
            .mantissa()
            .checked_mul(10_i128.checked_pow(scale - value.scale())?)?;
        let absolute = self
            .absolute
            .checked_mul(existing as u128)?
            .checked_add(added.unsigned_abs())?;
        if absolute > Money::MAX.mantissa() as u128 {
            return None;
        }
        Some(Self {
            sum: self.sum.checked_mul(existing)?.checked_add(added)?,
            absolute,
            scale,
        })
    }
    fn value(self) -> Money {
        Money::from_i128_with_scale(self.sum, self.scale)
    }
}
#[derive(Clone, Default)]
struct Reading {
    through: Through,
    exact: Option<Exact>,
    observed: bool,
    latest_fx: Option<Day>,
    until: Option<Day>,
    pending: Option<Day>,
    // Short covered supports stay inline through transaction snapshots.
    active: smallvec::SmallVec<[crate::recognition::Fact; 16]>,
}
impl Reading {
    fn empty() -> Self {
        Self {
            exact: Some(Exact::default()),
            ..Self::default()
        }
    }
}
#[derive(Clone, Default)]
struct Cache {
    prefix: Option<Arc<BTreeMap<Window, Reading>>>,
    current: BTreeMap<Window, Reading>,
    carries: BTreeMap<CarryKey, CarryState>,
    carry_prefix: Option<Arc<BTreeMap<CarryKey, CarryState>>>,
    carry_rows: BTreeMap<(CarryKey, Day), CarryRow>,
    carry_rows_prefix: Option<Arc<BTreeMap<(CarryKey, Day), CarryRow>>>,
    #[cfg(test)]
    evaluations: usize,
    undo: Vec<Change>,
    previous_readings: Vec<Reading>,
}
#[derive(Clone)]
enum Change {
    Window(Window, bool),
    Carry(CarryKey, Option<CarryState>),
    CarryRow((CarryKey, Day), Option<CarryRow>),
}
pub(super) type CarryKey = (u32, Sym, Day);
#[derive(Clone, Copy, Default)]
struct CarryState {
    through: Through,
    last: Option<Day>,
}
#[derive(Clone, Copy)]
struct CarryRow {
    sum: Money,
    reach: Option<Day>,
    fx: Option<Day>,
}
pub(super) struct CarryCursor {
    pub cursor: Option<Day>,
    pub sum: Money,
    last: Option<Day>,
}
impl Cache {
    fn carry_before(&self, key: CarryKey, day: Day) -> Option<(Day, CarryRow)> {
        let range = (key, Day::MIN)..=(key, day);
        let current = self.carry_rows.range(range.clone()).next_back();
        let prefix = self
            .carry_rows_prefix
            .as_deref()
            .and_then(|rows| rows.range(range).next_back());
        prefix
            .into_iter()
            .chain(current)
            .max_by_key(|((_, end), _)| *end)
            .map(|((_, end), row)| (*end, *row))
    }
    fn save_window(&mut self, key: Window, previous: Option<Reading>) {
        let present = previous.is_some();
        self.previous_readings.extend(previous);
        self.undo.push(Change::Window(key, present));
    }
    fn carry_row(&self, key: CarryKey, end: Day) -> CarryRow {
        *self
            .carry_rows
            .get(&(key, end))
            .or_else(|| {
                self.carry_rows_prefix
                    .as_deref()
                    .and_then(|rows| rows.get(&(key, end)))
            })
            .expect("carry frontier has a cumulative cell")
    }
    fn carry(&self, key: CarryKey) -> CarryState {
        self.carries
            .get(&key)
            .or_else(|| self.carry_prefix.as_deref().and_then(|rows| rows.get(&key)))
            .copied()
            .unwrap_or_default()
    }
    fn save_carry(&mut self, key: CarryKey, state: CarryState) {
        let previous = self.carries.insert(key, state);
        self.undo.push(Change::Carry(key, previous));
    }
}
#[derive(Default)]
pub(super) struct Totals(Mutex<Cache>);
impl Clone for Totals {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.0.lock().unwrap().clone()))
    }
}
impl Totals {
    #[cfg(test)]
    pub(super) fn note_evaluation(&self) {
        self.0.lock().unwrap().evaluations += 1;
    }
    #[cfg(test)]
    pub(super) fn evaluations(&self) -> usize {
        self.0.lock().unwrap().evaluations
    }
    pub fn mark(&self) -> usize {
        self.0.lock().unwrap().undo.len()
    }
    pub fn commit(&self) {
        let mut cache = self.0.lock().unwrap();
        cache.undo.clear();
        cache.previous_readings.clear();
    }
    pub fn rollback(&self, mark: usize) {
        let mut cache = self.0.lock().unwrap();
        while cache.undo.len() > mark {
            match cache.undo.pop().unwrap() {
                Change::Window(key, present) => {
                    let previous = present.then(|| cache.previous_readings.pop().unwrap());
                    if let Some(previous) = previous {
                        cache.current.insert(key, previous);
                    } else {
                        cache.current.remove(&key);
                    }
                }
                Change::Carry(key, previous) => {
                    if let Some(previous) = previous {
                        cache.carries.insert(key, previous);
                    } else {
                        cache.carries.remove(&key);
                    }
                }
                Change::CarryRow(key, previous) => {
                    if let Some(previous) = previous {
                        cache.carry_rows.insert(key, previous);
                    } else {
                        cache.carry_rows.remove(&key);
                    }
                }
            }
        }
    }
    pub fn invalidate(&self, day: Day) {
        let mut cache = self.0.lock().unwrap();
        let mut keys: Vec<_> = cache
            .current
            .keys()
            .copied()
            .chain(cache.prefix.iter().flat_map(|rows| rows.keys().copied()))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        for key in keys {
            let reading = cache
                .current
                .get(&key)
                .or_else(|| cache.prefix.as_deref().and_then(|rows| rows.get(&key)))
                .unwrap();
            if !reading.latest_fx.is_some_and(|latest| day <= latest) {
                continue;
            }
            let previous = cache.current.insert(key, Reading::empty());
            cache.save_window(key, previous);
        }
        let keys: BTreeSet<_> = cache
            .carries
            .keys()
            .copied()
            .chain(
                cache
                    .carry_prefix
                    .iter()
                    .flat_map(|rows| rows.keys().copied()),
            )
            .collect();
        for key in keys {
            let mut state = cache.carry(key);
            let original = state.last;
            while let Some(last) = state.last {
                let row = cache.carry_row(key, last);
                if !row.fx.is_some_and(|latest| day <= latest) {
                    break;
                }
                state.last = last
                    .add_days(-1)
                    .and_then(|day| cache.carry_before(key, day).map(|(end, _)| end));
            }
            if state.last != original {
                cache.save_carry(key, state);
            }
        }
    }
    pub fn seal(&self) {
        let mut cache = self.0.lock().unwrap();
        fn seal<K: Clone + Ord, V: Clone>(
            prefix: &mut Option<Arc<BTreeMap<K, V>>>,
            current: &mut BTreeMap<K, V>,
        ) {
            if current.is_empty() {
                return;
            }
            let mut rows = prefix.as_deref().cloned().unwrap_or_default();
            rows.append(current);
            *prefix = Some(Arc::new(rows));
        }
        let Cache {
            prefix,
            current,
            carries,
            carry_prefix,
            carry_rows,
            carry_rows_prefix,
            ..
        } = &mut *cache;
        seal(prefix, current);
        seal(carry_prefix, carries);
        seal(carry_rows_prefix, carry_rows);
        cache.undo.clear();
        cache.previous_readings.clear();
    }
    pub fn carry(&self, book: &Book, run: &Run, key: CarryKey, day: Day) -> CarryCursor {
        let mut cache = self.0.lock().unwrap();
        let mut state = cache.carry(key);
        let through = Through::now(run);
        if state.through != through {
            if state
                .last
                .is_some_and(|id| cache.carry_row(key, id).reach.is_some())
                && let Some(first) = earliest(book, run, state.through)
            {
                while let Some(last) = state.last {
                    let row = cache.carry_row(key, last);
                    if !row.reach.is_some_and(|reach| reach >= first) {
                        break;
                    }
                    state.last = last
                        .add_days(-1)
                        .and_then(|day| cache.carry_before(key, day).map(|(end, _)| end));
                }
            }
            state.through = through;
            cache.save_carry(key, state);
        }
        // Every cell through the valid frontier has been recomputed in order.
        // The ordered index also serves old report dates without replaying or
        // walking every later segment.
        let row = state
            .last
            .and_then(|last| cache.carry_before(key, last.min(day)));
        CarryCursor {
            cursor: row.map_or(Some(key.2), |(end, _)| end.add_days(1)),
            sum: row.map_or(Money::ZERO, |(_, row)| row.sum),
            last: row.map(|(end, _)| end),
        }
    }
    pub fn carry_complete(
        &self,
        key: CarryKey,
        cursor: &mut CarryCursor,
        end: Day,
        sum: Money,
        plan: crate::budget::Plan,
    ) {
        let mut cache = self.0.lock().unwrap();
        let mut state = cache.carry(key);
        // Historical report reads may borrow a predecessor without replacing
        // a later, still-valid frontier.
        if state.last != cursor.last {
            return;
        }
        let old = cursor.last.map(|id| cache.carry_row(key, id));
        let max = |a: Option<Day>, b: Option<Day>| a.into_iter().chain(b).max();
        let row = CarryRow {
            sum,
            reach: max(old.and_then(|row| row.reach), plan.reach(end, end)),
            fx: max(old.and_then(|row| row.fx), plan.fx(end)),
        };
        cache.save_carry(key, state);
        let previous = cache.carry_rows.insert((key, end), row);
        cache.undo.push(Change::CarryRow((key, end), previous));
        state.last = Some(end);
        cache.carries.insert(key, state);
        cursor.last = Some(end);
    }
    fn advance(&self, book: &Book, run: &Run, window: Window, until: Day) -> (Option<Exact>, bool) {
        let mut cache = self.0.lock().unwrap();
        let end = Through::now(run);
        let cached = cache
            .current
            .get(&window)
            .or_else(|| cache.prefix.as_deref().and_then(|rows| rows.get(&window)));
        if let Some(reading) = cached
            && reading.through == end
            && reading.until == Some(until)
        {
            return (reading.exact, reading.observed);
        }
        let mut reading = cached.cloned().unwrap_or_else(|| {
            // Past windows have already visited the prefix. Only their
            // uncompleted support can reach this later window.
            let current = window.earlier(&cache.current);
            let prefix = cache
                .prefix
                .as_deref()
                .and_then(|rows| window.earlier(rows));
            current
                .into_iter()
                .chain(prefix)
                .max_by_key(|(key, _)| **key)
                .map_or_else(Reading::empty, |(_, previous)| Reading {
                    through: previous.through,
                    until: previous.until,
                    active: previous.active.clone(),
                    ..Reading::empty()
                })
        });
        if reading.until.is_some_and(|previous| until < previous) {
            reading = Reading::empty();
        }
        let query = Window { until, ..window };
        let previous = reading.until;
        if previous != Some(until) {
            reading.pending = None;
        }
        let mut active = std::mem::take(&mut reading.active);
        let mut advance = |fact, old: bool| {
            let mut active = false;
            let result = window.project(book, run, fact, |measure, sign| {
                let (first, last) = window.support(measure);
                active |= last > until;
                if last > until {
                    reading.pending =
                        Some(reading.pending.map_or(first, |pending| pending.min(first)));
                }
                let overlaps = first <= until && last >= window.from;
                reading.observed |= overlaps;
                if overlaps && measure.quantity.unit() != book.base {
                    reading.latest_fx = Some(
                        reading
                            .latest_fx
                            .map_or(measure.occurred, |day| day.max(measure.occurred)),
                    );
                }
                reading.exact = reading.exact.and_then(|sum| {
                    let value = query.value(book, run, measure, sign).ok()?;
                    let change = if old {
                        value.checked_sub(
                            Window {
                                until: previous.unwrap(),
                                ..window
                            }
                            .value(book, run, measure, sign)
                            .ok()?,
                        )?
                    } else {
                        value
                    };
                    sum.add(change)
                });
                Ok(())
            });
            if result.is_err() {
                reading.exact = None;
            }
            active
        };
        if previous != Some(until) {
            active.retain(|fact| advance(*fact, true));
        }
        window
            .visit(run, reading.through, |fact| {
                if advance(fact, false) {
                    active.push(fact);
                }
                Ok(())
            })
            .unwrap();
        reading.active = active;
        reading.through = end;
        reading.until = Some(until);
        let result = (reading.exact, reading.observed);
        let previous = cache.current.insert(window, reading);
        cache.save_window(window, previous);
        result
    }
    pub fn read(&self, book: &Book, run: &Run, window: Window) -> Result<Money, Code> {
        self.read_through(book, run, window, window.until)
    }
    pub fn read_through(
        &self,
        book: &Book,
        run: &Run,
        window: Window,
        until: Day,
    ) -> Result<Money, Code> {
        self.advance(book, run, window, until).0.map_or_else(
            || total(book, run, Window { until, ..window }),
            |sum| Ok(sum.value()),
        )
    }
    /// The same sparse unfinished support that advances a window tells the
    /// agenda when a checked read can acquire value in a later window.
    pub fn next_window(
        &self,
        book: &Book,
        run: &Run,
        window: Window,
        period: crate::expr::ReadPeriod,
        after: Day,
    ) -> Option<Day> {
        let (from, until) = period.window(after);
        let window = Window {
            from,
            until,
            ..window
        };
        self.advance(book, run, window, until);
        let cache = self.0.lock().unwrap();
        let reading = cache
            .current
            .get(&window)
            .or_else(|| cache.prefix.as_deref().and_then(|rows| rows.get(&window)))?;
        let next = until.add_days(1)?;
        Some(period.window(reading.pending?.max(next)).0.max(next))
    }
    pub fn observed(&self, book: &Book, run: &Run, window: Window) -> bool {
        self.advance(book, run, window, window.until).1
    }
}
/// Earliest valid-time support introduced since this recurrence's last read.
/// Physical totals include unpurposed motions; legal totals additionally use
/// the canonical projector's issue, settlement, reversal and write-off pieces.
fn earliest(book: &Book, run: &Run, through: Through) -> Option<Day> {
    let mut first = None;
    let mut pieces = Pieces::new();
    let mut measure = |measure: crate::recognition::Measure<Amount>| {
        let start = match measure.support {
            crate::recognition::Support::On(day) => day,
            crate::recognition::Support::Over { from, .. } => from,
        }
        .min(measure.occurred);
        first = Some(first.map_or(start, |day: Day| day.min(start)));
    };
    for fact in through.facts(run) {
        match fact {
            crate::recognition::Fact::Posted(id) => {
                measure(run.postings[id.0].measure(run, End::Outgoing))
            }
            crate::recognition::Fact::Claim(id) => {
                measure(run.claims[id.0].measure().map_quantity(Amount::Known))
            }
            _ => {}
        }
        if crate::recognition::project(book, run, fact, &mut pieces).is_err() {
            return Some(Day::MIN);
        }
        for piece in pieces.iter() {
            measure(piece.measure);
        }
    }
    first
}
pub(super) fn total(book: &Book, run: &Run, window: Window) -> Result<Money, Code> {
    let mut sum = Money::ZERO;
    window.visit(run, Through::default(), |fact| {
        window.project(book, run, fact, |measure, sign| {
            sum = sum
                .checked_add(window.value(book, run, measure, sign)?)
                .ok_or(Code::Overflow)?;
            Ok(())
        })
    })?;
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claim_issuance_and_its_posting_share_one_incremental_fact() {
        let book = crate::compile(vec![Source::new(
            "claims.ax",
            "base USD\nentity me\n  books accrual\nentity client\naccount checking\npurpose earned : income\n2026-01-02 client owes me 30 USD #earned ^invoice\n2026-01-03 checking <- client 10 USD\n2026-01-04 ^invoice waived\n2026-01-05 client owes me 15 USD #earned\n",
        )]);
        let window = Window {
            target: Target::Purpose {
                owner: book.names.get("me").unwrap(),
                purpose: book.names.get_in(Namespace::Purpose, "earned").unwrap(),
            },
            from: "2026-01-01".parse().unwrap(),
            until: "2026-01-31".parse().unwrap(),
            policy: Recognition::AccrualRounded,
        };
        let totals = Totals::default();
        for (day, expected) in [
            ("2026-01-02", 30),
            ("2026-01-03", 30),
            ("2026-01-04", 10),
            ("2026-01-05", 25),
        ] {
            let run = evaluate(&book, day.parse().unwrap());
            assert!(!run.has_errors(), "{:?}", run.diagnostics);
            assert_eq!(totals.read(&book, &run, window), Ok(Money::from(expected)));
            assert_eq!(total(&book, &run, window), Ok(Money::from(expected)));
            totals.commit();
        }
    }

    #[test]
    fn interleaved_claims_cannot_hide_a_canonical_overflow() {
        let source = format!(
            "base USD\nentity me\n  books accrual\nentity vendor\npurpose guarded-expense : spending\n2026-01-01 me owes vendor {} USD #guarded-expense ^first\n2026-01-02 ^first waived\n2026-01-03 me owes vendor {} USD #guarded-expense ^second\n",
            Money::MAX,
            Money::MAX,
        );
        let book = crate::compile(vec![Source::new("overflow.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let totals = Totals::default();
        let window = Window {
            target: Target::Purpose {
                owner: book.names.get("me").unwrap(),
                purpose: book
                    .names
                    .get_in(Namespace::Purpose, "guarded-expense")
                    .unwrap(),
            },
            from: "2026-01-01".parse().unwrap(),
            until: "2026-01-31".parse().unwrap(),
            policy: Recognition::AccrualRounded,
        };
        for (day, expected) in [
            ("2026-01-01", Ok(Money::MAX)),
            ("2026-01-02", Ok(Money::ZERO)),
            ("2026-01-03", Err(Code::Overflow)),
        ] {
            let run = evaluate(&book, day.parse().unwrap());
            assert_eq!(totals.read(&book, &run, window), expected);
            assert_eq!(total(&book, &run, window), expected);
            totals.commit();
        }
    }

    #[test]
    fn rolled_back_cells_share_the_prefix_and_reuse_its_exact_frontier() {
        let book = crate::compile(vec![Source::new(
            "prefix.ax",
            "base USD\naccount checking\nentity merchant\npurpose guarded-expense : spending\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> merchant 10 USD #guarded-expense\n2026-01-03 checking -> merchant 20 USD #guarded-expense\n",
        )]);
        let window = Window {
            target: Target::Purpose {
                owner: book.owner(book.names.get("checking").unwrap()),
                purpose: book
                    .names
                    .get_in(Namespace::Purpose, "guarded-expense")
                    .unwrap(),
            },
            from: "2026-01-01".parse().unwrap(),
            until: "2026-01-31".parse().unwrap(),
            policy: Recognition::AccrualRounded,
        };
        let prefix = evaluate(&book, "2026-01-02".parse().unwrap());
        let suffix = evaluate(&book, "2026-01-03".parse().unwrap());
        let totals = Totals::default();
        assert_eq!(totals.read(&book, &prefix, window), Ok(Money::from(10)));
        totals.seal();
        let worker = totals.clone();
        assert!(Arc::ptr_eq(
            totals.0.lock().unwrap().prefix.as_ref().unwrap(),
            worker.0.lock().unwrap().prefix.as_ref().unwrap()
        ));
        for _ in 0..20 {
            let mark = worker.mark();
            assert_eq!(worker.read(&book, &suffix, window), Ok(Money::from(30)));
            worker.rollback(mark);
            assert!(worker.0.lock().unwrap().current.is_empty());
            assert_eq!(worker.read(&book, &prefix, window), Ok(Money::from(10)));
        }
    }
}

#[cfg(test)]
mod moving_tests {
    use super::*;

    #[test]
    fn covered_operands_advance_and_cross_windows_without_a_new_motion() {
        let book = crate::compile(vec![Source::new(
            "covered.ax",
            "base USD\naccount checking\nentity merchant\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> merchant 0.03 USD for 2026-01-30..2026-02-02\n",
        )]);
        let run = evaluate(&book, "2026-01-02".parse().unwrap());
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let totals = Totals::default();
        let january = Window {
            target: Target::Out(book.names.get("checking").unwrap()),
            from: "2026-01-01".parse().unwrap(),
            until: "2026-01-31".parse().unwrap(),
            policy: Recognition::AccrualRounded,
        };
        for (day, expected) in [
            ("2026-01-02", "0"),
            ("2026-01-30", "0.01"),
            ("2026-01-31", "0.02"),
        ] {
            assert_eq!(
                totals.read_through(&book, &run, january, day.parse().unwrap()),
                Ok(expected.parse().unwrap())
            );
            totals.commit();
        }
        totals.seal();
        let worker = totals.clone();
        let february = Window {
            from: "2026-02-01".parse().unwrap(),
            until: "2026-02-28".parse().unwrap(),
            ..january
        };
        let mark = worker.mark();
        assert_eq!(
            worker.read_through(&book, &run, february, "2026-02-01".parse().unwrap()),
            Ok(Money::ZERO)
        );
        assert_eq!(
            worker.read(&book, &run, february),
            Ok("0.01".parse().unwrap())
        );
        worker.rollback(mark);
        assert_eq!(
            worker.read(&book, &run, february),
            Ok("0.01".parse().unwrap())
        );
        assert_eq!(
            worker.read_through(&book, &run, january, "2026-01-30".parse().unwrap()),
            Ok("0.01".parse().unwrap())
        );
    }

    #[test]
    fn foreign_windows_reprice_and_restore_through_the_existing_undo() {
        let book = crate::compile(vec![Source::new(
            "fx.ax",
            "base USD\naccount checking\nentity merchant\nopening 2026-01-01\n  checking 100 EUR basis 100 USD\n2026-01-01 EUR = 1 USD\n2026-01-02 checking -> merchant 10 EUR\n",
        )]);
        let mut run = evaluate(&book, "2026-01-02".parse().unwrap());
        let totals = Totals::default();
        let window = Window {
            target: Target::Out(book.names.get("checking").unwrap()),
            from: Day::MIN,
            until: Day::MAX,
            policy: Recognition::Cash,
        };
        assert_eq!(totals.read(&book, &run, window), Ok(Money::from(10)));
        let mark = totals.mark();
        let eur = book.names.get("EUR").unwrap();
        let day = "2026-01-02".parse().unwrap();
        let old = run.rates.clone();
        run.rates.insert(
            (eur, book.base),
            vec![(day, Money::from(2), Anchor::default())],
        );
        totals.invalidate(day);
        assert_eq!(totals.read(&book, &run, window), Ok(Money::from(20)));
        totals.rollback(mark);
        run.rates = old;
        assert_eq!(totals.read(&book, &run, window), Ok(Money::from(10)));
    }
    #[test]
    fn many_unfinished_supports_spill_without_changing_calendar_allocation() {
        let first: Day = "2026-01-01".parse().unwrap();
        let mut source = "base USD\naccount checking\nentity merchant\nopening 2026-01-01\n  checking 2000 USD\n".to_owned();
        for offset in 0..30 {
            let day = first.add_days(offset).unwrap();
            source.push_str(&format!(
                "{day} checking -> merchant 30 USD for {day}..{}\n",
                day.add_days(29).unwrap()
            ));
        }
        let book = crate::compile(vec![Source::new("many-supports.ax", source)]);
        let run = evaluate(&book, first.add_days(29).unwrap());
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let totals = Totals::default();
        let window = Window {
            target: Target::Out(book.names.get("checking").unwrap()),
            from: first,
            until: "2026-12-31".parse().unwrap(),
            policy: Recognition::AccrualRounded,
        };
        for offset in 0..59 {
            let expected: i64 = (0..30)
                .map(|issued| (offset - issued + 1_i64).clamp(0, 30))
                .sum();
            assert_eq!(
                totals.read_through(&book, &run, window, first.add_days(offset).unwrap()),
                Ok(Money::from(expected))
            );
            totals.commit();
        }
    }
}

#[cfg(test)]
mod knowledge_tests {
    use super::*;

    #[test]
    fn unknown_future_support_survives_clipping_sealing_and_rollback() {
        let book = crate::compile(vec![Source::new(
            "unknown-support.ax",
            "base USD\naccount checking\naccount euros\n2026-01-01 EUR = 2 USD\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> euros 10 EUR for 2026-02\n",
        )]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let run = evaluate(&book, "2026-01-31".parse().unwrap());
        assert_eq!(run.postings.len(), 1);
        let totals = Totals::default();
        let january = Window {
            target: Target::Out(book.names.get("checking").unwrap()),
            from: "2026-01-01".parse().unwrap(),
            until: "2026-01-31".parse().unwrap(),
            policy: Recognition::AccrualRounded,
        };
        assert_eq!(totals.read(&book, &run, january), Ok(Money::ZERO));
        assert!(!totals.observed(&book, &run, january));
        assert_eq!(totals.0.lock().unwrap().current[&january].active.len(), 1);
        totals.seal();
        let worker = totals.clone();
        let february = Window {
            from: "2026-02-01".parse().unwrap(),
            until: "2026-02-28".parse().unwrap(),
            ..january
        };
        let mark = worker.mark();
        assert_eq!(worker.read(&book, &run, february), Err(Code::Inference));
        assert_eq!(total(&book, &run, february), Err(Code::Inference));
        assert!(worker.observed(&book, &run, february));
        worker.rollback(mark);
        assert!(worker.0.lock().unwrap().current.is_empty());
        assert_eq!(worker.read(&book, &run, january), Ok(Money::ZERO));
        assert_eq!(worker.read(&book, &run, february), Err(Code::Inference));
        let incoming = Window {
            target: Target::In(book.names.get("euros").unwrap()),
            ..february
        };
        assert_eq!(worker.read(&book, &run, incoming), Ok(Money::from(20)));
        let unrelated = Window {
            target: Target::In(book.names.get("checking").unwrap()),
            ..february
        };
        assert_eq!(worker.read(&book, &run, unrelated), Ok(Money::ZERO));
        assert_eq!(
            february.value(
                &book,
                &run,
                crate::recognition::Measure::impulse(february.from, Amount::Unknown(book.base),),
                0,
            ),
            Ok(Money::ZERO),
        );
    }
}
