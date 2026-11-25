//! Sources, spellings and recognition: what a book declares for the importer, and what it makes of an export.

use std::path::Path;

use axiom_core::{Day, Qty};
use axiom_model::{Book, Source};
use axiom_syntax::{Code, Diagnostic, Document, Severity};

use crate::*;

fn day(s: &str) -> Day {
    Day::parse(s.as_bytes()).unwrap()
}

fn read(files: &[(&str, &str)]) -> (Book, Declared) {
    let sources: Vec<Source<'_>> = files.iter().map(|&(path, text)| Source { path, text }).collect();
    let book = Book::read(&sources);
    let declared = Declared::of(&book);
    (book, declared)
}

fn messages(ds: &[Diagnostic]) -> Vec<&str> {
    ds.iter().map(|d| d.message.as_str()).collect()
}

// ─── Spellings ─────────────────────────────────────────────────────────────

fn spelling(pattern: &str) -> Spelling {
    let source = format!("known-as {pattern}\n");
    let doc = Document::parse(&source);
    Spelling::parse(&doc, 0, &doc.tokens(&doc.lines[0])[1..]).unwrap_or_else(|d| panic!("{pattern}: {d:#?}"))
}

fn refused(pattern: &str) -> Vec<Diagnostic> {
    let source = format!("known-as {pattern}\n");
    let doc = Document::parse(&source);
    Spelling::parse(&doc, 0, &doc.tokens(&doc.lines[0])[1..]).expect_err("the pattern is refused")
}

#[test]
fn a_spelling_finds_its_text_ignoring_case_anywhere_in_the_memo() {
    let trader = spelling("\"TRADER JOE\"");
    assert_eq!(trader.find("Trader Joe's #552 San Francisco").as_deref(), Some("Trader Joe"));
    assert_eq!(trader.find("SAFEWAY #1234"), None);
    assert_eq!(trader.find("TRADER JO"), None, "the whole text, or nothing");
    let invoice = spelling("\"INV-\" digit+ \"-\" digit+");
    assert_eq!(invoice.find("HALCYON PMT inv-2026-01 REF 9").as_deref(), Some("inv-2026-01"));
    assert_eq!(invoice.find("INV-2026"), None);
    assert_eq!(invoice.find("INV-12-3456-7").as_deref(), Some("INV-12-3456"), "the longest reading from where it starts");
}

#[test]
fn each_class_reads_one_character_of_its_kind() {
    for (pattern, memo, found) in [
        ("digit", "ab7", Some("7")),
        ("digit", "abc", None),
        ("letter letter", "12 ab", Some("ab")),
        ("alnum+", "-- a1b2 --", Some("a1b2")),
        ("\"a\" space \"b\"", "a\tb", Some("a\tb")),
        ("\"a\" any \"b\"", "a-b", Some("a-b")),
        ("\"a\" any \"b\"", "ab", None),
        ("letter+", "Bäckerei Müller", Some("Bäckerei")),
    ] {
        assert_eq!(spelling(pattern).find(memo).as_deref(), found, "{pattern} in {memo}");
    }
}

#[test]
fn repeat_marks_say_how_many() {
    let a = |pattern: &str, memo: &str| spelling(pattern).find(memo);
    assert_eq!(a("\"a\" digit? \"b\"", "xa1b").as_deref(), Some("a1b"));
    assert_eq!(a("\"a\" digit? \"b\"", "xab").as_deref(), Some("ab"));
    assert_eq!(a("\"a\" digit? \"b\"", "xa12b"), None);
    assert_eq!(a("\"a\" digit* \"b\"", "xa123b").as_deref(), Some("a123b"));
    assert_eq!(a("\"a\" digit+ \"b\"", "xab"), None);
    assert_eq!(a("\"ab\"+", "abababx").as_deref(), Some("ababab"), "a text repeats as a whole");
    assert_eq!(a("\"#\" any* \"!\"", "x#one!two!").as_deref(), Some("#one!two!"), "the longest that fits, not the first");
}

#[test]
fn a_pattern_that_is_not_one_is_said_piece_by_piece() {
    let ds = refused("\"A\" digits+");
    assert_eq!((ds[0].code, ds[0].message.as_str()), (Code::KnownAs, "`digits` is not a class of characters"));
    assert_eq!(ds[0].helps[0].message, "did you mean `digit`?");
    assert_eq!(ds[0].helps[0].edits[0].text, "digit");
    assert_eq!(messages(&refused("+ \"A\"")), ["`+` repeats nothing"]);
    assert_eq!(messages(&refused("digit+*")), ["`*` follows a repeat mark"]);
    assert_eq!(messages(&refused("\"\"")), ["an empty text matches everywhere"]);
    assert_eq!(messages(&refused("digit* \"x\"?")), ["this pattern can match nothing at all, so it matches every memo"]);
    assert_eq!(messages(&refused("\"A\" -> digit")), ["`->` is not part of a pattern"]);
    assert_eq!(messages(&refused("digits \"\"")).len(), 2, "every piece at fault is said, not only the first");
}

