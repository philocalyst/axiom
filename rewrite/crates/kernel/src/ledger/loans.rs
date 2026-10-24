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
        if let Action::Installment(due) = event.action {
            return Ok(Self::Installment(due));
        }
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
    let first = book.observation_start();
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
/// An immutable expected transition; this never changes posted money.
#[derive(Clone, Copy, Debug)]
pub enum LoanEntryKind {
    Pay(u32),
    Prepay,
    Rate,
}
#[derive(Clone, Copy, Debug)]
pub struct LoanEntry {
    pub day: Day,
    pub kind: LoanEntryKind,
    pub interest: Money,
    pub principal: Money,
    pub remaining: Money,
    pub state: LoanState,
}
#[derive(Clone, Debug, Default)]
pub struct LoanSchedule {
    entries: Vec<LoanEntry>,
}
impl LoanSchedule {
    pub fn entries(&self) -> &[LoanEntry] {
        &self.entries
    }
    pub fn entries_in(&self, range: std::ops::RangeInclusive<Day>) -> &[LoanEntry] {
        if range.is_empty() {
            return &[];
        }
        let from = self
            .entries
            .partition_point(|entry| entry.day < *range.start());
        let until = self
            .entries
            .partition_point(|entry| entry.day <= *range.end());
        &self.entries[from..until]
    }
    pub fn payments(&self) -> impl Iterator<Item = &LoanEntry> {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.kind, LoanEntryKind::Pay(_)))
    }
    pub fn payment(&self, day: Day) -> Option<&LoanEntry> {
        self.entries_in(day..=day)
            .iter()
            .find(|entry| matches!(entry.kind, LoanEntryKind::Pay(_)))
    }
    pub(super) fn before(
        &self,
        book: &Book,
        promise: &Promise,
        day: Day,
    ) -> Result<(Money, LoanState), Fault> {
        let count = self.entries.partition_point(|entry| entry.day < day);
        match count.checked_sub(1).map(|index| self.entries[index]) {
            Some(entry) => Ok((entry.remaining, entry.state)),
            None => {
                let loan = promise.loan.as_ref().unwrap();
                Ok((
                    loan.principal,
                    LoanState::initial(loan, book.precision(promise.amount.unit))?,
                ))
            }
        }
    }
}
#[derive(Clone, Copy)]
enum LoanInput {
    Pay(u32),
    Prepay(Money),
    Rate(Money),
}
impl LoanInput {
    fn rank(self) -> u8 {
        match self {
            Self::Rate(_) => 0,
            Self::Pay(_) => 1,
            Self::Prepay(_) => 2,
        }
    }
}
// Reuse the shared binder/quantity decoder. Only statically known authored
// movements enter the expected walk; holdings-dependent inputs stay observed.
fn prepayments(book: &Book, promise: &Promise, inputs: &mut Vec<(Day, LoanInput)>) {
    let mut collect = |event: &Event| {
        if event.mode != Mode::Posted || event.unknown {
            return;
        }
        let Ok(event) = oriented(event) else {
            return;
        };
        if event.to != promise.name || event.from == promise.name {
            return;
        }
        if let Ok((_, arrived)) = event.quantities(|unit| book.precision(unit))
            && arrived.unit == promise.amount.unit
            && arrived.value > Money::ZERO
        {
            inputs.push((event.day, LoanInput::Prepay(arrived.value)));
        }
    };
    for event in &book.events {
        match event.action {
            Action::Transfer | Action::Exchange => collect(event),
            Action::Compound(id) if event.mode == Mode::Posted && !event.unknown => {
                let known = std::cell::Cell::new(true);
                let bound = book.flows[id as usize].bind(
                    event,
                    &book.parts,
                    |_, _| {
                        known.set(false);
                        Money::ZERO
                    },
                    |_| {
                        known.set(false);
                        None
                    },
                    |account, value| {
                        if book.is_debt(account) { -value } else { value }
                    },
                    |unit| book.precision(unit),
                );
                if known.get()
                    && let Ok(parts) = bound
                {
                    for part in parts {
                        collect(&part.event(event));
                    }
                }
            }
            _ => {}
        }
    }
}
fn prepay(
    state: &mut LoanState,
    remaining: &mut Money,
    limit: &mut u32,
    loan: &Loan,
    precision: u32,
    amount: Money,
) -> Result<Money, Fault> {
    let principal = amount.min(*remaining);
    *remaining = remaining
        .checked_sub(principal)
        .ok_or_else(Fault::overflow)?;
    if *remaining > Money::ZERO {
        if loan.recast {
            *state = state.reprice(*remaining, state.rate, precision, *limit)?;
        } else {
            let (mut cursor, mut balance) = (*state, *remaining);
            while balance > Money::ZERO && cursor.payments < *limit {
                let (next, _, paid) = cursor.advance(balance, precision, *limit)?;
                balance = balance.checked_sub(paid).ok_or_else(Fault::overflow)?;
                cursor = next;
            }
            *limit = cursor.payments;
        }
    }
    Ok(principal)
}
fn schedule(book: &Book, promise: &Promise) -> Result<LoanSchedule, Fault> {
    let loan = promise.loan.as_ref().unwrap();
    let precision = book.precision(promise.amount.unit);
    let mut inputs = Vec::new();
    let after = loan.originated.add_days(1).unwrap_or(Day::MAX);
    for (ordinal, day) in book
        .scheduled_days(promise, after, promise.end)
        .take(loan.payments as usize)
        .enumerate()
    {
        inputs.push((day, LoanInput::Pay(ordinal as u32)));
    }
    let mut previous_rate = loan.annual_rate;
    for (day, _, _) in book.property_segments(promise.name, "at", loan.originated, Day::MAX) {
        let rate = loan.rate_at(book, promise.name, day);
        if rate != previous_rate {
            inputs.push((day, LoanInput::Rate(rate)));
            previous_rate = rate;
        }
    }
    let mut written = Vec::new();
    for event in &book.events {
        if event.action == Action::Keep
            && event.from == promise.name
            && event.day != loan.originated
            && let Some(quantity) = event.quantity.filter(|q| q.unit == promise.amount.unit)
            && let Some(due) = book.keeps(promise, event.day)
        {
            written.push((due, quantity.value));
        }
    }
    prepayments(book, promise, &mut inputs);
    written.sort_by_key(|(day, _)| *day);
    written.dedup_by_key(|(day, _)| *day);
    inputs.sort_by_key(|(day, input)| (*day, input.rank()));
    let mut state = LoanState::initial(loan, precision)?;
    let mut remaining = loan.principal;
    let mut limit = loan.payments;
    let mut result = LoanSchedule::default();
    for (day, input) in inputs
        .into_iter()
        .filter(|(day, _)| *day >= loan.originated)
    {
        if remaining <= Money::ZERO {
            break;
        }
        let (kind, interest, principal) = match input {
            LoanInput::Rate(rate) => {
                state = state.reprice(remaining, rate, precision, limit)?;
                (LoanEntryKind::Rate, Money::ZERO, Money::ZERO)
            }
            LoanInput::Prepay(amount) => {
                let principal = prepay(
                    &mut state,
                    &mut remaining,
                    &mut limit,
                    loan,
                    precision,
                    amount,
                )?;
                (LoanEntryKind::Prepay, Money::ZERO, principal)
            }
            LoanInput::Pay(ordinal) => {
                let (next, interest, principal) = state.advance(remaining, precision, limit)?;
                state = next;
                remaining = remaining
                    .checked_sub(principal)
                    .ok_or_else(Fault::overflow)?;
                (LoanEntryKind::Pay(ordinal), interest, principal)
            }
        };
        result.entries.push(LoanEntry {
            day,
            kind,
            interest,
            principal,
            remaining,
            state,
        });
        if matches!(input, LoanInput::Pay(_)) && remaining > Money::ZERO {
            // A written excess is principal beyond the normative payment. A
            // short observed payment does not rewrite the expected schedule.
            let total = interest
                .checked_add(principal)
                .ok_or_else(Fault::overflow)?;
            let extra = written
                .binary_search_by_key(&day, |(day, _)| *day)
                .ok()
                .map_or(Money::ZERO, |index| {
                    (written[index].1 - total).max(Money::ZERO)
                })
                .min(remaining);
            if extra > Money::ZERO {
                let extra = prepay(
                    &mut state,
                    &mut remaining,
                    &mut limit,
                    loan,
                    precision,
                    extra,
                )?;
                result.entries.push(LoanEntry {
                    day,
                    kind: LoanEntryKind::Prepay,
                    interest: Money::ZERO,
                    principal: extra,
                    remaining,
                    state,
                });
            }
        }
    }
    result.entries.shrink_to_fit();
    Ok(result)
}
pub(crate) fn compile(book: &Book) -> (BTreeMap<Sym, LoanSchedule>, Vec<Diagnostic>) {
    let mut schedules = BTreeMap::new();
    let mut diagnostics = Vec::new();
    for (_, promise) in book
        .promises
        .iter()
        .enumerate()
        .filter(|(index, p)| p.loan.is_some() && book.promises.index_of(p.name) == Some(*index))
    {
        let value = match schedule(book, promise) {
            Ok(value) => value,
            Err(fault) => {
                diagnostics.push(Diagnostic::error(
                    fault.code,
                    promise.location,
                    fault.message,
                ));
                LoanSchedule::default()
            }
        };
        schedules.insert(promise.name, value);
    }
    (schedules, diagnostics)
}
impl Fold<'_> {
    pub(super) fn begin_loan(&mut self, index: usize, start: LoanStart<'_>) -> Result<(), Fault> {
        let promise = &self.book.promises[index];
        let loan = promise.loan.as_ref().unwrap();
        let (event, state) = match start {
            LoanStart::Reconstructed(day) => {
                let (balance, state) =
                    self.book.loan_schedules[&promise.name].before(self.book, promise, day)?;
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
                    None => {
                        self.book.loan_schedules[&promise.name]
                            .before(self.book, promise, event.day)?
                            .1
                    }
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
            Action::Opening => self.opening(&event, HistoryOrigin::Source(event.anchor)),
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
        let (mut fold, _) = prepare(&book, day("2026-02-01"), &[], None);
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
