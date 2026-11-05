//! Law occasions, compiled expression bindings and stack-safe derived effects.
//! The parent fold alone owns parcel and balance mutations.
use super::*;
mod dependencies;
#[cfg(test)]
mod invocation_tests;
#[cfg(test)]
mod queue_tests;
use crate::{
    expr::{self, Environment, Value},
    governance::Binding,
};

#[derive(Clone)]
struct Occurrence {
    holding: Sym,
    supplied: std::ops::Range<usize>,
}
#[derive(Clone, Copy)]
struct Focus {
    purpose: Sym,
    object: Sym,
    owner: Sym,
    covers: Option<(Day, Day)>,
}
#[derive(Clone, Copy)]
enum OccasionAt {
    Other,
    Motion(Place),
    Purpose(Focus),
}
#[derive(Clone, Copy)]
struct Occasion {
    at: OccasionAt,
    event: usize,
    // Components share a calendar event while retaining distinct audit causes.
    anchor: Anchor,
    gain: Option<Money>,
    realized: Option<usize>,
    amount: Amount,
    depth: u16,
}
impl Occasion {
    fn focus(self) -> Option<Focus> {
        match self.at {
            OccasionAt::Purpose(focus) => Some(focus),
            _ => None,
        }
    }
    fn watched(self) -> Option<Place> {
        match self.at {
            OccasionAt::Motion(place) => Some(place),
            _ => None,
        }
    }
    fn owner(self, book: &Book, event: &Event, subject: Sym) -> Sym {
        match self.at {
            OccasionAt::Other => binding_owner(book, event, subject),
            OccasionAt::Motion(place) => {
                if book
                    .definitions
                    .get(&subject)
                    .is_some_and(|d| d.sort == Sort::Entity)
                {
                    subject
                } else if book.owned(subject) {
                    book.owner(subject)
                } else {
                    place.owner(book)
                }
            }
            OccasionAt::Purpose(focus) => focus.owner,
        }
    }
    fn identify(self, book: &Book, hash: &mut blake3::Hasher) {
        if let Some(place) = self.watched() {
            match place {
                Place::Account(account) => {
                    hash.update(&[0]);
                    hash.update(book.text(account).as_bytes());
                }
                Place::Claim {
                    owner,
                    party,
                    incoming,
                } => {
                    hash.update(&[1, u8::from(incoming)]);
                    hash.update(book.text(owner).as_bytes());
                    hash.update(&[0]);
                    hash.update(book.text(party).as_bytes());
                }
            }
        }
    }
    fn covers(self, event: &Event) -> Option<(Day, Day)> {
        self.focus().map_or(event.covers, |focus| focus.covers)
    }
    fn gain_purpose(self, book: &Book, run: &Run, event: &Event) -> Option<crate::Purposed> {
        self.realized
            .and_then(|_| run.reimbursed_purpose(book, event.source.reference()))
    }
    fn purpose(self, book: &Book, run: &Run, event: &Event) -> Sym {
        self.gain_purpose(book, run, event).map_or_else(
            || {
                self.focus()
                    .map_or(event.attribution.purpose, |focus| focus.purpose)
            },
            |purpose| purpose.purpose,
        )
    }
    fn object(self, book: &Book, run: &Run, event: &Event) -> Sym {
        self.gain_purpose(book, run, event).map_or_else(
            || {
                self.focus()
                    .map_or(event.attribution.object, |focus| focus.object)
            },
            |purpose| purpose.object,
        )
    }
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum ReadPhase {
    Current,
    Deadline,
    InventoryBefore,
}
#[derive(Clone)]
struct RuleFrame {
    binding: Binding,
    input: Occasion,
    occurrence: Option<Occurrence>,
    asset_part: Option<usize>,
    terminal: bool,
    phase: ReadPhase,
    resume: Option<Arc<Subscription>>,
}
impl RuleFrame {
    fn new(binding: Binding, input: Occasion, occurrence: Option<Occurrence>) -> Self {
        Self {
            binding,
            input,
            occurrence,
            asset_part: None,
            terminal: false,
            phase: ReadPhase::Current,
            resume: None,
        }
    }
}
#[derive(Clone, Copy)]
struct WindowRead {
    window: purpose::Window,
    period: expr::ReadPeriod,
}
#[derive(Default)]
struct Reads {
    windows: smallvec::SmallVec<[WindowRead; 2]>,
    next: Option<Day>,
    discovering: bool,
}
type WindowReads = std::cell::RefCell<Reads>;
struct EnteredCheck<'a> {
    step: RuleStepId,
    locals: &'a [(Sym, Value)],
    guards: &'a [(RuleStepId, usize)],
    reads: &'a Reads,
    period: expr::ReadPeriod,
    passes: bool,
    reporting: Reporting,
}
#[derive(Clone, Copy)]
struct CheckRead<'a> {
    state: &'a WindowReads,
    full_window: bool,
}

