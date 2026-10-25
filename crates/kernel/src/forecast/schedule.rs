//! A replayable merge of finite contract calendars and learned intervals.
//! Retain one cursor per stream; construct events only when they are consumed.
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};

#[derive(Clone)]
enum Cursor<I> {
    Contract { stream: StreamId, days: I },
    Inferred { stream: usize, ordinal: u64 },
}

type LandingOrder = (Day, u8, u32, u32, usize);

fn installment_anchor(contract: Anchor, standing: bool, day: Day) -> Anchor {
    let mut message = [0_u8; 28];
    message[..16].copy_from_slice(&contract.0);
    let mut len = 16;
    if standing {
        message[len..len + 8].copy_from_slice(b"standing");
        len += 8;
    }
    message[len..len + 4].copy_from_slice(&day.0.to_le_bytes());
    let digest = blake3::hash(&message[..len + 4]);
    let mut anchor = Anchor::default();
    anchor.0.copy_from_slice(&digest.as_bytes()[..16]);
    anchor
}

struct Schedule<'a, I> {
    book: &'a Book,
    inferred: &'a [Stream],
    until: Day,
    cursors: Vec<Cursor<I>>,
    coming: BinaryHeap<Reverse<LandingOrder>>,
    kept: Vec<(StreamId, Day)>,
}

impl<I: Clone> Clone for Schedule<'_, I> {
    fn clone(&self) -> Self {
        Self {
            book: self.book,
            inferred: self.inferred,
            until: self.until,
            cursors: self.cursors.clone(),
            coming: self.coming.clone(),
            kept: self.kept.clone(),
        }
    }
    fn clone_from(&mut self, source: &Self) {
        self.book = source.book;
        self.inferred = source.inferred;
        self.until = source.until;
        self.cursors.clone_from(&source.cursors);
        self.coming.clone_from(&source.coming);
        self.kept.clone_from(&source.kept);
    }
}

fn next_inferred(stream: &Stream, after: Day, until: Day) -> Option<Day> {
    let elapsed = (i64::from(after.0) - i64::from(stream.last.0)).max(0);
    let interval = i64::from(stream.interval);
    stream
        .last
        .add_days((elapsed / interval + 1) * interval)
        .filter(|day| *day <= until)
}

/// Sampling support needs only draw identities, never materialized events.
pub(super) fn draws(
    streams: &[Stream],
    after: Day,
    until: Day,
) -> impl Iterator<Item = (usize, u64)> + Clone + '_ {
    streams.iter().enumerate().flat_map(move |(index, stream)| {
        let count = next_inferred(stream, after, until).map_or(0, |first| {
            (i64::from(until.0) - i64::from(first.0)) as u64 / u64::from(stream.interval) + 1
        });
        (0..count).map(move |ordinal| (index, ordinal))
    })
}

pub(super) fn program<'a>(
    book: &'a Book,
    inferred: &'a [Stream],
    after: Day,
    until: Day,
) -> impl Iterator<Item = Planned> + Clone + 'a {
    let mut kept: Vec<_> = book
        .events
        .iter()
        .filter(|event| event.action == Action::Keep)
        .filter_map(|event| {
            let contract = book.promises.get(event.from)?;
            match book.keeps(contract, event.day) {
                Keeps::Occurrence { stream, due } => Some((stream, due)),
                _ => None,
            }
        })
        .collect();
    kept.sort_unstable();
    kept.dedup();
    let first = after.add_days(1).unwrap_or(after);
    let cursors = book
        .promises
        .iter()
        .flat_map(|contract| book.promises.streams(contract))
        .map(|(stream, terms)| Cursor::Contract {
            stream,
            days: book.occurrence_days(terms, first, until),
        })
        .chain(
            inferred
                .iter()
                .enumerate()
                .map(|(stream, _)| Cursor::Inferred { stream, ordinal: 0 }),
        )
        .collect();
    let mut schedule = Schedule {
        book,
        inferred,
        until,
        cursors,
        coming: BinaryHeap::new(),
        kept,
    };
    schedule.coming.reserve(schedule.cursors.len());
    for index in 0..schedule.cursors.len() {
        schedule.advance(index, after);
    }
    schedule
}

