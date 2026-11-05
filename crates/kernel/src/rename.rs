//! Semantic source edits. Recompilation proves that every existing reference
//! and declaration keeps its binding before an editor receives a workspace edit.
use crate::{
    Allowance, Binding, Book, CodeScope, Edit, Escalation, FileEdit, Location, Namespace, Payment,
    ReferenceKind, Severity, Snapshot, Sort, Span, StreamKind, Sym,
};
use axiom_syntax::{Cancellation, Cancelled, Control, Never};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct RenameTarget<'a> {
    pub binding: Binding,
    pub location: Location,
    pub placeholder: &'a str,
}
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct RenameError(&'static str);
type Result<T> = std::result::Result<T, RenameError>;
impl From<Cancelled> for RenameError {
    fn from(_: Cancelled) -> Self {
        Self("analysis cancelled")
    }
}
fn candidate(
    book: &Book,
    edits: &[FileEdit],
    at: crate::Day,
    control: &impl Control,
) -> Result<Snapshot> {
    control.checkpoint()?;
    let next = crate::compile::compile_controlled(apply(book, edits)?, control)?;
    control.checkpoint()?;
    Ok(Snapshot::from_book(next, at))
}

fn declaration(book: &Book, name: Sym) -> Option<(u32, Span)> {
    let declaration = book.declaration(Binding::Global(name))?;
    if !declaration.is_authored() {
        return None;
    }
    let identifier = declaration.identifier(book)?;
    Some((identifier.file, identifier.span))
}
fn annotation(book: &Book, name: Sym) -> Option<(u32, u32)> {
    let (file, span) = declaration(book, name)?;
    let source = book.source(file)?;
    let doc = source.document();
    let node = doc
        .nodes
        .partition_point(|node| node.span.start < book.definitions[&name].location.span.start);
    (!doc.words(node).iter().any(|token| token.text == ":")).then_some((file, span.end))
}
fn key(book: &Book, name: Sym) -> (u32, &str, bool) {
    (
        name.namespace() as u32,
        book.text(name),
        book.definitions.contains_key(&name),
    )
}
fn mapped<'a>(book: &'a Book, names: &'a BTreeMap<Sym, String>, name: Sym) -> (u32, &'a str, bool) {
    let (space, text, defined) = key(book, name);
    (
        space,
        names.get(&name).map_or(text, String::as_str),
        defined,
    )
}
fn same_purpose_from(
    book: &Book,
    names: &BTreeMap<Sym, String>,
    old: crate::PurposeFrom,
    next: &Book,
    new: crate::PurposeFrom,
) -> bool {
    use crate::PurposeFrom::*;
    match (old, new) {
        (Written, Written) | (Derived, Derived) => true,
        (Contract(a), Contract(b))
        | (Entity(a), Entity(b))
        | (PartyKind(a), PartyKind(b))
        | (Definition(a), Definition(b)) => mapped(book, names, a) == key(next, b),
        _ => false,
    }
}
struct Relocation {
    cuts: Vec<((u32, u32, bool), i64)>,
}
impl Relocation {
    fn new(edits: &[FileEdit]) -> Self {
        let mut file = u32::MAX;
        let mut shift = 0;
        let cuts = edits
            .iter()
            .map(|edit| {
                if edit.file != file {
                    file = edit.file;
                    shift = 0
                }
                shift += edit.edit.text.len() as i64
                    - i64::from(edit.edit.span.end - edit.edit.span.start);
                (
                    (
                        file,
                        edit.edit.span.end,
                        edit.edit.span.start == edit.edit.span.end,
                    ),
                    shift,
                )
            })
            .collect();
        Self { cuts }
    }
    fn at(&self, file: u32, at: u32, end: bool) -> u32 {
        let limit = (file, at, !end);
        let count = self.cuts.partition_point(|(key, _)| *key <= limit);
        let shift = count
            .checked_sub(1)
            .and_then(|index| self.cuts.get(index))
            .filter(|((f, _, _), _)| *f == file)
            .map_or(0, |(_, shift)| *shift);
        (i64::from(at) + shift) as u32
    }
}
fn apply(book: &Book, edits: &[FileEdit]) -> Result<Vec<crate::Source>> {
    book.sources
        .iter()
        .enumerate()
        .map(|(file, source)| {
            let edits: Vec<_> = edits
                .iter()
                .filter(|edit| edit.file as usize == file)
                .map(|edit| edit.edit.clone())
                .collect();
            Ok(source.with_text(axiom_syntax::apply(source.text(), &edits).map_err(RenameError)?))
        })
        .collect()
}
// Entities, codes and enumeration labels share Value::Name. Reads of a word
// field can depend on a spelling collision. Preserving only static references
// does not prove that comparison invariant.
fn word_collision(book: &Book, name: Sym) -> bool {
    let code = name.namespace() == Namespace::Value && book.text(name).starts_with('^');
    if !code
        && book
            .definitions
            .get(&name)
            .is_none_or(|d| d.sort != Sort::Entity)
    {
        return false;
    }
    let fields: std::collections::BTreeSet<_> = book
        .definitions
        .values()
        .flat_map(|d| &d.slots)
        .filter(|s| matches!(&s.range,crate::schema::Range::Words(words) if words.contains(&name)))
        .map(|s| book.text(s.name))
        .collect();
    let parameters: std::collections::BTreeSet<_> = book
        .parameters
        .values()
        .filter(|p| p.variants.keys().any(|keys| keys.contains(&name)))
        .flat_map(|p| {
            let full = book.text(p.name);
            [
                (full, p.shape.timed()),
                (full.rsplit("::").next().unwrap(), p.shape.timed()),
            ]
        })
        .collect();
    if fields.is_empty() && parameters.is_empty() {
        return false;
    }
    book.expressions().any(|expression| {
        expression.program().is_ok_and(|program| {
            let mut collision = false;
            program.visit_name_uses(|use_| {
                collision |= match use_.value_kind(Some(&book.names)) {
                    Some((_, Some((callee, index)))) => {
                        parameters.contains(&(callee, false))
                            || index > 0 && parameters.contains(&(callee, true))
                            || fields.contains(use_.text().rsplit('.').next().unwrap())
                    }
                    Some((_, None)) => fields.contains(use_.text().rsplit('.').next().unwrap()),
                    None => false,
                };
            });
            collision
        })
    })
}