#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct ReachKey {
    pub day: Day,
    step: RuleStepId,
    subject: Sym,
    owner: Sym,
    order: usize,
}
#[derive(Clone, Copy, Eq, PartialEq, Ord, PartialOrd)]
pub(super) struct ReachGroup {
    day: Day,
    step: RuleStepId,
    subject: Sym,
    owner: Sym,
    signature: u64,
}
impl ReachKey {
    pub(super) fn calendar_order(self, read: &Subscription) -> (Day, u8, usize, u32) {
        (self.day, 2, read.frame.binding.rule, self.subject.0)
    }
    pub(super) fn group(self, read: &Subscription) -> Option<ReachGroup> {
        Some(ReachGroup {
            day: self.day,
            step: self.step,
            subject: self.subject,
            owner: self.owner,
            signature: read.signature?,
        })
    }
}
/// A resumed constraint reports once in its finest proved read window. A
/// windowless predicate reports the beginning of each failing episode.
#[derive(Clone, Copy, Default, Eq, PartialEq)]
enum Reporting {
    #[default]
    Ready,
    Window(Day, Day),
    Active,
}
impl Reporting {
    fn update(self, period: Option<expr::ReadPeriod>, day: Day, passes: bool) -> (Self, bool) {
        if let Some(period) = period {
            let (from, until) = period.window(day);
            if passes {
                (self, false)
            } else {
                (Self::Window(from, until), self == Self::Window(from, until))
            }
        } else if passes {
            (Self::Ready, false)
        } else {
            (Self::Active, self == Self::Active)
        }
    }
    fn merge(self, other: Self) -> Self {
        match (self, other) {
            (Self::Active, _) | (_, Self::Active) => Self::Active,
            (Self::Window(a, b), Self::Window(c, d)) => {
                if a >= c {
                    Self::Window(a, b)
                } else {
                    Self::Window(c, d)
                }
            }
            (Self::Ready, value) | (value, Self::Ready) => value,
        }
    }
}
#[derive(Clone)]
pub(super) struct Subscription {
    frame: RuleFrame,
    event: Event,
    motion: Option<crate::recognition::Fact>,
    step: RuleStepId,
    locals: Option<Arc<[(Sym, Value)]>>,
    owner: Sym,
    order: usize,
    signature: Option<u64>,
    inputs: Option<dependencies::Inputs>,
    period: Option<expr::ReadPeriod>,
    reporting: Reporting,
    guards: smallvec::SmallVec<[(RuleStepId, usize); 4]>,
    reads: smallvec::SmallVec<[WindowRead; 2]>,
}
impl Subscription {
    fn locals(&self) -> &[(Sym, Value)] {
        self.locals.as_deref().unwrap_or_default()
    }
    fn fingerprint(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        self.inputs.hash(&mut hash);
        self.period.hash(&mut hash);
        if let Some(inputs) = &self.inputs {
            for &row in &inputs.rows {
                self.locals()[row].hash(&mut hash);
            }
        }
        self.guards.hash(&mut hash);
        self.event.waived.hash(&mut hash);
        self.frame.terminal.hash(&mut hash);
        (self.frame.binding.from, self.frame.binding.until).hash(&mut hash);
        for read in &self.reads {
            (read.window.target, read.window.policy, read.period).hash(&mut hash);
        }
        hash.finish()
    }
    pub(super) fn equivalent(&self, other: &Self) -> bool {
        self.signature.is_some()
            && self.signature == other.signature
            && self.inputs == other.inputs
            && self.period == other.period
            && self.inputs.as_ref().is_some_and(|inputs| {
                inputs
                    .rows
                    .iter()
                    .all(|&row| self.locals()[row] == other.locals()[row])
            })
            && self.guards == other.guards
            && self.event.waived == other.event.waived
            && self.frame.terminal == other.frame.terminal
            && self.frame.binding.from == other.frame.binding.from
            && self.frame.binding.until == other.frame.binding.until
            && self.reads.len() == other.reads.len()
            && self.reads.iter().zip(&other.reads).all(|(a, b)| {
                a.window.target == b.window.target
                    && a.window.policy == b.window.policy
                    && a.period == b.period
            })
    }
    fn window(&self, day: Day) -> (Day, Day) {
        self.reads
            .iter()
            .map(|read| read.period.window(day))
            .min_by_key(|(from, until)| until.days_since(*from))
            .unwrap_or((day, day))
    }
    pub(super) fn location(&self) -> Location {
        self.event.location
    }
}
#[derive(Clone, Copy)]
enum Predicate {
    Expression(ExprId),
    Budget(u32),
}
impl Predicate {
    fn expression(self) -> Option<ExprId> {
        match self {
            Self::Expression(id) => Some(id),
            Self::Budget(_) => None,
        }
    }
}
struct Check {
    test: Predicate,
    read_period: expr::ReadPeriod,
    otherwise: std::ops::Range<usize>,
    warning: bool,
    message: Option<Sym>,
}
impl Check {
    fn of(instruction: &Instruction, next: usize) -> Option<Self> {
        Some(match instruction {
            Instruction::Check {
                test,
                read_period,
                otherwise,
                warning,
                message,
            } => Self {
                test: Predicate::Expression(*test),
                read_period: *read_period,
                otherwise: otherwise.clone(),
                warning: *warning,
                message: *message,
            },
            Instruction::Budget(index) => Self {
                test: Predicate::Budget(*index),
                read_period: expr::ReadPeriod::Day,
                otherwise: next..next,
                warning: true,
                message: None,
            },
            _ => return None,
        })
    }
}
#[derive(Clone)]
enum RuleTask {
    Flush,
    Law(RuleFrame),
    Post { event: usize, depth: u16 },
}
#[derive(Clone, Copy)]
struct Lineage {
    parent: std::num::NonZeroUsize,
    law: usize,
}
impl Lineage {
    fn new(parent: usize, law: usize) -> Self {
        Self {
            parent: std::num::NonZeroUsize::new(parent.checked_add(1).expect("event arena index"))
                .unwrap(),
            law,
        }
    }
    fn parent(self) -> usize {
        self.parent.get() - 1
    }
}
#[derive(Clone)]
struct MachineEvent {
    event: Event,
    parent: Option<Lineage>,
    before: Option<std::num::NonZeroUsize>,
    motion: Option<crate::recognition::Fact>,
}
struct RuleRead<'a> {
    event: &'a Event,
    motion: Option<crate::recognition::Fact>,
    before: Option<inventory::Mark>,
}
/// One law invocation owns its input snapshots; each read borrows today's
/// execution state afresh so earlier instructions remain visible.
struct Invocation<'a, C: axiom_syntax::Control + Copy> {
    book: &'a Book,
    control: C,
    event: &'a Event,
    frame: &'a RuleFrame,
    motion: Option<crate::recognition::Fact>,
    asset_part: Option<AssetPart>,
    before: Option<inventory::Before>,
    origin: Option<Day>,
}
impl<C: axiom_syntax::Control + Copy> Invocation<'_, C> {
    fn context<'a>(
        &'a self,
        state: &'a ExecutionState,
        locals: &'a [(Sym, Value)],
    ) -> Context<'a, C> {
        Context::new(
            self.book,
            &state.run,
            state.memory.purpose.as_ref(),
            self.event,
            self.frame,
            locals,
            self.asset_part.as_ref(),
        )
        .controlled(self.control)
        .inventory(inventory::Read {
            run: &state.run,
            undo: &state.memory.undo,
            before: self.before.as_ref(),
        })
        .motion(self.motion)
        .origin(self.origin)
    }
    fn expression<'a>(
        &'a self,
        state: &'a ExecutionState,
        locals: &'a [(Sym, Value)],
        expression: Option<ExprId>,
        step: RuleStepId,
    ) -> Context<'a, C> {
        self.context(state, locals)
            .history(state.memory.watches.as_ref(), expression, step)
    }
    fn evaluate(
        &self,
        state: &ExecutionState,
        locals: &[(Sym, Value)],
        expression: ExprId,
        step: RuleStepId,
    ) -> Result<Value, expr::Error> {
        self.book.expression(expression).evaluate(&self.expression(
            state,
            locals,
            Some(expression),
            step,
        ))
    }
}
impl MachineEvent {
    fn read<'a>(&'a self, before: &[inventory::Mark]) -> RuleRead<'a> {
        RuleRead {
            event: &self.event,
            motion: self.motion,
            before: self.before.map(|index| before[index.get() - 1]),
        }
    }
}
#[derive(Clone, Default)]
pub(super) struct RuleMachine {
    tasks: Vec<RuleTask>,
    events: Vec<MachineEvent>,
    locals: Vec<(Sym, Value)>,
    made: Vec<Event>,
    fresh: Vec<(usize, u16)>,
    before: Vec<inventory::Mark>,
}
enum Selection {
    Flow(Movement),
    Reached(Arc<Subscription>),
    Contract(Sym, Occurrence),
    Timed { binding: Binding, terminal: bool },
}
#[derive(Clone, Copy, PartialEq)]
enum Evaluation {
    Commit,
    Probe,
}
impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn deadline_day(
        &self,
        binding: Binding,
        expression: ExprId,
    ) -> Result<Day, expr::Error> {
        let event = calendar::occasion(
            self.book,
            binding,
            (binding.from, binding.from),
            binding.from,
        );
        let input = Occasion {
            at: OccasionAt::Other,
            event: 0,
            anchor: event.anchor,
            gain: Some(Money::ZERO),
            realized: None,
            amount: Amount::Known(Quantity::new(Money::ZERO, self.book.base)),
            depth: 0,
        };
        let mut frame = RuleFrame::new(binding, input, None);
        frame.phase = ReadPhase::Deadline;
        match self.book.expression(expression).evaluate(
            &Context::new(self.book, &self.state.run, None, &event, &frame, &[], None)
                .controlled(self.control),
        )? {
            Value::Date(day) => Ok(day),
            _ => Err(expr::Error::Type(
                "a deadline expression must produce a date",
            )),
        }
    }
    pub(super) fn expression_quantity(
        &self,
        expression: ExprId,
        event: &Event,
    ) -> Result<Quantity, Fault> {
        let context = Context::at(
            self.book,
            &self.state.run,
            self.state.memory.purpose.as_ref(),
            event,
        )
        .controlled(self.control)
        .origin(self.temporal_origin());

        self.book
            .expression(expression)
            .evaluate(&context)
            .and_then(|value| {
                value.quantity(self.book.base, self.book.precision(self.book.base) as u8)
            })
            .map_err(|error| {
                let code = match error {
                    expr::Error::Arithmetic | expr::Error::ScalarCapacity => Code::Overflow,
                    expr::Error::Unknown(_) => Code::UnknownName,
                    _ => Code::InvalidAmount,
                };
                Fault::new(code, error.to_string())
            })
    }
    pub(super) fn occurrence_quantity(
        &self,
        expression: ExprId,
        event: &Event,
        reading: OccurrenceReading<'_>,
    ) -> Result<Quantity, crate::flow::Error> {
        let mut due = event.clone();
        due.day = reading.due;
        let context = Context::at(
            self.book,
            &self.state.run,
            self.state.memory.purpose.as_ref(),
            &due,
        )
        .controlled(self.control)
        .origin(self.temporal_origin());

        let contract = self.book.stream_contract(reading.stream);
        let input = InputContext {
            inner: context,
            bindings: self.book.promises.bindings(contract, expression),
            reading,
        };
        self.book
            .expression(expression)
            .evaluate(&input)
            .and_then(|v| v.quantity(self.book.base, self.book.precision(self.book.base) as u8))
            .map_err(|e| match e {
                expr::Error::MissingInput(id) => crate::flow::Error::Omitted(id),
                e => crate::flow::Error::Expression {
                    code: Code::InvalidAmount,
                    message: e.to_string(),
                },
            })
            .and_then(|q| reading.scale(q, self.book))
    }
    pub(super) fn contract_rules(
        &mut self,
        promise: &Contract,
        stream: &crate::model::Stream,
        event: &Event,
        supplied_from: usize,
    ) -> Result<(), Fault> {
        let occurrence = Occurrence {
            holding: stream.header.holding,
            supplied: supplied_from..self.state.run.postings.len(),
        };
        self.fire(
            event,
            Some(Money::ZERO),
            Selection::Contract(promise.name, occurrence),
        )
    }
    pub(super) fn deadline(&mut self, event: &Event, binding: Binding) -> Result<(), Fault> {
        self.timed_rule(event, binding, false)
    }
    pub(super) fn timed_rule(
        &mut self,
        event: &Event,
        binding: Binding,
        terminal: bool,
    ) -> Result<(), Fault> {
        self.fire(
            event,
            Some(Money::ZERO),
            Selection::Timed { binding, terminal },
        )
    }
    pub(super) fn rules(&mut self, event: &Event, movement: Movement) -> Result<(), Fault> {
        if self.book.governance.places.is_empty() && self.book.governance.owners.is_empty() {
            return Ok(());
        }
        self.fire(event, movement.gain, Selection::Flow(movement))
    }
    /// A permission is the same program, run in a nested transaction and
    /// rewound. No second expression evaluator or grant-specific policy exists.
    pub(super) fn permits_spend(&mut self, subject: Sym, event: &Event) -> Result<bool, Fault> {
        let book = self.book;
        let bindings = book.governance.places.get(&(Trigger::Spend, subject));
        let mut locals = std::mem::take(&mut self.state.memory.machine.locals);
        let mut made = std::mem::take(&mut self.state.memory.machine.made);
        let mark = self.checkpoint();
        let result = (|| {
            for &binding in bindings
                .into_iter()
                .flatten()
                .filter(|binding| binding.active(event.day))
            {
                let input = Occasion {
                    at: OccasionAt::Other,
                    event: 0,
                    anchor: event.anchor,
                    gain: Some(Money::ZERO),
                    realized: None,
                    amount: event
                        .quantity
                        .map_or(Amount::Unknown(book.base), Amount::Known),
                    depth: 0,
                };
                self.apply_rule(
                    &RuleFrame::new(binding, input, None),
                    RuleRead {
                        event,
                        motion: None,
                        before: None,
                    },
                    &mut locals,
                    &mut made,
                    Evaluation::Probe,
                )?;
            }
            Ok(!self.state.run.diagnostics[mark.diagnostics..]
                .iter()
                .any(|diagnostic| diagnostic.severity == Severity::Error)
                && !self
                    .state
                    .run
                    .effects
                    .since(mark.effects)
                    .any(|effect| effect.kind == EffectKind::Penalty))
        })();
        self.rollback(mark);
        locals.clear();
        made.clear();
        self.state.memory.machine.locals = locals;
        self.state.memory.machine.made = made;
        result
    }
    /// A law finishes before its cause's derived flows post. A flush barrier
    /// collects offspring in source order, then visits descendants before
    /// siblings. Reused arenas keep both ordering and lineage off the call stack.
    fn fire(
        &mut self,
        event: &Event,
        gain: Option<Money>,
        selection: Selection,
    ) -> Result<(), Fault> {
        if self.book.rules.is_empty() {
            return Ok(());
        }
        let mut machine = std::mem::take(&mut self.state.memory.machine);
        machine.events.push(MachineEvent {
            event: event.clone(),
            parent: None,
            motion: match &selection {
                Selection::Flow(movement) => Some(movement.fact),
                Selection::Reached(read) => read.motion,
                _ => None,
            },
            before: match &selection {
                Selection::Flow(movement) if self.book.governance.watches(Trigger::Out) => {
                    movement.before.map(|mark| {
                        machine.before.push(mark);
                        std::num::NonZeroUsize::new(machine.before.len()).unwrap()
                    })
                }
                _ => None,
            },
        });
        machine.tasks.push(RuleTask::Flush);
        match selection {
            Selection::Reached(read) => {
                let mut frame = read.frame.clone();
                frame.input.event = 0;
                frame.phase = ReadPhase::Current;
                if let OccasionAt::Purpose(mut focus) = frame.input.at {
                    focus.covers = Some(read.window(event.day));
                    frame.input.at = OccasionAt::Purpose(focus);
                }
                frame.resume = Some(read);
                machine.tasks.push(RuleTask::Law(frame));
            }
            Selection::Contract(subject, occurrence) => {
                for &binding in self
                    .book
                    .governance
                    .contracts
                    .get(&subject)
                    .into_iter()
                    .flatten()
                    .rev()
                {
                    if self.book.rules[binding.rule].trigger == Trigger::Post
                        && binding.active(event.day)
                    {
                        let input = Occasion {
                            at: OccasionAt::Other,
                            event: 0,
                            anchor: event.anchor,
                            gain,
                            realized: None,
                            amount: event
                                .quantity
                                .map_or(Amount::Unknown(self.book.base), Amount::Known),
                            depth: 0,
                        };
                        machine.tasks.push(RuleTask::Law(RuleFrame::new(
                            binding,
                            input,
                            Some(occurrence.clone()),
                        )));
                    }
                }
            }
            Selection::Flow(movement) => {
                self.queue_rules(&mut machine.tasks, 0, event, &movement, 0)?
            }
            Selection::Timed { binding, terminal } => {
                let input = Occasion {
                    at: OccasionAt::Other,
                    event: 0,
                    anchor: event.anchor,
                    gain,
                    realized: None,
                    amount: Amount::Known(Quantity::new(Money::ZERO, self.book.base)),
                    depth: 0,
                };
                if self.book.is_asset(binding.subject) {
                    if self.asset_parcel(binding.subject).is_ok() {
                        for (index, part) in
                            self.state.run.asset_parts.iter().enumerate().rev().filter(
                                |(_, part)| {
                                    part.asset == binding.subject && part.recorded <= event.day
                                },
                            )
                        {
                            let mut hash = blake3::Hasher::new();
                            hash.update(&event.anchor.0);
                            hash.update(&part.source.0);
                            let mut anchor = Anchor::default();
                            anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
                            let mut frame =
                                RuleFrame::new(binding, Occasion { anchor, ..input }, None);
                            frame.asset_part = Some(index);
                            frame.terminal = terminal;
                            machine.tasks.push(RuleTask::Law(frame));
                        }
                    }
                } else {
                    machine
                        .tasks
                        .push(RuleTask::Law(RuleFrame::new(binding, input, None)));
                }
            }
        }
        let result = (|| {
            while let Some(task) = machine.tasks.pop() {
                if self.control.cancelled() {
                    break;
                }
                match task {
                    RuleTask::Law(frame) => {
                        let parent = frame.input.event;
                        self.apply_rule(
                            &frame,
                            machine.events[parent].read(&machine.before),
                            &mut machine.locals,
                            &mut machine.made,
                            Evaluation::Commit,
                        )?;
                        for derived in machine.made.drain(..) {
                            let law = frame.binding.rule;
                            if machine.events[parent]
                                .parent
                                .is_some_and(|lineage| lineage.law == law)
                            {
                                continue; // A law does not derive from its own offspring.
                            }
                            let mut ancestor = machine.events[parent].parent;
                            let mut cycle = false;
                            while let Some(lineage) = ancestor {
                                if lineage.law == law {
                                    cycle = true;
                                    break;
                                }
                                ancestor = machine.events[lineage.parent()].parent;
                            }
                            if cycle || frame.input.depth >= 8 {
                                self.state.run.diagnostics.push(Diagnostic::error(Code::Cycle, derived.location,
                                    "derived flow lineage repeats a law or exceeds eight generations"));
                                continue;
                            }
                            let event = machine.events.len();
                            machine.events.push(MachineEvent {
                                event: derived,
                                parent: Some(Lineage::new(parent, law)),
                                before: None,
                                motion: None,
                            });
                            machine.fresh.push((event, frame.input.depth + 1));
                        }
                    }
                    RuleTask::Flush => {
                        machine.tasks.extend(
                            machine
                                .fresh
                                .drain(..)
                                .rev()
                                .map(|(event, depth)| RuleTask::Post { event, depth }),
                        );
                    }
                    RuleTask::Post { event, depth } => {
                        if let std::borrow::Cow::Owned(bound) =
                            self.source_event(&machine.events[event].event)?
                        {
                            machine.events[event].event = bound;
                        }
                        if let std::borrow::Cow::Owned(oriented) =
                            oriented(&machine.events[event].event)?
                        {
                            machine.events[event].event = oriented;
                        }
                        let (resolved, spender) = self.motion(&machine.events[event].event)?;
                        if let std::borrow::Cow::Owned(resolved) = resolved {
                            machine.events[event].event = resolved;
                        }
                        // A law's movement is not another leg of its cause's payment.
                        let previous = self.state.memory.payment_match.take();
                        let movement =
                            self.post_movement(&machine.events[event].event, Money::ZERO, spender);
                        self.state.memory.payment_match = previous;
                        if let Some(movement) = movement? {
                            machine.events[event].motion = Some(movement.fact);
                            if self.book.governance.watches(Trigger::Out)
                                && let Some(mark) = movement.before
                            {
                                machine.before.push(mark);
                                machine.events[event].before =
                                    std::num::NonZeroUsize::new(machine.before.len());
                            }
                            machine.tasks.push(RuleTask::Flush);
                            self.queue_rules(
                                &mut machine.tasks,
                                event,
                                &machine.events[event].event,
                                &movement,
                                depth,
                            )?;
                        }
                    }
                }
            }
            Ok(())
        })();
        machine.tasks.clear();
        machine.events.clear();
        machine.locals.clear();
        machine.made.clear();
        machine.fresh.clear();
        machine.before.clear();
        self.state.memory.machine = machine;
        self.sample_watches(event.day);
        result
    }
    fn queue_rules(
        &self,
        tasks: &mut Vec<RuleTask>,
        event_index: usize,
        event: &Event,
        movement: &Movement,
        depth: u16,
    ) -> Result<(), Fault> {
        let Amounts {
            outgoing: out,
            incoming,
        } = movement.quantities;
        let ends = movement
            .fact
            .places(&self.state.run)
            .unwrap_or((Place::Account(event.from), Place::Account(event.to)));
        let input = Occasion {
            at: OccasionAt::Other,
            event: event_index,
            anchor: event.anchor,
            gain: movement.gain,
            realized: None,
            amount: out,
            depth,
        };
        // Reversed stack order: leave, realize each slice, arrive, touch, spend,
        // invariants, then the flush barrier lets offspring post.
        for trigger in [
            Trigger::Always,
            Trigger::Spend,
            Trigger::Post,
            Trigger::In,
            Trigger::Gain,
            Trigger::Out,
        ] {
            if trigger == Trigger::Gain {
                for realized in movement.realizations.clone().rev() {
                    let slice = &self.state.run.realizations[realized];
                    self.queue_trigger(
                        tasks,
                        event,
                        ends,
                        Occasion {
                            gain: slice.gain,
                            amount: Amount::Known(slice.quantity),
                            realized: Some(realized),
                            ..input
                        },
                        trigger,
                    );
                }
            } else if trigger == Trigger::Spend {
                let start = tasks.len();
                for &(subject, amount) in &movement.spent {
                    for &binding in self
                        .book
                        .governance
                        .places
                        .get(&(trigger, subject))
                        .into_iter()
                        .flatten()
                    {
                        self.queue_binding(
                            tasks,
                            binding,
                            Occasion {
                                amount: Amount::Known(amount),
                                ..input
                            },
                            event,
                            trigger,
                        );
                    }
                }
                sort_tasks(&mut tasks[start..]);
            } else {
                let first = tasks.len();
                self.queue_trigger(
                    tasks,
                    event,
                    ends,
                    Occasion {
                        amount: if trigger == Trigger::In {
                            incoming
                        } else {
                            out
                        },
                        ..input
                    },
                    trigger,
                );
                if trigger == Trigger::Post && movement.fact.has_purpose(self.book, &self.state.run)
                {
                    let mut pieces = crate::recognition::Pieces::new();
                    crate::recognition::project(
                        self.book,
                        &self.state.run,
                        movement.fact,
                        &mut pieces,
                    )
                    .map_err(|code| Fault::new(code, "purpose recognition failed"))?;
                    crate::recognition::coalesce_occasions(&mut pieces)
                        .map_err(|code| Fault::new(code, "purpose recognition failed"))?;
                    for piece in pieces {
                        // A returned motion is another actual law occasion.
                        // Write-offs have no physical movement and enter through
                        // their separate fact, never this posting boundary.
                        let projected = Occasion {
                            amount: piece.occasion_amount(&self.state.run),
                            at: OccasionAt::Purpose(Focus {
                                purpose: piece.purpose,
                                object: piece.object,
                                owner: piece.owner,
                                covers: piece.covers(),
                            }),
                            ..input
                        };
                        for endpoint in [piece.purpose, piece.object] {
                            if endpoint == Sym(0) {
                                continue;
                            }
                            for &binding in self
                                .book
                                .governance
                                .places
                                .get(&(trigger, endpoint))
                                .into_iter()
                                .flatten()
                            {
                                self.queue_binding(tasks, binding, projected, event, trigger);
                            }
                        }
                    }
                    sort_tasks(&mut tasks[first..]);
                }
            }
        }
        Ok(())
    }
    fn queue_trigger(
        &self,
        tasks: &mut Vec<RuleTask>,
        event: &Event,
        (from, to): (Place, Place),
        input: Occasion,
        trigger: Trigger,
    ) {
        let book = self.book;
        let from = input.realized.map_or(from, |index| {
            Place::Account(self.state.run.realizations[index].from)
        });
        let endpoints = match trigger {
            Trigger::In => [Some(to), None],
            Trigger::Out | Trigger::Gain => [Some(from), None],
            _ => [Some(from), (to != from).then_some(to)],
        };
        // Completed endpoints form a sorted Law-only slice for this event.
        let first = tasks.len();
        for place in endpoints.into_iter().rev().flatten() {
            let start = tasks.len();
            let mut previous_global = None;
            let input = Occasion {
                at: OccasionAt::Motion(place),
                ..input
            };
            let mut queue = |binding: Binding| {
                if matches!(trigger, Trigger::In | Trigger::Out | Trigger::Post)
                    && from.within_subject(book, binding.subject, event.day)
                    && to.within_subject(book, binding.subject, event.day)
                {
                    return;
                }
                if trigger == Trigger::Post && book.rules[binding.rule].subject == Sym(0) {
                    let window = input.covers(event).unwrap_or((event.day, event.day));
                    if !binding.overlaps(window.0, window.1) {
                        return;
                    }
                    let key = (binding.rule, binding.subject);
                    if previous_global == Some(key)
                        || tasks[first..start]
                            .binary_search_by_key(
                                &std::cmp::Reverse((binding.rule, binding.subject, None)),
                                task_order,
                            )
                            .is_ok()
                    {
                        return;
                    }
                    previous_global = Some(key);
                }
                self.queue_binding(tasks, binding, input, event, trigger);
            };
            for &binding in book
                .governance
                .places
                .get(&(trigger, place.label()))
                .into_iter()
                .flatten()
            {
                queue(binding);
            }
            for &binding in book
                .governance
                .owners
                .get(&(trigger, place.owner(book)))
                .into_iter()
                .flatten()
            {
                queue(binding);
            }
            sort_tasks(&mut tasks[start..]);
            if tasks.len() > start + 1 {
                let mut previous = None;
                tasks
                    .extract_if(start.., |task| {
                        let key = task_order(task);
                        let duplicate = previous == Some(key);
                        previous = Some(key);
                        duplicate
                    })
                    .for_each(drop);
            }
        }
    }
    fn queue_binding(
        &self,
        tasks: &mut Vec<RuleTask>,
        mut binding: Binding,
        input: Occasion,
        event: &Event,
        trigger: Trigger,
    ) {
        let window = input.covers(event).unwrap_or((event.day, event.day));
        if !binding.overlaps(window.0, window.1) {
            return;
        }
        if binding.subject == Sym(0) {
            let owner = input.owner(self.book, event, binding.subject);
            binding.subject = if input.focus().is_some()
                || self.book.rules[binding.rule]
                    .steps(self.book)
                    .iter()
                    .any(|step| matches!(step.kind, Instruction::Budget(_)))
            {
                owner
            } else {
                self.book.governance.household(owner, event.day)
            };
        }
        let mut frame = RuleFrame::new(binding, input, None);
        if trigger == Trigger::Post && self.book.rules[binding.rule].subject == Sym(0) {
            // The existing project-level flow extension observes one fact per
            // subject. Place invariants still have distinct watched occasions.
            frame.input.at = OccasionAt::Other;
        }
        if trigger == Trigger::Out {
            frame.phase = ReadPhase::InventoryBefore;
        }
        tasks.push(RuleTask::Law(frame));
    }
    fn apply_rule(
        &mut self,
        frame: &RuleFrame,
        read: RuleRead<'_>,
        locals: &mut Vec<(Sym, Value)>,
        made: &mut Vec<Event>,
        evaluation: Evaluation,
    ) -> Result<(), Fault> {
        let RuleRead {
            event,
            motion,
            before,
        } = read;
        let before = before.filter(|_| frame.phase == ReadPhase::InventoryBefore);
        let book = self.book;
        let control = self.control;
        let rule = &book.rules[frame.binding.rule];
        let (gain, subject) = (frame.input.gain, frame.binding.subject);
        locals.clear();
        let captured = frame.resume.as_deref();
        let mut guards = smallvec::SmallVec::<[(RuleStepId, usize); 4]>::new();
        let guard_reads = WindowReads::default();
        let invocation = Invocation {
            book,
            control,
            event,
            frame,
            motion,
            asset_part: frame
                .asset_part
                .map(|index| self.state.run.asset_parts[index]),
            before: before.map(|mark| inventory::Before::new(mark, &self.state.memory.undo)),
            origin: self.temporal_origin(),
        };
        if let Some(read) = captured {
            for &(step, prefix) in &read.guards {
                if self.control.cancelled() {
                    return Ok(());
                }
                let Instruction::When { test, unless } = book.steps[step.index()].kind else {
                    unreachable!()
                };
                let context = invocation
                    .expression(&self.state, &[], Some(test), step)
                    .current_inventory();
                let context = Context {
                    captured: Some(crate::watch::Captured::Values(&read.locals()[..prefix])),
                    checking: Some(CheckRead {
                        state: &guard_reads,
                        full_window: false,
                    }),
                    ..context
                };
                match book
                    .expression(test)
                    .evaluate(&context)
                    .and_then(Value::truth)
                {
                    Ok(value) if value != unless => {}
                    result => {
                        if let Err(error) = result {
                            self.rule_error(rule, error);
                            return Ok(());
                        }
                        self.schedule_check(read.clone(), event.day, guard_reads.borrow().next);
                        return Ok(());
                    }
                }
            }
        }
        let mut next = captured.map_or(0, |read| read.step.index() - rule.steps.start);
        let end = captured.map_or(rule.steps.len(), |read| {
            match &book.steps[read.step.index()].kind {
                Instruction::Check { otherwise, .. } => {
                    otherwise.end.max(read.step.index() - rule.steps.start + 1)
                }
                _ => unreachable!(),
            }
        });
        while next < end {
            if self.control.cancelled() {
                return Ok(());
            }
            self.sample_watches_read(
                event.day,
                invocation.before.as_ref(),
                &self.state.memory.undo,
            );
            let step = next;
            next += 1;
            let id = rule.step_id(step).unwrap();
            let instruction = &book.steps[id.index()];
            if let Some(Check {
                test,
                read_period,
                otherwise,
                warning,
                message,
            }) = Check::of(&instruction.kind, next)
            {
                let reads = WindowReads::default();
                let context = invocation.expression(&self.state, locals, test.expression(), id);
                let context = Context {
                    checking: test.expression().map(|_| CheckRead {
                        state: &reads,
                        full_window: true,
                    }),
                    ..context
                };
                match context.check(
                    test,
                    self.state.memory.agenda.budget_start(frame.binding.rule),
                ) {
                    Ok(read) => {
                        let read_period = reads
                            .borrow()
                            .windows
                            .iter()
                            .min_by_key(|read| read.window.until.days_since(read.window.from))
                            .map_or(read_period, |read| read.period);
                        let native_budget = matches!(test, Predicate::Budget(_));
                        let (reporting, resumed_reported) =
                            captured.map_or((Reporting::Ready, false), |captured| {
                                captured
                                    .reporting
                                    .update(captured.period, event.day, read.passes)
                            });
                        if !native_budget
                            && evaluation == Evaluation::Commit
                            && (!reads.borrow().windows.is_empty() || reads.borrow().next.is_some())
                        {
                            {
                                let guard = guard_reads.borrow();
                                let mut reads = reads.borrow_mut();
                                reads.windows.extend(guard.windows.iter().copied());
                                reads.next = reads.next.into_iter().chain(guard.next).min();
                            }
                            self.subscribe_check(
                                frame,
                                RuleRead {
                                    event,
                                    motion,
                                    before: None,
                                },
                                EnteredCheck {
                                    step: id,
                                    locals,
                                    guards: &guards,
                                    reads: &reads.borrow(),
                                    period: read_period,
                                    passes: read.passes,
                                    reporting,
                                },
                            );
                        }

                        let mut already_reported = false;
                        // Zero floors are balance invariants, excluded from Limits.
                        // Check them normally without retaining unused report state.
                        if let Some(comparison) = read
                            .comparison
                            .filter(|read| !read.floor || !read.counted.value.is_zero())
                        {
                            let context = invocation.context(&self.state, locals);
                            let (from, until) = if let Predicate::Budget(index) = test {
                                book.budgets[index as usize]
                                    .segment(
                                        self.state.memory.agenda.budget_start(frame.binding.rule),
                                        context.budget_day(&book.budgets[index as usize]),
                                    )
                                    .unwrap()
                            } else {
                                read_period.window(
                                    if event.period_end || read_period == expr::ReadPeriod::Tally {
                                        event.covers.map_or(event.day, |covers| covers.0)
                                    } else {
                                        event.day
                                    },
                                )
                            };
                            let key = (id, subject, from);
                            let previous = self.state.run.limits.get(&key).copied();
                            already_reported = previous.is_some_and(|read| read.reported);
                            let value = LimitRead {
                                reported: already_reported || native_budget && !read.passes,
                                owner: context.owner(),
                                day: event.day,
                                until,
                                comparison,
                            };
                            let previous = self.state.run.limits.insert(key, value);
                            self.state.memory.undo.push(Undo::Limit(key, previous));
                        }
                        if read.passes
                            || native_budget && already_reported
                            || captured.is_some() && resumed_reported
                        {
                            next = otherwise.end;
                            continue;
                        }

                        if !otherwise.is_empty() {
                            continue;
                        }
                        let quantity = event.quantity.map_or(Money::ZERO, |q| q.value);
                        let message = message
                            .map(|name| book.text(name).to_owned())
                            .unwrap_or_else(|| {
                                if native_budget && let Some(comparison) = read.comparison {
                                    let mut message = format!(
                                        "{}: {} {} against allowance {} {}",
                                        book.text(rule.name),
                                        comparison.counted.value,
                                        book.text(comparison.counted.unit),
                                        comparison.limit.value,
                                        book.text(comparison.limit.unit)
                                    );
                                    if let Some(over) =
                                        comparison.counted.value.checked_sub(comparison.limit.value)
                                    {
                                        message.push_str(&format!(
                                            ", over by {over} {}",
                                            book.text(comparison.limit.unit)
                                        ));
                                    }
                                    return message;
                                }
                                format!(
                                    "{}: {} is false (amount {quantity}, gain {gain:?})",
                                    book.text(rule.name),
                                    test.expression()
                                        .map_or("budget allowance", |id| book.expression_text(id))
                                )
                            });
                        let mut diagnostic = Diagnostic::error(
                            if native_budget {
                                Code::OverBudget
                            } else {
                                Code::Law
                            },
                            event.location,
                            message,
                        );
                        diagnostic.related.push(instruction.location);
                        if warning
                            || evaluation == Evaluation::Commit && (book.relaxed || event.waived)
                        {
                            diagnostic = diagnostic.warning();
                        }
                        if diagnostic.severity == Severity::Error {
                            self.state
                                .memory
                                .blocked
                                .get_or_insert(self.state.run.diagnostics.len());
                        }
                        self.state.run.diagnostics.push(diagnostic);
                    }
                    Err(error) => {
                        next = otherwise.end;
                        self.rule_error(rule, error);
                    }
                }
                continue;
            }
            match &instruction.kind {
                Instruction::When { test, unless } => {
                    let context = invocation.expression(&self.state, locals, Some(*test), id);
                    let context = Context {
                        checking: Some(CheckRead {
                            state: &guard_reads,
                            full_window: false,
                        }),
                        ..context
                    };
                    match book
                        .expression(*test)
                        .evaluate(&context)
                        .and_then(Value::truth)
                    {
                        Ok(value) if value != *unless => {
                            guards.push((id, locals.len()));
                        }
                        Ok(_) => break,
                        Err(error) => {
                            self.rule_error(rule, error);
                            break;
                        }
                    }
                }
                Instruction::Let { name, expression } => {
                    match invocation.evaluate(&self.state, locals, *expression, id) {
                        Ok(value) => {
                            locals.push((*name, value));
                            if let Some(history) = &self.state.memory.watches {
                                let local = crate::watch::Local {
                                    subject,
                                    owner: invocation.context(&self.state, locals).owner(),
                                    step: id,
                                };
                                if let Some(column) = history.plan.capture(local) {
                                    history.state.lock().unwrap().record(
                                        column,
                                        frame.asset_part,
                                        event.day,
                                        Ok(value),
                                    );
                                }
                            }
                            self.sample_watches_read(
                                event.day,
                                invocation.before.as_ref(),
                                &self.state.memory.undo,
                            );
                        }
                        Err(error) => {
                            self.rule_error(rule, error);
                            break;
                        }
                    }
                }
                Instruction::Check { .. } | Instruction::Budget(_) => {
                    unreachable!("checks use the shared descriptor")
                }
                Instruction::Count { expression, name } => {
                    match invocation
                        .evaluate(&self.state, locals, *expression, id)
                        .and_then(|value| {
                            value.quantity(book.base, book.precision(book.base) as u8)
                        }) {
                        Ok(quantity) => {
                            let Quantity { value, unit } = quantity;
                            let unit = if unit == Sym(0) { book.base } else { unit };
                            let mark = self.checkpoint();
                            if let Err(fault) =
                                self.count(frame, event, step, *name, Quantity::new(value, unit))
                            {
                                self.rollback(mark);
                                self.state.run.diagnostics.push(Diagnostic::error(
                                    fault.code,
                                    rule.location,
                                    fault.message,
                                ));
                            }
                        }
                        Err(error) => self.rule_error(rule, error),
                    }
                }
                Instruction::Owe {
                    expression,
                    to,
                    purpose,
                    due,
                    penalty,
                } => match invocation
                    .evaluate(&self.state, locals, *expression, id)
                    .and_then(|value| value.quantity(book.base, book.precision(book.base) as u8))
                {
                    Ok(quantity) => {
                        let Quantity { value, unit } = quantity;
                        let unit = if unit == Sym(0) { book.base } else { unit };
                        let quantity = Quantity::new(value, unit).rounded(book.precision(unit));
                        let purpose = if *purpose == Sym(0) {
                            rule.name
                        } else {
                            *purpose
                        };
                        if quantity.value.is_zero() {
                            continue;
                        }
                        let due = match due {
                            Some(text) => {
                                match invocation.evaluate(&self.state, locals, *text, id) {
                                    Ok(Value::Date(day)) => day,
                                    Ok(_) => {
                                        self.rule_error(
                                            rule,
                                            expr::Error::Type(
                                                "an obligation deadline must be a date",
                                            ),
                                        );
                                        continue;
                                    }
                                    Err(error) => {
                                        self.rule_error(rule, error);
                                        continue;
                                    }
                                }
                            }
                            None => event.day,
                        };
                        if *penalty {
                            let mut note = Diagnostic::error(
                                Code::Law,
                                event.location,
                                format!(
                                    "{} {} {} to {} as {}, due {due}",
                                    quantity.value,
                                    book.text(unit),
                                    if event.waived {
                                        "would be owed"
                                    } else {
                                        "owed"
                                    },
                                    book.text(*to),
                                    book.text(purpose)
                                ),
                            );
                            note.severity = Severity::Information;
                            note.related.push(instruction.location);
                            self.state.run.diagnostics.push(note);
                            if event.waived && evaluation == Evaluation::Commit {
                                continue;
                            }
                        }
                        let mut hash = blake3::Hasher::new();
                        hash.update(&rule.anchor.0);
                        hash.update(&frame.input.anchor.0);
                        frame.input.identify(book, &mut hash);
                        hash.update(book.text(subject).as_bytes());
                        hash.update(&[subject.namespace() as u8]);
                        hash.update(&(step as u64).to_le_bytes());
                        hash.update(&event.day.epoch_days().to_le_bytes());
                        let mut id = [0; 16];
                        id.copy_from_slice(&hash.finalize().as_bytes()[..16]);
                        let anchor = Anchor(id);
                        let owner = frame.input.owner(book, event, subject);
                        let recognized = frame
                            .input
                            .covers(event)
                            .map_or(event.day, |window| window.0);
                        self.state.run.effects.push(Effect {
                            anchor,
                            cause: Some(frame.input.anchor),
                            day: recognized,
                            occurred: event.day,
                            year: recognized.year(),
                            owner,
                            scope: rule.scope,
                            kind: if *penalty {
                                EffectKind::Penalty
                            } else {
                                EffectKind::Owe
                            },
                            law: rule.anchor,
                            step: step as u32,
                            rule: rule.name,
                            quantity,
                            to: *to,
                            due: Some(due),
                            purpose,
                            location: rule.location,
                        });
                    }
                    Err(error) => self.rule_error(rule, error),
                },
                Instruction::Derive(flow) => {
                    // A return watches the same laws, but reverses what its
                    // cause actually derived instead of evaluating a new flow.
                    if event.reversal {
                        continue;
                    }
                    let derived = {
                        let context =
                            invocation.expression(&self.state, locals, Some(flow.amount), id);
                        (|| {
                            let from = context.endpoint(flow.from)?;
                            let to = context.endpoint(flow.to)?;
                            // An occurrence projects only the contract roles this book owns.
                            if frame.occurrence.is_some() && !book.owned(from) && !book.owned(to) {
                                return Ok(None);
                            }
                            let amount = book.expression(flow.amount).evaluate(&context)?;
                            let unit = if amount.unit() == Sym(0) {
                                book.base
                            } else {
                                amount.unit()
                            };
                            let mut hash = blake3::Hasher::new();
                            hash.update(&rule.anchor.0);
                            hash.update(&frame.input.anchor.0);
                            frame.input.identify(book, &mut hash);
                            hash.update(&(step as u64).to_le_bytes());
                            let mut anchor = Anchor::default();
                            anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
                            let mut derived =
                                Event::at(event.day, from, Action::Transfer, flow.location, anchor);
                            derived.to = to;
                            derived.quantity = Some(
                                amount
                                    .quantity(unit, book.precision(unit) as u8)?
                                    .rounded(book.precision(unit)),
                            );
                            derived.purpose_from = if flow.purpose == Sym(0) {
                                frame
                                    .input
                                    .gain_purpose(self.book, &self.state.run, event)
                                    .map_or(event.purpose_from, |purpose| purpose.provenance)
                            } else {
                                crate::PurposeFrom::Written
                            };
                            derived.attribution.purpose = if flow.purpose == Sym(0) {
                                frame.input.purpose(self.book, &self.state.run, event)
                            } else {
                                flow.purpose
                            };
                            derived.attribution.object = if flow.object == Sym(0) {
                                frame.input.object(self.book, &self.state.run, event)
                            } else {
                                flow.object
                            };
                            derived.attribution.owner = context.owner();
                            derived.source = crate::provenance::SourceUse::part(
                                book.step_source(id),
                                match invocation.motion {
                                    Some(crate::recognition::Fact::Posted(post)) => {
                                        SourceRef::posting(post.0)
                                            .map_err(|_| expr::Error::Arithmetic)?
                                    }
                                    Some(crate::recognition::Fact::Claim(claim)) => {
                                        SourceRef::claim(claim.0)
                                            .map_err(|_| expr::Error::Arithmetic)?
                                    }
                                    _ => event.source.reference(),
                                },
                            );
                            derived.cause = Some(frame.input.anchor);
                            Ok::<_, expr::Error>(Some(derived))
                        })()
                    };
                    match derived {
                        Ok(Some(derived)) => made.push(derived),
                        Ok(None) => {}
                        Err(error) => self.rule_error(rule, error),
                    }
                }
                Instruction::Consume(expression) => {
                    match invocation
                        .evaluate(&self.state, locals, *expression, id)
                        .and_then(|value| {
                            value.quantity(book.base, book.precision(book.base) as u8)
                        }) {
                        Ok(quantity) => {
                            let Quantity { value, unit } = quantity;
                            if let Some(part) = frame.asset_part {
                                let unit = if unit == Sym(0) { book.base } else { unit };
                                if let Err(fault) = self.consume_asset_part(
                                    part,
                                    Quantity::new(value, unit),
                                    rule,
                                    event.day,
                                    frame.input.anchor,
                                ) {
                                    self.state.run.diagnostics.push(Diagnostic::error(
                                        fault.code,
                                        instruction.location,
                                        fault.message,
                                    ));
                                }
                            } else {
                                self.rule_error(
                                    rule,
                                    expr::Error::Type(
                                        "consume requires an asset component occasion",
                                    ),
                                );
                            }
                        }
                        Err(error) => self.rule_error(rule, error),
                    }
                }
                Instruction::Carry {
                    expression,
                    unit,
                    within,
                } => {
                    let request = (|| {
                        let amount = invocation.evaluate(&self.state, locals, *expression, id)?;
                        let Value::Unit(unit, _) =
                            invocation.evaluate(&self.state, locals, *unit, id)?
                        else {
                            return Err(expr::Error::Type("carry needs a commodity"));
                        };
                        let realized = frame
                            .input
                            .realized
                            .ok_or(expr::Error::Type("carry needs a realized parcel loss"))?;
                        Ok((
                            realized,
                            amount.quantity(book.base, book.precision(book.base) as u8)?,
                            unit,
                        ))
                    })();
                    match request {
                        Ok((realized, amount, unit)) => {
                            let mark = self.checkpoint();
                            if let Err(fault) = self.carry_loss(
                                rule,
                                event,
                                step,
                                super::carry::Loss {
                                    realized,
                                    amount,
                                    unit,
                                    within: *within,
                                },
                            ) {
                                self.rollback(mark);
                                self.state.run.diagnostics.push(Diagnostic::error(
                                    fault.code,
                                    instruction.location,
                                    fault.message,
                                ));
                            }
                        }
                        Err(error) => self.rule_error(rule, error),
                    }
                }
            }
        }
        Ok(())
    }
    fn subscribe_check(&mut self, frame: &RuleFrame, input: RuleRead<'_>, check: EnteredCheck<'_>) {
        let EnteredCheck {
            step,
            locals,
            guards,
            reads,
            period,
            passes,
            reporting,
        } = check;
        let RuleRead { event, motion, .. } = input;
        // Timed laws already have their own authored agenda occasions.
        if event.period_end {
            return;
        }
        let next = self.next_check(&reads.windows, event.day, reads.next);
        let Some(day) = next else { return };
        let mut subscription = if let Some(previous) = &frame.resume {
            Subscription {
                reads: reads.windows.iter().copied().collect(),
                reporting,
                ..(**previous).clone()
            }
        } else {
            let context = Context::new(
                self.book,
                &self.state.run,
                self.state.memory.purpose.as_ref(),
                event,
                frame,
                locals,
                None,
            )
            .motion(motion);
            let inputs = dependencies::Inputs::check(&context, step, guards, locals);
            let period = inputs
                .as_ref()
                .and_then(|inputs| inputs.period)
                .map(|proved| {
                    dependencies::finest(
                        (period != expr::ReadPeriod::Day).then_some(period),
                        proved,
                    )
                })
                .unwrap_or(period);
            let period = (period != expr::ReadPeriod::Day).then_some(period);
            let (reporting, _) = Reporting::Ready.update(period, event.day, passes);
            Subscription {
                frame: frame.clone(),
                event: event.clone(),
                motion,
                step,
                locals: (!locals.is_empty()).then(|| Arc::from(locals)),
                owner: frame.input.owner(self.book, event, frame.binding.subject),
                order: self.state.memory.agenda.reach_order,
                signature: inputs.as_ref().map(|_| 0),
                inputs,
                period,
                reporting,
                guards: guards.iter().copied().collect(),
                reads: reads.windows.iter().copied().collect(),
            }
        };
        if subscription.signature.is_some() {
            subscription.signature = Some(subscription.fingerprint());
        }
        self.insert_check(day, subscription);
    }
    fn insert_check(&mut self, day: Day, read: Subscription) {
        let key = ReachKey {
            day,
            step: read.step,
            subject: read.frame.binding.subject,
            owner: read.owner,
            order: read.order,
        };
        if let Some(key) = self.state.memory.agenda.equivalent_check(key, &read) {
            let previous = &self.state.memory.agenda.reaching[&key];
            let reporting = previous.reporting.merge(read.reporting);
            if reporting != previous.reporting {
                let merged = Subscription {
                    reporting,
                    ..(**previous).clone()
                };
                let previous = self
                    .state
                    .memory
                    .agenda
                    .replace_check(key, Some(Arc::new(merged)));
                self.state.memory.undo.push(Undo::Reach(key, previous));
            }
            return;
        }
        if read.order == self.state.memory.agenda.reach_order {
            self.state.memory.agenda.reach_order = self
                .state
                .memory
                .agenda
                .reach_order
                .checked_add(1)
                .expect("check subscription identity");
        }
        let previous = self
            .state
            .memory
            .agenda
            .replace_check(key, Some(Arc::new(read)));
        self.state.memory.undo.push(Undo::Reach(key, previous));
    }
    fn next_check(&self, reads: &[WindowRead], after: Day, cut: Option<Day>) -> Option<Day> {
        let support = self.state.memory.purpose.as_ref().and_then(|totals| {
            reads
                .iter()
                .filter_map(|read| {
                    totals.next_window(self.book, &self.state.run, read.window, read.period, after)
                })
                .min()
        });
        support
            .into_iter()
            .chain(cut.filter(|day| *day > after))
            .min()
    }
    fn schedule_check(&mut self, read: Subscription, after: Day, cut: Option<Day>) {
        if let Some(day) = self.next_check(&read.reads, after, cut) {
            self.insert_check(day, read);
        }
    }
    pub(super) fn reach_check(&mut self, read: Arc<Subscription>, day: Day) -> Result<(), Fault> {
        let mut event = read.event.clone();
        event.day = day;
        event.covers = Some(read.window(day));
        self.fire(&event, read.frame.input.gain, Selection::Reached(read))
    }
    fn rule_error(&mut self, rule: &Rule, error: expr::Error) {
        self.state.run.diagnostics.push(Diagnostic::error(
            match error {
                expr::Error::UnknownAmount(_) => Code::Inference,
                expr::Error::ExpectedKind => Code::WrongKind,
                _ => Code::Law,
            },
            rule.location,
            format!("{}: {error}", self.book.text(rule.name)),
        ));
    }
    fn count(
        &mut self,
        frame: &RuleFrame,
        event: &Event,
        step: usize,
        line: Sym,
        quantity: Quantity,
    ) -> Result<(), Fault> {
        use crate::recognition::{Measure, Recognition};
        let rule = &self.book.rules[frame.binding.rule];
        let subject = frame.binding.subject;
        if quantity.value.is_zero() {
            return Ok(());
        }
        let owner = frame.input.owner(self.book, event, subject);
        let base = self.value(quantity, event.day)?;
        let measure = Measure::covered(
            event.day,
            Quantity::new(base, self.book.base),
            frame.input.covers(event),
        );
        let (from, until) = frame.input.covers(event).unwrap_or((event.day, event.day));
        if from > until {
            return Err(Fault::new(
                Code::InvalidDate,
                "count recognition ends before it starts",
            ));
        }
        for year in from.year()..=until.year() {
            let first = Day::ymd(year, 1, 1).unwrap();
            let last = Day::ymd(year, 12, 31).unwrap();
            let value = measure
                .recognize(
                    first,
                    last,
                    Recognition::AccrualRounded,
                    self.book.precision(self.book.base),
                    |quantity, _| Some(quantity.value),
                )
                .map_err(|code| Fault::new(code, "count allocation failed"))?;
            if value.is_zero() {
                continue;
            }
            self.add_tally(
                TallyKey {
                    owner,
                    year,
                    line,
                    scope: rule.scope,
                },
                value,
            )?;
            if self
                .book
                .definitions
                .get(&subject)
                .is_some_and(|definition| {
                    matches!(definition.sort, Sort::Account | Sort::Asset | Sort::Gauge)
                })
                && let Some(household) = self.book.governance.member(owner, event.day)
            {
                self.add_tally(
                    TallyKey {
                        owner: household,
                        year,
                        line,
                        scope: rule.scope,
                    },
                    value,
                )?;
            }
            let mut hash = blake3::Hasher::new();
            hash.update(&rule.anchor.0);
            hash.update(&frame.input.anchor.0);
            frame.input.identify(self.book, &mut hash);
            hash.update(self.book.text(subject).as_bytes());
            hash.update(&[subject.namespace() as u8]);
            hash.update(&(step as u64).to_le_bytes());
            hash.update(&year.to_le_bytes());
            let mut anchor = Anchor::default();
            anchor.0.copy_from_slice(&hash.finalize().as_bytes()[..16]);
            self.state.run.effects.push(Effect {
                anchor,
                cause: Some(frame.input.anchor),
                day: from.max(first),
                occurred: event.day,
                owner,
                year,
                scope: rule.scope,
                kind: EffectKind::Count,
                law: rule.anchor,
                step: step as u32,
                rule: rule.name,
                quantity: Quantity::new(value, self.book.base),
                to: Sym(0),
                due: None,
                purpose: line,
                location: rule.location,
            });
        }
        Ok(())
    }
    fn add_tally(&mut self, key: TallyKey, value: Money) -> Result<(), Fault> {
        let previous = self.state.run.tallies.get(&key).copied();
        let next = previous
            .unwrap_or_default()
            .checked_add(value)
            .ok_or_else(Fault::overflow)?;
        self.state.memory.undo.push(Undo::Tally(key, previous));
        self.state.run.tallies.insert(key, next);
        Ok(())
    }
}

