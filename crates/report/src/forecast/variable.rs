//! How much other spending varies: the spending contracts and habits do not explain.

use std::collections::BTreeMap;

use axiom_core::{Day, Days, Id, Qty, spread};
use axiom_engine::Piece;
use axiom_model::{Book, Dir, Flow, Period, Purpose, PurposeRoot};

use crate::calendar::Periods;
use crate::flow::for_each_counted;
use crate::view::View;

/// What each top-level spending purpose cost in each full month of history,
/// leaving out the flows that contracts and habits already project. This is the
/// variable part of spending, the part the bands bootstrap.
pub struct Variable {
    /// Category-major rows in one allocation, each with contiguous monthly
    /// values, in base quanta.
    pub amounts: Vec<i64>,
    /// Category row indices, sorted by the category id for reproducibility.
    pub categories: Vec<usize>,
    pub months: usize,
}

impl Variable {
    /// History runs from the first month anything was spent to the last full
    /// month: the current month is still going, and months before the books
    /// had any spending would only dilute it.
    pub fn from_history(view: View, explained: impl Fn(&Flow) -> bool) -> Variable {
        purpose_history(view, explained)
    }
}

/// Spending history grouped under the first child of the spending root. A
/// recognized flow is spread across the months it belongs to, so a refund
/// offsets its purpose in the month it is recognized.
fn purpose_history(view: View, explained: impl Fn(&Flow) -> bool) -> Variable {
    let book = view.book();
    let none = Variable { amounts: Vec::new(), categories: Vec::new(), months: 0 };
    let relevant = |flow: &Flow, piece: &Piece| {
        let category = piece.purpose.and_then(|purpose| spending_category(book, purpose.purpose));
        category.is_some() && !explained(flow)
    };
    let mut first = None::<Day>;
    for_each_counted(view, view.run.today, relevant, |counted| {
        if counted.direction != Dir::Out {
            return;
        }
        let day = counted.recognized.first();
        first = Some(first.map_or(day, |first| first.min(day)));
    });
    let Some(first) = first else { return none };
    let last_full_month = view.run.today.month_start().add_days(-1);
    if first > last_full_month {
        return none;
    }

    let months = Periods::covering(Period::Month, first, last_full_month);
    let mut categories: BTreeMap<Id<Purpose>, usize> = BTreeMap::new();
    let mut amounts = Vec::new();
    for_each_counted(view, last_full_month, relevant, |counted| {
        if counted.direction != Dir::Out {
            return;
        }
        let (Some(purpose), Some(amount)) = (counted.purpose, counted.amount) else { return };
        let Some(category) = spending_category(book, purpose.purpose) else { return };
        let Some(cost) = amount.0.checked_abs() else { return };
        for month in months.overlapping(counted.recognized.first(), counted.recognized.last()) {
            let window = months.window(month).days();
            let Some(happened) = Days::new(window.first(), window.last().min(last_full_month)) else {
                continue;
            };
            let part = spread(Qty(cost), counted.recognized, happened);
            let index = *categories.entry(category).or_insert_with(|| {
                let index = amounts.len() / months.len();
                amounts.resize((index + 1) * months.len(), 0);
                index
            });
            amounts[index * months.len() + month] += part.0;
        }
    });
    Variable { amounts, categories: categories.into_values().collect(), months: months.len() }
}

/// The first ordinary purpose beneath the hidden ordinary root: the category of an outflow.
fn spending_category(book: &Book<'_>, purpose: Id<Purpose>) -> Option<Id<Purpose>> {
    if book.purposes[purpose].root != PurposeRoot::Ordinary {
        return None;
    }
    let mut category = purpose;
    while let Some(parent) = book.purposes.parent(category) {
        if book.purposes.parent(parent).is_none() {
            break;
        }
        category = parent;
    }
    Some(category)
}

#[cfg(test)]
mod tests {
    use axiom_core::Day;

    use super::*;
    use crate::source_tests::with_run;
    use crate::view::Whose;

    #[test]
    fn native_variability_uses_top_level_spending_purposes() {
        let source = "\
base USD
commodity USD
  precision 2
entity me
  checking : asset
entity grocer
purpose food
purpose groceries : food

opening 2026-01-01
  checking 5_000.00 USD

2026-01-10 checking -> grocer 100.00 USD #groceries
2026-02-10 checking -> grocer 100.00 USD #groceries
2026-03-10 checking -> grocer 100.00 USD #groceries
2026-04-10 checking -> grocer 100.00 USD #groceries
";
        with_run(source, Day::from_ymd(2026, 5, 15).unwrap(), |book, run| {
            let whose = Whose::default();
            let plan = axiom_engine::Plan::new(book);
            let variable = Variable::from_history(View::new(&plan, &whose, run, run.today), |_| false);
            assert_eq!(variable.categories, [0]);
            assert_eq!(variable.amounts, [10_000; 4]);
            assert_eq!(variable.months, 4);
        });
    }

    #[test]
    fn variable_spending_uses_the_scoped_share_of_a_joint_account() {
        let source = "\
base USD
commodity USD
  precision 2
entity me
  checking : asset
    owner me 60%, theo 40%
entity theo
entity grocer
purpose groceries
opening 2026-01-01
  checking 1.00 USD
2026-01-10 checking -> grocer 0.01 USD #groceries
2026-01-11 checking -> grocer 0.01 USD #groceries
2026-02-10 checking -> grocer 0.01 USD #groceries
2026-02-11 checking -> grocer 0.01 USD #groceries
2026-03-10 checking -> grocer 0.01 USD #groceries
2026-03-11 checking -> grocer 0.01 USD #groceries
2026-04-10 checking -> grocer 0.01 USD #groceries
2026-04-11 checking -> grocer 0.01 USD #groceries
";
        crate::source_tests::with_run(source, Day::from_ymd(2026, 5, 15).unwrap(), |book, run| {
            let theo = book.entity("theo").unwrap();
            let whose = Whose::of(book, theo);
            let plan = axiom_engine::Plan::new(book);
            let variable = Variable::from_history(View::new(&plan, &whose, run, run.today), |_| false);
            assert_eq!(variable.categories, [0]);
            assert_eq!(variable.amounts, [1, 1, 0, 1]);
            assert_eq!(variable.months, 4);
        });
    }
}
