//! One temporal allowance and one legal-purpose projection serve checks and reports.
use crate::{expr::Comparison, *};

impl Budget {
    pub fn at(&self, day: Day) -> Option<BudgetTerms> {
        self.terms.at(day).map(|layer| layer.value)
    }
    pub fn start(&self, first: Option<Day>, day: Day) -> Day {
        if self.starts != Day::MIN {
            return self.starts;
        }
        let first = first.unwrap_or(day);
        self.at(first)
            .map_or(first, |terms| terms.period.window(first).0)
    }
    /// An allowance-only change replaces the open segment; cadence/carry changes close it.
    pub fn segment(&self, begins: Option<Day>, day: Day) -> Option<(Day, Day)> {
        let terms = self.at(day)?;
        let initial = self.start(begins, day).max(terms.period.window(day).0);
        let mut first = initial;
        let mut previous = self.at(initial)?;
        for (from, _, next) in self.terms.segments(initial, day) {
            let next = next?.value;
            if previous.period != next.period || previous.carries != next.carries {
                first = from;
            }
            previous = next;
        }
        let mut last = terms.period.window(day).1;
        for (from, _, next) in self.terms.segments(day, last) {
            let next = next?.value;
            if next.period != terms.period || next.carries != terms.carries {
                last = from.add_days(-1)?;
                break;
            }
        }
        Some((first, last))
    }
    pub fn carry_start(&self, begins: Option<Day>, day: Day) -> Option<Day> {
        let start = self.start(begins, day);
        let mut active = None;
        let mut carried = false;
        for (from, _, terms) in self.terms.segments(start, day) {
            let next = terms?.value.carries;
            if next && !carried {
                active = Some(from);
            }
            if !next {
                active = None;
            }
            carried = next;
        }
        active
    }
    pub fn expressions(&self) -> impl Iterator<Item = crate::expr::ExprId> + '_ {
        self.terms
            .layers()
            .filter_map(|layer| match layer.value.allowance {
                Allowance::Expression(id) => Some(id),
                _ => None,
            })
    }
    /// A law's witness is retained only after real support reaches this segment.
    pub(crate) fn observed(
        &self,
        book: &Book,
        run: &Run,
        owner: Sym,
        begins: Option<Day>,
        day: Day,
    ) -> bool {
        let Some((from, until)) = self.segment(begins, day) else {
            return false;
        };
        run.purpose_occasions(book).any(|piece| {
            piece.is_ok_and(|piece| {
                if piece.owner != owner || !self.contains(book, piece.purpose) {
                    return false;
                }
                let (first, last) = match piece.measure.support {
                    crate::recognition::Support::On(day) => (day, day),
                    crate::recognition::Support::Over { from, until } => (from, until),
                };
                first <= until && last >= from
            })
        })
    }
    fn contains(&self, book: &Book, purpose: Sym) -> bool {
        purpose == self.purpose || book.is_a(purpose, book.text(self.purpose))
    }
    pub(crate) fn read(
        &self,
        book: &Book,
        run: &Run,
        begins: Option<Day>,
        day: Day,
        mut total: impl FnMut(Sym, Day, Day) -> Result<Quantity, Code>,
        mut evaluate: impl FnMut(crate::expr::ExprId, Day) -> Result<Quantity, Code>,
    ) -> Result<Comparison, Code> {
        let terms = self.at(day).ok_or(Code::InvalidDate)?;
        let (first, last) = self.segment(begins, day).ok_or(Code::InvalidDate)?;
        let from = if terms.carries {
            self.carry_start(begins, day).unwrap_or(first)
        } else {
            first
        };
        let counted = total(self.purpose, from, last)?;
        let mut allowance = |terms: BudgetTerms, first, last, on| -> Result<Quantity, Code> {
            match terms.allowance {
                Allowance::Amount(quantity) => Ok(quantity),
                Allowance::Share { rate, purpose } => total(purpose, first, last)?
                    .value
                    .checked_mul(rate)
                    .map(|value| Quantity::new(value, book.base))
                    .ok_or(Code::Overflow),
                Allowance::Expression(id) => evaluate(id, on),
            }
        };
        let limit = if terms.carries {
            let mut cursor = from;
            let mut sum = Money::ZERO;
            while cursor <= day {
                let (_, end) = self.segment(begins, cursor).ok_or(Code::InvalidDate)?;
                let on = end.min(day);
                let effective = self.at(on).ok_or(Code::InvalidDate)?;
                let amount = allowance(effective, cursor, end, on)?;
                let value = run
                    .convert(amount, book.base, on)
                    .ok_or(Code::MissingPrice)?;
                sum = sum.checked_add(value).ok_or(Code::Overflow)?;
                let Some(next) = end.add_days(1) else {
                    break;
                };
                cursor = next;
            }
            Quantity::new(sum, book.base)
        } else {
            allowance(terms, first, last, day)?
        };
        let limit = limit.rounded(book.precision(limit.unit));
        let counted = Quantity::new(
            run.convert(counted, limit.unit, day)
                .ok_or(Code::MissingPrice)?,
            limit.unit,
        )
        .rounded(book.precision(limit.unit));
        Ok(Comparison {
            counted,
            limit,
            floor: false,
        })
    }
}
