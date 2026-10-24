//! A lossless, flat syntax index. Every lexeme borrows the caller's source.
//!
//! The index stores ranges rather than owned words or recursive boxes. Traversing
//! siblings skips an entire subtree in one step; printing is the original slice.
use serde::{Deserialize, Serialize};
use std::ops::Range;
use winnow::{ModalResult, Parser, combinator::alt, token::take_while};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Serialize, Deserialize)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}
impl Span {
    pub const fn new(start: usize, end: usize) -> Self {
        Self {
            start: start as u32,
            end: end as u32,
        }
    }
    pub fn range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
    pub const fn contains(self, offset: u32) -> bool {
        self.start <= offset && offset < self.end
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    Word,
    String,
    Punctuation,
}
#[derive(Clone, Copy, Debug)]
pub struct Token<'s> {
    pub text: &'s str,
    pub span: Span,
    pub kind: Kind,
}
#[derive(Clone, Debug)]
pub struct Node {
    pub span: Span,
    pub indent: u32,
    pub tokens: Range<usize>,
    pub parent: Option<usize>,
    pub end: usize,
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    pub span: Span,
    pub message: String,
}

#[derive(Debug)]
pub struct Document<'s> {
    pub source: &'s str,
    pub tokens: Vec<Token<'s>>,
    pub nodes: Vec<Node>,
    pub issues: Vec<Issue>,
}
impl<'s> Document<'s> {
    pub fn parse(source: &'s str) -> Self {
        let mut doc = Self {
            source,
            tokens: Vec::new(),
            nodes: Vec::new(),
            issues: Vec::new(),
        };
        if source.len() > u32::MAX as usize {
            doc.issues.push(Issue {
                span: Span::default(),
                message: "a source file must be smaller than 4 GiB".into(),
            });
            return doc;
        }
        // Count meaningful lines before reserving. Large comment blocks should
        // not reserve eight tokens and a node for every line of prose.
        let lines = source
            .lines()
            .filter(|line| {
                let line = line.trim_start();
                !line.is_empty() && !line.starts_with("//")
            })
            .count();
        doc.tokens.reserve(lines.saturating_mul(8));
        doc.nodes.reserve(lines);
        let mut stack: Vec<usize> = Vec::with_capacity(8);
        let mut start = 0;
        // memchr selects the platform's SIMD implementation, including wasm simd128.
        for end in memchr::memchr_iter(b'\n', source.as_bytes())
            .map(|n| n + 1)
            .chain(std::iter::once(source.len()))
        {
            if start == end {
                continue;
            }
            doc.line(start, end, &mut stack);
            start = end;
        }
        let end = doc.nodes.len();
        for node in stack {
            doc.nodes[node].end = end;
        }
        doc
    }
    fn line(&mut self, start: usize, end: usize, stack: &mut Vec<usize>) {
        let line = &self.source[start..end];
        let indent = line
            .bytes()
            .take_while(|b| matches!(b, b' ' | b'\t'))
            .count();
        if line[..indent].contains('\t') {
            self.issues.push(Issue {
                span: Span::new(start, start + indent),
                message: "indent with spaces; tabs do not have a fixed width".into(),
            });
        }
        let first = self.tokens.len();
        let mut input = &line[indent..];
        let mut brackets = [0_u8; 128];
        let mut depth = 0_usize;
        while !input.is_empty() {
            input = input.trim_start_matches(char::is_whitespace);
            if input.is_empty() || input.starts_with("//") {
                break;
            }
            let at = end - input.len();
            match lexeme.parse_next(&mut input) {
                Ok(text) => {
                    let kind = if text.starts_with('"') {
                        Kind::String
                    } else if [
                        "->", "<-", "...", "..", "<=", ">=", "==", "!=", "(", ")", "[", "]", ",",
                        ":", "=", "+", "*", "<", ">", "|", "@", "!",
                    ]
                    .contains(&text)
                    {
                        Kind::Punctuation
                    } else {
                        Kind::Word
                    };
                    match text {
                        "(" | "[" => {
                            if depth == brackets.len() {
                                self.issues.push(Issue {
                                    span: Span::new(at, at + 1),
                                    message: "bracket nesting exceeds 128".into(),
                                });
                            } else {
                                brackets[depth] = text.as_bytes()[0];
                                depth += 1;
                            }
                        }
                        ")" | "]" => {
                            let expected = if text == ")" { "(" } else { "[" };
                            if depth == 0 || {
                                depth -= 1;
                                brackets[depth] != expected.as_bytes()[0]
                            } {
                                self.issues.push(Issue {
                                    span: Span::new(at, at + text.len()),
                                    message: format!("unmatched {text}"),
                                });
                            }
                        }
                        _ => {}
                    }
                    self.tokens.push(Token {
                        text,
                        kind,
                        span: Span::new(at, at + text.len()),
                    });
                }
                Err(_) => {
                    self.issues.push(Issue {
                        span: Span::new(at, end),
                        message: "unterminated string or invalid token".into(),
                    });
                    break;
                }
            }
        }
        if first == self.tokens.len() {
            return;
        }
        if depth != 0 {
            self.issues.push(Issue {
                span: Span::new(start + indent, end),
                message: "close the brackets on this line".into(),
            });
        }
        while stack
            .last()
            .is_some_and(|&n| self.nodes[n].indent >= indent as u32)
        {
            let n = stack.pop().unwrap();
            self.nodes[n].end = self.nodes.len();
        }
        let n = self.nodes.len();
        self.nodes.push(Node {
            span: Span::new(start, end),
            indent: indent as u32,
            tokens: first..self.tokens.len(),
            parent: stack.last().copied(),
            end: n + 1,
        });
        stack.push(n);
    }
    pub fn words(&self, node: usize) -> &[Token<'s>] {
        &self.tokens[self.nodes[node].tokens.clone()]
    }
    pub fn children(&self, node: usize) -> Children<'_> {
        Children {
            nodes: &self.nodes,
            next: node + 1,
            end: self.nodes[node].end,
        }
    }
    pub fn roots(&self) -> Children<'_> {
        Children {
            nodes: &self.nodes,
            next: 0,
            end: self.nodes.len(),
        }
    }
    pub fn text(&self, span: Span) -> &'s str {
        &self.source[span.range()]
    }
    pub fn token_at(&self, offset: u32) -> Option<&Token<'s>> {
        let at = self.tokens.partition_point(|t| t.span.end <= offset);
        self.tokens.get(at).filter(|t| t.span.contains(offset))
    }
}
pub struct Children<'a> {
    nodes: &'a [Node],
    next: usize,
    end: usize,
}
impl Iterator for Children<'_> {
    type Item = usize;
    fn next(&mut self) -> Option<Self::Item> {
        if self.next >= self.end {
            return None;
        }
        let at = self.next;
        self.next = self.nodes[at].end;
        Some(at)
    }
}

