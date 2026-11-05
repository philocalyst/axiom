//! Closing observations become ordinary assertions. Only a unique balance
//! consistent with the day's reported movements is safe to write.
use super::*;
use axiom_kernel::{Book, Sym};

pub(super) fn plan(
    book: &Book,
    rows: &[Bound],
    records: &Records<'_>,
    inputs: &[InputMetadata],
) -> Result<Vec<Plan>> {
    let mut accounts = BTreeMap::<(Sym, Sym), Vec<usize>>::new();
    for input in inputs {
        for index in input.records.clone() {
            let row = rows[index];
            let record = records.at(index);
            let own_unit = input
                .unit
                .as_deref()
                .or_else(|| book.property(row.account, "unit"))
                .unwrap_or(book.text(book.base()));
            if !record.pending && record.balance.is_some() && book.text(row.unit) == own_unit {
                accounts
                    .entry((row.account, row.unit))
                    .or_default()
                    .push(index);
            }
        }
    }
    let mut plans = Vec::new();
    for ((account, unit), mut indices) in accounts {
        let day = indices
            .iter()
            .map(|&index| records.at(index).date)
            .max()
            .unwrap();
        if book.events().iter().any(|event| {
            event.action == Action::Assert
                && event.from == account
                && event.day == day
                && event.quantity.is_some_and(|quantity| quantity.unit == unit)
        }) {
            continue;
        }
        // Repeated files can contain the same bank identity. The closing is an
        // observation of those movements once, just like the import proposal.
        let mut seen = BTreeMap::new();
        let mut conflict = false;
        indices.retain(|&index| {
            let record = records.at(index);
            if record.date != day {
                return false;
            }
            match seen.insert(rows[index].code, record.balance.unwrap()) {
                Some(previous) => {
                    conflict |= Some(previous) != record.balance;
                    false
                }
                None => true,
            }
        });
        if conflict {
            continue;
        }
        let moved = indices.iter().try_fold(Money::ZERO, |sum, &index| {
            sum.checked_add(records.at(index).amount)
                .context("closing movement overflow")
        })?;
        let balances: BTreeSet<_> = indices
            .iter()
            .map(|&index| records.at(index).balance.unwrap())
            .collect();
        let mut candidates = BTreeSet::new();
        for &index in &indices {
            let record = records.at(index);
            let value = record
                .balance
                .unwrap()
                .checked_sub(record.amount)
                .and_then(|value| value.checked_add(moved))
                .context("closing balance overflow")?;
            if balances.contains(&value) {
                candidates.insert(value);
            }
        }
        if candidates.len() == 1 {
            plans.push(Plan::Assert {
                row: indices[0],
                value: candidates.pop_first().unwrap(),
            });
        }
    }
    Ok(plans)
}
