//! The mistakes people actually make, said as exactly as they can be: a number run together with its commodity, a sign
//! for a commodity, another tool's arrow, a day written for another country, a comma for the decimal point.
//!
//! Each recogniser is asked before a piece is read as what it should be, and answers only when the piece is plainly
//! something else: a diagnostic that names what was written and, when what was meant is certain, the edit that
//! writes it (a fix), else the ways it might be mended (choices). The lexer says the unterminated quote, since it
//! alone sees the end of the line; these are the mistakes that need the book (a commodity it has, a place it names)
//! or the line around the piece.

use axiom_core::{Day, Qty};
use axiom_syntax::{CURRENCY_SIGNS, Code, Diagnostic, Edit, Kind as Tok, Line as Syntax, Span, Token, Vocabulary};

use crate::reader::{Reader, days_between};
use crate::words::Sign;

/// How another tool writes `->`, and how it writes `<-`.
const FORWARD: [&str; 5] = ["=>", "==>", "-->", "->>", "→"];
const BACKWARD: [&str; 5] = ["<=", "<==", "<--", "<<-", "←"];

impl Reader<'_, '_> {
    /// An amount whose commodity is not where it goes: `45.20USD`, `USD45.20`, `$45.20`, `45.20$`. `t` is the line from
    /// where the amount should begin.
    ///
    /// Each is `45.20 USD`.
    pub(crate) fn misplaced_commodity(&self, t: &[Token]) -> Option<Diagnostic> {
        self.sign_for_commodity(t).or_else(|| self.glued_amount(t)).or_else(|| self.commodity_first(t))
    }

    /// A sign where the commodity's name goes, `$45.20`, `45.20$` or `€12`: the commodity the sign stands for, when the
    /// book has it, else how to write one.
    ///
    /// `2026-01-05 checking -> grocer $45.20` is `45.20 USD`; `₹12` is said, for no commodity of the book is `₹`.
    fn sign_for_commodity(&self, t: &[Token]) -> Option<Diagnostic> {
        let is_sign = |k: Token| k.kind == Tok::Mark && CURRENCY_SIGNS.contains(self.text(k));
        let (sign, number) = match *t {
            [sign, number, ..] if number.kind == Tok::Number && sign.span.end == number.span.start && is_sign(sign) => (sign, number),
            [number, sign, ..] if number.kind == Tok::Number && is_sign(sign) => (sign, number),
            _ => return None,
        };
        let (n, before) = (self.text(number), sign.span.start < number.span.start);
        let whole = Span { start: sign.span.start.min(number.span.start), end: sign.span.end.max(number.span.end) };
        let label = "a sign, where a commodity is meant";
        // `$12 USD`: the commodity is written after all, and the sign is only in the way.
        let named = t.get(2).filter(|k| before && k.kind == Tok::Word && self.facts.unit(self.text(**k)).is_some());
        let stands_for = Sign::of(self.text(sign)).map(Sign::currency).filter(|code| self.facts.unit(code).is_some());
        let (commodity, edit) = match (named, stands_for) {
            (Some(&unit), _) => (self.text(unit), Edit { file: self.file, span: sign.span, text: String::new() }),
            (None, Some(code)) => (code, Edit { file: self.file, span: whole, text: format!("{n} {code}") }),
            (None, None) => {
                let (written, base) = (self.doc.text(whole), self.facts.unit_name(self.facts.base));
                let d = Diagnostic::error(Code::Amount, format!("`{written}` names its commodity with a sign, and this book does not say which commodity `{}` is", self.text(sign))).at(self.file, whole, label);
                return Some(d.help(format!("write the number and then the commodity's name, like `{n} {base}`")));
            }
        };
        let d = Diagnostic::error(Code::Amount, format!("an amount is written `{n} {commodity}`: the commodity after the number")).at(self.file, whole, label);
        Some(d.fix(format!("write `{n} {commodity}`"), vec![edit]))
    }