#[test]
fn a_code_pattern_has_to_fit_the_shape_of_its_rule() {
    let invoice = spelling("\"INV-\" digit+ \"-\" digit+");
    assert!(invoice.fits("inv-*") && invoice.fits("*") && invoice.fits("inv-*-*") && invoice.fits("*-*"), "{invoice:?}");
    assert!(!invoice.fits("inv") && !invoice.fits("bill-*") && !invoice.fits("*-x") && !invoice.fits("inv-*-*-*") && !invoice.fits("in*-*1*"), "a digit is not certainly a 1");
    assert!(spelling("\"Q\" digit \"-\" digit+").fits("q*-*"));
    assert!(spelling("\"check-\" digit+").fits("check-*"));
    assert!(!spelling("\"check\" digit+").fits("check-*"), "no dash is certain");
    assert!(!spelling("digit+ \"-INV\"").fits("inv-*"), "a number can come first");
    assert!(!spelling("\"INV\"? digit+").fits("inv*"), "the prefix may be absent");
    assert!(spelling("\"rent\"").fits("rent") && !spelling("\"rent\"").fits("rent-*"));
    assert!(spelling("\"INV-\" digit+ \"-FINAL\"").fits("inv-*-final") && !spelling("\"INV-\" digit+").fits("inv-*-final"));
}

#[test]
fn a_code_cannot_be_made_of_what_a_pattern_may_read_as_space() {
    let stray = |pattern: &str| spelling(pattern).stray().is_some();
    assert!(stray("\"INV \" digit+") && stray("\"INV-\" any+") && stray("\"INV-\" space"));
    assert!(!stray("\"INV-\" digit+ \"/\" alnum+"));
}

// ─── Globs ─────────────────────────────────────────────────────────────────

fn files(glob: &str, all: &[&str]) -> Vec<String> {
    let listing = |folder: &str| -> Vec<String> {
        let under = if folder.is_empty() { String::new() } else { format!("{folder}/") };
        let mut names: Vec<String> = all.iter().filter_map(|p| p.strip_prefix(under.as_str())).map(|rest| rest.split('/').next().unwrap().to_owned()).collect();
        names.dedup();
        names
    };
    Glob::parse(glob).unwrap().expand(&mut |folder| listing(folder))
}

#[test]
fn a_glob_names_files_by_stars_and_marks_within_a_segment_in_name_order() {
    let all = ["imports/chase-checking-2026-05.csv", "imports/chase-checking-2026-04.csv", "imports/chase-visa-2026-04.qfx", "imports/old/chase-checking-2020.csv", "notes.txt"];
    assert_eq!(files("imports/chase-checking-*.csv", &all), ["imports/chase-checking-2026-04.csv", "imports/chase-checking-2026-05.csv"]);
    assert_eq!(files("imports/chase-????-2026-04.*", &all), ["imports/chase-visa-2026-04.qfx"]);
    assert_eq!(files("imports/*/chase-*", &all), ["imports/old/chase-checking-2020.csv"], "a star stops at a `/`");
    assert_eq!(files("*/old/*.csv", &all), ["imports/old/chase-checking-2020.csv"]);
    assert_eq!(files("imports/nothing-*", &all), Vec::<String>::new());
    assert_eq!(files("notes.txt", &all), ["notes.txt"]);
    assert_eq!(files("*", &all), ["imports", "notes.txt"]);
}

#[test]
fn a_glob_stays_under_the_project_folder() {
    for (glob, why) in [("", "is empty"), ("/etc/*.csv", "is not relative"), ("../elsewhere/*.csv", "leaves the project folder"), ("a//b", "empty part"), ("\"x/*.csv", "never closed")] {
        assert!(Glob::parse(glob).unwrap_err().contains(why), "{glob}");
    }
}

// ─── Declared: sources and spellings ───────────────────────────────────────

const ACCOUNTS: &str = "base USD
commodity VTI : fund
entity me : person
entity chase : bank
  checking : deposit
  visa : credit-card
";

