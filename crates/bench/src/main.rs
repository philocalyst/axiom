//! `axiom-bench`: how long each stage of the engine takes on a large book.
//!
//! ```text
//! axiom-bench [YEARS [RUNS]]   read a synthetic book of YEARS calendar years (20 by default), then time the laws,
//!                              the positions and the forecast over it, each the best of RUNS runs (3 by default)
//! ```
//!
//! The book is generated in the language's own text from a fixed seed (see [`generate`]), so every run times the same
//! work. The clock here only measures: nothing the stages compute depends on it.

mod generate;

use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use axiom_core::Day;
use axiom_engine::forecast::{Names, Spec, forecast};
use axiom_engine::{Admit, Modality, Place, Positions, Purpose};
use axiom_model::{Book, Class, Known, Source};
use axiom_syntax::Severity;

fn main() {
    let arg = |at: usize, default: usize| std::env::args().nth(at).map_or(default, |text| text.parse().expect("the arguments are whole numbers"));
    let (years, runs) = (arg(1, 20) as i32, arg(2, 3));
    let files = generate::book(&generate::Shape { years });
    let bytes: usize = files.iter().map(|(_, text)| text.len()).sum();
    let sources: Vec<Source<'_>> = files.iter().map(|(path, text)| Source { path, text }).collect();

    let (book, read) = best(runs, || Book::read(&sources));
    let flows = book.flows.len();
    let errors = book.diagnostics.iter().filter(|d| d.severity == Severity::Error).count();
    println!("{years} years: {flows} flows in {} files ({:.1} MB), {} places, {errors} errors", files.len(), bytes as f64 / 1e6, book.places.len());
    for d in book.diagnostics.iter().filter(|d| d.severity == Severity::Error).take(5) {
        println!("  error: {}", d.message);
    }

    let ((laws, compiled), compile) = best(runs, || axiom_laws::compile(&book));
    println!("  {} laws, {} compile diagnostics", laws.laws.len(), compiled.len());
    let through = Day::from_ymd(book.frontier.year() + 1, 4, 16).expect("a day of the calendar");
    let (outcome, evaluate) = best(runs, || axiom_laws::evaluate(&book, &laws, through));
    println!("  {} counts, {} readings, {} diagnostics", outcome.counts.len(), outcome.readings.len(), outcome.diagnostics.len());

    let (positions, held) = best(runs, || Positions::new(&book.flows, Admit::ACTUAL));
    println!("  {} positions", positions.keys().len());

    let (places, units) = book.name_words();
    let spec = Spec { frontier: book.frontier, horizon: book.frontier.add_days(2 * 365), unit: book.base, names: Names { places: &places, units: &units } };
    let (outlook, forecasted) = best(runs, || forecast(&book.flows, spec, |place| in_hand(&book, place), unplanned(&book), |tie| book.places[tie.0 as usize].via));
    let months = outlook.months();
    println!("  {} months forecast, safe to spend {:?}", months.len(), outlook.safe_to_spend().map(|safe| safe.amount));

    // Fingerprints of what each stage computed, so that two runs (or two versions of the engine) can be told apart or not.
    let owed = outcome.owed.iter().map(|o| format!("{o:?}"));
    let said = outcome.diagnostics.iter().map(|d| format!("{:?} {}", d.severity, d.message));
    let laws_print = fingerprint(outcome.counts.iter().map(|c| format!("{c:?}")).chain(outcome.readings.iter().map(|r| format!("{r:?}"))).chain(owed).chain(said));
    let held_print = fingerprint(positions.keys().iter().flat_map(|k| positions.history(k.place, k.unit).map(move |(day, balance)| format!("{k:?} {day} {balance:?}"))));
    let months_print = fingerprint(months.iter().map(|month| format!("{month:?}")));
    let book_print = fingerprint(book_lines(&book));
    println!("  fingerprints: book {book_print:016x}, laws {laws_print:016x}, positions {held_print:016x}, forecast {months_print:016x}");

    println!();
    println!("{:<12}{:>12}{:>16}", "stage", "time", "flows/s");
    for (stage, time) in [("read", read), ("compile", compile), ("laws", evaluate), ("positions", held), ("forecast", forecasted)] {
        println!("{stage:<12}{:>10.1}ms{:>16.0}", time.as_secs_f64() * 1e3, flows as f64 / time.as_secs_f64());
    }
}

/// Everything the book says of its lines, as lines of text: the flows' columns, the written lines and the codes they
/// carry, what the statements made of each, the gains and shifts of the lots, and every diagnostic.
fn book_lines(book: &Book) -> impl Iterator<Item = String> + '_ {
    let f = &book.flows;
    let columns = [format!("{:?}", f.day), format!("{:?}", f.from), format!("{:?}", f.to), format!("{:?}", f.unit), format!("{:?}", f.purpose), format!("{:?}", f.modality), format!("{:?}", f.amount), format!("{:?}", f.tie), format!("{:?}", f.source)];
    columns
        .into_iter()
        .chain(book.lines.iter().map(|line| format!("{line:?}")))
        .chain(book.codes.iter().map(|code| format!("^{code}")))
        .chain(book.verdicts.iter().map(|verdict| format!("{verdict:?}")))
        .chain(book.gains.iter().map(|gain| format!("{gain:?}")))
        .chain(book.shifts.iter().map(|shift| format!("{shift:?}")))
        .chain(book.diagnostics.iter().map(|diagnostic| format!("{diagnostic:?}")))
}

/// The value of `stage`, and the shortest time it took to compute in `runs` runs: the least a busy machine let it take.
fn best<T>(runs: usize, stage: impl Fn() -> T) -> (T, Duration) {
    let mut fastest = Duration::MAX;
    let mut value = None;
    for _ in 0..runs.max(1) {
        let start = Instant::now();
        value = Some(stage());
        fastest = fastest.min(start.elapsed());
    }
    (value.expect("the stage ran at least once"), fastest)
}

/// A number that is the same for the same lines, in the same order, and almost surely for no others.
fn fingerprint(lines: impl Iterator<Item = String>) -> u64 {
    let mut hasher = DefaultHasher::new();
    lines.for_each(|line| line.hash(&mut hasher));
    hasher.finish()
}

/// Money in hand: deposits and cash, less what cards owe.
fn in_hand(book: &Book, place: Place) -> bool {
    book.is(place, Known::Deposit) || book.places[place.0 as usize].class == Class::Debt && book.is(place, Known::Card)
}

/// The actual flows nobody planned: what leaves money in hand for a party, by the purpose it is for.
fn unplanned(book: &Book) -> impl Fn(usize) -> Option<Purpose> + '_ {
    let f = &book.flows;
    move |i| {
        let spent = f.modality[i] == Modality::Actual && in_hand(book, f.from[i]) && book.places[f.to[i].0 as usize].class == Class::Outside;
        spent.then_some(f.purpose[i])
    }
}
