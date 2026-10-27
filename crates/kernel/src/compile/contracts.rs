//! Scoped occurrence expressions bind to declared inputs while their parsed
//! syntax stays shared with every other use of the same expression text.
use super::*;
impl<C: Control> Compiler<'_, C> {
    pub(super) fn has_input(&self, name: &str) -> bool {
        let Some(schema) = self.input_scope else {
            return false;
        };
        let Some(name) = self.book.names.get_in(Namespace::Value, name) else {
            return false;
        };
        let schema = &self.book.promises.schemas[schema.0.get() as usize - 1];
        self.book.promises.inputs[schema.inputs.start as usize..schema.inputs.end as usize]
            .iter()
            .any(|i| i.name == name)
    }
    pub(super) fn input_expression(&mut self, id: ExprId, location: Location) {
        let Some(schema_id) = self.input_scope else {
            return;
        };
        let schema = &self.book.promises.schemas[schema_id.0.get() as usize - 1];
        let inputs =
            &self.book.promises.inputs[schema.inputs.start as usize..schema.inputs.end as usize];
        let start = schema.inputs.start;
        let mut names: SmallVec<[(Sym, InputId); 8]> = inputs
            .iter()
            .enumerate()
            .map(|(i, v)| (v.name, InputId(start + i as u32)))
            .collect();
        names.sort_unstable_by_key(|(name, _)| *name);
        let Ok(program) = self.book.expression(id).program() else {
            return;
        };
        let mut bindings = SmallVec::<[InputBinding; 4]>::new();
        let mut references = SmallVec::<[Reference; 4]>::new();
        program.visit_name_uses(|usage| {
            if !usage.reads_value(&self.book.names) {
                return;
            }
            let text = usage.text();
            let (name, access) = match text.strip_suffix(".unit") {
                Some(name) => (name, InputAccess::Unit),
                None => (text, InputAccess::Amount),
            };
            let Some(sym) = self.book.names.get_in(Namespace::Value, name) else {
                return;
            };
            let Ok(i) = names.binary_search_by_key(&sym, |(s, _)| *s) else {
                return;
            };
            let input = names[i].1;
            bindings.push(InputBinding {
                node: usage.node,
                input,
                access,
            });
            if usage.ambiguous(&self.book.names) {
                return; // Keep the runtime candidate; Resolver owns its uncertain source use.
            }
            let span = usage.span();
            references.push(Reference {
                target: ReferenceTarget::InputUse(input),
                location: Location {
                    file: location.file,
                    span: axiom_syntax::Span {
                        start: location.span.start + span.start,
                        end: location.span.start + span.start + name.len() as u32,
                    },
                },
            });
        });
        self.book.references.extend(references);
        if bindings.is_empty() || self.input_programs.contains_key(&(schema_id, id)) {
            return;
        }
        bindings.sort_unstable_by_key(|b| b.node);
        let start = contract_offset(self.book.promises.bindings.len());
        self.book.promises.bindings.extend(bindings);
        let end = contract_offset(self.book.promises.bindings.len());
        self.input_programs.insert(
            (schema_id, id),
            BoundProgram {
                expression: id,
                bindings: start..end,
            },
        );
    }
    pub(super) fn finish_input_programs(&mut self) {
        for ((schema, _), program) in std::mem::take(&mut self.input_programs) {
            let row = &mut self.book.promises.schemas[schema.0.get() as usize - 1];
            let at = contract_offset(self.book.promises.programs.len());
            if row.programs.is_empty() {
                row.programs.start = at;
            }
            self.book.promises.programs.push(program);
            row.programs.end = at + 1;
        }
    }
    pub(super) fn occurrence_inputs(&mut self, docs: &[Document<'_>]) {
        for (file, node, event_index, context) in std::mem::take(&mut self.written_occurrences) {
            self.date_context = context;
            let doc = &docs[file as usize];
            let event = self.book.events[event_index].clone();
            let Some(contract) = self.book.promises.get(event.from) else {
                continue;
            };
            let diagnostics = self.book.diagnostics.len();
            let schema = contract.inputs;
            let mut inputs: SmallVec<[(Sym, InputId, Option<Sym>); 8]> = self
                .book
                .promises
                .inputs(contract)
                .map(|(id, i)| (i.name, id, i.unit))
                .collect();
            if let Some(schema) = schema {
                self.book.lexical_scopes.push(crate::lexical::LexicalScope {
                    file,
                    node: u32::try_from(node).expect("source node limit"),
                    bindings: crate::lexical::Bindings::Inputs(schema),
                });
            }
            inputs.sort_unstable_by_key(|(name, _, _)| *name);
            let selected = self.book.keeps(contract, event.day);
            let (stream, due) = match selected {
                Keeps::Occurrence { stream, due } => (stream, due),
                _ => continue,
            };
            let selected = self.book.stream(stream);
            let template = selected.body;
            let mut header = event.clone();
            header.action = Action::Transfer;
            header.from = if selected.header.incoming {
                contract.party
            } else {
                selected.header.holding
            };
            header.to = if selected.header.incoming {
                selected.header.holding
            } else {
                contract.party
            };
            header.attribution = selected.header.attribution;
            header.purpose_from = selected.header.purpose_from;
            let start = contract_offset(self.book.promises.values.len());
            let mut components = Vec::new();
            for child in doc.children(node) {
                let words = doc.words(child);
                let offset = usize::from(matches!(word(words, 0), "->" | "<-"));
                let symbol = self
                    .book
                    .names
                    .get_in(Namespace::Value, word(words, offset));
                let found = symbol
                    .and_then(|s| inputs.binary_search_by_key(&s, |(n, _, _)| *n).ok())
                    .map(|i| inputs[i]);
                let Some((_, input, unit)) = found else {
                    components.push(child);
                    continue;
                };
                let location = Location {
                    file,
                    span: doc.nodes[child].span,
                };
                let name = words.at(offset);
                self.book.references.push(Reference {
                    target: ReferenceTarget::InputUse(input),
                    location: Location {
                        file,
                        span: name.span,
                    },
                });
                let mut at = offset + 1;
                if word(words, at) == "=" {
                    at += 1;
                }
                let quantity = if words.get(at + 1).is_some_and(|t| is_unit(t.text)) {
                    let Some((q, used)) = self.amount(words.slice(at..), location) else {
                        continue;
                    };
                    if at + used != words.len() {
                        self.error(Code::Syntax, location, "an input value has no flow tail");
                        continue;
                    }
                    Some(q)
                } else {
                    None
                };
                let Some(quantity) = quantity else {
                    self.error(
                        Code::InvalidAmount,
                        location,
                        "a supplied input needs one literal amount",
                    );
                    continue;
                };
                if unit.is_some_and(|u| u != quantity.unit) {
                    self.error(
                        Code::UnitMismatch,
                        location,
                        "supplied input unit differs from its declaration",
                    );
                    continue;
                }
                if self.book.promises.values[start as usize..]
                    .iter()
                    .any(|v| v.input == input)
                {
                    self.error(
                        Code::Duplicate,
                        location,
                        "contract input is supplied twice",
                    );
                    continue;
                }
                self.book
                    .promises
                    .values
                    .push(InputValue { input, quantity });
            }
            self.book.promises.values[start as usize..].sort_unstable_by_key(|v| v.input);
            let end = contract_offset(self.book.promises.values.len());
            let first = self.book.parts.len();
            let has_extra = !components.is_empty();
            if has_extra && let Some(id) = template {
                for i in self.book.flows[id.index() as usize].parts.clone() {
                    self.book.parts.push(self.book.parts[i].clone());
                }
            }
            let template_end = contract_offset(self.book.parts.len());
            self.input_scope = schema;
            let mut body = if has_extra {
                let id = self.compound(doc, file, &header, &components, true, None);
                let flow = &mut self.book.flows[id as usize];
                flow.parts.start = first;
                if let Some(template) = template {
                    let template = self.book.flows[template.index() as usize].clone();
                    let flow = &mut self.book.flows[id as usize];
                    flow.has_targets |= template.has_targets;
                    flow.has_legs |= template.has_legs;
                    flow.valid &= template.valid;
                }
                Some(FlowId::new(id))
            } else {
                None
            };
            self.input_scope = None;
            if self.book.diagnostics[diagnostics..]
                .iter()
                .any(|d| d.severity == Severity::Error)
            {
                let id = body.unwrap_or_else(|| {
                    let id = contract_offset(self.book.flows.len());
                    self.book.flows.push(crate::flow::Flow {
                        parts: self.book.parts.len()..self.book.parts.len(),
                        implicit_remainder: true,
                        valid: false,
                        total: None,
                        has_targets: false,
                        has_legs: false,
                    });
                    FlowId::new(id)
                });
                self.book.flows[id.index() as usize].valid = false;
                body = Some(id);
            }
            if start != end || body.is_some() {
                self.book.promises.written.push(WrittenOccurrence {
                    anchor: event.anchor,
                    values: start..end,
                    body,
                    template_end,
                });
            }
            let _ = due;
        }
        self.book
            .promises
            .written
            .sort_unstable_by_key(|w| w.anchor);
    }
}
