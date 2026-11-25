//! `sync NAME`: where a book's journal comes from.
//!
//! ```text
//! sync checking
//!   read    "imports/chase-checking-*.csv"
//!   format  csv
//!     date    "Posting Date" "MM/DD/YYYY"
//!     amount  "Amount"
//!     memo    "Description"
//!
//! sync prices
//!   run     quotes {units} --since {since}
//!   into    prices/{year}.ax
//! ```
//!
//! A source is either files a bank gave (`read`, read by a `format`) or a command (`run`) whose output is Axiom text
//! for the file `into` names. Declaring one reads nothing and runs nothing: a source is data, and the command line
//! does the reading and, only when asked, the running.
//!
//! | line | meaning |
//! |---|---|
//! | `read "GLOB"` | export files under the project folder; `*` and `?` stand within one path segment |
//! | `format NAME` | how they read: `ofx`, a `format` the book declares, or `format csv` with its lines under it |
//! | `run COMMAND ARG…` | a program and its arguments, run from the project folder, without a shell |
//! | `into "PATH"` | the file a command's output is for |
//!
//! The name of a `read` source is the account its files are of. A command's arguments may hold `{units}` (the
//! commodities the book prices, each its own argument), `{since}` (the day after the latest day the `into` file
//! already dates), `{year}` and `{today}`; the path may hold `{year}` and `{today}`.

use axiom_core::Day;
use axiom_engine::Place;
use axiom_model::{Book, Item};
use axiom_syntax::{Code, Diagnostic, Document, Edit, Kind as Tok, Line, Span, Token, Vocabulary, nearest, vocabulary};

use crate::format::{self, Format};
use crate::glob::{Glob, relative};

/// A source the book declares.
#[derive(Clone, Debug)]
pub struct Connector {
    pub name: String,
    pub file: u32,
    /// The name as written in the book, for pointing at it.
    pub span: Span,
    pub origin: Origin,
}

#[derive(Clone, Debug)]
pub enum Origin {
    /// Files of an account, read by `reader`.
    Files { account: Place, glob: Glob, reader: Reader },
    /// A command whose output is Axiom text.
    Command(Run),
}

/// How the files of a source read.
#[derive(Clone, Debug)]
pub enum Reader {
    /// OFX or QFX, which name their own fields.
    Ofx,
    /// CSV, by a format the book declares.
    Csv(Box<Format>),
}

/// A command a source runs, and the file its output is for.
#[derive(Clone, Debug)]
pub struct Run {
    pub program: String,
    arguments: Vec<Argument>,
    into: Template,
}

#[derive(Clone, Debug)]
enum Argument {
    /// `{units}`: one argument for each commodity.
    Units,
    Text(Template),
}

/// The values a command's placeholders take.
#[derive(Clone, Copy, Debug)]
pub struct Fill<'a> {
    /// The commodities the book prices, by name.
    pub units: &'a [String],
    pub since: Day,
    pub today: Day,
}

impl Run {
    /// The file the output is for, with `{year}` and `{today}` filled.
    pub fn target(&self, today: Day) -> String {
        self.into.fill(|hole| match hole {
            Hole::Year => today.year().to_string(),
            Hole::Today => today.to_string(),
            Hole::Since => unreachable!("a path that holds `{{since}}` is refused when it is read"),
        })
    }

    /// The program's arguments, every placeholder filled.
    pub fn arguments(&self, fill: &Fill<'_>) -> Vec<String> {
        let value = |hole| match hole {
            Hole::Since => fill.since.to_string(),
            Hole::Year => fill.today.year().to_string(),
            Hole::Today => fill.today.to_string(),
        };
        self.arguments
            .iter()
            .flat_map(|argument| match argument {
                Argument::Units => fill.units.to_vec(),
                Argument::Text(template) => vec![template.fill(value)],
            })
            .collect()
    }
}

