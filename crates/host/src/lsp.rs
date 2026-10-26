//! LSP uses the same snapshots as the CLI and browser. Ropey is the authority
//! for text positions; UTF-16 positions never become byte offsets by arithmetic.
use super::project;
mod services;
use anyhow::{Context, Result};
use axiom_kernel::{Binding, Day, Declaration, Location, Severity, Snapshot, Sort, Source, Sym};
use axiom_syntax::Span;
use lsp_server::{Connection, ErrorCode, Message, Notification, ReqQueue, Request, Response};
use lsp_types as lsp;
use ropey::Rope;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};

#[derive(Clone)]
struct Buffer {
    rope: Rope,
    version: i32,
    path: String,
}
#[derive(Clone)]
struct Server {
    root: PathBuf,
    root_is_file: bool,
    excluded_roots: Vec<PathBuf>,
    sources: Vec<Source>,
    at: Day,
    versioned_edits: bool,
    buffers: BTreeMap<String, Buffer>,
}
/// A client workspace is a set of independent books. Overlapping folders are
/// routed to the deepest root; each project keeps its own source namespace.
#[derive(Clone)]
struct Workspace {
    projects: Vec<Arc<Server>>,
    at: Day,
    versioned_edits: bool,
}
pub fn serve(root: &Path, at: Day) -> Result<()> {
    let (connection, threads) = Connection::stdio();
    serve_connection(connection, root, at)?;
    threads.join()?;
    Ok(())
}
/// Run the protocol over a caller-owned transport, including Connection::memory.
/// Compilation and evaluation use immutable inputs on one analysis worker.
pub fn serve_connection(connection: Connection, root: &Path, at: Day) -> Result<()> {
    let capabilities = json!({
        "positionEncoding":"utf-16",
        "textDocumentSync":{"openClose":true,"change":2,"save":{"includeText":true}},
        "hoverProvider":true,"definitionProvider":true,"referencesProvider":true,
        "documentSymbolProvider":true,"workspaceSymbolProvider":true,
        "completionProvider":{"triggerCharacters":["#","^","/", "."]},
        "renameProvider":{"prepareProvider":true},"codeActionProvider":true,
        "documentFormattingProvider":true,"foldingRangeProvider":true,
        "signatureHelpProvider":{"triggerCharacters":["(","[",","]},
        "documentHighlightProvider":true,"selectionRangeProvider":true,
        "inlayHintProvider":true,
        "experimental":{"axiomSource":{"method":"axiom/source","scheme":"axiom","readOnly":true}},
        "semanticTokensProvider":{"legend":{"tokenTypes":["keyword","type","variable","number","string","operator","enumMember"],"tokenModifiers":["declaration"]},"full":true},
        "workspace":{"workspaceFolders":{"supported":true,"changeNotifications":true}}
    });
    let (initialize_id, params) = connection.initialize_start()?;
    let params: lsp::InitializeParams = serde_json::from_value(params)?;
    let trace = Arc::new(AtomicU64::new(trace_level(
        params.trace.unwrap_or_default(),
    )));
    let worker_trace = Arc::clone(&trace);
    let versioned_edits = params
        .capabilities
        .workspace
        .as_ref()
        .and_then(|workspace| workspace.workspace_edit.as_ref())
        .and_then(|edit| edit.document_changes)
        .unwrap_or(false);
    let watch_registration = params
        .capabilities
        .workspace
        .as_ref()
        .and_then(|workspace| workspace.did_change_watched_files.as_ref())
        .and_then(|watched| watched.dynamic_registration)
        .unwrap_or(false);
    #[allow(deprecated)] // LSP 3.17 clients still send rootUri without workspaceFolders.
    let roots = if let Some(folders) = params.workspace_folders {
        folders
            .into_iter()
            .map(|folder| uri_path(folder.uri.as_str()))
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![
            params
                .root_uri
                .and_then(|uri| uri_path(uri.as_str()).ok())
                .unwrap_or_else(|| root.to_path_buf()),
        ]
    };
    let mut server = Arc::new(Workspace::load(roots, at, versioned_edits)?);
    connection.initialize_finish(initialize_id,json!({"capabilities":capabilities,"serverInfo":{"name":"axiom","version":env!("CARGO_PKG_VERSION")}}))?;
    let (work_tx, work_rx) = crossbeam_channel::bounded::<()>(1);
    let (done_tx, done_rx) = crossbeam_channel::bounded::<Completed>(1);
    let revision = Arc::new(AtomicU64::new(0));
    let latest = Arc::clone(&revision);
    let stopped = Arc::new(AtomicBool::new(false));
    let _stop_on_exit = StopOnExit(Arc::clone(&stopped));
    let worker_stopped = Arc::clone(&stopped);
    let pending = Arc::new(Mutex::new(Pending::new(Arc::clone(&server))));
    let pending_work = Arc::clone(&pending);
    // One worker, a replaceable diagnostics slot and bounded request admission.
    // Edits preempt an attempt; accepted requests retain their dispatched view.
    let worker = std::thread::spawn(move || {
        let mut cached = Vec::<(Arc<Server>, Snapshot)>::new();
        for () in work_rx {
            loop {
                if worker_stopped.load(Ordering::Acquire) {
                    return;
                }
                let (work, current) = {
                    let mut pending = pending_work.lock().unwrap();
                    (pending.next(), Arc::clone(&pending.current))
                };
                let Some(work) = work else { break };
                let (revision, view, request) = match work {
                    Work::Request {
                        revision,
                        view,
                        request,
                    } => (revision, view, Some(request)),
                    Work::Diagnose { revision, view } => (revision, view, None),
                    Work::Stop(request) => {
                        let _ = done_tx.send(Completed::Stop(request));
                        return;
                    }
                };
                if request
                    .as_ref()
                    .is_some_and(|(_, flag)| flag.load(Ordering::Acquire))
                    || request.is_none() && revision != latest.load(Ordering::Acquire)
                {
                    continue;
                }
                let attempt = Attempt {
                    epoch: latest.load(Ordering::Acquire),
                    revision,
                    request: request.as_ref().map(|(request, _)| request.id.clone()),
                    canceled: request.as_ref().map(|(_, flag)| Arc::clone(flag)),
                    latest: &latest,
                    stopped: &worker_stopped,
                    trace: &worker_trace,
                    done: &done_tx,
                    stage: AtomicU64::new(0),
                    checks: AtomicU64::new(0),
                };
                cached.retain(|(project, _)| {
                    view.projects
                        .iter()
                        .chain(&current.projects)
                        .any(|candidate| Arc::ptr_eq(project, candidate))
                });
                let result = match &request {
                    Some((request, _)) => {
                        Analysis::Response(match view.request(request, &mut cached, &attempt) {
                            Ok(value) => Response::new_ok(request.id.clone(), value),
                            Err(error) => Response::new_err(
                                request.id.clone(),
                                if error.to_string().starts_with("method not supported:") {
                                    ErrorCode::MethodNotFound
                                } else {
                                    ErrorCode::InvalidParams
                                } as i32,
                                error.to_string(),
                            ),
                        })
                    }
                    None => Analysis::Diagnostics(view.diagnostics(&mut cached, &attempt)),
                };
                if attempt.interrupted() {
                    attempt.finished(
                        if attempt
                            .canceled
                            .as_ref()
                            .is_some_and(|flag| flag.load(Ordering::Acquire))
                        {
                            "cancelled"
                        } else {
                            "superseded"
                        },
                    );
                    if let Some((request, flag)) = request
                        && !flag.load(Ordering::Acquire)
                        && !worker_stopped.load(Ordering::Acquire)
                    {
                        let evicted = pending_work.lock().unwrap().requeue(Work::Request {
                            revision,
                            view,
                            request: (request, flag),
                        });
                        if let Some(response) = evicted
                            && done_tx
                                .send(Completed::Analysis {
                                    revision,
                                    result: Analysis::Response(response),
                                })
                                .is_err()
                        {
                            return;
                        }
                    }
                    continue;
                }
                attempt.finished("completed");
                if done_tx
                    .send(Completed::Analysis { revision, result })
                    .is_err()
                {
                    return;
                }
            }
        }
    });
    let mut requests = ReqQueue::<Arc<AtomicBool>, OutgoingRegistration>::default();
    if watch_registration {
        let request = requests.outgoing.register(
            "client/registerCapability".into(),
            json!({"registrations":[{
                "id":"axiom-source-watchers",
                "method":"workspace/didChangeWatchedFiles",
                "registerOptions":{"watchers":[{"globPattern":"**/*.ax","kind":7}]}
            }]}),
            OutgoingRegistration::WatchedFiles,
        );
        connection.sender.send(request.into())?;
    }
    let mut published = BTreeSet::new();
    let mut shutting_down = false;
    loop {
        // Once shutdown is received, drain earlier requests before acknowledging
        // it. handle_shutdown then owns the protocol's wait for exit.
        let message = if shutting_down {
            Err(done_rx.recv()?)
        } else {
            crossbeam_channel::select! {
                recv(connection.receiver) -> message => Ok(message?),
                recv(done_rx) -> done => Err(done?),
            }
        };
        match message {
            Err(Completed::Trace(notification)) => {
                connection.sender.send(notification.into())?;
            }
            Err(Completed::Stop(request)) => {
                connection.handle_shutdown(&request)?;
                break;
            }
            Err(Completed::Analysis {
                revision: completed,
                result,
            }) => match result {
                Analysis::Response(response) => {
                    if requests.incoming.complete(&response.id).is_some() {
                        connection.sender.send(response.into())?;
                    }
                }
                Analysis::Diagnostics(result) if completed == revision.load(Ordering::Acquire) => {
                    let diagnostics = result?;
                    let next = diagnostics
                        .iter()
                        .map(|n| n.params["uri"].as_str().unwrap().to_owned())
                        .collect();
                    for notification in diagnostics {
                        connection.sender.send(notification.into())?;
                    }
                    for uri in published.difference(&next) {
                        connection.sender.send(
                            Notification::new(
                                "textDocument/publishDiagnostics".into(),
                                json!({"uri":uri,"diagnostics":[]}),
                            )
                            .into(),
                        )?;
                    }
                    published = next;
                }
                Analysis::Diagnostics(_) => {}
            },
            Ok(Message::Request(request)) if request.method == "shutdown" => {
                shutting_down = true;
                pending.lock().unwrap().shutdown = Some(request);
                let _ = work_tx.try_send(());
            }
            Ok(Message::Request(request)) => {
                let canceled = Arc::new(AtomicBool::new(false));
                requests
                    .incoming
                    .register(request.id.clone(), Arc::clone(&canceled));
                let work = Work::Request {
                    revision: revision.load(Ordering::Acquire),
                    view: Arc::clone(&server),
                    request: (request, canceled),
                };
                let evicted = pending.lock().unwrap().push(work);
                if let Some(response) = evicted
                    && requests.incoming.complete(&response.id).is_some()
                {
                    connection.sender.send(response.into())?;
                }
                let _ = work_tx.try_send(());
            }
            Ok(Message::Notification(notification)) => {
                if notification.method == "exit" {
                    break;
                }
                if notification.method == "$/setTrace" {
                    if let Ok(params) =
                        serde_json::from_value::<lsp::SetTraceParams>(notification.params)
                    {
                        trace.store(trace_level(params.value), Ordering::Release);
                    }
                    continue;
                }
                if notification.method == "$/cancelRequest" {
                    if let Ok(id) = serde_json::from_value::<lsp_server::RequestId>(
                        notification.params["id"].clone(),
                    ) && let Some(canceled) = requests.incoming.complete(&id)
                    {
                        canceled.store(true, Ordering::Release);
                        pending.lock().unwrap().remove(&id);
                        connection.sender.send(
                            Response::new_err(
                                id,
                                ErrorCode::RequestCanceled as i32,
                                "canceled by client".into(),
                            )
                            .into(),
                        )?;
                    }
                    continue;
                }
                match Arc::make_mut(&mut server).notification(&notification) {
                    Ok(true) => {
                        if notification.method == "textDocument/didClose" {
                            let uri = &notification.params["textDocument"]["uri"];
                            if let Some(uri) = uri.as_str().filter(|uri| !uri.starts_with("axiom:"))
                            {
                                published.remove(uri);
                                connection.sender.send(
                                    Notification::new(
                                        "textDocument/publishDiagnostics".into(),
                                        json!({"uri":uri,"diagnostics":[]}),
                                    )
                                    .into(),
                                )?;
                            }
                        }
                        let revision = revision.fetch_add(1, Ordering::AcqRel) + 1;
                        let mut pending = pending.lock().unwrap();
                        pending.current = Arc::clone(&server);
                        pending.diagnostics = Some((revision, Arc::clone(&server)));
                        let _ = work_tx.try_send(());
                    }
                    Ok(false) => {}
                    Err(error) => connection.sender.send(
                        Notification::new(
                            "window/logMessage".into(),
                            json!({"type":1,"message":error.to_string()}),
                        )
                        .into(),
                    )?,
                }
            }
            Ok(Message::Response(response)) => {
                if matches!(
                    requests.outgoing.complete(response.id),
                    Some(OutgoingRegistration::WatchedFiles)
                ) && let Some(error) = response.error
                {
                    connection.sender.send(
                        Notification::new(
                            "window/logMessage".into(),
                            json!({"type":2,"message":format!("client declined source file watching: {}", error.message)}),
                        )
                        .into(),
                    )?;
                }
            }
        }
    }
    stopped.store(true, Ordering::Release);
    drop(work_tx);
    drop(done_rx);
    let _ = worker.join();
    Ok(())
}
// Work captures the exact sources and UTF-16 buffer versions at dispatch. A
// response stays internally consistent even when later edits are already queued.
enum Work {
    Request {
        revision: u64,
        view: Arc<Workspace>,
        request: (Request, Arc<AtomicBool>),
    },
    Diagnose {
        revision: u64,
        view: Arc<Workspace>,
    },
    Stop(Request),
}
fn trace_level(value: lsp::TraceValue) -> u64 {
    match value {
        lsp::TraceValue::Off => 0,
        lsp::TraceValue::Messages => 1,
        lsp::TraceValue::Verbose => 2,
    }
}
struct Attempt<'a> {
    epoch: u64,
    revision: u64,
    request: Option<lsp_server::RequestId>,
    canceled: Option<Arc<AtomicBool>>,
    latest: &'a AtomicU64,
    stopped: &'a AtomicBool,
    trace: &'a AtomicU64,
    done: &'a crossbeam_channel::Sender<Completed>,
    stage: AtomicU64,
    checks: AtomicU64,
}
impl Attempt<'_> {
    fn interrupted(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
            || self.latest.load(Ordering::Acquire) != self.epoch
            || self
                .canceled
                .as_ref()
                .is_some_and(|flag| flag.load(Ordering::Acquire))
    }
    fn enter(&self, stage: u64) {
        self.stage.store(stage, Ordering::Relaxed);
        self.checks.store(0, Ordering::Relaxed);
    }
    fn checkpoint(&self) -> bool {
        if self.interrupted() {
            return true;
        }
        if self.checks.fetch_add(1, Ordering::Relaxed) == 127 {
            self.log("checkpoint");
        }
        self.interrupted()
    }
    fn log(&self, outcome: &str) {
        let trace = self.trace.load(Ordering::Acquire);
        if trace == 0 {
            return;
        }
        let phase = match self.stage.load(Ordering::Relaxed) {
            0 => "compile",
            1 => "evaluate",
            _ => "service",
        };
        let verbose = (trace > 1).then(|| {
            json!({
                "revision":self.revision,"request":self.request,"epoch":self.epoch,
                "phase":phase,"checks":self.checks.load(Ordering::Relaxed),
            })
            .to_string()
        });
        let notification = Notification::new(
            "$/logTrace".into(),
            json!(lsp::LogTraceParams {
                message: format!("analysis {outcome}"),
                verbose,
            }),
        );
        let _ = self.done.send(Completed::Trace(notification));
    }
    fn finished(&self, outcome: &str) {
        self.log(outcome);
    }
    fn run<'a>(&self, snapshot: &'a Snapshot) -> Result<&'a axiom_kernel::Run> {
        self.enter(1);
        Ok(snapshot.try_run(&|| self.checkpoint())?)
    }
}
const MAX_PENDING_REQUESTS: usize = 32;
struct Pending {
    requests: VecDeque<Work>,
    diagnostics: Option<(u64, Arc<Workspace>)>,
    current: Arc<Workspace>,
    shutdown: Option<Request>,
}
impl Pending {
    fn new(current: Arc<Workspace>) -> Self {
        Self {
            requests: VecDeque::new(),
            diagnostics: None,
            current,
            shutdown: None,
        }
    }
    fn evict(&mut self) -> Option<Response> {
        if self.requests.len() < MAX_PENDING_REQUESTS {
            return None;
        }
        let Work::Request {
            request: (request, flag),
            ..
        } = self.requests.pop_front().unwrap()
        else {
            unreachable!()
        };
        flag.store(true, Ordering::Release);
        Some(Response::new_err(
            request.id,
            ErrorCode::ServerCancelled as i32,
            "analysis backlog is full; retry the request".into(),
        ))
    }
    fn push(&mut self, work: Work) -> Option<Response> {
        let evicted = self.evict();
        self.requests.push_back(work);
        evicted
    }
    fn requeue(&mut self, work: Work) -> Option<Response> {
        let evicted = self.evict();
        self.requests.push_front(work);
        evicted
    }
    fn remove(&mut self, id: &lsp_server::RequestId) {
        self.requests.retain(|work| !matches!(work, Work::Request { request: (request, _), .. } if &request.id == id));
    }
    fn next(&mut self) -> Option<Work> {
        self.diagnostics
            .take()
            .map(|(revision, view)| Work::Diagnose { revision, view })
            .or_else(|| self.requests.pop_back())
            .or_else(|| self.shutdown.take().map(Work::Stop))
    }
}
struct StopOnExit(Arc<AtomicBool>);
impl Drop for StopOnExit {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}
enum Completed {
    Trace(Notification),
    Analysis { revision: u64, result: Analysis },
    Stop(Request),
}
enum Analysis {
    Response(Response),
    Diagnostics(Result<Vec<Notification>>),
}
#[derive(Clone, Copy)]
enum OutgoingRegistration {
    WatchedFiles,
}
impl Workspace {
    fn load(roots: Vec<PathBuf>, at: Day, versioned_edits: bool) -> Result<Self> {
        let roots = normalize_roots(roots);
        let projects = roots
            .iter()
            .map(|root| {
                let excluded = nested_roots(root, &roots);
                Ok(Arc::new(Server::load(
                    root.clone(),
                    excluded,
                    at,
                    versioned_edits,
                )?))
            })
            .collect::<Result<_>>()?;
        Ok(Self {
            projects,
            at,
            versioned_edits,
        })
    }

