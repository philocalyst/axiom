//! Compile once into a flat arena. Evaluation allocates no syntax, strings, or
//! expression nodes, and boolean operators short circuit before their RHS.
use crate::{
    model::Sym,
    scalar::{Day, Money, Span as CalendarSpan, decimal},
};
use axiom_syntax::{Document, Span, Token, Tokens};
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    Number(Money, Sym),
    Bool(bool),
    Name(Sym),
    Date(Day),
    Duration(CalendarSpan),
    Age { born: Day, at: Day },
    Schedule { parameter: Sym, row: u32 },
    Empty,
}
impl Value {
    pub fn number(self) -> Result<Money, Error> {
        if let Self::Number(n, _) = self {
            Ok(n)
        } else {
            Err(Error::Type("expected a number"))
        }
    }
    pub fn truth(self) -> Result<bool, Error> {
        if let Self::Bool(b) = self {
            Ok(b)
        } else {
            Err(Error::Type("expected a condition"))
        }
    }
    pub fn unit(self) -> Sym {
        if let Self::Number(_, u) = self {
            u
        } else {
            Sym(0)
        }
    }
}
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Syntax(&'static str),
    #[error("{0}")]
    Type(&'static str),
    #[error("unknown value `{0}`")]
    Unknown(String),
    #[error("arithmetic overflow or division by zero")]
    Arithmetic,
    #[error("expression exceeds the nesting limit")]
    Depth,
}
pub trait Environment {
    fn name(&self, text: &str) -> Result<Value, Error>;
    fn call(&self, name: &str, args: &[Value]) -> Result<Value, Error>;
    fn index(&self, name: &str, args: &[Value]) -> Result<Value, Error> {
        self.call(name, args)
    }
    fn symbol(&self, text: &str) -> Option<Sym>;
    fn is_a(&self, name: Sym, kind: Sym) -> bool;
    fn supplied(&self, _account: Sym) -> Result<Value, Error> {
        Err(Error::Type("supplied amounts need a contract occurrence"))
    }
    fn program(&self, _text: &str) -> Option<&Program> {
        None
    }
    fn literal_argument(&self, _function: &str, _index: usize, _name: &str) -> Option<Value> {
        None
    }
    fn enter(&self) -> Result<(), Error> {
        Ok(())
    }
    fn leave(&self) {}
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
enum Node {
    Number(Money, Option<Span>),
    Bool(bool),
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
    Name(Span),
    Supplied(Span),
    Unary(Operator, u32),
    Binary(Operator, u32, u32),
    Call {
        name: Span,
        args: smallvec::SmallVec<[u32; 4]>,
        index: bool,
    },
}
#[derive(Clone, Debug)]
pub struct Program {
    source: Box<str>,
    nodes: Vec<Node>,
    root: u32,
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
    pub(crate) fn compile(text: &str) -> Self {
        match Program::compile(text) {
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
}
impl Program {
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        self.nodes.iter().filter_map(|node| match node {
            Node::Name(span) | Node::Supplied(span) => Some(&self.source[span.range()]),
            _ => None,
        })
    }
    pub(crate) fn tally_reads(&self) -> impl Iterator<Item = &str> {
        self.nodes.iter().filter_map(|node| {
            let Node::Call { name, args, .. } = node else {
                return None;
            };
            if &self.source[name.range()] != "tally" {
                return None;
            }
            let Node::Name(line) = self.nodes[*args.first()? as usize] else {
                return None;
            };
            Some(&self.source[line.range()])
        })
    }
    pub fn compile(text: &str) -> Result<Self, Error> {
        let doc = Document::parse(text);
        if !doc.issues.is_empty() {
            return Err(Error::Syntax("malformed expression"));
        }
        let mut parser = Pratt {
            tokens: doc.tokens(),
            at: 0,
            nodes: Vec::new(),
            depth: 0,
        };
        let root = parser.expression(0)?;
        if parser.at != parser.tokens.len() {
            return Err(Error::Syntax("unexpected token after expression"));
        }
        Ok(Self {
            source: text.into(),
            nodes: parser.nodes,
            root,
        })
    }
    pub fn evaluate(&self, env: &impl Environment) -> Result<Value, Error> {
        env.enter()?;
        let value = self.node(self.root, env, 0);
        env.leave();
        value
    }
    fn node(&self, index: u32, env: &impl Environment, depth: u16) -> Result<Value, Error> {
        if depth > 128 {
            return Err(Error::Depth);
        }
        let text = |s: Span| &self.source[s.range()];
        match &self.nodes[index as usize] {
            Node::Number(n, unit) => Ok(Value::Number(
                *n,
                unit.map(|s| {
                    env.symbol(text(s))
                        .ok_or_else(|| Error::Unknown(text(s).into()))
                })
                .transpose()?
                .unwrap_or(Sym(0)),
            )),
            Node::Bool(b) => Ok(Value::Bool(*b)),
            Node::Date(day) => Ok(Value::Date(*day)),
            Node::Duration(span) => Ok(Value::Duration(*span)),
            Node::If { condition, yes, no } => {
                let branch = if self.node(*condition, env, depth + 1)?.truth()? {
                    yes
                } else {
                    no
                };
                self.node(*branch, env, depth + 1)
            }
            Node::IsAny { value, choices } => {
                let value = self.node(*value, env, depth + 1)?;
                for &choice in choices {
                    if binary(Operator::Is, value, self.node(choice, env, depth + 1)?, env)?
                        .truth()?
                    {
                        return Ok(Value::Bool(true));
                    }
                }
                Ok(Value::Bool(false))
            }
            Node::Name(s) => env.name(text(*s)),
            Node::Supplied(span) => {
                let name = env
                    .symbol(text(*span))
                    .ok_or_else(|| Error::Unknown(text(*span).into()))?;
                env.supplied(name)
            }
            Node::Unary(op, child) => {
                let value = self.node(*child, env, depth + 1)?;
                match op {
                    Operator::Neg => Ok(Value::Number(-value.number()?, value.unit())),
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
            Node::Call { name, args, index } => {
                let function = text(*name);
                let values: smallvec::SmallVec<[Value; 4]> = args
                    .iter()
                    .enumerate()
                    .map(|(index, &a)| {
                        if let Node::Name(span) = self.nodes[a as usize]
                            && let Some(value) = env.literal_argument(function, index, text(span))
                        {
                            return Ok(value);
                        }
                        self.node(a, env, depth + 1)
                    })
                    .collect::<Result<_, _>>()?;
                if *index {
                    env.index(text(*name), &values)
                } else {
                    env.call(text(*name), &values)
                }
            }
        }
    }
}
pub fn evaluate(text: &str, env: &impl Environment) -> Result<Value, Error> {
    if let Some(program) = env.program(text) {
        program.evaluate(env)
    } else {
        Program::compile(text)?.evaluate(env)
    }
}
struct Pratt<'a, 's> {
    tokens: Tokens<'a, 's>,
    at: usize,
    nodes: Vec<Node>,
    depth: u16,
}
impl<'s> Pratt<'_, 's> {
    fn peek(&self) -> &'s str {
        self.tokens.get(self.at).map_or("", |t| t.text)
    }
    fn next(&mut self) -> Option<Token<'s>> {
        let token = self.tokens.get(self.at);
        self.at += 1;
        token
    }
    fn push(&mut self, node: Node) -> u32 {
        let index = self.nodes.len() as u32;
        self.nodes.push(node);
        index
    }
    fn expression(&mut self, min: u8) -> Result<u32, Error> {
        self.depth += 1;
        if self.depth > 128 {
            return Err(Error::Depth);
        }
        let mut left = self.prefix()?;
        loop {
            let (op, l, r) = match self.peek() {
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
                _ => break,
            };
            if l < min {
                break;
            }
            self.next();
            if matches!(op, Operator::UpTo) && self.next().map(|token| token.text) != Some("to") {
                return Err(Error::Syntax("write `up to` for a capped amount"));
            }
            let right = self.expression(r)?;
            left = if matches!(op, Operator::Is) {
                let mut choices = smallvec::smallvec![right];
                while self.peek() == "|" {
                    self.next();
                    choices.push(self.expression(r)?);
                }
                self.push(Node::IsAny {
                    value: left,
                    choices,
                })
            } else {
                self.push(Node::Binary(op, left, right))
            };
        }
        self.depth -= 1;
        Ok(left)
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
            "true" => return Ok(self.push(Node::Bool(true))),
            "false" => return Ok(self.push(Node::Bool(false))),
            "empty" => return Ok(self.push(Node::Number(Money::ZERO, None))),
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
        if let Ok(value) = decimal(token.text) {
            let unit = if self
                .peek()
                .as_bytes()
                .first()
                .is_some_and(u8::is_ascii_uppercase)
            {
                self.next().map(|t| t.span)
            } else {
                None
            };
            return Ok(self.push(Node::Number(value, unit)));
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
            return Ok(self.push(Node::Call {
                name: token.span,
                args,
                index,
            }));
        }
        Ok(self.push(Node::Name(token.span)))
    }
}
fn binary(op: Operator, a: Value, b: Value, env: &impl Environment) -> Result<Value, Error> {
    use Operator::*;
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
        (Value::Date(a), Value::Date(b)) => Some(a.cmp(&b)),
        (Value::Duration(a), Value::Duration(b)) => {
            Some((a.months, a.days).cmp(&(b.months, b.days)))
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
        return match (a, b) {
            (Value::Name(a), Value::Name(b)) => Ok(Value::Bool(env.is_a(a, b))),
            _ => Err(Error::Type("`is` compares a thing with a kind")),
        };
    }
    if matches!(op, Eq | Ne) {
        if a.unit() != b.unit() && a.unit() != Sym(0) && b.unit() != Sym(0) {
            return Err(Error::Type("cannot compare different units"));
        }
        let eq = match (a, b) {
            (Value::Number(a, _), Value::Number(b, _)) => a == b,
            _ => a == b,
        };
        return Ok(Value::Bool(if matches!(op, Eq) { eq } else { !eq }));
    }
    let (left, right) = (a.number()?, b.number()?);
    let (au, bu) = (a.unit(), b.unit());
    let unit = match op {
        Mul => {
            if au == Sym(0) {
                bu
            } else if bu == Sym(0) {
                au
            } else {
                return Err(Error::Type(
                    "multiplication needs a scalar or a declared rate",
                ));
            }
        }
        Div => {
            if bu == Sym(0) {
                au
            } else if au == bu {
                Sym(0)
            } else {
                return Err(Error::Type("division needs matching units"));
            }
        }
        _ => {
            if au != bu && !(left.is_zero() && au == Sym(0) || right.is_zero() && bu == Sym(0)) {
                return Err(Error::Type("units differ; convert explicitly"));
            }
            if au == Sym(0) { bu } else { au }
        }
    };
    let n = match op {
        Add => left.checked_add(right),
        Sub => left.checked_sub(right),
        Mul => left.checked_mul(right),
        Div => left.checked_div(right),
        UpTo => Some(left.min(right)),
        Lt => return Ok(Value::Bool(left < right)),
        Le => return Ok(Value::Bool(left <= right)),
        Gt => return Ok(Value::Bool(left > right)),
        Ge => return Ok(Value::Bool(left >= right)),
        _ => return Err(Error::Syntax("unknown operator")),
    }
    .ok_or(Error::Arithmetic)?;
    Ok(Value::Number(n, unit))
}
