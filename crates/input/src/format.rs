use super::*;
use axiom_syntax::{Document, Kind, Span, Token};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
pub(super) enum Field {
    Date,
    Amount,
    Debit,
    Credit,
    Memo,
    Party,
    Via,
    Id,
    Code,
    Currency,
    Account,
    Balance,
    Pending,
    Gross,
    Fee,
    Category,
    Object,
    Route,
    Creditor,
    Debtor,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct TagPath {
    pub elements: Vec<String>,
    pub attribute: Option<String>,
    pub within_record: bool,
}
impl TagPath {
    pub fn parse(text: &str) -> Result<Self> {
        let mut elements: Vec<_> = text.split('/').map(str::to_owned).collect();
        let attribute = elements
            .last()
            .and_then(|s| s.strip_prefix('@'))
            .map(str::to_owned);
        if attribute.is_some() {
            elements.pop();
        }
        ensure!(
            !elements.is_empty()
                && elements.iter().all(|s| !s.is_empty() && !s.contains('@'))
                && attribute.as_ref().is_none_or(|s| !s.is_empty()),
            "invalid tagged path `{text}`"
        );
        Ok(Self {
            elements,
            attribute,
            within_record: false,
        })
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum Selector {
    Index(usize),
    Header {
        name: String,
        optional: bool,
    },
    /// Standard schema choices share a cell; authored paths have one alternative.
    Paths(Vec<TagPath>),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Multiplicity {
    One,
    Ordered,
    Consistent,
}
#[derive(Clone, Debug)]
pub(super) enum Rule {
    Plain,
    Date(DateLayout),
    Flipped,
    Sign(Selector, String),
    Equals(String),
}
impl Rule {
    fn date_layout(&self) -> Option<&DateLayout> {
        match self {
            Self::Date(layout) => Some(layout),
            _ => None,
        }
    }
}
#[derive(Clone, Debug)]
pub(super) struct Spec {
    pub field: Field,
    pub places: Vec<Selector>,
    pub multiplicity: Multiplicity,
    pub rule: Rule,
}
#[derive(Clone, Debug)]
pub(super) struct TaggedShape {
    pub record: String,
    /// A bank entry with several transaction details needs a separate model.
    pub single_detail: Option<&'static str>,
}
/// An adapter is compiled once from an authored format; records use bound slots.
#[derive(Clone, Debug)]
pub struct StatementFormat {
    pub name: String,
    pub(super) records: Option<TaggedShape>,
    pub(super) specs: Vec<Spec>,
    pub(super) categories: Vec<(String, String)>,
}
const BUILTINS: &[(&str, &str)] = &[
    (
        "csv",
        "date date\nparty payee\namount amount\naccount account\ncurrency unit\nmemo memo\nid id",
    ),
    (
        "ofx",
        "records STMTTRN\ndate DTPOSTED \"YYYYMMDD\"\namount TRNAMT\nparty NAME\nmemo NAME, MEMO\nid FITID\ncode CHECKNUM",
    ),
    (
        "camt053",
        "records Ntry\ndate BookgDt/Dt\namount Amt, sign CdtDbtInd CRDT\npending Sts PDNG\nmemo AddtlNtryInf, NtryDtls/TxDtls/RmtInf/Ustrd\nid NtryRef\ncreditor NtryDtls/TxDtls/RltdPties/Cdtr/Nm\ndebtor NtryDtls/TxDtls/RltdPties/Dbtr/Nm\ncurrency Amt/@Ccy",
    ),
];
/// Builtin adapter names come from the same table used to compile their declarations.
pub fn builtin_formats() -> impl Iterator<Item = &'static str> {
    BUILTINS.iter().map(|(name, _)| *name)
}
impl StatementFormat {
    pub(super) fn date_layout(&self) -> Option<&str> {
        self.specs
            .iter()
            .find(|s| s.field == Field::Date)
            .and_then(|s| s.rule.date_layout().map(DateLayout::written))
    }

    /// Compile the kernel's canonical named or inline source declaration.
    pub fn authored(
        snapshot: &Snapshot,
        name: &str,
        source: &axiom_kernel::SourceFormat,
    ) -> Result<Self> {
        let mut format = Self::compile(name, &source.fields)?;
        format.categories = source
            .categories
            .iter()
            .map(|(category, purpose)| {
                (category.clone(), snapshot.book().text(*purpose).to_owned())
            })
            .collect();
        Ok(format)
    }
    pub fn named(snapshot: &Snapshot, name: &str) -> Result<Self> {
        if let Some(format) = snapshot
            .book()
            .names()
            .get(name)
            .and_then(|name| snapshot.book().formats().get(&name))
        {
            return Self::authored(snapshot, name, format);
        }
        let declaration = BUILTINS
            .iter()
            .find(|(builtin, _)| *builtin == name)
            .map(|(_, declaration)| *declaration)
            .with_context(|| format!("unknown statement format `{name}`"))?;
        let fields = declaration
            .lines()
            .map(|line| {
                let (field, value) = line.split_once(' ').unwrap();
                (field.to_owned(), value.to_owned())
            })
            .collect();
        let mut format = Self::compile(name, &fields)?;
        if name == "csv" {
            for spec in &mut format.specs {
                if !matches!(spec.field, Field::Date | Field::Amount)
                    && let Selector::Header { optional, .. } = &mut spec.places[0]
                {
                    *optional = true;
                }
            }
        }
        if name == "camt053" {
            // These are alternatives in the standard schema, not authored multi-field syntax.
            for (field, paths) in [
                (Field::Date, ["BookgDt/Dt", "BookgDt/DtTm"]),
                (Field::Pending, ["Sts", "Sts/Cd"]),
                (
                    Field::Creditor,
                    [
                        "NtryDtls/TxDtls/RltdPties/Cdtr/Nm",
                        "NtryDtls/TxDtls/RltdPties/Cdtr/Pty/Nm",
                    ],
                ),
                (
                    Field::Debtor,
                    [
                        "NtryDtls/TxDtls/RltdPties/Dbtr/Nm",
                        "NtryDtls/TxDtls/RltdPties/Dbtr/Pty/Nm",
                    ],
                ),
            ] {
                format
                    .specs
                    .iter_mut()
                    .find(|s| s.field == field)
                    .unwrap()
                    .places[0] = Selector::Paths(
                    paths
                        .into_iter()
                        .map(TagPath::parse)
                        .collect::<Result<_>>()?,
                );
            }
            for spec in &mut format.specs {
                for selector in spec.places.iter_mut().chain(match &mut spec.rule {
                    Rule::Sign(selector, _) => Some(selector),
                    _ => None,
                }) {
                    if let Selector::Paths(paths) = selector {
                        for path in paths {
                            path.within_record = true;
                        }
                    }
                }
            }
        }
        Ok(format)
    }
    pub fn compile(name: &str, fields: &BTreeMap<String, String>) -> Result<Self> {
        let records = fields
            .get("records")
            .map(|value| {
                let doc = Document::parse(value);
                ensure!(
                    doc.issues.is_empty() && doc.nodes.len() == 1 && doc.words(0).len() == 1,
                    "records needs one element name"
                );
                let record = token_text(doc.words(0).at(0))?;
                let single_detail = record.eq_ignore_ascii_case("Ntry").then_some("TxDtls");
                Ok(TaggedShape {
                    record,
                    single_detail,
                })
            })
            .transpose()?;
        let mut out = Self {
            name: name.into(),
            records,
            specs: Vec::new(),
            categories: Vec::new(),
        };
        for (name, value) in fields {
            if name == "records" {
                continue;
            }
            let field = match name.as_str() {
                "date" => Field::Date,
                "amount" => Field::Amount,
                "debit" => Field::Debit,
                "credit" => Field::Credit,
                "memo" => Field::Memo,
                "party" | "payee" => Field::Party,
                "via" => Field::Via,
                "id" => Field::Id,
                "code" => Field::Code,
                "currency" | "unit" => Field::Currency,
                "account" => Field::Account,
                "balance" => Field::Balance,
                "pending" => Field::Pending,
                "gross" => Field::Gross,
                "fee" => Field::Fee,
                "category" => Field::Category,
                "object" => Field::Object,
                "route" => Field::Route,
                "creditor" => Field::Creditor,
                "debtor" => Field::Debtor,
                _ => bail!("unsupported format field `{name}`"),
            };
            ensure!(
                out.specs.iter().all(|old| old.field != field),
                "format repeats field `{name}`"
            );
            out.specs.push(
                parse_spec(field, value, out.records.is_some())
                    .with_context(|| format!("format field `{name}`"))?,
            );
        }
        ensure!(
            out.specs.iter().any(|s| s.field == Field::Date),
            "format needs a date field"
        );
        ensure!(
            out.specs
                .iter()
                .any(|s| s.field == Field::Amount || s.field == Field::Gross)
                || [Field::Debit, Field::Credit]
                    .iter()
                    .all(|f| out.specs.iter().any(|s| s.field == *f)),
            "format needs amount, debit and credit, or gross"
        );
        Ok(out)
    }
    pub(super) fn has_headers(&self) -> bool {
        self.specs.iter().any(|spec| {
            spec.places
                .iter()
                .chain(match &spec.rule {
                    Rule::Sign(selector, _) => Some(selector),
                    _ => None,
                })
                .any(|s| matches!(s, Selector::Header { .. }))
        })
    }
}
fn token_text(token: Token<'_>) -> Result<String> {
    if token.kind == Kind::String {
        Ok(serde_json::from_str(token.text)?)
    } else {
        Ok(token.text.to_owned())
    }
}
fn selector(tokens: &[Token<'_>], at: &mut usize, tagged: bool) -> Result<Selector> {
    let token = *tokens.get(*at).context("expected a column or path")?;
    *at += 1;
    let mut text = token_text(token)?;
    if tagged {
        if tokens.get(*at).is_some_and(|t| t.text == "@") {
            ensure!(text.ends_with('/'), "attribute needs an element path");
            let attribute = tokens.get(*at + 1).context("attribute needs a name")?;
            text.push('@');
            text.push_str(attribute.text);
            *at += 2;
        }
        return Ok(Selector::Paths(vec![TagPath::parse(&text)?]));
    }
    if token.kind != Kind::String
        && let Ok(index) = text.parse::<usize>()
    {
        ensure!(index > 0, "columns count from one");
        return Ok(Selector::Index(index));
    }
    Ok(Selector::Header {
        name: text,
        optional: false,
    })
}
fn parse_spec(field: Field, value: &str, tagged: bool) -> Result<Spec> {
    let doc = Document::parse(value);
    ensure!(
        doc.issues.is_empty() && doc.nodes.len() == 1,
        "invalid format field"
    );
    let tokens: Vec<_> = doc.words(0).iter().filter(|t| t.text != ",").collect();
    let mut at = 0;
    let mut places = vec![selector(&tokens, &mut at, tagged)?];
    // One exact production chooses the rule. No modifier can overwrite another.
    let rule = match field {
        Field::Memo => {
            while at < tokens.len() {
                places.push(selector(&tokens, &mut at, tagged)?);
            }
            Rule::Plain
        }
        Field::Date if at < tokens.len() => {
            let token = tokens[at];
            ensure!(token.kind == Kind::String, "date layout must be quoted");
            let text = token_text(token)?;
            let layout = DateLayout::compile(text)?;
            at += 1;
            Rule::Date(layout)
        }
        Field::Amount if at < tokens.len() => {
            let keyword = tokens[at];
            at += 1;
            ensure!(
                keyword.kind == Kind::Word,
                "amount takes flipped or sign COLUMN VALUE"
            );
            match keyword.text {
                "flipped" => Rule::Flipped,
                "sign" => {
                    let place = selector(&tokens, &mut at, tagged)?;
                    let positive =
                        token_text(*tokens.get(at).context("sign needs a positive value")?)?;
                    at += 1;
                    Rule::Sign(place, positive)
                }
                _ => bail!("amount takes flipped or sign COLUMN VALUE"),
            }
        }
        Field::Pending if at < tokens.len() => {
            let expected = token_text(tokens[at])?;
            at += 1;
            Rule::Equals(expected)
        }
        _ => Rule::Plain,
    };
    ensure!(
        at == tokens.len(),
        "unexpected extra selector or modifier; only memo takes several columns or paths"
    );
    Ok(Spec {
        field,
        places,
        multiplicity: if field == Field::Memo {
            Multiplicity::Ordered
        } else {
            Multiplicity::One
        },
        rule,
    })
}
/// Legacy layouts retain their exact byte shape; Jiff owns calendar parsing.
/// Native strptime is explicit so every legacy separator, including `%`, stays literal.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct DateField {
    span: Span,
    max: u8,
}
#[derive(Clone, Debug)]
pub(super) enum DateLayout {
    Legacy {
        written: Cow<'static, str>,
        format: Cow<'static, str>,
        fields: [DateField; 3],
        short_year: bool,
    },
    Strptime(String),
}
impl DateLayout {
    const PREFIX: &'static str = "strptime:";
    pub(super) const COMPACT: Self = Self::Legacy {
        written: Cow::Borrowed("YYYYMMDD"),
        format: Cow::Borrowed("%Y%m%d"),
        fields: [
            DateField {
                span: Span::new(0, 4),
                max: 4,
            },
            DateField {
                span: Span::new(4, 6),
                max: 2,
            },
            DateField {
                span: Span::new(6, 8),
                max: 2,
            },
        ],
        short_year: false,
    };
    fn written(&self) -> &str {
        match self {
            Self::Legacy { written, .. } => written,
            Self::Strptime(written) => written,
        }
    }
    pub(super) fn compile(written: String) -> Result<Self> {
        if let Some(format) = written.strip_prefix(Self::PREFIX) {
            ensure!(!format.is_empty(), "native date layout is empty");
            return Ok(Self::Strptime(written));
        }
        ensure!(
            u32::try_from(written.len()).is_ok(),
            "date layout exceeds byte span limits"
        );
        let mut layout = written.as_str();
        let mut seen = [false; 3];
        let mut fields = [DateField::default(); 3];
        let mut count = 0;
        let mut short_year = false;
        let capacity = written.len() + written.bytes().filter(|&byte| byte == b'%').count() + 2;
        let mut format = String::with_capacity(capacity);
        while !layout.is_empty() {
            if let Some((part, slot, max, directive)) = [
                ("YYYY", 0, 4, 'Y'),
                ("YY", 0, 2, 'y'),
                ("MM", 1, 2, 'm'),
                ("M", 1, 2, 'm'),
                ("DD", 2, 2, 'd'),
                ("D", 2, 2, 'd'),
            ]
            .into_iter()
            .find(|(part, ..)| layout.starts_with(part))
            {
                ensure!(!seen[slot], "date layout repeats {part}");
                seen[slot] = true;
                let start = written.len() - layout.len();
                fields[count] = DateField {
                    span: Span::new(start, start + part.len()),
                    max,
                };
                count += 1;
                short_year |= slot == 0 && part == "YY";
                format.push('%');
                format.push(directive);
                layout = &layout[part.len()..];
            } else {
                let ch = layout.chars().next().unwrap();
                ensure!(!ch.is_alphabetic(), "invalid date layout");
                format.push(ch);
                if ch == '%' {
                    format.push('%');
                }
                layout = &layout[ch.len_utf8()..];
            }
        }
        ensure!(
            seen.into_iter().all(|present| present),
            "date layout needs a year, month and day"
        );
        let variable = |field: &DateField| field.span.end - field.span.start < u32::from(field.max);
        ensure!(
            fields
                .windows(2)
                .all(|pair| pair[0].span.end != pair[1].span.start
                    || !variable(&pair[0]) && !variable(&pair[1])),
            "variable date fields need separators"
        );
        // Fixed legacy layouts retain numeric literals. New variable forms use
        // nonnumeric separators, so their widths have one unambiguous boundary.
        ensure!(
            !fields.iter().any(variable) || !written.chars().any(char::is_numeric),
            "variable date fields need nonnumeric separators"
        );
        Ok(Self::Legacy {
            written: Cow::Owned(written),
            format: Cow::Owned(format),
            fields,
            short_year,
        })
    }
    fn swapped(&self) -> Option<Self> {
        let Self::Legacy {
            written, fields, ..
        } = self
        else {
            return None;
        };
        let mut pattern = String::with_capacity(written.len());
        let mut at = 0;
        for field in fields {
            pattern.push_str(&written[at..field.span.start as usize]);
            let token = &written[field.span.range()];
            pattern.push_str(match token {
                "MM" => "DD",
                "M" => "D",
                "DD" => "MM",
                "D" => "M",
                year => year,
            });
            at = field.span.end as usize;
        }
        pattern.push_str(&written[at..]);
        Self::compile(pattern).ok()
    }
    fn read(&self, text: &str) -> Result<Day> {
        let result = self.parse(text);
        if result.is_err()
            && let Some(swapped) = self.swapped()
            && swapped.parse(text).is_ok()
        {
            result.with_context(|| {
                format!(
                    "date `{text}` matches the alternative layout `{}`",
                    swapped.written()
                )
            })
        } else {
            result
        }
    }
    /// Parse without error hints, also used by implicit compact-date captures.
    pub(super) fn parse(&self, text: &str) -> Result<Day> {
        let (format, date, short_year) = match self {
            Self::Strptime(written) => (&written[Self::PREFIX.len()..], text, false),
            Self::Legacy {
                written,
                format,
                fields,
                short_year,
            } => {
                let mut rest = text;
                let mut pattern_at = 0;
                for field in fields {
                    rest = rest
                        .strip_prefix(&written[pattern_at..field.span.start as usize])
                        .context("date separator does not match its layout")?;
                    let width = rest
                        .bytes()
                        .take(usize::from(field.max))
                        .take_while(u8::is_ascii_digit)
                        .count();
                    ensure!(
                        width >= (field.span.end - field.span.start) as usize,
                        "invalid date width or digits"
                    );
                    rest = &rest[width..];
                    pattern_at = field.span.end as usize;
                }
                rest = rest
                    .strip_prefix(&written[pattern_at..])
                    .context("date suffix does not match its layout")?;
                let date = &text[..text.len() - rest.len()];
                ensure!(
                    rest.is_empty() || (written == "YYYYMMDD" && valid_ofx_time(rest)),
                    "unexpected date suffix `{rest}`"
                );
                (format.as_ref(), date, *short_year)
            }
        };
        let mut parsed = jiff::fmt::strtime::BrokenDownTime::parse(format, date)
            .context("invalid booking date or layout")?;
        if short_year {
            let year = parsed.year().context("date layout needs a year")?;
            parsed.set_year(Some(2000 + year % 100))?;
        }
        let date = parsed.to_date().context("invalid calendar date")?;
        Day::from_date(date).context("date must be in years 0001 through 9999")
    }
}

pub(super) struct Bound<'f> {
    pub spec: &'f Spec,
    pub slots: Vec<usize>,
    pub sign: Option<usize>,
}
pub(super) struct Plan<'f>([Option<Bound<'f>>; 20]);
impl<'f> Plan<'f> {
    pub fn bind(
        format: &'f StatementFormat,
        mut locate: impl FnMut(&Selector, Multiplicity) -> Result<usize>,
    ) -> Result<Self> {
        let mut out = Self(std::array::from_fn(|_| None));
        for spec in &format.specs {
            let slots = spec
                .places
                .iter()
                .map(|place| locate(place, spec.multiplicity))
                .collect::<Result<_>>()?;
            let sign = match &spec.rule {
                Rule::Sign(place, _) => Some(locate(place, Multiplicity::One)?),
                _ => None,
            };
            out.0[spec.field as usize] = Some(Bound { spec, slots, sign });
        }
        Ok(out)
    }
    pub fn of(&self, field: Field) -> Option<&Bound<'f>> {
        self.0[field as usize].as_ref()
    }
    pub fn record<'a>(
        &self,
        cells: impl Fn(usize) -> Option<Cow<'a, str>>,
        row: usize,
    ) -> Result<Record<'a>> {
        let text = |field| {
            self.of(field).and_then(|bound| {
                bound
                    .slots
                    .iter()
                    .filter_map(|&i| cells(i))
                    .find(|v| !v.is_empty())
            })
        };
        let money = |field| text(field).map(|text| amount(&text)).transpose();
        let date = text(Field::Date).context("record is missing its date")?;
        let date = read_date(
            &date,
            self.of(Field::Date).and_then(|b| b.spec.rule.date_layout()),
        )?;
        let gross = money(Field::Gross)?;
        let fee = money(Field::Fee)?;
        let mut amount = if self.of(Field::Amount).is_some() {
            money(Field::Amount)?.context("record is missing its amount")?
        } else if self.of(Field::Debit).is_some() {
            let debit = money(Field::Debit)?.unwrap_or_default().abs();
            let credit = money(Field::Credit)?.unwrap_or_default().abs();
            ensure!(
                debit.is_zero() || credit.is_zero(),
                "both debit and credit are nonzero"
            );
            credit.checked_sub(debit).context("amount overflow")?
        } else {
            gross
                .context("record is missing its amount")?
                .checked_sub(fee.unwrap_or_default().abs())
                .context("amount overflow")?
        };
        if let Some(bound) = self.of(Field::Amount) {
            amount = match &bound.spec.rule {
                Rule::Flipped => -amount,
                Rule::Sign(_, positive) => {
                    let sign = bound
                        .sign
                        .and_then(&cells)
                        .filter(|v| !v.is_empty())
                        .context("missing amount sign")?;
                    if sign.eq_ignore_ascii_case(positive) {
                        amount.abs()
                    } else {
                        -amount.abs()
                    }
                }
                _ => amount,
            };
        }
        let memo = self
            .of(Field::Memo)
            .map(|bound| join(bound.slots.iter().filter_map(|&i| cells(i))))
            .unwrap_or_default();
        let pending = if let Some(value) = text(Field::Pending) {
            match &self.of(Field::Pending).unwrap().spec.rule {
                Rule::Equals(expected) => value.eq_ignore_ascii_case(expected),
                _ => match value.to_ascii_lowercase().as_str() {
                    "true" | "yes" | "y" | "p" | "1" | "pending" | "pdng" => true,
                    "false" | "0" | "posted" | "book" => false,
                    _ => bail!("unrecognized pending status `{value}`"),
                },
            }
        } else {
            false
        };
        let party = text(Field::Party).or_else(|| {
            text(if amount.is_sign_negative() {
                Field::Creditor
            } else {
                Field::Debtor
            })
        });
        Ok(Record {
            row,
            date,
            amount,
            memo,
            pending,
            party,
            via: text(Field::Via),
            id: text(Field::Id),
            code: text(Field::Code),
            unit: text(Field::Currency),
            account: text(Field::Account),
            balance: money(Field::Balance)?,
            gross,
            fee,
            category: text(Field::Category),
            object: text(Field::Object),
            route: text(Field::Route),
            original: None,
        })
    }
}
pub(super) fn join<'a>(values: impl Iterator<Item = Cow<'a, str>>) -> Cow<'a, str> {
    let mut values = values.filter(|s| !s.is_empty());
    let Some(mut out) = values.next() else {
        return Cow::Borrowed("");
    };
    for value in values {
        out.to_mut().push(' ');
        out.to_mut().push_str(&value);
    }
    out
}
pub(super) fn read_date(text: &str, layout: Option<&DateLayout>) -> Result<Day> {
    if let Some(layout) = layout {
        return layout.read(text);
    }
    // Keep the written civil booking date; offsets do not request a UTC shift.
    let pieces = jiff::fmt::temporal::Pieces::parse(text.trim())
        .context("invalid ISO booking date or datetime")?;
    Day::from_date(pieces.date()).context("date must be in years 0001 through 9999")
}

