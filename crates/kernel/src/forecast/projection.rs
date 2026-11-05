//! Statistical spending and valuation do not post flows, run laws or create basis.
use super::*;
use crate::recognition::Recognition;

#[derive(Default)]
pub(super) struct Variable {
    history: Vec<Money>,
    months: usize,
}
impl Variable {
    pub fn history(
        book: &Book,
        run: &Run,
        habits: &[Stream],
        scope: crate::ownership::Scope<'_>,
    ) -> Result<Self, Code> {
        let category = |purpose| {
            if !book.purpose_roots(purpose).spending() {
                return None;
            }
            let mut name = purpose;
            while let Some(parent) = book.definitions.get(&name).map(|d| d.kind) {
                if !book.purpose_roots(parent).spending()
                    || book.text(parent) == "spending"
                    || parent == name
                {
                    break;
                }
                name = parent;
            }
            book.taxonomy.get(&name).map(|range| range.start)
        };
        let wanted = |piece: &crate::recognition::Piece| {
            let generated = piece.claim(run).is_some_and(|id| {
                matches!(
                    run.claims[id.0].source.origin,
                    crate::ledger::ClaimOrigin::Generated { .. }
                )
            });
            let ends = piece.source_ends(book, run);
            category(piece.purpose).is_some()
                && piece.counted_sign(book, run) != 0
                && scope.owns(piece.counted_at(book, run).title())
                && !generated
                && !habits.iter().any(|s| (s.from, s.to) == ends)
                && !coverage::piece(book, run, *piece)
        };
        let last = run.at.month_start().add_days(-1).unwrap_or(Day::MIN);
        let mut first = None;
        for result in run.purpose_pieces(book) {
            let piece = result.map_err(|(code, _)| code)?;
            if wanted(&piece) {
                let day = piece.covers().map_or(piece.measure.occurred, |c| c.0);
                first = Some(first.map_or(day, |previous: Day| previous.min(day)));
            }
        }
        let months = first.filter(|first| *first <= last).map_or(0, |first| {
            ((last.year() - first.year()) * 12 + last.month() as i32 - first.month() as i32 + 1)
                as usize
        });
        // The compiled preorder also defines the statistical dimensions.
        let mut rows = BTreeMap::<u32, Vec<Money>>::new();
        if let Some(first) = first.filter(|_| months >= 3) {
            for result in crate::ownership::counted(scope, run, |piece| {
                piece.measure.occurred <= last && wanted(piece)
            }) {
                let p = result.map_err(|(code, _)| code)?;
                let measure = crate::recognition::Measure {
                    quantity: Quantity::new(
                        p.measure
                            .quantity
                            .value
                            .checked_mul(Money::from(p.sign))
                            .ok_or(Code::Overflow)?,
                        p.measure.quantity.unit,
                    ),
                    ..p.measure
                };
                let offset = |day: Day| {
                    (day.year() - first.year()) * 12 + day.month() as i32 - first.month() as i32
                };
                let (lo, hi) = match measure.support {
                    crate::recognition::Support::On(day) => (day, day),
                    crate::recognition::Support::Over { from, until } => (from, until),
                };
                let lo = offset(lo).max(0) as usize;
                let hi = (offset(hi) + 1).clamp(0, months as i32) as usize;
                if lo >= hi {
                    continue;
                }
                let Some(value) = run.convert(measure.quantity, book.base, measure.occurred) else {
                    continue;
                };
                let row = rows
                    .entry(category(p.purpose).unwrap())
                    .or_insert_with(|| vec![Money::ZERO; months]);
                for (month, amount) in row.iter_mut().enumerate().take(hi).skip(lo) {
                    let from = first
                        .month_start()
                        .add_months(month as i32)
                        .ok_or(Code::Overflow)?;
                    let until = from
                        .add_months(1)
                        .and_then(|d| d.add_days(-1))
                        .unwrap_or(last);
                    let value = measure.recognize(
                        from,
                        until,
                        Recognition::AccrualRounded,
                        book.precision(book.base),
                        |_, _| Some(value),
                    )?;
                    *amount = amount.checked_add(value).ok_or(Code::Overflow)?;
                }
            }
        }
        Ok(Self {
            history: rows.into_values().flatten().collect(),
            months,
        })
    }
    pub fn paths(&self, requested: u32) -> usize {
        if self.history.is_empty() || requested == 0 {
            0
        } else {
            requested.min(4096).div_ceil(8) as usize * 8
        }
    }
    pub fn subtract(
        &self,
        states: &mut [u64],
        spent: &mut [Money],
        days: i64,
        of: i64,
        precision: u32,
    ) -> Result<(), Code> {
        let subtract = |(state, spent): (&mut u64, &mut Money)| -> Result<(), Code> {
            let mut drawn = Money::ZERO;
            for history in self.history.chunks_exact(self.months) {
                *state ^= *state >> 12;
                *state ^= *state << 25;
                *state ^= *state >> 27;
                let word = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
                let index = (((word >> 32) * self.months as u64) >> 32) as usize;
                drawn = drawn.checked_add(history[index]).ok_or(Code::Overflow)?;
            }
            let value = drawn
                .checked_mul(Money::from(days))
                .and_then(|n| n.checked_div(Money::from(of)))
                .ok_or(Code::Overflow)?;
            *spent = spent
                .checked_add(Quantity::new(value, Sym(0)).rounded(precision).value)
                .ok_or(Code::Overflow)?;
            Ok(())
        };
        #[cfg(feature = "parallel")]
        if states.len() >= 1024
            && states
                .len()
                .saturating_mul(self.history.len() / self.months.max(1))
                >= 4096
        {
            use rayon::prelude::*;
            return states
                .par_iter_mut()
                .zip(spent.par_iter_mut())
                .with_min_len(64)
                .try_for_each(subtract);
        }
        states.iter_mut().zip(spent).try_for_each(subtract)
    }
}

