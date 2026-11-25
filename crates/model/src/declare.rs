//! The first phase: everything a book declares, in any file, to typed facts, so that a dated line may name what is
//! declared after it, or in another file.
//!
//! Declarations are read raw first (names as written), then resolved together: purposes and kinds become trees, a
//! kind's words (`purpose groceries`, `basis cost`, `has born date`) become ids and types, and what a kind does not say
//! it inherits from its parent. The tree is in pre-order, so one forward pass gives every kind its own facts or its
//! nearest ancestor's, and nothing later walks an ancestry to find a purpose. A value written under a place, or given
//! by a kind as a default, is read last, once the places exist (a slot may name one), by the type of the slot it is
//! for, and kept as that type (`Value`); a kind's defaults then pass down its tree the same way its purposes did. A
//! property nothing reads is a mistake nobody would see, so it is one, and a value that is not of its slot's type is
//! said, not kept.
//!
//! What a place says of itself that is no slot (`via`, `owner`, `member`, `claimed-by`, `liquidity`, `lives`) is read into a line of
//! its own when the place's body is, and resolved once every place is declared, so that a line may name a place
//! declared after it. `standing` settles what those leave open.

use std::collections::HashMap;

use axiom_core::{Arena, Day, Id, Qty, Ratio, Span as Length, Tree, par};
use axiom_engine::{Place, Purpose, Unit};
use axiom_syntax::{Code, Diagnostic, Document, Edit, Kind as Tok, Span, Vocabulary, nearest};

use crate::contracts;
use crate::{At, Basis, Budget, Claimed, Class, CodeRule, CommodityLine, Elsewhere, Facts, Item, KindInfo, KindLine, Known, KnownSlot, ME, Name, On, Particle, Period, Plain, PlaceInfo, PlaceLine, Prop, PurposeInfo, PurposeLine, Residence, Retired, Said, Select, Slot, SlotType, Source, Standing, SystemInfo, Take, Truth, UnitInfo, Unread, Value, Word};

/// The purposes the language itself knows, beside the root kinds ([`Known::ROOTS`]): everything else is declared, in
/// `std.ax` or a book.
const ROOT_PURPOSES: [&str; 2] = ["capital", "transfer"];
/// The places every book has, in the order of their constants (`crate::UNKNOWN` …).
const BUILT_IN: [(&str, Class); 4] = [("?", Class::Outside), ("market", Class::Outside), ("opening", Class::Outside), (ME_NAME, Class::Asset)];
/// What the owner's own place is called: `entity me : person` says who the owner is.
const ME_NAME: &str = "me";

/// What begins the options of a slot: `one of single | joint`.
pub const ONE_OF: &str = "one of";

/// What a name that nothing declares was meant to be: the noun of "no place is called `x`".
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Noun {
    Asset,
    Commodity,
    Entity,
    Kind,
    Place,
    PlaceOrKind,
    Purpose,
    System,
}

impl Noun {
    pub(crate) const fn noun(self) -> &'static str {
        match self {
            Noun::Asset => "asset",
            Noun::Commodity => "commodity",
            Noun::Entity => "entity",
            Noun::Kind => "kind",
            Noun::Place => "place",
            Noun::PlaceOrKind => "place or kind",
            Noun::Purpose => "purpose",
            Noun::System => "system",
        }
    }
}

/// A name as declared, with the parent it names and where.
struct Raw {
    name: String,
    parent: Option<(String, At)>,
    at: At,
}

/// A kind as written: its words, unresolved.
#[derive(Default)]
struct RawKind {
    purpose: Option<(String, At)>,
    pays: Option<(String, At)>,
    restricted: bool,
    basis: Option<(String, At)>,
    select: Option<(String, At)>,
    liquidity: Option<Length>,
    /// `sales-tax 8.625%`: the rate, and where the line's key is.
    sales_tax: Option<(Ratio, At)>,
    deferred: bool,
    /// `owner taxpayer`: the kinds as written.
    owners: Vec<(String, At)>,
    /// `takes pre-tax-deferral from wages`: what it becomes and what it was, as written.
    takes: Vec<((String, At), (String, At))>,
    /// name, type as written, optional, where
    slots: Vec<(String, String, bool, At)>,
    /// key, value as written, where the key is
    defaults: Vec<(String, String, At)>,
}

/// A commodity as written: its kind is a name until the kinds are resolved. What a commodity's declarations say is
/// merged, a later one over an earlier; what none of them says is left for [`build`] to default.
struct RawUnit {
    name: String,
    scale: Option<u8>,
    liquidity: Option<Length>,
    kind: Option<(String, At)>,
    at: At,
}

impl RawUnit {
    /// What a later declaration of the commodity says is said over what this one does; what it leaves unsaid stays.
    fn then(&mut self, later: RawUnit) {
        self.scale = later.scale.or(self.scale);
        self.liquidity = later.liquidity.or(self.liquidity);
        self.kind = later.kind.or(self.kind.take());
    }
}

/// A line under a place that says something of the place itself: what it says, as written, and where its key is.
#[derive(Clone)]
struct Written {
    key: PlaceLine,
    value: String,
    at: At,
}

/// What is written under a place: the lines that say something of the place itself, and the values it gives its kind's
/// slots (key, value as written, where the key is).
#[derive(Clone, Default)]
struct Body {
    said: Vec<Written>,
    props: Vec<(String, String, At)>,
}

impl Body {
    /// Sorts the line `key value` under a place. Neither `purpose` nor `select` (read where the place is declared) nor
    /// `law` (read by the laws) nor `known-as` (read by the importer) is a value for a slot.
    fn add(&mut self, key: &str, value: String, at: At) {
        match PlaceLine::of(key) {
            Some(PlaceLine::Purpose | PlaceLine::Select | PlaceLine::Law | PlaceLine::KnownAs) => {}
            Some(key) => self.said.push(Written { key, value, at }),
            None => self.props.push((key.to_owned(), value, at)),
        }
    }
}

/// A place as written.
struct RawPlace {
    raw: Raw,
    /// Where `asset` was written, if it declared this place.
    asset: Option<At>,
    kind: Option<(String, At)>,
    held_at: Option<String>,
    purpose: Option<(String, At)>,
    /// `select hifo`: how it chooses among lots, and where the word is written.
    select: Option<(String, At)>,
    body: Body,
}

/// `code check-* on deposit`: the patterns, what they are given on as written, and the line.
type RawCode = (Vec<String>, Option<(String, At)>, At);

#[derive(Default)]
struct Declared {
    kinds: Vec<(Raw, RawKind)>,
    purposes: Vec<Raw>,
    units: Vec<RawUnit>,
    places: Vec<RawPlace>,
    budgets: Vec<(At, Vec<String>)>,
    /// What every `base` line names, in the order written; the last counts.
    bases: Vec<Option<(String, At)>>,
    uses: Vec<(String, At)>,
    systems: Vec<String>,
    codes: Vec<RawCode>,
    extensions: Vec<Extension>,
    diagnostics: Vec<Diagnostic>,
}

/// `extend person`: laws added to a kind another system declares. The name and where it is written, and the lines under
/// it that are no law, which an extension cannot hold.
struct Extension {
    name: String,
    at: At,
    foreign: Vec<At>,
}

impl Declared {
    /// A commodity declared: merged into the one of its name, else the next.
    fn unit(&mut self, unit: RawUnit) {
        match self.units.iter_mut().find(|earlier| earlier.name == unit.name) {
            Some(earlier) => earlier.then(unit),
            None => self.units.push(unit),
        }
    }

    /// What a file declares, after what the files before it did: the lists go on the end, in the order of the files, and
    /// a commodity the file declares again is merged into its earlier declaration.
    fn append(&mut self, part: Declared) {
        let Declared { kinds, purposes, units, places, budgets, bases, uses, systems, codes, extensions, diagnostics } = part;
        self.kinds.extend(kinds);
        self.purposes.extend(purposes);
        self.places.extend(places);
        self.budgets.extend(budgets);
        self.bases.extend(bases);
        self.uses.extend(uses);
        self.systems.extend(systems);
        self.codes.extend(codes);
        self.extensions.extend(extensions);
        self.diagnostics.extend(diagnostics);
        units.into_iter().for_each(|unit| self.unit(unit));
    }
}

/// The facts the declarations of `docs` settle. Every file's declarations are read on their own, on at most `workers`
/// threads, into a [`Declared`] of that file alone (a file reads nothing another says), and joined in the order of the
/// files before anything is resolved, so what a later file says of a commodity or of the base is said over what an
/// earlier one did, as if one reader had read them all.
pub(crate) fn declare(workers: usize, sources: &[Source<'_>], docs: &[Document<'_>], found: &mut Vec<Diagnostic>) -> Facts {
    let mut d = Declared::default();
    for known in Known::ROOTS {
        d.kinds.push((Raw { name: known.name().into(), parent: None, at: At::default() }, RawKind::default()));
    }
    for name in ROOT_PURPOSES {
        d.purposes.push(Raw { name: name.into(), parent: None, at: At::default() });
    }
    let files: Vec<u32> = (0..docs.len() as u32).collect();
    let parts = par::map_on(workers.min(files.len()), &files, |&file| {
        let mut part = Declared::default();
        read(file, &docs[file as usize], &mut part);
        part
    });
    parts.into_iter().for_each(|part| d.append(part));
    build(sources, d, found)
}