    /// A number with its commodity written up against it, `45.20USD` or `-12USD`: they are two words and are written
    /// apart.
    ///
    /// `2026-01-06 checking -> grocer 45.20USD` is `45.20 USD`.
    fn glued_amount(&self, t: &[Token]) -> Option<Diagnostic> {
        let first = *t.first()?;
        let (number, commodity, end) = match t.get(1) {
            Some(&next) if first.kind == Tok::Number && next.kind == Tok::Word && first.span.end == next.span.start => (self.text(first), self.text(next), next.span.end),
            _ if first.kind == Tok::Word => {
                let (number, commodity) = number_then_commodity(self.text(first))?;
                (number, commodity, first.span.end)
            }
            _ => return None,
        };
        let whole = Span { start: first.span.start, end };
        let d = Diagnostic::error(Code::Amount, format!("`{}` has no space between the number and its commodity", self.doc.text(whole))).at(self.file, whole, "a number, and then its commodity");
        Some(d.fix(format!("write `{number} {commodity}`"), vec![Edit { file: self.file, span: whole, text: format!("{number} {commodity}") }]))
    }

    /// A commodity before its number, `USD45.20` or `USD 45.20`: the number comes first and then its commodity.
    ///
    /// `2026-01-06 checking -> grocer USD45.20` is `45.20 USD`.
    fn commodity_first(&self, t: &[Token]) -> Option<Diagnostic> {
        let first = *t.first()?;
        let known = |name: &str| self.facts.unit(name).is_some();
        let (commodity, number, end) = match t.get(1) {
            Some(&next) if first.kind == Tok::Word && next.kind == Tok::Number && known(self.text(first)) => (self.text(first), self.text(next), next.span.end),
            _ if first.kind == Tok::Word && !known(self.text(first)) => {
                let (commodity, number) = commodity_then_number(self.text(first))?;
                (commodity, number, first.span.end)
            }
            _ => return None,
        };
        if !known(commodity) {
            return None;
        }
        let whole = Span { start: first.span.start, end };
        let d = Diagnostic::error(Code::Amount, format!("`{}` has its commodity before the number", self.doc.text(whole))).at(self.file, whole, "the number comes first, and then its commodity");
        Some(d.fix(format!("write `{number} {commodity}`"), vec![Edit { file: self.file, span: whole, text: format!("{number} {commodity}") }]))
    }

    /// An amount that is not all there: nothing where it goes, or a number with no commodity. `rest` is what the line has
    /// from where the amount should begin.
    ///
    /// `2026-01-19 checking -> grocer` takes an amount; `? USD` leaves it for a statement to say.
    pub(crate) fn missing_amount(&self, rest: &[Token], line: &Syntax) -> Diagnostic {
        let base = self.facts.unit_name(self.facts.base);
        let insert = |at: u32, text: String| vec![Edit { file: self.file, span: Span { start: at, end: at }, text }];
        let example = format!("an amount is a number and then its commodity: `84.20 {base}`, `3 VTI`");
        match rest {
            [] => {
                let end = self.doc.tokens(line).last().map_or(line.span.end, |k| k.span.end);
                Diagnostic::error(Code::Amount, "an amount is missing here")
                    .at(self.file, Span { start: end, end }, "an amount goes here")
                    .help(example)
                    .choice(format!("leave it for a statement to say: `? {base}`"), insert(end, format!(" ? {base}")))
            }
            [only] if only.kind == Tok::Number || self.text(*only) == "?" => {
                let written = self.text(*only);
                Diagnostic::error(Code::Amount, format!("`{written}` is missing its commodity"))
                    .at(self.file, only.span, "a commodity goes after this")
                    .help(example)
                    .choice(format!("write `{written} {base}`"), insert(only.span.end, format!(" {base}")))
            }
            [only, ..] => Diagnostic::error(Code::Amount, "an amount is missing here")
                .at(self.file, only.span, format!("expected an amount, like `84.20 {base}`"))
                .help(example)
                .choice(format!("leave it for a statement to say: `? {base}`"), insert(only.span.start, format!("? {base} "))),
        }
    }

    /// A number whose commas are not the thousands of `1,234.50`: a comma with other than three digits after it is the
    /// decimal comma much of the world writes, `1,5`, and read as a thousands comma it would be fifteen. `unit` is what
    /// the amount is of.
    ///
    /// `1,5 USD` is meant as `1.5 USD`.
    pub(crate) fn comma_in(&self, number: Token, unit: &str) -> Option<Diagnostic> {
        let written = self.text(number);
        let label = "a comma groups thousands, three digits at a time";
        match comma_fault(written)? {
            Comma::Decimal(point) => {
                let d = Diagnostic::error(Code::Amount, format!("`{written}` has a decimal comma")).at(self.file, number.span, label);
                Some(d.choice(format!("write `{point} {unit}`"), vec![Edit { file: self.file, span: number.span, text: point }]))
            }
            Comma::Irregular => {
                let d = Diagnostic::error(Code::Amount, format!("`{written}` groups its digits irregularly")).at(self.file, number.span, label);
                Some(d.help("group thousands with `_` or with commas, three digits to a group: `1_234_567`"))
            }
        }
    }

