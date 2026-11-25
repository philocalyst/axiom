//! The language server: `axiom lsp`, over stdin and stdout.
//!
//! What the server answers is what `axiom check` says: the same diagnostics, the same fixes (as code actions, applied
//! in one keystroke), and for any name the place it was declared and what it holds. A declaration is known as well as
//! a journal line: what may be written under a place, a kind, a law or a source, and what a slot is.
//!
//! Three threads share the work, and none waits for another. The reader takes messages off stdin into a ring. The
//! checker reads the book again after each change (the books a person keeps are thousands of lines, but a check is
//! still more than a keystroke) and hands back a snapshot of it. The request thread, the one `serve` is called on,
//! handles the messages and answers from the newest snapshot it has: a request never waits for a check. Each hands to
//! the next through a lock-free slot (`mailbox`, `ring`) and wakes it with `unpark`, and the checker abandons a check
//! that a newer edit has made stale (`check`). A request about a document that has changed since its snapshot is
//! declined, as one about a document that has not been read: its positions would be those of the old text.

mod check;
mod declarations;
pub mod json;
mod mailbox;
mod ring;
mod slot;

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::thread::{self, Thread};

use axiom_core::Qty;
use axiom_engine::{Admit, Positions};
use axiom_engine::Place;
use axiom_model::{Book, Class, OPENING, State};
use axiom_syntax::{Diagnostic, Document, Kind as Tok, Severity, Span, Vocabulary, vocabulary};

use check::{Checker, Line, Newest, Snapshot};
use declarations::{Offer, Reading};
use json::Json;
use mailbox::Mailbox;
use ring::{Receiver, Ring, Sender};

vocabulary! {
    /// The methods of the protocol the server speaks: those it answers or takes, and the one it sends.
    enum Method {
        Initialize = "initialize",
        Initialized = "initialized",
        Shutdown = "shutdown",
        Exit = "exit",
        DidOpen = "textDocument/didOpen",
        DidChange = "textDocument/didChange",
        DidClose = "textDocument/didClose",
        DidSave = "textDocument/didSave",
        Hover = "textDocument/hover",
        Definition = "textDocument/definition",
        References = "textDocument/references",
        Completion = "textDocument/completion",
        CodeAction = "textDocument/codeAction",
        PublishDiagnostics = "textDocument/publishDiagnostics",
    }
}

/// How many messages the reader may be ahead of the request thread.
const BACKLOG: usize = 32;

/// A message off stdin, or the end of it (`None`), or why it could not be read.
type Frame = std::io::Result<Option<String>>;

/// Serves the protocol on stdin and stdout until `exit`, or until stdin ends. After `exit` it returns once stdin has
/// been closed, as every client does when it ends the server: the reader may be waiting on a read that cannot be taken
/// back.
pub fn serve(root: Option<PathBuf>) -> std::io::Result<()> {
    run(root, std::io::stdin(), std::io::stdout().lock())
}

/// Serves the protocol on `input` and `out`, on three threads.
fn run<R: Read + Send, W: Write>(root: Option<PathBuf>, input: R, out: W) -> std::io::Result<()> {
    let newest = Newest::new();
    let (mut edits, mut snapshots, mut frames) = (Mailbox::new(), Mailbox::new(), Ring::<Frame, BACKLOG>::new());
    let (edit_in, edit_out) = edits.split();
    let (snapshot_in, snapshot_out) = snapshots.split();
    let (frame_in, frame_out) = frames.split();
    let requests = thread::current();
    thread::scope(|scope| {
        let checker = Checker::new(edit_out, snapshot_in, &newest, requests.clone());
        let checker = scope.spawn(move || checker.run());
        let (woken, watched) = (&requests, &newest);
        let reader = scope.spawn(move || read_frames(BufReader::new(input), frame_in, woken, watched));
        // However the request thread leaves, the others are told to stop, and woken to hear it.
        let _end = End { newest: &newest, wake: [checker.thread(), reader.thread()] };
        Server::new(root, out, Line::new(edit_in, snapshot_out, &newest, checker.thread().clone())).serve(frame_out, reader.thread())
    })
}

/// Ends the session when dropped, on every way out of the request thread, a panic included: a thread left parked
/// would keep the scope from ever returning.
struct End<'a> {
    newest: &'a Newest,
    wake: [&'a Thread; 2],
}

impl Drop for End<'_> {
    fn drop(&mut self) {
        self.newest.end();
        self.wake.iter().for_each(|thread| thread.unpark());
    }
}

/// The reader thread: messages off `input`, into the ring, until the input ends or the session does.
fn read_frames(mut input: impl BufRead, mut frames: Sender<'_, Frame, BACKLOG>, requests: &Thread, newest: &Newest) {
    while !newest.ended() {
        let mut frame = read_message(&mut input);
        let last = !matches!(frame, Ok(Some(_)));
        // A full ring is the request thread being behind: wait for it to take one, which it says by waking this thread.
        while let Err(back) = frames.send(frame) {
            if newest.ended() {
                return;
            }
            frame = back;
            thread::park();
        }
        requests.unpark();
        if last {
            return;
        }
    }
}

fn read_message(input: &mut impl BufRead) -> std::io::Result<Option<String>> {
    let mut length = None;
    loop {
        let mut header = String::new();
        if input.read_line(&mut header)? == 0 {
            return Ok(None);
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some(n) = header.strip_prefix("Content-Length:") {
            length = n.trim().parse::<usize>().ok();
        }
    }
    let Some(length) = length else { return Ok(Some(String::new())) };
    let mut body = vec![0; length];
    input.read_exact(&mut body)?;
    Ok(Some(String::from_utf8_lossy(&body).into_owned()))
}

struct Server<'a, W: Write> {
    root: Option<PathBuf>,
    /// Open documents, by path relative to the root: what the editor holds, unsaved.
    open: HashMap<String, String>,
    /// The way to the checker, and back.
    line: Line<'a>,
    /// The newest snapshot taken from the checker: the book with the laws and the importer's declarations read from it,
    /// kept for the requests until a newer one arrives.
    snapshot: Option<Box<Snapshot>>,
    /// Files diagnostics were last published for, to clear them when they are fixed.
    published: Vec<String>,
    out: W,
}

