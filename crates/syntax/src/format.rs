//! `axiom fmt`: one way to write a journal.
//!
//! Dated lines are a table, and are written as one: in each block (lines between blank lines) the days, the subjects,
//! the arrows, the objects and the amounts line up, amounts right-aligned on their units, the `=` of a statement under
//! the `->` of a flow. In a month's file (`journal/2026/03.ax`) a day of that month is its number alone, `15`.
//! Amounts group their thousands, `1_150.00`. Declarations, comments and blank lines are left as written, and the
//! reading of the book is the same before and after: only spacing, the spelling of days and digit grouping change.

use crate::{Document, Kind, Line, Token};

/// One dated line cut into its columns.
struct Row {
    /// The raw line it replaces.
    line: usize,
    indent: usize,
    shape: Shape,
    cells: [String; 6],
    rest: String,
    comment: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// `DAY SUBJECT -> OBJECT AMOUNT UNIT …`
    Flow,
    /// `DAY SUBJECT = AMOUNT UNIT …`
    Statement,
    /// `-> PLACE AMOUNT UNIT …` under a flow
    Leg,
    /// Anything else dated: `DAY NAME …`, `DAY ^code settled`.
    Other,
}

pub fn format(source: &str, month: Option<(i32, u32)>) -> String {
    let doc = Document::parse(source);
    let raw: Vec<&str> = source.split('\n').collect();
    let mut out: Vec<String> = raw.iter().map(|l| l.trim_end().to_owned()).collect();
    // The raw line each syntax line starts on.
    let mut starts = Vec::with_capacity(raw.len());
    let mut at = 0usize;
    for l in &raw {
        starts.push(at);
        at += l.len() + 1;
    }
    let line_of = |offset: u32| starts.partition_point(|&s| s <= offset as usize) - 1;
    let mut rows: Vec<Row> = Vec::new();
    for line in &doc.lines {
        let t = doc.tokens(line);
        let parent_dated = line.parent.is_some_and(|p| is_dated(&doc, &doc.lines[p as usize]));
        let leg = parent_dated && matches!(t[0].kind, Kind::To | Kind::From);
        if leg || line.parent.is_none() && is_dated(&doc, line) {
            rows.extend(cut(&doc, line, t, month, leg, line_of(line.span.start)));
        }
    }
    // Blocks: rows on consecutive raw lines at one indentation.
    let mut i = 0;
    while i < rows.len() {
        let mut j = i + 1;
        while j < rows.len() && rows[j].line == rows[j - 1].line + 1 && rows[j].indent == rows[i].indent && (rows[j].shape == Shape::Leg) == (rows[i].shape == Shape::Leg) {
            j += 1;
        }
        // Lines with legs under them end their block where the legs begin; legs are a block of their own.
        let block = &rows[i..j];
        let width = |c: usize, shapes: &[Shape]| block.iter().filter(|r| shapes.contains(&r.shape)).map(|r| r.cells[c].chars().count()).max().unwrap_or(0);
        let day = width(0, &[Shape::Flow, Shape::Statement, Shape::Other]);
        let subject = width(1, &[Shape::Flow, Shape::Statement]);
        let object = width(3, &[Shape::Flow, Shape::Leg]);
        // Amounts align on their decimal points: the whole part right-aligned, the fraction after it.
        let split = |n: &str| -> (String, String) { n.find('.').filter(|_| n != "..." && n != "..").map_or((n.to_owned(), String::new()), |i| (n[..i].to_owned(), n[i..].to_owned())) };
        let widths = |shapes: &[Shape]| {
            let parts: Vec<(usize, usize)> = block.iter().filter(|r| shapes.contains(&r.shape)).map(|r| split(&r.cells[4])).map(|(w, f)| (w.chars().count(), f.chars().count())).collect();
            (parts.iter().map(|p| p.0).max().unwrap_or(0), parts.iter().map(|p| p.1).max().unwrap_or(0))
        };
        let number = widths(&[Shape::Flow, Shape::Leg]);
        let unit = width(5, &[Shape::Flow, Shape::Leg]);
        let st_number = widths(&[Shape::Statement]);
        for r in block {
            let c = &r.cells;
            let pad = |s: &str, w: usize| format!("{s}{}", " ".repeat(w.saturating_sub(s.chars().count())));
            let lpad = |s: &str, w: usize| format!("{}{s}", " ".repeat(w.saturating_sub(s.chars().count())));
            let amount = |n: &str, (whole, fraction): (usize, usize)| {
                let (w, f) = split(n);
                format!("{}{}", lpad(&w, whole), pad(&f, fraction))
            };
            let mut text = match r.shape {
                Shape::Flow => format!("{} {} {} {} {} {}", pad(&c[0], day), pad(&c[1], subject), c[2], pad(&c[3], object), amount(&c[4], number), pad(&c[5], unit)),
                Shape::Statement => format!("{} {} {}  {} {}", pad(&c[0], day), pad(&c[1], subject), c[2], amount(&c[4], st_number), c[5]),
                Shape::Leg => format!("{}{} {} {} {}", " ".repeat(r.indent), c[2], pad(&c[3], object), amount(&c[4], number), pad(&c[5], unit)),
                Shape::Other => format!("{} {}", pad(&c[0], day), c[1]),
            };
            text.truncate(text.trim_end().len());
            if !r.rest.is_empty() {
                text.push(' ');
                text.push_str(&r.rest);
            }
            if !r.comment.is_empty() {
                text.push_str("  ");
                text.push_str(&r.comment);
            }
            out[r.line] = text;
        }
        i = j;
    }
    out.join("\n")
}

