//! Lexical declarations borrow the compiler's reference tape and input arenas.
use crate::*;
use std::{num::NonZeroU32, ops::Range};

#[derive(Clone, Debug)]
pub(crate) enum Bindings {
    Locals(Range<u32>),
    Inputs(InputSchemaId),
}
#[derive(Clone, Debug)]
pub(crate) struct LexicalScope {
    pub file: u32,
    pub node: u32,
    pub bindings: Bindings,
}
#[derive(Clone, Copy, Debug)]
pub struct ScopedBinding<'a> {
    pub name: &'a str,
    pub binding: Binding,
    pub location: Location,
}
/// A borrowed source scope. Looking up bindings never evaluates financial values.
#[derive(Clone, Copy)]
pub struct ScopeView<'a> {
    book: &'a Book,
    scope: &'a LexicalScope,
    cutoff: u32,
}
impl LexicalScope {
    fn span(&self, book: &Book) -> Option<Span> {
        let doc = book.source(self.file)?.document();
        let node = doc.nodes.get(self.node as usize)?;
        Some(Span {
            start: node.span.start,
            end: doc.nodes[node.subtree_end() - 1].span.end,
        })
    }
}
impl Book {
    pub(crate) fn add_lexical(
        &mut self,
        file: u32,
        node: usize,
        input: Option<InputSchemaId>,
    ) -> NonZeroU32 {
        let bindings = match input {
            Some(schema) => Bindings::Inputs(schema),
            None => {
                let first = u32::try_from(self.references.len()).expect("reference limit");
                Bindings::Locals(first..first)
            }
        };
        self.lexical_scopes.push(LexicalScope {
            file,
            node: u32::try_from(node).expect("source node limit"),
            bindings,
        });
        NonZeroU32::new(u32::try_from(self.lexical_scopes.len()).expect("lexical scope limit"))
            .unwrap()
    }
    pub(crate) fn lexical(&self, id: NonZeroU32, at: u32) -> ScopeView<'_> {
        // The compiler already captured the declaration prefix before lowering this expression.
        ScopeView {
            book: self,
            scope: &self.lexical_scopes[id.get() as usize - 1],
            cutoff: at,
        }
    }
    pub(crate) fn extend_lexical(&mut self, id: NonZeroU32) {
        if let Bindings::Locals(range) = &mut self.lexical_scopes[id.get() as usize - 1].bindings {
            range.end = u32::try_from(self.references.len()).expect("reference limit");
        }
    }
    pub(crate) fn finish_lexical(
        &mut self,
        control: &impl axiom_syntax::Control,
    ) -> Result<(), axiom_syntax::Cancelled> {
        for index in 0..self.lexical_scopes.len() {
            control.checkpoint()?;
            let scope = &self.lexical_scopes[index];
            if !matches!(scope.bindings, Bindings::Locals(_)) {
                continue;
            }
            let span = scope.span(self).unwrap();
            let file = scope.file;
            let first = self
                .references
                .partition_point(|r| (r.location.file, r.location.span.start) < (file, span.start));
            let end = self
                .references
                .partition_point(|r| (r.location.file, r.location.span.start) <= (file, span.end));
            self.lexical_scopes[index].bindings = Bindings::Locals(
                u32::try_from(first).expect("reference limit")
                    ..u32::try_from(end).expect("reference limit"),
            );
        }
        Ok(())
    }
    /// The innermost compiler-recognized lexical scope at this source position.
    pub fn scope_at(&self, at: Location) -> Option<ScopeView<'_>> {
        self.lexical_scopes
            .iter()
            .filter(|scope| scope.file == at.file)
            .filter_map(|scope| {
                scope
                    .span(self)
                    .filter(|s| s.start <= at.span.start && at.span.start <= s.end)
                    .map(|span| (scope, span))
            })
            .min_by_key(|(_, span)| span.end - span.start)
            .map(|(scope, _)| ScopeView::new(self, scope, at.span.start))
    }
}
impl<'a> ScopeView<'a> {
    fn new(book: &'a Book, scope: &'a LexicalScope, at: u32) -> Self {
        let doc = book.source(scope.file).unwrap().document();
        let row = doc
            .nodes
            .partition_point(|node| node.span.start <= at)
            .checked_sub(1);
        let cutoff = row
            .filter(|&row| at <= doc.nodes[row].span.end)
            .map_or(at, |row| doc.nodes[row].span.start);
        Self {
            book,
            scope,
            cutoff,
        }
    }
    fn candidates(self, refs: &[Reference]) -> impl Iterator<Item = ScopedBinding<'a>> {
        let (locals, inputs) = match &self.scope.bindings {
            Bindings::Locals(range) => (
                &refs[range.start as usize..(range.end as usize).min(refs.len())],
                0..0,
            ),
            Bindings::Inputs(schema) => (
                &[][..],
                self.book.promises.schemas[schema.0.get() as usize - 1]
                    .inputs
                    .clone(),
            ),
        };
        locals
            .iter()
            .rev()
            .filter_map(move |r| {
                if !matches!(r.target, ReferenceTarget::LocalDeclaration(_))
                    || r.location.span.start >= self.cutoff
                {
                    return None;
                }
                let source = self.book.source(r.location.file)?;
                Some(ScopedBinding {
                    name: &source.text()[r.location.span.range()],
                    binding: r.binding().unwrap(),
                    location: r.location,
                })
            })
            .chain(inputs.map(move |index| {
                let input = &self.book.promises.inputs[index as usize];
                ScopedBinding {
                    name: self.book.text(input.name),
                    binding: Binding::Input(InputId(index)),
                    location: input.location,
                }
            }))
    }
    pub(crate) fn lookup_in(self, refs: &[Reference], name: &str) -> Option<ScopedBinding<'a>> {
        self.candidates(refs)
            .find(|candidate| candidate.name == name)
    }
    /// Active declarations, newest first; repeated names retain their distinct identities.
    pub fn declarations(self) -> impl Iterator<Item = ScopedBinding<'a>> + 'a {
        self.candidates(&self.book.references)
    }
    pub fn lookup(self, name: &str, role: expr::NameRole) -> Option<ScopedBinding<'a>> {
        if !role.reads_value(&self.book.names, name) {
            return None;
        }
        self.lookup_in(&self.book.references, name)
    }
}
