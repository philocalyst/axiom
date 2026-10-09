//! Declarations and the other block items: `account`, `entity`, `asset`,
//! `purpose`, `commodity`, `kind`, `budget`, `code` and `param`. (The sources
//! that feed a book, `sync`, `format` and `pattern`, are in `source`.)
//!
//! A declaration keeps its good lines when one line is bad: dropping it would
//! turn every later use of what it declares into an error of its own.

use axiom_core::{Diagnostic, Loc};

use crate::ast::*;
use crate::lex::{Punct, Tok};
use crate::lines::Line;
use crate::parser::{Parse, Parser, Scope};

/// What a declaration's lines have said so far.
#[derive(Default)]
struct Found<'s> {
    budget: Option<(Ref<Allowance<'s>>, Loc)>,
}

impl<'s> Parser<'s> {
    /// `entity NAME[, NAME…] [: KIND] [#PURPOSE]`, `asset`,
    /// `purpose`, `commodity SYMBOL [: KIND]` or `kind NAME [: PARENT]`, with its
    /// indented properties, `also` lines, `known-as` lines and nested laws.
    /// Several entities on a line are one declaration each, all sharing what is
    /// written under them.
    pub fn decl(&mut self, line: &mut Line<'s>, what: DeclKind) -> Parse<()> {
        let mut names = vec![match what {
            DeclKind::Commodity => self.unit("expected-commodity", "a commodity symbol such as `USD`")?,
            _ => self.name_like("expected-name", "a name")?,
        }];
        while what == DeclKind::Entity && self.eat(Punct::Comma).is_some() {
            names.push(self.name_like("expected-name", "another entity name")?);
        }
        let kind = self.eat(Punct::Colon).and_then(|_| self.name_like("expected-kind", "a kind after `:`").ok());
        let at = None;
        let purpose = match (what, self.tok()) {
            (DeclKind::Entity, Tok::Purpose(purpose)) => Some(self.bump_as(purpose)),
            _ => None,
        };
        let header = self.keep_header(line);
        let (props, slots, laws, alsos, patterns) =
            (self.mark::<Prop>(), self.mark::<Has>(), self.mark::<Law>(), self.mark::<Also>(), self.mark::<Pattern>());
        let mut found = Found::default();
        let mut body_indent = None;
        let _ = self.children(line, |parser, child| {
            body_indent.get_or_insert(child.indent);
            if what == DeclKind::Entity && parser.position_header() {
                if names.len() > 1 {
                    let loc = parser.line_loc(child);
                    parser.fail(
                        Diagnostic::error("grouped-entity-position", "a nested position needs one owning entity")
                            .label(loc, "this position would be shared by multiple entities")
                            .help("declare each entity on its own line before nesting positions under it"),
                    )
                } else {
                    parser.position(child, names[0])
                }
            } else {
                parser.decl_line(child, what, &mut found)
            }
        });
        let props = self.direct_children(self.since(props), body_indent, |prop: &Prop<'s>| prop.loc);
        let slots = self.direct_children(self.since(slots), body_indent, |slot: &Has<'s>| slot.loc);
        let laws = self.direct_children(self.since(laws), body_indent, |law: &Law<'s>| law.loc);
        let alsos = self.direct_children(self.since(alsos), body_indent, |also: &Also<'s>| also.loc);
        let known_as = self.direct_children(self.since(patterns), body_indent, |pattern: &Pattern<'s>| pattern.loc);
        let budget = found.budget.map(|(allowance, _)| allowance);
        for name in names {
            let decl =
                Decl { what, name, kind, at, schedule: None, purpose, budget, known_as, alsos, props, slots, laws };
            self.emit(&header, decl, ItemKind::Decl);
        }
        Ok(())
    }

    /// A nested line with `: KIND` or a slash is a position held by this entity.
    fn position_header(&self) -> bool {
        matches!(self.tok(), Tok::Name(_))
            && (self.src[self.peek().loc.end as usize..].trim_start().starts_with(':')
                || self.text(self.peek().loc).contains('/'))
    }

    fn position(&mut self, line: &mut Line<'s>, agent: Name<'s>) -> Parse<()> {
        let name = self.name_like("expected-name", "a position name")?;
        let kind = self.eat(Punct::Colon).and_then(|_| self.name_like("expected-kind", "a kind after `:`").ok());
        if matches!(self.tok(), Tok::Name("at")) {
            let at = self.peek().loc;
            return self.fail(
                Diagnostic::error("removed-form", "a position is nested under its agent; it no longer takes `at`")
                    .label(at, "remove this `at` clause")
                    .help("move the position under `entity AGENT`, as in `entity chase` / `checking : deposit`"),
            );
        }
        let header = self.keep_header(line);
        let (props, slots, laws, alsos, patterns) =
            (self.mark::<Prop>(), self.mark::<Has>(), self.mark::<Law>(), self.mark::<Also>(), self.mark::<Pattern>());
        let mut found = Found::default();
        let mut schedule = None;
        let mut body_indent = None;
        let _ = self.children(line, |parser, child| {
            body_indent.get_or_insert(child.indent);
            if parser.at_schedule() {
                let read = parser.position_schedule(child)?;
                match schedule.replace(read) {
                    Some(first) => Err(parser.duplicate("position schedule line", read.at, first.at)),
                    None => Ok(()),
                }
            } else {
                parser.decl_line(child, DeclKind::Account, &mut found)
            }
        });
        let props = self.direct_children(self.since(props), body_indent, |prop: &Prop<'s>| prop.loc);
        let slots = self.direct_children(self.since(slots), body_indent, |slot: &Has<'s>| slot.loc);
        let laws = self.direct_children(self.since(laws), body_indent, |law: &Law<'s>| law.loc);
        let alsos = self.direct_children(self.since(alsos), body_indent, |also: &Also<'s>| also.loc);
        let known_as = self.direct_children(self.since(patterns), body_indent, |pattern: &Pattern<'s>| pattern.loc);
        let decl = Decl {
            what: DeclKind::Account,
            name,
            kind,
            at: Some(agent),
            schedule,
            purpose: None,
            budget: found.budget.map(|(allowance, _)| allowance),
            known_as,
            alsos,
            props,
            slots,
            laws,
        };
        self.emit(&header, decl, ItemKind::Decl);
        Ok(())
    }

    /// A nested position's properties share the parser's append-only arena with
    /// its entity's properties. Copy just the properties at this declaration's
    /// direct indentation into a compact slice of its own.
    fn direct_children<T: Copy + Stored<'s>>(
        &mut self,
        all: Many<T>,
        indent: Option<usize>,
        location: impl Fn(&T) -> Loc,
    ) -> Many<T> {
        let Some(indent) = indent else { return all };
        let direct: Vec<_> = self
            .slice(all)
            .iter()
            .filter(|child| {
                let start = location(child).start as usize;
                let line = self.src[..start].rfind('\n').map_or(0, |at| at + 1);
                self.src.as_bytes()[line..start].iter().all(|byte| matches!(byte, b' ' | b'\t'))
                    && self.src.as_bytes()[line..start].len() == indent
            })
            .copied()
            .collect();
        let mark = self.mark::<T>();
        for child in direct {
            self.push(child);
        }
        self.since(mark)
    }

    /// One line of a declaration's body.
    fn decl_line(&mut self, line: &mut Line<'s>, what: DeclKind, found: &mut Found<'s>) -> Parse<()> {
        match self.tok() {
            Tok::Name("law") => {
                let implied = (what == DeclKind::Purpose).then_some(Trigger::Flow);
                self.then(|parser| parser.law(line, implied)).map(drop)
            }
            Tok::Name("also") => self.also(line).map(drop),
            Tok::Name("known-as") => self.known_as(),
            Tok::Name("has") => self.has(),
            Tok::Name("budget") if what == DeclKind::Purpose => {
                self.bump();
                let allowance = self.allowance(Scope::Undated)?;
                self.expect_eol()?;
                let at = self.loc_from(line.body);
                match found.budget.replace((self.push(allowance), at)) {
                    Some((_, first)) => Err(self.duplicate("`budget` line", at, first)),
                    None => Ok(()),
                }
            }
            _ => self.property(line, Scope::Undated),
        }
    }

    /// `has NAME RANGE [MULT] [by WEIGHT]`: a slot.
    fn has(&mut self) -> Parse<()> {
        let start = self.peek().loc.start as usize;
        self.bump();
        let name = self.name("has-name", "the slot's name, such as `beneficiary`")?;
        let takes = self.takes()?;
        let mult = self.choose_mult();
        let weight = self.eat_word("by").map(|_| self.weight()).transpose()?;
        self.expect_eol()?;
        let loc = self.loc_from(start);
        self.push(Has { name, takes, mult, weight, loc });
        Ok(())
    }

    /// What a slot takes: `one of a | b`, a unit or a rate of two, or the names of kinds or one value type.
    fn takes(&mut self) -> Parse<Takes<'s>> {
        let words = self.at_word("one") && matches!(self.lexer.peek_second().tok, Tok::Name("of"));
        if let Tok::Unit(unit) = self.tok() {
            return Ok(Takes::Unit(self.bump_as(Name(unit))));
        }
        let mark = self.mark::<Name>();
        if words {
            self.bump();
            self.bump();
        }
        loop {
            let name = self
                .name_like("has-type", "what the slot takes: a kind, `one of` some words, or a type such as `date`")?;
            self.push(name);
            if self.eat(Punct::Pipe).is_none() {
                break;
            }
        }
        let names = self.since(mark);
        Ok(if words { Takes::Words(names) } else { Takes::Names(names) })
    }

    /// `optional`, `some` or `many`, if one is written.
    fn choose_mult(&mut self) -> Mult {
        let mult = match self.tok() {
            Tok::Name("optional") => Mult::Optional,
            Tok::Name("some") => Mult::Some,
            Tok::Name("many") => Mult::Many,
            _ => return Mult::One,
        };
        self.bump_as(mult)
    }

    /// What follows `by`: the weight's name and, if it counts an amount, its commodity.
    fn weight(&mut self) -> Parse<Weight<'s>> {
        let name = self.name("has-weight", "what the values are weighed by, such as `share`")?;
        let unit = match self.tok() {
            Tok::Unit(unit) => Some(self.bump_as(Name(unit))),
            _ => None,
        };
        Ok(Weight { name, unit })
    }

    /// `budget PURPOSE LIMIT monthly|yearly [carries] [funded from H into H]`
    pub fn budget(&mut self, line: &mut Line<'s>) -> Parse<()> {
        let purpose = self.name("expected-name", "the purpose it is for, such as `food`")?;
        let allowance = self.allowance(Scope::Undated)?;
        let header = self.end_header(line)?;
        self.emit(&header, Budget { purpose, allowance }, ItemKind::Budget);
        Ok(())
    }

    /// A property line of a declaration, and the lines under it: `NAME ARG*`.
    /// The property is kept when a line under it is bad.
    pub fn property(&mut self, line: &Line<'s>, scope: Scope) -> Parse<()> {
        let mut prop = self.prop(scope)?;
        self.expect_eol()?;
        debug_assert_eq!(prop.loc.start as usize, line.body);
        let nested = self.mark::<Nested>();
        let lines = self.children(line, |parser, _| {
            let inner = parser.prop(scope)?;
            parser.expect_eol()?;
            parser.push(Nested(inner));
            Ok(())
        });
        prop.lines = self.since(nested);
        self.push(prop);
        lines
    }

    /// `NAME ARG*`: arguments are expressions, commas optional. In a statement
    /// they stop at what ends one: a string, a code or `until`, and the short
    /// dates of `due` and `until` count forward from the statement's day.
    pub fn prop(&mut self, scope: Scope) -> Parse<Prop<'s>> {
        let start = self.peek().loc.start as usize;
        let name = self.name("expected-property", "a property name")?;
        let in_statement = matches!(scope, Scope::Statement(_));
        let forward = in_statement && matches!(name.0, "due" | "until");
        let roots = self.roots.len();
        while !self.at_eol() {
            if in_statement && matches!(self.tok(), Tok::Str(_) | Tok::Code(_) | Tok::Name("until")) {
                break;
            }
            if self.eat(Punct::Comma).is_some() {
                continue;
            }
            let token = self.peek();
            let arg = match (self.tok(), forward) {
                (Tok::MonthDay(..), true) => {
                    let first = self.next_expr();
                    let day = self.date_from(scope.day(), "a date")?;
                    self.node(ExprKind::Date(day), token.loc, first)
                }
                _ => self.expression()?,
            };
            self.roots.push(arg);
        }
        let args = self.roots_since(roots);
        Ok(Prop { name, args, lines: Many::EMPTY, loc: self.loc_from(start) })
    }

    /// `code GLOB [GLOB…]` with `on PLACE-GLOB | KIND …` and `known-as PATTERN` lines.
    pub fn code_rule(&mut self, line: &mut Line<'s>) -> Parse<()> {
        let mut globs = vec![self.glob()?];
        while !self.at_eol() {
            globs.push(self.glob()?);
        }
        let header = self.end_header(line)?;
        let (on, patterns) = (self.mark::<Name>(), self.mark::<Pattern>());
        let _ = self.children(line, |parser, _| match parser.tok() {
            Tok::Name("known-as") => parser.known_as(),
            _ => {
                parser.expect_word("on", "expected-on", "`on` and where the code may be used, or `known-as`")?;
                loop {
                    let place = parser.glob()?;
                    parser.push(place);
                    parser.eat(Punct::Pipe);
                    if parser.at_eol() {
                        return Ok(());
                    }
                }
            }
        });
        let (on, known_as) = (self.since(on), self.since(patterns));
        for pattern in globs {
            self.emit(&header, CodeRule { pattern, on, known_as }, ItemKind::Code);
        }
        Ok(())
    }

    /// A glob over places, kinds or codes; a lone `*` is the glob for all.
    fn glob(&mut self) -> Parse<Name<'s>> {
        let token = self.peek();
        match token.tok {
            Tok::Punct(Punct::Star) => Ok(self.bump_as(Name(self.text(token.loc)))),
            Tok::Code(_) | Tok::Purpose(_) => {
                let (mark, name) = self.text(token.loc).split_at(1);
                let diag = Diagnostic::error("mark-in-pattern", format!("code patterns are written without `{mark}`"))
                    .label(token.loc, format!("remove the `{mark}`"))
                    .fix(format!("write `{name}`"), token.loc, name);
                self.fail(diag)
            }
            _ => self.name("expected-pattern", "a name or glob such as `trip-*`"),
        }
    }

    /// `param NAME [UNIT]` with `KEY+ VALUE` rows.
    pub fn param(&mut self, line: &mut Line<'s>) -> Parse<()> {
        let name = self.name("expected-name", "a parameter name")?;
        let unit = match self.tok() {
            Tok::Unit(unit) => Some(self.bump_as(Name(unit))),
            _ => None,
        };
        let header = self.keep_header(line);
        let mark = self.mark::<ParamRow>();
        let _ = self.children(line, |parser, row| parser.param_row(row));
        let rows = self.since(mark);
        self.emit(&header, Param { name, unit, rows }, ItemKind::Param);
        Ok(())
    }

    fn param_row(&mut self, line: &Line<'s>) -> Parse<()> {
        let mark = self.mark::<Key>();
        let mut first = true;
        while let Some(key) = self.key(first) {
            first = false;
            self.push(key);
        }
        let keys = self.since(mark);
        if keys.is_empty() {
            let diag = Diagnostic::error("missing-key", "this row has no key")
                .label(self.line_loc(line), "a row is `KEY VALUE`, and this has only a value")
                .help("start the row with a year, date or name to look it up by: `2026 single 24_500 USD`");
            return self.fail(diag);
        }
        let value = self.param_value()?;
        self.expect_eol()?;
        let loc = self.loc_from(line.body);
        self.push(ParamRow { keys, value, loc });
        Ok(())
    }

    /// The next key of a row, if the next token is one. The last token of a
    /// line is always the value, and a number followed by a commodity is a
    /// value except when it is the row's first (year) key.
    fn key(&mut self, first: bool) -> Option<Key<'s>> {
        let (token, second) = (self.peek(), self.lexer.peek_second());
        let key = match token.tok {
            _ if matches!(second.tok, Tok::Eol) => return None,
            Tok::Date(day) => Key::Date(day, token.loc),
            Tok::Name(text) => Key::Name(Name(text)),
            Tok::Unit(text) => Key::Name(Name(text)),
            Tok::Number(_) if first || !matches!(second.tok, Tok::Unit(_)) => Key::Year(self.year(token)?, token.loc),
            _ => return None,
        };
        self.bump();
        Some(key)
    }

    /// An expression, or a schedule of brackets: `0 USD 10% | 12_400 USD 12%`.
    fn param_value(&mut self) -> Parse<ExprId> {
        let first_threshold = self.expression()?;
        if !matches!(self.tok(), Tok::Percent(_)) {
            return Ok(first_threshold);
        }
        let (first, start) = (self.expr(first_threshold).first, self.expr(first_threshold).loc.start as usize);
        let mark = self.mark::<Bracket>();
        let mut threshold = first_threshold;
        loop {
            let rate = self.rate()?;
            self.push(Bracket { threshold, rate });
            if self.eat(Punct::Pipe).is_none() {
                break;
            }
            if let Some(dots) = self.eat(Punct::Ellipsis) {
                return self.fail(abbreviated_schedule(dots));
            }
            threshold = self.expression()?;
        }
        let schedule = ExprKind::Schedule(self.since(mark));
        Ok(self.node(schedule, self.loc_from(start), first))
    }

    fn rate(&mut self) -> Parse<ExprId> {
        let token = self.peek();
        let Tok::Percent(num) = token.tok else {
            return Err(self.expected("expected-rate", "a rate such as `12%` after the threshold"));
        };
        let first = self.next_expr();
        self.bump();
        Ok(self.node(ExprKind::Pct(num), token.loc, first))
    }
}

fn abbreviated_schedule(loc: Loc) -> Diagnostic {
    Diagnostic::error("abbreviated-schedule", "a schedule cannot be abbreviated with `...`")
        .label(loc, "write out the remaining brackets")
        .help("every bracket is a threshold and a rate: `105_700 USD 24% | 201_775 USD 32%`")
}
