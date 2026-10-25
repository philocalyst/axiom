//! Separate an overlay's preparation dependencies from its ordered execution.
//! A generated projection retains its first date, rather than every occurrence.
use super::*;
use std::borrow::Cow;

pub(crate) trait EventProgram<'a> {
    fn control_sources(&self) -> &[Event];
    fn after(&self) -> Option<Day> {
        None
    }
    fn parts(self) -> (impl Iterator<Item = Cow<'a, Event>>, impl Observations);
}

/// Dated financial producers read the live fold after authored facts and
/// promised occurrences, before that day's closing laws. Observers run after.
pub(crate) trait ScheduledEvents {
    fn next_day(&self) -> Option<Day>;
    fn materialize(&mut self, run: &Run) -> Result<Option<Event>, Code>;
}
pub(crate) trait Observations {
    fn checkpoints(&self) -> &[Day];
    fn next_day(&self) -> Option<Day>;
    fn materialize(&mut self, run: &Run) -> Result<Option<Event>, Code>;
    fn observe(&mut self, run: &Run, day: Day);
}
impl Observations for () {
    fn checkpoints(&self) -> &[Day] {
        &[]
    }
    fn next_day(&self) -> Option<Day> {
        None
    }
    fn materialize(&mut self, _: &Run) -> Result<Option<Event>, Code> {
        Ok(None)
    }
    fn observe(&mut self, _: &Run, _: Day) {}
}

impl<'a, T: AsRef<[Event]> + ?Sized> EventProgram<'a> for &'a T {
    fn control_sources(&self) -> &[Event] {
        self.as_ref()
    }
    fn parts(self) -> (impl Iterator<Item = Cow<'a, Event>>, impl Observations) {
        (self.as_ref().iter().map(Cow::Borrowed), ())
    }
}

pub(crate) struct Projection<I, O = ()> {
    after: Day,
    first: Option<Event>,
    events: I,
    observations: O,
}
impl<I: Iterator<Item = Event>> Projection<I> {
    /// Installments may establish the closing calendar. Learned motions follow
    /// an existing observation window and cannot introduce declarations, prices
    /// or payment controls. Their first event is sufficient preparation input.
    pub fn new(after: Day, mut events: I) -> Self {
        Self {
            after,
            first: events.next(),
            events,
            observations: (),
        }
    }
    pub fn observe<'a, S: ScheduledEvents, F: FnMut(&Run, Day)>(
        self,
        checkpoints: &'a [Day],
        scheduled: &'a mut S,
        observe: F,
    ) -> Projection<I, Observer<'a, S, F>> {
        Projection {
            after: self.after,
            first: self.first,
            events: self.events,
            observations: Observer {
                checkpoints,
                scheduled,
                observe,
            },
        }
    }
}
impl<'a, I: Iterator<Item = Event>, O: Observations> EventProgram<'a> for Projection<I, O> {
    fn control_sources(&self) -> &[Event] {
        self.first.as_slice()
    }
    fn after(&self) -> Option<Day> {
        Some(self.after)
    }
    fn parts(self) -> (impl Iterator<Item = Cow<'a, Event>>, impl Observations) {
        (
            self.first.into_iter().chain(self.events).map(move |event| {
                debug_assert!(
                    event.day > self.after
                        && event.mode == Mode::Planned
                        && matches!(event.action, Action::Transfer | Action::Installment(_))
                        && event.codes.is_empty()
                );
                Cow::Owned(event)
            }),
            self.observations,
        )
    }
}

pub(crate) struct Observer<'a, S, F> {
    checkpoints: &'a [Day],
    scheduled: &'a mut S,
    observe: F,
}
impl<S: ScheduledEvents, F: FnMut(&Run, Day)> Observations for Observer<'_, S, F> {
    fn checkpoints(&self) -> &[Day] {
        self.checkpoints
    }
    fn next_day(&self) -> Option<Day> {
        self.scheduled.next_day()
    }
    fn materialize(&mut self, run: &Run) -> Result<Option<Event>, Code> {
        self.scheduled.materialize(run)
    }
    fn observe(&mut self, run: &Run, day: Day) {
        (self.observe)(run, day);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Sweep {
        day: Option<Day>,
        from: Sym,
        to: Sym,
        unit: Sym,
    }
    impl ScheduledEvents for Sweep {
        fn next_day(&self) -> Option<Day> {
            self.day
        }
        fn materialize(&mut self, run: &Run) -> Result<Option<Event>, Code> {
            let day = self.day.take().unwrap();
            let quantity = run.positions[run.index[&PositionKey {
                place: Place::Account(self.from),
                unit: self.unit,
            }]]
                .balance;
            assert_eq!(quantity, Money::from(20));
            let mut event = Event::at(
                day,
                self.from,
                Action::Transfer,
                Location::default(),
                Anchor([7; 16]),
            );
            event.to = self.to;
            event.quantity = Some(Quantity::new(quantity, self.unit));
            event.mode = Mode::Planned;
            Ok(Some(event))
        }
    }
    #[test]
    fn live_materialization_sees_promises_and_authored_facts_then_closing_laws_see_it() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            "base USD\nentity employer\naccount checking\naccount slow\nopening 2026-01-01\n  slow 3 USD\nlaw observe\n  each month\n  count slow.balance + 1 USD as remaining\ncontract refill with employer\n  10 USD monthly on 15 into slow\n  from 2026-01-01\n2026-01-15 checking -> slow 7 USD\n",
        )]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let dates = ["2026-01-01", "2026-01-31"].map(|d| d.parse().unwrap());
        let due = "2026-01-15".parse().unwrap();
        let from = book.names.get("slow").unwrap();
        let to = book.names.get("checking").unwrap();
        let contract = &book.promises[0];
        let (stream, _) = book.promises.streams(contract).next().unwrap();
        let mut installment = Event::at(
            due,
            contract.name,
            Action::Installment(stream),
            contract.location,
            Anchor([8; 16]),
        );
        installment.mode = Mode::Planned;
        installment.cause = Some(contract.anchor);
        let projection = || Projection::new(dates[0], std::iter::once(installment.clone()));
        let mut branch = Continuation::new(&book, dates[0], dates[1], projection());
        for _ in 0..2 {
            let mut scheduled = Sweep {
                day: Some(due),
                from,
                to,
                unit: book.base,
            };
            let mut seen = Vec::new();
            branch.with_events(
                projection().observe(&dates, &mut scheduled, |run, day| {
                    seen.push((
                        day,
                        run.positions[run.index[&PositionKey {
                            place: Place::Account(from),
                            unit: book.base,
                        }]]
                            .balance,
                    ));
                }),
                |run| {
                    assert!(!run.has_errors(), "{:?}", run.diagnostics);
                    assert_eq!(run.balance(to, book.base, dates[1]), Money::from(13));
                    assert_eq!(
                        run.counted(book.names.get("remaining").unwrap(), 2026),
                        Some(Money::ONE)
                    );
                },
            );
            assert_eq!(seen, [(dates[0], Money::from(3)), (dates[1], Money::ZERO)]);
        }
    }
}
