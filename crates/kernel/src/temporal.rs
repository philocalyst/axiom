//! Compile overlapping facts into a time function. Readers borrow a winner;
//! expiry reveals the previous layer without replaying or undoing mutations.
use crate::{Anchor, Day, Location};
use std::collections::BTreeSet;

#[derive(Clone, Debug)]
pub struct Layer<T> {
    pub from: Day,
    pub until: Day,
    pub value: T,
    pub anchor: Anchor,
    pub location: Location,
}
#[derive(Clone, Debug)]
pub struct Temporal<T> {
    layers: Vec<Layer<T>>,
    cuts: Vec<(i32, Option<usize>)>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("a temporal layer ends before it starts")]
pub struct InvalidInterval;

impl<T> Temporal<T> {
    /// Later starting layers win. Equal starts retain caller order, with the
    /// last layer winning. Domain-specific specificity is resolved by the caller.
    pub fn compile(mut layers: Vec<Layer<T>>) -> Result<Self, InvalidInterval> {
        if layers.iter().any(|layer| layer.until < layer.from) {
            return Err(InvalidInterval);
        }
        layers.sort_by_key(|layer| layer.from);
        let mut edges = Vec::with_capacity(layers.len() * 2);
        for (index, layer) in layers.iter().enumerate() {
            edges.push((layer.from.epoch_days(), index, true));
            // One-past-MAX fits i32 even though it is not a public Day.
            edges.push((layer.until.epoch_days() + 1, index, false));
        }
        edges.sort_unstable();
        let mut active = BTreeSet::new();
        let mut cuts = Vec::with_capacity(edges.len());
        let mut cursor = 0;
        let mut previous = None;
        while cursor < edges.len() {
            let day = edges[cursor].0;
            while let Some(&(at, index, enter)) = edges.get(cursor).filter(|edge| edge.0 == day) {
                debug_assert_eq!(at, day);
                if enter {
                    active.insert(index);
                } else {
                    active.remove(&index);
                }
                cursor += 1;
            }
            let winner = active.last().copied();
            if winner != previous {
                cuts.push((day, winner));
                previous = winner;
            }
        }
        Ok(Self { layers, cuts })
    }
    pub fn layers(&self) -> impl Iterator<Item = &Layer<T>> {
        self.layers.iter()
    }
    pub fn at(&self, day: Day) -> Option<&Layer<T>> {
        self.run_at(day).1
    }
    /// The winner and last day before it can change, including an empty gap.
    pub fn run_at(&self, day: Day) -> (Day, Option<&Layer<T>>) {
        let end = self.cuts.partition_point(|cut| cut.0 <= day.epoch_days());
        let through = self.cuts.get(end).map_or(Day::MAX, |cut| {
            Day::from_epoch_days(cut.0 - 1).unwrap_or(Day::MAX)
        });
        let value = end
            .checked_sub(1)
            .and_then(|i| self.cuts[i].1)
            .map(|i| &self.layers[i]);
        (through, value)
    }
    /// Constant runs, including gaps, over a caller's inclusive window.
    /// No allocation and no expansion into individual days.
    pub fn segments(
        &self,
        from: Day,
        until: Day,
    ) -> impl Iterator<Item = (Day, Day, Option<&Layer<T>>)> {
        let mut next = from.epoch_days();
        let last = until.epoch_days();
        std::iter::from_fn(move || {
            if next > last {
                return None;
            }
            let from = Day::from_epoch_days(next)?;
            let (through, value) = self.run_at(from);
            let through = through.epoch_days().min(last);
            let until = Day::from_epoch_days(through)?;
            next = through + 1;
            Some((from, until, value))
        })
    }
}