#[test]
fn a_book_declares_files_in_a_format_and_a_command_into_a_file() {
    let sync = "sync checking
  read    \"imports/chase-*.csv\"
  format  csv
    date    \"Posting Date\" \"MM/DD/YYYY\"
    amount  Amount

sync visa
  read \"imports/visa-*.qfx\"
  format ofx

sync prices
  run     quotes {units} --since {since} --year={year}   // a comment
  into    prices/{year}.ax
";
    let (book, declared) = read(&[("accounts.ax", ACCOUNTS), ("sync.ax", sync)]);
    assert_eq!(messages(&declared.diagnostics), Vec::<&str>::new());
    assert_eq!(messages(&check(&book)), Vec::<&str>::new());
    let names: Vec<&str> = declared.connectors.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["checking", "visa", "prices"]);
    let [checking, visa, prices] = declared.connectors.as_slice() else { panic!() };
    let Origin::Files { account, glob, reader: Reader::Csv(format) } = &checking.origin else { panic!("{checking:?}") };
    assert_eq!((book.place_name(*account), glob.text(), format.name.as_str()), ("checking", "imports/chase-*.csv", "csv"));
    assert!(matches!(&visa.origin, Origin::Files { reader: Reader::Ofx, .. }));
    let Origin::Command(run) = &prices.origin else { panic!("{prices:?}") };
    assert_eq!((run.program.as_str(), run.target(day("2026-04-16"))), ("quotes", "prices/2026.ax".to_owned()));
}

#[test]
fn a_source_names_a_format_the_book_declares() {
    let sync = "format chase\n  date Date\n  amount Amount\n\nsync checking\n  read \"x/*.csv\"\n  format chase\n";
    let (_, declared) = read(&[("accounts.ax", ACCOUNTS), ("sync.ax", sync)]);
    assert_eq!(messages(&declared.diagnostics), Vec::<&str>::new());
    assert!(matches!(&declared.connectors[0].origin, Origin::Files { reader: Reader::Csv(f), .. } if f.name == "chase"));
}

fn problems(sync: &str) -> Vec<Diagnostic> {
    let (_, declared) = read(&[("accounts.ax", ACCOUNTS), ("sync.ax", sync)]);
    assert!(declared.connectors.is_empty(), "a source with a problem is left out whole: {:?}", declared.connectors);
    declared.diagnostics
}

#[test]
fn the_account_of_a_source_is_an_account_of_yours_and_a_near_name_is_offered() {
    let ds = problems("sync chase\n  read \"x/*.csv\"\n  format ofx\n");
    assert_eq!(messages(&ds), ["`chase` is a party, not an account of yours"]);
    let ds = problems("sync chekcing\n  read \"x/*.csv\"\n  format ofx\n");
    assert_eq!(messages(&ds), ["no account is called `chekcing`"]);
    assert_eq!(ds[0].helps[0].message, "did you mean `checking`?");
    assert_eq!(ds[0].helps[0].edits[0].text, "checking");
}

#[test]
fn a_source_with_lines_missing_or_misplaced_says_how_to_write_it() {
    let one = |sync: &str| messages(&problems(sync)).into_iter().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(one("sync prices\n  run quotes\n"), ["`run` needs `into` beside it"]);
    assert_eq!(one("sync prices\n  into \"prices.ax\"\n"), ["`into` needs `run` beside it"]);
    assert_eq!(one("sync checking\n  read \"x/*.csv\"\n"), ["how are the files of `checking` read?"]);
    assert_eq!(one("sync checking\n  format ofx\n"), ["source `checking` has a format but no files"]);
    assert_eq!(one("sync checking\n"), ["source `checking` neither reads files nor runs a command"]);
    assert_eq!(one("sync checking\n  read \"x/*.csv\"\n  format ofx\n  run quotes\n"), ["a source reads files or runs a command, not both"]);
    assert_eq!(one("sync checking\n  read \"x/*.csv\"\n  read \"y/*.csv\"\n  format ofx\n"), ["`read` is said twice in this source"]);
    assert_eq!(one("sync checking\n  read\n  format ofx\n"), ["`read` needs a path"]);
    assert_eq!(one("sync checking\n  read a b\n  format ofx\n"), ["`read` takes one path, and this is another"]);
    assert_eq!(one("sync\n  read \"x\"\n"), ["a source needs a name"]);
    assert_eq!(one("sync prices\n  run\n  into \"p.ax\"\n"), ["`run` needs a command"]);
    let ds = problems("sync prices\n  run quotes\n  intoo \"p.ax\"\n");
    assert_eq!(ds[0].message, "`intoo` is not a line of a source");
    assert_eq!(ds[0].helps[0].edits[0].text, "into");
    let ds = problems("sync prices\n  run quotes\n");
    assert_eq!(ds[0].helps[0].message, "add `into \"prices/{year}.ax\"` under it: the file the output is for");
}

