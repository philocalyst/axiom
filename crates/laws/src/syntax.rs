//! Expressions as written: tokens become a tree, with no meaning yet.
//!
//! The lexer of `axiom_syntax` already reads a name with its dashes and dots whole (`short-term-gains`,
//! `owner.age`), a span as a word (`59y6m`), a percent as a number (`3.8%`), and leaves operators as marks. So the
//! grammar here is small: a precedence climb over those tokens. A binary minus needs spaces around it, because
//! `short-loss-used` is one name; that is the language's rule, not this parser's.
//!
//! What a name means (a variable, a tally, a place, a unit) is decided later, in `lower`, where the book is known.

use std::collections::HashSet;

use axiom_syntax::{Code, Diagnostic, Document, Kind, Span, Token, Vocabulary};

use crate::words::Keyword;

/// An expression with the source it was written in.
#[derive(Clone, Debug)]
pub(crate) struct Expr {
    pub span: Span,
    pub kind: ExprKind,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug)]
pub(crate) enum ExprKind {
    /// `3.8%`, `4`, `250_000`.
    Number(String),
    /// `250_000 USD`: a number and the unit written after it.
    Quantity(String, String),
    /// A name, possibly dotted (`owner.age`), or a span (`59y6m`).
    Word(String),
    /// `2025-04-15`.
    Date(String),
    /// `#education`.
    Purpose(String),
    /// `^invoice-12`.
    Code(String),
    /// `"401(k) deferrals over the yearly limit"`.
    Text(String),
    Call(String, Vec<Expr>),
    Index(String, Vec<Expr>),
    Neg(Box<Expr>),
    Not(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// `X is A | B`.
    Is(Box<Expr>, Vec<Expr>),
    If(Box<Expr>, Box<Expr>, Box<Expr>),
    /// `let kept = tally(x) in min(kept, 5 USD) + kept`: a value named for the expression after `in`, figured once.
    Let(String, Box<Expr>, Box<Expr>),
}

pub(crate) type Parsed<T> = Result<T, Diagnostic>;

/// A cursor over the tokens of one line.
pub(crate) struct Cursor<'d, 's> {
    pub doc: &'d Document<'s>,
    pub file: u32,
    tokens: &'d [Token],
    pub pos: usize,
    units: &'d HashSet<String>,
    /// The lexer takes a comma that follows digits into the number (`4, 15` reads `4,` then `15`): this notes it.
    comma: bool,
}

impl<'d, 's> Cursor<'d, 's> {
    pub fn new(doc: &'d Document<'s>, file: u32, tokens: &'d [Token], units: &'d HashSet<String>) -> Cursor<'d, 's> {
        Cursor { doc, file, tokens, pos: 0, units, comma: false }
    }

    pub fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    pub fn done(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    pub fn bump(&mut self) -> Option<Token> {
        let t = self.peek();
        self.pos += 1;
        t
    }

    pub fn text(&self, t: Token) -> &'s str {
        self.doc.text(t.span)
    }

    /// The next token's text, if it is a word.
    pub fn word(&self) -> Option<&'s str> {
        self.peek().filter(|t| t.kind == Kind::Word).map(|t| self.text(t))
    }

    pub fn is(&self, keyword: Keyword) -> bool {
        self.word() == Some(keyword.word())
    }

    pub fn eat(&mut self, keyword: Keyword) -> bool {
        let found = self.is(keyword);
        if found {
            self.pos += 1;
        }
        found
    }

    pub fn is_mark(&self, mark: &str) -> bool {
        self.peek().is_some_and(|t| t.kind == Kind::Mark && self.text(t) == mark)
    }

    pub fn eat_mark(&mut self, mark: &str) -> bool {
        let found = self.is_mark(mark);
        if found {
            self.pos += 1;
        }
        found
    }

    /// The span from the token at `start` to the last one read.
    pub fn since(&self, start: usize) -> Span {
        let first = self.tokens.get(start).map_or(0, |t| t.span.start);
        let last = self.tokens.get(self.pos.saturating_sub(1)).map_or(first, |t| t.span.end);
        Span { start: first, end: last.max(first) }
    }

