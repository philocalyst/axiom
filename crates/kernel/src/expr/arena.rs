//! The Book owns code and generated source once; views borrow the same evaluator.
use super::*;
use crate::Location;
use std::ops::Range;

#[derive(Clone, Debug)]
pub(crate) enum ExpressionSource {
    File(Location),
    Generated(Range<u32>),
}
#[derive(Clone, Debug)]
pub(crate) struct Parsed {
    pub nodes: Range<u32>,
    pub root: u32,
}
#[derive(Clone, Debug)]
pub(crate) struct Record {
    pub source: ExpressionSource,
    pub code: Result<Parsed, Error>,
}
#[derive(Clone, Debug, Default)]
pub(crate) struct Arena {
    pub(super) nodes: Vec<Node>,
    text: String,
}
#[derive(Clone, Copy, Debug)]
pub enum ExpressionView<'source> {
    Program(ProgramView<'source>),
    Invalid {
        source: &'source str,
        error: &'source Error,
    },
}
impl<'source> ExpressionView<'source> {
    pub fn source(self) -> &'source str {
        match self {
            Self::Program(program) => program.source,
            Self::Invalid { source, .. } => source,
        }
    }
    pub fn program(self) -> Result<ProgramView<'source>, &'source Error> {
        match self {
            Self::Program(program) => Ok(program),
            Self::Invalid { error, .. } => Err(error),
        }
    }
    pub fn evaluate(self, env: &impl Environment) -> Result<Value, Error> {
        self.program().map_err(Clone::clone)?.evaluate(env)
    }
    pub(crate) fn check(self, env: &impl Environment) -> Result<CheckEvaluation, Error> {
        self.program().map_err(Clone::clone)?.check(env)
    }
}
impl ExpressionSource {
    pub fn text<'source>(
        &self,
        code: &'source Arena,
        sources: &'source [crate::Source],
        libraries: &'source [&'static crate::Source],
    ) -> &'source str {
        match self {
            Self::File(at) => &sources
                .get(at.file as usize)
                .unwrap_or_else(|| libraries[at.file as usize - sources.len()])
                .text()[at.span.range()],
            Self::Generated(range) => code.text(range),
        }
    }
}
impl Record {
    pub fn view<'source>(
        &'source self,
        code: &'source Arena,
        sources: &'source [crate::Source],
        libraries: &'source [&'static crate::Source],
    ) -> ExpressionView<'source> {
        let source = self.source.text(code, sources, libraries);
        match &self.code {
            Ok(parsed) => ExpressionView::Program(code.program(parsed, source)),
            Err(error) => ExpressionView::Invalid { source, error },
        }
    }
}
impl Arena {
    pub fn mark(&self) -> usize {
        self.nodes.len()
    }
    pub fn rollback(&mut self, mark: usize) {
        self.nodes.truncate(mark);
    }
    pub fn generated(&mut self, text: &str) -> ExpressionSource {
        let start = u32::try_from(self.text.len()).expect("expression text arena exhausted");
        self.text.push_str(text);
        ExpressionSource::Generated(
            start..u32::try_from(self.text.len()).expect("expression text arena exhausted"),
        )
    }
    pub fn text(&self, range: &Range<u32>) -> &str {
        &self.text[range.start as usize..range.end as usize]
    }
    pub fn program<'source>(
        &'source self,
        parsed: &Parsed,
        source: &'source str,
    ) -> ProgramView<'source> {
        ProgramView {
            source,
            nodes: &self.nodes[parsed.nodes.start as usize..parsed.nodes.end as usize],
            root: parsed.root,
        }
    }
    pub fn bind(&mut self, parsed: &Parsed, source: &str, names: &mut crate::Names) {
        bind_literals(
            source,
            &mut self.nodes[parsed.nodes.start as usize..parsed.nodes.end as usize],
            parsed.root,
            names,
        );
    }
    pub fn parse_source(
        &mut self,
        doc: &Document<'_>,
        tokens: Tokens<'_, '_>,
        mode: ParseMode,
        control: &impl Control,
    ) -> Result<(Parsed, usize, usize), Error> {
        let text = Program::window_text(doc, tokens);
        if doc.issues.is_empty() && clean_window(text, tokens, control)? {
            self.tokens(text, tokens, tokens.at(0).span.start, mode, &[], control)
        } else {
            self.parse(text, mode, control)
        }
    }
    pub fn parse(
        &mut self,
        text: &str,
        mode: ParseMode,
        control: &impl Control,
    ) -> Result<(Parsed, usize, usize), Error> {
        let doc = Document::parse_controlled(text, control).map_err(|_| Error::Cancelled)?;
        self.tokens(text, doc.tokens(), 0, mode, &doc.issues, control)
    }
    fn tokens(
        &mut self,
        text: &str,
        tokens: Tokens<'_, '_>,
        base: u32,
        mode: ParseMode,
        issues: &[axiom_syntax::Issue],
        control: &impl Control,
    ) -> Result<(Parsed, usize, usize), Error> {
        let mark = self.mark();
        let result =
            Program::parse_tokens_into(text, tokens, base, mode, issues, control, &mut self.nodes);
        if result.is_err() {
            self.rollback(mark);
        }
        result
    }
}
