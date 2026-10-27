//! Portable editor projections over a book's canonical references and cached syntax.
//! Coordinates are UTF-8 byte spans in the borrowed book. Hosts own document
//! identity, draft snapshots, UTF-16 conversion, cancellation and serialization.
use crate::{
    Binding, Book, Location,
    dimension::{Dim, Period},
    expr::Builtin,
};
use axiom_syntax::{Document, Kind, Span};
use std::borrow::Cow;

/// Definition provenance matters: one code can identify several authored motions.
#[derive(Clone, Debug)]
pub enum Definition {
    Declaration(Location),
    CodeEvents(Vec<Location>),
}

/// Resolve a cursor against the canonical binding, preserving exact code membership.
/// Unknown files, invalid UTF-8 boundaries and absent targets return no definition.
pub fn definition(book: &Book, at: Location) -> Option<Definition> {
    let source = book.source(at.file)?;
    if !source.text().is_char_boundary(at.span.start as usize) {
        return None;
    }
    if let Some(link) = book.against_at(at) {
        return Some(Definition::CodeEvents(vec![
            book.events()[link.target.index()].location,
        ]));
    }
    let binding = book.reference_at(at.file, at.span.start)?.binding()?;
    if let Binding::Global(name) = binding {
        let mut locations: Vec<_> = book.code_events(name).map(|event| event.location).collect();
        locations.sort_unstable_by_key(|location| {
            (location.file, location.span.start, location.span.end)
        });
        locations.dedup();
        if !locations.is_empty() {
            return Some(Definition::CodeEvents(locations));
        }
    }
    book.binding_declaration(binding)
        .map(Definition::Declaration)
}