    /// The span of the token about to be read, or of the last one when the line has ended.
    pub fn here(&self) -> Span {
        self.peek().or_else(|| self.tokens.last().copied()).map_or(Span::default(), |t| t.span)
    }

    pub fn error(&self, message: impl Into<String>, label: impl Into<String>) -> Diagnostic {
        Diagnostic::error(Code::Syntax, message).at(self.file, self.here(), label)
    }

    pub fn expect(&mut self, keyword: Keyword, why: &str) -> Parsed<()> {
        if self.eat(keyword) {
            Ok(())
        } else {
            Err(self.error(format!("expected `{}`", keyword.word()), why.to_owned()))
        }
    }

    pub fn expect_mark(&mut self, mark: &str, why: &str) -> Parsed<()> {
        if self.eat_mark(mark) {
            Ok(())
        } else {
            Err(self.error(format!("expected `{mark}`"), why.to_owned()))
        }
    }

    /// A name: a word that is not one of the keywords that end an expression.
    pub fn name(&mut self, what: &str) -> Parsed<(String, Span)> {
        match self.peek() {
            Some(t) if t.kind == Kind::Word => {
                self.pos += 1;
                Ok((self.text(t).to_owned(), t.span))
            }
            _ => Err(self.error(format!("expected {what}"), "a name goes here")),
        }
    }

    /// An optional trailing message: `"401(k) deferrals over the yearly limit"`, quotes removed.
    pub fn message(&mut self) -> Option<String> {
        let t = self.peek().filter(|t| t.kind == Kind::Text)?;
        self.pos += 1;
        Some(self.text(t).trim_matches('"').to_owned())
    }

    /// The expression at the cursor, up to the first token that cannot continue it.
    pub fn expr(&mut self) -> Parsed<Expr> {
        self.climb(0)
    }

    /// Precedence climbing. Levels: `or` 1, `and` 2, `not` takes a level-4 operand, comparison and `is` 4, `+ -` 5,
    /// `* /` 6, unary minus takes a level-7 operand.
    fn climb(&mut self, floor: u8) -> Parsed<Expr> {
        let start = self.pos;
        let mut lhs = self.prefix()?;
        while let Some(t) = self.peek() {
            let text = self.text(t);
            let word = if t.kind == Kind::Word { Keyword::of(text) } else { None };
            let (level, op): (u8, Option<Op>) = match (t.kind, word, text) {
                (Kind::Word, Some(Keyword::Or), _) => (1, None),
                (Kind::Word, Some(Keyword::And), _) => (2, None),
                (Kind::Word, Some(Keyword::Is), _) => (4, None),
                (Kind::Mark, _, "==") => (4, Some(Op::Eq)),
                (Kind::Mark, _, "!=") => (4, Some(Op::Ne)),
                (Kind::Mark, _, "<") => (4, Some(Op::Lt)),
                (Kind::Mark, _, "<=") => (4, Some(Op::Le)),
                (Kind::Mark, _, ">") => (4, Some(Op::Gt)),
                (Kind::Mark, _, ">=") => (4, Some(Op::Ge)),
                (Kind::Mark, _, "+") => (5, Some(Op::Add)),
                (Kind::Mark, _, "-") => (5, Some(Op::Sub)),
                (Kind::Mark, _, "*") => (6, Some(Op::Mul)),
                (Kind::Mark, _, "/") => (6, Some(Op::Div)),
                _ => break,
            };
            if level < floor {
                break;
            }
            self.pos += 1;
            let kind = match (word, op) {
                (Some(Keyword::Or), _) => ExprKind::Or(Box::new(lhs), Box::new(self.climb(level + 1)?)),
                (Some(Keyword::And), _) => ExprKind::And(Box::new(lhs), Box::new(self.climb(level + 1)?)),
                (Some(Keyword::Is), _) => ExprKind::Is(Box::new(lhs), self.alternatives()?),
                (_, Some(op)) => ExprKind::Binary(op, Box::new(lhs), Box::new(self.climb(level + 1)?)),
                _ => unreachable!("every level above names its operator"),
            };
            lhs = Expr { span: self.since(start), kind };
        }
        Ok(lhs)
    }