vocabulary! {
    /// What a placeholder in a template stands for: `prices/{year}.ax`.
    enum Hole {
        Since = "since",
        Year = "year",
        Today = "today",
    }
}

vocabulary! {
    /// A placeholder that is an argument of its own, never part of a template: it stands for several words.
    enum Spread {
        Units = "units",
    }
}

/// A piece of a template: text as written, or a placeholder.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Part {
    Text(String),
    Hole(Hole),
}

/// Text with placeholders in it: `prices/{year}.ax`.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Template(Vec<Part>);

impl Template {
    /// The template written in `text`; the error says what is wrong with it, ready to follow `` `text` ``.
    fn parse(text: &str) -> Result<Template, String> {
        let mut parts = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            let close = rest[open..].find('}').ok_or("has a `{` that is never closed with `}`")? + open;
            let name = &rest[open + 1..close];
            let hole = match (Hole::of(name), Spread::of(name)) {
                (Some(hole), _) => hole,
                (None, Some(_)) => return Err("has `{units}`, which is several words: it can only be an argument of its own".into()),
                (None, None) => {
                    let near = Hole::nearest(name);
                    return Err(format!("has `{{{name}}}`, which is not a placeholder{}", near.first().map_or(String::new(), |n| format!("; did you mean `{{{}}}`?", n.word()))));
                }
            };
            if open > 0 {
                parts.push(Part::Text(rest[..open].to_owned()));
            }
            parts.push(Part::Hole(hole));
            rest = &rest[close + 1..];
        }
        if !rest.is_empty() {
            parts.push(Part::Text(rest.to_owned()));
        }
        Ok(Template(parts))
    }

    fn mentions(&self, hole: Hole) -> bool {
        self.0.contains(&Part::Hole(hole))
    }

    fn fill(&self, value: impl Fn(Hole) -> String) -> String {
        self.0
            .iter()
            .map(|part| match part {
                Part::Text(text) => text.clone(),
                Part::Hole(hole) => value(*hole),
            })
            .collect()
    }
}

/// The commodities the book prices, by name: what `{units}` stands for.
pub fn units(book: &Book) -> Vec<String> {
    let mut names: Vec<String> = book.prices.iter().map(|p| book.unit_name(p.unit).to_owned()).collect();
    names.sort();
    names.dedup();
    names
}

/// What `{since}` is: the day after the latest day the target file dates, or, when it dates none, the day the
/// books begin. `target` is the file's text, if there is one.
pub fn since(book: &Book, target: Option<&str>) -> Day {
    target.and_then(latest_day).map_or(book.begins, |day| day.add_days(1))
}

/// The latest day a file dates: the latest full date a line of it begins with.
fn latest_day(text: &str) -> Option<Day> {
    let doc = Document::parse(text);
    doc.lines.iter().map(|line| doc.tokens(line)[0]).filter(|t| t.kind == Tok::Date).filter_map(|t| Day::parse(doc.text(t.span).as_bytes())).max()
}

/// The entries of `produced`, whole with the lines under them, that `existing` does not already hold. An entry is
/// held when a line of `existing` begins with the same day and subject (`2026-03-20 VTI`): what is written is not
/// changed by what a command says later.
pub fn new_entries(existing: &str, produced: &str) -> String {
    let key = |doc: &Document<'_>, line: &Line| {
        let t = doc.tokens(line);
        t.iter().take(2).map(|k| doc.text(k.span)).collect::<Vec<_>>().join(" ")
    };
    let before = Document::parse(existing);
    let held: Vec<String> = before.items().map(|(_, line)| key(&before, line)).collect();
    let doc = Document::parse(produced);
    let items: Vec<(u32, &Line)> = doc.items().collect();
    let mut kept = String::new();
    for (i, (_, line)) in items.iter().enumerate() {
        if !held.contains(&key(&doc, line)) {
            let end = items.get(i + 1).map_or(produced.len(), |(_, next)| next.span.start as usize);
            kept.push_str(produced[line.span.start as usize..end].trim_end());
            kept.push('\n');
        }
    }
    kept
}

