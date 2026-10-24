//! One source reference tape serves navigation and semantic edits. Its spans
//! select the bound component, rather than replacing an entire address token.
use crate::{
    Day, Span,
    expr::{Availability, ContextName, EvaluationSite, NameHint},
    model::*,
    schema::Range,
};
use axiom_syntax::{Document, Kind, Tokens};
use smallvec::SmallVec;
use std::collections::{BTreeMap, BTreeSet};

fn declaration(words: Tokens<'_, '_>) -> Option<Namespace> {
    Some(match words.at(0).text {
        "kind" => Namespace::Kind,
        "purpose" => Namespace::Purpose,
        "contract" => Namespace::Contract,
        "pattern" => Namespace::Pattern,
        "account" | "entity" | "asset" | "commodity" => Namespace::Value,
        _ => return None,
    })
}
fn subject(book: &Book, doc: &Document<'_>, mut node: usize) -> Option<Sym> {
    loop {
        let words = doc.words(node);
        if let Some(space) = declaration(words) {
            return book.names.get_in(space, words.get(1)?.text);
        }
        node = doc.nodes[node].parent_index()?;
    }
}
fn property_binding(book: &Book, receiver: Option<Sym>, field: &str) -> Option<ReferenceKind> {
    let receiver = receiver?;
    if book.property(receiver, field).is_some() {
        return Some(ReferenceKind::Literal);
    }
    let key = book.names.get_in(Namespace::Value, field)?;
    crate::schema::slot(book, receiver, key).map(|slot| {
        if slot.min > 0 {
            ReferenceKind::Literal
        } else {
            ReferenceKind::LateBound
        }
    })
}
pub(crate) fn field_words(book: &Book, receiver: Option<Sym>, field: &str, word: &str) -> bool {
    let field = field.rsplit('.').next().unwrap_or(field);
    if let Some(slot) = receiver.and_then(|subject| {
        book.names
            .get_in(Namespace::Value, field)
            .and_then(|field| crate::schema::slot(book, subject, field))
    }) {
        return matches!(&slot.range,Range::Words(words) if words.iter().any(|&w|book.text(w)==word));
    }
    let mut found = false;
    for slot in book
        .definitions
        .values()
        .flat_map(|d| &d.slots)
        .filter(|slot| book.text(slot.name) == field)
    {
        match &slot.range {
            Range::Words(words) if words.iter().any(|&w| book.text(w) == word) => found = true,
            _ => return false,
        }
    }
    found
}
fn value_name(book: &Book, text: &str, day: Option<Day>, endpoint: bool) -> Option<Sym> {
    if endpoint
        && let Some(contract) = book
            .names
            .get_in(Namespace::Contract, text)
            .filter(|name| book.is_loan(*name))
    {
        return Some(contract);
    }
    book.bound_name(text, day).ok().flatten()
}
fn add(refs: &mut Vec<Reference>, name: Option<Sym>, kind: ReferenceKind, location: Location) {
    use ReferenceTarget::*;
    let name = name.unwrap_or(Sym(0));
    let target = match kind {
        ReferenceKind::Declaration => Declaration(name),
        ReferenceKind::Use if name == Sym(0) => Unresolved(name),
        ReferenceKind::Use => Use(name),
        ReferenceKind::Qualifier => Qualifier(name),
        ReferenceKind::ImplicitKind => ImplicitKind(name),
        ReferenceKind::Literal => Literal,
        ReferenceKind::LateBound => LateBound(name),
        ReferenceKind::Unresolved => Unresolved(name),
        ReferenceKind::Local | ReferenceKind::Parameter => {
            unreachable!("scoped references require an explicit binding target")
        }
    };
    refs.push(Reference { target, location });
}
pub(crate) fn qualifiers(
    book: &Book,
    refs: &mut Vec<Reference>,
    name: Sym,
    location: Location,
    text: &str,
) {
    let Some((prefix, _)) = text.rsplit_once('/') else {
        return;
    };
    if !(book.address_names.has_qualifiers(name, text)
        || book
            .definitions
            .get(&name)
            .is_some_and(|d| d.sort == Sort::Account)
            && book.text(name) != text)
    {
        return;
    }
    let mut start = location.span.start;
    for word in prefix.split('/') {
        if let Some(entity) = book.names.get_in(Namespace::Value, word).filter(|name| {
            book.definitions
                .get(name)
                .is_some_and(|d| d.sort == Sort::Entity)
        }) {
            add(
                refs,
                Some(entity),
                ReferenceKind::Qualifier,
                Location {
                    file: location.file,
                    span: Span {
                        start,
                        end: start + word.len() as u32,
                    },
                },
            );
        }
        start += word.len() as u32 + 1;
    }
}
// The compiler records the exact authored token window, so an initializer
// cannot bind its declaration token or a reparation reuse its guard's names.
fn hints<'a>(
    book: &'a Book,
    sites: &[(ExprId, Location)],
    words: Tokens<'_, '_>,
) -> SmallVec<[(Span, &'a str, NameHint<'a>); 8]> {
    let mut result = SmallVec::new();
    for &(id, location) in sites {
        let Ok(program) = book.expression(id).program() else {
            continue;
        };
        for (span, name, hint) in program.name_hints() {
            let mut offset = 0;
            for token in words.iter().filter(|token| {
                token.span.start >= location.span.start && token.span.end <= location.span.end
            }) {
                if (offset..offset + token.text.len()).contains(&(span.start as usize)) {
                    let begin = token.span.start + span.start - offset as u32;
                    result.push((
                        Span {
                            start: begin,
                            end: begin + span.end - span.start,
                        },
                        name,
                        hint,
                    ));
                    break;
                }
                offset += token.text.len() + 1;
            }
        }
    }
    result
}

