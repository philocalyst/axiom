//! Which systems govern the resident, and on which days.
//!
//! The model knows who files (`Book::resident`) and where they live (`lives us/ca until 2025-06-30`, `Book::residences`);
//! what is left to the laws is what a residence means in them. Each residence names a system, and the systems that one
//! uses govern on the same days; a system the book `use`s that no residence names is rules rather than a place to live
//! (`us/securities`, `us/401k`), and governs on the days of the nearest system it builds on. Residences may overlap, and a system two of them name governs on the days of both, so
//! its laws never run twice on a day. A system whose residence touched a year files for it, even for part of the year.
//! A residence that names no `from` begins with the books, so a year the books never saw is not filed for; but it has always
//! been, so the days it was home are counted from the first of the year (what a return that prorates by days reads). A
//! household is a resident that others are `member` of: their places are counted into its return.
//!
//! A system also governs by a source: income of the household is sourced to it (an employer that `works-in` it, property
//! `located-in` it), so it files a nonresident's return for the years of that income, and its laws govern on every day of
//! them. Which systems those are is found with the flows, once the book is read ([`Resident::sourced`]).

use axiom_core::Day;
use axiom_engine::Place;
use axiom_model::Book;

use crate::ir::{Governing, Laws, Mode, Origin, Resident, Stay};

/// The entity that files, and what governs it; none if no entity lives in a system.
pub(crate) fn find(book: &Book, laws: &Laws) -> Option<Resident> {
    let place = book.resident()?;
    let mut governing: Vec<Governing> = Vec::new();
    for residence in book.residences(place) {
        // A system the laws did not find is the model's error, said already.
        let system = Origin::System(residence.system);
        if laws.system(system).file.is_none() {
            continue;
        }
        let from = residence.from;
        govern(&mut governing, laws, system, Stay { from: from.unwrap_or(book.begins), until: residence.until.unwrap_or(Day::MAX), since: from.unwrap_or(Day::MIN) });
    }
    if governing.is_empty() {
        return None;
    }
    // A system the project uses that no residence names is rules, not a place to live (`use us/securities`): it governs
    // on the days the nearest system it builds on does.
    for &system in laws.project.chain.iter().filter(|&&s| s != Origin::Project) {
        if governing.iter().any(|g| g.system == system) {
            continue;
        }
        let under = laws.system(system).chain.iter().filter(|&&s| s != system).find_map(|&s| governing.iter().find(|g| g.system == s));
        if let Some(modes) = under.map(|g| g.modes.clone()) {
            governing.push(Governing { system, modes });
        }
    }
    governing.push(Governing { system: Origin::Project, modes: vec![Mode::Residence(Stay { from: book.begins, until: Day::MAX, since: Day::MIN })] });
    // One pass over the places: each is filed for with the members of the household it is, or alone, and claims the
    // people claimed by it or by one of those members.
    let mut filers: Vec<Vec<Place>> = vec![Vec::new(); book.places.len()];
    let mut dependents: Vec<Vec<Place>> = vec![Vec::new(); book.places.len()];
    for person in (0..book.places.len() as u32).map(Place) {
        if let Some(household) = book.household(person) {
            filers[household.0 as usize].push(person);
        }
        if let Some(by) = book.claimed_by(person) {
            dependents[by.0 as usize].push(person);
            if let Some(household) = book.household(by) {
                dependents[household.0 as usize].push(person);
            }
        }
    }
    let household = std::iter::once(place).chain(filers[place.0 as usize].iter().copied()).collect();
    for (alone, filing) in (0..).map(Place).zip(&mut filers) {
        if filing.is_empty() {
            filing.push(alone);
        }
    }
    Some(Resident::new(place, governing, household, filers, dependents))
}

/// The system and everything it uses govern for the days of the stay, the widest first. The project's own laws
/// govern as long as the books do, so they are not listed here.
fn govern(governing: &mut Vec<Governing>, laws: &Laws, system: Origin, stay: Stay) {
    for &s in laws.system(system).chain.iter().rev().filter(|&&s| s != Origin::Project) {
        match governing.iter_mut().find(|g| g.system == s) {
            Some(g) => g.modes.push(Mode::Residence(stay)),
            None => governing.push(Governing { system: s, modes: vec![Mode::Residence(stay)] }),
        }
    }
}

#[cfg(test)]
mod tests {
    use axiom_model::Source;

    use super::*;

    fn filers(text: &str, owner: &str) -> Vec<String> {
        let book = Book::read(&[Source { path: "book.ax", text }]);
        let (laws, _) = crate::compile(&book);
        let resident = laws.resident.expect("an entity lives in a system");
        let owner = book.place(owner).expect("the book names the owner");
        resident.filers(owner).iter().map(|&p| book.place_name(p).to_owned()).collect()
    }

    const FAMILY: &str = "base USD\nuse std\nuse us\n\nentity family : household\n  filing joint\n  lives us\nentity me : person\n  member family\nentity jordan : person\n  member family\n";

    #[test]
    fn a_household_is_filed_for_by_its_members_and_anyone_else_by_themselves() {
        assert_eq!(filers(FAMILY, "family"), ["me", "jordan"]);
        assert_eq!(filers(FAMILY, "me"), ["me"]);
        assert_eq!(filers("base USD\nuse std\nuse us\n\nentity me : person\n  filing single\n  lives us\n", "me"), ["me"]);
    }
}
