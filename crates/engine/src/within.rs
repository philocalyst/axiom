//! The places a subject contains, in both directions.
//!
//! A book has several questions about the same relation: which subjects a
//! flow crosses, which places an entity or asset owns, and which places a
//! kind-wide law reads. Build those views together once from the book.

use axiom_core::{Groups, Id, Map, Set};
use axiom_model::{Book, Entity, Func, Kind, Op, Place, Subject, Ty, Value};

use crate::scope::containing;

pub(crate) struct Within {
    by_place: Groups<Place, Subject>,
    places: Groups<Place, Id<Place>>,
    entities: Groups<Entity, Id<Place>>,
    assets: Groups<axiom_model::Asset, Id<Place>>,
    kinds: Map<Id<Kind>, Box<[Id<Place>]>>,
}

impl Within {
    pub fn of(book: &Book) -> Within {
        let mut pairs: Vec<_> =
            book.places.ids().flat_map(|place| containing(book, place).map(move |subject| (place, subject))).collect();
        let mut asset_places = Vec::new();
        for (part, asset) in book.assets.iter() {
            let places: Vec<_> = book.places.subtree(asset.place).collect();
            let mut whole = Some(part);
            while let Some(root) = whole {
                for &place in &places {
                    pairs.push((place, Subject::Asset(root)));
                    asset_places.push((root, place));
                }
                whole = book.assets[root].part_of.map(|parent| parent.value);
            }
        }
        pairs.sort_unstable_by_key(|&(place, subject)| (place.index(), subject_key(subject)));
        pairs.dedup();
        asset_places.sort_unstable();
        asset_places.dedup();

        let by_place = Groups::build(book.places.len(), pairs.iter().copied());
        let places = Groups::build(
            book.places.len(),
            pairs.iter().filter_map(|&(place, subject)| match subject {
                Subject::Place(root) => Some((root, place)),
                _ => None,
            }),
        );
        let entities = Groups::build(
            book.entities.len(),
            pairs.iter().filter_map(|&(place, subject)| match subject {
                Subject::Entity(entity) => Some((entity, place)),
                _ => None,
            }),
        );
        let assets = Groups::build(book.assets.len(), asset_places.into_iter());
        let kinds = kind_places(book);
        Within { by_place, places, entities, assets, kinds }
    }

    pub fn subjects(&self, place: Id<Place>) -> &[Subject] {
        &self.by_place[place]
    }

    pub fn places_of_entity(&self, entity: Id<Entity>) -> &[Id<Place>] {
        &self.entities[entity]
    }

    pub fn places_of_place(&self, root: Id<Place>) -> &[Id<Place>] {
        &self.places[root]
    }

    pub fn places_of_asset(&self, asset: Id<axiom_model::Asset>) -> &[Id<Place>] {
        &self.assets[asset]
    }

    pub fn kinds(&self) -> &Map<Id<Kind>, Box<[Id<Place>]>> {
        &self.kinds
    }
}

fn subject_key(subject: Subject) -> (u8, usize) {
    match subject {
        Subject::Place(id) => (0, id.index()),
        Subject::Entity(id) => (1, id.index()),
        Subject::Asset(id) => (2, id.index()),
        Subject::Contract(id) => (3, id.index()),
    }
}

/// The static places a `total` can select by kind. If a typed argument is
/// computed at run time, any kind can be selected and all are indexed.
fn kind_places(book: &Book) -> Map<Id<Kind>, Box<[Id<Place>]>> {
    let mut requested = Set::default();
    let mut dynamic = false;
    for law in book.laws.values() {
        for node in law.nodes.values() {
            let Op::Call(Func::Total(..), args) = &node.op else { continue };
            for &argument in args.iter().filter(|&&argument| law.nodes[argument].typed_ty() == Some(Ty::Kind)) {
                match &law.nodes[argument].op {
                    Op::Const(Value::Kind(kind)) => {
                        requested.insert(*kind);
                    }
                    _ => dynamic = true,
                }
            }
        }
    }
    if dynamic {
        let mut places: Map<Id<Kind>, Vec<Id<Place>>> = book.kinds.ids().map(|kind| (kind, Vec::new())).collect();
        for (place, value) in book.places.iter() {
            for kind in book.kinds.lineage(value.kind) {
                places.get_mut(&kind).expect("every book kind is indexed").push(place);
            }
        }
        return places.into_iter().map(|(kind, matching)| (kind, matching.into_boxed_slice())).collect();
    }
    requested
        .into_iter()
        .map(|kind| {
            let places = book
                .places
                .iter()
                .filter(|(_, place)| book.is_a(place.kind, kind))
                .map(|(place, _)| place)
                .collect::<Vec<_>>()
                .into_boxed_slice();
            (kind, places)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_and_subject_indexes_are_two_views_of_the_same_relation() {
        let fixture = crate::fixture::Fixture::new();
        let book = fixture.book();
        let within = Within::of(&book);

        for place in book.places.ids() {
            for &subject in within.subjects(place) {
                match subject {
                    Subject::Entity(entity) => {
                        assert!(within.places_of_entity(entity).binary_search(&place).is_ok());
                    }
                    Subject::Asset(asset) => {
                        assert!(within.places_of_asset(asset).binary_search(&place).is_ok());
                    }
                    Subject::Place(_) | Subject::Contract(_) => {}
                }
            }
        }
        for root in book.places.ids() {
            for &place in within.places_of_place(root) {
                assert!(book.places.covers(root, place));
                assert!(within.subjects(place).contains(&Subject::Place(root)));
            }
        }
        for (entity, _) in book.entities.iter() {
            for &place in within.places_of_entity(entity) {
                assert!(within.subjects(place).contains(&Subject::Entity(entity)));
            }
        }
        for (asset, _) in book.assets.iter() {
            for &place in within.places_of_asset(asset) {
                assert!(within.subjects(place).contains(&Subject::Asset(asset)));
            }
        }
    }
}
