//! `format NAME`: how a bank's CSV export reads, declared in the book.
//!
//! ```text
//! format chase
//!   date "Posting Date" "MM/DD/YYYY"
//!   amount Amount
//!   payee Description
//!   balance Balance
//! ```
//!
//! A format is data the book carries beside the accounts it feeds. Reading it never runs anything: each line names a
//! field of the observation and the column it comes from (by header name, or by 1-based number), and the few things
//! that vary between banks (delimiter, decimal mark, preamble, which side of the account a sign is) are one word each.
//!
//! | line | meaning |
//! |---|---|
//! | `date COLUMN ["PATTERN"]` | the date, and how it is written (default `YYYY-MM-DD`) |
//! | `amount COLUMN [flipped]` | one signed column; `flipped` when the bank counts from its own side (credit cards) |
//! | `amount COLUMN sign COLUMN "VALUE"` | an unsigned column, positive when the second column says `VALUE` |
//! | `debit COLUMN` / `credit COLUMN` | two unsigned columns |
//! | `payee COLUMN, ...` / `memo COLUMN, ...` | text columns, joined with a space |
//! | `balance COLUMN` | the running balance after the row |
//! | `id COLUMN` | the bank's own row identifier |
//! | `delimiter "x"` (or `tab`) | the field separator; default `,` |
//! | `decimal ","` | the decimal mark when it is not `.` |
//! | `skip N` | lines of preamble before the header |
//! | `headerless` | there is no header row; columns are numbers |

use axiom_model::Item;
use axiom_syntax::{Code, Diagnostic, Document, Edit, Kind as Tok, Line, Span, Token, Vocabulary, vocabulary};

use crate::pattern::DatePattern;

/// A column of an export: by its header, or by its place.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Column {
    /// A header name, matched ignoring case and surrounding space.
    Name(String),
    /// 1-based, as written.
    Index(u16),
}

/// Where the signed amount of a row comes from.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Amount {
    /// One column whose sign is the account's, or its opposite when `flipped`.
    Signed { column: Column, flipped: bool },
    /// One unsigned column, and another saying which way it went: money arrives when that cell is `arrives`.
    Directed { column: Column, direction: Column, arrives: String },
    /// Two columns, each unsigned: what arrives and what leaves.
    Split { debit: Column, credit: Column },
}

/// A declared export format.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Format {
    pub name: String,
    pub file: u32,
    /// The name as written in the book, for pointing at it.
    pub span: Span,
    pub delimiter: u8,
    /// Lines before the header (or the first row, when headerless) that are not part of the table.
    pub skip: u32,
    pub header: bool,
    /// The decimal mark: `.` or `,`.
    pub decimal: char,
    pub date: Column,
    pub pattern: DatePattern,
    pub amount: Amount,
    pub payee: Vec<Column>,
    pub memo: Vec<Column>,
    pub balance: Option<Column>,
    pub id: Option<Column>,
}

vocabulary! {
    /// The lines of a format.
    pub enum FormatLine {
        Date = "date",
        Amount = "amount",
        Debit = "debit",
        Credit = "credit",
        Payee = "payee",
        Memo = "memo",
        Balance = "balance",
        Id = "id",
        Delimiter = "delimiter",
        Decimal = "decimal",
        Skip = "skip",
        Headerless = "headerless",
    }
}

vocabulary! {
    /// How an `amount` line says which way the money goes.
    enum AmountForm {
        Flipped = "flipped",
        Sign = "sign",
    }
}

vocabulary! {
    /// A field separator written as a word.
    enum Separator {
        Tab = "tab",
    }
}

vocabulary! {
    /// Words of another tool's export that a book may write as a line of a format: OFX names its records itself.
    enum Foreign {
        Records = "records",
    }
}

