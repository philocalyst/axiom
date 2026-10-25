//! A marginal schedule is a piecewise affine integral, quantized separately
//! on each completed slice. Its unit and rounding rule are fixed at creation.
use crate::{Money, Quantity, Sym};

#[derive(Clone, Copy, Debug)]
struct Bracket {
    floor: Money,
    rate: Money,
    accumulated: Money,
}
#[derive(Clone, Debug)]
pub struct Schedule {
    unit: Sym,
    precision: u32,
    brackets: Box<[Bracket]>,
}
impl Schedule {
    pub fn new(
        unit: Sym,
        precision: u32,
        points: impl IntoIterator<Item = (Money, Money)>,
    ) -> Result<Self, &'static str> {
        if precision > 28 {
            return Err("schedule precision exceeds decimal capacity");
        }
        let mut brackets: Vec<_> = points
            .into_iter()
            .map(|(floor, rate)| Bracket {
                floor,
                rate,
                accumulated: Money::ZERO,
            })
            .collect();
        if brackets.is_empty() {
            return Err("a schedule needs a bracket");
        }
        if brackets.iter().any(|bracket| {
            bracket.floor < Money::ZERO
                || bracket.rate < Money::ZERO
                || Quantity::new(bracket.floor, unit).rounded(precision).value != bracket.floor
        }) {
            return Err(
                "schedule thresholds must fit their commodity quantum and rates must be nonnegative",
            );
        }
        brackets.sort_by_key(|bracket| bracket.floor);
        for index in 1..brackets.len() {
            let previous = brackets[index - 1];
            let width = brackets[index]
                .floor
                .checked_sub(previous.floor)
                .ok_or("schedule overflow")?;
            if width.is_zero() {
                return Err("duplicate schedule threshold");
            }
            let tax = width
                .checked_mul(previous.rate)
                .ok_or("schedule overflow")?;
            let tax = Quantity::new(tax, unit).rounded(precision).value;
            brackets[index].accumulated = previous
                .accumulated
                .checked_add(tax)
                .ok_or("schedule overflow")?;
        }
        Ok(Self {
            unit,
            precision,
            brackets: brackets.into_boxed_slice(),
        })
    }
    pub const fn unit(&self) -> Sym {
        self.unit
    }
    /// Only the final slice remains to evaluate. Rounding it separately from
    /// the compiled prefix preserves the reference's per-bracket half-even rule.
    pub fn tax(&self, income: Money) -> Option<Quantity> {
        let income = income.max(Money::ZERO);
        let at = self
            .brackets
            .partition_point(|bracket| bracket.floor <= income);
        let value = if let Some(bracket) = at.checked_sub(1).map(|at| self.brackets[at]) {
            let tail = income
                .checked_sub(bracket.floor)?
                .checked_mul(bracket.rate)?;
            let tail = Quantity::new(tail, self.unit).rounded(self.precision).value;
            bracket.accumulated.checked_add(tail)?
        } else {
            Money::ZERO
        };
        Some(Quantity::new(value, self.unit))
    }
}
