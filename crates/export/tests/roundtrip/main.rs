//! The way back is the contract: every example book is written in every dialect and read again, and the text is held to
//! the rules of double entry and to Axiom's own balances.
//!
//! 1. every transaction balances in each commodity it weighs in, by beancount's rule (a posting with a cost weighs its
//!    units at the cost, with only a price at the price, else as they are), exactly, with no rounding of any weight, and
//!    a price is in the currency of the cost beside it;
//! 2. every statement written as a balance check holds in the postings read back;
//! 3. every owned place holds in the file what it holds in Axiom, in every commodity;
//! 4. the text is the ledger the projection made: the same transactions, postings and notes.

mod reader;

use std::collections::BTreeMap;
use std::path::Path;

use axiom_engine::{Admit, Positions};
use axiom_export::{Chart, Dialect, Posting as Projected, export, project};
use axiom_model::{Book, Source};
use axiom_syntax::Severity;

use reader::{Number, Posting, Read, read, weigh};

/// Every example book, by its name: a folder is a project, a file is a book of its own.
fn examples() -> Vec<(String, Book)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut names: Vec<String> = std::fs::read_dir(&root).expect("the examples folder is there").map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
        .into_iter()
        .filter(|name| !name.starts_with('.'))
        .map(|name| {
            let path = root.join(&name);
            let files = if path.is_dir() { axiom_model::project(&path).expect("a project reads") } else { vec![(name.clone(), std::fs::read_to_string(&path).expect("an example reads"))] };
            let sources: Vec<Source<'_>> = files.iter().map(|(path, text)| Source { path, text }).collect();
            (name, Book::read(&sources))
        })
        .collect()
}

/// Every transaction balances: its weights add to nothing, exactly, in each commodity. A price beside a cost is in the
/// cost's currency, and an amount has no places its commodity does not count.
fn balanced(book: &Book, read: &Read) -> Result<(), String> {
    for transaction in &read.transactions {
        let mut sums: BTreeMap<String, i128> = BTreeMap::new();
        for posting in &transaction.postings {
            let fail = |why: String| format!("line {}: {why}", transaction.line);
            let unit = book.unit(&posting.amount.commodity).ok_or_else(|| fail(format!("`{}` is no commodity of the book", posting.amount.commodity)))?;
            if posting.amount.number.at(book.scale(unit) as u32).is_none() {
                return Err(fail(format!("{} has places {} does not count", posting.amount.number.mantissa, posting.amount.commodity)));
            }
            if let (Some(cost), Some(price)) = (&posting.cost, &posting.price)
                && cost.rate.amount.commodity != price.amount.commodity
            {
                return Err(fail(format!("cost and price currencies must match: {} != {}", cost.rate.amount.commodity, price.amount.commodity)));
            }
            let (commodity, weight) = weigh(posting);
            *sums.entry(commodity).or_default() += weight;
        }
        if let Some((commodity, left)) = sums.iter().find(|(_, left)| **left != 0) {
            return Err(format!("line {}: {left}e-24 {commodity} left over in `{}`", transaction.line, transaction.header));
        }
    }
    Ok(())
}

/// Every statement written as a check holds. Beancount checks a `balance` as its day begins, and the others an
/// assertion once everything above it in the file is in.
fn asserted(read: &Read, dialect: Dialect) -> Result<usize, String> {
    let mut checked = 0;
    for balance in &read.balances {
        let held = read.held(&balance.account, &balance.amount.commodity, balance.day, false);
        if !held.is(balance.amount.number) {
            return Err(format!("line {}: {} holds {} {}, not {}", balance.line, balance.account, held.mantissa, balance.amount.commodity, balance.amount.number.mantissa));
        }
        checked += 1;
    }
    let mut running: BTreeMap<(String, String), i128> = BTreeMap::new();
    for transaction in &read.transactions {
        for posting in &transaction.postings {
            let held = running.entry((posting.account.clone(), posting.amount.commodity.clone())).or_default();
            *held += posting.amount.number.at(12).expect("an amount has fewer places than twelve");
            if let Some(asserted) = &posting.asserted {
                let held = Number { mantissa: *held, scale: 12 };
                if !held.is(asserted.number) {
                    return Err(format!("line {}: {} holds {} {}, not {}", transaction.line, posting.account, held.mantissa, asserted.commodity, asserted.number.mantissa));
                }
                checked += 1;
            }
        }
    }
    assert!(dialect == Dialect::Beancount || read.balances.is_empty(), "only beancount has balance directives");
    Ok(checked)
}

