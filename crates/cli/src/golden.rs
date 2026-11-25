//! What the examples show is what `axiom` prints. Every `examples/*/outputs/*.txt` is a command on its first line
//! (`$ axiom balance --on 2026-04-16`) and, after it, exactly what that command printed; the test runs each command again,
//! in this process, against its example, and holds the file to the bytes.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use crate::error::Error;
use crate::render::Style;

/// What a capture's first line begins with: the shell prompt, and the program.
const PROMPT: &str = "$ axiom ";

/// The folder of the examples.
fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples")
}

/// Runs `axiom` on the words of `command` as if typed inside `example`'s folder, and returns the exit status and what it
/// printed. A word that ends `.ax` is a book of one file, named from that folder (`../01-first-steps.ax`); without one
/// the folder is the book.
fn execute(example: &Path, command: &str) -> Result<(i32, String), Error> {
    let mut words: Vec<String> = command.split_whitespace().map(|word| if word.ends_with(".ax") { example.join(word).display().to_string() } else { word.to_owned() }).collect();
    if !words.iter().any(|word| word.ends_with(".ax")) {
        words.insert(0, example.display().to_string());
    }
    let mut printed = Vec::new();
    let status = crate::run(words, &mut printed, Style { color: false })?;
    Ok((status, String::from_utf8(printed).expect("axiom prints text")))
}

/// The first lines where `want` and `got` differ, each side as it reads, for a failure to show.
fn first_difference(want: &str, got: &str) -> String {
    let (want, got): (Vec<&str>, Vec<&str>) = (want.lines().collect(), got.lines().collect());
    let first = want.iter().zip(&got).position(|(w, g)| w != g).unwrap_or(want.len().min(got.len()));
    let mut shown = String::new();
    for line in first..want.len().max(got.len()).min(first + 3) {
        let side = |lines: &[&str]| lines.get(line).map_or("(no such line)".to_owned(), |text| format!("`{text}`"));
        writeln!(shown, "    line {}:\n      the file has  {}\n      axiom prints  {}", line + 1, side(&want), side(&got)).expect("a String takes every write");
    }
    if shown.is_empty() { "    the files end differently (a final newline, or trailing spaces)\n".to_owned() } else { shown }
}

/// Every capture under `examples/*/outputs/`, run again and compared to its file; with `AXIOM_BLESS=1` in the
/// environment (the one place the tests read one), the files are rewritten from what `axiom` prints instead, and
/// whatever could not run is still said. A mismatch names the file and shows the first lines that differ.
#[test]
fn the_examples_outputs_are_what_axiom_prints() {
    let bless = std::env::var_os("AXIOM_BLESS").is_some();
    let mut folders: Vec<PathBuf> = std::fs::read_dir(examples()).expect("the examples folder is there").map(|entry| entry.expect("an entry").path()).filter(|path| path.join("outputs").is_dir()).collect();
    folders.sort();
    let (mut failures, mut checked) = (Vec::new(), 0);
    for folder in folders {
        let mut files: Vec<PathBuf> = std::fs::read_dir(folder.join("outputs")).expect("outputs read").map(|entry| entry.expect("an entry").path()).filter(|path| path.extension().is_some_and(|ext| ext == "txt")).collect();
        files.sort();
        for file in files {
            let name = file.strip_prefix(examples()).unwrap_or(&file).display().to_string();
            let text = std::fs::read_to_string(&file).expect("a capture reads");
            let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
            let Some(command) = first.strip_prefix(PROMPT) else {
                failures.push(format!("{name}: its first line is `{first}`, not `{PROMPT}COMMAND`"));
                continue;
            };
            match execute(&folder, command) {
                Err(error) => failures.push(format!("{name}: `axiom {command}` could not run: {error}")),
                Ok((_, printed)) if bless => std::fs::write(&file, format!("{first}\n{printed}")).expect("a capture writes"),
                Ok((_, printed)) if printed != rest => failures.push(format!("{name}: `axiom {command}` prints otherwise:\n{}", first_difference(rest, &printed))),
                Ok(_) => checked += 1,
            }
        }
    }
    assert!(failures.is_empty(), "{} captures are not what axiom prints (`AXIOM_BLESS=1` rewrites them):\n{}", failures.len(), failures.join("\n"));
    assert!(bless || checked > 0, "no captures were found");
}

#[test]
fn a_book_of_one_file_is_named_from_the_folder_beside_it_and_exits_by_what_it_says() {
    let beside = examples().join("01-first-steps");
    let (status, printed) = execute(&beside, "../01-first-steps.ax check").unwrap();
    assert_eq!(status, 0, "{printed}");
    assert!(printed.ends_with("2 flows through 2026-01-31 read cleanly.\n"), "{printed}");
    let (status, printed) = execute(&examples(), "03-violations.ax check").unwrap();
    assert_eq!(status, 1, "{printed}");
    assert!(printed.ends_with("5 errors, 1 warning in 14 flows through 2026-12-31.\n"), "{printed}");
}