/// What the sources are read against: the book, the formats it declares, and the names of those std declares.
pub(crate) struct Context<'a> {
    pub book: &'a Book,
    pub formats: &'a [Format],
    pub std: &'a [String],
}

vocabulary! {
    /// The lines of a source, and what each says.
    pub enum SourceLine {
        Read = "read" => "the export files of the account: a path, `*` standing within one segment",
        Format = "format" => "how the files read: `ofx`, a format the book declares, or `csv` with its lines under it",
        Run = "run" => "a program and its arguments, run from the project folder",
        Into = "into" => "the file a command's output is for",
    }
}

vocabulary! {
    /// The formats a source names without the book declaring them.
    pub enum Builtin {
        Csv = "csv",
        Ofx = "ofx",
    }
}

/// A word of the tail of a line, as written with its quotes taken off, and where.
struct Word {
    text: String,
    span: Span,
}

/// The words of `text`, which starts at `start` in its file: separated by space, or one string in quotes; the
/// comment at the end is not part of them.
fn split_words(text: &str, start: u32) -> Vec<Word> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(skipped) = text[at..].find(|c: char| !c.is_whitespace()) {
        at += skipped;
        let tail = &text[at..];
        if tail.starts_with("//") || tail.starts_with(';') {
            break;
        }
        let (word, taken) = match tail.strip_prefix('"') {
            // A quote never closed stays in the word, for the path to be refused with it.
            Some(inside) => inside.find('"').map_or((tail, tail.len()), |close| (&inside[..close], close + 2)),
            None => {
                let n = tail.find(char::is_whitespace).unwrap_or(tail.len());
                (&tail[..n], n)
            }
        };
        found.push(Word { text: word.to_owned(), span: Span { start: start + at as u32, end: start + (at + taken) as u32 } });
        at += taken;
    }
    found
}

/// What a `format` line of a source asks for.
enum Wanted {
    /// `format csv` with its lines under it.
    Inline(Box<Format>),
    Named(String, Span),
}

/// What a source has said so far.
#[derive(Default)]
struct Draft {
    read: Option<Word>,
    format: Option<Wanted>,
    run: Option<Vec<Word>>,
    into: Option<Word>,
    /// Each keyword said, where; a second one is an error.
    seen: Vec<(SourceLine, Span)>,
}

/// Every `sync` item of `doc`, and what is wrong with the ones that cannot be used. A source with any problem is left
/// out whole: half a source would read the wrong files or run the wrong command.
pub(crate) fn read(ctx: &Context<'_>, doc: &Document<'_>, file: u32, diagnostics: &mut Vec<Diagnostic>) -> Vec<Connector> {
    let mut found: Vec<Connector> = Vec::new();
    for (index, line) in doc.items() {
        let t = doc.tokens(line);
        if t[0].kind != Tok::Word || Item::of(doc.text(t[0].span)) != Some(Item::Sync) {
            continue;
        }
        let before = diagnostics.len();
        let mut item = Block { ctx, doc, file, diagnostics };
        let connector = item.connector(index, line);
        let Some(connector) = connector.filter(|_| item.diagnostics.len() == before) else { continue };
        match found.iter().find(|c| c.name == connector.name) {
            Some(first) => diagnostics.push(
                Diagnostic::error(Code::Sync, format!("source `{}` is declared twice", connector.name))
                    .at(file, connector.span, "declared again here")
                    .with(file, first.span, "first declared here")
                    .help("one source has one declaration; remove one, or rename it"),
            ),
            None => found.push(connector),
        }
    }
    found
}

struct Block<'a, 's> {
    ctx: &'a Context<'a>,
    doc: &'a Document<'s>,
    file: u32,
    diagnostics: &'a mut Vec<Diagnostic>,
}

impl Block<'_, '_> {
    fn error(&mut self, d: Diagnostic) {
        self.diagnostics.push(d);
    }

