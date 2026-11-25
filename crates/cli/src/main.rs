//! `axiom`: the command line.
//!
//! ```text
//! axiom [DIR] check                 what is wrong, and the fix for it
//! axiom [DIR] balance [--on DAY]    what every place holds, what is owed, and your things: what you are worth
//! axiom [DIR] register PLACE [--from DAY] [--on DAY]   a place's flows, with its running balance
//! axiom [DIR] lots PLACE [--on DAY]   a place's open lots, with their basis and since when they are held
//! axiom [DIR] flow [--month M | --year Y]   income and spending by purpose
//! axiom [DIR] budget [--month M]    every budget against what it took
//! axiom [DIR] available [--on DAY]  what can actually be spent
//! axiom [DIR] forecast [--until DAY]   where money in hand is heading, and what is safe to spend
//! axiom [DIR] sync [NAME…] [--run] [--write]   the journal lines the declared sources propose
//! axiom [DIR] why NAME [--year Y] [--on DAY]   everything the books know of a name, and the line each thing is written on
//! axiom [DIR] agenda [--from DAY] [--until DAY]   what falls due, and what is overdue
//! axiom [DIR] parts ASSET           an asset's parts, with their basis, what the laws took of each, and its sale
//! ```
//!
//! A day is never read from the clock: views stand on the books' frontier (the last day they say anything of) unless
//! `--on` says otherwise, and a forecast runs from the frontier a year on unless `--until` says otherwise. Exit status: 0 when the books read cleanly, 1 when they have errors, 2 when the command
//! could not run.
//!
//! `run` is the whole command line: the words typed in, what is printed written to any `Write`, the exit status out. `main`
//! gives it standard output; the golden test (`golden.rs`) gives it a buffer, so what the examples show is what it prints.

mod command;
mod edit;
mod error;
mod export;
#[cfg(test)]
mod golden;
mod import;
mod lens;
mod render;
mod sync;
mod views;

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use axiom_core::{Day, Span};
use axiom_model::{Book, OPENING, Source};
use axiom_syntax::{Code, Severity, Vocabulary};

use command::{Command, Flag, Grouping, help};
use error::Error;
use render::Style;

fn main() {
    let style = Style { color: std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none() };
    std::process::exit(match run(std::env::args().skip(1).collect(), &mut std::io::stdout().lock(), style) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("axiom: {message}");
            2
        }
    });
}

#[derive(Debug)]
struct Options {
    dir: PathBuf,
    /// `axiom check examples/03-violations.ax`: a book of one file, in `dir`.
    only: Option<String>,
    command: Command,
    args: Vec<String>,
    on: Option<Day>,
    from: Option<Day>,
    until: Option<Day>,
    month: Option<(i32, u32)>,
    year: Option<i32>,
    by_month: bool,
    dry: bool,
    check: bool,
    into: Option<String>,
    format: Option<String>,
    write: bool,
    run: bool,
}

fn day(text: &str) -> Result<Day, Error> {
    Day::parse(text.as_bytes()).ok_or_else(|| Error::NotADay(text.to_owned()))
}

