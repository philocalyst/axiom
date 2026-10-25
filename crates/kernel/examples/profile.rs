//! Reproducible stage allocations and wall time. This counts required outputs as
//! well as temporaries; results are measurements, not an asymptotic promise.
use axiom_kernel::{Day, Snapshot, Source, compile, evaluate, query::Query};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, time::Instant};
#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;
fn measure<T>(stage: &str, f: impl FnOnce() -> T) -> T {
    let region = Region::new(GLOBAL);
    let start = Instant::now();
    let value = f();
    let elapsed = start.elapsed();
    let stats = region.change();
    println!(
        "{}",
        serde_json::json!({"stage":stage,"elapsed_us":elapsed.as_micros(),"allocations":stats.allocations,"reallocations":stats.reallocations,"bytes_allocated":stats.bytes_allocated})
    );
    value
}
fn main() {
    let rows = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(10_000);
    let mut text = String::from(
        "account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 1000000 USD\n",
    );
    for i in 0..rows {
        text.push_str(&format!(
            "2026-01-02 checking -> savings 0.01 USD ^transfer-{i}\n"
        ));
    }
    let day: Day = "2026-01-31".parse().unwrap();
    #[cfg(feature = "parallel")]
    {
        rayon::ThreadPoolBuilder::new()
            .num_threads(4)
            .build_global()
            .unwrap();
        rayon::broadcast(|_| ());
    }
    let doc = measure("parse", || axiom_syntax::Document::parse(&text));
    assert!(doc.issues.is_empty());
    drop(doc);
    let source = Source::new("axiom.ax", text);
    let book = measure("compile", || compile(vec![source.clone()]));
    let run = measure("fold", || evaluate(&book, day));
    assert!(!run.has_errors(), "{:?}", run.diagnostics);
    assert_eq!(run.postings.len(), rows);
    let snapshot = Snapshot::new(vec![source], day);
    let _ = snapshot.run();
    let table = measure("balance_query", || snapshot.query(&Query::default()));
    assert_eq!(table.rows.len(), 2);
    println!(
        "{}",
        serde_json::json!({"rows":rows,"live_parcels":run.parcels.live().count(),"postings":run.postings.len(),"positions":run.positions.len()})
    );
}
