//! OFX statements, both dialects, with a scanner small enough to read in one sitting.
//!
//! OFX 1.x is SGML: a leaf is `<TRNAMT>-12.34` with no closing tag, and only aggregates (`<STMTTRN> … </STMTTRN>`)
//! close. OFX 2.x is XML: every leaf closes. The two read the same way as a stream of tags, each followed by the text
//! up to the next tag: an open tag with text after it is a leaf and that text is its value. No tree is built, and no
//! XML crate is needed, because the statement's fields have fixed names and never nest in ways that matter.

use axiom_core::{Day, Qty};

use crate::amount::amount;
use crate::{Observation, ReadError};

struct Tag<'t> {
    name: &'t str,
    closing: bool,
    /// The text after the tag up to the next one, trimmed; the leaf's value.
    value: &'t str,
    /// Byte offset of the `<`.
    at: usize,
}

/// The tags of `text` in order. Declarations (`<?…?>`, `<!…>`) are skipped.
fn tags(text: &str) -> impl Iterator<Item = Tag<'_>> {
    let mut pos = 0;
    std::iter::from_fn(move || {
        loop {
            let open = pos + text[pos..].find('<')?;
            let close = open + text[open..].find('>')?;
            let inner = &text[open + 1..close];
            let end = text[close + 1..].find('<').map_or(text.len(), |n| close + 1 + n);
            let value = text[close + 1..end].trim();
            pos = close + 1;
            if inner.starts_with(['?', '!']) {
                continue;
            }
            let closing = inner.starts_with('/');
            let name = inner.trim_start_matches('/').split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
            return Some(Tag { name, closing, value, at: open });
        }
    })
}

/// The lines of the text, counted forward only, so asking for each tag's line costs one pass in all.
struct Lines<'t> {
    text: &'t str,
    at: usize,
    line: u32,
}

impl Lines<'_> {
    fn of(&mut self, offset: usize) -> u32 {
        self.line += self.text[self.at..offset].matches('\n').count() as u32;
        self.at = offset;
        self.line
    }
}

/// A transaction as far as it has been read.
#[derive(Default)]
struct Transaction {
    line: u32,
    posted: Option<String>,
    amount: Option<String>,
    name: String,
    memo: String,
    id: Option<String>,
}

#[derive(Default)]
struct Ledger {
    amount: Option<String>,
    as_of: Option<String>,
    line: u32,
}

