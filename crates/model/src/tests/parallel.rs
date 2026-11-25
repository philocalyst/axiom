//! Reading a book on one thread or many: the files are read side by side and joined in their order, so every id and every
//! list is what one reader reading the files in turn makes.

use std::path::Path;

use axiom_core::par;

use super::*;

/// Everything a book says of what it read, as lines of text, so that two books can be told apart or not.
fn said(book: &Book) -> Vec<String> {
    let f = &book.flows;
    let mut said = vec![format!("{:?}", f.day), format!("{:?}", f.from), format!("{:?}", f.to), format!("{:?}", f.unit), format!("{:?}", f.purpose), format!("{:?}", f.modality), format!("{:?}", f.amount), format!("{:?}", f.tie), format!("{:?}", f.source)];
    said.extend(book.lines.iter().map(|line| format!("line {line:?}")));
    said.extend(book.codes.iter().map(|code| format!("code {code}")));
    said.extend(book.asserts.iter().map(|assert| format!("assert {assert:?}")));
    said.extend(book.verdicts.iter().map(|verdict| format!("verdict {verdict:?}")));
    said.extend(book.prices.iter().map(|price| format!("price {price:?}")));
    said.extend(book.acquisitions.iter().map(|acquisition| format!("acquisition {acquisition:?}")));
    said.extend(book.disposals.iter().map(|disposal| format!("disposal {disposal:?}")));
    said.extend(book.transfers.iter().map(|transfer| format!("transfer {transfer:?}")));
    said.extend(book.splits.iter().map(|split| format!("split {split:?}")));
    said.extend(book.gains.iter().map(|gain| format!("gain {gain:?}")));
    said.extend(book.shifts.iter().map(|shift| format!("shift {shift:?}")));
    said.extend(book.measures.iter().map(|measure| format!("measure {measure:?}")));
    said.extend(book.occurrences.iter().map(|occurrence| format!("occurrence {occurrence:?}")));
    said.extend(book.claims.iter().map(|claim| format!("claim {claim:?}")));
    said.push(format!("{:?} {:?}", book.begins, book.frontier));
    said.extend(book.diagnostics.iter().map(|diagnostic| format!("diagnostic {diagnostic:?}")));
    said
}

/// `sources` read on one thread, and on `workers` threads: what each says.
fn read_on(workers: usize, files: &[(&str, &str)]) -> Vec<String> {
    let sources: Vec<Source<'_>> = files.iter().map(|&(path, text)| Source { path, text }).collect();
    said(&Book::read_on(workers, &sources))
}

#[test]
fn the_book_of_every_example_is_the_same_on_one_thread_and_on_many() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut names: Vec<String> = std::fs::read_dir(&root).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).filter(|name| !name.starts_with('.')).collect();
    names.sort();
    assert!(names.len() >= 11, "{names:?}");
    for name in names {
        let path = root.join(&name);
        let files = if path.is_dir() { crate::project(&path).unwrap() } else { vec![(name.clone(), std::fs::read_to_string(&path).unwrap())] };
        // A folder of no sources is not a book: `01-first-steps/` holds only what the one-file book prints.
        if files.is_empty() {
            continue;
        }
        let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
        let alone = read_on(1, &files);
        assert!(alone.iter().any(|said| said.starts_with("line ")), "{name} has written lines");
        for workers in [2, 3, 11, 64] {
            assert_eq!(read_on(workers, &files), alone, "{name} on {workers} threads");
        }
    }
}

const ACCOUNTS: &str = "base USD
use std

entity me : person
  checking : deposit
entity cafe #dining
entity plumber #repair
entity ben : tenant
";

/// The lines of four files, which share codes: `^check-1041` and `^rent` are written in the first and settled in the
/// second, `^lunch` is carried by lines of both, and `^deposit` is first carried by the second.
const JANUARY: &str = "opening 01
  checking 1_000 USD
05 checking -> plumber (350 USD) ^check-1041
06 ben owes me 100 USD ^rent
07 checking -> cafe 5 USD ^lunch
";

const FEBRUARY: &str = "05 ^check-1041 settled
06 checking -> cafe 6 USD ^lunch
07 checking <- ben 100 USD ^rent
08 ben owes me 50 USD ^deposit
";

const MARCH: &str = "05 ^deposit waived
06 checking -> cafe 7 USD ^lunch
";

const FILES: [(&str, &str); 4] = [("accounts.ax", ACCOUNTS), ("journal/2026/01.ax", JANUARY), ("journal/2026/02.ax", FEBRUARY), ("journal/2026/03.ax", MARCH)];

#[test]
fn codes_and_lines_are_numbered_in_the_order_of_the_files_whichever_reads_first() {
    let sources: Vec<Source<'_>> = FILES.iter().map(|&(path, text)| Source { path, text }).collect();
    for workers in [1, 2, 4, 64] {
        let book = Book::read_on(workers, &sources);
        assert_eq!(errors(&book), Vec::<String>::new(), "{workers} threads");
        assert_eq!(book.codes, ["check-1041", "rent", "lunch", "deposit"], "{workers} threads: interned as the files first carry them");
        let carried: Vec<(String, &str)> = (0..book.flows.len()).filter_map(|row| Some((book.flows.day[row].to_string(), book.codes[book.line(row).code? as usize].as_str()))).collect();
        let want = [("2026-01-05", "check-1041"), ("2026-01-07", "lunch"), ("2026-02-05", "check-1041"), ("2026-02-05", "check-1041"), ("2026-02-06", "lunch"), ("2026-02-07", "rent"), ("2026-03-06", "lunch")];
        assert_eq!(carried, want.map(|(day, code)| (day.to_owned(), code)), "{workers} threads: each row's line carries the code of its text");
        for row in (0..book.flows.len()).filter(|&row| book.line(row).code.is_some()) {
            let (line, code) = (book.line(row), &book.codes[book.line(row).code.unwrap_or_default() as usize]);
            assert!(book.text(line.at).contains(&format!("^{code}")), "{workers} threads: row {row} is a line that carries ^{code}, not {:?}", book.text(line.at));
        }
        let claims: Vec<(&str, Option<&str>)> = book.claims.iter().map(|claim| (book.place_name(claim.debtor), claim.code.map(|code| book.codes[code as usize].as_str()))).collect();
        assert_eq!(claims, [("ben", Some("rent")), ("ben", Some("deposit"))], "{workers} threads");
        assert_eq!(said(&book), read_on(1, &FILES), "{workers} threads");
    }
}

