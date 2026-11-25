//! The people of a return.
//!
//! A household files one return for its members (`member family`), and a person claimed on a return (`claimed-by family`)
//! is a dependent on it, no filer. A return filed `joint` reads its filers' ages, blindness and income; a person who
//! files `joint` and has no household has no spouse in the book, so none of the spouse's is read. That is no mistake the
//! book can be sure of (the spouse may have nothing to count), so it is a warning.

use axiom_engine::Place;
use axiom_syntax::{Code, Diagnostic, Vocabulary};

use crate::{At, Changes, Facts, Filing, Known, KnownSlot, Value};

/// Warns of each taxpayer who files `joint`, from the start or from a day, and is neither a household nor a member of
/// one: the spouse is not in the book.
pub(crate) fn joint(facts: &Facts, changes: &Changes, found: &mut Vec<Diagnostic>) {
    let (Some(filing), Some(joint)) = (facts.known_slot(KnownSlot::Filing), facts.word(Filing::Joint.word())) else { return };
    let says = |value: Value| value == Value::Choice(joint);
    for place in (0..facts.places.len() as u32).map(Place).filter(|&p| facts.is(p, Known::Taxpayer)) {
        // The line that says it: the place's own, else (a household is `joint` by its kind) where the place is declared.
        let info = &facts.places[place.0 as usize];
        let declared = facts.slot(place, filing).filter(|prop| says(prop.value)).map(|prop| if info.props.contains(prop) { prop.at } else { info.declared });
        let later = || changes.of(place, filing).find(|change| says(change.value)).map(|change| change.at);
        let Some(at) = declared.or_else(later) else { continue };
        if facts.household(place).is_some() || has_members(facts, place) {
            continue;
        }
        found.push(alone(facts, place, at));
    }
}

/// Whether anyone is a member of the household `place`.
fn has_members(facts: &Facts, place: Place) -> bool {
    (0..facts.places.len() as u32).map(Place).any(|p| facts.household(p) == Some(place))
}

fn alone(facts: &Facts, place: Place, at: At) -> Diagnostic {
    let name = facts.place_name(place);
    Diagnostic::warning(Code::Spouse, format!("`{name}` files jointly, and the book has no spouse for it"))
        .at(at.file, at.span, "files jointly")
        .note_that(format!("the spouse's age, blindness and income are not read: the return counts only what is `{name}`'s"))
        .help(format!("declare the household, `entity family : household`, and make both spouses `member family` (`{name}` and the other), so that their pay and their `born` and `blind` are read"))
}
