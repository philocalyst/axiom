//! Static financial title, composed once independently of dated legal membership.
use crate::{Book, Code, Diagnostic, Location, Money, Namespace, Sort, Sym};
use num_rational::Ratio;
use num_traits::{CheckedAdd, CheckedMul, One, Zero};
use std::{collections::BTreeMap, ops::Range};

type Rate = Ratio<i64>;

// Match the reference's reduced i64 limit, with exact i128 intermediates.
// Ratio<i64>::checked_add can reject an overflowing LCM even when the reduced sum fits.
fn narrow(rate: Ratio<i128>) -> Option<Rate> {
    Some(Rate::new(
        i64::try_from(*rate.numer()).ok()?,
        i64::try_from(*rate.denom()).ok()?,
    ))
}
fn wide(rate: Rate) -> Ratio<i128> {
    Ratio::new(i128::from(*rate.numer()), i128::from(*rate.denom()))
}
fn add(a: Rate, b: Rate) -> Option<Rate> {
    narrow(wide(a).checked_add(&wide(b))?)
}
fn multiply(a: Rate, b: Rate) -> Option<Rate> {
    narrow(wide(a).checked_mul(&wide(b))?)
}

#[derive(Clone, Copy, Debug)]
pub struct OwnerShare {
    pub owner: Sym,
    pub share: Rate,
}

/// Every name borrows a run in one owner-share arena. No ledger state is kept here.
#[derive(Clone, Debug, Default)]
pub struct Ownership {
    runs: BTreeMap<Sym, Range<usize>>,
    shares: Vec<OwnerShare>,
}

#[derive(Clone, Copy)]
enum Visit {
    Open,
    Closed,
}

#[derive(Clone, Copy)]
struct Edge {
    owner: Sym,
    share: Rate,
    location: Location,
}

impl Ownership {
    pub fn owners_of(&self, name: Sym) -> &[OwnerShare] {
        self.runs
            .get(&name)
            .map_or(&[], |run| &self.shares[run.clone()])
    }

    /// Cumulative exact boundaries use the same quantum rounding as parcel allocation.
    pub fn scoped(
        &self,
        name: Sym,
        amount: Money,
        precision: u32,
        includes: impl Fn(Sym) -> bool,
    ) -> Result<Money, Code> {
        let owners = self.owners_of(name);
        let mut through = Rate::zero();
        let mut before = Money::ZERO;
        let mut selected = Money::ZERO;
        for (index, owner) in owners.iter().enumerate() {
            through = add(through, owner.share).ok_or(Code::Overflow)?;
            let after = if index + 1 == owners.len() {
                amount
            } else {
                crate::allocation::cut(
                    amount,
                    Money::from(*through.numer()),
                    Money::from(*through.denom()),
                    precision,
                )?
            };
            if includes(owner.owner) {
                selected = selected
                    .checked_add(after.checked_sub(before).ok_or(Code::Overflow)?)
                    .ok_or(Code::Overflow)?;
            }
            before = after;
        }
        Ok(selected)
    }

    pub(crate) fn compile(book: &Book) -> (Self, Vec<Diagnostic>) {
        let mut diagnostics = Vec::new();
        let mut index = Self::default();
        let entities: BTreeMap<_, _> = book
            .definitions
            .values()
            .filter(|d| d.sort == Sort::Entity)
            .map(|d| (d.name, declared(book, d.name, &mut diagnostics)))
            .collect();
        // An explicit stack closes parents before children without a source-depth stack limit.
        let mut visits = BTreeMap::<Sym, Visit>::new();
        let mut path = Vec::new();
        for &root in entities.keys() {
            if visits.contains_key(&root) {
                continue;
            }
            visits.insert(root, Visit::Open);
            path.push((root, 0));
            while let Some((name, next)) = path.last_mut() {
                let name = *name;
                let edges = &entities[&name];
                if let Some(edge) = edges.get(*next) {
                    *next += 1;
                    match visits.get(&edge.owner) {
                        None => {
                            visits.insert(edge.owner, Visit::Open);
                            path.push((edge.owner, 0));
                        }
                        Some(Visit::Open) => diagnostics.push(Diagnostic::error(
                            Code::Cycle,
                            edge.location,
                            "entity ownership contains a cycle",
                        )),
                        Some(Visit::Closed) => {}
                    }
                } else {
                    if edges.is_empty() {
                        index.insert(
                            name,
                            [OwnerShare {
                                owner: name,
                                share: Rate::one(),
                            }],
                        );
                    } else {
                        let owners = index.compose(book, edges, &mut diagnostics);
                        index.insert(name, owners);
                    }
                    visits.insert(name, Visit::Closed);
                    path.pop();
                }
            }
        }
        for d in book.definitions.values().filter(|d| {
            matches!(d.sort, Sort::Account | Sort::Asset | Sort::Gauge) || book.is_loan(d.name)
        }) {
            let mut edges = declared(book, d.name, &mut diagnostics);
            if edges.is_empty() {
                edges.push(Edge {
                    owner: book.owner(d.name),
                    share: Rate::one(),
                    location: d.location,
                });
            }
            let owners = index.compose(book, &edges, &mut diagnostics);
            index.insert(d.name, owners);
        }
        (index, diagnostics)
    }

