//! A lossless, flat syntax index. Lexemes store source spans, never string pointers.
//!
//! The index stores ranges rather than owned words or recursive boxes. Traversing
//! siblings skips an entire subtree in one step; printing is the original slice.
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    num::NonZeroU32,
    ops::Range,
    slice::SliceIndex,
    sync::{Arc, OnceLock},
};
use winnow::{ModalResult, Parser, combinator::alt, token::take_while};

mod control;
mod style;
pub use control::{Cancellation, Cancelled, Control, Never};

/// Decode a quoted literal, borrowing its bytes when no escapes need expansion.
pub fn decode_string(text: &str) -> Result<Cow<'_, str>, serde_json::Error> {
    #[derive(Deserialize)]
    struct Quoted<'a>(#[serde(borrow)] Cow<'a, str>);
    serde_json::from_str::<Quoted<'_>>(text).map(|quoted| quoted.0)
}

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
    tokens: Range<u32>,
    parent: Option<NonZeroU32>,
    end: u32,
}
impl Node {
    /// Return the token slice in the indexing type used by `Document::words` callers.
    pub fn token_range(&self) -> Range<usize> {
        self.tokens.start as usize..self.tokens.end as usize
    }
    /// Return the parent node's zero-based index, if this is an indented node.
    pub fn parent_index(&self) -> Option<usize> {
        self.parent.map(|parent| parent.get() as usize - 1)
    }
    /// Return the exclusive end index of this node's subtree.
    pub const fn subtree_end(&self) -> usize {
        self.end as usize
    }
}
#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Issue {
    pub span: Span,
    pub message: String,
}

/// A source-independent token descriptor. Text is recovered only when requested.
#[derive(Clone, Copy, Debug)]
pub struct Lexeme {
    pub span: Span,
    pub kind: Kind,
}

/// A source-aware slice view. Tokens are returned by value; no token array is built.
/// The source lifetime is independent so a returned token can outlive this view.
#[derive(Clone, Copy, Debug)]
pub struct Tokens<'a, 's> {
    source: &'s str,
    lexemes: &'a [Lexeme],
}
impl<'a, 's> Tokens<'a, 's> {
    pub fn len(self) -> usize {
        self.lexemes.len()
    }
    pub fn is_empty(self) -> bool {
        self.lexemes.is_empty()
    }
    pub fn get(self, at: usize) -> Option<Token<'s>> {
        self.lexemes.get(at).map(|lexeme| self.token(*lexeme))
    }
    pub fn at(self, at: usize) -> Token<'s> {
        self.token(self.lexemes[at])
    }
    pub fn slice(self, range: impl SliceIndex<[Lexeme], Output = [Lexeme]>) -> Self {
        Self {
            source: self.source,
            lexemes: &self.lexemes[range],
        }
    }
    pub fn iter(self) -> impl DoubleEndedIterator<Item = Token<'s>> + ExactSizeIterator {
        self.lexemes.iter().map(move |lexeme| self.token(*lexeme))
    }
    pub fn split(
        self,
        mut predicate: impl FnMut(Token<'s>) -> bool,
    ) -> impl DoubleEndedIterator<Item = Self> {
        self.lexemes
            .split(move |lexeme| predicate(self.token(*lexeme)))
            .map(move |lexemes| Self {
                source: self.source,
                lexemes,
            })
    }
    pub fn windows(self, size: usize) -> impl DoubleEndedIterator<Item = Self> + ExactSizeIterator {
        self.lexemes.windows(size).map(move |lexemes| Self {
            source: self.source,
            lexemes,
        })
    }
    fn token(self, lexeme: Lexeme) -> Token<'s> {
        Token {
            text: &self.source[lexeme.span.range()],
            span: lexeme.span,
            kind: lexeme.kind,
        }
    }
}

