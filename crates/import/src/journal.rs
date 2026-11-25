//! From observations to journal text: which ones the book lacks, and how to write them down.
//!
//! The importer only proposes. [`fresh`] compares the bank's rows with what the book already holds, by amount and a
//! few days' grace, because a bank posts a card payment a day or two after the book dates it; [`render`] writes the
//! rest as lines in the book's own language, for a person to read, edit and keep.

use std::collections::HashMap;
use std::fmt::Write;

use axiom_core::{Day, Qty};

use crate::{Observation, Proposal, Written};

/// How far apart a bank's posting date and the book's date may be for them to be the same event.
pub(crate) const GRACE: i32 = 3;

/// For each observation, whether the book lacks it. `recorded` is the book's flows on this account as
/// `(day, signed amount)`, signed the way observations are (positive arrives).
///
/// An observation is held when a recorded flow has the same amount within three days either way, and each
/// recorded flow holds at most one observation, the closest pairs first: two coffees of one price on neighbouring
/// days need two recorded coffees. Ties go to the earlier row.
pub fn fresh(observations: &[Observation], recorded: &[(Day, Qty)]) -> Vec<bool> {
    let mut by_amount: HashMap<Qty, Vec<(usize, Day)>> = HashMap::new();
    for (j, &(day, amount)) in recorded.iter().enumerate() {
        by_amount.entry(amount).or_default().push((j, day));
    }
    let mut pairs: Vec<(i32, usize, usize)> = Vec::new();
    for (i, o) in observations.iter().enumerate() {
        for &(j, day) in by_amount.get(&o.amount).into_iter().flatten() {
            let apart = o.day.days_since(day).abs();
            if apart <= GRACE {
                pairs.push((apart, i, j));
            }
        }
    }
    pairs.sort_unstable();
    let (mut taken, mut spoken) = (vec![false; observations.len()], vec![false; recorded.len()]);
    for (_, i, j) in pairs {
        if !taken[i] && !spoken[j] {
            (taken[i], spoken[j]) = (true, true);
        }
    }
    taken.iter().map(|held| !held).collect()
}

/// Journal text for `proposals`, one line each, in the order given:
///
/// ```text
/// 2026-01-05 checking -> starbucks 4.50 USD
/// 2026-01-03 checking <- ? 2_000.00 USD "PAYROLL ACME INC"
/// 2026-01-31 checking <- halcyon 3_800.00 USD ^inv-2026-01
/// 2026-02-01 flat
/// 2026-01-05 checking = 1_995.50 USD
/// ```
///
/// Money leaving is `->`, arriving is `<-`. The party is the one the proposal names, or `?`; the code it reads in the
/// memo follows the amount, and the memo is kept beside the line as text when the proposal says it is all the line
/// has to say what it was. A contract's occurrence is the contract's name, as a hand-kept journal writes it. After
/// the observation with the latest day that carries a balance (the later row when days tie), a statement line
/// asserts that balance: the book is checked against the bank, not the other way round.
pub fn render(proposals: &[Proposal], account: &str, unit: &str, scale: u8) -> String {
    let mut out = String::new();
    for proposal in proposals {
        writeln!(out, "{}", line(proposal, account, unit, scale)).expect("a String takes every write");
    }
    if let Some((day, balance)) = proposals.iter().filter_map(|p| Some((p.observation.day, p.observation.balance?))).max_by_key(|&(day, _)| day) {
        writeln!(out, "{day} {account} = {} {unit}", grouped(balance, scale)).expect("a String takes every write");
    }
    out
}

/// One proposal as the line that writes it.
fn line(proposal: &Proposal, account: &str, unit: &str, scale: u8) -> String {
    let o = &proposal.observation;
    match &proposal.written {
        Written::Occurrence { contract } => format!("{} {contract}", o.day),
        Written::Flow { party, code, described } => {
            let arrow = if o.amount > Qty::ZERO { "<-" } else { "->" };
            let mut line = format!("{} {account} {arrow} {} {} {unit}", o.day, party.as_deref().unwrap_or("?"), grouped(Qty(o.amount.0.abs()), scale));
            if let Some(code) = code {
                write!(line, " ^{code}").expect("a String takes every write");
            }
            let description = if o.payee.is_empty() { &o.memo } else { &o.payee };
            if *described && !description.is_empty() {
                write!(line, " \"{}\"", quotable(description)).expect("a String takes every write");
            }
            line
        }
    }
}

/// `1_234.56`: the amount at `scale` decimals with `_` between thousands, as the language writes numbers.
fn grouped(amount: Qty, scale: u8) -> String {
    let text = amount.display(scale).to_string();
    let (sign, text) = text.strip_prefix('-').map_or(("", text.as_str()), |t| ("-", t));
    let (whole, fraction) = text.split_once('.').map_or((text, None), |(w, f)| (w, Some(f)));
    let mut out = String::from(sign);
    for (i, digit) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i) % 3 == 0 {
            out.push('_');
        }
        out.push(digit);
    }
    if let Some(fraction) = fraction {
        out.push('.');
        out.push_str(fraction);
    }
    out
}

/// A description as the language's text: it has no escape for `"`, so a quote inside becomes an apostrophe, and a
/// run of whitespace (a bank's padding) becomes one space.
pub(crate) fn quotable(description: &str) -> String {
    description.replace('"', "'").split_whitespace().collect::<Vec<_>>().join(" ")
}
