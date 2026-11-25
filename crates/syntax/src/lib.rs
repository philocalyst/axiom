//! Source text as lines and tokens, losslessly.
//!
//! The language is made of lines (LANGUAGE §2): a line in column 0 starts an item, deeper lines belong to the item
//! above them, and a line says one thing. So the whole syntax tree of a file is one flat table of lines, each with its
//! indentation, its parent and its tokens, and a table of tokens, each a kind and a span. Nothing is copied: a token's
//! text is a slice of the source. Lines are found with `memchr`.
//!
//! The syntax knows no meaning. `checking -> market 120.40 USD ^groceries-1` is a word, an arrow, a word, a number, a
//! word and a code; that the first word is a place and the number an amount of the commodity after it is the model's
//! reading (the codex rewrite assessment's first law: a new domain adds no parser production).

use std::ops::Range;

#[derive(Clone, Copy, Default, PartialEq, Eq, Hash, Debug)]
pub struct Span {
    pub start: u32,
    pub end: u32,
}

impl Span {
    pub const fn range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }
}

/// The signs that stand for a commodity in other tools' amounts (`$12`, `12€`). The lexer reads each as a mark, for the
/// model to say what an amount is written as.
pub const CURRENCY_SIGNS: &str = "$€£¥₹₩₽₺₪₫฿₴";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A name or a keyword: `checking`, `us/401k`, `USD`, `monthly`.
    Word,
    /// `120.40`, `-3`, `1_000`, `3.8%`.
    Number,
    /// `2026-01-12`, and shorter dates a folder or heading completes: `2026-03`, `15`.
    Date,
    /// `"Cash back"`, quotes included.
    Text,
    /// `^groceries-1`: an identity an event carries, settled or named by later lines.
    Code,
    /// `#rent`: a purpose.
    Purpose,
    /// `->`
    To,
    /// `<-`
    From,
    /// `=`, `@`, `?`, `(`, `)`, `:`, `,`, `|`, `/`, `!`, `*`, `+`, `-`, `<`, `>`, `<=`, `>=`, `==`, `!=`, `..`, and the
    /// signs the model knows another way to write: [`CURRENCY_SIGNS`], `→` and `←`.
    Mark,
    /// `/// …` a doc comment, kept apart from a plain comment, which is not a token at all.
    Doc,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Token {
    pub kind: Kind,
    pub span: Span,
}

/// One line that says something: blank lines and comment-only lines are not lines here.
#[derive(Clone, Debug)]
pub struct Line {
    pub indent: u32,
    pub span: Span,
    pub tokens: Range<u32>,
    /// The nearest earlier line with less indentation: the item or block this line belongs to.
    pub parent: Option<u32>,
}

/// A source file, read.
#[derive(Clone, Debug)]
pub struct Document<'s> {
    pub source: &'s str,
    pub lines: Vec<Line>,
    pub tokens: Vec<Token>,
    pub problems: Vec<Problem>,
}

/// Something the lexer could not read: a stray character, an unterminated string. The line around it still reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub span: Span,
    pub message: String,
    /// What the span says in the diagnostic.
    pub label: &'static str,
    /// The one edit that mends it, when there is one way to.
    pub mend: Option<Mend>,
}

/// The edit that mends a [`Problem`]: `text` goes where `at` is, and an empty `at` inserts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mend {
    pub title: &'static str,
    pub at: Span,
    pub text: &'static str,
}

impl Problem {
    /// The problem as an error about `file`, with its mend as a fix, since it is a correction of what was evidently meant.
    pub fn diagnostic(&self, file: u32) -> Diagnostic {
        let d = Diagnostic::error(Code::Syntax, self.message.clone()).at(file, self.span, self.label);
        match &self.mend {
            Some(mend) => d.fix(mend.title, vec![Edit { file, span: mend.at, text: mend.text.to_owned() }]),
            None => d,
        }
    }
}

