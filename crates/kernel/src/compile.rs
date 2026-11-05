mod contracts;
pub mod dates;
use dates::DateContext;
#[cfg(test)]
mod expression_ids_tests;
use crate::{
    model::*,
    references::{Context as SourceContext, Origin, PartyRole, SourceKind, SourceUse},
    scalar::{Day, Money, Quantity, Span as CalendarSpan, decimal},
};
use axiom_syntax::{Cancelled, Control, Document, Kind, Never, Tokens};
use hashbrown::{HashTable, hash_table::Entry};
use smallvec::{SmallVec, smallvec};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{BuildHasher, RandomState};

/// A transient index of canonical expression IDs. Source bytes belong only to
/// the Book; equality and resize hashing borrow them for the lookup operation.
#[derive(Default)]
pub(crate) struct ExpressionIds<S = RandomState> {
    ids: HashTable<ExprId>,
    hashes: S,
}
impl<S: BuildHasher> ExpressionIds<S> {
    fn entry<'a>(&'a mut self, book: &Book, text: &str) -> Entry<'a, ExprId> {
        let hash = self.hashes.hash_one(text);
        let hashes = &self.hashes;
        self.ids.entry(
            hash,
            |id| book.expression_text(*id) == text,
            |id| hashes.hash_one(book.expression_text(*id)),
        )
    }
}

pub(crate) fn intern_expression<S: BuildHasher>(
    book: &mut Book,
    ids: &mut ExpressionIds<S>,
    text: &str,
    control: &impl Control,
) -> ExprId {
    *ids.entry(book, text)
        .or_insert_with(|| {
            let code = book
                .code
                .parse(text, crate::expr::ParseMode::Record, control)
                .map(|(parsed, _, _)| parsed);
            let source = book.code.generated(text);
            book.store_expression(source, text, code)
        })
        .get()
}

pub fn compile(sources: Vec<Source>) -> Book {
    compile_controlled(sources, &Never).expect("uncancellable compilation")
}
pub(crate) fn compile_controlled<C: Control>(
    mut sources: Vec<Source>,
    control: &C,
) -> Result<Book, Cancelled> {
    control.checkpoint()?;
    sources.sort_by(|a, b| a.path().cmp(b.path()));
    let mut docs = crate::map(&sources, |source| source.document_controlled(control))
        .into_iter()
        .collect::<Result<Vec<_>, _>>()?;
    control.checkpoint()?;
    let closure = crate::modules::resolve_controlled(&docs, control)?;
    control.checkpoint()?;
    let libraries: Vec<_> = closure
        .libraries
        .iter()
        .map(|module| module.source())
        .collect();
    docs.extend(
        closure
            .libraries
            .iter()
            .map(|module| module.source().document_controlled(control))
            .collect::<Result<Vec<_>, _>>()?,
    );
    let nodes = docs.iter().map(|d| d.nodes.len()).sum();
    let tokens = docs.iter().map(|d| d.tokens().len()).sum();
    let mut c = Compiler {
        control,
        sources: &sources,
        active: &closure.active,
        book: Book {
            address_names: Default::default(),
            sources: sources.clone(),
            libraries,
            scopes: Vec::new(),
            imports: BTreeMap::new(),
            parameter_scope: BTreeMap::new(),
            formats: BTreeMap::new(),
            source_specs: BTreeMap::new(),
            code_rules: Vec::new(),
            patterns: Default::default(),
            names: Names::default(),
            base: Sym(0),
            definitions: BTreeMap::new(),
            properties: Vec::new(),
            commodities: BTreeMap::new(),
            events: Vec::with_capacity(nodes),
            split_ratios: Vec::new(),
            source_parts: 0..0,
            source_index: Default::default(),
            against: Vec::new(),
            computed_amounts: Vec::new(),
            flows: Vec::new(),
            parts: Vec::new(),
            promises: Contracts::default(),
            loan_schedules: Default::default(),
            budgets: Vec::new(),
            filed: Vec::new(),
            rules: Vec::new(),
            steps: Vec::new(),
            parameters: BTreeMap::new(),
            references: Vec::with_capacity(tokens),
            lexical_scopes: Vec::new(),
            diagnostics: closure.diagnostics.clone(),
            relaxed: false,
            expressions: Vec::new(),
            code: Default::default(),
            taxonomy: BTreeMap::new(),
            owners: std::collections::BTreeSet::new(),
            ownership: Default::default(),
            residences: Vec::new(),
            governance: crate::governance::Index::default(),
            terms: BTreeMap::new(),
        },
        expression_ids: ExpressionIds::default(),
        source_uses: Vec::new(),
        reference_context: Default::default(),
        date_context: Default::default(),
        linked_expressions: std::collections::BTreeSet::new(),
        duplicates: HashMap::with_capacity(nodes),
        terms: BTreeMap::new(),
        calendar_checks: Vec::new(),
        deposits: Vec::new(),
        input_scope: None,
        input_programs: BTreeMap::new(),
        written_occurrences: Vec::new(),
        budget_rows: Vec::new(),
        against: Vec::new(),
    };
    c.book.scopes = closure
        .scopes
        .iter()
        .map(|scope| scope.map_or(Sym(0), |name| c.sym(&format!("@system/{name}"))))
        .collect();
    for &(scope, dependency) in &closure.imports {
        let scope = scope.map_or(Sym(0), |name| c.sym(&format!("@system/{name}")));
        let dependency = c.sym(&format!("@system/{dependency}"));
        c.book.imports.entry(scope).or_default().push(dependency);
    }
    c.builtins();
    let order = || {
        (sources.len()..docs.len())
            .chain(0..sources.len())
            .filter(|&file| closure.active[file])
    };
    for file in order() {
        control.checkpoint()?;
        let doc = &docs[file];
        for issue in doc.issues.iter() {
            let location = Location {
                file: file as u32,
                span: issue.span,
            };
            let mut diagnostic = Diagnostic::error(Code::Syntax, location, &issue.message);
            if issue.message.starts_with("indent with spaces") {
                diagnostic.fixes.push(Fix {
                    title: "Replace indentation tabs with spaces".into(),
                    edits: vec![FileEdit {
                        file: file as u32,
                        edit: axiom_syntax::Edit {
                            span: issue.span,
                            text: doc.text(issue.span).replace('\t', "  "),
                        },
                    }],
                });
            }
            c.book.diagnostics.push(diagnostic);
        }
        for node in doc.roots() {
            control.checkpoint()?;
            c.declare(doc, file as u32, node);
            control.checkpoint()?;
        }
    }
    control.checkpoint()?;
    c.book.normalize_properties();
    control.checkpoint()?;
    c.finish_precisions()?;
    for file in order() {
        control.checkpoint()?;
        c.items(&docs[file], file as u32);
        control.checkpoint()?;
    }
    control.checkpoint()?;
    c.occurrence_inputs(&docs);
    control.checkpoint()?;
    c.finish_input_programs();
    control.checkpoint()?;
    c.parameter_scopes();
    control.checkpoint()?;
    c.loan_indexes();
    control.checkpoint()?;
    c.link(&docs)?;
    control.checkpoint()?;
    c.finish_budgets();
    control.checkpoint()?;
    c.check_deposits();
    control.checkpoint()?;
    c.book.computed_amounts.sort_by_key(|value| value.anchor);
    control.checkpoint()?;
    crate::pattern::source::compile(&mut c.book, &docs, &closure.active);
    control.checkpoint()?;
    c.book.references.sort_unstable_by_key(|r| {
        (
            r.location.file,
            r.location.span.start,
            r.location.span.end,
            r.kind() as u8,
            r.symbol(),
        )
    });
    c.book
        .references
        .dedup_by(|a, b| a.target == b.target && a.location == b.location);
    c.book.references.shrink_to_fit();
    c.book.finish_lexical(control)?;
    c.book
        .events
        .sort_unstable_by_key(|event| (crate::ledger::event_order(event), event.anchor));
    control.checkpoint()?;
    c.finish_terms();
    control.checkpoint()?;
    let plans: Vec<_> = c
        .book
        .budgets
        .iter()
        .map(|budget| {
            control.checkpoint()?;
            Ok(crate::budget::Plan::compile(&c.book, budget, control))
        })
        .collect::<Result<Vec<_>, Cancelled>>()?;
    for (budget, plan) in c.book.budgets.iter_mut().zip(plans) {
        budget.recurrence = plan;
    }
    control.checkpoint()?;
    let mut linked: Vec<_> = c.linked_expressions.iter().copied().collect();
    linked.sort_unstable_by(|a, b| c.book.expression_text(*a).cmp(c.book.expression_text(*b)));
    control.checkpoint()?;
    crate::governance::order::sort(&mut c.book, &linked);
    crate::governance::order::steps(&mut c.book, control)?;
    control.checkpoint()?;
    let (governance, diagnostics) = crate::governance::Index::compile(&c.book);
    control.checkpoint()?;
    c.book.owners.extend(governance.households.iter().copied());
    c.book.governance = governance;
    c.book.diagnostics.extend(diagnostics);
    let against = c.against;
    let mut book = c.book;
    drop(docs);
    drop(closure);
    book.sources = sources;
    control.checkpoint()?;
    let against = crate::against::resolve(&mut book, against, control)?;
    let (schedules, diagnostics) = crate::ledger::compile_loans(&book);
    control.checkpoint()?;
    book.loan_schedules = schedules;
    book.diagnostics.extend(diagnostics);
    control.checkpoint()?;
    let (ownership, diagnostics) = crate::ownership::Ownership::compile(&book);
    control.checkpoint()?;
    book.ownership = ownership;
    book.diagnostics.extend(diagnostics);
    if let Err(code) = crate::provenance::compile(&mut book) {
        book.diagnostics.push(Diagnostic::error(
            code,
            Location::default(),
            "source site table exceeds its checked compact domain",
        ));
    } else {
        crate::against::finish(&mut book, against);
    }
    control.checkpoint()?;
    Ok(book)
}
#[derive(Clone, Copy, Eq, PartialEq)]
enum TailPolicy {
    Ordinary,
    Component,
    Split,
    Acquisition,
}
struct Compiler<'a, C: Control = Never> {
    control: &'a C,
    sources: &'a [Source],
    active: &'a [bool],
    book: Book,
    expression_ids: ExpressionIds,
    source_uses: Vec<SourceUse>,
    reference_context: SourceContext,
    date_context: DateContext,
    linked_expressions: std::collections::BTreeSet<ExprId>,
    duplicates: HashMap<[u8; 16], u32>,
    terms: BTreeMap<(Sym, Sym), Vec<crate::temporal::Layer<Term>>>,
    calendar_checks: Vec<(Sym, Anchor, Cadence, Location)>,
    deposits: Vec<Deposit>,
    input_scope: Option<InputSchemaId>,
    input_programs: BTreeMap<(InputSchemaId, ExprId), BoundProgram>,
    written_occurrences: Vec<(u32, usize, usize, DateContext)>,
    budget_rows: Vec<BudgetRow>,
    against: Vec<crate::against::Written>,
}
struct BudgetRow {
    purpose: Sym,
    from: Day,
    until: Day,
    terms: BudgetTerms,
    carries: Option<bool>,
    funding: Option<[(Sym, Location); 2]>,
    anchor: Anchor,
    location: Location,
}
struct Deposit {
    promise: usize,
    amount: Quantity,
    holding: Option<Sym>,
    location: Location,
}
impl<'a, C: Control> Compiler<'a, C> {
    fn with_source_context<R>(
        &mut self,
        context: SourceContext,
        action: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let previous = std::mem::replace(&mut self.reference_context, context);
        let result = action(self);
        self.reference_context = previous;
        result
    }
    fn expression(&mut self, text: &str) -> ExprId {
        intern_expression(&mut self.book, &mut self.expression_ids, text, self.control)
    }

