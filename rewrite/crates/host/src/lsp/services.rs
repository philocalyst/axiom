//! Read-only editor structure over the source's cached lossless index.
use super::{byte_to_position, line_break, span_range};
use axiom_kernel::expr::Builtin;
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
    name: Option<&'a str>,
    argument: usize,
}
pub(super) fn signature(doc: &Document<'_>, at: usize) -> Option<lsp::SignatureHelp> {
    let words = doc.words(row_at(doc, at)?);
    let mut calls = Vec::<Call<'_>>::new();
    let mut previous = None::<axiom_syntax::Token<'_>>;
    for token in words
        .iter()
        .take_while(|token| (token.span.start as usize) < at)
    {
        match token.text {
            "(" | "[" => {
                let name = previous
                    .filter(|token| {
                        token.kind == Kind::Word
                            && ![
                                "of", "and", "or", "not", "if", "then", "else", "up", "to", "is",
                            ]
                            .contains(&token.text)
                    })
                    .map(|token| token.text);
                calls.push(Call {
                    delimiter: token.text,
                    name,
                    argument: 0,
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
            _ => {}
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
    let call = calls.iter().rev().find(|call| call.name.is_some())?;
    if call.delimiter != "(" {
        return None;
    }
    let info = Builtin::lookup(call.name?)?.signature();
    let active = if call.argument < info.parameters.len() {
        Some(call.argument as u32)
    } else if info.variadic {
        Some((info.parameters.len() - 1) as u32)
    } else {
        None
    };
    Some(lsp::SignatureHelp {
        signatures: vec![lsp::SignatureInformation {
            label: info.label.into(),
            documentation: Some(lsp::Documentation::String(info.documentation.into())),
            parameters: Some(
                info.parameters
                    .iter()
                    .map(|parameter| lsp::ParameterInformation {
                        label: lsp::ParameterLabel::Simple((*parameter).into()),
                        documentation: None,
                    })
                    .collect(),
            ),
            active_parameter: active,
        }],
        active_signature: Some(0),
        active_parameter: active,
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
