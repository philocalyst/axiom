use axiom_input::{StatementFormat, preview_statements, read_statement};
use axiom_kernel::{Snapshot, Source};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, fmt::Write};
#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;
fn stats(s: stats_alloc::Stats) -> serde_json::Value {
    serde_json::json!({"allocations":s.allocations,"reallocations":s.reallocations,
        "bytes_allocated":s.bytes_allocated,"bytes_reallocated":s.bytes_reallocated,
        "deallocations":s.deallocations,"bytes_deallocated":s.bytes_deallocated})
}
fn main() -> anyhow::Result<()> {
    let destination = std::env::args().nth(1).expect("output directory");
    let destination = std::path::Path::new(&destination);
    std::fs::create_dir_all(destination)?;
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "account checking : bank\nentity client\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    let format = StatementFormat::named(&snapshot, "csv")?;
    let mut input = String::from("id,date,payee,amount,unit,account,memo\n");
    for row in 0..10_000 {
        writeln!(
            input,
            "fit-{row},2026-01-05,Client,-1.25,USD,checking,Invoice {row}"
        )?;
    }
    std::fs::write(destination.join("input.csv"), &input)?;
    // Warm shared parser/kernel infrastructure before measuring the same workload.
    let warm = read_statement(&input, &format)?;
    let _ = preview_statements(&snapshot, [warm], None)?;
    let mut samples = Vec::new();
    let mut complete_json = None;
    for _ in 0..3 {
        let region = Region::new(ALLOCATOR);
        let statement = read_statement(&input, &format)?;
        let read = region.change();
        let region = Region::new(ALLOCATOR);
        let imported = preview_statements(&snapshot, [statement], None)?;
        let preview = region.change();
        assert_eq!(
            (imported.added, imported.duplicates, imported.records.len()),
            (10_000, 0, 10_000)
        );
        let json = serde_json::to_string(&imported)?;
        if let Some(previous) = &complete_json {
            assert_eq!(previous, &json);
        } else {
            complete_json = Some(json);
        }
        samples.push(serde_json::json!({"read":stats(read),"preview":stats(preview)}));
    }
    let json = complete_json.unwrap();
    std::fs::write(destination.join("preview.json"), &json)?;
    let report = serde_json::json!({"rows":10_000,"input_bytes":input.len(),
        "input_blake3":blake3::hash(input.as_bytes()).to_hex().to_string(),
        "preview_bytes":json.len(),"preview_blake3":blake3::hash(json.as_bytes()).to_hex().to_string(),"samples":samples});
    std::fs::write(
        destination.join("allocations.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    println!("{report}");
    Ok(())
}
