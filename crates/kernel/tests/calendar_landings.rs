use axiom_kernel::{
    forecast::{Spec, forecast},
    query::{Query, View},
    *,
};
use std::sync::atomic::AtomicBool;

fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn days(cadence: Cadence, on: &[Landing], anchor: &str, from: &str, until: &str) -> Vec<String> {
    calendar_days(cadence, on, day(anchor), day(from), day(until))
        .map(|day| day.to_string())
        .collect()
}
fn snapshot(source: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("calendar.ax", source)], day(at))
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn project(s: &Snapshot, until: &str) -> axiom_kernel::forecast::Forecast {
    forecast(
        s,
        &Spec {
            until: day(until),
            paths: 1,
            infer: false,
            ..Default::default()
        },
        &AtomicBool::new(false),
    )
}

#[test]
fn cadence_bases_land_once_in_the_named_month_year_or_week() {
    assert_eq!(
        days(
            Cadence::Days(7),
            &[Landing::Day(15)],
            "2026-01-01",
            "2026-01-01",
            "2026-02-20"
        ),
        ["2026-01-15", "2026-02-15"]
    );
    assert_eq!(
        days(
            Cadence::Months(1),
            &[Landing::Annual { month: 4, day: 15 }],
            "2026-01-01",
            "2026-01-01",
            "2026-12-31"
        ),
        ["2026-04-15"]
    );
    let mondays = [
        "2026-01-05",
        "2026-01-12",
        "2026-01-19",
        "2026-01-26",
        "2026-02-02",
        "2026-02-09",
        "2026-02-16",
    ];
    for step in [1, 3, 7] {
        assert_eq!(
            days(
                Cadence::Days(step),
                &[Landing::Weekday(0)],
                "2026-01-01",
                "2026-01-01",
                "2026-02-20"
            ),
            mondays
        );
    }
    assert_eq!(
        days(
            Cadence::Months(1),
            &[],
            "2026-01-20",
            "2026-01-01",
            "2026-03-31"
        ),
        ["2026-01-20", "2026-02-20", "2026-03-20"]
    );
    assert_eq!(
        days(
            Cadence::Months(1),
            &[],
            "2026-01-31",
            "2026-01-31",
            "2026-03-31"
        ),
        ["2026-01-31", "2026-02-28", "2026-03-31"]
    );
}

#[test]
fn overlapping_landing_preimages_merge_into_sorted_unique_due_days() {
    assert_eq!(
        days(
            Cadence::Days(1),
            &[Landing::Day(30), Landing::Day(31)],
            "2026-01-01",
            "2026-01-01",
            "2026-03-31"
        ),
        [
            "2026-01-30",
            "2026-01-31",
            "2026-02-28",
            "2026-03-30",
            "2026-03-31"
        ]
    );
    assert_eq!(
        days(
            Cadence::Months(1),
            &[Landing::Day(15), Landing::Weekday(0)],
            "2026-01-01",
            "2026-01-01",
            "2026-03-31"
        ),
        [
            "2026-01-05",
            "2026-01-15",
            "2026-02-02",
            "2026-02-15",
            "2026-03-02",
            "2026-03-15"
        ]
    );
    assert_eq!(
        days(
            Cadence::Days(1),
            &[
                Landing::Weekday(1),
                Landing::Weekday(0),
                Landing::Weekday(0)
            ],
            "2026-01-01",
            "2026-01-01",
            "2026-01-20"
        ),
        [
            "2026-01-05",
            "2026-01-06",
            "2026-01-12",
            "2026-01-13",
            "2026-01-19",
            "2026-01-20"
        ]
    );
}

