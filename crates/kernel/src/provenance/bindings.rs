//! Source clauses retain their actual written invocation independently of the
//! shared template. These indexes carry identities and structural ends only.
use super::{AuthoredSource, EventId, PartId, SourceTemplate, TemplateHeader};
use crate::{
    Action, Book, Day, Event, Keeps, Sym,
    flow::{Amount, Role},
    ledger::Place,
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AuthoredId {
    pub event: EventId,
    pub part: Option<PartId>,
}
#[derive(Clone, Debug, Default)]
pub struct SourceIndex {
    latest: Box<[(Place, Touching)]>,
    first_claims: Box<[ClaimClause]>,
}
#[derive(Clone, Copy, Debug)]
struct ClaimClause {
    event: EventId,
    place: Place,
    part: Option<PartId>,
}
/// The reference's activity key is physical endpoints plus payee. Commodity
/// and purpose are independent of whether another source touches the place.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TouchKey {
    pub from: Place,
    pub to: Place,
    pub payee: Sym,
}
#[derive(Clone, Copy, Debug)]
struct Touching {
    key: TouchKey,
    latest: AuthoredId,
    other: Option<AuthoredId>,
}
type SourceOrder = (Day, u32, u32, usize);
struct RankedTouching {
    key: TouchKey,
    latest: (SourceOrder, AuthoredId),
    other: Option<(SourceOrder, AuthoredId)>,
}
impl RankedTouching {
    fn add(&mut self, key: TouchKey, order: SourceOrder, source: AuthoredId) {
        if key == self.key {
            if order >= self.latest.0 {
                self.latest = (order, source);
            }
        } else if order >= self.latest.0 {
            self.other = Some(self.latest);
            self.key = key;
            self.latest = (order, source);
        } else if self.other.is_none_or(|(previous, _)| order >= previous) {
            self.other = Some((order, source));
        }
    }
    fn finish(self) -> Touching {
        Touching {
            key: self.key,
            latest: self.latest.1,
            other: self.other.map(|(_, id)| id),
        }
    }
}
impl AuthoredSource<'_> {
    pub fn id(self) -> AuthoredId {
        AuthoredId {
            event: self.event,
            part: self.part.map(|(id, _)| id),
        }
    }
}
impl<'a> AuthoredSource<'a> {
    pub fn ends(self, book: &Book) -> Option<(Place, Place)> {
        if let Some((_, part)) = self.part
            && matches!(part.role, Role::Leg { .. })
            && part.from != Sym(0)
            && part.to != Sym(0)
        {
            return physical_places(
                book,
                part.from,
                part.to,
                matches!(self.header.action, Action::Claim | Action::ClaimItems(_)),
            );
        }
        Context::new(book, self.event, self.header)?.places(book, self)
    }