fn is_dated(doc: &Document<'_>, line: &Line) -> bool {
    let t = doc.tokens(line);
    match t.first() {
        Some(k) if matches!(k.kind, Kind::Date | Kind::Number) => {
            let text = doc.text(k.span);
            // A heading (`2026-03` alone) is not a dated line.
            !(t.len() == 1 && (text.len() == 7 || text.len() == 4))
        }
        _ => false,
    }
}

fn cut(doc: &Document<'_>, line: &Line, t: &[Token], month: Option<(i32, u32)>, leg: bool, raw: usize) -> Option<Row> {
    let text = |k: &Token| doc.text(k.span);
    let comment = {
        let end = t.last().map_or(line.span.start, |k| k.span.end);
        doc.source[end as usize..line.span.end as usize].trim().to_owned()
    };
    let rest_of = |from: usize| -> String {
        if from >= t.len() {
            return String::new();
        }
        doc.source[t[from].span.start as usize..t[t.len() - 1].span.end as usize].to_owned()
    };
    let mut cells: [String; 6] = Default::default();
    if leg {
        cells[2] = text(&t[0]).to_owned();
        cells[3] = t.get(1).map(text).unwrap_or("").to_owned();
        let (n, u, used) = amount(doc, &t[2.min(t.len())..]);
        cells[4] = n;
        cells[5] = u;
        return Some(Row { line: raw, indent: line.indent as usize, shape: Shape::Leg, cells, rest: rest_of(2 + used), comment });
    }
    cells[0] = day(text(&t[0]), month);
    let arrow = t.iter().position(|k| matches!(k.kind, Kind::To | Kind::From));
    if t.get(2).is_some_and(|k| text(k) == "=") || t.get(1).is_some_and(|k| text(k) == "=") {
        let at = if text(&t[1]) == "=" { 1 } else { 2 };
        cells[1] = if at == 2 { text(&t[1]).to_owned() } else { String::new() };
        cells[2] = "=".into();
        let (n, u, used) = amount(doc, &t[at + 1..]);
        cells[4] = n;
        cells[5] = u;
        return Some(Row { line: raw, indent: 0, shape: Shape::Statement, cells, rest: rest_of(at + 1 + used), comment });
    }
    match arrow {
        Some(a) if a > 2 && t.get(a + 1).is_some() => {
            // The amount by the subject: `brokerage 8 VTI -> checking @ 304.10 USD`.
            let (n, u, _) = amount(doc, &t[2..a]);
            cells[1] = format!("{} {} {}", text(&t[1]), n, u).trim_end().to_owned();
            cells[2] = text(&t[a]).to_owned();
            cells[3] = text(&t[a + 1]).to_owned();
            Some(Row { line: raw, indent: 0, shape: Shape::Flow, cells, rest: rest_of(a + 2), comment })
        }
        Some(_) if t.len() >= 4 && matches!(t[2].kind, Kind::To | Kind::From) => {
            cells[1] = text(&t[1]).to_owned();
            cells[2] = text(&t[2]).to_owned();
            cells[3] = text(&t[3]).to_owned();
            let (n, u, used) = amount(doc, &t[4..]);
            cells[4] = n;
            cells[5] = u;
            Some(Row { line: raw, indent: 0, shape: Shape::Flow, cells, rest: rest_of(4 + used), comment })
        }
        _ => {
            cells[1] = t[1..].iter().map(|k| canonical_number(doc, t, k)).collect::<Vec<_>>().join(" ");
            Some(Row { line: raw, indent: 0, shape: Shape::Other, cells, rest: String::new(), comment })
        }
    }
}

