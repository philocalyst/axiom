//! The Book owns code and generated source once; views borrow the same evaluator.
use super::*;
use crate::Location;
use std::{num::NonZeroU32, ops::Range};

#[derive(Clone, Debug)]
pub(crate) enum ExpressionSource {
    File { file: NonZeroU32, span: Span },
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
    pub fn file(at: Location) -> Option<Self> {
        let file = NonZeroU32::new(at.file.checked_add(1)?)?;
        Some(Self::File {
            file,
            span: at.span,
        })
    }
    fn file_index(file: NonZeroU32) -> usize {
        (file.get() - 1) as usize
    }

    pub fn text<'source>(
        &self,
        code: &'source Arena,
        sources: &'source [crate::Source],
        libraries: &'source [&'static crate::Source],
    ) -> &'source str {
        match self {
            Self::File { file, span } => {
                let index = Self::file_index(*file);
                &sources
                    .get(index)
                    .unwrap_or_else(|| libraries[index - sources.len()])
                    .text()[span.range()]
            }
            Self::Generated(range) => code.text(range),
        }
    }
}
pub(super) const ARGUMENT_EXPRESSION_ERROR: Error =
    Error::Syntax("unexpected token after expression");

#[derive(Clone, Copy, Debug)]
pub(super) struct Argument {
    pub(super) root: u32,
    pub(super) span: Span,
}
/// These views deliberately expose no ProgramView: its broad names/calls scans
/// would include siblings in a multiple-root record.
#[derive(Clone, Copy)]
pub(crate) struct ArgumentView<'source> {
    program: ProgramView<'source>,
    argument: Argument,
}
impl<'source> ArgumentView<'source> {
    pub fn span(self) -> Span {
        self.argument.span
    }
    pub fn text(self) -> &'source str {
        &self.program.source[self.span().range()]
    }
    pub fn atom_name(self) -> Option<&'source str> {
        let word = self.program.single_name()?;
        let mut text = self.text().trim();
        while let Some(inner) = text
            .strip_prefix('(')
            .and_then(|text| text.strip_suffix(')'))
        {
            text = inner.trim();
        }
        (text == word).then_some(word)
    }
    pub(crate) fn literal(self, book: &crate::Book) -> Option<Value> {
        // Fractions are scalar literals even though the expression evaluator
        // represents their slash with the ordinary division operator.
        let mut text = self.text().trim();
        while let Some(inner) = text
            .strip_prefix('(')
            .and_then(|text| text.strip_suffix(')'))
        {
            text = inner.trim();
        }
        if let Ok(value) = Value::parse_scalar(text) {
            return Some(value);
        }
        match self.program.nodes[self.argument.root as usize] {
            Node::Number(..) | Node::Text(_) | Node::Date(_) | Node::Duration(_) | Node::Zero => {
                self.program.evaluate(&Constant(book)).ok()
            }
            Node::Bool(value, _) if self.atom_name().is_some() => Some(Value::Bool(value)),
            Node::Unary(Operator::Neg, child)
                if matches!(self.program.nodes[child as usize], Node::Number(..)) =>
            {
                self.program.evaluate(&Constant(book)).ok()
            }
            _ => None,
        }
    }
    pub fn visit_name_uses<'view>(&'view self, visit: impl FnMut(NameUse<'view, 'source>)) {
        self.program.visit_name_uses_from(self.argument.root, visit);
    }
}
#[derive(Clone, Copy)]
pub(crate) struct Arguments<'source> {
    program: ProgramView<'source>,
    entries: Option<&'source [Argument]>,
}
impl<'source> Arguments<'source> {
    // Native unweighted roles may retain a percentage after their name. Group
    // whitespace roots until an authored outer comma, never a comma in a string
    // or nested call. This preserves that existing filling policy.
    #[cfg(test)]
    pub fn comma_values(
        self,
    ) -> impl Iterator<Item = (&'source str, Option<&'source str>)> + Clone {
        let mut args = self.iter().peekable();
        std::iter::from_fn(move || {
            let first = args.next()?;
            let mut span = first.span();
            let mut atom = first.atom_name();
            while let Some(next) = args.peek() {
                if self.program.source[span.end as usize..next.span().start as usize].contains(',')
                {
                    break;
                }
                span.end = args.next().unwrap().span().end;
                atom = None;
            }
            Some((&self.program.source[span.range()], atom))
        })
    }

