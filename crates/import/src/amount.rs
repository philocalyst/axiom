//! Amounts as banks write them in a cell: `-1,234.56`, `(12.00)`, `$12`, `1.234,56`, `12.34-`.
//!
//! The one thing a reader may not do is guess. `12,50` is twelve and a half only if the format says the decimal mark
//! is a comma; read with a point it is not an amount, because quietly turning it into 1,250 would be the worst answer.

use axiom_core::{AmountError, Qty};

/// Why a cell is not an amount.
pub(crate) enum Problem {
    Malformed {
        /// The cell has a comma where the format says the mark is a point: the likeliest cause.
        comma_for_point: bool,
        point_for_comma: bool,
    },
    Quantum(AmountError),
}

impl Problem {
    /// What to say after `` `cell` ``: the finding, what was expected, and a fix when one is likely.
    pub(crate) fn clause(&self, decimal: char, scale: u8) -> String {
        match self {
            Problem::Quantum(e) => format!("{e}; amounts are counted exactly, never rounded"),
            Problem::Malformed { comma_for_point, point_for_comma } => {
                let example = if decimal == ',' { "1.234,56" } else { "1,234.56" };
                let mut text = format!("is not an amount; expected a number with {scale} decimals at most, like {example}, -{example} or ({example})");
                if *comma_for_point {
                    text.push_str(r#". If this bank writes twelve and a half as 12,50, add `decimal ","` to the format"#);
                }
                if *point_for_comma {
                    text.push_str(r#". If this bank writes the decimal mark as a point, remove `decimal ","` from the format"#);
                }
                text
            }
        }
    }
}

/// The exact quantity a cell writes, at `scale` decimals. Signs may lead (`-`, `+`), trail (`12.34-`) or be a pair of
/// parentheses; a currency symbol is decoration; groups are separated by the mark that is not the decimal one, by
/// spaces or by apostrophes, and must be groups of three.
pub(crate) fn amount(cell: &str, decimal: char, scale: u8) -> Result<Qty, Problem> {
    let malformed = || Problem::Malformed {
        comma_for_point: decimal == '.' && cell.contains(','),
        point_for_comma: decimal == ',' && cell.contains('.'),
    };
    let (negative, body) = unsigned(cell).ok_or_else(malformed)?;
    let digits = digits(body, decimal).ok_or_else(malformed)?;
    let qty = Qty::parse(&digits, scale).map_err(|e| match e {
        AmountError::NotANumber => malformed(),
        other => Problem::Quantum(other),
    })?;
    Ok(if negative { -qty } else { qty })
}

fn is_decoration(c: char) -> bool {
    c.is_whitespace() || "$€£¥".contains(c)
}

/// Whether the cell says negative, and the number without its sign and symbols. `None` for two signs.
fn unsigned(cell: &str) -> Option<(bool, &str)> {
    let mut text = cell.trim();
    let mut negative = false;
    let mut signed = false;
    if let Some(inner) = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')) {
        (text, negative, signed) = (inner, true, true);
    }
    loop {
        let before = text;
        text = text.trim_matches(is_decoration);
        let found = text.strip_prefix(['-', '+', '−']).map(|rest| (text.starts_with('+'), rest)).or_else(|| text.strip_suffix('-').map(|rest| (false, rest)));
        if let Some((plus, rest)) = found {
            if signed {
                return None;
            }
            (signed, negative, text) = (true, !plus, rest);
        }
        if text == before {
            return Some((negative, text));
        }
    }
}

/// `1234.56` from `1,234.56` (or `1.234,56`): the digits with the group marks taken out, if the groups are groups.
fn digits(body: &str, decimal: char) -> Option<String> {
    let (whole, fraction) = body.split_once(decimal).unwrap_or((body, ""));
    if !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let group = |c: char| c != decimal && (c == '.' || c == ',' || c == '\'' || c.is_whitespace());
    let groups: Vec<&str> = whole.split(group).collect();
    let (first, rest) = groups.split_first()?;
    let shaped = groups.len() == 1 || (!first.is_empty() && first.len() <= 3 && rest.iter().all(|g| g.len() == 3));
    if !shaped || !groups.iter().all(|g| g.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some(format!("{}.{fraction}", groups.concat()))
}
