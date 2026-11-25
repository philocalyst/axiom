//! Where income is sourced: which system's state taxes it as the income of a nonresident.
//!
//! A state taxes its residents on all they earn and a nonresident on what is earned inside it. Where income is earned
//! is a fact about the thing that earned it: the employer a wage was paid by works in a state (`works-in us/ny`), so
//! does a business; a rental home and the land under a sale are in one (`located-in us/pa`); interest, dividends and the
//! gain on a share have no place of their own, and are sourced to wherever the owner lives. Those slots are on places,
//! not on counts, so the source of a count is read from the flow it came from: the first of the asset the flow is `of`,
//! the entity its money is tied to, the place it left and the place it reached that is sourced (or whose owner is, for
//! the account of a business). A count of no flow (a law set for a day, which is asked of a place) is read from the place
//! it was asked of. Nothing is written into a count: the source is a column of the flows, found once.

use axiom_core::{Bits, Day, Id, par};
use axiom_engine::Place;
use axiom_model::{Book, Gain, KnownSlot, SystemInfo, Value};

use crate::ir::{Origin, Portion, Resident};
use crate::tally::Count;

/// Where a count's income is sourced.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Source {
    /// To wherever the resident lives on the day it was earned.
    Residence,
    /// To the system whose state it was earned in.
    System(Id<SystemInfo>),
}

/// The source of every flow and every gain of a book. A book with nothing sourced anywhere holds none of the columns,
/// and every count is sourced to the residence.
#[derive(Default)]
pub struct Sourcing {
    places: Option<Places>,
    rows: Vec<Source>,
    /// Each gain's source, and the day it was sold.
    gains: Vec<(Source, Day)>,
}

impl Sourcing {
    /// The sources of the flows of `book` and of `gains`, found on the threads there are for them.
    pub fn new(book: &Book, gains: &[Gain]) -> Sourcing {
        let Some(places) = Places::of(book) else { return Sourcing::default() };
        let mut rows = vec![Source::Residence; book.flows.len()];
        par::fill(&mut rows, |i, source| *source = places.of_row(book, i));
        Sourcing { places: Some(places), rows, gains: Vec::new() }.with_gains(book, gains)
    }

    /// The same flows, with these gains: the lots a loss was carried into are walked again, and what they realized replaces
    /// the book's.
    pub fn with_gains(mut self, book: &Book, gains: &[Gain]) -> Sourcing {
        if let Some(places) = &self.places {
            let mut sold = vec![(Source::Residence, Day::MIN); gains.len()];
            par::fill(&mut sold, |g, sold| *sold = (places.of_place(book, gains[g].place, gains[g].sold), gains[g].sold));
            self.gains = sold;
        }
        self
    }

    /// The source of a flow.
    pub fn of_row(&self, row: usize) -> Source {
        self.rows.get(row).copied().unwrap_or(Source::Residence)
    }

    /// The source of a count: that of the flow or the gain it came from, else that of the place the law was asked of on
    /// the day.
    pub fn of(&self, book: &Book, count: &Count) -> Source {
        let Some(places) = &self.places else { return Source::Residence };
        match (count.row, count.gain) {
            (Some(row), _) => self.of_row(row as usize),
            (None, Some(gain)) => self.gains.get(gain as usize).map_or(Source::Residence, |&(source, _)| source),
            (None, None) => places.of_place(book, count.subject, count.day),
        }
    }

    /// Whether `count` is of `part` for a law of `system`: where it fell, and where its income is sourced.
    pub(crate) fn is(&self, book: &Book, resident: &Resident, system: Origin, part: Portion, count: &Count) -> bool {
        let home = resident.home(system, count.day);
        match part {
            Portion::Home => home,
            Portion::Here => home || matches!((self.of(book, count), system), (Source::System(of), Origin::System(here)) if of == here),
            Portion::Sourced(from) => home && self.of(book, count) == Source::System(from),
        }
    }

    /// The systems income of the flows `keep` admits and of the gains sold by `through` is sourced to, with the years of
    /// that income: a flow's is every year it pays for.
    pub fn years(&self, book: &Book, keep: &Bits, through: Day) -> Vec<(Id<SystemInfo>, i32)> {
        let mut found: Vec<(Id<SystemInfo>, i32)> = Vec::new();
        let mut note = |source: Source, years: std::ops::RangeInclusive<i32>| {
            if let Source::System(system) = source {
                found.extend(years.map(|year| (system, year)));
            }
        };
        for row in keep.iter().filter(|&row| self.of_row(row) != Source::Residence) {
            let (from, until) = book.reach(row);
            note(self.of_row(row), from.year()..=until.year());
        }
        for &(source, sold) in self.gains.iter().filter(|&&(_, sold)| sold <= through) {
            note(source, sold.year()..=sold.year());
        }
        found.sort_by_key(|&(system, year)| (system.raw(), year));
        found.dedup();
        found
    }
}

/// The places of a book that are sourced, each with the system its slot names: the place itself, or the entity that
/// owns it. Found once; none when no place of the book is sourced.
struct Places {
    works: Option<axiom_model::Word>,
    located: Option<axiom_model::Word>,
    sourced: Vec<bool>,
}

impl Places {
    fn of(book: &Book) -> Option<Places> {
        let (works, located) = (book.known_slot(KnownSlot::WorksIn), book.known_slot(KnownSlot::LocatedIn));
        let has = |place: Place| [works, located].into_iter().flatten().any(|slot| matches!(book.slot_on(place, slot, Day::MAX), Some(Value::System(_))));
        let sourced: Vec<bool> = (0..book.places.len() as u32).map(Place).map(has).collect();
        sourced.contains(&true).then_some(Places { works, located, sourced })
    }

    /// The system a place is sourced to on a day: its own slot, else its owner's.
    fn of_place(&self, book: &Book, place: Place, day: Day) -> Source {
        let carried = |place: Place| {
            if !self.sourced[place.0 as usize] {
                return None;
            }
            [self.works, self.located].into_iter().flatten().find_map(|slot| match book.slot_on(place, slot, day) {
                Some(Value::System(system)) => Some(system),
                _ => None,
            })
        };
        carried(place).or_else(|| carried(book.owner(place))).map_or(Source::Residence, Source::System)
    }

    /// The system a flow is sourced to: the first of the asset it is of, the entity it is tied to, and the places it
    /// left and reached, that is sourced.
    fn of_row(&self, book: &Book, row: usize) -> Source {
        let f = &book.flows;
        let day = f.day[row];
        let of = book.line(row).of;
        let tie = Some(f.tie[row]).filter(|&tie| tie != Place::NONE);
        [of, tie, Some(f.from[row]), Some(f.to[row])].into_iter().flatten().map(|place| self.of_place(book, place, day)).find(|&source| source != Source::Residence).unwrap_or(Source::Residence)
    }
}
