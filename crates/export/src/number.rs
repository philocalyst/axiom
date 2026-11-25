//! Numbers as other programs read them: decimals, and the price that makes a total exact.
//!
//! Axiom counts whole quanta and rounds once, where a quantity meets a ratio. A ledger file weighs a posting exactly,
//! `units × price`, and a transaction balances only when the weights add to nothing. [`price_of`] finds the price a unit
//! for which that product is exactly what Axiom booked, if there is one; when there is none the total is written.

use std::fmt;

use axiom_core::qty::div_half_even;
use axiom_core::{Qty, Ratio};

/// How many places after the point a price is written with, at most.
pub const PLACES: u8 = 10;

/// A number as written, `268.57`: `quanta` of ten to the minus `scale`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Decimal {
    pub quanta: Qty,
    pub scale: u8,
}

impl Decimal {
    /// `ratio` with the fewest places that hold it, but not fewer than `least`; rounded to [`PLACES`] when none does.
    pub fn of(ratio: Ratio, least: u8) -> Option<Decimal> {
        let scaled = |scale: u8| ratio.num as i128 * 10i128.pow(scale as u32);
        let scale = (least..PLACES).find(|&scale| scaled(scale) % ratio.den as i128 == 0).unwrap_or(PLACES.max(least));
        let quanta = div_half_even(scaled(scale), ratio.den as i128)?;
        Some(Decimal { quanta: Qty(i64::try_from(quanta).ok()?), scale })
    }

}

impl fmt::Display for Decimal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.quanta.display(self.scale).fmt(f)
    }
}

/// How many places a weight is counted to: a whole number of ten to the minus this. Units are counted to at most eight
/// places and a price to [`PLACES`], so a product of them is exact.
const EXACT: u8 = 18;

/// `quanta` counted to `scale` places, counted to [`EXACT`] places.
pub fn exact(quanta: i128, scale: u8) -> i128 {
    quanta * 10i128.pow((EXACT - scale) as u32)
}

/// The price of one unit at which `units` (counted at `scale`) are worth exactly `total`, counted at `into`: one of the
/// `prefer`red prices if any is, else the price with the fewest places, never fewer than `into`. Both are magnitudes.
/// None when no price within [`PLACES`] places is exact.
pub fn price_of(total: Qty, units: Qty, scale: u8, into: u8, prefer: impl IntoIterator<Item = Ratio>) -> Option<Decimal> {
    let worth = |price: &Decimal| units.0 as i128 * price.quanta.0 as i128 * 10i128.pow(into as u32) == total.0 as i128 * 10i128.pow((scale + price.scale) as u32);
    let preferred = prefer.into_iter().filter_map(|ratio| Decimal::of(ratio, into)).find(worth);
    preferred.or_else(|| {
        (into..=PLACES).find_map(|places| {
            let n = total.0 as i128 * 10i128.pow((scale + places) as u32);
            let d = units.0 as i128 * 10i128.pow(into as u32);
            let divides = d > 0 && n % d == 0;
            divides.then(|| n / d).and_then(|quanta| Some(Decimal { quanta: Qty(i64::try_from(quanta).ok()?), scale: places }))
        })
    })
}