    fn request(
        &self,
        request: &Request,
        cached: &mut Vec<(Arc<Server>, Snapshot)>,
        attempt: &Attempt<'_>,
    ) -> Result<Value> {
        if request.method == "workspace/symbol" {
            let mut symbols = Vec::new();
            for project in &self.projects {
                let snapshot = snapshot_for(project, cached, attempt)?;
                let Value::Array(rows) = project.request(request, snapshot, attempt)? else {
                    anyhow::bail!("project returned non-array workspace symbols");
                };
                symbols.extend(rows);
            }
            return Ok(Value::Array(symbols));
        }
        anyhow::ensure!(
            request.method == "axiom/source" || supported_document_method(&request.method),
            "method not supported: {}",
            request.method
        );
        let uri = request
            .params
            .get("uri")
            .and_then(Value::as_str)
            .or_else(|| {
                request
                    .params
                    .pointer("/textDocument/uri")
                    .and_then(Value::as_str)
            })
            .context("request needs a document uri")?;
        let project = self
            .project(uri)
            .context("document is outside the workspace")?;
        let snapshot = snapshot_for(project, cached, attempt)?;
        project.request(request, snapshot, attempt)
    }

    fn diagnostics(
        &self,
        cached: &mut Vec<(Arc<Server>, Snapshot)>,
        attempt: &Attempt<'_>,
    ) -> Result<Vec<Notification>> {
        let mut grouped = BTreeMap::<String, Notification>::new();
        for project in &self.projects {
            let snapshot = snapshot_for(project, cached, attempt)?;
            for mut notification in project.diagnostics(snapshot, attempt)? {
                let uri = notification.params["uri"]
                    .as_str()
                    .context("diagnostic has no uri")?
                    .to_owned();
                match grouped.entry(uri) {
                    std::collections::btree_map::Entry::Vacant(entry) => {
                        entry.insert(notification);
                    }
                    std::collections::btree_map::Entry::Occupied(mut entry) => {
                        let extra = notification.params["diagnostics"]
                            .as_array_mut()
                            .map(std::mem::take)
                            .unwrap_or_default();
                        let current = entry.get_mut().params["diagnostics"]
                            .as_array_mut()
                            .context("diagnostic set is not an array")?;
                        for diagnostic in extra {
                            if !current.contains(&diagnostic) {
                                current.push(diagnostic);
                            }
                        }
                    }
                }
            }
        }
        Ok(grouped.into_values().collect())
    }

