//! Only expressions that inspect time retain values. The financial fold stays
//! authoritative; this tape stores evaluated values and captured local bindings.
use crate::{
    expr::{self, NameRole, NameUseKind, Value},
    governance::Binding,
    journal::Journal,
    *,
};
use smallvec::SmallVec;
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroUsize,
    ops::Range,
};

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Clocks {
    pub daily: bool,
    pub monthly: bool,
    pub yearly: bool,
}
impl Clocks {
    fn merge(&mut self, other: Self) {
        self.daily |= other.daily;
        self.monthly |= other.monthly;
        self.yearly |= other.yearly;
    }
    pub fn next(self, after: Day) -> Option<Day> {
        if self.daily {
            return after.add_days(1);
        }
        if self.monthly {
            return after.month_start().add_months(1);
        }
        self.yearly
            .then(|| Day::ymd(after.year().checked_add(1)?, 1, 1))
            .flatten()
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Site {
    pub subject: Sym,
    pub owner: Sym,
    pub step: RuleStepId,
    pub expression: ExprId,
    pub call: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Local {
    pub subject: Sym,
    pub owner: Sym,
    pub step: RuleStepId,
}
#[derive(Clone, Debug)]
pub(crate) struct Query {
    pub site: Site,
    pub locals: Range<usize>,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct LocalUse {
    pub name: Sym,
    pub column: usize,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Plan {
    pub queries: Vec<Query>,
    pub captures: Vec<Local>,
    pub locals: Vec<LocalUse>,
    pub clocks: Clocks,
    pub dates: Vec<Day>,
    pub start: Option<Day>,
}
impl Plan {
    pub fn columns(&self) -> usize {
        self.queries.len() + self.captures.len()
    }
    pub fn compile(selected: crate::ledger::EventSelection<'_>) -> Self {
        let book = selected.book();
        let mut templates = Vec::new();
        for (rule, law) in book.rules.iter().enumerate() {
            if !law
                .steps(book)
                .iter()
                .flat_map(|instruction| instruction.kind.expressions())
                .any(|id| {
                    book.expression(id).program().is_ok_and(|program| {
                        program
                            .temporal_reads()
                            .any(expr::TemporalRead::requires_history)
                    })
                })
            {
                continue;
            }
            let mut locals: Vec<(Sym, RuleStepId)> = Vec::new();
            for (offset, instruction) in law.steps(book).iter().enumerate() {
                let step = law.step_id(offset).unwrap();
                for expression in instruction.kind.expressions() {
                    let Ok(program) = book.expression(expression).program() else {
                        continue;
                    };
                    for read in program
                        .temporal_reads()
                        .filter(|read| read.requires_history())
                    {
                        let clocks = Clocks {
                            daily: program
                                .temporal_reads()
                                .any(|nested| nested.function() == expr::TemporalFunction::Days),
                            ..Clocks::default()
                        };
                        templates.push((
                            rule,
                            step,
                            expression,
                            read.call(),
                            locals.clone(),
                            clocks,
                        ));
                    }
                }
                if let Instruction::Let { name, .. } = instruction.kind {
                    locals.push((name, step));
                }
            }
        }
        if templates.is_empty() {
            return Self::default();
        }
        let mut instances = BTreeSet::new();
        for binding in book
            .governance
            .places
            .values()
            .chain(book.governance.owners.values())
            .chain(book.governance.contracts.values())
            .flatten()
            .chain(&book.governance.timed)
        {
            if !templates.iter().any(|template| template.0 == binding.rule) {
                continue;
            }
            if binding.subject == Sym(0) {
                for owner in book
                    .owners
                    .iter()
                    .copied()
                    .chain(book.names.get_in(Namespace::Value, "me"))
                {
                    instances.insert((binding.rule, owner, owner));
                    for day in selected
                        .iter()
                        .map(|event| event.day)
                        .chain(book.residences.iter().map(|residence| residence.from))
                        .chain([Day::MIN])
                    {
                        instances.insert((
                            binding.rule,
                            book.governance.household(owner, day),
                            owner,
                        ));
                    }
                }
            } else {
                let owner = if book
                    .definitions
                    .get(&binding.subject)
                    .is_some_and(|d| d.sort == Sort::Entity)
                {
                    binding.subject
                } else {
                    book.owner(binding.subject)
                };
                instances.insert((binding.rule, binding.subject, owner));
            }
        }
        let mut plan = Self::default();
        plan.dates.extend(
            selected
                .iter()
                .filter(|event| event.action == Action::Price)
                .map(|event| event.day),
        );
        let mut root_locals = Vec::new();
        for (rule, subject, owner) in instances {
            for (_, step, expression, call, locals, clocks) in
                templates.iter().filter(|template| template.0 == rule)
            {
                plan.clocks.merge(*clocks);
                let local_start = root_locals.len();
                let mut captured = SmallVec::<[(Sym, RuleStepId); 4]>::new();
                if let Ok(program) = book.expression(*expression).program() {
                    let read = program.temporal_read(*call).unwrap();
                    Dependencies {
                        book,
                        subject,
                        owner,
                        scope: book.rules[rule].scope,
                        available: locals,
                        captured: &mut captured,
                        dates: &mut plan.dates,
                        clocks: &mut plan.clocks,
                        seen: BTreeSet::new(),
                        dynamic: false,
                    }
                    .collect(&program, Some(read.root()));
                }
                captured.sort_unstable_by_key(|entry| entry.1);
                for (name, declaration) in captured {
                    let local = Local {
                        subject,
                        owner,
                        step: declaration,
                    };
                    plan.captures.push(local);
                    root_locals.push((name, local));
                }
                plan.dates.extend(
                    book.residences
                        .iter()
                        .filter(|residence| {
                            residence.subject == subject || residence.subject == owner
                        })
                        .flat_map(|residence| {
                            [Some(residence.from), residence.until.add_days(1)]
                                .into_iter()
                                .flatten()
                        }),
                );
                plan.queries.push(Query {
                    site: Site {
                        subject,
                        owner,
                        step: *step,
                        expression: *expression,
                        call: *call,
                    },
                    locals: local_start..root_locals.len(),
                });
            }
        }
        plan.dates.retain(|&day| day != Day::MIN && day != Day::MAX);
        plan.dates.sort_unstable();
        plan.dates.dedup();
        plan.start = selected
            .iter()
            .filter(|event| event.action != Action::Price)
            .map(|event| event.day)
            .chain(plan.dates.iter().copied())
            .min();
        plan.captures.sort_unstable();
        plan.captures.dedup();
        plan.locals = root_locals
            .into_iter()
            .map(|(name, local)| LocalUse {
                name,
                column: plan.queries.len() + plan.captures.binary_search(&local).unwrap(),
            })
            .collect();
        plan.queries.sort_unstable_by_key(|query| query.site);
        plan
    }
    pub fn query(&self, site: Site) -> Option<usize> {
        self.queries
            .binary_search_by_key(&site, |query| query.site)
            .ok()
    }
    pub fn capture(&self, local: Local) -> Option<usize> {
        self.captures
            .binary_search(&local)
            .ok()
            .map(|index| self.queries.len() + index)
    }
    pub fn binding(&self, book: &Book, index: usize) -> Binding {
        let site = self.queries[index].site;
        Binding {
            rule: book.step_rule(site.step).unwrap(),
            subject: site.subject,
            from: Day::MIN,
            until: Day::MAX,
        }
    }
}
/// Dated dependencies are discovered through the canonical subtree visitor.
/// Unrelated imported parameter tables cannot establish a watch's origin.
struct Dependencies<'a> {
    book: &'a Book,
    subject: Sym,
    owner: Sym,
    scope: Sym,
    available: &'a [(Sym, RuleStepId)],
    captured: &'a mut SmallVec<[(Sym, RuleStepId); 4]>,
    dates: &'a mut Vec<Day>,
    clocks: &'a mut Clocks,
    seen: BTreeSet<(ExprId, bool)>,
    dynamic: bool,
}
impl Dependencies<'_> {
    fn potential_fields(&mut self, fields: &str) {
        let previous = self.dynamic;
        self.dynamic = true;
        let book = self.book;
        for field in fields.split('.') {
            for &subject in book.definitions.keys() {
                for (_, _, value) in book.property_segments(subject, field, Day::MIN, Day::MAX) {
                    if let Some(PropertyRef::Expression(id)) = value
                        && self.seen.insert((id, true))
                        && let Ok(program) = book.expression(id).program()
                    {
                        self.collect(&program, None);
                    }
                }
            }
        }
        self.dynamic = previous;
    }
    fn collect(&mut self, program: &expr::ProgramView<'_>, root: Option<u32>) {
        let mut visit = |use_: expr::NameUse<'_, '_>| {
            let text = use_.text();
            match use_.kind {
                NameUseKind::ParameterLookup => {
                    if !self.dynamic
                        && let Ok(Some(parameter)) = self.book.find_parameter(self.scope, text)
                    {
                        self.dates
                            .extend(parameter.variants.values().flatten().map(|entry| entry.0));
                    }
                }
                _ if use_.reads_value(&self.book.names) => {
                    let (role, _) = use_.value_kind(Some(&self.book.names)).unwrap();
                    let (name, field) = text
                        .split_once('.')
                        .map_or((text, None), |(name, field)| (name, Some(field)));
                    if let Some(&local) = self
                        .available
                        .iter()
                        .rev()
                        .find(|&&(local, _)| self.book.text(local) == name)
                    {
                        if !self.captured.contains(&local) {
                            self.captured.push(local);
                        }
                        if let Some(fields) = field {
                            self.potential_fields(fields);
                        }
                        return;
                    }
                    if role == NameRole::Residence && !self.dynamic {
                        let entity = match text {
                            "self" => Some(self.subject),
                            "owner" => Some(self.owner),
                            _ if field.is_none() => self.book.names.get(text),
                            _ => None,
                        };
                        self.dates.extend(
                            self.book
                                .residences
                                .iter()
                                .filter(|residence| {
                                    entity.is_none_or(|entity| residence.subject == entity)
                                })
                                .flat_map(|residence| {
                                    [Some(residence.from), residence.until.add_days(1)]
                                        .into_iter()
                                        .flatten()
                                }),
                        );
                    }
                    self.clocks.daily |=
                        matches!(name, "date" | "day" | "today") || field == Some("age");
                    self.clocks.monthly |= name == "month" || field == Some("month");
                    self.clocks.yearly |= name == "year" || field == Some("year");
                    let (subject, property) = if let Some(field) = field {
                        let subject = match name {
                            "self" => Some(self.subject),
                            "owner" => Some(self.owner),
                            _ => self.book.names.get(name),
                        };
                        let Some(subject) = subject else { return };
                        (subject, field.split('.').next().unwrap())
                    } else {
                        (self.subject, name)
                    };
                    for (from, until, value) in
                        self.book
                            .property_segments(subject, property, Day::MIN, Day::MAX)
                    {
                        let Some(value) = value else { continue };
                        if !self.dynamic {
                            self.dates
                                .extend([Some(from), until.add_days(1)].into_iter().flatten());
                        }
                        if let PropertyRef::Expression(id) = value
                            && self.seen.insert((id, self.dynamic))
                            && let Ok(program) = self.book.expression(id).program()
                        {
                            self.collect(&program, None);
                        }
                    }
                }
                NameUseKind::Lookup(_) => {
                    self.clocks.monthly |= text == "month";
                    self.clocks.yearly |= text == "year";
                }
                _ => {}
            }
        };
        if let Some(root) = root {
            program.visit_name_uses_from(root, &mut visit);
        } else {
            program.visit_name_uses(&mut visit);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Ends {
    first: Option<NonZeroUsize>,
    last: Option<NonZeroUsize>,
}
#[derive(Clone, Debug)]
struct Sample {
    slot: usize,
    previous: Option<NonZeroUsize>,
    day: Day,
    value: Result<Value, expr::Error>,
}
#[derive(Clone, Copy)]
pub(crate) struct Mark {
    rows: usize,
    slots: usize,
    through: Option<Day>,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct State {
    rows: Journal<Sample>,
    ends: Vec<Ends>,
    parts: BTreeMap<(usize, usize), usize>,
    pub through: Option<Day>,
}
impl State {
    pub fn new(columns: usize) -> Self {
        Self {
            ends: vec![Ends::default(); columns],
            ..Self::default()
        }
    }
    fn slot(&self, column: usize, part: Option<usize>) -> Option<usize> {
        part.map_or(Some(column), |part| {
            self.parts.get(&(column, part)).copied()
        })
    }
    pub fn record(
        &mut self,
        column: usize,
        part: Option<usize>,
        day: Day,
        value: Result<Value, expr::Error>,
    ) {
        let slot = match part {
            None => column,
            Some(part) => *self.parts.entry((column, part)).or_insert_with(|| {
                let slot = self.ends.len();
                self.ends.push(Ends::default());
                slot
            }),
        };
        let ends = &mut self.ends[slot];
        if ends
            .last
            .is_some_and(|last| self.rows[last.get() - 1].value == value)
        {
            return;
        }
        let id =
            NonZeroUsize::new(self.rows.len().checked_add(1).expect("watch tape index")).unwrap();
        self.rows.push(Sample {
            slot,
            previous: ends.last,
            day,
            value,
        });
        ends.first.get_or_insert(id);
        ends.last = Some(id);
    }
    pub fn local(&self, column: usize, part: Option<usize>) -> Value {
        self.slot(column, part)
            .and_then(|slot| self.ends[slot].last)
            .and_then(|id| self.rows[id.get() - 1].value.as_ref().ok())
            .copied()
            .unwrap_or(Value::Empty)
    }
    pub fn first(&self, column: usize, part: Option<usize>) -> Option<Day> {
        self.slot(column, part)
            .and_then(|slot| self.ends[slot].first)
            .map(|id| self.rows[id.get() - 1].day)
    }
    pub fn values(
        &self,
        column: usize,
        part: Option<usize>,
    ) -> impl Iterator<Item = (Day, &Result<Value, expr::Error>)> {
        let mut next = self
            .slot(column, part)
            .and_then(|slot| self.ends[slot].last);
        std::iter::from_fn(move || {
            let id = next?;
            let row = &self.rows[id.get() - 1];
            next = row.previous;
            Some((row.day, &row.value))
        })
    }
    pub fn mark(&self) -> Mark {
        Mark {
            rows: self.rows.len(),
            slots: self.ends.len(),
            through: self.through,
        }
    }
    pub fn rollback(&mut self, mark: Mark) {
        self.through = mark.through;
        while self.rows.len() > mark.rows {
            let row = &self.rows[self.rows.len() - 1];
            let ends = &mut self.ends[row.slot];
            ends.last = row.previous;
            if ends.last.is_none() {
                ends.first = None;
            }
            self.rows.truncate(self.rows.len() - 1);
        }
        if self.ends.len() > mark.slots {
            self.ends.truncate(mark.slots);
            self.parts.retain(|_, slot| *slot < mark.slots);
        }
    }
    pub fn seal(&mut self) {
        self.rows.seal();
    }
}

pub(crate) struct History {
    pub plan: std::sync::Arc<Plan>,
    pub state: std::sync::Mutex<State>,
}
impl History {
    pub fn compile(selected: crate::ledger::EventSelection<'_>) -> Option<Self> {
        let plan = Plan::compile(selected);
        (!plan.queries.is_empty()).then(|| Self {
            state: std::sync::Mutex::new(State::new(plan.columns())),
            plan: std::sync::Arc::new(plan),
        })
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Captured<'a> {
    Values(&'a [(Sym, Value)]),
    History {
        history: &'a History,
        locals: &'a [LocalUse],
        part: Option<usize>,
    },
}
impl Captured<'_> {
    pub fn lookup(self, name: Sym) -> Option<Value> {
        match self {
            Self::Values(values) => values
                .iter()
                .rev()
                .find(|(local, _)| *local == name)
                .map(|(_, value)| *value),
            Self::History {
                history,
                locals,
                part,
            } => {
                let local = locals.iter().rev().find(|local| local.name == name)?;
                Some(history.state.lock().unwrap().local(local.column, part))
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct At {
    pub anchor: Day,
    pub day: Day,
}

pub(crate) fn aggregate(
    history: &History,
    column: usize,
    part: Option<usize>,
    read: expr::TemporalRead<'_, '_>,
    at: At,
    current: Result<Value, expr::Error>,
    env: &impl expr::Environment,
) -> Result<Value, expr::Error> {
    use expr::{TemporalFunction as Function, TemporalWindow as Window};
    let At { anchor, day } = at;
    let state = history.state.lock().unwrap();
    let (from, until) = match read.window() {
        Window::Month => (
            anchor.month_start(),
            anchor
                .month_start()
                .add_months(1)
                .and_then(|day| day.add_days(-1))
                .unwrap_or(Day::MAX),
        ),
        Window::Year => (
            Day::ymd(anchor.year(), 1, 1).unwrap(),
            Day::ymd(anchor.year(), 12, 31).unwrap(),
        ),
        Window::Ever => (state.first(column, part).unwrap_or(day), day),
    };
    if read.function() != Function::Days {
        let mut best = None;
        let mut take = |value: &Result<Value, expr::Error>| -> Result<(), expr::Error> {
            let value = value.clone()?;
            if value != Value::Empty {
                best = Some(match best {
                    None => value,
                    Some(previous) => {
                        expr::minimum(previous, value, read.function() == Function::Peak, env)?
                    }
                });
            }
            Ok(())
        };
        for (sample_day, value) in state.values(column, part) {
            if sample_day > until {
                continue;
            }
            take(value)?;
            if sample_day < from {
                break;
            }
        }
        if from <= day && day <= until {
            take(&current)?;
        }
        return Ok(best.unwrap_or(Value::Empty));
    }
    let mut cursor = i64::from(until.epoch_days()) + 1;
    let first = i64::from(from.epoch_days());
    let mut count = 0;
    let mut take =
        |sample_day: Day, value: &Result<Value, expr::Error>| -> Result<bool, expr::Error> {
            let start = i64::from(sample_day.epoch_days()).max(first);
            if start < cursor {
                match value.clone()? {
                    Value::Bool(true) => count += cursor - start,
                    Value::Bool(false) | Value::Empty | Value::Zero => {}
                    _ => return Err(expr::Error::Type("days needs a condition")),
                }
                cursor = start;
            }
            Ok(cursor <= first)
        };
    if from <= day && day <= until {
        take(day, &current)?;
    }
    for (sample_day, value) in state.values(column, part) {
        if sample_day > until {
            continue;
        }
        if take(sample_day, value)? {
            break;
        }
    }
    Ok(Value::scalar(count))
}

impl Clone for History {
    fn clone(&self) -> Self {
        Self {
            plan: self.plan.clone(),
            state: std::sync::Mutex::new(self.state.lock().unwrap().clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provenance::SourceUse;

    #[test]
    fn one_shared_tape_deduplicates_values_and_rewinds_asset_slots() {
        let day = Day::ymd(2026, 1, 1).unwrap();
        let mut state = State::new(2);
        state.record(0, None, day, Ok(Value::scalar(7)));
        for _ in 0..100_000 {
            state.record(0, None, day, Ok(Value::scalar(7)));
        }
        assert_eq!(state.rows.len(), 1);
        state.seal();
        let mut branch = state.clone();
        let mark = branch.mark();
        branch.record(0, None, day, Ok(Value::scalar(9)));
        branch.record(1, Some(3), day, Ok(Value::scalar(10)));
        branch.record(1, Some(4), day, Ok(Value::scalar(20)));
        assert_eq!(branch.local(1, Some(3)), Value::scalar(10));
        assert_eq!(branch.local(1, Some(4)), Value::scalar(20));
        branch.rollback(mark);
        assert_eq!(branch.rows.len(), 1);
        assert!(branch.parts.is_empty());
        assert_eq!(branch.local(0, None), Value::scalar(7));
        assert_eq!(state.local(0, None), Value::scalar(7));
    }

    #[test]
    fn temporal_continuations_share_a_prefix_and_rewind_each_path() {
        let source = "base USD\nentity vendor\naccount checking\n  law inspect\n    on in\n    let prior = self.balance\n    count value(peak(prior - self.balance, year), USD) as observed\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 vendor -> checking 200 USD\n";
        let book = compile(vec![Source::new("book.ax", source)]);
        let at = Day::ymd(2026, 12, 31).unwrap();
        let start = Day::ymd(2026, 1, 2).unwrap();
        let mut continuation = crate::ledger::Continuation::new(&book, start, at, &[][..]);
        let observed = book.names.get("observed").unwrap();
        let mut worker = continuation.clone();
        for outgoing in [250, 100, 250, 200] {
            let mut out = book.events[1].clone();
            std::mem::swap(&mut out.from, &mut out.to);
            out.day = Day::ymd(2026, 1, 3).unwrap();
            out.quantity.as_mut().unwrap().value = Money::from(outgoing);
            out.source = SourceUse::Unspecified;
            out.anchor.0[0] ^= 1;
            let mut incoming = book.events[1].clone();
            incoming.day = Day::ymd(2026, 1, 4).unwrap();
            incoming.quantity.as_mut().unwrap().value = Money::from(10);
            incoming.source = SourceUse::Unspecified;
            incoming.anchor.0[0] ^= 2;
            let events = [out, incoming];
            let full = crate::ledger::evaluate_events(&book, at, &events[..], true);
            assert!(!full.has_errors(), "{:?}", full.diagnostics);
            for path in [&mut continuation, &mut worker] {
                path.with_events(&events[..], |run| {
                    assert!(!run.has_errors(), "{:?}", run.diagnostics);
                    assert_eq!(run.counted(observed, 2026), full.counted(observed, 2026));
                    assert_eq!(run.counted(observed, 2026), Some(Money::from(outgoing)));
                });
            }
        }
    }
}
