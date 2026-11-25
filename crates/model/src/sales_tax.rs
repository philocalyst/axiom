//! The sales tax a price includes.
//!
//! A store's price includes the sales tax where it sells (IRS Pub. 551: sales tax on property bought is part of its
//! basis), so the flow that pays it is not split: it moves the whole price, and its cost is that whole. The tax is a
//! fact beside the columns, derived from the amount and the rate, never written, and only a flow that holds some has a
//! row here.
//!
//! The rate is the party's on the day of the flow (`2026-07-01 best-buy now sales-tax 9.125%` changes it from that day),
//! never the rate on the day the books are read.

use axiom_core::{Qty, Ratio, par};
use axiom_engine::Flows;

use crate::{Changes, Facts};

/// The sales tax flow `row` holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Included {
    pub row: u32,
    pub tax: Qty,
}

/// The tax inside `paid`, a price that includes it at `rate`: what is left when the price without it,
/// `paid / (1 + rate)`, rounded once, half to even, is taken away.
pub fn tax_in(paid: Qty, rate: Ratio) -> Option<Qty> {
    let price = paid.times(Ratio::new(rate.den, rate.den.checked_add(rate.num)?)?)?;
    Some(paid - price)
}

/// What each flow from the owner's places to a party with a `sales-tax` holds, by row, at the rate the party's price
/// included on the flow's day. A flow of too small an amount to hold a whole quantum of it holds none. Each flow is its
/// own, so the flows are read in stretches side by side, on at most `workers` threads, and what they find is joined in
/// the order of the stretches.
pub(crate) fn included(workers: usize, facts: &Facts, changes: &Changes, flows: &Flows<Qty>) -> Vec<Included> {
    let workers = par::enough(workers, flows.len());
    par::map_on(workers, &par::split(flows.len(), workers), |rows| {
        rows.clone()
            .filter(|&row| facts.owned(flows.from[row]) && !facts.owned(flows.to[row]))
            .filter_map(|row| {
                let rate = changes.sales_tax(flows.to[row], flows.day[row]).or_else(|| facts.sales_tax_rate(flows.to[row]))?;
                let tax = tax_in(flows.amount[row], rate)?;
                (!tax.is_zero()).then_some(Included { row: row as u32, tax })
            })
            .collect::<Vec<_>>()
    })
    .concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tax_in_a_price_is_the_price_less_what_it_would_be_without_the_tax() {
        let rate = Ratio::parse("8.625%").unwrap();
        // 1,739.13 over 1.08625 is 1,601.04 to the cent (160,104.03 quanta), so 138.09 of it is tax.
        assert_eq!(tax_in(Qty(173_913), rate), Some(Qty(13_809)));
        assert_eq!(tax_in(Qty(0), rate), Some(Qty(0)));
        assert_eq!(tax_in(Qty(110), Ratio::parse("10%").unwrap()), Some(Qty(10)));
    }

    #[test]
    fn the_price_without_the_tax_is_rounded_once_half_to_even() {
        // At a rate of 100% the price is half the amount: 1.5 is 2, and 2.5 is 2.
        let whole = Ratio::parse("1").unwrap();
        assert_eq!(tax_in(Qty(3), whole), Some(Qty(1)));
        assert_eq!(tax_in(Qty(5), whole), Some(Qty(3)));
    }
}