    fn connector(&mut self, index: u32, line: &Line) -> Option<Connector> {
        let t = self.doc.tokens(line);
        let (name, span) = match t.get(1) {
            Some(k) if k.kind == Tok::Word => (self.doc.text(k.span).to_owned(), k.span),
            _ => {
                let end = Span { start: line.span.end, end: line.span.end };
                let d = Diagnostic::error(Code::Sync, "a source needs a name").at(self.file, t.get(1).map_or(end, |k| k.span), "a name goes here");
                self.error(d.help("name the account its files are of (`sync checking`), or what a command produces (`sync prices`)"));
                return None;
            }
        };
        if let Some(extra) = t.get(2) {
            let d = Diagnostic::error(Code::Sync, "a source has one name").at(self.file, extra.span, "this is not part of the name");
            self.error(d.help("write `sync NAME`, then its lines indented under it"));
        }
        let mut draft = Draft::default();
        for (child_index, child) in self.doc.children(index) {
            self.line(&mut draft, child_index, child);
        }
        let origin = self.origin(draft, name.as_str(), span)?;
        Some(Connector { name, file: self.file, span, origin })
    }

    /// One line under the source, put in the draft.
    fn line(&mut self, draft: &mut Draft, index: u32, line: &Line) {
        let c = self.doc.tokens(line);
        if c[0].kind == Tok::Doc {
            return;
        }
        let key = self.doc.text(c[0].span);
        let Some(known) = SourceLine::of(key) else {
            let mut d = Diagnostic::error(Code::SyncLine, format!("`{key}` is not a line of a source")).at(self.file, c[0].span, "expected `read`, `format`, `run` or `into`");
            for near in SourceLine::nearest(key) {
                d = d.fix(format!("did you mean `{}`?", near.word()), vec![Edit { file: self.file, span: c[0].span, text: near.word().to_owned() }]);
            }
            return self.error(d);
        };
        if let Some(&(_, first)) = draft.seen.iter().find(|(k, _)| *k == known) {
            let d = Diagnostic::error(Code::Duplicate, format!("`{}` is said twice in this source", known.word())).at(self.file, c[0].span, "said again here").with(self.file, first, "first said here");
            return self.error(d.help(format!("a source has one `{}` line; remove one", known.word())));
        }
        draft.seen.push((known, c[0].span));
        let tail = split_words(&self.doc.source[c[0].span.end as usize..line.span.end as usize], c[0].span.end);
        match known {
            SourceLine::Read => draft.read = self.one(known.word(), c[0].span, tail, "a path like \"imports/chase-*.csv\""),
            SourceLine::Into => draft.into = self.one(known.word(), c[0].span, tail, "a path like \"prices/{year}.ax\""),
            SourceLine::Run => {
                if tail.is_empty() {
                    let d = Diagnostic::error(Code::Sync, "`run` needs a command").at(self.file, c[0].span, "a program and its arguments go after this");
                    self.error(d.help("write `run quotes {units} --since {since}`"));
                } else {
                    draft.run = Some(tail);
                }
            }
            SourceLine::Format => draft.format = self.format(index, c),
        }
    }

    /// The one word a line takes.
    fn one(&mut self, key: &str, at: Span, mut tail: Vec<Word>, expected: &str) -> Option<Word> {
        if tail.len() > 1 {
            let d = Diagnostic::error(Code::Sync, format!("`{key}` takes one path, and this is another")).at(self.file, tail[1].span, "not read");
            self.error(d.help("a path with spaces in it is written in quotes"));
            return None;
        }
        if tail.is_empty() {
            let d = Diagnostic::error(Code::Sync, format!("`{key}` needs a path")).at(self.file, at, format!("expected {expected}"));
            self.error(d);
        }
        tail.pop()
    }

