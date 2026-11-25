//! What the run does with assets: the laws that consume are asked about each part at the end of each period, and a
//! sale is a gain.
//!
//! Both are asked in the order of the days, among the flows ([`super::walk`]), because a law that watches gains reads
//! what depreciation had counted by the day of the sale. A part is asked about at the end of each period from the
//! period it went into service in, until the asset is sold. In the period of the sale the law is asked once, on the day
//! of the sale, about the days up to it, and the period's own end is never reached: the asset is gone by then. What the
//! laws consume is kept in the walk, part by part, and the basis a sale finds is what is left (DESIGN §2.6).
//!
//! All the laws that consume are one component of a stratum, asked one after another in the order of the days: what a
//! part has left depends on who took from it first. The sale is the order's end for an asset, as no law is asked about
//! an asset after it is sold, so what a sale finds is what the laws leave.

use axiom_core::Day;

use super::{Later, Shared};
use crate::depreciation::Over;

impl Shared<'_> {
    /// Every question the laws that consume ask about the assets, and every sale, with the day it is asked.
    pub(super) fn asset_schedule(&self) -> Vec<(Day, Later)> {
        let consuming = (0..self.laws.laws.len()).filter(|&i| self.laws.laws[i].consumes().is_some()).collect();
        let mut schedule = Vec::new();
        for (law, period) in self.ranked(consuming).into_iter().filter_map(|law| Some((law, self.laws.law(law).consumes()?))) {
            for subject in self.subjects(self.laws.law(law)) {
                let Ok(asset) = self.assets.held.binary_search_by_key(&subject, |a| a.place) else { continue };
                let held = &self.assets.held[asset];
                let sold = held.sale.map(|s| s.day);
                for (part, bought) in held.parts.iter().enumerate() {
                    let mut end = period.window(bought.day).1;
                    while end <= self.through && sold.is_none_or(|day| end < day) {
                        schedule.push((end, Later::Consume { law, asset, part, over: Over { first: period.window(end).0, last: end, sold: false } }));
                        end = period.window(end.add_days(1)).1;
                    }
                    if let Some(sold) = sold.filter(|&day| bought.day <= day) {
                        schedule.push((sold, Later::Consume { law, asset, part, over: Over { first: period.window(sold).0, last: sold, sold: true } }));
                    }
                }
            }
        }
        let sales = self.assets.held.iter().enumerate().filter_map(|(asset, held)| Some((asset, held.sale?)));
        schedule.extend(sales.map(|(asset, sale)| (sale.day, Later::Sale { asset, sale })));
        schedule
    }
}
