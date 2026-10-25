//! Actual monetary knowledge. An absent quantity still has its declared unit.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum End {
    Outgoing,
    Incoming,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Amount {
    Known(Quantity),
    Unknown(Sym),
}
impl Amount {
    pub fn known(self) -> Option<Quantity> {
        match self {
            Self::Known(quantity) => Some(quantity),
            Self::Unknown(_) => None,
        }
    }
    pub fn checked_add(self, other: Self) -> Option<Self> {
        if self.unit() != other.unit() {
            return None;
        }
        Some(match (self, other) {
            (Self::Known(left), Self::Known(right)) => Self::Known(left.checked_add(right)?),
            _ => Self::Unknown(self.unit()),
        })
    }
    pub fn checked_sub(self, value: Money) -> Option<Self> {
        Some(match self {
            Self::Known(quantity) => Self::Known(Quantity::new(
                quantity.value.checked_sub(value)?,
                quantity.unit,
            )),
            unknown => unknown,
        })
    }
    pub fn unit(self) -> Sym {
        match self {
            Self::Known(quantity) => quantity.unit,
            Self::Unknown(unit) => unit,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Amounts {
    pub outgoing: Amount,
    pub incoming: Amount,
}
impl Amounts {
    pub fn known(outgoing: Quantity, incoming: Quantity) -> Self {
        Self {
            outgoing: Amount::Known(outgoing),
            incoming: Amount::Known(incoming),
        }
    }
    pub fn at(self, end: End) -> Amount {
        match end {
            End::Outgoing => self.outgoing,
            End::Incoming => self.incoming,
        }
    }
    pub fn complete(self) -> Option<(Quantity, Quantity)> {
        Some((self.outgoing.known()?, self.incoming.known()?))
    }
    pub fn reversed(self) -> Self {
        Self {
            outgoing: self.incoming,
            incoming: self.outgoing,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub enum BasisKnowledge {
    #[default]
    Known,
    Unknown,
}
impl From<bool> for BasisKnowledge {
    fn from(known: bool) -> Self {
        if known { Self::Known } else { Self::Unknown }
    }
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) enum Counterpart {
    Same,
    Known(Quantity),
    Unknown { end: End, unit: Sym },
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct MotionDetail {
    pub counterpart: Counterpart,
    pub basis: [BasisKnowledge; 2],
    pub gain_known: bool,
}
impl MotionDetail {
    pub fn amounts(self, primary: Quantity) -> Amounts {
        match self.counterpart {
            Counterpart::Same => Amounts::known(primary, primary),
            Counterpart::Known(received) => Amounts::known(primary, received),
            Counterpart::Unknown {
                end: End::Outgoing,
                unit,
            } => Amounts {
                outgoing: Amount::Unknown(unit),
                incoming: Amount::Known(primary),
            },
            Counterpart::Unknown {
                end: End::Incoming,
                unit,
            } => Amounts {
                outgoing: Amount::Known(primary),
                incoming: Amount::Unknown(unit),
            },
        }
    }
}
impl Posting {
    /// The stored genuinely known operand, without assigning it an endpoint role.
    pub fn known_amount(&self) -> Quantity {
        self.primary
    }
    pub fn basis(&self, run: &Run) -> Option<Money> {
        self.basis_known(run, End::Outgoing).then_some(self.basis)
    }
    pub fn gain(&self, run: &Run) -> Option<Money> {
        self.detail
            .is_none_or(|id| run.amount_details[id.index()].gain_known)
            .then_some(self.gain)
    }
    pub fn amounts(&self, run: &Run) -> Amounts {
        self.detail.map_or_else(
            || Amounts::known(self.primary, self.primary),
            |id| run.amount_details[id.index()].amounts(self.primary),
        )
    }
    pub fn outgoing(&self, run: &Run) -> Amount {
        self.amounts(run).outgoing
    }
    pub fn incoming(&self, run: &Run) -> Amount {
        self.amounts(run).incoming
    }
    pub fn basis_known(&self, run: &Run, end: End) -> bool {
        self.detail.is_none_or(|id| {
            run.amount_details[id.index()].basis[end as usize] == BasisKnowledge::Known
        })
    }
}
impl MotionRef<'_> {
    pub fn basis(self) -> Option<Money> {
        self.detail
            .is_none_or(|detail| detail.basis[End::Outgoing as usize] == BasisKnowledge::Known)
            .then_some(self.posting.basis)
    }
    pub fn gain(self) -> Option<Money> {
        self.detail
            .is_none_or(|detail| detail.gain_known)
            .then_some(self.posting.gain)
    }

    pub fn amounts(self) -> Amounts {
        self.detail.map_or_else(
            || Amounts::known(self.posting.primary, self.posting.primary),
            |detail| detail.amounts(self.posting.primary),
        )
    }
    pub fn outgoing(self) -> Amount {
        self.amounts().outgoing
    }
    pub fn incoming(self) -> Amount {
        self.amounts().incoming
    }
}

impl Event {
    /// Bind physical operands back into the authored carrier; Unknown flags own
    /// all unavailable values. No caller reads their numeric carrier as money.
    pub(crate) fn set_amounts(&mut self, amounts: Amounts) {
        self.quantity = Some(
            amounts
                .outgoing
                .known()
                .unwrap_or_else(|| Quantity::new(Money::ZERO, amounts.outgoing.unit())),
        );
        self.received = Some(
            amounts
                .incoming
                .known()
                .unwrap_or_else(|| Quantity::new(Money::ZERO, amounts.incoming.unit())),
        );
        self.unknown = Unknown::default();
        if matches!(amounts.outgoing, Amount::Unknown(_)) {
            self.unknown.insert(QuantitySlot::Main);
        }
        if matches!(amounts.incoming, Amount::Unknown(_)) {
            self.unknown.insert(QuantitySlot::Received);
        }
        self.exchange = ExchangeKind::Direct;
        self.price = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_relief_and_basis_knowledge_rewind_through_the_existing_transaction() {
        let book = crate::compile(vec![Source::new(
            "rollback.ax",
            "base USD\naccount checking\naccount euros\naccount vault\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> euros 10 EUR\n2026-01-06 euros -> vault 3 EUR\n",
        )]);
        let day: Day = "2026-01-31".parse().unwrap();
        let mut fold = initialize(&book, Selection::all(&book), day, &[], None, false);
        for event in book
            .events
            .iter()
            .filter(|event| event.action == Action::Opening)
        {
            fold.event(event).unwrap();
        }
        let before = continuation_tests::observable(&fold.state.run);
        let mark = fold.checkpoint();
        for event in book
            .events
            .iter()
            .filter(|event| event.action != Action::Opening)
        {
            fold.event(event).unwrap();
        }
        assert_eq!(fold.state.run.postings.len(), 2);
        assert!(
            fold.state.run.parcels.live().all(|index| fold
                .state
                .run
                .parcels
                .basis(index)
                .is_none())
        );
        fold.rollback(mark);
        assert_eq!(continuation_tests::observable(&fold.state.run), before);
        assert!(fold.state.run.amount_details.is_empty());
    }
    #[test]
    fn continued_branches_restore_partial_cost_and_never_reuse_another_paths_knowledge() {
        let mut book = crate::compile(vec![Source::new(
            "paths.ax",
            "base USD\naccount checking\naccount euros\nopening 2026-01-01\n  checking 100 USD\n2026-02-05 checking ? USD -> euros 10 EUR\n2026-02-06 euros 1 EUR -> checking 2 USD\n",
        )]);
        let split = book
            .events
            .partition_point(|event| event.day <= "2026-01-31".parse().unwrap());
        let program: Vec<_> = book.events.drain(split..).collect();
        let at = "2026-02-28".parse().unwrap();
        let mut continuation =
            Continuation::new(&book, "2026-01-31".parse().unwrap(), at, &program);
        for basis in [None, Some(Money::from(25)), None, Some(Money::ZERO)] {
            let mut branch = program.clone();
            branch[0].basis = basis.map(|basis| Quantity::new(basis, book.base));
            let expected =
                continuation_tests::observable(&evaluate_events(&book, at, &branch, true));
            let actual = continuation.with_events(&branch, continuation_tests::observable);
            assert_eq!(actual, expected);
        }
    }
}

#[cfg(test)]
mod layout_tests {
    use super::*;
    #[test]
    fn sparse_knowledge_keeps_the_ordinary_motion_and_parcel_metadata_compact() {
        assert_eq!(size_of::<Posting>(), 172);
        assert_eq!(size_of::<ParcelMetadata>(), 2);
        assert_eq!(size_of::<Lot>(), 76);
        println!(
            "MotionDetail={} Take={} ParcelState={} Movement={} Settlement={}",
            size_of::<MotionDetail>(),
            size_of::<Take>(),
            size_of::<ParcelState>(),
            size_of::<Movement>(),
            size_of::<Settlement>()
        );
    }
}