fn quoted<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    // winnow handles quoted strings and escapes without allocating a decoded copy.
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
fn lexeme<'s>(input: &mut &'s str) -> ModalResult<&'s str> {
    alt((
        quoted,
        alt(("->", "<-", "...", "..", "<=", ">=", "==", "!=")).take(),
        winnow::token::one_of([
            '(', ')', '[', ']', ',', ':', '=', '+', '*', '<', '>', '|', '@', '!',
        ])
        .take(),
        take_while(1.., |c: char| {
            !c.is_whitespace() && !"\"()[],:=+*<>|@!".contains(c)
        }),
    ))
    .parse_next(input)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Edit {
    pub span: Span,
    pub text: String,
}
/// Apply an atomic set of nonoverlapping edits in original byte coordinates.
pub fn apply(source: &str, edits: &[Edit]) -> Result<String, &'static str> {
    let mut edits: Vec<_> = edits.iter().collect();
    edits.sort_by_key(|edit| (edit.span.start, edit.span.end));
    let mut end = 0;
    for edit in &edits {
        let range = edit.span.range();
        if range.start < end
            || range.start > range.end
            || range.end > source.len()
            || !source.is_char_boundary(range.start)
            || !source.is_char_boundary(range.end)
        {
            return Err("edits overlap or do not lie on UTF-8 boundaries");
        }
        end = range.end;
    }
    let mut out = String::with_capacity(source.len());
    let mut start = 0;
    for edit in edits {
        out.push_str(&source[start..edit.span.start as usize]);
        out.push_str(&edit.text);
        start = edit.span.end as usize;
    }
    out.push_str(&source[start..]);
    Ok(out)
}
