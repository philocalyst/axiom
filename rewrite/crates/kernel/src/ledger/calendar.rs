//! Law dates are immutable input to a run. Forecast branches share the compiled
//! agenda and rewind only its cursor, just like their other mutable state.
use super::*;
use crate::governance::Binding;

pub(super) fn occasion(book: &Book, binding: Binding, window: (Day, Day), day: Day) -> Event {
    let rule = &book.rules[binding.rule];
    let mut hash = blake3::Hasher::new();
    hash.update(&rule.anchor.0);
    hash.update(book.text(binding.subject).as_bytes());
    hash.update(&window.0.epoch_days().to_le_bytes());
    hash.update(&window.1.epoch_days().to_le_bytes());
    let mut anchor = Anchor::default();
    anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
    let mut event = Event::at(day, binding.subject, Action::Keep, rule.location, anchor);
    event.period_end = true;
    event.covers = Some(window);
    event.attribution.owner = book.owner(binding.subject);
    event
}

#[derive(Clone, Copy)]
pub(super) struct Deadline {
    pub day: Day,
    work: Work,
}
#[derive(Clone, Copy)]
enum Work {
    LoanOpening {
        promise: usize,
    },
    Law {
        window: (Day, Day),
        binding: Binding,
    },
    Missed {
        promise: usize,
        due: Day,
    },
}
impl Deadline {
    fn key(&self) -> (Day, u8, usize, u32, Day, Day) {
        match self.work {
            Work::LoanOpening { promise } => (self.day, 0, promise, 0, self.day, self.day),
            Work::Law { window, binding } => (
                self.day,
                2,
                binding.rule,
                binding.subject.0,
                window.0,
                window.1,
            ),
            Work::Missed { promise, due } => (self.day, 1, promise, 0, due, due),
        }
    }
}
#[derive(Clone, Default)]
pub(super) struct Agenda {
    due: Option<Arc<[Deadline]>>,
    pub next: usize,
    pub observation_start: Option<Day>,
}
impl Agenda {
    pub fn compile(book: &Book, additional: &[Event], at: Day) -> (Self, Vec<Diagnostic>) {
        if book.governance.timed.is_empty()
            && !book.promises.iter().any(|promise| promise.loan.is_some())
            && !book
                .promises
                .iter()
                .any(|promise| promise.incoming && promise.deadline.is_some())
        {
            return (
                Self {
                    observation_start: book.observation_start(),
                    ..Self::default()
                },
                Vec::new(),
            );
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
        let mut due: Vec<_> = loans::openings(book, additional, at)
            .map(|(promise, day)| Deadline {
                day,
                work: Work::LoanOpening { promise },
            })
            .collect();
        let observation_start = book
            .observation_start()
            .or_else(|| due.iter().map(|deadline| deadline.day).min());
        let mut diagnostics = Vec::new();
        for &binding in &book.governance.timed {
            let rule = &book.rules[binding.rule];
            let from = if book.is_asset(binding.subject) {
                book.events
                    .iter()
                    .chain(additional)
                    .filter(|event| {
                        event.action == Action::Opening && event.to == binding.subject
                            || event.attribution.object == binding.subject
                    })
                    .map(|event| event.day)
                    .chain(from)
                    .min()
            } else {
                from
            };
            let mut emit = |day: Day, window: (Day, Day)| {
                if day <= at && binding.overlaps(window.0, window.1) {
                    due.push(Deadline {
                        day,
                        work: Work::Law { window, binding },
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
                            Some(PropertyRef::Expression(id)) => {
                                book.expression_text(id).parse::<Day>().ok()
                            }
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
        let start = observation_start.unwrap_or(at);
        for (promise, terms) in book
            .promises
            .iter()
            .enumerate()
            .filter(|(_, terms)| terms.incoming)
        {
            if terms.deadline.is_none() {
                continue;
            }
            for owed in book.occurrence_days(terms, start.max(terms.start), at) {
                if let Some(day) = terms.missed_on(owed).filter(|&day| day <= at) {
                    due.push(Deadline {
                        day,
                        work: Work::Missed { promise, due: owed },
                    });
                }
            }
        }
        due.sort_unstable_by_key(Deadline::key);
        due.dedup_by_key(|deadline| deadline.key());
        let due = (!due.is_empty()).then(|| Arc::from(due));
        (
            Self {
                due,
                next: 0,
                observation_start,
            },
            diagnostics,
        )
    }
    pub fn peek(&self) -> Option<Deadline> {
        self.due.as_deref()?.get(self.next).copied()
    }
}
impl Fold<'_> {
    pub(super) fn close_through(&mut self, day: Day, inclusive: bool) {
        while let Some(deadline) = self.agenda.peek().filter(|deadline| {
            deadline.day < day
                || deadline.day == day && (inclusive || !matches!(deadline.work, Work::Law { .. }))
        }) {
            self.agenda.next += 1;
            let (binding, window) = match deadline.work {
                Work::Law { binding, window } => (binding, window),
                Work::LoanOpening { promise } => {
                    let mark = self.checkpoint();
                    if let Err(fault) =
                        self.begin_loan(promise, loans::LoanStart::Reconstructed(deadline.day))
                    {
                        self.rollback(mark);
                        self.run.diagnostics.push(Diagnostic::error(
                            fault.code,
                            self.book.promises[promise].location,
                            fault.message,
                        ));
                    }
                    continue;
                }
                Work::Missed { promise, due } => {
                    let mark = self.checkpoint();
                    if let Err(fault) = self.resolve_promise(promise, due, deadline.day, false) {
                        self.rollback(mark);
                        self.run.diagnostics.push(Diagnostic::error(
                            fault.code,
                            self.book.promises[promise].location,
                            fault.message,
                        ));
                    }
                    continue;
                }
            };
            let event = occasion(self.book, binding, window, deadline.day);
            let mark = self.checkpoint();
            if let Err(fault) = self.deadline(&event, binding) {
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