#[test]
fn sparse_bases_keep_the_original_anchor_and_can_land_before_their_base() {
    assert_eq!(
        days(
            Cadence::Days(400),
            &[Landing::Weekday(0)],
            "2026-01-01",
            "2026-01-01",
            "2027-03-01"
        ),
        ["2026-01-05", "2027-02-08"]
    );
    assert_eq!(
        days(
            Cadence::Months(18),
            &[Landing::Annual { month: 4, day: 15 }],
            "2026-01-20",
            "2026-01-01",
            "2029-04-20"
        ),
        ["2026-04-15", "2027-04-15", "2029-04-15"]
    );
    // July2027 is the sole formal base whose annual landing is in this April slice.
    assert_eq!(
        days(
            Cadence::Months(18),
            &[Landing::Annual { month: 4, day: 15 }],
            "2026-01-20",
            "2027-04-01",
            "2027-04-20"
        ),
        ["2027-04-15"]
    );
}

#[test]
fn slicing_a_calendar_preserves_its_due_identity() {
    for (cadence, on) in [
        (Cadence::Days(7), vec![Landing::Day(15)]),
        (Cadence::Days(3), vec![Landing::Weekday(0)]),
        (Cadence::Months(1), vec![Landing::Day(31)]),
        (
            Cadence::Months(18),
            vec![Landing::Annual { month: 4, day: 15 }],
        ),
        (
            Cadence::Months(1),
            vec![Landing::Day(15), Landing::Weekday(0)],
        ),
    ] {
        let anchor = day("2026-01-20");
        let all: Vec<_> = calendar_days(cadence, &on, anchor, anchor, day("2029-12-31")).collect();
        for (first, last) in [
            ("2026-02-16", "2026-04-15"),
            ("2027-04-15", "2027-04-15"),
            ("2027-04-16", "2029-04-14"),
            ("2026-01-01", "2026-01-19"),
        ] {
            let from = day(first);
            let until = day(last);
            let expected: Vec<_> = all
                .iter()
                .copied()
                .filter(|day| from <= *day && *day <= until)
                .collect();
            let actual: Vec<_> = calendar_days(cadence, &on, anchor, from, until).collect();
            assert_eq!(actual, expected, "{cadence:?} {on:?} {first}..{last}");
        }
    }
}

#[test]
fn supported_calendar_extremes_seek_without_scanning_duplicate_ticks() {
    let annual = [Landing::Annual { month: 4, day: 15 }];
    let actual: Vec<_> = calendar_days(
        Cadence::Days(1),
        &annual,
        Day::MIN,
        day("9999-01-01"),
        Day::MAX,
    )
    .collect();
    assert_eq!(actual, [day("9999-04-15")]);
    let mondays = [Landing::Weekday(0)];
    assert_eq!(
        calendar_days(Cadence::Days(1), &mondays, Day::MIN, Day::MIN, Day::MIN).collect::<Vec<_>>(),
        [Day::MIN]
    );
    for on in [
        vec![],
        vec![Landing::Day(0)],
        vec![Landing::Annual { month: 12, day: 31 }],
        vec![Landing::Weekday(4)],
    ] {
        let mut dates = calendar_days(Cadence::Days(1), &on, Day::MAX, Day::MAX, Day::MAX);
        assert_eq!(dates.next(), Some(Day::MAX));
        assert_eq!(dates.next(), None);
        assert_eq!(dates.next(), None);
    }
    for cadence in [Cadence::Days(u32::MAX), Cadence::Months(u32::MAX)] {
        assert!(
            calendar_days(cadence, &[], Day::MIN, day("9999-01-01"), Day::MAX)
                .next()
                .is_none()
        );
    }
}

#[test]
fn the_retained_four_stream_control_matches_actual_reference_money_and_dates() {
    let source = include_str!("fixtures/calendar-coarse.ax");
    let s = snapshot(source, "2026-01-01");
    clean(&s);
    let f = project(&s, "2026-02-20");
    assert!(
        !f.diagnostics.iter().any(|d| d.severity == Severity::Error),
        "{:?}",
        f.diagnostics
    );
    assert_eq!(f.bands.last().unwrap().committed, Money::from(19840));
    let book = s.book();
    let next: Vec<_> = book
        .promises()
        .iter()
        .map(|contract| {
            let (_, stream) = book.promises().streams(contract).next().unwrap();
            (
                book.text(contract.name),
                book.occurrence_days(stream, day("2026-02-21"), Day::MAX)
                    .next()
                    .unwrap(),
            )
        })
        .collect();
    assert_eq!(
        next,
        [
            ("a", day("2026-03-15")),
            ("b", day("2026-04-15")),
            ("c", day("2026-02-23")),
            ("d", day("2026-02-23"))
        ]
    );
}

