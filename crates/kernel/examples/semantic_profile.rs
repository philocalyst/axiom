//! Measure the actual semantic primitives, including a deterministic forecast
//! requested with many paths. Run in release mode; outputs keep work observable.
use axiom_kernel::{
    allocation::Shares,
    forecast::{Spec, forecast},
    recognition::{Measure, Recognition},
    temporal::{Layer, Temporal},
    *,
};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box, sync::atomic::AtomicBool, time::Instant};
#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;
fn measure<T>(stage: &str, work: impl FnOnce() -> T) -> T {
    let region = Region::new(GLOBAL);
    let start = Instant::now();
    let value = work();
    let elapsed = start.elapsed();
    let stats = region.change();
    println!(
        "{}",
        serde_json::json!({"stage":stage,"allocations":stats.allocations,"reallocations":stats.reallocations,"bytes_allocated":stats.bytes_allocated,"elapsed_us":elapsed.as_micros()})
    );
    value
}
fn main() {
    #[cfg(feature = "parallel")]
    {
        rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build_global()
            .unwrap();
        // Global allocator counters must not include delayed worker startup.
        rayon::broadcast(|_| ());
    }
    let start: Day = "2026-01-01".parse().unwrap();
    let field = Temporal::compile(
        (0..1000)
            .map(|index| Layer {
                from: start.add_days(index).unwrap(),
                until: start.add_days(index + 100).unwrap(),
                value: index,
                location: Location::default(),
                anchor: Anchor::default(),
            })
            .collect(),
    )
    .unwrap();
    let reads = measure("100000_temporal_reads", || {
        (0..100000)
            .map(|index| {
                field
                    .at(black_box(start.add_days(index % 1200).unwrap()))
                    .map_or(0, |layer| layer.value)
            })
            .sum::<i64>()
    });
    black_box(reads);
    let charge = Measure::covered(
        start,
        Quantity::new(Money::new(1, 2), Sym(0)),
        Some((start, start.add_days(30).unwrap())),
    );
    let total = measure("100000_quantum_projections", || {
        let mut total = Money::ZERO;
        for index in 0..100000 {
            let at = black_box(start.add_days(index % 31).unwrap());
            total += charge
                .recognize(at, at, Recognition::AccrualRounded, 2, |quantity, _| {
                    Some(quantity.value)
                })
                .unwrap();
        }
        total
    });
    black_box(total);
    measure("100000_three_way_allocations", || {
        for _ in 0..100000 {
            let mut shares = Shares::new(black_box(Money::ONE), Money::from(3), 2).unwrap();
            for _ in 0..3 {
                black_box(shares.take(black_box(Money::ONE)).unwrap());
            }
        }
    });
    let compiled = compile(vec![Source::new(
        "primitives.ax",
        "account checking : bank\naccount savings : bank\nparam brackets\n  2026 single 0 USD 10% | 100 USD 20% | 200 USD 30%\n2026-01-02 checking -> shop 100 USD ^purchase ^receipt ^bank-id\n  25 USD #groceries\n  + 5 USD #fees\n",
    )]);
    assert!(
        compiled.diagnostics().is_empty(),
        "{:?}",
        compiled.diagnostics()
    );
    let event = &compiled.events()[0];
    measure("100000_multicode_event_clones", || {
        for _ in 0..100000 {
            black_box(black_box(event).clone());
        }
    });
    let ParameterValue::Schedule(schedule) =
        &compiled.parameters().values().next().unwrap().rows[0]
    else {
        unreachable!()
    };
    measure("100000_compiled_schedule_reads", || {
        for index in 0..100000 {
            black_box(schedule.tax(black_box(Money::from(index % 1000))).unwrap());
        }
    });
    let Action::Compound(id) = event.action else {
        unreachable!()
    };
    measure("100000_conserved_flow_bindings", || {
        for _ in 0..100000 {
            black_box(
                compiled.flows()[id as usize]
                    .bind(
                        black_box(event),
                        &compiled,
                        |account, _| {
                            Ok(axiom_kernel::flow::Inventory {
                                account,
                                balance: Money::from(1000),
                                available: Money::from(1000),
                            })
                        },
                        |_| Some(compiled.base()),
                        |expression, _| {
                            compiled
                                .expression(expression)
                                .evaluate(&expr::Constant(&compiled))
                                .and_then(|value| {
                                    value.quantity(
                                        compiled.base(),
                                        compiled.precision(compiled.base()) as u8,
                                    )
                                })
                                .map_err(|_| {
                                    flow::Error::Inference("profile fixture needs a closed amount")
                                })
                        },
                    )
                    .unwrap(),
            );
        }
    });
    let depreciation = depreciation::StraightLine::new(
        Money::from(282000),
        scalar::Span {
            months: 330,
            days: 0,
        },
        "2024-03-01".parse().unwrap(),
        depreciation::Convention::MidMonth,
        2,
    )
    .unwrap();
    let first: Day = "2026-02-01".parse().unwrap();
    let until: Day = "2026-02-15".parse().unwrap();
    measure("100000_straight_line_windows", || {
        for _ in 0..100_000 {
            assert_eq!(
                black_box(depreciation.over(black_box(first), black_box(until), true)),
                Ok(scalar::decimal("427.28").unwrap())
            );
        }
    });
    let claims = Snapshot::new(
        vec![Source::new(
            "claims.ax",
            include_str!("../tests/fixtures/claims.ax"),
        )],
        "2026-01-15".parse().unwrap(),
    );
    let run = claims.run();
    assert!(!run.has_errors());
    measure("100000_economic_holdings_valuations", || {
        for _ in 0..100_000 {
            assert_eq!(
                black_box(run.net_worth(claims.book(), black_box(claims.at()))),
                Ok(Money::from(1350))
            );
        }
    });
    let text =
        std::fs::read_to_string(std::env::args().nth(1).expect("supply a .ax fixture")).unwrap();
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", text)],
        start.add_days(30).unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    let spec = Spec {
        until: start.add_months(12).unwrap(),
        paths: 4096,
        infer: false,
        ..Spec::default()
    };
    let result = measure("4096_identical_forecast_paths", || {
        forecast(&snapshot, &spec, &AtomicBool::new(false))
    });
    assert_eq!(result.paths, 4096);
    assert!(!result.bands.is_empty());
}
