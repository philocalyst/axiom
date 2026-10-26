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

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) struct Deadline {
    pub day: Day,
    work: Work,
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum Work {
    LoanOpening {
        promise: usize,
    },
    Law {
        window: (Day, Day),
        binding: Binding,
    },
    Budget {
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
            Work::Law { window, binding } | Work::Budget { window, binding } => (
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
    pub(super) reaching: BTreeMap<laws::ReachKey, Arc<laws::Subscription>>,
    groups: BTreeMap<laws::ReachGroup, smallvec::SmallVec<[laws::ReachKey; 1]>>,
    pub(super) reach_order: usize,
    pub next: usize,
    pub observation_start: Option<Day>,
}
impl Agenda {
    pub(super) fn equivalent_check(
        &self,
        key: laws::ReachKey,
        read: &laws::Subscription,
    ) -> Option<laws::ReachKey> {
        self.groups.get(&key.group(read)?).and_then(|keys| {
            keys.iter().copied().find(|key| {
                self.reaching
                    .get(key)
                    .is_some_and(|previous| previous.equivalent(read))
            })
        })
    }
    /// Queue and closure index are one scheduling mutation, including rewind.
    pub(super) fn replace_check(
        &mut self,
        key: laws::ReachKey,
        read: Option<Arc<laws::Subscription>>,
    ) -> Option<Arc<laws::Subscription>> {
        let previous = self.reaching.remove(&key);
        if let Some(group) = previous.as_ref().and_then(|previous| key.group(previous)) {
            let keys = self.groups.get_mut(&group).unwrap();
            keys.retain(|entry| *entry != key);
            if keys.is_empty() {
                self.groups.remove(&group);
            }
        }
        if let Some(read) = read {
            if let Some(group) = key.group(&read) {
                self.groups.entry(group).or_default().push(key);
            }
            self.reaching.insert(key, read);
        }
        previous
    }
    pub fn compile(
        book: &Book,
        selected: Selection<'_>,
        additional: &[Event],
        at: Day,
        control: impl axiom_syntax::Control + Copy,
        mut evaluate: impl FnMut(Binding, ExprId) -> Result<Day, crate::expr::Error>,
    ) -> (Self, Vec<Diagnostic>) {
        if book.governance.timed.is_empty()
            && book.budgets.is_empty()
            && !book.promises.iter().any(|promise| promise.loan.is_some())
            && !book.promises.streams.iter().any(|stream| {
                stream.header.incoming && book.stream_policy(stream).deadline.is_some()
            })
        {
            return (
                Self {
                    observation_start: selected.observation_start(),
                    ..Self::default()
                },
                Vec::new(),
            );
        }
        let from = selected
            .iter()
            .chain(additional)
            .filter(|event| {
                !matches!(event.action, Action::Opening | Action::Price)
                    && !(event.action == Action::Acquire && event.mode == Mode::Opening)
            })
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
        let mut due: Vec<_> = loans::openings(book, selected, additional, at)
            .map(|(promise, day)| Deadline {
                day,
                work: Work::LoanOpening { promise },
            })
            .collect();
        let observation_start = selected
            .observation_start()
            .or_else(|| due.iter().map(|deadline| deadline.day).min());
        let budget_observation_start = observation_start
            .into_iter()
            .chain(
                additional
                    .iter()
                    .filter(|event| event.establishes_observation())
                    .map(|event| event.day),
            )
            .min();
        for &binding in &book.governance.timed {
            let rule = &book.rules[binding.rule];
            let from = if book.is_asset(binding.subject) {
                selected
                    .iter()
                    .chain(additional)
                    .filter(|event| {
                        matches!(event.action, Action::Opening | Action::Acquire)
                            && event.to == binding.subject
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
                Trigger::By(expression) => {
                    // An unset or faulting deadline has no scheduled occasion.
                    // Written syntax and unavailable variables are diagnosed at compile time.
                    if let Ok(day) = evaluate(binding, expression) {
                        emit(day, (day, day));
                    }
                }

                Trigger::Month => {
                    let Some(from) = from else { continue };
                    let mut first = Some(from.max(binding.from).month_start());
                    while let Some(start) =
                        first.filter(|&start| start <= at && start <= binding.until)
                    {
                        if control.cancelled() {
                            return (Self::default(), Vec::new());
                        }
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
        for (rule, program) in book.rules.iter().enumerate() {
            let Some(index) = program.steps(book).iter().find_map(|step| match step.kind {
                Instruction::Budget(index) => Some(index),
                _ => None,
            }) else {
                continue;
            };
            let budget = &book.budgets[index as usize];
            let mut day = budget
                .start(budget_observation_start, at)
                .max(budget.starts);
            while day <= at {
                if control.cancelled() {
                    return (Self::default(), Vec::new());
                }
                let Some(window) = budget.segment(budget_observation_start, day) else {
                    break;
                };
                for &owner in &book.owners {
                    due.push(Deadline {
                        day,
                        work: Work::Budget {
                            window,
                            binding: Binding {
                                rule,
                                subject: owner,
                                from: budget.starts.max(budget_observation_start.unwrap_or(at)),
                                until: Day::MAX,
                            },
                        },
                    });
                }
                let Some(next) = window.1.add_days(1) else {
                    break;
                };
                day = next;
            }
        }
        let start = observation_start.unwrap_or(at);
        for (index, stream) in book.promises.streams.iter().enumerate() {
            if !stream.header.incoming || book.stream_policy(stream).deadline.is_none() {
                continue;
            }
            let contract = book.stream_contract(stream);
            for owed in book.occurrence_days(stream, start.max(contract.start), at) {
                if control.cancelled() {
                    return (Self::default(), Vec::new());
                }
                if let Some(day) = book.missed_on(stream, owed).filter(|&day| day <= at) {
                    due.push(Deadline {
                        day,
                        work: Work::Missed {
                            promise: index,
                            due: owed,
                        },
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
                ..Self::default()
            },
            Vec::new(),
        )
    }
    pub(super) fn budget_start(&self, rule: usize) -> Option<Day> {
        self.due
            .as_deref()?
            .iter()
            .find_map(|deadline| match deadline.work {
                Work::Budget { binding, .. } if binding.rule == rule => Some(binding.from),
                _ => None,
            })
    }
    pub fn peek(&self) -> Option<Deadline> {
        self.due.as_deref()?.get(self.next).copied()
    }
}
impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn close_through(&mut self, day: Day, inclusive: bool) {
        loop {
            if self.control.cancelled() {
                return;
            }
            let reached = self
                .state
                .memory
                .agenda
                .reaching
                .first_key_value()
                .filter(|(key, _)| key.day <= day)
                .map(|(key, read)| (*key, read.clone()));
            if let Some((key, read)) = reached.filter(|(key, read)| {
                self.state.memory.agenda.peek().is_none_or(|deadline| {
                    let (day, phase, rule, subject, _, _) = deadline.key();
                    key.calendar_order(read) <= (day, phase, rule, subject)
                })
            }) {
                self.sample_watches_through(key.day);
                self.state.memory.agenda.replace_check(key, None);
                self.state
                    .memory
                    .undo
                    .push(Undo::Reach(key, Some(read.clone())));
                let mark = self.checkpoint();
                let location = read.location();
                if let Err(fault) = self.reach_check(read, key.day) {
                    self.rollback(mark);
                    self.state.run.diagnostics.push(Diagnostic::error(
                        fault.code,
                        location,
                        fault.message,
                    ));
                    break;
                }
                continue;
            }
            let Some(deadline) = self.state.memory.agenda.peek().filter(|deadline| {
                deadline.day < day
                    || deadline.day == day
                        && (inclusive || !matches!(deadline.work, Work::Law { .. }))
            }) else {
                break;
            };
            self.sample_watches_through(deadline.day);
            self.state.memory.agenda.next += 1;
            let (binding, window) = match deadline.work {
                Work::Law { binding, window } | Work::Budget { binding, window } => {
                    (binding, window)
                }
                Work::LoanOpening { promise } => {
                    let mark = self.checkpoint();
                    if let Err(fault) =
                        self.begin_loan(promise, loans::LoanStart::Reconstructed(deadline.day))
                    {
                        self.rollback(mark);
                        self.state.run.diagnostics.push(Diagnostic::error(
                            fault.code,
                            self.book.promises[promise].location,
                            fault.message,
                        ));
                    }
                    continue;
                }
                Work::Missed { promise, due } => {
                    let mark = self.checkpoint();
                    if let Err(fault) = self.resolve_stream(promise, due, deadline.day, false) {
                        self.rollback(mark);
                        self.state.run.diagnostics.push(Diagnostic::error(
                            fault.code,
                            self.book
                                .stream_contract(&self.book.promises.streams[promise])
                                .location,
                            fault.message,
                        ));
                    }
                    continue;
                }
            };
            self.sample_watches(deadline.day);
            let event = occasion(self.book, binding, window, deadline.day);
            let mark = self.checkpoint();
            if let Err(fault) = self.deadline(&event, binding) {
                self.rollback(mark);
                self.state.run.diagnostics.push(Diagnostic::error(
                    fault.code,
                    event.location,
                    fault.message,
                ));
            }
        }
    }
}

impl Agenda {
    pub(super) fn same_prefix(&self, other: &Self, at: Day) -> bool {
        self.observation_start == other.observation_start
            && self
                .due
                .as_deref()
                .unwrap_or(&[])
                .iter()
                .take_while(|due| due.day <= at)
                .eq(other
                    .due
                    .as_deref()
                    .unwrap_or(&[])
                    .iter()
                    .take_while(|due| due.day <= at))
    }
}

impl Agenda {
    /// Preparation can replace immutable calendar work while actual captured
    /// subscriptions, their ordering and the proved frontier remain owned here.
    pub(super) fn replace_plan(&mut self, prepared: Self) {
        self.due = prepared.due;
        self.observation_start = prepared.observation_start;
    }
}
