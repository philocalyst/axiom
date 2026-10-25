//! A borrowed column plan over the cached lossless document.
//!
//! Only familiar journal headers and their simple amount legs/items are laid
//! out. Declarations and unfamiliar productions remain byte-for-byte intact.
//! Existing token gaps become one space inside cells; adjacent tokens remain
//! adjacent. Strings, clause order, indentation, comments and line endings are
//! preserved. A document with syntax issues is returned untouched. This is a
//! layout pass, not validation or an upgrade of old journal syntax.
use crate::{Document, Kind, Span, Tokens};
use std::{borrow::Cow, num::NonZeroU32, ops::Range};
use winnow::{ModalResult, Parser, ascii::digit1, combinator::opt, token::take_while};

const CELLS: usize = 6;

#[derive(Clone, Copy, Default)]
struct Cell {
    first: u32,
    end: u32,
}

#[derive(Clone, Copy, PartialEq)]
enum Layout {
    Header,
    // Keep these separate: padding an empty arrow cell would change indentation.
    Leg,
    DirectedLeg,
    Item,
}

/// Cells are token ranges, never owned strings. Headers, legs and items share
/// the same renderer; each kind has its own column widths within a block.
struct Row {
    node: u32,
    group: Option<NonZeroU32>,
    kind: Layout,
    cells: [Cell; CELLS],
    comment: Span,
    comment_column: u32,
}

pub(super) fn format<'s>(doc: &Document<'s>) -> Cow<'s, str> {
    if !doc.issues.is_empty() {
        return Cow::Borrowed(doc.source);
    }
    let mut out = Rewrite::new(doc.source);
    let mut copied = 0;
    let mut block: Option<Block> = None;
    for node in 0..doc.nodes.len() {
        let next = row(doc, node);
        let joins = block.as_ref().is_none_or(|block| {
            next.as_ref().is_some_and(|next| next.group == block.group)
                && doc.nodes[block.nodes.end - 1].span.end == doc.nodes[node].span.start
        });
        if !joins {
            render(doc, block.take().unwrap(), &mut out, &mut copied);
        }
        if let Some(next) = next {
            let block = block.get_or_insert_with(|| Block {
                nodes: node..node,
                group: next.group,
                stats: Stats::default(),
            });
            block.nodes.end = node + 1;
            block.stats.add(doc, &next);
        }
    }
    if let Some(block) = block {
        render(doc, block, &mut out, &mut copied);
    }
    out.reserve(doc.source.len() - copied);
    out.push_str(&doc.source[copied..]);
    out.finish()
}

/// Compare emitted pieces with the original prefix. Only the first difference
/// materializes that prefix; subsequent pieces go directly to the owned output.
struct Rewrite<'s> {
    source: &'s str,
    matched: usize,
    capacity: usize,
    output: Option<String>,
}
impl<'s> Rewrite<'s> {
    fn new(source: &'s str) -> Self {
        Self {
            source,
            matched: 0,
            capacity: source.len(),
            output: None,
        }
    }
    fn len(&self) -> usize {
        self.output.as_ref().map_or(self.matched, String::len)
    }
    fn reserve(&mut self, additional: usize) {
        if let Some(output) = &mut self.output {
            output.reserve(additional);
        } else {
            self.capacity = self.capacity.max(self.matched + additional);
        }
    }
    #[cold]
    fn materialize(&mut self) -> &mut String {
        debug_assert!(self.output.is_none());
        let mut output = String::with_capacity(self.capacity);
        output.push_str(&self.source[..self.matched]);
        self.output.insert(output)
    }
    fn push_str(&mut self, text: &str) {
        if let Some(output) = &mut self.output {
            output.push_str(text);
            return;
        }
        let matches = self.source[self.matched..]
            .get(..text.len())
            .is_some_and(|original| std::ptr::eq(original, text) || original == text);
        if matches {
            self.matched += text.len();
        } else {
            self.materialize().push_str(text);
        }
    }
    fn spaces(&mut self, count: usize) {
        if let Some(output) = &mut self.output {
            output.extend(std::iter::repeat_n(' ', count));
            return;
        }
        let matches = self.source.as_bytes()[self.matched..]
            .get(..count)
            .is_some_and(|bytes| bytes.iter().all(|&byte| byte == b' '));
        if matches {
            self.matched += count;
        } else {
            self.materialize().extend(std::iter::repeat_n(' ', count));
        }
    }
    fn finish(mut self) -> Cow<'s, str> {
        if self.output.is_none() && self.matched != self.source.len() {
            self.materialize();
        }
        self.output.map_or(Cow::Borrowed(self.source), Cow::Owned)
    }
}

