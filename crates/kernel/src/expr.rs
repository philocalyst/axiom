//! Compile once into a flat arena. Evaluation allocates no syntax, strings, or
//! expression nodes, and boolean operators short circuit before their RHS.
use crate::{
    Quantity,
    dimension::{Dim, Period},
    model::Sym,
    scalar::{Day, Money, Span as CalendarSpan, decimal},
};
use axiom_syntax::{Control, Document, Never, Span, Token, Tokens};
use winnow::{Parser, combinator::Postfix, error::ErrMode};
mod arena;
#[cfg(test)]
mod argument_tests;
pub use arena::ExpressionView;
use arena::{ARGUMENT_EXPRESSION_ERROR, Argument};
pub(crate) use arena::{Arena, ArgumentView, Arguments, ExpressionSource, Parsed, Record};
mod builtin;
mod context;
pub(crate) use context::{Availability, ContextName, EvaluationSite};
mod number;
mod semantics;
pub(crate) use semantics::Fact;
mod temporal;
pub(crate) use builtin::{ArgumentLookup, ArgumentRole, Selector};
pub use builtin::{Builtin, Cardinality, Expectation, Signature, SignatureParameter};
pub use number::Scalar;
pub use temporal::{TemporalFunction, TemporalRead, TemporalWindow};
#[derive(Clone, Copy, Debug, PartialEq, Hash)]
pub enum Value {
    Number(Money, Sym, u8),
    Scalar(Scalar),
    Per(Scalar, Sym, Sym, u8, u8),
    Rate(Scalar, Sym, Period, u8),
    Any(Money, Sym, u8),
    /// Its commodity is observed, but no numeric amount is available.
    UnknownAmount(Sym),
    Unit(Sym, u8),
    Bool(bool),
    Name(Sym),
    Subject(Sym),
    Place(crate::ledger::Place),
    Flow,
    Text(Sym),
    Date(Day),
    Duration(CalendarSpan),
    Age {
        born: Day,
        at: Day,
    },
    Schedule {
        parameter: Sym,
        row: u32,
    },
    Empty,
    Zero,
}
impl Value {
    fn require_known(self) -> Result<(), Error> {
        if let Self::UnknownAmount(unit) = self {
            Err(Error::UnknownAmount(unit))
        } else {
            Ok(())
        }
    }
    pub const fn amount(quantity: Quantity, precision: u8) -> Self {
        Self::Number(quantity.value, quantity.unit, precision)
    }
    pub const fn per(value: Scalar, unit: (Sym, u8), per: (Sym, u8)) -> Self {
        Self::Per(value, unit.0, per.0, unit.1, per.1)
    }
    pub const fn rate(value: Scalar, unit: Sym, period: Period, precision: u8) -> Self {
        Self::Rate(value, unit, period, precision)
    }
    pub const fn dynamic(quantity: Quantity, precision: u8) -> Self {
        Self::Any(quantity.value, quantity.unit, precision)
    }
    pub fn dimension(self) -> Option<Dim<Sym>> {
        Some(match self {
            Self::Scalar(_) => Dim::Number,
            Self::Number(_, unit, _) | Self::UnknownAmount(unit) => Dim::Of(unit),
            Self::Per(_, unit, per, _, _) => Dim::Per(unit, per),
            Self::Rate(_, unit, period, _) => Dim::Rate(unit, period),
            Self::Any(..) => Dim::Any,
            _ => return None,
        })
    }
    fn factor(self) -> Option<Scalar> {
        match self {
            Self::Scalar(value) | Self::Per(value, ..) | Self::Rate(value, ..) => Some(value),
            _ => None,
        }
    }
    fn with_factor(self, value: Scalar) -> Self {
        match self {
            Self::Per(_, unit, per, a, b) => Self::Per(value, unit, per, a, b),
            Self::Rate(_, unit, period, precision) => Self::Rate(value, unit, period, precision),
            _ => Self::Scalar(value),
        }
    }
    fn precision(self, commodity: Sym) -> Option<u8> {
        match self {
            Self::Number(_, unit, precision)
            | Self::Any(_, unit, precision)
            | Self::Rate(_, unit, _, precision)
                if unit == commodity =>
            {
                Some(precision)
            }
            Self::Per(_, unit, _, precision, _) if unit == commodity => Some(precision),
            Self::Per(_, _, per, _, precision) if per == commodity => Some(precision),
            _ => None,
        }
    }
    pub fn scalar_decimal(value: Money) -> Result<Self, Error> {
        number::from_money(value)
            .map(Self::Scalar)
            .ok_or(Error::Arithmetic)
    }
    pub fn parse_scalar(text: &str) -> Result<Self, Error> {
        number::parse(text).map(Self::Scalar)
    }
    pub fn scalar(value: i64) -> Self {
        Self::Scalar(Scalar::from_integer(value))
    }
    pub const fn unit_value(unit: Sym, precision: u8) -> Self {
        Self::Unit(unit, precision)
    }
    pub fn in_dimension(self, dim: Dim<(Sym, u8)>) -> Result<Self, Error> {
        if matches!((self, dim), (Self::UnknownAmount(_), Dim::Any)) {
            return Ok(self);
        }
        if matches!(self, Self::Zero) {
            return if matches!(dim, Dim::Any) {
                Ok(self)
            } else {
                Self::scalar(0).in_dimension(dim)
            };
        }
        if let (Self::Number(value, unit, precision), Dim::Any) = (self, dim) {
            return Ok(Self::Any(value, unit, precision));
        }
        if let Self::Scalar(value) = self {
            return Ok(match dim {
                Dim::Number => self,
                Dim::Of((unit, precision)) => Self::Number(
                    number::scale(Money::ONE, value, precision).ok_or(Error::Arithmetic)?,
                    unit,
                    precision,
                ),
                Dim::Per(unit, per) => Self::per(value, unit, per),
                Dim::Rate((unit, precision), period) => Self::rate(value, unit, period, precision),
                _ => return Err(Error::Type("a dynamic amount needs a concrete commodity")),
            });
        }
        let expected = match dim {
            Dim::Number => Dim::Number,
            Dim::Of((unit, _)) => Dim::Of(unit),
            Dim::Per((unit, _), (per, _)) => Dim::Per(unit, per),
            Dim::Rate((unit, _), period) => Dim::Rate(unit, period),
            Dim::Any => Dim::Any,
        };
        if self.dimension() == Some(expected) {
            Ok(self)
        } else {
            Err(Error::Type("value does not have the declared dimension"))
        }
    }
    pub fn integer(self) -> Result<i64, Error> {
        self.require_known()?;
        Fact::value(self).expect(Expectation::Scalar)?;
        match self {
            Self::Scalar(value) if value.is_integer() => Ok(*value.numer()),
            _ => Err(Error::Type("expected an exact integer")),
        }
    }
    pub fn money(self) -> Result<Money, Error> {
        self.require_known()?;
        Fact::value(self).expect(Expectation::Amount)?;
        match self {
            Self::Number(value, _, _) | Self::Any(value, _, _) => Ok(value),
            _ => Err(Error::Type("expected an amount")),
        }
    }
    pub fn quantized(self) -> Result<Self, Error> {
        self.require_known()?;
        let (Self::Number(value, unit, precision) | Self::Any(value, unit, precision)) = self
        else {
            return Err(Error::Type("expected an amount"));
        };
        if u32::from(precision) >= value.scale() && precision <= 28 {
            return Ok(self);
        }
        let value =
            number::scale(value, Scalar::from_integer(1), precision).ok_or(Error::Arithmetic)?;
        Ok(if matches!(self, Self::Any(..)) {
            Self::Any(value, unit, precision)
        } else {
            Self::Number(value, unit, precision)
        })
    }
    pub fn quantity(self, unit: Sym, precision: u8) -> Result<Quantity, Error> {
        self.require_known()?;
        match self {
            Self::Zero => Ok(Quantity::new(Money::ZERO, unit)),
            Self::Number(value, unit, _) | Self::Any(value, unit, _) => {
                Ok(Quantity::new(value, unit))
            }
            Self::Scalar(value) => number::scale(Money::ONE, value, precision)
                .map(|value| Quantity::new(value, unit))
                .ok_or(Error::Arithmetic),
            _ => Err(Error::Type("expected a numeric expression")),
        }
    }
    pub fn is_zero(self) -> bool {
        match self {
            Self::Zero => true,
            Self::Scalar(value) | Self::Per(value, ..) | Self::Rate(value, ..) => value.is_zero(),
            Self::Number(value, _, _) | Self::Any(value, _, _) => value.is_zero(),
            _ => false,
        }
    }
    pub(crate) fn decimal(self) -> Result<Money, Error> {
        match self {
            Self::Scalar(value) => number::to_money(value).ok_or(Error::Arithmetic),
            _ => self.money(),
        }
    }
    pub fn negate(self) -> Result<Self, Error> {
        self.require_known()?;
        if let Some(value) = self.factor() {
            return number::sub(Scalar::from_integer(0), value)
                .map(|value| self.with_factor(value))
                .ok_or(Error::Arithmetic);
        }
        match self {
            Self::Zero | Self::Empty => Ok(self),
            Self::Number(value, unit, precision) => Ok(Self::Number(-value, unit, precision)),
            Self::Any(value, unit, precision) => Ok(Self::Any(-value, unit, precision)),
            _ => Err(Error::Type("expected a number or amount")),
        }
    }
    pub fn abs(self) -> Result<Self, Error> {
        self.require_known()?;
        Fact::value(self).expect(Expectation::Numeric)?;
        if matches!(self, Self::Zero | Self::Empty) {
            return Ok(self);
        }
        if let Some(value) = self.factor() {
            return if value.is_negative() {
                self.negate()
            } else {
                Ok(self)
            };
        }
        match self {
            Self::Number(value, unit, precision) => Ok(Self::Number(value.abs(), unit, precision)),
            Self::Any(value, unit, precision) => Ok(Self::Any(value.abs(), unit, precision)),
            _ => Err(Error::Type("expected a number or amount")),
        }
    }
    pub fn floor(self) -> Result<Self, Error> {
        self.integral(false)
    }
    pub fn ceil(self) -> Result<Self, Error> {
        self.integral(true)
    }
    fn integral(self, ceil: bool) -> Result<Self, Error> {
        self.require_known()?;
        Fact::value(self).expect(Expectation::Numeric)?;
        if matches!(self, Self::Zero | Self::Empty) {
            return Ok(self);
        }
        if let Some(value) = self.factor() {
            return (if ceil {
                number::ceil(value)
            } else {
                number::floor(value)
            })
            .map(|value| self.with_factor(value))
            .ok_or(Error::Arithmetic);
        }
        let round = |value: Money| if ceil { value.ceil() } else { value.floor() };
        match self {
            Self::Number(value, unit, precision) => Ok(Self::Number(round(value), unit, precision)),
            Self::Any(value, unit, precision) => Ok(Self::Any(round(value), unit, precision)),
            _ => Err(Error::Type("expected a number or amount")),
        }
    }
    pub fn truth(self) -> Result<bool, Error> {
        self.require_known()?;
        Fact::value(self).condition()?;
        Ok(matches!(self, Self::Bool(true)))
    }
    /// Matching keys have a total, context-free order and retain either operand.
    /// Other combinations still require the ordinary coercion/error/FX path.
    pub(crate) fn stable_order(self, other: Self) -> Option<std::cmp::Ordering> {
        use Value::*;
        Some(match (self, other) {
            (Scalar(a), Scalar(b)) => a.cmp(&b),
            (Number(a, unit, _), Number(b, other, _)) | (Any(a, unit, _), Any(b, other, _))
                if unit == other =>
            {
                a.cmp(&b)
            }
            (Per(a, unit, per, _, _), Per(b, other_unit, other_per, _, _))
                if (unit, per) == (other_unit, other_per) =>
            {
                a.cmp(&b)
            }
            (Rate(a, unit, period, _), Rate(b, other_unit, other_period, _))
                if (unit, period) == (other_unit, other_period) =>
            {
                a.cmp(&b)
            }
            (Date(a), Date(b)) => a.cmp(&b),
            (Duration(a), Duration(b)) => (a.months, a.days).cmp(&(b.months, b.days)),
            (Zero, Zero) => std::cmp::Ordering::Equal,
            _ => return None,
        })
    }
    fn money_in(self, target: Self, env: &impl Environment) -> Result<Money, Error> {
        if self.unit() == target.unit() {
            return self.money();
        }
        let precision = target
            .precision(target.unit())
            .ok_or(Error::Type("expected a commodity precision"))?;
        let value = env.call(
            Callee {
                name: "value",
                target: CallTarget::Builtin(Builtin::Value),
            },
            &[self, Self::unit_value(target.unit(), precision)],
        )?;
        if value.unit() != target.unit() {
            return Err(Error::Type("conversion returned another commodity"));
        }
        Self::amount(Quantity::new(value.money()?, target.unit()), precision)
            .quantized()?
            .money()
    }
    pub fn unit(self) -> Sym {
        if let Self::Number(_, u, _) | Self::Any(_, u, _) | Self::UnknownAmount(u) = self {
            u
        } else {
            Sym(0)
        }
    }
}
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("analysis cancelled")]
    Cancelled,
    #[error("{0}")]
    Syntax(&'static str),
    #[error("{0}")]
    Type(&'static str),
    #[error("unknown value `{0}`")]
    Unknown(Box<str>),
    #[error("`{0}` is not available in this context")]
    Unavailable(Box<str>),
    #[error("property `{0}` holds several values and is unavailable as a scalar")]
    UnavailableProperty(Box<str>),
    #[error("numeric amount is not available")]
    UnknownAmount(Sym),
    #[error("a physical total needs a kind or written empty before recognition")]
    ExpectedKind,
    #[error("exact scalar exceeds signed 64-bit numerator or denominator capacity")]
    ScalarCapacity,
    #[error("arithmetic overflow or division by zero")]
    Arithmetic,
    #[error("contract input {0:?} was not supplied")]
    MissingInput(crate::InputId),
    #[error("expression exceeds the nesting limit")]
    Depth,
}
/// The grammar role of a name controls whether lexical values may shadow it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameRole {
    Expression,
    Pattern,
    Unit,
    Kind,
    System,
    Residence,
    Parameter,
}
impl NameRole {
    pub(crate) fn reads_value(self, names: &crate::Names, text: &str) -> bool {
        matches!(self, Self::Expression | Self::Kind | Self::Residence)
            && self.literal(names, text).is_none()
    }
    /// Expected Kind literals precede lexical/input values; other roles keep
    /// their existing lookup rules. All binding consumers use this precedence.
    pub(crate) fn literal(self, names: &crate::Names, text: &str) -> Option<Sym> {
        (self == Self::Kind)
            .then(|| names.get_in(crate::Namespace::Kind, text))
            .flatten()
    }
}
/// Original borrowed spelling and the namespace already selected by the parser.
#[derive(Clone, Copy, Debug)]
pub struct Callee<'a> {
    /// Original borrowed spelling, also retained for synthetic calls.
    pub name: &'a str,
    /// Authoritative namespace; no name-based reclassification is needed.
    pub target: CallTarget,
}
pub trait Environment {
    fn cancelled(&self) -> bool {
        false
    }
    fn lookup(&self, text: &str, role: NameRole) -> Result<Option<Value>, Error>;
    fn call(&self, callee: Callee<'_>, args: &[Value]) -> Result<Value, Error>;
    fn residence(
        &self,
        _entity: Value,
        _systems: &[Sym],
        _window: Option<TemporalWindow>,
    ) -> Result<Value, Error> {
        Err(Error::Type("residence expressions need book facts"))
    }
    fn temporal(
        &self,
        _read: TemporalRead<'_, '_>,
        _current: Result<Value, Error>,
    ) -> Result<Value, Error> {
        Err(Error::Type("temporal expressions need a law history"))
    }
    fn next_change(&self, _text: &str, _role: NameRole, _after: Day) -> Option<Day> {
        None
    }
    fn bound(&self, _node: u32) -> Option<Result<Value, Error>> {
        None
    }
    fn symbol(&self, text: &str) -> Option<Sym>;
    /// Canonical text of an evaluated symbol, when this environment owns it.
    /// Absence preserves authored argument roles for custom environments.
    fn symbol_name(&self, _symbol: Sym) -> Option<&str> {
        None
    }
    fn is_a(&self, name: Sym, kind: Sym) -> bool;
    fn matches(&self, value: Value, pattern: Value) -> Result<bool, Error> {
        matches(value, pattern, self)
    }
    fn supplied(&self, _account: Sym) -> Result<Value, Error> {
        Err(Error::Type("supplied amounts need a contract occurrence"))
    }
    fn program(&self, _text: &str) -> Option<&Program> {
        None
    }
    fn literal_argument(&self, _callee: Callee<'_>, _index: usize, _name: &str) -> Option<Value> {
        None
    }
    fn enter(&self) -> Result<(), Error> {
        Ok(())
    }
    fn leave(&self) {}
}
/// Closed arithmetic may name commodities, but cannot read caller state or run
/// functions. It uses exactly the same parsed program and numeric operators.
pub struct Constant<'a>(pub &'a crate::model::Book);
impl Environment for Constant<'_> {
    fn lookup(&self, text: &str, _role: NameRole) -> Result<Option<Value>, Error> {
        Ok(self
            .symbol(text)
            .filter(|unit| self.0.commodities.contains_key(unit))
            .map(|unit| Value::Unit(unit, self.0.precision(unit) as u8)))
    }
    fn call(&self, _: Callee<'_>, _: &[Value]) -> Result<Value, Error> {
        Err(Error::Type("constant expressions cannot call functions"))
    }
    fn symbol(&self, text: &str) -> Option<Sym> {
        self.0.names.get_in(crate::model::Namespace::Value, text)
    }
    fn is_a(&self, name: Sym, kind: Sym) -> bool {
        self.0.is_a(name, self.0.text(kind))
    }
}
#[derive(Clone, Copy, Debug)]
enum Operator {
    Or,
    And,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Is,
    Add,
    Sub,
    Mul,
    Div,
    UpTo,
    Neg,
    Not,
}
#[derive(Clone, Debug)]
enum TextLiteral {
    Source(Span),
    Decoded(Box<str>),
    Bound(Sym),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CallTarget {
    Indexed,
    Named,
    Builtin(Builtin),
}
impl CallTarget {
    pub fn builtin(self) -> Option<Builtin> {
        match self {
            Self::Builtin(builtin) => Some(builtin),
            _ => None,
        }
    }
}
#[derive(Clone, Debug)]
enum Node {
    Arguments(smallvec::SmallVec<[Argument; 2]>),
    ArgumentError(Box<Error>),
    Zero,
    Number(Money, Span),
    Scalar(Scalar),
    Bool(bool, Span),
    Text(TextLiteral),
    Date(Day),
    Duration(CalendarSpan),
    If {
        condition: u32,
        yes: u32,
        no: u32,
    },
    IsAny {
        value: u32,
        choices: smallvec::SmallVec<[u32; 4]>,
    },
    Resides {
        entity: u32,
        systems: smallvec::SmallVec<[u32; 4]>,
    },
    Name(Span),
    Supplied(Span),
    Unary(Operator, u32),
    Binary(Operator, u32, u32),
    Call {
        name: Span,
        args: smallvec::SmallVec<[u32; 4]>,
        target: CallTarget,
    },
}
#[derive(Clone, Copy)]
pub(crate) enum ParseMode {
    Expression,
    Record,
    Prefix,
    JournalAmount,
}
#[derive(Clone, Debug)]
pub struct Program {
    source: Box<str>,
    nodes: Vec<Node>,
    root: u32,
}
/// A borrowed program uses the same evaluator for a Book arena or an owner.
#[derive(Clone, Copy, Debug)]
pub struct ProgramView<'source> {
    source: &'source str,
    nodes: &'source [Node],
    root: u32,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub enum ReadPeriod {
    Day,
    Week,
    Month,
    Year,
    Tally,
    Ever,
}
impl ReadPeriod {
    pub(crate) fn window(self, day: Day) -> (Day, Day) {
        use crate::scalar::DayRange;
        match self {
            Self::Day => DayRange::on(day).bounds(),
            Self::Week => DayRange::week(day).bounds(),
            Self::Month => DayRange::month(day).bounds(),
            Self::Year | Self::Tally => DayRange::year(day).bounds(),
            Self::Ever => (Day::MIN, Day::MAX),
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Comparison {
    pub counted: Quantity,
    pub limit: Quantity,
    pub floor: bool,
}
impl Comparison {
    fn amounts(op: Operator, left: Value, right: Value) -> Option<Self> {
        let amount = |value| match value {
            Value::Number(value, unit, _) | Value::Any(value, unit, _) => {
                Some(Quantity::new(value, unit))
            }
            _ => None,
        };
        let zero = |value| matches!(value, Value::Zero | Value::Empty);
        let (left, right) = match (amount(left), amount(right)) {
            (Some(left), Some(right)) => (left, right),
            (Some(left), None) if zero(right) => (left, Quantity::new(Money::ZERO, left.unit)),
            (None, Some(right)) if zero(left) => (Quantity::new(Money::ZERO, right.unit), right),
            _ => return None,
        };
        let floor = matches!(op, Operator::Gt | Operator::Ge);
        let (counted, limit) = if floor { (right, left) } else { (left, right) };
        Some(Self {
            counted,
            limit,
            floor,
        })
    }
}
pub(crate) struct CheckEvaluation {
    pub passes: bool,
    pub comparison: Option<Comparison>,
}
/// Stable index into one book's compiled expressions; unrelated to audit anchors.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ExprId(pub(crate) u32);

/// Parse failures remain deferred at runtime, with their original source available
/// to compilation diagnostics. Successful programs own their source exactly once.
#[derive(Clone, Debug)]
pub enum Expression {
    Program(Program),
    Invalid { source: Box<str>, error: Error },
}
impl Expression {
    /// Compile an owned standalone expression, retaining syntax errors for evaluation.
    /// This does not add names or expression handles to a compiled [`crate::Book`].
    pub fn compile(text: &str) -> Self {
        Self::compile_controlled(text, &Never)
    }
    pub(crate) fn compile_controlled(text: &str, control: &impl Control) -> Self {
        match Program::compile_controlled(text, control) {
            Ok(program) => Self::Program(program),
            Err(error) => Self::Invalid {
                source: text.into(),
                error,
            },
        }
    }
    pub fn source(&self) -> &str {
        match self {
            Self::Program(program) => &program.source,
            Self::Invalid { source, .. } => source,
        }
    }
    pub fn program(&self) -> Result<&Program, &Error> {
        match self {
            Self::Program(program) => Ok(program),
            Self::Invalid { error, .. } => Err(error),
        }
    }
    pub fn evaluate(&self, env: &impl Environment) -> Result<Value, Error> {
        self.program().map_err(Clone::clone)?.evaluate(env)
    }
    #[cfg(test)]
    pub(crate) fn check(&self, env: &impl Environment) -> Result<CheckEvaluation, Error> {
        self.program().map_err(Clone::clone)?.view().check(env)
    }
}
#[derive(Clone, Copy, Debug)]
pub(crate) enum NameUseKind<'a> {
    Value {
        role: NameRole,
        key: Option<&'a str>,
    },
    FirstParameterKey(&'a str),
    /// A deferred selector may replace this ordinary role with Kind.
    PossibleKind(Option<ArgumentLookup>, Option<&'a str>),
    Endpoint,
    Lookup(ArgumentLookup),
    ParameterLookup,
}
#[derive(Clone, Copy, Debug)]
pub(crate) struct NameUse<'view, 'source> {
    pub node: u32,
    pub kind: NameUseKind<'source>,
    program: &'view ProgramView<'source>,
}
#[derive(Clone, Copy)]
pub(crate) struct CallUse<'source> {
    source: &'source str,
    nodes: &'source [Node],
    call: &'source Node,
}
impl<'source> CallUse<'source> {
    fn data(self) -> (&'source [u32], CallTarget) {
        let Node::Call { args, target, .. } = self.call else {
            unreachable!()
        };
        (args, *target)
    }
    pub fn indexed(self) -> bool {
        self.data().1 == CallTarget::Indexed
    }
    pub fn builtin(self) -> Option<Builtin> {
        self.data().1.builtin()
    }
    pub fn word(self, index: usize) -> Option<&'source str> {
        let node = &self.nodes[*self.data().0.get(index)? as usize];
        let (Node::Name(span) | Node::Bool(_, span)) = node else {
            return None;
        };
        Some(&self.source[span.range()])
    }
}
impl<'view, 'source> NameUse<'view, 'source> {
    /// Whether this use can read a lexical/input/context value after its
    /// expected namespace has been checked. Fixed literals cannot capture one.
    pub(crate) fn reads_value(self, names: &crate::Names) -> bool {
        self.value_kind(Some(names))
            .is_some_and(|(role, _)| role.reads_value(names, self.text()))
    }
    pub(crate) fn value_kind(
        self,
        names: Option<&crate::Names>,
    ) -> Option<(NameRole, Option<(&'source str, usize)>)> {
        match self.kind_in(names) {
            NameUseKind::Value { role, key } => Some((role, key.map(|callee| (callee, 1)))),
            NameUseKind::FirstParameterKey(callee) => {
                Some((NameRole::Expression, Some((callee, 0))))
            }
            NameUseKind::PossibleKind(mode, _)
                if mode.is_none()
                    || names.is_none_or(|names| {
                        NameRole::Kind.literal(names, self.text()).is_none()
                    }) =>
            {
                Some((NameRole::Expression, None))
            }
            _ => None,
        }
    }
    pub(crate) fn ambiguous(self, names: &crate::Names) -> bool {
        matches!(self.kind_in(Some(names)), NameUseKind::PossibleKind(mode, _)
            if mode.is_some() || NameRole::Kind.literal(names, self.text()).is_some())
    }
    fn kind_in(self, names: Option<&crate::Names>) -> NameUseKind<'source> {
        // Only Book-backed source uses can prove a fixed selector's identity.
        if let NameUseKind::PossibleKind(_, Some(selector)) = self.kind
            && names.is_some_and(|names| {
                let symbol = selector.strip_prefix('#').map_or_else(
                    || {
                        Builtin::Total
                            .literal_argument(0, selector)
                            .and_then(|lookup| lookup.get(names, selector))
                    },
                    |purpose| names.get_in(crate::Namespace::Purpose, purpose),
                );
                symbol.is_some_and(|name| {
                    Builtin::Total
                        .evaluated(Some((name, names.text(name))))
                        .ordinary()
                })
            })
        {
            return self.ordinary();
        }
        self.kind
    }
    pub(crate) fn ordinary(self) -> NameUseKind<'source> {
        match self.kind {
            NameUseKind::PossibleKind(Some(lookup), _) => NameUseKind::Lookup(lookup),
            NameUseKind::PossibleKind(None, _) => NameUseKind::Value {
                role: NameRole::Expression,
                key: None,
            },
            kind => kind,
        }
    }
    pub fn span(self) -> Span {
        match self.program.nodes[self.node as usize] {
            Node::Name(span)
            | Node::Supplied(span)
            | Node::Number(_, span)
            | Node::Bool(_, span) => span,
            Node::Call { name, .. } => name,
            _ => unreachable!("only authored names have source uses"),
        }
    }
    pub fn text(self) -> &'source str {
        &self.program.source[self.span().range()]
    }
}
impl Program {
    pub fn view(&self) -> ProgramView<'_> {
        ProgramView {
            source: &self.source,
            nodes: &self.nodes,
            root: self.root,
        }
    }
    pub fn evaluate(&self, env: &impl Environment) -> Result<Value, Error> {
        self.view().evaluate(env)
    }
}
impl<'source> ProgramView<'source> {
    pub(crate) fn calls(self) -> impl Iterator<Item = CallUse<'source>> + 'source {
        self.nodes.iter().filter_map(move |call| {
            matches!(call, Node::Call { .. }).then_some(CallUse {
                source: self.source,
                nodes: self.nodes,
                call,
            })
        })
    }
    /// Visit the parsed tree once. Inputs may capture Expression value uses;
    /// Pattern constants, unit literals and fixed argument roles stay distinct.
    pub(crate) fn visit_name_uses<'a>(&'a self, visit: impl FnMut(NameUse<'a, 'source>)) {
        self.visit_name_uses_from(self.root, visit);
    }
    pub(crate) fn visit_name_uses_from<'a>(
        &'a self,
        root: u32,
        mut visit: impl FnMut(NameUse<'a, 'source>),
    ) {
        let plain = NameUseKind::Value {
            role: NameRole::Expression,
            key: None,
        };
        let pattern = NameUseKind::Value {
            role: NameRole::Pattern,
            key: None,
        };
        let mut pending: smallvec::SmallVec<[(u32, NameUseKind<'source>); 16]> =
            smallvec::smallvec![(root, plain)];
        while let Some((index, kind)) = pending.pop() {
            let mut emit = |kind| {
                visit(NameUse {
                    node: index,
                    kind,
                    program: self,
                })
            };
            match &self.nodes[index as usize] {
                Node::Arguments(args) => {
                    pending.extend(args.iter().rev().map(|arg| (arg.root, plain)))
                }
                Node::Name(span) => {
                    let text = &self.source[span.range()];
                    let kind = if matches!(
                        kind,
                        NameUseKind::Value {
                            role: NameRole::Pattern,
                            ..
                        }
                    ) && text.contains('.')
                        && !text.starts_with('^')
                    {
                        plain
                    } else {
                        kind
                    };
                    emit(kind);
                }
                Node::Bool(..) => emit(kind),
                Node::Supplied(_) => emit(NameUseKind::Endpoint),
                Node::Number(..) => emit(NameUseKind::Value {
                    role: NameRole::Unit,
                    key: None,
                }),
                Node::Unary(_, child) => pending.push((*child, plain)),
                Node::Binary(op, a, b) => {
                    pending.push((
                        *b,
                        if matches!(op, Operator::Is) {
                            pattern
                        } else {
                            plain
                        },
                    ));
                    pending.push((*a, plain));
                }
                Node::If { condition, yes, no } => {
                    let result = match kind {
                        NameUseKind::Value {
                            role: NameRole::Kind,
                            ..
                        } => kind,
                        NameUseKind::PossibleKind(_, selector) => {
                            NameUseKind::PossibleKind(None, selector)
                        }
                        _ => plain,
                    };
                    pending.push((*no, result));
                    pending.push((*yes, result));
                    pending.push((*condition, plain));
                }
                Node::IsAny { value, choices } => {
                    pending.extend(choices.iter().rev().map(|&child| (child, pattern)));
                    pending.push((*value, plain));
                }
                Node::Resides { entity, systems } => {
                    pending.extend(systems.iter().rev().map(|&node| {
                        (
                            node,
                            NameUseKind::Value {
                                role: NameRole::System,
                                key: None,
                            },
                        )
                    }));
                    pending.push((
                        *entity,
                        NameUseKind::Value {
                            role: NameRole::Residence,
                            key: None,
                        },
                    ));
                }
                Node::Call { name, args, target } => {
                    let function = &self.source[name.range()];
                    let builtin = target.builtin();
                    let plan = builtin.map(|builtin| self.call_plan(builtin, args));
                    if builtin.is_none() {
                        emit(NameUseKind::ParameterLookup);
                    }
                    for (at, &child) in args.iter().enumerate().rev() {
                        let word = self.word_span(child).map(|span| &self.source[span.range()]);
                        let kind = match plan.map(|plan| plan.role(at, word)) {
                            Some(ArgumentRole::Kind) => NameUseKind::Value {
                                role: NameRole::Kind,
                                key: None,
                            },
                            Some(ArgumentRole::Literal(lookup)) => NameUseKind::Lookup(lookup),
                            _ if builtin.is_none() && word.is_some() && at > 0 => {
                                NameUseKind::Value {
                                    role: NameRole::Expression,
                                    key: Some(function),
                                }
                            }
                            _ if builtin.is_none()
                                && word.is_some_and(|word| ContextName::lookup(word).is_none()) =>
                            {
                                NameUseKind::FirstParameterKey(function)
                            }
                            _ => plain,
                        };
                        let kind = if plan.is_some_and(|plan| plan.possible_kind(at)) {
                            NameUseKind::PossibleKind(
                                match kind {
                                    NameUseKind::Lookup(lookup) => Some(lookup),
                                    _ => None,
                                },
                                args.first()
                                    .and_then(|&first| self.word_span(first))
                                    .map(|span| &self.source[span.range()]),
                            )
                        } else {
                            kind
                        };
                        pending.push((child, kind));
                    }
                }
                _ => {}
            }
        }
    }
    pub(crate) fn next_change(&self, env: &impl Environment, after: Day) -> Option<Day> {
        self.next_change_from(self.root, env, after)
    }
    pub(crate) fn next_change_from(
        &self,
        root: u32,
        env: &impl Environment,
        after: Day,
    ) -> Option<Day> {
        let mut next = None;
        self.visit_name_uses_from(root, |usage| {
            let role = if matches!(usage.kind, NameUseKind::ParameterLookup) {
                NameRole::Parameter
            } else if let Some((role, _)) = usage.value_kind(None) {
                role
            } else {
                return;
            };
            if let Some(day) = env
                .next_change(usage.text(), role, after)
                .filter(|&day| day > after)
            {
                next = Some(next.map_or(day, |previous: Day| previous.min(day)));
            }
        });
        next
    }
    fn call_plan(&self, builtin: Builtin, args: &[u32]) -> builtin::CallPlan {
        builtin
            .plan(
                args.first()
                    .and_then(|&node| self.word_span(node))
                    .map(|span| &self.source[span.range()]),
            )
            .authored()
    }
    fn word_span(&self, node: u32) -> Option<Span> {
        match self.nodes[node as usize] {
            Node::Name(span) | Node::Bool(_, span) => Some(span),
            _ => None,
        }
    }
    pub(crate) fn single_name(&self) -> Option<&'source str> {
        self.word_span(self.root)
            .map(|span| &self.source[span.range()])
    }
    pub(crate) fn names(self) -> impl Iterator<Item = &'source str> + 'source {
        self.nodes.iter().filter_map(move |node| match node {
            Node::Name(span) | Node::Supplied(span) | Node::Bool(_, span) => {
                Some(&self.source[span.range()])
            }
            _ => None,
        })
    }
    pub(crate) fn reads_total(&self) -> bool {
        self.calls()
            .any(|call| call.builtin() == Some(Builtin::Total))
    }
    pub(crate) fn tally_reads(self) -> impl Iterator<Item = &'source str> + 'source {
        self.calls()
            .filter(|call| call.builtin() == Some(Builtin::Tally))
            .filter_map(|call| call.word(0))
    }
}
impl Program {
    pub fn compile(text: &str) -> Result<Self, Error> {
        Self::compile_controlled(text, &Never)
    }
    pub(crate) fn compile_controlled(text: &str, control: &impl Control) -> Result<Self, Error> {
        Self::parse(text, ParseMode::Expression, control).map(|(program, _)| program)
    }
    #[cfg(test)]
    pub(crate) fn expression_prefix_source(
        doc: &Document<'_>,
        tokens: Tokens<'_, '_>,
        control: &impl Control,
    ) -> Result<(Self, usize), Error> {
        Self::parse_source(doc, tokens, ParseMode::Prefix, control)
    }
    #[cfg(test)]
    pub(crate) fn source(&self) -> &str {
        &self.source
    }
    fn window_text<'s>(doc: &Document<'s>, tokens: Tokens<'_, '_>) -> &'s str {
        tokens
            .get(0)
            .zip(tokens.iter().next_back())
            .map_or("", |(first, last)| {
                &doc.source[first.span.start as usize..last.span.end as usize]
            })
    }
    #[cfg(test)]
    fn parse_source(
        doc: &Document<'_>,
        tokens: Tokens<'_, '_>,
        mode: ParseMode,
        control: &impl Control,
    ) -> Result<(Self, usize), Error> {
        let mut arena = Arena::default();
        let (parsed, used, end) = arena.parse_source(doc, tokens, mode, control)?;
        Ok((
            Self {
                source: Self::window_text(doc, tokens)[..end].into(),
                nodes: arena.nodes,
                root: parsed.root,
            },
            used,
        ))
    }
    fn parse(text: &str, mode: ParseMode, control: &impl Control) -> Result<(Self, usize), Error> {
        let mut arena = Arena::default();
        let (parsed, used, end) = arena.parse(text, mode, control)?;
        Ok((
            Self {
                source: text[..end].into(),
                nodes: arena.nodes,
                root: parsed.root,
            },
            used,
        ))
    }
    fn parse_tokens_into(
        text: &str,
        tokens: Tokens<'_, '_>,
        base: u32,
        mode: ParseMode,
        issues: &[axiom_syntax::Issue],
        control: &impl Control,
        nodes: &mut Vec<Node>,
    ) -> Result<(Parsed, usize, usize), Error> {
        let start = nodes.len();
        let complete = matches!(mode, ParseMode::Expression | ParseMode::Record);
        if complete && !issues.is_empty() {
            return Err(Error::Syntax("malformed expression"));
        }
        let mut parser = Pratt {
            control,
            tokens,
            source: text,
            base,
            at: 0,
            nodes,
            start,
            depth: 0,
        };
        let mut root = if matches!(mode, ParseMode::JournalAmount) {
            parser.journal_amount()?
        } else {
            parser.expression(0)?
        };
        if matches!(mode, ParseMode::Record) && parser.at != parser.tokens.len() {
            root = parser.arguments(root)?;
        }
        if complete && parser.at != parser.tokens.len() {
            return Err(Error::Syntax("unexpected token after expression"));
        }
        control.checkpoint().map_err(|_| Error::Cancelled)?;
        let used = parser.at;
        let end = parser.token(used - 1).unwrap().span.end as usize;
        if issues.iter().any(|issue| (issue.span.start as usize) < end) {
            return Err(Error::Syntax("malformed expression"));
        }
        let end = if complete { text.len() } else { end };
        Ok((
            Parsed {
                nodes: u32::try_from(start)
                    .map_err(|_| Error::Syntax("expression arena capacity"))?
                    ..u32::try_from(parser.nodes.len())
                        .map_err(|_| Error::Syntax("expression arena capacity"))?,
                root,
            },
            used,
            end,
        ))
    }
}
impl ProgramView<'_> {
    pub(crate) fn read_period(&self) -> ReadPeriod {
        let periods = self.nodes.iter().filter_map(|node| {
            let Node::Call {
                target: CallTarget::Builtin(builtin),
                args,
                ..
            } = node
            else {
                return None;
            };
            match builtin {
                Builtin::Tally if args.len() < 2 => Some(ReadPeriod::Tally),
                Builtin::Total => Some(
                    args.iter()
                        .find_map(|&arg| match &self.nodes[arg as usize] {
                            Node::Name(name) => match &self.source[name.range()] {
                                "week" => Some(ReadPeriod::Week),
                                "month" => Some(ReadPeriod::Month),
                                "year" => Some(ReadPeriod::Year),
                                "ever" => Some(ReadPeriod::Ever),
                                _ => None,
                            },
                            _ => None,
                        })
                        .unwrap_or(ReadPeriod::Ever),
                ),
                _ => None,
            }
        });
        periods
            .min_by_key(|period| match period {
                ReadPeriod::Day => 0,
                ReadPeriod::Week => 1,
                ReadPeriod::Month => 2,
                ReadPeriod::Year | ReadPeriod::Tally => 3,
                ReadPeriod::Ever => 4,
            })
            .unwrap_or(ReadPeriod::Day)
    }
    pub(crate) fn static_cap(
        &self,
        env: &impl Environment,
        period: ReadPeriod,
    ) -> Option<Quantity> {
        let Node::Binary(Operator::Lt | Operator::Le, left, right) = self.nodes[self.root as usize]
        else {
            return None;
        };
        let Node::Call {
            target: CallTarget::Builtin(Builtin::Total),
            args,
            ..
        } = &self.nodes[left as usize]
        else {
            return None;
        };
        if args.len() > 2
            || !matches!(self.nodes[right as usize], Node::Number(..))
            || !matches!(period, ReadPeriod::Month | ReadPeriod::Year)
        {
            return None;
        }
        match self.node(right, env, 1).ok()? {
            Value::Number(value, unit, _) => Some(Quantity::new(value, unit)),
            _ => None,
        }
    }
    fn check(&self, env: &impl Environment) -> Result<CheckEvaluation, Error> {
        env.enter()?;
        let result = (|| {
            let (value, comparison) = match self.nodes[self.root as usize] {
                Node::Binary(
                    op @ (Operator::Lt | Operator::Le | Operator::Gt | Operator::Ge),
                    left,
                    right,
                ) => {
                    let left = self.node(left, env, 1)?;
                    let right = self.node(right, env, 1)?;
                    let (left, right) = comparison_values(left, right, env)?;
                    (
                        binary(op, left, right, env)?,
                        Comparison::amounts(op, left, right),
                    )
                }
                _ => (self.node(self.root, env, 0)?, None),
            };
            Ok(CheckEvaluation {
                passes: value.truth()?,
                comparison,
            })
        })();
        env.leave();
        result
    }
    pub fn evaluate(&self, env: &impl Environment) -> Result<Value, Error> {
        env.enter()?;
        let value = self.node(self.root, env, 0);
        env.leave();
        value
    }
    fn node(&self, index: u32, env: &impl Environment, depth: u16) -> Result<Value, Error> {
        self.node_in(index, env, depth, NameRole::Expression)
    }
    fn node_in(
        &self,
        index: u32,
        env: &impl Environment,
        depth: u16,
        role: NameRole,
    ) -> Result<Value, Error> {
        if env.cancelled() {
            return Err(Error::Cancelled);
        }
        if depth > 128 {
            return Err(Error::Depth);
        }
        let text = |s: Span| &self.source[s.range()];
        if role == NameRole::Kind
            && let Some(span) = self.word_span(index)
            && let Some(value) = env.lookup(text(span), role)?
        {
            return Ok(value);
        }
        match &self.nodes[index as usize] {
            Node::Arguments(_) | Node::ArgumentError(_) => Err(ARGUMENT_EXPRESSION_ERROR.clone()),
            Node::Zero => Ok(Value::Zero),
            Node::Scalar(value) => Ok(Value::Scalar(*value)),
            Node::Number(n, unit) => match env
                .lookup(text(*unit), NameRole::Unit)?
                .ok_or_else(|| Error::Unknown(text(*unit).into()))?
            {
                Value::Unit(unit, precision) => {
                    Ok(Value::amount(Quantity::new(*n, unit), precision))
                }
                _ => Err(Error::Type("amount literal needs a commodity")),
            },
            Node::Bool(b, _) => env.bound(index).unwrap_or_else(|| {
                env.lookup(if *b { "true" } else { "false" }, NameRole::Expression)
                    .map(|value| value.unwrap_or(Value::Bool(*b)))
            }),
            Node::Text(literal) => {
                let value = match literal {
                    TextLiteral::Source(span) => text(*span),
                    TextLiteral::Decoded(value) => value,
                    TextLiteral::Bound(name) => return Ok(Value::Text(*name)),
                };
                env.symbol(value)
                    .map(Value::Text)
                    .ok_or_else(|| Error::Unknown(value.into()))
            }
            Node::Date(day) => Ok(Value::Date(*day)),
            Node::Duration(span) => Ok(Value::Duration(*span)),
            Node::If { condition, yes, no } => {
                let branch = if self.node(*condition, env, depth + 1)?.truth()? {
                    yes
                } else {
                    no
                };
                self.node_in(*branch, env, depth + 1, role)
            }
            Node::IsAny { value, choices } => {
                let value = self.node(*value, env, depth + 1)?;
                for &choice in choices {
                    let pattern = match self.nodes[choice as usize] {
                        Node::Name(span)
                            if !text(span).contains('.') || text(span).starts_with('^') =>
                        {
                            env.lookup(text(span), NameRole::Pattern)?
                                .ok_or_else(|| Error::Unknown(text(span).into()))?
                        }
                        Node::Bool(value, _) => env
                            .lookup(if value { "true" } else { "false" }, NameRole::Pattern)?
                            .ok_or_else(|| {
                                Error::Unknown(if value { "true" } else { "false" }.into())
                            })?,
                        _ => self.node(choice, env, depth + 1)?,
                    };
                    if binary(Operator::Is, value, pattern, env)?.truth()? {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            Node::Resides { entity, systems } => {
                self.residence(*entity, systems, None, env, depth + 1)
            }
            Node::Name(s) => env.bound(index).unwrap_or_else(|| {
                env.lookup(text(*s), NameRole::Expression)?
                    .ok_or_else(|| Error::Unknown(text(*s).into()))
            }),
            Node::Supplied(span) => {
                let name = env
                    .symbol(text(*span))
                    .ok_or_else(|| Error::Unknown(text(*span).into()))?;
                env.supplied(name)
            }
            Node::Unary(op, child) => {
                let value = self.node(*child, env, depth + 1)?;
                match op {
                    Operator::Neg => value.negate(),
                    _ => Ok(Value::Bool(!value.truth()?)),
                }
            }
            Node::Binary(op, a, b) => {
                let left = self.node(*a, env, depth + 1)?;
                if matches!(op, Operator::And) && !left.truth()? {
                    return Ok(Value::Bool(false));
                }
                if matches!(op, Operator::Or) && left.truth()? {
                    return Ok(Value::Bool(true));
                }
                binary(*op, left, self.node(*b, env, depth + 1)?, env)
            }
            Node::Call { name, args, target } => {
                let callee = Callee {
                    name: text(*name),
                    target: *target,
                };
                let mut plan = target
                    .builtin()
                    .map(|builtin| self.call_plan(builtin, args));
                if let Some(plan) = plan {
                    plan.check_arity(args.len())?;
                }
                if let Some(read) = self.temporal_read(index) {
                    if read.function() == TemporalFunction::Days
                        && let Node::Resides { entity, systems } = &self.nodes[read.root() as usize]
                    {
                        return self.residence(
                            *entity,
                            systems,
                            Some(read.window()),
                            env,
                            depth + 1,
                        );
                    }
                    let current = read.evaluate(env);
                    return env.temporal(read, current);
                }
                let mut values = smallvec::SmallVec::<[Value; 4]>::new();
                for (argument, &a) in args.iter().enumerate() {
                    let role = plan.map(|plan| plan.role(argument, self.word_span(a).map(text)));
                    let value = if matches!(role, Some(ArgumentRole::Kind)) {
                        self.node_in(a, env, depth + 1, NameRole::Kind)?
                    } else if let Some(span) = self.word_span(a) {
                        let name = text(span);
                        let literal = matches!(role, Some(ArgumentRole::Literal(_)))
                            .then(|| env.literal_argument(callee, argument, name))
                            .flatten();
                        if let Some(value) = literal {
                            value
                        } else if let Some(value) = env.bound(a) {
                            value?
                        } else {
                            env.lookup(name, NameRole::Expression)?
                                .or_else(|| match self.nodes[a as usize] {
                                    Node::Bool(value, _) => Some(Value::Bool(value)),
                                    _ => None,
                                })
                                .or_else(|| env.literal_argument(callee, argument, name))
                                .ok_or_else(|| Error::Unknown(name.into()))?
                        }
                    } else {
                        self.node(a, env, depth + 1)?
                    };
                    if argument == 0
                        && let Some(builtin) = plan.and_then(builtin::CallPlan::deferred_selector)
                        && let Value::Name(symbol) = value
                        && let Some(name) = env.symbol_name(symbol)
                    {
                        plan = Some(builtin.evaluated(Some((symbol, name))));
                    }
                    values.push(value);
                }
                env.call(callee, &values)
            }
        }
    }
    fn residence(
        &self,
        entity: u32,
        systems: &[u32],
        window: Option<TemporalWindow>,
        env: &impl Environment,
        depth: u16,
    ) -> Result<Value, Error> {
        let entity = self.node(entity, env, depth)?;
        let systems: smallvec::SmallVec<[Sym; 4]> = systems
            .iter()
            .map(|&node| {
                let span = self
                    .word_span(node)
                    .ok_or(Error::Type("a residence needs a system name"))?;
                match env.lookup(&self.source[span.range()], NameRole::System)? {
                    Some(Value::Name(system)) => Ok(system),
                    _ => Err(Error::Unknown(self.source[span.range()].into())),
                }
            })
            .collect::<Result<_, _>>()?;
        env.residence(entity, &systems, window)
    }
}
fn bind_literals(source: &str, nodes: &mut [Node], root: u32, names: &mut crate::Names) {
    for node in &mut *nodes {
        match node {
            Node::Text(text) => {
                let value = match text {
                    TextLiteral::Source(span) => &source[span.range()],
                    TextLiteral::Decoded(value) => value,
                    TextLiteral::Bound(_) => continue,
                };
                *text = TextLiteral::Bound(names.intern(value));
            }
            Node::Name(span) if source[span.range()].starts_with('^') => {
                names.intern(&source[span.range()]);
            }
            _ => {}
        }
    }
    ProgramView {
        source,
        nodes,
        root,
    }
    .visit_name_uses(|usage| {
        if matches!(usage.ordinary(), NameUseKind::Lookup(_)) {
            names.intern(usage.text());
        }
    });
}

pub fn evaluate(text: &str, env: &impl Environment) -> Result<Value, Error> {
    if let Some(program) = env.program(text) {
        program.evaluate(env)
    } else {
        Program::compile(text)?.evaluate(env)
    }
}
// The caller proved the containing document has no lexical/bracket issues.
// A single-line contiguous token window then only needs to prove its delimiters
// stay inside that window; matching delimiter kinds and depth <=128 are inherited.
fn clean_window(text: &str, tokens: Tokens<'_, '_>, control: &impl Control) -> Result<bool, Error> {
    if tokens.is_empty() || text.contains(['\r', '\n']) {
        return Ok(false);
    }
    let mut depth = 0_i32;
    for token in tokens.iter() {
        control.checkpoint().map_err(|_| Error::Cancelled)?;
        depth += match token.text {
            "(" | "[" => 1,
            ")" | "]" => -1,
            _ => 0,
        };
        if depth < 0 {
            return Ok(false);
        }
    }
    Ok(depth == 0)
}

struct Pratt<'a, 's, 'nodes, C> {
    control: &'a C,
    tokens: Tokens<'a, 's>,
    source: &'s str,
    base: u32,
    at: usize,
    nodes: &'nodes mut Vec<Node>,
    start: usize,
    depth: u16,
}
#[derive(Clone, Copy, Debug)]
struct Cursor(usize);
impl winnow::stream::Offset for Cursor {
    fn offset_from(&self, start: &Self) -> usize {
        self.0 - start.0
    }
}
struct TokenOffsets<'a, 's> {
    tokens: Tokens<'a, 's>,
    at: usize,
}
impl<'s> Iterator for TokenOffsets<'_, 's> {
    type Item = (usize, Token<'s>);
    fn next(&mut self) -> Option<Self::Item> {
        let token = self.tokens.get(self.at)?;
        let at = self.at;
        self.at += 1;
        Some((at, token))
    }
}
impl<C> std::fmt::Debug for Pratt<'_, '_, '_, C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Expression").field("at", &self.at).finish()
    }
}
impl<C> winnow::stream::Offset<Cursor> for Pratt<'_, '_, '_, C> {
    fn offset_from(&self, start: &Cursor) -> usize {
        self.at - start.0
    }
}
impl<'a, 's, C> winnow::stream::Stream for Pratt<'a, 's, '_, C> {
    type Token = Token<'s>;
    type Slice = Tokens<'a, 's>;
    type IterOffsets = TokenOffsets<'a, 's>;
    type Checkpoint = Cursor;
    fn iter_offsets(&self) -> Self::IterOffsets {
        TokenOffsets {
            tokens: self.tokens.slice(self.at..),
            at: 0,
        }
    }
    fn eof_offset(&self) -> usize {
        self.tokens.len().saturating_sub(self.at)
    }
    fn next_token(&mut self) -> Option<Self::Token> {
        let token = self.tokens.get(self.at)?;
        self.at += 1;
        Some(token)
    }
    fn peek_token(&self) -> Option<Self::Token> {
        self.tokens.get(self.at)
    }
    fn offset_for<P>(&self, predicate: P) -> Option<usize>
    where
        P: Fn(Self::Token) -> bool,
    {
        self.tokens.slice(self.at..).iter().position(predicate)
    }
    fn offset_at(&self, tokens: usize) -> Result<usize, winnow::error::Needed> {
        if tokens <= self.eof_offset() {
            Ok(tokens)
        } else {
            Err(winnow::error::Needed::new(tokens - self.eof_offset()))
        }
    }
    fn next_slice(&mut self, offset: usize) -> Self::Slice {
        let slice = self.peek_slice(offset);
        self.at += offset;
        slice
    }
    fn peek_slice(&self, offset: usize) -> Self::Slice {
        self.tokens.slice(self.at..self.at + offset)
    }
    fn checkpoint(&self) -> Cursor {
        Cursor(self.at)
    }
    fn reset(&mut self, checkpoint: &Cursor) {
        self.at = checkpoint.0;
    }
    fn raw(&self) -> &dyn std::fmt::Debug {
        self
    }
}
impl<C> winnow::stream::StreamIsPartial for Pratt<'_, '_, '_, C> {
    type PartialState = ();
    fn complete(&mut self) {}
    fn restore_partial(&mut self, _state: ()) {}
    fn is_partial_supported() -> bool {
        false
    }
}
impl<C> winnow::error::ParserError<Pratt<'_, '_, '_, C>> for Error {
    type Inner = Self;
    fn from_input(_input: &Pratt<'_, '_, '_, C>) -> Self {
        Self::Syntax("expected an expression")
    }
    fn into_inner(self) -> Result<Self, Self> {
        Ok(self)
    }
}
impl<'s, C: Control> Pratt<'_, 's, '_, C> {
    fn node(&self, id: u32) -> &Node {
        &self.nodes[self.start + id as usize]
    }
    fn node_mut(&mut self, id: u32) -> &mut Node {
        &mut self.nodes[self.start + id as usize]
    }
    fn tokens_text(&self, span: Span) -> &str {
        &self.source[span.range()]
    }
    // Continue in this frame: every node and extent stays relative to the
    // original source, including nested calls and whitespace-separated weights.
    fn arguments(&mut self, first: u32) -> Result<u32, Error> {
        let mut args = smallvec::smallvec![Argument {
            root: first,
            span: Span {
                start: self.token(0).unwrap().span.start,
                end: self.token(self.at - 1).unwrap().span.end,
            },
        }];
        let result = (|| {
            while self.at < self.tokens.len() {
                self.control.checkpoint().map_err(|_| Error::Cancelled)?;
                if self.peek() == "," {
                    self.next();
                }
                let start = self
                    .token(self.at)
                    .filter(|token| token.text != ",")
                    .ok_or(Error::Syntax("expected an argument"))?
                    .span
                    .start;
                let root = self.expression(0)?;
                args.push(Argument {
                    root,
                    span: Span {
                        start,
                        end: self.token(self.at - 1).unwrap().span.end,
                    },
                });
            }
            Ok(())
        })();
        match result {
            Ok(()) => Ok(self.push(Node::Arguments(args))),
            Err(Error::Cancelled) => Err(Error::Cancelled),
            Err(_) if self.control.cancelled() => Err(Error::Cancelled),
            Err(error) => {
                // No partial list escapes. Keep its formation diagnostic while
                // ordinary expression users retain their earlier trailing-token error.
                self.nodes.truncate(self.start);
                self.at = self.tokens.len();
                Ok(self.push(Node::ArgumentError(Box::new(error))))
            }
        }
    }
    fn journal_amount(&mut self) -> Result<u32, Error> {
        let mut left = self.amount_term()?;
        while self.peek() == "up" {
            self.next();
            if self.next().map(|token| token.text) != Some("to") {
                return Err(Error::Syntax("write `up to` for a capped amount"));
            }
            let right = self.amount_term()?;
            left = self.push(Node::Binary(Operator::UpTo, left, right));
        }
        Ok(left)
    }
    fn amount_term(&mut self) -> Result<u32, Error> {
        let left = self.prefix()?;
        if matches!(*self.node(left), Node::Scalar(_)) && self.peek() == "of" {
            self.next();
            let right = self.prefix()?;
            Ok(self.push(Node::Binary(Operator::Mul, left, right)))
        } else {
            Ok(left)
        }
    }
    fn token(&self, at: usize) -> Option<Token<'s>> {
        let mut token = self.tokens.get(at)?;
        token.span.start -= self.base;
        token.span.end -= self.base;
        Some(token)
    }
    fn peek(&self) -> &'s str {
        self.token(self.at).map_or("", |t| t.text)
    }
    fn next(&mut self) -> Option<Token<'s>> {
        if self.control.cancelled() {
            return None;
        }
        let token = self.token(self.at)?;
        self.at += 1;
        Some(token)
    }
    fn push(&mut self, node: Node) -> u32 {
        let index = (self.nodes.len() - self.start) as u32;
        #[cfg(debug_assertions)]
        node.children(|child| debug_assert!(child < index));
        self.nodes.push(node);
        index
    }
    fn expression(&mut self, min: u8) -> Result<u32, Error> {
        self.control.checkpoint().map_err(|_| Error::Cancelled)?;
        self.depth += 1;
        if self.depth > 128 {
            return Err(Error::Depth);
        }
        let root =
            winnow::combinator::expression(|input: &mut Self| input.prefix().map_err(ErrMode::Cut))
                .postfix(|input: &mut Self| {
                    let (_, power, _) = input
                        .operator()
                        .ok_or(ErrMode::Backtrack(Error::Syntax("expected an operator")))?;
                    Ok(Postfix(i64::from(power), |input: &mut Self, left| {
                        input.fold_operator(left).map_err(ErrMode::Cut)
                    }))
                })
                .current_precedence_level(i64::from(min))
                .parse_next(self)
                .map_err(|error| error.into_inner().expect("complete token stream"))?;
        self.depth -= 1;
        Ok(root)
    }
    fn operator(&self) -> Option<(Operator, u8, u8)> {
        Some(match self.peek() {
            "or" => (Operator::Or, 1, 2),
            "and" => (Operator::And, 3, 4),
            "==" => (Operator::Eq, 5, 6),
            "!=" => (Operator::Ne, 5, 6),
            "<" => (Operator::Lt, 5, 6),
            "<=" => (Operator::Le, 5, 6),
            ">" => (Operator::Gt, 5, 6),
            ">=" => (Operator::Ge, 5, 6),
            "is" => (Operator::Is, 5, 6),
            "up" => (Operator::UpTo, 5, 6),
            "+" => (Operator::Add, 7, 8),
            "-" => (Operator::Sub, 7, 8),
            "*" | "of" => (Operator::Mul, 9, 10),
            "/" => (Operator::Div, 9, 10),
            _ => return None,
        })
    }
    fn fold_operator(&mut self, left: u32) -> Result<u32, Error> {
        let (op, _, r) = self.operator().expect("recognized operator");
        self.next();
        if matches!(op, Operator::UpTo) && self.next().map(|token| token.text) != Some("to") {
            return Err(Error::Syntax("write `up to` for a capped amount"));
        }
        let right = self.expression(r)?;
        Ok(if matches!(op, Operator::Is) {
            let mut choices = smallvec::smallvec![right];
            while self.peek() == "|" {
                self.next();
                choices.push(self.expression(r)?);
            }
            if let Node::Name(span) = *self.node(left)
                && self.tokens_text(span).ends_with(".lives")
            {
                if choices
                    .iter()
                    .any(|&node| !matches!(*self.node(node), Node::Name(_)))
                {
                    return Err(Error::Type("a residence needs a system name"));
                }
                *self.node_mut(left) = Node::Name(Span {
                    end: span.end - 6,
                    ..span
                });
                self.push(Node::Resides {
                    entity: left,
                    systems: choices,
                })
            } else {
                self.push(Node::IsAny {
                    value: left,
                    choices,
                })
            }
        } else {
            self.push(Node::Binary(op, left, right))
        })
    }
    fn prefix(&mut self) -> Result<u32, Error> {
        let mut token = self.next().ok_or(Error::Syntax("expected an expression"))?;
        // The source lexer preserves hyphenated names. In expression position,
        // a leading minus is an operator even when no whitespace follows it.
        let minus = token.text.bytes().take_while(|&byte| byte == b'-').count();
        if minus > 0 && minus < token.text.len() {
            token.text = &token.text[minus..];
            token.span.start += minus as u32;
            let value = self.atom(token)?;
            return Ok(if minus % 2 == 0 {
                value
            } else {
                self.push(Node::Unary(Operator::Neg, value))
            });
        }
        self.atom(token)
    }
    fn atom(&mut self, token: Token<'_>) -> Result<u32, Error> {
        if token.text.starts_with('^') {
            let mut span = token.span;
            while let Some(next) = self.token(self.at)
                && next.span.start == span.end
                && next.text.bytes().all(|byte| {
                    byte.is_ascii_alphanumeric()
                        || matches!(byte, b'_' | b'-' | b'/' | b'.' | b'*' | b'?')
                })
            {
                span.end = next.span.end;
                self.at += 1;
            }
            return Ok(self.push(Node::Name(span)));
        }
        if token.kind == axiom_syntax::Kind::String {
            let text = match axiom_syntax::decode_string(token.text)
                .map_err(|_| Error::Syntax("invalid text literal"))?
            {
                std::borrow::Cow::Borrowed(_) => TextLiteral::Source(Span {
                    start: token.span.start + 1,
                    end: token.span.end - 1,
                }),
                std::borrow::Cow::Owned(text) => TextLiteral::Decoded(text.into_boxed_str()),
            };
            return Ok(self.push(Node::Text(text)));
        }
        match token.text {
            "[" => {
                let name = self
                    .next()
                    .ok_or(Error::Syntax("supplied amount needs an account"))?;
                if self.next().map(|token| token.text) != Some("]") {
                    return Err(Error::Syntax("supplied amount needs a closing bracket"));
                }
                return Ok(self.push(Node::Supplied(name.span)));
            }
            "if" => {
                let condition = self.expression(0)?;
                if self.next().map(|t| t.text) != Some("then") {
                    return Err(Error::Syntax("if needs then"));
                }
                let yes = self.expression(0)?;
                if self.next().map(|t| t.text) != Some("else") {
                    return Err(Error::Syntax("if needs else"));
                }
                let no = self.expression(0)?;
                return Ok(self.push(Node::If { condition, yes, no }));
            }
            "(" => {
                let value = self.expression(0)?;
                if self.next().map(|t| t.text) != Some(")") {
                    return Err(Error::Syntax("expected )"));
                }
                return Ok(value);
            }
            "-" | "not" | "!" => {
                let op = if token.text == "-" {
                    Operator::Neg
                } else {
                    Operator::Not
                };
                let child = self.expression(if token.text == "-" { 11 } else { 5 })?;
                return Ok(self.push(Node::Unary(op, child)));
            }
            "true" => return Ok(self.push(Node::Bool(true, token.span))),
            "false" => return Ok(self.push(Node::Bool(false, token.span))),
            "empty" => return Ok(self.push(Node::Zero)),
            _ => {}
        }
        if token.text.len() == 10
            && token.text.as_bytes().get(4) == Some(&b'-')
            && let Ok(day) = token.text.parse::<Day>()
        {
            return Ok(self.push(Node::Date(day)));
        }
        if let Some(span) = CalendarSpan::parse(token.text) {
            return Ok(self.push(Node::Duration(span)));
        }
        if decimal(token.text).is_ok()
            || token
                .text
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_digit)
                && token
                    .text
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || matches!(byte, b'_' | b'.' | b'/' | b'%'))
        {
            let unit = if self
                .peek()
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_uppercase)
            {
                self.next().map(|token| token.span)
            } else {
                None
            };
            return Ok(self.push(match unit {
                Some(unit) => {
                    Node::Number(decimal(token.text).map_err(|_| Error::Arithmetic)?, unit)
                }
                None => Node::Scalar(number::parse(token.text)?),
            }));
        }
        if self.peek() == "(" || self.peek() == "[" {
            let index = self.next().map(|t| t.text) == Some("[");
            let closing = if index { "]" } else { ")" };
            let mut args = smallvec::SmallVec::new();
            while self.peek() != closing {
                if self.peek().is_empty() {
                    return Err(Error::Syntax("unclosed function arguments"));
                }
                args.push(self.expression(0)?);
                if self.peek() != "," {
                    break;
                }
                self.next();
            }
            if self.next().map(|t| t.text) != Some(closing) {
                return Err(Error::Syntax("expected closing delimiter"));
            }
            let target = if index {
                CallTarget::Indexed
            } else {
                Builtin::lookup(token.text).map_or(CallTarget::Named, CallTarget::Builtin)
            };
            if target == CallTarget::Builtin(Builtin::Open) {
                Builtin::Open.plan(None).check_arity(args.len())?;
                if !matches!(*self.node(args[0]), Node::Name(span)
                    if self.tokens_text(span).starts_with('^') && !self.tokens_text(span).contains(['*', '?']))
                {
                    return Err(Error::Type(
                        "open needs one exact source code such as ^invoice",
                    ));
                }
            }
            if let CallTarget::Builtin(builtin @ (Builtin::Peak | Builtin::Low | Builtin::Days)) =
                target
            {
                builtin.plan(None).check_arity(args.len())?;
                if !matches!(*self.node(args[1]), Node::Name(span) if TemporalWindow::parse(self.tokens_text(span)).is_some())
                {
                    return Err(Error::Type(
                        "a temporal window must be written month, year or ever",
                    ));
                }
            }
            return Ok(self.push(Node::Call {
                name: token.span,
                args,
                target,
            }));
        }
        Ok(self.push(Node::Name(token.span)))
    }
}
fn binary(op: Operator, a: Value, b: Value, env: &impl Environment) -> Result<Value, Error> {
    use Operator::*;
    a.require_known()?;
    b.require_known()?;
    let signed = |span: CalendarSpan| -> Result<CalendarSpan, Error> {
        if matches!(op, Sub) {
            Ok(CalendarSpan {
                months: span.months.checked_neg().ok_or(Error::Arithmetic)?,
                days: span.days.checked_neg().ok_or(Error::Arithmetic)?,
            })
        } else {
            Ok(span)
        }
    };
    match (op, a, b) {
        (Sub, Value::Date(later), Value::Date(earlier)) => {
            return later
                .since(earlier)
                .map(Value::Duration)
                .ok_or(Error::Arithmetic);
        }
        (Add | Sub, Value::Date(day), Value::Duration(span)) => {
            return signed(span)?
                .after(day)
                .map(Value::Date)
                .ok_or(Error::Arithmetic);
        }
        (Add, Value::Duration(span), Value::Date(day)) => {
            return span.after(day).map(Value::Date).ok_or(Error::Arithmetic);
        }
        (Add | Sub, Value::Duration(a), Value::Duration(b)) => {
            let b = signed(b)?;
            return Ok(Value::Duration(CalendarSpan {
                months: a.months.checked_add(b.months).ok_or(Error::Arithmetic)?,
                days: a.days.checked_add(b.days).ok_or(Error::Arithmetic)?,
            }));
        }
        _ => {}
    }
    let calendar_order = match (a, b) {
        (Value::Age { born, at }, Value::Duration(span)) => {
            Some(at.cmp(&span.after(born).ok_or(Error::Arithmetic)?))
        }
        (Value::Duration(span), Value::Age { born, at }) => {
            Some(span.after(born).ok_or(Error::Arithmetic)?.cmp(&at))
        }
        (Value::Date(_), Value::Date(_)) | (Value::Duration(_), Value::Duration(_)) => {
            a.stable_order(b)
        }
        _ => None,
    };
    if let Some(order) = calendar_order {
        return Ok(Value::Bool(match op {
            Eq => order.is_eq(),
            Ne => !order.is_eq(),
            Lt => order.is_lt(),
            Le => !order.is_gt(),
            Gt => order.is_gt(),
            Ge => !order.is_lt(),
            _ => return Err(Error::Type("calendar values require a comparison")),
        }));
    }
    if matches!(op, And | Or) {
        return Ok(Value::Bool(if matches!(op, And) {
            a.truth()? && b.truth()?
        } else {
            a.truth()? || b.truth()?
        }));
    }
    if matches!(op, Is) {
        return env.matches(a, b).map(Value::Bool);
    }
    if matches!(
        (op, a, b),
        (Add | Sub, Value::Empty, Value::Empty)
            | (Mul | Div, Value::Empty, Value::Scalar(_))
            | (Mul, Value::Scalar(_), Value::Empty)
    ) {
        return Ok(Value::Empty);
    }
    if matches!(op, UpTo) && (a == Value::Empty || b == Value::Empty) {
        return minimum(a, b, false, env);
    }
    let numeric_empty = |value: Value, other: Value| {
        if value == Value::Empty
            && (other.dimension().is_some() || matches!(other, Value::Empty | Value::Zero))
        {
            Value::Zero
        } else {
            value
        }
    };
    let (a, b) = (numeric_empty(a, b), numeric_empty(b, a));
    if matches!(a, Value::Zero) || matches!(b, Value::Zero) {
        if matches!((a, b), (Value::Zero, Value::Zero)) {
            return match op {
                Add | Sub | UpTo => Ok(Value::Zero),
                Eq | Le | Ge => Ok(Value::Bool(true)),
                Ne | Lt | Gt => Ok(Value::Bool(false)),
                _ => Err(Error::Type("empty needs an amount or a scalar multiplier")),
            };
        }
        if matches!(op, Mul | Div) {
            return match (op, a, b) {
                (Mul, Value::Zero, Value::Scalar(_))
                | (Mul, Value::Scalar(_), Value::Zero)
                | (Div, Value::Zero, Value::Scalar(_)) => Ok(Value::Zero),
                _ => Err(Error::Type("empty needs a scalar multiplier")),
            };
        }
        let (a, b) = neutral(a, b)?;
        return numeric(op, a, b, env);
    }
    if a.dimension().is_some() && b.dimension().is_some() {
        return numeric(op, a, b, env);
    }
    if matches!(op, Eq | Ne) {
        let identity = |value| match value {
            Value::Subject(name) => Value::Name(name),
            other => other,
        };
        let equal = identity(a) == identity(b);
        return Ok(Value::Bool(if matches!(op, Eq) { equal } else { !equal }));
    }
    Err(Error::Type("expected a number"))
}

