//! The place tree: somewhere to put a flow for every account, asset, party and issuer, frozen once. Claim tabs are not in it: each
//! is made, at the end of the tree, by the first claim that asks for it.
//!
//! Account, entity and asset paths are kept in disjoint namespaces while each gets a stable id in the tree, and
//! every path and prefix is borrowed from the source.

use axiom_core::{Id, Interner, Map, Set, Tree};
use axiom_syntax::DeclKind;

use super::commodities::Commodities;
use super::holdings::{AccountDraft, Assets};
use super::parties::Entities;
use super::{Resolving, is_path_child, path_key};
use crate::book::{Asset, Class, Commodity, Entity, Place, Role, Sort};
use crate::collect::Collected;
use crate::names::Names;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Namespace {
    Account(Option<Id<Entity>>),
    Entity,
    Asset,
}

/// A path in the namespace of what it names.
type Key<'s> = (Namespace, &'s str);

/// What the tree is made of, written.
pub(super) struct PlaceInputs<'x, 'a, 's> {
    pub collected: &'x Collected<'a, 's>,
    pub resolving: &'x Resolving<'x>,
    pub commodities: &'x Commodities<'s>,
    pub accounts: &'x [AccountDraft<'s>],
}

/// The tree, and the places that have a name of their own.
pub(super) struct Places {
    pub tree: Tree<Place>,
    /// The place each commodity that pays is issued from.
    pub issuers: Map<Id<Commodity>, Id<Place>>,
    pub names: Names<Place>,
}

/// The tree of every place, with each entity and asset told where its own is.
pub(super) fn declare<'s>(
    inputs: &PlaceInputs<'_, '_, 's>,
    entities: &mut Entities<'s>,
    assets: &mut Assets<'s>,
    names: &mut Interner<'s>,
) -> Places {
    let paths = keys(inputs.accounts, entities, assets);
    let positions: Map<Key<'s>, usize> = paths.iter().enumerate().map(|(at, &key)| (key, at)).collect();
    let spelled = spelled_roots(inputs.accounts);
    let issuer_units = issuer_units(inputs);
    let nodes = Nodes::of(inputs, entities, assets);
    let mut place_nodes = Vec::with_capacity(paths.len() + issuer_units.len());
    let mut parents = Vec::with_capacity(place_nodes.capacity());
    let mut indexed: Map<Key<'s>, (usize, bool)> = Map::default();
    for &(namespace, path) in &paths {
        let (node, is_indexed) = nodes.node(names, namespace, path);
        indexed.insert((namespace, path), (place_nodes.len(), is_indexed));
        place_nodes.push(node);
        parents.push(parent_of(&positions, &spelled, (namespace, path)));
    }
    let issuer_at: Vec<_> = issuer_units
        .iter()
        .map(|&unit| {
            place_nodes.push(issuer_node(inputs, entities, unit));
            parents.push(None);
            (unit, place_nodes.len() - 1)
        })
        .collect();
    let (tree, remap) = Tree::build(place_nodes, &parents).expect("place parents are prefixes without cycles");

    let place_names = locate(&indexed, &remap, entities, assets, names);
    Places { tree, issuers: issuer_at.into_iter().map(|(unit, old)| (unit, remap[old])).collect(), names: place_names }
}

/// The paths of the accounts written with the entities that fill their slots before their name.
fn spelled_roots<'s>(accounts: &[AccountDraft<'s>]) -> Set<Key<'s>> {
    accounts
        .iter()
        .filter(|account| account.spelled)
        .map(|account| (Namespace::Account(account.institution), account.path))
        .collect()
}

/// The place a path hangs under: that of the path before its last word, unless it is a spelled account, which is a root.
fn parent_of<'s>(positions: &Map<Key<'s>, usize>, spelled: &Set<Key<'s>>, (namespace, path): Key<'s>) -> Option<usize> {
    let (parent, _) = path.rsplit_once('/')?;
    let is_root = matches!(namespace, Namespace::Account(_)) && spelled.contains(&(namespace, path));
    positions.get(&(namespace, parent)).copied().filter(|_| !is_root)
}

/// Tells the names, the entities and the assets which place of the built tree is theirs; `remap` is where each draft went.
fn locate<'s>(
    indexed: &Map<Key<'s>, (usize, bool)>,
    remap: &[Id<Place>],
    entities: &mut Entities<'s>,
    assets: &mut Assets<'s>,
    names: &mut Interner<'s>,
) -> Names<Place> {
    let mut place_names = Names::default();
    for (&(namespace, path), &(old, is_indexed)) in indexed {
        if is_indexed && matches!(namespace, Namespace::Account(_) | Namespace::Asset) {
            place_names.insert_path(names, path, remap[old]);
        }
    }
    for (&path, &entity) in &entities.ids {
        if let Some(&(old, _)) = indexed.get(&(Namespace::Entity, path)) {
            entities.tree[entity].place = Some(remap[old]);
        }
    }
    for &(path, asset) in &assets.paths {
        if let Some(&(old, _)) = indexed.get(&(Namespace::Asset, path)) {
            assets.arena[asset].place = remap[old];
        }
    }
    place_names
}