fn read(file: u32, doc: &Document<'_>, d: &mut Declared) {
    let at = |span: Span| At { file, span };
    let text = |k: &axiom_syntax::Token| doc.text(k.span);
    for (index, line) in doc.items() {
        let t = doc.tokens(line);
        if t[0].kind != Tok::Word {
            continue;
        }
        let keyword = text(&t[0]);
        let Some(item) = Item::of(keyword) else {
            if Unread::of(keyword).is_some() {
                d.diagnostics.push(not_yet(file, t[0].span, keyword));
            }
            continue;
        };
        let word = |i: usize| t.get(i).map(text);
        let parent = || (word(2) == Some(":")).then(|| t.get(3).map(|k| (text(k).to_owned(), at(k.span)))).flatten();
        let name = || t.get(1).filter(|k| k.kind == Tok::Word).map(|k| (text(k).to_owned(), at(k.span)));
        // The lines under this one that say something: doc comments are kept apart from what they document.
        let children = || doc.children(index).filter(|(_, c)| doc.tokens(c)[0].kind != Tok::Doc);
        // `liquidity 5d`, the length read, or said.
        let liquidity = |c: &[axiom_syntax::Token], found: &mut Vec<Diagnostic>| match c.get(1) {
            Some(k) => length(text(k), at(k.span), found),
            None => {
                found.push(Diagnostic::error(Code::Syntax, "`liquidity` how long?").at(file, c[0].span, "a length goes after this").help(LENGTHS));
                None
            }
        };
        match item {
            Item::Base => d.bases.push(name()),
            Item::Kind => {
                let Some((name, where_)) = name() else { continue };
                let mut kind = RawKind::default();
                for (_, child) in children() {
                    let c = doc.tokens(child);
                    let word = |i: usize| c.get(i).map(|k| (text(k).trim_start_matches('#').to_owned(), at(k.span)));
                    let rest = |from: usize| c.get(from..).unwrap_or(&[]).iter().map(text).collect::<Vec<_>>().join(" ");
                    let key = text(&c[0]);
                    match KindLine::of(key) {
                        Some(KindLine::Purpose) => kind.purpose = word(1),
                        Some(KindLine::Pays) => kind.pays = word(1),
                        Some(KindLine::Restricted) => kind.restricted = true,
                        Some(KindLine::Basis) => kind.basis = word(1),
                        Some(KindLine::Select) => kind.select = word(1),
                        Some(KindLine::Liquidity) => kind.liquidity = liquidity(c, &mut d.diagnostics),
                        Some(KindLine::SalesTax) => {
                            let written = c.get(1).zip(c.last()).map(|(first, last)| Span { start: first.span.start, end: last.span.end });
                            let rate = sales_tax(written.map_or("", |span| doc.text(span)), at(written.unwrap_or(c[0].span)), &mut d.diagnostics);
                            kind.sales_tax = rate.map(|rate| (rate, at(c[0].span)));
                        }
                        Some(KindLine::Deferred) => kind.deferred = true,
                        Some(KindLine::Owner) => {
                            kind.owners = (1..c.len()).filter_map(word).collect();
                            if kind.owners.is_empty() {
                                d.diagnostics.push(Diagnostic::error(Code::Owner, "`owner` names the kinds of entity that may own its things").at(file, c[0].span, "a kind goes after this").help("for example `owner taxpayer`"));
                            }
                        }
                        Some(KindLine::Takes) => match (word(1), word(2), word(3)) {
                            (Some(to), Some((from, _)), Some(was)) if Particle::of(&from) == Some(Particle::From) && c.len() == 4 => kind.takes.push((to, was)),
                            _ => d.diagnostics.push(Diagnostic::error(Code::Takes, "a `takes` line names what an arrival becomes and what it was").at(file, child.span, "this line").help("write `takes pre-tax-deferral from wages`")),
                        },
                        None if Elsewhere::of(key) == Some(Elsewhere::Claim) => d.diagnostics.push(not_yet(file, c[0].span, key).help("this version keeps what a party owes in a claim, `ben owes me 1_050 USD ^code`, which a payment settles; a kind of place does not hold claims")),
                        Some(KindLine::Has) => {
                            let Some((slot, _)) = word(1) else { continue };
                            let optional = c.last().is_some_and(|k| Particle::of(text(k)) == Some(Particle::Optional));
                            let end = c.len() - optional as usize;
                            let ty = c.get(2..end).unwrap_or(&[]).iter().map(text).collect::<Vec<_>>().join(" ");
                            kind.slots.push((slot, ty, optional, at(child.span)));
                        }
                        // Read by the laws: not judged here.
                        Some(KindLine::Law) => {}
                        None => kind.defaults.push((key.to_owned(), rest(1), at(c[0].span))),
                    }
                }
                d.kinds.push((Raw { name, parent: parent(), at: where_ }, kind));
            }
            Item::Purpose => {
                let Some((name, where_)) = name() else { continue };
                for (_, child) in children() {
                    let c = doc.tokens(child);
                    let key = text(&c[0]);
                    match PurposeLine::of(key) {
                        // The laws read a law; `of asset` says what a flow for it may be `of`.
                        Some(PurposeLine::Law | PurposeLine::Of) => {}
                        // `purpose groceries` with `budget 350 USD monthly` under it.
                        Some(PurposeLine::Budget) => d.budgets.push((at(child.span), std::iter::once(name.clone()).chain(c[1..].iter().map(|k| text(k).to_owned())).collect())),
                        None => d.diagnostics.push(not_read(file, c[0].span, key, "a purpose", PurposeLine::words().collect())),
                    }
                }
                d.purposes.push(Raw { name, parent: parent(), at: where_ });
            }
            Item::Commodity | Item::Currency => {
                let Some((name, where_)) = name() else { continue };
                let (mut scale, mut how_long) = (None, None);
                for (_, child) in children() {
                    let c = doc.tokens(child);
                    let key = text(&c[0]);
                    match CommodityLine::of(key) {
                        Some(CommodityLine::Precision) => match c.get(1).map(|k| text(k).parse::<u8>()).filter(|_| c.len() == 2) {
                            Some(Ok(places)) if places <= 12 => scale = Some(places),
                            _ => d.diagnostics.push(Diagnostic::error(Code::Syntax, "a precision is the places after the point, up to 12").at(file, child.span, "this line").help("`precision 4`: amounts of it are written to four places")),
                        },
                        Some(CommodityLine::Liquidity) => how_long = liquidity(c, &mut d.diagnostics),
                        // What it is called, for people: nothing is counted by it.
                        Some(CommodityLine::Name) => {}
                        None => d.diagnostics.push(not_read(file, c[0].span, key, "a commodity", CommodityLine::words().collect())),
                    }
                }
                let kind = parent().or_else(|| (item == Item::Currency).then(|| (Known::Currency.name().to_owned(), where_)));
                d.unit(RawUnit { name, scale, liquidity: how_long, kind, at: where_ });
            }
            Item::Entity | Item::Account | Item::Asset => entity(file, doc, index, item, d),
            Item::Budget => d.budgets.push((at(line.span), t[1..].iter().map(|k| text(k).to_owned()).collect())),
            Item::Use => d.uses.extend(name()),
            Item::Code => {
                // `code rent-* shared-* on claim`, or `on claim` on the line under it: the shapes are the words before
                // `on`, `*` and all, and the kind of place they are given on the word after it.
                let inline = t.iter().position(|k| Particle::of(text(k)) == Some(Particle::On));
                let shapes = &t[1..inline.unwrap_or(t.len())];
                let (Some(first), Some(last)) = (shapes.first(), shapes.last()) else { continue };
                let patterns = doc.text(Span { start: first.span.start, end: last.span.end }).to_owned();
                let on = inline.and_then(|i| t.get(i + 1)).map(|k| (text(k).to_owned(), at(k.span))).or_else(|| {
                    children().find_map(|(_, c)| match doc.tokens(c) {
                        [k, kind] if Particle::of(text(k)) == Some(Particle::On) => Some((text(kind).to_owned(), at(kind.span))),
                        _ => None,
                    })
                });
                let patterns = patterns.split_whitespace().map(|pattern| pattern.trim_start_matches('^').to_owned()).collect();
                d.codes.push((patterns, on, at(line.span)));
            }
            // Read elsewhere: laws, params and tallies by the laws, formats and syncs by the importer, contracts by their own phase.
            Item::Extend => {
                let Some((name, where_)) = name() else { continue };
                let foreign = children().filter(|(_, c)| KindLine::of(text(&doc.tokens(c)[0])) != Some(KindLine::Law)).map(|(_, c)| at(c.span)).collect();
                d.extensions.push(Extension { name, at: where_, foreign });
            }
            Item::Law | Item::Param | Item::Tally | Item::Format | Item::Sync | Item::Contract | Item::Opening => {}
            // A project may write systems of its own (`systems/us/abroad.ax` with `system us/abroad`).
            Item::System => d.systems.extend(name().map(|(n, _)| n)),
            Item::Rates => d.diagnostics.push(not_yet(file, t[0].span, keyword)),
        }
    }
}

/// `entity chase : bank` with accounts under it, or `entity aldi, kroger : grocer`, or `account checking : deposit`, or
/// `asset house : home` with its properties under it.
fn entity(file: u32, doc: &Document<'_>, index: u32, item: Item, d: &mut Declared) {
    let at = |span: Span| At { file, span };
    let line = &doc.lines[index as usize];
    let t = doc.tokens(line);
    let text = |k: &axiom_syntax::Token| doc.text(k.span);
    // Several names of one kind on one line, separated by commas.
    let mut names = Vec::new();
    let mut i = 1;
    while let Some(k) = t.get(i).filter(|k| k.kind == Tok::Word) {
        names.push((text(k).to_owned(), at(k.span)));
        if t.get(i + 1).map(text) != Some(",") {
            break;
        }
        i += 2;
    }
    if names.is_empty() {
        d.diagnostics.push(Diagnostic::error(Code::Syntax, format!("`{}` needs a name", item.word())).at(file, line.span, "a name goes here"));
        return;
    }
    let kind = t.iter().position(|k| text(k) == ":").and_then(|c| t.get(c + 1)).map(|k| (text(k).to_owned(), at(k.span)));
    let mut purpose = t.iter().find(|k| k.kind == Tok::Purpose).map(|k| (text(k).trim_start_matches('#').to_owned(), at(k.span)));
    let mut select = None;
    let mut body = Body::default();
    let holder = names[0].0.clone();
    let loan = item == Item::Account && contracts::has_loan(doc, index);
    for (child_index, child) in doc.children(index) {
        let c = doc.tokens(child);
        if c[0].kind == Tok::Doc {
            continue;
        }
        let rest = |from: usize| c.get(from..).unwrap_or(&[]).iter().map(text).collect::<Vec<_>>().join(" ");
        let key = c.first().map(text);
        match (key, key.and_then(PlaceLine::of), c.get(1).map(text), c.get(2)) {
            // `checking : deposit`: an account held at this entity, with its own properties under it.
            (Some(account), _, Some(":"), Some(account_kind)) if c[0].kind == Tok::Word => {
                let account_loan = contracts::has_loan(doc, child_index);
                let mut account_body = Body::default();
                for g in doc.children(child_index).map(|(_, g)| doc.tokens(g)).filter(|g| g[0].kind != Tok::Doc && !(account_loan && contracts::is_loan_line(doc, g))) {
                    account_body.add(text(&g[0]), g[1..].iter().map(text).collect::<Vec<_>>().join(" "), at(g[0].span));
                }
                let select = doc.children(child_index).map(|(_, g)| doc.tokens(g)).find(|g| PlaceLine::of(text(&g[0])) == Some(PlaceLine::Select)).and_then(|g| g.get(1)).map(|k| (text(k).to_owned(), at(k.span)));
                d.places.push(RawPlace {
                    raw: Raw { name: account.to_owned(), parent: None, at: at(c[0].span) },
                    asset: None,
                    kind: Some((text(account_kind).to_owned(), at(account_kind.span))),
                    held_at: Some(holder.clone()),
                    purpose: None,
                    select,
                    body: account_body,
                });
            }
            (_, Some(PlaceLine::Purpose), Some(p), _) if purpose.is_none() => purpose = Some((p.trim_start_matches('#').to_owned(), at(c[1].span))),
            (_, Some(PlaceLine::Select), Some(word), _) => select = Some((word.to_owned(), at(c[1].span))),
            (Some(key), _, _, _) if c[0].kind == Tok::Word && !(loan && contracts::is_loan_line(doc, c)) => body.add(key, rest(1), at(c[0].span)),
            _ => {}
        }
    }
    for (name, where_) in names {
        let held_at = (item == Item::Account).then(|| ME_NAME.to_owned());
        let asset = (item == Item::Asset).then(|| at(t[0].span));
        d.places.push(RawPlace { raw: Raw { name, parent: None, at: where_ }, asset, kind: kind.clone(), held_at, purpose: purpose.clone(), select: select.clone(), body: body.clone() });
    }
}