    fn expression_location(tokens: Tokens<'_, '_>, file: u32) -> Option<Location> {
        Some(Location {
            file,
            span: axiom_syntax::Span {
                start: tokens.get(0)?.span.start,
                end: tokens.iter().next_back()?.span.end,
            },
        })
    }
    fn written(&self, tokens: Tokens<'_, '_>, file: u32) -> &'a str {
        Self::expression_location(tokens, file)
            .map_or("", |at| &self.source(file).text()[at.span.range()])
    }
    fn expression_tokens(&mut self, tokens: Tokens<'_, '_>, file: u32) -> ExprId {
        let doc = self.source(file).document();
        let text = self.written(tokens, file);
        *self
            .expression_ids
            .entry(&self.book, text)
            .or_insert_with(|| {
                let code = self
                    .book
                    .code
                    .parse_source(&doc, tokens, crate::expr::ParseMode::Record, self.control)
                    .map(|(parsed, _, _)| parsed);
                let source = crate::expr::ExpressionSource::file(
                    Self::expression_location(tokens, file).unwrap_or(Location {
                        file,
                        span: axiom_syntax::Span::default(),
                    }),
                )
                .expect("expression source file arena exhausted");
                self.book.store_expression(source, text, code)
            })
            .get()
    }
    fn source_expression(&mut self, tokens: Tokens<'_, '_>, file: u32) -> ExprId {
        let id = self.expression_tokens(tokens, file);
        self.expression_use(id, tokens, file);
        id
    }
    fn expression_kind(&mut self, id: ExprId, kind: SourceKind) {
        if let Some(usage) = self.source_uses.last_mut()
            && matches!(usage.kind, SourceKind::Expression(expression) if expression == id)
        {
            usage.kind = kind;
        }
    }
    fn parsed_expression(
        &mut self,
        parsed: crate::expr::Parsed,
        tokens: Tokens<'_, '_>,
        file: u32,
    ) -> ExprId {
        let text = self.written(tokens, file);
        let id = match self.expression_ids.entry(&self.book, text) {
            Entry::Occupied(entry) => {
                self.book.code.rollback(parsed.nodes.start as usize);
                *entry.get()
            }
            Entry::Vacant(entry) => {
                let source = crate::expr::ExpressionSource::file(
                    Self::expression_location(tokens, file).unwrap_or(Location {
                        file,
                        span: axiom_syntax::Span::default(),
                    }),
                )
                .expect("expression source file arena exhausted");
                let id = self.book.store_expression(source, text, Ok(parsed));
                entry.insert(id);
                id
            }
        };
        self.expression_use(id, tokens, file);
        self.linked_expressions.insert(id);
        id
    }
    fn expression_use(&mut self, id: ExprId, tokens: Tokens<'_, '_>, file: u32) {
        if let Some(at) = Self::expression_location(tokens, file) {
            self.input_expression(id, at);
            self.source_use(SourceKind::Expression(id), at);
        }
    }

    fn bind_addresses(&mut self) {
        self.book.address_names =
            crate::addresses::Index::compile(&self.book, address_mentions(&self.book));
    }
    /// Only grammar positions that admit a party introduce entities. Parsed
    /// expression words, locals and enum keys never become global constants.
    fn implied_entities(&mut self, docs: &[Document<'_>]) -> bool {
        let mut mentioned = Vec::new();
        for (order, use_) in self.source_uses.iter().enumerate() {
            let SourceKind::Endpoint(role) = use_.kind else {
                continue;
            };
            if !matches!(use_.context.origin, Origin::Journal | Origin::Also(_)) {
                continue;
            }
            let text = docs[use_.location.file as usize].text(use_.location.span);
            if matches!(text, "self" | "issuer" | "") || text.starts_with('^') {
                continue;
            }
            if self
                .book
                .names
                .get_in(Namespace::Kind, text)
                .is_some_and(|s| self.book.definitions.contains_key(&s))
                || self
                    .book
                    .names
                    .get_in(Namespace::Purpose, text)
                    .is_some_and(|s| self.book.definitions.contains_key(&s))
            {
                continue;
            }
            let bound = match self.book.bound_name(text, use_.context.day) {
                Ok(bound) => bound,
                Err(_) => continue,
            };
            if bound.is_some_and(|s| self.book.definitions.contains_key(&s)) {
                continue;
            }
            mentioned.push((text, order, role, use_));
        }
        if mentioned.is_empty() {
            return false;
        }
        // Every component of a declared path can already denote that tree.
        let known = path_spellings(
            self.book
                .definitions
                .values()
                .filter(|d| !matches!(d.sort, Sort::Contract | Sort::Pattern))
                .map(|d| self.book.text(d.name)),
        );
        let contracts = path_spellings(
            self.book
                .definitions
                .values()
                .filter(|d| d.sort == Sort::Contract)
                .map(|d| self.book.text(d.name)),
        );
        let slots: BTreeSet<_> = self
            .book
            .definitions
            .values()
            .filter(|d| d.sort == Sort::Kind)
            .flat_map(|d| &d.slots)
            .map(|s| self.book.text(s.name))
            .collect();
        mentioned.sort_unstable_by(|a, b| {
            a.0.cmp(b.0).then_with(|| {
                let order = |m: &(&str, usize, PartyRole, &SourceUse)| {
                    if m.2 == PartyRole::DefaultParty {
                        usize::MAX
                    } else {
                        m.1
                    }
                };
                order(a).cmp(&order(b))
            })
        });
        let mut candidates = BTreeMap::new();
        for group in mentioned.chunk_by(|a, b| a.0 == b.0) {
            let (text, _, _, first) = group[0];
            if known.contains(text) {
                continue;
            }
            let party = group.iter().any(|m| m.2 != PartyRole::End);
            if !party && contracts.contains(text) {
                continue;
            }
            if matches!(first.context.origin, Origin::Also(_))
                && first.context.receiver.is_some_and(|s| {
                    self.book
                        .definitions
                        .get(&s)
                        .is_some_and(|d| d.sort == Sort::Kind)
                })
                && slots.contains(text)
            {
                continue;
            }
            if self
                .book
                .scopes
                .iter()
                .any(|&s| self.book.text(s).strip_prefix("@system/") == Some(text))
            {
                continue;
            }
            let name = self
                .book
                .names
                .get_in(Namespace::Value, text)
                .expect("endpoint grammar interns its name");
            candidates.insert(text, (name, first.location));
        }
        // Strict suffixes resolve to the longer implied path. Visit components,
        // rather than comparing every pair of mentioned names.
        let shadowed: BTreeSet<_> = candidates
            .keys()
            .flat_map(|text| text.match_indices('/').map(move |(at, _)| &text[at + 1..]))
            .filter(|suffix| candidates.contains_key(suffix))
            .collect();
        let candidates: Vec<_> = candidates
            .iter()
            .filter(|(text, _)| !shadowed.contains(*text))
            .map(|(&text, &(name, location))| (text, name, location))
            .collect();
        let kind = self.book.names.get_in(Namespace::Kind, "entity").unwrap();
        let mut added = false;
        for (text, name, location) in candidates {
            let mut hash = blake3::Hasher::new();
            hash.update(self.source(location.file).path().as_bytes());
            hash.update(&location.span.start.to_le_bytes());
            hash.update(text.as_bytes());
            let mut bytes = [0; 16];
            bytes.copy_from_slice(&hash.finalize().as_bytes()[..16]);
            let prefixes = text
                .match_indices('/')
                .map(|(at, _)| &text[..at])
                .chain(std::iter::once(text));
            for prefix in prefixes {
                let symbol = if prefix == text {
                    name
                } else {
                    self.book.names.intern(prefix)
                };
                if let std::collections::btree_map::Entry::Vacant(entry) =
                    self.book.definitions.entry(symbol)
                {
                    entry.insert(Definition {
                        name: symbol,
                        kind,
                        sort: Sort::Entity,
                        location: if prefix == text {
                            location
                        } else {
                            Location::default()
                        },
                        anchor: if prefix == text {
                            Anchor(bytes)
                        } else {
                            Anchor::default()
                        },
                        properties: 0..0,
                        is_claim: false,
                        is_debt: false,
                        purposes: PurposeRoots::default(),
                        slots: Vec::new(),
                    });
                    added = true;
                }
            }
        }
        added
    }
    fn source(&self, file: u32) -> &'a Source {
        self.sources
            .get(file as usize)
            .unwrap_or_else(|| self.book.libraries[file as usize - self.sources.len()])
    }
    fn source_use(&mut self, kind: SourceKind, location: Location) {
        let mut context = self.reference_context.clone();
        context.inputs = self.input_scope;
        context.local_end = u32::try_from(self.book.references.len()).expect("reference limit");
        self.source_uses.push(SourceUse {
            kind,
            location,
            context,
        });
    }
    fn known_use(&mut self, name: Sym, location: Location) {
        let mut references = std::mem::take(&mut self.book.references);
        let raw = &self.source(location.file).text()[location.span.range()];
        let (text, whole, leaf) = crate::references::selected(raw, location);
        crate::references::add(&mut references, Some(name), ReferenceKind::Use, leaf);
        crate::references::qualifiers(&self.book, &mut references, name, whole, text);
        self.book.references = references;
    }
    fn declaration_use(&mut self, name: Sym, token: axiom_syntax::Token<'_>, file: u32) {
        let leaf = token.text.rsplit('/').next().unwrap();
        let location = Location {
            file,
            span: axiom_syntax::Span {
                start: token.span.end - leaf.len() as u32,
                end: token.span.end,
            },
        };
        crate::references::add(
            &mut self.book.references,
            Some(name),
            ReferenceKind::Declaration,
            location,
        );
    }
    fn reference(&mut self, space: Namespace, token: axiom_syntax::Token<'_>, file: u32) -> Sym {
        let purpose = space == Namespace::Purpose && token.text.starts_with('#');
        let text = if purpose {
            &token.text[1..]
        } else {
            token.text
        };
        let name = self.in_space(space, text);
        crate::references::add(
            &mut self.book.references,
            Some(name),
            ReferenceKind::Use,
            Location {
                file,
                span: axiom_syntax::Span {
                    start: token.span.start + u32::from(purpose),
                    end: token.span.end,
                },
            },
        );
        name
    }
    fn endpoint(&mut self, token: axiom_syntax::Token<'_>, file: u32) -> Sym {
        if token.kind == Kind::Word {
            self.source_use(
                SourceKind::Endpoint(PartyRole::End),
                Location {
                    file,
                    span: token.span,
                },
            );
        }
        self.sym(token.text)
    }
    fn party(&mut self, token: axiom_syntax::Token<'_>, file: u32) -> Sym {
        self.source_use(
            SourceKind::Endpoint(PartyRole::Party),
            Location {
                file,
                span: token.span,
            },
        );
        self.sym(token.text)
    }
    fn sym(&mut self, text: &str) -> Sym {
        self.book.names.intern(text)
    }
    fn in_space(&mut self, space: Namespace, text: &str) -> Sym {
        self.book.names.intern_in(space, text)
    }
    fn purpose_sym(&mut self, text: &str) -> Sym {
        self.in_space(Namespace::Purpose, text)
    }
    fn contract_sym(&mut self, text: &str) -> Sym {
        self.in_space(Namespace::Contract, text)
    }
    fn error(&mut self, code: Code, location: Location, message: impl Into<String>) {
        self.book
            .diagnostics
            .push(Diagnostic::error(code, location, message));
    }
    fn builtin(&mut self, name: &str, kind: &str, sort: Sort) {
        let namespace = match sort {
            Sort::Kind => Namespace::Kind,
            Sort::Purpose => Namespace::Purpose,
            Sort::Contract => Namespace::Contract,
            Sort::Pattern => Namespace::Pattern,
            _ => Namespace::Value,
        };
        let name = self.in_space(namespace, name);
        let kind = if kind.is_empty() {
            Sym(0)
        } else {
            let parent_space = if sort == Sort::Purpose && kind != "purpose" {
                Namespace::Purpose
            } else {
                Namespace::Kind
            };
            self.in_space(parent_space, kind)
        };
        self.book.definitions.insert(
            name,
            Definition {
                name,
                kind,
                sort,
                location: Location::default(),
                anchor: Anchor::default(),
                properties: 0..0,
                is_claim: false,
                is_debt: false,
                purposes: PurposeRoots::default(),
                slots: Vec::new(),
            },
        );
    }
    fn builtins(&mut self) {
        for root in [
            "asset",
            "debt",
            "entity",
            "owner",
            "thing",
            "commodity",
            "measure",
            "purpose",
            "contract",
            "gauge",
        ] {
            self.builtin(root, "", Sort::Kind);
        }
        for (name, parent) in [
            ("bank", "asset"),
            ("cash", "asset"),
            ("brokerage", "asset"),
            ("security", "commodity"),
            ("currency", "commodity"),
            ("card", "debt"),
            ("credit-card", "debt"),
            ("liability", "debt"),
            ("claim", "asset"),
            ("debt-claim", "debt"),
            ("person", "entity"),
            ("employer", "entity"),
            ("taxpayer", "person"),
            ("restricted", "entity"),
            ("earmark", "restricted"),
        ] {
            self.builtin(name, parent, Sort::Kind);
        }
        // The CLI's embedded standard vocabulary is also available without an
        // explicit import. Match its classes and claim property; declarations
        // still replace these default-anchor bootstrap definitions.
        for (name, parent) in [("receivable", "asset"), ("payable", "debt")] {
            self.builtin(name, parent, Sort::Kind);
            let name = self.book.names.get_in(Namespace::Kind, name).unwrap();
            let claim = self.sym("claim");
            let value = self.expression("");
            self.book.push_property(
                name,
                claim,
                Property {
                    value,
                    location: Location::default(),
                },
            );
        }
        self.builtin("owner", "person", Sort::Kind);
        self.builtin("me", "owner", Sort::Entity);
        self.builtin("market", "entity", Sort::Entity);
        self.builtin("opening", "entity", Sort::Entity);
        self.builtin("?", "entity", Sort::Entity);
        for p in PURPOSE_ROOTS {
            self.builtin(p, "purpose", Sort::Purpose);
        }
        for (p, parent) in [
            ("wages", "income"),
            ("interest", "spending"),
            ("dividend", "income"),
            ("groceries", "spending"),
            ("rent", "spending"),
            ("fees", "spending"),
            ("tax", "spending"),
            ("principal", "transfer"),
            ("purchase", "capital"),
            ("improvement", "capital"),
            ("sale", "capital"),
            ("gifts", "transfer"),
            ("reimbursement", "transfer"),
        ] {
            self.builtin(p, parent, Sort::Purpose);
        }
        for (unit, precision) in [("USD", 2), ("EUR", 2), ("GBP", 2), ("JPY", 0), ("BTC", 8)] {
            self.builtin(unit, "currency", Sort::Commodity);
            let name = self.sym(unit);
            self.book.commodities.insert(
                name,
                Commodity {
                    name,
                    precision,
                    measure: false,
                },
            );
        }
        self.book.base = self.sym("USD");
        for name in [
            "in",
            "out",
            "month",
            "week",
            "ever",
            "year",
            "single",
            "married",
            "head",
            "amount",
            "active",
            "cash",
            "accrual",
            "accrual-rounded",
            "gain",
            "balance",
            "cost",
            "in-service",
            "mid-month",
            "at",
            "deferred",
            "basis",
            "precision",
            "select",
            "purpose",
        ] {
            self.sym(name);
        }
        let amount = self.sym("amount");
        let rate = self.sym("at");
        let contract = self.book.names.get_in(Namespace::Kind, "contract").unwrap();
        self.book
            .definitions
            .get_mut(&contract)
            .unwrap()
            .slots
            .extend([
                crate::schema::Slot {
                    name: amount,
                    range: crate::schema::Range::Amount(None),
                    cardinality: crate::schema::Cardinality::Optional,
                    weight: None,
                    location: Location::default(),
                },
                crate::schema::Slot {
                    name: rate,
                    range: crate::schema::Range::Percent,
                    cardinality: crate::schema::Cardinality::Optional,
                    weight: None,
                    location: Location::default(),
                },
            ]);
    }
    fn anchor(&mut self, file: u32, tokens: Tokens<'_, '_>) -> Anchor {
        let mut h = blake3::Hasher::new();
        h.update(self.source(file).path().as_bytes());
        h.update(&[0]);
        if let Some(code) = tokens.iter().find(|t| t.text.starts_with('^')) {
            h.update(code.text.as_bytes());
        } else {
            for token in tokens.iter() {
                h.update(token.text.as_bytes());
                h.update(&[0]);
            }
        }
        let mut bytes = [0; 16];
        bytes.copy_from_slice(&h.finalize().as_bytes()[..16]);
        let occurrence = self.duplicates.entry(bytes).or_default();
        if *occurrence != 0 {
            h.update(&occurrence.to_le_bytes());
            bytes.copy_from_slice(&h.finalize().as_bytes()[..16]);
        }
        *occurrence += 1;
        Anchor(bytes)
    }
    fn declare(&mut self, doc: &Document<'_>, file: u32, node: usize) {
        let t = doc.words(node);
        let Some(first) = t.get(0).map(|t| t.text) else {
            return;
        };
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        let sort = match first {
            "account" => Sort::Account,
            "entity" => Sort::Entity,
            "asset" => Sort::Asset,
            "commodity" => Sort::Commodity,
            "purpose" => Sort::Purpose,
            "kind" => Sort::Kind,
            "contract" => Sort::Contract,
            "pattern" => Sort::Pattern,
            _ => return,
        };
        let Some(name_token) = t.get(1) else {
            self.error(Code::Syntax, location, "a declaration needs a name");
            return;
        };
        let namespace = match sort {
            Sort::Kind => Namespace::Kind,
            Sort::Purpose => Namespace::Purpose,
            Sort::Contract => Namespace::Contract,
            Sort::Pattern => Namespace::Pattern,
            _ => Namespace::Value,
        };
        let name = if sort == Sort::Pattern {
            crate::pattern::source::name(&mut self.book, file, name_token.text)
        } else {
            self.in_space(namespace, name_token.text)
        };
        if sort == Sort::Pattern {
            let anchor = self.anchor(file, t);
            if let std::collections::btree_map::Entry::Vacant(entry) =
                self.book.definitions.entry(name)
            {
                entry.insert(Definition {
                    name,
                    kind: Sym(0),
                    sort,
                    location,
                    anchor,
                    properties: 0..0,
                    is_claim: false,
                    is_debt: false,
                    purposes: PurposeRoots::default(),
                    slots: Vec::new(),
                });
            } else {
                self.error(Code::Duplicate, location, "pattern is already declared");
            }
            return;
        }
        let root = namespace == Namespace::Purpose && PURPOSE_ROOTS.contains(&self.book.text(name));
        let kind_text = t
            .iter()
            .position(|t| t.text == ":")
            .and_then(|at| t.get(at + 1))
            .map(|t| t.text)
            .unwrap_or(match sort {
                Sort::Account => "bank",
                Sort::Entity => "entity",
                Sort::Asset => "thing",
                Sort::Commodity => "commodity",
                Sort::Purpose => "purpose",
                Sort::Kind => "",
                Sort::Contract => "contract",
                _ => "",
            });
        let parent_space = if sort == Sort::Purpose && kind_text != "purpose" {
            Namespace::Purpose
        } else {
            Namespace::Kind
        };
        let kind = if root {
            self.book.definitions[&name].kind
        } else if kind_text.is_empty() {
            Sym(0)
        } else {
            self.in_space(parent_space, kind_text)
        };
        self.declaration_use(name, name_token, file);
        if !root
            && let Some(at) = t
                .iter()
                .position(|t| t.text == ":")
                .and_then(|at| t.get(at + 1))
        {
            self.reference(parent_space, at, file);
        }
        let anchor = self.anchor(file, t);
        if !root
            && self
                .book
                .definitions
                .get(&name)
                .is_some_and(|d| d.anchor != Anchor::default())
        {
            self.error(
                Code::Duplicate,
                location,
                format!("{} is already declared", name_token.text),
            );
            return;
        }
        if !root && self.book.definitions.contains_key(&name) {
            self.book.properties.retain(|row| row.subject != name);
        }
        let mut slots = Vec::new();
        if let Some(token) = t.iter().find(|t| t.text.starts_with('#')) {
            let purpose = token.text.trim_start_matches('#');
            self.reference(Namespace::Purpose, token, file);
            let key = self.sym("purpose");
            let value = self.expression(purpose);
            self.book
                .push_property(name, key, Property { value, location });
        }
        if let Some(at) = t
            .iter()
            .position(|t| t.text == "at")
            .and_then(|i| t.get(i + 1))
        {
            let key = self.sym("at");
            let value = self.expression(at.text);
            self.book
                .push_property(name, key, Property { value, location });
        }
        for child in doc.children(node) {
            if self.control.cancelled() {
                return;
            }
            let words = doc.words(child);
            if words.at(0).text == "lives" {
                let location = Location {
                    file,
                    span: doc.nodes[child].span,
                };
                let from = words
                    .iter()
                    .position(|token| token.text == "from")
                    .map(|at| {
                        words
                            .get(at + 1)
                            .and_then(|token| token.text.parse::<Day>().ok())
                    });
                let until = words
                    .iter()
                    .position(|token| token.text == "until")
                    .map(|at| {
                        words
                            .get(at + 1)
                            .and_then(|token| token.text.parse::<Day>().ok())
                    });
                if from == Some(None)
                    || until == Some(None)
                    || from.flatten().unwrap_or(Day::MIN) > until.flatten().unwrap_or(Day::MAX)
                {
                    self.error(
                        Code::InvalidDate,
                        location,
                        "residence bounds must be valid inclusive dates in chronological order",
                    );
                    continue;
                }
                let end = words
                    .iter()
                    .position(|token| matches!(token.text, "from" | "until"))
                    .unwrap_or(words.len());
                for system in words.slice(1..end).iter().filter(|token| token.text != ",") {
                    let system = self.sym(&format!("@system/{}", system.text));
                    self.book.residences.push(crate::governance::Residence {
                        subject: name,
                        system,
                        from: from.flatten().unwrap_or(Day::MIN),
                        until: until.flatten().unwrap_or(Day::MAX),
                        location,
                    });
                }
            }
            if words.at(0).text == "has" {
                if let Some(slot) = self.slot(
                    words,
                    Location {
                        file,
                        span: doc.nodes[child].span,
                    },
                ) {
                    slots.push(slot);
                }
                continue;
            }
            if matches!(words.at(0).text, "law" | "also" | "share" | "known-as")
                || sort == Sort::Purpose && words.at(0).text == "budget"
            {
                continue;
            }
            let key = self.sym(words.at(0).text);
            let value = self.expression_tokens(words.slice(1..), file);
            if sort != Sort::Contract
                && words.at(0).text != "lives"
                && let Some(first) = words.get(1)
            {
                self.source_uses.push(SourceUse {
                    kind: SourceKind::Property(value, key),
                    context: SourceContext {
                        receiver: Some(name),
                        site: crate::expr::EvaluationSite::CallerDependentTerm,
                        ..Default::default()
                    },
                    location: Location {
                        file,
                        span: axiom_syntax::Span {
                            start: first.span.start,
                            end: words.iter().next_back().unwrap().span.end,
                        },
                    },
                });
            }
            self.book.push_property(
                name,
                key,
                Property {
                    value,
                    location: Location {
                        file,
                        span: doc.nodes[child].span,
                    },
                },
            );
        }
        if root {
            let definition = self.book.definitions.get_mut(&name).unwrap();
            definition.location = location;
            definition.anchor = anchor;
            definition.slots.extend(slots);
        } else {
            self.book.definitions.insert(
                name,
                Definition {
                    name,
                    kind,
                    sort,
                    location,
                    anchor,
                    properties: 0..0,
                    is_claim: false,
                    is_debt: false,
                    purposes: PurposeRoots::default(),
                    slots,
                },
            );
        }
        if matches!(sort, Sort::Commodity | Sort::Asset) {
            let precision = if sort == Sort::Asset {
                0
            } else {
                self.book
                    .commodities
                    .get(&name)
                    .map_or(0, |unit| unit.precision)
            };
            let measure = kind_text == "measure";
            self.book.commodities.insert(
                name,
                Commodity {
                    name,
                    precision,
                    measure,
                },
            );
        }
    }
    fn finish_precisions(&mut self) -> Result<(), Cancelled> {
        for definition in self.book.definitions.values().filter(|definition| {
            definition.sort == Sort::Commodity && definition.anchor != Anchor::default()
        }) {
            self.control.checkpoint()?;
            let written = self
                .book
                .property(definition.name, "precision")
                .and_then(|text| text.parse::<u32>().ok());
            let unit = self.book.commodities.get_mut(&definition.name).unwrap();
            let precision = written.unwrap_or(unit.precision);
            unit.precision = precision.min(28);
            if precision > 28 {
                self.book.diagnostics.push(Diagnostic::error(
                    Code::InvalidAmount,
                    definition.location,
                    "commodity precision must be at most 28",
                ));
            }
        }
        Ok(())
    }
    fn items(&mut self, doc: &Document<'_>, file: u32) {
        let path = self.source(file).path();
        self.date_context = DateContext::from_path(path);
        for node in doc.roots() {
            if self.control.cancelled() {
                return;
            }
            let t = doc.words(node);
            self.reference_context = Default::default();
            let first = t.at(0).text;
            let location = Location {
                file,
                span: doc.nodes[node].span,
            };
            match first {
                "base" => {
                    if let Some(token) = t.get(1) {
                        self.book.base = self.reference(Namespace::Value, token, file);
                    }
                }
                "relaxed" => self.book.relaxed = true,
                "use" | "system" => {}
                "account" | "entity" | "asset" | "commodity" | "purpose" | "kind" => {
                    if let Some(name) = t.get(1) {
                        let subject = if first == "kind" {
                            self.in_space(Namespace::Kind, name.text)
                        } else if first == "purpose" {
                            self.purpose_sym(name.text)
                        } else {
                            self.sym(name.text)
                        };
                        for child in doc.children(node) {
                            if self.control.cancelled() {
                                return;
                            }
                            match doc.words(child).at(0).text {
                                "law" => self.rule(doc, file, child, subject),
                                "also" => self.also(doc, file, child, subject),
                                "budget" if first == "purpose" => self.budget(
                                    doc.words(child),
                                    Location {
                                        file,
                                        span: doc.nodes[child].span,
                                    },
                                    Some(subject),
                                ),
                                _ => {}
                            }
                        }
                    }
                }
                "contract" => self.promise(doc, file, node),
                "budget" => self.budget(t, location, None),
                "param" => self.parameter(doc, file, node),
                "law" => self.rule(doc, file, node, Sym(0)),
                "opening" => {
                    let day = t.get(1).and_then(|t| self.date_context.point(t.text));
                    if let Some(day) = day {
                        self.opening(doc, file, node, day);
                    } else {
                        self.error(Code::InvalidDate, location, "opening needs a date");
                    }
                }
                "format" | "sync" => self.source_format(doc, file, node),
                "pattern" | "code" => {}
                _ => {
                    if let Some(context) = DateContext::heading(first) {
                        if t.len() == 1 {
                            self.date_context = context;
                        } else {
                            self.error(Code::InvalidDate, location, "a calendar heading must be on its own line; date a fact with YYYY-MM-DD");
                        }
                        continue;
                    }
                    if first.contains("..") {
                        let covered = self.date_context.covered(first).map(|range| range.bounds());
                        if let Some((start, end)) = covered {
                            self.event(doc, file, node, start, Some((start, end)), false);
                        } else {
                            self.error(
                                Code::InvalidDate,
                                location,
                                "a covered fact needs valid chronological dates",
                            );
                        }
                    } else if let Some(day) = self.date_context.point(first) {
                        self.event(doc, file, node, day, None, false);
                    } else {
                        self.error(
                            Code::Syntax,
                            location,
                            format!("expected a declaration or a date, found `{first}`"),
                        );
                    }
                }
            }
        }
    }
    fn source_format(&mut self, doc: &Document<'_>, file: u32, node: usize) {
        let words = doc.words(node);
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        let Some(token) = words.get(1) else {
            self.error(Code::Syntax, location, "a source declaration needs a name");
            return;
        };
        let name = self.sym(token.text);
        let format = self.read_format(doc, file, node, name, location);
        if words.at(0).text == "format" {
            self.book.formats.insert(name, format);
        } else {
            let scope = self.book.scopes[file as usize];
            let key = if scope == Sym(0) {
                name
            } else {
                self.sym(&format!("{}::{}", self.book.text(scope), token.text))
            };
            self.book.source_specs.insert(key, format);
        }
    }
    fn read_format(
        &mut self,
        doc: &Document<'_>,
        file: u32,
        node: usize,
        name: Sym,
        location: Location,
    ) -> SourceFormat {
        let mut fields = BTreeMap::new();
        let mut categories = Vec::new();
        let mut inline = None;
        for child in doc.children(node) {
            let words = doc.words(child);
            if words.at(0).text == "category"
                && words.len() >= 3
                && words.iter().any(|word| word.text == "is")
            {
                let here = Location {
                    file,
                    span: doc.nodes[child].span,
                };
                if words.len() != 4
                    || words.at(2).text != "is"
                    || !words.at(3).text.starts_with('#')
                {
                    self.error(
                        Code::Syntax,
                        here,
                        "a category mapping needs `category VALUE is #purpose`",
                    );
                    continue;
                }
                let category = if words.at(1).kind == Kind::String {
                    match axiom_syntax::decode_string(words.at(1).text) {
                        Ok(text) => text.into_owned(),
                        Err(_) => {
                            self.error(Code::Syntax, here, "invalid quoted category");
                            continue;
                        }
                    }
                } else {
                    words.at(1).text.to_owned()
                };
                let purpose = self.reference(Namespace::Purpose, words.at(3), file);
                if !self
                    .book
                    .definitions
                    .get(&purpose)
                    .is_some_and(|definition| definition.sort == Sort::Purpose)
                {
                    self.error(Code::UnknownName, here, "category purpose is not declared");
                }
                categories.push((category, purpose));
            } else {
                let value = if matches!(words.at(0).text, "run" | "into") {
                    let raw = &doc.source
                        [words.at(0).span.end as usize..doc.nodes[child].span.end as usize];
                    raw.char_indices()
                        .find(|&(at, _)| {
                            raw[at..].starts_with("//")
                                && at.checked_sub(1).is_some_and(|before| {
                                    raw.as_bytes()[before].is_ascii_whitespace()
                                })
                        })
                        .map_or(raw, |(at, _)| &raw[..at])
                        .trim()
                        .to_owned()
                } else {
                    joined(words.slice(1..))
                };
                fields.insert(words.at(0).text.to_owned(), value);
                if doc.words(node).at(0).text != "format"
                    && words.at(0).text == "format"
                    && doc.children(child).next().is_some()
                {
                    let format_name = words.get(1).map_or(name, |word| self.sym(word.text));
                    inline = Some(Box::new(self.read_format(
                        doc,
                        file,
                        child,
                        format_name,
                        Location {
                            file,
                            span: doc.nodes[child].span,
                        },
                    )));
                }
            }
        }
        SourceFormat {
            name,
            fields,
            categories,
            inline,
            location,
        }
    }
    fn opening(&mut self, doc: &Document<'_>, file: u32, node: usize, day: Day) {
        for child in doc.children(node) {
            if self.control.cancelled() {
                return;
            }
            let words = doc.words(child);
            let location = Location {
                file,
                span: doc.nodes[child].span,
            };
            if words.get(1).is_some_and(|word| word.text == "owes") {
                self.event(doc, file, child, day, None, true);
                continue;
            }
            let mut event = Event::at(
                day,
                Sym(0),
                Action::Opening,
                location,
                self.anchor(file, words),
            );
            self.reference_context.day = Some(day);
            event.to = self.endpoint(words.at(0), file);
            if self.book.is_asset(event.to) && words.get(1).is_some_and(|word| word.text == "basis")
            {
                event.mode = Mode::Opening;
                let asset = event.to;
                self.acquisition(event, asset, words.slice(2..));
                continue;
            }
            let Some((quantity, consumed)) = self.amount(words.slice(1..), location) else {
                self.error(Code::Unsupported, location, "opening needs ACCOUNT AMOUNT UNIT; physical asset and claim openings are not implemented");
                continue;
            };
            event.quantity = Some(quantity);
            if self.book.is_asset(event.to) {
                event.action = Action::Acquire;
                event.mode = Mode::Opening;
            }
            if !self.tail(
                &mut event,
                words.slice(consumed + 1..),
                TailPolicy::Ordinary,
            ) {
                continue;
            }
            self.book.events.push(event);
        }
    }
    fn acquisition(&mut self, mut event: Event, asset: Sym, tokens: Tokens<'_, '_>) {
        if !self.book.is_asset(asset) {
            self.error(
                Code::WrongKind,
                event.location,
                "basis needs a physical asset",
            );
            return;
        }
        event.action = Action::Acquire;
        event.to = asset;
        event.from = if event.mode == Mode::Opening {
            Sym(0)
        } else {
            self.sym("?")
        };
        event.quantity = Some(Quantity::new(Money::ONE, asset));
        let context = self.reference_context.clone();
        self.reference_context.receiver = Some(asset);
        self.reference_context.site = crate::expr::EvaluationSite::OrdinarySource;
        let amount = self.flow_amount(tokens, event.location);
        self.reference_context = context;
        let Some((amount, used)) = amount else {
            self.error(Code::InvalidAmount, event.location, "basis needs an amount");
            return;
        };
        match amount {
            crate::flow::Amount::Exact(quantity) => event.basis = Some(quantity),
            crate::flow::Amount::Expression(expression) => {
                self.book.computed_amounts.push(ComputedAmount {
                    anchor: event.anchor,
                    target: AmountTarget::Basis,
                    expression,
                })
            }
            _ => {
                self.error(
                    Code::InvalidAmount,
                    event.location,
                    "basis needs a known amount",
                );
                return;
            }
        }
        if self.tail(&mut event, tokens.slice(used..), TailPolicy::Acquisition) {
            self.book.events.push(event);
        }
    }
    fn amount(&mut self, tokens: Tokens<'_, '_>, location: Location) -> Option<(Quantity, usize)> {
        let first = tokens.get(0)?.text;
        if first == "empty" {
            return Some((Quantity::new(Money::ZERO, self.book.base), 1));
        }
        let sign = if first == "-" { -1 } else { 1 };
        let at = usize::from(first == "-" || first == "+");
        let n = tokens.get(at)?;
        let number = match decimal(n.text) {
            Ok(n) => n,
            Err(_) => return None,
        };
        let Some(unit) = tokens.get(at + 1).filter(|t| is_unit(t.text)) else {
            self.error(
                Code::UnitMismatch,
                location,
                "write a unit after every amount, for example `12 USD`",
            );
            return None;
        };
        if unit.text.contains('/') {
            self.error(
                Code::UnitMismatch,
                location,
                "a posted amount needs one commodity; apply a compound price to a quantity first",
            );
            return None;
        }
        let unit = self.unit(unit, location.file);
        let value = if sign < 0 { -number } else { number };
        Some((Quantity::new(value, unit), at + 2))
    }
    fn unit(&mut self, token: axiom_syntax::Token<'_>, file: u32) -> Sym {
        let unit = self.reference(Namespace::Value, token, file);
        self.book.commodities.entry(unit).or_insert(Commodity {
            name: unit,
            precision: 8,
            measure: false,
        });
        unit
    }
    /// Fold bound nonnegative constants; negative expressions retain their IDs
    /// so the literal-only sign guard preserves authored adjustment intent.
    fn flow_amount(
        &mut self,
        tokens: Tokens<'_, '_>,
        location: Location,
    ) -> Option<(crate::flow::Amount, usize)> {
        use crate::flow::Amount;
        let (mut amount, used) = self.amount_source(tokens, location)?;
        if let Amount::Expression(id) = amount
            && !self
                .input_scope
                .is_some_and(|schema| self.input_programs.contains_key(&(schema, id)))
            && let Ok(quantity) = self
                .book
                .expression(id)
                .evaluate(&crate::expr::Constant(&self.book))
                .and_then(|value| {
                    value.quantity(self.book.base, self.book.precision(self.book.base) as u8)
                })
            && quantity.value >= Money::ZERO
        {
            amount = Amount::Exact(quantity);
        }
        Some((amount, used))
    }
    fn amount_source(
        &mut self,
        tokens: Tokens<'_, '_>,
        location: Location,
    ) -> Option<(crate::flow::Amount, usize)> {
        use crate::flow::Amount;
        let token = tokens.get(0)?;
        if token.text == "?" {
            let unit = tokens.get(1).filter(|t| is_unit(t.text))?;
            return Some((Amount::Hole(self.unit(unit, location.file)), 2));
        }
        if token.text == "all" {
            let unit = tokens
                .get(1)
                .filter(|t| is_unit(t.text))
                .map(|t| self.unit(t, location.file));
            return Some((Amount::All(unit), 1 + usize::from(unit.is_some())));
        }
        if token.text.ends_with('%') {
            let ratio = token.text.parse::<crate::expr::Scalar>().ok()?;
            if tokens.get(1).is_none_or(|t| t.text != "of") {
                return Some((Amount::Share { ratio, of: None }, 1));
            }
            if tokens.get(2).is_some_and(|t| t.text == "amount") && !self.has_input("amount") {
                return Some((Amount::Share { ratio, of: None }, 3));
            }
        }
        let number = usize::from(matches!(token.text, "+" | "-"));
        if token.text == "empty"
            || !token.text.ends_with('%')
                && !token.text.contains('/')
                && decimal(token.text).is_ok()
            || tokens.get(number + 1).is_some_and(|t| is_unit(t.text))
        {
            let (quantity, used) = self.amount(tokens, location)?;
            if tokens.get(used).is_none_or(|t| t.text != "up") {
                return Some((Amount::Exact(quantity), used));
            }
        }
        let expression = self.has_input(token.text.strip_suffix(".unit").unwrap_or(token.text))
            || decimal(token.text).is_ok()
            || matches!(
                token.text,
                "(" | "[" | "+" | "-" | "if" | "empty" | "amount" | "balance"
            )
            || token.text.contains('.') && !token.text.starts_with('^')
            || tokens.get(1).is_some_and(|t| t.text == "[")
            || crate::expr::Builtin::lookup(token.text).is_some()
                && tokens.get(1).is_some_and(|t| t.text == "(");
        if !expression {
            return None;
        }
        let (parsed, used, source_end) = match self.book.code.parse_source(
            &self.source(location.file).document(),
            tokens,
            crate::expr::ParseMode::JournalAmount,
            self.control,
        ) {
            Ok(value) => value,
            Err(error) => {
                self.error(Code::Syntax, location, error.to_string());
                return None;
            }
        };
        let text = &self.written(tokens, location.file)[..source_end];
        let book = &mut self.book;
        let program = book.code.program(&parsed, text);
        let mut invalid_unit = false;
        program.visit_name_uses(|use_| {
            if !matches!(
                use_.kind,
                crate::expr::NameUseKind::Value {
                    role: crate::expr::NameRole::Unit,
                    ..
                }
            ) || invalid_unit
            {
                return;
            }
            if use_.text().contains('/') {
                book.diagnostics.push(Diagnostic::error(
                    Code::UnitMismatch,
                    location,
                    "a computed posting must resolve to one commodity",
                ));
                invalid_unit = true;
                return;
            }
            let unit = book.names.intern(use_.text());
            book.commodities.entry(unit).or_insert(Commodity {
                name: unit,
                precision: 8,
                measure: false,
            });
        });
        if invalid_unit {
            self.book.code.rollback(parsed.nodes.start as usize);
            return None;
        }
        let id = self.parsed_expression(parsed, tokens.slice(..used), location.file);
        Some((Amount::Expression(id), used))
    }
    fn amount_slot(
        &mut self,
        event: &mut Event,
        amount: crate::flow::Amount,
        slot: QuantitySlot,
    ) -> Option<crate::flow::Amount> {
        match amount {
            crate::flow::Amount::Hole(unit) => {
                event.unknown.insert(slot);
                let quantity = Quantity::new(Money::ZERO, unit);
                match slot {
                    QuantitySlot::Main => event.quantity = Some(quantity),
                    QuantitySlot::Received => event.received = Some(quantity),
                }
            }
            crate::flow::Amount::Exact(quantity) => match slot {
                QuantitySlot::Main => event.quantity = Some(quantity),
                QuantitySlot::Received => event.received = Some(quantity),
            },
            crate::flow::Amount::Expression(expression) => {
                self.book.computed_amounts.push(ComputedAmount {
                    anchor: event.anchor,
                    target: AmountTarget::Quantity(slot),
                    expression,
                })
            }
            other => return Some(other),
        }
        None
    }
    fn event(
        &mut self,
        doc: &Document<'_>,
        file: u32,
        node: usize,
        day: Day,
        covers: Option<(Day, Day)>,
        opening: bool,
    ) {
        let t = doc.words(node);
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        let subject = usize::from(!opening);
        if t.len() <= subject {
            self.error(Code::Syntax, location, "a dated line needs a subject");
            return;
        }
        // Read the retained `-> end amount` spelling as `end <- amount`.
        // Keep the written endpoint token: references and edits use its span.
        let absent_subject = !opening && t.at(subject).text == "->";
        if !opening && t.at(subject).text == "<-" {
            self.error(Code::Syntax, location, "an incoming arrow needs a subject");
            return;
        }
        if absent_subject && doc.children(node).next().is_none() {
            self.error(
                Code::Syntax,
                location,
                "an arrow with no subject needs split legs",
            );
            return;
        }
        let subject = subject + usize::from(absent_subject);
        if absent_subject
            && t.get(subject).is_none_or(|token| {
                !matches!(token.kind, Kind::Word | Kind::String) && token.text != "?"
                    || decimal(token.text).is_ok()
                    || token.text == "?"
                        && t.get(subject + 1).is_some_and(|unit| is_unit(unit.text))
            })
        {
            self.error(
                Code::Syntax,
                location,
                "an arrow with no subject needs an endpoint",
            );
            return;
        }
        self.reference_context.day = Some(day);
        self.reference_context.site = crate::expr::EvaluationSite::OrdinarySource;
        let subject_use = self.source_uses.len();
        let from = self.endpoint(t.at(subject), file);
        self.reference_context.receiver = Some(from);
        let anchor = self.anchor(file, t);
        let mut e = Event::at(day, from, Action::Keep, location, anchor);
        e.covers = covers;
        if !absent_subject
            && t.get(subject + 1)
                .is_some_and(|token| token.text == "basis")
        {
            if covers.is_some() || doc.children(node).next().is_some() {
                self.error(
                    Code::Unsupported,
                    location,
                    "an acquisition needs one date and no child lines",
                );
            } else {
                self.acquisition(e, from, t.slice(subject + 2..));
            }
            return;
        }
        if opening {
            e.mode = Mode::Opening;
        }
        let mut at = subject + 1;
        if t.get(at).is_some_and(|t| t.text == "[") {
            let start = at + 1;
            while at < t.len() && t.at(at).text != "]" {
                at += 1;
            }
            e.selector = self.sym(&joined(t.slice(start..at)));
            at += 1;
        }
        let mut total = None;
        // A literal amount parenthesized before the arrow is deferred money.
        // General grouped expressions keep their ordinary expression meaning.
        if t.get(at).is_some_and(|token| token.text == "(")
            && t.get(at + 1)
                .is_some_and(|token| decimal(token.text).is_ok())
            && t.get(at + 2).is_some_and(|token| {
                is_unit(token.text)
                    || self
                        .book
                        .names
                        .get(token.text)
                        .is_some_and(|unit| self.book.commodities.contains_key(&unit))
            })
            && t.get(at + 3).is_some_and(|token| token.text == ")")
            && t.get(at + 4)
                .is_some_and(|token| matches!(token.text, "->" | "<-"))
        {
            e.mode = Mode::Pending;
        }
        let own_amount = if absent_subject {
            None
        } else {
            self.flow_amount(t.slice(at..), location)
        };
        let mut main_written = own_amount.is_some();
        let mut received_written = false;
        if let Some((amount, used)) = own_amount {
            total = self.amount_slot(&mut e, amount, QuantitySlot::Main);
            at += used;
        }
        let verb = if absent_subject {
            "<-"
        } else {
            t.get(at).map(|t| t.text).unwrap_or("")
        };
        match verb {
            "->" | "<-" => {
                let incoming = verb == "<-";
                at += usize::from(!absent_subject);
                e.action = Action::Transfer;
                let pending = t.get(at).is_some_and(|t| t.text == "(");
                if pending {
                    e.mode = Mode::Pending;
                    at += 1;
                }
                if let Some((amount, used)) = self.flow_amount(t.slice(at..), location) {
                    if pending && matches!(amount, crate::flow::Amount::Hole(_)) {
                        self.error(
                            Code::Syntax,
                            location,
                            "a parenthesized deferred amount must be known",
                        );
                        return;
                    }
                    let slot = if main_written {
                        QuantitySlot::Received
                    } else {
                        QuantitySlot::Main
                    };
                    received_written = main_written;
                    main_written = true;
                    total = self.amount_slot(&mut e, amount, slot).or(total);
                    at += used;
                } else if !absent_subject
                    && let Some(token) = t
                        .get(at)
                        .filter(|token| !token.text.starts_with(['#', '^']))
                {
                    e.to = self.endpoint(token, file);
                    at += 1;
                    let pending = t.get(at).is_some_and(|t| t.text == "(");
                    if pending {
                        e.mode = Mode::Pending;
                        at += 1;
                    }
                    if let Some((amount, used)) = self.flow_amount(t.slice(at..), location) {
                        if pending && matches!(amount, crate::flow::Amount::Hole(_)) {
                            self.error(
                                Code::Syntax,
                                location,
                                "a parenthesized deferred amount must be known",
                            );
                            return;
                        }
                        let slot = if main_written {
                            QuantitySlot::Received
                        } else {
                            QuantitySlot::Main
                        };
                        received_written = main_written;
                        main_written = true;
                        total = self.amount_slot(&mut e, amount, slot).or(total);
                        at += used;
                    }
                }
                if t.get(at).is_some_and(|t| t.text == ")") {
                    at += 1;
                }
                if t.get(at).is_some_and(|t| t.text == "@") {
                    at += 1;
                    if let Some((price, used)) = self.amount(t.slice(at..), location) {
                        e.price = Some(price);
                        at += used;
                        e.action = Action::Exchange;
                    }
                }
                if received_written {
                    e.action = Action::Exchange;
                }
                if incoming {
                    std::mem::swap(&mut e.from, &mut e.to);
                    if received_written {
                        std::mem::swap(&mut e.quantity, &mut e.received);
                        e.unknown.reverse();
                        for operand in self
                            .book
                            .computed_amounts
                            .iter_mut()
                            .rev()
                            .take_while(|value| value.anchor == anchor)
                        {
                            if let AmountTarget::Quantity(slot) = &mut operand.target {
                                *slot = match *slot {
                                    QuantitySlot::Main => QuantitySlot::Received,
                                    QuantitySlot::Received => QuantitySlot::Main,
                                };
                            }
                        }
                    }
                }
                if [e.quantity, e.received]
                    .into_iter()
                    .flatten()
                    .any(|q| q.value < Money::ZERO)
                {
                    self.error(
                        Code::InvalidAmount,
                        location,
                        "amounts carry no sign; reverse the arrow for a refund",
                    );
                    return;
                }
                // A one-ended exchange settles both commodities at its holding.
                let one_ended = e.from == Sym(0) || e.to == Sym(0);
                if e.action == Action::Exchange && one_ended && doc.children(node).next().is_none()
                {
                    if incoming {
                        e.from = e.to
                    } else {
                        e.to = e.from
                    }
                }
                if received_written && e.price.is_none() {
                    e.action = Action::Exchange;
                    e.exchange = ExchangeKind::Direct;
                } else if incoming || !one_ended && own_amount.is_none() {
                    e.exchange = ExchangeKind::Buy;
                }
                if !self.tail(&mut e, t.slice(at..), TailPolicy::Component) {
                    return;
                }
                let children: Vec<_> = doc.children(node).collect();
                if children.is_empty() && total.is_none() {
                    if !main_written {
                        self.error(
                            Code::InvalidAmount,
                            location,
                            "a flow needs an amount or split legs",
                        );
                    }
                    self.book.events.push(e);
                } else {
                    self.split(doc, file, &e, &children, total);
                }
                return;
            }
            "=" => {
                at += 1;
                e.action = if is_unit(t.at(subject).text) {
                    Action::Price
                } else {
                    Action::Assert
                };
                let amount = self.flow_amount(t.slice(at..), location);
                if let Some((amount, used)) = amount {
                    if self
                        .amount_slot(&mut e, amount, QuantitySlot::Main)
                        .is_some()
                    {
                        self.error(
                            Code::InvalidAmount,
                            location,
                            "a statement needs one computed or literal amount",
                        );
                    }
                    at += used;
                } else {
                    self.error(
                        Code::InvalidAmount,
                        location,
                        "a value needs an amount and a unit",
                    );
                }
            }
            "owes" => {
                self.source_uses[subject_use].kind = SourceKind::Endpoint(PartyRole::Party);
                e.action = Action::Claim;
                at += 1;
                if let Some(to) = t.get(at) {
                    e.to = self.party(to, file);
                    at += 1;
                }
                if let Some((q, n)) = self.amount(t.slice(at..), location) {
                    e.quantity = Some(q);
                    at += n;
                }
            }
            "worked" | "used" => {
                e.action = Action::Measure(if verb == "worked" {
                    MeasureAction::Work
                } else {
                    MeasureAction::Use
                });
                at += 1;
                e.quantity = self.amount(t.slice(at..), location).map(|p| p.0);
            }
            "settled" => {
                e.action = Action::Settle;
                at += 1;
                e.quantity = self.amount(t.slice(at..), location).map(|p| p.0);
            }
            "void" => {
                e.action = Action::Void;
                at += 1;
            }
            "returned" => {
                e.action = Action::Returned;
                at += 1;
                if let Some(extra) = t.get(at) {
                    self.error(
                        Code::Syntax,
                        Location {
                            file,
                            span: extra.span,
                        },
                        "a returned control takes no amount or trailing fields",
                    );
                    return;
                }
            }
            "split" => {
                at += 1;
                let Some(numerator) = t.get(at).and_then(|token| decimal(token.text).ok()) else {
                    self.error(Code::Syntax, location, "split needs a positive numerator");
                    return;
                };
                at += 1;
                let denominator = if t.get(at).is_some_and(|token| token.text == "for") {
                    at += 1;
                    let Some(value) = t.get(at).and_then(|token| decimal(token.text).ok()) else {
                        self.error(
                            Code::Syntax,
                            location,
                            "split `for` needs a positive denominator",
                        );
                        return;
                    };
                    at += 1;
                    value
                } else {
                    Money::ONE
                };
                let Some(ratio) = SplitRatio::new(numerator, denominator) else {
                    self.error(
                        Code::InvalidAmount,
                        location,
                        "split counts must be positive",
                    );
                    return;
                };
                let Ok(index) = u32::try_from(self.book.split_ratios.len()) else {
                    self.error(
                        Code::Overflow,
                        location,
                        "split ratio pool exceeds compact domain",
                    );
                    return;
                };
                self.book.split_ratios.push(ratio);
                e.action = Action::Split(index);
            }
            "now" => {
                if t.get(at + 1).is_some_and(|word| word.text == "budget") {
                    if !t.at(subject).text.starts_with('#') {
                        self.error(
                            Code::WrongKind,
                            location,
                            "a dated budget change needs a #purpose",
                        );
                        return;
                    }
                    self.source_uses.remove(subject_use);
                    let purpose = self.reference(Namespace::Purpose, t.at(subject), file);
                    self.budget_row(t.slice(at + 1..), location, purpose, day, e.anchor);
                    return;
                }
                e.action = Action::Change;
                e.quantity = self.amount(t.slice(at + 1..), location).map(|p| p.0);
            }
            "ends" => {
                e.action = Action::End;
            }
            "waived" => {
                e.action = Action::Waive;
            }
            "filed" => {
                self.filed(doc, file, node, &e, t.slice(1..));
                return;
            }
            "" => {}
            _ if self
                .book
                .names
                .get_in(Namespace::Contract, t.at(subject).text)
                .is_some()
                && (verb.starts_with('#')
                    || verb.starts_with('^')
                    || t.get(at).is_some_and(|t| t.kind == Kind::String)
                    || matches!(
                        verb,
                        "via" | "due" | "for" | "of" | "basis" | "since" | "against"
                    )) => {}
            _ => {
                if e.quantity.is_none() {
                    self.error(
                        Code::Syntax,
                        location,
                        format!("unknown journal verb `{verb}`"),
                    );
                }
            }
        }
        if !e.unknown.is_empty() {
            self.error(
                Code::InvalidAmount,
                location,
                "an observed amount hole belongs to an arrow payment, not this statement",
            );
            return;
        }
        if matches!(
            e.action,
            Action::Keep | Action::End | Action::Waive | Action::Change
        ) && let Some(name) = self
            .book
            .names
            .get_in(Namespace::Contract, t.at(subject).text)
        {
            e.from = name;
        }
        if e.from.namespace() == Namespace::Contract {
            self.source_uses.remove(subject_use);
            self.known_use(
                e.from,
                Location {
                    file,
                    span: t.at(subject).span,
                },
            );
        }
        if e.action == Action::Claim {
            if covers.is_some() {
                self.error(Code::Unsupported, location, "an owes statement needs one creation day; use an explicitly ranged claim-place flow for covered value");
                return;
            }
            if !self.tail(&mut e, t.slice(at..), TailPolicy::Component) {
                return;
            }
        } else if matches!(e.action, Action::Split(_)) {
            if !self.tail(&mut e, t.slice(at..), TailPolicy::Split) {
                self.book.split_ratios.pop();
                return;
            }
        } else if !self.tail(&mut e, t.slice(at..), TailPolicy::Ordinary) {
            return;
        }
        if e.action == Action::Waive && self.book.text(e.from).starts_with('^') {
            self.book.events.push(e);
            return;
        }
        if matches!(e.action, Action::Change | Action::End | Action::Waive) {
            self.term_change(&e, t.slice(at + usize::from(e.action == Action::Change)..));
        }
        if e.action == Action::Claim {
            let mut children: Vec<_> = doc.children(node).collect();
            let mut at = 0;
            while at < children.len() {
                children.extend(doc.children(children[at]));
                at += 1;
            }
            children.sort_unstable();
            if !children.is_empty() {
                let id = self.compound(doc, file, &e, &children, false, None);
                e.action = Action::ClaimItems(id);
            }
        }
        if e.action == Action::Keep && doc.children(node).next().is_some() {
            self.written_occurrences
                .push((file, node, self.book.events.len(), self.date_context));
        }
        self.book.events.push(e);
    }
    fn filed(
        &mut self,
        doc: &Document<'_>,
        file: u32,
        node: usize,
        header: &Event,
        words: Tokens<'_, '_>,
    ) {
        let (day, location) = (header.day, header.location);
        let Some(system) = self
            .book
            .names
            .get(&format!("@system/{}", words.at(0).text))
        else {
            self.error(
                Code::UnknownName,
                location,
                "a filed return needs a declared system",
            );
            return;
        };
        let Some(year) = words
            .get(2)
            .filter(|word| word.text.len() == 4)
            .and_then(|word| word.text.parse::<i32>().ok())
            .filter(|&year| Day::ymd(year, 1, 1).is_some())
        else {
            self.error(
                Code::InvalidDate,
                location,
                "a filed return needs a four-digit year",
            );
            return;
        };
        let notes = |words: Tokens<'_, '_>| {
            words.iter().all(|word| {
                word.kind == Kind::String || word.text.starts_with('^') && word.text.len() > 1
            })
        };
        if !notes(words.slice(3..)) {
            self.error(
                Code::Syntax,
                location,
                "a filed return takes SYSTEM filed YEAR and literal tally lines",
            );
            return;
        }
        let currency = self
            .book
            .scopes
            .iter()
            .enumerate()
            .filter(|(_, scope)| **scope == system)
            .find_map(|(file, _)| {
                let doc = self.source(file as u32).document();
                doc.roots().find_map(|node| {
                    let words = doc.words(node);
                    (words.at(0).text == "currency")
                        .then(|| self.book.names.get(words.at(1).text))
                        .flatten()
                })
            })
            .unwrap_or(self.book.base);
        let start = self.book.diagnostics.len();
        let mut lines = Vec::new();
        for child in doc.children(node) {
            if self.control.cancelled() {
                return;
            }
            let words = doc.words(child);
            let location = Location {
                file,
                span: doc.nodes[child].span,
            };
            if words.get(1).is_some_and(|word| word.text == "?") {
                self.error(
                    Code::Syntax,
                    location,
                    "a filed tally needs a literal amount",
                );
                continue;
            }
            if let Some((mut quantity, used)) = self.amount(words.slice(1..), location) {
                if words.at(1).text == "empty" {
                    quantity.unit = currency;
                }
                if !notes(words.slice(used + 1..)) || doc.children(child).next().is_some() {
                    self.error(
                        Code::Syntax,
                        location,
                        "a filed tally needs a name and literal amount",
                    );
                } else {
                    lines.push(FiledLine {
                        name: self.sym(words.at(0).text),
                        quantity,
                        location,
                    });
                }
            } else {
                self.error(
                    Code::Syntax,
                    location,
                    "a filed tally needs a literal amount",
                );
            }
        }
        if self.book.diagnostics.len() == start {
            self.book.filed.push(Filed {
                day,
                system,
                year,
                owner: self.book.names.get("me").unwrap(),
                lines: lines.into_boxed_slice(),
                anchor: header.anchor,
                location,
            });
        }
    }
    fn term_change(&mut self, event: &Event, tokens: Tokens<'_, '_>) {
        self.reference_context.receiver = Some(event.from);
        self.reference_context.site = crate::expr::EvaluationSite::CallerDependentTerm;
        self.reference_context.origin = Origin::Term;
        let until = tokens.iter().position(|t| t.text == "until");
        let default_end = if event.action == Action::Waive {
            event.day
        } else {
            Day::MAX
        };
        let through = if let Some(index) = until {
            let Some(day) = tokens
                .get(index + 1)
                .and_then(|t| deadline(t.text, event.day))
            else {
                self.error(
                    Code::InvalidDate,
                    event.location,
                    "until needs a valid date or calendar span",
                );
                return;
            };
            day
        } else {
            default_end
        };
        if through < event.day {
            self.error(
                Code::InvalidDate,
                event.location,
                "a change cannot end before it starts",
            );
            return;
        }
        let end = tokens
            .iter()
            .position(|t| {
                t.text == "until"
                    || t.text.starts_with('^')
                    || t.text.starts_with('#')
                    || t.kind == Kind::String && event.quantity.is_some()
            })
            .unwrap_or(tokens.len());
        let body = tokens.slice(..end);
        let mut value_location = event.location;
        let (key, value) = if event.action == Action::Change {
            if let Some(quantity) = event.quantity {
                let used = self.amount(body, event.location).map_or(0, |a| a.1);
                // Identical cadence restatements are harmless. Schedule changes
                // need their own compiled calendar term; never silently ignore one.
                if let Some(cadence) = body.get(used) {
                    let restated = match cadence.text {
                        "monthly" => Some(Cadence::Months(1)),
                        "yearly" => Some(Cadence::Months(12)),
                        "weekly" => Some(Cadence::Days(7)),
                        "daily" => Some(Cadence::Days(1)),
                        _ => None,
                    };
                    if let Some(cadence) = restated.filter(|_| body.len() == used + 1) {
                        self.calendar_checks.push((
                            event.from,
                            event.anchor,
                            cadence,
                            event.location,
                        ));
                    } else {
                        self.error(Code::Unsupported, event.location, "calendar changes need explicit schedule support; only an unchanged cadence may be restated here");
                        return;
                    }
                }
                (
                    self.sym("amount"),
                    Term::Value(crate::expr::Value::amount(
                        quantity,
                        self.book.precision(quantity.unit) as u8,
                    )),
                )
            } else {
                let Some(property) = body.get(0) else {
                    self.error(
                        Code::Unsupported,
                        event.location,
                        "amending a named change's interval is not implemented",
                    );
                    return;
                };
                let values = body.slice(1..);
                value_location = Self::expression_location(values, event.location.file)
                    .unwrap_or(event.location);
                if values.is_empty() {
                    self.error(
                        Code::Syntax,
                        event.location,
                        "now needs PROPERTY VALUE or AMOUNT UNIT",
                    );
                    return;
                }
                let value = if values.get(1).is_some_and(|t| is_unit(t.text))
                    && let Some((quantity, used)) = self.amount(values, event.location)
                    && used == values.len()
                {
                    Term::Value(crate::expr::Value::amount(
                        quantity,
                        self.book.precision(quantity.unit) as u8,
                    ))
                } else if values.len() == 1 {
                    let text = values.at(0).text;
                    let literal = if decimal(text).is_ok() {
                        match crate::expr::Value::parse_scalar(text) {
                            Ok(value) => value,
                            Err(error) => {
                                self.error(Code::Overflow, event.location, error.to_string());
                                return;
                            }
                        }
                    } else if let Ok(day) = text.parse() {
                        crate::expr::Value::Date(day)
                    } else if matches!(text, "true" | "false") {
                        crate::expr::Value::Bool(text == "true")
                    } else {
                        let name = self.sym(text);
                        let key = self.sym(property.text);
                        self.source_use(
                            SourceKind::Term(name, key),
                            Location {
                                file: event.location.file,
                                span: values.at(0).span,
                            },
                        );
                        if self.book.commodities.contains_key(&name) {
                            crate::expr::Value::unit_value(name, self.book.precision(name) as u8)
                        } else {
                            crate::expr::Value::Name(name)
                        }
                    };
                    Term::Value(literal)
                } else {
                    let id = self.source_expression(values, event.location.file);
                    let key = self.sym(property.text);
                    self.expression_kind(id, SourceKind::Property(id, key));
                    Term::Expression(id)
                };
                (self.sym(property.text), value)
            }
        } else {
            if event.action == Action::Waive && event.from.namespace() != Namespace::Contract {
                self.error(Code::Unsupported, event.location, "claim and law waivers need residual-obligation semantics; this revision supports contract occurrence waivers");
                return;
            }
            (
                self.sym("active"),
                Term::Value(crate::expr::Value::Bool(false)),
            )
        };
        self.terms
            .entry((event.from, key))
            .or_default()
            .push(crate::temporal::Layer {
                from: event.day,
                until: through,
                value,
                anchor: event.anchor,
                location: value_location,
            });
    }
    fn finish_terms(&mut self) {
        let mut rejected = std::collections::BTreeSet::new();
        for (subject, anchor, cadence, location) in std::mem::take(&mut self.calendar_checks) {
            if self.control.cancelled() {
                return;
            }
            if !self.book.promises.iter().any(|p| {
                p.name == subject
                    && self
                        .book
                        .promises
                        .streams(p)
                        .any(|(_, s)| s.cadence == cadence)
            }) {
                self.error(
                    Code::Unsupported,
                    location,
                    "changing a contract's cadence is not implemented",
                );
                rejected.insert(anchor);
            }
        }
        for (key, mut layers) in std::mem::take(&mut self.terms) {
            if self.control.cancelled() {
                return;
            }
            layers.retain(|layer| {
                if rejected.contains(&layer.anchor) {
                    return false;
                }
                if let Some(slot) = crate::schema::slot(&self.book, key.0, key.1) {
                    let value = match layer.value {
                        Term::Value(value) => PropertyRef::Value(value),
                        Term::Expression(id) => PropertyRef::Expression(id),
                    };
                    let error = match crate::schema::filling(
                        &self.book,
                        slot,
                        value,
                        layer.location,
                        layer.from,
                    ) {
                        Ok(mut filling) => filling.find_map(Result::err),
                        Err(error) => Some(error),
                    };
                    if let Some(error) = error {
                        self.book.diagnostics.push(error);
                        return false;
                    }
                } else if let Term::Expression(id) = layer.value {
                    if let Err(error) = self.book.expression(id).program() {
                        self.error(Code::Syntax, layer.location, error.to_string());
                        return false;
                    }
                    self.linked_expressions.insert(id);
                }
                true
            });
            if layers.is_empty() {
                continue;
            }
            // The source compiler has already validated every interval.
            if let Ok(field) = crate::temporal::Temporal::compile(layers) {
                self.book.terms.insert(key, field);
            }
        }
    }
    fn tail(&mut self, e: &mut Event, t: Tokens<'_, '_>, policy: TailPolicy) -> bool {
        let (unknown_code, context) = if policy == TailPolicy::Split {
            (Code::Syntax, "split")
        } else {
            (Code::Unsupported, "compound component")
        };
        let mut words = t.iter().enumerate().peekable();
        let mut against = false;
        while let Some((i, token)) = words.next() {
            let text = token.text;
            if policy == TailPolicy::Acquisition
                && !matches!(text, "since" | "!")
                && !text.starts_with('^')
                && token.kind != Kind::String
            {
                self.error(
                    Code::Unsupported,
                    e.location,
                    "unsupported acquisition suffix",
                );
                return false;
            }
            if policy != TailPolicy::Ordinary
                && matches!(text, "of" | "due" | "for" | "since" | "via")
                && words.peek().is_none()
            {
                self.error(
                    unknown_code,
                    e.location,
                    format!("unsupported {context} suffix `{text}`"),
                );
                return false;
            }
            if text.starts_with('#') {
                e.attribution.purpose = self.reference(Namespace::Purpose, token, e.location.file);
                e.purpose_from = crate::PurposeFrom::Written;
            } else if text.starts_with('^') {
                e.codes
                    .push(self.reference(Namespace::Value, token, e.location.file));
            } else if token.kind == Kind::String {
                if let Ok(decoded) = axiom_syntax::decode_string(text) {
                    e.attribution.description = self.sym(&decoded);
                }
            } else if text == "against" {
                if !matches!(
                    e.action,
                    Action::Transfer
                        | Action::Exchange
                        | Action::Claim
                        | Action::Keep
                        | Action::Measure(_)
                        | Action::Opening
                ) {
                    self.error(
                        Code::Unsupported,
                        Location {
                            file: e.location.file,
                            span: token.span,
                        },
                        "against belongs to a dated flow or measure",
                    );
                    return false;
                }
                let Some((_, code)) = words
                    .next()
                    .filter(|(_, t)| t.text.starts_with('^') && t.text.len() > 1)
                else {
                    self.error(
                        Code::Syntax,
                        Location {
                            file: e.location.file,
                            span: token.span,
                        },
                        "against needs a transaction code",
                    );
                    return false;
                };
                if against {
                    self.error(
                        Code::Duplicate,
                        Location {
                            file: e.location.file,
                            span: token.span,
                        },
                        "duplicate against clause",
                    );
                    return false;
                }
                against = true;
                let name = self.reference(Namespace::Value, code, e.location.file);
                self.against.push(crate::against::Written {
                    owner: e.location,
                    location: Location {
                        file: e.location.file,
                        span: code.span,
                    },
                    name,
                });
            } else if text == "of" {
                if let Some((_, t)) = words.next() {
                    e.attribution.object = self.endpoint(t, e.location.file);
                }
            } else if text == "due" {
                if let Some((_, t)) = words.next() {
                    e.due = t
                        .text
                        .parse()
                        .ok()
                        .or_else(|| CalendarSpan::parse(t.text).and_then(|s| s.after(e.day)));
                }
            } else if text == "for" {
                if let Some((_, t)) = words.next() {
                    match self.date_context.period(t.text) {
                        Ok(Some(period)) => e.covers = Some(period.bounds()),
                        Ok(None) => e.tie = self.party(t, e.location.file),
                        Err(message) => {
                            self.error(Code::InvalidDate, e.location, message);
                            return false;
                        }
                    }
                }
            } else if text == "planned" {
                e.mode = Mode::Planned;
            } else if text == "basis" {
                if let Some((quantity, used)) = self.amount(t.slice(i + 1..), e.location) {
                    e.basis = Some(quantity);
                    words.nth(used - 1);
                } else {
                    e.basis = None;
                    if policy == TailPolicy::Component {
                        self.error(
                            Code::InvalidAmount,
                            e.location,
                            "basis needs an amount and unit",
                        );
                        return false;
                    }
                }
            } else if text == "since" {
                e.acquired = words.next().and_then(|(_, t)| t.text.parse().ok());
                if e.acquired.is_none() {
                    self.error(
                        Code::InvalidDate,
                        e.location,
                        "since needs a valid full date",
                    );
                }
            } else if text == "!" {
                e.waived = true;
                if e.action == Action::Assert {
                    e.gap = Gap::Unexplained;
                }
            } else if text == "via" {
                if let Some((_, counter)) = words.next() {
                    let party = self.endpoint(counter, e.location.file);
                    if e.action == Action::Assert {
                        e.gap = Gap::Via(party);
                    } else if matches!(
                        e.action,
                        Action::Transfer
                            | Action::Exchange
                            | Action::Compound(_)
                            | Action::Claim
                            | Action::ClaimItems(_)
                            | Action::Keep
                            | Action::Installment(_)
                            | Action::Measure(_)
                    ) {
                        e.attribution.payee = party;
                    }
                } else {
                    self.error(Code::Syntax, e.location, "via needs a counterparty");
                }
            } else if policy != TailPolicy::Ordinary {
                self.error(
                    unknown_code,
                    e.location,
                    format!("unsupported {context} suffix `{text}`"),
                );
                return false;
            }
        }
        true
    }
    fn compound(
        &mut self,
        doc: &Document<'_>,
        file: u32,
        header: &Event,
        children: &[usize],
        implicit_remainder: bool,
        total: Option<crate::flow::Amount>,
    ) -> u32 {
        use crate::flow::{Amount, Flow, Part, Role};
        let diagnostics = self.book.diagnostics.len();
        let start = self.book.parts.len();
        let mut has_targets = false;
        let mut has_legs = false;
        for &child in children {
            let words = doc.words(child);
            self.reference_context.day = Some(header.day);
            self.reference_context.receiver = Some(header.from);
            let location = Location {
                file,
                span: doc.nodes[child].span,
            };
            if header.action != Action::Claim && doc.children(child).next().is_some() {
                self.error(
                    Code::Unsupported,
                    location,
                    "nested compound components need explicit semantics",
                );
                continue;
            }
            let mut event = header.clone();
            event.location = location;
            event.anchor = self.anchor(file, words);
            event.cause = Some(header.anchor);
            let mut at = 0;
            let role = if matches!(words.at(0).text, "->" | "<-") {
                let incoming = words.at(0).text == "<-";
                at = 2;
                let Some(end) = words.get(1) else {
                    self.error(Code::Syntax, location, "a leg needs an endpoint");
                    continue;
                };
                if incoming {
                    event.from = self.endpoint(end, file)
                } else {
                    event.to = self.endpoint(end, file)
                }
                if event.from == Sym(0) || event.to == Sym(0) {
                    self.error(
                        Code::Syntax,
                        location,
                        "the leg points away from the header's endpoint; reverse its arrow",
                    );
                    continue;
                }
                Role::Leg { incoming }
            } else if words.get(1).is_some_and(|t| {
                matches!(t.text, "..." | "=" | "all" | "(") || decimal(t.text).is_ok()
            }) && !matches!(words.at(0).text, "+" | "-" | "empty")
                && decimal(words.at(0).text).is_err()
            {
                // Legacy bare-ended legs have the direction of the anchored end.
                at = 1;
                let incoming = header.from == Sym(0);
                if incoming {
                    event.from = self.endpoint(words.at(0), file)
                } else {
                    event.to = self.endpoint(words.at(0), file)
                }
                Role::Leg { incoming }
            } else {
                match words.at(0).text {
                    "+" => {
                        at = 1;
                        Role::Add
                    }
                    "-" => {
                        at = 1;
                        if words.iter().any(|t| {
                            t.text.starts_with('#')
                                || t.text.starts_with('^')
                                || t.kind == Kind::String
                        }) {
                            Role::Deduct
                        } else {
                            Role::Discount
                        }
                    }
                    _ => Role::Carve,
                }
            };
            // Items have their own basis and acquisition clock; legs inherit
            // the header tail. An item's written tail is applied below.
            if !matches!(role, Role::Leg { .. }) {
                event.basis = None;
                event.acquired = None;
            }
            let pending = matches!(role, Role::Leg { .. })
                && words.get(at).is_some_and(|t| t.text == "(")
                && words
                    .get(at + 1)
                    .is_some_and(|t| t.text == "?" || decimal(t.text).is_ok())
                && words.get(at + 2).is_some_and(|t| is_unit(t.text))
                && words.get(at + 3).is_some_and(|t| t.text == ")");
            if pending {
                at += 1;
            }
            let (amount, used) = if words.get(at).is_some_and(|t| t.text == "...") {
                (Amount::Remainder, 1)
            } else if words.get(at).is_some_and(|t| t.text == "all") {
                let unit = words
                    .get(at + 1)
                    .filter(|t| is_unit(t.text))
                    .map(|t| self.reference(Namespace::Value, t, file));
                (Amount::All(unit), 1 + usize::from(unit.is_some()))
            } else if words.get(at).is_some_and(|t| t.text == "=") {
                let Some((quantity, used)) = self.amount(words.slice(at + 1..), location) else {
                    self.error(
                        Code::Syntax,
                        location,
                        "a balance target needs an amount and unit",
                    );
                    continue;
                };
                (Amount::Target(quantity), used + 1)
            } else {
                let Some(amount) = self.flow_amount(words.slice(at..), location) else {
                    self.error(
                        Code::Syntax,
                        location,
                        "a flow component needs an amount, share, balance target or remainder",
                    );
                    continue;
                };
                amount
            };
            if matches!(amount, Amount::Hole(_))
                && (implicit_remainder || !matches!(role, Role::Leg { .. }))
            {
                self.error(Code::InvalidAmount, location, "an observed amount hole belongs to an authored split leg; contract and item amounts use expressions or supplied inputs");
                continue;
            }
            let mut tail = at + used;
            if pending {
                if matches!(amount, Amount::Hole(_))
                    || words.get(tail).is_none_or(|t| t.text != ")")
                {
                    self.error(
                        Code::InvalidAmount,
                        location,
                        "a pending component needs a known amount and closing parenthesis",
                    );
                    continue;
                }
                tail += 1;
            }
            if !self.tail(&mut event, words.slice(tail..), TailPolicy::Component) {
                continue;
            }
            has_targets |= matches!(amount, Amount::Target(_));
            has_legs |= matches!(role, Role::Leg { .. });
            let mut part = Part::new(event, amount, role);
            part.mode = pending.then_some(Mode::Pending);
            self.book.parts.push(part);
        }
        let id = self.book.flows.len() as u32;
        self.book.flows.push(Flow {
            parts: start..self.book.parts.len(),
            implicit_remainder,
            valid: self.book.diagnostics.len() == diagnostics,
            total,
            has_targets,
            has_legs,
        });
        id
    }
    fn split(
        &mut self,
        doc: &Document<'_>,
        file: u32,
        header: &Event,
        children: &[usize],
        total: Option<crate::flow::Amount>,
    ) {
        let id = self.compound(doc, file, header, children, false, total);
        let mut event = header.clone();
        event.action = Action::Compound(id);
        self.book.events.push(event);
    }
    fn promise(&mut self, doc: &Document<'_>, file: u32, node: usize) {
        use crate::flow::{Amount, Part, Role};
        let t = doc.words(node);
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        let Some(name) = t.get(1).map(|t| self.contract_sym(t.text)) else {
            return;
        };
        let party = t
            .iter()
            .position(|t| t.text == "with")
            .and_then(|i| t.get(i + 1))
            .map(|t| self.party(t, file))
            .unwrap_or_else(|| self.sym(t.at(1).text));
        if !t.iter().any(|token| token.text == "with") {
            self.source_use(
                SourceKind::Endpoint(PartyRole::DefaultParty),
                Location {
                    file,
                    span: t.at(1).span,
                },
            );
        }
        let diagnostics = self.book.diagnostics.len();
        let stream_start =
            u32::try_from(self.book.promises.streams.len()).expect("stream arena exhausted");
        let mut contract = Contract {
            name,
            party,
            start: Day::MIN,
            end: Day::MAX,
            location,
            anchor: self
                .book
                .definitions
                .get(&name)
                .map_or(Anchor::default(), |d| d.anchor),
            streams: stream_start..stream_start,
            inputs: None,
            loan: None,
        };
        let mut policy = StreamPolicy::default();
        let mut has_policy = false;
        let mut schedules = SmallVec::<[usize; 2]>::new();
        let mut components = Vec::new();
        let mut loan_term = None;
        let mut deposit = None;
        let mut area = None;
        let mut shares = Vec::new();
        let mut share_nodes = Vec::new();
        let mut attribution = Attribution::default();
        for child in doc.children(node) {
            if self.control.cancelled() {
                return;
            }
            let w = doc.words(child);
            let loc = Location {
                file,
                span: doc.nodes[child].span,
            };
            match word(w, 0) {
                "from" => {
                    if let Some(day) = w.get(1).and_then(|t| t.text.parse().ok()) {
                        contract.start = day;
                    }
                    continue;
                }
                "until" => {
                    if let Some(day) = w.get(1).and_then(|t| t.text.parse().ok()) {
                        contract.end = day;
                    }
                    continue;
                }
                "grace" | "due" => {
                    let span = w.get(1).and_then(|t| CalendarSpan::parse(t.text));
                    if span.is_none() {
                        self.error(
                            Code::InvalidDate,
                            loc,
                            "a contract deadline or grace needs a calendar span",
                        );
                    }
                    if word(w, 0) == "grace" {
                        policy.grace = span;
                    } else {
                        policy.deadline = span;
                        if w.len() > 2 {
                            self.error(Code::Unsupported,loc,"deadline reparations need a promised effect program; the else clause is not implemented");
                        }
                    }
                    has_policy = true;
                    continue;
                }
                "for" | "covers" => {
                    let period = match word(w, 2) {
                        "month" => Some(crate::dimension::Period::Month),
                        "year" => Some(crate::dimension::Period::Year),
                        _ => None,
                    };
                    let recognition = match (word(w, 0), word(w, 1), period) {
                        ("for", "last", Some(p)) => Some(Recognition::Last(p)),
                        ("covers", "the", Some(p)) => Some(Recognition::Covers(p)),
                        _ => None,
                    };
                    if let Some(r) = recognition {
                        policy.recognition = if policy.recognition == Recognition::OnTheDay {
                            r
                        } else {
                            Recognition::Conflict
                        };
                    } else {
                        self.error(
                            Code::InvalidDate,
                            loc,
                            "recognition needs `for last month/year` or `covers the month/year`",
                        );
                    }
                    has_policy = true;
                    continue;
                }
                "prorated" => {
                    policy.prorated = true;
                    has_policy = true;
                    continue;
                }
                "rising" => {
                    if let Some(rate) = w
                        .get(1)
                        .and_then(|t| decimal(t.text).ok())
                        .filter(|r| *r >= Money::ZERO)
                    {
                        policy.escalation = Escalation::Rising(rate);
                    } else {
                        self.error(
                            Code::InvalidAmount,
                            loc,
                            "rising needs a nonnegative yearly rate",
                        );
                    }
                    has_policy = true;
                    continue;
                }
                "indexed" => {
                    if word(w, 1) == "to" && word(w, 3) == "yearly" {
                        policy.escalation = Escalation::Indexed(self.sym(word(w, 2)));
                    } else {
                        self.error(Code::Syntax, loc, "write `indexed to PARAM yearly`");
                    }
                    has_policy = true;
                    continue;
                }
                "input" => {
                    if word(w, 1) == "empty"
                        || w.get(1).is_none_or(|t| {
                            t.kind != Kind::Word || is_unit(t.text) || decimal(t.text).is_ok()
                        })
                    {
                        self.error(Code::Syntax, loc, "an input needs a name");
                        continue;
                    }
                    if let Some(token) = w.get(1) {
                        let input = Input {
                            name: self.sym(token.text),
                            unit: w.get(2).map(|u| self.sym(u.text)),
                            location: Location {
                                file,
                                span: token.span,
                            },
                        };
                        let schema = match contract.inputs {
                            Some(id) => id,
                            None => {
                                let at = contract_offset(self.book.promises.inputs.len());
                                let id = self.book.promises.add_schema(at..at);
                                contract.inputs = Some(id);
                                id
                            }
                        };
                        if self
                            .book
                            .promises
                            .inputs(&contract)
                            .any(|(_, i)| i.name == input.name)
                        {
                            self.error(Code::Duplicate, loc, "contract input is declared twice");
                        } else {
                            let id = InputId(contract_offset(self.book.promises.inputs.len()));
                            self.book.references.push(Reference {
                                target: ReferenceTarget::InputDeclaration(id),
                                location: input.location,
                            });
                            self.book.promises.add_input(schema, input);
                        }
                    }
                    continue;
                }
                "area" => {
                    area = self.amount(w.slice(1..), loc).map(|(q, _)| q);
                    continue;
                }
                "share" => {
                    share_nodes.push(child);
                    continue;
                }
                "loan" => {
                    let principal = self.amount(w.slice(1..), loc);
                    let day = w
                        .iter()
                        .position(|t| t.text == "on")
                        .and_then(|i| w.get(i + 1))
                        .and_then(|t| t.text.parse().ok());
                    let rate = w
                        .iter()
                        .position(|t| t.text == "at")
                        .and_then(|i| w.get(i + 1))
                        .and_then(|t| decimal(t.text).ok());
                    let term = w
                        .iter()
                        .position(|t| t.text == "over")
                        .and_then(|i| w.get(i + 1))
                        .and_then(|t| CalendarSpan::parse(t.text));
                    if let (Some((principal, _)), Some(day), Some(rate), Some(term)) =
                        (principal, day, rate, term)
                    {
                        if principal.value <= Money::ZERO
                            || rate < Money::ZERO
                            || term.months < 0
                            || term.days < 0
                            || term.months == 0 && term.days == 0
                        {
                            self.error(
                                Code::InvalidAmount,
                                loc,
                                "loan principal and term must be positive, rate nonnegative",
                            );
                        } else if contract.loan.is_some() {
                            self.error(Code::Duplicate, loc, "a contract has only one loan");
                        } else {
                            loan_term = Some(term);
                            contract.start = day;
                            let mut loan = Box::new(Loan {
                                principal,
                                annual_rate: rate,
                                payments: 0,
                                originated: day,
                                recast: false,
                                reset: None,
                            });
                            self.loan_options(doc, file, child, &mut loan);
                            contract.loan = Some(loan);
                        }
                    } else {
                        self.error(
                            Code::Syntax,
                            loc,
                            "write `loan AMOUNT UNIT on DATE at RATE over SPAN`",
                        );
                    }
                    continue;
                }
                "prepay" | "resets" => {
                    self.error(Code::Syntax, loc, "loan options belong under the loan line");
                    continue;
                }
                "deposit" => {
                    if deposit.is_some() {
                        self.error(Code::Duplicate, loc, "a contract has only one deposit");
                    }
                    if let Some((amount, used)) = self.amount(w.slice(1..), loc) {
                        let rest = w.slice(1 + used..);
                        let holding = match rest.len() {
                            0 => Some(None),
                            2 if word(rest, 0) == "into" => {
                                Some(Some(self.endpoint(rest.at(1), file)))
                            }
                            _ => None,
                        };
                        if amount.value > Money::ZERO
                            && doc.children(child).next().is_none()
                            && let Some(holding) = holding
                        {
                            deposit = Some((amount, holding, loc));
                        } else {
                            self.error(
                                Code::InvalidAmount,
                                loc,
                                "write `deposit POSITIVE AMOUNT UNIT [into ACCOUNT]`",
                            );
                        }
                    }
                    continue;
                }
                "law" => {
                    self.rule(doc, file, child, name);
                    continue;
                }
                "also" => {
                    self.also(doc, file, child, name);
                    continue;
                }
                _ => {}
            }
            if let Some(purpose) = word(w, 0).strip_prefix('#') {
                attribution.purpose = self.purpose_sym(purpose);
                if word(w, 1) == "of" {
                    attribution.object = self.sym(word(w, 2));
                }
                continue;
            }
            let w = if word(w, 0) == "about" {
                w.slice(1..)
            } else {
                w
            };
            if w.iter().any(|t| {
                matches!(
                    t.text,
                    "daily" | "weekly" | "monthly" | "quarterly" | "yearly" | "every"
                )
            }) && !matches!(word(w, 0), "->" | "<-" | "+" | "-")
            {
                schedules.push(child);
            } else if matches!(word(w, 0), "->" | "<-" | "+" | "-" | "empty" | "(")
                || decimal(word(w, 0)).is_ok()
            {
                components.push(child);
            }
        }
        for child in share_nodes {
            let w = doc.words(child);
            let loc = Location {
                file,
                span: doc.nodes[child].span,
            };
            let for_at = w.iter().position(|t| t.text == "for");
            let ratio = if w.get(2).is_some_and(|t| is_unit(t.text)) {
                self.amount(w.slice(1..), loc).and_then(|(q, _)| {
                    area.filter(|a| a.unit == q.unit && a.value > Money::ZERO)
                        .and_then(|a| {
                            crate::expr::Scalar::from_money(q.value)?
                                .checked_div(crate::expr::Scalar::from_money(a.value)?)
                        })
                })
            } else {
                word(w, 1).parse::<crate::expr::Scalar>().ok()
            };
            if let (Some(ratio), Some(owner)) = (ratio, for_at.and_then(|i| w.get(i + 1))) {
                if ratio.is_negative() || ratio > crate::expr::Scalar::from_integer(1) {
                    self.error(
                        Code::InvalidAmount,
                        loc,
                        "a share must be between zero and one",
                    );
                } else {
                    shares.push((ratio, self.sym(owner.text), loc));
                }
            } else {
                self.error(Code::InvalidAmount,loc,"a share needs a fraction, percent, or measured amount, followed by `for OWNER`");
            }
        }
        let mut kinds = SmallVec::<[StreamKind; 2]>::new();
        if let Some(schema) = contract.inputs {
            self.book.add_lexical(file, node, Some(schema));
        }
        self.input_scope = contract.inputs;
        for child in schedules {
            let words = doc.words(child);
            if let Some(token) = words.iter().find(|token| token.text == "against") {
                self.error(
                    Code::Unsupported,
                    Location {
                        file,
                        span: token.span,
                    },
                    "against needs a dated transaction, not a recurring schedule",
                );
                continue;
            }
            let mut w = if word(words, 0) == "about" {
                words.slice(1..)
            } else {
                words
            };
            let loc = Location {
                file,
                span: doc.nodes[child].span,
            };
            let kind = if word(w, 0) == "buy" {
                let unit = self.sym(word(w, 1));
                if word(w, 2) != "for" {
                    self.error(
                        Code::Syntax,
                        loc,
                        "a standing buy needs `buy UNIT for AMOUNT` ",
                    );
                }
                w = w.slice(3..);
                StreamKind::Standing(unit)
            } else {
                StreamKind::Regular
            };
            if kinds
                .iter()
                .any(|old| std::mem::discriminant(old) == std::mem::discriminant(&kind))
            {
                self.error(
                    Code::Unsupported,
                    loc,
                    "a contract has one regular and one standing schedule",
                );
                continue;
            }
            kinds.push(kind);
            let mut header = PaymentHeader {
                payment: Payment::Literal(Quantity::new(Money::ZERO, self.book.base)),
                holding: Sym(0),
                incoming: false,
                attribution,
                purpose_from: crate::PurposeFrom::Contract(name),
            };
            if let Some((amount, used)) = self.amount_source(w, loc) {
                header.payment = match amount {
                    Amount::Exact(q) => {
                        if q.value < Money::ZERO {
                            self.error(
                                Code::InvalidAmount,
                                loc,
                                "a schedule literal carries no sign; reverse from/into instead",
                            );
                        }
                        Payment::Literal(q)
                    }
                    Amount::Expression(id) => Payment::Computed(id),
                    _ => {
                        self.error(
                            Code::InvalidAmount,
                            loc,
                            "a schedule header needs an amount expression",
                        );
                        Payment::Literal(Quantity::new(Money::ZERO, self.book.base))
                    }
                };
                w = w.slice(used..);
            } else if contract.loan.is_some() {
                header.payment = Payment::Loan;
            }
            let mut cadence = Cadence::Months(1);
            let mut on = SmallVec::<[Landing; 2]>::new();
            for (i, token) in w.iter().enumerate() {
                match token.text {
                    "daily" => cadence = Cadence::Days(1),
                    "weekly" => cadence = Cadence::Days(7),
                    "monthly" => {
                        cadence = if i > 0 && word(w, i - 1) == "twice" {
                            on = smallvec![Landing::Day(15), Landing::Day(0)];
                            Cadence::TwiceMonthly
                        } else {
                            Cadence::Months(1)
                        };
                    }
                    "quarterly" => cadence = Cadence::Months(3),
                    "yearly" => cadence = Cadence::Months(12),
                    "every" => {
                        if let Some(span) = w.get(i + 1).and_then(|t| CalendarSpan::parse(t.text)) {
                            cadence = if span.months > 0 {
                                Cadence::Months(span.months as u32)
                            } else {
                                Cadence::Days(span.days.max(1) as u32)
                            };
                        }
                    }
                    "on" => {
                        let mut days = SmallVec::new();
                        for t in w.slice(i + 1..).iter() {
                            if t.text == "," {
                                continue;
                            }
                            if let Some(day) = Landing::parse(t.text) {
                                days.push(day);
                            } else {
                                break;
                            }
                        }
                        if !days.is_empty() {
                            on = days;
                        }
                    }
                    "from" | "into" => {
                        if let Some(holding) = w.get(i + 1) {
                            header.holding = self.endpoint(holding, file);
                            header.incoming = token.text == "into";
                        }
                    }
                    _ => {}
                }
            }
            if let Some(purpose) = words.iter().find_map(|t| t.text.strip_prefix('#')) {
                header.attribution.purpose = self.purpose_sym(purpose);
                if let Some(i) = words.iter().position(|t| t.text == "of")
                    && let Some(t) = words.get(i + 1)
                {
                    header.attribution.object = self.sym(t.text);
                }
            }
            if header.holding == Sym(0) {
                self.error(
                    Code::UnknownName,
                    loc,
                    "a contract schedule needs `from ACCOUNT` or `into ACCOUNT`",
                );
            }
            on.sort_unstable_by_key(|d| d.order());
            on.dedup();
            if kind == StreamKind::Regular
                && let Some(loan) = &mut contract.loan
            {
                match Loan::payment_count(loan_term.unwrap(), cadence) {
                    Some(n) => loan.payments = n,
                    None => self.error(
                        Code::InvalidAmount,
                        loc,
                        "loan term and cadence need between one and 100000 payments",
                    ),
                }
            }
            let mut event = Event::at(
                contract.start,
                if header.incoming {
                    party
                } else {
                    header.holding
                },
                Action::Transfer,
                loc,
                contract.anchor,
            );
            event.to = if header.incoming {
                header.holding
            } else {
                party
            };
            event.quantity = if let Payment::Literal(q) = header.payment {
                Some(q)
            } else {
                None
            };
            event.attribution = header.attribution;
            event.purpose_from = header.purpose_from;
            let mut body = None;
            if !components.is_empty() || !shares.is_empty() {
                let id = self.compound(doc, file, &event, &components, true, None);
                for &(ratio, owner, location) in &shares {
                    let mut e = event.clone();
                    e.attribution.owner = owner;
                    e.location = location;
                    self.book.parts.push(Part::new(
                        e,
                        Amount::Share { ratio, of: None },
                        Role::Carve,
                    ));
                }
                self.book.flows[id as usize].parts.end = self.book.parts.len();
                body = Some(FlowId::new(id));
            }
            self.book.promises.push_stream(
                Stream {
                    contract: name,
                    kind,
                    cadence,
                    on: 0..0,
                    header,
                    body,
                    policy: None,
                },
                &on,
                has_policy.then_some(policy),
            );
        }
        self.input_scope = None;
        contract.streams.end = contract_offset(self.book.promises.streams.len());
        if contract.loan.is_some() && !kinds.contains(&StreamKind::Regular) {
            self.error(
                Code::WrongKind,
                location,
                "a loan needs a regular repayment schedule",
            );
            contract.loan = None;
        }
        if contract.streams.is_empty() {
            self.error(
                Code::UnknownName,
                location,
                "a contract needs a regular or standing schedule",
            );
        }
        if let Some((amount, holding, location)) = deposit {
            self.deposits.push(Deposit {
                promise: self.book.promises.len(),
                amount,
                holding,
                location,
            });
        }
        let valid = !self.book.diagnostics[diagnostics..]
            .iter()
            .any(|d| d.severity == Severity::Error);
        if !valid {
            for at in contract.streams.clone() {
                let stream = &mut self.book.promises.streams[at as usize];
                let id = match stream.body {
                    Some(id) => id,
                    None => {
                        let id = contract_offset(self.book.flows.len());
                        self.book.flows.push(crate::flow::Flow {
                            parts: self.book.parts.len()..self.book.parts.len(),
                            implicit_remainder: true,
                            valid: false,
                            total: None,
                            has_targets: false,
                            has_legs: false,
                        });
                        let id = FlowId::new(id);
                        stream.body = Some(id);
                        id
                    }
                };
                self.book.flows[id.index() as usize].valid = false;
            }
        }
        self.book.promises.push(contract);
    }
    fn check_deposits(&mut self) {
        for deposit in std::mem::take(&mut self.deposits) {
            if self.control.cancelled() {
                return;
            }
            let promise = &self.book.promises[deposit.promise];
            // Reference deposit ownership follows the regular schedule, or the
            // sole standing schedule when no regular payment exists.
            let selected = self
                .book
                .promises
                .regular(promise)
                .or_else(|| self.book.promises.streams(promise).next());
            let Some((stream_id, stream)) = selected else {
                continue;
            };
            let source_holding = stream.header.holding;
            let written = deposit.holding.unwrap_or(source_holding);
            let holding = self
                .book
                .resolve_name(self.book.text(written), None)
                .ok()
                .flatten();
            let problem = match holding {
                None => Some((Code::UnknownName, "deposit holding is missing or ambiguous")),
                Some(holding)
                    if !self
                        .book
                        .definitions
                        .get(&holding)
                        .is_some_and(|d| d.sort == Sort::Account)
                        && !self.book.owners.contains(&holding) =>
                {
                    Some((
                        Code::WrongKind,
                        "a deposit is held in an account or owner's holding",
                    ))
                }
                Some(holding) if self.book.owner(holding) != self.book.owner(source_holding) => {
                    Some((
                        Code::WrongKind,
                        "the deposit holding belongs to another owner",
                    ))
                }
                Some(holding)
                    if self
                        .book
                        .names
                        .get("holds")
                        .and_then(|key| self.book.property_record(holding, key))
                        .is_some_and(|property| {
                            !self
                                .book
                                .arguments(property.value)
                                .ok()
                                .into_iter()
                                .flat_map(|arguments| arguments.iter())
                                .filter_map(|argument| argument.atom_name())
                                .any(|unit| unit == self.book.text(deposit.amount.unit))
                        }) =>
                {
                    Some((
                        Code::UnitMismatch,
                        "the deposit holding does not accept this unit",
                    ))
                }
                _ => None,
            };
            if let Some((code, message)) = problem {
                self.error(code, deposit.location, message);
                let template = match self.book.stream(stream_id).body.map(|id| id.index()) {
                    Some(template) => template,
                    None => {
                        let template = self.book.flows.len() as u32;
                        self.book.flows.push(crate::flow::Flow {
                            parts: self.book.parts.len()..self.book.parts.len(),
                            implicit_remainder: true,
                            valid: false,
                            total: None,
                            has_targets: false,
                            has_legs: false,
                        });
                        template
                    }
                };
                self.book.flows[template as usize].valid = false;
                *self.book.promises.body_mut(stream_id) = Some(FlowId::new(template));
            }
        }
    }
    fn loan_options(&mut self, doc: &Document<'_>, file: u32, node: usize, loan: &mut Loan) {
        let (mut prepay, mut resets) = (false, false);
        for child in doc.children(node) {
            if self.control.cancelled() {
                return;
            }
            let words = doc.words(child);
            let location = Location {
                file,
                span: doc.nodes[child].span,
            };
            if doc.children(child).next().is_some() {
                self.error(
                    Code::Syntax,
                    location,
                    "loan options cannot contain nested properties",
                );
            }
            match words.at(0).text {
                "prepay" if prepay => self.error(
                    Code::Duplicate,
                    location,
                    "a loan has only one prepayment rule",
                ),
                "prepay" => {
                    prepay = true;
                    match (words.len(), words.at(1).text) {
                        (2, "shortens") => loan.recast = false,
                        (2, "recasts") => loan.recast = true,
                        _ => self.error(
                            Code::Syntax,
                            location,
                            "write `prepay shortens` or `prepay recasts`",
                        ),
                    }
                }
                "resets" if resets => {
                    self.error(Code::Duplicate, location, "a loan has only one reset rule")
                }
                "resets" => {
                    resets = true;
                    loan.reset = self.loan_reset(words, location, loan.originated);
                }
                _ => self.error(
                    Code::Unsupported,
                    location,
                    "only prepay and resets are supported under a loan",
                ),
            }
        }
    }
    fn loan_reset(
        &mut self,
        words: Tokens<'_, '_>,
        location: Location,
        originated: Day,
    ) -> Option<LoanReset> {
        let parsed = (|| {
            let every = CalendarSpan::parse(words.at(1).text)?;
            let from = words.at(3).text.parse::<Day>().ok()?;
            let margin = decimal(words.at(7).text).ok()?;
            if words.len() < 8
                || words.at(2).text != "from"
                || words.at(4).text != "to"
                || words.at(6).text != "+"
                || !words.at(7).text.ends_with('%')
                || every.months < 0
                || every.days < 0
                || every.months == 0 && every.days == 0
                || from < originated
                || margin < Money::ZERO
            {
                return None;
            }
            let mut reset = LoanReset {
                every,
                from,
                index: {
                    self.source_use(
                        SourceKind::ParameterUse,
                        Location {
                            file: location.file,
                            span: words.at(5).span,
                        },
                    );
                    self.sym(words.at(5).text)
                },
                margin,
                cap: None,
                life: None,
            };
            let mut at = 8;
            while at < words.len() {
                let limit = match words.at(at).text {
                    "cap" => &mut reset.cap,
                    "life" => &mut reset.life,
                    _ => return None,
                };
                let value = decimal(words.at(at + 1).text).ok()?;
                if !words.at(at + 1).text.ends_with('%')
                    || !(Money::ZERO..=Money::ONE).contains(&value)
                    || limit.replace(value).is_some()
                {
                    return None;
                }
                at += 2;
            }
            Some(reset)
        })();
        if parsed.is_none() {
            self.error(Code::InvalidAmount, location, "write `resets SPAN from DATE to PARAM + PERCENT [cap PERCENT] [life PERCENT]`, with a positive interval and a date on or after origination");
        }
        parsed
    }
    fn loan_indexes(&mut self) {
        let book = &mut self.book;
        for (index, location) in book.promises.reset_indexes_mut() {
            if self.control.cancelled() {
                return;
            }
            let scope = book.scopes[location.file as usize];
            let parameter = match book.parameter_scope.get(&(scope, *index)) {
                Some(Some(index)) => Some(*index),
                Some(None) => None,
                None => Some(*index),
            };
            let error = match parameter.and_then(|parameter| book.parameters.get(&parameter)) {
                Some(parameter)
                    if parameter
                        .dimension
                        .is_none_or(|dim| dim == crate::dimension::Dim::Number) =>
                {
                    *index = parameter.name;
                    None
                }
                Some(_) => Some((
                    Code::UnitMismatch,
                    "a loan reset index needs a dimensionless parameter",
                )),
                None => Some((
                    Code::UnknownName,
                    "loan reset index is missing or ambiguous in this scope",
                )),
            };
            if let Some((code, message)) = error {
                book.diagnostics
                    .push(Diagnostic::error(code, location, message));
            }
        }
    }
    fn budget(&mut self, tokens: Tokens<'_, '_>, location: Location, subject: Option<Sym>) {
        let purpose = subject
            .unwrap_or_else(|| self.reference(Namespace::Purpose, tokens.at(1), location.file));
        let body = if subject.is_some() {
            tokens
        } else {
            tokens.slice(1..)
        };
        let anchor = self.anchor(location.file, tokens);
        self.budget_row(body, location, purpose, Day::MIN, anchor);
    }
    fn budget_row(
        &mut self,
        tokens: Tokens<'_, '_>,
        location: Location,
        purpose: Sym,
        from: Day,
        anchor: Anchor,
    ) {
        self.with_source_context(
            SourceContext {
                site: crate::expr::EvaluationSite::Budget,
                day: (from != Day::MIN).then_some(from),
                ..Default::default()
            },
            |compiler| compiler.parse_budget_row(tokens, location, purpose, from, anchor),
        );
    }
    fn parse_budget_row(
        &mut self,
        tokens: Tokens<'_, '_>,
        location: Location,
        purpose: Sym,
        from: Day,
        anchor: Anchor,
    ) {
        let body = tokens.slice(1..);
        let parsed = if body.get(0).map_or("", |word| word.text).ends_with('%')
            && body.get(1).map_or("", |word| word.text) == "of"
        {
            body.get(2)
                .filter(|word| word.text.starts_with('#'))
                .and_then(|word| {
                    let rate = decimal(body.get(0).map_or("", |word| word.text)).ok()?;
                    Some((
                        Allowance::Share {
                            rate,
                            purpose: self.reference(Namespace::Purpose, word, location.file),
                        },
                        3,
                    ))
                })
        } else if body.iter().any(|word| word.text == "?") {
            None
        } else {
            self.flow_amount(body, location)
                .and_then(|(amount, used)| match amount {
                    crate::flow::Amount::Exact(quantity) => {
                        Some((Allowance::Amount(quantity), used))
                    }
                    crate::flow::Amount::Expression(id) => Some((Allowance::Expression(id), used)),
                    _ => None,
                })
        };
        let Some((allowance, used)) = parsed else {
            self.error(
                Code::Syntax,
                location,
                "a budget needs a literal, purpose share or computed allowance",
            );
            return;
        };
        if let Allowance::Expression(id) = allowance {
            let mut unavailable = None;
            if let Ok(program) = self.book.expression(id).program() {
                program.visit_name_uses(|usage| {
                    if unavailable.is_none()
                        && usage.reads_value(&self.book.names)
                        && crate::expr::ContextName::lookup(usage.text()).is_some_and(|name| {
                            name.availability(crate::expr::EvaluationSite::Budget)
                                == crate::expr::Availability::Unavailable
                        })
                    {
                        unavailable = Some((usage.span(), usage.text().to_owned()));
                    }
                });
            }
            if let Some((span, name)) = unavailable {
                let start = body.at(0).span.start;
                self.error(
                    Code::WrongKind,
                    Location {
                        file: location.file,
                        span: axiom_syntax::Span {
                            start: start + span.start,
                            end: start + span.end,
                        },
                    },
                    format!("{name} is unavailable in a budget allowance"),
                );
                return;
            }
        }
        let period = match body.get(used).map_or("", |word| word.text) {
            "monthly" => BudgetPeriod::Month,
            "yearly" => BudgetPeriod::Year,
            _ => {
                self.error(
                    Code::Syntax,
                    location,
                    "a budget period is monthly or yearly",
                );
                return;
            }
        };
        let mut tail = used + 1;
        let carries = (body.get(tail).map_or("", |word| word.text) == "carries").then_some(true);
        tail += usize::from(carries.is_some());
        let mut funding = None;
        if body.get(tail).is_some_and(|word| word.text == "funded") {
            if body.get(tail + 1).is_none_or(|word| word.text != "from")
                || body.get(tail + 3).is_none_or(|word| word.text != "into")
                || body.get(tail + 4).is_none()
            {
                self.error(
                    Code::Syntax,
                    location,
                    "write funded from ACCOUNT into ACCOUNT",
                );
                return;
            }
            funding = Some([tail + 2, tail + 4].map(|index| {
                let word = body.at(index);
                (
                    self.sym(word.text),
                    Location {
                        file: location.file,
                        span: word.span,
                    },
                )
            }));
            tail += 5;
        }
        let mut until = Day::MAX;
        let mut through = false;
        let mut description = false;
        while tail < body.len() {
            let word = body.at(tail);
            if from != Day::MIN && word.text == "until" && !through {
                let Some(day) = body
                    .get(tail + 1)
                    .and_then(|word| deadline(word.text, from))
                else {
                    self.error(
                        Code::InvalidDate,
                        location,
                        "a budget until needs a valid date",
                    );
                    return;
                };
                until = day;
                through = true;
                tail += 2;
            } else if from != Day::MIN && word.text.starts_with('^') && word.text.len() > 1 {
                tail += 1;
            } else if from != Day::MIN && word.kind == Kind::String && !description {
                description = true;
                tail += 1;
            } else {
                self.error(
                    Code::Syntax,
                    Location {
                        file: location.file,
                        span: word.span,
                    },
                    "unexpected or repeated budget fields",
                );
                return;
            }
        }
        if until < from {
            self.error(
                Code::InvalidDate,
                location,
                "a budget change ends before it starts",
            );
            return;
        }
        for name in std::iter::once(purpose).chain(match allowance {
            Allowance::Share { purpose, .. } => Some(purpose),
            _ => None,
        }) {
            if !self
                .book
                .definitions
                .get(&name)
                .is_some_and(|definition| definition.sort == Sort::Purpose)
            {
                self.error(
                    Code::UnknownName,
                    location,
                    format!("there is no budget purpose `{}`", self.book.text(name)),
                );
                return;
            }
        }
        if from == Day::MIN
            && self
                .budget_rows
                .iter()
                .any(|row| row.purpose == purpose && row.from == Day::MIN)
        {
            self.error(
                Code::Duplicate,
                location,
                "a purpose has only one starting budget",
            );
            return;
        }
        self.budget_rows.push(BudgetRow {
            purpose,
            from,
            until,
            terms: BudgetTerms {
                allowance,
                period,
                carries: false,
            },
            carries,
            funding,
            anchor,
            location,
        });
    }
    fn finish_budgets(&mut self) {
        let mut rows = std::mem::take(&mut self.budget_rows);
        rows.sort_by_key(|row| (row.purpose, row.from));
        let count = rows
            .iter()
            .enumerate()
            .filter(|(index, row)| *index == 0 || rows[*index - 1].purpose != row.purpose)
            .count();
        self.book.budgets.reserve_exact(count);
        self.book.rules.reserve_exact(count);
        let mut at = 0;
        while at < rows.len() {
            if self.control.cancelled() {
                return;
            }
            let end = at + rows[at..].partition_point(|row| row.purpose == rows[at].purpose);
            let initial = &rows[at];
            let purpose = initial.purpose;
            let (starts, anchor, location) = (initial.from, initial.anchor, initial.location);
            let mut layers: Vec<crate::temporal::Layer<BudgetTerms>> =
                Vec::with_capacity(end - at + usize::from(starts != Day::MIN));
            if starts != Day::MIN {
                layers.push(crate::temporal::Layer {
                    from: Day::MIN,
                    until: Day::MAX,
                    value: BudgetTerms {
                        allowance: Allowance::Amount(Quantity::new(Money::ZERO, self.book.base)),
                        period: initial.terms.period,
                        carries: false,
                    },
                    anchor,
                    location,
                });
            }
            let mut valid = false;
            for row in &rows[at..end] {
                if self.control.cancelled() {
                    return;
                }
                let mut funding_valid = true;
                for &(name, location) in row.funding.iter().flatten() {
                    if self.control.cancelled() {
                        return;
                    }
                    let code = match self.book.resolve_name(self.book.text(name), None) {
                        Ok(Some(name))
                            if self
                                .book
                                .definitions
                                .get(&name)
                                .is_some_and(|definition| definition.sort == Sort::Account) =>
                        {
                            self.known_use(name, location);
                            None
                        }
                        Err(code) => Some(code),
                        _ => Some(Code::UnknownName),
                    };
                    if let Some(code) = code {
                        self.error(code, location, "budget funding must name a known account");
                        funding_valid = false;
                    }
                }
                if !funding_valid {
                    if !valid {
                        break;
                    }
                    continue;
                }
                valid = true;
                let prior = layers
                    .iter()
                    .rev()
                    .find(|layer| layer.from <= row.from && row.from <= layer.until)
                    .map(|layer| layer.value);
                let mut terms = row.terms;
                terms.carries = row
                    .carries
                    .unwrap_or(prior.is_some_and(|terms| terms.carries));
                layers.push(crate::temporal::Layer {
                    from: row.from,
                    until: row.until,
                    value: terms,
                    anchor: row.anchor,
                    location: row.location,
                });
            }
            if !valid {
                at = end;
                continue;
            }
            let index = self.book.budgets.len() as u32;
            self.book.budgets.push(Budget {
                recurrence: None,
                purpose,
                starts,
                terms: crate::temporal::Temporal::compile(layers).unwrap(),
                anchor,
                location,
            });
            let first = self.book.steps.len();
            self.book.steps.push(RuleStep {
                location,
                kind: Instruction::Budget(index),
            });
            self.book.rules.push(Rule {
                scope: self.book.scopes[location.file as usize],
                anchor,
                name: purpose,
                subject: purpose,
                trigger: Trigger::Post,
                closing: None,
                steps: first..self.book.steps.len(),
                location,
            });
            at = end;
        }
    }
    fn slot(&mut self, t: Tokens<'_, '_>, location: Location) -> Option<crate::schema::Slot> {
        use crate::schema::{Cardinality, Range, Slot, Weight};
        let at = |index| Location {
            file: location.file,
            span: t.get(index).map_or_else(
                || {
                    let end = t.iter().next_back().unwrap().span.end;
                    axiom_syntax::Span { start: end, end }
                },
                |token| token.span,
            ),
        };
        let Some(name) = t.get(1).filter(|token| token.kind == Kind::Word) else {
            self.error(Code::Syntax, at(1), "a slot needs a name");
            return None;
        };
        let Some(raw) = t.get(2).filter(|token| token.kind == Kind::Word) else {
            self.error(Code::Syntax, at(2), "a slot needs a range");
            return None;
        };
        let words = raw.text == "one" && word(t, 3) == "of";
        let named = words
            || !is_unit(raw.text)
                && !matches!(
                    raw.text,
                    "number"
                        | "percent"
                        | "amount"
                        | "date"
                        | "span"
                        | "text"
                        | "bool"
                        | "place"
                        | "asset"
                        | "unit"
                        | "kind"
                        | "purpose"
                );
        let first = if words { 4 } else { 2 };
        let mut end = if named { first } else { 3 };
        if named {
            loop {
                if self.control.cancelled() {
                    return None;
                }
                if t.get(end).is_none_or(|token| token.kind != Kind::Word) {
                    self.error(
                        Code::Syntax,
                        at(end),
                        "a slot range needs a name after `one of` or `|`",
                    );
                    return None;
                }
                end += 1;
                if word(t, end) != "|" {
                    break;
                }
                end += 1;
            }
        }
        let range_end = end;
        let cardinality = match word(t, end) {
            "many" => {
                end += 1;
                Cardinality::Many
            }
            "some" => {
                end += 1;
                Cardinality::Some
            }
            "optional" => {
                end += 1;
                Cardinality::Optional
            }
            _ => Cardinality::One,
        };
        let mut weight_tokens = None;
        if word(t, end) == "by" {
            end += 1;
            if t.get(end).is_none_or(|token| token.kind != Kind::Word) {
                self.error(Code::Syntax, at(end), "`by` needs a weight name");
                return None;
            }
            let name = end;
            end += 1;
            let unit = t.get(end).filter(|token| is_unit(token.text));
            if unit.is_some() {
                end += 1;
            }
            weight_tokens = Some((t.at(name), unit));
        }
        if t.get(end).is_some() {
            self.error(
                Code::Syntax,
                at(end),
                "unexpected token after slot range, cardinality and weight",
            );
            return None;
        }
        if weight_tokens.is_some() && !cardinality.repeating() {
            self.error(
                Code::WrongKind,
                location,
                "a weighted slot must take many or some values",
            );
            return None;
        }
        // Publish bindings only after the whole production is accepted. Slot
        // alternatives keep their authored token spans and ordinary spellings.
        let mut names = Vec::new();
        if named {
            for token in t
                .slice(first..range_end)
                .iter()
                .filter(|token| token.text != "|")
            {
                if self.control.cancelled() {
                    return None;
                }
                names.push(if words {
                    self.sym(token.text)
                } else {
                    self.reference(Namespace::Kind, token, location.file)
                });
            }
        }
        let range = match raw.text {
            "number" => Range::Number,
            "percent" => Range::Percent,
            "amount" => Range::Amount(None),
            "date" => Range::Date,
            "span" => Range::Span,
            "text" => Range::Text,
            "bool" => Range::Bool,
            "place" | "asset" => Range::Thing,
            "unit" => Range::Unit,
            "kind" => Range::Kind,
            "purpose" => Range::Purpose,
            "one" if words => Range::Words(names),
            unit if is_unit(unit) => match self.parameter_dimension(raw, location, false)? {
                crate::dimension::Dim::Of(unit) => Range::Amount(Some(unit)),
                dim => Range::Dimension(dim),
            },
            _ => Range::Kinds(names),
        };
        let weight = weight_tokens.map(|(name, unit)| Weight {
            name: self.sym(name.text),
            unit: unit.map(|unit| self.reference(Namespace::Value, unit, location.file)),
        });
        Some(Slot {
            name: self.sym(name.text),
            range,
            cardinality,
            weight,
            location,
        })
    }
    fn parameter_dimension(
        &mut self,
        token: axiom_syntax::Token<'_>,
        location: Location,
        known: bool,
    ) -> Option<crate::dimension::Dim<Sym>> {
        use crate::dimension::Dim;
        let text = token.text;
        let mut unit = |text: &str, offset: usize| {
            if !is_unit(text) {
                return None;
            }
            let name = if known {
                self.book
                    .names
                    .get(text)
                    .filter(|symbol| self.book.commodities.contains_key(symbol))
            } else {
                Some(self.sym(text))
            };
            if let Some(name) = name {
                crate::references::add(
                    &mut self.book.references,
                    Some(name),
                    ReferenceKind::Use,
                    Location {
                        file: location.file,
                        span: axiom_syntax::Span {
                            start: token.span.start + offset as u32,
                            end: token.span.start + offset as u32 + text.len() as u32,
                        },
                    },
                );
            }
            name
        };
        let dim = match text.split_once('/') {
            Some((top, bottom)) if !bottom.contains('/') => unit(top, 0)
                .zip(unit(bottom, top.len() + 1))
                .map(|(top, bottom)| Dim::Per(top, bottom)),
            Some(_) => None,
            None => unit(text, 0).map(Dim::Of),
        };
        if dim.is_none() {
            self.error(
                Code::InvalidAmount,
                location,
                "a parameter dimension needs known commodities: UNIT or UNIT/UNIT",
            );
        }
        dim
    }
    fn parameter(&mut self, doc: &Document<'_>, file: u32, node: usize) {
        let t = doc.words(node);
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        let Some(token) = t.get(1) else { return };
        let dimension = if let Some(unit) = t.get(2) {
            let Some(dim) = self.parameter_dimension(unit, location, true) else {
                return;
            };
            Some(dim)
        } else {
            None
        };
        let plain = self.sym(token.text);
        let scope = self.book.scopes[file as usize];
        let name = if scope == Sym(0) {
            plain
        } else {
            self.sym(&format!("{}::{}", self.book.text(scope), token.text))
        };
        self.book.parameter_scope.insert((scope, plain), Some(name));
        if self.book.parameters.contains_key(&name) {
            for reference in &mut self.book.references {
                if reference.target == ReferenceTarget::ParameterDeclaration(name) {
                    reference.target = ReferenceTarget::Literal;
                }
            }
        }
        self.book.references.push(Reference {
            target: ReferenceTarget::ParameterDeclaration(name),
            location: Location {
                file,
                span: token.span,
            },
        });
        self.reference_context = SourceContext {
            site: crate::expr::EvaluationSite::CallerDependentTerm,
            ..Default::default()
        };
        let mut rows = Vec::new();
        let mut variants = BTreeMap::<Box<[Sym]>, ParameterVersions>::new();
        let mut shape = None;
        for child in doc.children(node) {
            if self.control.cancelled() {
                return;
            }
            let w = doc.words(child);
            let row_location = Location {
                file,
                span: doc.nodes[child].span,
            };
            if w.len() < 2 {
                self.error(
                    Code::Syntax,
                    Location {
                        file,
                        span: doc.nodes[child].span,
                    },
                    "a parameter row needs a key and value",
                );
                continue;
            }
            let split = parameter_value_start(w);
            if split == 0 {
                self.error(
                    Code::Syntax,
                    row_location,
                    "a parameter row needs a key before its value",
                );
                continue;
            }
            let day = w.at(0).text.parse::<Day>().ok().or_else(|| {
                w.at(0)
                    .text
                    .parse()
                    .ok()
                    .and_then(|year| Day::ymd(year, 1, 1))
            });
            let row_shape = if day.is_some() {
                ParameterShape::Dated
            } else if w.at(0).kind == Kind::Word && decimal(w.at(0).text).is_err() {
                ParameterShape::Undated
            } else {
                self.error(
                    Code::Syntax,
                    row_location,
                    "a parameter row begins with a year, date or name",
                );
                continue;
            };
            if shape.is_some_and(|shape| shape != row_shape) {
                self.error(
                    Code::WrongKind,
                    row_location,
                    "parameter rows must agree on whether their first key is a date",
                );
                continue;
            }
            if let Some(value) = self.parameter_value(w.slice(split..), row_location, dimension) {
                shape = Some(row_shape);
                let first_name = usize::from(row_shape.timed());
                let keys: SmallVec<[Sym; 2]> = w
                    .slice(first_name..split)
                    .iter()
                    .map(|t| self.sym(t.text))
                    .collect();
                let version = (day, rows.len() as u32);
                if let Some(versions) = variants.get_mut(keys.as_slice()) {
                    versions.push(version);
                } else {
                    variants.insert(keys.into_iter().collect(), vec![version]);
                }
                rows.push(value);
            }
        }
        for versions in variants.values_mut() {
            versions.sort_unstable();
        }
        self.book.parameters.insert(
            name,
            Parameter {
                name,
                dimension,
                rows,
                shape: shape.unwrap_or(ParameterShape::Dated),
                variants,
                location,
            },
        );
    }
    fn parameter_value(
        &mut self,
        tokens: Tokens<'_, '_>,
        location: Location,
        dimension: Option<crate::dimension::Dim<Sym>>,
    ) -> Option<ParameterValue> {
        if tokens.iter().any(|token| token.text == "|")
            || tokens.len() == 3 && tokens.at(2).text.ends_with('%')
        {
            let mut brackets = Vec::new();
            let mut unit = None;
            for row in tokens.split(|token| token.text == "|") {
                let parsed = (|| {
                    if row.len() != 3 {
                        return None;
                    }
                    let (floor, commodity, rate) = (row.at(0), row.at(1), row.at(2));
                    let floor = decimal(floor.text).ok()?;
                    let rate = decimal(rate.text).ok()?;
                    let found = self.sym(commodity.text);
                    if !self.book.commodities.contains_key(&found)
                        || unit.is_some_and(|unit| unit != found)
                        || floor < Money::ZERO
                        || rate < Money::ZERO
                    {
                        return None;
                    }
                    unit = Some(found);
                    Some((floor, rate))
                })();
                let Some(bracket) = parsed else {
                    self.error(Code::InvalidAmount, location, "a bracket needs a nonnegative threshold, one shared commodity, and a nonnegative rate");
                    return None;
                };
                brackets.push(bracket);
            }
            let unit = unit?;
            if dimension.is_some_and(|dim| dim != crate::dimension::Dim::Of(unit)) {
                self.error(
                    Code::InvalidAmount,
                    location,
                    "a schedule needs its declared commodity dimension",
                );
                return None;
            }
            return match Schedule::new(unit, self.book.precision(unit), brackets) {
                Ok(schedule) => Some(ParameterValue::Schedule(schedule)),
                Err(error) => {
                    self.error(Code::InvalidAmount, location, error);
                    None
                }
            };
        }
        let value = if tokens.len() == 2 && tokens.at(1).text.contains('/') {
            let found = self.parameter_dimension(tokens.at(1), location, true)?;
            if dimension != Some(found) {
                self.error(
                    Code::InvalidAmount,
                    location,
                    "a compound row needs its declared parameter dimension",
                );
                return None;
            }
            match crate::expr::Value::parse_scalar(tokens.at(0).text) {
                Ok(value) => Term::Value(value),
                Err(error) => {
                    self.error(Code::Overflow, location, error.to_string());
                    return None;
                }
            }
        } else if tokens.len() == 2 && is_unit(tokens.at(1).text) {
            let (amount, _) = self.amount(tokens, location)?;
            Term::Value(crate::expr::Value::amount(
                amount,
                self.book.precision(amount.unit) as u8,
            ))
        } else if tokens.len() == 1 && decimal(tokens.at(0).text).is_ok() {
            let value = match crate::expr::Value::parse_scalar(tokens.at(0).text) {
                Ok(value) => value,
                Err(error) => {
                    self.error(Code::Overflow, location, error.to_string());
                    return None;
                }
            };
            Term::Value(value)
        } else {
            Term::Expression(self.source_expression(tokens, location.file))
        };
        let value = if let (Some(dimension), Term::Value(value)) = (dimension, &value) {
            match value.in_dimension(dimension.map(|unit| (unit, self.book.precision(unit) as u8)))
            {
                Ok(value) => Term::Value(value),
                Err(error) => {
                    self.error(Code::InvalidAmount, location, error.to_string());
                    return None;
                }
            }
        } else {
            value
        };
        Some(ParameterValue::Scalar(value))
    }
    fn parameter_scopes(&mut self) {
        // Import visibility is a finite lattice: own names shadow imports;
        // distinct imported definitions join to ambiguity. Cycles converge too.
        let locals = std::mem::take(&mut self.book.parameter_scope);
        let mut visible = locals.clone();
        for _ in 0..=self.book.scopes.len() {
            if self.control.cancelled() {
                return;
            }
            let mut next = locals.clone();
            for (&scope, imports) in &self.book.imports {
                if self.control.cancelled() {
                    return;
                }
                for &dependency in imports {
                    if self.control.cancelled() {
                        return;
                    }
                    for (&(owner, name), &binding) in
                        visible.range((dependency, Sym(0))..=(dependency, Sym(u32::MAX)))
                    {
                        debug_assert_eq!(owner, dependency);
                        if locals.contains_key(&(scope, name)) {
                            continue;
                        }
                        next.entry((scope, name))
                            .and_modify(|known| {
                                if *known != binding {
                                    *known = None
                                }
                            })
                            .or_insert(binding);
                    }
                }
            }
            if visible == next {
                break;
            }
            visible = next;
        }
        self.book.parameter_scope = visible;
    }
    fn rule(&mut self, doc: &Document<'_>, file: u32, node: usize, subject: Sym) {
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        let lexical = self.book.add_lexical(file, node, None);
        self.with_source_context(
            SourceContext {
                origin: Origin::Law(location),
                receiver: Some(subject),
                site: crate::expr::EvaluationSite::CallerDependentTerm,
                lexical: Some(lexical),
                ..Default::default()
            },
            |compiler| compiler.rule_body(doc, file, node, subject, location),
        );
    }
    fn rule_body(
        &mut self,
        doc: &Document<'_>,
        file: u32,
        node: usize,
        subject: Sym,
        location: Location,
    ) {
        let words = doc.words(node);
        let binding_start = self.source_uses.len();
        let first = self.book.steps.len();
        let mut rule = Rule {
            scope: self.book.scopes[file as usize],
            anchor: self.anchor(file, words),
            name: words
                .get(1)
                .map(|word| self.sym(word.text))
                .unwrap_or(Sym(0)),
            subject,
            trigger: Trigger::Always,
            closing: None,
            steps: first..first,
            location,
        };
        for child in doc.children(node) {
            if self.control.cancelled() {
                return;
            }
            let words = doc.words(child);
            let location = Location {
                file,
                span: doc.nodes[child].span,
            };
            match words.at(0).text {
                "on" => {
                    rule.trigger = match words.get(1).map(|word| word.text) {
                        Some("in") => Trigger::In,
                        Some("out") => Trigger::Out,
                        Some("gain") => Trigger::Gain,
                        Some("spend") => Trigger::Spend,
                        Some("flow") => Trigger::Post,
                        _ => {
                            self.error(
                                Code::Syntax,
                                Location {
                                    file,
                                    span: words
                                        .get(1)
                                        .map_or(doc.nodes[child].span, |word| word.span),
                                },
                                "unknown law trigger; use on in, out, gain, spend or flow",
                            );
                            self.book.steps.truncate(first);
                            return;
                        }
                    }
                }
                "each" => {
                    rule.trigger = if words.get(1).is_some_and(|word| word.text == "year") {
                        Trigger::Year
                    } else {
                        Trigger::Month
                    };
                    if let Some(at) = words.iter().position(|word| word.text == "closing") {
                        rule.closing = words.get(at + 1).and_then(|word| Closing::parse(word.text));
                        if rule.trigger != Trigger::Year || rule.closing.is_none() {
                            self.error(
                                Code::InvalidDate,
                                location,
                                "a yearly closing needs a valid MM-DD",
                            );
                        }
                    }
                }
                "by" => {
                    if words.len() == 2
                        && let Ok(day) = words.at(1).text.parse()
                    {
                        rule.trigger = Trigger::Date(day);
                    } else {
                        let expression = self.source_expression(words.slice(1..), file);
                        if let Err(error) = self.book.expression(expression).program() {
                            if words.len() == 1 && !matches!(error, crate::expr::Error::Cancelled) {
                                self.error(Code::Syntax, location, error.to_string());
                            }
                            self.book.steps.truncate(first);
                            return;
                        }
                        let mut unavailable = None;
                        if let Ok(program) = self.book.expression(expression).program() {
                            program.visit_name_uses(|usage| {
                                if usage.reads_value(&self.book.names)
                                    && crate::expr::ContextName::lookup(usage.text()).is_some_and(
                                        |name| {
                                            name.availability(crate::expr::EvaluationSite::Deadline)
                                                == crate::expr::Availability::Unavailable
                                        },
                                    )
                                {
                                    unavailable.get_or_insert_with(|| usage.text().to_owned());
                                }
                            });
                        }
                        if let Some(name) = unavailable {
                            self.error(
                                Code::Law,
                                location,
                                format!("`{name}` is not available in a deadline expression"),
                            );
                            self.book.steps.truncate(first);
                            return;
                        }
                        rule.trigger = Trigger::By(expression);
                    }
                }
                "always" => rule.trigger = Trigger::Always,
                _ => self.rule_step(doc, file, child, first),
            }
        }
        rule.steps.end = self.book.steps.len();
        for use_ in &mut self.source_uses[binding_start..] {
            use_.context.site = crate::expr::EvaluationSite::Law(rule.trigger);
        }
        let derives = rule
            .steps(&self.book)
            .iter()
            .any(|step| matches!(step.kind, Instruction::Derive(_)));
        let judges = rule.steps(&self.book).iter().any(|step| {
            !matches!(
                step.kind,
                Instruction::Derive(_) | Instruction::When { .. } | Instruction::Let { .. }
            )
        });
        if derives && (rule.trigger != Trigger::Post || judges) {
            self.error(Code::WrongKind, location,
                "a deriving law needs on flow and may contain guards and bindings; put judgments in another law");
            self.source_uses.truncate(binding_start);
            self.book.steps.truncate(first);
            return;
        }
        self.book.rules.push(rule);
    }
    fn rule_step(&mut self, doc: &Document<'_>, file: u32, node: usize, first: usize) {
        let words = doc.words(node);
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        if matches!(words.at(0).text, "require" | "warn") {
            let (parsed, used, _) = match self.book.code.parse_source(
                doc,
                words.slice(1..),
                crate::expr::ParseMode::Prefix,
                self.control,
            ) {
                Ok(parsed) => parsed,
                Err(error) => {
                    self.error(Code::Syntax, location, error.to_string());
                    return;
                }
            };
            let end = used + 1;
            let tail = words.slice(end..);
            let after_message =
                usize::from(tail.get(0).is_some_and(|word| word.kind == Kind::String));
            if tail
                .get(after_message)
                .is_some_and(|word| word.text != "else")
            {
                self.error(
                    Code::Syntax,
                    location,
                    "unexpected text after a law condition",
                );
                self.book.code.rollback(parsed.nodes.start as usize);
                return;
            }
            if after_message != 0 && tail.get(1).is_some() {
                self.error(Code::Syntax, location, "a message ends a require");
                self.book.code.rollback(parsed.nodes.start as usize);
                return;
            }
            let test = self.parsed_expression(parsed, words.slice(1..end), location.file);
            self.expression_kind(test, SourceKind::Condition(test));
            let message_at = tail
                .iter()
                .position(|word| word.kind == Kind::String)
                .map(|at| at + end);
            let otherwise = tail
                .iter()
                .position(|word| word.text == "else")
                .map(|at| at + end);
            let mut message = message_at
                .and_then(|at| serde_json::from_str::<String>(words.at(at).text).ok())
                .map(|text| self.sym(&text));
            for child in doc.children(node) {
                if self.control.cancelled() {
                    return;
                }
                let child_words = doc.words(child);
                let child_location = Location {
                    file,
                    span: doc.nodes[child].span,
                };
                if words.at(0).text != "require" || child_words.at(0).text != "else" {
                    self.error(
                        Code::Syntax,
                        child_location,
                        "a require child must start with else",
                    );
                    return;
                }
                if message.is_some() {
                    self.error(
                        Code::Syntax,
                        child_location,
                        "a message ends a require; put it after the last else",
                    );
                    return;
                }
                message = child_words
                    .iter()
                    .find(|word| word.kind == Kind::String)
                    .and_then(|word| serde_json::from_str::<String>(word.text).ok())
                    .map(|text| self.sym(&text));
            }
            let index = self.book.steps.len();
            let start = index + 1 - first;
            let read_period = self
                .book
                .expression(test)
                .program()
                .map_or(crate::expr::ReadPeriod::Day, |program| {
                    program.read_period()
                });
            self.book.steps.push(RuleStep {
                location,
                kind: Instruction::Check {
                    test,
                    read_period,
                    message,
                    warning: words.at(0).text == "warn",
                    otherwise: start..start,
                },
            });
            // A reparation is one existing effect, whether written inline or as a child.
            // As in the reference executor, later alternatives do not form a chain.
            let reparation = otherwise
                .map(|at| (words.slice(at + 1..), location))
                .or_else(|| {
                    doc.children(node).next().map(|child| {
                        (
                            doc.words(child).slice(1..),
                            Location {
                                file,
                                span: doc.nodes[child].span,
                            },
                        )
                    })
                });
            if let Some((effect, location)) = reparation {
                let end = effect
                    .iter()
                    .position(|word| word.kind == Kind::String)
                    .unwrap_or(effect.len());
                if let Some(mut instruction) = self.instruction(effect.slice(..end), location) {
                    if matches!(
                        instruction,
                        Instruction::When { .. } | Instruction::Let { .. }
                    ) {
                        self.error(Code::Syntax, location, "a reparation must be an effect");
                    } else {
                        if let Instruction::Owe { penalty, .. } = &mut instruction {
                            *penalty = true;
                        }
                        self.book.steps.push(RuleStep {
                            location,
                            kind: instruction,
                        });
                    }
                }
            }
            let end = self.book.steps.len() - first;
            if let Instruction::Check { otherwise, .. } = &mut self.book.steps[index].kind {
                otherwise.end = end;
            }
        } else if let Some(kind) = self.instruction(words, location) {
            self.book.steps.push(RuleStep { location, kind });
        }
    }
    fn instruction(&mut self, words: Tokens<'_, '_>, location: Location) -> Option<Instruction> {
        let parsed = (|| {
            Some(match words.get(0)?.text {
                "when" | "unless" => {
                    let test = self.source_expression(words.slice(1..), location.file);
                    self.expression_kind(test, SourceKind::Condition(test));
                    Instruction::When {
                        test,
                        unless: words.at(0).text == "unless",
                    }
                }
                "let" if words.get(2)?.text == "=" => {
                    if is_unit(words.get(1)?.text) {
                        self.error(
                            Code::Syntax,
                            location,
                            "a commodity symbol cannot name a local",
                        );
                        return None;
                    }
                    let name = self.sym(words.get(1)?.text);
                    let expression = self.source_expression(words.slice(3..), location.file);
                    let token = words.get(1)?;
                    self.expression_kind(
                        expression,
                        SourceKind::LocalInitializer(expression, token.span.start),
                    );
                    self.book.references.push(Reference {
                        target: ReferenceTarget::LocalDeclaration(token.span.start),
                        location: Location {
                            file: location.file,
                            span: token.span,
                        },
                    });
                    if let Some(scope) = self.reference_context.lexical {
                        self.book.extend_lexical(scope);
                    }
                    Instruction::Let { name, expression }
                }
                "count" => {
                    let at = words.iter().position(|word| word.text == "as")?;
                    Instruction::Count {
                        expression: self.source_expression(words.slice(1..at), location.file),
                        name: self.sym(words.get(at + 1)?.text.trim_start_matches('#')),
                    }
                }
                "owe" => {
                    let at = words.iter().position(|word| word.text == "to")?;
                    let purpose = words
                        .iter()
                        .position(|word| word.text == "as")
                        .and_then(|at| words.get(at + 1))
                        .map(|word| {
                            self.reference(Namespace::Purpose, word, location.file);
                            self.sym(word.text)
                        })
                        .unwrap_or(Sym(0));
                    Instruction::Owe {
                        expression: self.source_expression(words.slice(1..at), location.file),
                        to: self.endpoint(words.get(at + 1)?, location.file),
                        purpose,
                        penalty: false,
                        due: words.iter().position(|word| word.text == "by").map(|at| {
                            let end = words
                                .iter()
                                .enumerate()
                                .skip(at + 1)
                                .find(|(_, word)| word.text == "as")
                                .map_or(words.len(), |(at, _)| at);
                            self.source_expression(words.slice(at + 1..end), location.file)
                        }),
                    }
                }
                "derive" => Instruction::Derive(self.derived(words.slice(1..), location)?),
                "consume" => {
                    Instruction::Consume(self.source_expression(words.slice(1..), location.file))
                }
                "carry" => {
                    let to = words.iter().position(|word| word.text == "to")?;
                    let within = words.iter().position(|word| word.text == "within")?;
                    if to <= 1 || within <= to + 1 || within + 2 != words.len() {
                        return None;
                    }
                    Instruction::Carry {
                        expression: self.source_expression(words.slice(1..to), location.file),
                        unit: self.source_expression(words.slice(to + 1..within), location.file),
                        within: CalendarSpan::parse(words.get(within + 1)?.text)?,
                    }
                }
                _ => return None,
            })
        })();
        if parsed.is_none() {
            self.error(
                Code::Syntax,
                location,
                "expected a valid guard, binding, check or financial effect",
            );
        }
        parsed
    }
    fn also(&mut self, doc: &Document<'_>, file: u32, node: usize, subject: Sym) {
        let words = doc.words(node);
        let location = Location {
            file,
            span: doc.nodes[node].span,
        };
        let old_context = std::mem::replace(
            &mut self.reference_context,
            SourceContext {
                origin: Origin::Also(location),
                receiver: Some(subject),
                site: crate::expr::EvaluationSite::Law(Trigger::Post),
                ..Default::default()
            },
        );
        let flow = self.derived(words.slice(1..), location);
        self.reference_context = old_context;
        let Some(flow) = flow else {
            return;
        };
        let anchor = self.anchor(file, words);
        let first = self.book.steps.len();
        self.book.steps.push(RuleStep {
            location,
            kind: Instruction::Derive(flow),
        });
        self.book.rules.push(Rule {
            scope: self.book.scopes[file as usize],
            anchor,
            name: subject,
            subject,
            trigger: Trigger::Post,
            closing: None,
            steps: first..self.book.steps.len(),
            location,
        });
    }
    fn derived(&mut self, words: Tokens<'_, '_>, location: Location) -> Option<DerivedFlow> {
        let end = words
            .iter()
            .position(|token| token.text.starts_with('#') || token.kind == Kind::String)
            .unwrap_or(words.len());
        let line = words.slice(..end);
        let arrow = line
            .iter()
            .position(|token| matches!(token.text, "->" | "<-"));
        let (from, to, amount) = if let Some(arrow) = arrow {
            if arrow > 1 || line.len() <= arrow + 1 {
                self.error(
                    Code::Syntax,
                    location,
                    "a derived flow needs endpoints and an amount",
                );
                return None;
            }
            // A complete amount after the arrow leaves that endpoint unwritten.
            // Keep that parsed expression; a named endpoint leaves a prefix to discard.
            let tail = line.slice(arrow + 1..);
            let parsed = match self.book.code.parse_source(
                &self.source(location.file).document(),
                tail,
                crate::expr::ParseMode::JournalAmount,
                self.control,
            ) {
                Ok((parsed, used, _)) if used == tail.len() => Some(parsed),
                Ok((parsed, _, _)) => {
                    self.book.code.rollback(parsed.nodes.start as usize);
                    None
                }
                Err(crate::expr::Error::Cancelled) => return None,
                Err(_) => None,
            };
            let omitted = parsed.is_some();
            let left = (arrow == 1).then(|| self.endpoint(line.at(0), location.file));
            let right = (!omitted).then(|| self.endpoint(tail.at(0), location.file));
            let (from, to) = if line.at(arrow).text == "->" {
                (
                    left.map_or(DerivedEnd::ParentFrom, DerivedEnd::Named),
                    right.map_or(DerivedEnd::ParentTo, DerivedEnd::Named),
                )
            } else {
                (
                    right.map_or(DerivedEnd::ParentFrom, DerivedEnd::Named),
                    left.map_or(DerivedEnd::ParentTo, DerivedEnd::Named),
                )
            };
            let amount = match parsed {
                Some(parsed) => self.parsed_expression(parsed, tail, location.file),
                None => self.source_expression(tail.slice(1..), location.file),
            };
            (from, to, amount)
        } else {
            let sign = line.get(0)?.text;
            if !matches!(sign, "+" | "-")
                || !words
                    .get(end)
                    .is_some_and(|token| token.text.starts_with('#'))
            {
                self.error(
                    Code::Syntax,
                    location,
                    "a shorthand derived flow needs + or - and a purpose",
                );
                return None;
            }
            let (from, to) = if sign == "-" {
                (DerivedEnd::ParentTo, DerivedEnd::ParentFrom)
            } else {
                (DerivedEnd::ParentFrom, DerivedEnd::ParentTo)
            };
            (
                from,
                to,
                self.source_expression(line.slice(1..), location.file),
            )
        };
        let purpose = words
            .get(end)
            .and_then(|token| token.text.strip_prefix('#'))
            .map(|_| self.reference(Namespace::Purpose, words.at(end), location.file))
            .unwrap_or(Sym(0));
        let object = words
            .slice(end..)
            .windows(2)
            .find(|pair| pair.at(0).text == "of")
            .map(|pair| self.endpoint(pair.at(1), location.file))
            .unwrap_or(Sym(0));
        Some(DerivedFlow {
            from,
            to,
            amount,
            purpose,
            object,
            location,
        })
    }
    fn link(&mut self, docs: &[Document<'_>]) -> Result<(), Cancelled> {
        for rule in &self.book.rules {
            self.control.checkpoint()?;
            let deadline = if let Trigger::By(expression) = rule.trigger {
                Some(expression)
            } else {
                None
            };
            for id in deadline.into_iter().chain(
                rule.steps(&self.book)
                    .iter()
                    .flat_map(|step| step.kind.expressions()),
            ) {
                self.control.checkpoint()?;
                if self.book.expression(id).program().is_ok() {
                    self.linked_expressions.insert(id);
                }
            }
        }
        for parameter in self.book.parameters.values() {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            for row in &parameter.rows {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                if let ParameterValue::Scalar(Term::Expression(id)) = row
                    && self.book.expression(*id).program().is_ok()
                {
                    self.linked_expressions.insert(*id);
                }
            }
        }
        for row in &self.book.properties {
            self.control.checkpoint()?;
            if self.book.expression(row.record.value).program().is_ok() {
                self.linked_expressions.insert(row.record.value);
            }
        }

        let mut edges: Vec<_> = self
            .book
            .definitions
            .values()
            .filter(|d| matches!(d.sort, Sort::Kind | Sort::Purpose))
            .collect();
        edges.sort_unstable_by_key(|definition| {
            // Builtins, imported declarations, then project declarations.
            let origin = if definition.anchor == Anchor::default() {
                0
            } else if definition.location.file >= self.sources.len() as u32 {
                1
            } else {
                2
            };
            (
                definition.kind,
                origin,
                definition.location.file,
                definition.location.span.start,
                definition.name,
            )
        });
        let mut roots: Vec<_> = edges
            .iter()
            .filter(|definition| {
                definition.kind == Sym(0) || !self.book.definitions.contains_key(&definition.kind)
            })
            .map(|definition| definition.name)
            .collect();
        roots.sort_unstable();
        let mut clock = 0_u32;
        for root in roots {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            let mut stack = vec![(root, false)];
            while let Some((name, finish)) = stack.pop() {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                if finish {
                    if let Some(range) = self.book.taxonomy.get_mut(&name) {
                        range.end = clock;
                    }
                    continue;
                }
                if self.book.taxonomy.contains_key(&name) {
                    continue;
                }
                self.book.taxonomy.insert(name, clock..clock + 1);
                clock += 1;
                stack.push((name, true));
                let start = edges.partition_point(|definition| definition.kind < name);
                let end = edges.partition_point(|definition| definition.kind <= name);
                for definition in edges[start..end].iter().rev() {
                    if self.control.cancelled() {
                        return Err(Cancelled);
                    }
                    stack.push((definition.name, false));
                }
            }
        }
        for (file, doc) in docs
            .iter()
            .enumerate()
            .filter(|(file, _)| self.active[*file])
        {
            for node in doc.roots() {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                let words = doc.words(node);
                if words.at(0).text == "account"
                    && !words.iter().any(|t| t.text == ":")
                    && let Some(path) = words.get(1)
                {
                    crate::addresses::infer_kind(&mut self.book, path.text);
                    let name = self.book.names.get_in(Namespace::Value, path.text).unwrap();
                    crate::references::add(
                        &mut self.book.references,
                        Some(self.book.definitions[&name].kind),
                        ReferenceKind::ImplicitKind,
                        Location {
                            file: file as u32,
                            span: axiom_syntax::Span {
                                start: path.span.end
                                    - path.text.rsplit('/').next().unwrap().len() as u32,
                                end: path.span.end,
                            },
                        },
                    );
                }
            }
        }
        let attempted_roles =
            crate::addresses::place_roles(&mut self.book, &mut self.expression_ids);
        // All names are known before resolution, so file traversal order cannot
        // turn a declaration below its use into a different economic endpoint.
        self.bind_addresses();
        if self.implied_entities(docs) {
            let index = std::mem::take(&mut self.book.address_names);
            let mentions = address_mentions(&self.book);
            self.book.address_names = index.rebind(&self.book, mentions);
        }
        let mut refs = std::mem::take(&mut self.book.references);
        for index in 0..refs.len() {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            let Reference {
                target: ReferenceTarget::Declaration(name),
                location,
            } = refs[index]
            else {
                continue;
            };
            let text = self.book.text(name);
            if text.contains('/') {
                let full = Location {
                    file: location.file,
                    span: axiom_syntax::Span {
                        start: location.span.end - text.len() as u32,
                        end: location.span.end,
                    },
                };
                crate::references::qualifiers(&self.book, &mut refs, name, full, text);
            }
        }
        self.book.references = refs;
        let me = self.book.names.get_in(Namespace::Value, "me").unwrap();
        self.book.owners.insert(me);
        // Holding roles come from names in concrete ownership declarations.
        // Financial title alone does not give the titled entity a cash account.
        let owner_key = self.book.names.get("owner");
        let declared_owners: Vec<_> = self
            .book
            .definitions
            .values()
            .filter(|d| matches!(d.sort, Sort::Account | Sort::Entity | Sort::Asset))
            .filter_map(|d| self.book.own_property(d.name, owner_key?))
            .filter_map(|p| self.book.arguments(p.value).ok())
            .flat_map(|arguments| arguments.iter())
            .filter_map(|argument| argument.atom_name())
            .filter_map(|name| self.book.names.get_in(Namespace::Value, name))
            .collect();
        self.book.owners.extend(declared_owners);
        let measures: Vec<_> = self
            .book
            .commodities
            .keys()
            .map(|&s| (s, self.book.is_a(s, "measure")))
            .collect();
        for (s, measure) in measures {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            self.book.commodities.get_mut(&s).unwrap().measure = measure;
        }
        self.book
            .diagnostics
            .extend(crate::schema::validate_missing(
                &self.book,
                &attempted_roles,
            ));
        let declared: Vec<_> = self.book.definitions.keys().copied().collect();
        let index = &self.book.address_names;
        let names = &self.book.names;
        let resolve = |name: Sym, day: Option<Day>| -> Result<Sym, Code> {
            if name.namespace() != Namespace::Value || name == Sym(0) {
                return Ok(name);
            }
            index
                .bound(names, names.text(name), day)
                .map(|found| found.unwrap_or(name))
        };
        let mut problems = Vec::new();
        // Events and compact components expose only the fields name linking
        // changes. Components are always compiled from transfer/exchange drafts.
        let mut link = |from: &mut Sym,
                        to: &mut Sym,
                        purpose: &mut Sym,
                        object: Sym,
                        purpose_from: &mut crate::PurposeFrom,
                        payee: &mut Sym,
                        counter: Option<&mut Sym>,
                        location: Location,
                        action: Action,
                        day: Option<Day>|
         -> Result<(), Cancelled> {
            let loan_endpoints = matches!(
                action,
                Action::Opening | Action::Transfer | Action::Exchange | Action::Assert
            );
            for name in [&mut *from, &mut *to].into_iter().chain(counter) {
                self.control.checkpoint()?;
                if loan_endpoints
                    && let Some(loan) = self
                        .book
                        .names
                        .get_in(Namespace::Contract, self.book.names.text(*name))
                    && self
                        .book
                        .promises
                        .get(loan)
                        .is_some_and(|promise| promise.loan.is_some())
                {
                    *name = loan;
                }
                match resolve(*name, day) {
                    Ok(s) => *name = s,
                    Err(code) => problems.push(Diagnostic::error(
                        code,
                        location,
                        format!(
                            "`{}` is unknown or names more than one account; use its full address",
                            self.book.names.text(*name)
                        ),
                    )),
                }
            }
            if *payee != Sym(0) {
                match resolve(*payee, day) {
                    Ok(canonical)
                        if self
                            .book
                            .definitions
                            .get(&canonical)
                            .is_some_and(|definition| definition.sort == Sort::Entity) =>
                    {
                        *payee = canonical
                    }
                    _ => problems.push(Diagnostic::error(
                        Code::WrongKind,
                        location,
                        "via must name one declared entity",
                    )),
                }
            } else if matches!(
                action,
                Action::Transfer | Action::Exchange | Action::Compound(_) | Action::Measure(_)
            ) {
                *payee = [*to, *from]
                    .into_iter()
                    .find(|name| {
                        self.book
                            .definitions
                            .get(name)
                            .is_some_and(|definition| definition.sort == Sort::Entity)
                    })
                    .unwrap_or(Sym(0));
            }
            let found = crate::purpose::classify(
                &self.book.names,
                &self.book.definitions,
                &self.book.properties,
                |id| {
                    self.book.expressions[id.0 as usize].source.text(
                        &self.book.code,
                        &self.book.sources,
                        &self.book.libraries,
                    )
                },
                (*from, *to),
                (*purpose, object, *purpose_from),
                self.control,
            )?;
            if let Some(found) = found {
                *purpose = found.purpose;
                *purpose_from = found.provenance;
            }
            Ok(())
        };
        for event in &mut self.book.events {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            let counter = match &mut event.gap {
                Gap::Via(counter) => Some(counter),
                _ => None,
            };
            link(
                &mut event.from,
                &mut event.to,
                &mut event.attribution.purpose,
                event.attribution.object,
                &mut event.purpose_from,
                &mut event.attribution.payee,
                counter,
                event.location,
                event.action,
                Some(event.day),
            )?;
        }
        let mut link_parts =
            |parts: &mut [crate::flow::Part], day, default_payee: Sym| -> Result<(), Cancelled> {
                for part in parts {
                    self.control.checkpoint()?;
                    let explicit_payee = part.attribution.payee != Sym(0);
                    link(
                        &mut part.from,
                        &mut part.to,
                        &mut part.attribution.purpose,
                        part.attribution.object,
                        &mut part.purpose_from,
                        &mut part.attribution.payee,
                        None,
                        part.location,
                        Action::Transfer,
                        day,
                    )?;
                    if !explicit_payee && default_payee != Sym(0) {
                        part.attribution.payee = default_payee;
                    }
                }
                Ok(())
            };
        for event in &self.book.events {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            if let Action::Compound(flow) = event.action {
                link_parts(
                    &mut self.book.parts[self.book.flows[flow as usize].parts.clone()],
                    Some(event.day),
                    event.attribution.payee,
                )?;
            }
        }
        for contract in self.book.promises.iter() {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            let party = resolve(contract.party, None).unwrap_or(contract.party);
            for (_, stream) in self.book.promises.streams(contract) {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                if let Some(body) = stream.body {
                    link_parts(
                        &mut self.book.parts[self.book.flows[body.index() as usize].parts.clone()],
                        None,
                        party,
                    )?;
                }
            }
        }
        for event in &self.book.events {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            if event.action == Action::Keep
                && let Some(body) = self
                    .book
                    .promises
                    .written(event.anchor)
                    .and_then(|w| w.body)
            {
                let party = self
                    .book
                    .promises
                    .get(event.from)
                    .map(|c| resolve(c.party, None).unwrap_or(c.party))
                    .unwrap_or(Sym(0));
                link_parts(
                    &mut self.book.parts[self.book.flows[body.index() as usize].parts.clone()],
                    Some(event.day),
                    party,
                )?;
            }
        }
        for (holding, object, location) in self.book.promises.headers_mut() {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            for name in [holding, object] {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                match resolve(*name, None) {
                    Ok(canonical) => *name = canonical,
                    Err(code) => problems.push(Diagnostic::error(
                        code,
                        location,
                        format!(
                            "`{}` is an unknown or ambiguous contract endpoint",
                            names.text(*name)
                        ),
                    )),
                }
            }
        }
        for (party, location) in self.book.promises.parties_mut() {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            match resolve(*party, None) {
                Ok(canonical) => *party = canonical,
                Err(code) => problems.push(Diagnostic::error(
                    code,
                    location,
                    "unknown or ambiguous contract party",
                )),
            }
        }
        self.book.diagnostics.extend(problems);
        // Change terms were collected before endpoint linking. Re-key only
        // abbreviated subjects, preserving source precedence when aliases merge.
        let aliases: SmallVec<[_; 4]> = self
            .terms
            .iter()
            .filter(|((subject, _), layers)| {
                layers.iter().any(|layer| {
                    resolve(*subject, Some(layer.from)).is_ok_and(|name| name != *subject)
                })
            })
            .map(|(&key, _)| key)
            .collect();
        if !aliases.is_empty() {
            for key in aliases {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                for layer in self.terms.remove(&key).unwrap() {
                    if self.control.cancelled() {
                        return Err(Cancelled);
                    }
                    let subject = resolve(key.0, Some(layer.from)).unwrap_or(key.0);
                    self.terms.entry((subject, key.1)).or_default().push(layer);
                }
            }
            for layers in self.terms.values_mut() {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                layers.sort_by_key(|layer| {
                    (
                        (layer.location.file as usize) < self.sources.len(),
                        layer.location.file,
                        layer.location.span.start,
                    )
                });
            }
        }
        for &name in &declared {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            let mut seen = Vec::new();
            let mut current = name;
            while let Some(def) = self.book.definitions.get(&current) {
                if self.control.cancelled() {
                    return Err(Cancelled);
                }
                if seen.contains(&current) {
                    self.book.diagnostics.push(Diagnostic::error(
                        Code::Cycle,
                        def.location,
                        format!(
                            "kind inheritance cycles through `{}`",
                            self.book.text(current)
                        ),
                    ));
                    break;
                }
                seen.push(current);
                current = def.kind;
                if current == Sym(0) {
                    break;
                }
            }
            // Raw properties, inferred kinds and implied definitions are complete.
            // Derive once before any financial schedule or runtime reads.
            let is_claim =
                self.book.is_a(name, "claim") || self.book.property(name, "claim").is_some();
            let is_debt = self.book.is_loan(name) || self.book.is_a(name, "debt");
            let purposes = PurposeRoots::classify(&self.book, name);
            let definition = self.book.definitions.get_mut(&name).unwrap();
            definition.is_claim = is_claim;
            definition.is_debt = is_debt;
            definition.purposes = purposes;
        }
        let owners: Vec<_> = self
            .book
            .events
            .iter()
            .map(|e| {
                if matches!(e.action, Action::Measure(_)) {
                    if self
                        .book
                        .definitions
                        .get(&e.from)
                        .is_some_and(|d| d.sort == Sort::Entity)
                    {
                        e.from
                    } else {
                        self.book.owner(e.from)
                    }
                } else if matches!(e.action, Action::Claim | Action::ClaimItems(_)) {
                    self.book.claim_owner(e.from, e.to)
                } else if matches!(e.action, Action::Compound(_))
                    && !self.book.owners.contains(&e.tie)
                {
                    // An ordinary component chooses its owner after its ends bind.
                    Sym(0)
                } else {
                    self.book.flow_owner(e)
                }
            })
            .collect();
        for (event, owner) in self.book.events.iter_mut().zip(owners) {
            if self.control.cancelled() {
                return Err(Cancelled);
            }
            event.attribution.owner = owner;
        }
        crate::references::resolve(
            &mut self.book,
            docs,
            self.sources.len(),
            std::mem::take(&mut self.source_uses),
            self.control,
        )
    }
}
fn address_mentions(book: &Book) -> impl Iterator<Item = &str> {
    book.names
        .iter()
        .filter(|(name, _)| name.namespace() == Namespace::Value)
        .map(|(_, text)| text)
        .chain(
            book.expressions()
                .filter_map(|expression| expression.program().ok())
                .flat_map(|program| program.names())
                .map(|name| name.split_once('.').map_or(name, |(head, _)| head)),
        )
}