/// `1_150 USD`, `(350 USD)`, `? USD`, `empty`, `...`: the number cell, the unit cell, and the tokens taken.
fn amount(doc: &Document<'_>, t: &[Token]) -> (String, String, usize) {
    let text = |k: &Token| doc.text(k.span);
    match t {
        [open, n, u, close, ..] if text(open) == "(" && text(close) == ")" => (format!("({}", group(text(n))), format!("{})", text(u)), 4),
        [k, ..] if matches!(text(k), "empty" | "..." | "..") => (text(k).to_owned(), String::new(), 1),
        [n, u, ..] if (n.kind == Kind::Number || text(n) == "?") && u.kind == Kind::Word => (group(text(n)), text(u).to_owned(), 2),
        _ => (String::new(), String::new(), 0),
    }
}

fn canonical_number(doc: &Document<'_>, t: &[Token], k: &Token) -> String {
    let text = doc.text(k.span);
    let i = t.iter().position(|x| x.span == k.span).unwrap_or(0);
    let unit_follows = t.get(i + 1).is_some_and(|u| u.kind == Kind::Word);
    if k.kind == Kind::Number && unit_follows { group(text) } else { text.to_owned() }
}

/// A day as its month's file writes it: `2026-03-15` in `journal/2026/03.ax` is `15`.
fn day(text: &str, month: Option<(i32, u32)>) -> String {
    if let Some((y, m)) = month
        && text.len() == 10
        && !text.contains("..")
        && text[..4].parse::<i32>().ok() == Some(y)
        && text[5..7].parse::<u32>().ok() == Some(m)
    {
        return text[8..10].to_owned();
    }
    text.to_owned()
}

/// Thousands grouped with `_`, as the language writes them: `1150.00` and `1,150.00` are `1_150.00`.
fn group(number: &str) -> String {
    let plain = number.replace(['_', ','], "");
    let (sign, rest) = plain.strip_prefix('-').map_or(("", plain.as_str()), |r| ("-", r));
    let (whole, fraction) = rest.split_once('.').map_or((rest, None), |(w, f)| (w, Some(f)));
    if !whole.bytes().all(|b| b.is_ascii_digit()) || whole.is_empty() || fraction.is_some_and(|f| !f.bytes().all(|b| b.is_ascii_digit())) {
        return number.to_owned();
    }
    if whole.len() < 4 {
        return number.replace(',', "_");
    }
    let mut out = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('_');
        }
        out.push(c);
    }
    if let Some(f) = fraction {
        out.push('.');
        out.push_str(f);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_month_is_written_as_a_table() {
        let source = "// March.\n2026-03-01 checking -> landlord 2850 USD\n2026-03-03 visa -> trader-joes 109.30 USD   // the big shop\n2026-03-03 visa = empty\n2026-03-05 checking -> plumber (350 USD) ^check-1041\n\n2026-03-13 paycheck\n2026-03-15 me <- acme 8000 USD\n  -> retirement 800 USD #pre-tax-deferral\n  -> checking ...\n2026-03-31 checking = 10332.70 USD !\n";
        let expected = "// March.\n01 checking -> landlord    2_850    USD\n03 visa     -> trader-joes   109.30 USD  // the big shop\n03 visa     =  empty\n05 checking -> plumber      (350    USD) ^check-1041\n\n13 paycheck\n15 me <- acme 8_000 USD\n  -> retirement 800 USD #pre-tax-deferral\n  -> checking   ...\n31 checking =  10_332.70 USD !\n";
        let shown = format(source, Some((2026, 3)));
        assert_eq!(shown, expected, "\n{shown}");
        assert_eq!(format(&shown, Some((2026, 3))), shown, "formatting is idempotent");
    }

    #[test]
    fn thousands_written_with_commas_are_written_with_underscores() {
        assert_eq!(format("2026-01-07 checking -> grocer 1,234.50 USD\n", None), "2026-01-07 checking -> grocer 1_234.50 USD\n");
        assert_eq!(format("2026-01-08 checking -> grocer 1,234,567 USD\n", None), "2026-01-08 checking -> grocer 1_234_567 USD\n");
    }
}