    pub fn len(self) -> usize {
        self.entries.map_or(1, |args| args.len())
    }
    pub fn get(self, index: usize) -> Option<ArgumentView<'source>> {
        self.iter().nth(index)
    }
    pub fn iter(self) -> impl ExactSizeIterator<Item = ArgumentView<'source>> + Clone {
        (0..self.entries.map_or(1, |args| args.len())).map(move |index| {
            let argument = self.entries.map_or(
                Argument {
                    root: self.program.root,
                    span: Span {
                        start: 0,
                        end: self.program.source.len() as u32,
                    },
                },
                |args| args[index],
            );
            ArgumentView {
                program: ProgramView {
                    root: argument.root,
                    ..self.program
                },
                argument,
            }
        })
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
            Ok(parsed) => {
                let program = code.program(parsed, source);
                match program.nodes[program.root as usize] {
                    Node::Arguments(_) | Node::ArgumentError(_) => ExpressionView::Invalid {
                        source,
                        error: &ARGUMENT_EXPRESSION_ERROR,
                    },
                    _ => ExpressionView::Program(program),
                }
            }
            Err(error) => ExpressionView::Invalid { source, error },
        }
    }
    pub(crate) fn arguments<'source>(
        &'source self,
        code: &'source Arena,
        sources: &'source [crate::Source],
        libraries: &'source [&'static crate::Source],
    ) -> Result<Arguments<'source>, &'source Error> {
        let parsed = self.code.as_ref()?;
        let program = code.program(parsed, self.source.text(code, sources, libraries));
        let entries = match &program.nodes[program.root as usize] {
            Node::Arguments(args) => Some(args.as_slice()),
            Node::ArgumentError(error) => return Err(error),
            _ => None,
        };
        Ok(Arguments { program, entries })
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

#[cfg(test)]
mod source_tests {
    use super::*;

    #[test]
    fn file_sources_preserve_project_and_library_indices() {
        let code = Arena::default();
        let sources = [
            crate::Source::new("a.ax", "0123456789"),
            crate::Source::new("b.ax", "abcdefghij"),
        ];
        let libraries = [
            crate::modules::LIBRARIES[0].source(),
            crate::modules::LIBRARIES[1].source(),
        ];
        for (file, text) in [
            "234",
            "cde",
            &libraries[0].text()[2..5],
            &libraries[1].text()[2..5],
        ]
        .into_iter()
        .enumerate()
        {
            let source = ExpressionSource::file(Location {
                file: file as u32,
                span: Span { start: 2, end: 5 },
            })
            .unwrap();
            assert_eq!(source.text(&code, &sources, &libraries), text);
        }
        assert_eq!(size_of::<ExpressionSource>(), 12);
        #[cfg(target_pointer_width = "64")]
        assert_eq!(size_of::<Record>(), 40);
        #[cfg(target_pointer_width = "32")]
        assert_eq!(size_of::<Record>(), 28);
    }

    #[test]
    fn checked_file_boundaries_do_not_alias_generated_source() {
        for index in [0, 1, u32::MAX - 1] {
            let source = ExpressionSource::file(Location {
                file: index,
                span: Span { start: 3, end: 8 },
            })
            .unwrap();
            let ExpressionSource::File { file, span } = source else {
                panic!("file constructor returned generated source")
            };
            assert_eq!(ExpressionSource::file_index(file), index as usize);
            assert_eq!(span, Span { start: 3, end: 8 });
        }
        assert!(
            ExpressionSource::file(Location {
                file: u32::MAX,
                span: Span::default()
            })
            .is_none()
        );
        let mut code = Arena::default();
        let first = code.generated("generated");
        let second = code.generated(" tail");
        assert!(matches!(first, ExpressionSource::Generated(_)));
        assert_eq!(first.text(&code, &[], &[]), "generated");
        assert_eq!(second.text(&code, &[], &[]), " tail");
    }
}