/// Every `format NAME` item of a document, and what is wrong with the ones that cannot be used. A format with any
/// problem is left out whole: half a format would read an export wrongly rather than not at all.
pub fn formats(doc: &Document<'_>, file: u32) -> (Vec<Format>, Vec<Diagnostic>) {
    let mut found: Vec<Format> = Vec::new();
    let mut diagnostics = Vec::new();
    for (index, line) in doc.items() {
        let t = doc.tokens(line);
        if t[0].kind != Tok::Word || Item::of(doc.text(t[0].span)) != Some(Item::Format) {
            continue;
        }
        let Some(format) = declared(doc, file, index, &mut diagnostics) else { continue };
        match found.iter().find(|f| f.name == format.name) {
            Some(first) => diagnostics.push(
                Diagnostic::error(Code::Duplicate, format!("format `{}` is declared twice", format.name))
                    .at(file, format.span, "declared again here")
                    .with(first.file, first.span, "first declared here")
                    .help("one format has one declaration; remove one, or rename it"),
            ),
            None => found.push(format),
        }
    }
    (found, diagnostics)
}

/// The `format NAME` at line `index`, with the lines under it as its fields: a `format` item, or the `format csv`
/// a `sync` source writes in place. None, with what is wrong said, if it cannot be used.
pub(crate) fn declared(doc: &Document<'_>, file: u32, index: u32, diagnostics: &mut Vec<Diagnostic>) -> Option<Format> {
    let line = &doc.lines[index as usize];
    let before = diagnostics.len();
    let mut block = Block::new(doc, file, diagnostics);
    let name = block.name(line, doc.tokens(line))?;
    for (_, child) in doc.children(index) {
        block.line(child);
    }
    let draft = block.finish(name.1, line);
    draft.filter(|_| diagnostics.len() == before).map(|format| Format { name: name.0, ..format })
}

/// What a format block has said so far.
#[derive(Default)]
struct Draft {
    date: Option<(Column, DatePattern)>,
    amount: Option<Amount>,
    debit: Option<Column>,
    credit: Option<Column>,
    payee: Vec<Column>,
    memo: Vec<Column>,
    balance: Option<Column>,
    id: Option<Column>,
    delimiter: Option<u8>,
    decimal: Option<char>,
    skip: u32,
    headerless: bool,
}

struct Block<'a, 's> {
    doc: &'a Document<'s>,
    file: u32,
    diagnostics: &'a mut Vec<Diagnostic>,
    /// How many diagnostics there were before this block, to tell whether it has added any.
    before: usize,
    draft: Draft,
    /// Each keyword said, where; a second one is an error.
    seen: Vec<(FormatLine, Span)>,
    /// Each column named, where, and whether by header: a headerless export has none to name.
    named: Vec<(Span, bool)>,
}

impl<'a, 's> Block<'a, 's> {
    fn new(doc: &'a Document<'s>, file: u32, diagnostics: &'a mut Vec<Diagnostic>) -> Self {
        Block { doc, file, before: diagnostics.len(), diagnostics, draft: Draft::default(), seen: Vec::new(), named: Vec::new() }
    }