fn valid_ofx_time(rest: &str) -> bool {
    let (clock, zone) = rest
        .split_once('[')
        .map_or((rest, None), |(clock, zone)| (clock, Some(zone)));
    let (clock, fraction) = clock
        .split_once('.')
        .map_or((clock, None), |(clock, fraction)| (clock, Some(fraction)));
    clock.len() == 6
        && clock.bytes().all(|b| b.is_ascii_digit())
        && clock[..2].parse::<u8>().is_ok_and(|n| n < 24)
        && clock[2..4].parse::<u8>().is_ok_and(|n| n < 60)
        && clock[4..].parse::<u8>().is_ok_and(|n| n < 60)
        && fraction.is_none_or(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()))
        && zone.is_none_or(|s| {
            s.strip_suffix(']').is_some_and(|z| {
                !z.is_empty()
                    && z.bytes().all(|b| {
                        b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b':' | b'.')
                    })
            })
        })
}

/// Bank decimal syntax, with validated thousands groups; never goes through f64.
pub(super) fn amount(text: &str) -> Result<Money> {
    let mut text = text.trim();
    let parens = text.starts_with('(') && text.ends_with(')');
    if parens {
        text = text[1..text.len() - 1].trim();
    }
    let mut negative = parens;
    let mut signed = false;
    if !parens && text.starts_with(['+', '-']) {
        negative = text.starts_with('-');
        signed = true;
        text = text[1..].trim_start();
    }
    if let Some(currency) = text
        .chars()
        .next()
        .filter(|c| matches!(c, '$' | '£' | '€' | '¥'))
    {
        text = text[currency.len_utf8()..].trim_start();
        if !parens && !signed && text.starts_with(['+', '-']) {
            negative = text.starts_with('-');
            text = text[1..].trim_start();
        }
    }
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let grouped = whole.contains(',');
    ensure!(
        !whole.is_empty() || !fraction.is_empty(),
        "empty bank amount"
    );
    ensure!(
        whole
            .split(',')
            .enumerate()
            .all(|(i, group)| group.bytes().all(|b| b.is_ascii_digit())
                && (!grouped
                    || if i == 0 {
                        (1..=3).contains(&group.len())
                    } else {
                        group.len() == 3
                    }))
            && fraction.bytes().all(|b| b.is_ascii_digit()),
        "invalid bank amount `{text}`"
    );
    let digits = if text.contains(',') {
        Cow::Owned(text.replace(',', ""))
    } else {
        Cow::Borrowed(text)
    };
    let n = Money::from_str_exact(&digits).context("unrepresentable bank amount")?;
    Ok(if negative { -n } else { n })
}

