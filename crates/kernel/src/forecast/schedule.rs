//! A replayable merge of finite contract calendars.
//! Retain one cursor per stream; construct events only when they are consumed.
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};

#[derive(Clone)]
struct Cursor<I> {
    stream: StreamId,
    days: I,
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
    message[len..len + 4].copy_from_slice(&day.epoch_days().to_le_bytes());
    let digest = blake3::hash(&message[..len + 4]);
    let mut anchor = Anchor::default();
    anchor.0.copy_from_slice(&digest.as_bytes()[..16]);
    anchor
}

struct Schedule<'a, I> {
    book: &'a Book,
    cursors: Vec<Cursor<I>>,
    coming: BinaryHeap<Reverse<LandingOrder>>,
    kept: Vec<(StreamId, Day)>,
}

impl<I: Clone> Clone for Schedule<'_, I> {
    fn clone(&self) -> Self {
        Self {
            book: self.book,
            cursors: self.cursors.clone(),
            coming: self.coming.clone(),
            kept: self.kept.clone(),
        }
    }
    fn clone_from(&mut self, source: &Self) {
        self.book = source.book;
        self.cursors.clone_from(&source.cursors);
        self.coming.clone_from(&source.coming);
        self.kept.clone_from(&source.kept);
    }
}

pub(super) fn program<'a>(
    book: &'a Book,
    after: Day,
    until: Day,
    scope: crate::ownership::Scope<'_>,
) -> impl Iterator<Item = Event> + Clone + 'a {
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
        .filter(|(_, terms)| scope.owns(book.owner(terms.header.holding)))
        .map(|(stream, terms)| Cursor {
            stream,
            days: book.occurrence_days(terms, first, until),
        })
        .collect();
    let mut schedule = Schedule {
        book,
        cursors,
        coming: BinaryHeap::new(),
        kept,
    };
    schedule.coming.reserve(schedule.cursors.len());
    for index in 0..schedule.cursors.len() {
        schedule.advance(index);
    }
    schedule
}

impl<I: Iterator<Item = Day>> Schedule<'_, I> {
    fn advance(&mut self, index: usize) {
        let Cursor { stream, days } = &mut self.cursors[index];
        let contract = self.book.stream_contract(self.book.stream(*stream));
        let day = days.find(|&day| self.kept.binary_search(&(*stream, day)).is_err());
        if let Some(day) = day {
            let phase = crate::ledger::event_phase(
                Action::Installment(*stream),
                Mode::Planned,
                contract.name,
            );
            self.coming.push(Reverse((
                day,
                phase,
                contract.location.file,
                contract.location.span.start,
                index,
            )));
        }
    }
}

impl<I: Iterator<Item = Day>> Iterator for Schedule<'_, I> {
    type Item = Event;
    fn next(&mut self) -> Option<Self::Item> {
        let Reverse((day, _, _, _, index)) = self.coming.pop()?;
        let terms = self.book.stream(self.cursors[index].stream);
        let contract = self.book.stream_contract(terms);
        let anchor = installment_anchor(
            contract.anchor,
            matches!(terms.kind, StreamKind::Standing(_)),
            day,
        );
        let mut event = Event::at(
            day,
            contract.name,
            Action::Installment(self.cursors[index].stream),
            contract.location,
            anchor,
        );
        event.mode = Mode::Planned;
        event.cause = Some(contract.anchor);
        self.advance(index);
        Some(event)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ledger::{Continuation, Projection, evaluate_events};
    #[test]
    fn fixed_message_hash_matches_incremental_oracle() {
        // These raw integers are no longer inhabitants of the checked Day type.
        for invalid in [
            i32::MIN,
            Day::MIN.epoch_days() - 1,
            Day::MAX.epoch_days() + 1,
            i32::MAX,
        ] {
            assert!(Day::from_epoch_days(invalid).is_none());
        }
        let days = [
            Day::MIN,
            Day::MIN.add_days(1).unwrap(),
            Day::EPOCH.add_days(-1).unwrap(),
            Day::EPOCH,
            Day::EPOCH.add_days(1).unwrap(),
            "0001-01-01".parse().unwrap(),
            "2026-02-28".parse().unwrap(),
            "9999-12-31".parse().unwrap(),
            Day::MAX.add_days(-1).unwrap(),
            Day::MAX,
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
                    old.update(&day.epoch_days().to_le_bytes());
                    let mut expected = Anchor::default();
                    expected.0.copy_from_slice(&old.finalize().as_bytes()[..16]);
                    assert_eq!(installment_anchor(contract, standing, day), expected);
                }
            }
        }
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
                let mut expected = contract_program(&book, after, until);
                expected.sort_by_key(crate::ledger::event_order);
                let actual = program(
                    &book,
                    after,
                    until,
                    crate::ownership::Scope {
                        book: &book,
                        owner: None,
                    },
                );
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
    fn the_first_projected_occurrence_establishes_monthly_closings() {
        let book = crate::compile(vec![Source::new(
            "book.ax",
            "base USD\nentity vendor\naccount checking\nlaw reporting\n  each month\n  count 1 USD as months\ncontract rent with vendor\n  10 USD monthly on 15 from checking\n  from 2026-01-01\n",
        )]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let after = "2025-12-31".parse().unwrap();
        let until = "2026-03-31".parse().unwrap();
        let mut expected = contract_program(&book, after, until);
        expected.sort_by_key(crate::ledger::event_order);
        let eager = evaluate_events(&book, until, &expected, true);
        assert_eq!(
            eager
                .effects
                .iter()
                .map(|e| e.quantity.value)
                .sum::<Money>(),
            Money::from(3)
        );
        let projection = || {
            Projection::new(
                after,
                program(
                    &book,
                    after,
                    until,
                    crate::ownership::Scope {
                        book: &book,
                        owner: None,
                    },
                ),
            )
        };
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