fn path_spellings<'a>(paths: impl Iterator<Item = &'a str>) -> std::collections::BTreeSet<&'a str> {
    let mut result = BTreeSet::new();
    for path in paths {
        for end in path
            .match_indices('/')
            .map(|(at, _)| at)
            .chain(std::iter::once(path.len()))
        {
            let prefix = &path[..end];
            result.insert(prefix);
            for (at, _) in prefix.match_indices('/') {
                result.insert(&prefix[at + 1..]);
            }
        }
    }
    result
}

fn joined(tokens: Tokens<'_, '_>) -> String {
    let size =
        tokens.iter().map(|token| token.text.len()).sum::<usize>() + tokens.len().saturating_sub(1);
    let mut text = String::with_capacity(size);
    for (index, token) in tokens.iter().enumerate() {
        if index > 0 {
            text.push(' ');
        }
        text.push_str(token.text);
    }
    text
}
pub(crate) fn is_unit(text: &str) -> bool {
    text.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}
fn deadline(text: &str, from: Day) -> Option<Day> {
    if let Ok(day) = text.parse() {
        return Some(day);
    }
    if let Some(span) = CalendarSpan::parse(text) {
        return span.after(from);
    }
    if text.len() == 5 {
        for year in from.year()..=from.year().checked_add(4)? {
            if let Some(day) = DateContext::year(year).point(text).filter(|d| *d >= from) {
                return Some(day);
            }
        }
    } else if text.len() <= 2 {
        for months in 0..12 {
            let base = from.month_start().add_months(months)?;
            if let Some(day) = DateContext::at(base).point(text).filter(|d| *d >= from) {
                return Some(day);
            }
        }
    }
    None
}

pub(crate) fn parameter_value_start(words: Tokens<'_, '_>) -> usize {
    // An amount at the start is a value with no preceding key, not a year
    // followed by a commodity expression.
    if words.get(1).is_some_and(|word| is_unit(word.text)) && decimal(words.at(0).text).is_ok() {
        return 0;
    }
    let mut split = 1;
    while split + 1 < words.len()
        && words.at(split).kind == Kind::Word
        && decimal(words.at(split).text).is_err()
        && !is_unit(words.at(split).text)
    {
        split += 1;
    }
    split
}

fn word<'s>(tokens: Tokens<'_, 's>, index: usize) -> &'s str {
    tokens.get(index).map_or("", |t| t.text)
}