/// A line under a declaration that says nothing this version reads.
fn not_read(file: u32, span: Span, word: &str, under: &str, known: Vec<&str>) -> Diagnostic {
    if Unread::of(word).is_some() {
        return not_yet(file, span, word);
    }
    let mut d = Diagnostic::error(Code::NotRead, format!("`{word}` says nothing under {under}")).at(file, span, "not read");
    for n in nearest(word, known.iter().copied()) {
        d = d.fix(format!("did you mean `{n}`?"), vec![Edit { file, span, text: n.to_owned() }]);
    }
    d.help(format!("under {under} may be written: {}", known.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")))
}

/// What an earlier Axiom read and this one does not yet: an error, so a clean check never hides it.
pub(crate) fn not_yet(file: u32, span: Span, word: &str) -> Diagnostic {
    Diagnostic::error(Code::NotYet, format!("`{word}` is not read by this version of Axiom"))
        .at(file, span, "not read")
        .note_that("rather than leave it out of the books in silence, the check fails here: what it says is in none of the figures")
}

/// A tree of names with parents: duplicates and unknown parents said, and parent chains that loop cut where found,
/// so the rest of the book still reads.
fn tree_of<T>(raw: &[&Raw], items: Vec<T>, what: Noun, diagnostics: &mut Vec<Diagnostic>) -> (Tree<T>, HashMap<String, Id<T>>) {
    let mut index: HashMap<&str, usize> = HashMap::new();
    for (i, r) in raw.iter().enumerate() {
        if let Some(&first) = index.get(r.name.as_str()) {
            let earlier = raw[first].at;
            diagnostics.push(
                Diagnostic::error(Code::Duplicate, format!("{} `{}` is declared twice", what.noun(), r.name))
                    .at(r.at.file, r.at.span, "declared again here")
                    .with(earlier.file, earlier.span, "first declared here")
                    .help(format!("one {} has one declaration; remove one, or rename it", what.noun())),
            );
            continue;
        }
        index.insert(r.name.as_str(), i);
    }
    let mut parents: Vec<Option<usize>> = raw
        .iter()
        .map(|r| {
            let (parent, at) = r.parent.as_ref()?;
            let found = index.get(parent.as_str()).copied();
            if found.is_none() {
                let mut d = Diagnostic::error(Code::UnknownName, format!("no {} is called `{parent}`", what.noun())).at(at.file, at.span, format!("`{}` is said to be under it", r.name));
                for near in nearest(parent, index.keys().copied()) {
                    d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: at.file, span: at.span, text: near.to_owned() }]);
                }
                diagnostics.push(d);
            }
            found
        })
        .collect();
    let mut state = vec![0u8; raw.len()]; // 0 unseen, 1 on the chain being walked, 2 done
    for start in 0..raw.len() {
        let mut chain = Vec::new();
        let mut at = Some(start);
        while let Some(i) = at {
            match state[i] {
                2 => break,
                1 => {
                    let r = raw[i];
                    diagnostics.push(
                        Diagnostic::error(Code::Cycle, format!("{} `{}` is, through its parents, under itself", what.noun(), r.name))
                            .at(r.at.file, r.at.span, "the loop passes through here")
                            .help("a kind or purpose sits under one parent; remove one `: PARENT` from the loop"),
                    );
                    parents[i] = None;
                    break;
                }
                _ => {
                    state[i] = 1;
                    chain.push(i);
                    at = parents[i];
                }
            }
        }
        for i in chain {
            state[i] = 2;
        }
    }
    let (tree, ids) = Tree::build(items, &parents).expect("loops were cut");
    (tree, index.into_iter().map(|(name, i)| (name.to_owned(), ids[i])).collect())
}

/// The systems a book can name, each given its id once: those Axiom ships, in the order of [`crate::SYSTEMS`] (so a
/// shipped system's id is its place there), then the project's own. A name written twice is one system.
fn mint_systems(written: Vec<String>) -> (Arena<SystemInfo>, HashMap<String, Id<SystemInfo>>) {
    let (mut systems, mut ids) = (Arena::new(), HashMap::new());
    for name in crate::SYSTEMS.iter().map(|(name, _)| (*name).to_owned()).chain(written) {
        if !ids.contains_key(&name) {
            ids.insert(name.clone(), systems.push(SystemInfo { name }));
        }
    }
    (systems, ids)
}