#[test]
fn a_formats_name_is_found_or_the_nearest_is_offered() {
    let ds = problems("sync checking\n  read \"x/*.csv\"\n  format ofxx\n");
    assert_eq!(ds[0].message, "no format is called `ofxx`");
    assert_eq!(ds[0].helps[0].edits[0].text, "ofx");
    let ds = problems("sync checking\n  read \"x/*.csv\"\n  format camt053\n");
    assert_eq!((ds[0].code, ds[0].message.as_str()), (Code::NotYet, "`camt053` is declared by std, but this version reads only OFX among the tagged exports"));
    let ds = problems("sync checking\n  read \"x/*.csv\"\n  format csv\n");
    assert_eq!(ds[0].message, "`format csv` is written with its lines under it");
    let ds = problems("sync checking\n  read \"x/*.csv\"\n  format csv\n    date Date\n");
    assert_eq!(ds[0].message, "this format has no `amount`", "the lines of an inline format are judged as a format's are");
}

#[test]
fn placeholders_are_the_four_and_each_in_its_place() {
    let one = |args: &str, into: &str| messages(&problems(&format!("sync prices\n  run quotes {args}\n  into {into}\n"))).into_iter().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(one("--year={yer}", "p.ax"), ["the argument `--year={yer}` has `{yer}`, which is not a placeholder; did you mean `{year}`?"]);
    assert_eq!(one("--units={units}", "p.ax"), ["the argument `--units={units}` has `{units}`, which is several words: it can only be an argument of its own"]);
    assert_eq!(one("{since", "p.ax"), ["the argument `{since` has a `{` that is never closed with `}`"]);
    assert_eq!(one("x", "p-{since}.ax"), ["the path `p-{since}.ax` has `{since}`, which is read from the file itself"]);
    assert_eq!(one("x", "../p.ax"), ["the path `../p.ax` leaves the project folder with `..`"]);
    assert_eq!(one("x", "prices/*.ax"), ["the path `prices/*.ax` names one file, so it has no `*` or `?`"]);
    assert_eq!(messages(&problems("sync prices\n  run {year} x\n  into p.ax\n")), ["the program is named plainly"]);
}

#[test]
fn a_command_is_filled_with_the_units_the_book_prices_and_the_day_after_the_file_ends() {
    let sync = "sync prices\n  run quotes {units} --since {since} --on={today} --year={year}\n  into \"prices/{year}.ax\"\n";
    let prices = "2026-01-20 VTI = 308.64 USD\n2026-02-10 EUR = 1.0912 USD\n\n2026-03-20 VTI = 304.88 USD\n";
    let (book, declared) = read(&[("accounts.ax", ACCOUNTS), ("sync.ax", sync), ("prices/2026.ax", prices)]);
    assert_eq!(messages(&declared.diagnostics), Vec::<&str>::new());
    let Origin::Command(run) = &declared.connectors[0].origin else { panic!() };
    let names = units(&book);
    assert_eq!(names, ["EUR", "VTI"], "the commodities the book prices, in name order");
    let today = day("2026-04-16");
    let arguments = |existing: Option<&str>| run.arguments(&Fill { units: &names, since: since(&book, existing), today });
    assert_eq!(arguments(Some(prices)), ["EUR", "VTI", "--since", "2026-03-21", "--on=2026-04-16", "--year=2026"]);
    assert_eq!(arguments(Some("// nothing dated yet\n")), ["EUR", "VTI", "--since", &book.begins.to_string(), "--on=2026-04-16", "--year=2026"]);
    assert_eq!(arguments(None)[2..4], ["--since".to_owned(), book.begins.to_string()]);
    assert_eq!(run.target(day("2027-01-02")), "prices/2027.ax");
}

#[test]
fn what_a_command_prints_is_added_without_changing_what_is_written() {
    let existing = "2026-03-20 VTI = 304.88 USD\n2026-03-20 EUR = 1.08 USD\n";
    let produced = "2026-03-20 VTI = 305.00 USD\n2026-03-21 VTI = 306.10 USD   // close\n2026-03-20 BND = 71.20 USD\nopening 03-25\n  VTI 3\n";
    assert_eq!(new_entries(existing, produced), "2026-03-21 VTI = 306.10 USD   // close\n2026-03-20 BND = 71.20 USD\nopening 03-25\n  VTI 3\n");
    assert_eq!(new_entries(produced, produced), "");
    assert_eq!(new_entries("", ""), "");
}

