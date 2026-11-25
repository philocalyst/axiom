//! `cargo run -p axiom-laws --example dump -- DIR YEAR THROUGH`: compile and evaluate a book's laws, and print.

use axiom_core::Day;
use axiom_model::{Book, Source};
use std::path::Path;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let root = Path::new(&args[1]).to_path_buf();
    let year: i32 = args[2].parse().unwrap();
    let through = Day::parse(args[3].as_bytes()).unwrap();
    let mut files = Vec::new();
    let mut stack = vec![root.clone()];
    while let Some(at) = stack.pop() {
        for entry in std::fs::read_dir(&at).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() && path.file_name().is_some_and(|n| n != "outputs") {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "ax") {
                let relative = path.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
                files.push((relative, std::fs::read_to_string(&path).unwrap()));
            }
        }
    }
    files.sort();
    let sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
    let book = Book::read(&sources);
    let (laws, diagnostics) = axiom_laws::compile(&book);
    for d in &diagnostics {
        println!("compile: {:?} {} {:?}", d.severity, d.message, d.primary().map(|l| (&book.sources[l.file as usize].0, l.span)));
    }
    let outcome = axiom_laws::evaluate(&book, &laws, through);
    for d in &outcome.diagnostics {
        println!("run: {:?} {} {:?} {:?}", d.severity, d.message, d.notes, d.labels.iter().map(|l| (&l.text, &book.sources[l.file as usize].0)).collect::<Vec<_>>());
    }
    println!("{}", axiom_laws::tax_report(&book, &outcome, year));
    println!("{}", axiom_laws::limits_report(&book, &outcome, year));
}