fn build(sources: &[Source<'_>], mut d: Declared, found: &mut Vec<Diagnostic>) -> Facts {
    found.append(&mut d.diagnostics);
    // Purposes: number 0 is "none", the root nothing is under.
    let none = Raw { name: String::new(), parent: None, at: At::default() };
    let purpose_raw: Vec<&Raw> = std::iter::once(&none).chain(d.purposes.iter()).collect();
    let purpose_items = purpose_raw.iter().map(|r| PurposeInfo { name: r.name.clone(), declared: r.at }).collect();
    let (purposes, purpose_names) = tree_of(&purpose_raw, purpose_items, Noun::Purpose, found);
    let purpose_ids: HashMap<String, Purpose> = purpose_names.into_iter().filter(|(n, _)| !n.is_empty()).map(|(n, id)| (n, Purpose(id.raw()))).collect();

    let kind_raw: Vec<&Raw> = d.kinds.iter().map(|(r, _)| r).collect();
    let kind_items = d.kinds.iter().map(|(r, _)| KindInfo { name: r.name.clone(), declared: r.at, ..KindInfo::default() }).collect();
    let (kinds, kind_ids) = tree_of(&kind_raw, kind_items, Noun::Kind, found);

    let mut names = HashMap::new();
    let units: Vec<UnitInfo> = d.units.iter().map(|u| UnitInfo { name: u.name.clone(), scale: u.scale.unwrap_or(2), kind: None, select: None, liquidity: u.liquidity }).collect();
    for (i, unit) in units.iter().enumerate() {
        names.insert(unit.name.clone(), Name::Unit(Unit(i as u16)));
    }
    let known = Known::ALL.map(|known| kind_ids.get(known.name()).copied());
    let (systems, system_ids) = mint_systems(std::mem::take(&mut d.systems));
    let mut facts = Facts {
        sources: sources.iter().map(|s| (s.path.to_owned(), s.text.to_owned())).collect(),
        base: Unit(0),
        units,
        places: Vec::new(),
        kinds,
        purposes,
        budgets: Vec::new(),
        contracts: Arena::new(),
        code_rules: Vec::new(),
        words: Vec::new(),
        standing: Vec::new(),
        traits: Vec::new(),
        known,
        known_slots: [None; <KnownSlot as Vocabulary>::ALL.len()],
        word_ids: HashMap::new(),
        resident: None,
        systems,
        system_ids,
        names,
        contract_ids: HashMap::new(),
        purpose_ids,
        kind_ids,
        issuers: Vec::new(),
    };
    if let Some((base, at)) = d.bases.last().and_then(Option::as_ref) {
        match facts.unit(base) {
            Some(unit) => facts.base = unit,
            None => found.push(unknown(&facts, Noun::Commodity, base, *at, facts.units.iter().map(|u| u.name.as_str()))),
        }
    }
    unit_kinds(&mut facts, found, &d.units);
    kind_facts(&mut facts, found, &d.kinds);
    extensions(&facts, found, &d.extensions);
    for (name, class) in BUILT_IN {
        add_place(&mut facts, PlaceInfo { name: name.into(), class, kind: None, at: None, via: None, purpose: None, select: None, props: Vec::new(), said: Said::default(), declared: At::default() });
    }
    let placed = places(&mut facts, found, &d.places);
    // Each commodity's issuer: the other end of what it pays, of the commodity's kind (a fund pays dividends).
    for (u, raw) in d.units.iter().enumerate() {
        let (name, kind) = (facts.units[u].name.clone(), facts.units[u].kind);
        let place = push_place(&mut facts, PlaceInfo { name, class: Class::Outside, kind, at: None, via: None, purpose: None, select: None, props: Vec::new(), said: Said::default(), declared: raw.at });
        facts.issuers.push(place);
    }
    for u in 0..facts.units.len() {
        let kind = facts.kind_of(facts.issuers[u]);
        (facts.units[u].select, facts.units[u].liquidity) = (kind.and_then(|k| k.select), facts.units[u].liquidity.or(kind.and_then(|k| k.liquidity)));
    }
    for (at, words) in &d.budgets {
        budget(&mut facts, found, *at, words);
    }
    for (system, at) in &d.uses {
        if facts.system(system).is_none() {
            let diagnostic = unknown_system(&facts, system, *at);
            found.push(diagnostic);
        }
    }
    code_rules(&mut facts, found, &d.codes);
    check_props(&mut facts, found, &d.kinds, &placed);
    facts.known_slots = std::array::from_fn(|i| facts.word(KnownSlot::ALL[i].word()));
    facts
}

/// Each commodity's kind (`commodity VTI : fund`), resolved from the name written.
fn unit_kinds(facts: &mut Facts, found: &mut Vec<Diagnostic>, raw: &[RawUnit]) {
    for (unit, raw) in raw.iter().enumerate() {
        let Some((name, at)) = &raw.kind else { continue };
        match facts.kind(name) {
            Some(kind) => facts.units[unit].kind = Some(kind),
            None => {
                let d = unknown(facts, Noun::Kind, name, *at, facts.kind_ids.keys().map(String::as_str));
                found.push(d);
            }
        }
    }
}

/// Each `code` line's shapes, with what they are given on resolved: a place, a kind, or a claim. A name that is none of
/// them is said, once for the line.
fn code_rules(facts: &mut Facts, found: &mut Vec<Diagnostic>, raw: &[RawCode]) {
    for (patterns, on, at) in raw {
        let on = match on {
            None => None,
            Some((name, where_)) => {
                let named = facts.place(name).map(On::Place).or_else(|| facts.kind(name).map(On::Kind)).or_else(|| Claimed::of(name).map(|_| On::Claim));
                if named.is_none() {
                    let known = facts.place_names().chain(facts.kind_ids.keys().map(String::as_str));
                    let d = unknown(facts, Noun::PlaceOrKind, name, *where_, known);
                    found.push(d);
                    continue;
                }
                named
            }
        };
        facts.code_rules.extend(patterns.iter().map(|pattern| CodeRule { pattern: pattern.clone(), on, at: *at }));
    }
}

/// Every kind's words resolved, and what it does not say taken from its parent: one pass in pre-order, parents first.
fn kind_facts(facts: &mut Facts, found: &mut Vec<Diagnostic>, raw: &[(Raw, RawKind)]) {
    for (r, k) in raw {
        let Some(id) = facts.kind(&r.name) else { continue };
        if facts.kinds[id].declared != r.at {
            continue; // a duplicate, said already
        }
        let purpose = |p: &Option<(String, At)>, found: &mut Vec<Diagnostic>| p.as_ref().and_then(|(name, at)| purpose_named(facts, name, *at, found));
        let (p, pays) = (purpose(&k.purpose, found), purpose(&k.pays, found));
        let takes: Vec<Take> = k.takes.iter().filter_map(|((to, to_at), (from, from_at))| Some(Take { to: purpose_named(facts, to, *to_at, found)?, from: purpose_named(facts, from, *from_at, found)? })).collect();
        let owners: Vec<Id<KindInfo>> = k.owners.iter().filter_map(|(name, at)| entity_kind(facts, name, *at, found)).collect();
        let basis = choice::<Basis>(&k.basis, "basis", found);
        let select = select_of(&k.select, found);
        let sales_tax = k.sales_tax.and_then(|(rate, at)| sells(facts, id, &r.name, at, found).then_some(rate));
        let slots: Vec<Slot> = k.slots.iter().filter_map(|(name, ty, optional, at)| slot_type(facts, ty, *at, found).map(|ty| Slot { name: facts.intern(name), ty, optional: *optional, at: *at })).collect();
        let info = &mut facts.kinds[id];
        (info.purpose, info.pays, info.restricted, info.basis, info.select) = (p, pays, k.restricted, basis, select);
        (info.deferred, info.liquidity, info.owners, info.takes) = (k.deferred, k.liquidity, owners, takes);
        (info.sales_tax, info.slots) = (sales_tax, slots);
    }
    // Inherit: the tree is in pre-order, so a parent is complete before any child.
    let ids: Vec<_> = facts.kinds.iter().map(|(id, _)| id).collect();
    for id in ids {
        let Some(parent) = facts.kinds.parent(id) else { continue };
        let up = facts.kinds[parent].clone();
        let info = &mut facts.kinds[id];
        info.purpose = info.purpose.or(up.purpose);
        info.pays = info.pays.or(up.pays);
        info.restricted |= up.restricted;
        info.basis = info.basis.or(up.basis);
        info.select = info.select.or(up.select);
        info.deferred |= up.deferred;
        info.liquidity = info.liquidity.or(up.liquidity);
        info.sales_tax = info.sales_tax.or(up.sales_tax);
        if info.owners.is_empty() {
            info.owners = up.owners;
        }
        let own: Vec<Purpose> = info.takes.iter().map(|t| t.from).collect();
        info.takes.extend(up.takes.into_iter().filter(|t| !own.contains(&t.from)));
        let own: Vec<Word> = info.slots.iter().map(|s| s.name).collect();
        info.slots.extend(up.slots.into_iter().filter(|s| !own.contains(&s.name)));
    }
    // What is not said to be counted at cost is counted at none, in a place where gains wait for the money to leave.
    for id in facts.kinds.iter().map(|(id, _)| id).collect::<Vec<_>>() {
        let info = &mut facts.kinds[id];
        if info.deferred && info.basis.is_none() {
            info.basis = Some(Basis::Zero);
        }
    }
}

/// A purpose named in a kind's line, or an error that names the nearest.
fn purpose_named(facts: &Facts, name: &str, at: At, found: &mut Vec<Diagnostic>) -> Option<Purpose> {
    let purpose = facts.purpose(name);
    if purpose.is_none() {
        found.push(unknown(facts, Noun::Purpose, name, at, facts.purpose_ids.keys().map(String::as_str)));
    }
    purpose
}

/// A kind of entity named in an `owner` line, or an error that names the nearest.
fn entity_kind(facts: &Facts, name: &str, at: At, found: &mut Vec<Diagnostic>) -> Option<Id<KindInfo>> {
    let entity = facts.known(Known::Entity).expect("entity is a root kind");
    let entities = || facts.kinds.iter().filter(|&(k, _)| facts.kinds.is_a(k, entity)).map(|(_, k)| k.name.as_str());
    let Some(kind) = facts.kind(name) else {
        found.push(unknown(facts, Noun::Kind, name, at, entities()));
        return None;
    };
    if !facts.kinds.is_a(kind, entity) {
        found.push(Diagnostic::error(Code::Owner, format!("`{name}` is not a kind of entity, and an owner is one")).at(at.file, at.span, "this kind").help(format!("the kinds of entity here are {}", kinds_of(facts, entity))));
        return None;
    }
    Some(kind)
}

/// Which of a vocabulary's words a word is, said with the nearest as fixes if it is none; `what` names the word's role.
fn choice<V: Vocabulary>(word: &Option<(String, At)>, what: &str, found: &mut Vec<Diagnostic>) -> Option<V> {
    let (w, at) = word.as_ref()?;
    let chosen = V::of(w);
    if chosen.is_none() {
        let mut d = Diagnostic::error(Code::NotRead, format!("`{what} {w}`: a {what} is {}", V::words().map(|o| format!("`{o}`")).collect::<Vec<_>>().join(" or "))).at(at.file, at.span, "not one of them");
        for n in V::nearest(w) {
            d = d.fix(format!("did you mean `{}`?", n.word()), vec![Edit { file: at.file, span: at.span, text: n.word().to_owned() }]);
        }
        found.push(d);
    }
    chosen
}

/// `fifo`, `lifo`, `hifo` or `prorata`: how a kind, or a place, chooses.
fn select_of(word: &Option<(String, At)>, found: &mut Vec<Diagnostic>) -> Option<Select> {
    choice(word, "select", found)
}

/// `date`, `one of single | joint`, `person`, `SQFT`: a slot's type, as written, to its type.
fn slot_type(facts: &mut Facts, ty: &str, at: At, found: &mut Vec<Diagnostic>) -> Option<SlotType> {
    let ty = ty.trim();
    if let Some(plain) = Plain::of(ty) {
        return Some(plain.slot_type());
    }
    Some(match ty {
        _ if ty.starts_with(ONE_OF) => SlotType::OneOf(ty[ONE_OF.len()..].split('|').map(str::trim).filter(|o| !o.is_empty()).map(|o| facts.intern(o)).collect()),
        _ => match (facts.kind(ty), facts.unit(ty)) {
            (Some(kind), _) => SlotType::Entity(kind),
            (None, Some(unit)) => SlotType::Measure(unit),
            (None, None) => {
                let known = Plain::words().chain(facts.kind_ids.keys().map(String::as_str));
                let mut d = Diagnostic::error(Code::Slot, format!("`{ty}` is not a type a property can have")).at(at.file, at.span, "this slot");
                let written = find_in(facts, at, ty).unwrap_or(at.span);
                for n in nearest(ty, known) {
                    d = d.fix(format!("did you mean `{n}`?"), vec![Edit { file: at.file, span: written, text: n.to_owned() }]);
                }
                found.push(d.help("a slot is `has NAME TYPE`: `date`, `number`, `bool`, `percent`, `amount`, `purpose`, `system`, `one of a | b`, a kind (an entity of it) or a commodity (an amount of it)"));
                return None;
            }
        },
    })
}

/// Each declared place: its kind, its class from where the kind sits (under `asset` or `thing`: the owner's; under
/// `debt`: owed), its purpose, its slot values and what it says of itself, and the places it names (where an account
/// is held, where an envelope's money sits). The places declared, each with the lines it was declared by.
///
/// A thing is the owner's because of what it is, as an account is: `owner` is a property it has like any other, and
/// naming another owner does not make it a party's. v5 said the same, an asset being a place of the owner's.
fn places<'r>(facts: &mut Facts, found: &mut Vec<Diagnostic>, raw: &'r [RawPlace]) -> Vec<(Place, &'r RawPlace)> {
    let mut placed = Vec::new();
    for p in raw {
        let kind = p.kind.as_ref().and_then(|(k, at)| {
            let named = facts.kind(k);
            if named.is_none() {
                let d = unknown(facts, Noun::Kind, k, *at, facts.kind_ids.keys().map(String::as_str));
                found.push(d);
            }
            named
        });
        let traits = facts.traits_of(kind);
        let class = if traits.contains(Known::Debt) {
            Class::Debt
        } else if traits.contains(Known::Asset) || traits.contains(Known::Thing) {
            Class::Asset
        } else {
            Class::Outside
        };
        check_thing(facts, found, p, kind);
        let purpose = p.purpose.as_ref().and_then(|(name, at)| {
            let named = facts.purpose(name);
            if named.is_none() {
                let d = unknown(facts, Noun::Purpose, name, *at, facts.purpose_ids.keys().map(String::as_str));
                found.push(d);
            }
            named
        });
        let select = select_of(&p.select, found).or_else(|| kind.and_then(|k| facts.kinds[k].select));
        if p.raw.name == ME_NAME {
            // `entity me : person` says who the owner is: the built-in `me` takes its kind and properties.
            let me = &mut facts.places[ME.0 as usize];
            (me.kind, me.purpose, me.declared, me.select) = (kind, purpose, p.raw.at, select);
            facts.traits[ME.0 as usize] = traits;
            placed.push((ME, p));
            continue;
        }
        if let Some(Name::Place(earlier)) = facts.names.get(&p.raw.name).copied() {
            let first = facts.places[earlier.0 as usize].declared;
            found.push(
                Diagnostic::error(Code::Duplicate, format!("`{}` is declared twice", p.raw.name))
                    .at(p.raw.at.file, p.raw.at.span, "declared again here")
                    .with(first.file, first.span, "first declared here")
                    .help("a name means one thing; rename one of them"),
            );
            continue;
        }
        let info = PlaceInfo { name: p.raw.name.clone(), class, kind, at: None, via: None, purpose, select, props: Vec::new(), said: Said::default(), declared: p.raw.at };
        placed.push((add_place(facts, info), p));
    }
    for &(place, p) in &placed {
        let held_at = p.held_at.as_deref().and_then(|e| facts.place(e));
        let via = once(PlaceLine::Via, written(facts, place, PlaceLine::Via, &p.body.said, found), found).and_then(|(name, at)| {
            let named = facts.place(name);
            if named.is_none() {
                found.push(unknown(facts, Noun::Place, name, at, facts.place_names()));
            }
            named
        });
        let said = said(facts, place, &p.body.said, found);
        let info = &mut facts.places[place.0 as usize];
        (info.at, info.via, info.said) = (held_at, via, said);
    }
    placed
}