/// Builtin strings borrow the static catalog; dated-table descriptions own only
/// the generated result text. No book, source text or secondary index is copied.
#[derive(Clone, Debug, serde::Serialize)]
pub struct SignatureHelp {
    pub signatures: Vec<Signature>,
    pub active_signature: usize,
    pub active_parameter: Option<usize>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct Signature {
    pub label: Cow<'static, str>,
    pub documentation: Cow<'static, str>,
    pub parameters: Vec<SignatureParameter>,
    pub active_parameter: Option<usize>,
}
#[derive(Clone, Debug, serde::Serialize)]
pub struct SignatureParameter {
    pub label: Cow<'static, str>,
    pub documentation: Option<Cow<'static, str>>,
}

fn row_at(doc: &Document<'_>, at: usize) -> Option<usize> {
    doc.nodes
        .partition_point(|node| node.span.start as usize <= at)
        .checked_sub(1)
        .filter(|&index| {
            at < doc.nodes[index].span.end as usize
                || at == doc.nodes[index].span.end as usize
                    && !doc
                        .text(doc.nodes[index].span)
                        .chars()
                        .last()
                        .is_some_and(line_break)
        })
}
pub fn builtin_at(doc: &Document<'_>, span: Span) -> Option<Builtin> {
    doc.source.get(span.range())?;
    let node = row_at(doc, span.start as usize)?;
    let words = doc.words(node);
    let index = words.iter().position(|token| token.span == span)?;
    (words.get(index + 1)?.text == "(")
        .then(|| Builtin::lookup(doc.text(span)))
        .flatten()
}
struct Call<'a> {
    delimiter: &'a str,
    name: Option<axiom_syntax::Token<'a>>,
    argument: usize,
    first: Option<&'a str>,
}
fn call_at<'s>(doc: &Document<'s>, at: usize) -> Option<Call<'s>> {
    if !doc.source.is_char_boundary(at) {
        return None;
    }
    let node = row_at(doc, at)?;
    let words = doc.words(node);
    let mut calls = smallvec::SmallVec::<[Call<'_>; 4]>::new();
    let mut previous = None::<axiom_syntax::Token<'_>>;
    for token in words
        .iter()
        .take_while(|token| (token.span.start as usize) < at)
    {
        match token.text {
            "(" | "[" => {
                let name = previous.filter(|token| {
                    token.kind == Kind::Word
                        && ![
                            "of", "and", "or", "not", "if", "then", "else", "up", "to", "is",
                        ]
                        .contains(&token.text)
                });
                calls.push(Call {
                    delimiter: token.text,
                    name,
                    argument: 0,
                    first: None,
                });
            }
            ")" | "]" => {
                let open = if token.text == ")" { "(" } else { "[" };
                if calls.pop().is_none_or(|call| call.delimiter != open) {
                    calls.clear();
                }
            }
            "," => {
                if let Some(call) = calls.last_mut() {
                    call.argument += 1;
                }
            }
            _ => {
                if let Some(call) = calls.last_mut()
                    && call.argument == 0
                    && call.first.is_none()
                {
                    call.first = Some(token.text);
                }
            }
        }
        previous = Some(token);
    }
    if previous.is_some_and(|token| {
        token.span.end as usize <= at
            && doc.source[token.span.end as usize..at]
                .trim_start()
                .starts_with("//")
    }) {
        return None;
    }
    calls.into_iter().rev().find(|call| call.name.is_some())
}
impl Call<'_> {
    fn builtin(&self) -> Option<Builtin> {
        (self.delimiter == "(")
            .then(|| Builtin::lookup(self.name?.text))
            .flatten()
    }
}
pub fn argument_expectation(doc: &Document<'_>, at: usize) -> Option<crate::expr::Expectation> {
    let call = call_at(doc, at)?;
    Some(call.builtin()?.expectation(call.first, call.argument))
}
/// Describe the innermost named open call, including incomplete expressions.
/// Only `at.span.start` is used; invalid byte boundaries return no help.
pub fn signature_help(book: &Book, at: Location) -> Option<SignatureHelp> {
    let source = book.source(at.file)?;
    let doc = source.document();
    let call = call_at(&doc, at.span.start as usize)?;
    let Some(builtin) = call.builtin() else {
        return parameter_signature(book, at.file, &call);
    };
    let signatures: Vec<_> = builtin
        .signatures()
        .map(|info| Signature {
            label: info.label.into(),
            documentation: info.documentation.into(),
            parameters: info
                .parameters
                .iter()
                .map(|parameter| SignatureParameter {
                    label: parameter.name.into(),
                    documentation: None,
                })
                .collect(),
            active_parameter: info.active_parameter(call.argument),
        })
        .collect();
    let active = builtin.signature_index(call.first);
    let parameter = signatures[active].active_parameter;
    Some(SignatureHelp {
        signatures,
        active_signature: active,
        active_parameter: parameter,
    })
}
fn parameter_signature(book: &Book, file: u32, call: &Call<'_>) -> Option<SignatureHelp> {
    let token = call.name?;
    let name = token.text;
    let parameter = book.parameter_at(crate::Location {
        file,
        span: token.span,
    })?;
    let unit = match parameter.dimension {
        Some(Dim::Number) => "number".into(),
        Some(Dim::Of(unit)) => book.text(unit).to_owned(),
        Some(Dim::Per(unit, per)) => format!("{}/{}", book.text(unit), book.text(per)),
        Some(Dim::Rate(unit, period)) => format!(
            "{}/{}",
            book.text(unit),
            if period == Period::Month {
                "month"
            } else {
                "year"
            }
        ),
        Some(Dim::Any) => "amount".into(),
        None => "table value".into(),
    };
    let arities: std::collections::BTreeSet<_> =
        parameter.variants.keys().map(|keys| keys.len()).collect();
    let mut signatures = Vec::with_capacity(arities.len());
    let offset = usize::from(parameter.shape.timed());
    for arity in arities {
        let mut labels = Vec::with_capacity(arity + offset);
        if parameter.shape.timed() {
            labels.push("year = year".to_owned());
        }
        labels.extend((1..=arity).map(|key| format!("key{key}")));
        let closing = if call.delimiter == "[" { "]" } else { ")" };
        let label = format!(
            "{name}{}{joined}{closing} -> {unit}",
            call.delimiter,
            joined = labels.join(", ")
        );
        let mut parameters = Vec::with_capacity(arity + offset);
        for (index, label) in labels.into_iter().enumerate() {
            let detail = if parameter.shape.is_time_key(index) {
                "Exact year; with no arguments, uses the law's recognition year.".to_owned()
            } else {
                let values: std::collections::BTreeSet<_> = parameter
                    .variants
                    .keys()
                    .filter(|keys| keys.len() == arity)
                    .map(|keys| book.text(keys[index - offset]))
                    .collect();
                format!(
                    "Named key. Known values: {}",
                    values.into_iter().collect::<Vec<_>>().join(", ")
                )
            };
            parameters.push(SignatureParameter {
                label: label.into(),
                documentation: Some(detail.into()),
            });
        }
        signatures.push(Signature {
            label: label.into(),
            documentation: if parameter.shape.timed() { format!(
                "Dated parameter {}. Selects the latest row at or before the year; named keys match exactly.",
                book.text(parameter.name)
            ) } else { format!(
                "Parameter {}. Selects an exact tuple of named keys.",
                book.text(parameter.name)
            ) }.into(),
            parameters,
            active_parameter: (call.argument < arity + offset).then_some(call.argument),
        });
    }
    let active = signatures
        .iter()
        .position(|signature| signature.active_parameter.is_some())
        .unwrap_or(0);
    let argument = signatures.get(active)?.active_parameter;
    Some(SignatureHelp {
        signatures,
        active_signature: active,
        active_parameter: argument,
    })
}

fn line_break(ch: char) -> bool {
    matches!(
        ch,
        '\n' | '\r' | '\u{b}' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

#[cfg(test)]
mod tests;