    fn notification(&mut self, notification: &Notification) -> Result<bool> {
        if notification.method == "workspace/didChangeWorkspaceFolders" {
            let change: lsp::DidChangeWorkspaceFoldersParams =
                serde_json::from_value(notification.params.clone())?;
            let mut roots: Vec<_> = self.projects.iter().map(|p| p.root.clone()).collect();
            for removed in change.event.removed {
                let root = normalize_root(uri_path(removed.uri.as_str())?);
                roots.retain(|candidate| candidate != &root);
            }
            for added in change.event.added {
                roots.push(uri_path(added.uri.as_str())?);
            }
            self.set_roots(roots)?;
            return Ok(true);
        }
        if notification.method == "workspace/didChangeWatchedFiles" {
            let changes: lsp::DidChangeWatchedFilesParams =
                serde_json::from_value(notification.params.clone())?;
            let affected: BTreeSet<_> = changes
                .changes
                .iter()
                .filter_map(|change| self.project_index(change.uri.as_str()))
                .collect();
            for index in affected.iter().copied() {
                Arc::make_mut(&mut self.projects[index]).reload()?;
            }
            return Ok(!affected.is_empty());
        }
        let Some(uri) = notification
            .params
            .pointer("/textDocument/uri")
            .and_then(Value::as_str)
        else {
            return Ok(false);
        };
        let Some(index) = self.project_index(uri) else {
            return Ok(false);
        };
        Arc::make_mut(&mut self.projects[index]).notification(notification)
    }

