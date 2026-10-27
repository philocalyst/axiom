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
    Installment { stream: StreamId, due: Day },
}
impl<'a> ContractAction<'a> {
    pub fn resolve(book: &Book, promise: &Contract, event: &'a Event) -> Result<Self, Fault> {
        if let Action::Installment(stream) = event.action {
            if book.stream(stream).contract != promise.name {
                return Err(Fault::new(
                    Code::WrongKind,
                    "occurrence stream belongs to another contract",
                ));
            }
            return Ok(Self::Installment {
                stream,
                due: event.day,
            });
        }
        if promise
            .loan
            .as_ref()
            .is_some_and(|loan| event.day == loan.originated)
        {
            return Ok(Self::Start(LoanStart::Advance(event)));
        }
        match book.keeps(promise, event.day) {
            Keeps::Occurrence { stream, due } => Ok(Self::Installment { stream, due }),
            Keeps::Outside => Err(Fault::new(
                Code::InvalidDate,
                "contract occurrence is outside every schedule's grace window",
            )),
            Keeps::Ambiguous => Err(Fault::new(
                Code::AmbiguousName,
                "contract occurrence is equally close to independent schedules",
            )),
        }
    }
}

/// Select debt-only openings without installing state ahead of its causal day.
pub(super) fn openings<'a>(
    book: &'a Book,
    selected: Selection<'a>,
    additional: &'a [Event],
    at: Day,
) -> impl Iterator<Item = (usize, Day)> + 'a {
    let first = selected.observation_start();
    book.promises
        .iter()
        .enumerate()
        .filter_map(move |(index, promise)| {
            let loan = promise.loan.as_ref()?;
            if selected.iter().chain(additional).any(|event| {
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
    Halt { index: Sym },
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
pub(crate) struct LoanSchedules {
    entries: Vec<LoanEntry>,
    offsets: Vec<usize>,
}
impl LoanSchedules {
    pub(crate) fn get(&self, contract: usize) -> LoanSchedule<'_> {
        LoanSchedule {
            entries: &self.entries[self.offsets[contract]..self.offsets[contract + 1]],
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct LoanSchedule<'book> {
    entries: &'book [LoanEntry],
}
impl<'book> LoanSchedule<'book> {
    pub fn entries(self) -> &'book [LoanEntry] {
        self.entries
    }
    pub fn entries_in(self, range: std::ops::RangeInclusive<Day>) -> &'book [LoanEntry] {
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
    pub fn payments(self) -> impl Iterator<Item = &'book LoanEntry> + 'book {
        self.entries
            .iter()
            .filter(|entry| matches!(entry.kind, LoanEntryKind::Pay(_)))
    }
    pub fn payment(self, day: Day) -> Option<&'book LoanEntry> {
        self.entries_in(day..=day)
            .iter()
            .find(|entry| matches!(entry.kind, LoanEntryKind::Pay(_)))
    }
    pub fn halt(self) -> Option<(Day, Sym)> {
        let entry = self.entries.last()?;
        match entry.kind {
            LoanEntryKind::Halt { index } => Some((entry.day, index)),
            _ => None,
        }
    }
    pub(super) fn check(self, book: &Book, day: Day) -> Result<(), Fault> {
        match self.halt().filter(|(halt, _)| *halt <= day) {
            Some((halt, index)) => Err(Fault::new(
                Code::InvalidAmount,
                format!(
                    "loan reset index {} has no positive constant rate on {halt}",
                    book.text(index)
                ),
            )),
            None => Ok(()),
        }
    }
    pub(super) fn before(
        &self,
        book: &Book,
        promise: &Contract,
        day: Day,
    ) -> Result<(Money, LoanState), Fault> {
        let schedule_stream = book
            .promises
            .regular(promise)
            .expect("loan regular stream")
            .1;
        let count = self.entries.partition_point(|entry| entry.day < day);
        match count.checked_sub(1).map(|index| self.entries[index]) {
            Some(entry) => Ok((entry.remaining, entry.state)),
            None => {
                let loan = promise.loan.as_ref().unwrap();
                Ok((
                    loan.principal.value,
                    LoanState::initial(
                        loan,
                        schedule_stream.cadence,
                        book.precision(promise.loan.as_ref().unwrap().principal.unit),
                    )?,
                ))
            }
        }
    }
}
#[derive(Clone, Copy)]
enum LoanInput {
    Reset,
    Written(Money),
    Pay(u32),
    Prepay(Money),
    Rate(Money),
}
impl LoanInput {
    fn rank(self) -> u8 {
        match self {
            Self::Reset => 0,
            Self::Rate(_) => 1,
            Self::Written(_) => 2,
            Self::Pay(_) => 3,
            Self::Prepay(_) => 4,
        }
    }
}
#[derive(Clone, Copy)]
struct AuthoredInput {
    contract: usize,
    day: Day,
    input: LoanInput,
}
// Reuse the shared binder/quantity decoder once per source compound. Inputs
// retain published event/part order within a contract, day and input rank.
fn movement(book: &Book, event: &Event, inputs: &mut Vec<AuthoredInput>) {
    if event.mode != Mode::Posted || !event.unknown.is_empty() {
        return;
    }
    let Ok(event) = oriented(event) else {
        return;
    };
    let Some(contract) = book.promises.index_of(event.to) else {
        return;
    };
    let promise = &book.promises[contract];
    if promise.loan.is_none() || event.from == promise.name {
        return;
    }
    if let Ok((_, arrived)) = event.quantities(|unit| book.precision(unit))
        && arrived.unit == promise.loan.as_ref().unwrap().principal.unit
        && arrived.value > Money::ZERO
    {
        inputs.push(AuthoredInput {
            contract,
            day: event.day,
            input: LoanInput::Prepay(arrived.value),
        });
    }
}
fn authored(book: &Book) -> Vec<AuthoredInput> {
    let mut inputs = Vec::new();
    for event in &book.events {
        match event.action {
            Action::Keep => {
                if let Some(contract) = book.promises.index_of(event.from) {
                    let promise = &book.promises[contract];
                    if let Some(loan) = &promise.loan
                        && event.day != loan.originated
                        && let Some(quantity) = event
                            .quantity
                            .filter(|q| q.unit == promise.loan.as_ref().unwrap().principal.unit)
                        && let Keeps::Occurrence { due: day, .. } = book.keeps(promise, event.day)
                    {
                        inputs.push(AuthoredInput {
                            contract,
                            day,
                            input: LoanInput::Written(quantity.value),
                        });
                    }
                }
            }
            Action::Transfer | Action::Exchange => movement(book, event, &mut inputs),
            Action::Compound(id) if event.mode == Mode::Posted && event.unknown.is_empty() => {
                let known = std::cell::Cell::new(true);
                let bound = book.flows[id as usize].bind(
                    event,
                    book,
                    |account, _| {
                        known.set(false);
                        Ok(crate::flow::Inventory {
                            account,
                            balance: Money::ZERO,
                            available: Money::ZERO,
                        })
                    },
                    |_| {
                        known.set(false);
                        None
                    },
                    |expression, _| {
                        book.expression(expression)
                            .evaluate(&crate::expr::Constant(book))
                            .and_then(|value| {
                                value.quantity(book.base, book.precision(book.base) as u8)
                            })
                            .map_err(|_| {
                                crate::flow::Error::Inference(
                                    "a loan input reads live ledger state",
                                )
                            })
                    },
                );
                if known.get()
                    && let Ok(parts) = bound
                {
                    for part in parts {
                        movement(book, &part.event(event, book), &mut inputs);
                    }
                }
            }
            _ => {}
        }
    }
    inputs.sort_by_key(|input| (input.contract, input.day, input.input.rank()));
    inputs
}
fn prepay(
    state: &mut LoanState,
    remaining: &mut Money,
    limit: &mut u32,
    loan: &Loan,
    cadence: Cadence,
    precision: u32,
    amount: Money,
) -> Result<Money, Fault> {
    let principal = amount.min(*remaining);
    *remaining = remaining
        .checked_sub(principal)
        .ok_or_else(Fault::overflow)?;
    if *remaining > Money::ZERO {
        if loan.recast {
            *state = state.reprice(*remaining, state.rate, cadence, precision, *limit)?;
        } else {
            let (mut cursor, mut balance) = (*state, *remaining);
            while balance > Money::ZERO && cursor.payments < *limit {
                let (next, _, paid) = cursor.advance(balance, cadence, precision, *limit)?;
                balance = balance.checked_sub(paid).ok_or_else(Fault::overflow)?;
                cursor = next;
            }
            *limit = cursor.payments;
        }
    }
    Ok(principal)
}
fn schedule(
    book: &Book,
    promise: &Contract,
    authored: &[AuthoredInput],
    entries: &mut Vec<LoanEntry>,
) -> Result<(), Fault> {
    let loan = promise.loan.as_ref().unwrap();
    let schedule_stream = book
        .promises
        .regular(promise)
        .expect("loan regular stream")
        .1;
    let precision = book.precision(promise.loan.as_ref().unwrap().principal.unit);
    let after = loan.originated.add_days(1).unwrap_or(Day::MAX);
    let last = loan.reset.as_ref().and_then(|_| {
        book.scheduled_days(schedule_stream, after, promise.end)
            .take(loan.payments as usize)
            .last()
    });
    let mut resets = loan
        .reset
        .into_iter()
        .flat_map(LoanReset::days)
        .take_while(|day| last.is_some_and(|last| *day <= last))
        .map(|day| (day, LoanInput::Reset))
        .peekable();
    let mut payments = book
        .scheduled_days(schedule_stream, after, promise.end)
        .take(loan.payments as usize)
        .enumerate()
        .map(|(ordinal, day)| (day, LoanInput::Pay(ordinal as u32)))
        .peekable();
    let mut previous_rate = loan.annual_rate;
    let mut rates = book
        .property_segments(promise.name, "at", loan.originated, Day::MAX)
        .filter_map(|(day, _, _)| {
            let rate = loan.rate_at(book, promise.name, day);
            let changed = rate != previous_rate;
            previous_rate = rate;
            changed.then_some((day, LoanInput::Rate(rate)))
        })
        .peekable();
    let mut authored = authored
        .iter()
        .map(|input| (input.day, input.input))
        .peekable();
    let mut written = None;
    let mut state = LoanState::initial(loan, schedule_stream.cadence, precision)?;
    let mut remaining = loan.principal.value;
    let mut limit = loan.payments;
    while let Some((stream, (day, input))) = [
        resets.peek(),
        rates.peek(),
        payments.peek(),
        authored.peek(),
    ]
    .into_iter()
    .enumerate()
    .filter_map(|(stream, input)| input.copied().map(|input| (stream, input)))
    .min_by_key(|(_, (day, input))| (*day, input.rank()))
    {
        match stream {
            0 => resets.next(),
            1 => rates.next(),
            2 => payments.next(),
            _ => authored.next(),
        };
        if day < loan.originated {
            continue;
        }
        if remaining <= Money::ZERO {
            break;
        }
        let (kind, interest, principal) = match input {
            LoanInput::Reset => {
                let reset = loan.reset.unwrap();
                let rate = book
                    .parameters
                    .get(&reset.index)
                    .and_then(|parameter| parameter.row_at(day, &[]))
                    .and_then(|(_, value)| match value {
                        ParameterValue::Scalar(Term::Value(value)) => Some(*value),
                        ParameterValue::Scalar(Term::Expression(_))
                        | ParameterValue::Schedule(_) => None,
                    })
                    .filter(|value| matches!(value, crate::expr::Value::Scalar(_)))
                    .and_then(|value| value.decimal().ok())
                    .filter(|value| *value > Money::ZERO)
                    .and_then(|index| reset.rate(loan.annual_rate, state.rate, index))
                    .map(|rate| rate.clamp(Money::ZERO, Money::ONE));
                let Some(rate) = rate else {
                    entries.push(LoanEntry {
                        day,
                        kind: LoanEntryKind::Halt { index: reset.index },
                        interest: Money::ZERO,
                        principal: Money::ZERO,
                        remaining,
                        state,
                    });
                    break;
                };
                state =
                    state.reprice(remaining, rate, schedule_stream.cadence, precision, limit)?;
                (LoanEntryKind::Rate, Money::ZERO, Money::ZERO)
            }
            LoanInput::Written(amount) => {
                if written.is_none_or(|(due, _)| due != day) {
                    written = Some((day, amount));
                }
                continue;
            }
            LoanInput::Rate(rate) => {
                state =
                    state.reprice(remaining, rate, schedule_stream.cadence, precision, limit)?;
                (LoanEntryKind::Rate, Money::ZERO, Money::ZERO)
            }
            LoanInput::Prepay(amount) => {
                let principal = prepay(
                    &mut state,
                    &mut remaining,
                    &mut limit,
                    loan,
                    schedule_stream.cadence,
                    precision,
                    amount,
                )?;
                (LoanEntryKind::Prepay, Money::ZERO, principal)
            }
            LoanInput::Pay(ordinal) => {
                let (next, interest, principal) =
                    state.advance(remaining, schedule_stream.cadence, precision, limit)?;
                state = next;
                remaining = remaining
                    .checked_sub(principal)
                    .ok_or_else(Fault::overflow)?;
                (LoanEntryKind::Pay(ordinal), interest, principal)
            }
        };
        entries.push(LoanEntry {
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
                .filter(|(due, _)| *due == day)
                .map_or(Money::ZERO, |(_, amount)| (amount - total).max(Money::ZERO))
                .min(remaining);
            if extra > Money::ZERO {
                let extra = prepay(
                    &mut state,
                    &mut remaining,
                    &mut limit,
                    loan,
                    schedule_stream.cadence,
                    precision,
                    extra,
                )?;
                entries.push(LoanEntry {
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
    Ok(())
}
pub(crate) fn compile(book: &Book) -> (LoanSchedules, Vec<Diagnostic>) {
    let mut schedules = LoanSchedules::default();
    let mut diagnostics = Vec::new();
    if !book.promises.iter().enumerate().any(|(index, promise)| {
        promise.loan.is_some() && book.promises.index_of(promise.name) == Some(index)
    }) {
        return (schedules, diagnostics);
    }
    let inputs = authored(book);
    let mut cursor = 0;
    schedules.offsets = Vec::with_capacity(book.promises.len() + 1);
    schedules.offsets.push(0);
    for (index, promise) in book.promises.iter().enumerate() {
        let end = cursor + inputs[cursor..].partition_point(|input| input.contract == index);
        let start = schedules.entries.len();
        if promise.loan.is_some()
            && book.promises.index_of(promise.name) == Some(index)
            && let Err(fault) =
                schedule(book, promise, &inputs[cursor..end], &mut schedules.entries)
        {
            schedules.entries.truncate(start);
            diagnostics.push(Diagnostic::error(
                fault.code,
                promise.location,
                fault.message,
            ));
        }
        schedules.offsets.push(schedules.entries.len());
        cursor = end;
    }
    schedules.entries.shrink_to_fit();
    (schedules, diagnostics)
}
impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn begin_loan(&mut self, index: usize, start: LoanStart<'_>) -> Result<(), Fault> {
        let promise = &self.book.promises[index];
        let schedule_stream = self
            .book
            .promises
            .regular(promise)
            .expect("loan regular stream")
            .1;
        if !self.book.valid_stream(schedule_stream) {
            return Ok(());
        }
        let loan = promise.loan.as_ref().unwrap();
        let (event, state) = match start {
            LoanStart::Reconstructed(day) => {
                let (balance, state) = self
                    .book
                    .loan_schedule(promise.name)
                    .unwrap()
                    .before(self.book, promise, day)?;
                let mut event = Event::at(
                    day,
                    promise.name,
                    Action::Opening,
                    promise.location,
                    promise.anchor,
                );
                event.to = promise.name;
                event.quantity = Some(Quantity::new(
                    balance,
                    promise.loan.as_ref().unwrap().principal.unit,
                ));
                (event, state)
            }
            LoanStart::Written(event) => {
                let state = match self.state.run.loans.get(&promise.name) {
                    Some(state) => *state,
                    None => {
                        self.book
                            .loan_schedule(promise.name)
                            .unwrap()
                            .before(self.book, promise, event.day)?
                            .1
                    }
                };
                (event.clone(), state)
            }
            LoanStart::Advance(event) => {
                if self.state.run.loans.contains_key(&promise.name) {
                    return Err(Fault::new(
                        Code::Duplicate,
                        "loan origination was already recorded",
                    ));
                }
                if event.quantity.is_some() || event.price.is_some() || !event.unknown.is_empty() {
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
                event.to = schedule_stream.header.holding;
                event.attribution.owner = self.book.owner(schedule_stream.header.holding);
                if event.attribution.payee == Sym(0) {
                    event.attribution.payee = promise.party;
                }
                event.attribution.purpose = schedule_stream.header.attribution.purpose;
                event.purpose_from = schedule_stream.header.purpose_from;
                event.quantity = Some(Quantity::new(
                    loan.principal.value,
                    promise.loan.as_ref().unwrap().principal.unit,
                ));
                (
                    event,
                    LoanState::initial(
                        loan,
                        schedule_stream.cadence,
                        self.book
                            .precision(promise.loan.as_ref().unwrap().principal.unit),
                    )?,
                )
            }
        };
        self.state.memory.undo.push(Undo::Loan(
            promise.name,
            self.state.run.loans.get(&promise.name).copied(),
        ));
        self.state.run.loans.insert(promise.name, state);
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
    fn authored_collection_retains_the_existing_keep_and_movement_mode_filters() {
        let mut book = crate::compile(vec![Source::new(
            "book.ax",
            include_str!("../../tests/fixtures/loan-layout/same-day.ax"),
        )]);
        for event in &mut book.events {
            event.mode = Mode::Planned;
        }
        let inputs = authored(&book);
        assert_eq!(inputs.len(), 2);
        assert!(
            inputs
                .iter()
                .all(|input| matches!(input.input, LoanInput::Written(_)))
        );
    }
    #[test]
    fn csr_offsets_include_empty_nonloan_and_failed_ranges() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            include_str!("../../tests/fixtures/loan-layout/interleaved-reprice-overflow.ax"),
        )]);
        assert_eq!(book.loan_schedules.offsets, [0, 3, 3, 3, 6]);
        assert_eq!(std::mem::size_of::<LoanEntry>(), 96);
        let book = crate::compile(vec![Source::new(
            "book.ax",
            include_str!("../../tests/fixtures/loan-layout/duplicate-nonloan.ax"),
        )]);
        assert_eq!(book.loan_schedules.offsets.capacity(), 0);
        assert_eq!(book.loan_schedules.entries.capacity(), 0);
    }
    #[test]
    fn future_openings_are_absent_from_prepared_and_early_live_state() {
        let book = book();
        let (mut fold, _) = prepare_controlled(
            &book,
            Selection::all(&book),
            day("2026-02-01"),
            &[],
            None,
            false,
            axiom_syntax::Never,
        );
        assert!(fold.state.run.loans.is_empty());
        assert!(fold.state.run.positions.is_empty());
        fold.advance(
            std::iter::empty::<&Event>(),
            day("2026-01-14"),
            false,
            false,
        );
        assert!(fold.state.run.loans.is_empty());
        assert!(fold.state.run.positions.is_empty());
        fold.advance(
            std::iter::empty::<&Event>(),
            day("2026-02-01"),
            false,
            false,
        );
        assert_eq!(fold.state.run.loans.len(), 1);
        assert_eq!(fold.state.run.positions.len(), 1);
        assert_eq!(fold.state.run.positions[0].balance, Money::from(-300));
        assert!(fold.state.run.postings.is_empty());
    }
    #[test]
    fn future_loan_opening_is_rewound_with_each_speculative_branch() {
        let book = book();
        let mut continuation = Continuation::new(&book, day("2026-01-14"), day("2026-02-01"), &[]);
        assert!(continuation.fold.state.run.loans.is_empty());
        for _ in 0..3 {
            continuation.with_events(&[], |run| {
                assert_eq!(run.loans.len(), 1);
                assert_eq!(
                    run.positions.iter().map(|p| p.balance).sum::<Money>(),
                    Money::from(700)
                );
            });
            assert!(continuation.fold.state.run.loans.is_empty());
            assert!(continuation.fold.state.run.positions.is_empty());
        }
    }
    #[test]
    fn reset_state_rewinds_with_a_reused_continuation() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            include_str!("../../tests/fixtures/loan-terms/loan-reset.ax"),
        )]);
        let name = book.names.get_in(Namespace::Contract, "home-loan").unwrap();
        let mut branch = Continuation::new(&book, day("2026-07-01"), day("2026-08-01"), &[]);
        for _ in 0..3 {
            branch.with_events(&[], |run| {
                assert!(!run.has_errors(), "{:?}", run.diagnostics);
                assert_eq!(run.loans[&name].rate, crate::scalar::decimal("7%").unwrap());
                assert_eq!(run.loans[&name].payments, 7);
                assert_eq!(
                    run.balance(name, book.base, day("2026-08-01")),
                    crate::scalar::decimal("-98361.18").unwrap()
                );
            });
            assert_eq!(
                branch.fold.state.run.loans[&name].rate,
                crate::scalar::decimal("6%").unwrap()
            );
            assert_eq!(branch.fold.state.run.loans[&name].payments, 6);
        }
    }
}
