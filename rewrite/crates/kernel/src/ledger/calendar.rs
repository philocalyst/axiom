//! Law dates are immutable input to a run. Forecast branches share the compiled
//! agenda and rewind only its cursor, just like their other mutable state.
use super::*;
use crate::governance::Binding;

#[derive(Clone, Copy)]
pub(super) struct Deadline {
    pub day: Day,
    pub window: (Day, Day),
    pub binding: Binding,
}
#[derive(Clone, Default)]
pub(super) struct Agenda {
    due: Option<Arc<[Deadline]>>,
    pub next: usize,
}
impl Agenda {
    pub fn compile(book: &Book, additional: &[Event], at: Day) -> (Self, Vec<Diagnostic>) {
        if book.governance.timed.is_empty() {
            return (Self::default(), Vec::new());
        }
        let from = book
            .events
            .iter()
            .chain(additional)
            .filter(|event| !matches!(event.action, Action::Opening | Action::Price))
            .map(|event| event.day)
            .chain(
                book.residences
                    .iter()
                    .flat_map(|residence| [Some(residence.from), residence.until.add_days(1)])
                    .flatten()
                    .filter(|&day| day != Day::MIN),
            )
            .chain(book.terms.values().flat_map(|field| {
                field
                    .segments(Day::MIN, Day::MAX)
                    .map(|(first, _, _)| first)
                    .filter(|&day| day != Day::MIN)
            }))
            .min();
        let mut due = Vec::new();
        let mut diagnostics = Vec::new();
        for &binding in &book.governance.timed {
            let rule = &book.rules[binding.rule];
            let mut emit = |day: Day, window: (Day, Day)| {
                if day <= at && binding.overlaps(window.0, window.1) {
                    due.push(Deadline {
                        day,
                        window,
                        binding,
                    });
                }
            };
            match rule.trigger {
                Trigger::Date(day) => emit(day, (day, day)),
                Trigger::By(property) => {
                    for (first, last, value) in book.property_segments(
                        binding.subject,
                        book.text(property),
                        Day::MIN,
                        Day::MAX,
                    ) {
                        let day = match value {
                            Some(PropertyRef::Value(crate::expr::Value::Date(day))) => Some(day),
                            Some(PropertyRef::Expression(text)) => text.parse::<Day>().ok(),
                            None => continue,
                            _ => None,
                        };
                        if let Some(day) = day {
                            if first <= day && day <= last {
                                emit(day, (day, day));
                            }
                        } else {
                            diagnostics.push(Diagnostic::error(
                                Code::InvalidDate,
                                rule.location,
                                "the deadline property must be a date",
                            ));
                        }
                    }
                }
                Trigger::Month => {
                    let Some(from) = from else { continue };
                    let mut first = Some(from.max(binding.from).month_start());
                    while let Some(start) =
                        first.filter(|&start| start <= at && start <= binding.until)
                    {
                        let end = start
                            .add_months(1)
                            .and_then(|day| day.add_days(-1))
                            .unwrap_or(Day::MAX);
                        emit(end, (start, end));
                        first = end.add_days(1);
                    }
                }
                Trigger::Year => {
                    let Some(from) = from else { continue };
                    for year in from.max(binding.from).year()..=at.year().min(binding.until.year())
                    {
                        let window = (
                            Day::ymd(year, 1, 1).unwrap(),
                            Day::ymd(year, 12, 31).unwrap(),
                        );
                        let day = rule
                            .closing
                            .map_or(Some(window.1), |closing| closing.after_year(year));
                        if let Some(day) = day {
                            emit(day, window);
                        }
                    }
                }
                _ => {}
            }
        }
        due.sort_unstable_by_key(|deadline| {
            (
                deadline.day,
                deadline.binding.rule,
                deadline.binding.subject,
                deadline.window,
            )
        });
        due.dedup_by_key(|deadline| {
            (
                deadline.day,
                deadline.binding.rule,
                deadline.binding.subject,
                deadline.window,
            )
        });
        let due = (!due.is_empty()).then(|| Arc::from(due));
        (Self { due, next: 0 }, diagnostics)
    }
    pub fn peek(&self) -> Option<Deadline> {
        self.due.as_deref()?.get(self.next).copied()
    }
}
impl Fold<'_> {
    pub(super) fn close_through(&mut self, day: Day, inclusive: bool) {
        while let Some(deadline) = self
            .agenda
            .peek()
            .filter(|deadline| deadline.day < day || inclusive && deadline.day == day)
        {
            self.agenda.next += 1;
            let rule = &self.book.rules[deadline.binding.rule];
            let mut hash = blake3::Hasher::new();
            hash.update(&rule.anchor.0);
            hash.update(self.book.text(deadline.binding.subject).as_bytes());
            hash.update(&deadline.window.0.epoch_days().to_le_bytes());
            hash.update(&deadline.window.1.epoch_days().to_le_bytes());
            let mut anchor = Anchor::default();
            anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
            let mut event = Event::at(
                deadline.day,
                deadline.binding.subject,
                Action::Keep,
                rule.location,
                anchor,
            );
            event.period_end = true;
            event.covers = Some(deadline.window);
            event.owner = self.book.owner(deadline.binding.subject);
            let mark = self.checkpoint();
            if let Err(fault) = self.deadline(&event, deadline.binding) {
                self.rollback(mark);
                self.run.diagnostics.push(Diagnostic::error(
                    fault.code,
                    event.location,
                    fault.message,
                ));
            }
        }
    }
}
