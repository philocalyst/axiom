//! Account declaration words fill existing roles once. Source spellings stay
//! identities; compiled name bindings point to those canonical identities.
use crate::{
    Day,
    model::*,
    placement,
    schema::{Range, Slot},
};
use smallvec::{SmallVec, smallvec};
use std::collections::BTreeMap;

fn leading(book: &Book, path: &str) -> Option<SmallVec<[Sym; 4]>> {
    let (prefix, _) = path.rsplit_once('/')?;
    prefix
        .split('/')
        .map(|word| {
            book.names.get_in(Namespace::Value, word).filter(|name| {
                book.definitions
                    .get(name)
                    .is_some_and(|d| d.sort == Sort::Entity)
            })
        })
        .collect()
}
fn entity_slots(book: &Book, subject: Sym) -> SmallVec<[&Slot; 4]> {
    let mut lineage: SmallVec<[Sym; 4]> = SmallVec::new();
    let mut current = subject;
    for _ in 0..=book.definitions.len() {
        let Some(definition) = book.definitions.get(&current) else {
            break;
        };
        lineage.push(current);
        if definition.kind == current || definition.kind == Sym(0) {
            break;
        }
        current = definition.kind;
    }
    let mut slots: SmallVec<[&Slot; 4]> = SmallVec::new();
    for name in lineage.into_iter().rev() {
        for slot in &book.definitions[&name].slots {
            if !matches!(&slot.range, Range::Kinds(kinds) if kinds.iter().all(|&kind| book.is_a(kind, "entity")))
            {
                continue;
            }
            if let Some(previous) = slots.iter_mut().find(|previous| previous.name == slot.name) {
                *previous = slot;
            } else {
                slots.push(slot);
            }
        }
    }
    slots
}
/// Infer only addressed account kinds. Ordinary tree paths retain their defaults.
pub(crate) fn infer_kind(book: &mut Book, path: &str) {
    if leading(book, path).is_none() {
        return;
    }
    let leaf = path.rsplit('/').next().unwrap();
    let kind = book
        .names
        .get_in(Namespace::Kind, leaf)
        .filter(|&kind| book.is_a(kind, "asset") || book.is_a(kind, "debt"))
        .unwrap_or_else(|| book.names.get_in(Namespace::Kind, "asset").unwrap());
    let name = book.names.get_in(Namespace::Value, path).unwrap();
    book.definitions.get_mut(&name).unwrap().kind = kind;
}
struct Role {
    name: Sym,
    kinds: SmallVec<[Sym; 2]>,
    capacity: usize,
}
/// Reuse the same Property/ExprId storage as explicit role lines. There is no
/// parallel role journal; schema validation and all property readers see these.
pub(crate) fn place_roles(
    book: &mut Book,
    expression_ids: &mut crate::compile::ExpressionIds,
) -> SmallVec<[(Sym, Sym); 8]> {
    let mut attempted = SmallVec::new();
    let mut generated = Vec::new();
    let accounts: Vec<_> = book
        .definitions
        .values()
        .filter(|d| d.sort == Sort::Account)
        .filter_map(|d| leading(book, book.text(d.name)).map(|words| (d.name, words)))
        .collect();
    if accounts.is_empty() {
        return attempted;
    }
    let invalid_windows: SmallVec<[Diagnostic; 2]> = book
        .definitions
        .values()
        .filter(|definition| definition.sort == Sort::Account)
        .flat_map(|definition| {
            ["opened", "closed"].into_iter().filter_map(|field| {
                book.property(definition.name, field)
                    .filter(|value| value.parse::<Day>().is_err())
                    .map(|_| {
                        Diagnostic::error(
                            Code::InvalidDate,
                            definition.location,
                            format!(
                                "address `{}` needs a literal date for `{field}`",
                                book.text(definition.name)
                            ),
                        )
                    })
            })
        })
        .collect();
    book.diagnostics.extend(invalid_windows);
    let owner = book.names.intern("owner");
    for (name, words) in accounts {
        let definition = &book.definitions[&name];
        let location = definition.location;
        let mut roles: SmallVec<[Role; 4]> = SmallVec::new();
        if book.own_property(name, owner).is_none() {
            let kinds = book
                .property(definition.kind, "owner")
                .into_iter()
                .flat_map(|text| text.split([' ', '|', ',']))
                .filter_map(|word| book.names.get_in(Namespace::Kind, word))
                .collect();
            roles.push(Role {
                name: owner,
                kinds,
                capacity: 1,
            });
        }
        for slot in entity_slots(book, name) {
            let written = book.property_records(name, slot.name);
            let filled = written.map_or(0, |rows| {
                crate::schema::records_filling(book, slot, rows, Day::MIN)
                    .map_or(slot.max().unwrap_or(words.len()), |values| values.len())
            });
            // An address supplies a name, never an authored weight.
            let capacity = if slot.weight.is_some() {
                0
            } else {
                match slot.max() {
                    Some(max) => max.saturating_sub(filled),
                    None if written.is_none() => words.len(),
                    None => 0, // an explicit/inherited set is already filled
                }
            };
            if capacity == 0 {
                continue;
            }
            let Range::Kinds(kinds) = &slot.range else {
                unreachable!()
            };
            roles.push(Role {
                name: slot.name,
                kinds: kinds.iter().copied().collect(),
                capacity,
            });
        }
        let mut candidates: SmallVec<[placement::Choices; 8]> = words
            .iter()
            .map(|&word| {
                roles
                    .iter()
                    .enumerate()
                    .filter(|(_, role)| {
                        role.kinds.is_empty()
                            || role
                                .kinds
                                .iter()
                                .any(|&kind| book.is_a(word, book.text(kind)))
                    })
                    .map(|(i, _)| i)
                    .collect()
            })
            .collect();
        let capacities: SmallVec<[usize; 8]> = roles.iter().map(|role| role.capacity).collect();
        match placement::place(&mut candidates, &capacities) {
            Ok(()) => {
                for (word, possible) in candidates
                    .iter()
                    .enumerate()
                    .filter(|(_, possible)| possible.len() != 1)
                {
                    attempted.extend(possible.iter().map(|&slot| (name, roles[slot].name)));
                    let choices = possible
                        .iter()
                        .map(|&slot| book.text(roles[slot].name))
                        .collect::<Vec<_>>()
                        .join(" or ");
                    book.diagnostics.push(Diagnostic::error(
                        Code::AmbiguousName,
                        location,
                        format!(
                            "`{}` in `{}` could fill {choices}; name its role explicitly",
                            book.text(words[word]),
                            book.text(name)
                        ),
                    ));
                }
                for (slot, role) in roles.iter().enumerate() {
                    let fillers: SmallVec<[Sym; 4]> = candidates
                        .iter()
                        .enumerate()
                        .filter(|(_, possible)| possible.as_slice() == [slot])
                        .map(|(word, _)| words[word])
                        .collect();
                    if fillers.is_empty() {
                        continue;
                    }
                    let inferred = fillers.iter().map(|&filler| book.text(filler));
                    let value = (role.name != owner)
                        .then(|| book.property(name, book.text(role.name)))
                        .flatten()
                        .into_iter()
                        .chain(inferred)
                        .collect::<Vec<_>>()
                        .join(", ");
                    let value = crate::compile::intern_expression(
                        book,
                        expression_ids,
                        &value,
                        &axiom_syntax::Never,
                    );
                    generated.push(PropertyRow {
                        subject: name,
                        key: role.name,
                        record: Property { value, location },
                    });
                }
            }
            Err(problem) => {
                attempted.extend(roles.iter().map(|role| (name, role.name)));
                book.diagnostics.push(Diagnostic::error(
                    Code::WrongKind,
                    location,
                    match problem {
                        placement::Error::NoCandidate(word) => format!(
                            "`{}` fits no free role of `{}`",
                            book.text(words[word]),
                            book.text(name)
                        ),
                        placement::Error::NoPlacement => format!(
                            "the address words of `{}` cannot all fit its role capacities",
                            book.text(name)
                        ),
                    },
                ));
            }
        }
    }
    if !generated.is_empty() {
        book.properties.extend(generated);
        book.normalize_properties();
    }
    attempted
}

