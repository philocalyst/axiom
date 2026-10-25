//! Existing budget projections and the actual comparisons read by laws.
use super::*;
use crate::{
    expr::{Comparison, ReadPeriod},
    ledger::LimitRead,
};

struct Reading {
    owner: Sym,
    name: String,
    from: Day,
    until: Day,
    comparison: Comparison,
    anchor: Option<Anchor>,
    location: Location,
}
impl Reading {
    fn share(&self) -> Option<Money> {
        (!self.comparison.floor)
            .then(|| {
                self.comparison
                    .counted
                    .value
                    .checked_mul(Money::from(100))?
                    .checked_div(self.comparison.limit.value)
            })
            .flatten()
    }
    fn room(&self) -> Option<Money> {
        self.comparison
            .limit
            .value
            .checked_sub(self.comparison.counted.value)
    }
}
pub(super) fn report<'a>(
    snapshot: &'a Snapshot,
    run: &Run,
    q: &Query,
    at: Day,
    owner: Option<Sym>,
) -> Table<'a> {
    let book = snapshot.book();
    let scope = crate::ownership::Scope { book, owner };
    let mut table = Table::new(
        snapshot,
        "Limits",
        &[
            "Who",
            "Limit",
            "Window",
            "Counted",
            "Cap",
            "Room left",
            "Used",
        ],
    );
    let year = q.from.map_or(at.year(), Day::year);
    table.title = format!("Limits in {year}").into();
    let Some(first) = Day::ymd(year, 1, 1) else {
        return table;
    };
    let last = Day::ymd(year, 12, 31).unwrap();
    let point = at.min(last);
    let mut latest = BTreeMap::new();
    for (&(step, subject, from), read) in &run.limits {
        if read.until < first || from > last || !scope.owns(read.owner) {
            continue;
        }
        let slot = latest.entry((step, subject)).or_insert((from, *read));
        if from >= slot.0 {
            *slot = (from, *read);
        }
    }
    // An untouched static monthly/yearly cap is still a cap. Dynamic checks
    // are reported only when their actual applicable execution read them.
    if point >= first && book.observation_start().is_some_and(|day| day <= point) {
        for (&(trigger, _), bindings) in &book.governance.places {
            if !matches!(trigger, Trigger::In | Trigger::Out) {
                continue;
            }
            for binding in bindings {
                let rule = &book.rules[binding.rule];
                let actual_owner = book.owner(binding.subject);
                if !scope.owns(actual_owner) {
                    continue;
                }
                if rule.steps.len() != 1 {
                    continue;
                }
                for (offset, instruction) in rule.steps(book).iter().enumerate() {
                    let step = rule.step_id(offset).unwrap();
                    let Instruction::Check {
                        test,
                        read_period: period,
                        ref otherwise,
                        ..
                    } = instruction.kind
                    else {
                        continue;
                    };
                    if !otherwise.is_empty() {
                        continue;
                    }
                    let Some(limit) = book.expression(test).program().ok().and_then(|program| {
                        program.static_cap(&crate::expr::Constant(book), period)
                    }) else {
                        continue;
                    };
                    let (from, until) = period.window(point);
                    if !binding.overlaps(from, until) {
                        continue;
                    }
                    let seed = (
                        from,
                        LimitRead {
                            owner: actual_owner,
                            reported: false,
                            day: point,
                            until,
                            comparison: Comparison {
                                counted: Quantity::new(Money::ZERO, limit.unit),
                                limit,
                                floor: false,
                            },
                        },
                    );
                    latest
                        .entry((step, binding.subject))
                        .and_modify(|known| {
                            if known.0 < from {
                                *known = seed;
                            }
                        })
                        .or_insert(seed);
                }
            }
        }
    }
    let mut readings = Vec::new();
    for ((step, subject), (from, read)) in latest {
        if read.comparison.floor && read.comparison.counted.value.is_zero() {
            continue;
        }
        let (rule, instruction) = book.step(step).unwrap();
        readings.push(Reading {
            owner: read.owner,
            name: format!(
                "{} {} {}",
                book.text(rule.name),
                if book
                    .definitions
                    .get(&subject)
                    .is_some_and(|definition| definition.sort == Sort::Entity)
                {
                    "for"
                } else {
                    "on"
                },
                book.text(subject)
            ),
            from,
            until: read.until,
            comparison: read.comparison,
            anchor: Some(rule.anchor),
            location: instruction.location,
        });
    }
    readings.sort_by(|a, b| {
        let priority = |row: &Reading| {
            (
                row.room().is_none_or(|room| room >= Money::ZERO),
                row.share().is_none(),
            )
        };
        priority(a)
            .cmp(&priority(b))
            .then_with(|| b.share().cmp(&a.share()))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| book.text(a.owner).cmp(book.text(b.owner)))
    });
    for read in readings {
        let c = read.comparison;
        let window = if read.from == Day::MIN && read.until == Day::MAX {
            "ever".to_owned()
        } else if ReadPeriod::Year.window(read.from) == (read.from, read.until) {
            read.from.year().to_string()
        } else if ReadPeriod::Month.window(read.from) == (read.from, read.until) {
            format!("{}-{:02}", read.from.year(), read.from.month())
        } else if read.from == read.until {
            format!("on {}", read.from)
        } else {
            format!("{}..{}", read.from, read.until)
        };
        let (counted, cap) = if c.floor {
            (
                c.limit,
                format!("floor {} {}", c.counted.value, book.text(c.counted.unit)).into(),
            )
        } else {
            (c.counted, amount(book, c.limit))
        };
        let room = read.room().map_or(Cell::Empty, |value| {
            amount(book, Quantity::new(value, c.limit.unit))
        });
        let share = read.share().map_or(Cell::Empty, |share| {
            format!("{}%", share.normalize()).into()
        });
        table.push(
            [
                text(book, read.owner),
                read.name.into(),
                window.into(),
                amount(book, counted),
                cap,
                room,
                share,
            ],
            read.anchor,
            Some(read.location),
        );
    }
    table
}