/// Owns arrays for standalone parsing or borrows all arrays from an OwnedDocument.
#[derive(Debug)]
pub struct Document<'s> {
    pub source: &'s str,
    pub lexemes: Cow<'s, [Lexeme]>,
    pub nodes: Cow<'s, [Node]>,
    pub issues: Cow<'s, [Issue]>,
}
impl<'s> Document<'s> {
    pub fn parse(source: &'s str) -> Self {
        Self::parse_controlled(source, &Never).expect("uncancellable syntax")
    }
    pub fn parse_controlled(source: &'s str, control: &impl Control) -> Result<Self, Cancelled> {
        let Parsed {
            lexemes,
            nodes,
            issues,
        } = Parsed::parse_controlled(source, control)?;
        Ok(Self {
            source,
            lexemes: Cow::Owned(lexemes),
            nodes: Cow::Owned(nodes),
            issues: Cow::Owned(issues),
        })
    }
    pub fn tokens(&self) -> Tokens<'_, 's> {
        Tokens {
            source: self.source,
            lexemes: &self.lexemes,
        }
    }
    pub fn words(&self, node: usize) -> Tokens<'_, 's> {
        self.tokens().slice(self.nodes[node].token_range())
    }
    pub fn children(&self, node: usize) -> Children<'_> {
        Children {
            nodes: &self.nodes,
            next: node + 1,
            end: self.nodes[node].subtree_end(),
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
    /// Lay out familiar journal rows using this document's cached tokens.
    /// Declarations and unknown rows remain exact. Token spellings, clause order,
    /// indentation, comment text and each line ending (including a missing final
    /// newline) are retained. Any syntax issue returns the original bytes.
    /// This layout pass does not validate calendar dates or other semantics.
    /// Unchanged output borrows the source without allocating a string.
    pub fn format(&self) -> Cow<'s, str> {
        style::format(self)
    }
    pub fn token_at(&self, offset: u32) -> Option<Token<'s>> {
        let at = self.lexemes.partition_point(|t| t.span.end <= offset);
        self.tokens().get(at).filter(|t| t.span.contains(offset))
    }
}

/// An owned source paired with its span arrays; no field borrows another field.
#[derive(Debug, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OwnedDocument {
    source: Arc<str>,
    #[serde(skip)]
    parsed: OnceLock<Parsed>,
}
impl OwnedDocument {
    pub fn new(source: Arc<str>) -> Self {
        Self {
            source,
            parsed: OnceLock::new(),
        }
    }
    pub fn parse(source: Arc<str>) -> Self {
        let parsed = Parsed::parse_controlled(&source, &Never).expect("uncancellable syntax");
        Self {
            source,
            parsed: OnceLock::from(parsed),
        }
    }
    pub fn source(&self) -> &Arc<str> {
        &self.source
    }
    pub fn view(&self) -> Document<'_> {
        self.view_controlled(&Never).expect("uncancellable syntax")
    }
    pub fn view_controlled(&self, control: &impl Control) -> Result<Document<'_>, Cancelled> {
        control.checkpoint()?;
        let parsed = if let Some(parsed) = self.parsed.get() {
            parsed
        } else {
            let parsed = Parsed::parse_controlled(&self.source, control)?;
            control.checkpoint()?;
            let _ = self.parsed.set(parsed);
            self.parsed.get().unwrap()
        };
        Ok(Document {
            source: &self.source,
            lexemes: Cow::Borrowed(&parsed.lexemes),
            nodes: Cow::Borrowed(&parsed.nodes),
            issues: Cow::Borrowed(&parsed.issues),
        })
    }
}