    pub fn template(self) -> SourceTemplate<'a> {
        match self.part {
            None => SourceTemplate::Event(self.header),
            Some((_, part)) => SourceTemplate::Part {
                site: self.part_site,
                header: TemplateHeader::Event(self.header),
                part,
            },
        }
    }
}
impl Book {
    pub fn authored_source(&self, id: AuthoredId) -> Option<AuthoredSource<'_>> {
        Some(AuthoredSource {
            part_site: id.part.and_then(|part| self.part_source(part.index())),
            event: id.event,
            header: self.events.get(id.event.index())?,
            part: match id.part {
                Some(part) => Some((part, self.parts.get(part.index())?)),
                None => None,
            },
        })
    }
    /// Includes future flow declarations and openings. Runtime template
    /// expansion is separate. Written source order breaks same-day ties.
    pub fn last_touching(&self, place: Place) -> Option<AuthoredSource<'_>> {
        let sources = self.source_index.get_or_init(|| SourceIndex::compile(self));
        let index = sources
            .latest
            .binary_search_by_key(&place, |&(place, _)| place)
            .ok()?;
        self.authored_source(sources.latest[index].1.latest)
    }
    /// Most recent authored source with a different physical pair/payee.
    /// Two distinct keys suffice for every possible excluded key.
    pub fn last_other_touching(
        &self,
        place: Place,
        exclude: TouchKey,
    ) -> Option<AuthoredSource<'_>> {
        let sources = self.source_index.get_or_init(|| SourceIndex::compile(self));
        let index = sources
            .latest
            .binary_search_by_key(&place, |&(place, _)| place)
            .ok()?;
        let row = sources.latest[index].1;
        let id = if row.key == exclude {
            row.other?
        } else {
            row.latest
        };
        self.authored_source(id)
    }
    /// First declared flow clause for this transaction and place, independent
    /// of its amount, mode, zero elision or actual posting.
    pub fn first_claim_source(&self, event: EventId, place: Place) -> Option<AuthoredSource<'_>> {
        if !place.owned(self) || !place.is_claim(self) {
            return None;
        }
        let source = self.authored_source(AuthoredId { event, part: None })?;
        if self.authored_body(source.header).is_none() {
            if !source.is_flow_declaration(self) {
                return None;
            }
            let (from, to) = source.ends(self)?;
            let addressed = if place.is_debt(self) { from } else { to };
            return (addressed == place).then_some(source);
        }
        let key = (event, place);
        let sources = self.source_index.get_or_init(|| SourceIndex::compile(self));
        let index = sources
            .first_claims
            .binary_search_by_key(&key, |row| (row.event, row.place))
            .ok()?;
        self.authored_source(AuthoredId {
            event,
            part: sources.first_claims[index].part,
        })
    }
}
struct Context {
    event: EventId,
    ends: (Sym, Sym),
    remainder: (Sym, Sym),
    native_claim: bool,
    header_present: bool,
    has_body: bool,
}
impl Context {
    fn new(book: &Book, event: EventId, header: &Event) -> Option<Self> {
        let ends = if header.action == Action::Keep {
            let contract = book.promises.get(header.from)?;
            if contract
                .loan
                .as_ref()
                .is_some_and(|loan| loan.originated == header.day)
            {
                (
                    contract.name,
                    book.promises.regular(contract)?.1.header.holding,
                )
            } else {
                let Keeps::Occurrence { stream, .. } = book.keeps(contract, header.day) else {
                    return None;
                };
                let stream = book.stream(stream);
                if stream.header.incoming {
                    (contract.party, stream.header.holding)
                } else {
                    (stream.header.holding, contract.party)
                }
            }
        } else if header.action == Action::Opening && book.is_debt(header.to) {
            (header.to, header.from)
        } else {
            (header.from, header.to)
        };
        let body = book.authored_body(header).map(|body| &book.flows[body]);
        let remainder = body
            .filter(|flow| flow.has_legs)
            .and_then(|flow| {
                book.parts[flow.parts.clone()]
                    .iter()
                    .find(|part| matches!(part.amount, Amount::Remainder))
            })
            .map_or(ends, |part| {
                (inherit(part.from, ends.0), inherit(part.to, ends.1))
            });
        let header_present = !matches!(header.action, Action::ClaimItems(_))
            || header.quantity.is_some()
            || !header.unknown.is_empty()
            || body.is_some_and(|body| body.total.is_some());
        Some(Self {
            event,
            ends,
            remainder,
            native_claim: matches!(header.action, Action::Claim | Action::ClaimItems(_)),
            header_present,
            has_body: body.is_some(),
        })
    }
    fn places(&self, book: &Book, source: AuthoredSource<'_>) -> Option<(Place, Place)> {
        let (from, to) = match source.part {
            None if !self.header_present => return None,
            None => self.remainder,
            Some((_, part)) => match part.role {
                Role::Discount => return None,
                Role::Carve | Role::Add => self.remainder,
                Role::Deduct => (self.remainder.1, self.remainder.0),
                Role::Leg { .. } => (
                    inherit(part.from, self.ends.0),
                    inherit(part.to, self.ends.1),
                ),
            },
        };
        physical_places(book, from, to, self.native_claim)
    }
}
fn physical_places(book: &Book, from: Sym, to: Sym, native_claim: bool) -> Option<(Place, Place)> {
    let from = book.custody(from).ok()?;
    let to = book.custody(to).ok()?;
    Some(
        if native_claim && !book.is_claim(from) && !book.is_claim(to) {
            Place::for_claim(book, from, to, book.claim_owner(from, to)).source_ends(from, to)
        } else {
            (Place::Account(from), Place::Account(to))
        },
    )
}
fn inherit(value: Sym, parent: Sym) -> Sym {
    if value == Sym(0) { parent } else { value }
}
type ClaimBindings = smallvec::SmallVec<[(Place, AuthoredId); 8]>;