const PARTIES: &str = "base USD
entity me : person
entity chase : bank
  checking : deposit
entity trader-joes : grocer
  known-as \"TRADER JOE\"
entity safeway : grocer
entity joes-diner : merchant
entity diner : merchant
entity target, target-pharmacy : merchant
entity shell-gas : merchant
  known-as \"SHELL\"
entity shell-oil : merchant
  known-as \"SHELL\"
entity jo : person
";

fn who(declared: &Declared, book: &Book, memo: &str) -> Vec<String> {
    match declared.who(memo) {
        Who::Nobody => Vec::new(),
        Who::One(p) => vec![book.place_name(p).to_owned()],
        Who::Either(ps) => ps.iter().map(|p| book.place_name(*p).to_owned()).collect(),
    }
}

#[test]
fn a_party_is_known_by_its_own_words_at_word_boundaries_ignoring_case() {
    let (book, declared) = read(&[("book.ax", PARTIES)]);
    assert_eq!(messages(&declared.diagnostics), Vec::<&str>::new());
    assert_eq!(who(&declared, &book, "SAFEWAY #1234 SAN FRANCISCO"), ["safeway"]);
    assert_eq!(who(&declared, &book, "safeway"), ["safeway"]);
    assert_eq!(who(&declared, &book, "SAFEWAYS #1234"), Vec::<String>::new(), "a part of a word is not the word");
    assert_eq!(who(&declared, &book, "ZELLE TO JO 0412"), ["jo"]);
    assert_eq!(who(&declared, &book, "JOE'S PIZZA"), Vec::<String>::new());
    assert_eq!(who(&declared, &book, "THE JOES DINER 41"), ["joes-diner"], "the words of `joes-diner`");
    assert_eq!(who(&declared, &book, "chase.com PAYMENT"), ["chase"]);
}

#[test]
fn a_known_as_names_a_party_the_bank_spells_otherwise_and_beats_a_name() {
    let (book, declared) = read(&[("book.ax", PARTIES)]);
    assert_eq!(who(&declared, &book, "TRADER JOE'S #552"), ["trader-joes"]);
    assert_eq!(who(&declared, &book, "trader joe"), ["trader-joes"]);
    assert_eq!(who(&declared, &book, "TRADER JOE'S"), ["trader-joes"]);
    // `diner` is in the memo by its name, `trader-joes` by its `known-as`: the pattern is preferred.
    assert_eq!(who(&declared, &book, "TRADER JOE DINER"), ["trader-joes"]);
    // A party with a `known-as` is known by it alone.
    assert_eq!(who(&declared, &book, "TRADER-JOES"), Vec::<String>::new(), "`trader joes` is not `TRADER JOE`");
}

#[test]
fn the_longer_match_wins_and_equal_matches_are_ambiguous_and_named() {
    let (book, declared) = read(&[("book.ax", PARTIES)]);
    assert_eq!(who(&declared, &book, "TARGET #0212"), ["target"]);
    assert_eq!(who(&declared, &book, "TARGET PHARMACY #0212"), ["target-pharmacy"], "two names fit; the longer is the one");
    assert_eq!(who(&declared, &book, "SHELL OIL 57"), ["shell-gas", "shell-oil"], "two `known-as` read it equally");
}

#[test]
fn a_known_as_belongs_directly_under_an_entity_that_is_not_yours() {
    let book = "base USD\nentity me : person\n  known-as \"SAM\"\nentity chase : bank\n  checking : deposit\n    known-as \"CHK\"\naccount savings : deposit\n  known-as \"SAV\"\nentity amazon : merchant\n  known-as\n  known-as \"A\" digitz\n";
    let (_, declared) = read(&[("book.ax", book)]);
    assert_eq!(
        messages(&declared.diagnostics),
        [
            "`me` is yours: `known-as` says how memos spell a party you deal with",
            "`known-as` is read directly under an entity or a code rule",
            "`known-as` is read directly under an entity or a code rule",
            "`known-as` needs a pattern",
            "`digitz` is not a class of characters",
        ]
    );
}

const CODES: &str = "code inv-*\n  on client\n  known-as \"INV-\" digit+ \"-\" digit+\ncode check-*\n  known-as \"CHECK-\" digit+\ncode bill-* due-*\n  known-as \"B\" digit+\n";

