//! One temporal allowance and one legal-purpose projection serve checks and reports.
use crate::{expr::Comparison, *};
use axiom_syntax::Control;

/// The mutable inputs a completed allowance can read. The proof is deliberately
/// conservative: an unbounded or caller-dependent expression keeps the ordered
/// reader. Period bits describe dependency reach, not the budget's own cadence.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Plan {
    periods: u8,
    segment: bool,
    fx: bool,
}

impl Plan {
    pub fn compile(book: &Book, budget: &Budget, control: &impl Control) -> Option<Self> {
        let mut plan = Self::default();
        for layer in budget.terms.layers() {
            if control.cancelled() {
                return None;
            }
            match layer.value.allowance {
                Allowance::Amount(quantity) => plan.fx |= quantity.unit != book.base(),
                Allowance::Share { .. } => plan.segment = true,
                Allowance::Expression(id) => {
                    plan.fx = true;
                    let scope = book.scopes[layer.location.file as usize];
                    if !plan.expression(book, scope, id, control, &mut Default::default()) {
                        return None;
                    }
                }
            }
        }
        Some(plan)
    }
    fn expression(
        &mut self,
        book: &Book,
        scope: Sym,
        id: ExprId,
        control: &impl Control,
        active: &mut std::collections::BTreeSet<ExprId>,
    ) -> bool {
        use crate::expr::{Builtin, NameRole, NameUseKind};
        if control.cancelled() || active.len() >= 128 || !active.insert(id) {
            return false;
        }
        let Ok(program) = book.expression(id).program() else {
            active.remove(&id);
            return false;
        };
        let mut closed = true;
        for call in program.calls().filter(|call| !call.indexed()) {
            if control.cancelled() {
                closed = false;
                break;
            }
            match call.builtin() {
                Some(
                    Builtin::Abs
                    | Builtin::Floor
                    | Builtin::Ceil
                    | Builtin::Min
                    | Builtin::Max
                    | Builtin::Date
                    | Builtin::Value
                    | Builtin::Progressive,
                )
                | None => {}
                Some(Builtin::Total) => {
                    let first = call.word(0);
                    let window = if matches!(first, Some("week" | "month" | "year")) {
                        first
                    } else {
                        call.word(1)
                    };
                    match window {
                        Some("week") => self.periods |= 1,
                        Some("month") => self.periods |= 2,
                        Some("year") => self.periods |= 4,
                        _ => closed = false,
                    }
                }
                _ => closed = false,
            }
        }
        program.visit_name_uses(|usage| {
            if control.cancelled() {
                closed = false;
                return;
            }
            let text = usage.text();
            closed &= match usage.kind {
                NameUseKind::ParameterLookup => book
                    .find_parameter(scope, text)
                    .ok()
                    .flatten()
                    .is_some_and(|parameter| {
                        self.parameter(book, scope, parameter, control, active)
                    }),
                NameUseKind::Endpoint => false,
                NameUseKind::Lookup(_) => true,
                NameUseKind::PossibleKind(..) => usage
                    .value_kind(Some(&book.names))
                    .is_none_or(|(_, key)| self.name(book, scope, text, key, control, active)),
                NameUseKind::Value {
                    role: NameRole::Unit | NameRole::Pattern | NameRole::System,
                    ..
                } => true,
                NameUseKind::Value {
                    role: NameRole::Expression | NameRole::Kind,
                    ..
                }
                | NameUseKind::FirstParameterKey(_) => {
                    let (_, key) = usage.value_kind(Some(&book.names)).unwrap();
                    !usage.reads_value(&book.names)
                        || self.name(book, scope, text, key, control, active)
                }
                NameUseKind::Value {
                    role: NameRole::Residence | NameRole::Parameter,
                    ..
                } => false,
            };
        });
        active.remove(&id);
        closed
    }
    fn name(
        &mut self,
        book: &Book,
        scope: Sym,
        text: &str,
        key: Option<(&str, usize)>,
        control: &impl Control,
        active: &mut std::collections::BTreeSet<ExprId>,
    ) -> bool {
        use crate::expr::ContextName;
        if text.starts_with('#') {
            return true;
        }
        if let Some(name) = ContextName::lookup(text) {
            return matches!(
                name,
                ContextName::Subject
                    | ContextName::Owner
                    | ContextName::Date
                    | ContextName::Year
                    | ContextName::Month
            );
        }
        let property = book.properties.iter().any(|row| book.text(row.key) == text)
            || book
                .terms
                .keys()
                .any(|&(_, field)| book.text(field) == text);
        let counted = book.steps.iter().any(
            |step| matches!(step.kind, Instruction::Count { name, .. } if book.text(name) == text),
        );
        if text.contains('.') || property || counted {
            return false;
        }
        match book.find_parameter(scope, text) {
            Ok(Some(parameter)) => return self.parameter(book, scope, parameter, control, active),
            Err(_) => return false,
            Ok(None) => {}
        }
        key.is_some_and(|(callee, index)| {
            book.parameter_word(scope, callee, Some(index), text)
                .is_some()
        }) || matches!(text, "true" | "false" | "empty")
            || book.constant_name(text, None).ok().flatten().is_some()
    }
    fn parameter(
        &mut self,
        book: &Book,
        scope: Sym,
        parameter: &Parameter,
        control: &impl Control,
        active: &mut std::collections::BTreeSet<ExprId>,
    ) -> bool {
        parameter.rows.iter().all(|row| {
            !control.cancelled()
                && match row {
                    ParameterValue::Scalar(Term::Expression(id)) => {
                        self.expression(book, scope, *id, control, active)
                    }
                    _ => true,
                }
        })
    }
    pub fn reach(self, on: Day, end: Day) -> Option<Day> {
        use crate::expr::ReadPeriod;
        let mut reach = self.segment.then_some(end);
        for (bit, period) in [
            (1, ReadPeriod::Week),
            (2, ReadPeriod::Month),
            (4, ReadPeriod::Year),
        ] {
            if self.periods & bit != 0 {
                reach = Some(reach.map_or(period.window(on).1, |day| day.max(period.window(on).1)));
            }
        }
        reach
    }
    pub fn fx(self, on: Day) -> Option<Day> {
        if self.segment || self.periods != 0 {
            // A later occurrence may be recognized into an earlier dependency
            // window. Its valuation date is not bounded by that window's end.
            Some(Day::MAX)
        } else {
            self.fx.then_some(on)
        }
    }
}

