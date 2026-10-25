//! Current legal budget arithmetic, projected without allocating financial title.
use super::*;
use crate::{expr::Comparison, ownership::Scope};

pub(super) fn report<'a>(
    snapshot: &'a Snapshot,
    run: &Run,
    q: &Query,
    at: Day,
    selected: Option<Sym>,
) -> Table<'a> {
    let book = snapshot.book();
    let reader = crate::ledger::BudgetReader::new(book, run);
    let scope = Scope {
        book,
        owner: selected,
    };
    let mut table = Table::new(
        snapshot,
        "Budgets",
        &[
            "Purpose", "Owner", "Window", "Spent", "Limit", "Left", "Used",
        ],
    );
    let point = q.from.unwrap_or(at);
    let yearly = q.from.zip(q.until).is_some_and(|(from, until)| {
        from == from.year_start() && until == Day::ymd(from.year(), 12, 31).unwrap()
    });
    let query = if yearly {
        crate::expr::ReadPeriod::Year.window(point)
    } else {
        crate::expr::ReadPeriod::Month.window(point)
    };
    if query.0 > at {
        return table;
    }
    let end = query.1.min(at);
    let mut budgets: Vec<_> = book.budgets.iter().enumerate().collect();
    budgets.sort_by_key(|(_, budget)| book.text(budget.purpose));
    for (index, budget) in budgets {
        if budget.starts > end {
            continue;
        }
        let Some(terms) = budget.at(point.max(budget.starts).min(at)) else {
            continue;
        };
        let mut owners: Vec<Option<Sym>> = run
            .limits
            .iter()
            .filter_map(|(&(step, _, _), read)| {
                (book
                    .step(step)
                    .is_some_and(|(rule, _)| rule.anchor == budget.anchor)
                    && scope.owns(read.owner))
                .then_some(Some(read.owner))
            })
            .collect();
        if selected.is_some() {
            owners.extend(
                book.definitions
                    .values()
                    .filter(|definition| {
                        definition.sort == Sort::Entity && scope.includes(definition.name)
                    })
                    .map(|definition| Some(definition.name)),
            );
        }
        owners.sort_by_key(|owner| owner.map_or("budget", |owner| book.text(owner)));
        owners.dedup();
        if owners.is_empty() {
            owners.push(None);
        }
        for owner in owners {
            if terms.period == BudgetPeriod::Year {
                let window = BudgetPeriod::Year.window(point.max(budget.starts));
                if let Some(read) = read(&mut table, &reader, index, owner, window.1.min(at)) {
                    push(&mut table, book, budget, owner, window, read, false);
                }
                continue;
            }
            let mut rows = Vec::new();
            let mut cursor = query.0.max(budget.starts).month_start();
            while cursor <= end {
                let window = BudgetPeriod::Month.window(cursor);
                let on = window.1.min(end);
                if budget
                    .at(cursor.max(budget.starts))
                    .is_some_and(|terms| terms.period == BudgetPeriod::Month)
                    && let Some(value) = read(&mut table, &reader, index, owner, on)
                {
                    rows.push((window, value, budget.at(on).unwrap().carries));
                }
                let Some(next) = window.1.add_days(1) else {
                    break;
                };
                cursor = next;
            }
            if yearly && !rows.is_empty() {
                let total = if rows.iter().all(|row| row.2) {
                    rows.last().map(|row| row.1)
                } else if let Some(owner) = owner {
                    sum_segments(
                        &mut table,
                        &reader,
                        index,
                        owner,
                        query.0.max(budget.starts),
                        end,
                    )
                } else {
                    sum(book, run, point, &rows)
                };
                if let Some(total) = total {
                    push(&mut table, book, budget, owner, query, total, false);
                }
            }
            for (window, value, _) in rows {
                push(&mut table, book, budget, owner, window, value, yearly);
            }
        }
    }
    table
}
fn read(
    table: &mut Table<'_>,
    reader: &crate::ledger::BudgetReader<'_>,
    index: usize,
    owner: Option<Sym>,
    day: Day,
) -> Option<Comparison> {
    let (book, run) = (reader.book, reader.run);
    let budget = &book.budgets[index];
    let observed = owner.is_some_and(|owner| {
        let window = budget.segment(run.observation_start(book), day);
        run.limits.iter().any(|(&(step, _, from), read)| {
            read.owner == owner
                && book
                    .step(step)
                    .is_some_and(|(rule, _)| rule.anchor == budget.anchor)
                && window.is_some_and(|(first, last)| from <= last && read.until >= first)
        })
    });
    if !observed {
        let Allowance::Amount(limit) = budget.at(day)?.allowance else {
            return None;
        };
        return Some(Comparison {
            counted: Quantity::new(Money::ZERO, limit.unit),
            limit,
            floor: false,
        });
    }
    let owner = owner.unwrap();
    match reader.read(index as u32, owner, day) {
        Ok(value) => Some(value),
        Err(code) => {
            table.diagnostics.push(report_error(code, budget.location));
            None
        }
    }
}
/// Mixed policies are summed as actual segments. Cumulative carry readings
/// contribute only their increase within a continuous run, not their old prefix again.
fn sum_segments(
    table: &mut Table<'_>,
    reader: &crate::ledger::BudgetReader<'_>,
    index: usize,
    owner: Sym,
    from: Day,
    until: Day,
) -> Option<Comparison> {
    let (book, run) = (reader.book, reader.run);
    let budget = &book.budgets[index];
    let mut cursor = from;
    let mut result = Comparison {
        counted: Quantity::new(Money::ZERO, book.base),
        limit: Quantity::new(Money::ZERO, book.base),
        floor: false,
    };
    let mut previous: Option<(Day, Comparison)> = None;
    while cursor <= until {
        let (_, end) = budget.segment(run.observation_start(book), cursor)?;
        let on = end.min(until);
        let mut current = read(table, reader, index, Some(owner), on)?;
        let carry = budget.carry_start(run.observation_start(book), on);
        let complete = current;
        if let Some((_, prior)) = previous.filter(|(start, _)| Some(*start) == carry) {
            current.counted.value = current.counted.value.checked_sub(prior.counted.value)?;
            current.limit.value = current.limit.value.checked_sub(prior.limit.value)?;
        }
        previous = carry.map(|start| (start, complete));
        result.counted.value =
            result
                .counted
                .value
                .checked_add(run.convert(current.counted, book.base, on)?)?;
        result.limit.value =
            result
                .limit
                .value
                .checked_add(run.convert(current.limit, book.base, on)?)?;
        let Some(next) = end.add_days(1) else {
            break;
        };
        cursor = next;
    }
    Some(result)
}
fn sum(
    book: &Book,
    run: &Run,
    at: Day,
    rows: &[((Day, Day), Comparison, bool)],
) -> Option<Comparison> {
    let mut counted = Money::ZERO;
    let mut limit = Money::ZERO;
    for (_, read, _) in rows {
        counted = counted.checked_add(run.convert(read.counted, book.base, at)?)?;
        limit = limit.checked_add(run.convert(read.limit, book.base, at)?)?;
    }
    Some(Comparison {
        counted: Quantity::new(counted, book.base),
        limit: Quantity::new(limit, book.base),
        floor: false,
    })
}
fn push<'a>(
    table: &mut Table<'a>,
    book: &'a Book,
    budget: &Budget,
    owner: Option<Sym>,
    window: (Day, Day),
    read: Comparison,
    child: bool,
) {
    let label = if crate::expr::ReadPeriod::Year.window(window.0) == window {
        window.0.year().to_string()
    } else {
        format!("{}-{:02}", window.0.year(), window.0.month())
    };
    let left = read
        .limit
        .value
        .checked_sub(read.counted.value)
        .map_or(Cell::Empty, |value| {
            amount(book, Quantity::new(value, read.limit.unit))
        });
    let used = read
        .counted
        .value
        .checked_mul(Money::from(100))
        .and_then(|value| value.checked_div(read.limit.value))
        .map_or(Cell::Empty, |value| {
            format!("{}%", value.normalize()).into()
        });
    table.push(
        [
            if child {
                Cell::Empty
            } else {
                text(book, budget.purpose)
            },
            if child {
                Cell::Empty
            } else {
                owner.map_or_else(|| "budget".into(), |owner| text(book, owner))
            },
            label.into(),
            amount(book, read.counted),
            amount(book, read.limit),
            left,
            used,
        ],
        Some(budget.anchor),
        Some(budget.location),
    );
}
