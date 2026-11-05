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
    Amount,
    ScalarZero,
    Zero,
    Empty,
    Bool,
    Date,
    Span,
    Age,
    Unit(Sym),
    Name(Sym),
    Nominal(crate::Namespace),
    Text,
    Schedule,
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
            Value::Name(name) => Self::Name(name),
            Value::Text(_) => Self::Text,
            Value::Schedule { .. } => Self::Schedule,
            value => value.dimension().map_or(Self::Other, Self::Numeric),
        }
    }
    pub(crate) fn parameter(parameter: &crate::Parameter) -> Self {
        let mut rows = parameter.rows.iter().map(|row| match row {
            crate::ParameterValue::Schedule(_) => Self::Schedule,
            crate::ParameterValue::Scalar(crate::Term::Value(value)) => parameter
                .dimension
                .map_or_else(|| Self::value(*value), Self::Numeric),
            _ => Self::Deferred,
        });
        let Some(first) = rows.next() else {
            return Self::Deferred;
        };
        rows.fold(first, |fact, next| {
            fact.join(next).unwrap_or(Self::Deferred)
        })
    }
    pub(crate) fn range(range: &crate::schema::Range) -> Self {
        use crate::{Namespace, schema::Range};
        if let Some(dimension) = range.dimension() {
            return Self::Numeric(dimension);
        }
        match range {
            Range::Bool => Self::Bool,
            Range::Date => Self::Date,
            Range::Span => Self::Span,
            Range::Text => Self::Text,
            Range::Unit => Self::Unit(Sym(0)),
            Range::Kind => Self::Nominal(Namespace::Kind),
            Range::Purpose => Self::Nominal(Namespace::Purpose),
            Range::Kinds(_) | Range::Thing => Self::Nominal(Namespace::Value),
            Range::Words(words) => match words.as_slice() {
                [name] => Self::Name(*name),
                _ => Self::Nominal(Namespace::Value),
            },
            _ => Self::Deferred,
        }
    }
    /// Pure shape checking: values, dates, prices and lexical lookup stay with
    /// execution. In particular a scalar may be zero and a dynamic amount has
    /// no statically chosen commodity.
    pub(crate) fn expect(self, expected: builtin::Expectation) -> Result<(), Error> {
        use Fact::*;
        use builtin::Expectation as E;
        if matches!(self, Deferred | Invalid | Unseeded) {
            return Ok(());
        }
        let accepts = match expected {
            E::Any => true,
            E::Numeric => matches!(self, Numeric(_) | Amount | ScalarZero | Zero | Empty),
            E::Scalar => matches!(self, Numeric(Dim::Number) | ScalarZero),
            E::Amount => matches!(self, Amount | Numeric(Dim::Of(_) | Dim::Any)),
            // Nonzero scalar rejection requires a value; the fact deliberately
            // does not execute it. Scalar-zero and empty policies remain local
            // to the particular runtime builtin.
            E::AmountOrZero => matches!(
                self,
                Amount | Numeric(Dim::Of(_) | Dim::Any | Dim::Number) | ScalarZero | Zero | Empty
            ),
            E::Date => self == Date,
            E::Span => self == Span,
            E::Name => matches!(self, Name(_) | Nominal(_) | Other),
            E::Schedule => matches!(self, Schedule | Other),
            E::Condition => matches!(self, Bool | Empty),
            E::Ordered => !matches!(
                self,
                Other | Unit(_) | Name(_) | Nominal(_) | Text | Schedule | Bool
            ),
            E::Unit => matches!(self, Unit(_)),
            E::Kind => {
                matches!(self, Zero | Other | Nominal(crate::Namespace::Kind))
                    || matches!(self, Name(name) if name.namespace() == crate::Namespace::Kind)
            }
            E::Window | E::Recognition | E::Period | E::Convention => {
                matches!(self, Other | Nominal(crate::Namespace::Value))
                    || matches!(self, Name(name) if name.namespace() == crate::Namespace::Value)
            }
        };
        if accepts {
            Ok(())
        } else {
            Err(Self::expectation_error(expected))
        }
    }
    fn expectation_error(expected: builtin::Expectation) -> Error {
        use builtin::Expectation as E;
        Error::Type(match expected {
            E::Any => unreachable!(),
            E::Numeric => "expected a number or amount",
            E::Scalar => "expected an exact integer",
            E::Amount | E::AmountOrZero => "expected an amount",
            E::Date => "expected a date",
            E::Span => "expected a duration",
            E::Name => "expected a name",
            E::Schedule => "expected a parameter table",
            E::Condition => "expected a condition",
            E::Ordered => "min/max needs ordered arguments",
            E::Unit => "expected a target unit",
            E::Kind => "expected a kind in this total argument",
            E::Window => "expected a window",
            E::Recognition => "expected a recognition policy",
            E::Period => "expected month or year",
            E::Convention => "expected actual or mid-month",
        })
    }
    pub(crate) fn condition(self) -> Result<(), Error> {
        self.expect(builtin::Expectation::Condition)
    }
    pub(crate) fn ordered(self) -> Result<(), Error> {
        self.expect(builtin::Expectation::Ordered)
    }
    fn join(self, other: Self) -> Result<Self, Error> {
        use Fact::*;
        Ok(match (self, other) {
            (Invalid, _) | (_, Invalid) => Invalid,
            (Deferred | Unseeded, _) | (_, Deferred | Unseeded) => Deferred,
            (a, b) if a == b => a,
            (Amount, Numeric(_) | ScalarZero | Zero | Empty)
            | (Numeric(_) | ScalarZero | Zero | Empty, Amount) => Deferred,
            (Name(a), Name(b)) if a.namespace() == b.namespace() => Nominal(a.namespace()),
            (Name(a), Nominal(b)) | (Nominal(b), Name(a)) if a.namespace() == b => Nominal(b),
            (Name(_) | Nominal(_), Name(_) | Nominal(_)) => Deferred,
            (Unit(Sym(0)), Unit(_)) | (Unit(_), Unit(Sym(0))) => Deferred,
            (Numeric(Dim::Any), Numeric(_)) | (Numeric(_), Numeric(Dim::Any)) => Deferred,
            (Zero | Empty, a @ Numeric(_)) | (a @ Numeric(_), Zero | Empty) => a,
            (Empty, Bool) | (Bool, Empty) => Bool,
            (ScalarZero, Numeric(Dim::Number)) | (Numeric(Dim::Number), ScalarZero) => {
                Numeric(Dim::Number)
            }
            (Zero | Empty, Other | Name(_) | Nominal(_) | Text | Schedule)
            | (Other | Name(_) | Nominal(_) | Text | Schedule, Zero | Empty) => Deferred,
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
        if matches!(self, Amount) || matches!(other, Amount) {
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
        names: &crate::Names,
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
            facts[node as usize] = self.infer(node, facts, names).unwrap_or_else(|error| {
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
    fn infer(&self, node: u32, facts: &[Fact], names: &crate::Names) -> Result<Fact, Error> {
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
            Node::Text(_) => Ok(Fact::Text),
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
                    fact.expect(Expectation::Numeric)
                        .map_err(|_| Error::Type("negation needs a numeric operand"))
                        .map(|()| fact)
                }
            }
            Node::IsAny { .. } | Node::Resides { .. } => Ok(Fact::Bool),
            Node::Call { args, target, .. } => {
                if let Some(builtin) = target.builtin() {
                    let plan = self.call_plan(builtin, args);
                    plan.check_arity(args.len()).and_then(|()| {
                        for (index, &arg) in args.iter().enumerate() {
                            let expected = plan.expectation(index);
                            let fact = facts[arg as usize];
                            fact.expect(expected)?;
                            if let Fact::Name(name) = fact
                                && expected.matches_symbol(names, name) == Some(false)
                            {
                                return Err(Fact::expectation_error(expected));
                            }
                        }
                        let first = args.first().map_or(Fact::Deferred, |&a| facts[a as usize]);
                        match builtin {
                            Builtin::Date => Ok(Fact::Date),
                            Builtin::Value | Builtin::Stock => Ok(match facts[args[1] as usize] {
                                Fact::Unit(unit) if unit != Sym(0) => Fact::Numeric(Dim::Of(unit)),
                                _ => Fact::Amount,
                            }),
                            Builtin::StraightLine => Ok(match first {
                                Fact::Numeric(_) => first,
                                _ => Fact::Amount,
                            }),
                            Builtin::Total
                            | Builtin::Open
                            | Builtin::Tally
                            | Builtin::Progressive => Ok(Fact::Amount),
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
    fn nominal_unions_and_unknown_units_keep_only_proven_shapes() {
        let mut names = crate::Names::default();
        let alice = names.intern("alice");
        let bob = names.intern("bob");
        let bank = names.intern_in(crate::Namespace::Kind, "bank");
        let card = names.intern_in(crate::Namespace::Kind, "card");
        let nominal = Fact::Name(bank).join(Fact::Name(card)).unwrap();
        assert_eq!(nominal, Fact::Nominal(crate::Namespace::Kind));
        assert!(nominal.expect(Expectation::Kind).is_ok());
        assert!(nominal.expect(Expectation::Numeric).is_err());
        assert_eq!(
            Fact::Name(alice).join(Fact::Name(bob)).unwrap(),
            Fact::Nominal(crate::Namespace::Value)
        );
        assert_eq!(
            Fact::Name(alice).join(Fact::Name(bank)).unwrap(),
            Fact::Deferred
        );
        assert_eq!(
            Fact::Unit(Sym(0)).join(Fact::Unit(alice)).unwrap(),
            Fact::Deferred
        );
        assert_eq!(
            Fact::Amount.join(Fact::Numeric(Dim::Of(alice))).unwrap(),
            Fact::Deferred
        );
        assert_eq!(
            Fact::Amount
                .binary(Operator::Add, Fact::Numeric(Dim::Of(bob)))
                .unwrap(),
            Fact::Deferred
        );
        assert!(Fact::Amount.expect(Expectation::Amount).is_ok());
        assert!(Fact::Amount.expect(Expectation::Scalar).is_err());
        assert_eq!(size_of::<Fact>(), 12);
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
        let result = program.view().analyze(
            &mut facts,
            false,
            &crate::Names::default(),
            &Never,
            |_, error| panic!("{error}"),
        );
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
                .analyze(
                    &mut facts,
                    false,
                    &crate::Names::default(),
                    &control,
                    |_, e| panic!("{e}")
                )
                .is_err()
        );
        assert_eq!(control.0.load(Ordering::Relaxed), 1235);
        program.view().fact_storage(&mut facts);
        assert_eq!(
            program
                .view()
                .analyze(
                    &mut facts,
                    false,
                    &crate::Names::default(),
                    &Never,
                    |_, e| panic!("{e}")
                )
                .unwrap(),
            Fact::Numeric(Dim::Number)
        );
    }
}