/// The files of a book too large for its rows to be made, joined and put in order by one worker: months of plain flows,
/// pending checks settled in the month after, `?` amounts, legs, trades, sales that no price values, and a statement that
/// disagrees, every `^code` carried by lines of two files.
fn months() -> Vec<(String, String)> {
    let accounts = "base USD
use std

purpose network-fee
entity chase : bank
  checking : deposit
  cash : cash
  savings : deposit
  schwab : brokerage
entity cafe #dining
entity plumber #repair
entity network-fees #network-fee

commodity VTI : fund
  precision 4
";
    let mut files = vec![("accounts.ax".to_owned(), accounts.to_owned())];
    for month in 0..48 {
        let (year, number) = (2020 + month / 12, month % 12 + 1);
        let mut text = String::new();
        for group in 0..3_200 {
            let day = 1 + group % 27;
            text += &format!("{day:02} checking -> cafe {}.{:02} USD\n", 3 + group % 40, group % 100);
            if group % 7 == 0 {
                text += &format!("{day:02} checking -> plumber ({} USD) ^chk-{month}-{group}\n", 10 + group);
                if month > 0 {
                    text += &format!("{day:02} ^chk-{}-{group} settled\n", month - 1);
                }
            }
            if group % 11 == 0 {
                text += &format!("{day:02} checking -> cash ? USD\n");
            }
            if group % 5 == 0 {
                text += &format!("{day:02} checking -> schwab 3 VTI @ 100.00 USD\n");
            }
            if group % 17 == 0 {
                text += &format!("{day:02} checking -> savings 10 USD\n");
            }
            if group % 13 == 0 {
                text += &format!("{day:02} schwab 1 VTI -> network-fees\n");
            }
            if group % 3 == 0 {
                text += &format!("{day:02} checking -> cafe 90 USD\n  -> plumber 30 USD\n");
            }
        }
        if month % 9 == 0 {
            text += "28 savings = 1 USD\n";
        }
        files.push((format!("journal/{year}/{number:02}.ax"), text));
    }
    files
}

#[test]
fn a_large_book_is_the_same_on_one_thread_and_on_many() {
    let files = months();
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), text.as_str())).collect();
    let alone = read_on(1, &files);
    // Every shape the stretches of rows are made of is there, and said.
    let sources: Vec<Source<'_>> = files.iter().map(|&(path, text)| Source { path, text }).collect();
    let book = Book::read_on(1, &sources);
    assert!(book.flows.len() > 11 * par::LIGHT, "{} rows", book.flows.len());
    let said: Vec<&str> = book.diagnostics.iter().map(|diagnostic| diagnostic.message.as_str()).collect();
    for want in ["VTI has no price in USD by", "nothing says how much moved", "the statement says 1.00 USD"] {
        assert!(said.iter().any(|message| message.contains(want)), "no diagnostic says `{want}`: {:?}", &said[..said.len().min(4)]);
    }
    for workers in [2, 3, 11, 64] {
        assert_eq!(read_on(workers, &files), alone, "{workers} threads");
    }
}

/// A book of rows enough for several workers, in which a house is paid for under `capital` now and then, one row among
/// thousands, and one flow is only pending.
#[test]
fn what_is_paid_for_an_asset_among_many_rows_is_the_same_on_one_thread_and_on_many() {
    let mut text = format!("{GARAGE}2024-01-01 checking <- tenant-a 9_000_000 USD\n");
    for n in 0..4 * par::LIGHT {
        let day = Day(19_800 + (n % 700) as i32);
        text += &format!("{day} checking -> roofer {}.{:02} USD\n", 1 + n % 90, n % 100);
        if n % 20_000 == 0 {
            text += &format!("{day} checking -> roofer {}00 USD #improvement of house\n", 1 + n % 9);
        }
    }
    text += "2030-12-31 checking -> roofer (5 USD)\n";
    let files = [("garage.ax", text.as_str())];
    let alone = read_on(1, &files);
    let sources: Vec<Source<'_>> = files.iter().map(|&(path, text)| Source { path, text }).collect();
    let book = Book::read_on(1, &sources);
    assert_eq!(errors(&book), Vec::<String>::new());
    assert!(book.flows.len() > 3 * par::LIGHT, "{} rows", book.flows.len());
    assert_eq!(book.acquisitions.len(), 7, "the house was paid for at seven rows");
    assert_eq!(book.frontier, Day(19_800 + 699), "a pending flow of 2030 does not move where the books end");
    for workers in [2, 3, 11, 64] {
        assert_eq!(read_on(workers, &files), alone, "{workers} threads");
    }
}