impl<'a, W: Write> Server<'a, W> {
    fn new(root: Option<PathBuf>, out: W, line: Line<'a>) -> Server<'a, W> {
        Server { root, open: HashMap::new(), line, snapshot: None, published: Vec::new(), out }
    }

    /// Handles messages as the reader sends them, and takes each snapshot the checker finishes as it arrives, until
    /// `exit` or the end of the input. With neither to do, the thread parks until the reader or the checker wakes it.
    fn serve(&mut self, mut frames: Receiver<'_, Frame, BACKLOG>, reader: &Thread) -> std::io::Result<()> {
        loop {
            self.arrive()?;
            let Some(frame) = frames.receive() else {
                thread::park();
                continue;
            };
            reader.unpark();
            let Some(message) = frame? else { return Ok(()) };
            let Some(message) = Json::parse(&message) else { continue };
            if !self.handle(&message)? {
                return Ok(());
            }
        }
    }

    fn send(&mut self, message: Json) -> std::io::Result<()> {
        let body = message.to_string();
        write!(self.out, "Content-Length: {}\r\n\r\n{body}", body.len())?;
        self.out.flush()
    }

    fn reply(&mut self, id: &Json, result: Json) -> std::io::Result<()> {
        self.send(obj! {"jsonrpc" => "2.0", "id" => id, "result" => result})
    }

    fn handle(&mut self, m: &Json) -> std::io::Result<bool> {
        let id = m.get("id");
        let params = m.get("params");
        match m.get("method").str().and_then(Method::of) {
            Some(Method::Initialize) => {
                if self.root.is_none() {
                    self.root = params.get("rootUri").str().map(path_of).or_else(|| params.get("rootPath").str().map(PathBuf::from));
                }
                let capabilities = obj! {
                    "textDocumentSync" => obj!{"openClose" => true, "change" => 1u32, "save" => true},
                    "hoverProvider" => true,
                    "definitionProvider" => true,
                    "referencesProvider" => true,
                    "codeActionProvider" => true,
                    "completionProvider" => obj!{"triggerCharacters" => vec![Json::from("#"), Json::from("^"), Json::from(" "), Json::from("."), Json::from("(")]},
                };
                self.reply(id, obj! {"capabilities" => capabilities, "serverInfo" => obj!{"name" => "axiom", "version" => env!("CARGO_PKG_VERSION")}})?;
            }
            Some(Method::Initialized) => self.refresh(),
            Some(Method::Shutdown) => self.reply(id, Json::Null)?,
            Some(Method::Exit) => return Ok(false),
            Some(Method::DidOpen) => {
                let doc = params.get("textDocument");
                if let (Some(uri), Some(text)) = (doc.get("uri").str(), doc.get("text").str()) {
                    let path = self.relative(uri);
                    self.open.insert(path, text.to_owned());
                    self.refresh();
                }
            }
            Some(Method::DidChange) => {
                let uri = params.at("textDocument.uri").str().unwrap_or("");
                if let Some(text) = params.get("contentChanges").array().last().and_then(|c| c.get("text").str()) {
                    let path = self.relative(uri);
                    self.open.insert(path, text.to_owned());
                    self.refresh();
                }
            }
            Some(Method::DidClose) => {
                let path = self.relative(params.at("textDocument.uri").str().unwrap_or(""));
                self.open.remove(&path);
                self.refresh();
            }
            Some(Method::DidSave) => self.refresh(),
            Some(Method::Hover) => {
                let result = self.at_cursor(params).and_then(|(file, offset)| self.hover(file, offset)).unwrap_or(Json::Null);
                self.reply(id, result)?;
            }
            Some(Method::Definition) => {
                let result = self.at_cursor(params).and_then(|(file, offset)| self.definition(file, offset)).unwrap_or(Json::Null);
                self.reply(id, result)?;
            }
            Some(Method::References) => {
                let result = self.at_cursor(params).map(|(file, offset)| self.references(file, offset)).unwrap_or(Json::Array(Vec::new()));
                self.reply(id, result)?;
            }
            Some(Method::Completion) => {
                let result = self.at_cursor(params).map(|(file, offset)| self.complete(file, offset)).unwrap_or(Json::Array(Vec::new()));
                self.reply(id, result)?;
            }
            Some(Method::CodeAction) => {
                let uri = params.at("textDocument.uri").str().unwrap_or("").to_owned();
                let result = self.actions(&uri, params.get("range"));
                self.reply(id, result)?;
            }
            _ if !matches!(id, Json::Null) => self.send(obj! {"jsonrpc" => "2.0", "id" => id, "error" => obj!{"code" => -32601i64, "message" => "not handled"}})?,
            _ => {}
        }
        Ok(true)
    }

    fn relative(&self, uri: &str) -> String {
        let path = path_of(uri);
        match &self.root {
            Some(root) => path.strip_prefix(root).unwrap_or(&path).to_string_lossy().replace('\\', "/"),
            None => path.to_string_lossy().into_owned(),
        }
    }

    fn uri(&self, path: &str) -> String {
        let full = self.root.as_ref().map_or_else(|| PathBuf::from(path), |r| r.join(path));
        format!("file://{}", encode(&full.to_string_lossy()))
    }

    /// Asks for the book to be read again: the files on disk under the root, with the editor's open documents over
    /// them. The checker answers when it is done, and `arrive` takes the answer.
    fn refresh(&mut self) {
        self.line.ask(self.root.clone(), self.open.clone());
    }

    /// Takes the snapshot the checker has finished since the last time, if there is one, and keeps it for the requests
    /// in place of the one before. If it is of the newest edit its diagnostics are the book's, so they are published;
    /// if not, a newer check is on its way and they would be about text that has changed.
    fn arrive(&mut self) -> std::io::Result<()> {
        let Some(snapshot) = self.line.arrived() else { return Ok(()) };
        if snapshot.generation == self.line.newest() {
            self.publish(&snapshot)?;
        }
        self.snapshot = Some(snapshot);
        Ok(())
    }

    /// Publishes the diagnostics of a snapshot for each file, clearing those of the files that no longer have any.
    fn publish(&mut self, snapshot: &Snapshot) -> std::io::Result<()> {
        let mut now = Vec::new();
        for (path, items) in &snapshot.diagnostics {
            if items.is_empty() && !self.published.contains(path) {
                continue;
            }
            if !items.is_empty() {
                now.push(path.clone());
            }
            let uri = self.uri(path);
            self.send(obj! {"jsonrpc" => "2.0", "method" => Method::PublishDiagnostics.word(), "params" => obj!{"uri" => uri, "diagnostics" => items.clone()}})?;
        }
        for gone in self.published.iter().filter(|p| !snapshot.diagnostics.iter().any(|(f, _)| f == *p)).cloned().collect::<Vec<_>>() {
            let uri = self.uri(&gone);
            self.send(obj! {"jsonrpc" => "2.0", "method" => Method::PublishDiagnostics.word(), "params" => obj!{"uri" => uri, "diagnostics" => Json::Array(Vec::new())}})?;
        }
        self.published = now;
        Ok(())
    }

    /// The book of the snapshot the requests are answered from, if a check has finished.
    fn book(&self) -> Option<&Book> {
        self.snapshot.as_deref().map(|s| &s.book)
    }

    /// Whether the editor still holds, for a file of the snapshot's book, the text the snapshot was read from. If it
    /// does not the file has changed since, and a position in it means something else in the book.
    fn fresh(&self, book: &Book, file: usize) -> bool {
        let (path, text) = &book.sources[file];
        self.open.get(path).is_none_or(|open| open == text)
    }

    /// The book with the laws and the importer's declarations read from it, if it has been read.
    fn reading(&self) -> Option<Reading<'_>> {
        let snapshot = self.snapshot.as_deref()?;
        Some(Reading { book: &snapshot.book, laws: &snapshot.laws, declared: &snapshot.declared })
    }

