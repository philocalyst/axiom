//! Forecast advances one additional financial fold. Valuation and spending
//! uncertainty project its state; they never form another financial ledger.
use crate::{
    ledger::Run,
    model::*,
    scalar::{Day, Money, Quantity},
    session::Snapshot,
};
use axiom_syntax::Control;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};
mod coverage;
mod goals;
mod projection;
mod schedule;
#[cfg(test)]
use crate::ledger::evaluate_events;
use crate::valuation;
pub use goals::{
    GoalCoverage, GoalDiagnostic, GoalMetric, GoalObservation, GoalRow, GoalSamples, GoalTable,
};
#[derive(Clone, Debug)]
pub struct Stream {
    pub anchor: Anchor,
    pub from: crate::ledger::Place,
    pub to: crate::ledger::Place,
    pub unit: Sym,
    pub interval: u32,
    pub median: Money,
    pub last: Day,
    pub cadence: Cadence,
    pub landing: u8,
    template: Event,
}
fn middle<T: Copy + Ord>(values: &mut [T]) -> T {
    values.sort_unstable();
    values[values.len() / 2]
}
fn spread(values: &mut [Money], precision: u32) -> Result<Money, Code> {
    let center = middle(values).abs().max(Money::new(1, precision));
    let mut deviations = values
        .iter()
        .map(|value| {
            value
                .checked_sub(center)
                .map(|value| value.abs())
                .ok_or(Code::Overflow)
        })
        .collect::<Result<Vec<_>, _>>()?;
    middle(&mut deviations)
        .checked_mul(Money::from(1000))
        .and_then(|value| value.checked_div(center))
        .map(|value| value.floor())
        .ok_or(Code::Overflow)
}
pub fn streams(book: &Book, run: &Run) -> Result<Vec<Stream>, Code> {
    use crate::ledger::{Place, PositionKey};
    // Retain compact identities; one borrowed view coalesces deferred payments.
    let history = run.motion_history(book)?;
    let mut groups = BTreeMap::<(Place, Place, Sym, Sym, Sym), Vec<_>>::new();
    for motion in history
        .iter()
        .filter(|motion| motion.received.known().is_some())
    {
        let post = motion.source.posting;
        groups
            .entry((
                post.from,
                post.to,
                post.attribution.payee,
                motion.quantity.unit,
                motion.received.unit(),
            ))
            .or_default()
            .push(motion.source.id);
    }
    let mut streams = Vec::new();
    for mut ids in groups.into_values().filter(|ids| ids.len() >= 3) {
        ids.sort_by_key(|id| (history.get(*id).unwrap().source.authored_day, id.0));
        let last = history.get(*ids.last().unwrap()).unwrap();
        let post = last.source.posting;
        let mut gaps: Vec<_> = ids
            .windows(2)
            .map(|pair| {
                let later = history.get(pair[1]).unwrap().source.authored_day;
                let earlier = history.get(pair[0]).unwrap().source.authored_day;
                later.days_since(earlier)
            })
            .collect();
        let gap = middle(&mut gaps);
        let Some((interval, cadence)) = [
            (7, Cadence::Days(7)),
            (14, Cadence::Days(14)),
            (30, Cadence::Months(1)),
            (91, Cadence::Months(3)),
            (365, Cadence::Months(12)),
        ]
        .into_iter()
        .find(|(days, _)| (gap - *days).abs() * 100 <= days * 15) else {
            continue;
        };
        let mut deviations: Vec<_> = gaps.iter().map(|value| (value - gap).abs()).collect();
        if middle(&mut deviations) > (interval / 10).max(1)
            || i64::from(run.at.days_since(last.source.authored_day)) * 2 > i64::from(interval) * 3
        {
            continue;
        }
        let since = run
            .at
            .add_days(
                -2 * i64::from(match cadence {
                    Cadence::Days(n) => n,
                    Cadence::Months(n) => n * 31,
                    Cadence::TwiceMonthly => 31,
                }),
            )
            .unwrap_or(Day::MIN);
        if [
            (post.from, last.quantity.unit),
            (post.to, last.received.unit()),
        ]
        .into_iter()
        .filter(|(place, _)| place.owned(book))
        .any(|(place, unit)| {
            run.index
                .get(&PositionKey { place, unit })
                .is_none_or(|&index| run.positions[index].balance.is_zero())
                && !book
                    .last_other_touching(
                        place,
                        crate::provenance::TouchKey {
                            from: post.from,
                            to: post.to,
                            payee: post.attribution.payee,
                        },
                    )
                    .is_some_and(|source| source.header.day >= since)
        }) {
            continue;
        }
        let mut outgoing: Vec<_> = ids
            .iter()
            .map(|id| history.get(*id).unwrap().quantity.value)
            .collect();
        let mut arriving: Vec<_> = ids
            .iter()
            .map(|id| history.get(*id).unwrap().received.known().unwrap().value)
            .collect();
        let steady_out = spread(&mut outgoing, book.precision(last.quantity.unit))?
            <= spread(&mut arriving, book.precision(last.received.unit()))?;
        let (steady, other, amount) = if steady_out {
            (
                last.quantity,
                last.received.known().unwrap(),
                middle(&mut outgoing),
            )
        } else {
            (
                last.received.known().unwrap(),
                last.quantity,
                middle(&mut arriving),
            )
        };
        let follows = if steady.value > Money::ZERO {
            crate::allocation::cut(
                other.value,
                amount,
                steady.value,
                book.precision(other.unit),
            )?
        } else {
            other.value
        };
        let stated = Quantity::new(amount, steady.unit);
        let follows = Quantity::new(follows, other.unit);
        let (out, arrive) = if steady_out {
            (stated, follows)
        } else {
            (follows, stated)
        };
        let Some(mut template) = last.projected_event(book) else {
            continue;
        };
        template.quantity = Some(out);
        template.received = if template.action == Action::Claim {
            None
        } else {
            Some(arrive)
        };
        let mut landings: Vec<_> = ids
            .iter()
            .map(|id| history.get(*id).unwrap().source.authored_day.day())
            .collect();
        let landing = if matches!(cadence, Cadence::Months(1 | 3)) {
            middle(&mut landings)
        } else {
            last.source.authored_day.day()
        };
        streams.push((
            last.source.id,
            Stream {
                anchor: post.anchor,
                from: post.from,
                to: post.to,
                unit: out.unit,
                interval: interval as u32,
                median: out.value,
                last: last.source.authored_day,
                cadence,
                landing,
                template,
            },
        ));
    }
    // Source occurrence identity determines simultaneous plan order.
    streams.sort_by_key(|(id, stream)| (id.0, stream.from, stream.to));
    Ok(streams.into_iter().map(|(_, stream)| stream).collect())
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Spec {
    pub until: Day,
    pub paths: u32,
    pub seed: u64,
    pub infer: bool,
    pub scenarios: Vec<Source>,
    pub owner: Option<String>,
}
impl Default for Spec {
    fn default() -> Self {
        Self {
            until: Day::EPOCH,
            paths: 128,
            seed: 0,
            infer: true,
            scenarios: Vec::new(),
            owner: None,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Band {
    pub day: Day,
    pub committed: Money,
    pub worth: Money,
    pub low: Money,
    pub median: Money,
    pub high: Money,
    pub mean: f64,
    pub deviation: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Forecast {
    pub revision: String,
    pub unit: String,
    pub paths: u32,
    pub bands: Vec<Band>,
    pub diagnostics: Vec<Diagnostic>,
    pub cancelled: bool,
    #[serde(default, skip_serializing_if = "GoalTable::is_empty")]
    pub goals: GoalTable,
}
pub const fn mix(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9e3779b97f4a7c15);
    state = (state ^ (state >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94d049bb133111eb);
    state ^ (state >> 31)
}
#[cfg(test)]
fn contract_program(book: &Book, after: Day, until: Day) -> Vec<Event> {
    schedule::program(
        book,
        after,
        until,
        crate::ownership::Scope { book, owner: None },
    )
    .collect()
}
pub fn forecast(snapshot: &Snapshot, spec: &Spec, cancel: &AtomicBool) -> Forecast {
    if cancel.load(Ordering::Relaxed) {
        return Forecast {
            revision: snapshot.revision().to_owned(),
            unit: snapshot.book().text(snapshot.book().base).into(),
            paths: 0,
            bands: Vec::new(),
            diagnostics: Vec::new(),
            cancelled: true,
            goals: GoalTable::default(),
        };
    }
    let stopped = || cancel.load(Ordering::Relaxed);
    let control = axiom_syntax::Cancellation::new(&stopped);
    let scenario;
    let book = if spec.scenarios.is_empty() {
        snapshot.book()
    } else {
        let mut sources = snapshot.book().sources.clone();
        sources.retain(|s| {
            !spec
                .scenarios
                .iter()
                .any(|overlay| overlay.path() == s.path())
        });
        sources.extend(spec.scenarios.clone());
        scenario = crate::compile(sources);
        &scenario
    };
    if control.cancelled() {
        return Forecast {
            revision: snapshot.revision().to_owned(),
            unit: book.text(book.base).into(),
            paths: 0,
            bands: Vec::new(),
            diagnostics: Vec::new(),
            cancelled: true,
            goals: GoalTable::default(),
        };
    }
    if spec.scenarios.is_empty() && snapshot.prepare_controlled(&control).is_err() {
        return Forecast {
            revision: snapshot.revision().to_owned(),
            unit: book.text(book.base).into(),
            paths: 0,
            bands: Vec::new(),
            diagnostics: Vec::new(),
            cancelled: true,
            goals: GoalTable::default(),
        };
    }
    let observed;
    let run = if spec.scenarios.is_empty() {
        snapshot.run()
    } else {
        observed = crate::evaluate(book, snapshot.at());
        &observed
    };
    let selected = spec.owner.as_ref().map(|name| {
        book.names.get_in(Namespace::Value, name).filter(|name| {
            book.definitions
                .get(name)
                .is_some_and(|d| d.sort == Sort::Entity)
        })
    });
    let scope = crate::ownership::Scope {
        book,
        owner: selected.flatten(),
    };
    let mut goals = goals::Observations::new(book, run, snapshot.at(), scope, &control);
    if control.cancelled() {
        return Forecast {
            revision: snapshot.revision().to_owned(),
            unit: book.text(book.base).into(),
            paths: 0,
            bands: Vec::new(),
            diagnostics: Vec::new(),
            cancelled: true,
            goals: goals.finish(None, true, None),
        };
    }
    if selected.is_some_and(|name| name.is_none()) {
        return Forecast {
            revision: snapshot.revision().to_owned(),
            unit: book.text(book.base).into(),
            paths: 0,
            bands: Vec::new(),
            diagnostics: vec![Diagnostic::error(
                Code::UnknownName,
                Location::default(),
                "forecast owner is not a declared entity",
            )],
            cancelled: cancel.load(Ordering::Relaxed),
            goals: goals.finish(
                None,
                cancel.load(Ordering::Relaxed),
                Some(Code::UnknownName),
            ),
        };
    }
    let inferred = if spec.infer {
        streams(book, run)
    } else {
        Ok(Vec::new())
    };
    let inferred = match inferred {
        Ok(streams) => streams,
        Err(code) => {
            return Forecast {
                revision: snapshot.revision().to_owned(),
                unit: book.text(book.base).into(),
                paths: 0,
                bands: Vec::new(),
                diagnostics: vec![Diagnostic::error(
                    code,
                    Location::default(),
                    "forecast history cannot be sampled",
                )],
                cancelled: cancel.load(Ordering::Relaxed),
                goals: goals.finish(None, cancel.load(Ordering::Relaxed), Some(code)),
            };
        }
    };
    let until = spec
        .until
        .max(snapshot.at())
        .min(snapshot.at().add_months(1200).unwrap_or(Day::MAX));
    let mut dates = vec![snapshot.at()];
    while *dates.last().unwrap() < until {
        let last = *dates.last().unwrap();
        dates.push(
            last.month_start()
                .add_months(1)
                .and_then(|d| d.add_days(-1))
                .filter(|d| *d > last)
                .or_else(|| {
                    last.month_start()
                        .add_months(2)
                        .and_then(|d| d.add_days(-1))
                })
                .unwrap_or(until)
                .min(until),
        );
    }
    let program = schedule::program(book, snapshot.at(), until, scope);
    let mut result = Forecast {
        revision: snapshot.revision().to_owned(),
        unit: book.text(book.base).into(),
        paths: 0,
        bands: Vec::with_capacity(dates.len()),
        diagnostics: Vec::new(),
        cancelled: false,
        goals: GoalTable::default(),
    };
    if cancel.load(Ordering::Relaxed) {
        result.cancelled = true;
        result.goals = goals.finish(None, true, None);
        return result;
    }
    let mut positions = Vec::with_capacity(dates.len());
    let mut selected_positions = Vec::with_capacity(dates.len());
    let position = projection::Position {
        book,
        observed: run,
        today: snapshot.at(),
        scope,
    };
    let liquid_goal = goals.observes(GoalMetric::Liquid);
    let worth_goal = goals.observes(GoalMetric::Worth);
    let mut habits = Habits::new(book, run, &inferred, snapshot.at(), until, scope);
    let projection = || crate::ledger::Projection::new(snapshot.at(), program.clone());
    let mut branch = if spec.scenarios.is_empty() {
        snapshot.continuation(snapshot.at(), until, projection(), true)
    } else {
        crate::ledger::Continuation::new(book, snapshot.at(), until, projection())
    };
    let (diagnostics, obligations) = branch.with_events(
        projection().observe(&dates, &mut habits, |live, day| {
            selected_positions.push(goals.selected(position, live, day));
            positions.push(
                position
                    .at(live, day, GoalMetric::Liquid, liquid_goal)
                    .and_then(|liquid| {
                        position
                            .at(live, day, GoalMetric::Worth, worth_goal)
                            .map(|worth| (liquid, worth))
                    }),
            );
        }),
        |future| {
            (
                future
                    .diagnostics
                    .iter()
                    .filter(|d| {
                        !(scope.owner.is_some()
                            && d.code == Code::Missed
                            && book.promises.iter().any(|p| {
                                p.location == d.location
                                    && !book.promises.streams(p).any(|(_, stream)| {
                                        scope.owns(book.owner(stream.header.holding))
                                    })
                            }))
                    })
                    .cloned()
                    .collect(),
                future
                    .effects
                    .iter()
                    .filter(|effect| scope.includes(effect.owner))
                    .filter_map(|effect| effect.owed().map(|(_, due)| (due, effect.quantity)))
                    .collect::<Vec<_>>(),
            )
        },
    );
    result.diagnostics = diagnostics;
    let variable = if spec.infer {
        projection::Variable::history(book, run, &inferred, scope)
    } else {
        Ok(projection::Variable::default())
    };
    let variable = match variable {
        Ok(v) => v,
        Err(code) => {
            result.diagnostics.push(Diagnostic::error(
                code,
                Location::default(),
                "forecast history cannot be valued",
            ));
            result.goals = goals.finish(None, false, Some(code));
            return result;
        }
    };
    let paths = variable.paths(spec.paths);
    goals.sampling(paths);
    let seed = if spec.seed == 0 {
        0x5EED_0A11_CE00_0001
    } else {
        spec.seed
    };
    let mut states: Vec<_> = (0..paths)
        .map(|p| mix(seed ^ mix(p as u64)).max(1))
        .collect();
    let mut spent = vec![Money::ZERO; paths];
    let mut values = Vec::with_capacity(paths.max(1));
    let mut floats = Vec::with_capacity(paths.max(1));
    let mut failure = None;
    for (index, &day) in dates.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            result.cancelled = true;
            break;
        }
        let mut valuation = || -> Result<_, Code> {
            let (mut liquid, worth) = positions[index]?;
            let mut committed = liquid.value;
            for &(due, quantity) in &obligations {
                if due > snapshot.at() && due <= day {
                    let Some(value) = run.convert(quantity, book.base, snapshot.at()) else {
                        if !quantity.value.is_zero() {
                            liquid.unavailable.get_or_insert(Code::MissingPrice);
                        }
                        continue;
                    };
                    committed = committed
                        .checked_sub(
                            Quantity::new(value, book.base)
                                .rounded(book.precision(book.base))
                                .value,
                        )
                        .ok_or(Code::Overflow)?;
                }
            }
            if index > 0 && paths > 0 {
                let month_days = day
                    .month_start()
                    .add_months(1)
                    .and_then(|d| d.add_days(-1))
                    .unwrap_or(day)
                    .day() as i64;
                variable.subtract(
                    &mut states,
                    &mut spent,
                    i64::from(day.days_since(dates[index - 1])),
                    month_days,
                    book.precision(book.base),
                )?;
            }
            values.clear();
            if paths > 0 {
                for spent in &spent {
                    values.push(committed.checked_sub(*spent).ok_or(Code::Overflow)?);
                }
            } else {
                values.push(committed);
            }
            liquid.value = committed;
            goals.observe(day, liquid, worth, &values, &selected_positions[index]);
            values.sort_unstable();
            floats.clear();
            floats.extend(values.iter().filter_map(ToPrimitive::to_f64));
            let (mean, deviation) = moments(&floats);
            Ok(Band {
                day,
                committed,
                worth: worth.value,
                low: values[(values.len() - 1) / 10],
                median: values[(values.len() - 1) / 2],
                high: values[(values.len() - 1) * 9 / 10],
                mean,
                deviation,
            })
        };
        match valuation() {
            Ok(band) => result.bands.push(band),
            Err(code) => {
                failure = Some(code);
                result.diagnostics.push(Diagnostic::error(
                    code,
                    Location::default(),
                    "forecast valuation unavailable",
                ));
                break;
            }
        }
    }
    result.paths = if paths > 0 {
        paths as u32
    } else {
        spec.paths.min(4096)
    };
    result.cancelled |= cancel.load(Ordering::Relaxed);
    result.goals = goals.finish(
        result.bands.last().map(|band| band.day),
        result.cancelled,
        failure,
    );
    result
}
struct Habits<'a> {
    book: &'a Book,
    streams: &'a [Stream],
    until: Day,
    coming: std::collections::BinaryHeap<std::cmp::Reverse<(Day, usize)>>,
}
impl<'a> Habits<'a> {
    fn next(stream: &Stream, after: Day, until: Day) -> Option<Day> {
        calendar_days(
            stream.cadence,
            &[Landing::Day(stream.landing)],
            stream.last,
            after.add_days(1)?,
            until,
        )
        .next()
    }
    fn new(
        book: &'a Book,
        _run: &Run,
        streams: &'a [Stream],
        today: Day,
        until: Day,
        scope: crate::ownership::Scope<'_>,
    ) -> Self {
        let coming = streams
            .iter()
            .enumerate()
            .filter(|(_, stream)| scope.owns(stream.from.title()) || scope.owns(stream.to.title()))
            .filter_map(|(index, stream)| {
                Self::next(stream, today, until).map(|day| std::cmp::Reverse((day, index)))
            })
            .collect();
        Self {
            book,
            streams,
            until,
            coming,
        }
    }
}
impl crate::ledger::ScheduledEvents for Habits<'_> {
    fn next_day(&self) -> Option<Day> {
        self.coming.peek().map(|next| next.0.0)
    }
    fn materialize(&mut self, run: &Run) -> Result<Option<Event>, Code> {
        let std::cmp::Reverse((day, index)) = self.coming.pop().expect("scheduled date exists");
        let stream = &self.streams[index];
        if let Some(next) = Self::next(stream, day, self.until) {
            self.coming.push(std::cmp::Reverse((next, index)));
        }
        if coverage::habit(self.book, stream, day) {
            return Ok(None);
        }
        let mut event = stream.template.clone();
        let shift = i64::from(day.days_since(event.day));
        event.day = day;
        event.quantity = Some(Quantity::new(stream.median, stream.unit));
        event.mode = Mode::Planned;
        event.codes = Codes::None;
        event.waived = false;
        event.unknown = Unknown::default();
        event.cause = Some(stream.anchor);
        event.covers = event
            .covers
            .and_then(|(a, b)| Some((a.add_days(shift)?, b.add_days(shift)?)));
        event.due = event.due.and_then(|due| due.add_days(shift));
        let from = stream.from;
        let to = stream.to;
        let room = if matches!(
            valuation::liquidity(self.book, from, stream.unit, day),
            Some(valuation::Liquidity::Slow(_) | valuation::Liquidity::Claim)
        ) {
            Some((from, stream.unit, false))
        } else if to.is_debt(self.book) {
            Some((to, event.received.map_or(stream.unit, |q| q.unit), true))
        } else {
            None
        };
        if event.action != Action::Exchange
            && let Some((place, unit, debt)) = room
        {
            let balance = run
                .index
                .get(&crate::ledger::PositionKey { place, unit })
                .map_or(Money::ZERO, |&index| run.positions[index].balance);
            let room = if debt { -balance } else { balance };
            if room < stream.median {
                if room <= Money::ZERO {
                    return Ok(None);
                }
                event.quantity.as_mut().unwrap().value = room;
                if let Some(arrive) = &mut event.received {
                    arrive.value = room;
                }
            }
        }
        Ok(Some(event))
    }
}

/// Four independent summary lanes, using wide's SSE2/NEON/wasm128 backends.
/// Floating point is confined to statistical display; bands remain exact money.
pub fn moments(values: &[f64]) -> (f64, f64) {
    use wide::f64x4;
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let (chunks, remainder) = values.as_chunks::<4>();
    // Keep the mean offset separate from the large common magnitude. Rounding
    // origin + offset back to f64 must not erase the spread used by variance.
    let origin = values[0];
    let origins = f64x4::splat(origin);
    let mut sum = f64x4::ZERO;
    for &chunk in chunks {
        sum += f64x4::new(chunk) - origins;
    }
    let total =
        sum.to_array().into_iter().sum::<f64>() + remainder.iter().map(|v| v - origin).sum::<f64>();
    let offset = total / values.len() as f64;
    let center = f64x4::splat(offset);
    let mut squares = f64x4::ZERO;
    for &chunk in chunks {
        let delta = (f64x4::new(chunk) - origins) - center;
        squares += delta * delta;
    }
    let square = squares.to_array().into_iter().sum::<f64>()
        + remainder
            .iter()
            .map(|&v| ((v - origin) - offset).powi(2))
            .sum::<f64>();
    (origin + offset, (square / values.len() as f64).sqrt())
}

#[cfg(test)]
mod loan_plan_tests {
    use super::*;
    fn day(value: &str) -> Day {
        value.parse().unwrap()
    }
    fn source(name: &str) -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/loan-reference")
                .join(format!("{name}.ax")),
        )
        .unwrap()
    }
    #[test]
    fn actual_forecast_plan_matches_four_raw_reference_cases() {
        for (case, cash, debt, origin_cash, origin_debt) in [
            (
                "no-advance-origin-before-first-due",
                70000,
                30000,
                100000,
                0,
            ),
            ("no-advance-origin-on-cadence-day", 70000, 30000, 100000, 0),
            ("loan-only-no-advance", -30000, 0, 0, -30000),
            ("future-written-advance", 100000, 0, 130000, -30000),
        ] {
            let book = crate::compile(vec![Source::new("book.ax", source(case))]);
            let events: Vec<_> = contract_program(&book, day("2025-12-31"), day("2026-06-30"))
                .into_iter()
                .collect();
            let dues: Vec<_> = events
                .iter()
                .map(|e| {
                    assert!(matches!(e.action, Action::Installment(id) if book.stream(id).contract == e.from));
                    e.day
                })
                .collect();
            assert_eq!(
                dues,
                vec![day("2026-02-01"), day("2026-03-01"), day("2026-04-01")],
                "{case}"
            );
            let checking = book.names.get("checking").unwrap();
            let loan = book.names.get_in(Namespace::Contract, "home-loan").unwrap();
            let run = evaluate_events(&book, day("2026-06-30"), &events, true);
            assert!(!run.has_errors(), "{case}: {:?}", run.diagnostics);
            for (date, cash, debt) in [
                ("2026-01-15", origin_cash, origin_debt),
                ("2026-06-30", cash, debt),
            ] {
                assert_eq!(
                    run.balance(checking, book.base, day(date)),
                    Money::new(cash, 2),
                    "{case}: {date}"
                );
                assert_eq!(
                    run.balance(loan, book.base, day(date)),
                    Money::new(debt, 2),
                    "{case}: {date}"
                );
            }
        }
    }
    #[test]
    fn applied_prepayment_keeps_reference_compile_from_authored_boundary() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            source("applied-payoff-after-compilation"),
        )]);
        let loan = book.names.get_in(Namespace::Contract, "home-loan").unwrap();
        let checking = book.names.get("checking").unwrap();
        let mut events: Vec<_> = contract_program(&book, day("2026-01-14"), day("2026-06-30"))
            .into_iter()
            .collect();
        let mut payoff = Event::at(
            day("2026-01-15"),
            checking,
            Action::Transfer,
            Location::default(),
            Anchor([9; 16]),
        );
        payoff.to = loan;
        payoff.quantity = Some(Quantity::new(Money::from(300), book.base));
        events.push(payoff);
        events.sort_by_key(crate::ledger::event_order);
        let run = evaluate_events(&book, day("2026-06-30"), &events, true);
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        assert_eq!(
            run.balance(checking, book.base, day("2026-06-30")),
            Money::from(700)
        );
        assert_eq!(
            run.balance(loan, book.base, day("2026-06-30")),
            Money::from(300)
        );
    }
}

