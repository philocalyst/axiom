//! Memoized legal windows over canonical recognition facts. Cells contain only
//! a projection and cursors; the ledger remains the authority for every amount.
use super::*;
use crate::recognition::{Cursor as Through, Pieces, Recognition};
use std::sync::Mutex;

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct Window {
    pub owner: Sym,
    pub purpose: Sym,
    pub from: Day,
    pub until: Day,
    pub policy: Recognition,
}
impl Window {
    fn includes(self, book: &Book, piece: &crate::recognition::Piece) -> bool {
        piece.owner == self.owner
            && (piece.purpose == self.purpose || book.is_a(piece.purpose, book.text(self.purpose)))
    }
    fn value(
        self,
        book: &Book,
        run: &Run,
        piece: crate::recognition::Piece,
    ) -> Result<Money, Code> {
        piece
            .measure
            .recognize(
                self.from,
                self.until,
                self.policy,
                book.precision(book.base),
                |quantity, day| run.convert(quantity, book.base, day),
            )?
            .checked_mul(Money::from(piece.sign(book)))
            .ok_or(Code::Overflow)
    }
    fn overlaps(self, piece: &crate::recognition::Piece) -> bool {
        use crate::recognition::Support;
        let support = if self.policy == Recognition::Cash {
            crate::recognition::Support::On(piece.measure.occurred)
        } else {
            piece.measure.support
        };
        let (first, last) = match support {
            Support::On(day) => (day, day),
            Support::Over { from, until } => (from, until),
        };
        first <= self.until && last >= self.from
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
#[derive(Clone, Copy, Default)]
struct Reading {
    through: Through,
    exact: Option<Exact>,
    observed: bool,
    latest_fx: Option<Day>,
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
    undo: Vec<(Window, Option<Reading>)>,
}
#[derive(Default)]
pub(super) struct Totals(Mutex<Cache>);
impl Clone for Totals {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.0.lock().unwrap().clone()))
    }
}
impl Totals {
    pub fn mark(&self) -> usize {
        self.0.lock().unwrap().undo.len()
    }
    pub fn commit(&self) {
        self.0.lock().unwrap().undo.clear();
    }
    pub fn rollback(&self, mark: usize) {
        let mut cache = self.0.lock().unwrap();
        while cache.undo.len() > mark {
            let (key, previous) = cache.undo.pop().unwrap();
            if let Some(previous) = previous {
                cache.current.insert(key, previous);
            } else {
                cache.current.remove(&key);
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
            cache.undo.push((key, previous));
        }
    }
    pub fn seal(&self) {
        let mut cache = self.0.lock().unwrap();
        if cache.current.is_empty() {
            return;
        }
        let rows = if cache.prefix.is_none() {
            std::mem::take(&mut cache.current)
        } else {
            let mut rows = cache.prefix.as_deref().unwrap().clone();
            rows.append(&mut cache.current);
            rows
        };
        cache.prefix = Some(Arc::new(rows));
        cache.undo.clear();
    }
    fn advance(&self, book: &Book, run: &Run, window: Window) -> Reading {
        let mut cache = self.0.lock().unwrap();
        let mut reading = cache
            .current
            .get(&window)
            .or_else(|| cache.prefix.as_deref().and_then(|rows| rows.get(&window)))
            .copied()
            .unwrap_or_else(Reading::empty);
        let end = Through::now(run);
        if reading.through == end {
            return reading;
        }
        let mut pieces = Pieces::new();
        for fact in reading.through.facts(run) {
            if crate::recognition::project(book, run, fact, &mut pieces)
                .and_then(|_| crate::recognition::coalesce_occasions(&mut pieces))
                .is_err()
            {
                reading.exact = None;
                continue;
            }
            for piece in pieces.iter().filter(|piece| window.includes(book, piece)) {
                let overlaps = window.overlaps(piece);
                reading.observed |= overlaps;
                if overlaps && piece.measure.quantity.unit != book.base {
                    reading.latest_fx =
                        Some(reading.latest_fx.map_or(piece.measure.occurred, |day| {
                            day.max(piece.measure.occurred)
                        }));
                }
                reading.exact = reading.exact.and_then(|sum| {
                    window
                        .value(book, run, *piece)
                        .ok()
                        .and_then(|value| sum.add(value))
                });
            }
        }
        reading.through = end;
        let previous = cache.current.insert(window, reading);
        cache.undo.push((window, previous));
        reading
    }
    pub fn read(&self, book: &Book, run: &Run, window: Window) -> Result<Money, Code> {
        self.advance(book, run, window)
            .exact
            .map_or_else(|| total(book, run, window), |sum| Ok(sum.value()))
    }
    pub fn observed(&self, book: &Book, run: &Run, window: Window) -> bool {
        self.advance(book, run, window).observed
    }
}
pub(super) fn total(book: &Book, run: &Run, window: Window) -> Result<Money, Code> {
    let mut sum = Money::ZERO;
    for piece in run.purpose_occasions(book) {
        let piece = piece.map_err(|(code, _)| code)?;
        if window.includes(book, &piece) {
            sum = sum
                .checked_add(window.value(book, run, piece)?)
                .ok_or(Code::Overflow)?;
        }
    }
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
            owner: book.names.get("me").unwrap(),
            purpose: book.names.get_in(Namespace::Purpose, "earned").unwrap(),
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
            owner: book.names.get("me").unwrap(),
            purpose: book
                .names
                .get_in(Namespace::Purpose, "guarded-expense")
                .unwrap(),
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
            owner: book.owner(book.names.get("checking").unwrap()),
            purpose: book
                .names
                .get_in(Namespace::Purpose, "guarded-expense")
                .unwrap(),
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