    /// The file and byte offset a request's `textDocument` and `position` name; none if the snapshot has not read the
    /// document, or read an older text of it.
    fn at_cursor(&self, params: &Json) -> Option<(u32, u32)> {
        let book = self.book()?;
        let path = self.relative(params.at("textDocument.uri").str()?);
        let file = book.sources.iter().position(|(p, _)| *p == path)? as u32;
        if !self.fresh(book, file as usize) {
            return None;
        }
        let text = &book.sources[file as usize].1;
        let line = params.at("position.line").u32()?;
        let character = params.at("position.character").u32()?;
        Some((file, offset_of(text, line, character)))
    }

    /// The token under the cursor, and its text.
    fn token(&self, file: u32, offset: u32) -> Option<(Tok, Span, String)> {
        let book = self.book()?;
        let text = &book.sources[file as usize].1;
        let doc = Document::parse(text);
        let t = doc.tokens.iter().find(|t| t.span.start <= offset && offset <= t.span.end)?;
        Some((t.kind, t.span, doc.text(t.span).to_owned()))
    }

    fn hover(&self, file: u32, offset: u32) -> Option<Json> {
        let reading = self.reading()?;
        let book = reading.book;
        let (text, span) = match declarations::hover(&reading, file, offset) {
            Some(found) => found,
            None => {
                let (kind, span, word) = self.token(file, offset)?;
                (describe(book, kind, &word)?, span)
            }
        };
        let range = range(&book.sources[file as usize].1, span);
        Some(obj! {"contents" => obj!{"kind" => "markdown", "value" => text}, "range" => range})
    }

    fn definition(&self, file: u32, offset: u32) -> Option<Json> {
        let reading = self.reading()?;
        let book = reading.book;
        let at = match declarations::definition(&reading, file, offset) {
            Some(at) => at,
            None => {
                let (kind, _, word) = self.token(file, offset)?;
                declared(book, kind, &word)?
            }
        };
        let path = &book.sources[at.file as usize].0;
        // The standard systems have no file on disk, and a file that has changed has other places for its lines.
        if path.starts_with('<') || !self.fresh(book, at.file as usize) {
            return None;
        }
        Some(obj! {"uri" => self.uri(path), "range" => range(&book.sources[at.file as usize].1, at.span)})
    }

    /// Every line a name is written on, across the book.
    fn references(&self, file: u32, offset: u32) -> Json {
        let Some(book) = self.book() else { return Json::Array(Vec::new()) };
        let Some((kind, _, word)) = self.token(file, offset) else { return Json::Array(Vec::new()) };
        let mut found = Vec::new();
        for (at, (path, text)) in book.sources.iter().enumerate() {
            if path.starts_with('<') || !self.fresh(book, at) {
                continue;
            }
            let doc = Document::parse(text);
            for t in doc.tokens.iter().filter(|t| t.kind == kind && doc.text(t.span) == word) {
                found.push(obj! {"uri" => self.uri(path), "range" => range(text, t.span)});
            }
        }
        Json::Array(found)
    }

    fn complete(&self, file: u32, offset: u32) -> Json {
        let Some(reading) = self.reading() else { return Json::Array(Vec::new()) };
        if let Some(items) = declarations::complete(&reading, file, offset) {
            return Json::Array(items);
        }
        let book = reading.book;
        let text = &book.sources[file as usize].1;
        let line_start = text[..offset as usize].rfind('\n').map_or(0, |i| i + 1);
        let before = &text[line_start..offset as usize];
        let word_start = before.rfind(|c: char| c.is_whitespace()).map_or(0, |i| i + 1);
        let typed = &before[word_start..];
        let previous: Vec<&str> = before[..word_start].split_whitespace().collect();
        let item = |label: &str, kind: u32, detail: String| obj! {"label" => label, "kind" => kind, "detail" => detail};
        let mut items = Vec::new();
        if typed.starts_with('#') {
            let mut offer = Offer::new(typed);
            declarations::purposes(&mut offer, book);
            items = offer.items;
        } else if let Some(rest) = typed.strip_prefix('^') {
            for c in book.codes.iter().filter(|c| c.starts_with(rest)) {
                items.push(item(&format!("^{c}"), 18, "a code given earlier".into()));
            }
        } else if previous.last().is_some_and(|w| w.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '?' || c == '(') && !w.contains('-') || w.starts_with('(')) {
            // After a number: its commodity.
            for u in book.units.iter().filter(|u| u.name.starts_with(typed)) {
                items.push(item(&u.name, 21, u.kind.map(|k| book.kinds[k].name.clone()).unwrap_or_default()));
            }
        } else {
            let first_is_day = previous.first().is_some_and(|w| w.chars().all(|c| c.is_ascii_digit() || c == '-'));
            if first_is_day && previous.len() == 1 {
                for (_, c) in book.contracts.iter().filter(|(_, c)| c.name.starts_with(typed)) {
                    items.push(item(&c.name, 15, format!("contract with {}", book.place_name(c.party))));
                }
            }
            for p in book.places.iter().enumerate().filter(|(place, p)| p.name.starts_with(typed) && Place(*place as u32) != OPENING).map(|(_, p)| p) {
                let detail = match (p.class, p.at) {
                    (Class::Outside, _) => "party".to_owned(),
                    (_, Some(at)) => format!("at {}", book.place_name(at)),
                    _ => "the owner's".to_owned(),
                };
                items.push(item(&p.name, 6, detail));
            }
        }
        Json::Array(items)
    }

    /// The fixes of the diagnostics in a range, as code actions.
    fn actions(&self, uri: &str, range_json: &Json) -> Json {
        let Some(book) = self.book() else { return Json::Array(Vec::new()) };
        let path = self.relative(uri);
        let Some(file) = book.sources.iter().position(|(p, _)| *p == path).filter(|&file| self.fresh(book, file)) else { return Json::Array(Vec::new()) };
        let text = &book.sources[file].1;
        let (Some(l0), Some(c0), Some(l1), Some(c1)) = (range_json.at("start.line").u32(), range_json.at("start.character").u32(), range_json.at("end.line").u32(), range_json.at("end.character").u32()) else {
            return Json::Array(Vec::new());
        };
        let (start, end) = (offset_of(text, l0, c0), offset_of(text, l1, c1));
        let mut actions = Vec::new();
        for d in &book.diagnostics {
            let touches = d.labels.iter().any(|l| l.file as usize == file && l.span.start <= end && start <= l.span.end);
            if !touches {
                continue;
            }
            for (i, help) in d.helps.iter().enumerate().filter(|(_, h)| !h.edits.is_empty() && h.edits.iter().all(|e| self.fresh(book, e.file as usize))) {
                let mut changes: Vec<(String, Json)> = Vec::new();
                for e in &help.edits {
                    let (p, t) = &book.sources[e.file as usize];
                    let edit = obj! {"range" => range(t, e.span), "newText" => e.text.as_str()};
                    let u = self.uri(p);
                    match changes.iter_mut().find(|(k, _)| *k == u) {
                        Some((_, Json::Array(list))) => list.push(edit),
                        _ => changes.push((u, Json::Array(vec![edit]))),
                    }
                }
                actions.push(obj! {
                    "title" => help.message.as_str(),
                    "kind" => "quickfix",
                    "isPreferred" => i == 0 && d.helps.iter().filter(|h| !h.edits.is_empty()).count() == 1,
                    "diagnostics" => vec![diagnostic(book, d)],
                    "edit" => obj!{"changes" => Json::Object(changes)},
                });
            }
        }
        Json::Array(actions)
    }
}