fn row(doc: &Document<'_>, node: usize) -> Option<Row> {
    let n = &doc.nodes[node];
    let words = doc.words(node);
    let mut row = Row {
        node: node as u32,
        group: n.parent,
        kind: Layout::Header,
        cells: [Cell::default(); CELLS],
        comment: Span::default(),
        comment_column: 0,
    };
    let mut parts = [0..0, 0..0, 0..0, 0..0, 0..0, 0..0];
    if n.parent_index().is_none() && date(words.at(0).text) && words.len() >= 2 {
        parts[0] = 0..1;
        let subject_end = end_of(words, 1)?;
        parts[1] = 1..subject_end;
        let mut at = subject_end;
        if at != words.len() {
            let verb = words.at(at).text;
            if !matches!(
                verb,
                "->" | "<-"
                    | "="
                    | "owes"
                    | "now"
                    | "worked"
                    | "used"
                    | "settled"
                    | "void"
                    | "returned"
                    | "ends"
                    | "waived"
                    | "filed"
            ) {
                return None;
            }
            parts[2] = at..at + 1;
            at += 1;
            if matches!(verb, "->" | "<-" | "owes")
                && amount(words, at).is_none()
                && at < words.len()
            {
                let end = end_of(words, at)?;
                parts[3] = at..end;
                at = end;
            }
            if let Some(end) = amount(words, at) {
                let column = if matches!(verb, "->" | "<-" | "owes") {
                    4
                } else {
                    3
                };
                parts[column] = at..end;
                at = end;
            } else if matches!(verb, "=" | "now" | "worked" | "used" | "settled")
                || matches!(verb, "->" | "<-" | "owes") && doc.children(node).next().is_none()
            {
                return None;
            }
            parts[5] = at..words.len();
        }
    } else {
        let parent = n.parent_index()?;
        let head = doc.words(parent);
        // A deeper, unfamiliar body can carry expressions or templates. Leave it alone.
        if doc.nodes[parent].parent_index().is_some()
            || !(date(head.at(0).text) || head.at(0).text == "opening")
        {
            return None;
        }
        let mut at = 0;
        row.kind = Layout::Leg;
        if matches!(words.at(0).text, "->" | "<-") {
            parts[0] = 0..1;
            at = 1;
        }
        if amount(words, at).is_none() {
            let end = end_of(words, at)?;
            parts[1] = at..end;
            at = end;
        } else {
            row.kind = Layout::Item;
        }
        if parts[0].start != parts[0].end {
            row.kind = Layout::DirectedLeg;
        }
        let end = amount(words, at)?;
        parts[2] = at..end;
        parts[3] = end..words.len();
    }
    let first = n.token_range().start;
    for (cell, range) in row.cells.iter_mut().zip(parts) {
        *cell = Cell {
            first: (first + range.start) as u32,
            end: (first + range.end) as u32,
        };
    }
    let line_end = n.span.end as usize;
    let body_end = doc.source[..line_end].trim_end_matches(['\r', '\n']).len();
    let last = words.at(words.len() - 1).span.end as usize;
    let rest = &doc.source[last..body_end];
    let suffix = rest.trim_start_matches([' ', '\t']);
    if suffix.starts_with("//") {
        let start = body_end - suffix.len();
        row.comment = Span::new(start, body_end);
        row.comment_column = doc.source[n.span.start as usize..start].chars().count() as u32;
    } else if !suffix.is_empty() {
        return None;
    }
    Some(row)
}

/// An end is one name, optionally followed by a bracketed lot selector.
fn end_of(words: Tokens<'_, '_>, at: usize) -> Option<usize> {
    if words.get(at)?.kind != Kind::Word {
        return None;
    }
    let mut end = at + 1;
    if words.get(end).is_some_and(|t| t.text == "[") {
        let mut depth = 0;
        loop {
            match words.get(end)?.text {
                "[" => depth += 1,
                "]" => depth -= 1,
                _ => {}
            }
            end += 1;
            if depth == 0 {
                break;
            }
        }
    }
    Some(end)
}

fn digits(input: &mut &str) -> ModalResult<()> {
    (
        digit1,
        take_while(0.., |c: char| c.is_ascii_digit() || c == '_'),
    )
        .void()
        .parse_next(input)
}

fn scalar(input: &mut &str) -> ModalResult<()> {
    (opt('-'), digits, opt(('.', digits)))
        .void()
        .parse_next(input)
}

fn number(text: &str) -> bool {
    scalar.parse(text).is_ok()
}

