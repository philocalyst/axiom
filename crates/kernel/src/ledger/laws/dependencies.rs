//! A finite proof of the values a captured check can read. The runtime still
//! evaluates expressions; this walk only unions their possible dependencies.
use super::*;

#[derive(Clone, PartialEq, Hash)]
pub(super) struct Inputs {
    pub(super) rows: smallvec::SmallVec<[usize; 4]>,
    source: smallvec::SmallVec<[(expr::ContextName, Value); 2]>,
    supplied: Option<(Sym, usize, usize)>,
    pub(super) period: Option<expr::ReadPeriod>,
}
struct Graph<'a, 'b> {
    context: &'a Context<'b>,
    locals: &'a [(Sym, Value)],
    inputs: Inputs,
    seen: smallvec::SmallVec<[(ExprId, usize, Sym); 8]>,
}
impl Inputs {
    pub(super) fn check(
        context: &Context<'_>,
        step: RuleStepId,
        guards: &[(RuleStepId, usize)],
        locals: &[(Sym, Value)],
    ) -> Option<Self> {
        let frame = context.frame?;
        if frame.asset_part.is_some() {
            return None;
        }
        let rule = context.rule()?;
        let mut graph = Graph {
            context,
            locals,
            inputs: Self {
                rows: Default::default(),
                source: Default::default(),
                supplied: None,
                period: None,
            },
            seen: Default::default(),
        };
        for &(guard, visible) in guards {
            if let Instruction::When { test, .. } = context.book.steps[guard.index()].kind {
                graph.expression(test, visible, frame.binding.subject)?;
            }
        }
        let Instruction::Check {
            test, otherwise, ..
        } = &context.book.steps[step.index()].kind
        else {
            return None;
        };
        graph.inputs.period = None;
        graph.expression(*test, locals.len(), frame.binding.subject)?;
        let period = graph.inputs.period;
        for instruction in &rule.steps(context.book)[otherwise.clone()] {
            if let Instruction::Owe { to, .. } = instruction.kind
                && expr::ContextName::lookup(context.book.text(to)).is_some()
            {
                return None;
            }
            if !matches!(
                instruction.kind,
                Instruction::Count { .. } | Instruction::Owe { .. }
            ) {
                return None;
            }
            for id in instruction.kind.expressions() {
                graph.expression(id, locals.len(), frame.binding.subject)?;
            }
        }
        graph.inputs.period = period;
        graph.inputs.rows.sort_unstable();
        Some(graph.inputs)
    }
}
impl Graph<'_, '_> {
    fn expression(&mut self, id: ExprId, visible: usize, receiver: Sym) -> Option<()> {
        if self.seen.contains(&(id, visible, receiver)) {
            return Some(());
        }
        if self.seen.len() >= 512 {
            return None;
        }
        self.seen.push((id, visible, receiver));
        let program = self.context.book.expression(id).program().ok()?;
        if program.calls().any(|call| {
            !call.indexed()
                && matches!(
                    expr::Builtin::lookup(call.name()),
                    Some(expr::Builtin::Total | expr::Builtin::Tally)
                )
        }) {
            let period = program.read_period();
            self.inputs.period = Some(finest(self.inputs.period, period));
        }
        for call in program.calls() {
            use expr::Builtin::*;
            match (!call.indexed())
                .then(|| expr::Builtin::lookup(call.name()))
                .flatten()
            {
                Some(
                    Abs | Floor | Ceil | Min | Max | Date | Value | Total | Tally | Progressive
                    | StraightLine,
                )
                | None => {} // ParameterLookup below visits each scoped body once.
                _ => return None,
            }
        }
        let mut result = Some(());
        program.visit_name_uses(|usage| {
            if result.is_none() {
                return;
            }
            result = match usage.kind {
                expr::NameUseKind::ParameterLookup => {
                    self.parameter(usage.text(), visible, receiver)
                }
                expr::NameUseKind::Endpoint => {
                    let occurrence = self.context.occurrence();
                    self.inputs.supplied =
                        occurrence.map(|o| (o.holding, o.supplied.start, o.supplied.end));
                    occurrence.map(|_| ())
                }
                expr::NameUseKind::Value { key, .. }
                    if usage.reads_value(&self.context.book.names) =>
                {
                    self.name(usage.text(), key, visible, receiver).map(|_| ())
                }
                expr::NameUseKind::Value {
                    role: expr::NameRole::Parameter,
                    ..
                } => self.parameter(usage.text(), visible, receiver),
                _ => Some(()),
            };
        });
        result
    }
    fn parameter(&mut self, name: &str, visible: usize, receiver: Sym) -> Option<()> {
        let parameter = self
            .context
            .book
            .find_parameter(self.context.scope(), name)
            .ok()??;
        self.parameter_rows(parameter, visible, receiver)
    }
    fn parameter_rows(
        &mut self,
        parameter: &Parameter,
        visible: usize,
        receiver: Sym,
    ) -> Option<()> {
        for row in &parameter.rows {
            if let ParameterValue::Scalar(Term::Expression(id)) = row {
                self.expression(*id, visible, receiver)?;
            }
        }
        Some(())
    }
    fn name(
        &mut self,
        text: &str,
        key: Option<&str>,
        visible: usize,
        receiver: Sym,
    ) -> Option<smallvec::SmallVec<[Value; 2]>> {
        let book = self.context.book;
        if text.starts_with('#') {
            return Some(smallvec::smallvec![Value::Name(
                book.names
                    .get_in(Namespace::Purpose, text.trim_start_matches('#'))?
            )]);
        }
        if key.is_some_and(|callee| {
            book.parameter_word(self.context.scope(), callee, text)
                .is_some()
        }) {
            return Some(Default::default());
        }
        let (head, fields) = text
            .split_once('.')
            .map_or((text, None), |(h, f)| (h, Some(f)));
        let mut values = if let Some((index, &(_, value))) = self.locals[..visible]
            .iter()
            .enumerate()
            .rev()
            .find(|(_, (name, _))| book.text(*name) == head)
        {
            if matches!(value, Value::Flow | Value::UnknownAmount(_)) {
                return None;
            }
            if !self.inputs.rows.contains(&index) {
                self.inputs.rows.push(index);
            }
            smallvec::smallvec![value]
        } else if let Some(name) = expr::ContextName::lookup(head) {
            use expr::ContextName::*;
            let value = match name {
                Subject => {
                    let value = self.context.contextual_name(name, head).ok()?;
                    if value == Value::Flow {
                        return None;
                    }
                    value
                }
                Owner => self.context.receiver(self.context.owner()),
                Date | Year | Month | Balance | Remaining => Value::Empty,
                Flow => return None,
                Held => self
                    .context
                    .realized()
                    .map_or(Value::Empty, |fact| Value::Date(fact.held_since)),
                _ => self.context.contextual_name(name, head).ok()?,
            };
            if matches!(value, Value::UnknownAmount(_)) {
                return None;
            }
            if !matches!(
                name,
                Subject | Owner | Date | Year | Month | Balance | Remaining
            ) && !self.inputs.source.iter().any(|(old, _)| *old == name)
            {
                self.inputs.source.push((name, value));
            }
            smallvec::smallvec![value]
        } else {
            // A dated property can shadow a constant or parameter on only some
            // dates. Union every effective run, including its fallback gaps.
            let property = book
                .property_segments(self.context.subject(), head, Day::MIN, Day::MAX)
                .any(|(_, _, value)| value.is_some());
            let mut values = self.property(self.context.subject(), head, visible)?;
            let parameter = book.find_parameter(self.context.scope(), head).ok()?;
            if let Some(parameter) = parameter {
                self.parameter_rows(parameter, visible, receiver)?;
            }
            if let Some(name) = book.constant_name(head, None).ok().flatten() {
                values.push(Value::Name(name));
            }
            if !property
                && values.is_empty()
                && !matches!(head, "true" | "false" | "empty")
                && parameter.is_none()
            {
                // A counted line is shared by the same owner/date. It is not
                // an operand belonging to one source occasion.
                if !book.steps.iter().any(
                    |step| matches!(step.kind,Instruction::Count{name,..} if book.text(name)==head),
                ) {
                    return None;
                }
            }
            values
        };
        if let Some(fields) = fields {
            for field in fields.split('.') {
                if values.is_empty() {
                    return None;
                }
                let mut next = smallvec::SmallVec::new();
                for value in values {
                    match value {
                        Value::Name(target) | Value::Subject(target) | Value::Unit(target, _) => {
                            match field {
                                "owner" => next.push(Value::Name(
                                    if book
                                        .definitions
                                        .get(&target)
                                        .is_some_and(|d| d.sort == Sort::Entity)
                                    {
                                        target
                                    } else {
                                        book.owner(target)
                                    },
                                )),
                                "kind" => {
                                    next.push(Value::Name(book.definitions.get(&target)?.kind))
                                }
                                "balance" | "basis" | "cost" | "in-service" | "parts" => {
                                    next.push(Value::Empty)
                                }
                                "age" => {
                                    self.property(target, "born", visible)?;
                                    next.push(Value::Empty);
                                }
                                _ => next.extend(self.property(target, field, visible)?),
                            }
                        }
                        Value::Date(_) if matches!(field, "year" | "month") => {
                            next.push(Value::Empty)
                        }
                        Value::Number(_, unit, _)
                        | Value::Any(_, unit, _)
                        | Value::UnknownAmount(unit)
                            if field == "unit" =>
                        {
                            next.push(Value::Name(unit))
                        }
                        Value::Empty | Value::Zero => next.push(Value::Empty),
                        _ => return None,
                    }
                }
                values = next;
            }
        }
        Some(values)
    }
    fn property(
        &mut self,
        subject: Sym,
        field: &str,
        visible: usize,
    ) -> Option<smallvec::SmallVec<[Value; 2]>> {
        let book = self.context.book;
        let mut values = smallvec::SmallVec::new();
        for (_, _, value) in book.property_segments(subject, field, Day::MIN, Day::MAX) {
            match value {
                Some(PropertyRef::Value(value)) => {
                    if !values.contains(&value) {
                        values.push(value);
                    }
                }
                Some(PropertyRef::Expression(id)) => {
                    self.expression(id, visible, subject)?;
                    // A single literal receiver has a finite known range. A
                    // computed receiver remains unsupported; leaf dependencies
                    // are still traversed without evaluating the expression.
                    if let Some(name) = book.expression(id).program().ok()?.single_name()
                        && let Some(value) = book.constant_name(name, None).ok().flatten()
                    {
                        values.push(Value::Name(value));
                    }
                }
                None => {}
            }
        }
        Some(values)
    }
}

pub(super) fn finest(
    current: Option<expr::ReadPeriod>,
    next: expr::ReadPeriod,
) -> expr::ReadPeriod {
    use expr::ReadPeriod::*;
    let rank = |p| match p {
        Day => 0,
        Week => 1,
        Month => 2,
        Year | Tally => 3,
        Ever => 4,
    };
    current
        .filter(|old| rank(*old) <= rank(next))
        .unwrap_or(next)
}