impl Snapshot {
    /// Shared eligibility and source identity for prepareRename and rename.
    pub fn prepare_rename(&self, at: Location) -> Result<RenameTarget<'_>> {
        let book = self.book();
        let reference = book
            .reference_at(at.file, at.span.start)
            .ok_or(RenameError("no declared binding at this position"))?;
        let binding = reference
            .binding()
            .ok_or(RenameError("no declared binding at this position"))?;
        let source = book
            .source(reference.location.file)
            .ok_or(RenameError("unknown source"))?;
        let placeholder = &source.text()[reference.location.span.range()];
        match binding {
            Binding::Parameter(name) => {
                let declaration = book
                    .declaration(binding)
                    .ok_or(RenameError("unknown parameter"))?;
                if declaration.location().file as usize >= book.sources.len() {
                    return Err(RenameError("shipped-system parameters cannot be renamed"));
                }
                let leaf = book.text(name).rsplit("::").next().unwrap();
                if book.references.iter().any(|reference| {
                    matches!(reference.target, crate::ReferenceTarget::ParameterLateBound)
                        && book.source(reference.location.file).is_some_and(|source| {
                            &source.text()[reference.location.span.range()] == leaf
                        })
                }) {
                    return Err(RenameError(
                        "parameter lookup depends on its caller's scope",
                    ));
                }
            }
            Binding::Input(id) => {
                if book.input(id).location.file as usize >= book.sources.len() {
                    return Err(RenameError("shipped-system inputs cannot be renamed"));
                }
                if caller_dependent(book, placeholder) {
                    return Err(RenameError(
                        "input rename may affect a caller-dependent expression",
                    ));
                }
            }
            Binding::Local(origin) => {
                if origin.file as usize >= book.sources.len() {
                    return Err(RenameError("shipped-system bindings cannot be renamed"));
                }
                if caller_dependent(book, placeholder) {
                    return Err(RenameError(
                        "local rename may affect a caller-dependent expression",
                    ));
                }
            }
            Binding::Global(name)
                if name.namespace() == Namespace::Value && book.text(name).starts_with('^') =>
            {
                if book.text(name).parse::<crate::provenance::BankId>().is_ok() {
                    return Err(RenameError(
                        "generated observation identities cannot be renamed",
                    ));
                }
                // Open's parser requires an exact code. Incomplete source
                // cannot prove selector identity, while deferred schema records
                // may intentionally have no executable expression program.
                if book
                    .diagnostics
                    .iter()
                    .any(|d| d.severity == Severity::Error)
                {
                    return Err(RenameError("code selector or source has errors"));
                }
                if !book
                    .authored_sources()
                    .any(|source| source.codes().contains(&name))
                {
                    return Err(RenameError("code has no authored carrier"));
                }
                if book
                    .references_to(binding)
                    .any(|reference| reference.location.file as usize >= book.sources.len())
                {
                    return Err(RenameError("code rename would edit a shipped system"));
                }
                if word_collision(book, name) {
                    return Err(RenameError(
                        "code spelling participates in a dynamic enumeration comparison",
                    ));
                }
            }
            Binding::Global(name) => {
                let default_party = book.references.iter().any(|r| {
                    r.kind() == ReferenceKind::ImplicitParty
                        && (r.symbol() == Some(name)
                            || book.definitions.get(&name).is_some_and(|d| {
                                d.sort == Sort::Contract
                                    && d.location.file == r.location.file
                                    && d.location.span.start <= r.location.span.start
                                    && r.location.span.end <= d.location.span.end
                            }))
                });
                if default_party {
                    return Err(RenameError(
                        "rename requires an explicit `with` party on this contract",
                    ));
                }
                let declaration = book
                    .declaration(binding)
                    .ok_or(RenameError("unresolved names cannot be renamed"))?;
                if !declaration.is_authored()
                    || declaration.location().file as usize >= book.sources.len()
                {
                    return Err(RenameError(
                        "built-in and shipped-system symbols cannot be renamed",
                    ));
                }
                if book.text(name) == "me" && name.namespace() == Namespace::Value {
                    return Err(RenameError(
                        "me supplies implicit ownership and cannot be renamed",
                    ));
                }
                if book.references.iter().any(|r| {
                    r.symbol() == Some(name)
                        && (r.kind() == ReferenceKind::LateBound
                            || r.kind().is_symbol()
                                && r.location.file as usize >= book.sources.len())
                }) {
                    return Err(RenameError(
                        "a use is caller-dependent or belongs to a shipped system",
                    ));
                }
                if word_collision(book, name) {
                    return Err(RenameError(
                        "entity spelling participates in a dynamic enumeration comparison",
                    ));
                }
            }
        }
        Ok(RenameTarget {
            binding,
            location: reference.location,
            placeholder,
        })
    }
    /// Plan component edits, preserve omitted kinds explicitly, then reject
    /// captures, ambiguous aliases and changes to unrelated canonical bindings.
    pub fn rename(&self, at: Location, new_name: &str) -> Result<Vec<FileEdit>> {
        self.rename_controlled(at, new_name, &Never)
    }
    pub fn try_rename(
        &self,
        at: Location,
        new_name: &str,
        cancelled: &(dyn Fn() -> bool + Sync),
    ) -> Result<Vec<FileEdit>> {
        self.rename_controlled(at, new_name, &Cancellation::new(cancelled))
    }
    fn rename_controlled(
        &self,
        at: Location,
        new_name: &str,
        control: &impl Control,
    ) -> Result<Vec<FileEdit>> {
        control.checkpoint()?;
        let target = self.prepare_rename(at)?;
        control.checkpoint()?;
        if let Binding::Parameter(name) = target.binding {
            return rename_parameter(self, name, new_name, control);
        }
        let Binding::Global(name) = target.binding else {
            return rename_local(self, target, new_name, control);
        };
        let book = self.book();
        if name.namespace() == Namespace::Value && book.text(name).starts_with('^') {
            return rename_code(self, name, new_name, control);
        }
        let old = book.text(name);
        let (prefix, old_leaf) = old
            .rsplit_once('/')
            .map_or(("", old), |(prefix, leaf)| (prefix, leaf));
        let leaf = if let Some((given, leaf)) = new_name.rsplit_once('/') {
            if given != prefix {
                return Err(RenameError(
                    "rename must preserve the existing namespace prefix",
                ));
            }
            leaf
        } else {
            new_name
        };
        if leaf.is_empty()
            || !leaf
                .chars()
                .all(|c| c.is_alphanumeric() || "_-".contains(c))
        {
            return Err(RenameError(
                "name must contain only letters, digits, _ and -",
            ));
        }
        if leaf == old_leaf {
            return Ok(Vec::new());
        }
        let full = if prefix.is_empty() {
            leaf.to_string()
        } else {
            format!("{prefix}/{leaf}")
        };
        if book
            .names
            .get_in(name.namespace(), &full)
            .is_some_and(|candidate| candidate != name && book.definitions.contains_key(&candidate))
        {
            return Err(RenameError("name already has a declaration"));
        }
        let mut edits = Vec::new();
        let mut annotations = BTreeMap::new();
        for reference in &book.references {
            control.checkpoint()?;
            if reference.symbol() != Some(name) {
                continue;
            }
            match reference.kind() {
                ReferenceKind::Declaration | ReferenceKind::Use | ReferenceKind::Qualifier => edits
                    .push(FileEdit {
                        file: reference.location.file,
                        edit: Edit {
                            span: reference.location.span,
                            text: leaf.into(),
                        },
                    }),
                ReferenceKind::ImplicitParty => {
                    unreachable!("default party rename is guarded before planning")
                }
                ReferenceKind::ImplicitKind => {
                    // The dependency belongs to an account declaration. Keep
                    // its address and spell its renamed kind explicitly.
                    let account = book
                        .references
                        .iter()
                        .find(|r| {
                            r.kind() == ReferenceKind::Declaration
                                && r.location == reference.location
                        })
                        .and_then(|r| r.symbol())
                        .ok_or(RenameError("implicit kind has no declaration"))?;
                    if let Some((file, end)) = annotation(book, account) {
                        annotations.insert((file, end), full.clone());
                    }
                }
                _ => {}
            }
        }
        if matches!(book.definitions[&name].sort, Sort::Account | Sort::Asset)
            && let Some((file, end)) = annotation(book, name)
        {
            annotations.insert(
                (file, end),
                book.text(book.definitions[&name].kind).to_string(),
            );
        }
        for ((file, end), kind) in annotations {
            control.checkpoint()?;
            edits.push(FileEdit {
                file,
                edit: Edit {
                    span: Span { start: end, end },
                    text: format!(" : {kind}"),
                },
            })
        }
        edits.sort_by_key(|edit| (edit.file, edit.edit.span.start, edit.edit.span.end));
        edits.dedup_by(|a, b| {
            a.file == b.file && a.edit.span == b.edit.span && a.edit.text == b.edit.text
        });
        if edits
            .iter()
            .any(|edit| edit.file as usize >= book.sources.len())
        {
            return Err(RenameError("rename would edit a shipped system"));
        }
        let mut names = BTreeMap::new();
        // An entity component can change several canonical account addresses.
        // Derive those identities from the actual declaration edits, never by
        // replacing substrings in canonical names.
        for &name in book.definitions.keys() {
            control.checkpoint()?;
            let Some((file, span)) = declaration(book, name) else {
                continue;
            };
            let changes: Vec<_> = edits
                .iter()
                .filter(|e| {
                    e.file == file
                        && e.edit.span.start >= span.start
                        && e.edit.span.end <= span.end
                        && e.edit.span.start < e.edit.span.end
                })
                .map(|e| Edit {
                    span: Span {
                        start: e.edit.span.start - span.start,
                        end: e.edit.span.end - span.start,
                    },
                    text: e.edit.text.clone(),
                })
                .collect();
            if changes.is_empty() {
                continue;
            }
            let new = axiom_syntax::apply(book.text(name), &changes).map_err(RenameError)?;
            names.insert(name, new);
        }
        let next = candidate(book, &edits, self.at(), control)?;
        validate(book, next.book(), &names, &BTreeMap::new(), &edits, control)?;
        Ok(edits)
    }
}
fn rename_code(
    snapshot: &Snapshot,
    name: Sym,
    requested: &str,
    control: &impl Control,
) -> Result<Vec<FileEdit>> {
    let leaf = requested.strip_prefix('^').unwrap_or(requested);
    let full = format!("^{leaf}");
    if full.parse::<crate::provenance::BankId>().is_ok() {
        return Err(RenameError(
            "generated observation identities cannot be renamed",
        ));
    }
    if leaf.split('/').any(|part| {
        part.is_empty()
            || !part
                .chars()
                .all(|c| c.is_alphanumeric() || "_-".contains(c))
    }) {
        return Err(RenameError(
            "code needs nonempty names of letters, digits, _ and - separated by /",
        ));
    }
    let book = snapshot.book();
    if full == book.text(name) {
        return Ok(Vec::new());
    }
    if book
        .names
        .get_in(name.namespace(), &full)
        .is_some_and(|other| other != name)
    {
        return Err(RenameError("code already has a binding or carrier"));
    }
    let edits: Vec<_> = book
        .references_to(Binding::Global(name))
        .map(|reference| FileEdit {
            file: reference.location.file,
            edit: Edit {
                span: reference.location.span,
                text: full.clone(),
            },
        })
        .collect();
    let next = candidate(book, &edits, snapshot.at(), control)?;
    let names = BTreeMap::from([(name, full)]);
    validate(book, next.book(), &names, &BTreeMap::new(), &edits, control)?;
    Ok(edits)
}
fn rename_parameter(
    snapshot: &Snapshot,
    name: Sym,
    leaf: &str,
    control: &impl Control,
) -> Result<Vec<FileEdit>> {
    if leaf.is_empty()
        || !leaf
            .chars()
            .all(|c| c.is_alphanumeric() || "_-".contains(c))
    {
        return Err(RenameError(
            "parameter name must contain only letters, digits, _ and -",
        ));
    }
    let book = snapshot.book();
    let old = book.text(name);
    let full = old
        .rsplit_once("::")
        .map_or_else(|| leaf.to_string(), |(scope, _)| format!("{scope}::{leaf}"));
    if full == old {
        return Ok(Vec::new());
    }
    if book
        .names
        .get_in(Namespace::Value, &full)
        .is_some_and(|name| book.parameters.contains_key(&name))
    {
        return Err(RenameError("parameter name already has a declaration"));
    }
    let edits: Vec<_> = book
        .references_to(Binding::Parameter(name))
        .map(|reference| FileEdit {
            file: reference.location.file,
            edit: Edit {
                span: reference.location.span,
                text: leaf.into(),
            },
        })
        .collect();
    if edits
        .iter()
        .any(|edit| edit.file as usize >= book.sources.len())
    {
        return Err(RenameError("rename would edit a shipped system"));
    }
    let next = candidate(book, &edits, snapshot.at(), control)?;
    validate(
        book,
        next.book(),
        &BTreeMap::new(),
        &BTreeMap::from([(name, full)]),
        &edits,
        control,
    )?;
    Ok(edits)
}
fn caller_dependent(book: &Book, name: &str) -> bool {
    book.references.iter().any(|r| {
        r.kind() == ReferenceKind::LateBound
            && !matches!(r.target, crate::ReferenceTarget::ParameterLateBound)
            && book
                .source(r.location.file)
                .is_some_and(|source| &source.text()[r.location.span.range()] == name)
    })
}
fn rename_local(
    snapshot: &Snapshot,
    target: RenameTarget<'_>,
    name: &str,
    control: &impl Control,
) -> Result<Vec<FileEdit>> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_alphanumeric() || "_-".contains(c))
        || crate::compile::is_unit(name)
        || !crate::expr::Program::compile(name)
            .is_ok_and(|program| program.view().names().eq([name]))
    {
        return Err(RenameError("name must be a usable local identifier"));
    }
    if name == target.placeholder {
        return Ok(Vec::new());
    }
    let book = snapshot.book();
    if caller_dependent(book, name) {
        return Err(RenameError(
            "local rename may affect a caller-dependent expression",
        ));
    }
    let edits: Vec<_> = book
        .references
        .iter()
        .filter(|r| r.binding() == Some(target.binding))
        .map(|r| FileEdit {
            file: r.location.file,
            edit: Edit {
                span: r.location.span,
                text: name.into(),
            },
        })
        .collect();
    let next = candidate(book, &edits, snapshot.at(), control)?;
    validate(
        book,
        next.book(),
        &BTreeMap::new(),
        &BTreeMap::new(),
        &edits,
        control,
    )?;
    Ok(edits)
}