    fn format(&mut self, index: u32, c: &[Token]) -> Option<Wanted> {
        let Some(name) = c.get(1).filter(|k| k.kind == Tok::Word) else {
            let d = Diagnostic::error(Code::Sync, "`format` needs a name").at(self.file, c[0].span, "the format that reads these files goes after this");
            self.error(d.help("`format ofx`, the name of a `format` the book declares, or `format csv` with its lines under it"));
            return None;
        };
        let text = self.doc.text(name.span);
        if Builtin::of(text) == Some(Builtin::Csv) && self.doc.children(index).next().is_some() {
            return format::declared(self.doc, self.file, index, self.diagnostics).map(|format| Wanted::Inline(Box::new(format)));
        }
        Some(Wanted::Named(text.to_owned(), name.span))
    }

    /// The origin the draft describes, if it describes one.
    fn origin(&mut self, draft: Draft, name: &str, span: Span) -> Option<Origin> {
        let said = |keys: [SourceLine; 2]| draft.seen.iter().find(|(k, _)| keys.contains(k)).map(|&(_, s)| s);
        match (said([SourceLine::Read, SourceLine::Format]), said([SourceLine::Run, SourceLine::Into])) {
            (Some(files), Some(command)) => {
                let d = Diagnostic::error(Code::Sync, "a source reads files or runs a command, not both").at(self.file, command, "this is a command's line").with(self.file, files, "and this is a file's");
                self.error(d.help("declare a source for each"));
                None
            }
            (None, None) => {
                let d = Diagnostic::error(Code::Sync, format!("source `{name}` neither reads files nor runs a command")).at(self.file, span, "it has no `read` and no `run`");
                self.error(d.help("under it, `read \"imports/*.csv\"` with a `format`, or `run COMMAND` with `into \"PATH\"`"));
                None
            }
            (Some(_), None) => self.files(draft, name, span),
            (None, Some(_)) => self.command(draft),
        }
    }

    fn files(&mut self, draft: Draft, name: &str, span: Span) -> Option<Origin> {
        // A line that was said and is wrong has been reported already; only what was never said is missing.
        let said = |key: SourceLine| draft.seen.iter().any(|(k, _)| *k == key);
        if !said(SourceLine::Read) {
            let d = Diagnostic::error(Code::Sync, format!("source `{name}` has a format but no files")).at(self.file, span, "it has no `read`");
            self.error(d.help("add `read \"imports/*.csv\"` under it"));
        }
        if !said(SourceLine::Format) {
            let d = Diagnostic::error(Code::Sync, format!("how are the files of `{name}` read?")).at(self.file, span, "it has no `format`");
            self.error(d.help("add `format ofx`, the name of a `format` the book declares, or `format csv` with its lines under it"));
        }
        let (read, wanted) = (draft.read, draft.format);
        let account = self.account(name, span);
        let glob = read.and_then(|read| Glob::parse(&read.text).map_err(|why| self.error(Diagnostic::error(Code::Sync, format!("the path `{}` {why}", read.text)).at(self.file, read.span, "this path"))).ok());
        let reader = wanted.and_then(|wanted| self.reader(wanted));
        Some(Origin::Files { account: account?, glob: glob?, reader: reader? })
    }

