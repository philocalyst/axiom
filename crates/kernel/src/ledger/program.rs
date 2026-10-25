//! Separate an overlay's preparation dependencies from its ordered execution.
//! A generated projection retains its first date, rather than every occurrence.
use super::*;
use std::borrow::Cow;

pub(crate) trait EventProgram<'a> {
    fn control_sources(&self) -> &[Event];
    fn after(&self) -> Option<Day> {
        None
    }
    fn events(self) -> impl Iterator<Item = Cow<'a, Event>>;
}

impl<'a, T: AsRef<[Event]> + ?Sized> EventProgram<'a> for &'a T {
    fn control_sources(&self) -> &[Event] {
        self.as_ref()
    }
    fn events(self) -> impl Iterator<Item = Cow<'a, Event>> {
        self.as_ref().iter().map(Cow::Borrowed)
    }
}

pub(crate) struct Projection<I> {
    after: Day,
    first: Option<Event>,
    events: I,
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
        }
    }
}
impl<'a, I: Iterator<Item = Event>> EventProgram<'a> for Projection<I> {
    fn control_sources(&self) -> &[Event] {
        self.first.as_slice()
    }
    fn after(&self) -> Option<Day> {
        Some(self.after)
    }
    fn events(self) -> impl Iterator<Item = Cow<'a, Event>> {
        self.first.into_iter().chain(self.events).map(move |event| {
            debug_assert!(
                event.day > self.after
                    && event.mode == Mode::Planned
                    && matches!(event.action, Action::Transfer | Action::Installment(_))
                    && event.codes.is_empty()
            );
            Cow::Owned(event)
        })
    }
}
