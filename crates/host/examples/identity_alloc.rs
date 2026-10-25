//! Measure the alias-state/index cost on already-settled authored motions.
use axiom_input::{StatementFormat, import_statement, preview_statements, read_statement};
use axiom_kernel::{Snapshot, Source};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, fmt::Write};
#[global_allocator]
static ALLOCATOR: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;
fn main() -> anyhow::Result<()> {
    let directory = std::env::args().nth(1).expect("output directory");
    let directory = std::path::Path::new(&directory);
    std::fs::create_dir_all(directory)?;
    let base =
        "account checking : bank\nentity client\nopening 2026-01-01\n  checking 100000 USD\n";
    let at = "2026-01-31".parse().unwrap();
    let empty = Snapshot::new(vec![Source::new("book.ax", base)], at);
    let mut input = String::from("id,date,payee,amount,unit,account,memo\n");
    for row in 0..1000 {
        writeln!(
            input,
            "fit-{row},2026-01-05,Client,-1.25,USD,checking,Invoice {row}"
        )?;
    }
    let initial = import_statement(&empty, &input, "csv", None)?;
    let mut book = base.to_owned();
    for (row, line) in initial.text.lines().enumerate() {
        let code = line.split_whitespace().last().unwrap();
        writeln!(
            book,
            "2026-01-04 checking -> client (1.25 USD) {code} ^receipt-{row}\n2026-01-05 {code} settled"
        )?;
    }
    std::fs::write(directory.join("book.ax"), &book)?;
    let snapshot = Snapshot::new(vec![Source::new("book.ax", book)], at);
    let format = StatementFormat::named(&snapshot, "csv")?;
    let _ = preview_statements(&snapshot, [read_statement(&input, &format)?], None)?;
    let mut samples = Vec::new();
    let mut complete = None;
    for _ in 0..3 {
        let rows = read_statement(&input, &format)?;
        let region = Region::new(ALLOCATOR);
        let result = preview_statements(&snapshot, [rows], None)?;
        let stats = region.change();
        assert_eq!((result.added, result.duplicates), (0, 1000));
        let json = serde_json::to_string(&result)?;
        if let Some(previous) = &complete {
            assert_eq!(previous, &json);
        } else {
            complete = Some(json);
        }
        samples.push(
            serde_json::json!({"allocations":stats.allocations,"reallocations":stats.reallocations,
            "bytes_allocated":stats.bytes_allocated,"bytes_reallocated":stats.bytes_reallocated}),
        );
    }
    let json = complete.unwrap();
    std::fs::write(directory.join("controlled-preview.json"), &json)?;
    let report = serde_json::json!({"authored_motions":1000,"bank_ids":1000,"controlled_codes":1000,
        "uncontrolled_nonbank_aliases":1000,"preview_blake3":blake3::hash(json.as_bytes()).to_hex().to_string(),"samples":samples});
    std::fs::write(
        directory.join("controlled-allocations.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    println!("{report}");
    Ok(())
}