/// An `asset` is a thing of some kind (`asset house : home`): without a kind nothing says what it has, and a kind of
/// party or of account is declared another way, which the fix says.
fn check_thing(facts: &Facts, found: &mut Vec<Diagnostic>, p: &RawPlace, kind: Option<Id<KindInfo>>) {
    let (Some(keyword), Some(thing)) = (p.asset, facts.known(Known::Thing)) else { return };
    let name = &p.raw.name;
    let Some((written, at)) = &p.kind else {
        let d = Diagnostic::error(Code::Asset, format!("`{name}` is an asset of what kind?")).at(p.raw.at.file, p.raw.at.span, "no kind").help(format!("an asset is a thing of some kind, `asset {name} : KIND`; the kinds of thing here are {}", kinds_of(facts, thing)));
        return found.push(d);
    };
    // A kind nothing declares is said already; a kind of thing is what an asset is.
    let Some(kind) = kind.filter(|&k| !facts.kinds.is_a(k, thing)) else { return };
    let d = Diagnostic::error(Code::Asset, format!("`{written}` is not a kind of thing, and an asset is one")).at(at.file, at.span, "this kind");
    let traits = facts.traits_of(Some(kind));
    let d = if traits.contains(Known::Entity) {
        d.fix(format!("a {written} is a party: declare it `entity`"), vec![Edit { file: keyword.file, span: keyword.span, text: "entity".into() }])
    } else if traits.contains(Known::Asset) {
        d.fix(format!("a {written} is an account: declare it `account`"), vec![Edit { file: keyword.file, span: keyword.span, text: "account".into() }])
    } else {
        d.help(format!("the kinds of thing here are {}", kinds_of(facts, thing)))
    };
    found.push(d);
}

/// The kinds under `root`, written out for a help.
fn kinds_of(facts: &Facts, root: Id<KindInfo>) -> String {
    let names: Vec<String> = facts.kinds.iter().filter(|&(k, _)| k != root && facts.kinds.is_a(k, root)).map(|(_, k)| format!("`{}`", k.name)).collect();
    if names.is_empty() { "none: declare one with `kind home : thing`".into() } else { names.join(", ") }
}

/// Every value a kind or a place gives a slot is read by the slot's type, and every property written is a slot its kind
/// has: the meet of what is written with what its kinds allow is kept as a `Value`, and where it is empty, an error is
/// said and nothing is kept. A kind's defaults are then passed down to the kinds under it.
fn check_props(facts: &mut Facts, found: &mut Vec<Diagnostic>, kinds: &[(Raw, RawKind)], placed: &[(Place, &RawPlace)]) {
    let mut typed_defaults: Vec<(Id<KindInfo>, Vec<Prop>)> = Vec::new();
    for (r, k) in kinds {
        // A duplicate is said already.
        let Some(id) = facts.kind(&r.name).filter(|&id| facts.kinds[id].declared == r.at) else { continue };
        let kind = &facts.kinds[id];
        let mut defaults = Vec::new();
        for (key, value, at) in &k.defaults {
            match slot_of(facts, kind, key) {
                Some(slot) => match typed(facts, &slot.ty, value, line_at(facts, *at)) {
                    Ok(value) => defaults.push(Prop { slot: slot.name, value, at: *at }),
                    Err(wrong) => found.push(wrong.said(facts, key, value, *at, &slot.ty)),
                },
                None if Retired::of(key) == Some(Retired::Children) => found.push(children_gone(&kind.name, "family", *at)),
                None => {
                    let names: Vec<&str> = kind.slots.iter().map(|s| facts.word_name(s.name)).chain(KindLine::words()).collect();
                    found.push(not_read(at.file, at.span, key, &format!("kind `{}`", kind.name), names));
                }
            }
        }
        typed_defaults.push((id, defaults));
    }
    for (id, defaults) in typed_defaults {
        facts.kinds[id].defaults = defaults;
    }
    // Inherit: the tree is in pre-order, so a parent is complete before any child, and a kind's own default for a slot
    // shadows its ancestors'.
    let ids: Vec<_> = facts.kinds.iter().map(|(id, _)| id).collect();
    for id in ids {
        let Some(parent) = facts.kinds.parent(id) else { continue };
        let up = facts.kinds[parent].defaults.clone();
        let info = &mut facts.kinds[id];
        let own: Vec<Word> = info.defaults.iter().map(|p| p.slot).collect();
        info.defaults.extend(up.into_iter().filter(|p| !own.contains(&p.slot)));
    }
    for &(place, p) in placed {
        let Some(kind) = facts.places[place.0 as usize].kind.map(|k| &facts.kinds[k]) else { continue };
        // After a line this version does not read, the unknown lines are likely its own: one error, not one each.
        let mut unread = false;
        let mut props = Vec::new();
        for (key, value, at) in &p.body.props {
            match slot_of(facts, kind, key) {
                Some(slot) => match typed(facts, &slot.ty, value, line_at(facts, *at)) {
                    Ok(value) => props.push(Prop { slot: slot.name, value, at: *at }),
                    Err(wrong) => found.push(wrong.said(facts, key, value, *at, &slot.ty).with(slot.at.file, slot.at.span, "declared here")),
                },
                None if Unread::of(key).is_some() => {
                    found.push(not_yet(at.file, at.span, key));
                    unread = true;
                }
                None if unread => {}
                None if Retired::of(key) == Some(Retired::Children) => found.push(children_gone(&kind.name, facts.place_name(place), *at)),
                None if Elsewhere::of(key) == Some(Elsewhere::Budget) => {
                    let d = Diagnostic::error(Code::Budget, "a budget is of a purpose, not of a place").at(at.file, at.span, "under a place");
                    found.push(d.help(format!("write it under the purpose it limits, `purpose dining` with `  budget {value}` under it, or on a line of its own: `budget dining {value}`")));
                }
                None => {
                    let names: Vec<&str> = kind.slots.iter().map(|s| facts.word_name(s.name)).chain(PlaceLine::words()).collect();
                    let mut d = Diagnostic::error(Code::Slot, format!("a {} has no `{key}`", kind.name)).at(at.file, at.span, "not something it has");
                    for n in nearest(key, names.iter().copied()) {
                        d = d.fix(format!("did you mean `{n}`?"), vec![Edit { file: at.file, span: at.span, text: n.to_owned() }]);
                    }
                    let own: Vec<String> = kind.slots.iter().map(|s| format!("`{}`", facts.word_name(s.name))).collect();
                    d = if own.is_empty() {
                        d.help(format!("a {} has no properties to set; to give it one, declare it on the kind: `has {key} TYPE`", kind.name))
                    } else {
                        d.help(format!("a {} has {}", kind.name, own.join(", ")))
                    };
                    found.push(d);
                }
            }
        }
        facts.places[place.0 as usize].props = props;
    }
}

/// The error for a `children` line: dependents are people, each declared with a `born` and the return that claims them.
/// `claimer` is the entity whose return the example claims them on.
fn children_gone(kind: &str, claimer: &str, at: At) -> Diagnostic {
    Diagnostic::error(Code::Slot, format!("a {kind} has no `children`: a child is a person, claimed on a return"))
        .at(at.file, at.span, "not something it has")
        .help(format!("declare each child, with the lines `entity kid : person`, `  born 2019-08-22` and `  claimed-by {claimer}`; a law counts them with `dependents(...)`"))
}

/// The slot of a kind that goes by `name`.
pub(crate) fn slot_of<'k>(facts: &Facts, kind: &'k KindInfo, name: &str) -> Option<&'k Slot> {
    let word = facts.word(name)?;
    kind.slots.iter().find(|s| s.name == word)
}

fn describe(facts: &Facts, ty: &SlotType) -> String {
    match ty {
        SlotType::Date => "a date".into(),
        SlotType::Number => "a number".into(),
        SlotType::Bool => "`true` or `false`".into(),
        SlotType::Percent => "a percentage".into(),
        SlotType::Amount => "an amount".into(),
        SlotType::Purpose => "a purpose".into(),
        SlotType::System => "a system".into(),
        SlotType::OneOf(options) => format!("one of {}", options.iter().map(|&o| facts.word_name(o)).collect::<Vec<_>>().join(" | ")),
        SlotType::Entity(k) => format!("a {}", facts.kinds[*k].name),
        SlotType::Measure(u) => format!("an amount of {}", facts.unit_name(*u)),
    }
}

/// Why a written value is not of its slot's type, and the edits that would mend it.
pub(crate) struct Wrong {
    why: String,
    fixes: Vec<(String, Edit)>,
    /// The values it may have been, nearest what was written first.
    choices: Vec<(String, Edit)>,
}

impl Wrong {
    fn new(why: impl Into<String>) -> Wrong {
        Wrong { why: why.into(), fixes: Vec::new(), choices: Vec::new() }
    }

    /// The error for `key value`, written at `at`, where the slot is of type `ty`.
    pub(crate) fn said(self, facts: &Facts, key: &str, value: &str, at: At, ty: &SlotType) -> Diagnostic {
        let d = Diagnostic::error(Code::Slot, format!("`{key} {value}`: {}", self.why)).at(at.file, at.span, format!("`{key}` is {}", describe(facts, ty)));
        let d = self.fixes.into_iter().fold(d, |d, (title, edit)| d.fix(title, vec![edit]));
        self.choices.into_iter().fold(d, |d, (title, edit)| d.choice(title, vec![edit]))
    }
}