/// Aggregate quantities before valuation and monthly growth, as the reference
/// does: rounding each parcel separately would invent or lose base quanta.
#[derive(Clone, Copy)]
pub(super) struct Valuation {
    pub value: Money,
    /// Existing bands omit unavailable quotes; strict observations expose that gap.
    pub unavailable: Option<Code>,
}
#[derive(Clone, Copy)]
pub(super) struct Position<'a> {
    pub book: &'a Book,
    pub observed: &'a Run,
    pub today: Day,
    pub scope: crate::ownership::Scope<'a>,
}
impl Position<'_> {
    pub fn at(
        &self,
        run: &Run,
        day: Day,
        metric: GoalMetric,
        strict: bool,
    ) -> Result<Valuation, Code> {
        self.at_selected(run, day, metric, strict, None)
    }
    pub fn at_selected(
        &self,
        run: &Run,
        day: Day,
        metric: GoalMetric,
        strict: bool,
        account: Option<Sym>,
    ) -> Result<Valuation, Code> {
        let Self {
            book,
            observed,
            today,
            scope,
        } = *self;
        let liquid = metric == GoalMetric::Liquid;
        let selected = |place: crate::ledger::Place, unit| {
            scope.owns(place.title())
                && account.is_none_or(|account| place.title() == account)
                && (metric != GoalMetric::Invested || book.is_a(unit, "security"))
                && (!liquid
                    || valuation::liquidity(book, place, unit, today)
                        == Some(valuation::Liquidity::Cash)
                    || place.is_debt(book)
                        && !book.is_loan(place.label())
                        && book.property(place.label(), "maturity").is_none())
        };
        // A partial posting keeps its genuinely known operand. That cannot turn
        // the other selected endpoint's absent quantity into a known zero stock.
        let unknown = strict
            && run.postings.iter().any(|posting| {
                [
                    (posting.from, posting.outgoing(run)),
                    (posting.to, posting.incoming(run)),
                ]
                .into_iter()
                .any(|(place, amount)| {
                    amount.known().is_none() && place.owned(book) && selected(place, amount.unit())
                })
            });
        let mut basket = BTreeMap::<Sym, Money>::new();
        for (index, holding) in run.holdings(book).enumerate() {
            let place = holding.place;
            if !selected(place, holding.quantity.unit) {
                continue;
            }
            let quantity = if !liquid || place.is_debt(book) {
                holding.quantity.value
            } else {
                run.free_quantity(index)?
            };
            // Canonical Place positions already aggregate the stock. Allocate the
            // full or free quantity once, before commodity valuation.
            let quantity = scope.quantity(
                place.title(),
                Quantity::new(quantity, holding.quantity.unit),
            )?;
            let amount = basket.entry(quantity.unit).or_default();
            *amount = amount.checked_add(quantity.value).ok_or(Code::Overflow)?;
        }
        let months = day.since(today).ok_or(Code::InvalidDate)?.months.max(0);
        basket.into_iter().try_fold(
            Valuation {
                value: Money::ZERO,
                unavailable: unknown.then_some(Code::Inference),
            },
            |mut total, (unit, quantity)| {
                // Prices stay on today's known price surface, not a future quote.
                let Some(mut value) =
                    observed.convert(Quantity::new(quantity, unit), book.base, today)
                else {
                    if !quantity.is_zero() {
                        total.unavailable.get_or_insert(Code::MissingPrice);
                    }
                    return Ok(total);
                };
                value = Quantity::new(value, book.base)
                    .rounded(book.precision(book.base))
                    .value;
                if unit != book.base
                    && let Some(yearly) = book
                        .property(unit, "grows")
                        .and_then(|v| v.strip_suffix(" yearly"))
                        .and_then(|v| crate::scalar::decimal(v.trim()).ok())
                {
                    let factor = yearly
                        .checked_div(Money::from(12))
                        .and_then(|n| Money::ONE.checked_add(n))
                        .ok_or(Code::Overflow)?;
                    for _ in 0..months {
                        value = Quantity::new(
                            value.checked_mul(factor).ok_or(Code::Overflow)?,
                            book.base,
                        )
                        .rounded(book.precision(book.base))
                        .value;
                    }
                }
                total.value = total.value.checked_add(value).ok_or(Code::Overflow)?;
                Ok(total)
            },
        )
    }
}

