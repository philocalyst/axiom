//! Compile who a law governs before evaluating money. Residence is an additive
//! interval union; membership is a dated, single-valued relationship.
use crate::{
    model::*,
    scalar::Day,
    temporal::{Layer, Temporal},
};
use std::collections::{BTreeMap, BTreeSet};
pub(crate) mod order;

#[derive(Clone, Copy, Debug)]
pub struct Residence {
    pub subject: Sym,
    pub system: Sym,
    pub from: Day,
    pub until: Day,
    pub location: Location,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub(crate) struct Binding {
    pub rule: usize,
    pub subject: Sym,
    pub from: Day,
    pub until: Day,
}
impl Binding {
    pub fn active(self, day: Day) -> bool {
        self.from <= day && day <= self.until
    }
    pub fn overlaps(self, from: Day, until: Day) -> bool {
        self.from <= until && from <= self.until
    }
}
type Watch = BTreeMap<(Trigger, Sym), Vec<Binding>>;
#[derive(Clone, Debug, Default)]
pub struct Index {
    pub(crate) places: Watch,
    pub(crate) owners: Watch,
    pub(crate) contracts: BTreeMap<Sym, Vec<Binding>>,
    pub(crate) timed: Vec<Binding>,
    pub(crate) households: BTreeSet<Sym>,
    members: BTreeMap<Sym, Temporal<Sym>>,
}
impl Index {
    pub(crate) fn watches(&self, trigger: Trigger) -> bool {
        let range = (trigger, Sym(0))..=(trigger, Sym(u32::MAX));
        self.places.range(range.clone()).next().is_some()
            || self.owners.range(range).next().is_some()
    }
    pub fn member(&self, person: Sym, day: Day) -> Option<Sym> {
        self.members.get(&person)?.at(day).map(|layer| layer.value)
    }
    /// Reflexive membership reachability on this day, bounded even for rejected cycles.
    pub fn is_member_of(&self, mut member: Sym, owner: Sym, day: Day) -> bool {
        for _ in 0..=self.members.len() {
            if member == owner {
                return true;
            }
            let Some(parent) = self.member(member, day) else {
                return false;
            };
            member = parent;
        }
        false
    }
    pub fn household(&self, person: Sym, day: Day) -> Sym {
        let mut root = person;
        for _ in 0..=self.members.len() {
            let Some(parent) = self.member(root, day) else {
                return root;
            };
            if parent == root {
                break;
            }
            root = parent;
        }
        person
    }
    fn household_runs(&self, person: Sym) -> impl Iterator<Item = (Day, Day, Sym)> + '_ {
        let mut next = Some(Day::MIN);
        std::iter::from_fn(move || {
            let from = next?;
            let (mut until, mut root) = (Day::MAX, person);
            for _ in 0..=self.members.len() {
                let Some(field) = self.members.get(&root) else {
                    break;
                };
                let (end, parent) = field.run_at(from);
                until = until.min(end);
                let Some(parent) = parent else { break };
                if parent.value == root {
                    break;
                }
                root = parent.value;
            }
            next = until.add_days(1);
            Some((from, until, root))
        })
    }
    pub(crate) fn compile(book: &Book) -> (Self, Vec<Diagnostic>) {
        let mut index = Self::default();
        let mut diagnostics = Vec::new();
        for definition in book
            .definitions
            .values()
            .filter(|definition| definition.sort == Sort::Entity)
        {
            let mut layers = Vec::new();
            for (from, until, value) in
                book.property_segments(definition.name, "member", Day::MIN, Day::MAX)
            {
                let parent = match value {
                    Some(PropertyRef::Value(crate::expr::Value::Name(name))) => Some(name),
                    Some(PropertyRef::Expression(id)) => book
                        .names
                        .get_in(Namespace::Value, book.expression_text(id)),
                    None => continue,
                    _ => None,
                };
                if let Some(parent) = parent.filter(|&parent| book.is_a(parent, "household")) {
                    layers.push(Layer {
                        from,
                        until,
                        value: parent,
                        location: definition.location,
                        anchor: definition.anchor,
                    });
                } else {
                    diagnostics.push(Diagnostic::error(
                        Code::WrongKind,
                        definition.location,
                        "membership must name a declared household",
                    ));
                }
            }
            if !layers.is_empty() {
                index.members.insert(
                    definition.name,
                    Temporal::compile(layers).expect("disjoint effective property runs"),
                );
            }
        }
        let dates: BTreeSet<_> = index
            .members
            .values()
            .flat_map(|field| field.segments(Day::MIN, Day::MAX).map(|(from, _, _)| from))
            .collect();
        let mut reported = BTreeSet::new();
        for day in dates {
            for &person in index.members.keys() {
                let mut path = smallvec::SmallVec::<[Sym; 8]>::new();
                let mut current = person;
                while let Some(parent) = index.member(current, day) {
                    path.push(current);
                    if let Some(start) = path.iter().position(|&member| member == parent) {
                        let cycle = &path[start..];
                        if cycle.iter().any(|member| !reported.contains(member)) {
                            let location = book.definitions[&parent].location;
                            let mut diagnostic = Diagnostic::error(
                                Code::Cycle,
                                location,
                                format!("household membership forms a cycle on {day}"),
                            );
                            for member in cycle {
                                diagnostic.related.push(book.definitions[member].location);
                                reported.insert(*member);
                            }
                            diagnostics.push(diagnostic);
                        }
                        break;
                    }
                    current = parent;
                }
            }
        }
        let mut principals: BTreeSet<_> = book
            .definitions
            .values()
            .filter(|definition| {
                matches!(definition.sort, Sort::Account | Sort::Asset | Sort::Gauge)
            })
            .map(|definition| book.owner(definition.name))
            .collect();
        if principals.is_empty() {
            principals.insert(book.names.get("me").unwrap());
        }
        index.households = principals
            .iter()
            .flat_map(|&person| {
                index
                    .household_runs(person)
                    .filter(move |&(_, _, root)| root != person)
                    .map(|(_, _, root)| root)
            })
            .collect();
        if book.rules.is_empty() {
            return (index, diagnostics);
        }
        let mut endpoints: BTreeSet<_> = book
            .definitions
            .values()
            .filter(|definition| {
                !matches!(
                    definition.sort,
                    Sort::Kind | Sort::Commodity | Sort::Measure
                )
            })
            .map(|definition| definition.name)
            .collect();
        for names in book
            .events
            .iter()
            .map(|event| {
                [
                    event.from,
                    event.to,
                    event.attribution.purpose,
                    event.attribution.object,
                ]
            })
            .chain(book.parts.iter().map(|part| {
                [
                    part.from,
                    part.to,
                    part.attribution.purpose,
                    part.attribution.object,
                ]
            }))
        {
            endpoints.extend(names);
        }
        for rule in &book.rules {
            for consequence in rule.steps(book) {
                if let Instruction::Derive(flow) = &consequence.kind {
                    endpoints.extend([flow.from, flow.to].into_iter().filter_map(
                        |end| match end {
                            DerivedEnd::Named(name) => Some(name),
                            DerivedEnd::ParentFrom | DerivedEnd::ParentTo => None,
                        },
                    ));
                    endpoints.extend([flow.purpose, flow.object]);
                }
            }
        }
        endpoints.remove(&Sym(0));
        for (at, rule) in book.rules.iter().enumerate() {
            let binding = |subject, from, until| Binding {
                rule: at,
                subject,
                from,
                until,
            };
            let timed = matches!(
                rule.trigger,
                Trigger::Month | Trigger::Year | Trigger::Date(_) | Trigger::By(_)
            );
            if rule.subject == Sym(0) {
                if timed && rule.scope != Sym(0) {
                    for entity in book
                        .definitions
                        .values()
                        .filter(|definition| definition.sort == Sort::Entity)
                    {
                        for residence in residences(book, entity.name, rule.scope) {
                            index
                                .timed
                                .push(binding(entity.name, residence.from, residence.until));
                        }
                    }
                    continue;
                }
                // Outside places are owned by Me even when every account belongs
                // to another owner. They watch flow laws, not timed owner laws.
                let me = book.names.get_in(Namespace::Value, "me").unwrap();
                for owner in principals
                    .iter()
                    .copied()
                    .chain((!timed && !principals.contains(&me)).then_some(me))
                {
                    let mut bindings = Vec::new();
                    let own: Vec<_> = residences(book, owner, rule.scope).collect();
                    if rule.scope == Sym(0) {
                        bindings.extend(
                            index
                                .household_runs(owner)
                                .map(|(from, until, root)| binding(root, from, until)),
                        );
                    } else {
                        bindings.extend(
                            own.iter()
                                .map(|residence| binding(owner, residence.from, residence.until)),
                        );
                        if own.is_empty() {
                            for (from, until, root) in index
                                .household_runs(owner)
                                .filter(|&(_, _, root)| root != owner)
                            {
                                for residence in residences(book, root, rule.scope) {
                                    let (from, until) =
                                        (from.max(residence.from), until.min(residence.until));
                                    if from <= until {
                                        bindings.push(binding(root, from, until));
                                    }
                                }
                            }
                        }
                    }
                    if timed {
                        index.timed.extend(bindings);
                    } else {
                        index
                            .owners
                            .entry((rule.trigger, owner))
                            .or_default()
                            .extend(bindings);
                    }
                }
                continue;
            }
            let is_contract = rule.subject.namespace() == Namespace::Contract
                || rule.subject.namespace() == Namespace::Kind
                    && book.is_a(rule.subject, "contract");
            if is_contract && !timed {
                for promise in &book.promises {
                    if matches_subject(book, rule.subject, promise.name) {
                        index
                            .contracts
                            .entry(promise.name)
                            .or_default()
                            .push(binding(promise.name, Day::MIN, Day::MAX));
                    }
                }
                continue;
            }
            if timed {
                for definition in book.definitions.values().filter(|definition| {
                    !matches!(
                        definition.sort,
                        Sort::Kind | Sort::Purpose | Sort::Commodity | Sort::Measure
                    )
                }) {
                    if matches_subject(book, rule.subject, definition.name) {
                        index
                            .timed
                            .push(binding(definition.name, Day::MIN, Day::MAX));
                    }
                }
                continue;
            }
            for &endpoint in &endpoints {
                let standing = if book.owned(endpoint) {
                    book.owner(endpoint)
                } else {
                    endpoint
                };
                let subject = if rule.subject.namespace() == Namespace::Purpose
                    && matches_subject(book, rule.subject, endpoint)
                {
                    Some(Sym(0))
                } else if book
                    .definitions
                    .get(&rule.subject)
                    .is_some_and(|definition| definition.sort == Sort::Account)
                    && book.definitions.get(&endpoint).is_some_and(|definition| {
                        matches!(definition.sort, Sort::Account | Sort::Asset | Sort::Gauge)
                    })
                    && book.contains(rule.subject, endpoint, Day::MIN)
                {
                    Some(rule.subject)
                } else if matches_subject(book, rule.subject, endpoint) {
                    Some(endpoint)
                } else if matches_subject(book, rule.subject, standing) {
                    Some(standing)
                } else {
                    None
                };
                if let Some(subject) = subject {
                    index
                        .places
                        .entry((rule.trigger, endpoint))
                        .or_default()
                        .push(binding(subject, Day::MIN, Day::MAX));
                }
            }
        }
        for values in index
            .places
            .values_mut()
            .chain(index.owners.values_mut())
            .chain(index.contracts.values_mut())
        {
            merge(values);
        }
        merge(&mut index.timed);
        (index, diagnostics)
    }
}
fn matches_subject(book: &Book, subject: Sym, name: Sym) -> bool {
    subject == name
        || matches!(subject.namespace(), Namespace::Kind | Namespace::Purpose)
            && book.is_a(name, book.text(subject))
}
fn residences(book: &Book, subject: Sym, scope: Sym) -> impl Iterator<Item = &Residence> {
    book.residences.iter().filter(move |residence| {
        let path = book.text(residence.system);
        let scope = book.text(scope);
        matches_subject(book, residence.subject, subject)
            && (path == scope
                || path
                    .strip_prefix(scope)
                    .is_some_and(|tail| tail.starts_with('/')))
    })
}
fn merge(bindings: &mut Vec<Binding>) {
    bindings.sort_unstable();
    let mut write = 0;
    for read in 0..bindings.len() {
        let value = bindings[read];
        if write > 0 {
            let previous = &mut bindings[write - 1];
            if previous.rule == value.rule
                && previous.subject == value.subject
                && previous.until.add_days(1).unwrap_or(Day::MAX) >= value.from
            {
                previous.until = previous.until.max(value.until);
                continue;
            }
        }
        bindings[write] = value;
        write += 1;
    }
    bindings.truncate(write);
}
impl Book {
    /// Membership and account ancestry define the boundary of a legal subject.
    pub fn contains(&self, subject: Sym, account: Sym, day: Day) -> bool {
        if subject == account {
            return true;
        }
        if self
            .definitions
            .get(&subject)
            .is_some_and(|definition| definition.sort == Sort::Entity)
        {
            if !self.owned(account) {
                return false;
            }
            self.governance
                .is_member_of(self.owner(account), subject, day)
        } else {
            self.text(account)
                .strip_prefix(self.text(subject))
                .is_some_and(|tail| tail.starts_with('/'))
        }
    }
}

/// Inclusive interval union over the book's existing residence facts.
pub(crate) fn residence_days(book: &Book, entity: Sym, systems: &[Sym], within: (Day, Day)) -> i64 {
    let mut intervals: smallvec::SmallVec<[(Day, Day); 4]> = book
        .residences
        .iter()
        .filter(|residence| residence.subject == entity && systems.contains(&residence.system))
        .filter_map(|residence| {
            let first = residence.from.max(within.0);
            let last = residence.until.min(within.1);
            (first <= last).then_some((first, last))
        })
        .collect();
    intervals.sort_unstable();
    let mut next = i64::from(within.0.epoch_days());
    let mut total = 0;
    for (first, last) in intervals {
        let first = i64::from(first.epoch_days()).max(next);
        let end = i64::from(last.epoch_days()) + 1;
        if first < end {
            total += end - first;
            next = end;
        }
    }
    total
}