fn options(raw: Vec<String>) -> Result<Options, Error> {
    let mut o = Options { dir: PathBuf::from("."), only: None, command: Command::Check, args: Vec::new(), on: None, from: None, until: None, month: None, year: None, by_month: false, dry: false, check: false, into: None, format: None, write: false, run: false };
    // The command is the first word that is no flag and no folder; one that is no command is said once the line is read.
    let (mut command, mut unknown) = (None, None);
    let mut words = raw.into_iter();
    while let Some(word) = words.next() {
        let mut value = |flag: Flag| words.next().ok_or(Error::NeedsValue(flag));
        match (Flag::of(&word), Command::of(&word)) {
            (Some(Flag::On), _) => o.on = Some(day(&value(Flag::On)?)?),
            (Some(Flag::From), _) => o.from = Some(day(&value(Flag::From)?)?),
            (Some(Flag::Until), _) => o.until = Some(day(&value(Flag::Until)?)?),
            (Some(Flag::Month), _) => {
                let v = value(Flag::Month)?;
                let (y, m) = v.split_once('-').ok_or_else(|| Error::MonthForm(v.clone()))?;
                o.month = Some((y.parse().map_err(|_| Error::NotAMonth(v.clone()))?, m.parse().map_err(|_| Error::NotAMonth(v.clone()))?));
            }
            (Some(Flag::Year), _) => {
                let v = value(Flag::Year)?;
                o.year = Some(v.parse().map_err(|_| Error::NotAYear(v))?);
            }
            (Some(Flag::By), _) => {
                let v = value(Flag::By)?;
                if Grouping::of(&v).is_none() {
                    return Err(Error::GroupBy(v));
                }
                o.by_month = true;
            }
            (Some(Flag::DryRun), _) => o.dry = true,
            (Some(Flag::Write), _) => o.write = true,
            (Some(Flag::Run), _) => o.run = true,
            (Some(Flag::Into), _) => o.into = Some(value(Flag::Into)?),
            (Some(Flag::Format), _) => o.format = Some(value(Flag::Format)?),
            (Some(Flag::Check), _) => o.check = true,
            (Some(Flag::ShortHelp | Flag::Help), _) | (_, Some(Command::Help)) => command = Some(Command::Help),
            (_, named) if o.dir == Path::new(".") && o.only.is_none() && named.is_none() && command != Some(Command::Sync) && Path::new(&word).is_dir() => o.dir = PathBuf::from(word),
            // A book of one file: its folder is where edits are written, and only it is read.
            _ if o.dir == Path::new(".") && o.only.is_none() && word.ends_with(".ax") && Path::new(&word).is_file() => {
                let path = Path::new(&word);
                o.dir = path.parent().filter(|p| !p.as_os_str().is_empty()).map_or_else(|| PathBuf::from("."), Path::to_path_buf);
                o.only = path.file_name().map(|name| name.to_string_lossy().into_owned());
            }
            (_, named) if command.is_none() && unknown.is_none() => match named {
                Some(named) => command = Some(named),
                None => unknown = Some(word),
            },
            _ => o.args.push(word),
        }
    }
    o.command = match (command, unknown) {
        (Some(command), _) => command,
        (None, Some(word)) => return Err(Error::NoSuchCommand { near: Command::nearest(&word).first().copied(), word }),
        (None, None) => Command::Check,
    };
    Ok(o)
}

/// Every `.ax` file of the project, or the one file named: the folder dates a month's lines.
fn sources(dir: &Path, only: Option<&str>) -> Result<Vec<(String, String)>, Error> {
    if let Some(name) = only {
        let path = dir.join(name);
        let text = std::fs::read_to_string(&path).map_err(Error::unreadable(path.display()))?;
        return Ok(vec![(name.to_owned(), text)]);
    }
    let found = axiom_model::project(dir).map_err(Error::unreadable(dir.display()))?;
    if found.is_empty() {
        return Err(Error::NoFiles(dir.display().to_string()));
    }
    Ok(found)
}

/// The codes `axiom fix` is asked to fix: each a word that is the code of a diagnostic.
fn codes(words: &[String]) -> Result<Vec<Code>, Error> {
    words.iter().map(|word| Code::of(word).ok_or_else(|| Error::NoSuchCode { word: word.clone(), near: Code::nearest(word) })).collect()
}