#[cfg(all(test, feature = "parallel"))]
mod sampling_tests {
    use super::*;

    fn run(
        threads: usize,
        variable: &Variable,
        paths: usize,
        of: i64,
    ) -> (Result<(), Code>, Vec<u64>, Vec<Money>) {
        let mut states: Vec<_> = (0..paths).map(|p| mix(42 ^ mix(p as u64)).max(1)).collect();
        let mut spent = vec![Money::ZERO; paths];
        let result = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| variable.subtract(&mut states, &mut spent, 13, of, 2));
        (result, states, spent)
    }
    #[test]
    fn independent_paths_keep_rng_and_rounding_across_worker_counts() {
        let variable = Variable {
            months: 3,
            history: (1..=8).flat_map(|value| [Money::from(value); 3]).collect(),
        };
        let one = run(1, &variable, 4096, 31);
        let four = run(4, &variable, 4096, 31);
        assert_eq!(one, four);
        assert_eq!(one.0, Ok(()));
        assert!(one.2.iter().all(|spent| spent.to_string() == "15.10"));
    }
    #[test]
    fn independent_paths_return_overflow_and_empty_history_stays_empty() {
        let overflow = Variable {
            months: 1,
            history: vec![Money::MAX; 8],
        };
        let division = Variable {
            months: 1,
            history: vec![Money::ONE; 8],
        };
        for threads in [1, 4] {
            assert_eq!(run(threads, &overflow, 2048, 31).0, Err(Code::Overflow));
            assert_eq!(run(threads, &division, 2048, 0).0, Err(Code::Overflow));
            assert_eq!(run(threads, &Variable::default(), 0, 0).0, Ok(()));
        }
    }
}