// A program borrows its source event and optional law invocation. Journal
// operands read that same environment before any movement changes the ledger.
pub(crate) struct BudgetReader<'a> {
    pub book: &'a Book,
    pub run: &'a Run,
    totals: purpose::Totals,
}
impl Run {
    /// Read-only source observations use the same dated expression environment
    /// as contract occurrences, without emitting a law or changing inventory.
    pub(crate) fn expression_value<C: axiom_syntax::Control + Copy>(
        &self,
        book: &Book,
        at: Day,
        expression: ExprId,
        control: C,
    ) -> Result<Value, expr::Error> {
        let event = Event::at(
            at,
            Sym(0),
            Action::Keep,
            Location::default(),
            Anchor::default(),
        );
        book.expression(expression).evaluate(
            &Context::at(book, self, None, &event)
                .controlled(control)
                .origin(self.observation_start(book)),
        )
    }
}
impl<'a> BudgetReader<'a> {
    pub fn new(book: &'a Book, run: &'a Run) -> Self {
        Self {
            book,
            run,
            totals: purpose::Totals::default(),
        }
    }
    pub fn read(&self, index: u32, owner: Sym, day: Day) -> Result<expr::Comparison, Code> {
        let budget = &self.book.budgets[index as usize];
        let event = Event::at(day, owner, Action::Keep, budget.location, budget.anchor);
        let result = Context::at(self.book, self.run, Some(&self.totals), &event)
            .origin(self.run.observation_start(self.book))
            .budget_read(index, owner, self.run.observation_start(self.book), day)
            .map_err(|error| error.code);
        self.totals.commit();
        result
    }
}