impl<I: Iterator<Item = Day>> Schedule<'_, I> {
    fn advance(&mut self, index: usize, after: Day) {
        let (day, action, from, location) = match &mut self.cursors[index] {
            Cursor::Contract { stream, days } => {
                let contract = self.book.stream_contract(self.book.stream(*stream));
                (
                    days.find(|&day| self.kept.binary_search(&(*stream, day)).is_err()),
                    Action::Installment(*stream),
                    contract.name,
                    contract.location,
                )
            }
            Cursor::Inferred { stream, .. } => (
                next_inferred(&self.inferred[*stream], after, self.until),
                Action::Transfer,
                self.inferred[*stream].from,
                Location::default(),
            ),
        };
        if let Some(day) = day {
            let phase = crate::ledger::event_phase(action, Mode::Planned, from);
            self.coming.push(Reverse((
                day,
                phase,
                location.file,
                location.span.start,
                index,
            )));
        }
    }
}

impl<I: Iterator<Item = Day>> Iterator for Schedule<'_, I> {
    type Item = Planned;

    fn next(&mut self) -> Option<Self::Item> {
        let Reverse((day, _, _, _, index)) = self.coming.pop()?;
        let (mut event, draw, cause) = match &mut self.cursors[index] {
            Cursor::Contract { stream, .. } => {
                let terms = self.book.stream(*stream);
                let contract = self.book.stream_contract(terms);
                let anchor = installment_anchor(
                    contract.anchor,
                    matches!(terms.kind, StreamKind::Standing(_)),
                    day,
                );
                (
                    Event::at(
                        day,
                        contract.name,
                        Action::Installment(*stream),
                        contract.location,
                        anchor,
                    ),
                    None,
                    contract.anchor,
                )
            }
            Cursor::Inferred { stream, ordinal } => {
                let terms = &self.inferred[*stream];
                let mut event = Event::at(
                    day,
                    terms.from,
                    Action::Transfer,
                    Location::default(),
                    terms.anchor,
                );
                event.to = terms.to;
                event.quantity = Some(Quantity::new(terms.median, terms.unit));
                let draw = Some((*stream, *ordinal));
                *ordinal += 1;
                (event, draw, terms.anchor)
            }
        };
        event.mode = Mode::Planned;
        event.cause = Some(cause);
        self.advance(index, day);
        Some(Planned { event, draw })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_message_hash_matches_incremental_oracle() {
        let days = [
            Day(i32::MIN),
            Day(-1),
            "0001-01-01".parse().unwrap(),
            "2026-02-28".parse().unwrap(),
            "9999-12-31".parse().unwrap(),
            Day(i32::MAX),
        ];
        let contracts = [Anchor::default(), Anchor([0xa5; 16]), Anchor([0xff; 16])];
        for contract in contracts {
            for standing in [false, true] {
                for day in days {
                    let mut old = blake3::Hasher::new();
                    old.update(&contract.0);
                    if standing {
                        old.update(b"standing");
                    }
                    old.update(&day.0.to_le_bytes());
                    let mut expected = Anchor::default();
                    expected.0.copy_from_slice(&old.finalize().as_bytes()[..16]);
                    assert_eq!(installment_anchor(contract, standing, day), expected);
                }
            }
        }
    }

    fn eager(book: &Book, streams: &[Stream], after: Day, until: Day) -> Vec<Planned> {
        let mut plans = contract_program(book, after, until);
        for (index, stream) in streams.iter().enumerate() {
            let mut day = stream.last;
            let mut ordinal = 0;
            while let Some(next) = day
                .add_days(i64::from(stream.interval))
                .filter(|d| *d <= until)
            {
                day = next;
                if day <= after {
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
                plans.push(Planned {
                    event,
                    draw: Some((index, ordinal)),
                });
                ordinal += 1;
            }
        }
        plans.sort_by_key(|plan| crate::ledger::event_order(&plan.event));
        plans
    }

    #[test]
    fn lazy_calendars_match_the_eager_program_and_complete_fold() {
        let fixtures = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let after = "2025-12-31".parse().unwrap();
        let until = "2026-06-30".parse().unwrap();
        for folder in ["loan-reference", "contracts"] {
            for entry in std::fs::read_dir(fixtures.join(folder)).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_none_or(|e| e != "ax") {
                    continue;
                }
                let book = crate::compile(vec![Source::new(
                    "book.ax",
                    std::fs::read_to_string(&path).unwrap(),
                )]);
                let expected: Vec<_> = eager(&book, &[], after, until)
                    .into_iter()
                    .map(|plan| plan.event)
                    .collect();
                let actual = program(&book, &[], after, until).map(|plan| plan.event);
                assert_eq!(
                    format!("{:#?}", actual.clone().collect::<Vec<_>>()),
                    format!("{expected:#?}"),
                    "{}",
                    path.display()
                );
                let eager = evaluate_events(&book, until, &expected, true);
                let lazy =
                    evaluate_events(&book, until, Projection::new(after, actual.clone()), true);
                let observed = crate::ledger::continuation_tests::observable;
                assert_eq!(observed(&lazy), observed(&eager), "{}", path.display());
                let mut branch = Continuation::new(&book, after, until, &[]);
                for _ in 0..2 {
                    assert_eq!(
                        branch.with_events(Projection::new(after, actual.clone()), observed),
                        observed(&eager),
                        "{}",
                        path.display()
                    );
                }
            }
        }
    }

    #[test]
    fn learned_draws_keep_ordinals_and_clones_resume_exactly() {
        let after = "2026-01-17".parse().unwrap();
        let until = "2026-03-31".parse().unwrap();
        let book = crate::compile(vec![Source::new("book.ax", "base USD\n")]);
        let streams: Vec<_> = [1, 7, 14, 30]
            .into_iter()
            .enumerate()
            .map(|(index, interval)| Stream {
                anchor: Anchor([index as u8; 16]),
                from: Sym(1),
                to: Sym(2),
                unit: book.base,
                interval,
                median: Money::ONE,
                samples: vec![Money::ONE],
                last: "2025-12-31".parse().unwrap(),
            })
            .collect();
        let expected = eager(&book, &streams, after, until);
        let mut actual = program(&book, &streams, after, until);
        for expected in expected {
            let next = actual.next().unwrap();
            assert_eq!(next.draw, expected.draw);
            assert_eq!(format!("{:?}", next.event), format!("{:?}", expected.event));
        }
        assert!(actual.next().is_none());
        let mut actual = program(&book, &streams, after, until);
        actual.nth(12).unwrap();
        let remaining = actual
            .clone()
            .map(|plan| (plan.event.day, plan.draw))
            .collect::<Vec<_>>();
        assert_eq!(
            remaining,
            actual
                .map(|plan| (plan.event.day, plan.draw))
                .collect::<Vec<_>>()
        );
        let mut actual: Vec<_> = program(&book, &streams, after, until)
            .filter_map(|p| p.draw)
            .collect();
        actual.sort_unstable();
        assert_eq!(actual, draws(&streams, after, until).collect::<Vec<_>>());
    }

    #[test]
    fn the_first_projected_occurrence_establishes_monthly_closings() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            "base USD\nentity vendor\naccount checking\nlaw reporting\n  each month\n  count 1 USD as months\ncontract rent with vendor\n  10 USD monthly on 15 from checking\n  from 2026-01-01\n",
        )]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let after = "2025-12-31".parse().unwrap();
        let until = "2026-03-31".parse().unwrap();
        let expected: Vec<_> = eager(&book, &[], after, until)
            .into_iter()
            .map(|p| p.event)
            .collect();
        let eager = evaluate_events(&book, until, &expected, true);
        assert_eq!(
            eager
                .effects
                .iter()
                .map(|e| e.quantity.value)
                .sum::<Money>(),
            Money::from(3)
        );
        let projection =
            || Projection::new(after, program(&book, &[], after, until).map(|p| p.event));
        let observed = crate::ledger::continuation_tests::observable;
        assert_eq!(
            observed(&evaluate_events(&book, until, projection(), true)),
            observed(&eager)
        );
        let mut branch = Continuation::new(&book, after, until, projection());
        for _ in 0..2 {
            assert_eq!(branch.with_events(projection(), observed), observed(&eager));
        }
    }
}
