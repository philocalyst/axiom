//! LSP uses the same snapshots as the CLI and browser. Ropey is the authority
//! for text positions; UTF-16 positions never become byte offsets by arithmetic.
use super::project;
use anyhow::{Context, Result};
use axiom_kernel::{Anchor, Day, Location, Session, Severity, Snapshot, Sort, Sym};
use axiom_syntax::{Document, Span};
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types as lsp;
use ropey::Rope;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

struct Buffer {
    rope: Rope,
    version: i32,
    path: String,
}
struct Server {
    root: PathBuf,
    session: Session,
    buffers: BTreeMap<String, Buffer>,
    published: BTreeSet<String>,
}
pub fn serve(root: &Path, at: Day) -> Result<()> {
    let (connection, threads) = Connection::stdio();
    let capabilities = json!({
        "positionEncoding":"utf-16",
        "textDocumentSync":{"openClose":true,"change":2,"save":{"includeText":true}},
        "hoverProvider":true,"definitionProvider":true,"referencesProvider":true,
        "documentSymbolProvider":true,"workspaceSymbolProvider":true,
        "completionProvider":{"triggerCharacters":["#","^","/", "."]},
        "renameProvider":{"prepareProvider":true},"codeActionProvider":true,
        "documentFormattingProvider":true,"foldingRangeProvider":true,
        "inlayHintProvider":true,"codeLensProvider":{"resolveProvider":false},
        "experimental":{"axiomSource":{"method":"axiom/source","scheme":"axiom","readOnly":true}},
        "semanticTokensProvider":{"legend":{"tokenTypes":["keyword","type","variable","number","string","operator","enumMember"],"tokenModifiers":["declaration"]},"full":true}
    });
    let (initialize_id, params) = connection.initialize_start()?;
    let params: lsp::InitializeParams = serde_json::from_value(params)?;
    #[allow(deprecated)] // LSP 3.17 clients still send rootUri without workspaceFolders.
    let root = params
        .workspace_folders
        .and_then(|f| f.first().cloned())
        .map(|f| f.uri)
        .or(params.root_uri)
        .and_then(|uri| uri_path(uri.as_str()).ok())
        .unwrap_or(root.to_path_buf());
    let sources = project::source_files(&root)?;
    let mut server = Server {
        root,
        session: Session::new(sources, at),
        buffers: BTreeMap::new(),
        published: BTreeSet::new(),
    };
    connection.initialize_finish(initialize_id,json!({"capabilities":capabilities,"serverInfo":{"name":"axiom","version":env!("CARGO_PKG_VERSION")}}))?;
    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    break;
                }
                let response = match server.request(&request) {
                    Ok(value) => Response::new_ok(request.id, value),
                    Err(error) => Response::new_err(
                        request.id,
                        if error.to_string().starts_with("method not supported:") {
                            ErrorCode::MethodNotFound
                        } else {
                            ErrorCode::InvalidParams
                        } as i32,
                        error.to_string(),
                    ),
                };
                connection.sender.send(Message::Response(response))?;
            }
            Message::Notification(notification) => {
                if notification.method == "exit" {
                    break;
                }
                match server.notification(&notification) {
                    Ok(changed) => {
                        if changed {
                            server.publish(&connection)?;
                        }
                    }
                    Err(error) => {
                        connection
                            .sender
                            .send(Message::Notification(Notification::new(
                                "window/logMessage".into(),
                                json!({"type":1,"message":error.to_string()}),
                            )))?
                    }
                }
            }
            Message::Response(_) => {}
        }
    }
    drop(connection);
    threads.join()?;
    Ok(())
}
impl Server {
    fn path(&self, uri: &str) -> Result<String> {
        if let Some(module) = uri.strip_prefix("axiom:/systems/") {
            return Ok(format!("@systems/{module}"));
        }
        let path = uri_path(uri)?;
        Ok(path
            .strip_prefix(&self.root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/"))
    }
    fn notification(&mut self, n: &Notification) -> Result<bool> {
        match n.method.as_str() {
            "textDocument/didOpen" => {
                let p: lsp::DidOpenTextDocumentParams = serde_json::from_value(n.params.clone())?;
                let uri = p.text_document.uri.to_string();
                if uri.starts_with("axiom:") {
                    return Ok(false);
                }
                let path = self.path(&uri)?;
                let rope = Rope::from_str(&p.text_document.text);
                self.session.replace_buffer(&path, p.text_document.text);
                self.buffers.insert(
                    uri,
                    Buffer {
                        rope,
                        version: p.text_document.version,
                        path,
                    },
                );
                Ok(true)
            }
            "textDocument/didChange" => {
                let p: lsp::DidChangeTextDocumentParams = serde_json::from_value(n.params.clone())?;
                let uri = p.text_document.uri.to_string();
                anyhow::ensure!(
                    !uri.starts_with("axiom:"),
                    "shipped system documents are read-only"
                );
                let buffer = self
                    .buffers
                    .get_mut(&uri)
                    .context("change for unopened document")?;
                if p.text_document.version <= buffer.version {
                    return Ok(false);
                }
                // Build a candidate rope before changing the accepted buffer.
                let mut rope = buffer.rope.clone();
                for change in p.content_changes {
                    if let Some(range) = change.range {
                        let start = position_to_byte(&rope, range.start)
                            .context("invalid UTF-16 range start")?;
                        let end = position_to_byte(&rope, range.end)
                            .context("invalid UTF-16 range end")?;
                        anyhow::ensure!(start <= end, "reversed edit range");
                        let a = rope.byte_to_char(start);
                        let b = rope.byte_to_char(end);
                        rope.remove(a..b);
                        rope.insert(a, &change.text);
                    } else {
                        rope = Rope::from_str(&change.text);
                    }
                }
                buffer.rope = rope;
                buffer.version = p.text_document.version;
                self.session
                    .replace_buffer(&buffer.path, buffer.rope.to_string());
                Ok(true)
            }
            "textDocument/didClose" => {
                let p: lsp::DidCloseTextDocumentParams = serde_json::from_value(n.params.clone())?;
                let uri = p.text_document.uri.to_string();
                if uri.starts_with("axiom:") {
                    return Ok(false);
                }
                self.buffers.remove(&uri);
                self.reload()?;
                Ok(true)
            }
            "textDocument/didSave" => Ok(true),
            "workspace/didChangeWatchedFiles" => {
                self.reload()?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
    fn reload(&mut self) -> Result<()> {
        let mut sources = project::source_files(&self.root)?;
        for buffer in self.buffers.values() {
            sources.retain(|s| s.path != buffer.path);
            sources.push(axiom_kernel::Source::new(
                &buffer.path,
                buffer.rope.to_string(),
            ));
        }
        self.session.reload(sources);
        Ok(())
    }
    fn request(&self, r: &Request) -> Result<Value> {
        let snapshot = self.session.snapshot();
        let book = &snapshot.book;
        match r.method.as_str() {
            "axiom/source" => {
                let uri = r
                    .params
                    .get("uri")
                    .and_then(Value::as_str)
                    .context("source request needs uri")?;
                let path = self.path(uri)?;
                let (file, source) = book
                    .all_sources()
                    .enumerate()
                    .find(|(_, source)| source.path == path)
                    .context("unknown source")?;
                return Ok(
                    json!({"text":source.text,"languageId":"axiom","readOnly":file >= book.sources.len()}),
                );
            }
            "workspace/symbol" => {
                let p: lsp::WorkspaceSymbolParams = serde_json::from_value(r.params.clone())?;
                let symbols: Vec<_> = book
                    .definitions
                    .values()
                    .filter(|d| {
                        d.anchor != Anchor::default() && book.text(d.name).contains(&p.query)
                    })
                    .map(|d| {
                        json!({
                            "name": book.text(d.name), "kind": symbol_kind(d.sort),
                            "location": self.location(&snapshot, d.location),
                        })
                    })
                    .collect();
                return Ok(json!(symbols));
            }
            "textDocument/completion" => {
                let items: Vec<_> = book
                    .definitions
                    .values()
                    .map(|d| {
                        json!({
                            "label": book.text(d.name), "kind": completion_kind(d.sort),
                            "detail": format!("{:?} : {}", d.sort, book.text(d.kind)),
                            "documentation": book.property(d.name, "name"),
                        })
                    })
                    .collect();
                return Ok(json!({"isIncomplete":false,"items":items}));
            }
            _ => {}
        }
        let uri = r
            .params
            .pointer("/textDocument/uri")
            .and_then(Value::as_str)
            .context("request needs textDocument.uri")?;
        let path = self.path(uri)?;
        let (file, source) = book
            .all_sources()
            .enumerate()
            .find(|(_, s)| s.path == path)
            .context("unknown document")?;
        let fallback = Rope::from_str(&source.text);
        let rope = self.buffers.get(uri).map_or(&fallback, |b| &b.rope);
        let doc = Document::parse(&source.text);
        let position = r
            .params
            .get("position")
            .cloned()
            .map(serde_json::from_value::<lsp::Position>)
            .transpose()?;
        let token = position
            .and_then(|pos| position_to_byte(rope, pos))
            .and_then(|at| doc.token_at(at as u32));
        let name = token.and_then(|token| {
            book.references
                .iter()
                .find(|r| r.location.file as usize == file && r.location.span == token.span)
                .map(|r| r.name)
        });
        let definition = name.and_then(|name| book.definitions.get(&name));
        let renameable = definition.is_some_and(|definition| {
            definition.anchor != Anchor::default()
                && (definition.location.file as usize) < book.sources.len()
        }) && book
            .references
            .iter()
            .filter(|reference| Some(reference.name) == name)
            .all(|reference| (reference.location.file as usize) < book.sources.len());
        if file >= book.sources.len()
            && matches!(
                r.method.as_str(),
                "textDocument/formatting" | "textDocument/codeAction"
            )
        {
            return Ok(json!([]));
        }
        match r.method.as_str() {
            "textDocument/hover" => {
                let Some(token) = token else {
                    return Ok(Value::Null);
                };
                let mut text = format!("`{}`", token.text);
                if let Some(d) = definition {
                    text.push_str(&format!("\n\n{:?} : `{}`", d.sort, book.text(d.kind)));
                    for (key, property) in &d.properties {
                        text.push_str(&format!("\n\n{} {}", book.text(*key), property.value));
                    }
                    let balances: Vec<_> = snapshot
                        .run()
                        .positions
                        .iter()
                        .filter(|p| p.key.account == d.name)
                        .map(|p| format!("{} {}", p.balance, book.text(p.key.unit)))
                        .collect();
                    if !balances.is_empty() {
                        text.push_str(&format!(
                            "\n\nBalance at {}: **{}**",
                            snapshot.at,
                            balances.join(", ")
                        ));
                    }
                }
                Ok(json!({
                    "contents": {"kind": "markdown", "value": text},
                    "range": span_range(rope, token.span),
                }))
            }
            "textDocument/definition" => Ok(definition
                .filter(|d| d.anchor != Anchor::default())
                .map_or(Value::Null, |d| self.location(&snapshot, d.location))),
            "textDocument/references" => {
                let params: lsp::ReferenceParams = serde_json::from_value(r.params.clone())?;
                let references: Vec<_> = book
                    .references
                    .iter()
                    .filter(|r| {
                        Some(r.name) == name
                            && (params.context.include_declaration || !r.declaration)
                    })
                    .map(|r| self.location(&snapshot, r.location))
                    .collect();
                Ok(json!(references))
            }
            "textDocument/prepareRename" => Ok(token
                .zip(definition)
                .filter(|_| renameable)
                .map_or(Value::Null, |(token, _)| {
                    json!({
                        "range": span_range(rope, token.span),
                        "placeholder": token.text.trim_start_matches('#'),
                    })
                })),
            "textDocument/rename" => {
                let name = name.context("no symbol at this position")?;
                anyhow::ensure!(
                    renameable,
                    "built-in, shipped-system and unresolved symbols cannot be renamed"
                );
                let new = r
                    .params
                    .get("newName")
                    .and_then(Value::as_str)
                    .context("newName is required")?;
                anyhow::ensure!(
                    !new.is_empty()
                        && new
                            .chars()
                            .all(|c| c.is_alphanumeric() || "/_-".contains(c)),
                    "name must contain only letters, digits, /, _ and -"
                );
                anyhow::ensure!(
                    book.names
                        .get_in(name.namespace(), new)
                        .is_none_or(|s| s == name),
                    "name already exists"
                );
                let mut changes = BTreeMap::<String, Vec<Value>>::new();
                for reference in book.references.iter().filter(|r| r.name == name) {
                    let source = &book.sources[reference.location.file as usize];
                    let rope = Rope::from_str(&source.text);
                    let original = &source.text[reference.location.span.range()];
                    let prefix = if original.starts_with('#') { "#" } else { "" };
                    changes
                        .entry(self.uri(&source.path)?)
                        .or_default()
                        .push(json!({
                            "range": span_range(&rope, reference.location.span),
                            "newText": format!("{prefix}{new}"),
                        }));
                }
                Ok(json!({"changes": changes}))
            }
            "textDocument/documentSymbol" => {
                let symbols: Vec<_> = book
                    .definitions
                    .values()
                    .filter(|d| d.location.file as usize == file && d.anchor != Anchor::default())
                    .map(|d| {
                        json!({
                            "name": book.text(d.name), "detail": book.text(d.kind),
                            "kind": symbol_kind(d.sort),
                            "range": span_range(rope, d.location.span),
                            "selectionRange": span_range(rope, d.location.span),
                        })
                    })
                    .collect();
                Ok(json!(symbols))
            }
            "textDocument/formatting" => {
                let formatted = project::format(&source.text);
                if formatted == source.text.as_ref() {
                    return Ok(json!([]));
                }
                Ok(json!([{
                    "range": span_range(rope, Span::new(0, source.text.len())),
                    "newText": formatted,
                }]))
            }
            "textDocument/foldingRange" => {
                let folds: Vec<_> = doc
                    .nodes
                    .iter()
                    .filter_map(|node| {
                        let start = byte_to_position(rope, node.span.start as usize)?;
                        let last = doc.nodes.get(node.end.checked_sub(1)?)?;
                        let end = byte_to_position(rope, last.span.end.saturating_sub(1) as usize)?;
                        (end.line > start.line).then(|| {
                            json!({
                                "startLine": start.line, "endLine": end.line, "kind": "region",
                            })
                        })
                    })
                    .collect();
                Ok(json!(folds))
            }
            "textDocument/semanticTokens/full" => {
                let mut data = Vec::<u32>::new();
                let (mut previous_line, mut previous_column) = (0, 0);
                for token in &doc.tokens {
                    let Some(pos) = byte_to_position(rope, token.span.start as usize) else {
                        continue;
                    };
                    let delta_line = pos.line - previous_line;
                    let delta_column = if delta_line == 0 {
                        pos.character - previous_column
                    } else {
                        pos.character
                    };
                    data.extend([
                        delta_line,
                        delta_column,
                        token.text.encode_utf16().count() as u32,
                        semantic_kind(token),
                        0,
                    ]);
                    previous_line = pos.line;
                    previous_column = pos.character;
                }
                Ok(json!({"data": data}))
            }
            "textDocument/codeAction" => {
                let params: lsp::CodeActionParams = serde_json::from_value(r.params.clone())?;
                let mut actions = Vec::new();
                for diagnostic in snapshot
                    .run()
                    .diagnostics
                    .iter()
                    .filter(|d| d.location.file as usize == file)
                {
                    if !overlaps(span_range(rope, diagnostic.location.span), params.range) {
                        continue;
                    }
                    for fix in &diagnostic.fixes {
                        if fix
                            .edits
                            .iter()
                            .any(|edit| edit.file as usize >= book.sources.len())
                        {
                            continue;
                        }
                        let mut changes = BTreeMap::<String, Vec<Value>>::new();
                        for edit in &fix.edits {
                            let source = &book.sources[edit.file as usize];
                            let rope = Rope::from_str(&source.text);
                            changes.entry(self.uri(&source.path)?).or_default().push(json!({
                                "range": span_range(&rope, edit.edit.span), "newText": edit.edit.text,
                            }));
                        }
                        actions.push(json!({"title": fix.title, "kind": "quickfix", "edit": {"changes": changes}}));
                    }
                }
                Ok(json!(actions))
            }
            "textDocument/inlayHint" => {
                let params: lsp::InlayHintParams = serde_json::from_value(r.params.clone())?;
                let hints: Vec<_> = book.events.iter()
                    .filter(|e| e.location.file as usize == file && e.purpose != Sym(0))
                    .filter(|e| !source.text[e.location.span.range()].contains('#'))
                    .filter_map(|e| {
                        let position = byte_to_position(rope, e.location.span.end.saturating_sub(1) as usize)?;
                        (position >= params.range.start && position <= params.range.end).then(|| json!({
                            "position": position, "label": format!(" #{}", book.text(e.purpose)),
                            "paddingLeft": true, "tooltip": "Purpose inferred from the party or its kind",
                        }))
                    }).collect();
                Ok(json!(hints))
            }
            "textDocument/codeLens" => {
                let lenses: Vec<_> = book.definitions.values()
                    .filter(|d| d.location.file as usize == file && d.sort == Sort::Account)
                    .filter_map(|d| {
                        let position = snapshot.run().positions.iter().find(|p| p.key.account == d.name)?;
                        Some(json!({
                            "range": span_range(rope, d.location.span),
                            "command": {"title": format!("{} {}", position.balance, book.text(position.key.unit)), "command": ""},
                        }))
                    }).collect();
                Ok(json!(lenses))
            }
            _ => anyhow::bail!("method not supported: {}", r.method),
        }
    }
    fn uri(&self, path: &str) -> Result<String> {
        if let Some(module) = path.strip_prefix("@systems/") {
            return Ok(format!("axiom:/systems/{module}"));
        }
        let path = project::source_path(&self.root, path);
        Ok(
            url::Url::from_file_path(path.canonicalize().unwrap_or(path))
                .map_err(|_| anyhow::anyhow!("invalid source path"))?
                .to_string(),
        )
    }
    fn location(&self, snapshot: &Snapshot, location: Location) -> Value {
        let Some(source) = snapshot.book.source(location.file) else {
            return Value::Null;
        };
        let rope = Rope::from_str(&source.text);
        json!({"uri":self.uri(&source.path).unwrap_or_default(),"range":span_range(&rope,location.span)})
    }
    fn publish(&mut self, connection: &Connection) -> Result<()> {
        let snapshot = self.session.snapshot();
        let mut published = BTreeSet::new();
        for (file, source) in snapshot.book.all_sources().enumerate() {
            let uri = self.uri(&source.path)?;
            published.insert(uri.clone());
            let rope = Rope::from_str(&source.text);
            let diagnostics: Vec<_> = snapshot
                .run()
                .diagnostics
                .iter()
                .filter(|d| d.location.file as usize == file)
                .map(|d| {
                    let related: Vec<_> = d.related.iter().map(|location| json!({
                        "location": self.location(&snapshot, *location), "message": "defined here",
                    })).collect();
                    let severity = match d.severity {
                        Severity::Error => 1,
                        Severity::Warning => 2,
                        Severity::Information => 3,
                    };
                    json!({
                        "range": span_range(&rope, d.location.span), "severity": severity,
                        "code": format!("{:?}", d.code), "source": "axiom", "message": d.message,
                        "relatedInformation": related,
                    })
                })
                .collect();
            let version = self.buffers.get(&uri).map(|b| b.version);
            connection
                .sender
                .send(Message::Notification(Notification::new(
                    "textDocument/publishDiagnostics".into(),
                    json!({"uri":uri,"version":version,"diagnostics":diagnostics}),
                )))?;
        }
        for uri in self.published.difference(&published) {
            connection
                .sender
                .send(Message::Notification(Notification::new(
                    "textDocument/publishDiagnostics".into(),
                    json!({"uri":uri,"diagnostics":[]}),
                )))?;
        }
        self.published = published;
        Ok(())
    }
}
fn uri_path(uri: &str) -> Result<PathBuf> {
    url::Url::parse(uri)?
        .to_file_path()
        .map_err(|_| anyhow::anyhow!("only local file URIs are supported"))
}
pub fn position_to_byte(rope: &Rope, position: lsp::Position) -> Option<usize> {
    let line = rope.get_line(position.line as usize)?;
    let start = rope.try_line_to_byte(position.line as usize).ok()?;
    let mut utf16 = 0;
    let mut bytes = 0;
    for ch in line.chars() {
        if utf16 == position.character {
            return Some(start + bytes);
        }
        if ch == '\n' || ch == '\r' {
            break;
        }
        utf16 += ch.len_utf16() as u32;
        bytes += ch.len_utf8();
        if utf16 > position.character {
            return None;
        }
    }
    (utf16 == position.character).then_some(start + bytes)
}
pub fn byte_to_position(rope: &Rope, offset: usize) -> Option<lsp::Position> {
    if offset > rope.len_bytes() {
        return None;
    }
    let ch = rope.try_byte_to_char(offset).ok()?;
    if rope.char_to_byte(ch) != offset {
        return None;
    }
    let line = rope.char_to_line(ch);
    let start = rope.line_to_char(line);
    let column = rope
        .slice(start..ch)
        .chars()
        .map(|c| c.len_utf16() as u32)
        .sum();
    Some(lsp::Position::new(line as u32, column))
}
fn span_range(rope: &Rope, span: Span) -> lsp::Range {
    lsp::Range::new(
        byte_to_position(rope, span.start as usize).unwrap_or_default(),
        byte_to_position(rope, (span.end as usize).min(rope.len_bytes())).unwrap_or_default(),
    )
}
fn symbol_kind(sort: Sort) -> u32 {
    match sort {
        Sort::Kind => 5,
        Sort::Contract => 12,
        Sort::Commodity | Sort::Measure => 10,
        Sort::Purpose => 22,
        _ => 13,
    }
}
fn completion_kind(sort: Sort) -> u32 {
    match sort {
        Sort::Kind => 7,
        Sort::Contract => 3,
        Sort::Commodity | Sort::Measure => 13,
        _ => 6,
    }
}

fn overlaps(a: lsp::Range, b: lsp::Range) -> bool {
    a.start <= b.end && b.start <= a.end
}
fn semantic_kind(token: &axiom_syntax::Token<'_>) -> u32 {
    use axiom_syntax::Kind;
    let text = token.text;
    if token.kind == Kind::String {
        4
    } else if token.kind == Kind::Punctuation {
        5
    } else if text.starts_with('#') {
        6
    } else if axiom_kernel::scalar::decimal(text).is_ok() || text.parse::<Day>().is_ok() {
        3
    } else if text.as_bytes().first().is_some_and(u8::is_ascii_uppercase) {
        1
    } else if [
        "account",
        "entity",
        "kind",
        "commodity",
        "purpose",
        "contract",
        "opening",
        "base",
        "use",
        "law",
        "require",
        "warn",
        "count",
        "owe",
        "when",
        "unless",
        "on",
        "each",
        "budget",
        "param",
        "from",
        "into",
        "now",
        "owes",
        "settled",
        "void",
        "returned",
    ]
    .contains(&text)
    {
        0
    } else {
        2
    }
}
