//! Module closure is a source operation. Hosts neither locate builtins nor
//! reimplement imports. Library syntax and text ownership initialize once.
use crate::{Code, Diagnostic, Location, Source};
use axiom_syntax::Document;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::OnceLock,
};

pub struct Library {
    pub name: &'static str,
    text: &'static str,
    syntax: OnceLock<Document<'static>>,
    source: OnceLock<Source>,
}
impl Library {
    const fn new(name: &'static str, text: &'static str) -> Self {
        Self {
            name,
            text,
            syntax: OnceLock::new(),
            source: OnceLock::new(),
        }
    }
    pub fn document(&self) -> &Document<'static> {
        self.syntax.get_or_init(|| Document::parse(self.text))
    }
    pub fn source(&self) -> &Source {
        self.source
            .get_or_init(|| Source::new(format!("@systems/{}.ax", self.name), self.text))
    }
}
macro_rules! libraries {
    ($($name:literal),* $(,)?) => { pub static LIBRARIES: [Library; [$($name),*].len()] = [$(Library::new($name, include_str!(concat!("../systems/", $name, ".ax")))),*]; };
}
libraries!(
    "std",
    "us",
    "us/401k",
    "us/529",
    "us/rental",
    "us/securities",
    "us/ca",
    "us/ca/san-francisco",
    "us/hsa",
    "us/ira",
    "us/ny",
    "us/ny/nyc"
);

pub struct Closure<'a> {
    pub libraries: Vec<&'static Library>,
    pub active: Vec<bool>,
    pub scopes: Vec<Option<&'a str>>,
    pub imports: Vec<(Option<&'a str>, &'a str)>,
    pub diagnostics: Vec<Diagnostic>,
}
fn scope<'a>(doc: &Document<'a>) -> Option<&'a str> {
    doc.roots().find_map(|node| {
        let words = doc.words(node);
        (words[0].text == "system")
            .then(|| words.get(1).map(|t| t.text))
            .flatten()
    })
}
fn imports<'a: 'd, 'd>(
    doc: &'d Document<'a>,
    file: usize,
) -> impl Iterator<Item = (&'a str, Location)> + 'd {
    doc.roots().filter_map(move |node| {
        let words = doc.words(node);
        (words[0].text == "use")
            .then(|| {
                words.get(1).map(|t| {
                    (
                        t.text,
                        Location {
                            file: file as u32,
                            span: t.span,
                        },
                    )
                })
            })
            .flatten()
    })
}
pub fn resolve<'a>(docs: &'a [Document<'a>]) -> Closure<'a> {
    let scopes: Vec<_> = docs.iter().map(scope).collect();
    let local: BTreeMap<_, _> = scopes
        .iter()
        .enumerate()
        .filter_map(|(i, name)| name.map(|name| (name, i)))
        .collect();
    let mut result = Closure {
        libraries: Vec::new(),
        active: scopes.iter().map(Option::is_none).collect(),
        scopes,
        imports: Vec::new(),
        diagnostics: Vec::new(),
    };
    let mut pending = VecDeque::new();
    for (file, doc) in docs
        .iter()
        .enumerate()
        .filter(|(file, _)| result.active[*file])
    {
        pending.extend(imports(doc, file).map(|(name, location)| (None, name, location)));
    }
    let mut loaded = BTreeSet::new();
    while let Some((parent, name, location)) = pending.pop_front() {
        result.imports.push((parent, name));
        if !loaded.insert(name) {
            continue;
        }
        if let Some(&file) = local.get(name) {
            result.active[file] = true;
            pending.extend(
                imports(&docs[file], file).map(|(child, location)| (Some(name), child, location)),
            );
        } else if let Some(module) = LIBRARIES.iter().find(|module| module.name == name) {
            let file = docs.len() + result.libraries.len();
            result.libraries.push(module);
            result.scopes.push(Some(name));
            result.active.push(true);
            pending.extend(
                imports(module.document(), file)
                    .map(|(child, location)| (Some(name), child, location)),
            );
        } else {
            result.diagnostics.push(Diagnostic::error(
                Code::UnknownName,
                location,
                format!("system `{name}` is neither shipped nor supplied by this project"),
            ));
        }
    }
    result
}