/// Every path of the three namespaces and each of its prefixes, ordered as the tree will have them.
fn keys<'s>(accounts: &[AccountDraft<'s>], entities: &Entities<'s>, assets: &Assets<'s>) -> Vec<Key<'s>> {
    let mut keys: Set<Key<'s>> = Set::default();
    // A spelled account has no place for its prefixes: the words before its name are no groups of accounts.
    for account in accounts {
        let namespace = Namespace::Account(account.institution);
        match account.spelled {
            true => drop(keys.insert((namespace, account.path))),
            false => add_prefixes(&mut keys, namespace, account.path),
        }
    }
    for &path in entities.ids.keys() {
        add_prefixes(&mut keys, Namespace::Entity, path);
    }
    for &(path, _) in &assets.paths {
        add_prefixes(&mut keys, Namespace::Asset, path);
    }
    let mut keys: Vec<_> = keys.into_iter().collect();
    keys.sort_unstable_by(|(ns_a, a), (ns_b, b)| ns_a.cmp(ns_b).then_with(|| path_key(a).cmp(path_key(b))));
    keys
}

fn add_prefixes<'s>(keys: &mut Set<Key<'s>>, namespace: Namespace, path: &'s str) {
    keys.extend(crate::paths::prefixes(path).map(|prefix| (namespace, prefix)));
}

/// The commodities whose kind pays (is, or inherits from, a kind that says `pays`), each of which is issued from
/// a place of its own. `pays` is inherited once the place tree is frozen, so this reads the same first
/// declarations the property pass does: per-commodity issuer identity, and no endpoint per kind.
fn issuer_units(inputs: &PlaceInputs<'_, '_, '_>) -> Vec<Id<Commodity>> {
    let kinds = inputs.resolving.kinds;
    let mut own_pays = vec![false; kinds.tree.len()];
    let mut seen = Set::default();
    for (written, &kind) in inputs.collected.decls_of(DeclKind::Kind).zip(&kinds.declarations) {
        let (file, decl) = (written.file(), written.node);
        if seen.insert(kind) && kinds.tree[kind].sort == Sort::Commodity {
            own_pays[kind.index()] = file[decl.props].iter().any(|prop| prop.name.0 == "pays");
        }
    }
    let mut inherited = vec![false; kinds.tree.len()];
    for (kind, _) in kinds.tree.iter() {
        inherited[kind.index()] =
            own_pays[kind.index()] || kinds.tree.parent(kind).is_some_and(|parent| inherited[parent.index()]);
    }
    let commodities = &inputs.commodities.arena;
    commodities.iter().filter_map(|(unit, commodity)| inherited[commodity.kind.index()].then_some(unit)).collect()
}

/// What decides the place a path is: the accounts, assets and entities written at it or beneath it.
struct Nodes<'x, 's> {
    inputs: &'x PlaceInputs<'x, 'x, 's>,
    entities: &'x Entities<'s>,
    assets: &'x Assets<'s>,
    account_at: Map<Key<'s>, &'x AccountDraft<'s>>,
    asset_at: Map<&'s str, Id<Asset>>,
}

/// The five facts a place has from where it is written.
struct Origin {
    class: Class,
    role: Role,
    kind: Id<crate::book::Kind>,
    owner: Id<Entity>,
    loc: Option<axiom_core::Loc>,
    /// Whether a name written for it finds it, or it exists only as a prefix of one that does.
    indexed: bool,
}

impl<'x, 's> Nodes<'x, 's> {
    fn of(inputs: &'x PlaceInputs<'x, 'x, 's>, entities: &'x Entities<'s>, assets: &'x Assets<'s>) -> Nodes<'x, 's> {
        Nodes {
            inputs,
            entities,
            assets,
            account_at: inputs
                .accounts
                .iter()
                .map(|account| ((Namespace::Account(account.institution), account.path), account))
                .collect(),
            asset_at: assets.paths.iter().copied().collect(),
        }
    }