    /// What follows `is`: names, purposes or codes separated by `|`.
    pub fn alternatives(&mut self) -> Parsed<Vec<Expr>> {
        let mut found = Vec::new();
        loop {
            let start = self.pos;
            let t = self.peek().ok_or_else(|| self.error("expected a kind, purpose, code or name after `is`", "nothing here"))?;
            let kind = match t.kind {
                Kind::Word => ExprKind::Word(self.text(t).to_owned()),
                Kind::Purpose => ExprKind::Purpose(self.text(t).to_owned()),
                Kind::Code => ExprKind::Code(self.text(t).to_owned()),
                _ => return Err(self.error("expected a kind, purpose, code or name after `is`", "not a name")),
            };
            self.pos += 1;
            found.push(Expr { span: self.since(start), kind });
            if !self.eat_mark("|") {
                return Ok(found);
            }
        }
    }

    fn prefix(&mut self) -> Parsed<Expr> {
        let start = self.pos;
        let Some(t) = self.peek() else {
            return Err(self.error("expected an expression", "the line ends here"));
        };
        let text = self.text(t);
        match (t.kind, Keyword::of(text), text) {
            (Kind::Word, Some(Keyword::Not), _) => {
                self.pos += 1;
                let inner = self.climb(4)?;
                Ok(Expr { span: self.since(start), kind: ExprKind::Not(Box::new(inner)) })
            }
            (Kind::Mark, _, "-") => {
                self.pos += 1;
                let inner = self.climb(7)?;
                Ok(Expr { span: self.since(start), kind: ExprKind::Neg(Box::new(inner)) })
            }
            (Kind::Word, Some(Keyword::If), _) => {
                self.pos += 1;
                let cond = self.expr()?;
                self.expect(Keyword::Then, "an `if` needs `then`")?;
                let then = self.expr()?;
                self.expect(Keyword::Else, "an `if` needs `else`")?;
                let otherwise = self.expr()?;
                Ok(Expr { span: self.since(start), kind: ExprKind::If(Box::new(cond), Box::new(then), Box::new(otherwise)) })
            }
            (Kind::Word, Some(Keyword::Let), _) => {
                self.pos += 1;
                let (name, _) = self.name("a name to bind")?;
                self.expect_mark("=", "`let NAME = EXPRESSION in EXPRESSION`")?;
                let value = self.expr()?;
                self.expect(Keyword::In, "a `let` needs `in`")?;
                let body = self.expr()?;
                Ok(Expr { span: self.since(start), kind: ExprKind::Let(name, Box::new(value), Box::new(body)) })
            }
            (Kind::Mark, _, "(") => {
                self.pos += 1;
                let inner = self.expr()?;
                self.expect_mark(")", "this parenthesis is never closed")?;
                Ok(Expr { span: self.since(start), kind: inner.kind })
            }
            (Kind::Number, _, _) => {
                self.pos += 1;
                let text = match text.strip_suffix(',') {
                    Some(bare) => {
                        self.comma = true;
                        bare
                    }
                    None => text,
                };
                let unit = self.word().filter(|w| self.units.contains(*w) && !self.comma);
                let kind = match unit {
                    Some(unit) => {
                        self.pos += 1;
                        ExprKind::Quantity(text.to_owned(), unit.to_owned())
                    }
                    None => ExprKind::Number(text.to_owned()),
                };
                Ok(Expr { span: self.since(start), kind })
            }
            (Kind::Purpose, _, _) => {
                self.pos += 1;
                Ok(Expr { span: self.since(start), kind: ExprKind::Purpose(text.to_owned()) })
            }
            (Kind::Date, _, _) => {
                self.pos += 1;
                Ok(Expr { span: self.since(start), kind: ExprKind::Date(text.to_owned()) })
            }
            (Kind::Text, _, _) => {
                self.pos += 1;
                Ok(Expr { span: self.since(start), kind: ExprKind::Text(text.trim_matches('"').to_owned()) })
            }
            (Kind::Word, _, _) => {
                self.pos += 1;
                if self.is_mark("(") {
                    let args = self.arguments("(", ")")?;
                    return Ok(Expr { span: self.since(start), kind: ExprKind::Call(text.to_owned(), args) });
                }
                if self.is_mark("[") {
                    let args = self.arguments("[", "]")?;
                    return Ok(Expr { span: self.since(start), kind: ExprKind::Index(text.to_owned(), args) });
                }
                Ok(Expr { span: self.since(start), kind: ExprKind::Word(text.to_owned()) })
            }
            _ => Err(self.error(format!("expected an expression, found `{text}`"), "not the start of an expression")),
        }
    }