struct BudgetError {
    code: Code,
    cause: expr::Error,
}
#[derive(Clone, Copy)]
struct BudgetFrame {
    day: Day,
    owner: Sym,
    purpose: Sym,
    scope: Sym,
}
struct Context<'a, C: axiom_syntax::Control + Copy = axiom_syntax::Never> {
    control: C,
    book: &'a Book,
    run: &'a Run,
    totals: Option<&'a purpose::Totals>,
    inventory: inventory::Read<'a>,
    motion: Option<crate::recognition::Fact>,
    asset_part: Option<&'a AssetPart>,
    event: &'a Event,
    frame: Option<&'a RuleFrame>,
    read: Option<BudgetFrame>,
    locals: &'a [(Sym, Value)],
    depth: std::cell::Cell<u16>,
    history: Option<&'a crate::watch::History>,
    expression: Option<(ExprId, RuleStepId)>,
    historical_owner: Option<Sym>,
    captured: Option<crate::watch::Captured<'a>>,
    read_start: Option<Day>,
    checking: Option<CheckRead<'a>>,
}
impl<'a> Context<'a> {
    const fn at(
        book: &'a Book,
        run: &'a Run,
        totals: Option<&'a purpose::Totals>,
        event: &'a Event,
    ) -> Self {
        Self {
            control: axiom_syntax::Never,
            book,
            run,
            totals,
            event,
            inventory: inventory::Read {
                run,
                undo: &[],
                before: None,
            },
            motion: None,
            frame: None,
            read: None,
            locals: &[],
            asset_part: None,
            depth: std::cell::Cell::new(0),
            history: None,
            expression: None,
            historical_owner: None,
            captured: None,
            read_start: None,
            checking: None,
        }
    }
    fn new(
        book: &'a Book,
        run: &'a Run,
        totals: Option<&'a purpose::Totals>,
        event: &'a Event,
        frame: &'a RuleFrame,
        locals: &'a [(Sym, Value)],
        asset_part: Option<&'a AssetPart>,
    ) -> Self {
        Self {
            frame: Some(frame),
            locals,
            asset_part,
            captured: frame
                .resume
                .as_deref()
                .map(|read| crate::watch::Captured::Values(read.locals())),
            ..Self::at(book, run, totals, event)
        }
    }
}
impl<'a, C: axiom_syntax::Control + Copy> Context<'a, C> {
    fn controlled<D: axiom_syntax::Control + Copy>(self, control: D) -> Context<'a, D> {
        Context {
            control,
            checking: self.checking,
            book: self.book,
            run: self.run,
            totals: self.totals,
            inventory: self.inventory,
            motion: self.motion,
            asset_part: self.asset_part,
            event: self.event,
            frame: self.frame,
            read: self.read,
            locals: self.locals,
            depth: self.depth,
            history: self.history,
            expression: self.expression,
            historical_owner: self.historical_owner,
            captured: self.captured,
            read_start: self.read_start,
        }
    }
    fn history(
        mut self,
        history: Option<&'a crate::watch::History>,
        expression: Option<ExprId>,
        step: RuleStepId,
    ) -> Self {
        self.history = history;
        self.expression = expression.map(|id| (id, step));
        self
    }
    fn origin(mut self, start: Option<Day>) -> Self {
        self.read_start = start;
        self
    }
    fn day(&self) -> Day {
        self.read.map_or(self.event.day, |read| read.day)
    }
    fn budget_day(&self, budget: &Budget) -> Day {
        if self.event.period_end {
            self.covers().map_or(self.day(), |window| window.0)
        } else {
            self.day()
        }
        .max(budget.starts)
    }
    fn budget(
        &self,
        index: u32,
        begins: Option<Day>,
    ) -> Result<expr::CheckEvaluation, expr::Error> {
        let budget = &self.book.budgets[index as usize];
        let owner = self.owner();
        let day = self.budget_day(budget);
        let observed = || {
            self.totals.map_or_else(
                || budget.observed(self.book, self.run, owner, begins, day),
                |totals| {
                    let (from, until) = budget.segment(begins, day).unwrap();
                    totals.observed(
                        self.book,
                        self.run,
                        purpose::Window {
                            target: purpose::Target::Purpose {
                                owner,
                                purpose: budget.purpose,
                            },
                            from,
                            until,
                            policy: crate::recognition::Recognition::AccrualRounded,
                        },
                    )
                },
            )
        };
        if self.day() < budget.starts || self.event.period_end && !observed() {
            return Ok(expr::CheckEvaluation {
                passes: true,
                comparison: None,
            });
        }
        let comparison = self
            .budget_read(index, owner, begins, day)
            .map_err(|error| error.cause)?;
        Ok(expr::CheckEvaluation {
            passes: comparison.counted.value <= comparison.limit.value,
            comparison: Some(comparison),
        })
    }
    fn purpose_total(
        &self,
        owner: Sym,
        purpose: Sym,
        from: Day,
        until: Day,
        policy: crate::recognition::Recognition,
    ) -> Result<Quantity, Code> {
        let window = purpose::Window {
            target: purpose::Target::Purpose { owner, purpose },
            from,
            until,
            policy,
        };
        let value = self.totals.map_or_else(
            || purpose::total(self.book, self.run, window),
            |totals| totals.read(self.book, self.run, window),
        )?;
        Ok(Quantity::new(value, self.book.base))
    }
    fn budget_read(
        &self,
        index: u32,
        owner: Sym,
        begins: Option<Day>,
        day: Day,
    ) -> Result<expr::Comparison, BudgetError> {
        let budget = &self.book.budgets[index as usize];
        let mut cause = None;
        let plan = budget
            .recurrence
            .filter(|_| budget.at(day).is_some_and(|terms| terms.carries));
        let key = plan.map(|_| {
            (
                index,
                owner,
                budget
                    .carry_start(begins, day)
                    .unwrap_or_else(|| budget.segment(begins, day).unwrap().0),
            )
        });
        let mut cursor = key.and_then(|key| {
            self.totals
                .map(|totals| totals.carry(self.book, self.run, key, day))
        });
        let prefix = cursor.as_ref().map(|cursor| (cursor.cursor, cursor.sum));
        let mut complete = |end, sum| {
            if let (Some(totals), Some(key), Some(plan), Some(cursor)) =
                (self.totals, key, plan, cursor.as_mut())
            {
                totals.carry_complete(key, cursor, end, sum, plan);
            }
        };
        let result = budget.read(
            self.book,
            self.run,
            crate::budget::Reading {
                begins,
                day,
                carry_start: key.map(|(_, _, start)| start),
                carry: prefix.map(|(cursor, sum)| crate::budget::Carry {
                    cursor,
                    sum,
                    complete: &mut complete,
                }),
            },
            |purpose, from, until| {
                self.purpose_total(
                    owner,
                    purpose,
                    from,
                    until,
                    crate::recognition::Recognition::AccrualRounded,
                )
            },
            |id, on| {
                #[cfg(test)]
                if let Some(totals) = self.totals {
                    totals.note_evaluation();
                }
                let context = Self {
                    read: Some(BudgetFrame {
                        day: on,
                        owner,
                        purpose: budget.purpose,
                        scope: self.book.scopes
                            [budget.terms.at(on).unwrap().location.file as usize],
                    }),
                    frame: None,
                    locals: &[],
                    captured: None,
                    checking: None,
                    historical_owner: None,
                    asset_part: None,
                    depth: std::cell::Cell::new(0),
                    ..*self
                };
                self.book
                    .expression(id)
                    .evaluate(&context)
                    .and_then(|value| {
                        value.quantity(self.book.base, self.book.precision(self.book.base) as u8)
                    })
                    .map_err(|error| {
                        let code = match &error {
                            expr::Error::Arithmetic | expr::Error::ScalarCapacity => Code::Overflow,
                            expr::Error::Unknown(_) => Code::UnknownName,
                            expr::Error::Unavailable(_)
                            | expr::Error::UnavailableProperty(_)
                            | expr::Error::ExpectedKind => Code::WrongKind,
                            expr::Error::UnknownAmount(_) => Code::Inference,
                            _ => Code::InvalidAmount,
                        };
                        cause = Some(error);
                        code
                    })
            },
        );
        result.map_err(|code| BudgetError {
            code,
            cause: cause.unwrap_or(match code {
                Code::Inference => expr::Error::UnknownAmount(self.book.base),
                Code::MissingPrice => expr::Error::Type("missing exchange rate in budget"),
                Code::InvalidDate => expr::Error::Type("invalid budget support"),
                _ => expr::Error::Arithmetic,
            }),
        })
    }
    fn check(
        &self,
        test: Predicate,
        begins: Option<Day>,
    ) -> Result<expr::CheckEvaluation, expr::Error> {
        match test {
            Predicate::Expression(id) => self.book.expression(id).check(self),
            Predicate::Budget(index) => self.budget(index, begins),
        }
    }
    fn current_inventory(mut self) -> Self {
        self.inventory = inventory::Read {
            run: self.run,
            undo: &[],
            before: None,
        };
        self
    }
    fn inventory(mut self, read: inventory::Read<'a>) -> Self {
        self.inventory = read;
        self
    }
    fn motion(mut self, motion: Option<crate::recognition::Fact>) -> Self {
        self.motion = motion;
        self
    }
    fn actual_endpoint(&self, incoming: bool) -> Value {
        let (from, to) = self
            .motion
            .and_then(|fact| fact.places(self.run))
            .unwrap_or((
                Place::Account(self.event.from),
                Place::Account(self.event.to),
            ));
        match if incoming { to } else { from } {
            Place::Account(account) => Value::Subject(account),
            place => Value::Place(place),
        }
    }
    fn rule(&self) -> Option<&Rule> {
        self.frame.map(|frame| &self.book.rules[frame.binding.rule])
    }
    fn event_subject(&self) -> Sym {
        if self.event.action == Action::Acquire {
            self.event.to
        } else {
            self.event.from
        }
    }
    fn subject(&self) -> Sym {
        if let Some(read) = self.read {
            return read.owner;
        }
        self.frame
            .map_or(self.event_subject(), |frame| frame.binding.subject)
    }
    fn declared_subject(&self) -> Sym {
        self.rule()
            .map_or(self.event_subject(), |rule| rule.subject)
    }
    fn scope(&self) -> Sym {
        if let Some(read) = self.read {
            return read.scope;
        }
        self.rule().map_or_else(
            || {
                self.book
                    .scopes
                    .get(self.event.location.file as usize)
                    .copied()
                    .unwrap_or(Sym(0))
            },
            |rule| rule.scope,
        )
    }
    fn occurrence(&self) -> Option<&Occurrence> {
        self.frame.and_then(|frame| frame.occurrence.as_ref())
    }
    fn realized(&self) -> Option<&Realization> {
        self.frame
            .and_then(|frame| frame.input.realized)
            .and_then(|index| self.run.realizations.get(index))
    }
    fn endpoint(&self, end: DerivedEnd) -> Result<Sym, expr::Error> {
        let name = match end {
            DerivedEnd::ParentFrom => return Ok(self.event.from),
            DerivedEnd::ParentTo => return Ok(self.event.to),
            DerivedEnd::Named(name) => name,
        };
        let mut role = false;
        let endpoint = {
            let text = self.book.text(name);
            let value = match text {
                "self" => Value::Name(self.subject()),
                "owner" => Value::Name(self.owner()),
                "from" => Value::Name(self.event.from),
                "to" => Value::Name(self.event.to),
                _ if self
                    .book
                    .property_at(self.subject(), text, self.day())
                    .is_some() =>
                {
                    role = true;
                    self.property(self.subject(), text)?
                }
                _ => Value::Name(
                    self.book
                        .bound_name(text, Some(self.day()))
                        .map_err(|_| expr::Error::Unknown(text.into()))?
                        .unwrap_or(name),
                ),
            };
            match value {
                Value::Name(name) | Value::Subject(name) => name,
                _ => {
                    return Err(expr::Error::Type(
                        "a flow endpoint must name a party or holding",
                    ));
                }
            }
        };
        if let Some(occurrence) = self.occurrence()
            && (endpoint == self.owner()
                || endpoint == self.subject()
                || role
                    && self
                        .book
                        .governance
                        .is_member_of(endpoint, self.owner(), self.day()))
        {
            return Ok(occurrence.holding);
        }
        Ok(endpoint)
    }
    fn focus(&self) -> Option<Focus> {
        self.frame.and_then(|frame| frame.input.focus())
    }
    fn covers(&self) -> Option<(Day, Day)> {
        if let Some(read) = self.read {
            return Some((read.day, read.day));
        }
        self.frame
            .map_or(self.event.covers, |frame| frame.input.covers(self.event))
    }
    fn purpose(&self) -> Sym {
        self.frame.map_or(self.event.attribution.purpose, |frame| {
            frame.input.purpose(self.book, self.run, self.event)
        })
    }
    fn owner(&self) -> Sym {
        if let Some(owner) = self.historical_owner {
            return owner;
        }
        if let Some(read) = self.read {
            return read.owner;
        }
        self.frame.map_or_else(
            || binding_owner(self.book, self.event, self.subject()),
            |frame| frame.input.owner(self.book, self.event, self.subject()),
        )
    }

    fn property(&self, subject: Sym, name: &str) -> Result<Value, expr::Error> {
        if self
            .book
            .names
            .get(name)
            .and_then(|key| crate::schema::slot(self.book, subject, key))
            .is_some_and(|slot| slot.cardinality.repeating())
        {
            return Err(expr::Error::UnavailableProperty(
                format!("{}.{}", self.book.text(subject), name).into_boxed_str(),
            ));
        }
        if self.book.is_asset(subject) {
            let part = self.asset_part.filter(|part| part.asset == subject);
            if matches!(name, "cost" | "basis") {
                let measure = |part: &AssetPart| {
                    if name == "cost" {
                        part.cost
                    } else {
                        part.basis
                    }
                };
                let total = match part {
                    Some(part) => measure(part),
                    None => self
                        .run
                        .parts(subject)
                        .try_fold(Some(Money::ZERO), |sum, part| {
                            sum.zip(measure(part))
                                .map(|(sum, value)| {
                                    sum.checked_add(value).ok_or(expr::Error::Arithmetic)
                                })
                                .transpose()
                        })?,
                };
                return Ok(total.map_or(Value::UnknownAmount(self.book.base), |total| {
                    self.amount(total, self.book.base)
                }));
            }
            if name == "in-service" {
                let Some(part) = part.or_else(|| self.run.parts(subject).next()) else {
                    return Ok(Value::Empty);
                };
                if part.kind == PartKind::Improvement
                    || self.book.property_at(subject, name, self.day()).is_none()
                {
                    return Ok(Value::Date(part.acquired));
                }
            }
            if part.is_some_and(|part| part.kind == PartKind::Improvement) {
                let kind = self.book.definitions[&subject].kind;
                return match self.book.property_at(kind, name, self.day()) {
                    Some(PropertyRef::Value(value)) => self.typed_property(subject, name, value),
                    Some(PropertyRef::Expression(id)) => {
                        self.expression_property(subject, name, id)
                    }
                    None => Ok(Value::Empty),
                };
            }
        }
        match self.book.property_at(subject, name, self.day()) {
            Some(PropertyRef::Value(value)) => self.typed_property(subject, name, value),
            Some(PropertyRef::Expression(id)) => self.expression_property(subject, name, id),
            None => Err(expr::Error::Unknown(
                [self.book.text(subject), ".", name]
                    .concat()
                    .into_boxed_str(),
            )),
        }
    }
    fn expression_property(
        &self,
        subject: Sym,
        name: &str,
        id: ExprId,
    ) -> Result<Value, expr::Error> {
        let expression = self.book.expression(id);
        let value = if let Some(word) = expression
            .program()
            .ok()
            .and_then(|program| program.single_name())
            && !word.contains('.')
        {
            self.enter()?;
            let value = self
                .lookup(word, expr::NameRole::Expression)
                .and_then(|value| {
                    value
                        .or_else(|| {
                            self.book
                                .parameter_scope
                                .iter()
                                .filter_map(|(&(scope, _), &parameter)| {
                                    (scope == self.scope()).then_some(parameter).flatten()
                                })
                                .find_map(|parameter| {
                                    self.book.parameter_word(
                                        self.scope(),
                                        self.book.text(parameter),
                                        None,
                                        word,
                                    )
                                })
                                .map(Value::Name)
                        })
                        .ok_or_else(|| expr::Error::Unknown(word.into()))
                });
            self.leave();
            value
        } else {
            expression.evaluate(self)
        };
        value.and_then(|value| self.typed_property(subject, name, value))
    }
    fn typed_property(&self, subject: Sym, name: &str, value: Value) -> Result<Value, expr::Error> {
        match self
            .book
            .names
            .get(name)
            .and_then(|name| crate::schema::slot(self.book, subject, name))
            .and_then(|slot| slot.range.dimension())
        {
            Some(dim) => {
                value.in_dimension(dim.map(|unit| (unit, self.book.precision(unit) as u8)))
            }
            None => Ok(value),
        }
    }
    fn amount(&self, value: Money, unit: Sym) -> Value {
        Value::amount(Quantity::new(value, unit), self.book.precision(unit) as u8)
    }
    /// Fields project values, so a local alias has the same fields as its value.
    /// User properties share the dated lookup used by ordinary rule expressions.
    fn receiver(&self, name: Sym) -> Value {
        let declared = self.declared_subject();
        if self
            .book
            .definitions
            .get(&declared)
            .is_none_or(|definition| matches!(definition.sort, Sort::Kind | Sort::Purpose))
        {
            Value::Subject(name)
        } else {
            Value::Name(name)
        }
    }
    fn inventory_value(
        &self,
        read: Result<Money, Code>,
        debt: bool,
        dynamic: bool,
    ) -> Result<Value, expr::Error> {
        let value = match read {
            Ok(value) => value,
            Err(Code::Inference) => return Ok(Value::UnknownAmount(self.book.base)),
            Err(_) => return Err(expr::Error::Arithmetic),
        };
        let quantity = Quantity::new(if debt { -value } else { value }, self.book.base);
        Ok(if dynamic {
            Value::dynamic(quantity, self.book.precision(self.book.base) as u8)
        } else {
            Value::amount(quantity, self.book.precision(self.book.base) as u8)
        })
    }
    fn field(&self, value: Value, field: &str) -> Result<Value, expr::Error> {
        let dynamic = matches!(value, Value::Subject(_));
        match (value, field) {
            (Value::Place(place), field) => match field {
                "owner" => Ok(Value::Subject(place.owner(self.book))),
                "kind" => place
                    .kind(self.book)
                    .map(Value::Name)
                    .ok_or(expr::Error::Type("claim tab kind is unavailable")),
                "balance" | "basis" => self.inventory_value(
                    self.inventory.value(
                        self.book,
                        self.event.day,
                        |holding| holding.place == place,
                        field == "basis",
                    ),
                    place.is_debt(self.book),
                    true,
                ),
                _ => Err(expr::Error::Type("field is not available on a claim tab")),
            },
            (Value::UnknownAmount(unit), "unit") => {
                Ok(Value::unit_value(unit, self.book.precision(unit) as u8))
            }
            (Value::Flow, _) => Err(expr::Error::Type("a flow has no fields")),
            (Value::Number(_, unit, precision) | Value::Any(_, unit, precision), "unit") => {
                Ok(Value::unit_value(unit, precision))
            }
            (Value::Empty | Value::Zero, "unit") => Ok(Value::unit_value(
                self.book.base,
                self.book.precision(self.book.base) as u8,
            )),
            (Value::Empty, _) => Ok(Value::Empty),
            (Value::Date(day), "year") => Ok(Value::scalar(i64::from(day.year()))),
            (Value::Date(day), "month") => Ok(Value::scalar(i64::from(day.month()))),
            (Value::Name(target) | Value::Subject(target) | Value::Unit(target, _), field) => {
                use crate::schema::NamedField;
                match crate::schema::named_field(self.book, target, field) {
                    NamedField::Inventory { basis, debt } => self.inventory_value(
                        self.inventory.value(
                            self.book,
                            self.day(),
                            |holding| holding.within(self.book, target, self.day()),
                            basis,
                        ),
                        debt,
                        dynamic,
                    ),
                    NamedField::Owner(owner) => Ok(if dynamic {
                        Value::Subject(owner)
                    } else {
                        Value::Name(owner)
                    }),
                    NamedField::Kind(kind) => Ok(Value::Name(kind)),
                    NamedField::Age => {
                        let Value::Date(born) = self.property(target, "born")? else {
                            return Err(expr::Error::Type("age needs a birth date"));
                        };
                        Ok(Value::Age {
                            born,
                            at: self.day(),
                        })
                    }
                    NamedField::Parts => Ok(Value::scalar(
                        i64::try_from(self.run.parts(target).count())
                            .map_err(|_| expr::Error::Arithmetic)?,
                    )),
                    NamedField::Property | NamedField::Fallback => {
                        self.property(target, field).and_then(|value| {
                            if dynamic && matches!(field, "cost" | "basis") {
                                value.in_dimension(crate::dimension::Dim::Any)
                            } else {
                                Ok(value)
                            }
                        })
                    }
                }
            }
            _ => Err(expr::Error::Type("field is not available on this value")),
        }
    }
    fn quantity(&self) -> Amount {
        self.frame.map_or_else(
            || {
                self.event
                    .amounts(|unit| self.book.precision(unit))
                    .map_or(Amount::Unknown(self.book.base), |amounts| amounts.outgoing)
            },
            |frame| frame.input.amount,
        )
    }
    fn year(&self) -> i32 {
        self.covers().map_or(self.day(), |window| window.0).year()
    }
    fn contextual_name(&self, name: expr::ContextName, text: &str) -> Result<Value, expr::Error> {
        let site = if self.read.is_some() {
            expr::EvaluationSite::Budget
        } else if self
            .frame
            .is_some_and(|frame| frame.phase == ReadPhase::Deadline)
        {
            expr::EvaluationSite::Deadline
        } else {
            self.rule()
                .map_or(expr::EvaluationSite::OrdinarySource, |rule| {
                    expr::EvaluationSite::Law(rule.trigger)
                })
        };
        if name.availability(site) == expr::Availability::Unavailable {
            return Err(expr::Error::Unavailable(text.into()));
        }
        use expr::ContextName::*;
        match name {
            Amount => {
                if self.frame.is_none() && self.event.quantity.is_none() {
                    return Err(expr::Error::Type(
                        "an amount operand cannot read its own unresolved value",
                    ));
                }
                let amount = self.quantity();
                if self.occurrence().is_some() {
                    return Ok(amount
                        .known()
                        .map_or(Value::UnknownAmount(amount.unit()), |q| {
                            self.amount(q.value, q.unit)
                        }));
                }
                let subject = self.declared_subject();
                let unit = self
                    .book
                    .promises
                    .get(subject)
                    .and_then(|contract| contract.loan.as_ref().map(|loan| loan.principal.unit))
                    .or_else(|| {
                        self.book
                            .definitions
                            .get(&subject)
                            .filter(|definition| definition.sort == Sort::Account)
                            .and_then(|_| self.book.property(subject, "holds"))
                            .and_then(|text| self.book.names.get(text))
                            .filter(|unit| self.book.commodities.contains_key(unit))
                    });
                if let Some(unit) = unit {
                    if amount.unit() != unit {
                        return Err(expr::Error::Type(
                            "flow amount differs from its declared commodity",
                        ));
                    }
                    return Ok(amount
                        .known()
                        .map_or(Value::UnknownAmount(unit), |q| self.amount(q.value, unit)));
                }
                Ok(amount
                    .known()
                    .map_or(Value::UnknownAmount(amount.unit()), |q| {
                        Value::dynamic(q, self.book.precision(q.unit) as u8)
                    }))
            }
            Gain => Ok(self
                .frame
                .and_then(|frame| frame.input.gain)
                .map_or(Value::UnknownAmount(self.book.base), |gain| {
                    self.amount(gain, self.book.base)
                })),
            Basis | Proceeds => {
                if text == "basis"
                    && self.realized().is_none()
                    && self.book.is_asset(self.subject())
                {
                    return self.property(self.subject(), text);
                }
                Ok(self.realized().map_or(Value::Empty, |slice| {
                    (if text == "basis" {
                        slice.basis
                    } else {
                        slice.proceeds
                    })
                    .map_or(Value::UnknownAmount(self.book.base), |value| {
                        self.amount(value, self.book.base)
                    })
                }))
            }
            Held => self.realized().map_or(Ok(Value::Empty), |slice| {
                self.event
                    .day
                    .since(slice.held_since)
                    .map(Value::Duration)
                    .ok_or(expr::Error::Arithmetic)
            }),
            Remaining => {
                if self
                    .book
                    .definitions
                    .get(&self.subject())
                    .is_none_or(|definition| definition.sort != Sort::Entity)
                {
                    return Ok(Value::Empty);
                }
                let total = self
                    .run
                    .parcels
                    .live()
                    .filter(|&index| self.run.parcels.tie[index] == self.subject())
                    .try_fold(Money::ZERO, |sum, index| {
                        let position =
                            &self.run.positions[self.run.parcels.position[index] as usize];
                        sum.checked_add(self.run.convert(
                            Quantity::new(self.run.parcels.quantity[index], position.key.unit),
                            self.book.base,
                            self.day(),
                        )?)
                    })
                    .ok_or(expr::Error::Arithmetic)?;
                Ok(self.amount(total, self.book.base))
            }
            Year => Ok(Value::scalar(i64::from(self.year()))),
            Month => Ok(Value::scalar(i64::from(
                self.covers().map_or(self.day(), |window| window.0).month(),
            ))),
            Payee => Ok(if self.event.attribution.payee == Sym(0) {
                Value::Empty
            } else {
                self.receiver(self.event.attribution.payee)
            }),
            Flow => Ok(Value::Flow),
            Description => Ok(if self.event.attribution.description == Sym(0) {
                Value::Empty
            } else {
                Value::Text(self.event.attribution.description)
            }),
            Balance => self.field(self.receiver(self.subject()), "balance"),
            From => Ok(self.actual_endpoint(false)),
            To => Ok(self.actual_endpoint(true)),
            Subject => Ok(
                if self.frame.is_none()
                    && matches!(
                        self.event.action,
                        Action::Transfer | Action::Exchange | Action::Compound(_)
                    )
                {
                    Value::Flow
                } else {
                    self.receiver(self.subject())
                },
            ),
            Owner => Ok(self.receiver(self.owner())),
            Purpose => Ok(Value::Name(self.purpose())),
            Date => Ok(Value::Date(self.day())),
        }
    }
    fn observe_cut(&self, day: Option<Day>) {
        if let Some(read) = self.checking {
            let mut state = read.state.borrow_mut();
            if !state.discovering {
                state.next = state
                    .next
                    .into_iter()
                    .chain(day.filter(|day| *day > self.day()))
                    .min();
            }
        }
    }
    fn observe_name(&self, text: &str, role: expr::NameRole) {
        let Some(read) = self.checking else { return };
        {
            let mut state = read.state.borrow_mut();
            if state.discovering {
                return;
            };
            state.discovering = true;
        }
        let next = self.next_change(text, role, self.day());
        {
            read.state.borrow_mut().discovering = false;
        }
        self.observe_cut(next);
    }
    fn next_residence_change(&self, entity: Sym, after: Day) -> Option<Day> {
        self.book
            .residences
            .iter()
            .filter(|residence| residence.subject == entity)
            .flat_map(|residence| {
                [Some(residence.from), residence.until.add_days(1)]
                    .into_iter()
                    .flatten()
            })
            .filter(|day| *day > after)
            .min()
    }
    fn lexical(&self, text: &str) -> Option<Value> {
        let name = self.book.names.get(text)?;
        crate::watch::Captured::Values(self.locals)
            .lookup(name)
            .or_else(|| self.captured.and_then(|captured| captured.lookup(name)))
    }
    fn next_name_change(&self, text: &str, role: expr::NameRole, after: Day) -> Option<Day> {
        if role == expr::NameRole::Parameter {
            return self
                .book
                .find_parameter(self.scope(), text)
                .ok()
                .flatten()
                .and_then(|parameter| Self::parameter_change(parameter, after));
        }
        if role == expr::NameRole::Residence {
            let receiver = self.next_name_change(text, expr::NameRole::Expression, after);
            let Some(Value::Name(entity) | Value::Subject(entity)) =
                self.lookup(text, expr::NameRole::Expression).ok().flatten()
            else {
                return receiver;
            };
            let residence = self.next_residence_change(entity, after);
            return receiver.into_iter().chain(residence).min();
        }
        if !matches!(role, expr::NameRole::Expression | expr::NameRole::Kind)
            || role.literal(&self.book.names, text).is_some()
        {
            return None;
        }
        let (head, fields) = text
            .split_once('.')
            .map_or((text, None), |(head, fields)| (head, Some(fields)));
        if fields.is_none() {
            if self.lexical(head).is_some() {
                return None;
            }
            if matches!(head, "date" | "day" | "today") {
                return after.add_days(1);
            }
            if head == "month" {
                return after.month_start().add_months(1);
            }
            if head == "year" {
                return Day::ymd(after.year().checked_add(1)?, 1, 1);
            }
            return self.next_property_change(self.subject(), head, after);
        }
        let mut next = if self.lexical(head).is_none() && expr::ContextName::lookup(head).is_none()
        {
            self.next_property_change(self.subject(), head, after)
        } else {
            None
        };
        let Some(mut value) = self.lookup(head, expr::NameRole::Expression).ok().flatten() else {
            return next;
        };
        for field in fields.unwrap().split('.') {
            if let Value::Name(subject) | Value::Subject(subject) = value {
                if let Some(day) = self.next_property_change(subject, field, after) {
                    next = Some(next.map_or(day, |previous: Day| previous.min(day)));
                }
                if field == "age" {
                    next = after.add_days(1).into_iter().chain(next).min();
                }
            }
            value = self.field(value, field).ok()?;
        }
        next
    }
    fn next_property_change(&self, subject: Sym, property: &str, after: Day) -> Option<Day> {
        let (_, until, value) = self
            .book
            .property_segments(subject, property, after, Day::MAX)
            .next()?;
        let boundary = until.add_days(1);
        let nested = match value {
            Some(PropertyRef::Expression(id)) => self
                .book
                .expression(id)
                .program()
                .ok()?
                .next_change(self, after),
            _ => None,
        };
        boundary.into_iter().chain(nested).min()
    }
    fn constant(&self, text: &str, role: expr::NameRole) -> Result<Option<Value>, expr::Error> {
        let name = if role == expr::NameRole::System {
            self.book.system_named(text)
        } else if role == expr::NameRole::Unit {
            self.book.names.get_in(Namespace::Value, text)
        } else {
            self.book
                .constant_name(text, Some(self.day()))
                .map_err(|_| expr::Error::Unknown(text.into()))?
        };
        Ok(name.map(|name| {
            if self.book.commodities.contains_key(&name) {
                Value::unit_value(name, self.book.precision(name) as u8)
            } else {
                Value::Name(name)
            }
        }))
    }
    fn parameter_change(parameter: &Parameter, after: Day) -> Option<Day> {
        parameter.changes().filter(|day| *day > after).min()
    }
    fn parameter(&self, name: &str, args: &[Value]) -> Result<Value, expr::Error> {
        let parameter = self.book.parameter_in(self.scope(), name)?;
        self.parameter_value(parameter, name, args)
    }
    fn parameter_value(
        &self,
        p: &Parameter,
        name: &str,
        args: &[Value],
    ) -> Result<Value, expr::Error> {
        self.observe_cut(Self::parameter_change(p, self.day()));
        let sym = p.name;
        let (day, names) = p
            .shape
            .arguments(args, self.covers().map_or(self.day(), |window| window.0))?;
        let keys: SmallVec<[Sym; 2]> = names
            .iter()
            .map(|value| match value {
                Value::Name(name)
                | Value::Text(name)
                | Value::Subject(name)
                | Value::Unit(name, _) => Ok(*name),
                _ => Err(expr::Error::Type("parameter keys must be names")),
            })
            .collect::<Result<_, _>>()?;
        let (row, value) = p.row_at(day, &keys).ok_or_else(|| {
            use std::fmt::Write;
            // Valid Days are 0001..9999, so YYYY-MM-DD occupies ten bytes.
            let mut key = String::with_capacity(name.len() + 12);
            write!(key, "{name}[{day}]").expect("writing a valid Day into String cannot fail");
            expr::Error::Unknown(key.into_boxed_str())
        })?;
        let value = match value {
            ParameterValue::Schedule(_) => Ok(Value::Schedule {
                parameter: sym,
                row,
            }),
            ParameterValue::Scalar(Term::Value(value)) => Ok(*value),
            ParameterValue::Scalar(Term::Expression(id)) => {
                self.book.expression(*id).evaluate(self)
            }
        }?;
        match p.dimension {
            Some(dimension) if !matches!(value, Value::Schedule { .. }) => {
                value.in_dimension(dimension.map(|unit| (unit, self.book.precision(unit) as u8)))
            }
            _ => Ok(value),
        }
    }
    fn open(&self, args: &[Value]) -> Result<Value, expr::Error> {
        let [Value::Name(code)] = args else {
            return Err(expr::Error::Type("open needs one exact source code"));
        };
        let owner = self.owner();
        let unit = if self
            .book
            .property_at(owner, "currency", self.event.day)
            .is_some()
        {
            match self.property(owner, "currency")? {
                Value::Name(unit) | Value::Subject(unit) | Value::Unit(unit, _)
                    if self.book.commodities.contains_key(&unit) =>
                {
                    unit
                }
                _ => return Err(expr::Error::Type("owner currency must be a commodity")),
            }
        } else {
            self.book.base
        };
        let mut total = Money::ZERO;
        for claim in &self.run.claims {
            if !self.run.claim_codes(self.book, claim).contains(code) {
                continue;
            }
            let quantity = claim.quantity(self.run);
            if quantity.value.is_zero() {
                continue;
            }
            let amount = self
                .book
                .ownership
                .scoped(
                    claim.place(self.run).title(),
                    quantity.value,
                    self.book.precision(quantity.unit),
                    |candidate| candidate == owner,
                )
                .map_err(|_| expr::Error::Arithmetic)?;
            if amount.is_zero() {
                continue;
            }
            let amount = self
                .run
                .convert(Quantity::new(amount, quantity.unit), unit, self.event.day)
                .ok_or(expr::Error::Type(
                    "no price connects an open claim to the owner's currency",
                ))?;
            let amount = Quantity::new(amount, unit)
                .rounded(self.book.precision(unit))
                .value;
            total = total.checked_add(amount).ok_or(expr::Error::Arithmetic)?;
        }
        Ok(self.amount(total, unit))
    }
    fn total(&self, args: &[Value]) -> Result<Value, expr::Error> {
        let plan = expr::Builtin::Total.evaluated(args.first().and_then(|value| {
            if let Value::Name(name) = value {
                Some((*name, self.book.text(*name)))
            } else {
                None
            }
        }));
        let shorthand = plan.shorthand();
        plan.check_arity(args.len())?;
        let kind = match plan
            .argument(expr::Expectation::Kind)
            .and_then(|index| args.get(index))
        {
            None | Some(Value::Zero) => None,
            Some(Value::Name(kind)) if kind.namespace() == Namespace::Kind => Some(*kind),
            _ => return Err(expr::Error::ExpectedKind),
        };
        let target = if shorthand {
            Value::Name(self.read.map_or_else(
                || self.focus().map_or(self.subject(), |focus| focus.purpose),
                |read| read.purpose,
            ))
        } else {
            args.first()
                .copied()
                .unwrap_or(Value::Name(self.read.map_or_else(
                    || self.focus().map_or(self.subject(), |focus| focus.purpose),
                    |read| read.purpose,
                )))
        };
        let window_name = args
            .get(usize::from(!shorthand))
            .and_then(|v| {
                if let Value::Name(s) = v {
                    Some(self.book.text(*s))
                } else {
                    None
                }
            })
            .unwrap_or("ever");
        let anchor = if self.event.period_end
            || self.focus().is_some() && !self.checking.is_some_and(|read| read.full_window)
        {
            self.covers().map_or(self.day(), |window| window.0)
        } else {
            self.day()
        };
        let start = match window_name {
            "month" => anchor.month_start(),
            "year" => anchor.year_start(),
            "week" => anchor.week_start(),
            _ => Day::MIN,
        };
        let boundary = match window_name {
            "month" => start
                .add_months(1)
                .and_then(|day| day.add_days(-1))
                .unwrap_or(Day::MAX),
            "year" => Day::ymd(anchor.year(), 12, 31).unwrap(),
            "week" => start.add_days(6).unwrap_or(Day::MAX),
            _ => Day::MAX,
        };
        let day = if self.read.is_some() || self.checking.is_some_and(|read| read.full_window) {
            boundary
        } else {
            boundary.min(
                self.covers()
                    .filter(|_| self.event.period_end)
                    .map_or(self.day(), |window| window.1),
            )
        };
        let target = if let Value::Name(s) | Value::Subject(s) = target {
            s
        } else {
            self.subject()
        };
        let name = self.book.text(target);
        let policy = args
            .get(plan.argument(expr::Expectation::Recognition).unwrap())
            .map(|value| match value {
                Value::Name(name) => self.book.text(*name).parse(),
                _ => Err("recognition policy must be a name"),
            })
            .transpose()
            .map_err(expr::Error::Type)?
            .unwrap_or_else(|| {
                if self.read.is_some() {
                    crate::recognition::Recognition::AccrualRounded
                } else {
                    crate::recognition::Recognition::default()
                }
            });
        let target = match expr::Builtin::Total
            .evaluated(Some((target, name)))
            .selector()
        {
            expr::Selector::In => kind.map_or_else(
                || purpose::Target::In(self.subject()),
                |kind| purpose::Target::InKind {
                    owner: self.owner(),
                    kind,
                },
            ),
            expr::Selector::Out => kind.map_or_else(
                || purpose::Target::Out(self.subject()),
                |kind| purpose::Target::OutKind {
                    owner: self.owner(),
                    kind,
                },
            ),
            expr::Selector::Gain => purpose::Target::Gain,
            _ => purpose::Target::Purpose {
                owner: self.owner(),
                purpose: target,
            },
        };
        let window = purpose::Window {
            target,
            from: start,
            until: boundary,
            policy,
        };
        if let Some(read) = self
            .checking
            .filter(|read| !read.state.borrow().discovering)
        {
            let reads = read.state;
            let period = match window_name {
                "week" => expr::ReadPeriod::Week,
                "month" => expr::ReadPeriod::Month,
                "year" => expr::ReadPeriod::Year,
                _ => expr::ReadPeriod::Ever,
            };
            if period != expr::ReadPeriod::Ever
                && !reads
                    .borrow()
                    .windows
                    .iter()
                    .any(|read| read.window == window)
            {
                reads
                    .borrow_mut()
                    .windows
                    .push(WindowRead { window, period });
            }
        }
        let sum = self
            .totals
            .map_or_else(
                || {
                    purpose::total(
                        self.book,
                        self.run,
                        purpose::Window {
                            until: day,
                            ..window
                        },
                    )
                },
                |totals| totals.read_through(self.book, self.run, window, day),
            )
            .map_err(|code| match code {
                Code::Inference => expr::Error::UnknownAmount(self.book.base),
                Code::MissingPrice => expr::Error::Type("missing exchange rate in total"),
                Code::InvalidDate => expr::Error::Type("covered period ends before it starts"),
                _ => expr::Error::Arithmetic,
            })?;
        Ok(self.amount(sum, self.book.base))
    }
}
impl<C: axiom_syntax::Control + Copy> Environment for Context<'_, C> {
    fn cancelled(&self) -> bool {
        self.control.cancelled()
    }
    fn next_change(&self, text: &str, role: expr::NameRole, after: Day) -> Option<Day> {
        self.enter().ok()?;
        let next = self.next_name_change(text, role, after);
        self.leave();
        next
    }

    fn residence(
        &self,
        entity: Value,
        systems: &[Sym],
        window: Option<expr::TemporalWindow>,
    ) -> Result<Value, expr::Error> {
        if entity == Value::Empty {
            return Ok(Value::Empty);
        }
        let (Value::Name(entity) | Value::Subject(entity)) = entity else {
            return Err(expr::Error::Type("a residence needs an entity"));
        };
        if !self
            .book
            .definitions
            .get(&entity)
            .is_some_and(|definition| definition.sort == Sort::Entity)
        {
            return Err(expr::Error::Type("a residence needs an entity"));
        }
        self.observe_cut(self.next_residence_change(entity, self.day()));
        let Some(window) = window else {
            return Ok(Value::Bool(self.book.residences.iter().any(|residence| {
                residence.subject == entity
                    && systems.contains(&residence.system)
                    && residence.from <= self.day()
                    && self.day() <= residence.until
            })));
        };
        let anchor = if self.event.period_end {
            self.covers().map_or(self.day(), |window| window.0)
        } else {
            self.day()
        };
        let within = match window {
            expr::TemporalWindow::Month => expr::ReadPeriod::Month.window(anchor),
            expr::TemporalWindow::Year => expr::ReadPeriod::Year.window(anchor),
            expr::TemporalWindow::Ever => {
                let residences = || {
                    self.book.residences.iter().filter(|residence| {
                        residence.subject == entity && systems.contains(&residence.system)
                    })
                };
                let first = residences()
                    .flat_map(|residence| [residence.from, residence.until])
                    .filter(|&day| day != Day::MIN && day != Day::MAX)
                    .chain(self.read_start.filter(|&day| day <= self.day()))
                    .chain(
                        self.run
                            .rates
                            .values()
                            .filter_map(|rates| rates.first().map(|rate| rate.0))
                            .filter(|&day| day <= self.day()),
                    )
                    .min()
                    .unwrap_or(self.day());
                let last = residences()
                    .map(|residence| residence.until)
                    .filter(|&day| day != Day::MAX)
                    .chain([self.day()])
                    .max()
                    .unwrap();
                (first, last)
            }
        };
        Ok(Value::scalar(crate::governance::residence_days(
            self.book, entity, systems, within,
        )))
    }

    fn temporal(
        &self,
        read: expr::TemporalRead<'_, '_>,
        current: Result<Value, expr::Error>,
    ) -> Result<Value, expr::Error> {
        let history = self
            .history
            .ok_or(expr::Error::Type("temporal expressions need a law history"))?;
        let frame = self
            .frame
            .ok_or(expr::Error::Type("temporal expressions need a law"))?;
        let (expression, step) = self
            .expression
            .ok_or(expr::Error::Type("temporal expression has no instruction"))?;
        let site = crate::watch::Site {
            subject: self.subject(),
            owner: self.owner(),
            step,
            expression,
            call: read.call(),
        };
        let column = history.plan.query(site).ok_or(expr::Error::Type(
            "temporal expression has no captured read frame",
        ))?;
        let anchor = if self.event.period_end {
            self.covers().map_or(self.day(), |window| window.0)
        } else {
            self.day()
        };
        crate::watch::aggregate(
            history,
            column,
            frame.asset_part,
            read,
            crate::watch::At {
                anchor,
                day: self.day(),
            },
            current,
            self,
        )
    }

    fn supplied(&self, target: Sym) -> Result<Value, expr::Error> {
        let occurrence = self.occurrence().ok_or(expr::Error::Type(
            "supplied amounts need a contract occurrence",
        ))?;
        let mut sum = Money::ZERO;
        for post in self
            .run
            .postings
            .since(occurrence.supplied.start)
            .take(occurrence.supplied.len())
            .filter(|post| post.to == Place::Account(target))
        {
            let value = self
                .run
                .convert(
                    post.incoming(self.run)
                        .known()
                        .ok_or_else(|| expr::Error::Unavailable("supplied amount".into()))?,
                    self.quantity().unit(),
                    self.day(),
                )
                .ok_or(expr::Error::Type(
                    "supplied amounts need compatible commodities",
                ))?;
            sum = sum.checked_add(value).ok_or(expr::Error::Arithmetic)?;
        }
        Ok(self.amount(sum, self.quantity().unit()))
    }
    fn literal_argument(
        &self,
        callee: expr::Callee<'_>,
        index: usize,
        name: &str,
    ) -> Option<Value> {
        let builtin = callee.target.builtin();
        if let Some(value) = builtin
            .and_then(|function| function.literal_argument(index, name))
            .and_then(|lookup| lookup.get(&self.book.names, name))
        {
            return Some(Value::Name(value));
        }
        if builtin.is_none() {
            return self
                .book
                .parameter_word(self.scope(), callee.name, Some(index), name)
                .map(Value::Name);
        }
        None
    }

    fn enter(&self) -> Result<(), expr::Error> {
        let depth = self.depth.get();
        if depth >= 128 {
            return Err(expr::Error::Depth);
        }
        self.depth.set(depth + 1);
        Ok(())
    }
    fn leave(&self) {
        self.depth.set(self.depth.get().saturating_sub(1));
    }
    fn lookup(&self, text: &str, role: expr::NameRole) -> Result<Option<Value>, expr::Error> {
        if role == expr::NameRole::Kind {
            return Ok(role.literal(&self.book.names, text).map(Value::Name));
        }
        self.observe_name(text, role);
        let purpose = text.starts_with('#');
        let text = text.trim_start_matches('#');
        if purpose {
            return Ok(self
                .book
                .names
                .get_in(Namespace::Purpose, text)
                .map(Value::Name));
        }
        if role != expr::NameRole::Expression {
            return self.constant(text, role);
        }
        if let Some(value) = self.lexical(text) {
            return Ok(Some(value));
        }
        if let Some(name) = expr::ContextName::lookup(text) {
            return self.contextual_name(name, text).map(Some);
        }
        if let Some((head, fields)) = text.split_once('.') {
            let Some(value) = self.lookup(head, expr::NameRole::Expression)? else {
                return Ok(None);
            };
            return fields
                .split('.')
                .try_fold(value, |value, field| self.field(value, field))
                .map(Some);
        }
        if self
            .book
            .property_at(self.subject(), text, self.day())
            .is_some()
        {
            return self.property(self.subject(), text).map(Some);
        }
        let known = self.book.names.get(text);
        if let Some(name) = known {
            let mut counted = self
                .run
                .tally_values(self.owner(), name, self.year())
                .peekable();
            if counted.peek().is_some() {
                let value = counted
                    .try_fold(Money::ZERO, |sum, value| sum.checked_add(*value))
                    .ok_or(expr::Error::Arithmetic)?;
                return Ok(Some(self.amount(value, self.book.base)));
            }
        }
        if let Some(parameter) = self.book.find_parameter(self.scope(), text)? {
            return self.parameter_value(parameter, text, &[]).map(Some);
        }
        self.constant(text, role)
    }

    fn call(&self, callee: expr::Callee<'_>, args: &[Value]) -> Result<Value, expr::Error> {
        let expr::CallTarget::Builtin(function) = callee.target else {
            return self.parameter(callee.name, args);
        };
        use expr::Builtin;
        match function {
            Builtin::Stock => {
                let [
                    Value::Name(account) | Value::Subject(account),
                    Value::Unit(unit, precision),
                ] = args
                else {
                    return Err(expr::Error::Type(
                        "stock needs a declared account and a commodity",
                    ));
                };
                if !self
                    .book
                    .definitions()
                    .get(account)
                    .is_some_and(|definition| definition.sort == Sort::Account)
                {
                    return Err(expr::Error::Type("stock needs a declared account"));
                }
                for posting in &self.run.postings {
                    if self.control.cancelled() {
                        return Err(expr::Error::Cancelled);
                    }
                    if posting.day > self.day() {
                        continue;
                    }
                    if [
                        (posting.from, posting.outgoing(self.run)),
                        (posting.to, posting.incoming(self.run)),
                    ]
                    .into_iter()
                    .any(|(place, amount)| {
                        place.title() == *account
                            && amount.unit() == *unit
                            && amount.known().is_none()
                    }) {
                        return Err(expr::Error::Type("selected stock has an unknown quantity"));
                    }
                }
                let mut quantity = Money::ZERO;
                for holding in self.inventory.holdings(self.book) {
                    if self.control.cancelled() {
                        return Err(expr::Error::Cancelled);
                    }
                    if holding.place.title() == *account && holding.quantity.unit == *unit {
                        quantity = quantity
                            .checked_add(holding.quantity.value)
                            .ok_or(expr::Error::Arithmetic)?;
                    }
                }
                Ok(Value::amount(Quantity::new(quantity, *unit), *precision))
            }
            Builtin::StraightLine => {
                use crate::depreciation::{Convention, StraightLine};
                let [
                    Value::Number(cost, unit, _) | Value::Any(cost, unit, _),
                    Value::Duration(life),
                    Value::Date(service),
                    Value::Name(period),
                    ..,
                ] = args
                else {
                    return Err(expr::Error::Type(
                        "straight-line needs cost, a month life, a service date and a period",
                    ));
                };
                if !matches!(self.book.text(*period), "month" | "year") {
                    return Err(expr::Error::Type(
                        "straight-line period must be month or year",
                    ));
                }
                let convention = if args.get(4).is_some_and(|value| matches!(value, Value::Name(name) if self.book.text(*name) == "mid-month")) {
                    Convention::MidMonth
                } else { Convention::Actual };
                let window = self
                    .event
                    .covers
                    .unwrap_or((self.day().month_start(), self.day()));
                let schedule = StraightLine::new(
                    *cost,
                    *life,
                    *service,
                    convention,
                    self.book.precision(*unit),
                )
                .map_err(|_| expr::Error::Arithmetic)?;
                let amount = schedule
                    .over(
                        window.0,
                        window.1,
                        self.frame.is_some_and(|frame| frame.terminal),
                    )
                    .map_err(|_| expr::Error::Arithmetic)?;
                let value = self.amount(amount, *unit);
                if matches!(args[0], Value::Any(..)) {
                    value.in_dimension(crate::dimension::Dim::Any)
                } else {
                    Ok(value)
                }
            }
            Builtin::Peak | Builtin::Low | Builtin::Days => {
                Err(expr::Error::Type("temporal expressions need a law history"))
            }
            Builtin::Open => self.open(args),
            Builtin::Total => self.total(args),
            Builtin::Tally => {
                let Some(Value::Name(name)) = args.first() else {
                    return Err(expr::Error::Type("tally needs a line name"));
                };
                let year = if let Some(value) = args.get(1) {
                    i32::try_from(value.integer()?).map_err(|_| expr::Error::Arithmetic)?
                } else {
                    self.year()
                };
                let amount = self
                    .run
                    .tally(self.owner(), *name, year)
                    .ok_or(expr::Error::Arithmetic)?;
                Ok(self.amount(amount, self.book.base))
            }
            Builtin::Date => {
                let [year, month, day] = args else {
                    return Err(expr::Error::Syntax("date needs year, month and day"));
                };
                let integer = |value: Value| {
                    i32::try_from(value.integer()?).map_err(|_| expr::Error::Arithmetic)
                };
                let year = integer(*year)?;
                let month = u8::try_from(integer(*month)?)
                    .map_err(|_| expr::Error::Type("invalid month"))?;
                let day =
                    u8::try_from(integer(*day)?).map_err(|_| expr::Error::Type("invalid day"))?;
                Day::ymd(year, month, day)
                    .map(Value::Date)
                    .ok_or(expr::Error::Type("invalid calendar date"))
            }
            Builtin::Min | Builtin::Max => {
                let mut out = *args
                    .first()
                    .ok_or(expr::Error::Syntax("min/max needs arguments"))?;
                expr::Fact::value(out).ordered()?;
                for &arg in &args[1..] {
                    out = expr::minimum(out, arg, function == Builtin::Max, self)?;
                }
                Ok(out)
            }
            Builtin::Abs | Builtin::Floor | Builtin::Ceil => {
                let arg = *args
                    .first()
                    .ok_or(expr::Error::Syntax("function needs one argument"))?;
                match function {
                    Builtin::Abs => arg.abs(),
                    Builtin::Floor => arg.floor(),
                    _ => arg.ceil(),
                }
            }
            Builtin::Value => {
                let n = *args
                    .first()
                    .ok_or(expr::Error::Syntax("value needs an amount"))?;
                let Some(Value::Unit(unit, _)) = args.get(1) else {
                    return Err(expr::Error::Type("value needs a target unit"));
                };
                let value = if matches!(n, Value::Zero | Value::Empty)
                    || matches!(n,Value::Scalar(value) if value.is_zero())
                {
                    Money::ZERO
                } else {
                    self.run
                        .convert(Quantity::new(n.money()?, n.unit()), *unit, self.day())
                        .ok_or(expr::Error::Type("no price connects these units"))?
                };
                self.amount(value, *unit).quantized()
            }
            Builtin::Progressive => {
                let Some(Value::Schedule { parameter, row }) = args.first() else {
                    return Err(expr::Error::Type("progressive needs a parameter table"));
                };
                let amount = *args
                    .get(1)
                    .ok_or(expr::Error::Syntax("progressive needs an amount"))?;
                let schedule = self
                    .book
                    .parameters
                    .get(parameter)
                    .and_then(|parameter| parameter.rows.get(*row as usize))
                    .and_then(|row| match row {
                        ParameterValue::Schedule(schedule) => Some(schedule),
                        _ => None,
                    })
                    .ok_or(expr::Error::Type("invalid schedule row"))?;
                let income = if matches!(amount, Value::Zero)
                    || matches!(amount,Value::Scalar(value) if value.is_zero())
                {
                    Money::ZERO
                } else {
                    self.run
                        .convert(
                            Quantity::new(amount.money()?, amount.unit()),
                            schedule.unit(),
                            self.day(),
                        )
                        .ok_or(expr::Error::Type(
                            "no price connects income to schedule commodity",
                        ))?
                };
                let tax = schedule.tax(income).ok_or(expr::Error::Arithmetic)?;
                Ok(self.amount(tax.value, tax.unit))
            }
        }
    }
    fn symbol_name(&self, symbol: Sym) -> Option<&str> {
        Some(self.book.text(symbol))
    }
    fn symbol(&self, text: &str) -> Option<Sym> {
        self.book.bound_name(text, Some(self.day())).ok().flatten()
    }
    fn matches(&self, value: Value, pattern: Value) -> Result<bool, expr::Error> {
        if let (Value::Place(place), Value::Place(root)) = (value, pattern) {
            return Ok(place == root);
        }
        if let (Value::Place(place), Value::Name(pattern) | Value::Subject(pattern)) =
            (value, pattern)
        {
            return Ok(match place {
                Place::Claim { party, .. } => self.is_a(party, pattern),
                Place::Account(account) => self.is_a(account, pattern),
            });
        }
        if let (Value::Flow, Value::Name(code)) = (value, pattern)
            && self.book.text(code).starts_with('^')
        {
            return Ok(self.event.codes.contains(&code)
                || self
                    .run
                    .source_codes(self.book, self.event.source.reference())
                    .contains(&code));
        }
        expr::matches(value, pattern, self)
    }
    fn is_a(&self, name: Sym, kind: Sym) -> bool {
        self.book.is_a(name, self.book.text(kind)) || self.book.contains(kind, name, self.day())
    }
}