pub(crate) fn matches(
    value: Value,
    pattern: Value,
    env: &(impl Environment + ?Sized),
) -> Result<bool, Error> {
    match (value, pattern) {
        (Value::Empty, Value::Name(_) | Value::Subject(_) | Value::Unit(_, _)) => Ok(false),
        (
            Value::Name(a) | Value::Subject(a) | Value::Unit(a, _),
            Value::Name(b) | Value::Subject(b) | Value::Unit(b, _),
        ) => Ok(env.is_a(a, b)),
        _ => Err(Error::Type(
            "`is` compares a thing with a kind or a flow with a code",
        )),
    }
}

fn neutral(a: Value, b: Value) -> Result<(Value, Value), Error> {
    let zero = |other: Value| match other {
        Value::Number(_, unit, precision) => Ok(Value::Number(Money::ZERO, unit, precision)),
        Value::Any(_, unit, precision) => Ok(Value::Any(Money::ZERO, unit, precision)),
        value @ (Value::Per(..) | Value::Rate(..)) => {
            Ok(value.with_factor(Scalar::from_integer(0)))
        }
        _ => Err(Error::Type("empty is the zero of an amount")),
    };
    Ok((
        if matches!(a, Value::Zero) {
            zero(b)?
        } else {
            a
        },
        if matches!(b, Value::Zero) {
            zero(a)?
        } else {
            b
        },
    ))
}