/// Runs the command the words `raw` say, writing what it prints to `out` (diagnostics for the person at the terminal go
/// to standard error). Returns the exit status, or what stopped the command from running.
fn run(raw: Vec<String>, out: &mut impl Write, style: Style) -> Result<i32, Error> {
    let o = options(raw)?;
    if o.command == Command::Help {
        write!(out, "{}", help())?;
        return Ok(0);
    }
    if o.command == Command::Lsp {
        let root = (o.dir != Path::new(".")).then(|| std::fs::canonicalize(&o.dir).unwrap_or(o.dir.clone()));
        axiom_lsp::serve(root).map_err(Error::Server)?;
        return Ok(0);
    }
    let files = sources(&o.dir, o.only.as_deref())?;
    if o.command == Command::Fmt {
        return edit::fmt(out, &o.dir, &files, o.check);
    }
    let list: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
    let mut book = Book::read(&list);
    // The laws read the book as it stands on `--on`, or where it ends: nothing is ever read from the clock.
    let through = o.on.unwrap_or(book.frontier);
    let (laws, compiled) = axiom_laws::compile(&book);
    let outcome = axiom_laws::evaluate(&book, &laws, through);
    book.diagnostics.extend(compiled);
    book.diagnostics.extend(outcome.diagnostics.iter().cloned());
    book.diagnostics.extend(axiom_import::check(&book));
    book.diagnostics.sort_by_key(|d| (d.severity, d.primary().map(|l| (l.file, l.span.start))));
    let errors = book.diagnostics.iter().filter(|d| d.severity == Severity::Error).count();
    let on = o.on.unwrap_or(book.frontier);
    match o.command {
        Command::Check => {
            let shown = render::Files { files: &book.sources };
            for d in &book.diagnostics {
                writeln!(out, "{}", render::render(d, &shown, style))?;
            }
            let warnings = book.diagnostics.iter().filter(|d| d.severity == Severity::Warning).count();
            writeln!(out, "{}", views::summary(&book, errors, warnings))?;
        }
        Command::Fix => return edit::fix(out, &o.dir, &book, &codes(&o.args)?, o.dry, style),
        Command::Import => {
            let file = o.args.first().ok_or(Error::Missing { command: Command::Import, what: "the export to read", example: "import export.csv --into checking" })?;
            let request = import::Request { file, into: o.into.as_deref(), format: o.format.as_deref(), write: o.write };
            return import::import(out, &o.dir, &book, request, style);
        }
        Command::Sync => return sync::sync(out, &o.dir, &book, sync::Request { names: &o.args, run: o.run, write: o.write, today: on }, style),
        Command::Export => return export::export(out, &book, &o.args),
        Command::Balance => write!(out, "{}", views::balance(&book, on))?,
        Command::Available => write!(out, "{}", views::available(&book, on))?,
        Command::Forecast => {
            let until = o.until.unwrap_or_else(|| book.frontier + Span::months(12));
            if until <= book.frontier {
                return Err(Error::UntilNotAfter { until, frontier: book.frontier });
            }
            write!(out, "{}", views::forecast(&book, until))?;
        }
        Command::Register => {
            let name = o.args.first().ok_or(Error::Missing { command: Command::Register, what: "a place", example: "register checking" })?;
            write!(out, "{}", views::register(&book, named(&book, name)?, o.from, on))?;
        }
        Command::Lots => {
            let name = o.args.first().ok_or(Error::Missing { command: Command::Lots, what: "a place", example: "lots fidelity" })?;
            write!(out, "{}", views::lots(&book, &outcome, named(&book, name)?, on))?;
        }
        Command::Flow => {
            let (from, until) = window(&o, on);
            let (from, until) = if o.by_month && o.month.is_none() && o.year.is_none() { (first_day(&book), on) } else { (from, until) };
            write!(out, "{}", views::flow(&book, from, until, o.by_month))?;
        }
        Command::Gains => {
            let (from, until) = if o.month.is_some() || o.year.is_some() { window(&o, on) } else { (Day::MIN, on) };
            write!(out, "{}", views::gains(&book, &outcome.gains, from, until))?;
        }
        Command::Why => {
            let name = o.args.first().ok_or(Error::Missing { command: Command::Why, what: "a name", example: "why checking" })?;
            write!(out, "{}", lens::why(&book, &laws, &outcome, name, o.year.unwrap_or(on.year()), on)?)?;
        }
        Command::Agenda => {
            let from = o.from.unwrap_or(on);
            let until = o.until.unwrap_or(from.add_days(30));
            if until < from {
                return Err(Error::UntilBeforeFrom { until, from });
            }
            write!(out, "{}", lens::agenda(&book, on, from, until))?;
        }
        Command::Parts => {
            let name = o.args.first().ok_or(Error::Missing { command: Command::Parts, what: "an asset", example: "parts house" })?;
            write!(out, "{}", lens::parts(&book, &outcome, named(&book, name)?)?)?;
        }
        Command::Contracts => write!(out, "{}", views::contracts(&book, on))?,
        Command::Claims => write!(out, "{}", views::claims(&book, on))?,
        Command::Tax | Command::Limits => {
            // The year asked for, else the last whose return has closed by then, else the books' last year.
            let year = match o.args.first().or(o.year.map(|y| y.to_string()).as_ref()) {
                Some(y) => y.parse().map_err(|_| Error::NotAYear(y.clone()))?,
                None => outcome.closings.iter().map(|c| c.year).max().unwrap_or(through.year()),
            };
            let shown = if o.command == Command::Tax { axiom_laws::tax_report(&book, &outcome, year) } else { axiom_laws::limits_report(&book, &outcome, year) };
            write!(out, "{shown}")?;
        }
        Command::Budget => {
            let day = o.month.and_then(|(y, m)| Day::from_ymd(y, m, 1)).unwrap_or(on);
            write!(out, "{}", views::budget(&book, day))?;
        }
        Command::Help | Command::Lsp | Command::Fmt => unreachable!("answered above"),
    }
    Ok(if errors > 0 { 1 } else { 0 })
}

