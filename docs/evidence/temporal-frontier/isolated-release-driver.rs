use axiom_kernel::*;
fn main() {
    let args = std::env::args().collect::<Vec<_>>();
    let text = std::fs::read_to_string(&args[1]).unwrap();
    let started = std::time::Instant::now();
    let book = compile(vec![Source::new("book.ax", text)]);
    assert!(book.diagnostics().is_empty(), "{:?}", book.diagnostics());
    let compile_seconds = started.elapsed().as_secs_f64();
    let n = book.events().len() as i64;
    let started = std::time::Instant::now();
    let run = evaluate(&book, "2026-01-31".parse().unwrap());
    let evaluation_seconds = started.elapsed().as_secs_f64();
    assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
    let observed = book
        .names()
        .get("observed")
        .and_then(|name| run.counted(name, 2026));
    let expected = match args[2].as_str() {
        "peak" => Some(Money::from(n * (n + 1) / 2)),
        "days" => Some(Money::from(n)),
        "none" => None,
        _ => panic!("unknown bounded workload"),
    };
    assert_eq!(observed, expected);
    println!(
        "{}",
        serde_json::json!({
        "compile_seconds":compile_seconds,"evaluation_seconds":evaluation_seconds,
        "observed":observed.map(|value|value.to_string()),
        "run_blake3":blake3::hash(format!("{run:?}").as_bytes()).to_hex().to_string(),
        "postings":run.postings.len(),"effects":run.effects.len()})
    );
}
