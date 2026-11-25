//! `axiom sync [NAME…] [--run] [--write]`: every source the book declares, or those named.
//!
//! A source that reads files (`read "imports/chase-*.csv"`) is read by its format and each row is read against the
//! book: held already, or proposed as the journal line that says it, with the party and code its memo names. A
//! source that runs a command (`run quotes {units}`) is only listed, with how to run it, until `--run` says the
//! command may run: it is run directly, with no shell, from the project folder. Without `--write` everything is
//! only shown; with it, lines go into the journal as `axiom import --write` puts them, and a command's new entries
//! after what its file already holds.

use std::io::{ErrorKind, Write};
use std::path::Path;

use axiom_core::Day;
use axiom_engine::Place;
use axiom_import::{Connector, Declared, Fill, Glob, Origin, Reader, Run, new_entries, propose, read_csv, read_ofx, since, units};
use axiom_model::Book;
use axiom_syntax::Severity;

use crate::error::Error;
use crate::import::{deliver, tell};
use crate::render::plural;
use crate::render::{self as show, Files, Style};

pub struct Request<'a> {
    /// The sources named; none means every one.
    pub names: &'a [String],
    pub run: bool,
    pub write: bool,
    /// What `{today}` is: the day views stand on.
    pub today: Day,
}

pub fn sync(out: &mut impl Write, dir: &Path, book: &Book, request: Request<'_>, style: Style) -> Result<i32, Error> {
    let declared = Declared::of(book);
    let shown = Files { files: &book.sources };
    for d in &declared.diagnostics {
        eprint!("{}", show::render(d, &shown, style));
    }
    if declared.diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Ok(1);
    }
    if declared.connectors.is_empty() {
        return Err(Error::NoSource);
    }
    let chosen: Vec<&Connector> = if request.names.is_empty() {
        declared.connectors.iter().collect()
    } else {
        request.names.iter().map(|name| named(&declared, name)).collect::<Result<_, _>>()?
    };
    let syncing = Syncing { dir, book, declared: &declared, request: &request };
    for connector in chosen {
        match &connector.origin {
            Origin::Files { account, glob, reader } => syncing.files(out, connector, *account, glob, reader)?,
            Origin::Command(run) => syncing.command(out, connector, run)?,
        }
        writeln!(out)?;
    }
    Ok(0)
}

/// What every source is read against.
struct Syncing<'a> {
    dir: &'a Path,
    book: &'a Book,
    declared: &'a Declared,
    request: &'a Request<'a>,
}

fn named<'d>(declared: &'d Declared, name: &str) -> Result<&'d Connector, Error> {
    declared.connectors.iter().find(|c| c.name == name).ok_or_else(|| {
        let names: Vec<&str> = declared.connectors.iter().map(|c| c.name.as_str()).collect();
        Error::NoSourceCalled { name: name.to_owned(), near: axiom_syntax::nearest(name, names.iter().copied()).first().map(|n| (*n).to_owned()), declared: names.iter().map(|n| (*n).to_owned()).collect() }
    })
}

/// The names in a folder of the project; a folder that is not there holds nothing.
fn entries(dir: &Path, folder: &str) -> Vec<String> {
    let Ok(listing) = std::fs::read_dir(dir.join(folder)) else { return Vec::new() };
    listing.filter_map(Result::ok).map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()
}

impl Syncing<'_> {
    /// A source of files: the ones its glob names, read, and what the book makes of their rows.
    fn files(&self, out: &mut impl Write, connector: &Connector, account: Place, glob: &Glob, reader: &Reader) -> Result<(), Error> {
        let Syncing { dir, book, declared, request } = *self;
        writeln!(out, "{}: {}", connector.name, glob.text())?;
        let found = glob.expand(&mut |folder| entries(dir, folder));
        if found.is_empty() {
            writeln!(out, "  no file matches")?;
            return Ok(());
        }
        let scale = book.scale(book.base);
        let mut rows = Vec::new();
        for file in &found {
            let text = std::fs::read_to_string(dir.join(file)).map_err(Error::unreadable(file))?;
            let read = match reader {
                Reader::Ofx => read_ofx(&text, scale),
                Reader::Csv(format) => read_csv(format, &text, scale),
            };
            rows.extend(read.map_err(|e| Error::Unparsed { file: file.clone(), message: e.to_string() })?);
        }
        writeln!(out, "files: {}", found.join(", "))?;
        let read = rows.len();
        let outcome = propose(book, declared, account, rows);
        writeln!(out, "rows: {read} read, {} held already, {} proposed", outcome.held, outcome.proposals.len())?;
        if !outcome.proposals.is_empty() {
            writeln!(out)?;
            deliver(out, dir, book, book.place_name(account), &outcome, &format!("synced from {}", connector.name), request.write)?;
        }
        tell(out, book, &outcome)?;
        Ok(())
    }

    /// A source that runs a command: skipped unless `--run`, else run, and its new entries shown or written.
    fn command(&self, out: &mut impl Write, connector: &Connector, run: &Run) -> Result<(), Error> {
        let Syncing { dir, book, request, .. } = *self;
        writeln!(out, "{}: runs `{}`", connector.name, run.program)?;
        if !request.run {
            writeln!(out, "skipped: to run it, `axiom sync {} --run`", connector.name)?;
            return Ok(());
        }
        let target = run.target(request.today);
        let path = dir.join(&target);
        let existing = match std::fs::read_to_string(&path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == ErrorKind::NotFound => None,
            Err(e) => return Err(Error::unreadable(&target)(e)),
        };
        let names = units(book);
        let arguments = run.arguments(&Fill { units: &names, since: since(book, existing.as_deref()), today: request.today });
        writeln!(out, "running: {} {}", run.program, arguments.join(" "))?;
        let output = std::process::Command::new(&run.program).args(&arguments).current_dir(dir).output().map_err(|source| Error::CannotRun { program: run.program.clone(), source })?;
        if !output.status.success() {
            return Err(Error::Failed { program: run.program.clone(), status: output.status.to_string(), stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned() });
        }
        let produced = String::from_utf8(output.stdout).map_err(|_| Error::NotText(run.program.clone()))?;
        let held = existing.as_deref().unwrap_or("");
        let new = new_entries(held, &produced);
        if new.is_empty() {
            writeln!(out, "nothing new for {target}")?;
            return Ok(());
        }
        let lines = new.lines().count();
        if !request.write {
            writeln!(out, "// {target}")?;
            write!(out, "{new}")?;
            writeln!(out, "{lines} new line{}; `--write` adds them to {target}", plural(lines))?;
            return Ok(());
        }
        std::fs::create_dir_all(path.parent().expect("a path under the project has a folder")).map_err(|source| Error::NoFolder { target: target.clone(), source })?;
        let joined = if held.is_empty() { new } else { format!("{}\n\n// synced from {}\n{new}", held.trim_end(), connector.name) };
        std::fs::write(&path, joined).map_err(Error::unwritable(&target))?;
        writeln!(out, "wrote {lines} line{} to {target}", plural(lines))?;
        Ok(())
    }
}