fn task_order(task: &RuleTask) -> std::cmp::Reverse<(usize, Sym, Option<Place>)> {
    match task {
        RuleTask::Law(frame) => std::cmp::Reverse((
            frame.binding.rule,
            frame.binding.subject,
            frame.input.watched(),
        )),
        RuleTask::Post { .. } | RuleTask::Flush => unreachable!("only law bindings are sorted"),
    }
}
fn sort_tasks(tasks: &mut [RuleTask]) {
    tasks.sort_unstable_by_key(task_order);
}

fn binding_owner(book: &Book, event: &Event, subject: Sym) -> Sym {
    if book
        .definitions
        .get(&subject)
        .is_some_and(|definition| definition.sort == Sort::Entity)
    {
        subject
    } else if subject != Sym(0) && book.owned(subject) {
        book.owner(subject)
    } else if event.attribution.owner != Sym(0) {
        event.attribution.owner
    } else {
        book.owner(subject)
    }
}

struct InputContext<'a, 'b, C: axiom_syntax::Control + Copy = axiom_syntax::Never> {
    inner: Context<'a, C>,
    bindings: &'a [InputBinding],
    reading: OccurrenceReading<'b>,
}
impl<C: axiom_syntax::Control + Copy> Environment for InputContext<'_, '_, C> {
    fn cancelled(&self) -> bool {
        self.inner.cancelled()
    }
    fn bound(&self, node: u32) -> Option<Result<Value, expr::Error>> {
        let i = self.bindings.binary_search_by_key(&node, |b| b.node).ok()?;
        let binding = self.bindings[i];
        Some(
            match self
                .reading
                .values
                .binary_search_by_key(&binding.input, |v| v.input)
            {
                Ok(i) => {
                    let q = self.reading.values[i].quantity;
                    Ok(match binding.access {
                        InputAccess::Amount => {
                            Value::amount(q, self.inner.book.precision(q.unit) as u8)
                        }
                        InputAccess::Unit => {
                            Value::Unit(q.unit, self.inner.book.precision(q.unit) as u8)
                        }
                    })
                }
                Err(_) => {
                    let mut omitted = self.reading.omitted.borrow_mut();
                    if !omitted.contains(&binding.input) {
                        omitted.push(binding.input);
                    }
                    Err(expr::Error::MissingInput(binding.input))
                }
            },
        )
    }
    fn lookup(&self, text: &str, role: expr::NameRole) -> Result<Option<Value>, expr::Error> {
        self.inner.lookup(text, role)
    }
    fn call(&self, callee: expr::Callee<'_>, args: &[Value]) -> Result<Value, expr::Error> {
        self.inner.call(callee, args)
    }
    fn symbol_name(&self, symbol: Sym) -> Option<&str> {
        self.inner.symbol_name(symbol)
    }
    fn symbol(&self, text: &str) -> Option<Sym> {
        self.inner.symbol(text)
    }
    fn is_a(&self, name: Sym, kind: Sym) -> bool {
        self.inner.is_a(name, kind)
    }
    fn matches(&self, value: Value, pattern: Value) -> Result<bool, expr::Error> {
        self.inner.matches(value, pattern)
    }
    fn supplied(&self, account: Sym) -> Result<Value, expr::Error> {
        self.inner.supplied(account)
    }
    fn program(&self, text: &str) -> Option<&expr::Program> {
        self.inner.program(text)
    }
    fn literal_argument(
        &self,
        callee: expr::Callee<'_>,
        index: usize,
        name: &str,
    ) -> Option<Value> {
        self.inner.literal_argument(callee, index, name)
    }
    fn enter(&self) -> Result<(), expr::Error> {
        self.inner.enter()
    }
    fn leave(&self) {
        self.inner.leave()
    }
}

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    fn temporal_origin(&self) -> Option<Day> {
        self.selected
            .iter()
            .next()
            .map(|event| event.day)
            .into_iter()
            .chain(self.state.run.observation_start(self.book))
            .chain(
                self.state
                    .memory
                    .changes
                    .first()
                    .map(|change| change.step.day),
            )
            .chain(self.state.memory.agenda.observation_start)
            .min()
    }
    /// Borrow the same AST roots and financial state used by actual law calls.
    /// Only actual Let outcomes are retained; initializers are never replayed.
    pub(super) fn sample_watches(&self, day: Day) {
        self.sample_watches_read(day, None, &self.state.memory.undo);
    }
    fn sample_watches_read(&self, day: Day, before: Option<&inventory::Before>, undo: &[Undo]) {
        let Some(history) = &self.state.memory.watches else {
            return;
        };
        self.watch_frames(day, before, undo, |column, part, read, context| {
            let value = read.evaluate(context);
            history
                .state
                .lock()
                .unwrap()
                .record(column, part, day, value);
        });
        let mut state = history.state.lock().unwrap();
        state.through = Some(state.through.map_or(day, |previous| previous.max(day)));
    }
    fn next_watch_change(&self, after: Day) -> Option<Day> {
        let mut next = None;
        self.watch_frames(
            after,
            None,
            &self.state.memory.undo,
            |_, _, read, context| {
                if let Some(day) = read.next_change(context, after) {
                    next = Some(next.map_or(day, |previous: Day| previous.min(day)));
                }
            },
        );
        next
    }
    fn watch_frames(
        &self,
        day: Day,
        before: Option<&inventory::Before>,
        undo: &[Undo],
        mut visit: impl FnMut(usize, Option<usize>, expr::TemporalRead<'_, '_>, &Context<'_, C>),
    ) {
        let Some(history) = &self.state.memory.watches else {
            return;
        };
        for (column, query) in history.plan.queries.iter().enumerate() {
            if self.control.cancelled() {
                return;
            }
            let site = query.site;
            let Ok(program) = self.book.expression(site.expression).program() else {
                continue;
            };
            let Some(read) = program.temporal_read(site.call) else {
                continue;
            };
            let binding = history.plan.binding(self.book, column);
            let mut event = calendar::occasion(self.book, binding, (day, day), day);
            event.attribution.owner = site.owner;
            let input = Occasion {
                at: OccasionAt::Other,
                event: 0,
                anchor: event.anchor,
                gain: Some(Money::ZERO),
                realized: None,
                amount: Amount::Known(Quantity::new(Money::ZERO, self.book.base)),
                depth: 0,
            };
            let mut frame = RuleFrame::new(binding, input, None);
            let mut sample = |part: Option<usize>| {
                frame.asset_part = part;
                let mut context = Context::new(
                    self.book,
                    &self.state.run,
                    self.state.memory.purpose.as_ref(),
                    &event,
                    &frame,
                    &[],
                    part.map(|index| &self.state.run.asset_parts[index]),
                )
                .controlled(self.control)
                .origin(self.temporal_origin())
                .history(Some(history), Some(site.expression), site.step)
                .inventory(inventory::Read {
                    run: &self.state.run,
                    undo,
                    before,
                });
                context.historical_owner = Some(site.owner);
                context.captured = Some(crate::watch::Captured::History {
                    history,
                    locals: &history.plan.locals[query.locals.clone()],
                    part,
                });
                visit(column, part, read, &context);
            };
            if self.book.is_asset(site.subject) {
                for (index, _) in self
                    .state
                    .run
                    .asset_parts
                    .iter()
                    .enumerate()
                    .filter(|(_, part)| part.asset == site.subject && part.recorded <= day)
                {
                    if self.control.cancelled() {
                        return;
                    }
                    sample(Some(index));
                }
            } else {
                sample(None);
            }
        }
    }

    pub(super) fn sample_watches_through(&self, through: Day) {
        let Some(history) = &self.state.memory.watches else {
            return;
        };
        let previous = history.state.lock().unwrap().through;
        let mut cursor = previous.unwrap_or_else(|| {
            history
                .plan
                .start
                .filter(|&day| day <= through)
                .unwrap_or(through)
        });
        if cursor > through {
            return;
        }
        if previous.is_none() {
            self.sample_watches(cursor);
        }
        loop {
            if self.control.cancelled() {
                return;
            }
            let clock = history.plan.clocks.next(cursor);
            let date = history.plan.dates.iter().copied().find(|&day| day > cursor);
            let next = clock
                .into_iter()
                .chain(date)
                .chain(self.next_watch_change(cursor))
                .min();
            let Some(day) = next.filter(|&day| day <= through) else {
                break;
            };
            self.sample_watches(day);
            cursor = day;
        }
        self.sample_watches(through);
    }
}