/// Every owned place holds in the file what Axiom says it holds at the frontier.
fn agreeing(book: &Book, read: &Read) -> Result<(), String> {
    let chart = Chart::new(book).map_err(|e| e.to_string())?;
    let positions = Positions::new(&book.flows, Admit::ACTUAL);
    let mut expected: BTreeMap<(String, String), Number> = BTreeMap::new();
    for key in positions.keys().iter().filter(|key| book.owned(key.place)) {
        let held = positions.balance(key.place, key.unit, book.frontier);
        if !held.is_zero() {
            expected.insert((chart.own(key.place).to_string(), book.unit_name(key.unit).to_owned()), Number { mantissa: held.0 as i128, scale: book.scale(key.unit) as u32 });
        }
    }
    let owned = |account: &str| account.starts_with("Assets:") || account.starts_with("Liabilities:");
    let found: BTreeMap<_, _> = read.totals().into_iter().filter(|((account, _), _)| owned(account)).collect();
    for (key, number) in &expected {
        match found.get(key) {
            Some(got) if got.is(*number) => {}
            got => return Err(format!("{} holds {:?} {} in the file, and {} quanta in Axiom", key.0, got.map(|n| n.mantissa), key.1, number.mantissa)),
        }
    }
    match found.keys().find(|key| !expected.contains_key(*key)) {
        Some(key) => Err(format!("{} holds {} in the file, and nothing in Axiom", key.0, key.1)),
        None => Ok(()),
    }
}

/// The text is the ledger the projection made.
fn faithful(book: &Book, read: &Read, dialect: Dialect) -> Result<(), String> {
    let ledger = project(book).map_err(|e| e.to_string())?;
    // A check is a transaction of its own in ledger and hledger: a zero posting that asserts.
    let written: Vec<_> = read.transactions.iter().filter(|t| t.postings.iter().all(|p| p.asserted.is_none())).collect();
    if written.len() != ledger.entries.len() {
        return Err(format!("{} transactions are written, and the ledger has {}", written.len(), ledger.entries.len()));
    }
    for (read, made) in written.into_iter().zip(&ledger.entries) {
        let same = |read: &Posting, made: &Projected| {
            let amount = made.amount.display(book.scale(made.unit)).to_string();
            read.account == made.account.to_string() && read.amount.commodity == book.unit_name(made.unit) && read.amount.number.is(Number::parse(&amount).expect("a written amount is a number"))
        };
        if read.day != made.day || read.postings.len() != made.postings.len() || !read.postings.iter().zip(&made.postings).all(|(a, b)| same(a, b)) {
            return Err(format!("line {}: not the postings of the ledger's transaction", read.line));
        }
        let notes: Vec<(String, String)> = made.notes.iter().map(|note| (note.key.name().to_owned(), note.value.clone())).collect();
        if read.notes != notes {
            return Err(format!("line {}: notes {:?}, not {notes:?}", read.line, read.notes));
        }
    }
    let checks = ledger.checks.iter().filter(|check| check.holds).count();
    let expected = if dialect == Dialect::Beancount { read.balances.len() } else { read.transactions.iter().flat_map(|t| &t.postings).filter(|p| p.asserted.is_some()).count() };
    if checks != expected {
        return Err(format!("{checks} statements hold, and {expected} are written as checks"));
    }
    Ok(())
}