// Both public parsing entry points use this one parser and the unchanged lexer.
#[derive(Debug, Default)]
struct Parsed {
    lexemes: Vec<Lexeme>,
    nodes: Vec<Node>,
    issues: Vec<Issue>,
}
impl Parsed {
    fn parse_controlled(source: &str, control: &impl Control) -> Result<Self, Cancelled> {
        control.checkpoint()?;
        let mut doc = Self::default();
        if source.len() > u32::MAX as usize {
            doc.issues.push(Issue {
                span: Span::default(),
                message: "a source file must be smaller than 4 GiB".into(),
            });
            return Ok(doc);
        }
        // Count meaningful lines before reserving. Large comment blocks should
        // not reserve eight tokens and a node for every line of prose.
        let mut lines = 0;
        for line in source.lines() {
            control.checkpoint()?;
            let line = line.trim_start();
            lines += usize::from(!line.is_empty() && !line.starts_with("//"));
        }
        doc.lexemes.reserve(lines.saturating_mul(8));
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
            control.checkpoint()?;
            doc.line(source, start, end, &mut stack, control)?;
            start = end;
        }
        let end = doc.nodes.len();
        for node in stack {
            doc.nodes[node].end = source_index(end);
        }
        control.checkpoint()?;
        Ok(doc)
    }
    fn line(
        &mut self,
        source: &str,
        start: usize,
        end: usize,
        stack: &mut Vec<usize>,
        control: &impl Control,
    ) -> Result<(), Cancelled> {
        let line = &source[start..end];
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
        let first = self.lexemes.len();
        let mut input = &line[indent..];
        let mut brackets = [0_u8; 128];
        let mut depth = 0_usize;
        let source_field = stack
            .iter()
            .rev()
            .find(|&&n| self.nodes[n].indent < indent as u32)
            .is_some_and(|&n| {
                let first = &self.lexemes[self.nodes[n].tokens.start as usize];
                &source[first.span.range()] == "sync"
            });
        while !input.is_empty() {
            control.checkpoint()?;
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
                    self.lexemes.push(Lexeme {
                        kind,
                        span: Span::new(at, at + text.len()),
                    });
                    if source_field
                        && self.lexemes.len() == first + 1
                        && matches!(text, "run" | "into")
                    {
                        // Commands and sink paths are raw text. Their punctuation,
                        // quotes and URL slashes belong to the host, not expressions.
                        let rest = input.trim_end();
                        let stop = rest
                            .char_indices()
                            .find(|&(at, _)| {
                                rest[at..].starts_with("//")
                                    && at.checked_sub(1).is_some_and(|before| {
                                        rest.as_bytes()[before].is_ascii_whitespace()
                                    })
                            })
                            .map_or(rest.len(), |(at, _)| at);
                        let raw = rest[..stop].trim();
                        if !raw.is_empty() {
                            let offset = end - input.len() + rest.find(raw).unwrap();
                            self.lexemes.push(Lexeme {
                                kind: Kind::Word,
                                span: Span::new(offset, offset + raw.len()),
                            });
                        }
                        break;
                    }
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
        if first == self.lexemes.len() {
            return Ok(());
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
            self.nodes[n].end = source_index(self.nodes.len());
        }
        let n = self.nodes.len();
        self.nodes.push(Node {
            span: Span::new(start, end),
            indent: indent as u32,
            tokens: source_index(first)..source_index(self.lexemes.len()),
            parent: stack
                .last()
                .copied()
                .map(|parent| NonZeroU32::new(source_index(parent + 1)).unwrap()),
            end: source_index(n + 1),
        });
        stack.push(n);
        Ok(())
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
        self.next = self.nodes[at].subtree_end();
        Some(at)
    }
}

/// Source bytes bound token and node counts. This checked conversion is only at
/// parser writes; read accessors widen the stored indices without rechecking.
fn source_index(index: usize) -> u32 {
    u32::try_from(index).expect("source byte bound keeps syntax indices within u32")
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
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

#[cfg(test)]
mod cancellation_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn interrupted_started_parse_does_not_publish_its_once_lock() {
        let source = format!("account cash : bank\n{}", "// source work\n".repeat(10_000));
        let document = OwnedDocument::new(source.into());
        let calls = AtomicUsize::new(0);
        let callback = || calls.fetch_add(1, Ordering::Relaxed) >= 128;
        assert!(
            document
                .view_controlled(&Cancellation::new(&callback))
                .is_err()
        );
        assert!(calls.load(Ordering::Relaxed) > 128);
        assert!(document.parsed.get().is_none());
        let parsed = document.view();
        assert_eq!(parsed.nodes.len(), 1);
        assert!(parsed.issues.is_empty());
        assert!(document.parsed.get().is_some());
    }
}
