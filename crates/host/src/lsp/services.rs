//! Read-only editor structure over the source's cached lossless index.
use super::{byte_to_position, line_break, span_range};
use axiom_kernel::{
    Book,
    dimension::{Dim, Period},
    expr::Builtin,
};
use axiom_syntax::{Document, Kind, Span};
use lsp_types as lsp;
use ropey::Rope;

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
pub(super) fn builtin_at(doc: &Document<'_>, span: Span) -> Option<Builtin> {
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
    let node = row_at(doc, at)?;
    let words = doc.words(node);
    let mut calls = Vec::<Call<'_>>::new();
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
pub(super) fn argument_expectation(
    doc: &Document<'_>,
    at: usize,
) -> Option<axiom_kernel::expr::Expectation> {
    let call = call_at(doc, at)?;
    Some(call.builtin()?.expectation(call.first, call.argument))
}
pub(super) fn signature(
    book: &Book,
    file: u32,
    doc: &Document<'_>,
    at: usize,
) -> Option<lsp::SignatureHelp> {
    let call = call_at(doc, at)?;
    let Some(builtin) = call.builtin() else {
        return parameter_signature(book, file, &call);
    };
    let signatures: Vec<_> = builtin
        .signatures()
        .map(|info| lsp::SignatureInformation {
            label: info.label.into(),
            documentation: Some(lsp::Documentation::String(info.documentation.into())),
            parameters: Some(
                info.parameters
                    .iter()
                    .map(|parameter| lsp::ParameterInformation {
                        label: lsp::ParameterLabel::Simple(parameter.name.into()),
                        documentation: None,
                    })
                    .collect(),
            ),
            active_parameter: info
                .active_parameter(call.argument)
                .map(|index| index as u32),
        })
        .collect();
    let active = builtin.signature_index(call.first);
    let parameter = signatures[active].active_parameter;
    Some(lsp::SignatureHelp {
        signatures,
        active_signature: Some(active as u32),
        active_parameter: parameter,
    })
}
fn parameter_signature(book: &Book, file: u32, call: &Call<'_>) -> Option<lsp::SignatureHelp> {
    let token = call.name?;
    let name = token.text;
    let parameter = book.parameter_at(axiom_kernel::Location {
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
    for arity in arities {
        let mut labels = vec!["year = year".to_owned()];
        labels.extend((1..=arity).map(|key| format!("key{key}")));
        let closing = if call.delimiter == "[" { "]" } else { ")" };
        let label = format!(
            "{name}{}{joined}{closing} -> {unit}",
            call.delimiter,
            joined = labels.join(", ")
        );
        let mut parameters = Vec::with_capacity(arity + 1);
        for (index, label) in labels.into_iter().enumerate() {
            let detail = if index == 0 {
                "Exact year; with no arguments, uses the law's recognition year.".to_owned()
            } else {
                let values: std::collections::BTreeSet<_> = parameter
                    .variants
                    .keys()
                    .filter(|keys| keys.len() == arity)
                    .map(|keys| book.text(keys[index - 1]))
                    .collect();
                format!(
                    "Named key. Known values: {}",
                    values.into_iter().collect::<Vec<_>>().join(", ")
                )
            };
            parameters.push(lsp::ParameterInformation {
                label: lsp::ParameterLabel::Simple(label),
                documentation: Some(lsp::Documentation::String(detail)),
            });
        }
        signatures.push(lsp::SignatureInformation {
            label,
            documentation: Some(lsp::Documentation::String(format!(
                "Dated parameter {}. Selects the latest row at or before the year; named keys match exactly.",
                book.text(parameter.name)
            ))),
            parameters: Some(parameters),
            active_parameter: (call.argument <= arity).then_some(call.argument as u32),
        });
    }
    let active = signatures
        .iter()
        .position(|signature| signature.active_parameter.is_some())
        .unwrap_or(0);
    let argument = signatures.get(active)?.active_parameter;
    Some(lsp::SignatureHelp {
        signatures,
        active_signature: Some(active as u32),
        active_parameter: argument,
    })
}

fn subtree(doc: &Document<'_>, node: usize) -> Span {
    let first = &doc.nodes[node];
    let last = &doc.nodes[first.subtree_end() - 1];
    Span {
        start: first.span.start,
        end: last.span.start + doc.text(last.span).trim_end_matches(line_break).len() as u32,
    }
}
pub(super) fn selection(
    doc: &Document<'_>,
    rope: &Rope,
    at: usize,
    leaf: Option<Span>,
) -> lsp::SelectionRange {
    let mut spans = Vec::new();
    if let Some(leaf) = leaf {
        spans.push(leaf);
    }
    if let Some(token) = doc
        .token_at(at as u32)
        .or_else(|| at.checked_sub(1).and_then(|at| doc.token_at(at as u32)))
    {
        spans.push(token.span);
    }
    if spans.is_empty() {
        spans.push(Span::new(at, at));
    }
    let line = byte_to_position(rope, at).unwrap().line as usize;
    let start = rope.line_to_byte(line);
    let end = start + rope.line(line).len_bytes();
    spans.push(Span::new(
        start,
        start + doc.source[start..end].trim_end_matches(line_break).len(),
    ));
    if let Some(mut node) = row_at(doc, at) {
        let mut open = Vec::new();
        for token in doc.words(node).iter() {
            match token.text {
                "(" | "[" => open.push(token),
                ")" | "]" => {
                    if let Some(first) = open.pop() {
                        if (first.text == "(") == (token.text == ")") {
                            spans.push(Span {
                                start: first.span.start,
                                end: token.span.end,
                            });
                        } else {
                            open.clear();
                        }
                    }
                }
                _ => {}
            }
        }
        loop {
            spans.push(subtree(doc, node));
            match doc.nodes[node].parent_index() {
                Some(parent) => node = parent,
                None => break,
            }
        }
    }
    spans.push(Span::new(0, doc.source.len()));
    spans.retain(|span| span.start as usize <= at && at <= span.end as usize);
    spans.sort_unstable_by_key(|span| (span.end - span.start, span.start));
    spans.dedup();
    let mut nested = Vec::<Span>::new();
    for span in spans {
        if nested
            .last()
            .is_none_or(|inner| span.start <= inner.start && inner.end <= span.end)
        {
            nested.push(span);
        }
    }
    let mut parent = None;
    for span in nested.into_iter().rev() {
        parent = Some(Box::new(lsp::SelectionRange {
            range: span_range(rope, span),
            parent,
        }));
    }
    *parent.unwrap()
}
