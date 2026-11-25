//! `axiom import FILE --into PLACE [--format NAME] [--write]`: a bank's export, read by a format the book declares,
//! as the journal lines the book does not hold yet.
//!
//! The export is evidence and the book decides: without `--write` the lines are only shown. With it, each lands in
//! its month's file (`journal/2026/03.ax`), written as `axiom fmt` writes, so an import reads like a hand-kept
//! journal. A line the book already has (the same amount within three days) is not proposed again, so importing the
//! same export twice adds nothing. `axiom sync` reads every export a book declares, and shares the rest of this.

use std::io::Write;
use std::path::Path;

use axiom_import::{Advice, Declared, Doubt, Observation, Outcome, Proposal, propose, read_csv, read_ofx, render};
use axiom_model::{Book, Class};
use axiom_syntax::Severity;

use crate::error::Error;
use crate::render::{self as show, Files, Style, plural};

pub struct Request<'a> {
    pub file: &'a str,
    pub into: Option<&'a str>,
    pub format: Option<&'a str>,
    pub write: bool,
}

pub fn import(out: &mut impl Write, dir: &Path, book: &Book, request: Request<'_>, style: Style) -> Result<i32, Error> {
    let into = request.into.ok_or(Error::MissingInto)?;
    let place = book.place(into).ok_or_else(|| {
        let names: Vec<&str> = book.places.iter().filter(|p| p.class != Class::Outside).map(|p| p.name.as_str()).collect();
        Error::NoPlaceOfYours { name: into.to_owned(), near: axiom_syntax::nearest(into, names).first().map(|n| (*n).to_owned()) }
    })?;
    if !book.owned(place) {
        return Err(Error::Party(into.to_owned()));
    }
    let text = std::fs::read_to_string(request.file).map_err(Error::unreadable(request.file))?;
    let scale = book.scale(book.base);
    let declared = Declared::of(book);
    let ofx = request.file.to_ascii_lowercase().ends_with(".ofx") || request.file.to_ascii_lowercase().ends_with(".qfx") || text.trim_start().starts_with("OFXHEADER") || text.contains("<OFX>");
    let observations: Vec<Observation> = if ofx {
        read_ofx(&text, scale).map_err(|e| Error::Unparsed { file: request.file.to_owned(), message: e.to_string() })?
    } else {
        let shown = Files { files: &book.sources };
        for d in &declared.diagnostics {
            eprint!("{}", show::render(d, &shown, style));
        }
        if declared.diagnostics.iter().any(|d| d.severity == Severity::Error) {
            return Ok(1);
        }
        let formats = &declared.formats;
        let format = match request.format {
            Some(name) => formats.iter().find(|f| f.name == name).ok_or_else(|| {
                let names: Vec<&str> = formats.iter().map(|f| f.name.as_str()).collect();
                Error::NoFormatCalled { name: name.to_owned(), near: axiom_syntax::nearest(name, names.iter().copied()).first().map(|n| (*n).to_owned()), declared: names.iter().map(|n| (*n).to_owned()).collect() }
            })?,
            None => match formats.as_slice() {
                [one] => one,
                [] => return Err(Error::NoFormat),
                many => return Err(Error::WhichFormat(many.iter().map(|f| f.name.clone()).collect())),
            },
        };
        read_csv(format, &text, scale).map_err(|e| Error::Unparsed { file: request.file.to_owned(), message: e.to_string() })?
    };
    let rows = observations.len();
    let outcome = propose(book, &declared, place, observations);
    if outcome.proposals.is_empty() {
        writeln!(out, "all {rows} line{} of {} are in the book already", plural(rows), request.file)?;
        return Ok(0);
    }
    let name = Path::new(request.file).file_name().map_or(request.file.to_owned(), |n| n.to_string_lossy().into_owned());
    deliver(out, dir, book, into, &outcome, &format!("imported from {name}"), request.write)?;
    if outcome.held > 0 {
        writeln!(out, "{} line{} of the export {} in the book already", outcome.held, plural(outcome.held), if outcome.held == 1 { "is" } else { "are" })?;
    }
    if !request.write {
        writeln!(out, "{} new line{}; `--write` writes them into the journal", outcome.proposals.len(), plural(outcome.proposals.len()))?;
    }
    tell(out, book, &outcome)?;
    Ok(0)
}