impl<'s> Document<'s> {
    pub fn parse(source: &'s str) -> Document<'s> {
        let mut doc = Document { source, lines: Vec::new(), tokens: Vec::new(), problems: Vec::new() };
        let bytes = source.as_bytes();
        let mut stack: Vec<(u32, u32)> = Vec::new(); // (indent, line) of the open ancestors
        let mut start = 0usize;
        while start < bytes.len() {
            let end = memchr::memchr(b'\n', &bytes[start..]).map_or(bytes.len(), |i| start + i);
            let text = &bytes[start..end];
            let indent = text.iter().take_while(|&&b| b == b' ' || b == b'\t').count();
            let first = doc.tokens.len() as u32;
            lex(source, start + indent, end, &mut doc.tokens, &mut doc.problems);
            let last = doc.tokens.len() as u32;
            if last > first {
                while stack.last().is_some_and(|&(i, _)| i >= indent as u32) {
                    stack.pop();
                }
                let index = doc.lines.len() as u32;
                let trimmed = end - text.iter().rev().take_while(|b| b.is_ascii_whitespace()).count();
                doc.lines.push(Line {
                    indent: indent as u32,
                    span: Span { start: (start + indent) as u32, end: trimmed.max(start + indent) as u32 },
                    tokens: first..last,
                    parent: stack.last().map(|&(_, line)| line),
                });
                stack.push((indent as u32, index));
            }
            start = end + 1;
        }
        doc
    }

    pub fn text(&self, span: Span) -> &'s str {
        &self.source[span.range()]
    }

    pub fn tokens(&self, line: &Line) -> &[Token] {
        &self.tokens[line.tokens.start as usize..line.tokens.end as usize]
    }

    /// The lines directly under line `index`.
    pub fn children(&self, index: u32) -> impl Iterator<Item = (u32, &Line)> {
        let start = index as usize + 1;
        self.lines[start..]
            .iter()
            .enumerate()
            .take_while(move |(_, l)| l.indent > self.lines[index as usize].indent)
            .filter(move |(_, l)| l.parent == Some(index))
            .map(move |(i, l)| ((start + i) as u32, l))
    }

    /// The items: lines in column 0.
    pub fn items(&self) -> impl Iterator<Item = (u32, &Line)> {
        self.lines.iter().enumerate().filter(|(_, l)| l.parent.is_none()).map(|(i, l)| (i as u32, l))
    }
}

fn word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'/' | b'%' | b'\'')
}

/// A quote with no closing quote on its line, `"Cash back`: the text runs to the end of the line, short of a comment
/// after it, and that is where the quote that closes it goes.
///
/// `2026-01-08 checking -> grocer 12 USD "unclosed // note` is mended as `"unclosed" // note`.
fn unclosed_quote(source: &str, quote: usize, end: usize) -> Problem {
    let text = &source.as_bytes()[quote + 1..end];
    let comment = (1..text.len()).find(|&i| text[i - 1].is_ascii_whitespace() && (text[i] == b';' || text[i..].starts_with(b"//")));
    let close = (quote + 1 + text[..comment.unwrap_or(text.len())].trim_ascii_end().len()) as u32;
    Problem {
        span: Span { start: quote as u32, end: quote as u32 + 1 },
        message: "the quote opened here is never closed".to_owned(),
        label: "the text runs to the end of the line",
        mend: Some(Mend { title: "close it at the end of the line", at: Span { start: close, end: close }, text: "\"" }),
    }
}