    /// The two amounts a longer one lies between, offered when the commodity counts fewer places than were written:
    /// exactness is never traded for a guess, so which is the writer's to choose.
    ///
    /// `12.345 USD` counts two places; `12.34 USD` or `12.35 USD`.
    pub(crate) fn with_roundings(&self, d: Diagnostic, number: Token, scale: u8, unit: &str) -> Diagnostic {
        let Some((down, up)) = roundings(self.text(number), scale) else { return d };
        let edit = |text: String| vec![Edit { file: self.file, span: number.span, text }];
        d.choice(format!("write `{down} {unit}`, dropping the extra places"), edit(down)).choice(format!("write `{up} {unit}`, rounding the last place up"), edit(up))
    }

    /// An arrow as another tool or keyboard writes it, `=>`, `-->`, `->>` or `→` for `->` and `<=`, `<--`, `<<-` or `←`
    /// for `<-`: between a subject and what follows, nothing else is meant.
    ///
    /// `2026-01-12 checking => grocer 12 USD` is `checking -> grocer 12 USD`.
    pub(crate) fn spelt_arrow(&self, t: &[Token]) -> Option<Diagnostic> {
        let sign = |k: &Token| matches!(k.kind, Tok::Mark | Tok::To | Tok::From);
        let mut i = 1;
        while i < t.len() {
            // The signs that touch, from here: `=` and `>` are one arrow when nothing is between them.
            let run = t[i..].iter().enumerate().take_while(|&(n, k)| sign(k) && (n == 0 || t[i + n - 1].span.end == k.span.start)).count();
            if run > 0 {
                let span = Span { start: t[i].span.start, end: t[i + run - 1].span.end };
                let written = self.doc.text(span);
                let arrow = FORWARD.contains(&written).then_some("->").or_else(|| BACKWARD.contains(&written).then_some("<-"));
                if let Some(arrow) = arrow {
                    let d = Diagnostic::error(Code::Syntax, format!("`{written}` looks like an arrow, and Axiom writes one `{arrow}`")).at(self.file, span, "not an arrow");
                    return Some(d.fix(format!("write `{arrow}`"), vec![Edit { file: self.file, span, text: arrow.to_owned() }]));
                }
            }
            i += run.max(1);
        }
        None
    }

    /// Two places with nothing between them: a flow needs an arrow, and which way it points is the writer's to say.
    ///
    /// `2026-01-14 checking grocer 12 USD` is `checking -> grocer 12 USD` or `checking <- grocer 12 USD`.
    pub(crate) fn missing_arrow(&self, t: &[Token]) -> Option<Diagnostic> {
        let [from, to, ..] = *t else { return None };
        let named = |k: Token| k.kind == Tok::Word && (self.facts.place(self.text(k)).is_some() || self.facts.unit(self.text(k)).is_some());
        if !(named(from) && named(to)) {
            return None;
        }
        let (a, b) = (self.text(from), self.text(to));
        let before = Span { start: to.span.start, end: to.span.start };
        let insert = |arrow: &str| vec![Edit { file: self.file, span: before, text: format!("{arrow} ") }];
        let d = Diagnostic::error(Code::Syntax, format!("`{a}` and `{b}` need an arrow between them")).at(self.file, Span { start: from.span.start, end: to.span.end }, "a flow says which way the money goes");
        Some(d.choice(format!("write `{a} -> {b}`: from {a} to {b}"), insert("->")).choice(format!("write `{a} <- {b}`: into {a} from {b}"), insert("<-")))
    }

