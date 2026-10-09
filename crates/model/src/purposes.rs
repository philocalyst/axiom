//! Purposes: what flows are for.
//!
//! The two named roots (capital, transfer) and every written purpose make one tree, which
//! [`taxonomy`](crate::taxonomy) builds. This module says what is particular to purposes: the object a purpose
//! takes (`of KIND`).

use axiom_core::{Diagnostic, Id, Interner, Loc, Sym};
use axiom_syntax::{Decl, DeclKind};

use crate::args::Args;
use crate::book::{At, Kind, Miss, Purpose, PurposeRoot, PurposeRoots};
use crate::collect::{Collected, Written};
use crate::errors::{Reported, Word};
use crate::kinds;
use crate::names::Scoped;
use crate::problem::{self, Among, Noun};
use crate::scope::{Home, Seeing};
use crate::taxonomy::{Node, Repeated, Taxonomy};

const ORDINARY: usize = 0;
const CAPITAL: usize = 1;
const TRANSFER: usize = 2;

/// Each root's place among the roots of what a purpose is.
const KINDS: [PurposeRoot; 3] = [PurposeRoot::Ordinary, PurposeRoot::Capital, PurposeRoot::Transfer];

impl Purpose {
    fn blank(name: Sym, root: PurposeRoot) -> Purpose {
        Purpose { name, root, system: None, of: None, laws: Box::default(), doc: None, loc: None }
    }
}

impl Node for Purpose {
    const NOUN: Noun = Noun::Purpose;
    const DECL: DeclKind = DeclKind::Purpose;
    const ROOTS: &'static [(&'static str, Option<usize>)] = &[("", None), ("capital", None), ("transfer", None)];
    const ROOT_HINT: &'static str = "transfer";
    const ORPHAN: usize = ORDINARY;
    const REPEATED_ROOT: Repeated = Repeated::Allowed;
    const PARENTLESS: bool = true;
    const PARENT_QUESTION: &'static str = "what is this purpose a kind of?";

    fn root(name: Sym, at: usize) -> Purpose {
        Purpose::blank(name, KINDS[at])
    }

    fn declared<'s>(at: &Written<'_, 's, Decl<'s>>, names: &mut Interner<'s>) -> Purpose {
        let mut purpose = Purpose::blank(names.intern(at.node.name.0), PurposeRoot::Ordinary);
        purpose.system = match at.home() {
            Home::System(system) => Some(system),
            Home::Project | Home::Builtin => None,
        };
        purpose.doc = at.item.doc.map(|doc| names.intern(doc.0));
        purpose.loc = Some(at.file().loc(at.node.name.0));
        purpose
    }

    /// A purpose is of the root it hangs beneath.
    fn adopt(&mut self, parent: &Purpose) {
        self.root = parent.root;
    }

    fn name(&self) -> Sym {
        self.name
    }

    fn loc(&self) -> Option<Loc> {
        self.loc
    }

    fn unresolved(miss: Miss<Purpose>, word: Word, among: &Among<Purpose>, nodes: &[Purpose]) -> Diagnostic {
        if matches!(word.text, "income" | "spending") {
            return Diagnostic::error("removed-form", "income and spending are directions, not purpose roots")
                .label(word.loc, "drop this purpose parent")
                .help("write `purpose groceries`; budgets and reports read the flow's direction");
        }
        let describe = |ids: &[Id<Purpose>]| {
            let (name, loc) = (|id: Id<Purpose>| nodes[id.index()].name, |id: Id<Purpose>| nodes[id.index()].loc);
            problem::shortest(among.names, &among.index.names, ids, name, loc)
        };
        among.failed(miss, Noun::Purpose, word, describe)
    }
}

/// The roots, by the names the rest of the model gives them.
pub(crate) fn roots(ids: &[Id<Purpose>]) -> PurposeRoots {
    PurposeRoots { capital: ids[CAPITAL], transfer: ids[TRANSFER] }
}

/// `of KIND` is the only property that determines a purpose's object type.
pub(crate) fn attach_objects<'s>(
    purposes: &mut Taxonomy<Purpose>,
    collected: &Collected<'_, 's>,
    names: &Interner<'s>,
    seeing: Seeing<'_>,
    kind_index: &Scoped<Kind>,
    diags: &mut Vec<Diagnostic>,
) {
    for (written, &id) in collected.decls_of(DeclKind::Purpose).zip(&purposes.declarations) {
        let (file, decl) = (written.file(), written.node);
        if purposes.roots.contains(&id) {
            continue;
        }
        for prop in file[decl.props].iter().filter(|prop| prop.name.0 == "of") {
            let mut args = Args::shaped(file, prop, "purpose-object", "of KIND");
            let Some(kind_name) = args.name("a kind").and_then(|word| args.done().map(|()| word)).or_report(diags)
            else {
                continue;
            };
            let scope = seeing.scopes.of(written.home());
            match kinds::find(kind_index, names, seeing.systems, kind_name.text, |visible| scope.sees(visible)) {
                Ok(kind) => purposes.tree[id].of = Some(At { value: kind, loc: prop.loc }),
                Err(_) => diags.push(
                    Diagnostic::error("unknown-kind", format!("kind `{}` is not known here", kind_name.text))
                        .label(kind_name.loc, "not a visible kind"),
                ),
            }
        }
    }
}