#[cfg(test)]
mod subscription_phase_tests {
    use super::*;
    #[test]
    fn no_fact_open_prefix_samples_dynamic_cuts_before_trial_and_pending_closing() {
        let source = include_str!(
            "../../tests/fixtures/watch-subscriptions/captured-switch-property/axiom.ax"
        )
        .replace("2026-02-01", "2026-01-10")
        .replace("2026-02-28", "2026-01-20")
        .replace("2026-04-01 vendor -> checking 1 USD\n", "")
        .replace(
            "opening 2026-01-01",
            "  law close\n    each month\n    count tally(observed) as closed\nopening 2026-01-01",
        );
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        let at = Day::ymd(2026, 1, 31).unwrap();
        let start = Day::ymd(2026, 1, 2).unwrap();
        let (mut fold, _) = prepare_controlled(
            &book,
            crate::ledger::EventSelection::all(&book),
            at,
            &[],
            Some(start),
            true,
            axiom_syntax::Never,
        );
        fold.advance_open(book.events.iter(), start, true, true, None);
        fold.advance_open(std::iter::empty::<&Event>(), at, true, true, None);
        let mark = fold.checkpoint();
        assert_eq!(
            fold.state
                .memory
                .watches
                .as_ref()
                .unwrap()
                .state
                .lock()
                .unwrap()
                .through,
            Some(start)
        );
        for quantity in [1, 20, 1] {
            let mut trial = book.events[1].clone();
            trial.day = at;
            trial.quantity.as_mut().unwrap().value = Money::from(quantity);
            trial.source = SourceUse::Unspecified;
            trial.anchor.0[0] ^= 1;
            let full = evaluate_events(&book, at, std::slice::from_ref(&trial), true);
            fold.advance(std::iter::once(&trial), at, true, true);
            assert!(
                !fold.state.run.has_errors(),
                "{:?}",
                fold.state.run.diagnostics
            );
            for name in ["observed", "closed"] {
                let name = book.names.get(name).unwrap();
                assert_eq!(fold.state.run.counted(name, 2026), Some(Money::from(400)));
                assert_eq!(fold.state.run.counted(name, 2026), full.counted(name, 2026));
            }
            let observed = book.names.get("observed").unwrap();
            let amounts: Vec<_> = fold
                .state
                .run
                .effects
                .iter()
                .filter(|effect| effect.purpose == observed)
                .map(|effect| effect.quantity.value)
                .collect();
            assert_eq!(amounts, vec![Money::from(100), Money::from(300)]);
            fold.rollback(mark);
            assert_eq!(
                fold.state
                    .memory
                    .watches
                    .as_ref()
                    .unwrap()
                    .state
                    .lock()
                    .unwrap()
                    .through,
                Some(start)
            );
        }
    }
}