    fn insert(&mut self, name: Sym, owners: impl IntoIterator<Item = OwnerShare>) {
        let start = self.shares.len();
        self.shares.extend(owners);
        self.runs.insert(name, start..self.shares.len());
    }

    fn compose(
        &self,
        book: &Book,
        edges: &[Edge],
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Vec<OwnerShare> {
        let mut owners = BTreeMap::<Sym, Rate>::new();
        for edge in edges {
            let parent = self.owners_of(edge.owner);
            if parent.is_empty() {
                return Vec::new();
            }
            for owner in parent {
                let share = multiply(edge.share, owner.share).and_then(|share| {
                    owners
                        .get(&owner.owner)
                        .map_or(Some(share), |old| add(*old, share))
                });
                let Some(share) = share else {
                    diagnostics.push(Diagnostic::error(
                        Code::Overflow,
                        edge.location,
                        "effective ownership share is too large to represent",
                    ));
                    return Vec::new();
                };
                owners.insert(owner.owner, share);
            }
        }
        let mut owners: Vec<_> = owners
            .into_iter()
            .map(|(owner, share)| OwnerShare { owner, share })
            .collect();
        owners.sort_unstable_by(|a, b| book.text(a.owner).cmp(book.text(b.owner)));
        owners
    }
}

fn declared(book: &Book, name: Sym, diagnostics: &mut Vec<Diagnostic>) -> Vec<Edge> {
    let Some(property) = book
        .names
        .get("owner")
        .and_then(|key| book.own_property(name, key))
    else {
        return Vec::new();
    };
    let location = property.location;
    let mut declared: Vec<(Sym, Option<Rate>)> = Vec::new();
    let Ok(arguments) = book.arguments(property.value) else {
        diagnostics.push(Diagnostic::error(
            Code::WrongKind,
            location,
            "owner needs names with optional percentages",
        ));
        return Vec::new();
    };
    for argument in arguments.iter() {
        let word = argument.atom_name().unwrap_or_else(|| argument.text());
        if let Some(number) = word.strip_suffix('%') {
            let rate = crate::scalar::decimal(number).ok().and_then(|n| {
                let den = 10_i128.checked_pow(n.scale())?.checked_mul(100)?;
                let rate = Ratio::new(n.mantissa(), den);
                narrow(rate)
            });
            match (declared.last_mut(), rate) {
                (Some((_, slot @ None)), Some(rate)) => *slot = Some(rate),
                _ => diagnostics.push(Diagnostic::error(
                    Code::InvalidAmount,
                    location,
                    "write one representable percentage after each owner name",
                )),
            }
        } else {
            match book.names.get_in(Namespace::Value, word).filter(|name| {
                book.definitions
                    .get(name)
                    .is_some_and(|d| d.sort == Sort::Entity)
            }) {
                Some(owner) => declared.push((owner, None)),
                None => diagnostics.push(Diagnostic::error(
                    Code::UnknownName,
                    location,
                    format!("owner `{word}` is not a declared entity"),
                )),
            }
        }
    }
    if declared.is_empty() {
        return Vec::new();
    }
    let has_rates = declared.iter().any(|(_, rate)| rate.is_some());
    if has_rates && declared.iter().any(|(_, rate)| rate.is_none()) {
        diagnostics.push(Diagnostic::error(
            Code::InvalidAmount,
            location,
            "every owner in a shared place needs a percentage",
        ));
    }
    let equal = Rate::new(
        1,
        i64::try_from(declared.len()).expect("owner count fits an address space"),
    );
    let edges: Vec<_> = declared
        .into_iter()
        .map(|(owner, rate)| Edge {
            owner,
            share: rate.unwrap_or(equal),
            location,
        })
        .collect();
    let total = edges
        .iter()
        .try_fold(Rate::zero(), |sum, edge| add(sum, edge.share));
    if edges.iter().any(|edge| *edge.share.numer() < 0) || total != Some(Rate::one()) {
        diagnostics.push(Diagnostic::error(
            Code::InvalidAmount,
            location,
            "owner shares must be nonnegative and add to 100%",
        ));
    }
    edges
}

/// Financial scope uses the declaration-time direct household members, as the reference does.
/// Dated governance remains a separate legal boundary.
#[derive(Clone, Copy)]
pub(crate) struct Scope<'a> {
    pub book: &'a Book,
    pub owner: Option<Sym>,
}
impl Scope<'_> {
    pub(crate) fn includes(self, owner: Sym) -> bool {
        self.owner.is_none_or(|subject| {
            subject == owner || self.book.governance.member(owner, crate::Day::MIN) == Some(subject)
        })
    }
    pub fn owns(self, name: Sym) -> bool {
        self.owner.is_none()
            || self
                .book
                .ownership
                .owners_of(name)
                .iter()
                .any(|share| !share.share.is_zero() && self.includes(share.owner))
    }
    pub fn quantity(self, name: Sym, quantity: crate::Quantity) -> Result<crate::Quantity, Code> {
        if self.owner.is_none() {
            return Ok(quantity);
        }
        self.book
            .ownership
            .scoped(
                name,
                quantity.value,
                self.book.precision(quantity.unit),
                |owner| self.includes(owner),
            )
            .map(|value| crate::Quantity::new(value, quantity.unit))
    }
}