    fn text(&self, token: Token) -> &'s str {
        self.doc.text(token.span)
    }

    fn error(&mut self, d: Diagnostic) {
        self.diagnostics.push(d);
    }

    /// The format's name and where it is written.
    fn name(&mut self, line: &Line, t: &[Token]) -> Option<(String, Span)> {
        match t.get(1) {
            Some(k) if k.kind == Tok::Word && t.len() == 2 => Some((self.text(*k).to_owned(), k.span)),
            Some(k) if k.kind == Tok::Word => {
                let d = Diagnostic::error(Code::Format, "a format has one name").at(self.file, t[2].span, "this is not part of the name").help("write `format NAME`, then its lines indented under it");
                self.error(d);
                Some((self.text(*k).to_owned(), k.span))
            }
            _ => {
                let end = Span { start: line.span.end, end: line.span.end };
                let d = Diagnostic::error(Code::Format, "a format needs a name")
                    .at(self.file, t.get(1).map_or(line.span, |k| k.span), "a name goes here")
                    .fix("name it after the bank", vec![Edit { file: self.file, span: end, text: " bank".into() }]);
                self.error(d);
                None
            }
        }
    }

    fn line(&mut self, line: &Line) {
        let t = self.doc.tokens(line);
        let key = self.text(t[0]);
        let Some(known) = FormatLine::of(key).filter(|_| t[0].kind == Tok::Word) else {
            return self.unknown_keyword(t[0], key);
        };
        if let Some(&(_, first)) = self.seen.iter().find(|(k, _)| *k == known) {
            let d = Diagnostic::error(Code::Duplicate, format!("`{}` is said twice in this format", known.word()))
                .at(self.file, t[0].span, "said again here")
                .with(self.file, first, "first said here")
                .help(format!("a format has one `{}` line; remove one", known.word()));
            return self.error(d);
        }
        self.seen.push((known, t[0].span));
        let used = match known {
            FormatLine::Date => self.date(t),
            FormatLine::Amount => self.amount(t),
            FormatLine::Debit => self.column(t, 1, known).map(|c| {
                self.draft.debit = Some(c);
                2
            }),
            FormatLine::Credit => self.column(t, 1, known).map(|c| {
                self.draft.credit = Some(c);
                2
            }),
            FormatLine::Payee => self.columns(t, known).map(|(cs, n)| {
                self.draft.payee = cs;
                n
            }),
            FormatLine::Memo => self.columns(t, known).map(|(cs, n)| {
                self.draft.memo = cs;
                n
            }),
            FormatLine::Balance => self.column(t, 1, known).map(|c| {
                self.draft.balance = Some(c);
                2
            }),
            FormatLine::Id => self.column(t, 1, known).map(|c| {
                self.draft.id = Some(c);
                2
            }),
            FormatLine::Delimiter => self.delimiter(t),
            FormatLine::Decimal => self.decimal(t),
            FormatLine::Skip => self.skip(t),
            FormatLine::Headerless => {
                self.draft.headerless = true;
                Some(1)
            }
        };
        if let Some(extra) = used.and_then(|n| t.get(n)) {
            let d = Diagnostic::error(Code::Format, format!("`{}` is not read here", self.text(*extra)))
                .at(self.file, extra.span, format!("after the end of the `{}` line", known.word()))
                .help(usage(known));
            self.error(d);
        }
    }

    fn unknown_keyword(&mut self, token: Token, key: &str) {
        let mut d = Diagnostic::error(Code::FormatKeyword, format!("`{key}` is not a line of a format")).at(self.file, token.span, "expected a field of the export");
        for near in FormatLine::nearest(key) {
            d = d.fix(format!("did you mean `{}`?", near.word()), vec![Edit { file: self.file, span: token.span, text: near.word().to_owned() }]);
        }
        if Foreign::of(key) == Some(Foreign::Records) {
            d = d.note_that("OFX needs no format: it names its own fields, and is read as it is");
        }
        self.error(d.note_that(format!("a format's lines start with one of: {}", FormatLine::words().collect::<Vec<_>>().join(", "))));
    }

    /// One column at `t[i]`: a header name (quoted or bare), or a 1-based number.
    fn column(&mut self, t: &[Token], i: usize, key: FormatLine) -> Option<Column> {
        let Some(&k) = t.get(i) else {
            let end = t.last().map_or(Span::default(), |k| Span { start: k.span.end, end: k.span.end });
            let d = Diagnostic::error(Code::Format, format!("`{}` needs a column", key.word())).at(self.file, end, "a column goes here").help(usage(key));
            self.error(d);
            return None;
        };
        let text = self.text(k);
        let column = match k.kind {
            Tok::Text => Some(Column::Name(text.trim_matches('"').to_owned())),
            Tok::Word => Some(Column::Name(text.to_owned())),
            Tok::Number => text.parse::<u16>().ok().filter(|&n| n >= 1).map(Column::Index),
            _ => None,
        };
        if column.is_none() {
            let d = Diagnostic::error(Code::Format, format!("`{text}` is not a column")).at(self.file, k.span, "expected a header name or a column number from 1").help(usage(key));
            self.error(d);
        }
        self.named.push((k.span, matches!(column, Some(Column::Name(_)))));
        column
    }

    /// `COLUMN, COLUMN, ...` and the index of what follows.
    fn columns(&mut self, t: &[Token], key: FormatLine) -> Option<(Vec<Column>, usize)> {
        let mut found = vec![self.column(t, 1, key)?];
        let mut at = 2;
        while t.get(at).is_some_and(|k| self.text(*k) == ",") {
            found.push(self.column(t, at + 1, key)?);
            at += 2;
        }
        Some((found, at))
    }

    fn date(&mut self, t: &[Token]) -> Option<usize> {
        let column = self.column(t, 1, FormatLine::Date)?;
        let Some(&k) = t.get(2).filter(|k| matches!(k.kind, Tok::Text | Tok::Word)) else {
            self.draft.date = Some((column, DatePattern::iso()));
            return Some(2);
        };
        let spelling = self.text(k).trim_matches('"');
        match DatePattern::parse(spelling) {
            Ok(pattern) => self.draft.date = Some((column, pattern)),
            Err(why) => {
                let mut d = Diagnostic::error(Code::DatePattern, format!("the date pattern `{spelling}` {why}")).at(self.file, k.span, "this pattern");
                let upper = spelling.to_ascii_uppercase();
                if upper != spelling && DatePattern::parse(&upper).is_ok() {
                    d = d.fix(format!("fields are upper case: `{upper}`"), vec![Edit { file: self.file, span: k.span, text: format!("\"{upper}\"") }]);
                }
                self.error(d.note_that("a pattern is a year (YYYY or YY), a month (MM or M) and a day (DD or D) with separators between, like \"MM/DD/YYYY\", \"DD.MM.YYYY\" or \"YYYYMMDD\""));
            }
        }
        Some(3)
    }

    fn amount(&mut self, t: &[Token]) -> Option<usize> {
        let column = self.column(t, 1, FormatLine::Amount)?;
        match t.get(2).and_then(|k| AmountForm::of(self.text(*k))) {
            Some(AmountForm::Flipped) => self.draft.amount = Some(Amount::Signed { column, flipped: true }),
            Some(AmountForm::Sign) => {
                let direction = self.column(t, 3, FormatLine::Amount)?;
                let Some(&k) = t.get(4).filter(|k| matches!(k.kind, Tok::Text | Tok::Word | Tok::Number)) else {
                    let d = Diagnostic::error(Code::Format, "`sign` needs the value that means money arrives").at(self.file, t[2].span, "after the sign column, the value, like \"Credit\"").help(usage(FormatLine::Amount));
                    self.error(d);
                    return None;
                };
                let arrives = self.text(k).trim_matches('"').to_owned();
                self.draft.amount = Some(Amount::Directed { column, direction, arrives });
                return Some(5);
            }
            _ => {
                self.draft.amount = Some(Amount::Signed { column, flipped: false });
                return Some(2);
            }
        }
        Some(3)
    }

    fn delimiter(&mut self, t: &[Token]) -> Option<usize> {
        let k = *t.get(1)?;
        let text = self.text(k).trim_matches('"');
        let mut chars = text.chars();
        let byte = match (k.kind, Separator::of(text), chars.next(), chars.next()) {
            (Tok::Word, Some(Separator::Tab), ..) => Some(b'\t'),
            (Tok::Text, _, Some(c), None) if c.is_ascii() => Some(c as u8),
            _ => None,
        };
        match byte {
            Some(b) => self.draft.delimiter = Some(b),
            None => {
                let d = Diagnostic::error(Code::Format, format!("`{text}` is not a delimiter")).at(self.file, k.span, "expected one character in quotes, or `tab`").help(usage(FormatLine::Delimiter));
                self.error(d);
            }
        }
        Some(2)
    }

    fn decimal(&mut self, t: &[Token]) -> Option<usize> {
        let k = *t.get(1)?;
        match self.text(k).trim_matches('"') {
            mark @ ("," | ".") => self.draft.decimal = mark.chars().next(),
            other => {
                let d = Diagnostic::error(Code::Format, format!("`{other}` is not a decimal mark")).at(self.file, k.span, "expected \",\" or \".\"").help(usage(FormatLine::Decimal));
                self.error(d);
            }
        }
        Some(2)
    }

    fn skip(&mut self, t: &[Token]) -> Option<usize> {
        let k = *t.get(1)?;
        match self.text(k).parse::<u32>() {
            Ok(n) if k.kind == Tok::Number => self.draft.skip = n,
            _ => {
                let d = Diagnostic::error(Code::Format, format!("`{}` is not a number of lines", self.text(k))).at(self.file, k.span, "expected a whole number").help(usage(FormatLine::Skip));
                self.error(d);
            }
        }
        Some(2)
    }

    /// The format, if the block said enough: reports what is missing or at odds.
    fn finish(mut self, name: Span, line: &Line) -> Option<Format> {
        let draft = std::mem::take(&mut self.draft);
        let said = |key: FormatLine, seen: &[(FormatLine, Span)]| seen.iter().find(|(k, _)| *k == key).map(|&(_, s)| s);
        // What a line already said is wrong is not also reported as missing.
        let broken = self.diagnostics.len() > self.before;
        let mut incomplete = |d: Diagnostic| self.diagnostics.push(d);
        if draft.date.is_none() && !broken {
            incomplete(
                Diagnostic::error(Code::Format, "this format has no `date`")
                    .at(self.file, name, "every observation is on a day")
                    .help("add a line like `date \"Posting Date\" \"MM/DD/YYYY\"` under the format"),
            );
        }
        let amount = match (draft.amount, draft.debit, draft.credit) {
            (Some(amount), None, None) => Some(amount),
            (Some(_), ..) => {
                let (key, at) = [FormatLine::Debit, FormatLine::Credit].into_iter().find_map(|k| said(k, &self.seen).map(|s| (k, s))).expect("one of them was said");
                let mut d = Diagnostic::error(Code::Format, format!("`amount` and `{}` both say where the amount is", key.word())).at(self.file, at, "this too");
                if let Some(first) = said(FormatLine::Amount, &self.seen) {
                    d = d.with(self.file, first, "the amount is said here");
                }
                incomplete(d.help("use either one `amount` column, or a `debit` and a `credit` column"));
                None
            }
            (None, Some(debit), Some(credit)) => Some(Amount::Split { debit, credit }),
            (None, ..) if broken => None,
            (None, debit, credit) => {
                let (have, need) = if debit.is_some() { (FormatLine::Debit, FormatLine::Credit) } else { (FormatLine::Credit, FormatLine::Debit) };
                let message = if debit.is_none() && credit.is_none() { "this format has no `amount`".to_owned() } else { format!("`{}` needs a `{}` beside it", have.word(), need.word()) };
                incomplete(
                    Diagnostic::error(Code::Format, message)
                        .at(self.file, said(have, &self.seen).unwrap_or(name), "the amount of each row")
                        .help("add `amount COLUMN`, or both `debit COLUMN` and `credit COLUMN`"),
                );
                None
            }
        };
        if draft.headerless {
            let after = said(FormatLine::Headerless, &self.seen).unwrap_or(line.span);
            for &(span, _) in self.named.iter().filter(|(_, by_name)| *by_name) {
                let d = Diagnostic::error(Code::Format, "a headerless export has no header names")
                    .at(self.file, span, "this column is named")
                    .with(self.file, after, "there is no header row")
                    .help("name the column by its place, counting from 1: `amount 3`");
                incomplete(d);
            }
        }
        let (column, pattern) = draft.date?;
        Some(Format {
            name: String::new(),
            file: self.file,
            span: name,
            delimiter: draft.delimiter.unwrap_or(b','),
            skip: draft.skip,
            header: !draft.headerless,
            decimal: draft.decimal.unwrap_or('.'),
            date: column,
            pattern,
            amount: amount?,
            payee: draft.payee,
            memo: draft.memo,
            balance: draft.balance,
            id: draft.id,
        })
    }
}

/// How a line is written, for the end of an error.
fn usage(line: FormatLine) -> String {
    let key = line.word();
    let form = match line {
        FormatLine::Date => "date COLUMN \"PATTERN\"",
        FormatLine::Amount => "amount COLUMN [flipped | sign COLUMN \"VALUE\"]",
        FormatLine::Debit | FormatLine::Credit | FormatLine::Balance | FormatLine::Id => return format!("write `{key} COLUMN`: a header name or a column number"),
        FormatLine::Payee | FormatLine::Memo => return format!("write `{key} COLUMN, COLUMN, ...`: the columns are joined with a space"),
        FormatLine::Delimiter => "delimiter \";\"  (or `tab`)",
        FormatLine::Decimal => "decimal \",\"",
        FormatLine::Skip => "skip N",
        FormatLine::Headerless => key,
    };
    format!("write it as `{form}`")
}
