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
            if !book.is_a(purpose, "spending") {
                return None;
            }
            let mut name = purpose;
            while let Some(parent) = book.definitions.get(&name).map(|d| d.kind) {
                if !book.is_a(parent, "spending")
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
        for (state, spent) in states.iter_mut().zip(spent) {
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
        }
        Ok(())
    }
}

/// Aggregate quantities before valuation and monthly growth, as the reference
/// does: rounding each parcel separately would invent or lose base quanta.
pub(super) fn position(
    book: &Book,
    observed: &Run,
    run: &Run,
    today: Day,
    day: Day,
    liquid: bool,
    scope: crate::ownership::Scope<'_>,
) -> Result<Money, Code> {
    let mut basket = BTreeMap::<Sym, Money>::new();
    for (index, holding) in run.holdings(book).enumerate() {
        let place = holding.place;
        if !scope.owns(place.title()) {
            continue;
        }
        let quantity = if !liquid {
            holding.quantity.value
        } else if valuation::liquidity(book, place, holding.quantity.unit, today)
            == Some(valuation::Liquidity::Cash)
        {
            run.free_quantity(index)?
        } else if place.is_debt(book)
            && !book.is_loan(place.label())
            && book.property(place.label(), "maturity").is_none()
        {
            holding.quantity.value
        } else {
            continue;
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
    basket
        .into_iter()
        .try_fold(Money::ZERO, |total, (unit, quantity)| {
            // Prices stay on today's known price surface, not a future quote.
            let Some(mut value) = observed.convert(Quantity::new(quantity, unit), book.base, today)
            else {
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
                    value =
                        Quantity::new(value.checked_mul(factor).ok_or(Code::Overflow)?, book.base)
                            .rounded(book.precision(book.base))
                            .value;
                }
            }
            total.checked_add(value).ok_or(Code::Overflow)
        })
}