fn unit(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c.is_alphabetic() || c == '$')
}

fn amount(words: Tokens<'_, '_>, at: usize) -> Option<usize> {
    let first = words.get(at)?.text;
    if matches!(first, "empty" | "...") {
        return Some(at + 1);
    }
    if first == "all" {
        return Some(at + 1 + usize::from(words.get(at + 1).is_some_and(|t| unit(t.text))));
    }
    let sign = usize::from(matches!(first, "+" | "-"));
    let value = words.get(at + sign)?.text;
    ((value == "?" || number(value)) && unit(words.get(at + sign + 1)?.text))
        .then_some(at + sign + 2)
}

fn date(text: &str) -> bool {
    // Full and folder-relative journal dates. Calendar validation remains the
    // compiler's job; layout cannot change any date token or repair an error.
    matches!(text.len(), 2 | 5 | 10)
        && text.bytes().enumerate().all(|(at, c)| {
            if text.len() == 10 && matches!(at, 4 | 7) || text.len() == 5 && at == 2 {
                c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

fn cell_words<'a, 's>(doc: &'a Document<'s>, cell: Cell) -> Tokens<'a, 's> {
    doc.tokens().slice(cell.first as usize..cell.end as usize)
}

fn cell_width(doc: &Document<'_>, cell: Cell) -> usize {
    cell_size(doc, cell).0
}

fn cell_size(doc: &Document<'_>, cell: Cell) -> (usize, usize) {
    let mut end = None;
    let (mut chars, mut bytes) = (0, 0);
    for token in cell_words(doc, cell).iter() {
        let gap = usize::from(end.is_some_and(|end| end < token.span.start));
        end = Some(token.span.end);
        chars += gap + token.text.chars().count();
        bytes += gap + token.text.len();
    }
    (chars, bytes)
}

fn write_row(
    doc: &Document<'_>,
    row: &Row,
    widths: &[usize; CELLS],
    number_width: usize,
    out: &mut Rewrite<'_>,
) -> usize {
    let indent = doc.nodes[row.node as usize].indent as usize;
    out.spaces(indent);
    let mut column = indent;
    let last = row
        .cells
        .iter()
        .rposition(|cell| cell.first != cell.end)
        .unwrap_or(0);
    let mut previous = false;
    for (at, &cell) in row.cells.iter().enumerate().take(last + 1) {
        if widths[at] == 0 {
            continue;
        }
        if previous {
            out.spaces(1);
            column += 1;
        }
        previous = true;
        let number = numeric_width(doc, row, at);
        let pad = number.map_or(0, |width| number_width - width);
        out.spaces(pad);
        column += pad;
        let mut end = None;
        for token in cell_words(doc, cell).iter() {
            if end.is_some_and(|end| end < token.span.start) {
                out.spaces(1);
            }
            out.push_str(token.text);
            end = Some(token.span.end);
        }
        let width = cell_width(doc, cell);
        column += width;
        if at < last {
            out.spaces(widths[at] - width - pad);
            column += widths[at] - width - pad;
        }
    }
    column
}

fn numeric_width(doc: &Document<'_>, row: &Row, at: usize) -> Option<usize> {
    if !matches!(row.kind, Layout::Leg | Layout::DirectedLeg) || at != 2 {
        return None;
    }
    let first = cell_words(doc, row.cells[at]).get(0)?;
    number(first.text).then(|| first.text.chars().count())
}

struct Block {
    nodes: Range<usize>,
    group: Option<NonZeroU32>,
    stats: Stats,
}

/// All rows ending at one column share its finalized prefix width. These sums
/// and maxima let a block measure its exact output without retaining any rows.
#[derive(Default)]
struct Ends {
    plain_count: usize,
    plain_width: usize,
    numeric_count: usize,
    numeric_width: usize,
    comment_width: Option<usize>,
    comment_suffix: Option<usize>,
}

#[derive(Default)]
struct Shape {
    widths: [usize; CELLS],
    ends: [Ends; CELLS],
    amount_suffix: Option<usize>,
}

#[derive(Default)]
struct Stats {
    shapes: [Shape; 4],
    number_width: usize,
    comment_stood: Option<usize>,
    comments: usize,
    fixed_bytes: usize,
}

struct Plan {
    widths: [[usize; CELLS]; 4],
    number_width: usize,
    comment_column: usize,
    bytes: usize,
}

fn maximize(at: &mut Option<usize>, value: usize) {
    *at = Some(at.map_or(value, |previous| previous.max(value)));
}

fn prefix(widths: &[usize; CELLS], last: usize) -> usize {
    widths[..last]
        .iter()
        .filter(|&&width| width > 0)
        .map(|width| width + 1)
        .sum()
}

fn ending<'s>(doc: &Document<'s>, node: usize) -> &'s str {
    let end = doc.nodes[node].span.end as usize;
    let start = doc.source[..end].trim_end_matches(['\r', '\n']).len();
    &doc.source[start..end]
}

impl Stats {
    fn add(&mut self, doc: &Document<'_>, row: &Row) {
        let node = row.node as usize;
        let indent = doc.nodes[node].indent as usize;
        let sizes = row.cells.map(|cell| cell_size(doc, cell));
        let widths = sizes.map(|(chars, _)| chars);
        let last = row
            .cells
            .iter()
            .rposition(|cell| cell.first != cell.end)
            .unwrap();
        let number = numeric_width(doc, row, 2);
        let shape = &mut self.shapes[row.kind as usize];
        for (at, width) in widths.into_iter().enumerate() {
            if let Some(number) = number.filter(|_| at == 2) {
                self.number_width = self.number_width.max(number);
                maximize(&mut shape.amount_suffix, width - number);
            } else {
                shape.widths[at] = shape.widths[at].max(width);
            }
        }
        self.fixed_bytes += ending(doc, node).len()
            + sizes
                .iter()
                .map(|(chars, bytes)| bytes - chars)
                .sum::<usize>();
        let ends = &mut shape.ends[last];
        if row.comment.start != row.comment.end {
            self.comments += 1;
            self.fixed_bytes += (row.comment.end - row.comment.start) as usize;
            let stood = row.comment_column as usize;
            self.comment_stood = Some(
                self.comment_stood
                    .map_or(stood, |previous| previous.min(stood)),
            );
            if let Some(number) = number.filter(|_| last == 2) {
                maximize(&mut ends.comment_suffix, indent + widths[last] - number);
            } else {
                maximize(&mut ends.comment_width, indent + widths[last]);
            }
        } else {
            self.fixed_bytes += indent;
            ends.plain_count += 1;
            ends.plain_width += widths[last];
            if let Some(number) = number.filter(|_| last == 2) {
                ends.numeric_count += 1;
                ends.numeric_width += number;
            }
        }
    }

    fn finish(self) -> Plan {
        let mut widths = self.shapes.each_ref().map(|shape| shape.widths);
        for (shape, widths) in self.shapes.iter().zip(&mut widths) {
            if let Some(suffix) = shape.amount_suffix {
                widths[2] = widths[2].max(suffix + self.number_width);
            }
        }
        let mut comment_column = self.comment_stood.unwrap_or(0);
        let mut bytes = self.fixed_bytes;
        for (shape, widths) in self.shapes.iter().zip(&widths) {
            for (last, ends) in shape.ends.iter().enumerate() {
                if ends.plain_count == 0
                    && ends.comment_width.is_none()
                    && ends.comment_suffix.is_none()
                {
                    continue;
                }
                let prefix = prefix(widths, last);
                for width in [
                    ends.comment_width,
                    ends.comment_suffix.map(|width| width + self.number_width),
                ]
                .into_iter()
                .flatten()
                {
                    comment_column = comment_column.max(prefix + width + 2);
                }
                bytes += ends.plain_count * prefix
                    + ends.plain_width
                    + ends.numeric_count * self.number_width
                    - ends.numeric_width;
            }
        }
        bytes += self.comments * comment_column;
        Plan {
            widths,
            number_width: self.number_width,
            comment_column,
            bytes,
        }
    }
}

fn render(doc: &Document<'_>, block: Block, out: &mut Rewrite<'_>, copied: &mut usize) {
    let plan = block.stats.finish();
    let gap = &doc.source[*copied..doc.nodes[block.nodes.start].span.start as usize];
    out.reserve(gap.len() + plan.bytes);
    out.push_str(gap);
    let start = out.len();
    for node in block.nodes {
        let row = row(doc, node).expect("a measured block has unchanged syntax");
        let n = &doc.nodes[node];
        let end = n.span.end as usize;
        let column = write_row(
            doc,
            &row,
            &plan.widths[row.kind as usize],
            plan.number_width,
            out,
        );
        if row.comment.start != row.comment.end {
            out.spaces(plan.comment_column - column);
            out.push_str(doc.text(row.comment));
        }
        out.push_str(ending(doc, node));
        *copied = end;
    }
    debug_assert_eq!(
        out.len() - start,
        plan.bytes,
        "exact block byte measurement"
    );
}