/// The proposals of an export of `account`, each month's lines shown or, with `write`, put into the file of that
/// month, after what it already holds, under a comment saying `from`.
pub fn deliver(out: &mut impl Write, dir: &Path, book: &Book, account: &str, outcome: &Outcome, from: &str, write: bool) -> Result<(), Error> {
    let (unit, scale) = (book.unit_name(book.base), book.scale(book.base));
    let mut months: Vec<((i32, u32), Vec<Proposal>)> = Vec::new();
    for proposal in &outcome.proposals {
        let (y, m, _) = proposal.observation.day.ymd();
        match months.iter_mut().find(|(k, _)| *k == (y, m)) {
            Some((_, list)) => list.push(proposal.clone()),
            None => months.push(((y, m), vec![proposal.clone()])),
        }
    }
    months.sort_by_key(|(k, _)| *k);
    for ((y, m), mut list) in months {
        list.sort_by_key(|p| p.observation.day);
        let lines = render(&list, account, unit, scale);
        let relative = format!("journal/{y}/{m:02}.ax");
        if !write {
            writeln!(out, "// {relative}")?;
            write!(out, "{}", axiom_syntax::format::format(&lines, Some((y, m))))?;
            writeln!(out)?;
            continue;
        }
        let path = dir.join(&relative);
        std::fs::create_dir_all(path.parent().expect("a month's file is in a year's folder")).map_err(Error::unmakable(path.display()))?;
        let existing = std::fs::read_to_string(&path).unwrap_or_default();
        let joined = if existing.is_empty() { lines } else { format!("{}\n\n// {from}\n{lines}", existing.trim_end()) };
        std::fs::write(&path, axiom_syntax::format::format(&joined, Some((y, m)))).map_err(Error::unwritable(path.display()))?;
        writeln!(out, "wrote {} line{} to {relative}", list.len(), plural(list.len()))?;
    }
    Ok(())
}

/// What recognition could not settle: the rows it left a doubt on, and the memos no party is named in, each with the
/// declaration that would recognize it.
pub fn tell(out: &mut impl Write, book: &Book, outcome: &Outcome) -> Result<(), Error> {
    let scale = book.scale(book.base);
    let doubtful: Vec<&Proposal> = outcome.proposals.iter().filter(|p| !p.doubts.is_empty()).collect();
    if !doubtful.is_empty() {
        writeln!(out, "in doubt:")?;
    }
    for proposal in doubtful {
        let o = &proposal.observation;
        let what = format!("{} {} {}", o.day, o.amount.display(scale), if o.payee.is_empty() { &o.memo } else { &o.payee });
        for doubt in &proposal.doubts {
            match doubt {
                Doubt::Parties { names, known_as } => writeln!(out, "  {what}: names {} equally; under the one it is, write `known-as \"{known_as}\"`", names.join(" and "))?,
                Doubt::Codes(codes) => writeln!(out, "  {what}: carries {} equally; no code is written", codes.iter().map(|c| format!("^{c}")).collect::<Vec<_>>().join(" and "))?,
                Doubt::Occurrences(contracts) => writeln!(out, "  {what}: would keep any of {}; written as a flow", contracts.join(", "))?,
            }
        }
    }
    if outcome.groups.is_empty() {
        return Ok(());
    }
    writeln!(out, "{} memo{} no party is named in; to name one, write:", outcome.groups.len(), if outcome.groups.len() == 1 { "" } else { "s" })?;
    for group in &outcome.groups {
        let rows = format!("{} row{}", group.rows, plural(group.rows));
        match &group.advice {
            Advice::Under { party } => writeln!(out, "  \"{}\", {rows}: under `{party}`\n    known-as \"{}\"", group.prefix, group.prefix)?,
            Advice::Declare { name, spelled } => {
                writeln!(out, "  \"{}\", {rows}:\n    entity {name}", group.prefix)?;
                if *spelled {
                    writeln!(out, "      known-as \"{}\"", group.prefix)?;
                }
            }
        }
    }
    Ok(())
}