// A dynamic comparison uses its right operand's commodity. Retain that
// same pair for a check witness, including the one actual FX conversion.
fn comparison_values(a: Value, b: Value, env: &impl Environment) -> Result<(Value, Value), Error> {
    match (a, b) {
        (Value::Any(_, from, _), Value::Any(_, unit, precision)) if from != unit => {
            Ok((Value::Any(a.money_in(b, env)?, unit, precision), b))
        }
        _ => Ok((a, b)),
    }
}
fn numeric(op: Operator, a: Value, b: Value, env: &impl Environment) -> Result<Value, Error> {
    use Operator::*;
    let (Some(ad), Some(bd)) = (a.dimension(), b.dimension()) else {
        return Err(Error::Type("expected a numeric dimension"));
    };
    // Retain the existing neutral-zero compatibility for a concrete amount.
    match (a, b) {
        (Value::Scalar(zero), Value::Number(_, unit, precision))
            if zero.is_zero() && !matches!(op, Mul | Div) =>
        {
            return numeric(op, Value::Number(Money::ZERO, unit, precision), b, env);
        }
        (Value::Number(_, unit, precision), Value::Scalar(zero))
            if zero.is_zero() && !matches!(op, Mul | Div) =>
        {
            return numeric(op, a, Value::Number(Money::ZERO, unit, precision), env);
        }
        _ => {}
    }
    let dim = op.numeric_plan(ad, bd)?;
    if matches!(op, Eq | Ne | Lt | Le | Gt | Ge | UpTo) {
        let (a, b) = if matches!(op, UpTo) {
            (a, b)
        } else {
            comparison_values(a, b, env)?
        };
        let order = if let Some(order) = a.stable_order(b) {
            order
        } else {
            a.money_in(b, env)?.cmp(&b.money()?)
        };
        return Ok(match op {
            UpTo => {
                if order.is_gt() {
                    b
                } else {
                    a
                }
            }
            _ => Value::Bool(match op {
                Eq => order.is_eq(),
                Ne => !order.is_eq(),
                Lt => order.is_lt(),
                Le => !order.is_gt(),
                Gt => order.is_gt(),
                _ => !order.is_lt(),
            }),
        });
    }
    if let (Some(left), Some(right)) = (a.factor(), b.factor()) {
        let value = match op {
            Add => number::add(left, right),
            Sub => number::sub(left, right),
            Mul => number::mul(left, right),
            Div => number::div(left, right),
            _ => None,
        }
        .ok_or(Error::Arithmetic)?;
        return Ok(if dim == Dim::Number {
            Value::Scalar(value)
        } else if ad == dim {
            a.with_factor(value)
        } else {
            b.with_factor(value)
        });
    }
    if matches!(op, Mul | Div) {
        if let (Some(factor), amount) = (b.factor(), a) {
            let (unit, precision) = match dim {
                Dim::Of(unit) => (
                    unit,
                    a.precision(unit)
                        .or_else(|| b.precision(unit))
                        .ok_or(Error::Type("result commodity has no precision"))?,
                ),
                Dim::Any => (
                    amount.unit(),
                    amount
                        .precision(amount.unit())
                        .ok_or(Error::Type("amount has no precision"))?,
                ),
                _ => return Err(Error::Type("expected an amount dimension")),
            };
            let value = if matches!(op, Div) {
                number::divide(amount.money()?, factor, precision)
            } else {
                number::scale(amount.money()?, factor, precision)
            }
            .ok_or(Error::Arithmetic)?;
            return Ok(if dim == Dim::Any {
                Value::Any(value, unit, precision)
            } else {
                Value::Number(value, unit, precision)
            });
        }
        if matches!(op, Mul) && a.factor().is_some() {
            return numeric(op, b, a, env);
        }
        let value = number::quotient(a.money()?, b.money()?).ok_or(Error::Arithmetic)?;
        return Ok(match dim {
            Dim::Number => Value::Scalar(value),
            Dim::Per(unit, per) => Value::Per(
                value,
                unit,
                per,
                a.precision(unit)
                    .ok_or(Error::Type("amount has no precision"))?,
                b.precision(per)
                    .ok_or(Error::Type("amount has no precision"))?,
            ),
            _ => return Err(Error::Type("division has no supported dimension")),
        });
    }
    let left = a.money()?;
    let right = b.money_in(a, env)?;
    let value = match op {
        Add => left.checked_add(right),
        Sub => left.checked_sub(right),
        _ => None,
    }
    .ok_or(Error::Arithmetic)?;
    let precision = a
        .precision(a.unit())
        .ok_or(Error::Type("amount has no precision"))?;
    Ok(if dim == Dim::Any {
        Value::Any(value, a.unit(), precision)
    } else {
        Value::Number(value, a.unit(), precision)
    })
}