    fn arguments(&mut self, open: &str, close: &str) -> Parsed<Vec<Expr>> {
        self.expect_mark(open, "arguments start here")?;
        let mut args = Vec::new();
        if self.eat_mark(close) {
            return Ok(args);
        }
        loop {
            args.push(self.expr()?);
            if self.eat_mark(",") || std::mem::take(&mut self.comma) {
                continue;
            }
            self.expect_mark(close, "the arguments are never closed")?;
            return Ok(args);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Parsed<Expr> {
        let doc = Document::parse(text);
        let units: HashSet<String> = ["USD", "VTI"].iter().map(|s| s.to_string()).collect();
        let tokens = doc.tokens(&doc.lines[0]).to_vec();
        let mut cursor = Cursor::new(&doc, 0, &tokens, &units);
        let e = cursor.expr()?;
        assert!(cursor.done(), "left over: {:?}", cursor.peek());
        Ok(e)
    }

    fn show(e: &Expr) -> String {
        match &e.kind {
            ExprKind::Number(n) => n.clone(),
            ExprKind::Quantity(n, u) => format!("{n} {u}"),
            ExprKind::Word(w) | ExprKind::Purpose(w) | ExprKind::Code(w) | ExprKind::Date(w) => w.clone(),
            ExprKind::Text(t) => format!("{t:?}"),
            ExprKind::Call(f, a) => format!("{f}({})", a.iter().map(show).collect::<Vec<_>>().join(", ")),
            ExprKind::Index(f, a) => format!("{f}[{}]", a.iter().map(show).collect::<Vec<_>>().join(", ")),
            ExprKind::Neg(a) => format!("(- {})", show(a)),
            ExprKind::Not(a) => format!("(not {})", show(a)),
            ExprKind::Binary(op, a, b) => format!("({op:?} {} {})", show(a), show(b)),
            ExprKind::And(a, b) => format!("(and {} {})", show(a), show(b)),
            ExprKind::Or(a, b) => format!("(or {} {})", show(a), show(b)),
            ExprKind::Is(a, alts) => format!("(is {} {})", show(a), alts.iter().map(show).collect::<Vec<_>>().join("|")),
            ExprKind::If(c, a, b) => format!("(if {} {} {})", show(c), show(a), show(b)),
            ExprKind::Let(name, value, body) => format!("(let {name} {} {})", show(value), show(body)),
        }
    }

    #[test]
    fn precedence_follows_the_language() {
        let s = |t: &str| show(&parse(t).unwrap());
        assert_eq!(s("a + b * c"), "(Add a (Mul b c))");
        assert_eq!(s("short-loss - short-used"), "(Sub short-loss short-used)");
        assert_eq!(s("-amount"), "(- amount)");
        assert_eq!(s("not from is a | b and x"), "(and (not (is from a|b)) x)");
        assert_eq!(s("purpose is #a or to is c"), "(or (is purpose #a) (is to c))");
        assert_eq!(s("250_000 USD"), "250_000 USD");
        assert_eq!(s("min(a, b - 1)"), "min(a, (Sub b 1))");
        assert_eq!(s("limit[year, self.coverage]"), "limit[year, self.coverage]");
        assert_eq!(s("if a > 1 then 2 else 3 + 4"), "(if (Gt a 1) 2 (Add 3 4))");
        assert_eq!(s("-(short + long)"), "(- (Add short long))");
        assert_eq!(s("owner.age >= 59y6m"), "(Ge owner.age 59y6m)");
        assert_eq!(s("date >= 2025-04-15"), "(Ge date 2025-04-15)");
    }

    #[test]
    fn errors_name_what_was_expected() {
        let e = parse("a +").unwrap_err();
        assert!(e.message.contains("expected an expression"), "{}", e.message);
        let e = parse("min(a, b").unwrap_err();
        assert!(e.message.contains("expected `)`"), "{}", e.message);
    }
}