/// Every `STMTTRN` of an OFX 1.x or 2.x statement, in file order. The ledger balance (`LEDGERBAL`) is carried by the
/// latest observation of its statement that is not after the balance's date: the balance after the last row is
/// the balance the statement reports.
pub fn read_ofx(text: &str, scale: u8) -> Result<Vec<Observation>, ReadError> {
    let mut out: Vec<Observation> = Vec::new();
    let mut lines = Lines { text, at: 0, line: 1 };
    let mut transaction: Option<Transaction> = None;
    let mut ledger: Option<Ledger> = None;
    let (mut stmt_start, mut saw_ofx) = (0, false);
    for tag in tags(text) {
        let name = tag.name.to_ascii_uppercase();
        match (name.as_str(), tag.closing) {
            ("OFX", false) => saw_ofx = true,
            ("STMTRS" | "CCSTMTRS", false) => stmt_start = out.len(),
            ("STMTTRN", false) => {
                if let Some(done) = transaction.take() {
                    out.push(observation(done, scale)?);
                }
                transaction = Some(Transaction { line: lines.of(tag.at), ..Transaction::default() });
            }
            ("STMTTRN", true) => {
                if let Some(done) = transaction.take() {
                    out.push(observation(done, scale)?);
                }
            }
            ("LEDGERBAL", false) => ledger = Some(Ledger { line: lines.of(tag.at), ..Ledger::default() }),
            ("LEDGERBAL", true) => {
                if let Some(done) = ledger.take() {
                    attach(&mut out[stmt_start..], done, scale)?;
                }
            }
            (field, false) if !tag.value.is_empty() => {
                let value = decode(tag.value);
                if let Some(t) = transaction.as_mut() {
                    match field {
                        "DTPOSTED" => t.posted = Some(value),
                        "TRNAMT" => t.amount = Some(value),
                        "NAME" => t.name = value,
                        "MEMO" => t.memo = value,
                        "FITID" => t.id = Some(value),
                        _ => {}
                    }
                } else if let Some(l) = ledger.as_mut() {
                    match field {
                        "BALAMT" => l.amount = Some(value),
                        "DTASOF" => l.as_of = Some(value),
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(done) = transaction.take() {
        out.push(observation(done, scale)?);
    }
    if !saw_ofx {
        return Err(ReadError {
            row: 0,
            column: String::new(),
            cell: String::new(),
            message: "this is not an OFX statement: there is no <OFX> element; expected the file a bank's \"Download OFX\" or \"Quicken\" button gives".into(),
        });
    }
    Ok(out)
}

fn whole(row: u32, tag: &str, cell: &str, what: String) -> ReadError {
    ReadError { row, column: tag.to_owned(), cell: cell.to_owned(), message: format!("line {row}, <{tag}>: {what}") }
}

fn observation(t: Transaction, scale: u8) -> Result<Observation, ReadError> {
    let missing = |tag: &str| whole(t.line, tag, "", format!("this STMTTRN has no <{tag}>; expected a statement line to have its date, amount and FITID"));
    let posted = t.posted.as_deref().ok_or_else(|| missing("DTPOSTED"))?;
    let amount = t.amount.as_deref().ok_or_else(|| missing("TRNAMT"))?;
    let day = ofx_day(posted).ok_or_else(|| whole(t.line, "DTPOSTED", posted, format!("`{posted}` is not a date; expected YYYYMMDD, optionally followed by a time")))?;
    let amount = ofx_amount(amount, scale).map_err(|why| whole(t.line, "TRNAMT", amount, format!("`{amount}` {why}")))?;
    Ok(Observation { day, amount, payee: collapse(&t.name), memo: collapse(&t.memo), id: t.id, balance: None, line: t.line })
}

/// Puts the ledger balance on the observation it describes.
fn attach(statement: &mut [Observation], ledger: Ledger, scale: u8) -> Result<(), ReadError> {
    let Some(text) = ledger.amount.as_deref() else {
        return Err(whole(ledger.line, "BALAMT", "", "this LEDGERBAL has no <BALAMT>; expected the balance as of the statement".into()));
    };
    let balance = ofx_amount(text, scale).map_err(|why| whole(ledger.line, "BALAMT", text, format!("`{text}` {why}")))?;
    let as_of = ledger.as_of.as_deref().and_then(ofx_day);
    let latest = statement.iter_mut().filter(|o| as_of.is_none_or(|d| o.day <= d)).max_by_key(|o| o.day);
    if let Some(o) = latest {
        o.balance = Some(balance);
    }
    Ok(())
}

/// `20260105`, or `20260105120000.000[-5:EST]`: the first eight digits are the day. A dashed date, which some banks
/// write in XML, is read too.
fn ofx_day(text: &str) -> Option<Day> {
    let head = text.get(..8)?;
    if head.bytes().all(|b| b.is_ascii_digit()) {
        return Day::from_ymd(head[..4].parse().ok()?, head[4..6].parse().ok()?, head[6..8].parse().ok()?);
    }
    Day::parse(text.get(..10)?.as_bytes())
}

/// OFX writes the decimal mark as a point, or a comma, and never groups digits.
fn ofx_amount(text: &str, scale: u8) -> Result<Qty, String> {
    let point = if text.contains('.') { text.to_owned() } else { text.replace(',', ".") };
    amount(&point, '.', scale).map_err(|p| p.clause('.', scale))
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The five predefined entities and numeric references; nothing else in OFX text is escaped.
fn decode(text: &str) -> String {
    if !text.contains('&') {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let entity = rest.find(';').filter(|&n| n <= 8).map(|n| (&rest[1..n], n + 1));
        let decoded = entity.and_then(|(name, used)| {
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let digits = name.strip_prefix('#')?;
                    let code = digits.strip_prefix(['x', 'X']).map_or_else(|| digits.parse().ok(), |h| u32::from_str_radix(h, 16).ok())?;
                    char::from_u32(code)?
                }
            };
            Some((c, used))
        });
        match decoded {
            Some((c, used)) => {
                out.push(c);
                rest = &rest[used..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