#[derive(Clone, Debug)]
struct Account {
    name: Sym,
    fillers: SmallVec<[Sym; 4]>,
    opened: Day,
    closed: Day,
    spelled: bool,
}
#[derive(Clone, Debug)]
enum Binding {
    One(Sym),
    Several,
    Address(SmallVec<[usize; 2]>),
    Unknown,
}
#[derive(Clone, Debug, Default)]
pub struct Index {
    accounts: Vec<Account>,
    bindings: BTreeMap<Box<str>, Binding>,
}
impl Index {
    pub(crate) fn spelled(&self, name: Sym) -> bool {
        self.accounts
            .binary_search_by_key(&name, |account| account.name)
            .ok()
            .is_some_and(|i| self.accounts[i].spelled)
    }
    pub(crate) fn has_qualifiers(&self, name: Sym, text: &str) -> bool {
        self.spelled(name) || matches!(self.bindings.get(text), Some(Binding::Address(_)))
    }
    pub(crate) fn compile<'a>(book: &Book, mentions: impl Iterator<Item = &'a str>) -> Self {
        let used = book
            .definitions
            .values()
            .any(|d| d.sort == Sort::Account && leading(book, book.text(d.name)).is_some());
        let accounts: Vec<_> = book
            .definitions
            .values()
            .filter(|d| used && d.sort == Sort::Account)
            .map(|d| {
                let mut fillers = smallvec![book.owner(d.name)];
                for slot in entity_slots(book, d.name) {
                    if let Ok(Some(values)) =
                        book.filling_at(d.name, book.text(slot.name), Day::MIN)
                    {
                        let first = fillers.len();
                        for value in values {
                            if let Ok(crate::schema::FilledValue {
                                value: crate::expr::Value::Name(name),
                                ..
                            }) = value
                                && !fillers[first..].contains(&name)
                            {
                                fillers.push(name);
                            }
                        }
                    }
                }
                if let Some(custodian) = book
                    .property(d.name, "at")
                    .and_then(|word| book.names.get_in(Namespace::Value, word))
                {
                    fillers.push(custodian);
                }
                fillers.retain(|&mut filler| !book.text(filler).contains('/'));
                Account {
                    name: d.name,
                    fillers,
                    opened: book
                        .property(d.name, "opened")
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(Day::MIN),
                    closed: book
                        .property(d.name, "closed")
                        .and_then(|s| s.parse().ok())
                        .unwrap_or(Day::MAX),
                    spelled: leading(book, book.text(d.name)).is_some(),
                }
            })
            .collect();
        Self {
            accounts,
            bindings: BTreeMap::new(),
        }
        .bind_names(book, mentions)
    }
    /// Rebuild aliases after entity discovery without reinterpreting the
    /// already compiled account/address plan from newly implied prefixes.
    pub(crate) fn rebind<'a>(self, book: &Book, mentions: impl Iterator<Item = &'a str>) -> Self {
        Self {
            accounts: self.accounts,
            bindings: BTreeMap::new(),
        }
        .bind_names(book, mentions)
    }
    fn bind_names<'a>(mut self, book: &Book, mentions: impl Iterator<Item = &'a str>) -> Self {
        // Existing tree names keep rank: a full declaration wins over suffixes.
        let mut suffixes: BTreeMap<&str, SmallVec<[Sym; 2]>> = BTreeMap::new();
        for d in book
            .definitions
            .values()
            .filter(|d| d.name.namespace() == Namespace::Value)
        {
            let path = book.text(d.name);
            for (at, _) in path.match_indices('/') {
                suffixes.entry(&path[at + 1..]).or_default().push(d.name);
            }
        }
        for (text, candidates) in suffixes {
            if book
                .names
                .get_in(Namespace::Value, text)
                .is_some_and(|name| book.definitions.contains_key(&name))
            {
                continue;
            }
            let binding = if candidates.len() == 1 {
                Binding::One(candidates[0])
            } else if !self.accounts.is_empty()
                && self
                    .accounts
                    .iter()
                    .any(|a| a.spelled && candidates.contains(&a.name))
            {
                self.address(book, text).unwrap_or(Binding::Several)
            } else {
                Binding::Several
            };
            self.bindings.insert(text.into(), binding);
        }
        if self.accounts.is_empty() {
            return self;
        }
        for text in mentions {
            if self.bindings.contains_key(text)
                || book
                    .names
                    .get_in(Namespace::Value, text)
                    .is_some_and(|s| book.definitions.contains_key(&s))
            {
                continue;
            }
            if let Some(binding) = self.address(book, text) {
                self.bindings.insert(text.into(), binding);
            }
        }
        self
    }
    fn address(&self, book: &Book, text: &str) -> Option<Binding> {
        let names = &book.names;
        let definitions = &book.definitions;
        if self.accounts.is_empty() || text.starts_with('^') {
            return None;
        }
        let (prefix, leaf) = text.rsplit_once('/').unwrap_or(("", text));
        let called = |a: &&Account| names.text(a.name).rsplit('/').next() == Some(leaf);
        let known_leaf = self.accounts.iter().any(|a| called(&a));
        let first = prefix
            .split('/')
            .next()
            .and_then(|word| names.get_in(Namespace::Value, word));
        let owner = names.get_in(Namespace::Value, "owner");
        let known_filler = first.is_some_and(|first| {
            self.accounts.iter().any(|account| {
                account.fillers.iter().enumerate().any(|(i, &filler)| {
                    filler == first
                        && (i > 0
                            || owner.is_some_and(|owner| {
                                book.own_property(account.name, owner).is_some()
                            }))
                })
            })
        });
        if text.contains('/') && !known_leaf && !known_filler {
            return None;
        }

        let fillers: Option<SmallVec<[Sym; 4]>> = prefix
            .split('/')
            .filter(|s| !s.is_empty())
            .map(|word| {
                names
                    .get_in(Namespace::Value, word)
                    .filter(|s| definitions.get(s).is_some_and(|d| d.sort == Sort::Entity))
            })
            .collect();
        if !text.contains('/') && !known_leaf {
            return None;
        }
        let Some(fillers) = fillers else {
            return known_leaf.then_some(Binding::Unknown);
        };
        let candidates: SmallVec<[usize; 2]> = self
            .accounts
            .iter()
            .enumerate()
            .filter(|(_, a)| called(a))
            .filter(|(_, a)| {
                let mut next = 0;
                for &filler in &a.fillers {
                    if fillers.get(next) == Some(&filler) {
                        next += 1;
                    }
                }
                next == fillers.len()
            })
            .map(|(i, _)| i)
            .collect();
        Some(Binding::Address(candidates))
    }
    fn read(&self, binding: &Binding, day: Option<Day>) -> Result<Sym, Code> {
        match binding {
            Binding::One(name) => Ok(*name),
            Binding::Several => Err(Code::AmbiguousName),
            Binding::Unknown => Err(Code::UnknownName),
            Binding::Address(candidates) => {
                let mut active = candidates.iter().map(|&i| &self.accounts[i]).filter(|a| {
                    a.opened <= a.closed && day.is_none_or(|day| a.opened <= day && day <= a.closed)
                });
                match (active.next(), active.next()) {
                    (Some(one), None) => Ok(one.name),
                    (Some(_), Some(_)) => Err(Code::AmbiguousName),
                    _ => Err(Code::UnknownName),
                }
            }
        }
    }
    /// Reads only a compiled source binding. No parsing, allocation or suffix scan.
    pub(crate) fn bound(
        &self,
        names: &Names,
        text: &str,
        day: Option<Day>,
    ) -> Result<Option<Sym>, Code> {
        match self.bindings.get(text) {
            Some(binding) => self.read(binding, day).map(Some),
            None => Ok(names.get(text)),
        }
    }
    /// Source names are prebound. A new query target is compiled at this same
    /// boundary once, then row selection uses only its canonical symbol.
    pub(crate) fn resolve(
        &self,
        book: &Book,
        text: &str,
        day: Option<Day>,
    ) -> Result<Option<Sym>, Code> {
        let names = &book.names;
        let definitions = &book.definitions;
        if let Some(binding) = self.bindings.get(text) {
            return self.read(binding, day).map(Some);
        }
        if let Some(name) = names.get(text)
            && (name.namespace() != Namespace::Value
                || definitions.contains_key(&name)
                || text.starts_with('^'))
        {
            return Ok(Some(name));
        }
        if let Some(binding) = self.address(book, text) {
            return self.read(&binding, day).map(Some);
        }
        Ok(names.get(text))
    }
}