#[cfg(test)]
mod kind_argument_tests {
    use super::*;
    #[test]
    fn value_checks_target_before_unknown_money_without_a_blanket_argument_guard() {
        let book = crate::compile(vec![Source::new(
            "priority.ax",
            "account checking\n2026-01-01 checking <- client 1 USD\n",
        )]);
        let run = evaluate(&book, "2026-01-31".parse().unwrap());
        let context = Context::at(&book, &run, None, book.events.last().unwrap());
        let unknown = Value::UnknownAmount(book.base);
        let callee = expr::Callee {
            name: "value",
            target: expr::CallTarget::Builtin(expr::Builtin::Value),
        };
        assert_eq!(
            expr::Environment::call(&context, callee, &[unknown, Value::scalar(1)]),
            Err(expr::Error::Type("value needs a target unit"))
        );
        assert_eq!(
            expr::Environment::call(
                &context,
                callee,
                &[unknown, Value::unit_value(book.base, 2)]
            ),
            Err(expr::Error::UnknownAmount(book.base))
        );
    }
    #[test]
    fn absent_historical_or_numeric_knowledge_cannot_select_an_unfiltered_total() {
        let book = crate::compile(vec![Source::new(
            "kinds.ax",
            "account checking\n  law inspect\n    on in\n    count total(in, month) as seen\n2026-01-01 checking <- client 10 USD\n",
        )]);
        let run = evaluate(&book, "2026-01-31".parse().unwrap());
        let context = Context::at(&book, &run, None, book.events.last().unwrap());
        let prefix = [
            Value::Name(book.names.get("in").unwrap()),
            Value::Name(book.names.get("month").unwrap()),
        ];
        for invalid in [Value::Empty, Value::UnknownAmount(book.base)] {
            assert_eq!(
                context.total(&[prefix[0], prefix[1], invalid]),
                Err(expr::Error::ExpectedKind)
            );
        }
        assert_eq!(
            context.total(&[prefix[0], prefix[1], Value::Zero]),
            context.total(&prefix)
        );
    }
}