#[test]
fn a_code_rules_known_as_is_the_code_in_lower_case_when_it_fits_the_rule() {
    let (_, declared) = read(&[("book.ax", PARTIES), ("codes.ax", CODES)]);
    let found = |texts: &[&str]| declared.code_in(texts);
    assert_eq!(found(&["HALCYON LLC PMT INV-2026-01 PPD"]), Carried::One("inv-2026-01".into()));
    assert_eq!(found(&["PMT", "ref inv-2026-01"]), Carried::One("inv-2026-01".into()), "the payee, then the memo");
    assert_eq!(found(&["SAFEWAY #1234"]), Carried::None);
    assert_eq!(found(&["INV-2026-01 INV-2026-02"]), Carried::One("inv-2026-01".into()), "the first reading of a pattern is its leftmost");
    assert_eq!(found(&["INV-2026-01", "INV-2026-02"]), Carried::Either(vec!["inv-2026-01".into(), "inv-2026-02".into()]));
    assert_eq!(found(&["INV-2026-01", "INV-26-1"]), Carried::One("inv-2026-01".into()), "the longer reading wins");
    let diagnostics = messages(&declared.diagnostics);
    assert_eq!(diagnostics, ["this can read a code that `bill-*` or `due-*` does not fit"]);
    assert_eq!(found(&["B12"]), Carried::None, "a pattern that does not fit its rule is not read");
}

#[test]
fn a_code_pattern_that_can_read_a_space_is_said() {
    let book = "code inv-*\n  known-as \"INV-\" space digit+\ncode x-*\n  known-as \"X-\" any+\n";
    let (_, declared) = read(&[("book.ax", book)]);
    let ds = &declared.diagnostics;
    assert_eq!(messages(ds), ["this can read a character a code is not made of", "this can read a character a code is not made of"]);
    assert!(ds.iter().all(|d| d.code == Code::KnownAs && d.severity == Severity::Error));
}

// ─── Recognition ───────────────────────────────────────────────────────────

const SHOP: &str = "base USD
entity me : person
entity chase : bank
  checking : deposit
entity greystar : landlord
entity equinox : gym
entity trader-joes : grocer
  known-as \"TRADER JOE\"
entity safeway : grocer
entity halcyon : client
  purpose design
entity shell-gas : merchant
  known-as \"SHELL\"
entity shell-oil : merchant
  known-as \"SHELL\"
entity sunset : merchant

purpose design

contract flat with greystar
  900 USD monthly on 1 from checking
  from 2026-01-01

contract gym with equinox
  900 USD monthly on 1 from checking
  from 2026-01-01

code inv-*
  on client
  known-as \"INV-\" digit+ \"-\" digit+
";

const MARCH: &str = "opening 01
  checking 5_000 USD
01 flat
01 gym
03 halcyon owes me ^inv-2026-02 due 30d
  300 USD #design
04 checking -> safeway 40.00 USD
";

fn shop() -> (Book, Declared) {
    let (book, declared) = read(&[("book.ax", SHOP), ("journal/2026/03.ax", MARCH)]);
    assert_eq!(messages(&declared.diagnostics), Vec::<&str>::new());
    assert!(book.diagnostics.iter().all(|d| d.severity != Severity::Error), "{:?}", messages(&book.diagnostics));
    (book, declared)
}

fn row(on: &str, cents: i64, payee: &str, memo: &str) -> Observation {
    Observation { day: day(on), amount: Qty(cents), payee: payee.into(), memo: memo.into(), id: None, balance: None, line: 0 }
}

fn text(book: &Book, outcome: &Outcome) -> String {
    render(&outcome.proposals, "checking", "USD", book.scale(book.base))
}

#[test]
fn rows_the_book_holds_are_left_alone_and_the_rest_are_read_against_it() {
    let (book, declared) = shop();
    let checking = book.place("checking").unwrap();
    let rows = vec![
        row("2026-03-05", -4000, "", "SAFEWAY #1234"),
        row("2026-03-12", -6138, "", "TRADER JOE'S #552 SAN FRANCISCO"),
        row("2026-03-14", -4280, "", "SUNSET TRUE VALUE #031"),
        row("2026-03-15", -1500, "", "WHO KNOWS"),
        row("2026-03-16", 30_000, "", "HALCYON LLC PMT INV-2026-02 PPD"),
    ];
    let outcome = propose(&book, &declared, checking, rows);
    assert_eq!(outcome.held, 1, "the 40.00 at Safeway is in the book, a day late");
    assert_eq!(
        text(&book, &outcome),
        "2026-03-12 checking -> trader-joes 61.38 USD
2026-03-14 checking -> sunset 42.80 USD \"SUNSET TRUE VALUE #031\"
2026-03-15 checking -> ? 15.00 USD \"WHO KNOWS\"
2026-03-16 checking <- halcyon 300.00 USD ^inv-2026-02
"
    );
    assert!(outcome.proposals.iter().all(|p| p.doubts.is_empty()));
}