    fn set_roots(&mut self, roots: Vec<PathBuf>) -> Result<()> {
        let roots = normalize_roots(roots);
        let buffers: Vec<_> = self
            .projects
            .iter()
            .flat_map(|project| {
                project
                    .buffers
                    .iter()
                    .map(|(uri, buffer)| (uri.clone(), buffer.clone()))
            })
            .collect();
        let mut projects = Vec::with_capacity(roots.len());
        for root in &roots {
            let excluded = nested_roots(root, &roots);
            let existing = self
                .projects
                .iter()
                .find(|project| project.root == *root && project.excluded_roots == excluded);
            let project = if let Some(existing) = existing {
                Arc::clone(existing)
            } else {
                Arc::new(Server::load(
                    root.clone(),
                    excluded,
                    self.at,
                    self.versioned_edits,
                )?)
            };
            projects.push(project);
        }
        for (uri, mut buffer) in buffers {
            let Some(index) = project_index(&projects, &uri) else {
                continue;
            };
            if projects[index].buffers.contains_key(&uri) {
                continue;
            }
            let project = Arc::make_mut(&mut projects[index]);
            buffer.path = project.path(&uri)?;
            project.replace_buffer(&buffer.path, buffer.rope.to_string());
            project.buffers.insert(uri, buffer);
        }
        self.projects = projects;
        Ok(())
    }

    fn project(&self, uri: &str) -> Option<&Arc<Server>> {
        self.project_index(uri).map(|index| &self.projects[index])
    }

    fn project_index(&self, uri: &str) -> Option<usize> {
        project_index(&self.projects, uri)
    }
}

fn project_index(projects: &[Arc<Server>], uri: &str) -> Option<usize> {
    if uri.starts_with("axiom:") {
        return (!projects.is_empty()).then_some(0);
    }
    let path = canonical_document_path(uri).ok()?;
    projects
        .iter()
        .position(|project| path.starts_with(&project.root))
}

fn supported_document_method(method: &str) -> bool {
    matches!(
        method,
        "textDocument/completion"
            | "textDocument/signatureHelp"
            | "textDocument/documentHighlight"
            | "textDocument/selectionRange"
            | "textDocument/hover"
            | "textDocument/definition"
            | "textDocument/references"
            | "textDocument/prepareRename"
            | "textDocument/rename"
            | "textDocument/documentSymbol"
            | "textDocument/formatting"
            | "textDocument/foldingRange"
            | "textDocument/semanticTokens/full"
            | "textDocument/codeAction"
            | "textDocument/inlayHint"
    )
}

fn snapshot_for<'a>(
    project: &Arc<Server>,
    cache: &'a mut Vec<(Arc<Server>, Snapshot)>,
    attempt: &Attempt<'_>,
) -> Result<&'a Snapshot> {
    if let Some(index) = cache
        .iter()
        .position(|(cached, _)| Arc::ptr_eq(cached, project))
    {
        return Ok(&cache[index].1);
    }
    attempt.enter(0);
    let snapshot = Snapshot::try_new(project.sources.clone(), project.at, &|| {
        attempt.checkpoint()
    })?;
    anyhow::ensure!(!attempt.interrupted(), axiom_syntax::Cancelled);
    cache.push((Arc::clone(project), snapshot));
    Ok(&cache.last().unwrap().1)
}

fn normalize_roots(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    let mut roots = roots.into_iter().map(normalize_root).collect::<Vec<_>>();
    roots.sort();
    roots.dedup();
    roots.sort_by(|left, right| {
        right
            .components()
            .count()
            .cmp(&left.components().count())
            .then_with(|| left.cmp(right))
    });
    roots
}

fn normalize_root(root: PathBuf) -> PathBuf {
    root.canonicalize().unwrap_or(root)
}

fn nested_roots(root: &Path, roots: &[PathBuf]) -> Vec<PathBuf> {
    roots
        .iter()
        .filter(|candidate| *candidate != root && candidate.starts_with(root))
        .cloned()
        .collect()
}

fn canonical_document_path(uri: &str) -> Result<PathBuf> {
    let path = uri_path(uri)?;
    if let Ok(path) = path.canonicalize() {
        return Ok(path);
    }
    if let (Some(parent), Some(name)) = (path.parent(), path.file_name())
        && let Ok(parent) = parent.canonicalize()
    {
        return Ok(parent.join(name));
    }
    Ok(path)
}