    /// The place a path in a namespace is, and whether a name finds it.
    fn node(&self, names: &mut Interner<'s>, namespace: Namespace, path: &'s str) -> (Place, bool) {
        let account = matches!(namespace, Namespace::Account(_))
            .then(|| self.account_at.get(&(namespace, path)).copied())
            .flatten();
        let asset = (namespace == Namespace::Asset).then(|| self.asset_at.get(path).copied()).flatten();
        let origin = self.origin(namespace, path, account, asset);
        let shares = account.map_or_else(
            || asset.and_then(|asset| self.assets.shares.get(&asset).cloned()).unwrap_or_default(),
            |account| account.shares.clone(),
        );
        let place = Place {
            path: names.intern(path),
            class: origin.class,
            role: origin.role,
            kind: origin.kind,
            owner: origin.owner,
            shares,
            known_as: Box::default(),
            doc: None,
            loc: origin.loc,
        };
        (place, origin.indexed)
    }

    /// Where a path comes from: an account or an asset written at it, an entity, or one written beneath it, or
    /// nothing, and it is a prefix and no more.
    fn origin(
        &self,
        namespace: Namespace,
        path: &'s str,
        account: Option<&AccountDraft<'s>>,
        asset: Option<Id<Asset>>,
    ) -> Origin {
        let (roots, me) = (&self.inputs.resolving.kind_roots, self.entities.me);
        let entity = (namespace == Namespace::Entity).then(|| self.entities.ids.get(path).copied()).flatten();
        if let Some(account) = account {
            return account_origin(account);
        }
        if let Some(asset) = asset {
            return asset_origin(asset, &self.assets.arena[asset]);
        }
        if let Some(entity) = entity {
            return entity_origin(entity, self.entities, roots.asset, roots.entity, me);
        }
        self.prefix_origin(namespace, path, roots.asset, me)
    }

    /// The fallback origin for a path that exists only because a written path descends from it.
    fn prefix_origin(
        &self,
        namespace: Namespace,
        path: &'s str,
        asset_kind: Id<crate::book::Kind>,
        me: Id<Entity>,
    ) -> Origin {
        let beneath = |holder: &str| is_path_child(path, holder);
        let account_beneath = matches!(namespace, Namespace::Account(_))
            .then(|| {
                self.inputs
                    .accounts
                    .iter()
                    .find(|draft| Namespace::Account(draft.institution) == namespace && beneath(draft.path))
            })
            .flatten();
        let role = match namespace {
            Namespace::Account(institution) => Role::Account { institution },
            Namespace::Entity | Namespace::Asset => Role::Account { institution: None },
        };
        let asset_beneath = (namespace == Namespace::Asset)
            .then(|| {
                self.assets.paths.iter().find(|(child, _)| beneath(child)).map(|(_, asset)| &self.assets.arena[*asset])
            })
            .flatten();
        if let Some(account) = account_beneath {
            return Origin {
                class: account.class,
                role: Role::Account { institution: account.institution },
                kind: account.kind,
                owner: account.owner,
                loc: None,
                indexed: true,
            };
        }
        if let Some(asset) = asset_beneath {
            return Origin {
                class: Class::Asset,
                role,
                kind: asset.kind,
                owner: asset.owner,
                loc: None,
                indexed: true,
            };
        }
        Origin { class: Class::Asset, role, kind: asset_kind, owner: me, loc: None, indexed: false }
    }
}

fn account_origin(account: &AccountDraft<'_>) -> Origin {
    Origin {
        class: account.class,
        role: Role::Account { institution: account.institution },
        kind: account.kind,
        owner: account.owner,
        loc: Some(account.loc),
        indexed: true,
    }
}

fn asset_origin(asset: Id<Asset>, record: &crate::book::Asset) -> Origin {
    Origin {
        class: Class::Asset,
        role: Role::Asset(asset),
        kind: record.kind,
        owner: record.owner,
        loc: Some(record.loc),
        indexed: true,
    }
}

fn entity_origin(
    entity: Id<Entity>,
    entities: &Entities<'_>,
    asset_kind: Id<crate::book::Kind>,
    entity_kind: Id<crate::book::Kind>,
    me: Id<Entity>,
) -> Origin {
    let held = entities.holds[entity.index()];
    let (class, role) =
        if held { (Class::Asset, Role::Holding(entity)) } else { (Class::Outside, Role::Outside(Some(entity))) };
    let (kind, owner) = if held { (asset_kind, entity) } else { (entity_kind, me) };
    Origin { class, role, kind, owner, loc: entities.tree[entity].loc, indexed: false }
}

/// A place nothing is owned in: where a commodity that pays is issued from.
fn issuer_node(inputs: &PlaceInputs<'_, '_, '_>, entities: &Entities<'_>, unit: Id<Commodity>) -> Place {
    let commodity = &inputs.commodities.arena[unit];
    Place {
        path: commodity.symbol,
        class: Class::Outside,
        role: Role::Issuer(unit),
        kind: inputs.resolving.kind_roots.entity,
        owner: entities.me,
        shares: Box::default(),
        known_as: Box::default(),
        doc: commodity.doc,
        loc: commodity.loc,
    }
}
