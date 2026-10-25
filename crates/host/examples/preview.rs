//! Small executable proof boundary: the library itself never reads files.
use axiom_kernel::{Snapshot, Source};
fn main() -> anyhow::Result<()> {
    let mut args = std::env::args().skip(1);
    let book = args.next().expect("book path");
    let input = args.next().expect("input path or --options");
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", std::fs::read_to_string(book)?)],
        "2026-01-31".parse().unwrap(),
    );
    if input == "--options" {
        println!(
            "{}",
            serde_json::to_string(&axiom_input::import_options(&snapshot))?
        );
    } else {
        let format = args.next().expect("format");
        let account = args.next().filter(|s| !s.is_empty());
        let imported = axiom_input::import_statement(
            &snapshot,
            &std::fs::read_to_string(input)?,
            &format,
            account.as_deref(),
        )?;
        println!("{}", serde_json::to_string(&imported)?);
    }
    Ok(())
}