/// A value written for a slot, read by the slot's type. `line` is the whole line it is written on.
pub(crate) fn typed(facts: &Facts, ty: &SlotType, value: &str, line: At) -> Result<Value, Wrong> {
    let words: Vec<&str> = value.split_whitespace().collect();
    let first = words.first().copied().unwrap_or("");
    // A value of one word reads nothing after it.
    let one = |read: Result<Value, String>| match (read, words.get(1..)) {
        (Ok(_), Some([more, ..])) => Err(Wrong::new(format!("`{more}` is not read after it"))),
        (read, _) => read.map_err(Wrong::new),
    };
    match ty {
        SlotType::Date => one(Day::parse(first.as_bytes()).map(Value::Day).ok_or_else(|| "not a date: write it `2026-03-15`".to_owned())),
        SlotType::Number => one(Ratio::parse(&first.replace('_', "")).map(Value::Number).ok_or_else(|| "not a number".to_owned())),
        SlotType::Bool => one(Truth::of(first).map(|truth| Value::Bool(truth.value())).ok_or_else(|| "write `true` or `false`".to_owned())),
        SlotType::Percent => one(Ratio::parse(first).map(Value::Percent).ok_or_else(|| "not a percentage: write it `4.5%`".to_owned())),
        SlotType::Purpose => one(facts.purpose(first).map(Value::Purpose).ok_or_else(|| format!("no purpose is called `{first}`"))),
        SlotType::OneOf(options) => {
            let names: Vec<&str> = options.iter().map(|&o| facts.word_name(o)).collect();
            let all = names.iter().map(|name| format!("`{name}`")).collect::<Vec<_>>().join(", ");
            one(facts.word(first).filter(|w| options.contains(w)).map(Value::Choice).ok_or_else(|| format!("it is one of {all}"))).map_err(|mut wrong| {
                // Every option is a choice, the nearest to what was written first.
                if let Some(span) = ends_with(facts, line, first) {
                    let near = nearest(first, names.iter().copied());
                    let rest = names.iter().copied().filter(|name| !near.contains(name));
                    wrong.choices = near.iter().copied().chain(rest).map(|name| (format!("write `{name}`"), Edit { file: line.file, span, text: name.to_owned() })).collect();
                }
                wrong
            })
        }
        SlotType::Entity(kind) => one(match facts.place(first) {
            Some(p) if facts.places[p.0 as usize].kind.is_some_and(|k| facts.kinds.is_a(k, *kind)) => Ok(Value::Entity(p)),
            Some(_) => Err(format!("`{first}` is not a {}", facts.kinds[*kind].name)),
            None => Err(format!("no place is called `{first}`")),
        }),
        SlotType::System => one(facts.system(first).map(Value::System).ok_or_else(|| format!("no system is called `{first}`"))).map_err(|mut wrong| {
            // The systems nearest in name, as choices to write instead.
            if let Some(span) = ends_with(facts, line, first) {
                let names = facts.systems.iter().map(|(_, system)| system.name.as_str());
                wrong.choices = nearest(first, names).into_iter().map(|name| (format!("write `{name}`"), Edit { file: line.file, span, text: name.to_owned() })).collect();
            }
            wrong
        }),
        SlotType::Amount => amount(facts, None, &words, line).map(|(units, unit)| Value::Amount(units, unit)),
        SlotType::Measure(of) => amount(facts, Some(*of), &words, line).map(|(units, unit)| Value::Measure(units, unit)),
    }
}

/// The span of `word`, if it is the last word of the line `line`: what a fix replaces.
fn ends_with(facts: &Facts, line: At, word: &str) -> Option<Span> {
    let span = Span { start: line.span.end.checked_sub(word.len() as u32)?, end: line.span.end };
    (facts.text(At { file: line.file, span }) == word).then_some(span)
}

/// `1_000 USD`: a number and the commodity it counts, read at that commodity's scale. The amount of a measure slot is
/// in the measure.
fn amount(facts: &Facts, measure: Option<Unit>, words: &[&str], line: At) -> Result<(Qty, Unit), Wrong> {
    let edit = |span: Span, text: String| Edit { file: line.file, span, text };
    let end = Span { start: line.span.end, end: line.span.end };
    let last = |word: &str| ends_with(facts, line, word);
    let &[number, name] = words else {
        let usage = match measure {
            Some(of) => format!("an amount of {} is a number and {}", facts.unit_name(of), facts.unit_name(of)),
            None => "an amount is a number and its commodity: `1_000 USD`".to_owned(),
        };
        let mut wrong = Wrong::new(usage);
        if let (Some(of), [number]) = (measure, words)
            && Qty::parse(number, facts.scale(of)).is_ok()
        {
            let unit = facts.unit_name(of);
            wrong.fixes.push((format!("write it in {unit}"), edit(end, format!(" {unit}"))));
        }
        return Err(wrong);
    };
    let Some(unit) = facts.unit(name) else {
        let mut wrong = Wrong::new(format!("no commodity is called `{name}`"));
        let known: Vec<&str> = match measure {
            Some(of) => vec![facts.unit_name(of)],
            None => facts.units.iter().map(|u| u.name.as_str()).collect(),
        };
        if let Some(span) = last(name) {
            wrong.fixes = nearest(name, known).into_iter().map(|near| (format!("did you mean `{near}`?"), edit(span, near.to_owned()))).collect();
        }
        return Err(wrong);
    };
    if let Some(of) = measure.filter(|&of| of != unit) {
        return Err(Wrong::new(format!("it is an amount of {}, not of {name}", facts.unit_name(of))));
    }
    Qty::parse(number, facts.scale(unit)).map(|units| (units, unit)).map_err(|why| Wrong::new(format!("`{number}` {why}")))
}

/// A place nobody names: a commodity's issuer. The kinds it is of are settled with it.
fn push_place(facts: &mut Facts, info: PlaceInfo) -> Place {
    let place = Place(facts.places.len() as u32);
    let traits = facts.traits_of(info.kind);
    facts.traits.push(traits);
    facts.places.push(info);
    place
}

pub(crate) fn add_place(facts: &mut Facts, info: PlaceInfo) -> Place {
    let name = info.name.clone();
    let place = push_place(facts, info);
    facts.names.insert(name, Name::Place(place));
    place
}

/// `budget groceries 350 USD monthly`.
fn budget(facts: &mut Facts, found: &mut Vec<Diagnostic>, at: At, words: &[String]) {
    let usage = "a budget is written `budget PURPOSE AMOUNT UNIT monthly` (or `yearly`)";
    let [purpose, amount, unit, period, ..] = words else {
        found.push(Diagnostic::error(Code::Syntax, "this budget is missing a part").at(at.file, at.span, usage));
        return;
    };
    let Some(p) = facts.purpose(purpose) else {
        let d = unknown(facts, Noun::Purpose, purpose, at, facts.purpose_ids.keys().map(String::as_str));
        found.push(d);
        return;
    };
    let Some(u) = facts.unit(unit) else {
        let d = unknown(facts, Noun::Commodity, unit, at, facts.units.iter().map(|u| u.name.as_str()));
        found.push(d);
        return;
    };
    let Some(period) = Period::of(period) else {
        found.push(Diagnostic::error(Code::Syntax, format!("a budget is monthly or yearly, not `{period}`")).at(at.file, at.span, usage));
        return;
    };
    match Qty::parse(amount, facts.scale(u)) {
        Ok(limit) => facts.budgets.push(Budget { purpose: p, limit, unit: u, period, at }),
        Err(e) => found.push(Diagnostic::error(Code::Amount, format!("`{amount}` {e}")).at(at.file, at.span, usage)),
    }
}

/// What each `extend` names must be a kind, and what is under it must be laws: a slot, a default, a purpose or a `pays`
/// is the kind's, and is written where the kind is declared. When that is a file of the book the line can be moved there.
fn extensions(facts: &Facts, found: &mut Vec<Diagnostic>, extensions: &[Extension]) {
    for extension in extensions {
        let Some(&kind) = facts.kind_ids.get(&extension.name) else {
            found.push(unknown(facts, Noun::Kind, &extension.name, extension.at, facts.kind_ids.keys().map(String::as_str)));
            continue;
        };
        let declared = facts.kinds[kind].declared;
        let built_in = declared == At::default();
        let (path, text) = facts.sources.get(declared.file as usize).map_or(("", ""), |(path, text)| (path.as_str(), text.as_str()));
        let in_book = !built_in && !path.starts_with('<');
        let whereabouts = if built_in { "built into Axiom".to_owned() } else { format!("{path}, line {}", text[..declared.span.start as usize].matches('\n').count() + 1) };
        for &line in &extension.foreign {
            let written = facts.sources[line.file as usize].1[line.span.start as usize..line.span.end as usize].trim().to_owned();
            let mut d = Diagnostic::error(Code::Extend, format!("`extend {}` holds laws only, and the kind is declared elsewhere", extension.name))
                .at(line.file, line.span, "not a law")
                .with(extension.at.file, extension.at.span, format!("`{}` is declared in {whereabouts}", extension.name));
            if in_book {
                let after = end_of_block(text, declared.span.start as usize);
                let insert = Edit { file: declared.file, span: Span { start: after as u32, end: after as u32 }, text: format!("  {written}\n") };
                d = d.choice(format!("move the line under `kind {}`", extension.name), vec![remove_line(facts, line), insert]);
            }
            found.push(d.help(format!("a slot, a default, a purpose or a `pays` is the kind's: write it under `kind {}` where it is declared ({whereabouts}); `extend` adds laws", extension.name)));
        }
    }
}

/// Where the block of the declaration that has `from` in its first line ends: after its last indented line.
fn end_of_block(text: &str, from: usize) -> usize {
    let head = text[from..].find('\n').map_or(text.len(), |n| from + n + 1);
    let mut end = head;
    let mut at = head;
    for line in text[head..].split_inclusive('\n') {
        at += line.len();
        if line.trim().is_empty() {
            continue;
        }
        if !line.starts_with([' ', '\t']) {
            break;
        }
        end = at;
    }
    end
}

