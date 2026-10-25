//! The existing Winnow parser framework reads authored programs once.
use super::*;
use crate::{
    Book, Code, CodeRule, CodeScope, Diagnostic, Namespace, Reference, ReferenceTarget, Sort, Span,
};
use axiom_syntax::Document;
use std::{borrow::Cow, collections::BTreeSet};
use winnow::{ModalResult, Parser, token::take_while};

fn spelling<'a>(book: &Book, scope: Sym, text: &'a str) -> Cow<'a, str> {
    if scope == Sym(0) {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(format!("{}/{text}", book.text(scope)))
    }
}
pub(crate) fn name(book: &mut Book, file: u32, text: &str) -> Sym {
    let text = spelling(book, book.scopes[file as usize], text);
    book.names.intern_in(Namespace::Pattern, &text)
}
fn lookup(book: &Book, file: u32, text: &str) -> Result<(Sym, PatternId), Code> {
    let scope = book.scopes[file as usize];
    let mut nearest = vec![scope];
    if scope != Sym(0) {
        let mut path = book.text(scope);
        while let Some((parent, _)) = path.rsplit_once('/') {
            if parent == "@system" {
                break;
            }
            if let Some(name) = book.names.get_in(Namespace::Value, parent) {
                nearest.push(name);
            }
            path = parent;
        }
    }
    let find = |scope| {
        book.names
            .get_in(Namespace::Pattern, &spelling(book, scope, text))
            .and_then(|name| book.patterns.named(name).map(|id| (name, id)))
    };
    for &scope in &nearest {
        if let Some(found) = find(scope) {
            return Ok(found);
        }
    }
    let mut visible = BTreeSet::new();
    let mut queue = nearest;
    while let Some(scope) = queue.pop() {
        if visible.insert(scope) {
            queue.extend(book.imports.get(&scope).into_iter().flatten().copied());
        }
    }
    let mut found = None;
    for scope in visible {
        if let Some(candidate) = find(scope) {
            if found.is_some_and(|f| f != candidate) {
                return Err(Code::AmbiguousName);
            }
            found = Some(candidate);
        }
    }
    found.ok_or(Code::UnknownName)
}
struct Compiler<'a, 's> {
    book: &'a mut Book,
    text: &'s str,
    rest: &'s str,
    location: Location,
}
impl<'s> Compiler<'_, 's> {
    fn location(&self) -> Location {
        let at = self.text.len() - self.rest.len();
        Location {
            file: self.location.file,
            span: Span::new(
                self.location.span.start as usize + at,
                self.location.span.start as usize
                    + at
                    + self.rest.chars().next().map_or(0, char::len_utf8),
            ),
        }
    }
    fn error(&self, message: &str) -> Diagnostic {
        Diagnostic::error(Code::Syntax, self.location(), message)
    }
    fn blanks(&mut self) {
        self.rest = self.rest.trim_start();
    }
    fn eat(&mut self, c: char) -> bool {
        self.blanks();
        if let Some(rest) = self.rest.strip_prefix(c) {
            self.rest = rest;
            true
        } else {
            false
        }
    }
    fn word(&mut self) -> Option<&'s str> {
        self.blanks();
        let p: ModalResult<&str> = take_while(1.., |c: char| {
            !c.is_whitespace() && !"\"():?*+,".contains(c)
        })
        .parse_next(&mut self.rest);
        p.ok()
    }
    fn pattern(&mut self, depth: usize) -> Result<Vec<Op>, Diagnostic> {
        if depth >= 32 {
            return Err(self.error("pattern groups exceed 32 levels"));
        }
        let mut program = Vec::new();
        loop {
            let mut sequence = Vec::new();
            self.blanks();
            while !self.rest.is_empty() && !self.rest.starts_with(['/', ')', ',']) {
                sequence.extend(self.term(depth)?);
                self.blanks();
            }
            if sequence.is_empty() {
                return Err(self.error("expected a pattern term"));
            }
            if self.eat('/') {
                program.push(Op::Choice {
                    len: sequence.len() as u32,
                });
                program.extend(sequence);
            } else {
                program.extend(sequence);
                return Ok(program);
            }
        }
    }
    fn term(&mut self, depth: usize) -> Result<Vec<Op>, Diagnostic> {
        self.blanks();
        let saved = self.rest;
        let word = self.word();
        let capture = if let Some(word) = word.filter(|_| self.eat(':')) {
            Some(match word {
                "payee" => Capture::Payee,
                "code" => Capture::Code,
                "amount" => Capture::Amount,
                "original" => Capture::Original,
                "date" => Capture::Date,
                _ => Capture::Named(self.book.names.intern(word)),
            })
        } else {
            self.rest = saved;
            None
        };
        self.blanks();
        let mut body = if self.rest.starts_with('"') {
            let quoted = quoted(&mut self.rest)
                .map_err(|_| self.error("expected a closed quoted pattern literal"))?;
            let text = decode(&quoted[1..quoted.len() - 1]);
            vec![Op::Literal(self.book.names.intern(&text))]
        } else if self.eat('(') {
            let mut group = self.pattern(depth + 1)?;
            if !self.eat(')') {
                return Err(self.error("expected closing pattern parenthesis"));
            }
            if matches!(group.first(), Some(Op::Choice { .. })) {
                group.insert(
                    0,
                    Op::Repeat {
                        min: 1,
                        max: Some(1),
                        len: group.len() as u32,
                    },
                );
            }
            group
        } else {
            self.blanks();
            let start = self.location();
            let word = self
                .word()
                .ok_or_else(|| self.error("expected literal, class, named pattern or group"))?;
            if word.contains('/') {
                return Err(Diagnostic::error(
                    Code::Syntax,
                    start,
                    "write a blank before `/` in a pattern choice",
                ));
            }
            let class = match word {
                "digit" => Some(Class::Digit),
                "letter" => Some(Class::Letter),
                "space" => Some(Class::Space),
                "alnum" => Some(Class::Alnum),
                "any" => Some(Class::Any),
                "rest" => Some(Class::Rest),
                "start" => Some(Class::Start),
                "end" => Some(Class::End),
                _ => None,
            };
            if let Some(class) = class {
                vec![Op::Class(class)]
            } else {
                let name = lookup(self.book, self.location.file, word).map_err(|code| {
                    Diagnostic::error(
                        code,
                        start,
                        format!("unknown or ambiguous pattern `{word}`"),
                    )
                })?;
                self.book.references.push(Reference {
                    target: ReferenceTarget::Use(name.0),
                    location: Location {
                        span: Span {
                            start: start.span.start,
                            end: start.span.start + word.len() as u32,
                        },
                        ..start
                    },
                });
                vec![Op::Call(name.1)]
            }
        };
        let bounds = if self.eat('?') {
            Some((0, Some(1)))
        } else if self.eat('*') {
            Some((0, None))
        } else if self.eat('+') {
            Some((1, None))
        } else {
            None
        };
        if let Some((min, max)) = bounds {
            body.insert(
                0,
                Op::Repeat {
                    min,
                    max,
                    len: body.len() as u32,
                },
            );
        }
        if let Some(name) = capture {
            body.insert(
                0,
                Op::Capture {
                    name,
                    len: body.len() as u32,
                },
            );
        }
        Ok(body)
    }
}
fn quoted<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    winnow::combinator::delimited(
        '"',
        winnow::ascii::escaped::<_, _, _, _, _, _, ()>(
            take_while(1.., |c| c != '"' && c != '\\' && c != '\n' && c != '\r'),
            '\\',
            winnow::token::one_of(['"', '\\', 'n', 't', 'r']),
        ),
        '"',
    )
    .take()
    .parse_next(input)
}
fn decode(text: &str) -> Cow<'_, str> {
    if !text.contains('\\') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' {
            match chars.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('t') => '\t',
                Some(c) => c,
                None => break,
            }
        } else {
            c
        });
    }
    Cow::Owned(out)
}
fn add(book: &mut Book, name: Option<Sym>, location: Location, ops: Vec<Op>) -> PatternId {
    let id = PatternId(book.patterns.rows.len() as u32);
    let start = book.patterns.ops.len();
    book.patterns.ops.extend(ops);
    book.patterns.rows.push(Pattern {
        name,
        location,
        body: start..book.patterns.ops.len(),
    });
    id
}
fn parse(book: &mut Book, text: &str, location: Location, list: bool) -> Vec<PatternId> {
    let mut parser = Compiler {
        book,
        text,
        rest: text,
        location,
    };
    let mut ids = Vec::new();
    loop {
        match parser.pattern(0) {
            Ok(ops) => {
                let id = add(parser.book, None, location, ops);
                ids.push(id);
            }
            Err(diagnostic) => {
                parser.book.diagnostics.push(diagnostic);
                break;
            }
        }
        if parser.rest.trim().is_empty() {
            break;
        }
        if !list || !parser.eat(',') {
            let diagnostic = parser.error("unexpected text after pattern");
            parser.book.diagnostics.push(diagnostic);
            break;
        }
    }
    ids
}
fn tail<'a>(
    doc: &'a Document<'_>,
    node: usize,
    from: usize,
    file: u32,
) -> Option<(&'a str, Location)> {
    let words = doc.words(node);
    let start = words.get(from)?.span.start;
    let end = words.get(words.len() - 1)?.span.end;
    let span = Span { start, end };
    Some((doc.text(span), Location { file, span }))
}
fn known(book: &mut Book, doc: &Document<'_>, node: usize, file: u32) -> Vec<PatternId> {
    doc.children(node)
        .filter(|&child| doc.words(child).at(0).text == "known-as")
        .flat_map(|child| {
            let Some((text, location)) = tail(doc, child, 1, file) else {
                book.diagnostics.push(Diagnostic::error(
                    Code::Syntax,
                    Location {
                        file,
                        span: doc.nodes[child].span,
                    },
                    "known-as needs a pattern",
                ));
                return Vec::new();
            };
            parse(book, text, location, true)
        })
        .collect()
}
pub(crate) fn compile(book: &mut Book, docs: &[Document<'_>], active: &[bool]) {
    let named: Vec<_> = book
        .definitions
        .values()
        .filter(|d| d.sort == Sort::Pattern)
        .map(|d| (d.name, d.location))
        .collect();
    for (name, location) in named {
        let id = add(book, Some(name), location, Vec::new());
        book.patterns.named.insert(name, id);
    }
    for (file, doc) in docs.iter().enumerate().filter(|(i, _)| active[*i]) {
        let file = file as u32;
        for node in doc.roots() {
            let words = doc.words(node);
            match words.at(0).text {
                "pattern" => {
                    let Some(token) = words.get(1) else { continue };
                    let name = name(book, file, token.text);
                    if book.definitions[&name].location
                        != (Location {
                            file,
                            span: doc.nodes[node].span,
                        })
                    {
                        continue;
                    }
                    book.references.push(Reference {
                        target: ReferenceTarget::Declaration(name),
                        location: Location {
                            file,
                            span: token.span,
                        },
                    });
                    if words.get(2).map(|t| t.text) != Some("=") {
                        book.diagnostics.push(Diagnostic::error(
                            Code::Syntax,
                            Location {
                                file,
                                span: doc.nodes[node].span,
                            },
                            "pattern needs `=` and a body",
                        ));
                        continue;
                    }
                    if let Some((text, location)) = tail(doc, node, 3, file) {
                        let ids = parse(book, text, location, false);
                        if let Some(&body) = ids.first() {
                            let id = book.patterns.named[&name];
                            book.patterns.rows[id.0 as usize].body =
                                book.patterns.rows[body.0 as usize].body.clone();
                            book.patterns.rows.pop();
                        }
                    } else {
                        book.diagnostics.push(Diagnostic::error(
                            Code::Syntax,
                            Location {
                                file,
                                span: doc.nodes[node].span,
                            },
                            "pattern needs a body",
                        ));
                    }
                }
                "code" => {
                    let Some((header, here)) = tail(doc, node, 1, file) else {
                        book.diagnostics.push(Diagnostic::error(
                            Code::Syntax,
                            Location {
                                file,
                                span: doc.nodes[node].span,
                            },
                            "code needs a pattern",
                        ));
                        continue;
                    };
                    for child in doc
                        .children(node)
                        .filter(|&n| !matches!(doc.words(n).at(0).text, "on" | "known-as"))
                    {
                        book.diagnostics.push(Diagnostic::error(
                            Code::Syntax,
                            Location {
                                file,
                                span: doc.nodes[child].span,
                            },
                            "code accepts on and known-as declarations",
                        ));
                    }
                    let pattern_end = header.find(char::is_whitespace).unwrap_or(header.len());
                    let pattern = &header[..pattern_end];
                    let mut on = Vec::new();
                    let mut filters = Vec::new();
                    let scopes = header[pattern_end..].trim_start();
                    if let Some(scopes) = scopes
                        .strip_prefix("on")
                        .filter(|s| s.starts_with(char::is_whitespace))
                    {
                        let scopes = scopes.trim_start();
                        let offset = header.len() - scopes.len();
                        filters.push((scopes, here.span.start as usize + offset));
                    } else if !scopes.is_empty() {
                        book.diagnostics.push(Diagnostic::error(
                            Code::Syntax,
                            here,
                            "expected `on` and code scopes",
                        ));
                    }
                    for child in doc
                        .children(node)
                        .filter(|&child| doc.words(child).at(0).text == "on")
                    {
                        if let Some((text, at)) = tail(doc, child, 1, file) {
                            filters.push((text, at.span.start as usize));
                        } else {
                            book.diagnostics.push(Diagnostic::error(
                                Code::Syntax,
                                Location {
                                    file,
                                    span: doc.nodes[child].span,
                                },
                                "on needs at least one code scope",
                            ));
                        }
                    }
                    for (text, base) in filters {
                        if text
                            .trim_matches(|c: char| c.is_whitespace() || c == ',')
                            .is_empty()
                        {
                            book.diagnostics.push(Diagnostic::error(
                                Code::Syntax,
                                Location {
                                    file,
                                    span: Span::new(base, base + text.len()),
                                },
                                "on needs at least one code scope",
                            ));
                            continue;
                        }
                        let mut offset = 0;
                        for part in text.split_inclusive(|c: char| c.is_whitespace() || c == ',') {
                            let token = part.trim_matches(|c: char| c.is_whitespace() || c == ',');
                            let location = Location {
                                file,
                                span: Span::new(base + offset, base + offset + token.len()),
                            };
                            offset += part.len();
                            if token.is_empty() {
                                continue;
                            }
                            if token.contains(['*', '?']) {
                                on.push(CodeScope::PlacesGlob(token.to_owned()));
                                continue;
                            }
                            let target = book
                                .names
                                .get_in(Namespace::Kind, token)
                                .filter(|n| book.definitions.contains_key(n))
                                .map(CodeScope::Kind)
                                .or_else(|| {
                                    book.resolve_name(token, None)
                                        .ok()
                                        .flatten()
                                        .filter(|n| {
                                            book.definitions.get(n).is_some_and(|d| {
                                                matches!(d.sort, Sort::Account | Sort::Entity)
                                            })
                                        })
                                        .map(CodeScope::Place)
                                });
                            if let Some(target) = target {
                                let name = match target {
                                    CodeScope::Kind(n) | CodeScope::Place(n) => n,
                                    _ => unreachable!(),
                                };
                                let leaf = token.rsplit('/').next().unwrap_or(token);
                                book.references.push(Reference {
                                    target: ReferenceTarget::Use(name),
                                    location: Location {
                                        span: Span {
                                            start: location.span.end - leaf.len() as u32,
                                            ..location.span
                                        },
                                        ..location
                                    },
                                });
                                let mut refs = std::mem::take(&mut book.references);
                                crate::references::qualifiers(
                                    book, &mut refs, name, location, token,
                                );
                                book.references = refs;
                                on.push(target);
                            } else {
                                book.diagnostics.push(Diagnostic::error(
                                    Code::UnknownName,
                                    location,
                                    "unknown code scope",
                                ));
                            }
                        }
                    }
                    let known_as = known(book, doc, node, file);
                    book.code_rules.push(CodeRule {
                        pattern: pattern.into(),
                        known_as,
                        on,
                        location: Location {
                            file,
                            span: Span::new(
                                here.span.start as usize,
                                here.span.start as usize + pattern.len(),
                            ),
                        },
                    });
                }
                _ => {
                    let children: Vec<_> = doc
                        .children(node)
                        .filter(|&child| doc.words(child).at(0).text == "known-as")
                        .collect();
                    if children.is_empty() {
                        continue;
                    }
                    let owner = words
                        .get(1)
                        .and_then(|t| book.names.get_in(Namespace::Value, t.text))
                        .filter(|n| {
                            book.definitions
                                .get(n)
                                .is_some_and(|d| matches!(d.sort, Sort::Account | Sort::Entity))
                        });
                    if let Some(owner) = owner {
                        let ids = known(book, doc, node, file);
                        book.patterns
                            .owners
                            .extend(ids.into_iter().map(|id| (owner, id)));
                    } else {
                        book.diagnostics.push(Diagnostic::error(
                            Code::WrongKind,
                            Location {
                                file,
                                span: doc.nodes[children[0]].span,
                            },
                            "known-as is supported on entities and accounts",
                        ));
                    }
                }
            }
        }
    }
    let mut state = vec![0u8; book.patterns.rows.len()];
    let mut heights = vec![0usize; state.len()];
    fn visit(
        id: PatternId,
        p: &Programs,
        state: &mut [u8],
        heights: &mut [usize],
        depth: usize,
    ) -> Option<usize> {
        if depth > 32 {
            return None;
        }
        let i = id.0 as usize;
        if state[i] == 1 {
            return None;
        }
        if state[i] == 2 {
            return Some(heights[i]);
        }
        state[i] = 1;
        let mut height = 1;
        for op in p.body(id) {
            if let Op::Call(callee) = op {
                height = height.max(visit(*callee, p, state, heights, depth + 1)? + 1);
                if height > 32 {
                    return None;
                }
            }
        }
        state[i] = 2;
        heights[i] = height;
        Some(height)
    }
    for &id in book.patterns.named.values() {
        if visit(id, &book.patterns, &mut state, &mut heights, 1).is_none() {
            book.diagnostics.push(Diagnostic::error(
                Code::Cycle,
                book.patterns.rows[id.0 as usize].location,
                "pattern calls must be acyclic and at most 32 levels deep",
            ));
            break;
        }
    }
    book.references
        .sort_unstable_by_key(|r| (r.location.file, r.location.span.start));
}
