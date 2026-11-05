//! Caller-owned draft analysis. Financial sessions and their undo history are untouched.
use super::{Documents, Ledger, Preview, error};
use axiom_kernel::{Location, Snapshot, Source, Span, editor};
use std::{collections::BTreeSet, sync::Arc};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Analysis {
    snapshot: Snapshot,
    base: Arc<Snapshot>,
}

#[wasm_bindgen]
impl Ledger {
    /// Capture all unapplied authored drafts in one immutable analysis snapshot.
    pub fn analyze(&self, drafts: &str) -> Result<Analysis, JsValue> {
        let drafts: Vec<Source> = serde_json::from_str(drafts).map_err(error)?;
        let current = self.session.snapshot();
        let authored = current.book().sources();
        let mut sources = None;
        let mut seen = BTreeSet::new();
        for draft in drafts {
            let index = authored
                .iter()
                .position(|source| source.path() == draft.path())
                .ok_or_else(|| error("analysis drafts need an authored document"))?;
            if !seen.insert(index) {
                return Err(error("analysis drafts contain a duplicate path"));
            }
            if authored[index].text() != draft.text() {
                sources.get_or_insert_with(|| authored.to_vec())[index] = draft;
            }
        }
        Ok(Analysis {
            snapshot: sources.map_or_else(
                || current.on(current.at()),
                |sources| Snapshot::new(sources, current.at()),
            ),
            base: current,
        })
    }
}

#[wasm_bindgen]
impl Analysis {
    pub fn base_revision(&self) -> String {
        self.base.revision().to_owned()
    }
    pub fn revision(&self) -> String {
        self.snapshot.revision().to_owned()
    }
    pub fn at(&self) -> String {
        self.snapshot.at().to_string()
    }
    /// Documents and locations belong to this captured draft, including imports.
    pub fn documents(&self) -> Result<String, JsValue> {
        serde_json::to_string(&Documents(self.snapshot.book())).map_err(error)
    }
    pub fn preview(&self) -> Result<String, JsValue> {
        serde_json::to_string(&Preview {
            base_revision: self.base.revision(),
            revision: self.snapshot.revision(),
            diagnostics: &self.snapshot.run().diagnostics,
            source_diagnostics: self.snapshot.book().diagnostics(),
            before: self.base.query(&Default::default()),
            balance: self.snapshot.query(&Default::default()),
        })
        .map_err(error)
    }
    /// Propose caller-supplied output against this immutable authored draft.
    pub fn source_preview(&self, name: &str, outputs: &str) -> Result<String, JsValue> {
        let outputs: Vec<String> = serde_json::from_str(outputs).map_err(error)?;
        let mut proposal =
            axiom_input::document::preview_source(&self.snapshot, name, &outputs).map_err(error)?;
        let final_snapshot = axiom_input::document::preview(&self.snapshot, &proposal);
        proposal.revision = self.base.revision().into();
        proposal.changes = final_snapshot
            .book()
            .sources()
            .iter()
            .filter_map(|source| {
                let before = self
                    .base
                    .book()
                    .sources()
                    .iter()
                    .find(|s| s.path() == source.path())
                    .map(|s| s.text());
                (before != Some(source.text())).then(|| axiom_kernel::session::ProjectEdit {
                    path: source.path().into(),
                    before: before.map(str::to_owned),
                    after: source.text().into(),
                })
            })
            .collect();
        serde_json::to_string(&proposal).map_err(error)
    }
    pub fn definition(&self, path: &str, offset: u32) -> Result<String, JsValue> {
        let at = self.location(path, offset)?;
        let definition = editor::definition(self.snapshot.book(), at);
        let targets = match &definition {
            Some(editor::Definition::Declaration(at)) => std::slice::from_ref(at),
            Some(editor::Definition::CodeEvents(targets)) => targets.as_slice(),
            None => &[],
        };
        serde_json::to_string(targets).map_err(error)
    }
    pub fn signature_help(&self, path: &str, offset: u32) -> Result<String, JsValue> {
        let at = self.location(path, offset)?;
        serde_json::to_string(&editor::signature_help(self.snapshot.book(), at)).map_err(error)
    }
}

impl Analysis {
    fn location(&self, path: &str, offset: u32) -> Result<Location, JsValue> {
        let (file, source) = self
            .snapshot
            .book()
            .all_sources()
            .enumerate()
            .find(|(_, source)| source.path() == path)
            .ok_or_else(|| error("analysis document is missing"))?;
        if !source.text().is_char_boundary(offset as usize) {
            return Err(error("analysis offset must be a UTF-8 boundary"));
        }
        Ok(Location {
            file: file as u32,
            span: Span {
                start: offset,
                end: offset,
            },
        })
    }
}