#[cfg(test)]
mod loan_boundary_tests {
    use super::*;
    #[test]
    fn future_first_fact_does_not_make_generated_installments_into_advances() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/loan-reference/future-first-fact-is-installment.ax"),
        )
        .unwrap();
        let book = crate::compile(vec![Source::new("book.ax", source)]);
        let program = contract_program(
            &book,
            "2025-12-31".parse().unwrap(),
            "2026-06-30".parse().unwrap(),
        );
        assert_eq!(
            program
                .iter()
                .map(|p| p.day.to_string())
                .collect::<Vec<_>>(),
            vec!["2026-02-01", "2026-03-01"]
        );
        assert!(program.iter().all(
            |p| matches!(p.action, Action::Installment(id) if book.stream(id).contract == p.from)
        ));
    }
}

#[cfg(test)]
mod planned_order_tests {
    use super::*;
    #[test]
    fn generated_occurrences_follow_same_day_authored_money_and_precede_assertions() {
        let source = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/loan-reference/future-written-advance.ax"),
        )
        .unwrap();
        let book = crate::compile(vec![Source::new(
            "book.ax",
            format!(
                "{source}2026-02-01 checking <- client 50 USD\n2026-02-01 checking = 1250 USD\n"
            ),
        )]);
        let at: Day = "2026-02-01".parse().unwrap();
        let events: Vec<_> = contract_program(&book, "2025-12-31".parse().unwrap(), at)
            .into_iter()
            .collect();
        let run = evaluate_events(&book, at, &events, true);
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        assert_eq!(
            run.postings
                .iter()
                .filter(|p| p.day == at)
                .map(|p| book.text(p.from.label()))
                .collect::<Vec<_>>(),
            vec!["client", "checking"]
        );
    }
}
