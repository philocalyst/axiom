//! Type facts borrow the same nodes and authored bindings as execution. They
//! describe no numeric result and never read a financial state.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Fact {
    Unseeded,
    Pending,
    Deferred,
    Invalid,
    Numeric(Dim<Sym>),
    ScalarZero,
    Zero,
    Empty,
    Bool,
    Date,
    Span,
    Age,
    Unit(Sym),
    Other,
}
impl Fact {
    pub(crate) fn value(value: Value) -> Self {
        match value {
            Value::Scalar(n) if n.is_zero() => Self::ScalarZero,
            Value::Empty => Self::Empty,
            Value::Zero => Self::Zero,
            Value::Bool(_) => Self::Bool,
            Value::Date(_) => Self::Date,
            Value::Duration(_) => Self::Span,
            Value::Age { .. } => Self::Age,
            Value::Unit(unit, _) => Self::Unit(unit),
            value => value.dimension().map_or(Self::Other, Self::Numeric),
        }
    }
    pub(crate) fn condition(self) -> Result<(), Error> {
        match self {
            Self::Bool | Self::Empty | Self::Deferred | Self::Invalid => Ok(()),
            _ => Err(Error::Type("expected a condition")),
        }
    }
    pub(crate) fn ordered(self) -> Result<(), Error> {
        match self {
            Self::Other | Self::Unit(_) | Self::Bool => {
                Err(Error::Type("min/max needs ordered arguments"))
            }
            _ => Ok(()),
        }
    }
    fn join(self, other: Self) -> Result<Self, Error> {
        use Fact::*;
        Ok(match (self, other) {
            (Invalid, _) | (_, Invalid) => Invalid,
            (Deferred | Unseeded, _) | (_, Deferred | Unseeded) => Deferred,
            (a, b) if a == b => a,
            (Numeric(Dim::Any), Numeric(_)) | (Numeric(_), Numeric(Dim::Any)) => Deferred,
            (Zero | Empty, a @ Numeric(_)) | (a @ Numeric(_), Zero | Empty) => a,
            (Empty, Bool) | (Bool, Empty) => Bool,
            (ScalarZero, Numeric(Dim::Number)) | (Numeric(Dim::Number), ScalarZero) => {
                Numeric(Dim::Number)
            }
            (Zero | Empty, Other) | (Other, Zero | Empty) => Deferred,
            // Runtime neutral scalar zero and contextual quantity coercion are
            // separate policies. An unproven scalar must not decide a unit.
            (Numeric(Dim::Number) | ScalarZero, Numeric(_))
            | (Numeric(_), Numeric(Dim::Number) | ScalarZero) => Deferred,
            _ => {
                return Err(Error::Type(
                    "if branches must have compatible types and units",
                ));
            }
        })
    }
    fn binary(self, op: Operator, other: Self) -> Result<Self, Error> {
        use Fact::*;
        if matches!(op, Operator::And | Operator::Or) {
            self.condition()?;
            other.condition()?;
            return Ok(Bool);
        }
        if matches!(self, Invalid) || matches!(other, Invalid) {
            return Ok(Invalid);
        }
        if matches!(self, Deferred | Unseeded) || matches!(other, Deferred | Unseeded) {
            return Ok(Deferred);
        }
        let dimension = |fact| match fact {
            Numeric(dim) => Some(dim),
            ScalarZero => Some(Dim::Number),
            _ => None,
        };
        if let (Some(a), Some(b)) = (dimension(self), dimension(other)) {
            if a != b
                && (a == Dim::Number || b == Dim::Number)
                && !matches!(op, Operator::Mul | Operator::Div)
            {
                return Ok(Deferred);
            }
            let dim = op.numeric_plan(a, b)?;
            return Ok(if op.comparison() { Bool } else { Numeric(dim) });
        }
        Ok(match (op, self, other) {
            (Operator::Eq | Operator::Ne | Operator::Is, _, _) => Bool,
            (_, Date, Date) | (_, Span, Span) | (_, Age, Span) | (_, Span, Age)
                if op.comparison() =>
            {
                Bool
            }
            (Operator::Sub, Date, Date) => Span,
            (Operator::Add | Operator::Sub, Date, Span) | (Operator::Add, Span, Date) => Date,
            (Operator::Add | Operator::Sub, Span, Span) => Span,
            (Operator::Add | Operator::Sub, Zero | Empty, a @ Numeric(_))
            | (Operator::Add | Operator::Sub, a @ Numeric(_), Zero | Empty) => a,
            (Operator::Add | Operator::Sub | Operator::UpTo, Zero | Empty, Zero | Empty) => Zero,
            (Operator::Mul | Operator::Div, Zero | Empty, Numeric(Dim::Number) | ScalarZero)
            | (Operator::Mul, Numeric(Dim::Number) | ScalarZero, Zero | Empty) => Zero,
            (_, Zero | Empty, _) | (_, _, Zero | Empty) => Deferred,
            _ => return Err(Error::Type("operator does not accept these operand types")),
        })
    }
}
impl Operator {
    fn comparison(self) -> bool {
        matches!(
            self,
            Self::Eq | Self::Ne | Self::Lt | Self::Le | Self::Gt | Self::Ge
        )
    }
    pub(super) fn numeric_plan(self, a: Dim<Sym>, b: Dim<Sym>) -> Result<Dim<Sym>, Error> {
        match self {
            Self::Mul => a.times(b),
            Self::Div => a.over(b),
            _ => a.plus(b),
        }
        .ok_or(Error::Type("units differ; convert explicitly"))
    }
}
impl ProgramView<'_> {
    /// Start at the actual root: parsed storage can contain erased nodes.
    /// Names are seeded by the resolver for this particular authored use.
    pub(crate) fn analyze(
        &self,
        facts: &mut [Fact],
        condition: bool,
        control: &impl Control,
        mut issue: impl FnMut(u32, Error),
    ) -> Result<Fact, axiom_syntax::Cancelled> {
        if facts[self.root as usize] == Fact::Unseeded {
            facts[self.root as usize] = Fact::Pending;
        }
        // Parsing appends each parent after its children; seeded facts belong
        // to reachable name uses. Erased storage remains Unseeded.
        for node in (0..=self.root).rev() {
            control.checkpoint()?;
            if facts[node as usize] != Fact::Unseeded {
                self.nodes[node as usize].children(|child| {
                    if facts[child as usize] == Fact::Unseeded {
                        facts[child as usize] = Fact::Pending;
                    }
                });
            }
        }
        for node in 0..=self.root {
            control.checkpoint()?;
            if facts[node as usize] == Fact::Unseeded {
                continue;
            }
            if facts[node as usize] == Fact::Pending {
                facts[node as usize] = Fact::Unseeded;
            }
            facts[node as usize] = self.infer(node, facts).unwrap_or_else(|error| {
                issue(node, error);
                Fact::Invalid
            });
        }
        let fact = facts[self.root as usize];
        if condition && let Err(error) = fact.condition() {
            issue(self.root, error);
        }
        Ok(fact)
    }
    pub(crate) fn fact_storage(&self, facts: &mut Vec<Fact>) {
        facts.clear();
        facts.resize(self.nodes.len(), Fact::Unseeded);
    }
    fn infer(&self, node: u32, facts: &[Fact]) -> Result<Fact, Error> {
        let child = |node: u32| facts[node as usize];
        match &self.nodes[node as usize] {
            Node::Name(_) | Node::Supplied(_) | Node::Number(..) => {
                Ok(match facts[node as usize] {
                    Fact::Unseeded => Fact::Deferred,
                    fact => fact,
                })
            }
            Node::Bool(..) => Ok(match facts[node as usize] {
                Fact::Unseeded => Fact::Bool,
                fact => fact,
            }),
            Node::Arguments(_) | Node::ArgumentError(_) => Err(ARGUMENT_EXPRESSION_ERROR.clone()),
            Node::Zero => Ok(Fact::Zero),
            Node::Scalar(value) => Ok(Fact::value(Value::Scalar(*value))),
            Node::Date(_) => Ok(Fact::Date),
            Node::Duration(_) => Ok(Fact::Span),
            Node::Text(_) => Ok(Fact::Other),
            Node::If { condition, yes, no } => {
                let (condition, yes, no) = (child(*condition), child(*yes), child(*no));
                condition.condition().and_then(|()| yes.join(no))
            }
            Node::Binary(op, a, b) => child(*a).binary(*op, child(*b)),
            Node::Unary(op, a) => {
                let fact = child(*a);
                if matches!(op, Operator::Not) {
                    fact.condition().map(|()| Fact::Bool)
                } else {
                    match fact {
                        Fact::Other
                        | Fact::Bool
                        | Fact::Date
                        | Fact::Span
                        | Fact::Age
                        | Fact::Unit(_) => Err(Error::Type("negation needs a numeric operand")),
                        _ => Ok(fact),
                    }
                }
            }
            Node::IsAny { .. } | Node::Resides { .. } => Ok(Fact::Bool),
            Node::Call { args, target, .. } => {
                if let Some(builtin) = target.builtin() {
                    let plan = self.call_plan(builtin, args);
                    plan.check_arity(args.len()).and_then(|()| {
                        for (index, &arg) in args.iter().enumerate() {
                            match plan.expectation(index) {
                                super::builtin::Expectation::Condition => {
                                    facts[arg as usize].condition()?
                                }
                                super::builtin::Expectation::Ordered => {
                                    facts[arg as usize].ordered()?
                                }
                                _ => {}
                            }
                        }
                        let first = args.first().map_or(Fact::Deferred, |&a| facts[a as usize]);
                        match builtin {
                            Builtin::Date => Ok(Fact::Date),
                            Builtin::Value => Ok(match facts[args[1] as usize] {
                                Fact::Unit(unit) if unit != Sym(0) => Fact::Numeric(Dim::Of(unit)),
                                _ => Fact::Deferred,
                            }),
                            Builtin::Days => Ok(Fact::Numeric(Dim::Number)),
                            Builtin::Min | Builtin::Max => {
                                let mut result = first;
                                for &arg in &args[1..] {
                                    let next = facts[arg as usize];
                                    result.binary(Operator::Lt, next)?;
                                    // The winner may retain either operand's
                                    // representation, including scalar zero.
                                    if result != next {
                                        result = Fact::Deferred;
                                    }
                                }
                                Ok(result)
                            }
                            Builtin::Abs
                            | Builtin::Floor
                            | Builtin::Ceil
                            | Builtin::Peak
                            | Builtin::Low => Ok(first),
                            _ => Ok(Fact::Deferred),
                        }
                    })
                } else {
                    Ok(facts[node as usize])
                }
            }
        }
    }
}
impl Node {
    pub(super) fn children(&self, mut child: impl FnMut(u32)) {
        match self {
            Self::Arguments(args) => args.iter().for_each(|arg| child(arg.root)),
            Self::Unary(_, a) => child(*a),
            Self::Binary(_, a, b) => {
                child(*a);
                child(*b);
            }
            Self::If { condition, yes, no } => {
                child(*condition);
                child(*yes);
                child(*no);
            }
            Self::IsAny { value, choices }
            | Self::Resides {
                entity: value,
                systems: choices,
            } => {
                child(*value);
                choices.iter().for_each(|&id| child(id));
            }
            Self::Call { args, .. } => args.iter().for_each(|&id| child(id)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn facts_keep_dynamic_units_empty_conditions_and_existing_layouts() {
        assert_eq!(
            Fact::Numeric(Dim::Any)
                .join(Fact::Numeric(Dim::Of(Sym(1))))
                .unwrap(),
            Fact::Deferred
        );
        assert!(
            Fact::Numeric(Dim::Of(Sym(1)))
                .join(Fact::Numeric(Dim::Of(Sym(2))))
                .is_err()
        );
        assert!(!Value::Empty.truth().unwrap());
        assert!(Value::Zero.truth().is_err());
        assert_eq!(size_of::<Fact>(), 12);
        if cfg!(target_pointer_width = "64") {
            assert_eq!(size_of::<Node>(), 40);
            assert_eq!(size_of::<Program>(), 48);
            assert_eq!(size_of::<Error>(), 24);
        }
        assert_eq!(size_of::<crate::InputBinding>(), 12);
        assert_eq!(size_of::<crate::references::SourceKind>(), 12);
    }
    #[test]
    fn only_reachable_storage_nodes_are_checked() {
        let program = Program {
            source: "abs".into(),
            nodes: vec![
                Node::Scalar(Scalar::from_integer(1)),
                Node::Call {
                    name: Span { start: 0, end: 3 },
                    args: smallvec::SmallVec::new(),
                    target: CallTarget::Builtin(Builtin::Abs),
                },
            ],
            root: 0,
        };
        let mut facts = Vec::new();
        program.view().fact_storage(&mut facts);
        let result = program
            .view()
            .analyze(&mut facts, false, &Never, |_, error| panic!("{error}"));
        assert_eq!(result.unwrap(), Fact::Numeric(Dim::Number));
        assert_eq!(facts[1], Fact::Unseeded);
    }
    #[test]
    fn started_flat_work_cancels_and_partial_facts_are_reusable() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        struct Counter(AtomicUsize);
        impl Control for Counter {
            fn cancelled(&self) -> bool {
                self.0.fetch_add(1, Ordering::Relaxed) >= 1234
            }
        }
        let text = std::iter::repeat_n("1", 20_000)
            .collect::<Vec<_>>()
            .join(" + ");
        let program = Program::compile(&text).unwrap();
        let mut facts = Vec::new();
        program.view().fact_storage(&mut facts);
        let control = Counter(AtomicUsize::new(0));
        assert!(
            program
                .view()
                .analyze(&mut facts, false, &control, |_, e| panic!("{e}"))
                .is_err()
        );
        assert_eq!(control.0.load(Ordering::Relaxed), 1235);
        program.view().fact_storage(&mut facts);
        assert_eq!(
            program
                .view()
                .analyze(&mut facts, false, &Never, |_, e| panic!("{e}"))
                .unwrap(),
            Fact::Numeric(Dim::Number)
        );
    }
}