#[cfg(test)]
mod calendar_tests {
    use super::*;

    #[test]
    fn native_default_dates_cover_reference_forms_and_keep_written_local_dates() {
        for text in [
            "2026-01-02",
            "20260102",
            " 20260102 \t",
            "2026-01-02T12:30:00",
            "2026-01-02T12:30Z",
            "2026-01-02T00:30+14:00",
            "2026-01-02T23:30-12:00",
            "2026-01-02 12:30:00",
            "2026-01-02t12:30:00z",
            "2026-01-02T12:30:00[Europe/Paris]",
        ] {
            assert_eq!(
                read_date(text, None).unwrap().to_string(),
                "2026-01-02",
                "{text}"
            );
        }
        assert_eq!(read_date("00010101", None).unwrap(), Day::MIN);
        assert_eq!(read_date("99991231", None).unwrap(), Day::MAX);
        // Native Time's auto-guessed ordinal/week/fractional-minute dialect was
        // broader than the reference importer. These formats are now explicit.
        for text in [
            "2026-002T12:30Z",
            "2026-W01-5T12:30Z",
            "2026-01-02T12:30.5Z",
        ] {
            assert!(read_date(text, None).is_err(), "{text}");
        }
    }

    #[test]
    fn explicit_native_layouts_cover_advanced_iso_forms() {
        let spec = parse_spec(Field::Date, r#""Date" "strptime:%Y-%j""#, false).unwrap();
        assert_eq!(
            read_date("2026-002", spec.rule.date_layout())
                .unwrap()
                .to_string(),
            "2026-01-02"
        );
        for (text, layout) in [
            ("2026-002T12:30:00Z", "%Y-%jT%H:%M:%SZ"),
            ("2026-W01-5T12:30:00Z", "%G-W%V-%uT%H:%M:%SZ"),
            ("2026W015T123000Z", "%GW%V%uT%H%M%SZ"),
            ("+002026-002T12:30:00Z", "%06Y-%jT%H:%M:%SZ"),
            ("2026-01-02T12:30.5+14:00", "%Y-%m-%dT%H:%M%.f%:z"),
        ] {
            let layout = DateLayout::compile(format!("strptime:{layout}")).unwrap();
            assert_eq!(
                read_date(text, Some(&layout)).unwrap().to_string(),
                "2026-01-02",
                "{text}"
            );
        }
    }

    #[test]
    fn native_and_legacy_layouts_keep_bounds_and_ofx_contracts() {
        for text in [
            "0000-01-02",
            "0000-01-02T12:30Z",
            "-000001-01-02T12:30Z",
            "2026-02-30",
            "20260230",
            "2026-13-01T12:30Z",
        ] {
            assert!(read_date(text, None).is_err(), "{text}");
        }
        assert!(
            DateLayout::compile("strptime:%Y-%m-%d".into())
                .unwrap()
                .read("2026-02-30")
                .is_err()
        );
        assert_eq!(
            DateLayout::compile("DD/MM/YYYY".into())
                .unwrap()
                .read("02/01/2026")
                .unwrap()
                .to_string(),
            "2026-01-02"
        );
        assert_eq!(
            DateLayout::COMPACT
                .read("20260102123000.000[-5:EST]")
                .unwrap()
                .to_string(),
            "2026-01-02"
        );
    }
}

#[cfg(test)]
mod date_layout_tests;