    /// A day at the start of a line that is not written the way Axiom writes one, or has a time with it. `first` is the
    /// line's first token.
    ///
    /// `2026/01/17 checking -> grocer 12 USD` and `2026-01-05 14:30 checking -> grocer 5 USD` are each said below.
    pub(crate) fn mistaken_day(&self, first: Token) -> Option<Diagnostic> {
        let source = self.doc.source;
        let start = first.span.start as usize;
        let run = source[start..].bytes().take_while(|b| b.is_ascii_digit() || matches!(b, b'/' | b'.' | b'-')).count();
        let written = &source[start..start + run];
        if run == 0 || days_between(written).is_some() {
            return None;
        }
        let span = Span { start: first.span.start, end: first.span.start + run as u32 };
        self.other_day(written, span).or_else(|| self.time_of_day(written, span, &source[start + run..]))
    }

    /// A day written for another country: `2026/01/17` and `2026.01.17` (year first, other marks), `01/17/2026` (month
    /// first), `17.01.2026` (day first), `26-01-16` (a two-digit year). Mended when one reading is a day, a choice when
    /// more than one is.
    ///
    /// `2026/01/17` is `2026-01-17`; `03/04/2026` is `2026-03-04` or `2026-04-03`.
    fn other_day(&self, written: &str, span: Span) -> Option<Diagnostic> {
        let sep = written.chars().find(|c| !c.is_ascii_digit())?;
        let mut parts = written.split(sep);
        let (Some(a), Some(b), Some(c), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else { return None };
        if ![a, b, c].iter().all(|p| (1..=4).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())) {
            return None;
        }
        let number = |p: &str| p.parse::<u32>().unwrap_or_default();
        let day = |year: u32, month: u32, day: u32| Day::from_ymd(year as i32, month, day).map(|_| format!("{year:04}-{month:02}-{day:02}"));
        let error = |message: String, label: &str| Diagnostic::error(Code::Date, message).at(self.file, span, label);
        let write = |text: String| vec![Edit { file: self.file, span, text }];
        let (how, mended) = match (a.len(), b.len(), c.len()) {
            (4, 1..=2, 1..=2) if (sep, b.len(), c.len()) == ('-', 2, 2) => return None,
            (4, 1..=2, 1..=2) => {
                let how = match sep {
                    '/' => "with slashes",
                    '.' => "with dots",
                    _ => "with one-digit months or days",
                };
                (how, day(number(a), number(b), number(c)))
            }
            (1..=2, 1..=2, 4) => {
                let (month_first, day_first) = (day(number(c), number(a), number(b)), day(number(c), number(b), number(a)));
                if let (Some(month_first), Some(day_first)) = (&month_first, &day_first)
                    && month_first != day_first
                {
                    let d = error(format!("`{written}` is `{month_first}` read month first, and `{day_first}` read day first"), "which?");
                    return Some(d.choice(format!("write `{month_first}`: the month comes first"), write(month_first.clone())).choice(format!("write `{day_first}`: the day comes first"), write(day_first.clone())));
                }
                (if month_first.is_some() { "month first" } else { "day first" }, month_first.or(day_first))
            }
            (2, 2, 2) => {
                let text = day(2000 + number(a), number(b), number(c))?;
                let d = error(format!("`{written}` has a two-digit year"), "which century?");
                return Some(d.choice(format!("write `{text}`"), write(text)).help("a year is written in full, with four digits"));
            }
            _ => return None,
        };
        let Some(text) = mended else {
            return Some(error(format!("`{written}` is not a day"), "year, month, day: there is no such day").help("a day is written year, month, day, with dashes: `2026-03-15`"));
        };
        Some(error(format!("`{written}` is a day written {how}; Axiom writes `{text}`"), "year, month, day, with dashes").fix(format!("write `{text}`"), write(text)))
    }

    /// A time with the day, `2026-01-05 14:30` or `2026-01-05T14:30:00Z`: a day in Axiom has no time, and the lines of one
    /// day keep the order they are written in. `after` is the line from the end of the day.
    ///
    /// `2026-01-05 14:30 checking -> grocer 5 USD` is `2026-01-05 checking -> grocer 5 USD`.
    fn time_of_day(&self, written: &str, day: Span, after: &str) -> Option<Diagnostic> {
        let b = written.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return None;
        }
        let gap = if after.starts_with('T') { 1 } else { after.bytes().take_while(|&b| b == b' ' || b == b'\t').count() };
        let time = time_len(&after.as_bytes()[gap..]);
        if gap == 0 || time == 0 {
            return None;
        }
        let span = Span { start: day.end, end: day.end + (gap + time) as u32 };
        let shown = &after[gap..gap + time];
        let d = Diagnostic::error(Code::Date, format!("`{shown}` is a time of day, and a day in Axiom has none")).at(self.file, Span { start: span.start + gap as u32, end: span.end }, "no time of day");
        Some(d.fix(format!("remove `{shown}`"), vec![Edit { file: self.file, span, text: String::new() }]))
    }
}