pub(crate) fn minimum(
    left: Value,
    right: Value,
    maximum: bool,
    env: &impl Environment,
) -> Result<Value, Error> {
    if left == Value::Empty || right == Value::Empty {
        let Value::Bool(less) = binary(Operator::Lt, left, right, env)? else {
            unreachable!()
        };
        return Ok(if less == maximum { right } else { left });
    }
    if matches!((left, right), (Value::Zero, Value::Zero)) {
        return Ok(Value::Zero);
    }
    let (left, right) = neutral(left, right)?;
    let Value::Bool(less) = binary(Operator::Lt, left, right, env)? else {
        unreachable!()
    };
    Ok(if less == maximum { right } else { left })
}

#[cfg(test)]
mod index_namespace_tests {
    use super::*;
    #[test]
    fn index_neither_claims_builtin_literals_nor_registers_tally_reads() {
        for name in ["tally", "total"] {
            let program = Program::compile(&format!("{name}[year]")).unwrap();
            let mut contextual = false;
            program.view().visit_name_uses(|use_| {
                contextual |= use_.text() == "year"
                    && matches!(
                        use_.kind,
                        NameUseKind::Value {
                            role: NameRole::Expression,
                            key: None
                        }
                    );
            });
            assert!(contextual);
            assert_eq!(program.view().tally_reads().count(), 0);
        }
        let call = Program::compile("tally(year)").unwrap();
        let mut literal = false;
        call.view().visit_name_uses(|use_| {
            literal |= use_.text() == "year" && matches!(use_.kind, NameUseKind::Lookup(_));
        });
        assert!(literal);
        assert_eq!(call.view().tally_reads().collect::<Vec<_>>(), ["year"]);
    }
}