/// A diagnostic as the protocol has it: the primary label's range, the message with what the labels say, and the
/// other labels as related information.
fn diagnostic(book: &Book, d: &Diagnostic) -> Json {
    let primary = d.primary().expect("only diagnostics with a place are published");
    let text = &book.sources[primary.file as usize].1;
    let severity = match d.severity {
        Severity::Error => 1u32,
        Severity::Warning => 2,
        Severity::Note => 3,
    };
    let mut message = format!("{}\n{}", d.message, primary.text);
    for note in &d.notes {
        message.push_str(&format!("\n= {note}"));
    }
    for help in d.helps.iter().filter(|h| h.edits.is_empty()) {
        message.push_str(&format!("\nhelp: {}", help.message));
    }
    let related: Vec<Json> = d
        .labels
        .iter()
        .filter(|l| !l.primary && !book.sources[l.file as usize].0.starts_with('<'))
        .map(|l| {
            let (p, t) = &book.sources[l.file as usize];
            obj! {"location" => obj!{"uri" => p.as_str(), "range" => range(t, l.span)}, "message" => l.text.as_str()}
        })
        .collect();
    obj! {"range" => range(text, primary.span), "severity" => severity, "code" => d.code.word(), "source" => "axiom", "message" => message, "relatedInformation" => related}
}

/// What hovering a name says of it.
fn describe(book: &Book, kind: Tok, word: &str) -> Option<String> {
    match kind {
        Tok::Purpose => {
            let p = book.purpose(word)?;
            let id = axiom_core::Id::new(p.0);
            let ancestry: Vec<String> = book.purposes.ancestry(id).filter(|q| q.raw() != 0).map(|q| format!("#{}", book.purposes[q].name)).collect();
            let mut s = format!("**purpose** `{}`\n\n{}", word, ancestry.into_iter().rev().collect::<Vec<_>>().join(" › "));
            for budget in book.budgets.iter().filter(|b| b.purpose == p) {
                s.push_str(&format!("\n\n```axiom\n{}\n```", book.text(budget.at)));
            }
            Some(s)
        }
        Tok::Code => {
            let name = word.trim_start_matches('^');
            let c = book.codes.iter().position(|c| c == name)?;
            let line = book.lines.iter().find(|l| l.code == Some(c as u32))?;
            Some(format!("**code** `{word}`\n\n```axiom\n{}\n```", book.text(line.at).lines().next().unwrap_or("")))
        }
        Tok::Word => {
            if let Some(ci) = book.contract(word) {
                let c = &book.contracts[ci];
                let mut s = format!("**contract** `{}` with `{}`", c.name, book.place_name(c.party));
                if !c.said.is_empty() {
                    s.push_str(&format!("\n\n{}", c.said));
                }
                for (ti, term) in c.terms.iter().enumerate() {
                    s.push_str(&format!("\n\n```axiom\n{}\n```", book.text(term.at).trim()));
                    let next = book.occurrences.iter().filter(|o| o.contract == ci && o.term == ti as u32 && o.state == State::Planned).map(|o| o.due).next();
                    let owed = book.occurrences.iter().filter(|o| o.contract == ci && o.term == ti as u32 && o.state == State::Owed).count();
                    if let Some(next) = next {
                        s.push_str(&format!("\nnext due {next}"));
                    }
                    if owed > 0 {
                        s.push_str(&format!("; **{owed} owed**"));
                    }
                }
                return Some(s);
            }
            if let Some(unit) = book.unit(word) {
                let info = &book.units[unit.0 as usize];
                let mut s = format!("**commodity** `{}`{}", info.name, info.kind.map(|k| format!(" : {}", book.kinds[k].name)).unwrap_or_default());
                if let Some(p) = book.prices.iter().filter(|p| p.unit == unit).max_by_key(|p| p.day) {
                    let per = Qty(p.per.num * 10i64.pow(book.units[p.quote.0 as usize].scale as u32) / p.per.den);
                    s.push_str(&format!("\n\nlast priced {} on {}", book.show(per, p.quote), p.day));
                }
                return Some(s);
            }
            let Some(place) = book.place(word) else { return declarations::describe_kind(book, word) };
            let info = &book.places[place.0 as usize];
            let kind = info.kind.map(|k| book.kinds[k].name.clone()).unwrap_or_default();
            let mut s = match (info.class, info.at) {
                (Class::Outside, _) => format!("**party** `{word}`{}", if kind.is_empty() { String::new() } else { format!(" : {kind}") }),
                (_, Some(at)) => format!("**account** `{word}` : {kind}, at `{}`", book.place_name(at)),
                _ => format!("**place** `{word}`{}", if kind.is_empty() { String::new() } else { format!(" : {kind}") }),
            };
            if info.class != Class::Outside {
                let positions = Positions::new(&book.flows, Admit::ACTUAL);
                let held: Vec<String> = positions
                    .keys()
                    .iter()
                    .filter(|k| k.place == place)
                    .map(|k| book.show(Qty(positions.balance(place, k.unit, book.frontier).0 * info.class.sign()), k.unit))
                    .collect();
                if !held.is_empty() {
                    s.push_str(&format!("\n\n{} at the end of {}", held.join(", "), book.frontier));
                }
            } else if let Some(p) = info.purpose {
                s.push_str(&format!("\n\nflows with it are for `#{}`", book.purpose_name(p)));
            }
            Some(s)
        }
        _ => None,
    }
}

