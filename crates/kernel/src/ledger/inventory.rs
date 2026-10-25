//! An outgoing law reads physical inventory before its movement, while claims
//! remain in the actual creation/settlement phase. Undo owns all old values.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Mark {
    undo: usize,
    until: usize,
    positions: usize,
    parcels: usize,
}
impl Mark {
    pub(super) fn at<C: axiom_syntax::Control + Copy>(fold: &Fold<'_, C>) -> Self {
        Self {
            undo: fold.state.memory.undo.len(),
            until: fold.state.memory.undo.len(),
            positions: fold.state.run.positions.len(),
            parcels: fold.state.run.parcels.quantity.len(),
        }
    }
    pub(super) fn finish<C: axiom_syntax::Control + Copy>(mut self, fold: &Fold<'_, C>) -> Self {
        self.until = fold.state.memory.undo.len();
        self
    }
}
/// Index first old values once per rule invocation. Entries borrow Undo by
/// index, so later rule effects may grow its buffer without invalidating them.
pub(super) struct Before {
    mark: Mark,
    positions: SmallVec<[(usize, usize); 4]>,
    parcels: SmallVec<[(usize, usize); 8]>,
}
impl Before {
    pub(super) fn new(mark: Mark, undo: &[Undo]) -> Self {
        let changes = &undo[mark.undo..mark.until];
        let mut read = Self {
            mark,
            positions: SmallVec::new(),
            parcels: SmallVec::with_capacity(
                changes
                    .iter()
                    .filter(|value| matches!(value, Undo::Parcel(..)))
                    .count(),
            ),
        };
        for (offset, value) in undo.iter().enumerate().take(mark.until).skip(mark.undo) {
            match value {
                Undo::Position(index, _)
                    if !read.positions.iter().any(|entry| entry.0 == *index) =>
                {
                    read.positions.push((*index, offset));
                }
                Undo::Parcel(index, _) => read.parcels.push((*index, offset)),
                _ => {}
            }
        }
        for indices in [&mut read.positions[..], &mut read.parcels[..]] {
            indices.sort_unstable();
        }
        read.positions.dedup_by_key(|entry| entry.0);
        read.parcels.dedup_by_key(|entry| entry.0);
        read
    }
    fn position<'a>(&self, run: &'a Run, undo: &'a [Undo], index: usize) -> &'a Position {
        match self.positions.binary_search_by_key(&index, |entry| entry.0) {
            Ok(found) => match &undo[self.positions[found].1] {
                Undo::Position(_, value) => value,
                _ => unreachable!("position Undo index"),
            },
            Err(_) => &run.positions[index],
        }
    }
    fn parcel(&self, run: &Run, undo: &[Undo], index: usize) -> (usize, Money, Option<Money>) {
        if let Ok(found) = self.parcels.binary_search_by_key(&index, |entry| entry.0) {
            match &undo[self.parcels[found].1] {
                Undo::Parcel(_, value) => {
                    return (
                        value.position as usize,
                        value.quantity,
                        value.status.basis_known().then_some(value.basis),
                    );
                }
                _ => unreachable!("parcel Undo index"),
            }
        }
        (
            run.parcels.position[index] as usize,
            run.parcels.quantity[index],
            run.parcels.basis(index),
        )
    }
}
#[derive(Clone, Copy)]
pub(super) struct Read<'a> {
    pub run: &'a Run,
    pub undo: &'a [Undo],
    pub before: Option<&'a Before>,
}
impl Read<'_> {
    pub(super) fn holdings<'a>(&'a self, book: &'a Book) -> impl Iterator<Item = Holding> + 'a {
        self.run
            .positions
            .iter()
            .enumerate()
            .filter_map(move |(index, current)| {
                let position = if current.key.place.is_claim(book) {
                    current
                } else if let Some(before) = self.before {
                    if index >= before.mark.positions {
                        return None;
                    }
                    before.position(self.run, self.undo, index)
                } else {
                    current
                };
                Some(Holding::at(book, position, position.balance))
            })
    }
    pub(super) fn value(
        &self,
        book: &Book,
        day: Day,
        matches: impl Fn(Holding) -> bool,
        basis: bool,
    ) -> Result<Money, Code> {
        if !basis {
            return self.run.value_holdings(
                book,
                day,
                self.holdings(book).filter(|holding| matches(*holding)),
            );
        }
        let within = |position: &Position| matches(Holding::at(book, position, position.balance));
        let mut total = Money::ZERO;
        for (index, current) in self.run.positions.iter().enumerate() {
            let position = if !current.key.place.is_claim(book)
                && let Some(before) = self.before
            {
                if index >= before.mark.positions {
                    continue;
                }
                before.position(self.run, self.undo, index)
            } else {
                current
            };
            if within(position)
                && let Contents::Cash(Some(cash)) = position.contents
            {
                total = total.checked_add(cash.basis()).ok_or(Code::Overflow)?;
            }
        }
        for index in 0..self.run.parcels.quantity.len() {
            let current_position = self.run.parcels.position[index] as usize;
            let current = &self.run.positions[current_position];
            if current.key.place.is_claim(book)
                && within(current)
                && !self.run.parcels.quantity[index].is_zero()
            {
                total = total
                    .checked_add(self.run.parcels.basis(index).ok_or(Code::Inference)?)
                    .ok_or(Code::Overflow)?;
            }
            let (position, quantity, basis) = if let Some(before) = self.before {
                if index >= before.mark.parcels {
                    continue;
                }
                before.parcel(self.run, self.undo, index)
            } else {
                (
                    current_position,
                    self.run.parcels.quantity[index],
                    self.run.parcels.basis(index),
                )
            };
            if quantity.is_zero() {
                continue;
            }
            let position = self.before.map_or(&self.run.positions[position], |before| {
                before.position(self.run, self.undo, position)
            });
            if !position.key.place.is_claim(book) && within(position) {
                total = total
                    .checked_add(basis.ok_or(Code::Inference)?)
                    .ok_or(Code::Overflow)?;
            }
        }
        Ok(total)
    }
}