fn lex(source: &str, mut at: usize, end: usize, tokens: &mut Vec<Token>, problems: &mut Vec<Problem>) {
    let bytes = source.as_bytes();
    let mut push = |kind: Kind, start: usize, stop: usize| {
        tokens.push(Token { kind, span: Span { start: start as u32, end: stop as u32 } });
    };
    while at < end {
        let b = bytes[at];
        let rest = &bytes[at..end];
        if b.is_ascii_whitespace() {
            at += 1;
        } else if rest.starts_with(b"///") {
            push(Kind::Doc, at, end);
            return;
        } else if rest.starts_with(b"//") || b == b';' {
            return; // a comment runs to the end of the line and is no token
        } else if b == b'"' {
            match memchr::memchr(b'"', &bytes[at + 1..end]) {
                Some(close) => {
                    push(Kind::Text, at, at + close + 2);
                    at += close + 2;
                }
                None => {
                    problems.push(unclosed_quote(source, at, end));
                    return;
                }
            }
        } else if rest.starts_with(b"...") || rest.starts_with(b"..") {
            let width = if rest.starts_with(b"...") { 3 } else { 2 };
            push(Kind::Mark, at, at + width);
            at += width;
        } else if rest.starts_with(b"->") {
            push(Kind::To, at, at + 2);
            at += 2;
        } else if rest.starts_with(b"<-") {
            push(Kind::From, at, at + 2);
            at += 2;
        } else if b == b'^' || b == b'#' {
            let stop = at + 1 + rest[1..].iter().take_while(|&&b| word_byte(b)).count();
            push(if b == b'^' { Kind::Code } else { Kind::Purpose }, at, stop);
            at = stop;
        } else if b.is_ascii_digit() || (b == b'-' || b == b'+' || b == b'.') && rest.get(1).is_some_and(u8::is_ascii_digit) {
            let mut stop = at + 1 + rest[1..].iter().take_while(|&&b| b.is_ascii_digit() || matches!(b, b'_' | b'.' | b',' | b'-' | b'%')).count();
            // `401k`, `529-plan`: a name that starts with digits is still a name.
            if b.is_ascii_digit() && bytes[stop..end].first().is_some_and(u8::is_ascii_alphabetic) {
                let stop = stop + bytes[stop..end].iter().take_while(|&&b| word_byte(b)).count();
                push(Kind::Word, at, stop);
                at = stop;
                continue;
            }
            // A comma or a dash that ends the run separates what follows (`on 15, last`, `date(y, 4, 15)`): within a
            // number it groups digits, never at its end.
            while stop > at + 1 && matches!(bytes[stop - 1], b',' | b'-') {
                stop -= 1;
            }
            // A run of digits and dashes in date shape (`2026-03-15`, `2026-03`) is a date; anything else a number.
            let text = &bytes[at..stop];
            let date = text.len() >= 7 && text[4] == b'-' && text.iter().all(|&b| b.is_ascii_digit() || b == b'-');
            let stop = if !date && text.ends_with(b"..") { stop - 2 } else { stop };
            push(if date { Kind::Date } else { Kind::Number }, at, stop);
            at = stop;
        } else if b.is_ascii_alphabetic() || b == b'_' {
            let stop = at + rest.iter().take_while(|&&b| word_byte(b)).count();
            push(Kind::Word, at, stop);
            at = stop;
        } else {
            let two = rest.get(..2).unwrap_or(&[]);
            let width = if matches!(two, b"<=" | b">=" | b"==" | b"!=" | b"..") { 2 } else { 1 };
            let c = source[at..].chars().next().unwrap_or_default();
            if b.is_ascii() && b"=@?():,|/!*+-<>{}[]$".contains(&b) {
                push(Kind::Mark, at, at + width);
                at += width;
            } else if CURRENCY_SIGNS.contains(c) || matches!(c, '→' | '←') {
                push(Kind::Mark, at, at + c.len_utf8());
                at += c.len_utf8();
            } else {
                let span = Span { start: at as u32, end: (at + c.len_utf8()) as u32 };
                problems.push(Problem { span, message: format!("`{c}` means nothing here"), label: "not part of a name, a number or a sign", mend: None });
                at += c.len_utf8();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds<'s>(doc: &Document<'s>, line: usize) -> Vec<(Kind, &'s str)> {
        doc.tokens(&doc.lines[line]).iter().map(|t| (t.kind, doc.text(t.span))).collect()
    }

    #[test]
    fn a_book_reads_as_lines_and_tokens() {
        let doc = Document::parse(
            "base USD\n\n// a comment\naccount checking : bank\n  /// The main account.\n  holds USD\n2026-01-12 checking -> market 120.40 USD ^groceries-1 #food\n2026-01-25 checking -> landlord (80 USD) ^check-1\n2026-01-31 checking = 9_399.60 USD\n",
        );
        assert_eq!(doc.lines.len(), 7);
        assert_eq!(doc.items().count(), 5);
        assert_eq!(doc.children(1).count(), 2);
        assert_eq!(
            kinds(&doc, 4),
            [
                (Kind::Date, "2026-01-12"),
                (Kind::Word, "checking"),
                (Kind::To, "->"),
                (Kind::Word, "market"),
                (Kind::Number, "120.40"),
                (Kind::Word, "USD"),
                (Kind::Code, "^groceries-1"),
                (Kind::Purpose, "#food")
            ]
        );
        assert_eq!(kinds(&doc, 5)[4..7], [(Kind::Mark, "("), (Kind::Number, "80"), (Kind::Word, "USD")]);
        assert_eq!(kinds(&doc, 2), [(Kind::Doc, "/// The main account.")]);
        assert!(doc.problems.is_empty());
    }

    #[test]
    fn every_line_keeps_its_bytes() {
        let source = "2026-02-01 payroll -> checking 3_000 USD / acme \"January\"\n  -> 401k 250 USD #pre-tax-deferral\n";
        let doc = Document::parse(source);
        assert_eq!(doc.text(doc.lines[1].span), "-> 401k 250 USD #pre-tax-deferral");
        assert_eq!(doc.lines[1].parent, Some(0));
        assert!(kinds(&doc, 0).contains(&(Kind::Mark, "/")) && kinds(&doc, 0).contains(&(Kind::Text, "\"January\"")));
    }

    /// The one problem of `source`, and the text that closing the quote would write.
    fn mended(source: &str) -> (Problem, String) {
        let doc = Document::parse(source);
        let [problem] = &doc.problems[..] else { panic!("{:?}", doc.problems) };
        let mend = problem.mend.as_ref().expect("a quote that is never closed has a mend");
        let mut mended = source.to_owned();
        mended.replace_range(mend.at.range(), mend.text);
        (problem.clone(), mended)
    }

    #[test]
    fn a_quote_never_closed_is_said_at_the_quote_and_closed_at_the_end_of_the_line() {
        let source = "2026-01-08 checking -> grocer 12 USD \"unclosed   \n2026-01-09 checking -> grocer 5 USD\n";
        let (problem, mended) = mended(source);
        let quote = source.find('"').unwrap() as u32;
        assert_eq!(problem.span, Span { start: quote, end: quote + 1 });
        assert_eq!(problem.message, "the quote opened here is never closed");
        assert_eq!(problem.label, "the text runs to the end of the line");
        assert_eq!(problem.mend.as_ref().map(|m| m.title), Some("close it at the end of the line"));
        assert_eq!(mended, "2026-01-08 checking -> grocer 12 USD \"unclosed\"   \n2026-01-09 checking -> grocer 5 USD\n");
        assert_eq!(Document::parse(&mended).problems, [], "the mended line reads");
    }

    #[test]
    fn a_quote_never_closed_is_closed_before_a_comment_and_the_line_before_it_still_reads() {
        for comment in ["// a note", "; a note"] {
            let (_, mended) = mended(&format!("2026-01-08 checking -> grocer 12 USD \"unclosed {comment}\n"));
            assert_eq!(mended, format!("2026-01-08 checking -> grocer 12 USD \"unclosed\" {comment}\n"));
        }
        let doc = Document::parse("2026-01-08 checking -> grocer 12 USD \"unclosed\n");
        assert_eq!(kinds(&doc, 0).last(), Some(&(Kind::Word, "USD")), "what came before the quote is read");
        let (_, mended) = mended("2026-01-08 checking -> grocer 12 USD \"\n");
        assert_eq!(mended, "2026-01-08 checking -> grocer 12 USD \"\"\n", "an empty text is closed where it opens");
    }

    #[test]
    fn the_signs_of_other_tools_are_marks_and_any_other_character_is_a_problem() {
        let doc = Document::parse("2026-01-12 checking → grocer €12 12₹\n");
        let signs: Vec<&str> = kinds(&doc, 0).into_iter().filter(|(kind, _)| *kind == Kind::Mark).map(|(_, text)| text).collect();
        assert_eq!(signs, ["→", "€", "₹"]);
        assert!(doc.problems.is_empty());
        let doc = Document::parse("2026-01-12 checking -> café 12 USD\n");
        let [problem] = &doc.problems[..] else { panic!("{:?}", doc.problems) };
        assert_eq!((doc.text(problem.span), problem.message.as_str(), problem.mend.is_none()), ("é", "`é` means nothing here", true));
    }
}

pub mod code;
pub mod diag;
pub mod format;
pub mod vocab;
pub use code::Code;
pub use diag::{Diagnostic, Edit, Help, Label, Severity, nearest};
pub use vocab::{Offered, Vocabulary};