fn compact_claims(claims: &mut ClaimBindings) {
    claims.sort_unstable_by_key(|(place, id)| (*place, id.part));
    claims.dedup_by_key(|(place, _)| *place);
}

fn finish_group(claims: &mut ClaimBindings, group: &mut impl FnMut(&[(Place, AuthoredId)])) {
    compact_claims(claims);
    group(claims);
    claims.clear();
}

impl SourceIndex {
    pub(super) fn compile(book: &Book) -> Self {
        let mut latest = BTreeMap::<Place, RankedTouching>::new();
        let mut count = 0;
        Self::visit(
            book,
            |source, (from, to), ordinal| {
                let rank = (
                    source.header.day,
                    source.header.location.file,
                    source.header.location.span.start,
                    ordinal,
                );
                let payee = source
                    .part
                    .map(|(_, part)| part.attribution.payee)
                    .filter(|payee| *payee != Sym(0))
                    .unwrap_or(source.header.attribution.payee);
                let payee = if payee == Sym(0) && source.header.action == Action::Keep {
                    book.promises
                        .get(source.header.from)
                        .map_or(payee, |contract| contract.party)
                } else {
                    payee
                };
                let key = TouchKey { from, to, payee };
                for place in [from, to].into_iter().filter(|place| place.owned(book)) {
                    match latest.entry(place) {
                        std::collections::btree_map::Entry::Vacant(entry) => {
                            entry.insert(RankedTouching {
                                key,
                                latest: (rank, source.id()),
                                other: None,
                            });
                        }
                        std::collections::btree_map::Entry::Occupied(mut entry) => {
                            entry.get_mut().add(key, rank, source.id())
                        }
                    }
                }
            },
            |claims| count += claims.len(),
        );
        let mut first = Vec::with_capacity(count);
        if count != 0 {
            Self::visit(
                book,
                |_, _, _| {},
                |claims| {
                    first.extend(claims.iter().map(|&(place, id)| ClaimClause {
                        event: id.event,
                        place,
                        part: id.part,
                    }));
                },
            );
        }
        Self {
            latest: latest
                .into_iter()
                .map(|(place, sources)| (place, sources.finish()))
                .collect(),
            first_claims: first.into_boxed_slice(),
        }
    }
    fn visit(
        book: &Book,
        mut clause: impl FnMut(AuthoredSource<'_>, (Place, Place), usize),
        mut group: impl FnMut(&[(Place, AuthoredId)]),
    ) {
        let mut claims = ClaimBindings::new();
        let mut context: Option<Context> = None;
        let mut ordinal = 0;
        for source in book.authored_sources() {
            if source.part.is_none() {
                finish_group(&mut claims, &mut group);
                context = if matches!(
                    source.header.action,
                    Action::Transfer
                        | Action::Exchange
                        | Action::Claim
                        | Action::ClaimItems(_)
                        | Action::Compound(_)
                        | Action::Opening
                        | Action::Acquire
                        | Action::Keep
                        | Action::Installment(_)
                ) {
                    Context::new(book, source.event, source.header)
                } else {
                    None
                };
                ordinal = 0;
            } else {
                ordinal += 1;
            }
            let Some(context) = context.as_ref() else {
                continue;
            };
            debug_assert_eq!(context.event, source.event);
            let Some((from, to)) = context.places(book, source) else {
                continue;
            };
            if !source.is_flow_declaration(book) {
                continue;
            }
            clause(source, (from, to), ordinal);
            for (leaving, place) in [(true, from), (false, to)] {
                if !place.owned(book) {
                    continue;
                }
                if context.has_body && place.is_claim(book) && leaving == place.is_debt(book) {
                    if claims.len() == claims.capacity() {
                        compact_claims(&mut claims);
                        if claims
                            .binary_search_by_key(&place, |(place, _)| *place)
                            .is_ok()
                        {
                            continue;
                        }
                    }
                    claims.push((place, source.id()));
                }
            }
        }
        finish_group(&mut claims, &mut group);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_clause_claims_resolve_directly_without_an_index() {
        let book = crate::compile(vec![crate::Source::new(
            "claims.ax",
            "base USD\nentity client\n2026-01-02 client owes me 1 USD due 2026-02-01\n",
        )]);
        let run = crate::evaluate(&book, "2026-01-03".parse().unwrap());
        let terms = run.claims[0].terms(&book, &run).unwrap();
        assert_eq!(terms.due.unwrap().to_string(), "2026-02-01");
        assert!(book.source_index.get().is_none());
    }

    #[test]
    fn closed_and_excluded_claim_reports_do_not_initialize_the_index() {
        use crate::query::{Query, View};
        let source = "base USD\nentity client\nentity riley : person\naccount checking : bank\n2026-01-02 client owes me 1 USD ^invoice\n2026-01-03 checking <- client 1 USD ^invoice\n";
        for (day, owner) in [("2026-01-03", None), ("2026-01-02", Some("riley"))] {
            let snapshot = crate::Snapshot::new(
                vec![crate::Source::new("claims.ax", source)],
                day.parse().unwrap(),
            );
            let table = snapshot.query(&Query {
                view: View::Claims,
                owner: owner.map(str::to_owned),
                ..Query::default()
            });
            assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
            assert!(table.rows.is_empty());
            assert!(snapshot.book().source_index.get().is_none());
        }
    }

    #[test]
    fn ordinary_folding_leaves_the_shared_index_uninitialized() {
        let mut text = String::from(
            "account checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 1000 USD\n",
        );
        for _ in 0..10_000 {
            text.push_str("2026-01-02 checking -> savings 0.01 USD\n");
        }
        let book = crate::compile(vec![crate::Source::new("book.ax", text)]);
        assert!(book.source_index.get().is_none());
        let run = crate::evaluate(&book, "2026-01-03".parse().unwrap());
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        assert!(book.source_index.get().is_none());
        let savings = Place::Account(book.names.get("savings").unwrap());
        assert!(book.last_touching(savings).is_some());
        let index = book.source_index.get().unwrap();
        assert_eq!((index.latest.len(), index.first_claims.len(),), (2, 0));
        println!(
            "Book={} SourceIndex={} OnceLock={} AuthoredId={} LatestRow={} FirstClaimRow={}",
            size_of::<Book>(),
            size_of::<SourceIndex>(),
            size_of::<std::sync::OnceLock<SourceIndex>>(),
            size_of::<AuthoredId>(),
            size_of::<(Place, Touching)>(),
            size_of::<ClaimClause>()
        );
    }
}

#[cfg(test)]
mod distinct_tests {
    use super::*;
    #[test]
    fn two_distinct_sources_answer_every_exclusion_under_arbitrary_arrival_order() {
        let base: Day = "2026-01-01".parse().unwrap();
        let keys = [1, 2, 3].map(|payee| TouchKey {
            from: Place::Account(Sym(1)),
            to: Place::Account(Sym(2)),
            payee: Sym(payee),
        });
        // An independent max-filter oracle covers repeated keys and source
        // traversal orders that differ from date/written source order.
        for code in 0..59_049_usize {
            let mut encoded = code;
            let rows: Vec<_> = (0..5)
                .map(|id| {
                    let word = encoded % 9;
                    encoded /= 9;
                    (
                        keys[word % 3],
                        (base.add_days((word / 3) as i64).unwrap(), 0, id as u32, 0),
                        AuthoredId {
                            event: EventId::new(id).unwrap(),
                            part: None,
                        },
                    )
                })
                .collect();
            let mut found = RankedTouching {
                key: rows[0].0,
                latest: (rows[0].1, rows[0].2),
                other: None,
            };
            for &(key, rank, id) in &rows[1..] {
                found.add(key, rank, id);
            }
            let found = found.finish();
            for excluded in keys.into_iter().chain([TouchKey {
                payee: Sym(99),
                ..keys[0]
            }]) {
                let actual = if excluded == found.key {
                    found.other
                } else {
                    Some(found.latest)
                };
                let expected = rows
                    .iter()
                    .filter(|(key, _, _)| *key != excluded)
                    .max_by_key(|(_, order, _)| order)
                    .map(|(_, _, id)| *id);
                assert_eq!(actual, expected);
            }
        }
    }
}
