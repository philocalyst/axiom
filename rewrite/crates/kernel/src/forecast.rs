//! Forecasting is additional events evaluated by the same ledger. Randomness
//! chooses exact historical amounts; it never changes decimal arithmetic.
use crate::{
    ledger::{Continuation, Run, evaluate_events},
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
        if p.cause.is_some()
            || book.promises.iter().any(|plan| {
                plan.holding == p.from && plan.party == p.to
                    || plan.holding == p.to && plan.party == p.from
            })
        {
            continue;
        }
        groups
            .entry((p.from, p.to, p.quantity.unit))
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
struct Planned {
    event: Event,
    draw: Option<(usize, u64)>,
}
pub fn forecast(snapshot: &Snapshot, spec: &Spec, cancel: &AtomicBool) -> Forecast {
    let scenario;
    let book = if spec.scenarios.is_empty() {
        &snapshot.book
    } else {
        let mut sources = snapshot.book.sources.clone();
        sources.retain(|s| !spec.scenarios.iter().any(|overlay| overlay.path == s.path));
        sources.extend(spec.scenarios.clone());
        scenario = crate::compile(sources);
        &scenario
    };
    let observed;
    let inferred = if spec.infer {
        let run = if spec.scenarios.is_empty() {
            snapshot.run()
        } else {
            observed = crate::evaluate(book, snapshot.at);
            &observed
        };
        streams(book, run)
    } else {
        Vec::new()
    };
    let paths = spec.paths.clamp(1, 4096);
    let until = spec
        .until
        .max(snapshot.at)
        .min(snapshot.at.add_months(1200).unwrap_or(Day::MAX));
    let mut dates = Vec::new();
    let mut month = 1;
    while dates.last().copied().unwrap_or(snapshot.at) < until {
        let day = snapshot.at.add_months(month).unwrap_or(until).min(until);
        dates.push(day);
        month += 1;
    }
    // Terms, dates and explicit occurrences are identical in every path. Lower
    // them once, before the stochastic part of the program.
    let kept: std::collections::BTreeSet<_> = book
        .events
        .iter()
        .filter(|e| e.action == Action::Keep)
        .map(|e| (e.from, e.day))
        .collect();
    let mut program = Vec::new();
    for p in &book.promises {
        for day in book.scheduled_days(p, snapshot.at.add_days(1).unwrap_or(snapshot.at), until) {
            if kept.contains(&(p.name, day)) {
                continue;
            }
            let mut h = blake3::Hasher::new();
            h.update(&p.anchor.0);
            h.update(&day.0.to_le_bytes());
            let mut bytes = [0; 16];
            bytes.copy_from_slice(&h.finalize().as_bytes()[..16]);
            let mut e = Event::at(day, p.name, Action::Keep, p.location, Anchor(bytes));
            e.mode = Mode::Planned;
            e.cause = Some(p.anchor);
            program.push(Planned {
                event: e,
                draw: None,
            });
        }
    }

    for (stream_index, stream) in inferred.iter().enumerate() {
        let mut day = stream.last;
        let mut ordinal = 0;
        while let Some(next) = day.add_days(stream.interval as i64).filter(|d| *d <= until) {
            day = next;
            if day <= snapshot.at {
                continue;
            }
            let mut event = Event::at(
                day,
                stream.from,
                Action::Transfer,
                Location::default(),
                stream.anchor,
            );
            event.to = stream.to;
            event.quantity = Some(Quantity::new(stream.median, stream.unit));
            event.mode = Mode::Planned;
            event.cause = Some(stream.anchor);
            program.push(Planned {
                event,
                draw: Some((stream_index, ordinal)),
            });
            ordinal += 1;
        }
    }
    program.sort_by_key(|plan| crate::ledger::event_order(&plan.event));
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
    let path_count = paths / multiplicity;
    let continuation = (path_count > 1).then(|| {
        let additional: Vec<_> = program.iter().map(|plan| plan.event.clone()).collect();
        Continuation::new(book, snapshot.at, until, &additional)
    });
    let sample = |continuation: &mut Option<Continuation<'_>>, path: u32| {
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        let events: Vec<_> = program
            .iter()
            .map(|plan| {
                let mut event = plan.event.clone();
                if let Some((stream_index, ordinal)) = plan.draw {
                    let stream = &inferred[stream_index];
                    let random =
                        mix(spec.seed ^ mix(path as u64) ^ mix(stream_index as u64) ^ mix(ordinal));
                    event.quantity = Some(Quantity::new(
                        stream.samples[random as usize % stream.samples.len()],
                        stream.unit,
                    ));
                }
                event
            })
            .collect();
        let read = |run: &Run| {
            let totals = dates
                .iter()
                .map(|&day| {
                    run.positions.iter().try_fold(Money::ZERO, |sum, p| {
                        sum.checked_add(run.convert(
                            Quantity::new(run.balance(p.key.account, p.key.unit, day), p.key.unit),
                            book.base,
                            day,
                        )?)
                    })
                })
                .collect::<Option<Vec<_>>>();
            Some((totals, run.diagnostics.clone()))
        };
        if let Some(continuation) = continuation {
            continuation.with_events(&events, read)
        } else {
            read(&evaluate_events(book, until, &events, true))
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
                let mut branch = continuation.clone();
                for (offset, value) in output.iter_mut().enumerate() {
                    *value = sample(&mut branch, (index * batch + offset) as u32);
                }
            });
    }
    #[cfg(not(feature = "parallel"))]
    {
        let mut branch = continuation;
        for (path, value) in samples.iter_mut().enumerate() {
            *value = sample(&mut branch, path as u32);
        }
    }
    let mut completed = Vec::new();
    let mut diagnostics = Vec::new();
    for (index, sample) in samples.into_iter().flatten().enumerate() {
        if index == 0 {
            diagnostics = sample.1;
        }
        if let Some(totals) = sample.0 {
            completed.push(totals);
        } else if !diagnostics.iter().any(|d| d.code == Code::MissingPrice) {
            diagnostics.push(Diagnostic::error(
                Code::MissingPrice,
                Location::default(),
                "forecast valuation is unavailable: a price is missing or arithmetic exceeds decimal capacity",
            ));
        }
    }
    let mut bands = Vec::with_capacity(dates.len());
    let mut values = Vec::with_capacity(completed.len());
    let mut floats = Vec::with_capacity(completed.len());
    for (i, &day) in dates.iter().enumerate() {
        values.clear();
        values.extend(completed.iter().map(|p| p[i]));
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
        revision: snapshot.revision.clone(),
        unit: book.text(book.base).into(),
        paths: completed.len() as u32 * multiplicity,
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