// Compare role names and literal weights through the canonical roots. Name
// substitutions also cover commodity names inside an amount weight.
fn role_arguments(
    book: &Book,
    subject: Sym,
    field: Sym,
    map: impl Fn(Sym) -> String,
) -> Vec<String> {
    book.property_records(subject, field)
        .into_iter()
        .flatten()
        .filter_map(|row| book.arguments(row.record.value).ok())
        .flat_map(|arguments| arguments.iter())
        .map(|argument| {
            let mut uses = Vec::new();
            argument.visit_name_uses(|use_| {
                if let Ok(Some(name)) = book.resolve_name(use_.text(), None) {
                    uses.push((use_.span(), map(name)));
                }
            });
            uses.sort_unstable_by_key(|(span, _)| span.start);
            let text = argument.text();
            let base = argument.span().start;
            let mut normalized = String::new();
            let mut offset = 0;
            for (span, name) in uses {
                let start = (span.start - base) as usize;
                let end = (span.end - base) as usize;
                if start < offset {
                    continue;
                }
                normalized.push_str(&text[offset..start]);
                normalized.push_str(&name);
                offset = end;
            }
            normalized.push_str(&text[offset..]);
            normalized
        })
        .collect()
}

fn quantity_equal(
    book: &Book,
    next: &Book,
    names: &BTreeMap<Sym, String>,
    old: Option<crate::Quantity>,
    new: Option<crate::Quantity>,
) -> bool {
    match (old, new) {
        (Some(old), Some(new)) => {
            old.value == new.value && mapped(book, names, old.unit) == key(next, new.unit)
        }
        (None, None) => true,
        _ => false,
    }
}
fn amount_equal(
    book: &Book,
    next: &Book,
    names: &BTreeMap<Sym, String>,
    old: Option<crate::flow::Amount>,
    new: Option<crate::flow::Amount>,
) -> bool {
    use crate::flow::Amount;
    match (old, new) {
        (Some(Amount::Expression(_)), Some(Amount::Expression(_))) => true,
        (Some(Amount::Hole(old)), Some(Amount::Hole(new))) => {
            mapped(book, names, old) == key(next, new)
        }
        (Some(Amount::Exact(old)), Some(Amount::Exact(new)))
        | (Some(Amount::Target(old)), Some(Amount::Target(new))) => {
            quantity_equal(book, next, names, Some(old), Some(new))
        }
        (Some(Amount::Share { ratio: old, of: a }), Some(Amount::Share { ratio: new, of: b })) => {
            old == new && quantity_equal(book, next, names, a, b)
        }
        (Some(Amount::All(old)), Some(Amount::All(new))) => match (old, new) {
            (Some(old), Some(new)) => mapped(book, names, old) == key(next, new),
            (None, None) => true,
            _ => false,
        },
        (None, None) | (Some(Amount::Remainder), Some(Amount::Remainder)) => true,
        _ => false,
    }
}
fn validate(
    book: &Book,
    next: &Book,
    names: &BTreeMap<Sym, String>,
    parameters: &BTreeMap<Sym, String>,
    edits: &[FileEdit],
    control: &impl Control,
) -> Result<()> {
    control.checkpoint()?;
    let relocation = Relocation::new(edits);
    let mut references: Vec<_> = next
        .references
        .iter()
        .filter(|r| {
            !matches!(
                r.kind(),
                ReferenceKind::ImplicitKind | ReferenceKind::ImplicitParty
            )
        })
        .collect();
    references
        .sort_unstable_by_key(|r| (r.location.file, r.location.span.start, r.location.span.end));
    // Existing incomplete buffers are allowed; an edit must not add errors.
    let mut errors: Vec<_> = book
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            (
                d.code,
                d.location.file,
                relocation.at(d.location.file, d.location.span.start, false),
            )
        })
        .collect();
    for diagnostic in next
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
    {
        control.checkpoint()?;
        let site = (
            diagnostic.code,
            diagnostic.location.file,
            diagnostic.location.span.start,
        );
        let Some(index) = errors.iter().position(|old| *old == site) else {
            return Err(RenameError(
                "rename introduces a diagnostic or ambiguous name",
            ));
        };
        errors.swap_remove(index);
    }
    let mut events: Vec<_> = next.events.iter().collect();
    events.sort_unstable_by_key(|e| (e.location.file, e.location.span.start));
    if events.len() != book.events.len() {
        return Err(RenameError("rename changes financial event structure"));
    }
    for event in &book.events {
        control.checkpoint()?;
        let site = (
            event.location.file,
            relocation.at(event.location.file, event.location.span.start, false),
        );
        let candidate = events
            .binary_search_by_key(&site, |e| (e.location.file, e.location.span.start))
            .ok()
            .map(|index| events[index])
            .ok_or(RenameError("rename loses a financial event"))?;
        if book
            .computed_amounts(event.anchor)
            .iter()
            .map(|value| value.target)
            .ne(next
                .computed_amounts(candidate.anchor)
                .iter()
                .map(|value| value.target))
        {
            return Err(RenameError("rename changes a computed amount's binding"));
        }
        if !same_purpose_from(
            book,
            names,
            event.purpose_from,
            next,
            candidate.purpose_from,
        ) || !event
            .codes
            .iter()
            .map(|&code| mapped(book, names, code))
            .eq(candidate.codes.iter().map(|&code| key(next, code)))
            || event.action != candidate.action
            || event.day != candidate.day
            || event.mode != candidate.mode
            || event.exchange != candidate.exchange
            || event.due != candidate.due
            || event.covers != candidate.covers
            || event.acquired != candidate.acquired
            || event.gap != candidate.gap
            || event.waived != candidate.waived
            || event.unknown != candidate.unknown
            || event.reversal != candidate.reversal
            || event.period_end != candidate.period_end
            || [
                event.from,
                event.to,
                event.attribution.purpose,
                event.attribution.object,
                event.attribution.owner,
                event.attribution.payee,
                event.tie,
                event.selector,
            ]
            .into_iter()
            .zip([
                candidate.from,
                candidate.to,
                candidate.attribution.purpose,
                candidate.attribution.object,
                candidate.attribution.owner,
                candidate.attribution.payee,
                candidate.tie,
                candidate.selector,
            ])
            .any(|(old, new)| mapped(book, names, old) != key(next, new))
            || [event.quantity, event.received, event.price, event.basis]
                .into_iter()
                .zip([
                    candidate.quantity,
                    candidate.received,
                    candidate.price,
                    candidate.basis,
                ])
                .any(|(old, new)| match (old, new) {
                    (Some(old), Some(new)) => {
                        old.value != new.value
                            || mapped(book, names, old.unit) != key(next, new.unit)
                    }
                    (None, None) => false,
                    _ => true,
                })
        {
            return Err(RenameError("rename changes a financial event's meaning"));
        }
    }
    if book.against.len() != next.against.len() {
        return Err(RenameError("rename changes transaction links"));
    }
    for link in &book.against {
        control.checkpoint()?;
        let location = Location {
            file: link.location.file,
            span: Span {
                start: relocation.at(link.location.file, link.location.span.start, false),
                end: relocation.at(link.location.file, link.location.span.end, true),
            },
        };
        let Some(new) = next.against_at(location) else {
            return Err(RenameError("rename loses a transaction link"));
        };
        let before = book.events[link.target.index()].location;
        let after = next.events[new.target.index()].location;
        if before.file != after.file
            || relocation.at(before.file, before.span.start, false) != after.span.start
        {
            return Err(RenameError("rename changes a transaction link target"));
        }
    }
    if book.promises.len() != next.promises.len() {
        return Err(RenameError("rename changes contract structure"));
    }
    for (old, new) in book.promises.iter().zip(next.promises.iter()) {
        control.checkpoint()?;
        if [old.name, old.party]
            .into_iter()
            .zip([new.name, new.party])
            .any(|(a, b)| mapped(book, names, a) != key(next, b))
            || old.start != new.start
            || old.end != new.end
            || old.streams.len() != new.streams.len()
            || old.loan.is_some() != new.loan.is_some()
        {
            return Err(RenameError("rename changes a contract binding or lifetime"));
        }
        for ((_, a), (_, b)) in book.promises.streams(old).zip(next.promises.streams(new)) {
            control.checkpoint()?;
            let payment = |p| match p {
                Payment::Literal(q) => Some(crate::flow::Amount::Exact(q)),
                Payment::Computed(id) => Some(crate::flow::Amount::Expression(id)),
                Payment::Loan => None,
            };
            let kind = match (a.kind, b.kind) {
                (StreamKind::Regular, StreamKind::Regular) => true,
                (StreamKind::Standing(a), StreamKind::Standing(b)) => {
                    mapped(book, names, a) == key(next, b)
                }
                _ => false,
            };
            if !same_purpose_from(
                book,
                names,
                a.header.purpose_from,
                next,
                b.header.purpose_from,
            ) {
                return Err(RenameError("rename changes contract purpose origin"));
            }
            let symbols = [
                a.header.holding,
                a.header.attribution.owner,
                a.header.attribution.purpose,
                a.header.attribution.object,
                a.header.attribution.payee,
            ]
            .into_iter()
            .zip([
                b.header.holding,
                b.header.attribution.owner,
                b.header.attribution.purpose,
                b.header.attribution.object,
                b.header.attribution.payee,
            ])
            .all(|(a, b)| mapped(book, names, a) == key(next, b));
            let pa = book.stream_policy(a);
            let pb = next.stream_policy(b);
            let escalation = match (pa.escalation, pb.escalation) {
                (Escalation::None, Escalation::None) => true,
                (Escalation::Rising(a), Escalation::Rising(b)) => a == b,
                (Escalation::Indexed(a), Escalation::Indexed(b)) => {
                    mapped(book, names, a) == key(next, b)
                }
                _ => false,
            };
            if !kind
                || !symbols
                || !amount_equal(
                    book,
                    next,
                    names,
                    payment(a.header.payment),
                    payment(b.header.payment),
                )
                || a.header.incoming != b.header.incoming
                || a.cadence != b.cadence
                || book.promises.on(a) != next.promises.on(b)
                || a.body.map(|id| id.index()) != b.body.map(|id| id.index())
                || pa.grace != pb.grace
                || pa.deadline != pb.deadline
                || pa.recognition != pb.recognition
                || pa.prorated != pb.prorated
                || !escalation
            {
                return Err(RenameError("rename changes a contract stream or policy"));
            }
        }
        if let (Some(old), Some(new)) = (&old.loan, &new.loan) {
            let same_reset = match (&old.reset, &new.reset) {
                (None, None) => true,
                (Some(old), Some(new)) => {
                    mapped(book, names, old.index) == key(next, new.index)
                        && old.every == new.every
                        && old.from == new.from
                        && old.margin == new.margin
                        && old.cap == new.cap
                        && old.life == new.life
                }
                _ => false,
            };
            if !quantity_equal(book, next, names, Some(old.principal), Some(new.principal))
                || old.annual_rate != new.annual_rate
                || old.payments != new.payments
                || old.originated != new.originated
                || old.recast != new.recast
                || !same_reset
            {
                return Err(RenameError("rename changes loan terms or reset bindings"));
            }
        }
    }
    if book.budgets.len() != next.budgets.len()
        || book.code_rules.len() != next.code_rules.len()
        || book.residences.len() != next.residences.len()
    {
        return Err(RenameError("rename changes declarative bindings"));
    }
    for (old, new) in book.budgets.iter().zip(&next.budgets) {
        control.checkpoint()?;
        let same = old.terms.layers().count() == new.terms.layers().count()
            && old.terms.layers().zip(new.terms.layers()).all(|(a, b)| {
                a.from == b.from
                    && a.until == b.until
                    && a.value.period == b.value.period
                    && a.value.carries == b.value.carries
                    && match (a.value.allowance, b.value.allowance) {
                        (Allowance::Amount(a), Allowance::Amount(b)) => {
                            a.value == b.value && mapped(book, names, a.unit) == key(next, b.unit)
                        }
                        (
                            Allowance::Share {
                                rate: a,
                                purpose: x,
                            },
                            Allowance::Share {
                                rate: b,
                                purpose: y,
                            },
                        ) => a == b && mapped(book, names, x) == key(next, y),
                        (Allowance::Expression(_), Allowance::Expression(_)) => true,
                        _ => false,
                    }
            });
        if mapped(book, names, old.purpose) != key(next, new.purpose)
            || old.starts != new.starts
            || !same
        {
            return Err(RenameError("rename changes a budget binding"));
        }
    }
    for (old, new) in book.code_rules.iter().zip(&next.code_rules) {
        control.checkpoint()?;
        let scopes = old.on.len() == new.on.len()
            && old.on.iter().zip(&new.on).all(|(a, b)| match (a, b) {
                (CodeScope::Kind(a), CodeScope::Kind(b))
                | (CodeScope::Place(a), CodeScope::Place(b)) => {
                    mapped(book, names, *a) == key(next, *b)
                }
                (CodeScope::PlacesGlob(a), CodeScope::PlacesGlob(b)) => {
                    a == b
                        && book
                            .definitions
                            .values()
                            .filter(|d| matches!(d.sort, Sort::Account | Sort::Entity))
                            .all(|d| {
                                crate::query::glob(a, book.text(d.name))
                                    == crate::query::glob(b, mapped(book, names, d.name).1)
                            })
                }
                _ => false,
            });
        if !scopes || !old.patterns(book).eq(new.patterns(next)) || old.known_as != new.known_as {
            return Err(RenameError("rename changes a code pattern or scope"));
        }
    }
    let patterns =
        book.patterns.iter().count() == next.patterns.iter().count()
            && book.patterns.owners.len() == next.patterns.owners.len()
            && book.patterns.owners.iter().zip(&next.patterns.owners).all(
                |((a, id), (b, next_id))| id == next_id && mapped(book, names, *a) == key(next, *b),
            )
            && book
                .patterns
                .iter()
                .zip(next.patterns.iter())
                .all(|((id, a), (next_id, b))| {
                    let named = match (a.name, b.name) {
                        (None, None) => true,
                        (Some(a), Some(b)) => mapped(book, names, a) == key(next, b),
                        _ => false,
                    };
                    let a = book.patterns.body(id);
                    let b = next.patterns.body(next_id);
                    named
                        && a.len() == b.len()
                        && a.iter().zip(b).all(|(a, b)| match (a, b) {
                            (crate::pattern::Op::Literal(a), crate::pattern::Op::Literal(b)) => {
                                book.text(*a) == next.text(*b)
                            }
                            (
                                crate::pattern::Op::Capture {
                                    name: crate::pattern::Capture::Named(a),
                                    len,
                                },
                                crate::pattern::Op::Capture {
                                    name: crate::pattern::Capture::Named(b),
                                    len: next_len,
                                },
                            ) => len == next_len && book.text(*a) == next.text(*b),
                            _ => a == b,
                        })
                });
    if !patterns {
        return Err(RenameError("rename changes a statement pattern binding"));
    }
    for (old, new) in book.residences.iter().zip(&next.residences) {
        control.checkpoint()?;
        if mapped(book, names, old.subject) != key(next, new.subject)
            || book.text(old.system) != next.text(new.system)
            || old.from != new.from
            || old.until != new.until
        {
            return Err(RenameError("rename changes a residence binding"));
        }
    }
    if book.parts.len() != next.parts.len()
        || book.flows.len() != next.flows.len()
        || book.rules.len() != next.rules.len()
    {
        return Err(RenameError(
            "rename changes a financial program's structure",
        ));
    }
    for (old, new) in book.parts.iter().zip(&next.parts) {
        control.checkpoint()?;
        if !same_purpose_from(book, names, old.purpose_from, next, new.purpose_from) {
            return Err(RenameError("rename changes source purpose origin"));
        }
        if !old
            .codes
            .iter()
            .map(|&code| mapped(book, names, code))
            .eq(new.codes.iter().map(|&code| key(next, code)))
        {
            return Err(RenameError("rename changes a source code carrier"));
        }
        if [
            old.from,
            old.to,
            old.attribution.owner,
            old.attribution.purpose,
            old.attribution.object,
            old.attribution.payee,
            old.tie,
            old.selector,
        ]
        .into_iter()
        .zip([
            new.from,
            new.to,
            new.attribution.owner,
            new.attribution.purpose,
            new.attribution.object,
            new.attribution.payee,
            new.tie,
            new.selector,
        ])
        .any(|(old, new)| mapped(book, names, old) != key(next, new))
            || !amount_equal(book, next, names, Some(old.amount), Some(new.amount))
            || !quantity_equal(book, next, names, old.basis, new.basis)
            || old.role != new.role
            || old.mode != new.mode
            || old.acquired != new.acquired
            || old.due != new.due
            || old.covers != new.covers
            || old.waived != new.waived
        {
            return Err(RenameError("rename changes a compound flow"));
        }
    }
    for (old, new) in book.flows.iter().zip(&next.flows) {
        control.checkpoint()?;
        if old.parts != new.parts
            || old.implicit_remainder != new.implicit_remainder
            || old.valid != new.valid
            || !amount_equal(book, next, names, old.total, new.total)
        {
            return Err(RenameError("rename changes flow allocation"));
        }
    }
    for (old, new) in book.rules.iter().zip(&next.rules) {
        control.checkpoint()?;
        let trigger = match (old.trigger, new.trigger) {
            (crate::Trigger::By(_), crate::Trigger::By(_)) => true,
            (old, new) => old == new,
        };
        let inherited_name = book.source(old.location.file).is_some_and(|source| {
            let doc = source.document();
            let node = doc
                .nodes
                .partition_point(|node| node.span.start < old.location.span.start);
            doc.nodes
                .get(node)
                .is_some_and(|_| doc.words(node).at(0).text == "also")
        });
        let inherited_name = inherited_name
            || old
                .steps(book)
                .iter()
                .any(|step| matches!(step.kind, crate::Instruction::Budget(_)));
        let name = if inherited_name {
            mapped(book, names, old.name) == key(next, new.name)
        } else {
            book.text(old.name) == next.text(new.name)
        };
        if mapped(book, names, old.subject) != key(next, new.subject)
            || !name
            || book.text(old.scope) != next.text(new.scope)
            || !trigger
            || old.steps.len() != new.steps.len()
        {
            return Err(RenameError("rename changes a law's binding or trigger"));
        }
    }
    let ancestors: Vec<_> = book
        .definitions
        .values()
        .filter(|d| matches!(d.sort, Sort::Kind | Sort::Purpose))
        .collect();
    for definition in book.definitions.values() {
        control.checkpoint()?;
        let (_, text, _) = mapped(book, names, definition.name);
        let new = next
            .names
            .get_in(definition.name.namespace(), text)
            .and_then(|name| next.definitions.get(&name))
            .ok_or(RenameError("rename loses a declaration"))?;
        if names.contains_key(&definition.name) && word_collision(next, new.name) {
            return Err(RenameError(
                "new name captures a dynamic enumeration comparison",
            ));
        }
        if new.sort != definition.sort
            || key(next, new.kind) != mapped(book, names, definition.kind)
            || key(next, next.owner(new.name)) != mapped(book, names, book.owner(definition.name))
        {
            return Err(RenameError("rename changes a declaration's type or owner"));
        }
        // Rounding assigns cents at ordered owner boundaries. A name change
        // must preserve that order as well as the shares and legal owner.
        let old_owners = book.ownership.owners_of(definition.name);
        let new_owners = next.ownership.owners_of(new.name);
        if old_owners.len() != new_owners.len()
            || old_owners.iter().zip(new_owners).any(|(old, new)| {
                old.share != new.share || mapped(book, names, old.owner) != key(next, new.owner)
            })
        {
            return Err(RenameError(
                "rename changes financial ownership allocation order",
            ));
        }
        if definition.slots.len() != new.slots.len() {
            return Err(RenameError("rename changes slot structure"));
        }
        for (old, new) in definition.slots.iter().zip(&new.slots) {
            control.checkpoint()?;
            use crate::schema::Range;
            let range = match (&old.range, &new.range) {
                (Range::Kinds(old), Range::Kinds(new)) => {
                    old.len() == new.len()
                        && old
                            .iter()
                            .zip(new)
                            .all(|(&old, &new)| mapped(book, names, old) == key(next, new))
                }
                (Range::Words(old), Range::Words(new)) => old
                    .iter()
                    .map(|&word| book.text(word))
                    .eq(new.iter().map(|&word| next.text(word))),
                (Range::Amount(old), Range::Amount(new)) => match (old, new) {
                    (Some(old), Some(new)) => mapped(book, names, *old) == key(next, *new),
                    (None, None) => true,
                    _ => false,
                },
                (old, new) => std::mem::discriminant(old) == std::mem::discriminant(new),
            };
            let weight = match (old.weight, new.weight) {
                (None, None) => true,
                (Some(old), Some(new)) => {
                    book.text(old.name) == next.text(new.name)
                        && old.unit.map(|unit| mapped(book, names, unit))
                            == new.unit.map(|unit| key(next, unit))
                }
                _ => false,
            };
            if book.text(old.name) != next.text(new.name)
                || old.cardinality != new.cardinality
                || !weight
                || !range
            {
                return Err(RenameError("rename changes a slot constraint"));
            }
        }
        if book.properties(definition.name).len() != next.properties(new.name).len() {
            return Err(RenameError("rename changes address role placement"));
        }
        for (field, property) in book.properties(definition.name) {
            control.checkpoint()?;
            let text = book.text(field);
            let Some(new_property) = next
                .names
                .get_in(Namespace::Value, text)
                .and_then(|key| next.own_property(new.name, key))
            else {
                continue;
            };
            if text == "owner"
                && (matches!(definition.sort, Sort::Account | Sort::Gauge | Sort::Entity)
                    || book.is_loan(definition.name))
                || book.expression_text(property.value) == next.expression_text(new_property.value)
                || !matches!(
                    book.property_at(definition.name, text, crate::Day::MIN),
                    Some(crate::PropertyRef::Expression(_))
                )
            {
                continue;
            }
            let shadowed = |book: &Book, id: crate::ExprId| {
                book.expression(id).program().is_ok_and(|program|program.names().any(|name| {
                let head=name.split('.').next().unwrap_or(name);
                book.steps.iter().any(|step|matches!(step.kind,crate::Instruction::Let{name,..} if book.text(name)==head))
            }))
            };
            if shadowed(book, property.value) || shadowed(next, new_property.value) {
                return Err(RenameError("rename changes a caller-dependent property"));
            }
        }
        for (field, _) in book.properties(definition.name) {
            control.checkpoint()?;
            let text = book.text(field);
            let role = matches!(text, "owner" | "member" | "via" | "at")
                || crate::schema::slot(book, definition.name, field)
                    .is_some_and(|slot| matches!(slot.range, crate::schema::Range::Kinds(_)));
            if !role {
                continue;
            }
            let expected = role_arguments(book, definition.name, field, |name| {
                mapped(book, names, name).1.to_string()
            });
            let actual = next.names.get(text).map_or_else(Vec::new, |field| {
                role_arguments(next, new.name, field, |name| next.text(name).to_string())
            });
            if expected != actual {
                return Err(RenameError("rename changes a bound role"));
            }
        }
        // Name-based membership shortcuts can otherwise change a relation even
        // when the explicit parent kind survives.
        for ancestor in &ancestors {
            control.checkpoint()?;
            let (_, new_ancestor, _) = mapped(book, names, ancestor.name);
            if book.is_a(definition.name, book.text(ancestor.name))
                != next.is_a(new.name, new_ancestor)
            {
                return Err(RenameError("rename changes an unrelated kind membership"));
            }
        }
    }
    if book.definitions.len() != next.definitions.len() {
        return Err(RenameError("rename collides with a declaration"));
    }
    if book.parameters.len() != next.parameters.len() {
        return Err(RenameError("rename changes parameter declarations"));
    }
    for parameter in book.parameters.values() {
        control.checkpoint()?;
        let name = parameters
            .get(&parameter.name)
            .map_or(book.text(parameter.name), String::as_str);
        let new = next
            .names
            .get_in(Namespace::Value, name)
            .and_then(|name| next.parameters.get(&name))
            .ok_or(RenameError("rename loses a parameter"))?;
        if parameter
            .dimension
            .map(|dim| dim.map(|unit| mapped(book, names, unit)))
            != new.dimension.map(|dim| dim.map(|unit| key(next, unit)))
            || parameter.shape != new.shape
            || parameter.rows.len() != new.rows.len()
            || parameter.variants.len() != new.variants.len()
            || parameter.variants.iter().any(|(keys, versions)| {
                let keys: Option<smallvec::SmallVec<[Sym; 2]>> = keys
                    .iter()
                    .map(|&key| next.names.get_in(key.namespace(), book.text(key)))
                    .collect();
                keys.is_none_or(|keys| new.variants.get(keys.as_slice()) != Some(versions))
            })
        {
            return Err(RenameError("rename changes parameter rows or keys"));
        }
    }
    for reference in &book.references {
        control.checkpoint()?;
        if matches!(
            reference.kind(),
            ReferenceKind::ImplicitKind | ReferenceKind::ImplicitParty
        ) {
            continue;
        }
        let start = relocation.at(
            reference.location.file,
            reference.location.span.start,
            false,
        );
        let end = relocation.at(reference.location.file, reference.location.span.end, true);
        let new = references
            .binary_search_by_key(&(reference.location.file, start, end), |r| {
                (r.location.file, r.location.span.start, r.location.span.end)
            })
            .ok()
            .map(|index| references[index]);
        let Some(new) = new else {
            return Err(RenameError("rename loses a source binding"));
        };
        if reference.kind() != new.kind() || reference.is_declaration() != new.is_declaration() {
            return Err(RenameError(
                "rename captures a local, literal or unresolved name",
            ));
        }
        if let Some(Binding::Parameter(name)) = reference.binding() {
            let expected = parameters
                .get(&name)
                .map_or(book.text(name), String::as_str);
            if !matches!(new.binding(), Some(Binding::Parameter(name)) if next.text(name) == expected)
            {
                return Err(RenameError("rename changes a parameter lookup's scope"));
            }
        }
        if let Some(Binding::Input(id)) = reference.binding() {
            let old = book.input(id).location;
            let expected = Location {
                file: old.file,
                span: Span {
                    start: relocation.at(old.file, old.span.start, false),
                    end: relocation.at(old.file, old.span.end, true),
                },
            };
            if !matches!(new.binding(),Some(Binding::Input(id))if next.input(id).location==expected)
            {
                return Err(RenameError("rename captures another contract input"));
            }
        }
        if let Some(Binding::Local(origin)) = reference.binding() {
            let expected = crate::LocalOrigin {
                file: origin.file,
                declaration: relocation.at(origin.file, origin.declaration, false),
            };
            if new.binding() != Some(Binding::Local(expected)) {
                return Err(RenameError("rename captures another local binding"));
            }
        }
        if (reference.kind().is_symbol()
            || matches!(
                reference.kind(),
                ReferenceKind::LateBound | ReferenceKind::Unresolved
            ))
            && reference.symbol().map(|name| mapped(book, names, name))
                != new.symbol().map(|name| key(next, name))
        {
            return Err(RenameError("rename changes an unrelated source binding"));
        }
    }
    Ok(())
}