#[cfg(test)]
mod check_tests {
    use super::*;
    use std::cell::RefCell;

    struct Reads(RefCell<Vec<String>>);
    impl Environment for Reads {
        fn lookup(&self, name: &str, _role: NameRole) -> Result<Option<Value>, Error> {
            self.0.borrow_mut().push(name.into());
            match name {
                "foreign" => return Ok(Some(Value::Any(Money::ONE, Sym(2), 2))),
                "limit" => return Ok(Some(Value::Any(Money::ONE, Sym(1), 2))),
                _ => {}
            }
            let value = match name {
                "counted" => 30,
                "cap" => 20,
                _ => return Ok(None),
            };
            Ok(Some(Value::amount(
                Quantity::new(Money::from(value), Sym(1)),
                2,
            )))
        }
        fn call(&self, callee: crate::expr::Callee<'_>, _: &[Value]) -> Result<Value, Error> {
            let name = callee.name;
            self.0.borrow_mut().push(name.into());
            if name == "value" {
                Ok(Value::Number(Money::from(2), Sym(1), 2))
            } else {
                Err(Error::Unknown(name.into()))
            }
        }
        fn symbol(&self, _: &str) -> Option<Sym> {
            None
        }
        fn is_a(&self, _: Sym, _: Sym) -> bool {
            false
        }
    }
    #[test]
    fn check_returns_the_operands_it_actually_evaluated_once() {
        let env = Reads(RefCell::new(Vec::new()));
        let result = Expression::compile("counted <= cap").check(&env).unwrap();
        assert!(!result.passes);
        let compared = result.comparison.unwrap();
        assert_eq!(compared.counted.value, Money::from(30));
        assert_eq!(compared.limit.value, Money::from(20));
        assert_eq!(&*env.0.borrow(), &["counted", "cap"]);
    }
    #[test]
    fn check_keeps_boolean_laziness_and_left_to_right_errors() {
        let env = Reads(RefCell::new(Vec::new()));
        let result = Expression::compile("1 == 2 and missing <= cap")
            .check(&env)
            .unwrap();
        assert!(!result.passes);
        assert!(result.comparison.is_none());
        assert!(env.0.borrow().is_empty());
        assert!(
            matches!(Expression::compile("missing <= cap").check(&env), Err(Error::Unknown(name)) if name.as_ref() == "missing")
        );
        assert_eq!(&*env.0.borrow(), &["missing"]);
    }
    #[test]
    fn a_dynamic_check_captures_the_same_single_conversion_as_evaluation() {
        let expression = Expression::compile("foreign <= limit");
        let env = Reads(RefCell::new(Vec::new()));
        let result = expression.check(&env).unwrap();
        assert!(!result.passes);
        let compared = result.comparison.unwrap();
        assert_eq!(compared.counted, Quantity::new(Money::from(2), Sym(1)));
        assert_eq!(compared.limit, Quantity::new(Money::ONE, Sym(1)));
        assert_eq!(&*env.0.borrow(), &["foreign", "limit", "value"]);
        env.0.borrow_mut().clear();
        assert_eq!(expression.evaluate(&env).unwrap(), Value::Bool(false));
        assert_eq!(&*env.0.borrow(), &["foreign", "limit", "value"]);
    }
}

