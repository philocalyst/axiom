//! Loan starts are dated lifecycle transitions, not installment occurrences.
//! All three starts stage amortization state before any balanced movement and
//! its laws. Reconstructed/written openings carry debt only; advances carry cash.
use super::*;

pub(super) enum LoanStart<'a> {
    Reconstructed(Day),
    Written(&'a Event),
    Advance(&'a Event),
}
pub(super) enum ContractAction<'a> {
    Start(LoanStart<'a>),
    Installment(Day),
}
impl<'a> ContractAction<'a> {
    pub fn resolve(book: &Book, promise: &Promise, event: &'a Event) -> Result<Self, Fault> {
        if promise
            .loan
            .as_ref()
            .is_some_and(|loan| event.day == loan.originated)
        {
            return Ok(Self::Start(LoanStart::Advance(event)));
        }
        book.keeps(promise, event.day)
            .map(Self::Installment)
            .ok_or_else(|| {
                Fault::new(
                    Code::InvalidDate,
                    "contract occurrence is outside every schedule's grace window",
                )
            })
    }
}

/// Select debt-only openings without installing state ahead of its causal day.
pub(super) fn openings<'a>(
    book: &'a Book,
    additional: &'a [Event],
    at: Day,
) -> impl Iterator<Item = (usize, Day)> + 'a {
    let first = book
        .observation_start()
        .into_iter()
        .chain(additional.first().map(|event| event.day))
        .min();
    book.promises
        .iter()
        .enumerate()
        .filter_map(move |(index, promise)| {
            let loan = promise.loan.as_ref()?;
            if book.events.iter().chain(additional).any(|event| {
                event.action == Action::Opening && event.to == promise.name
                    || event.action == Action::Keep
                        && event.from == promise.name
                        && event.day == loan.originated
            }) {
                return None;
            }
            let day = match first {
                Some(day) if loan.originated < day => day,
                None => loan.originated,
                _ => return None,
            };
            (day <= at).then_some((index, day))
        })
}
impl LoanState {
    /// Terms imply only the installments strictly before an opening, never a
    /// cash advance or a payment made on the opening day.
    fn before(book: &Book, promise: &Promise, day: Day) -> Result<(Money, Self), Fault> {
        let loan = promise.loan.as_ref().unwrap();
        let precision = book.precision(promise.amount.unit);
        let mut state = Self::initial(loan, precision)?;
        let mut balance = loan.principal;
        let from = loan.originated.add_days(1).unwrap_or(Day::MAX);
        let until = day.add_days(-1).unwrap_or(Day::MIN);
        for due in book
            .scheduled_days(promise, from, until)
            .take(loan.payments as usize)
        {
            if balance <= Money::ZERO {
                break;
            }
            let (next, _, principal) = state.advance(
                loan,
                balance,
                loan.rate_at(book, promise.name, due),
                precision,
                None,
            )?;
            balance = balance.checked_sub(principal).ok_or_else(Fault::overflow)?;
            state = next;
        }
        Ok((balance, state))
    }
}
impl Fold<'_> {
    pub(super) fn begin_loan(&mut self, index: usize, start: LoanStart<'_>) -> Result<(), Fault> {
        let promise = &self.book.promises[index];
        let loan = promise.loan.as_ref().unwrap();
        let (event, state) = match start {
            LoanStart::Reconstructed(day) => {
                let (balance, state) = LoanState::before(self.book, promise, day)?;
                let mut event = Event::at(
                    day,
                    promise.name,
                    Action::Opening,
                    promise.location,
                    promise.anchor,
                );
                event.to = promise.name;
                event.quantity = Some(Quantity::new(balance, promise.amount.unit));
                (event, state)
            }
            LoanStart::Written(event) => {
                let state = match self.run.loans.get(&promise.name) {
                    Some(state) => *state,
                    None => LoanState::before(self.book, promise, event.day)?.1,
                };
                (event.clone(), state)
            }
            LoanStart::Advance(event) => {
                if self.run.loans.contains_key(&promise.name) {
                    return Err(Fault::new(
                        Code::Duplicate,
                        "loan origination was already recorded",
                    ));
                }
                if event.quantity.is_some() || event.price.is_some() || event.unknown {
                    return Err(Fault::new(
                        Code::InvalidAmount,
                        "loan origination uses the contract principal without another amount or price",
                    ));
                }
                if !self.book.active_at(promise.name, event.day) {
                    return Err(Fault::new(
                        Code::Assertion,
                        "loan origination is waived or the contract has ended",
                    ));
                }
                let mut event = event.clone();
                event.action = Action::Transfer;
                event.from = promise.name;
                event.to = promise.holding;
                event.owner = self.book.owner(promise.holding);
                event.purpose = promise.purpose;
                event.quantity = Some(Quantity::new(loan.principal, promise.amount.unit));
                (
                    event,
                    LoanState::initial(loan, self.book.precision(promise.amount.unit))?,
                )
            }
        };
        self.undo.push(Undo::Loan(
            promise.name,
            self.run.loans.get(&promise.name).copied(),
        ));
        self.run.loans.insert(promise.name, state);
        match event.action {
            Action::Opening => self.opening(&event),
            _ => self.post(&event, Money::ZERO),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }
    fn book() -> Book {
        crate::compile(vec![Source::new(
            "book.ax",
            "account checking : bank\ncontract home-loan with lender\n  loan 300 USD on 2026-01-15 at 0% over 3m\n  monthly on 1 from checking\n  from 2026-02-01\nopening 2026-02-01\n  checking 1000 USD\n",
        )])
    }
    #[test]
    fn future_openings_are_absent_from_prepared_and_early_live_state() {
        let book = book();
        let (mut fold, _) = prepare(&book, day("2026-02-01"), &[]);
        assert!(fold.run.loans.is_empty());
        assert!(fold.run.positions.is_empty());
        fold.advance(std::iter::empty(), day("2026-01-14"), false, false);
        assert!(fold.run.loans.is_empty());
        assert!(fold.run.positions.is_empty());
        fold.advance(std::iter::empty(), day("2026-02-01"), false, false);
        assert_eq!(fold.run.loans.len(), 1);
        assert_eq!(fold.run.positions.len(), 1);
        assert_eq!(fold.run.positions[0].balance, Money::from(-300));
        assert!(fold.run.postings.is_empty());
    }
    #[test]
    fn future_loan_opening_is_rewound_with_each_speculative_branch() {
        let book = book();
        let mut continuation = Continuation::new(&book, day("2026-01-14"), day("2026-02-01"), &[]);
        assert!(continuation.fold.run.loans.is_empty());
        for _ in 0..3 {
            continuation.with_events(&[], |run| {
                assert_eq!(run.loans.len(), 1);
                assert_eq!(
                    run.positions.iter().map(|p| p.balance).sum::<Money>(),
                    Money::from(700)
                );
            });
            assert!(continuation.fold.run.loans.is_empty());
            assert!(continuation.fold.run.positions.is_empty());
        }
    }
}