#[cfg(test)]
mod budget_carry_tests {
    use super::*;

    #[test]
    fn closed_kind_allowances_keep_unknown_support_beyond_a_cached_month() {
        for (direction, february) in [
            ("out", Err(Code::Inference)),
            ("in", Ok((Money::ZERO, Money::from(202)))),
        ] {
            let book = book(&format!(
                "base USD\naccount checking : bank\naccount euros : bank\npurpose planned : spending\nbudget planned (100 USD + 10% of total({direction}, month, bank)) monthly carries\n2026-01-01 EUR = 2 USD\nopening 2026-01-01\n  checking 100 USD\n2026-01-05 checking ? USD -> euros 10 EUR for 2026-02\n"
            ));
            assert!(book.budgets[0].recurrence.is_some());
            let slow_book = ordered(&book);
            let totals = purpose::Totals::default();
            let owner = book.names.get("me").unwrap();
            for (date, expected) in [
                ("2026-01-31", Ok((Money::ZERO, Money::from(100)))),
                ("2026-02-28", february),
                ("2026-01-31", Ok((Money::ZERO, Money::from(100)))),
            ] {
                let on = day(date);
                let run = crate::evaluate(&book, on);
                let actual = read(&book, &run, &totals, owner, on);
                assert_eq!(actual, expected, "{direction} on {date}");
                assert_eq!(
                    actual,
                    read(&slow_book, &run, &purpose::Totals::default(), owner, on)
                );
                totals.commit();
            }
        }
    }

    fn day(text: &str) -> Day {
        text.parse().unwrap()
    }
    fn book(source: &str) -> Book {
        let book = crate::compile(vec![Source::new("carry.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        book
    }
    fn read(
        book: &Book,
        run: &Run,
        totals: &purpose::Totals,
        owner: Sym,
        on: Day,
    ) -> Result<(Money, Money), Code> {
        let budget = &book.budgets[0];
        let event = Event::at(on, owner, Action::Keep, budget.location, budget.anchor);
        Context::at(book, run, Some(totals), &event)
            .budget_read(0, owner, run.observation_start(book), on)
            .map(|read| (read.counted.value, read.limit.value))
            .map_err(|error| error.code)
    }
    fn ordered(book: &Book) -> Book {
        let mut book = book.clone();
        for budget in &mut book.budgets {
            budget.recurrence = None;
        }
        book
    }

    #[test]
    fn budget_carry_closure_keeps_unbounded_live_and_cyclic_dependencies_ordered() {
        for (allowance, parameters, closed) in [
            ("100 USD", "", true),
            ("10% of #earnings", "", true),
            ("(10% of total(in, month))", "", true),
            ("(10% of total(in, year))", "", true),
            (
                "(quota[year])",
                "param quota\n  2026 (10% of total(in, month))\n",
                true,
            ),
            (
                "(quota[year])",
                "param quota\n  2026 (quota[year])\n",
                false,
            ),
            ("(10% of total(in, ever))", "", false),
            ("(tally(observed))", "", false),
            ("(self.balance)", "", false),
            ("(open(^invoice))", "", false),
            ("(peak(1 USD, month))", "", false),
        ] {
            let source = format!(
                "base USD\npurpose planned : spending\npurpose earnings : income\n{parameters}budget planned {allowance} monthly carries\naccount checking\n2026-01-01 checking <- employer 100 USD\n"
            );
            let book = book(&source);
            assert_eq!(
                book.budgets[0].recurrence.is_some(),
                closed,
                "{allowance}, {parameters}"
            );
        }
    }

    #[test]
    fn budget_carry_recurrence_borrows_historical_prefixes_and_captures_each_owner() {
        let mut source = "base USD\nentity me : person\nentity jordan : person\naccount checking\naccount joint\n  owner jordan\npurpose planned : spending\nparam quota\n  2024 50 USD\n  2025 100 USD\n  2026 150 USD\nbudget planned (quota[year] + 10% of total(in, month)) monthly carries\n".to_owned();
        let first = day("2024-01-01");
        for month in 0..36 {
            let on = first.add_months(month).unwrap();
            source.push_str(&format!(
                "{on} checking <- employer 1000 USD\n{on} joint <- employer 500 USD\n{} checking -> merchant 50 USD #planned\n{} joint -> merchant 25 USD #planned\n",
                on.add_days(2).unwrap(), on.add_days(2).unwrap(),
            ));
        }
        let book = book(&source);
        assert!(book.budgets[0].recurrence.is_some());
        let ordered = ordered(&book);
        let run = crate::evaluate(&book, day("2026-12-31"));
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let fast = purpose::Totals::default();
        let slow = purpose::Totals::default();
        for month in 0..36 {
            let first = first.add_months(month).unwrap();
            let last = first.add_months(1).unwrap().add_days(-1).unwrap();
            for on in [first.add_days(5).unwrap(), last] {
                for name in ["me", "jordan"] {
                    let owner = book.names.get(name).unwrap();
                    assert_eq!(
                        read(&book, &run, &fast, owner, on),
                        read(&ordered, &run, &slow, owner, on)
                    );
                }
                fast.commit();
                slow.commit();
            }
        }
        let me = book.names.get("me").unwrap();
        let jordan = book.names.get("jordan").unwrap();
        assert_eq!(
            read(&book, &run, &fast, me, day("2026-12-31")),
            Ok((Money::from(1800), Money::from(7200)))
        );
        assert_eq!(
            read(&book, &run, &fast, jordan, day("2026-12-31")),
            Ok((Money::from(900), Money::from(5400)))
        );
        for on in [
            day("2024-02-15"),
            day("2025-01-31"),
            day("2024-01-05"),
            day("2026-12-31"),
        ] {
            assert_eq!(
                read(&book, &run, &fast, me, on),
                read(&ordered, &run, &slow, me, on)
            );
        }
        eprintln!(
            "carry-work owners=2 months=36 fast_evaluations={} ordered_evaluations={}",
            fast.evaluations(),
            slow.evaluations()
        );
        assert!(fast.evaluations() * 8 < slow.evaluations());
    }

    #[test]
    fn budget_carry_dependency_reach_revisits_years_and_late_covered_income() {
        for (window, expected) in [("month", [10, 30, 70]), ("year", [10, 60, 210])] {
            let source = format!(
                "base USD\naccount checking\npurpose planned : spending\nbudget planned (10% of total(in, {window})) monthly carries\n2026-01-01 checking <- employer 100 USD\n2026-01-02 checking -> merchant 1 USD #planned\n2026-02-01 checking <- employer 200 USD\n2026-02-02 checking -> merchant 1 USD #planned\n2026-03-10 checking <- employer 400 USD for 2026-01\n"
            );
            let book = book(&source);
            let ordered = ordered(&book);
            let owner = book.names.get("me").unwrap();
            let fast = purpose::Totals::default();
            for (date, allowance) in ["2026-01-31", "2026-02-28", "2026-03-31"]
                .into_iter()
                .zip(expected)
            {
                let on = day(date);
                let run = crate::evaluate(&book, on);
                let actual = read(&book, &run, &fast, owner, on);
                assert_eq!(
                    actual,
                    read(&ordered, &run, &purpose::Totals::default(), owner, on)
                );
                assert_eq!(
                    actual.unwrap().1,
                    Money::from(allowance),
                    "{window} on {date}"
                );
                fast.commit();
            }
            let run = crate::evaluate(&book, day("2026-03-31"));
            assert_eq!(
                read(&book, &run, &fast, owner, day("2026-01-31")),
                read(
                    &ordered,
                    &run,
                    &purpose::Totals::default(),
                    owner,
                    day("2026-01-31")
                )
            );
        }
    }

    #[test]
    fn budget_carry_foreign_allowance_rewinds_with_quotes_and_sealed_branches() {
        let book = book(
            "base USD\naccount checking\npurpose planned : spending\nbudget planned 100 EUR monthly carries\n2026-01-01 EUR = 1 USD\n2026-01-01 checking <- employer 1000 USD\n2026-01-02 checking -> merchant 1 USD #planned\n2026-02-02 checking -> merchant 1 USD #planned\n",
        );
        let mut run = crate::evaluate(&book, day("2026-02-28"));
        let owner = book.names.get("me").unwrap();
        let totals = purpose::Totals::default();
        assert_eq!(
            read(&book, &run, &totals, owner, day("2026-02-28")),
            Ok((Money::from(2), Money::from(200)))
        );
        totals.seal();
        let worker = totals.clone();
        let rates = run.rates.clone();
        let eur = book.names.get("EUR").unwrap();
        for _ in 0..12 {
            let mark = worker.mark();
            run.rates.insert(
                (eur, book.base),
                vec![(day("2026-01-01"), Money::from(2), Anchor::default())],
            );
            worker.invalidate(day("2026-01-01"));
            assert_eq!(
                read(&book, &run, &worker, owner, day("2026-02-28")),
                Ok((Money::from(2), Money::from(400)))
            );
            worker.rollback(mark);
            run.rates = rates.clone();
            assert_eq!(
                read(&book, &run, &worker, owner, day("2026-02-28")),
                Ok((Money::from(2), Money::from(200)))
            );
            assert_eq!(
                read(&book, &run, &totals, owner, day("2026-02-28")),
                Ok((Money::from(2), Money::from(200)))
            );
        }
    }

    #[test]
    fn budget_carry_parameter_rows_keep_the_allowance_source_scope() {
        let book = crate::compile(vec![
            Source::new(
                "book.ax",
                "use a\nbase USD\nparam quota\n  2026 15 USD\naccount checking\n2026-01-01 checking <- employer 1000 USD\n2026-01-02 checking -> merchant 1 USD #planned\n",
            ),
            Source::new(
                "systems/a.ax",
                "system a\nparam quota\n  2026 100 USD\npurpose planned : spending\nbudget planned (quota[year]) monthly carries\n",
            ),
        ]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        assert!(book.budgets[0].recurrence.is_some());
        let run = crate::evaluate(&book, day("2026-02-28"));
        let owner = book.names.get("me").unwrap();
        let totals = purpose::Totals::default();
        assert_eq!(
            read(&book, &run, &totals, owner, day("2026-01-31")),
            Ok((Money::from(1), Money::from(100)))
        );
        assert_eq!(
            read(&book, &run, &totals, owner, day("2026-02-28")),
            Ok((Money::from(1), Money::from(200)))
        );
    }

    #[test]
    fn budget_carry_can_reuse_the_last_calendar_segment() {
        let book = book(
            "base USD\naccount checking\npurpose planned : spending\nbudget planned 100 USD yearly carries\n9999-01-01 checking <- employer 1000 USD\n9999-01-02 checking -> merchant 1 USD #planned\n",
        );
        let run = crate::evaluate(&book, day("9999-01-02"));
        let owner = book.names.get("me").unwrap();
        let totals = purpose::Totals::default();
        for _ in 0..3 {
            assert_eq!(
                read(&book, &run, &totals, owner, Day::MAX),
                Ok((Money::from(1), Money::from(100)))
            );
        }
    }

    #[test]
    fn budget_carry_prefix_preserves_ordered_overflow() {
        let book = book(&format!(
            "base USD\naccount checking\npurpose planned : spending\nbudget planned {} USD monthly carries\n2026-01-01 checking <- employer 100 USD\n",
            Money::MAX
        ));
        let run = crate::evaluate(&book, day("2026-02-28"));
        let owner = book.names.get("me").unwrap();
        let totals = purpose::Totals::default();
        assert_eq!(
            read(&book, &run, &totals, owner, day("2026-01-31"))
                .unwrap()
                .1,
            Money::MAX
        );
        assert_eq!(
            read(&book, &run, &totals, owner, day("2026-02-28")),
            Err(Code::Overflow)
        );
        assert_eq!(
            read(
                &ordered(&book),
                &run,
                &purpose::Totals::default(),
                owner,
                day("2026-02-28")
            ),
            Err(Code::Overflow)
        );
    }
}