#[cfg(test)]
mod kind_plan_tests {
    use super::*;
    use std::cell::RefCell;
    struct Reads(RefCell<Vec<String>>);
    impl Environment for Reads {
        fn lookup(&self, name: &str, role: NameRole) -> Result<Option<Value>, Error> {
            self.0.borrow_mut().push(format!("{role:?}:{name}"));
            Ok(match name {
                "in" => Some(Value::Name(Sym(1))),
                "month" => Some(Value::Name(Sym(2))),
                _ => None,
            })
        }
        fn call(&self, callee: crate::expr::Callee<'_>, args: &[Value]) -> Result<Value, Error> {
            let name = callee.name;
            self.0.borrow_mut().push(name.into());
            Ok(match name {
                "choose" => Value::Bool(true),
                "kind" => Value::Name(Sym(3)),
                "total" => args[2],
                _ => panic!("unchosen branch was evaluated"),
            })
        }
        fn symbol(&self, _: &str) -> Option<Sym> {
            None
        }
        fn is_a(&self, _: Sym, _: Sym) -> bool {
            false
        }
    }
    #[test]
    fn possible_kind_modes_share_ambiguity_and_capture_rules_without_retained_storage() {
        let mut names = crate::Names::default();
        names.intern_in(crate::Namespace::Kind, "cash");
        names.intern_in(crate::Namespace::Kind, "bank");
        names.intern_in(crate::Namespace::Purpose, "meals");
        names.intern_in(crate::Namespace::Purpose, "in");
        names.intern("gain");
        for (source, word, ambiguous, reads) in [
            ("total(selector,year,cash)", "cash", true, false),
            ("total(selector,year,accrual)", "accrual", true, true),
            ("total(selector,year,bank)", "bank", true, true),
            ("total(selector,year,policy)", "policy", false, true),
            ("total(#meals,year,cash)", "cash", false, false),
            ("total(#unknown,year,cash)", "cash", true, false),
            ("total(#in,year,bank)", "bank", false, true),
            ("total(gain,year,cash)", "cash", false, false),
            (
                "total(#meals,year,if condition then bank else bank)",
                "bank",
                false,
                true,
            ),
            (
                "total(selector,year,if condition then cash else bank)",
                "cash",
                true,
                true,
            ),
        ] {
            let program = Program::compile(source).unwrap();
            let mut found = false;
            program.view().visit_name_uses(|usage| {
                if usage.text() == word {
                    found = true;
                    assert_eq!(usage.ambiguous(&names), ambiguous);
                    assert_eq!(usage.reads_value(&names), reads);
                    assert!(
                        usage.value_kind(None).is_some(),
                        "generic callbacks stay conservative"
                    );
                }
            });
            assert!(found);
        }
        assert_eq!(
            size_of::<NameUseKind<'_>>(),
            if cfg!(target_pointer_width = "64") {
                24
            } else {
                12
            }
        );
        #[cfg(target_pointer_width = "64")]
        {
            assert_eq!(size_of::<NameUse<'_, '_>>(), 40);
            assert_eq!(size_of::<Fact>(), 12);
        }
        assert_eq!(size_of::<crate::InputBinding>(), 12);
        assert_eq!(size_of::<builtin::CallPlan>(), 2);
    }
    #[test]
    fn conditional_kind_arguments_evaluate_each_selected_operand_once() {
        let program =
            Program::compile("total(in, month, if choose() then kind() else missing())").unwrap();
        let reads = Reads(RefCell::new(Vec::new()));
        assert_eq!(program.evaluate(&reads), Ok(Value::Name(Sym(3))));
        assert_eq!(
            &*reads.0.borrow(),
            &[
                "Expression:in",
                "Expression:month",
                "choose",
                "kind",
                "total"
            ]
        );
        let program =
            Program::compile("total(in, month, if condition then cash else selected)").unwrap();
        let mut roles = Vec::new();
        program.view().visit_name_uses(|usage| {
            if let NameUseKind::Value { role, .. } = usage.kind {
                roles.push((usage.text().to_owned(), role));
            }
        });
        assert_eq!(
            roles,
            [
                ("condition".into(), NameRole::Expression),
                ("cash".into(), NameRole::Kind),
                ("selected".into(), NameRole::Kind)
            ]
        );
    }
}