/// `45.20USD` as `45.20` and `USD`: a number, and straight after it a name that begins with a letter.
fn number_then_commodity(word: &str) -> Option<(&str, &str)> {
    let split = word.bytes().take_while(|b| b.is_ascii_digit() || matches!(b, b'_' | b',' | b'.')).count();
    let (number, commodity) = word.split_at(split);
    (number.ends_with(|c: char| c.is_ascii_digit()) && commodity.starts_with(|c: char| c.is_ascii_alphabetic())).then_some((number, commodity))
}

/// `USD45.20` as `USD` and `45.20`: a name of letters, and straight after it a number.
fn commodity_then_number(word: &str) -> Option<(&str, &str)> {
    let (commodity, number) = word.split_at(word.bytes().take_while(u8::is_ascii_alphabetic).count());
    let digits = number.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'_' | b',' | b'.'));
    (!commodity.is_empty() && number.starts_with(|c: char| c.is_ascii_digit()) && number.ends_with(|c: char| c.is_ascii_digit()) && digits).then_some((commodity, number))
}

/// What is wrong with a number's commas.
enum Comma {
    /// One comma with other than three digits after it, and the number written with a point in its place.
    Decimal(String),
    /// Several commas, not all grouping in threes.
    Irregular,
}

/// What is wrong with the commas of a number, if anything. A comma that has three digits after it groups thousands,
/// `1,234.50`, as ledger writes them, and is read: `axiom fmt` writes it `1_234.50`.
///
/// `1,5` and `1.234,50` have a decimal comma; `1,23,456` has commas that group nothing.
fn comma_fault(number: &str) -> Option<Comma> {
    let mut pieces = number.split(',');
    let whole = pieces.next()?;
    if pieces.clone().all(|p| p.bytes().take_while(u8::is_ascii_digit).count() == 3) {
        return None;
    }
    match (pieces.next(), pieces.next()) {
        (Some(fraction), None) if !fraction.contains('.') => Some(Comma::Decimal(format!("{}.{fraction}", whole.replace(['.', '_'], "")))),
        _ => Some(Comma::Irregular),
    }
}

/// The two amounts of `scale` places that a longer one lies between, as written: `12.345` at 2 places is `12.34` and
/// `12.35`. None for an amount that is not a decimal number.
fn roundings(number: &str, scale: u8) -> Option<(String, String)> {
    let (sign, body) = number.strip_prefix('-').map_or(("", number.trim_start_matches('+')), |body| ("-", body));
    let (whole, fraction) = body.split_once('.')?;
    let kept: String = fraction.chars().filter(|&c| c != '_').take(scale as usize).collect();
    let down = Qty::parse(&if scale == 0 { whole.to_owned() } else { format!("{whole}.{kept}") }, scale).ok()?;
    Some((format!("{sign}{}", down.display(scale)), format!("{sign}{}", Qty(down.0 + 1).display(scale))))
}

/// How long the time of day is at the start of `text`: `14:30`, `9:05:30.25`, `14:30Z`, `14:30:00+01:00`. Nothing
/// else, so a name that begins with digits is not one.
fn time_len(text: &[u8]) -> usize {
    let digits = |from: usize, count: usize| text.get(from..from + count).is_some_and(|d| d.iter().all(u8::is_ascii_digit));
    let hour = if digits(0, 2) { 2 } else { usize::from(digits(0, 1)) };
    if hour == 0 || text.get(hour) != Some(&b':') || !digits(hour + 1, 2) {
        return 0;
    }
    let mut len = hour + 3;
    if text.get(len) == Some(&b':') && digits(len + 1, 2) {
        len += 3;
        if text.get(len) == Some(&b'.') && digits(len + 1, 1) {
            len += 1 + text[len + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
        }
    }
    match text.get(len) {
        Some(b'Z') => len + 1,
        Some(b'+' | b'-') if digits(len + 1, 2) && text.get(len + 3) == Some(&b':') && digits(len + 4, 2) => len + 6,
        _ => len,
    }
}