pub(crate) fn compile(
    book: &mut Book,
    docs: &[Document<'_>],
    active: &[bool],
    authored: usize,
    terms: &BTreeMap<(Sym, Sym), Vec<crate::temporal::Layer<Term>>>,
    sites: &mut [(ExprId, Location)],
) {
    let mut refs = std::mem::take(&mut book.references);
    refs.clear();
    sites.sort_unstable_by_key(|(_, location)| (location.file, location.span.start));
    let changes: BTreeMap<_, _> = terms
        .iter()
        .flat_map(|(&(subject, key), layers)| {
            layers.iter().map(move |layer| {
                (
                    (layer.location.file, layer.location.span.start),
                    (subject, key),
                )
            })
        })
        .collect();
    let local_names: BTreeSet<_> = book
        .rules
        .iter()
        .flat_map(|rule| &rule.steps)
        .filter_map(|step| {
            if let Instruction::Let { name, .. } = step.kind {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    let counters: BTreeSet<_> = book
        .rules
        .iter()
        .flat_map(|rule| &rule.steps)
        .filter_map(|step| {
            if let Instruction::Count { name, .. } = step.kind {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    let split = book
        .events
        .partition_point(|event| event.location.file as usize >= authored);
    let mut events = book.events[split..]
        .iter()
        .chain(&book.events[..split])
        .peekable();
    for (file, doc) in docs.iter().enumerate().filter(|(file, _)| active[*file]) {
        let mut compound: Option<(usize, Day)> = None;
        let mut law_end = 0;
        let mut locals: SmallVec<[(Sym, u32); 8]> = SmallVec::new();
        let mut rule = None::<&Rule>;
        let mut step = 0;
        for node in 0..doc.nodes.len() {
            let words = doc.words(node);
            let first = words.at(0).text;
            if matches!(first, "pattern" | "known-as" | "code")
                || doc.nodes[node]
                    .parent_index()
                    .is_some_and(|p| doc.words(p).at(0).text == "code")
            {
                continue;
            }
            if node >= law_end {
                locals.clear();
                rule = None;
            }
            if first == "law" {
                law_end = doc.nodes[node].subtree_end();
                locals.clear();
                rule = book.rules.iter().find(|rule| {
                    rule.location.file as usize == file
                        && rule.location.span.start == doc.nodes[node].span.start
                });
                step = 0;
            }
            let in_law = node < law_end && first != "law";
            let steps = rule.map_or(&[][..], |rule| rule.steps.as_slice());
            while steps
                .get(step)
                .is_some_and(|step| step.location.span.start < doc.nodes[node].span.start)
            {
                step += 1;
            }
            let local = steps
                .get(step)
                .filter(|step| step.location.span.start == doc.nodes[node].span.start)
                .and_then(|step| match step.kind {
                    Instruction::Let { name, .. } => Some(name),
                    _ => None,
                })
                .zip(words.get(1).map(|token| token.span.start));
            let change = changes.get(&(file as u32, doc.nodes[node].span.start));
            let receiver = change
                .map(|&(subject, _)| subject)
                .or_else(|| subject(book, doc, node));
            let changed_field =
                change.and_then(|&(_, key)| book.names.get_in(Namespace::Value, book.text(key)));
            let now = change.and_then(|_| words.iter().position(|word| word.text == "now"));
            let parent = doc.nodes[node]
                .parent_index()
                .map(|parent| doc.words(parent));
            let property = parent.is_some_and(|parent| {
                declaration(parent).is_some() && parent.at(0).text != "contract"
            }) && !in_law
                && declaration(words).is_none()
                && !matches!(first, "has" | "law" | "also" | "share");
            let slot = receiver.and_then(|receiver| {
                changed_field
                    .or_else(|| book.names.get_in(Namespace::Value, first))
                    .and_then(|key| crate::schema::slot(book, receiver, key))
            });
            let word_property = (property || change.is_some())
                && slot.is_some_and(|slot| matches!(slot.range, Range::Words(_)));
            let entity_property = property
                && (matches!(first, "owner" | "member" | "via" | "at")
                    || slot.is_some_and(|slot| matches!(slot.range, Range::Kinds(_))));
            let owner_constraint = property
                && first == "owner"
                && receiver.is_some_and(|name| book.definitions[&name].sort == Sort::Kind);
            let site = (file as u32, doc.nodes[node].span.start);
            while events
                .peek()
                .is_some_and(|e| (e.location.file, e.location.span.start) < site)
            {
                events.next();
            }
            let event = events
                .peek()
                .copied()
                .filter(|e| (e.location.file, e.location.span.start) == site);
            if compound.is_some_and(|(end, _)| node >= end) {
                compound = None
            }
            if let Some(event) = event.filter(|e| matches!(e.action, Action::Compound(_))) {
                compound = Some((doc.nodes[node].subtree_end(), event.day));
            }
            let day = event.map(|e| e.day).or(compound.map(|(_, day)| day));
            let begin =
                sites.partition_point(|(_, location)| (location.file, location.span.start) < site);
            let end = sites.partition_point(|(_, location)| {
                (location.file, location.span.start) < (file as u32, doc.nodes[node].span.end)
            });
            let expressions = &sites[begin..end];
            let names = hints(book, expressions, words);
            let evaluation_site = if in_law {
                rule.map_or(EvaluationSite::CallerDependentTerm, |rule| {
                    EvaluationSite::Law(rule.trigger)
                })
            } else if property
                || change.is_some()
                || parent.is_some_and(|parent| parent.at(0).text == "param")
            {
                EvaluationSite::CallerDependentTerm
            } else {
                EvaluationSite::OrdinarySource
            };
            let scope = rule.map_or(book.scopes[file], |rule| rule.scope);
            for (index, token) in words.iter().enumerate() {
                if token.kind != Kind::Word {
                    continue;
                }
                let decl = index == 1 && declaration(words).is_some();
                let kind_position = (index > 0 && words.at(index - 1).text == ":")
                    || owner_constraint && index > 0
                    || first == "on"
                        && index == 1
                        && parent.is_some_and(|parent| parent.at(0).text == "code")
                    || first == "has" && index >= 2 && words.at(2).text != "one";
                let local_decl = in_law && first == "let" && index == 1 && local.is_some();
                let mut local_origin = local
                    .filter(|_| local_decl)
                    .map(|(_, start)| (start, token.span));
                let metadata_key = property && index == 0
                    || first == "has" && index == 1
                    || now.is_some_and(|now| index == now + 1);
                let purpose_label = in_law
                    && index > 0
                    && words.at(index - 1).text == "as"
                    && words.iter().any(|word| word.text == "owe");
                let label =
                    in_law && index > 0 && words.at(index - 1).text == "as" && !purpose_label;
                let direct_endpoint = words.iter().enumerate().any(|(arrow, word)| {
                    matches!(word.text, "->" | "<-")
                        && (index + 1 == arrow
                            && !(index == 0 && matches!(first, "derive" | "also"))
                            || index == arrow + 1)
                }) || in_law
                    && index > 0
                    && words.at(index - 1).text == "to"
                    && words.iter().any(|word| word.text == "owe");
                if metadata_key
                    || index == 0 && doc.nodes[node].parent_index().is_none()
                    || (!decl
                        && index == 0
                        && matches!(
                            first,
                            "account"
                                | "asset"
                                | "entity"
                                | "kind"
                                | "purpose"
                                | "contract"
                                | "has"
                                | "law"
                                | "param"
                        ))
                {
                    continue;
                }
                let parsed = names.iter().find(|(span, _, _)| {
                    span.start == token.span.start
                        || span.start == token.span.start + 1 && token.text.starts_with('-')
                });
                if first == "param" && index == 1 {
                    if let Ok(parameter) = book.parameter_in(book.scopes[file], token.text)
                        && parameter.location
                            == (Location {
                                file: file as u32,
                                span: doc.nodes[node].span,
                            })
                    {
                        refs.push(Reference {
                            target: ReferenceTarget::ParameterDeclaration(parameter.name),
                            location: Location {
                                file: file as u32,
                                span: token.span,
                            },
                        });
                    } else {
                        add(
                            &mut refs,
                            None,
                            ReferenceKind::Literal,
                            Location {
                                file: file as u32,
                                span: token.span,
                            },
                        );
                    }
                    continue;
                }
                if let Some(&(span, name, NameHint::ParameterLookup)) = parsed {
                    let target = if matches!(evaluation_site, EvaluationSite::CallerDependentTerm) {
                        ReferenceTarget::ParameterLateBound
                    } else {
                        book.parameter_in(scope, name)
                            .map_or(ReferenceTarget::ParameterUnresolved, |parameter| {
                                ReferenceTarget::ParameterUse(parameter.name)
                            })
                    };
                    refs.push(Reference {
                        target,
                        location: Location {
                            file: file as u32,
                            span,
                        },
                    });
                    continue;
                }
                let expression =
                    in_law && index > 0 && !label && !local_decl && !matches!(first, "on")
                        || property && !entity_property && !word_property
                        || !expressions.is_empty();
                let raw = token.text.trim_start_matches('-');
                let base = raw.split_once('.').map_or(raw, |(base, _)| base);
                let prefix = token.text.len() - raw.len() + usize::from(base.starts_with('#'));
                let text = base.trim_start_matches('#');
                let whole = Location {
                    file: file as u32,
                    span: Span {
                        start: token.span.start + prefix as u32,
                        end: token.span.start + (token.text.len() - raw.len() + base.len()) as u32,
                    },
                };
                let leaf = text.rsplit('/').next().unwrap_or(text);
                let location = Location {
                    file: file as u32,
                    span: Span {
                        start: whole.span.end - leaf.len() as u32,
                        end: whole.span.end,
                    },
                };
                let endpoint = matches!(
                    parsed.map(|(_, _, hint)| hint),
                    Some(NameHint::Endpoint | NameHint::Unit)
                ) || !expression
                    || direct_endpoint;
                let mut kind = if decl {
                    ReferenceKind::Declaration
                } else {
                    ReferenceKind::Use
                };
                let space = if token.text.starts_with('#')
                    || decl && first == "purpose"
                    || purpose_label
                    || first == "budget" && index == 1
                {
                    Namespace::Purpose
                } else if kind_position || decl && first == "kind" {
                    Namespace::Kind
                } else if decl && first == "contract" {
                    Namespace::Contract
                } else {
                    Namespace::Value
                };
                let mut name = if decl || space != Namespace::Value {
                    book.names.get_in(space, text)
                } else {
                    value_name(book, text, day, endpoint)
                };
                if local_decl {
                    kind = ReferenceKind::Local;
                    name = book.names.get_in(Namespace::Value, text)
                } else if in_law && index == 0
                    || first == "law" && index == 1
                    || in_law && first == "on" && index == 1
                    || label
                    || first == "code" && index > 0
                    || parent.is_some_and(|parent| parent.at(0).text == "param")
                        && index < crate::compile::parameter_value_start(words)
                    || word_property && (change.is_none() || now.is_some_and(|now| index > now + 1))
                    || first == "has"
                        && (words.at(2).text == "one" && index >= 4
                            || words
                                .iter()
                                .position(|word| {
                                    matches!(word.text, "optional" | "some" | "many" | "by")
                                })
                                .is_some_and(|start| index >= start))
                {
                    kind = ReferenceKind::Literal
                } else if direct_endpoint
                    && words.iter().any(|word| matches!(word.text, "->" | "<-"))
                    && (in_law || first == "also")
                    && (matches!(text, "self" | "owner" | "from" | "to")
                        || property_binding(book, receiver, text).is_some())
                {
                    kind = property_binding(book, receiver, text).unwrap_or(ReferenceKind::Literal);
                } else if expression
                    && !decl
                    && !kind_position
                    && !entity_property
                    && !direct_endpoint
                    && !purpose_label
                {
                    let Some(&(parsed_span, parsed_name, hint)) = parsed else {
                        continue;
                    };
                    let bound = [(parsed_name, parsed_span), (text, whole.span)]
                        .into_iter()
                        .find_map(|(text, span)| {
                            let name = book.names.get_in(Namespace::Value, text)?;
                            let &(name, start) =
                                locals.iter().rev().find(|(local, _)| *local == name)?;
                            Some((name, start, span))
                        });
                    let context =
                        ContextName::lookup(text).map(|name| name.availability(evaluation_site));
                    if matches!(hint, NameHint::Lookup) {
                        kind = ReferenceKind::Literal;
                    } else if space == Namespace::Purpose
                        || matches!(hint, NameHint::Endpoint | NameHint::Unit)
                    {
                    } else if matches!(text, "empty" | "true" | "false") {
                        kind = ReferenceKind::Literal
                    } else if let Some((bound, start, span)) = bound {
                        kind = ReferenceKind::Local;
                        name = Some(bound);
                        local_origin = Some((start, span));
                    } else if let Some(availability) = context {
                        kind = match availability {
                            Availability::CallerDependent => ReferenceKind::LateBound,
                            Availability::Available | Availability::Unavailable => ReferenceKind::Literal,
                        };
                    } else if (property || change.is_some() || parent.is_some_and(|parent| parent.at(0).text == "param"))
                        && name.is_some_and(|name| local_names.contains(&name))
                        && !matches!(hint, NameHint::Unit | NameHint::Endpoint)
                    {
                        kind = ReferenceKind::LateBound;
                    } else if match hint {
                            NameHint::Literal => true,
                            NameHint::Compare {
                                other,
                                membership: false,
                            } => field_words(book, receiver, other, text),
                            NameHint::Parameter(parameter) => book.parameters.values().any(|p| {
                                book.text(p.name).rsplit("::").next() == Some(parameter)
                                    && p.variants
                                        .keys()
                                        .any(|key| key.iter().any(|&word| book.text(word) == text))
                            }),
                            _ => false,
                        }
                        || property_binding(book,receiver,text)==Some(ReferenceKind::Literal)
                    {
                        kind = ReferenceKind::Literal
                    } else if property_binding(book,receiver,text)==Some(ReferenceKind::LateBound) {
                        kind=ReferenceKind::LateBound
                    } else if let Some(ty) = book.names.get_in(Namespace::Kind, text).filter(|_| {
                        book.names
                            .get_in(Namespace::Value, text)
                            .is_none_or(|name| !book.definitions.contains_key(&name))
                    }) {
                        name = Some(ty)
                    } else if name.is_some_and(|name| counters.contains(&name))
                        || property && (text=="balance" || name.is_some_and(|name| local_names.contains(&name)))
                        || !raw.contains('.') && book.definitions.values().flat_map(|d|&d.slots).any(|slot|matches!(&slot.range,Range::Words(words) if words.iter().any(|&word|book.text(word)==text)))
                    {
                        kind = ReferenceKind::LateBound
                    }
                    if file >= authored
                        && name.is_some_and(|name| {
                            book.definitions.get(&name).is_some_and(|d| {
                                d.name.namespace() == Namespace::Value
                                    && (d.location.file as usize) < authored
                                    && d.anchor != Anchor::default()
                            })
                        })
                    {
                        kind = ReferenceKind::Literal
                    }
                }
                if let Some(event) = event.filter(|_| index == 1)
                    && event.from.namespace() == Namespace::Contract
                {
                    name = Some(event.from)
                }
                if name.is_none()
                    && space == Namespace::Value
                    && kind == ReferenceKind::Use
                    && let Some(raw) = book.names.get_in(Namespace::Value, text)
                {
                    name = Some(raw);
                    kind = ReferenceKind::Unresolved;
                }
                if name.is_none() && !expression && kind != ReferenceKind::Literal {
                    continue;
                }
                if let Some((origin, span)) = local_origin {
                    refs.push(Reference {
                        target: if local_decl {
                            ReferenceTarget::LocalDeclaration(origin)
                        } else {
                            ReferenceTarget::LocalUse(origin)
                        },
                        location: Location {
                            file: file as u32,
                            span,
                        },
                    });
                } else {
                    add(&mut refs, name, kind, location);
                }
                if let Some(name) = name.filter(|_| kind.is_symbol()) {
                    qualifiers(book, &mut refs, name, whole, text);
                    if decl && first == "account" && !words.iter().any(|t| t.text == ":") {
                        add(
                            &mut refs,
                            Some(book.definitions[&name].kind),
                            ReferenceKind::ImplicitKind,
                            location,
                        );
                    }
                }
            }
            if let Some(local) = local.filter(|_| in_law && first == "let") {
                locals.push(local);
            }
        }
    }
    refs.shrink_to_fit();
    book.references = refs;
}
