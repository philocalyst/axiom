//! Host formatting for portable editor projections and structural selection.
use super::{byte_to_position, line_break, span_range};
pub(super) use axiom_kernel::editor::{argument_expectation, builtin_at};
use axiom_kernel::{Book, Location, editor};
use axiom_syntax::{Document, Span};
use lsp_types as lsp;
use ropey::Rope;

pub(super) fn signature(book: &Book, at: Location) -> Option<lsp::SignatureHelp> {
    let help = editor::signature_help(book, at)?;
    Some(lsp::SignatureHelp {
        signatures: help
            .signatures
            .into_iter()
            .map(|signature| lsp::SignatureInformation {
                label: signature.label.into_owned(),
                documentation: Some(lsp::Documentation::String(
                    signature.documentation.into_owned(),
                )),
                parameters: Some(
                    signature
                        .parameters
                        .into_iter()
                        .map(|parameter| lsp::ParameterInformation {
                            label: lsp::ParameterLabel::Simple(parameter.label.into_owned()),
                            documentation: parameter
                                .documentation
                                .map(|text| lsp::Documentation::String(text.into_owned())),
                        })
                        .collect(),
                ),
                active_parameter: signature.active_parameter.map(|index| index as u32),
            })
            .collect(),
        active_signature: Some(help.active_signature as u32),
        active_parameter: help.active_parameter.map(|index| index as u32),
    })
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
