//! What the state tests share: a resident of a state's system (a single person, or a married couple) whose book is written
//! with the real purposes, kinds and payers the federal laws count their tallies from (a Treasury bond, the Social Security
//! Administration, an employer, a 401(k)), and the tallies of the year's return.

use axiom_model::Book;

use axiom_testkit::{inline, run, tally};

/// The kinds of a person and of a household in `system`: Maryland's carry the county, which the book must say (`props`).
fn kinds(system: &str) -> (&'static str, &'static str) {
    if system == "us/md" { ("md-person", "md-household") } else { ("person", "household") }
}

/// The things every resident has: a bank account, an employer, a Treasury note whose interest is the interest of United
/// States obligations, a 401(k) at a broker, a doctor, a church and a county that charges property tax.
const COMMON: &str = "commodity UST : treasury\n  precision 2\nentity acme : employer\nentity fidelity : broker\n  retirement : 401k\nentity doctor-x : org\n  purpose medical\nentity church #charity\nentity county : government\n  purpose property-tax\nentity lender : lender\n";

/// A resident of `system` filing as `filing`, born on `born`, with `props` written under the person and `lines` the journal.
pub fn filed(system: &str, filing: &str, born: &str, props: &str, lines: &str) -> Book {
    let book = format!(
        "base USD\nuse std\nuse us/401k\nuse {system}\n\nentity me : {}\n  born {born}\n  filing {filing}\n{props}  lives {system}\n  checking : deposit\n{COMMON}",
        kinds(system).0
    );
    inline(&[("book.ax", &book), ("journal.ax", &format!("opening 2023-12-31\n  checking 100_000 USD\n  retirement 300_000 USD\n{lines}"))])
}

/// A single resident of `system` born on `born`.
pub fn alone(system: &str, born: &str, props: &str, lines: &str) -> Book {
    filed(system, "single", born, props, lines)
}

/// A married couple filing jointly in `system`, both born in 1990 and neither blind.
pub fn couple_of_1990(system: &str, lines: &str) -> Book {
    let book = format!(
        "base USD\nuse std\nuse us/401k\nuse {system}\n\nentity family : {}\n  filing joint\n  lives {system}\nentity me : person\n  born 1990-01-01\n  member family\nentity jordan : person\n  born 1990-02-02\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n{COMMON}",
        kinds(system).1
    );
    inline(&[("book.ax", &book), ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 100_000 USD\n  retirement 300_000 USD\n{}", lines.replace("checking", "joint-checking")))])
}

/// A married couple filing jointly in `system`: the first born 1950-03-04, the second born 1990-02-02 and blind.
pub fn couple(system: &str, props: &str, lines: &str) -> Book {
    let book = format!(
        "base USD\nuse std\nuse us/401k\nuse {system}\n\nentity family : {}\n  filing joint\n{props}  lives {system}\nentity me : person\n  born 1950-03-04\n  member family\nentity jordan : person\n  born 1990-02-02\n  blind true\n  member family\nentity chase : bank\n  joint-checking : deposit\n    owner family\n{COMMON}",
        kinds(system).1
    );
    inline(&[("book.ax", &book), ("journal.ax", &format!("opening 2023-12-31\n  joint-checking 100_000 USD\n  retirement 300_000 USD\n{}", lines.replace("checking", "joint-checking").replace("joint-joint-", "joint-")))])
}

/// The tallies of the book's return for `year`, as text, in the order asked.
#[track_caller]
pub fn figures(book: &Book, year: i32, names: &[&str]) -> Vec<String> {
    let (_, outcome) = run(book, &format!("{}-12-31", year + 1));
    names.iter().map(|name| tally(book, &outcome, year, name)).collect()
}

/// A year's pay of `wages` USD, 3,000 USD of interest on a Treasury note, 15,000 USD of Social Security benefits (of which
/// 85% is taxable at this income: 12,750 USD) and `pension` USD out of the 401(k).
pub fn income_of(year: i32, wages: &str, pension: &str) -> String {
    format!(
        "{year}-02-01 checking <- acme {wages} USD #wages\n{year}-03-01 checking <- UST 3_000 USD\n{year}-04-01 checking <- social-security-administration 15_000 USD\n{year}-06-01 retirement -> checking {pension} USD\n"
    )
}