/// The diagnostic for a name nothing declares: the same name in other capitals, else the nearest names as fixes,
/// else how to declare it.
pub(crate) fn unknown<'a>(facts: &Facts, what: Noun, name: &str, at: At, known: impl IntoIterator<Item = &'a str>) -> Diagnostic {
    let known: Vec<&str> = known.into_iter().collect();
    let span = find_in(facts, at, name).unwrap_or(at.span);
    if let Some(same) = known.iter().find(|k| k.eq_ignore_ascii_case(name)) {
        let d = Diagnostic::error(Code::UnknownName, format!("no {} is called `{name}`; names are exact, and there is a `{same}`", what.noun())).at(at.file, at.span, "written in other capitals");
        return d.fix(format!("write it `{same}`"), vec![Edit { file: at.file, span, text: (*same).to_owned() }]);
    }
    let mut d = Diagnostic::error(Code::UnknownName, format!("no {} is called `{name}`", what.noun())).at(at.file, at.span, "not declared anywhere");
    let near = nearest(name, known.iter().copied());
    for n in &near {
        d = d.fix(format!("did you mean `{n}`?"), vec![Edit { file: at.file, span, text: (*n).to_owned() }]);
    }
    if near.is_empty() {
        d = d.help(match what {
            Noun::Place => format!("declare it: `entity {name}` for someone paid or paying, or an account under the entity that holds it (`  {name} : deposit`)"),
            Noun::PlaceOrKind => format!("declare the kind of place it is given on, `kind {name} : deposit`, or the place itself"),
            Noun::Purpose => {
                let parent = ["home", "fun", "food", "transport"].into_iter().find(|p| known.contains(p)).unwrap_or("transfer");
                format!("declare it: `purpose {name}`, or under one it is a part of: `purpose {name} : {parent}`")
            }
            Noun::Commodity => format!("declare it: `commodity {name}`, with `precision 2` under it for cents"),
            Noun::Asset => format!("declare it with its kind: `asset {name} : home`"),
            Noun::Entity | Noun::Kind | Noun::System => format!("declare it: `{} {name}`", what.noun()),
        });
    }
    d
}

/// The span of `word` within the span `at`, to point a fix at the word and not the line.
fn find_in(facts: &Facts, at: At, word: &str) -> Option<Span> {
    let slice = facts.sources.get(at.file as usize)?.1.get(at.span.range())?;
    let offset = slice.find(word)? as u32;
    Some(Span { start: at.span.start + offset, end: at.span.start + offset + word.len() as u32 })
}

/// How a length of time is written, for a help.
const LENGTHS: &str = "write days, weeks, months or years: `liquidity 3d`, `2w`, `6m`, `1y`";

/// How a sales tax is written, for a help.
const SALES_TAX: &str = "write the rate as a percentage above nothing and below 100%: `sales-tax 8.625%`";

/// `8.625%`: the share of a price that is tax, as a rate on the price without it. A percentage above nothing and below
/// the whole of the price; `at` is where it is written, or the line's key if it is not.
pub(crate) fn sales_tax(text: &str, at: At, found: &mut Vec<Diagnostic>) -> Option<Ratio> {
    let wrong = |why: &str, label: &str| Diagnostic::error(Code::SalesTax, format!("`sales-tax {text}`: {why}")).at(at.file, at.span, label).help(SALES_TAX);
    if text.is_empty() {
        found.push(Diagnostic::error(Code::SalesTax, "`sales-tax` what rate?").at(at.file, at.span, "a rate goes after this").help(SALES_TAX));
        return None;
    }
    let Some(rate) = Ratio::parse(text).filter(|_| text.ends_with('%')) else {
        found.push(wrong("a sales tax is a percentage", "not a percentage"));
        return None;
    };
    if rate.num <= 0 {
        found.push(wrong("a sales tax is above nothing", "nothing or less"));
        return None;
    }
    if rate.num >= rate.den {
        found.push(wrong("a sales tax is below 100%, the whole of the price", "100% or more"));
        return None;
    }
    Some(rate)
}

/// Whether a kind's things are parties, whom a price is paid to: a `sales-tax` line says nothing under any other.
fn sells(facts: &Facts, kind: Id<KindInfo>, name: &str, at: At, found: &mut Vec<Diagnostic>) -> bool {
    let party = facts.known(Known::Entity).is_some_and(|entity| facts.kinds.is_a(kind, entity));
    if !party {
        found.push(Diagnostic::error(Code::Slot, format!("a {name} has no `sales-tax`")).at(at.file, at.span, "not something it has").help("`sales-tax` is the tax a party's price includes; write it under a kind of entity"));
    }
    party
}

/// `5d`, `2w`, `3m`, `1y`, or a run of them (`59y6m`): how long a holding takes to turn into money.
fn length(text: &str, at: At, found: &mut Vec<Diagnostic>) -> Option<Length> {
    let length = Length::parse(text.as_bytes());
    if length.is_none() {
        found.push(Diagnostic::error(Code::NotRead, format!("`liquidity {text}`: a liquidity is a length of time")).at(at.file, at.span, "not a length").help(LENGTHS));
    }
    length
}

/// What the lines under a place say of it, resolved once every place is declared, so that a line may name a place
/// declared after it: whose it is (`owner family`), the household it belongs to (`member family`), how long it takes
/// to turn into money (`liquidity 5d`), the tax its prices include (`sales-tax 8.625%`), whose dependent it is
/// (`claimed-by family`), and where it lives (`lives us/ca until 2025-06-30`).
fn said(facts: &Facts, place: Place, lines: &[Written], found: &mut Vec<Diagnostic>) -> Said {
    let owner = entity_line(facts, place, PlaceLine::Owner, None, lines, found);
    let member = entity_line(facts, place, PlaceLine::Member, None, lines, found);
    let residences = residences(facts, place, lines, found);
    let lives = residences.first().map(|residence| residence.at);
    let claimed_by = entity_line(facts, place, PlaceLine::ClaimedBy, Some(Known::Taxpayer), lines, found).and_then(|claim| claimed(facts, place, member, lives, claim, found));
    let liquidity = once(PlaceLine::Liquidity, written(facts, place, PlaceLine::Liquidity, lines, found), found).and_then(|(text, at)| length(text, at, found));
    let holds = once(PlaceLine::Holds, written(facts, place, PlaceLine::Holds, lines, found), found).and_then(|(text, at)| holds(facts, text, at, found));
    let sales_tax = once(PlaceLine::SalesTax, written(facts, place, PlaceLine::SalesTax, lines, found), found).and_then(|(text, line)| {
        // An error points at the rate, or at the line's key if there is none.
        let at = if text.is_empty() { line } else { At { span: find_in(facts, line, text).unwrap_or(line.span), ..line } };
        sales_tax(text, at, found)
    });
    Said { owner, member: member.map(|(member, _)| member), claimed_by, liquidity, holds, sales_tax, residences }
}

/// `holds EUR, USD`: the commodities, each one the book declares. A name it does not is said with the nearest, and
/// the line then says nothing, so nothing is held against a list that is not what was meant.
fn holds(facts: &Facts, text: &str, at: At, found: &mut Vec<Diagnostic>) -> Option<(Vec<Unit>, At)> {
    let names: Vec<&str> = text.split([',', ' ']).filter(|name| !name.is_empty()).collect();
    if names.is_empty() {
        found.push(Diagnostic::error(Code::Syntax, "`holds` which commodities?").at(at.file, at.span, "a commodity goes after this").help("write them after it: `holds EUR, USD`"));
        return None;
    }
    let mut units = Vec::with_capacity(names.len());
    for name in names {
        match facts.unit(name) {
            Some(unit) => units.push(unit),
            None => {
                found.push(unknown(facts, Noun::Commodity, name, at, facts.units.iter().map(|u| u.name.as_str())));
                return None;
            }
        }
    }
    Some((units, at))
}

/// What a place's `Said` and its kind settle together, once the contracts have added their places: whose each place
/// is (its `owner`, else the taxpayer it is held at, else the owner; an entity owns itself), how long it takes to turn
/// into money and what tax its prices include (its own, else its kind's), and who the resident is.
pub(crate) fn standing(facts: &mut Facts, found: &mut Vec<Diagnostic>) {
    let standing: Vec<Standing> = (0..facts.places.len() as u32).map(|p| stand(facts, Place(p), found)).collect();
    facts.resident = (0..standing.len() as u32).map(Place).filter(|&p| !facts.residences(p).is_empty()).min_by_key(|&p| p != ME);
    facts.standing = standing;
}

fn stand(facts: &Facts, place: Place, found: &mut Vec<Diagnostic>) -> Standing {
    let said = &facts.places[place.0 as usize].said;
    if let (Some((owner, at)), Some(kind)) = (said.owner, facts.kind_of(place)) {
        misowned(facts, place, kind, owner, at, found);
    }
    let holder = facts.places[place.0 as usize].at.filter(|&at| facts.is(at, Known::Taxpayer));
    let owner = said.owner.map(|(owner, _)| owner).or(holder).unwrap_or(if is_entity(facts, place) { place } else { ME });
    let liquidity = said.liquidity.or(facts.kind_of(place).and_then(|k| k.liquidity));
    let sales_tax = said.sales_tax.or(facts.kind_of(place).and_then(|k| k.sales_tax));
    Standing { owner, liquidity, sales_tax }
}

/// Whether a place is an entity: a party, or the owner.
pub fn is_entity(facts: &Facts, place: Place) -> bool {
    place == ME || facts.is(place, Known::Entity)
}

/// The lines under a place that say `line`, as written, each with the whole of the line it is on. `lives` and `member`
/// are an entity's, and `liquidity` an account's or a thing's: said where they are not, and read nowhere.
fn written<'b>(facts: &Facts, place: Place, key: PlaceLine, lines: &'b [Written], found: &mut Vec<Diagnostic>) -> Vec<(&'b str, At)> {
    let said = lines.iter().filter(|w| w.key == key).map(|w| (w.value.as_str(), line_at(facts, w.at)));
    if key.whose().admits(is_entity(facts, place)) {
        return said.collect();
    }
    let kind = facts.kind_of(place).map_or("place", |k| k.name.as_str());
    for (_, at) in said {
        let d = Diagnostic::error(Code::Slot, format!("a {kind} has no `{}`", key.word())).at(at.file, at.span, "not something it has");
        found.push(match key {
            PlaceLine::Liquidity => d.help("`liquidity` is how long an account or a thing takes to turn into money; write it under the account"),
            PlaceLine::Holds => d.help("`holds` is what an account may hold; write it under the account"),
            PlaceLine::SalesTax => d.help("`sales-tax` is the tax a party's price includes; write it under the entity paid"),
            PlaceLine::ClaimedBy => d.help("`claimed-by` says whose return a person is a dependent on; write it under the person: `entity kid : person`"),
            _ => d.help(format!("`{}` is written under the entity whose return it is: `entity me : person`", key.word())),
        });
    }
    Vec::new()
}