#[test]
fn written_keeps_and_cold_prepared_forecasts_share_unique_stream_due_days() {
    let source = "use std\nbase USD\nentity vendor\naccount checking : bank\nopening 2026-01-01\n  checking 1000 USD\ncontract plan with vendor\n  10 USD weekly on 15 from checking\n  from 2026-01-01\n2026-01-15 plan\n2026-02-16 plan\n";
    let live = snapshot(source, "2026-02-20");
    clean(&live);
    let due: Vec<_> = live.run().kept.iter().map(|kept| kept.due).collect();
    assert_eq!(due, [day("2026-01-15"), day("2026-02-15")]);
    assert_eq!(
        live.run().balance(
            live.book().names().get("checking").unwrap(),
            live.book().base(),
            live.at()
        ),
        Money::from(980)
    );
    let cold = snapshot(source, "2026-01-01");
    clean(&cold);
    let prepared = snapshot(source, "2026-01-01");
    prepared.query(&Query {
        view: View::Available,
        ..Default::default()
    });
    let first = project(&cold, "2026-03-31");
    let retained = project(&prepared, "2026-03-31");
    assert_eq!(first.bands.last().unwrap().committed, Money::from(970));
    assert_eq!(
        serde_json::to_value(first).unwrap(),
        serde_json::to_value(retained).unwrap()
    );
}

#[test]
fn contract_effective_support_applies_to_due_days_instead_of_formal_bases() {
    let base = "use std\nbase USD\nentity vendor\naccount checking : bank\nopening 2026-01-01\n  checking 1000 USD\n";
    let active = snapshot(
        &format!(
            "{base}contract plan with vendor\n  10 USD weekly on 15 from checking\n  from 2026-01-01\n2026-02-01 plan now active false until 2026-02-10\n"
        ),
        "2026-01-01",
    );
    clean(&active);
    // February cadence bases can be inactive while their February15 due day is active.
    assert_eq!(
        project(&active, "2026-03-31")
            .bands
            .last()
            .unwrap()
            .committed,
        Money::from(970)
    );
    let bounded = snapshot(
        &format!(
            "{base}contract plan with vendor\n  10 USD weekly on 15 from checking\n  from 2026-01-20\n  until 2026-02-10\n"
        ),
        "2026-01-01",
    );
    clean(&bounded);
    assert_eq!(
        project(&bounded, "2026-03-31")
            .bands
            .last()
            .unwrap()
            .committed,
        Money::from(1000)
    );
}

#[test]
fn zero_and_extreme_cadences_keep_their_defined_support() {
    for on in [vec![], vec![Landing::Day(31)], vec![Landing::Weekday(0)]] {
        assert!(
            calendar_days(Cadence::Days(0), &on, Day::MIN, Day::MIN, Day::MAX)
                .next()
                .is_none()
        );
        for cadence in [Cadence::Days(u32::MAX), Cadence::Months(u32::MAX)] {
            let dates: Vec<_> = calendar_days(cadence, &on, Day::MIN, Day::MIN, Day::MAX).collect();
            assert_eq!(dates.len(), 1, "{cadence:?} {on:?}");
        }
    }
    for cadence in [
        Cadence::Months(0),
        Cadence::Months(1),
        Cadence::TwiceMonthly,
    ] {
        assert_eq!(
            days(cadence, &[], "2024-01-31", "2024-01-01", "2024-04-30"),
            ["2024-01-31", "2024-02-29", "2024-03-31", "2024-04-30"]
        );
    }
    assert_eq!(
        days(
            Cadence::Months(12),
            &[],
            "2024-02-29",
            "2024-01-01",
            "2028-03-01"
        ),
        [
            "2024-02-29",
            "2025-02-28",
            "2026-02-28",
            "2027-02-28",
            "2028-02-29"
        ]
    );
    assert!(
        calendar_days(Cadence::Days(1), &[], Day::MIN, Day::MAX, Day::MIN)
            .next()
            .is_none()
    );
}

