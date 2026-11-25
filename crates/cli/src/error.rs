//! What stops `axiom` from running a command, as the cases it has. `Display` writes the sentence `axiom: …` prints; the
//! cases carry what the sentence names, so a test (or a caller) asks which case it is and not what it says.

use std::fmt;
use std::io;

use axiom_core::Day;
use axiom_syntax::{Code, Vocabulary};

use crate::command::{Command, Flag};

/// How `axiom export` is written, which its errors end with.
const EXPORT: &str = "`axiom export beancount|ledger|hledger [--out FILE]`";

#[derive(Debug)]
pub enum Error {
    /// A flag at the end of the line, with nothing after it.
    NeedsValue(Flag),
    /// `--on`, `--from` or `--until` with something that is not a day.
    NotADay(String),
    /// `--month` with something that has no dash in it.
    MonthForm(String),
    /// `--month` with a year or a month that is not a number.
    NotAMonth(String),
    NotAYear(String),
    /// `--by` with something else than `month`.
    GroupBy(String),
    NoSuchCommand { word: String, near: Option<Command> },
    /// `axiom fix` with a word that is no code of a diagnostic.
    NoSuchCode { word: String, near: Vec<Code> },
    /// A command without the word it is about.
    Missing { command: Command, what: &'static str, example: &'static str },
    /// `axiom import` without `--into`.
    MissingInto,
    NoPlace { name: String, near: Option<String> },
    /// `--into` names no place of the owner's.
    NoPlaceOfYours { name: String, near: Option<String> },
    /// `--into` names a party: an export is of an account.
    Party(String),
    NoFormatCalled { name: String, near: Option<String>, declared: Vec<String> },
    /// A CSV export, and the book declares no format to read it by.
    NoFormat,
    /// A CSV export, and the book declares several formats and `--format` chooses none.
    WhichFormat(Vec<String>),
    NoSourceCalled { name: String, near: Option<String>, declared: Vec<String> },
    NoSource,
    /// `axiom why` of a name the book does not know, with the nearest it does.
    Nothing { name: String, near: Vec<String> },
    NotAnAsset(String),
    /// A forecast `--until` a day that is not after where the books end.
    UntilNotAfter { until: Day, frontier: Day },
    UntilBeforeFrom { until: Day, from: Day },
    /// No `.ax` file under the folder asked for.
    NoFiles(String),
    Unreadable { path: String, source: io::Error },
    Unwritable { path: String, source: io::Error },
    Unmakable { path: String, source: io::Error },
    /// What a command prints could not be written to where it goes.
    Output(io::Error),
    /// The folder of a file a command's output is written to cannot be made.
    NoFolder { target: String, source: io::Error },
    /// An export that cannot be read, said with the file it is.
    Unparsed { file: String, message: String },
    CannotRun { program: String, source: io::Error },
    Failed { program: String, status: String, stderr: String },
    NotText(String),
    Server(io::Error),
    /// Formatting that would change what the book says.
    FormatChangesBook,
    /// `axiom export --out` with no file after it.
    OutNeedsFile,
    NotAProgram(String),
    AfterProgram(String),
    NoProgram,
    /// The book cannot be written as the program asked for.
    Exporting(String),
}

impl Error {
    /// The error of reading `path`, to map an `io::Error` with.
    pub fn unreadable(path: impl fmt::Display) -> impl FnOnce(io::Error) -> Error {
        let path = path.to_string();
        move |source| Error::Unreadable { path, source }
    }

    /// The error of writing `path`, to map an `io::Error` with.
    pub fn unwritable(path: impl fmt::Display) -> impl FnOnce(io::Error) -> Error {
        let path = path.to_string();
        move |source| Error::Unwritable { path, source }
    }

    /// The error of making the folder `path`, to map an `io::Error` with.
    pub fn unmakable(path: impl fmt::Display) -> impl FnOnce(io::Error) -> Error {
        let path = path.to_string();
        move |source| Error::Unmakable { path, source }
    }
}

/// A write to the output that failed: the one `io::Error` with no path to name.
impl From<io::Error> for Error {
    fn from(source: io::Error) -> Error {
        Error::Output(source)
    }
}

