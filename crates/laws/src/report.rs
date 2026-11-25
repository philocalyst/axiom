//! `tax` and `limits` as text.
//!
//! There is no tax engine here to describe: laws counted flows into named tallies and owed obligations, and these
//! views lay a year of that out, under the system that defines each tally. A year whose closing day has not come is
//! said to be open, with the day, because what a closing law owes is missing, not nothing.

use axiom_core::Qty;
use axiom_model::Book;

use crate::ir::Origin;
use crate::outcome::{Outcome, Reading};

/// Cells laid out in columns: the first left-aligned, the others as asked.
fn table(rows: &[Vec<String>], right: &[bool], indent: &str) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns).map(|c| rows.iter().filter_map(|r| r.get(c)).map(|s| s.chars().count()).max().unwrap_or(0)).collect();
    let mut out = String::new();
    for row in rows {
        out.push_str(indent);
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(c, cell)| {
                let pad = widths[c].saturating_sub(cell.chars().count());
                if right.get(c).copied().unwrap_or(false) { format!("{}{cell}", " ".repeat(pad)) } else { format!("{cell}{}", " ".repeat(pad)) }
            })
            .collect();
        out.push_str(cells.join("  ").trim_end());
        out.push('\n');
    }
    out
}

/// What each tally of a year came to, by system, then the year's closing and what is owed or refunded.
pub fn tax_report(book: &Book, outcome: &Outcome, year: i32) -> String {
    let owner = outcome.owner.map_or("nobody", |o| book.place_name(o));
    let mut out = format!("Taxes {year} for {owner}\n");
    let closing = outcome.closings.iter().find(|c| c.year == year);
    if let Some(c) = closing.filter(|c| !c.ran) {
        out.push_str(&format!("\nThe {year} return closes on {}; tallies counted so far.\n", c.day));
    }
    let entries: Vec<_> = outcome.tallies.entries.iter().filter(|e| e.year == year && Some(e.owner) == outcome.owner).collect();
    if entries.is_empty() && !outcome.owed.iter().any(|o| o.year == year) {
        out.push_str(&format!("\nNothing was counted or owed in {year}. Laws count only for an entity that lives under a system that declares them.\n"));
        return out;
    }
    let mut homes: Vec<(Origin, &str)> = Vec::new();
    for e in &entries {
        let at = e.tally.0 as usize;
        if !homes.iter().any(|&(home, _)| home == outcome.tallies.homes[at]) {
            homes.push((outcome.tallies.homes[at], outcome.tallies.home_names[at].as_str()));
        }
    }
    out.push_str("\nCounted\n");
    for (home, name) in homes {
        out.push_str(&format!("  {name}\n"));
        let rows: Vec<Vec<String>> = entries
            .iter()
            .filter(|e| outcome.tallies.homes[e.tally.0 as usize] == home)
            .map(|e| vec![outcome.tallies.name(e.tally).to_owned(), outcome.tallies.show(book, e.tally, e.total)])
            .collect();
        out.push_str(&table(&rows, &[false, true], "    "));
    }
    let mut owed: Vec<_> = outcome.owed.iter().filter(|o| o.year == year).collect();
    if closing.is_some_and(|c| !c.ran) || owed.is_empty() {
        if closing.is_some_and(|c| !c.ran) {
            out.push_str("\nOwed\n  not figured yet\n");
        }
        return out;
    }
    owed.sort_by_key(|o| (o.due, o.penalty, o.name.clone()));
    let rows: Vec<Vec<String>> = owed
        .iter()
        .map(|o| {
            let note = if o.penalty {
                "penalty".to_owned()
            } else if o.amount.0 < 0 {
                "refund".to_owned()
            } else {
                String::new()
            };
            vec![o.name.clone(), format!("to {}", book.place_name(o.to)), format!("by {}", o.due), book.show(o.amount, book.base), note]
        })
        .collect();
    out.push_str("\nOwed\n");
    out.push_str(&table(&rows, &[false, false, false, true, false], "  "));
    let total: Qty = owed.iter().map(|o| o.amount).sum();
    if owed.len() > 1 {
        out.push_str(&format!("  total  {}\n", book.show(total, book.base)));
    }
    out.push_str("\nA negative amount is a refund. A penalty is the price of a violated law, owed instead of the law failing.\n");
    out
}

fn used(r: &Reading) -> Option<(i64, i64)> {
    // Hundredths of a percent, rounded half to even.
    if r.limit.0 <= 0 {
        return None;
    }
    let n = r.counted.0 as i128 * 10_000;
    let q = axiom_core::qty::div_half_even(n, r.limit.0 as i128)?;
    Some(((q / 100) as i64, (q % 100).unsigned_abs() as i64))
}

/// Every cap the laws compared a tally with in a year: what was counted, what is allowed, the room left.
pub fn limits_report(book: &Book, outcome: &Outcome, year: i32) -> String {
    let mut readings: Vec<&Reading> = outcome.readings.iter().filter(|r| r.year == year).collect();
    if readings.is_empty() {
        return format!("Limits in {year}\n\nNo limit was read in {year}. Laws record what they count when a `require` or `warn` compares two amounts.\n");
    }
    readings.sort_by_key(|r| (r.room().0 >= 0, std::cmp::Reverse(used(r).map_or(0, |(w, f)| w * 100 + f))));
    let mut rows = vec![["Limit", "On", "Counted", "Cap", "Room left", "Used"].map(str::to_owned).to_vec()];
    for r in &readings {
        let share = used(r).map_or(String::new(), |(w, f)| format!("{w}.{f:02}%"));
        let (law, _) = &outcome.laws[r.law.0 as usize];
        rows.push(vec![
            law.clone(),
            format!("on {}", book.place_name(r.subject)),
            book.show(r.counted, book.base),
            book.show(r.limit, book.base),
            book.show(r.room(), book.base),
            share,
        ]);
    }
    let mut out = format!("Limits in {year}\n\n");
    out.push_str(&table(&rows, &[false, false, true, true, true, true], "  "));
    if readings.iter().any(|r| r.room().0 < 0) {
        out.push_str("\nA negative room is a limit crossed; `axiom check` names the flow that crossed it.\n");
    }
    out
}