#[test]
fn a_party_whose_kind_gives_the_line_its_purpose_leaves_the_memo_out_and_one_that_does_not_keeps_it() {
    let (book, declared) = shop();
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), vec![row("2026-03-12", -6138, "", "TRADER JOE'S #552"), row("2026-03-13", -1000, "", "SUNSET #1")]);
    let flows: Vec<&Written> = outcome.proposals.iter().map(|p| &p.written).collect();
    assert_eq!(flows[0], &Written::Flow { party: Some("trader-joes".into()), code: None, described: false }, "a grocer is paid for groceries");
    assert_eq!(flows[1], &Written::Flow { party: Some("sunset".into()), code: None, described: true }, "a merchant is not paid for anything in particular");
}

#[test]
fn a_row_that_keeps_a_planned_occurrence_is_written_as_the_occurrence() {
    let (book, declared) = shop();
    let checking = book.place("checking").unwrap();
    // April's rent and gym are planned at 900.00 each on the 1st; this row names the landlord.
    let outcome = propose(&book, &declared, checking, vec![row("2026-04-02", -90_000, "", "GREYSTAR PROPERTY MGMT RENT")]);
    assert_eq!(outcome.proposals[0].written, Written::Occurrence { contract: "flat".into() });
    assert_eq!(text(&book, &outcome), "2026-04-02 flat\n");
    // Three days late is as far as the grace goes, and the amount has to be the same.
    let outcome = propose(&book, &declared, checking, vec![row("2026-04-04", -90_000, "", "GREYSTAR"), row("2026-04-08", -90_000, "", "GREYSTAR"), row("2026-04-01", -89_900, "", "GREYSTAR")]);
    assert_eq!(text(&book, &outcome).lines().next(), Some("2026-04-04 flat"));
    assert!(outcome.proposals[1..].iter().all(|p| matches!(p.written, Written::Flow { .. })));
}

#[test]
fn each_planned_occurrence_is_kept_by_one_row() {
    let (book, declared) = shop();
    let rows = vec![row("2026-04-01", -90_000, "", "GREYSTAR"), row("2026-04-01", -90_000, "", "GREYSTAR"), row("2026-04-01", -90_000, "", "GREYSTAR")];
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), rows);
    // The amount and the day are what an occurrence is kept by: the landlord's own is preferred, and the second row
    // keeps the one that is left. A third has none to keep.
    assert_eq!(text(&book, &outcome), "2026-04-01 flat\n2026-04-01 gym\n2026-04-01 checking -> greystar 900.00 USD\n");
}

#[test]
fn occurrences_that_fit_equally_are_said_and_nothing_is_guessed() {
    let (book, declared) = shop();
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), vec![row("2026-04-01", -90_000, "", "ACH DEBIT 0401")]);
    assert_eq!(outcome.proposals[0].doubts, [Doubt::Occurrences(vec!["flat".into(), "gym".into()])]);
    assert!(matches!(outcome.proposals[0].written, Written::Flow { party: None, .. }));
    // Naming the party settles it: the occurrence of its contract.
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), vec![row("2026-04-01", -90_000, "", "EQUINOX 0401")]);
    assert_eq!(outcome.proposals[0].written, Written::Occurrence { contract: "gym".into() });
}

#[test]
fn parties_named_equally_are_listed_with_the_known_as_that_would_tell_them_apart() {
    let (book, declared) = shop();
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), vec![row("2026-03-20", -3000, "SHELL OIL 57", "")]);
    assert_eq!(outcome.proposals[0].doubts, [Doubt::Parties { names: vec!["shell-gas".into(), "shell-oil".into()], known_as: "SHELL OIL".into() }]);
    assert_eq!(text(&book, &outcome), "2026-03-20 checking -> ? 30.00 USD \"SHELL OIL 57\"\n");
    assert!(outcome.groups.is_empty(), "it is not unrecognized, it is in doubt");
}