fn declared(book: &Book, kind: Tok, word: &str) -> Option<axiom_model::At> {
    match kind {
        Tok::Purpose => {
            let p = book.purpose(word)?;
            Some(book.purposes[axiom_core::Id::new(p.0)].declared)
        }
        Tok::Code => {
            let c = book.codes.iter().position(|c| c == word.trim_start_matches('^'))?;
            book.lines.iter().find(|l| l.code == Some(c as u32)).map(|l| l.at)
        }
        Tok::Word => {
            if let Some(c) = book.contract(word) {
                return Some(book.contracts[c].declared);
            }
            let declared = match book.place(word) {
                Some(place) => book.places[place.0 as usize].declared,
                None => book.kinds[book.kind(word)?].declared,
            };
            Some(declared).filter(|at| at.span.end > 0)
        }
        _ => None,
    }
}

fn path_of(uri: &str) -> PathBuf {
    PathBuf::from(decode(uri.strip_prefix("file://").unwrap_or(uri)))
}

fn decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(b) = s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            out.push(b);
            i += 3;
            continue;
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"/-_.~".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A byte offset from a protocol position (a line and a count of UTF-16 units into it).
fn offset_of(text: &str, line: u32, character: u32) -> u32 {
    let start = text.split_inclusive('\n').take(line as usize).map(str::len).sum::<usize>();
    let rest = &text[start.min(text.len())..];
    let mut units = 0;
    for (i, c) in rest.char_indices() {
        if c == '\n' || units >= character {
            return (start + i) as u32;
        }
        units += c.len_utf16() as u32;
    }
    text.len() as u32
}

fn position(text: &str, offset: u32) -> Json {
    let offset = (offset as usize).min(text.len());
    let line_start = text[..offset].rfind('\n').map_or(0, |i| i + 1);
    let line = text[..line_start].bytes().filter(|&b| b == b'\n').count();
    let character: usize = text[line_start..offset].chars().map(char::len_utf16).sum();
    obj! {"line" => line, "character" => character}
}