#[test]
fn every_example_leaves_in_every_dialect_balanced_and_agreeing_with_axiom() {
    let mut failures = Vec::new();
    for (name, book) in examples() {
        let errors = book.diagnostics.iter().filter(|d| d.severity == Severity::Error).count();
        for dialect in Dialect::ALL {
            let result = export(&book, dialect).map_err(|e| e.to_string()).and_then(|text| {
                let read = read(&text, dialect)?;
                balanced(&book, &read)?;
                asserted(&read, dialect)?;
                agreeing(&book, &read)?;
                faithful(&book, &read, dialect)?;
                if errors == 0 && read.disagreeing > 0 {
                    return Err(format!("{} statements are commented out of a book that reads cleanly", read.disagreeing));
                }
                Ok(())
            });
            if let Err(why) = result {
                failures.push(format!("{name} as {}: {why}", dialect.name()));
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_investors_lots_leave_with_their_cost_and_day() {
    let (_, book) = examples().into_iter().find(|(name, _)| name == "06-investor").expect("the investor is an example");
    let text = export(&book, Dialect::Beancount).expect("the investor leaves");
    let read = read(&text, Dialect::Beancount).expect("the text reads");
    let posting = |predicate: &dyn Fn(&Posting) -> bool| read.transactions.iter().flat_map(|t| &t.postings).find(|p| predicate(p)).cloned();
    let opened = posting(&|p| p.amount.commodity == "VTI" && p.cost.as_ref().is_some_and(|cost| cost.bought.is_some())).expect("a lot older than the ledger is opened");
    assert_eq!(opened.cost.expect("it has a cost").bought.map(|day| day.to_string()), Some("2020-05-11".to_owned()));
    let sold = posting(&|p| p.amount.commodity == "UNH" && p.amount.number.mantissa < 0).expect("UNH is sold");
    assert!(sold.cost.is_some() && sold.price.is_some(), "a sale names the lot it relieves and the price it fetched");
    let swapped = posting(&|p| p.amount.commodity == "BTC" && p.amount.number.mantissa < 0).expect("BTC is swapped for ETH");
    assert!(swapped.price.is_none(), "a lot sold for another commodity is balanced by its cost and gain, and has no price");
    assert!(read.transactions.iter().flat_map(|t| &t.postings).any(|p| p.cost.as_ref().is_some_and(|c| c.rate.total)), "a lot whose cost a unit is no decimal is written at its total");
    let split = read.transactions.iter().find(|t| t.header.contains("split")).expect("FAST splits");
    let [out, back] = &split.postings[..] else { panic!("a split takes the lot out and puts it back") };
    assert_eq!((out.amount.number.mantissa < 0, back.amount.number.mantissa > 0), (true, true));
    assert_eq!(weigh(out).1 + weigh(back).1, 0, "the same total cost");
}

#[test]
fn a_statement_the_books_disagree_with_is_a_comment() {
    let (_, book) = examples().into_iter().find(|(name, _)| name == "03-violations.ax").expect("the violations are an example");
    let text = export(&book, Dialect::Beancount).expect("the violations leave");
    let read = read(&text, Dialect::Beancount).expect("the text reads");
    assert_eq!(read.balances.len() + read.disagreeing, book.asserts.len(), "every statement is a check or a comment");
}

#[test]
fn the_checks_catch_a_posting_a_statement_and_a_balance_that_are_wrong() {
    let all = examples();
    assert!(all.len() >= 11, "every example is read");
    let (_, book) = all.into_iter().find(|(name, _)| name == "01-first-steps.ax").expect("the first steps are an example");
    let text = export(&book, Dialect::Beancount).expect("the first steps leave");
    let altered = |from: &str, to: &str, all: bool| {
        let text = if all { text.replace(from, to) } else { text.replacen(from, to, 1) };
        read(&text, Dialect::Beancount).expect("the altered text reads")
    };
    assert!(balanced(&book, &altered("84.20 USD\n", "84.21 USD\n", false)).is_err(), "a posting that was changed alone does not balance");
    assert!(asserted(&altered("3115.80", "3115.81", true), Dialect::Beancount).is_err(), "a balance that is not what the postings leave");
    let both = altered("84.20 USD\n", "84.21 USD\n", true);
    assert!(balanced(&book, &both).is_ok() && agreeing(&book, &both).is_err(), "postings that balance and are not what Axiom holds");
}