/// Signed cumulative movement boundaries are report-local, never retained in the Run.
/// The caller's key distinguishes physical accounts from canonical claim tabs;
/// `title` is the account or entity whose compiled financial owners allocate it.
pub(crate) struct MovementShares<K>(BTreeMap<(K, Sym), Money>);
impl<K> Default for MovementShares<K> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}
impl<K: Ord> MovementShares<K> {
    pub fn change_at(
        &mut self,
        scope: Scope<'_>,
        title: Sym,
        key: K,
        delta: crate::Quantity,
    ) -> Result<crate::Quantity, Code> {
        if scope.owner.is_none() {
            return Ok(delta);
        }
        let raw = self.0.entry((key, delta.unit)).or_default();
        let before = scope.quantity(title, crate::Quantity::new(*raw, delta.unit))?;
        *raw = raw.checked_add(delta.value).ok_or(Code::Overflow)?;
        let after = scope.quantity(title, crate::Quantity::new(*raw, delta.unit))?;
        after
            .checked_add(crate::Quantity::new(-before.value, delta.unit))
            .ok_or(Code::Overflow)
    }
}

/// Scope the eligible counted stream before pricing, window and target filters.
/// Financial title and household selection use their compiled static policy.
pub(crate) fn counted<'a>(
    scope: Scope<'a>,
    run: &'a crate::Run,
    wanted: impl Fn(&crate::recognition::Piece) -> bool + 'a,
) -> impl Iterator<Item = Result<crate::recognition::Counted, (Code, Location)>> + 'a {
    let mut shares = MovementShares::default();
    run.counted_pieces(scope.book, wanted)
        .filter_map(move |result| {
            let mut piece = match result {
                Ok(piece) => piece,
                Err(error) => return Some(Err(error)),
            };
            let title = piece.place.title();
            if !scope.owns(title) {
                return None;
            }
            let allocated = piece
                .signed()
                .and_then(|quantity| shares.change_at(scope, title, piece.place, quantity));
            Some(
                allocated
                    .map(|quantity| {
                        piece.measure.quantity = match piece.direction {
                            crate::recognition::Direction::In => quantity,
                            crate::recognition::Direction::Out => {
                                crate::Quantity::new(-quantity.value, quantity.unit)
                            }
                        };
                        piece
                    })
                    .map_err(|code| (code, piece.location)),
            )
        })
}

type Holdings = BTreeMap<
    (
        crate::recognition::CountedAt,
        Sym,
        crate::ledger::HoldingKind,
    ),
    crate::ledger::Holding,
>;

/// Aggregate economic stock by its actual financial tab before allocating title.
/// This is the common stock boundary for balances, timelines and forecasts.
pub(crate) fn group_holdings(
    scope: Scope<'_>,
    run: &crate::Run,
    day: crate::Day,
    wanted: impl Fn(&crate::ledger::Holding) -> bool,
) -> Result<Holdings, (Code, Location)> {
    let mut groups = BTreeMap::new();
    for holding in run.holdings_at(scope.book, day).filter(wanted) {
        let place = holding.counted_at(scope.book, run);
        if !scope.owns(place.title()) {
            continue;
        }
        let key = (place, holding.quantity.unit, holding.kind);
        match groups.entry(key) {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(holding);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                let group = entry.get_mut();
                group.quantity = group
                    .quantity
                    .checked_add(holding.quantity)
                    .ok_or((Code::Overflow, holding.location.unwrap_or_default()))?;
                group.anchor = None;
                group.location = None;
            }
        }
    }
    for ((place, _, _), holding) in &mut groups {
        holding.quantity = scope
            .quantity(place.title(), holding.quantity)
            .map_err(|code| (code, holding.location.unwrap_or_default()))?;
    }
    Ok(groups)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_sum_reduces_before_the_stored_ratio_limit() {
        let g = 2_000_000_000_000_000_003;
        assert_eq!(
            add(Rate::new(1, 2 * g), Rate::new((g - 3) / 2, 3 * g)),
            Some(Rate::new(1, 6))
        );
        assert!(multiply(Rate::new(1, i64::MAX), Rate::new(1, 2)).is_none());
    }
}
