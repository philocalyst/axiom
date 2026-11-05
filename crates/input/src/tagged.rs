//! XML tokenization belongs to xmlparser. The stack here validates nesting and
//! adapts OFX 1's omitted leaf closings, without rewriting the input or a DOM.
use super::format::{Multiplicity, TagPath};
use super::*;
use xmlparser::{ElementEnd, Reference, Token, Tokenizer};

struct Frame<'a> {
    prefix: &'a str,
    name: &'a str,
    serial: usize,
    children: bool,
    text: bool,
}
#[derive(Eq, PartialEq)]
struct Capture {
    paths: Vec<TagPath>,
    multiplicity: Multiplicity,
}
#[derive(Default)]
struct Cell<'a> {
    value: Cow<'a, str>,
    owner: Option<usize>,
    space: bool,
}
impl<'a> Cell<'a> {
    fn append(
        &mut self,
        value: Cow<'a, str>,
        owner: usize,
        multiplicity: Multiplicity,
    ) -> Result<()> {
        let another = self.owner.is_some_and(|old| old != owner);
        if another && !self.value.is_empty() {
            match multiplicity {
                Multiplicity::One => bail!("multiple values select one singleton statement field"),
                Multiplicity::Consistent => {
                    ensure!(
                        value.trim().is_empty() || self.value == value.trim(),
                        "statement contains inconsistent account or currency contexts"
                    );
                    return Ok(());
                }
                Multiplicity::Ordered => {}
            }
        }
        self.owner = Some(owner);
        let spaced = another || self.space || value.starts_with(char::is_whitespace);
        self.space = value.ends_with(char::is_whitespace);
        let value = match value {
            Cow::Borrowed(s) => Cow::Borrowed(s.trim()),
            Cow::Owned(mut s) => {
                s.truncate(s.trim_end().len());
                let leading = s.len() - s.trim_start().len();
                if leading != 0 {
                    s.drain(..leading);
                }
                Cow::Owned(s)
            }
        };
        if value.is_empty() {
            return Ok(());
        }
        if self.value.is_empty() {
            self.value = value;
        } else {
            if spaced {
                self.value.to_mut().push(' ');
            }
            self.value.to_mut().push_str(&value);
        }
        Ok(())
    }
}
fn decode(text: &str) -> Result<Cow<'_, str>> {
    if !text.contains('&') {
        return Ok(Cow::Borrowed(text));
    }
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(at) = text[from..].find('&').map(|at| from + at) {
        out.push_str(&text[from..at]);
        let mut stream = xmlparser::Stream::from(&text[at..]);
        match stream.consume_reference()? {
            Reference::Char(ch) if ch != '\u{fffd}' => out.push(ch),
            Reference::Char(_) => bail!("invalid XML character reference"),
            Reference::Entity(name) => bail!("unknown XML entity `{name}`"),
        }
        from = at + stream.pos();
    }
    out.push_str(&text[from..]);
    Ok(Cow::Owned(out))
}
fn suffix(stack: &[Frame<'_>], path: &TagPath, record_depth: Option<usize>) -> bool {
    if path.within_record
        && record_depth.is_none_or(|depth| stack.len() != depth + path.elements.len())
    {
        return false;
    }
    stack.len() >= path.elements.len()
        && stack[stack.len() - path.elements.len()..]
            .iter()
            .zip(&path.elements)
            .all(|(frame, name)| frame.name.eq_ignore_ascii_case(name))
}

pub(super) fn read<'a>(text: &'a str, format: &StatementFormat) -> Result<Statement<'a>> {
    let sgml = text.trim_start().starts_with("OFXHEADER:");
    let start = if sgml {
        text.find('<').context("OFX header has no document")?
    } else {
        0
    };
    if sgml {
        ensure!(
            text[..start]
                .lines()
                .any(|line| line.trim() == "VERSION:102"
                    || line.trim() == "VERSION:103"
                    || line.trim() == "VERSION:100"),
            "unsupported or missing OFX 1 version"
        );
        ensure!(
            text[..start]
                .lines()
                .any(|line| line.trim() == "ENCODING:USASCII"
                    || line.trim() == "ENCODING:UTF-8"
                    || line.trim() == "ENCODING:UNICODE"),
            "unsupported or missing OFX encoding; supply UTF-8 text"
        );
    }
    let mut paths = Vec::new();
    let plan = Plan::bind(format, |selector, multiplicity| {
        let Selector::Paths(selected) = selector else {
            bail!("tagged format needs paths");
        };
        let capture = Capture {
            paths: selected.clone(),
            multiplicity,
        };
        let at = paths.iter().position(|p| p == &capture).unwrap_or_else(|| {
            paths.push(capture);
            paths.len() - 1
        });
        Ok(at)
    })?;
    let fields = paths.len();
    for path in ["ACCTID", "Acct/Id/IBAN", "CURDEF", "Acct/Ccy"] {
        paths.push(Capture {
            paths: vec![TagPath::parse(path)?],
            multiplicity: Multiplicity::Consistent,
        });
    }
    let mut cells: Vec<Cell<'a>> = (0..paths.len()).map(|_| Cell::default()).collect();
    let mut stack: Vec<Frame<'a>> = Vec::new();
    let mut serial = 0;
    let mut record_depth = None;
    let mut records = Records::borrowing(text)?;
    let mut roots = 0;
    let shape = format.records.as_ref().unwrap();
    let record_name = &shape.record;
    let mut details = 0;
    let tokens = if sgml {
        Tokenizer::from_fragment(text, start..text.len())
    } else {
        Tokenizer::from(text)
    };
    for token in tokens {
        let token = token.context("malformed statement markup")?;
        match token {
            Token::ElementStart { prefix, local, .. } => {
                if sgml
                    && stack.last().is_some_and(|frame| {
                        frame.text
                            || (record_depth.is_some()
                                && paths[..fields]
                                    .iter()
                                    .flat_map(|capture| &capture.paths)
                                    .any(|p| suffix(&stack, p, record_depth)))
                    })
                {
                    stack.pop();
                }
                if let Some(parent) = stack.last_mut() {
                    parent.children = true;
                }
                if stack.is_empty() {
                    roots += 1;
                }
                serial += 1;
                stack.push(Frame {
                    prefix: prefix.as_str(),
                    name: local.as_str(),
                    serial,
                    children: false,
                    text: false,
                });
                ensure!(stack.len() <= 256, "statement nesting exceeds 256 elements");
                if local.as_str().eq_ignore_ascii_case(record_name) {
                    ensure!(record_depth.is_none(), "nested statement records");
                    record_depth = Some(stack.len());
                    details = 0;
                    for cell in &mut cells[..fields] {
                        *cell = Cell::default();
                    }
                } else if record_depth.is_some()
                    && shape
                        .single_detail
                        .is_some_and(|name| local.as_str().eq_ignore_ascii_case(name))
                {
                    details += 1;
                    ensure!(
                        details == 1,
                        "a CAMT entry with multiple TxDtls is unsupported; no aggregate is imported with partial transaction details"
                    );
                }
            }
            Token::Attribute { local, value, .. } => {
                // Attributes may supply currency without allocating a map.
                if record_depth.is_some() {
                    let frame = stack.last().context("attribute outside element")?;
                    for (at, capture) in paths[..fields].iter().enumerate() {
                        if capture.paths.iter().any(|path| {
                            path.attribute.as_deref() == Some(local.as_str())
                                && suffix(&stack, path, record_depth)
                        }) {
                            cells[at].append(
                                decode(value.as_str())?,
                                frame.serial,
                                capture.multiplicity,
                            )?;
                        }
                    }
                }
            }
            Token::Text { text } | Token::Cdata { text, .. } => {
                let cdata = matches!(token, Token::Cdata { .. });
                let value = if cdata {
                    Cow::Borrowed(text.as_str())
                } else {
                    decode(text.as_str())?
                };
                ensure!(
                    !stack.is_empty() || value.trim().is_empty(),
                    "text outside the statement root"
                );
                if let Some(frame) = stack.last_mut() {
                    frame.text |= !value.trim().is_empty();
                    let owner = frame.serial;
                    for (at, capture) in paths.iter().enumerate() {
                        if (at >= fields || record_depth.is_some())
                            && capture.paths.iter().any(|path| {
                                path.attribute.is_none() && suffix(&stack, path, record_depth)
                            })
                        {
                            cells[at].append(value.clone(), owner, capture.multiplicity)?;
                        }
                    }
                }
            }
            Token::ElementEnd { end, .. } => {
                if end == ElementEnd::Open {
                    continue;
                }
                if let ElementEnd::Close(prefix, local) = end {
                    if sgml {
                        while stack.last().is_some_and(|f| {
                            !f.name.eq_ignore_ascii_case(local.as_str())
                                && !f.children
                                && !f.name.eq_ignore_ascii_case(record_name)
                        }) {
                            stack.pop();
                        }
                    }
                    let frame = stack.last().context("unexpected closing element")?;
                    ensure!(
                        (if sgml {
                            frame.name.eq_ignore_ascii_case(local.as_str())
                        } else {
                            frame.name == local.as_str() && frame.prefix == prefix.as_str()
                        }),
                        "mismatched closing element `{local}`"
                    );
                }
                if record_depth == Some(stack.len()) {
                    let row = records.len() + 1;
                    records.push(
                        plan.record(|i| cells.get(i).map(|cell| cell.value.clone()), row)
                            .with_context(|| format!("statement record {row}"))?,
                    )?;
                    record_depth = None;
                }
                stack.pop().context("unexpected empty element")?;
            }
            Token::Declaration { encoding, .. } => ensure!(
                encoding.is_none_or(|e| e.as_str().eq_ignore_ascii_case("UTF-8")),
                "statement must be decoded as UTF-8"
            ),
            Token::DtdStart { .. } | Token::EmptyDtd { .. } | Token::EntityDeclaration { .. } => {
                bail!("statement DTDs are unsupported")
            }
            _ => {}
        }
    }
    ensure!(
        record_depth.is_none() && stack.is_empty(),
        "statement ended before all aggregates closed"
    );
    ensure!(roots == 1, "statement needs one root element");
    let account = cells[fields..fields + 2]
        .iter()
        .find(|c| !c.value.is_empty())
        .map(|c| c.value.clone());
    let unit = cells[fields + 2..]
        .iter()
        .find(|c| !c.value.is_empty())
        .map(|c| c.value.clone());
    Ok(Statement {
        format: format.name.clone(),
        date_layout: format.date_layout().map(str::to_owned),
        categories: format.categories.clone(),
        account,
        unit,
        records,
    })
}