// Deliberately enumerate formal bases and sort their images independently of the
// production seek/preimage algorithm. Annual landings can precede their base,
// so enumeration extends through the final due year's December.
fn enumerated(cadence: Cadence, on: &[Landing], anchor: Day, from: Day, until: Day) -> Vec<Day> {
    let mut due = std::collections::BTreeSet::new();
    let stop = Day::ymd(until.year(), 12, 31).unwrap();
    for index in 0..20_000_i64 {
        let base = match cadence {
            Cadence::Days(0) => None,
            Cadence::Days(step) => anchor.add_days(index * i64::from(step)),
            Cadence::Months(step) => i32::try_from(index * i64::from(step.max(1)))
                .ok()
                .and_then(|months| anchor.add_months(months)),
            Cadence::TwiceMonthly => anchor.add_months(index as i32),
        };
        let Some(base) = base.filter(|base| *base <= stop) else {
            break;
        };
        if on.is_empty() {
            due.insert(base);
        }
        for landing in on {
            let landed = match *landing {
                Landing::Weekday(weekday) => {
                    let mut day = base;
                    while (day.epoch_days() + 3).rem_euclid(7) != i32::from(weekday) {
                        day = day.add_days(1).unwrap();
                    }
                    day
                }
                Landing::Day(raw) | Landing::Annual { day: raw, .. } => {
                    let month = match *landing {
                        Landing::Annual { month, .. } => month,
                        _ => base.month(),
                    };
                    let mut last = 31;
                    while Day::ymd(base.year(), month, last).is_none() {
                        last -= 1;
                    }
                    Day::ymd(
                        base.year(),
                        month,
                        if raw == 0 { last } else { raw.min(last) },
                    )
                    .unwrap()
                }
            };
            due.insert(landed);
        }
    }
    due.into_iter()
        .filter(|day| *day >= anchor && *day >= from && *day <= until)
        .collect()
}

#[test]
fn seek_matches_independent_base_enumeration_across_sparse_and_overlapping_cycles() {
    let until = day("2031-12-31");
    for anchor in [day("2023-01-31"), day("2024-02-29"), day("2026-12-31")] {
        for cadence in [
            Cadence::Days(0),
            Cadence::Days(1),
            Cadence::Days(3),
            Cadence::Days(7),
            Cadence::Days(400),
            Cadence::Days(u32::MAX),
            Cadence::Months(0),
            Cadence::Months(1),
            Cadence::Months(18),
            Cadence::Months(u32::MAX),
            Cadence::TwiceMonthly,
        ] {
            for on in [
                vec![],
                vec![Landing::Day(30), Landing::Day(31), Landing::Day(0)],
                vec![
                    Landing::Weekday(0),
                    Landing::Weekday(1),
                    Landing::Weekday(0),
                ],
                vec![
                    Landing::Annual { month: 2, day: 29 },
                    Landing::Annual { month: 4, day: 15 },
                ],
                vec![
                    Landing::Day(15),
                    Landing::Weekday(0),
                    Landing::Annual { month: 2, day: 29 },
                ],
            ] {
                let all = enumerated(cadence, &on, anchor, anchor, until);
                for from in [
                    anchor,
                    day("2024-02-29"),
                    day("2027-04-15"),
                    day("2030-12-31"),
                ] {
                    let expected: Vec<_> = all.iter().copied().filter(|day| *day >= from).collect();
                    let actual: Vec<_> = calendar_days(cadence, &on, anchor, from, until).collect();
                    assert_eq!(
                        actual, expected,
                        "{cadence:?} {on:?} anchor {anchor} from {from}"
                    );
                    assert!(actual.windows(2).all(|pair| pair[0] < pair[1]));
                }
            }
        }
    }
}