pub(crate) struct Carry<'a> {
    pub cursor: Option<Day>,
    pub sum: Money,
    pub complete: &'a mut dyn FnMut(Day, Money),
}
pub(crate) struct Reading<'a> {
    pub begins: Option<Day>,
    pub day: Day,
    pub carry_start: Option<Day>,
    pub carry: Option<Carry<'a>>,
}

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
        reading: Reading<'_>,
        mut total: impl FnMut(Sym, Day, Day) -> Result<Quantity, Code>,
        mut evaluate: impl FnMut(crate::expr::ExprId, Day) -> Result<Quantity, Code>,
    ) -> Result<Comparison, Code> {
        let Reading {
            begins,
            day,
            carry_start,
            mut carry,
        } = reading;
        let terms = self.at(day).ok_or(Code::InvalidDate)?;
        let (first, last) = self.segment(begins, day).ok_or(Code::InvalidDate)?;
        let from = if terms.carries {
            carry_start.unwrap_or_else(|| self.carry_start(begins, day).unwrap_or(first))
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
            let (mut cursor, mut sum) = carry
                .as_ref()
                .map_or((Some(from), Money::ZERO), |carry| (carry.cursor, carry.sum));
            while let Some(first) = cursor.filter(|&first| first <= day) {
                let (_, end) = self.segment(begins, first).ok_or(Code::InvalidDate)?;
                let on = end.min(day);
                let effective = self.at(on).ok_or(Code::InvalidDate)?;
                let amount = allowance(effective, first, end, on)?;
                let value = run
                    .convert(amount, book.base, on)
                    .ok_or(Code::MissingPrice)?;
                sum = sum.checked_add(value).ok_or(Code::Overflow)?;
                if end <= day
                    && let Some(carry) = &mut carry
                {
                    (carry.complete)(end, sum);
                }
                cursor = end.add_days(1);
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

#[cfg(test)]
mod cancellation_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn closed_parameter_proof_stops_without_changing_the_compiled_budget() {
        let mut source = String::from("base USD\nparam quota\n");
        for year in 2000..3000 {
            source.push_str(&format!("  {year} 10 USD\n"));
        }
        source
            .push_str("purpose planned : spending\nbudget planned (quota[year]) monthly carries\n");
        let book = crate::compile(vec![Source::new("budget.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let budget = &book.budgets[0];
        assert!(budget.recurrence.is_some());
        let calls = AtomicUsize::new(0);
        let stop = || calls.fetch_add(1, Ordering::Relaxed) >= 32;
        let control = axiom_syntax::Cancellation::new(&stop);
        assert!(Plan::compile(&book, budget, &control).is_none());
        assert!(calls.load(Ordering::Relaxed) < 1000);
        assert!(budget.recurrence.is_some());
        assert!(Plan::compile(&book, budget, &axiom_syntax::Never).is_some());
    }
}