/// The first line that says a property; each later one is said, and read nowhere.
fn once<'b>(key: PlaceLine, lines: Vec<(&'b str, At)>, found: &mut Vec<Diagnostic>) -> Option<(&'b str, At)> {
    let mut lines = lines.into_iter();
    let (first, at) = lines.next()?;
    let word = key.word();
    for (_, again) in lines {
        found.push(Diagnostic::error(Code::Duplicate, format!("`{word}` is said twice")).at(again.file, again.span, "said again here").with(at.file, at.span, "first said here").help(format!("a place has one `{word}`; remove one")));
    }
    Some((first, at))
}

/// The line a property is written on, from its key to the end of what it says: a label under all of it.
pub fn line_at(facts: &Facts, key: At) -> At {
    let text = &facts.sources[key.file as usize].1;
    let start = key.span.start as usize;
    let line = &text[start..text[start..].find('\n').map_or(text.len(), |n| start + n)];
    let said = line.find("//").map_or(line, |cut| &line[..cut]);
    At { file: key.file, span: Span { start: key.span.start, end: (start + said.trim_end().len()) as u32 } }
}

/// The entity an `owner`, `member` or `claimed-by` line names, and the line: an error if it names none, or names something
/// else, or, when `of` is a kind, an entity that is not one.
fn entity_line(facts: &Facts, place: Place, key: PlaceLine, of: Option<Known>, lines: &[Written], found: &mut Vec<Diagnostic>) -> Option<(Place, At)> {
    let word = key.word();
    let (value, at) = once(key, written(facts, place, key, lines, found), found)?;
    let words: Vec<&str> = value.split_whitespace().collect();
    let [name] = words[..] else {
        found.push(Diagnostic::error(Code::Syntax, format!("`{word}` names one entity")).at(at.file, at.span, format!("`{word} {value}`")).help(format!("write `{word} NAME`")));
        return None;
    };
    let fits = |p: Place| is_entity(facts, p) && of.is_none_or(|kind| facts.is(p, kind));
    let entities = || (0..facts.places.len() as u32).map(Place).filter(|&p| fits(p)).map(|p| facts.place_name(p));
    let Some(named) = facts.place(name) else {
        found.push(unknown(facts, Noun::Entity, name, at, entities()));
        return None;
    };
    if !is_entity(facts, named) {
        let what = facts.kind_of(named).map_or("no entity".to_owned(), |k| format!("a {}", k.name));
        let mut d = Diagnostic::error(Code::Syntax, format!("`{name}` is not an entity, and `{word}` names one")).at(at.file, at.span, format!("`{name}` is {what}"));
        for near in nearest(name, entities()) {
            d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: at.file, span: find_in(facts, at, name).unwrap_or(at.span), text: near.to_owned() }]);
        }
        found.push(d);
        return None;
    }
    if let Some(kind) = of.filter(|&kind| !facts.is(named, kind)) {
        let (wanted, what) = (kind.name(), facts.kind_of(named).map_or("no entity".to_owned(), |k| format!("a {}", k.name)));
        let mut d = Diagnostic::error(Code::Syntax, format!("`{name}` is not a {wanted}, and `{word}` names one")).at(at.file, at.span, format!("`{name}` is {what}"));
        let candidates: Vec<&str> = entities().collect();
        let near = nearest(name, candidates.iter().copied());
        let offered: Vec<&str> = if near.is_empty() { candidates.into_iter().take(3).collect() } else { near };
        for entity in offered {
            d = d.choice(format!("name `{entity}`"), vec![Edit { file: at.file, span: find_in(facts, at, name).unwrap_or(at.span), text: entity.to_owned() }]);
        }
        found.push(d.help(format!("a {wanted} is declared as an entity: `entity family : household`, or `entity me : person`")));
        return None;
    }
    Some((named, at))
}

/// The taxpayer a `claimed-by` line names, unless the line cannot stand: a person is no dependent of themselves, and not
/// a filer of the return that claims them (`member` and `claimed-by` the same entity), so that the filers of a return and
/// its dependents are told apart. Either line may go. A dependent may file a return of its own (a member of another
/// household, or one that lives under a system), which the book does not figure with the claiming return: that is said.
fn claimed(facts: &Facts, place: Place, member: Option<(Place, At)>, lives: Option<At>, (by, at): (Place, At), found: &mut Vec<Diagnostic>) -> Option<Place> {
    let name = facts.place_name(place);
    if by == place {
        let d = Diagnostic::error(Code::Dependent, format!("`{name}` cannot be claimed by itself")).at(at.file, at.span, "claimed by itself").choice("remove the line", vec![remove_line(facts, at)]);
        found.push(d.help("a dependent is claimed on another taxpayer's return: `claimed-by family`"));
        return None;
    }
    let Some((household, member_at)) = member.filter(|&(household, _)| household == by) else {
        if let Some(files) = member.map(|(_, files)| files).or(lives) {
            let d = Diagnostic::warning(Code::Dependent, format!("`{name}` is claimed by `{}` and files a return of its own", facts.place_name(by)))
                .at(at.file, at.span, "claimed here")
                .with(files.file, files.span, "files here")
                .choice("it is a dependent: remove the line that makes it file", vec![remove_line(facts, files)])
                .choice("it files its own return: remove `claimed-by`", vec![remove_line(facts, at)]);
            found.push(d.help("the return that claims a dependent has the credits for it whether or not the dependent files; the dependent's own return is outside this book"));
        }
        return Some(by);
    };
    let d = Diagnostic::error(Code::Dependent, format!("`{name}` is a member of `{}` and a dependent claimed by it", facts.place_name(household)))
        .at(at.file, at.span, "claimed here")
        .with(member_at.file, member_at.span, "a member here")
        .choice("it is a dependent: remove `member`", vec![remove_line(facts, member_at)])
        .choice("it files with the household: remove `claimed-by`", vec![remove_line(facts, at)]);
    found.push(d.help("a member files on the return, and a dependent is claimed on it: a person is one or the other"));
    None
}

/// The edit that removes the whole line `at` is on, its end of line included.
pub(crate) fn remove_line(facts: &Facts, at: At) -> Edit {
    let text = &facts.sources[at.file as usize].1;
    let (start, end) = (at.span.start as usize, at.span.end as usize);
    let from = text[..start].rfind('\n').map_or(0, |n| n + 1);
    let to = text[end..].find('\n').map_or(text.len(), |n| end + n + 1);
    Edit { file: at.file, span: Span { start: from as u32, end: to as u32 }, text: String::new() }
}

/// A kind that names who may own its things (`owner taxpayer`) is owned by no one else but the book's owner.
fn misowned(facts: &Facts, place: Place, kind: &KindInfo, owner: Place, at: At, found: &mut Vec<Diagnostic>) {
    let fits = |p: Place| p == ME || facts.places[p.0 as usize].kind.is_some_and(|k| kind.owners.iter().any(|&of| facts.kinds.is_a(k, of)));
    if kind.owners.is_empty() || fits(owner) {
        return;
    }
    let allowed = kind.owners.iter().map(|&k| facts.kinds[k].name.as_str()).collect::<Vec<_>>().join(" or a ");
    let (name, whose) = (facts.place_name(place), facts.place_name(owner));
    let mut d = Diagnostic::error(Code::Owner, format!("`{name}` is owned by `{whose}`, and a {} belongs to a {allowed}", kind.name)).at(at.file, at.span, format!("`{whose}` is not a {allowed}"));
    let candidates: Vec<&str> = (0..facts.places.len() as u32).map(Place).filter(|&p| is_entity(facts, p) && fits(p)).map(|p| facts.place_name(p)).collect();
    let near = nearest(whose, candidates.iter().copied());
    let offered: Vec<&str> = if near.is_empty() { candidates.into_iter().take(3).collect() } else { near };
    for entity in offered {
        d = d.choice(format!("make `{entity}` its owner"), vec![Edit { file: at.file, span: find_in(facts, at, whose).unwrap_or(at.span), text: entity.to_owned() }]);
    }
    found.push(d);
}

/// The residences written under an entity: each a system the book knows, and days that run forward.
fn residences(facts: &Facts, place: Place, lines: &[Written], found: &mut Vec<Diagnostic>) -> Vec<Residence> {
    let mut residences = Vec::new();
    for (text, at) in written(facts, place, PlaceLine::Lives, lines, found) {
        let (system, from, until) = match residence(text) {
            Ok(read) => read,
            Err(why) => {
                found.push(Diagnostic::error(Code::Residence, why).at(at.file, at.span, "this residence").help("write it as `lives us/ca until 2025-06-30`"));
                continue;
            }
        };
        let Some(id) = facts.system(system) else {
            found.push(unknown_system(facts, system, at));
            continue;
        };
        if let (Some(from), Some(until)) = (from, until)
            && until < from
        {
            found.push(Diagnostic::error(Code::Residence, format!("`{system}` would end {until}, before it begins {from}")).at(at.file, at.span, "this residence").help("a residence ends on or after the day it begins"));
        } else {
            residences.push(Residence { system: id, from, until, at });
        }
    }
    residences
}

/// `us/ca until 2025-06-30`: the system, and the days it covers, or why it cannot be read.
fn residence(text: &str) -> Result<(&str, Option<Day>, Option<Day>), String> {
    let mut words = text.split_whitespace();
    let system = words.next().ok_or("name the system the entity lives in")?;
    let (mut from, mut until) = (None, None);
    while let Some(word) = words.next() {
        let Some(bound @ (Particle::From | Particle::Until)) = Particle::of(word) else {
            return Err(format!("`{word}` is neither `from` nor `until`"));
        };
        let day = words.next().and_then(|d| Day::parse(d.as_bytes())).ok_or_else(|| format!("`{word}` takes a date such as 2025-06-30"))?;
        if bound == Particle::From {
            from = Some(day);
        } else {
            until = Some(day);
        }
    }
    Ok((system, from, until))
}

/// The diagnostic for a system nothing ships or writes.
fn unknown_system(facts: &Facts, name: &str, at: At) -> Diagnostic {
    unknown(facts, Noun::System, name, at, facts.systems.iter().map(|(_, system)| system.name.as_str()))
        .note_that("the systems Axiom ships are the US federal laws (`us`), its states and cities (`us/ca`, `us/ny/nyc` …) and the accounts they make (`us/401k`, `us/529` …)")
}