    /// The account a source is of: a place of the owner's.
    fn account(&mut self, name: &str, span: Span) -> Option<Place> {
        let book = self.ctx.book;
        match book.place(name) {
            Some(place) if book.owned(place) => Some(place),
            found => {
                let message = if found.is_some() { format!("`{name}` is a party, not an account of yours") } else { format!("no account is called `{name}`") };
                let mut d = Diagnostic::error(Code::Sync, message).at(self.file, span, "the files of a source are of an account of yours");
                let owned: Vec<&str> = (0..book.places.len() as u32).map(Place).filter(|&p| book.owned(p)).map(|p| book.place_name(p)).collect();
                for near in nearest(name, owned.iter().copied()) {
                    d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: self.file, span, text: near.to_owned() }]);
                }
                self.error(d);
                None
            }
        }
    }

    fn reader(&mut self, wanted: Wanted) -> Option<Reader> {
        let (name, span) = match wanted {
            Wanted::Inline(format) => return Some(Reader::Csv(format)),
            Wanted::Named(name, span) => (name, span),
        };
        let ctx = self.ctx;
        if let Some(format) = ctx.formats.iter().find(|f| f.name == name) {
            return Some(Reader::Csv(Box::new(format.clone())));
        }
        if Builtin::of(&name) == Some(Builtin::Ofx) && ctx.std.contains(&name) {
            return Some(Reader::Ofx);
        }
        let d = if ctx.std.contains(&name) {
            Diagnostic::error(Code::NotYet, format!("`{name}` is declared by std, but this version reads only OFX among the tagged exports")).at(self.file, span, "not read")
        } else if Builtin::of(&name) == Some(Builtin::Csv) {
            Diagnostic::error(Code::Sync, "`format csv` is written with its lines under it").at(self.file, span, "no lines under this").help("`date`, `amount` and the rest, indented under it, as a `format` item has them")
        } else {
            let known: Vec<&str> = ctx.formats.iter().map(|f| f.name.as_str()).chain(ctx.std.iter().map(String::as_str)).collect();
            let mut d = Diagnostic::error(Code::UnknownName, format!("no format is called `{name}`")).at(self.file, span, "not declared");
            for near in nearest(&name, known.iter().copied()) {
                d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: self.file, span, text: near.to_owned() }]);
            }
            d.help("a format is declared as `format NAME` with its lines under it, or written in place as `format csv`")
        };
        self.error(d);
        None
    }

    fn command(&mut self, draft: Draft) -> Option<Origin> {
        let said = |key: SourceLine| draft.seen.iter().find(|(k, _)| *k == key).map(|&(_, s)| s);
        let (Some(words), Some(into)) = (draft.run, draft.into) else {
            let missing = match (said(SourceLine::Run), said(SourceLine::Into)) {
                (Some(at), None) => Some((SourceLine::Run, SourceLine::Into, at, "add `into \"prices/{year}.ax\"` under it: the file the output is for")),
                (None, Some(at)) => Some((SourceLine::Into, SourceLine::Run, at, "add `run COMMAND` under it: the command whose output is for that file")),
                _ => None,
            };
            if let Some((key, other, at, help)) = missing {
                let (key, other) = (key.word(), other.word());
                let d = Diagnostic::error(Code::Sync, format!("`{key}` needs `{other}` beside it")).at(self.file, at, format!("there is no `{other}`")).help(help);
                self.error(d);
            }
            return None;
        };
        let program = &words[0];
        if program.text.contains('{') {
            let d = Diagnostic::error(Code::Sync, "the program is named plainly").at(self.file, program.span, "no placeholder here");
            self.error(d.help("placeholders stand in its arguments"));
        }
        let mut arguments = Vec::new();
        for word in &words[1..] {
            let spread = word.text.strip_prefix('{').and_then(|inner| inner.strip_suffix('}')).and_then(Spread::of);
            let argument = if spread.is_some() { Ok(Argument::Units) } else { Template::parse(&word.text).map(Argument::Text) };
            match argument {
                Ok(argument) => arguments.push(argument),
                Err(why) => self.error(Diagnostic::error(Code::Sync, format!("the argument `{}` {why}", word.text)).at(self.file, word.span, "this argument")),
            }
        }
        let target = Template::parse(&into.text).and_then(|template| {
            if template.mentions(Hole::Since) {
                return Err("has `{since}`, which is read from the file itself".to_owned());
            }
            if into.text.contains(['*', '?']) {
                return Err("names one file, so it has no `*` or `?`".to_owned());
            }
            relative(&into.text).map(|()| template)
        });
        let target = target.map_err(|why| self.error(Diagnostic::error(Code::Sync, format!("the path `{}` {why}", into.text)).at(self.file, into.span, "this path"))).ok();
        Some(Origin::Command(Run { program: program.text.clone(), arguments, into: target? }))
    }
}
