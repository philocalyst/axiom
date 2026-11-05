//! Source bindings are emitted by the compiler's grammar and the expression
//! tree. Linking resolves forward names; it never reparses statement grammar.
use crate::{
    Day, Span,
    expr::{Availability, ContextName, EvaluationSite, Fact, NameRole, NameUse, NameUseKind},
    model::*,
    schema::Range,
};
use axiom_syntax::Document;
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum Origin {
    #[default]
    Journal,
    Law(Location),
    Also(Location),
    Term,
}
impl Origin {
    fn law(self) -> Option<Location> {
        match self {
            Self::Law(at) | Self::Also(at) => Some(at),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PartyRole {
    End,
    Party,
    DefaultParty,
}
#[derive(Clone, Debug)]
pub(crate) struct Context {
    pub origin: Origin,
    pub receiver: Option<Sym>,
    pub site: EvaluationSite,
    pub day: Option<Day>,
    pub lexical: Option<std::num::NonZeroU32>,
    pub local_end: u32,
    pub inputs: Option<InputSchemaId>,
}
impl Default for Context {
    fn default() -> Self {
        Self {
            origin: Origin::Journal,
            receiver: None,
            site: EvaluationSite::OrdinarySource,
            day: None,
            lexical: None,
            local_end: 0,
            inputs: None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum SourceKind {
    Endpoint(PartyRole),
    Expression(ExprId),
    Condition(ExprId),
    LocalInitializer(ExprId, u32),
    Property(ExprId, Sym),
    Term(Sym, Sym),
    ParameterUse,
}
#[derive(Clone, Debug)]
pub(crate) struct SourceUse {
    pub location: Location,
    pub context: Context,
    pub kind: SourceKind,
}
pub(crate) fn resolve(
    book: &mut Book,
    docs: &[Document<'_>],
    authored: usize,
    uses: Vec<SourceUse>,
    control: &impl axiom_syntax::Control,
) -> Result<(), axiom_syntax::Cancelled> {
    let mut refs = std::mem::take(&mut book.references);
    let mut diagnostics = Vec::new();
    let mut rejected = BTreeSet::new();
    let mut analysis = Analysis {
        nodes: Vec::new(),
        locals: Vec::new(),
        control,
    };
    let local_names: BTreeSet<_> = book
        .steps
        .iter()
        .filter_map(|s| {
            if let Instruction::Let { name, .. } = s.kind {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    let counters: BTreeSet<_> = book
        .steps
        .iter()
        .filter_map(|s| {
            if let Instruction::Count { name, .. } = s.kind {
                Some(name)
            } else {
                None
            }
        })
        .collect();
    let resolver = Resolver {
        book,
        authored,
        local_names: &local_names,
        counters: &counters,
    };
    let mut uses = uses.into_iter();
    while let Some(SourceUse {
        kind,
        location,
        mut context,
    }) = uses.next()
    {
        control.checkpoint()?;
        if let Some(receiver) = context
            .receiver
            .filter(|s| s.namespace() == Namespace::Value)
        {
            context.receiver = book
                .bound_name(book.text(receiver), context.day)
                .ok()
                .flatten();
        }
        match kind {
            SourceKind::Term(name, key) => {
                let slot = context
                    .receiver
                    .and_then(|s| crate::schema::slot(book, s, key));
                let kind = if slot.is_some_and(|s| matches!(s.range, Range::Words(_))) {
                    ReferenceKind::Literal
                } else {
                    ReferenceKind::Use
                };
                add(&mut refs, Some(name), kind, location);
            }
            SourceKind::ParameterUse => {
                let text = docs[location.file as usize].text(location.span);
                let target = parameter(
                    book.find_parameter(book.scopes[location.file as usize], text),
                    EvaluationSite::OrdinarySource,
                );
                refs.push(Reference { target, location });
            }
            SourceKind::Endpoint(PartyRole::DefaultParty) => {
                let raw = docs[location.file as usize].text(location.span);
                if let Some(name) = book.names.get_in(Namespace::Value, raw).filter(|name| {
                    book.definitions
                        .get(name)
                        .is_some_and(|d| d.sort == Sort::Entity)
                }) {
                    add(
                        &mut refs,
                        Some(name),
                        ReferenceKind::ImplicitParty,
                        location,
                    );
                }
            }
            SourceKind::Endpoint(_) => endpoint(book, docs, &mut refs, location, &context),
            kind @ (SourceKind::Expression(_)
            | SourceKind::Condition(_)
            | SourceKind::LocalInitializer(_, _)) => {
                let (valid, fact) = resolver.expression(
                    &mut refs,
                    kind,
                    location,
                    &context,
                    &mut diagnostics,
                    &mut analysis,
                )?;
                if let SourceKind::LocalInitializer(_, declaration) = kind {
                    let origin = LocalOrigin {
                        file: location.file,
                        declaration,
                    };
                    if analysis.locals.is_empty() {
                        analysis.locals.push((origin, Fact::Deferred));
                        for usage in uses.as_slice() {
                            control.checkpoint()?;
                            if let SourceKind::LocalInitializer(_, declaration) = usage.kind {
                                analysis.locals.push((
                                    LocalOrigin {
                                        file: usage.location.file,
                                        declaration,
                                    },
                                    Fact::Deferred,
                                ));
                            }
                        }
                        control.checkpoint()?;
                        analysis.locals.sort_unstable_by_key(|entry| entry.0);
                        control.checkpoint()?;
                        analysis.locals.dedup_by_key(|entry| entry.0);
                    }
                    let index = analysis
                        .locals
                        .binary_search_by_key(&origin, |entry| entry.0)
                        .expect("local initializer key was collected from this source-use tape");
                    analysis.locals[index].1 = fact;
                }
                if !valid && let Some(at) = context.origin.law() {
                    rejected.insert((at.file, at.span.start));
                }
            }
            SourceKind::Property(id, key) => {
                let slot = context
                    .receiver
                    .and_then(|s| crate::schema::slot(book, s, key));
                let field = book.text(key);
                if let Some(subject) = context.receiver
                    && matches!(
                        book.property_expression(subject, key, id, context.day.unwrap_or(Day::MIN)),
                        PropertyRef::Value(crate::expr::Value::Bool(_))
                    )
                {
                    if let Ok(arguments) = book.arguments(id) {
                        for argument in arguments.iter() {
                            argument.visit_name_uses(|use_| {
                                let span = use_.span();
                                add(
                                    &mut refs,
                                    None,
                                    ReferenceKind::Literal,
                                    Location {
                                        file: location.file,
                                        span: Span {
                                            start: location.span.start + span.start,
                                            end: location.span.start + span.end,
                                        },
                                    },
                                );
                            });
                        }
                    }
                    continue;
                }
                let words = slot.is_some_and(|s| matches!(s.range, Range::Words(_) | Range::Bool));
                let entity = matches!(field, "owner" | "member" | "via" | "at")
                    || slot.is_some_and(|s| matches!(s.range, Range::Kinds(_)));
                if slot.is_some() || entity {
                    if let Ok(arguments) = book.arguments(id) {
                        let width = 1 + usize::from(slot.is_some_and(|slot| slot.weight.is_some()));
                        for (index, argument) in arguments.iter().enumerate() {
                            control.checkpoint()?;
                            let value = index % width == 0;
                            argument.visit_name_uses(|use_| {
                                let span = use_.span();
                                let at = Location {
                                    file: location.file,
                                    span: Span {
                                        start: location.span.start + span.start,
                                        end: location.span.start + span.end,
                                    },
                                };
                                if value && words {
                                    add(&mut refs, None, ReferenceKind::Literal, at);
                                } else if value
                                    && field == "owner"
                                    && context
                                        .receiver
                                        .is_some_and(|s| book.definitions[&s].sort == Sort::Kind)
                                {
                                    add(
                                        &mut refs,
                                        book.names.get_in(Namespace::Kind, use_.text()),
                                        ReferenceKind::Use,
                                        at,
                                    );
                                } else if value && entity && argument.atom_name().is_some() {
                                    endpoint(book, docs, &mut refs, at, &context);
                                } else if use_
                                    .value_kind(Some(&book.names))
                                    .is_some_and(|(role, _)| role == crate::expr::NameRole::Unit)
                                {
                                    add(
                                        &mut refs,
                                        book.names.get_in(Namespace::Value, use_.text()),
                                        ReferenceKind::Use,
                                        at,
                                    );
                                } else if value
                                    && slot.is_some_and(|slot| matches!(slot.range, Range::Kind))
                                {
                                    add(
                                        &mut refs,
                                        book.names.get_in(Namespace::Kind, use_.text()),
                                        ReferenceKind::Use,
                                        at,
                                    );
                                } else if value
                                    && slot.is_some_and(|slot| matches!(slot.range, Range::Purpose))
                                {
                                    add(
                                        &mut refs,
                                        book.names.get_in(
                                            Namespace::Purpose,
                                            use_.text().trim_start_matches('#'),
                                        ),
                                        ReferenceKind::Use,
                                        at,
                                    );
                                } else {
                                    add(
                                        &mut refs,
                                        book.names.get_in(Namespace::Value, use_.text()),
                                        ReferenceKind::Use,
                                        at,
                                    );
                                }
                            });
                        }
                    }
                } else {
                    resolver.expression(
                        &mut refs,
                        SourceKind::Property(id, key),
                        location,
                        &context,
                        &mut diagnostics,
                        &mut analysis,
                    )?;
                }
            }
        }
    }
    drop(uses);
    book.references = refs;
    book.diagnostics.extend(diagnostics);
    let rules = book.rules.len();
    book.rules
        .retain(|rule| !rejected.contains(&(rule.location.file, rule.location.span.start)));
    if book.rules.len() != rules {
        // Linking drops entire invalid laws before canonical identities exist.
        // Compact surviving written ranges in place, just as their old Vecs were dropped.
        let mut next = 0;
        for rule in &mut book.rules {
            let first = next;
            for old in rule.steps.clone() {
                book.steps.swap(next, old);
                next += 1;
            }
            rule.steps = first..next;
        }
        book.steps.truncate(next);
    }
    Ok(())
}

fn local(
    book: &Book,
    refs: &[Reference],
    context: &Context,
    text: &str,
    at: Location,
) -> Option<LocalOrigin> {
    let candidate = book
        .lexical(context.lexical?, at.span.start)
        .lookup_in(&refs[..context.local_end as usize], text)?;
    match candidate.binding {
        Binding::Local(origin) => Some(origin),
        _ => None,
    }
}
pub(crate) fn selected(text: &str, location: Location) -> (&str, Location, Location) {
    let prefix = usize::from(text.starts_with('#'));
    let text = &text[prefix..];
    let head = text.split('.').next().unwrap();
    let whole = Location {
        file: location.file,
        span: Span {
            start: location.span.start + prefix as u32,
            end: location.span.start + prefix as u32 + head.len() as u32,
        },
    };
    let leaf = head.rsplit('/').next().unwrap();
    (
        head,
        whole,
        Location {
            file: whole.file,
            span: Span {
                start: whole.span.end - leaf.len() as u32,
                end: whole.span.end,
            },
        },
    )
}
fn endpoint(
    book: &Book,
    docs: &[Document<'_>],
    refs: &mut Vec<Reference>,
    location: Location,
    context: &Context,
) {
    let raw = docs[location.file as usize].text(location.span);
    let (text, whole, leaf) = selected(raw, location);
    if matches!(context.site, EvaluationSite::Law(_))
        && (ContextName::lookup(text).is_some()
            || property_binding(book, context.receiver, text).is_some())
    {
        add(
            refs,
            None,
            property_binding(book, context.receiver, text).unwrap_or(ReferenceKind::Literal),
            leaf,
        );
        return;
    }
    let name = if raw.starts_with('#') {
        book.names.get_in(Namespace::Purpose, text)
    } else {
        value_name(book, text, context.day, true)
    };
    if let Some(name) = name {
        let kind = if book.definitions.get(&name).is_some_and(|d| {
            d.sort == Sort::Entity && d.location == location && d.anchor != Anchor::default()
        }) {
            ReferenceKind::Declaration
        } else {
            ReferenceKind::Use
        };
        add(refs, Some(name), kind, leaf);
        qualifiers(book, refs, name, whole, text);
    } else if let Some(name) = book.names.get_in(Namespace::Value, text) {
        add(refs, Some(name), ReferenceKind::Unresolved, leaf);
    }
}
fn parameter(
    found: Result<Option<&Parameter>, crate::expr::Error>,
    site: EvaluationSite,
) -> ReferenceTarget {
    if matches!(site, EvaluationSite::CallerDependentTerm) {
        ReferenceTarget::ParameterLateBound
    } else {
        found
            .ok()
            .flatten()
            .map_or(ReferenceTarget::ParameterUnresolved, |p| {
                ReferenceTarget::ParameterUse(p.name)
            })
    }
}
struct Analysis<'a, C> {
    nodes: Vec<Fact>,
    locals: Vec<(LocalOrigin, Fact)>,
    control: &'a C,
}
struct Resolver<'a> {
    book: &'a Book,
    authored: usize,
    local_names: &'a BTreeSet<Sym>,
    counters: &'a BTreeSet<Sym>,
}
impl Resolver<'_> {
    fn expression<C: axiom_syntax::Control>(
        &self,
        refs: &mut Vec<Reference>,
        kind: SourceKind,
        location: Location,
        context: &Context,
        diagnostics: &mut Vec<Diagnostic>,
        analysis: &mut Analysis<'_, C>,
    ) -> Result<(bool, Fact), axiom_syntax::Cancelled> {
        let (id, condition) = match kind {
            SourceKind::Expression(id)
            | SourceKind::LocalInitializer(id, _)
            | SourceKind::Property(id, _) => (id, false),
            SourceKind::Condition(id) => (id, true),
            _ => unreachable!("only expression uses are analyzed"),
        };
        let facts = &mut analysis.nodes;
        let locals = &analysis.locals;
        let control = analysis.control;
        let book = self.book;
        let authored = self.authored;
        let program = match book.expression(id).program() {
            Ok(program) => program,
            Err(crate::expr::Error::Cancelled) => return Err(axiom_syntax::Cancelled),
            Err(error) => {
                // Opaque static/dated properties retain their own interpretation.
                if !matches!(kind, SourceKind::Property(..)) && context.origin != Origin::Term {
                    diagnostics.push(Diagnostic::error(Code::Syntax, location, error.to_string()));
                }
                return Ok((false, Fact::Invalid));
            }
        };
        program.fact_storage(facts);
        let mut valid = true;
        let scope = book.scopes[location.file as usize];
        let bindings = context
            .inputs
            .and_then(|schema_id| {
                let schema = &book.promises.schemas[schema_id.0.get() as usize - 1];
                let programs = &book.promises.programs
                    [schema.programs.start as usize..schema.programs.end as usize];
                let index = programs.binary_search_by_key(&id, |p| p.expression).ok()?;
                let range = &programs[index].bindings;
                Some(&book.promises.bindings[range.start as usize..range.end as usize])
            })
            .unwrap_or(&[]);
        program.visit_name_uses(|use_| {
            let input = bindings
                .binary_search_by_key(&use_.node, |binding| binding.node)
                .ok()
                .map(|i| bindings[i]);
            if use_.ambiguous(&book.names) {
                let span = use_.span();
                let symbol = NameRole::Kind
                    .literal(&book.names, use_.text())
                    .or_else(|| input.map(|binding| book.input(binding.input).name))
                    .or_else(|| book.names.get(use_.text()))
                    .unwrap_or(Sym(0));
                let end = input.map_or(span.end, |binding| {
                    span.start + book.text(book.input(binding.input).name).len() as u32
                });
                refs.push(Reference {
                    target: ReferenceTarget::LateBound(symbol),
                    location: Location {
                        file: location.file,
                        span: Span {
                            start: location.span.start + span.start,
                            end: location.span.start + end,
                        },
                    },
                });
                facts[use_.node as usize] = Fact::Deferred;
                return;
            }
            let mut use_ = use_;
            use_.kind = use_.ordinary();
            if let Some(binding) = input {
                let unit = book.input(binding.input).unit;
                facts[use_.node as usize] = match binding.access {
                    InputAccess::Unit => Fact::Unit(unit.unwrap_or(Sym(0))),
                    InputAccess::Amount => unit.map_or(Fact::Deferred, |u| {
                        Fact::Numeric(crate::dimension::Dim::Of(u))
                    }),
                };
                return; // The input compiler already emitted this exact scoped binding.
            }
            let span = use_.span();
            let at = Location {
                file: location.file,
                span: Span {
                    start: location.span.start + span.start,
                    end: location.span.start + span.end,
                },
            };
            if at.span.end > location.span.end {
                return;
            }
            let raw = use_.text();
            let (text, whole, leaf) = selected(raw, at);
            let (mut target, selected) = match use_.kind {
                NameUseKind::ParameterLookup => {
                    (parameter(book.find_parameter(scope, raw), context.site), at)
                }
                NameUseKind::Lookup(crate::expr::ArgumentLookup::Code) => (
                    book.names
                        .get_in(Namespace::Value, raw)
                        .map_or(ReferenceTarget::Literal, ReferenceTarget::Use),
                    at,
                ),
                NameUseKind::Lookup(_) => (ReferenceTarget::Literal, at),
                NameUseKind::Endpoint => (
                    value_name(book, text, context.day, true)
                        .map_or(ReferenceTarget::Unresolved(Sym(0)), ReferenceTarget::Use),
                    leaf,
                ),
                NameUseKind::Value {
                    role: NameRole::System,
                    ..
                } => {
                    if book.system_named(raw).is_none() {
                        diagnostics.push(Diagnostic::error(
                            Code::UnknownName,
                            at,
                            format!("unknown system `{raw}`"),
                        ));
                        valid = false;
                    }
                    (ReferenceTarget::Literal, at)
                }
                NameUseKind::Value { .. } | NameUseKind::FirstParameterKey(_) => {
                    self.value(refs, use_, at, context)
                }
                NameUseKind::PossibleKind(..) => unreachable!("uncertain uses were normalized"),
            };
            if matches!(
                use_.kind,
                NameUseKind::Value {
                    role: NameRole::Residence,
                    ..
                }
            ) {
                let receiver = if raw == "self" {
                    context.receiver
                } else if !raw.contains('.') {
                    match target {
                        ReferenceTarget::Use(name) => Some(name),
                        _ => None,
                    }
                } else {
                    None
                };
                if receiver
                    .and_then(|name| book.definitions.get(&name))
                    .is_some_and(|definition| {
                        definition.sort != Sort::Entity
                            && !(definition.sort == Sort::Kind
                                && book.is_a(definition.name, "entity"))
                    })
                {
                    diagnostics.push(Diagnostic::error(
                        Code::WrongKind,
                        at,
                        "a residence needs an entity",
                    ));
                    valid = false;
                }
            }
            if matches!(
                use_.kind,
                NameUseKind::Value {
                    role: NameRole::Pattern,
                    ..
                }
            ) && !matches!(target, ReferenceTarget::Use(_))
            {
                diagnostics.push(Diagnostic::error(
                    book.constant_name(raw, context.day)
                        .err()
                        .unwrap_or(Code::UnknownName),
                    at,
                    format!("unknown or ambiguous pattern name `{raw}`"),
                ));
                valid = false;
            }
            if matches!(
                use_.kind,
                NameUseKind::Value {
                    role: NameRole::Kind,
                    ..
                }
            ) {
                let code = match target {
                    ReferenceTarget::Use(name) if name.namespace() != Namespace::Kind => {
                        Some(Code::WrongKind)
                    }
                    ReferenceTarget::Unresolved(_) => Some(Code::UnknownName),
                    _ => None,
                };
                if let Some(code) = code {
                    diagnostics.push(Diagnostic::error(
                        code,
                        at,
                        "expected a kind in this total argument",
                    ));
                    valid = false;
                }
            }
            if location.file as usize >= authored
                && let ReferenceTarget::Use(name) = target
            {
                let authored_value = book.definitions.get(&name).is_some_and(|d| {
                    d.name.namespace() == Namespace::Value
                        && (d.location.file as usize) < authored
                        && d.anchor != Anchor::default()
                });
                if authored_value {
                    target = ReferenceTarget::Literal;
                }
            }
            let reference = Reference {
                target,
                location: selected,
            };
            facts[use_.node as usize] = self.fact(use_, &reference, at, context, locals);
            let symbol = reference.symbol().filter(|_| reference.kind().is_symbol());
            refs.push(reference);
            if let Some(name) = symbol {
                qualifiers(book, refs, name, whole, text);
            }
        });
        let fact = program.analyze(facts, condition, &book.names, control, |_, error| {
            let code = if matches!(error, crate::expr::Error::Syntax(_)) {
                Code::Syntax
            } else {
                Code::WrongKind
            };
            diagnostics.push(Diagnostic::error(code, location, error.to_string()));
            valid = false;
        })?;
        Ok((valid, fact))
    }
    fn fact(
        &self,
        usage: NameUse<'_, '_>,
        reference: &Reference,
        at: Location,
        context: &Context,
        locals: &[(LocalOrigin, Fact)],
    ) -> Fact {
        let book = self.book;
        // Source-role errors already have a precise authored diagnostic. Keep
        // their facts invalid so a containing call does not repeat the error.
        if matches!(
            usage.kind,
            NameUseKind::Value {
                role: NameRole::Kind,
                ..
            }
        ) && matches!(reference.target,
                ReferenceTarget::Use(name) if name.namespace() != Namespace::Kind)
        {
            return Fact::Invalid;
        }
        let fact = match reference.target {
            ReferenceTarget::LocalUse(declaration) => locals
                .binary_search_by_key(
                    &LocalOrigin {
                        file: at.file,
                        declaration,
                    },
                    |entry| entry.0,
                )
                .map_or(Fact::Deferred, |index| locals[index].1),
            ReferenceTarget::ParameterUse(name) => book
                .parameters
                .get(&name)
                .map_or(Fact::Deferred, Fact::parameter),
            ReferenceTarget::Use(name) if book.commodities.contains_key(&name) => {
                if matches!(
                    usage.kind,
                    NameUseKind::Value {
                        role: NameRole::Unit,
                        ..
                    }
                ) {
                    Fact::Numeric(crate::dimension::Dim::Of(name))
                } else {
                    Fact::Unit(name)
                }
            }
            ReferenceTarget::Use(name) => Fact::Name(name),
            ReferenceTarget::Literal if matches!(usage.kind, NameUseKind::Lookup(_)) => {
                let NameUseKind::Lookup(lookup) = usage.kind else {
                    unreachable!()
                };
                lookup
                    .get(&book.names, usage.text())
                    .map_or(Fact::Deferred, Fact::Name)
            }
            ReferenceTarget::Literal => match usage.text() {
                "true" | "false"
                    if property_binding(book, context.receiver, usage.text()).is_none() =>
                {
                    Fact::Bool
                }
                "date" | "day" | "today" => Fact::Date,
                "year" | "month" => Fact::Numeric(crate::dimension::Dim::Number),
                "amount"
                    if context
                        .receiver
                        .and_then(|name| book.definitions.get(&name))
                        .is_some_and(|definition| definition.sort == Sort::Kind) =>
                {
                    Fact::Numeric(crate::dimension::Dim::Any)
                }
                _ => Fact::Deferred,
            },
            _ => Fact::Deferred,
        };
        if reference.location.span.end < at.span.end {
            match (usage.text().rsplit_once('.'), fact) {
                (Some((_, "unit")), Fact::Numeric(crate::dimension::Dim::Of(unit))) => {
                    Fact::Unit(unit)
                }
                _ => {
                    let Some((head, field)) = usage.text().split_once('.') else {
                        return Fact::Deferred;
                    };
                    let subject = match reference.target {
                        ReferenceTarget::Use(name) => Some(name),
                        ReferenceTarget::Literal
                            if head == "self" && matches!(context.site, EvaluationSite::Law(_)) =>
                        {
                            context.receiver.filter(|name| {
                                book.definitions
                                    .get(name)
                                    .is_some_and(|d| d.sort != Sort::Purpose)
                            })
                        }
                        _ => None,
                    };
                    let Some(subject) = subject else {
                        return Fact::Deferred;
                    };
                    if !matches!(
                        crate::schema::named_field(book, subject, field),
                        crate::schema::NamedField::Property
                    ) {
                        return Fact::Deferred;
                    }
                    let slot = book
                        .names
                        .get_in(Namespace::Value, field)
                        .and_then(|key| crate::schema::slot(book, subject, key));
                    slot.filter(|slot| slot.cardinality == crate::schema::Cardinality::One)
                        .filter(|_| !(head == "self" && matches!(field, "cost" | "basis")))
                        .map_or(Fact::Deferred, |slot| Fact::range(&slot.range))
                }
            }
        } else {
            fact
        }
    }
    fn value(
        &self,
        refs: &[Reference],
        usage: NameUse<'_, '_>,
        at: Location,
        context: &Context,
    ) -> (ReferenceTarget, Location) {
        let book = self.book;
        let local_names = self.local_names;
        let counters = self.counters;
        let raw = usage.text();
        let (text, whole, leaf) = selected(raw, at);
        let (role, key) = usage
            .value_kind(Some(&book.names))
            .expect("ordinary value use");
        use ReferenceTarget::*;
        let known = book.names.get_in(Namespace::Value, text);
        let late = || (LateBound(known.unwrap_or(Sym(0))), leaf);
        if let Some(kind) = role.literal(&book.names, raw) {
            return (Use(kind), at);
        }
        if raw.starts_with('#') {
            return (
                book.names
                    .get_in(Namespace::Purpose, text)
                    .map_or(Unresolved(Sym(0)), Use),
                leaf,
            );
        }
        if role == NameRole::Unit {
            return (known.map_or(Unresolved(Sym(0)), Use), leaf);
        }
        if role == NameRole::Pattern {
            return (
                book.constant_name(raw, context.day)
                    .ok()
                    .flatten()
                    .map_or(Unresolved(Sym(0)), Use),
                at,
            );
        }
        if let Some(origin) = local(book, refs, context, raw, at) {
            return (LocalUse(origin.declaration), at);
        }
        if let Some(origin) = local(book, refs, context, text, at) {
            return (LocalUse(origin.declaration), whole);
        }
        if let Some(name) = ContextName::lookup(text) {
            return if name.availability(context.site) == Availability::CallerDependent {
                late()
            } else {
                (Literal, leaf)
            };
        }
        if matches!(context.site, EvaluationSite::CallerDependentTerm)
            && known.is_some_and(|name| local_names.contains(&name))
        {
            return late();
        }
        match property_binding(book, context.receiver, text) {
            Some(ReferenceKind::Literal) => return (Literal, leaf),
            Some(ReferenceKind::LateBound) => return late(),
            _ => {}
        }
        if known.is_some_and(|name| counters.contains(&name)) {
            return late();
        }
        let scope = book.scopes[at.file as usize];
        match book.find_parameter(scope, text) {
            Ok(None) => {}
            found => return (parameter(found, context.site), leaf),
        }
        let constant = book.constant_name(text, context.day).ok().flatten();
        if let Some(name) = constant.filter(|name| book.definitions.contains_key(name)) {
            return (Use(name), leaf);
        }
        if matches!(raw, "true" | "false") {
            return (Literal, at);
        }
        let word = raw == text
            && key.is_some_and(|(callee, index)| {
                book.parameter_word(scope, callee, Some(index), text)
                    .is_some()
            });
        if word {
            return (Literal, leaf);
        }
        if let Some(name) = constant {
            return (Use(name), leaf);
        }
        (Unresolved(known.unwrap_or(Sym(0))), leaf)
    }
}

fn property_binding(book: &Book, receiver: Option<Sym>, field: &str) -> Option<ReferenceKind> {
    let receiver = receiver?;
    if book.property(receiver, field).is_some() {
        return Some(ReferenceKind::Literal);
    }
    let key = book.names.get_in(Namespace::Value, field)?;
    crate::schema::slot(book, receiver, key).map(|slot| {
        if slot.cardinality.min() > 0 {
            ReferenceKind::Literal
        } else {
            ReferenceKind::LateBound
        }
    })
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
pub(crate) fn add(
    refs: &mut Vec<Reference>,
    name: Option<Sym>,
    kind: ReferenceKind,
    location: Location,
) {
    use ReferenceTarget::*;
    let name = name.unwrap_or(Sym(0));
    let target = match kind {
        ReferenceKind::Declaration => Declaration(name),
        ReferenceKind::Use if name == Sym(0) => Unresolved(name),
        ReferenceKind::Use => Use(name),
        ReferenceKind::Qualifier => Qualifier(name),
        ReferenceKind::ImplicitKind => ImplicitKind(name),
        ReferenceKind::ImplicitParty => ImplicitParty(name),
        ReferenceKind::Literal => Literal,
        ReferenceKind::LateBound => LateBound(name),
        ReferenceKind::Unresolved => Unresolved(name),
        ReferenceKind::Local | ReferenceKind::Parameter | ReferenceKind::Input => {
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

#[cfg(test)]
mod cancellation_tests {
    use super::*;
    #[test]
    fn stored_cancelled_program_is_administrative_even_with_a_never_token() {
        let text = "account checking\n  law inspect\n    on out\n    count 1 USD as seen\n";
        let source = Source::new("book.ax", text);
        let mut book = crate::compile(vec![source.clone()]);
        assert!(book.diagnostics.is_empty());
        let start = text.find("1 USD").unwrap();
        let location = Location {
            file: 0,
            span: Span::new(start, start + 5),
        };
        let id = book.store_expression(
            crate::expr::ExpressionSource::file(location).unwrap(),
            "1 USD",
            Err(crate::expr::Error::Cancelled),
        );
        let usage = SourceUse {
            location: Location {
                file: 0,
                span: Span::new(start, start + 5),
            },
            context: Context::default(),
            kind: SourceKind::Expression(id),
        };
        assert_eq!(
            resolve(
                &mut book,
                &[source.document()],
                1,
                vec![usage],
                &axiom_syntax::Never
            ),
            Err(axiom_syntax::Cancelled)
        );
        assert!(book.diagnostics.is_empty());
    }
}