/// The place a command is asked about, or the nearest name if there is none.
fn named(book: &Book, name: &str) -> Result<axiom_engine::Place, Error> {
    book.place(name).ok_or_else(|| {
        let names: Vec<&str> = book.places.iter().map(|p| p.name.as_str()).collect();
        Error::NoPlace { name: name.to_owned(), near: axiom_syntax::nearest(name, names).first().map(|n| (*n).to_owned()) }
    })
}

/// The first day the books say anything of, past their openings.
fn first_day(book: &Book) -> Day {
    let f = &book.flows;
    (0..f.len()).filter(|&i| f.from[i] != OPENING).map(|i| f.day[i]).min().unwrap_or(book.frontier)
}

fn window(o: &Options, on: Day) -> (Day, Day) {
    if let Some((y, m)) = o.month
        && let Some(first) = Day::from_ymd(y, m, 1)
    {
        return (first, first.month_end());
    }
    if let Some(y) = o.year
        && let Some(first) = Day::from_ymd(y, 1, 1)
    {
        return (first, first.year_end());
    }
    (on.month_start(), on)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn a_line_with_no_command_checks() {
        assert_eq!(options(words("--on 2026-03-15")).unwrap().command, Command::Check);
        assert_eq!(options(words("balance")).unwrap().command, Command::Balance);
    }

    #[test]
    fn a_word_that_is_no_command_is_said_with_the_nearest() {
        let error = options(words("forcast")).unwrap_err();
        assert!(matches!(&error, Error::NoSuchCommand { word, near: Some(Command::Forecast) } if word == "forcast"));
        assert_eq!(error.to_string(), "there is no command `forcast`; did you mean `forecast`?");
        let error = options(words("zzzz")).unwrap_err();
        assert!(matches!(&error, Error::NoSuchCommand { near: None, .. }));
        assert_eq!(error.to_string(), "there is no command `zzzz`; `axiom help` lists them");
    }

    #[test]
    fn help_is_asked_for_by_a_flag_whatever_else_is_said() {
        assert_eq!(options(words("forcast --help")).unwrap().command, Command::Help);
        assert_eq!(options(words("-h")).unwrap().command, Command::Help);
    }

    #[test]
    fn a_flag_is_read_with_its_value_or_said() {
        let on = options(words("balance --on 2026-03-15")).unwrap().on;
        assert_eq!(on, Day::parse(b"2026-03-15"));
        let error = options(words("balance --on")).unwrap_err();
        assert!(matches!(error, Error::NeedsValue(Flag::On)));
        assert_eq!(error.to_string(), "`--on` needs a value");
        assert!(matches!(options(words("balance --on soon")).unwrap_err(), Error::NotADay(text) if text == "soon"));
        assert!(matches!(options(words("flow --month 2026")).unwrap_err(), Error::MonthForm(_)));
        assert!(matches!(options(words("flow --month 2026-xx")).unwrap_err(), Error::NotAMonth(_)));
        assert!(matches!(options(words("flow --year MMXXVI")).unwrap_err(), Error::NotAYear(_)));
        assert!(matches!(options(words("flow --by week")).unwrap_err(), Error::GroupBy(text) if text == "week"));
    }

    #[test]
    fn the_codes_a_fix_is_named_by_are_read_or_said() {
        assert_eq!(codes(&words("owed statement")).unwrap(), [Code::Owed, Code::Statement]);
        let error = codes(&words("owd")).unwrap_err();
        assert!(matches!(&error, Error::NoSuchCode { word, near } if word == "owd" && near == &[Code::Owed]));
        assert_eq!(error.to_string(), "there is no code `owd` to fix; did you mean `owed`?");
    }
}