impl Server {
    fn load(
        root: PathBuf,
        excluded_roots: Vec<PathBuf>,
        at: Day,
        versioned_edits: bool,
    ) -> Result<Self> {
        let root_is_file = root.is_file();
        let sources = sources_for(&root, &excluded_roots)?;
        Ok(Self {
            root,
            root_is_file,
            excluded_roots,
            sources,
            at,
            versioned_edits,
            buffers: BTreeMap::new(),
        })
    }

    fn path(&self, uri: &str) -> Result<String> {
        if let Some(module) = uri.strip_prefix("axiom:/systems/") {
            return Ok(format!("@systems/{module}"));
        }
        let path = canonical_document_path(uri)?;
        let relative = if self.root_is_file && path == self.root {
            self.root
                .file_name()
                .context("file workspace root has no name")?
        } else {
            path.strip_prefix(&self.root).unwrap_or(&path).as_os_str()
        };
        Ok(relative.to_string_lossy().replace('\\', "/"))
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
                self.replace_buffer(&path, p.text_document.text);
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
                let (path, text) = (buffer.path.clone(), buffer.rope.to_string());
                self.replace_buffer(&path, text);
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
        let mut sources = sources_for(&self.root, &self.excluded_roots)?;
        for buffer in self.buffers.values() {
            let text = buffer.rope.to_string();
            match sources.binary_search_by(|source| source.path().cmp(&buffer.path)) {
                Ok(at) => sources[at].set_text(text),
                Err(at) => sources.insert(at, Source::new(buffer.path.as_str(), text)),
            }
        }
        for source in &mut sources {
            source.reuse_from(&self.sources);
        }
        self.sources = sources;
        Ok(())
    }
    fn replace_buffer(&mut self, path: &str, text: String) {
        match self
            .sources
            .binary_search_by(|source| source.path().cmp(path))
        {
            Ok(at) => self.sources[at].set_text(text),
            Err(at) => self.sources.insert(at, Source::new(path, text)),
        }
    }
    fn request(&self, r: &Request, snapshot: &Snapshot, attempt: &Attempt<'_>) -> Result<Value> {
        attempt.enter(2);
        let book = &snapshot.book();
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
                    .find(|(_, source)| source.path() == path)
                    .context("unknown source")?;
                return Ok(
                    json!({"text":source.text(),"languageId":"axiom","readOnly":file >= book.sources().len()}),
                );
            }
            "workspace/symbol" => {
                let p: lsp::WorkspaceSymbolParams = serde_json::from_value(r.params.clone())?;
                let symbols: Vec<_> = book
                    .declarations()
                    .take_while(|_| !attempt.checkpoint())
                    .filter(|d| book.text(d.name()).contains(&p.query))
                    .map(|d| {
                        json!({
                            "name": book.text(d.name()), "kind": declaration_kind(d),
                            "location": self.location(snapshot, d.location()),
                        })
                    })
                    .collect();
                return Ok(json!(symbols));
            }
            _ => {}
        }
        anyhow::ensure!(
            supported_document_method(&r.method),
            "method not supported: {}",
            r.method
        );
        let uri = r
            .params
            .pointer("/textDocument/uri")
            .and_then(Value::as_str)
            .context("request needs textDocument.uri")?;
        let path = self.path(uri)?;
        let (file, source) = book
            .all_sources()
            .enumerate()
            .find(|(_, s)| s.path() == path)
            .context("unknown document")?;
        let fallback;
        let rope = match self.buffers.get(uri) {
            Some(buffer) => &buffer.rope,
            None => {
                fallback = Rope::from_str(source.text());
                &fallback
            }
        };
        let doc = source.document();
        let position = r
            .params
            .get("position")
            .cloned()
            .map(serde_json::from_value::<lsp::Position>)
            .transpose()?;
        let at = position
            .map(|position| position_to_byte(rope, position).context("invalid UTF-16 position"))
            .transpose()?;
        if r.method == "textDocument/completion" {
            at.context("completion needs position")?;
        }
        match r.method.as_str() {
            "textDocument/signatureHelp" => {
                let params: lsp::SignatureHelpParams = serde_json::from_value(r.params.clone())?;
                let at = position_to_byte(rope, params.text_document_position_params.position)
                    .context("invalid UTF-16 position")?;
                return Ok(serde_json::to_value(services::signature(
                    book,
                    Location {
                        file: file as u32,
                        span: Span::new(at, at),
                    },
                ))?);
            }
            "textDocument/selectionRange" => {
                let params: lsp::SelectionRangeParams = serde_json::from_value(r.params.clone())?;
                let selections = params
                    .positions
                    .into_iter()
                    .map(|position| {
                        let at =
                            position_to_byte(rope, position).context("invalid UTF-16 position")?;
                        Ok(services::selection(
                            &doc,
                            rope,
                            at,
                            book.reference_at(file as u32, at as u32)
                                .map(|reference| reference.location.span),
                        ))
                    })
                    .collect::<Result<Vec<_>>>()?;
                return Ok(serde_json::to_value(selections)?);
            }
            _ => {}
        }
        let token = at.and_then(|at| doc.token_at(at as u32));
        let reference = at.and_then(|at| book.reference_at(file as u32, at as u32));
        let binding = reference.and_then(|reference| reference.binding());
        let name = match binding {
            Some(Binding::Global(name)) => Some(name),
            _ => None,
        };
        let definition = name.and_then(|name| book.definitions().get(&name));
        let rename_at = at.map(|at| Location {
            file: file as u32,
            span: Span {
                start: at as u32,
                end: at as u32,
            },
        });
        if file >= book.sources().len()
            && matches!(
                r.method.as_str(),
                "textDocument/formatting" | "textDocument/codeAction"
            )
        {
            return Ok(json!([]));
        }
        match r.method.as_str() {
            "textDocument/completion" => {
                let expected = services::argument_expectation(&doc, at.unwrap());
                let scope = book.scope_at(axiom_kernel::Location {
                    file: file as u32,
                    span: axiom_kernel::Span {
                        start: at.unwrap() as u32,
                        end: at.unwrap() as u32,
                    },
                });
                let mut names: std::collections::HashSet<_> = scope
                    .into_iter()
                    .flat_map(|scope| scope.declarations().map(|binding| binding.name))
                    .collect();
                let mut items: Vec<_> = book
                    .definitions()
                    .values()
                    .filter(|d| d.sort == Sort::Kind || !names.contains(book.text(d.name)))
                    .map(|d| {
                        let label = book.text(d.name);
                        let matching = expected.filter(|e| *e != axiom_kernel::expr::Expectation::Unit || !names.contains(label)).and_then(|e| e.matches_name(book, d.name));
                        let rank = match matching { Some(true) => 0, None => 1, Some(false) => 2 };
                        json!({
                            "label": label, "sortText": format!("{rank}:{label}"), "kind": completion_kind(d.sort),
                            "detail": format!("{:?} : {}", d.sort, book.text(d.kind)),
                            "documentation": book.property(d.name, "name"),
                        })
                    })
                    .collect();
                if let Some(scope) = scope {
                    items.extend(scope.declarations().filter(|binding| names.remove(binding.name)).map(|binding| json!({"label": binding.name, "kind":6, "sortText":format!("1:{}",binding.name), "detail": if matches!(binding.binding, Binding::Input(_)) {"occurrence input"} else {"local binding"}})));
                }
                items.extend(axiom_kernel::expr::Builtin::ALL.iter().map(|builtin| {
                    let info=builtin.signature();
                    json!({"label":info.name,"kind":3,"detail":info.label,"documentation":info.documentation,"sortText":format!("1:{}",info.name)})
                }));
                Ok(json!({"isIncomplete":false,"items":items}))
            }
            "textDocument/hover" => {
                let Some(token) = token else {
                    return Ok(Value::Null);
                };
                if let Some(builtin) = services::builtin_at(&doc, token.span) {
                    let info = builtin.signature();
                    return Ok(
                        json!({"contents":{"kind":"markdown","value":format!("```axiom\n{}\n```\n\n{}",info.label,info.documentation)},"range":span_range(rope,token.span)}),
                    );
                }
                let mut text = format!(
                    "`{}`",
                    doc.text(reference.map_or(token.span, |reference| reference.location.span))
                );
                let motions = name
                    .into_iter()
                    .flat_map(|name| book.code_events(name))
                    .count();
                if motions > 0 {
                    text.push_str(&format!(
                        "\n\nFact code identifies **{motions} authored motions**."
                    ));
                }
                if let Some(Binding::Parameter(name)) = binding {
                    let parameter = &book.parameters()[&name];
                    text.push_str(&format!(
                        "\n\nDated parameter `{}` ({} rows).",
                        book.text(name),
                        parameter.rows.len()
                    ));
                }
                if let Some(d) = definition {
                    text.push_str(&format!("\n\n{:?} : `{}`", d.sort, book.text(d.kind)));
                    for (key, property) in book.properties(d.name) {
                        text.push_str(&format!(
                            "\n\n{} {}",
                            book.text(key),
                            book.expression_text(property.value)
                        ));
                    }
                    let balances: Vec<_> = attempt
                        .run(snapshot)?
                        .positions
                        .iter()
                        .filter(|p| p.key.place.label() == d.name)
                        .map(|p| format!("{} {}", p.balance, book.text(p.key.unit)))
                        .collect();
                    if !balances.is_empty() {
                        text.push_str(&format!(
                            "\n\nBalance at {}: **{}**",
                            snapshot.at(),
                            balances.join(", ")
                        ));
                    }
                }
                Ok(json!({
                    "contents": {"kind": "markdown", "value": text},
                    "range": span_range(rope, reference.map_or(token.span, |reference| reference.location.span)),
                }))
            }
            "textDocument/definition" => {
                let offset = at.context("definition needs position")?;
                Ok(
                    match axiom_kernel::editor::definition(
                        book,
                        Location {
                            file: file as u32,
                            span: Span::new(offset, offset),
                        },
                    ) {
                        Some(axiom_kernel::editor::Definition::CodeEvents(locations)) => json!(
                            locations
                                .into_iter()
                                .map(|location| self.location(snapshot, location))
                                .collect::<Vec<_>>()
                        ),
                        Some(axiom_kernel::editor::Definition::Declaration(location)) => {
                            self.location(snapshot, location)
                        }
                        None => Value::Null,
                    },
                )
            }
            "textDocument/references" => {
                let params: lsp::ReferenceParams = serde_json::from_value(r.params.clone())?;
                let references: Vec<_> = binding
                    .into_iter()
                    .flat_map(|binding| book.references_to(binding))
                    .filter(|r| {
                        r.kind().is_cursor()
                            && (params.context.include_declaration || !r.is_declaration())
                    })
                    .map(|r| self.location(snapshot, r.location))
                    .collect();
                Ok(json!(references))
            }
            "textDocument/prepareRename" => Ok(rename_at
                .and_then(|at| snapshot.prepare_rename(at).ok())
                .map_or(Value::Null, |target| {
                    json!({
                        "range": span_range(rope, target.location.span),
                        "placeholder": target.placeholder,
                    })
                })),
            "textDocument/rename" => {
                let at = rename_at.context("rename needs position")?;
                let new = r
                    .params
                    .get("newName")
                    .and_then(Value::as_str)
                    .context("newName is required")?;
                let edits = snapshot.try_rename(at, new, &|| attempt.checkpoint())?;
                let mut changes = BTreeMap::<String, Vec<Value>>::new();
                for edit in edits {
                    let source = &book.sources()[edit.file as usize];
                    let rope = Rope::from_str(source.text());
                    changes
                        .entry(self.uri(source.path())?)
                        .or_default()
                        .push(json!({
                            "range": span_range(&rope, edit.edit.span),
                            "newText": edit.edit.text,
                        }));
                }
                Ok(self.workspace_edit(changes))
            }
            "textDocument/documentHighlight" => {
                let _: lsp::DocumentHighlightParams = serde_json::from_value(r.params.clone())?;
                let mut spans: Vec<_> = binding
                    .into_iter()
                    .flat_map(|binding| book.references_to(binding))
                    .filter(|reference| {
                        reference.kind().is_cursor() && reference.location.file as usize == file
                    })
                    .map(|reference| (reference.location.span, reference.is_declaration()))
                    .collect();
                spans.sort_unstable_by_key(|(span, declaration)| {
                    (span.start, span.end, !declaration)
                });
                spans.dedup_by_key(|(span, _)| *span);
                let highlights: Vec<_> = spans
                    .into_iter()
                    .map(|(span, declaration)| lsp::DocumentHighlight {
                        range: span_range(rope, span),
                        kind: Some(if declaration {
                            lsp::DocumentHighlightKind::WRITE
                        } else {
                            lsp::DocumentHighlightKind::READ
                        }),
                    })
                    .collect();
                Ok(serde_json::to_value(highlights)?)
            }
            "textDocument/documentSymbol" => {
                let symbols: Vec<_> = book.declarations()
                    .filter(|d| d.location().file as usize == file)
                    .map(|d| {
                        let name = match d { Declaration::Parameter(_) => book.text(d.name()).rsplit("::").next().unwrap(), _ => book.text(d.name()) };
                        json!({
                            "name": name, "kind": declaration_kind(d),
                            "range": span_range(rope, d.location().span),
                            "selectionRange": span_range(rope, d.identifier(book).map_or(d.location().span, |at| at.span)),
                        })
                    }).collect();
                Ok(json!(symbols))
            }
            "textDocument/formatting" => {
                let formatted = doc.format();
                if formatted == source.text() {
                    return Ok(json!([]));
                }
                Ok(json!([{
                    "range": span_range(rope, Span::new(0, source.text().len())),
                    "newText": formatted,
                }]))
            }
            "textDocument/foldingRange" => {
                let folds: Vec<_> = doc
                    .nodes
                    .iter()
                    .filter_map(|node| {
                        let start = byte_to_position(rope, node.span.start as usize)?;
                        let last = doc.nodes.get(node.subtree_end().checked_sub(1)?)?;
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
                for token in doc.tokens().iter() {
                    let mut start = token.span.start as usize;
                    // Ropey recognizes Unicode line separators as well as CRLF.
                    // Every encoded token must fit within one UTF-16 line.
                    for segment in token.text.split_inclusive(line_break) {
                        let text = segment.trim_end_matches(line_break);
                        if !text.is_empty() {
                            let pos =
                                byte_to_position(rope, start).context("invalid token position")?;
                            let delta_line = pos.line - previous_line;
                            let delta_column = if delta_line == 0 {
                                pos.character - previous_column
                            } else {
                                pos.character
                            };
                            data.extend([
                                delta_line,
                                delta_column,
                                text.encode_utf16().count() as u32,
                                semantic_kind(&token),
                                0,
                            ]);
                            previous_line = pos.line;
                            previous_column = pos.character;
                        }
                        start += segment.len();
                    }
                }
                Ok(json!({"data": data}))
            }
            "textDocument/codeAction" => {
                let params: lsp::CodeActionParams = serde_json::from_value(r.params.clone())?;
                let mut actions = Vec::new();
                for diagnostic in attempt
                    .run(snapshot)?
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
                            .any(|edit| edit.file as usize >= book.sources().len())
                        {
                            continue;
                        }
                        let mut changes = BTreeMap::<String, Vec<Value>>::new();
                        for edit in &fix.edits {
                            let source = &book.sources()[edit.file as usize];
                            let rope = Rope::from_str(source.text());
                            changes.entry(self.uri(source.path())?).or_default().push(json!({
                                "range": span_range(&rope, edit.edit.span), "newText": edit.edit.text,
                            }));
                        }
                        actions.push(json!({"title": fix.title, "kind": "quickfix", "edit": self.workspace_edit(changes)}));
                    }
                }
                Ok(json!(actions))
            }
            "textDocument/inlayHint" => {
                let params: lsp::InlayHintParams = serde_json::from_value(r.params.clone())?;
                let hints: Vec<_> = book.events().iter()
                    .filter(|e| e.location.file as usize == file && e.attribution.purpose != Sym(0))
                    .filter(|e| !source.text()[e.location.span.range()].contains('#'))
                    .filter_map(|e| {
                        let position = byte_to_position(rope, e.location.span.end.saturating_sub(1) as usize)?;
                        (position >= params.range.start && position <= params.range.end).then(|| json!({
                            "position": position, "label": format!(" #{}", book.text(e.attribution.purpose)),
                            "paddingLeft": true, "tooltip": "Purpose inferred from the party or its kind",
                        }))
                    }).collect();
                Ok(json!(hints))
            }
            _ => anyhow::bail!("method not supported: {}", r.method),
        }
    }
    fn workspace_edit(&self, changes: BTreeMap<String, Vec<Value>>) -> Value {
        if !self.versioned_edits {
            return json!({"changes": changes});
        }
        let documents: Vec<_> = changes
            .into_iter()
            .map(|(uri, edits)| {
                let version = self.buffers.get(&uri).map(|buffer| buffer.version);
                json!({"textDocument":{"uri":uri,"version":version},"edits":edits})
            })
            .collect();
        json!({"documentChanges":documents})
    }
    fn uri(&self, path: &str) -> Result<String> {
        if let Some(module) = path.strip_prefix("@systems/") {
            return Ok(format!("axiom:/systems/{module}"));
        }
        if let Some((uri, _)) = self.buffers.iter().find(|(_, buffer)| buffer.path == path) {
            return Ok(uri.clone());
        }
        let path = project::source_path(&self.root, path);
        Ok(
            url::Url::from_file_path(path.canonicalize().unwrap_or(path))
                .map_err(|_| anyhow::anyhow!("invalid source path"))?
                .to_string(),
        )
    }
    fn location(&self, snapshot: &Snapshot, location: Location) -> Value {
        let Some(source) = snapshot.book().source(location.file) else {
            return Value::Null;
        };
        let rope = Rope::from_str(source.text());
        json!({"uri":self.uri(source.path()).unwrap_or_default(),"range":span_range(&rope,location.span)})
    }
    fn diagnostics(&self, snapshot: &Snapshot, attempt: &Attempt<'_>) -> Result<Vec<Notification>> {
        let mut notifications = Vec::new();
        for (file, source) in snapshot.book().all_sources().enumerate() {
            let uri = self.uri(source.path())?;
            let rope = Rope::from_str(source.text());
            let diagnostics: Vec<_> = attempt
                .run(snapshot)?
                .diagnostics
                .iter()
                .filter(|d| d.location.file as usize == file)
                .map(|d| {
                    let related: Vec<_> = d.related.iter().map(|location| json!({
                        "location": self.location(snapshot, *location), "message": "defined here",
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
            notifications.push(Notification::new(
                "textDocument/publishDiagnostics".into(),
                json!({"uri":uri,"version":version,"diagnostics":diagnostics}),
            ));
        }
        Ok(notifications)
    }
}
fn sources_for(root: &Path, excluded_roots: &[PathBuf]) -> Result<Vec<Source>> {
    project::source_files_excluding(root, excluded_roots)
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
        if line_break(ch) {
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
fn declaration_kind(declaration: Declaration<'_>) -> u32 {
    match declaration {
        Declaration::Definition(d) => symbol_kind(d.sort),
        Declaration::Parameter(_) | Declaration::Input(..) => 14,
    }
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
fn line_break(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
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

#[cfg(test)]
mod source_cache_tests {
    use super::*;

    #[test]
    fn server_sources_share_cold_worker_parse_and_fork_only_the_edited_file() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().to_path_buf();
        std::fs::write(root.join("a.ax"), "account checking : bank\n  holds USD\n").unwrap();
        std::fs::write(root.join("b.ax"), "account savings : bank\n").unwrap();
        let at = "2026-01-31".parse().unwrap();
        let mut server = Arc::new(Server {
            root: root.clone(),
            root_is_file: false,
            excluded_roots: Vec::new(),
            sources: vec![
                Source::new("a.ax", "account checking : bank\n  holds USD\n"),
                Source::new("b.ax", "account savings : bank\n"),
            ],
            at,
            versioned_edits: false,
            buffers: BTreeMap::new(),
        });
        // Work captures an Arc<Server> before its cloned Sources are compiled.
        let view = Arc::clone(&server);
        let snapshot = Snapshot::new(view.sources.clone(), at);
        let parsed = snapshot.book().sources()[0].document().lexemes.as_ptr();
        assert_eq!(parsed, server.sources[0].document().lexemes.as_ptr());
        let request = Request::new(
            1.into(),
            "textDocument/foldingRange".into(),
            json!({
                "textDocument": {"uri": url::Url::from_file_path(root.join("a.ax")).unwrap().as_str()}
            }),
        );
        let latest = AtomicU64::new(0);
        let stopped = AtomicBool::new(false);
        let trace = AtomicU64::new(0);
        let (done, _) = crossbeam_channel::unbounded();
        let attempt = Attempt {
            epoch: 0,
            revision: 0,
            request: None,
            canceled: None,
            latest: &latest,
            stopped: &stopped,
            trace: &trace,
            done: &done,
            stage: AtomicU64::new(0),
            checks: AtomicU64::new(0),
        };
        let first = server.request(&request, &snapshot, &attempt).unwrap();
        assert_eq!(
            first,
            server.request(&request, &snapshot, &attempt).unwrap()
        );
        Arc::make_mut(&mut server).replace_buffer("b.ax", "account reserve : bank\n".into());
        let next = Snapshot::new(server.sources.clone(), at);
        assert_eq!(parsed, next.book().sources()[0].document().lexemes.as_ptr());
        assert!(view.sources[1].text().contains("savings"));
        assert!(server.sources[1].text().contains("reserve"));
        assert_ne!(
            snapshot.book().sources()[1].document().lexemes.as_ptr(),
            next.book().sources()[1].document().lexemes.as_ptr()
        );
        let buffer_uri = url::Url::from_file_path(root.join("b.ax"))
            .unwrap()
            .to_string();
        Arc::make_mut(&mut server).buffers.insert(
            buffer_uri,
            Buffer {
                rope: Rope::from_str("account reserve : bank\n"),
                version: 2,
                path: "b.ax".into(),
            },
        );
        let edited_parse = server.sources[1].document().lexemes.as_ptr();
        std::fs::write(root.join("c.ax"), "account external : bank\n").unwrap();
        let watched = Notification::new(
            "workspace/didChangeWatchedFiles".into(),
            json!({"changes":[{"uri":url::Url::from_file_path(root.join("c.ax")).unwrap().as_str(),"type":1}]}),
        );
        assert!(Arc::make_mut(&mut server).notification(&watched).unwrap());
        assert_eq!(server.sources[0].document().lexemes.as_ptr(), parsed);
        assert_eq!(server.sources[1].document().lexemes.as_ptr(), edited_parse);
        assert!(server.sources[1].text().contains("reserve"));
        let refreshed = Snapshot::new(server.sources.clone(), at);
        assert_eq!(refreshed.book().sources().len(), 3);
        assert_eq!(
            refreshed.book().sources()[0].document().lexemes.as_ptr(),
            parsed
        );
        assert_eq!(
            refreshed.book().sources()[1].document().lexemes.as_ptr(),
            edited_parse
        );

        assert!(
            server
                .sources
                .windows(2)
                .all(|pair| pair[0].path() < pair[1].path())
        );
        // A real disk change replaces the first owner while preserving the second.
        std::fs::write(root.join("a.ax"), "account checking : bank\n  holds EUR\n").unwrap();
        let watched = Notification::new(
            "workspace/didChangeWatchedFiles".into(),
            json!({
                "changes":[{"uri":url::Url::from_file_path(root.join("a.ax")).unwrap().as_str(),"type":2}]
            }),
        );
        assert!(Arc::make_mut(&mut server).notification(&watched).unwrap());
        let final_snapshot = Snapshot::new(server.sources.clone(), at);
        assert_ne!(
            final_snapshot.book().sources()[0]
                .document()
                .lexemes
                .as_ptr(),
            parsed
        );
        assert_eq!(
            final_snapshot.book().sources()[1]
                .document()
                .lexemes
                .as_ptr(),
            edited_parse
        );
        assert!(view.sources[0].text().contains("USD"));
        assert!(server.sources[0].text().contains("EUR"));
    }

    #[test]
    fn adding_a_nested_folder_rebuilds_only_the_changed_root() {
        let directory = tempfile::tempdir().unwrap();
        let parent = directory.path().join("parent");
        let child = parent.join("child");
        let other = directory.path().join("other");
        std::fs::create_dir_all(&child).unwrap();
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(parent.join("parent.ax"), "account parent : bank\n").unwrap();
        std::fs::write(child.join("child.ax"), "account child : bank\n").unwrap();
        std::fs::write(other.join("other.ax"), "account other : bank\n").unwrap();
        let at = "2026-01-31".parse().unwrap();
        let mut workspace =
            Workspace::load(vec![parent.clone(), other.clone()], at, false).unwrap();
        let untouched = workspace
            .projects
            .iter()
            .find(|project| project.root == other)
            .unwrap()
            .clone();
        let previous_parent = workspace
            .projects
            .iter()
            .find(|project| project.root == parent)
            .unwrap()
            .clone();
        workspace
            .set_roots(vec![parent.clone(), child.clone(), other.clone()])
            .unwrap();
        let current_parent = workspace
            .projects
            .iter()
            .find(|project| project.root == parent)
            .unwrap();
        let current_other = workspace
            .projects
            .iter()
            .find(|project| project.root == other)
            .unwrap();
        let current_child = workspace
            .projects
            .iter()
            .find(|project| project.root == child)
            .unwrap();
        assert!(!Arc::ptr_eq(&previous_parent, current_parent));
        assert!(Arc::ptr_eq(&untouched, current_other));
        assert!(
            !current_parent
                .sources
                .iter()
                .any(|source| source.path().contains("child"))
        );
        assert_eq!(current_child.sources.len(), 1);

        let previous_other = Arc::clone(current_other);
        let previous_child = Arc::clone(current_child);
        std::fs::write(parent.join("new.ax"), "account added : bank\n").unwrap();
        let watched = Notification::new(
            "workspace/didChangeWatchedFiles".into(),
            json!({"changes":[{"uri":url::Url::from_file_path(parent.join("new.ax")).unwrap().as_str(),"type":1}]}),
        );
        assert!(workspace.notification(&watched).unwrap());
        assert!(Arc::ptr_eq(
            &previous_other,
            workspace.projects.iter().find(|p| p.root == other).unwrap()
        ));
        assert!(Arc::ptr_eq(
            &previous_child,
            workspace.projects.iter().find(|p| p.root == child).unwrap()
        ));
        assert!(
            workspace
                .projects
                .iter()
                .find(|p| p.root == parent)
                .unwrap()
                .sources
                .iter()
                .any(|s| s.path() == "new.ax")
        );
    }
}
