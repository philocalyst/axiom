//! Forecasting is additional events evaluated by the same ledger. Randomness
//! chooses exact historical amounts; it never changes decimal arithmetic.
use crate::{
    ledger::{Continuation, Projection, Run, evaluate_events},
    model::*,
    scalar::{Day, Money, Quantity},
    session::Snapshot,
};
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stream {
    pub anchor: Anchor,
    pub from: Sym,
    pub to: Sym,
    pub unit: Sym,
    pub interval: u32,
    pub median: Money,
    pub samples: Vec<Money>,
    pub last: Day,
}
pub fn streams(book: &Book, run: &Run) -> Vec<Stream> {
    let mut groups = BTreeMap::<(Sym, Sym, Sym), Vec<_>>::new();
    for p in &run.postings {
        if p.parent(run).is_some()
            || book.promises.iter().any(|plan| {
                book.promises.streams(plan).any(|(_, stream)| {
                    stream.header.holding == p.from.label() && plan.party == p.to.label()
                        || stream.header.holding == p.to.label() && plan.party == p.from.label()
                        || plan.loan.is_some()
                            && (stream.header.holding == p.from.label()
                                && plan.name == p.to.label()
                                || stream.header.holding == p.to.label()
                                    && plan.name == p.from.label())
                })
            })
        {
            continue;
        }
        groups
            .entry((p.from.label(), p.to.label(), p.quantity.unit))
            .or_default()
            .push(p);
    }
    let mut out = Vec::new();
    for ((from, to, unit), posts) in groups {
        if posts.len() < 3 {
            continue;
        }
        let mut gaps: Vec<_> = posts
            .windows(2)
            .map(|p| p[1].day.0 - p[0].day.0)
            .filter(|&d| d > 0)
            .collect();
        if gaps.len() < 2 {
            continue;
        }
        gaps.sort_unstable();
        let gap = gaps[gaps.len() / 2];
        let mut deviations: Vec<_> = gaps.iter().map(|d| (d - gap).abs()).collect();
        deviations.sort_unstable();
        if deviations[deviations.len() / 2] > gap / 3 || gap < 1 {
            continue;
        }
        let mut samples: Vec<_> = posts.iter().map(|p| p.quantity.value).collect();
        samples.sort_unstable();
        out.push(Stream {
            anchor: posts[0].anchor,
            from,
            to,
            unit,
            interval: gap as u32,
            median: samples[samples.len() / 2],
            samples,
            last: posts.last().unwrap().day,
        });
    }
    out
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Spec {
    pub until: Day,
    pub paths: u32,
    pub seed: u64,
    pub infer: bool,
    pub scenarios: Vec<Source>,
}
impl Default for Spec {
    fn default() -> Self {
        Self {
            until: Day::EPOCH,
            paths: 128,
            seed: 0,
            infer: true,
            scenarios: Vec::new(),
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Band {
    pub day: Day,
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
}
/// Counter-based seeding makes a path independent of worker scheduling.
pub const fn mix(mut state: u64) -> u64 {
    state = state.wrapping_add(0x9e3779b97f4a7c15);
    state = (state ^ (state >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    state = (state ^ (state >> 27)).wrapping_mul(0x94d049bb133111eb);
    state ^ (state >> 31)
}
mod schedule;

struct Planned {
    event: Event,
    draw: Option<(usize, u64)>,
}
// Each digit is a raw sample index, so keys also preserve decimal scale.
// Bound the dense table to half the requested paths to repay its planning work.
struct PathGroups {
    representatives: Vec<u32>,
    members: Vec<usize>,
}
fn path_groups(
    program: impl Iterator<Item = (usize, u64)> + Clone,
    streams: &[Stream],
    paths: u32,
    seed: u64,
) -> Option<PathGroups> {
    let varying: Vec<_> = streams
        .iter()
        .map(|stream| {
            !stream
                .samples
                .iter()
                .all(|s| s.serialize() == stream.samples[0].serialize())
        })
        .collect();
    let draws = || {
        program.clone().filter_map(|(stream, ordinal)| {
            varying[stream].then_some((stream, ordinal, streams[stream].samples.len()))
        })
    };
    let support = draws().try_fold(1usize, |support, (_, _, radix)| {
        support
            .checked_mul(radix)
            .filter(|&n| n <= paths as usize / 2)
    })?;
    let draws: Vec<_> = draws().collect();
    let mut indices = vec![usize::MAX; support];
    let mut groups = PathGroups {
        representatives: Vec::new(),
        members: Vec::with_capacity(paths as usize),
    };
    for path in 0..paths {
        let key = draws.iter().fold(0, |key, &(stream, ordinal, radix)| {
            let random = mix(seed ^ mix(path as u64) ^ mix(stream as u64) ^ mix(ordinal));
            key * radix + (random % radix as u64) as usize
        });
        if indices[key] == usize::MAX {
            indices[key] = groups.representatives.len();
            groups.representatives.push(path);
        }
        groups.members.push(indices[key]);
    }
    Some(groups)
}
#[cfg(test)]
fn contract_program(book: &Book, after: Day, until: Day) -> Vec<Planned> {
    let kept: std::collections::BTreeSet<_> = book
        .events
        .iter()
        .filter(|e| e.action == Action::Keep)
        .filter_map(|event| {
            let promise = book.promises.get(event.from)?;
            match book.keeps(promise, event.day) {
                Keeps::Occurrence { stream, due } => Some((stream, due)),
                _ => None,
            }
        })
        .collect();
    let mut program = Vec::new();
    for p in &book.promises {
        for (id, stream) in book.promises.streams(p) {
            for day in book.occurrence_days(stream, after.add_days(1).unwrap_or(after), until) {
                if kept.contains(&(id, day)) {
                    continue;
                }
                let mut h = blake3::Hasher::new();
                h.update(&p.anchor.0);
                if matches!(stream.kind, StreamKind::Standing(_)) {
                    h.update(b"standing");
                }
                h.update(&day.0.to_le_bytes());
                let mut bytes = [0; 16];
                bytes.copy_from_slice(&h.finalize().as_bytes()[..16]);
                let mut e = Event::at(
                    day,
                    p.name,
                    Action::Installment(id),
                    p.location,
                    Anchor(bytes),
                );
                e.mode = Mode::Planned;
                e.cause = Some(p.anchor);
                program.push(Planned {
                    event: e,
                    draw: None,
                });
            }
        }
    }
    program
}
pub fn forecast(snapshot: &Snapshot, spec: &Spec, cancel: &AtomicBool) -> Forecast {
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
    let observed;
    let inferred = if spec.infer {
        let run = if spec.scenarios.is_empty() {
            snapshot.run()
        } else {
            observed = crate::evaluate(book, snapshot.at());
            &observed
        };
        streams(book, run)
    } else {
        Vec::new()
    };
    let paths = spec.paths.clamp(1, 4096);
    let until = spec
        .until
        .max(snapshot.at())
        .min(snapshot.at().add_months(1200).unwrap_or(Day::MAX));
    let mut dates = Vec::new();
    let mut month = 1;
    while dates.last().copied().unwrap_or(snapshot.at()) < until {
        let day = snapshot.at().add_months(month).unwrap_or(until).min(until);
        dates.push(day);
        month += 1;
    }
    let program = schedule::program(book, &inferred, snapshot.at(), until);
    // Paths with no varying input are one outcome with a multiplicity, not
    // thousands of repeated evaluations. Sorted samples make this test exact.
    let multiplicity = if inferred
        .iter()
        .all(|s| s.samples.first() == s.samples.last())
    {
        paths
    } else {
        1
    };
    let groups = (paths > 1 && multiplicity == 1 && !cancel.load(Ordering::Relaxed))
        .then(|| {
            path_groups(
                schedule::draws(&inferred, snapshot.at(), until),
                &inferred,
                paths,
                spec.seed,
            )
        })
        .flatten();
    let path_count = groups
        .as_ref()
        .map_or(paths / multiplicity, |g| g.representatives.len() as u32);
    let representative = |path: usize| {
        groups
            .as_ref()
            .map_or(path as u32, |g| g.representatives[path])
    };
    let continuation = (path_count > 1).then(|| {
        Continuation::new(
            book,
            snapshot.at(),
            until,
            Projection::new(snapshot.at(), program.clone().map(|plan| plan.event)),
        )
    });
    let sampler = || {
        let mut continuation = continuation.clone();
        let mut scheduled = program.clone();
        let template = &program;
        let inferred = &inferred;
        let dates = &dates;
        move |path: u32| {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            scheduled.clone_from(template);
            let events = scheduled.by_ref().map(|plan| {
                let mut event = plan.event;
                if let Some((stream_index, ordinal)) = plan.draw {
                    let stream = &inferred[stream_index];
                    let random =
                        mix(spec.seed ^ mix(path as u64) ^ mix(stream_index as u64) ^ mix(ordinal));
                    event.quantity = Some(Quantity::new(
                        stream.samples[(random % stream.samples.len() as u64) as usize],
                        stream.unit,
                    ));
                }
                event
            });
            let read = |run: &Run| {
                let totals = dates
                    .iter()
                    .map(|&day| run.net_worth(book, day).ok())
                    .collect::<Option<Vec<_>>>();
                Some((totals, run.diagnostics.clone()))
            };
            if let Some(continuation) = &mut continuation {
                continuation.with_events(Projection::new(snapshot.at(), events), read)
            } else {
                read(&evaluate_events(
                    book,
                    until,
                    Projection::new(snapshot.at(), events),
                    true,
                ))
            }
        }
    };
    let mut samples: Vec<_> = (0..path_count).map(|_| None).collect();
    #[cfg(feature = "parallel")]
    {
        use rayon::prelude::*;
        // Bound state copies by work batches, not the number of paths. Four
        // batches per worker leave room for unequal financial workloads.
        let batch = samples
            .len()
            .div_ceil(rayon::current_num_threads() * 4)
            .max(1);
        samples
            .par_chunks_mut(batch)
            .enumerate()
            .for_each(|(index, output)| {
                let mut sample = sampler();
                for (offset, value) in output.iter_mut().enumerate() {
                    *value = sample(representative(index * batch + offset));
                }
            });
    }
    #[cfg(not(feature = "parallel"))]
    {
        let mut sample = sampler();
        for (path, value) in samples.iter_mut().enumerate() {
            *value = sample(representative(path));
        }
    }
    let mut completed = if groups.is_some() {
        Vec::with_capacity(samples.len())
    } else {
        Vec::new()
    };
    let mut diagnostics = Vec::new();
    let mut first = true;
    for sample in samples {
        let totals = sample.and_then(|(totals, messages)| {
            if first {
                diagnostics = messages;
                first = false;
            }
            if totals.is_none() && !diagnostics.iter().any(|d| d.code == Code::MissingPrice) {
                diagnostics.push(Diagnostic::error(
                    Code::MissingPrice,
                    Location::default(),
                    "forecast valuation is unavailable: a price is missing or arithmetic exceeds decimal capacity",
                ));
            }
            totals
        });
        if groups.is_some() || totals.is_some() {
            completed.push(totals);
        }
    }
    // Expand only the current summary column, in original path order. The
    // existing sort and SIMD moments therefore see precisely the same inputs.
    let outcomes = || {
        (0..groups.as_ref().map_or(completed.len(), |g| g.members.len())).filter_map(|path| {
            completed[groups.as_ref().map_or(path, |g| g.members[path])].as_ref()
        })
    };
    let completed_paths = outcomes().count();
    let mut bands = Vec::with_capacity(dates.len());
    let mut values = Vec::with_capacity(completed_paths);
    let mut floats = Vec::with_capacity(completed_paths);
    for (i, &day) in dates.iter().enumerate() {
        values.clear();
        values.extend(outcomes().map(|p| p[i]));
        values.sort_unstable();
        if values.is_empty() {
            break;
        }
        floats.clear();
        floats.extend(values.iter().filter_map(ToPrimitive::to_f64));
        let (mean, deviation) = moments(&floats);
        bands.push(Band {
            day,
            low: values[(values.len() - 1) / 10],
            median: values[(values.len() - 1) / 2],
            high: values[(values.len() - 1) * 9 / 10],
            mean,
            deviation,
        });
    }
    Forecast {
        revision: snapshot.revision().to_owned(),
        unit: book.text(book.base).into(),
        paths: completed_paths as u32 * multiplicity,
        bands,
        diagnostics,
        cancelled: cancel.load(Ordering::Relaxed),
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
                .map(|p| p.event)
                .collect();
            let dues: Vec<_> = events
                .iter()
                .map(|e| {
                    assert!(matches!(e.action,Action::Installment(id)if book.stream(id).contract==e.from));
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
            .map(|p| p.event)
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
                .map(|p| p.event.day.to_string())
                .collect::<Vec<_>>(),
            vec!["2026-02-01", "2026-03-01"]
        );
        assert!(
            program
                .iter()
                .all(|p|matches!(p.event.action,Action::Installment(id)if book.stream(id).contract==p.event.from))
        );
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
            .map(|p| p.event)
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

#[cfg(test)]
mod grouping_tests {
    use super::*;

    fn fixture(amounts: &[&str], draws: usize) -> (Vec<Planned>, Vec<Stream>) {
        let event = Event::at(
            Day::EPOCH,
            Sym(1),
            Action::Transfer,
            Location::default(),
            Anchor([7; 16]),
        );
        let stream = Stream {
            anchor: event.anchor,
            from: event.from,
            to: Sym(2),
            unit: Sym(3),
            interval: 1,
            median: amounts[0].parse().unwrap(),
            samples: amounts.iter().map(|s| s.parse().unwrap()).collect(),
            last: Day::EPOCH,
        };
        (
            (0..draws)
                .map(|ordinal| Planned {
                    event: event.clone(),
                    draw: Some((0, ordinal as u64)),
                })
                .collect(),
            vec![stream],
        )
    }

    #[test]
    fn equal_numeric_amounts_with_distinct_scales_keep_distinct_programs() {
        let (program, streams) = fixture(&["1", "1.00", "1.0"], 1);
        let groups = path_groups(
            program.iter().filter_map(|plan| plan.draw),
            &streams,
            4096,
            19,
        )
        .unwrap();
        assert_eq!(groups.representatives.len(), 3);
        assert!(groups.representatives.windows(2).all(|p| p[0] < p[1]));
        for (path, &group) in groups.members.iter().enumerate() {
            let amount = |path| {
                let index = mix(19 ^ mix(path) ^ mix(0) ^ mix(0)) % 3;
                streams[0].samples[index as usize].serialize()
            };
            assert_eq!(
                amount(path as u64),
                amount(groups.representatives[group] as u64)
            );
        }
    }

    #[test]
    fn support_bound_falls_back_before_large_or_overflowing_products() {
        let (program, streams) = fixture(&["1", "2", "4"], 8);
        assert!(
            path_groups(
                program.iter().filter_map(|plan| plan.draw),
                &streams,
                4096,
                19
            )
            .is_none()
        );
        let (program, streams) = fixture(&["1", "2", "4"], 100);
        assert!(
            path_groups(
                program.iter().filter_map(|plan| plan.draw),
                &streams,
                4096,
                19
            )
            .is_none()
        );
        let (program, streams) = fixture(&["1", "2", "4"], 2);
        assert_eq!(
            path_groups(
                program.iter().filter_map(|plan| plan.draw),
                &streams,
                4096,
                19
            )
            .unwrap()
            .representatives
            .len(),
            9
        );
    }
}