#[cfg(test)]
mod source_tokens_tests;

#[cfg(test)]
mod call_target_tests;

#[cfg(test)]
mod text_literal_tests;

#[cfg(test)]
mod stream_tests {
    use super::*;
    use winnow::stream::{Offset, Stream, StreamIsPartial};

    #[test]
    fn token_stream_offsets_slices_and_eof_share_one_bounded_cursor() {
        let doc = Document::parse("skip α + 2");
        let tokens = doc.tokens().slice(1..);
        let mut nodes = Vec::new();
        let mut input = Pratt {
            control: &Never,
            tokens,
            source: "α + 2",
            base: tokens.at(0).span.start,
            at: 0,
            nodes: &mut nodes,
            start: 0,
            depth: 0,
        };
        let start = input.checkpoint();
        assert_eq!(input.eof_offset(), 3);
        assert_eq!(
            input
                .iter_offsets()
                .map(|(at, t)| (at, t.text))
                .collect::<Vec<_>>(),
            [(0, "α"), (1, "+"), (2, "2")]
        );
        assert_eq!(input.offset_for(|t| t.text == "+"), Some(1));
        assert_eq!(input.offset_at(3), Ok(3));
        assert!(input.offset_at(4).is_err());
        assert_eq!(
            input
                .peek_slice(2)
                .iter()
                .map(|t| t.text)
                .collect::<Vec<_>>(),
            ["α", "+"]
        );
        assert_eq!(input.next_slice(1).at(0).span, tokens.at(0).span);
        assert_eq!(input.peek_token().unwrap().span, tokens.at(1).span);
        assert_eq!(input.offset_from(&start), 1);
        let middle = input.checkpoint();
        assert_eq!(middle.offset_from(&start), 1);
        assert_eq!(input.next_token().unwrap().text, "+");
        assert_eq!(input.next().unwrap().text, "2");
        for _ in 0..3 {
            assert!(input.next().is_none());
            assert!(input.next_token().is_none());
            assert!(input.peek_token().is_none());
            assert_eq!(input.eof_offset(), 0);
            assert_eq!(input.iter_offsets().count(), 0);
            assert_eq!(input.offset_for(|_| true), None);
            assert_eq!(input.peek_slice(0).len(), 0);
            assert_eq!(input.next_slice(0).len(), 0);
            assert_eq!(input.offset_from(&start), 3);
        }
        input.reset(&middle);
        assert_eq!(input.eof_offset(), 2);
        assert_eq!(
            input
                .next_slice(2)
                .iter()
                .map(|t| t.text)
                .collect::<Vec<_>>(),
            ["+", "2"]
        );
        input.reset(&start);
        assert_eq!(input.next().unwrap().span.start, 0);
        assert!(!Pratt::<Never>::is_partial_supported());
    }
}