#[test]
fn memos_nobody_is_named_in_are_grouped_by_their_first_words_with_the_line_that_would_name_them() {
    let (book, declared) = shop();
    let rows = vec![
        row("2026-03-20", -100, "", "TRADER JOES #552"),
        row("2026-03-21", -200, "", "KRAKEN HOLDINGS 4821"),
        row("2026-03-22", -300, "", "kraken holdings 77"),
        row("2026-03-23", -400, "", "SUNSETT #3"),
        row("2026-03-24", -500, "", "4821 NUMBERS FIRST"),
    ];
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), rows);
    assert_eq!(
        outcome.groups,
        [
            Group { prefix: "KRAKEN HOLDINGS".into(), rows: 2, advice: Advice::Declare { name: "kraken-holdings".into(), spelled: false } },
            Group { prefix: "SUNSETT".into(), rows: 1, advice: Advice::Under { party: "sunset".into() } },
            Group { prefix: "4821 NUMBERS FIRST".into(), rows: 1, advice: Advice::Declare { name: "4821-numbers-first".into(), spelled: false } },
        ]
    );
    // A name that the memo would not be read by (an apostrophe splits its words) comes with the line that does.
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), vec![row("2026-03-20", -100, "", "DANNY'S DINER #4")]);
    assert_eq!(outcome.groups[0].advice, Advice::Declare { name: "dannys-diner".into(), spelled: true });
}

#[test]
fn the_proposal_ends_with_the_banks_balance_after_its_latest_row() {
    let (book, declared) = shop();
    let mut a = row("2026-03-20", -100, "", "KRAKEN");
    let mut b = row("2026-03-22", -200, "", "KRAKEN");
    (a.balance, b.balance) = (Some(Qty(490_000)), Some(Qty(489_800)));
    let outcome = propose(&book, &declared, book.place("checking").unwrap(), vec![b, a]);
    assert_eq!(text(&book, &outcome).lines().last(), Some("2026-03-22 checking = 4_898.00 USD"));
}

// ─── Sam's book ────────────────────────────────────────────────────────────

fn sam() -> (Book, Declared) {
    let files = axiom_model::project(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/11-sam")).unwrap();
    let sources: Vec<Source<'_>> = files.iter().map(|(p, t)| Source { path: p, text: t }).collect();
    let book = Book::read(&sources);
    let declared = Declared::of(&book);
    (book, declared)
}

#[test]
fn sams_sources_and_spellings_are_all_read() {
    let (book, declared) = sam();
    assert_eq!(messages(&declared.diagnostics), Vec::<&str>::new());
    assert_eq!(messages(&check(&book)), Vec::<&str>::new());
    let names: Vec<&str> = declared.connectors.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["checking", "visa", "prices"]);
    assert_eq!(declared.who("TRADER JOE'S #552 SAN FRANCISCO CA"), Who::One(book.place("trader-joes").unwrap()));
    assert_eq!(declared.who("SAFEWAY #1234"), Who::One(book.place("safeway").unwrap()));
    assert_eq!(declared.code_in(&["HALCYON LLC ACH PMT INV-2026-02 PPD"]), Carried::One("inv-2026-02".into()));
    assert!(book.sources.iter().all(|(path, _)| !path.ends_with(".csv")), "an export is not a source of the book");
}

#[test]
fn a_dry_sync_of_sams_checking_export_proposes_what_the_journal_says_by_hand() {
    let (book, declared) = sam();
    let checking = declared.connectors.iter().find(|c| c.name == "checking").unwrap();
    let Origin::Files { account, glob, reader: Reader::Csv(format) } = &checking.origin else { panic!("{checking:?}") };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/11-sam");
    let found = glob.expand(&mut |folder| std::fs::read_dir(dir.join(folder)).map(|d| d.filter_map(Result::ok).map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default());
    assert_eq!(found, ["imports/chase-checking-2026-04.csv"]);
    let rows = read_csv(format, &std::fs::read_to_string(dir.join(&found[0])).unwrap(), book.scale(book.base)).unwrap();
    assert_eq!(rows.len(), 9);
    let outcome = propose(&book, &declared, *account, rows);
    assert_eq!(outcome.held, 1, "the March 31 paycheck is in the journal");
    assert_eq!(outcome.groups, [Group { prefix: "SUNSET HARDWARE".into(), rows: 1, advice: Advice::Declare { name: "sunset-hardware".into(), spelled: false } }]);
    assert_eq!(
        text(&book, &outcome),
        "2026-04-14 checking <- halcyon 2_400.00 USD ^inv-2026-02
2026-04-10 checking -> ? 42.80 USD \"SUNSET HARDWARE #0312 SAN FRANCISCO CA\"
2026-04-09 checking -> trader-joes 23.15 USD
2026-04-06 checking -> safeway 97.46 USD
2026-04-03 checking -> trader-joes 61.38 USD
2026-04-01 lease
2026-04-01 mortgage
2026-04-01 flat
2026-04-14 checking = 12_451.51 USD
"
    );
}
