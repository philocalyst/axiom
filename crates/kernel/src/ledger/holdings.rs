//! Economic positions are a view over inventory and open obligations. A claim
//! contributes to wealth without becoming spendable cash in its owner's bank.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HoldingKind {
    Inventory,
    Receivable,
    Payable,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct Holding {
    #[serde(skip)]
    pub claim: Option<super::ClaimId>,
    pub account: Sym,
    pub owner: Sym,
    pub quantity: Quantity,
    pub kind: HoldingKind,
    pub anchor: Option<Anchor>,
    pub location: Option<Location>,
}
impl Holding {
    /// The financial title of a position, including the tab of an obligation.
    pub fn counted_at(self, book: &Book, run: &Run) -> crate::recognition::CountedAt {
        match self.claim {
            Some(id) => crate::recognition::CountedAt::claim(
                book,
                &run.claims[id.0],
                self.owner,
                self.kind == HoldingKind::Receivable,
            ),
            None => crate::recognition::CountedAt::Account(self.account),
        }
    }
    /// Inventory belongs to its account hierarchy. An obligation also belongs
    /// to its legal owner, although its displayed account is the counterparty.
    pub fn within(self, book: &Book, subject: Sym, day: Day) -> bool {
        book.contains(subject, self.account, day)
            || self.kind != HoldingKind::Inventory && book.contains(subject, self.owner, day)
    }
}
impl Run {
    /// Value any economic projection with the same checked quote and sum rules.
    pub fn value_holdings(
        &self,
        book: &Book,
        day: Day,
        holdings: impl IntoIterator<Item = Holding>,
    ) -> Result<Money, Code> {
        holdings.into_iter().try_fold(Money::ZERO, |sum, holding| {
            let value = self
                .convert(holding.quantity, book.base, day)
                .ok_or(Code::MissingPrice)?;
            sum.checked_add(value).ok_or(Code::Overflow)
        })
    }
    pub fn net_worth(&self, book: &Book, day: Day) -> Result<Money, Code> {
        self.value_holdings(book, day, self.holdings_at(book, day))
    }
    /// Current fold state, also usable while a law is evaluating a live event.
    pub fn holdings<'a>(&'a self, book: &'a Book) -> impl Iterator<Item = Holding> + 'a {
        self.holding_iter(book, None)
    }
    /// A dated projection of frozen history; no settlement replay or daily array.
    pub fn holdings_at<'a>(
        &'a self,
        book: &'a Book,
        day: Day,
    ) -> impl Iterator<Item = Holding> + 'a {
        self.holding_iter(book, Some(day))
    }
    fn holding_iter<'a>(
        &'a self,
        book: &'a Book,
        day: Option<Day>,
    ) -> impl Iterator<Item = Holding> + 'a {
        let inventory = self
            .positions
            .iter()
            .enumerate()
            .map(move |(index, position)| {
                let definition = book.definitions.get(&position.key.account);
                Holding {
                    claim: None,
                    account: position.key.account,
                    owner: book.owner(position.key.account),
                    quantity: Quantity::new(
                        day.map_or(position.balance, |day| self.histories.at(index, day)),
                        position.key.unit,
                    ),
                    kind: HoldingKind::Inventory,
                    anchor: definition.map(|definition| definition.anchor),
                    location: definition.map(|definition| definition.location),
                }
            });
        let claims = self
            .claims
            .iter()
            .enumerate()
            .flat_map(move |(index, claim)| {
                let remaining = day.map_or(claim.remaining, |day| self.claim_remaining(index, day));
                let holding = |account, party, kind| Holding {
                    claim: Some(super::ClaimId(index)),
                    account,
                    owner: book.owner(party),
                    quantity: Quantity::new(
                        if kind == HoldingKind::Payable {
                            -remaining
                        } else {
                            remaining
                        },
                        claim.amount.unit,
                    ),
                    kind,
                    anchor: Some(claim.anchor),
                    location: Some(claim.location),
                };
                [
                    book.owned(claim.creditor).then(|| {
                        holding(
                            if book.is_claim(claim.creditor) {
                                claim.creditor
                            } else {
                                claim.debtor
                            },
                            claim.creditor,
                            HoldingKind::Receivable,
                        )
                    }),
                    book.owned(claim.debtor).then(|| {
                        holding(
                            if book.is_claim(claim.debtor) {
                                claim.debtor
                            } else {
                                claim.creditor
                            },
                            claim.debtor,
                            HoldingKind::Payable,
                        )
                    }),
                ]
                .into_iter()
                .flatten()
            });
        inventory.chain(claims)
    }
}