/// `; did you mean `n`?` when there is a nearest name.
fn did_you_mean(near: &Option<String>) -> String {
    near.as_ref().map_or(String::new(), |n| format!("; did you mean `{n}`?"))
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NeedsValue(flag) => write!(f, "`{}` needs a value", flag.word()),
            Error::NotADay(text) => write!(f, "`{text}` is not a day: write it `2026-03-15`"),
            Error::MonthForm(text) => write!(f, "`{text}` is not a month: write it `2026-03`"),
            Error::NotAMonth(text) => write!(f, "`{text}` is not a month"),
            Error::NotAYear(text) => write!(f, "`{text}` is not a year"),
            Error::GroupBy(text) => write!(f, "`--by {text}`: flows are shown `--by month`, or over one window"),
            Error::NoSuchCommand { word, near: Some(near) } => write!(f, "there is no command `{word}`; did you mean `{}`?", near.word()),
            Error::NoSuchCommand { word, near: None } => write!(f, "there is no command `{word}`; `axiom help` lists them"),
            Error::NoSuchCode { word, near } => {
                write!(f, "there is no code `{word}` to fix")?;
                near.first().map_or(Ok(()), |n| write!(f, "; did you mean `{}`?", n.word()))
            }
            Error::Missing { command, what, example } => write!(f, "`{}` needs {what}: `axiom {example}`", command.word()),
            Error::MissingInto => write!(f, "`import` needs the place it is into: `axiom import export.csv --into checking`"),
            Error::NoPlace { name, near } => write!(f, "no place is called `{name}`{}", did_you_mean(near)),
            Error::NoPlaceOfYours { name, near } => write!(f, "no place of yours is called `{name}`{}", did_you_mean(near)),
            Error::Party(name) => write!(f, "`{name}` is a party: an export is of an account of yours"),
            Error::NoFormatCalled { name, near: Some(near), .. } => write!(f, "no format is called `{name}`; did you mean `{near}`?"),
            Error::NoFormatCalled { name, near: None, declared } if declared.is_empty() => write!(f, "no format is called `{name}`: the book declares none"),
            Error::NoFormatCalled { name, near: None, declared } => write!(f, "no format is called `{name}`; the book declares {}", declared.join(", ")),
            Error::NoFormat => write!(f, "a CSV export is read by a format the book declares (`format chase` with `date`, `amount` …), and it declares none"),
            Error::WhichFormat(declared) => write!(f, "which format reads it? `--format NAME`, one of {}", declared.join(", ")),
            Error::NoSourceCalled { name, near: Some(near), .. } => write!(f, "no source is called `{name}`; did you mean `{near}`?"),
            Error::NoSourceCalled { name, near: None, declared } => write!(f, "no source is called `{name}`; the book declares {}", declared.join(", ")),
            Error::NoSource => write!(f, "the book declares no source: `sync NAME` with `read \"imports/*.csv\"` and a `format`, or a `run` command, says where its journal comes from"),
            Error::Nothing { name, near } if near.is_empty() => write!(f, "nothing is called `{name}`: not a place, purpose, tally, contract, commodity or code"),
            Error::Nothing { name, near } => write!(f, "nothing is called `{name}`; did you mean {}?", near.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ")),
            Error::NotAnAsset(name) => write!(f, "`{name}` is not an asset (`asset house : rental-home`), so it has no parts"),
            Error::UntilNotAfter { until, frontier } => write!(f, "`--until {until}` is not after {frontier}, where the books end: a forecast is of what comes next"),
            Error::UntilBeforeFrom { until, from } => write!(f, "`--until {until}` is before {from}, where the agenda starts"),
            Error::NoFiles(dir) => write!(f, "no `.ax` files under {dir}"),
            Error::Unreadable { path, source } => write!(f, "cannot read {path}: {source}"),
            Error::Unwritable { path, source } => write!(f, "cannot write {path}: {source}"),
            Error::Unmakable { path, source } => write!(f, "cannot make {path}: {source}"),
            Error::Output(source) => write!(f, "cannot write the output: {source}"),
            Error::NoFolder { target, source } => write!(f, "cannot make the folder of {target}: {source}"),
            Error::Unparsed { file, message } => write!(f, "{file}: {message}"),
            Error::CannotRun { program, source } => write!(f, "cannot run `{program}`: {source}"),
            Error::Failed { program, status, stderr } => write!(f, "`{program}` failed ({status}): {stderr}"),
            Error::NotText(program) => write!(f, "`{program}` printed something that is not text"),
            Error::Server(source) => write!(f, "the language server stopped: {source}"),
            Error::FormatChangesBook => write!(f, "formatting would change what the book says, so nothing was written; this is a bug in `axiom fmt`"),
            Error::OutNeedsFile => write!(f, "`--out` needs a file: {EXPORT}"),
            Error::NotAProgram(word) => write!(f, "`{word}` is not a program to export to: {EXPORT}"),
            Error::AfterProgram(word) => write!(f, "`{word}` is not read after the program: {EXPORT}"),
            Error::NoProgram => write!(f, "export to which program? {EXPORT}"),
            Error::Exporting(message) => f.write_str(message),
        }
    }
}
