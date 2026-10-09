//! The one-off v4 porter preserves old position ownership; `fmt --upgrade` is retired.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("the workspace root")
}

fn files(dir: &Path) -> Vec<PathBuf> {
    fn walk(base: &Path, at: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(at).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, found);
            } else {
                found.push(path.strip_prefix(base).expect("under the base").to_path_buf());
            }
        }
    }
    let mut found = Vec::new();
    if dir.is_dir() {
        walk(dir, dir, &mut found);
    } else {
        found.push(PathBuf::new());
    }
    found.sort();
    found
}

fn copy(from: &Path, to: &Path) {
    for file in files(from) {
        let (source, target) = if file.as_os_str().is_empty() {
            (from.to_path_buf(), to.to_path_buf())
        } else {
            (from.join(&file), to.join(&file))
        };
        fs::create_dir_all(target.parent().expect("a parent")).expect("a folder");
        fs::copy(source, target).expect("a copy");
    }
}

fn run_fmt(path: &Path, check: bool) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axiom"));
    command.args(["fmt", "--color", "never"]);
    if check {
        command.arg("--check");
    }
    command.args(["-C"]).arg(path);
    command.output().expect("axiom runs")
}

fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    files(dir).into_iter().map(|path| (path.clone(), fs::read(dir.join(path)).expect("a source file"))).collect()
}

fn example_books(at: &Path, examples: &Path, found: &mut Vec<PathBuf>) {
    if at.join("axiom.ax").is_file() {
        found.push(at.to_path_buf());
        return;
    }
    for entry in fs::read_dir(at).expect("an examples folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            example_books(&path, examples, found);
        } else if path.parent() == Some(examples) && path.extension().is_some_and(|ext| ext == "ax") {
            found.push(path);
        }
    }
}

#[test]
fn the_position_porter_has_reviewable_output_and_is_idempotent() {
    let root = root();
    let scratch = std::env::temp_dir().join(format!("axiom-l2-porter-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    fs::create_dir_all(&scratch).expect("a scratch folder");
    let source = scratch.join("accounts.ax");
    fs::write(
        &source,
        "entity me : person\nentity chase : bank\nentity wells : bank\n\
account checking : deposit at chase\n  owner me\n\
account checking : deposit at wells\n  owner me\n\
account wallet at me\n",
    )
    .expect("the old declarations");

    let porter = root.join("tools/port-l2-positions.py");
    let first = Command::new("python3").arg(&porter).arg(&source).output().expect("python3 runs the porter");
    assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stderr));
    assert_eq!(
        fs::read_to_string(&source).expect("ported source"),
        "entity me : person\n  wallet : asset\nentity chase : bank\n  checking : deposit\n    owner me\nentity wells : bank\n  checking : deposit\n    owner me\n",
        "positions stay under their declared agents, including repeated names and the old default kind"
    );
    let ported = fs::read(&source).expect("ported bytes");
    let second = Command::new("python3").arg(&porter).arg(&source).output().expect("python3 runs the porter again");
    assert!(second.status.success(), "{}", String::from_utf8_lossy(&second.stderr));
    assert_eq!(fs::read(&source).expect("porter output"), ported, "a second port changes nothing");
    let _ = fs::remove_dir_all(scratch);
}

#[test]
fn formatting_is_idempotent_and_check_clean_for_every_example_book() {
    let examples = root().join("examples");
    let mut books = Vec::new();
    example_books(&examples, &examples, &mut books);
    books.sort();
    assert!(!books.is_empty(), "the example books are discoverable");

    let scratch = std::env::temp_dir().join(format!("axiom-fmt-idempotence-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scratch);
    for (index, book) in books.iter().enumerate() {
        let copied_root = scratch.join(index.to_string());
        let copied = if book.is_dir() {
            copy(book, &copied_root);
            copied_root.clone()
        } else {
            fs::create_dir_all(&copied_root).expect("a scratch project");
            let source = copied_root.join(book.file_name().expect("an example file"));
            fs::copy(book, &source).expect("an example source");
            source
        };
        let first = run_fmt(&copied, false);
        assert!(first.status.success(), "{}: {}", book.display(), String::from_utf8_lossy(&first.stderr));
        let after_first = snapshot(&copied_root);
        let second = run_fmt(&copied, false);
        assert!(second.status.success(), "{}: {}", book.display(), String::from_utf8_lossy(&second.stderr));
        assert_eq!(snapshot(&copied_root), after_first, "{}: formatting twice changes the book", book.display());
        let checked = run_fmt(&copied, true);
        assert!(checked.status.success(), "{}: {}", book.display(), String::from_utf8_lossy(&checked.stdout));
    }
    let _ = fs::remove_dir_all(scratch);
}

#[test]
fn fmt_upgrade_is_rejected() {
    let output = Command::new(env!("CARGO_BIN_EXE_axiom"))
        .args(["fmt", "--upgrade", "--color", "never"])
        .output()
        .expect("axiom runs");
    assert!(!output.status.success(), "`fmt --upgrade` was retired");
    let said = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(said.contains("upgrade") || said.contains("unexpected argument"), "{said}");
}