fn range(text: &str, span: Span) -> Json {
    obj! {"start" => position(text, span.start), "end" => position(text, span.end)}
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    use super::*;

    fn frame(body: &str) -> String {
        format!("Content-Length: {}\r\n\r\n{body}", body.len())
    }

    fn messages(out: &[u8]) -> Vec<Json> {
        let text = String::from_utf8_lossy(out);
        text.split("Content-Length: ").filter(|s| !s.is_empty()).filter_map(|s| s.split_once("\r\n\r\n")).filter_map(|(_, b)| Json::parse(b)).collect()
    }

    /// A server and its checker on this thread, which steps the checker by hand: each check is finished, or not begun,
    /// when the test says, so a session runs the same every time. `live` tests run the threads as they are served.
    fn stepped<T>(f: impl FnOnce(&mut Server<'_, Vec<u8>>, &mut Checker<'_>) -> T) -> T {
        let (mut edits, mut snapshots, newest) = (Mailbox::new(), Mailbox::new(), Newest::new());
        let (edit_in, edit_out) = edits.split();
        let (snapshot_in, snapshot_out) = snapshots.split();
        let mut checker = Checker::new(edit_out, snapshot_in, &newest, thread::current());
        let mut server = Server::new(None, Vec::new(), Line::new(edit_in, snapshot_out, &newest, thread::current()));
        f(&mut server, &mut checker)
    }

    /// What a server sends in answer to a session of framed requests, up to its `exit`. The checker catches up after
    /// each message, so each is answered from the check of everything before it.
    fn session(input: &str) -> Vec<Json> {
        stepped(|server, checker| {
            let mut reader = std::io::BufReader::new(input.as_bytes());
            while let Some(m) = read_message(&mut reader).unwrap() {
                if !server.handle(&Json::parse(&m).unwrap()).unwrap() {
                    break;
                }
                while checker.step() {}
                server.arrive().unwrap();
            }
            messages(&server.out)
        })
    }

    /// The answer to a request of `method` at the `$` in `text`, in a session that opens the rest of `text` as the
    /// book's one file.
    fn ask(method: &str, text: &str) -> Json {
        let cursor = text.find('$').expect("the text marks the cursor with `$`");
        let (before, after) = (&text[..cursor], &text[cursor + 1..]);
        let line = before.matches('\n').count();
        let character = before.len() - before.rfind('\n').map_or(0, |i| i + 1);
        let uri = "file:///books/main.ax";
        let request = obj! {"jsonrpc" => "2.0", "id" => 2u32, "method" => method, "params" => obj!{"textDocument" => obj!{"uri" => uri}, "position" => obj!{"line" => line, "character" => character}}};
        let input = [
            frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":"file:///books"}}"#),
            frame(&obj! {"jsonrpc" => "2.0", "method" => "textDocument/didOpen", "params" => obj!{"textDocument" => obj!{"uri" => uri, "text" => format!("{before}{after}")}}}.to_string()),
            frame(&request.to_string()),
            frame(r#"{"jsonrpc":"2.0","method":"exit"}"#),
        ]
        .concat();
        session(&input).into_iter().find(|m| m.get("id") == &Json::Number(2.0)).expect("the request is answered").get("result").clone()
    }

    /// The labels offered at the `$`, with their details.
    fn offered(text: &str) -> Vec<(String, String)> {
        let item = |i: &Json| (i.get("label").str().unwrap_or_default().to_owned(), i.get("detail").str().unwrap_or_default().to_owned());
        ask("textDocument/completion", text).array().iter().map(item).collect()
    }

    fn labels(text: &str) -> Vec<String> {
        offered(text).into_iter().map(|(label, _)| label).collect()
    }

    fn detail<'a>(items: &'a [(String, String)], label: &str) -> Option<&'a str> {
        items.iter().find(|(l, _)| l == label).map(|(_, d)| d.as_str())
    }

    fn hovered(text: &str) -> String {
        ask("textDocument/hover", text).at("contents.value").str().expect("something to say").to_owned()
    }

    /// Kinds with a slot of each type, and the person that one of them names.
    const HOME: &str = "kind home : thing\n  has area SQFT\n  has heating one of gas | oil\n  has built date\n  has agent person\n  has insured bool\n  has goal purpose\nentity me : person\n";

    #[test]
    fn under_a_place_the_slots_of_its_kind_and_the_lines_of_a_place_are_offered_but_not_what_is_said() {
        let items = offered(&format!("{HOME}asset house : home\n  built 2001-05-01\n  liquidity 5d\n  $\n"));
        assert_eq!(detail(&items, "area"), Some("an amount of SQFT"));
        assert_eq!(detail(&items, "heating"), Some("one of gas | oil"));
        assert_eq!(detail(&items, "agent"), Some("a person"));
        assert_eq!(detail(&items, "insured"), Some("bool"));
        assert_eq!(detail(&items, "owner"), Some("whose it is"));
        assert!(items.iter().any(|(l, _)| l == "law" || l == "known-as"), "{items:?}");
        let absent = ["built", "liquidity", "lives", "member", "sales-tax"];
        assert!(items.iter().all(|(l, _)| !absent.contains(&l.as_str())), "said, or an entity's: {items:?}");

        let items = offered("entity me : person\n  born 1988-04-12\n  $\n");
        assert_eq!(detail(&items, "filing"), Some("one of single | joint | separate | head-of-household | surviving-spouse"));
        assert_eq!(detail(&items, "blind"), Some("bool"));
        assert_eq!(detail(&items, "claimed-by"), Some("the taxpayer whose return claims it as a dependent"));
        assert!(items.iter().any(|(l, _)| l == "lives") && items.iter().any(|(l, _)| l == "member"));
        assert_eq!(detail(&items, "sales-tax"), Some("the sales tax a price paid to this party includes"));
        let absent = ["born", "liquidity", "holds"];
        assert!(items.iter().all(|(l, _)| !absent.contains(&l.as_str())), "said, or an account's: {items:?}");
    }

    #[test]
    fn after_extend_the_kinds_are_offered_and_under_it_only_a_law() {
        let kinds = labels("extend p$\n");
        assert!(kinds.contains(&"person".to_owned()) && kinds.contains(&"property".to_owned()) && !kinds.contains(&"deposit".to_owned()), "{kinds:?}");
        assert_eq!(labels("extend person\n  $\n"), ["law"]);
    }

    #[test]
    fn after_a_slots_name_its_values_are_offered() {
        let values = |tail: &str| labels(&format!("{HOME}asset house : home\n  {tail}$\n"));
        assert_eq!(values("heating "), ["gas", "oil"]);
        assert_eq!(values("heating o"), ["oil"]);
        assert_eq!(values("insured "), ["true", "false"]);
        assert_eq!(values("agent "), ["me"]);
        assert!(values("goal ").contains(&"groceries".to_owned()));
        assert!(values("area ").is_empty(), "a number comes first");
        assert_eq!(values("area 1_200 "), ["SQFT"]);
        assert!(values("built ").is_empty());
    }

    #[test]
    fn the_lines_of_a_place_take_what_the_book_can_name() {
        let entity = |tail: &str| labels(&format!("entity me : person\n  {tail}$\n"));
        assert!(entity("lives ").contains(&"us/ca".to_owned()), "the systems the book can name");
        assert!(entity("owner ").contains(&"me".to_owned()) && !entity("owner ").contains(&"USD".to_owned()));
        assert_eq!(entity("member m"), ["me"]);
        let account = |tail: &str| labels(&format!("entity chase : bank\n  checking : deposit\n    {tail}$\n"));
        assert!(account("holds ").contains(&"EUR".to_owned()) && account("holds ").contains(&"USD".to_owned()));
        let more = account("holds USD, ");
        assert!(more.contains(&"EUR".to_owned()) && !more.contains(&"USD".to_owned()), "after a comma, the rest");
        assert!(account("holds USD ").is_empty(), "the next commodity follows a comma");
        assert_eq!(account("select "), ["fifo", "lifo", "hifo", "prorata"]);
    }

    #[test]
    fn under_a_kind_its_lines_and_the_types_of_a_slot_are_offered() {
        let kind = |tail: &str| offered(&format!("{HOME}kind villa : home\n  restricted\n  {tail}$\n"));
        let items = kind("");
        for line in ["purpose", "pays", "has", "basis", "sales-tax", "law"] {
            assert!(detail(&items, line).is_some_and(|d| !d.is_empty()), "{line}: {items:?}");
        }
        assert!(items.iter().all(|(l, _)| l != "restricted" && l != "claim"), "said, or not read yet: {items:?}");
        assert_eq!(detail(&items, "area"), Some("an amount of SQFT"), "a kind gives its slots a default");
        let types = labels(&format!("{HOME}kind villa : home\n  has garden $\n"));
        for ty in ["date", "number", "bool", "percent", "amount", "purpose", "one of", "person", "SQFT"] {
            assert!(types.contains(&ty.to_owned()), "{ty}: {types:?}");
        }
        assert!(!types.contains(&"USD".to_owned()), "a commodity that is no measure");
        assert_eq!(labels(&format!("{HOME}kind villa : home\n  select h$\n")), ["hifo"]);
    }

    #[test]
    fn under_a_law_its_steps_triggers_and_what_an_expression_may_name_are_offered() {
        let book = "law pay\n  on in\n  count amount as salary\nkind home : thing\n  has area SQFT\n  law tax\n    on in\n";
        let law = |tail: &str| labels(&format!("{book}    {tail}$\n"));
        let steps = law("");
        assert!(["when", "let", "require", "count"].iter().all(|w| steps.contains(&(*w).to_owned())), "{steps:?}");
        assert_eq!(law("on "), ["in", "out", "gain", "flow", "spend"]);
        assert_eq!(law("when self."), ["area"]);
        let owner = law("when owner.");
        assert!(owner.contains(&"filing".to_owned()) && !owner.contains(&"area".to_owned()), "the slots of whoever owns it: {owner:?}");
        assert_eq!(law("when tally(sa"), ["salary"]);
        assert!(law("let x = min(tally(").contains(&"salary".to_owned()));
    }

    #[test]
    fn under_a_sync_its_lines_and_the_formats_it_can_name_are_offered() {
        let book = "format mybank\n  date Date\n  amount Amount\nsync checking\n  read \"imports/*.csv\"\n";
        let sync = |tail: &str| labels(&format!("{book}  {tail}$\n"));
        assert_eq!(sync(""), ["format", "run", "into"], "a source reads once");
        assert_eq!(sync("format "), ["mybank", "csv", "ofx"]);
        assert_eq!(sync("format o"), ["ofx"]);
    }

    #[test]
    fn hovering_a_slot_says_its_type_where_it_is_declared_and_what_it_holds() {
        let own = hovered("entity me : person\n  born 1988-04-12\n  bo$rn 1988-04-12\n");
        assert!(own.contains("**slot** `born` : date, optional") && own.contains("`<std>` line"), "{own}");
        assert!(own.contains("holds\n\n```axiom\nborn 1988-04-12"), "{own}");
        // `filing` has no value that types, so the kind's default is what the place holds.
        let default = hovered("entity me : person\n  fil$ing\n");
        assert!(default.contains("**slot** `filing` : one of single | joint | separate | head-of-household | surviving-spouse"), "{default}");
        assert!(default.contains("holds the default of its kind, written at `<std>` line") && default.contains("filing single"), "{default}");
        let has = hovered("kind home : thing\n  has ar$ea SQFT\n");
        assert!(has.contains("**slot** `area` : an amount of SQFT") && has.contains("holds nothing"), "{has}");
    }

    #[test]
    fn hovering_a_kind_a_purpose_and_a_law_says_what_they_are() {
        let kind = hovered("entity me : per$son\n");
        assert!(kind.contains("**kind** `person` under `taxpayer`") && kind.contains("`born` : date, optional") && kind.contains("`blind` : bool"), "{kind}");
        let purpose = hovered("budget groceries 350 USD monthly\nentity chase : bank\n  checking : deposit\nentity joes : grocer\n2026-01-18 checking -> joes 84.20 USD #groc$eries\n");
        assert!(purpose.contains("#food › #groceries") && purpose.contains("budget groceries 350 USD monthly"), "{purpose}");
        let law = hovered("/// Pay counts as salary.\nlaw p$ay\n  on in\n  count amount as salary\n");
        assert!(law.contains("**law** `pay` of `project`") && law.contains("on in") && law.contains("Pay counts as salary."), "{law}");
    }

    #[test]
    fn hovering_a_tally_says_what_it_holds_where_it_is_declared_and_what_its_doc_says() {
        let book = |declared: &str, counted: &str, read: &str| {
            format!("/// Pay, before tax.\ntally {declared}\n\nlaw pay\n  on in\n  count amount as {counted}\n\nlaw read\n  each year closing 04-15\n  count tally({read}) as copy\n")
        };
        // On the declaration, on a count, and on a read, the tally is the same.
        for text in [book("sal$ary", "salary", "salary"), book("salary", "sal$ary", "salary"), book("salary", "salary", "sal$ary")] {
            let shown = hovered(&text);
            assert!(shown.contains("**tally** `salary` of `project`, holds amounts"), "{shown}");
            assert!(shown.contains("declared at") && shown.contains("line 2") && shown.contains("Pay, before tax."), "{shown}");
        }
        // A tally only a law counts has no line to point to, and says so.
        let counted = hovered("law pay\n  on in\n  count amount as sal$ary\n");
        assert!(counted.contains("**tally** `salary`") && counted.contains("not declared"), "{counted}");
        // A name that is not a tally where it stands says nothing of one: `amount` is the amount of the flow.
        let amount = ask("textDocument/hover", "tally amount\nlaw pay\n  on in\n  count am$ount as salary\n");
        assert!(amount.at("contents.value").str().is_none_or(|shown| !shown.contains("**tally**")), "{amount:?}");
        let definition = ask("textDocument/definition", &book("salary", "sal$ary", "salary"));
        assert_eq!(definition.at("range.start.line"), &Json::Number(1.0), "the `tally` line");
    }

    #[test]
    fn a_slot_and_a_kind_are_defined_where_they_are_declared() {
        let slot = ask("textDocument/definition", "kind home : thing\n  has area SQFT\nasset house : home\n  ar$ea 1_200 SQFT\n");
        assert_eq!(slot.get("uri").str(), Some("file:///books/main.ax"));
        assert_eq!(slot.at("range.start.line"), &Json::Number(1.0), "the `has` line");
        let kind = ask("textDocument/definition", "kind home : thing\nasset house : ho$me\n");
        assert_eq!(kind.at("range.start.line"), &Json::Number(0.0), "the `kind` line");
    }

    #[test]
    fn a_session_publishes_diagnostics_and_answers_hover_and_fixes() {
        let book = "base USD\nentity chase : bank\n  checking : deposit\nentity trader-joes : grocer\n2026-01-18 checking -> trader-joe 84.20 USD\n";
        let uri = "file:///books/main.ax";
        let input = [
            frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":"file:///books"}}"#),
            frame(&obj! {"jsonrpc" => "2.0", "method" => "textDocument/didOpen", "params" => obj!{"textDocument" => obj!{"uri" => uri, "text" => book}}}.to_string()),
            frame(r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///books/main.ax"},"position":{"line":4,"character":13}}}"#),
            frame(r#"{"jsonrpc":"2.0","id":3,"method":"textDocument/codeAction","params":{"textDocument":{"uri":"file:///books/main.ax"},"range":{"start":{"line":4,"character":25},"end":{"line":4,"character":25}}}}"#),
            frame(r#"{"jsonrpc":"2.0","id":4,"method":"textDocument/completion","params":{"textDocument":{"uri":"file:///books/main.ax"},"position":{"line":4,"character":40}}}"#),
            frame(r#"{"jsonrpc":"2.0","method":"exit"}"#),
        ]
        .concat();
        let out = session(&input);
        let published = out.iter().find(|m| m.get("method").str() == Some("textDocument/publishDiagnostics")).expect("diagnostics");
        let first = &published.at("params.diagnostics").array()[0];
        assert!(first.get("message").str().unwrap().starts_with("no place is called `trader-joe`"), "{first}");
        let hover = out.iter().find(|m| m.get("id") == &Json::Number(2.0)).unwrap();
        assert!(hover.at("result.contents.value").str().unwrap().contains("**account** `checking` : deposit, at `chase`"), "{hover}");
        let actions = out.iter().find(|m| m.get("id") == &Json::Number(3.0)).unwrap();
        let action = &actions.get("result").array()[0];
        assert_eq!(action.get("title").str(), Some("did you mean `trader-joes`?"));
        let edits = action.at("edit.changes").get("file:///books/main.ax").array();
        assert_eq!(edits[0].get("newText").str(), Some("trader-joes"));
        let completion = out.iter().find(|m| m.get("id") == &Json::Number(4.0)).unwrap();
        assert!(completion.get("result").array().iter().any(|i| i.get("label").str() == Some("USD")), "{completion}");
    }

    /// An input that gives its first frames at once and the rest only after `gate` is set.
    struct Paced<'a> {
        now: std::io::Cursor<Vec<u8>>,
        later: std::io::Cursor<Vec<u8>>,
        gate: &'a AtomicBool,
    }

    impl Read for Paced<'_> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.now.read(buf)?;
            if n > 0 {
                return Ok(n);
            }
            while !self.gate.load(Ordering::Acquire) {
                thread::sleep(Duration::from_millis(1));
            }
            self.later.read(buf)
        }
    }

    /// An output that sets `gate` once it has been sent a message with `marker` in it.
    struct Watched<'a> {
        sent: Vec<u8>,
        marker: &'a str,
        gate: &'a AtomicBool,
    }

    impl Write for Watched<'_> {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.sent.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            if String::from_utf8_lossy(&self.sent).contains(self.marker) {
                self.gate.store(true, Ordering::Release);
            }
            Ok(())
        }
    }

    fn change(uri: &str, version: u32, text: &str) -> String {
        obj! {"jsonrpc" => "2.0", "method" => "textDocument/didChange", "params" => obj!{"textDocument" => obj!{"uri" => uri, "version" => version}, "contentChanges" => vec![obj!{"text" => text}]}}.to_string()
    }

    #[test]
    fn two_quick_changes_then_a_hover_are_answered_from_a_snapshot_of_the_second_text() {
        let uri = "file:///books/main.ax";
        // Each text names the bank differently and misspells the grocer in its own way, so that only the last says
        // `grocer-too`, and a hover that is not answered from the last cannot name the bank `chase`.
        let at = |bank: &str, typo: &str| format!("base USD\nentity {bank} : bank\n  checking : deposit\nentity grocer : grocer\n2026-01-18 checking -> {typo} 84.20 USD\n");
        let hover = r#"{"jsonrpc":"2.0","id":2,"method":"textDocument/hover","params":{"textDocument":{"uri":"file:///books/main.ax"},"position":{"line":4,"character":13}}}"#;
        let gate = AtomicBool::new(false);
        let input = Paced {
            now: std::io::Cursor::new(
                [
                    frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":"file:///books"}}"#),
                    frame(&obj! {"jsonrpc" => "2.0", "method" => "textDocument/didOpen", "params" => obj!{"textDocument" => obj!{"uri" => uri, "text" => at("first", "grocer-one")}}}.to_string()),
                    frame(&change(uri, 2, &at("second", "grocer-two"))),
                    frame(&change(uri, 3, &at("chase", "grocer-too"))),
                ]
                .concat()
                .into_bytes(),
            ),
            later: std::io::Cursor::new([frame(hover), frame(r#"{"jsonrpc":"2.0","method":"exit"}"#)].concat().into_bytes()),
            gate: &gate,
        };
        // The hover is sent once the diagnostics of the last text are out: the checker has been asked three times and
        // may have abandoned or never started the first two, but the last is the newest, so its snapshot is published.
        let mut out = Watched { sent: Vec::new(), marker: "no place is called `grocer-too`", gate: &gate };
        run(None, input, &mut out).expect("a session");
        let out = messages(&out.sent);
        let hover = out.iter().find(|m| m.get("id") == &Json::Number(2.0)).expect("the hover is answered");
        let said = hover.at("result.contents.value").str().expect("something to say");
        assert!(said.contains("**account** `checking` : deposit, at `chase`"), "from the third text, not an older one: {said}");
        let last = out.iter().rposition(|m| m.get("method").str() == Some("textDocument/publishDiagnostics")).expect("diagnostics");
        assert!(out[last].at("params.diagnostics").array().iter().any(|d| d.get("message").str().is_some_and(|m| m.contains("grocer-too"))), "{}", out[last]);
    }

    #[test]
    fn a_request_about_a_document_that_changed_since_its_snapshot_is_declined_until_the_newer_one_arrives() {
        let uri = "file:///books/main.ax";
        let text = "base USD\nentity chase : bank\n  checking : deposit\n";
        let hover = |id: u32| format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"textDocument/hover","params":{{"textDocument":{{"uri":"{uri}"}},"position":{{"line":2,"character":3}}}}}}"#);
        stepped(|server, checker| {
            let say =|server: &mut Server<'_, Vec<u8>>, message: &str| assert!(server.handle(&Json::parse(message).unwrap()).unwrap());
            let answer = |server: &Server<'_, Vec<u8>>, id: f64| messages(&server.out).into_iter().find(|m| m.get("id") == &Json::Number(id)).expect("answered").get("result").clone();
            say(server, &obj! {"jsonrpc" => "2.0", "method" => "textDocument/didOpen", "params" => obj!{"textDocument" => obj!{"uri" => uri, "text" => text}}}.to_string());
            say(server, &hover(2));
            assert_eq!(answer(server, 2.0), Json::Null, "no check has finished yet");
            assert!(checker.step());
            server.arrive().unwrap();
            say(server, &hover(3));
            assert!(answer(server, 3.0).at("contents.value").str().is_some_and(|v| v.contains("**account** `checking`")));
            say(server, &change(uri, 2, &format!("{text}\n")));
            say(server, &hover(4));
            assert_eq!(answer(server, 4.0), Json::Null, "the text is not the one the snapshot read, so the position is not its");
            assert!(checker.step());
            server.arrive().unwrap();
            say(server, &hover(5));
            assert!(answer(server, 5.0).at("contents.value").str().is_some(), "answered from the snapshot of the newer text");
        });
    }

    #[test]
    fn a_session_ends_with_its_input() {
        let input = frame(r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"rootUri":"file:///books"}}"#);
        let mut out = Vec::new();
        run(None, input.as_bytes(), &mut out).expect("the input ends");
        assert_eq!(messages(&out).len(), 1, "the reply to `initialize`");
    }
}
