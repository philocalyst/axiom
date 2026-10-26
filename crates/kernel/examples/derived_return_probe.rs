//! Read-only consumer proof: full typed views and the complete observable Run.
use axiom_kernel::{
    Snapshot, Source,
    query::{Query, View},
};
use serde_json::json;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("input file");
    let today = args.next().expect("today").parse().expect("ISO date");
    let code = args.next().unwrap_or_else(|| "^purchase".to_owned());
    let text = std::fs::read_to_string(&path).expect("input bytes");
    let snapshot = Snapshot::new(vec![Source::new("axiom.ax", text)], today);
    let run = snapshot.run();
    let mut views = serde_json::Map::new();
    for (name, view, target) in [
        ("balance", View::Balance, None),
        ("flow", View::Flow, None),
        ("claims", View::Claims, None),
        ("tax", View::Tax, None),
        ("lots", View::Lots, None),
        ("available", View::Available, None),
        ("register_visa", View::Register, Some("visa")),
        ("why_source", View::Why, Some(code.as_str())),
        ("diagnostics", View::Diagnostics, None),
    ] {
        let query = Query {
            view,
            target: target.map(str::to_owned),
            ..Query::default()
        };
        views.insert(
            name.to_owned(),
            serde_json::to_value(snapshot.query(&query)).unwrap(),
        );
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "input_path": path,
            "today": today.to_string(),
            "has_errors": run.has_errors(),
            "run_debug": format!("{run:#?}"),
            "postings": run.postings.iter().collect::<Vec<_>>(),
            "source_instances": run.source_instances.iter().collect::<Vec<_>>(),
            "effects": run.effects.iter().collect::<Vec<_>>(),
            "settlements": run.settlements.iter().collect::<Vec<_>>(),
            "views": views,
        }))
        .unwrap()
    );
    if run.has_errors() {
        std::process::exit(1);
    }
}
