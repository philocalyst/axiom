//! Small JSON boundary: money is serialized as decimal text, never JS Number.
use axiom_kernel::{
    FileEdit, Session, Source,
    forecast::{Spec, forecast},
    query::Query,
};
use serde::Serialize;
use std::sync::atomic::AtomicBool;
#[cfg(all(feature = "threads", target_arch = "wasm32"))]
pub use wasm_bindgen_rayon::init_thread_pool;

#[derive(Serialize)]
struct Document<'a> {
    file: usize,
    path: &'a str,
    text: &'a str,
    #[serde(rename = "readOnly")]
    read_only: bool,
}
struct Documents<'a>(&'a axiom_kernel::Book);
impl Serialize for Documents<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let book = self.0;
        serializer.collect_seq(
            book.all_sources()
                .enumerate()
                .map(|(file, source)| Document {
                    file,
                    path: source.path(),
                    text: source.text(),
                    read_only: file >= book.sources().len(),
                }),
        )
    }
}
#[derive(Serialize)]
struct Preview<'a> {
    base_revision: &'a str,
    revision: &'a str,
    diagnostics: &'a [axiom_kernel::Diagnostic],
    source_diagnostics: &'a [axiom_kernel::Diagnostic],
    before: axiom_kernel::query::Table<'a>,
    balance: axiom_kernel::query::Table<'a>,
}
use wasm_bindgen::prelude::*;
mod analysis;
pub use analysis::Analysis;
#[wasm_bindgen]
pub struct Ledger {
    session: Session,
}
fn error(error: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&error.to_string())
}
#[wasm_bindgen]
impl Ledger {
    #[wasm_bindgen(constructor)]
    pub fn new(today: &str) -> Result<Ledger, JsValue> {
        let at = today.parse().map_err(error)?;
        Ok(Self {
            session: Session::new(Vec::new(), at),
        })
    }
    /// Change the book date while preserving source and editor history.
    pub fn set_date(&mut self, today: &str) -> Result<(), JsValue> {
        self.session.set_date(today.parse().map_err(error)?);
        Ok(())
    }
    pub fn load(&mut self, sources: &str) -> Result<String, JsValue> {
        let sources: Vec<Source> = serde_json::from_str(sources).map_err(error)?;
        self.session = Session::new(sources, self.session.snapshot().at());
        Ok(self.session.snapshot().revision().to_owned())
    }
    pub fn replace(&mut self, path: &str, text: &str) -> String {
        self.session.replace(path, text).after
    }
    pub fn replace_checked(
        &mut self,
        expected: &str,
        path: &str,
        text: &str,
    ) -> Result<String, JsValue> {
        serde_json::to_string(
            &self
                .session
                .replace_checked(expected, path, text)
                .map_err(error)?,
        )
        .map_err(error)
    }
    pub fn revision(&self) -> String {
        self.session.snapshot().revision().to_owned()
    }
    pub fn sources(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.session.snapshot().book().sources()).map_err(error)
    }
    /// Includes immutable system modules for navigation. Export and persistence
    /// use `sources`, which contains only the user's authored documents.
    pub fn documents(&self) -> Result<String, JsValue> {
        serde_json::to_string(&Documents(self.session.snapshot().book())).map_err(error)
    }
    pub fn query(&self, query: &str) -> Result<String, JsValue> {
        let query: Query = serde_json::from_str(query).map_err(error)?;
        serde_json::to_string(&self.session.snapshot().query(&query)).map_err(error)
    }
    pub fn diagnostics(&self) -> Result<String, JsValue> {
        serde_json::to_string(&self.session.snapshot().run().diagnostics).map_err(error)
    }
    pub fn apply(&mut self, expected: &str, edits: &str) -> Result<String, JsValue> {
        let edits: Vec<FileEdit> = serde_json::from_str(edits).map_err(error)?;
        serde_json::to_string(&self.session.apply(expected, &edits).map_err(error)?).map_err(error)
    }
    /// Plain source output supplied by the caller; browsers never run commands.
    pub fn source_preview(&self, name: &str, outputs: &str) -> Result<String, JsValue> {
        let outputs: Vec<String> = serde_json::from_str(outputs).map_err(error)?;
        serde_json::to_string(
            &axiom_input::document::preview_source(&self.session.snapshot(), name, &outputs)
                .map_err(error)?,
        )
        .map_err(error)
    }
    /// One revision check and one undo step cover every created/replaced file.
    pub fn apply_source(&mut self, proposal: &str) -> Result<String, JsValue> {
        let proposal: axiom_input::document::SourceProposal =
            serde_json::from_str(proposal).map_err(error)?;
        serde_json::to_string(
            &self
                .session
                .replace_project_checked(&proposal.revision, &proposal.changes)
                .map_err(error)?,
        )
        .map_err(error)
    }
    pub fn preview(&self, path: &str, text: &str) -> Result<String, JsValue> {
        let current = self.session.snapshot();
        let draft = current.preview(path, text);
        serde_json::to_string(&Preview {
            base_revision: current.revision(),
            revision: draft.revision(),
            diagnostics: &draft.run().diagnostics,
            source_diagnostics: draft.book().diagnostics(),
            before: current.query(&Query::default()),
            balance: draft.query(&Query::default()),
        })
        .map_err(error)
    }
    /// Format a draft without changing the session or evaluating its finances.
    pub fn format(&self, path: &str, text: &str) -> Result<String, JsValue> {
        let snapshot = self.session.snapshot();
        let source = snapshot
            .book()
            .sources()
            .iter()
            .find(|source| source.path() == path)
            .ok_or_else(|| error("formatting needs an authored document"))?;
        Ok(if source.text() == text {
            source.document().format().into_owned()
        } else {
            axiom_syntax::Document::parse(text).format().into_owned()
        })
    }
    /// Declared account names and available adapters for an import dialog.
    pub fn import_options(&self) -> Result<String, JsValue> {
        serde_json::to_string(&axiom_input::import_options(&self.session.snapshot())).map_err(error)
    }
    /// Reconcile against the existing snapshot's run and compile-check the proposal.
    /// The proposal is not executed or persisted.
    pub fn import_preview(
        &self,
        text: &str,
        format: &str,
        account: Option<String>,
    ) -> Result<String, JsValue> {
        let imported = axiom_input::import_statement(
            &self.session.snapshot(),
            text,
            format,
            account.as_deref(),
        )
        .map_err(|problem| error(format!("{problem:#}")))?;
        serde_json::to_string(&imported).map_err(error)
    }
    pub fn forecast(&self, spec: &str) -> Result<String, JsValue> {
        let spec: Spec = serde_json::from_str(spec).map_err(error)?;
        serde_json::to_string(&forecast(
            &self.session.snapshot(),
            &spec,
            &AtomicBool::new(false),
        ))
        .map_err(error)
    }
    pub fn undo(&mut self) -> bool {
        self.session.undo()
    }
    pub fn redo(&mut self) -> bool {
        self.session.redo()
    }
}
