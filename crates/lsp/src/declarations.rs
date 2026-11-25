//! Declarations in the editor: what may be written under a place, a kind, a law or a source, what a slot is and holds,
//! and where each is declared.
//!
//! A line is read against the item it is indented under: the nearest line above it with less indentation, from the
//! document's line table. A line being typed may not be in the table (a blank line has no tokens), so the item is
//! found from the line's indentation, not from its own entry. Everything offered comes from the book's typed facts, or
//! from the lists the model, the laws and the importer read their own lines by, so the editor cannot offer a word that
//! the book would not read.

use axiom_core::Id;
use axiom_engine::{Place, Unit};
use axiom_import::{Builtin, Declared, SourceLine};
use axiom_laws::{Function, Keyword, Laws, Occasion, StepWord, TallyId, TriggerWord, Var};
use axiom_model::{At, Book, Item, KindInfo, KindLine, Known, ONE_OF, Plain, PlaceLine, Prop, Select, Slot, SlotType, Truth, is_entity, line_at};
use axiom_syntax::{Document, Kind as Tok, Offered, Span, Vocabulary};

use crate::json::Json;
use crate::obj;

/// What a request reads: the book, the laws compiled from it, and what it declares for the importer.
#[derive(Clone, Copy)]
pub(crate) struct Reading<'a> {
    pub book: &'a Book,
    pub laws: &'a Laws,
    pub declared: &'a Declared,
}

/// The kinds of completion item, by the protocol's numbers.
mod item {
    pub const FIELD: u32 = 5;
    pub const VARIABLE: u32 = 6;
    pub const CLASS: u32 = 7;
    pub const MODULE: u32 = 9;
    pub const VALUE: u32 = 12;
    pub const KEYWORD: u32 = 14;
    pub const ENUM_MEMBER: u32 = 20;
    pub const CONSTANT: u32 = 21;
}

/// The declaration a line is written under.
#[derive(Clone, Copy)]
enum Under {
    Place(Place),
    Kind(Id<KindInfo>),
    /// `extend person`: the laws another system adds to a kind it does not declare.
    Extension(Id<KindInfo>),
    /// A law, and the kind of what it governs: the kind it is written in, or the kind of the place it is written under.
    Law(Option<Id<KindInfo>>),
    Sync,
}

/// What the line `index` declares, if it declares something that lines are written under.
fn under(book: &Book, doc: &Document<'_>, index: u32) -> Option<Under> {
    let line = &doc.lines[index as usize];
    let tokens = doc.tokens(line);
    let word = |i: usize| tokens.get(i).filter(|t| t.kind == Tok::Word).map(|t| doc.text(t.span));
    let first = word(0)?;
    match Item::of(first) {
        Some(Item::Kind) => Some(Under::Kind(book.kind(word(1)?)?)),
        Some(Item::Extend) => Some(Under::Extension(book.kind(word(1)?)?)),
        Some(Item::Entity | Item::Account | Item::Asset) => Some(Under::Place(book.place(word(1)?)?)),
        Some(Item::Law) => {
            let subject = match line.parent.and_then(|parent| under(book, doc, parent)) {
                Some(Under::Kind(kind) | Under::Extension(kind)) => Some(kind),
                Some(Under::Place(place)) => book.places[place.0 as usize].kind,
                _ => None,
            };
            Some(Under::Law(subject))
        }
        Some(Item::Sync) => Some(Under::Sync),
        // `checking : deposit`: an account, declared under the entity that holds it.
        _ if tokens.get(1).is_some_and(|t| doc.text(t.span) == ":") => Some(Under::Place(book.place(first)?)),
        _ => None,
    }
}

/// A line being written: what it is under, the words before the one at the cursor, that word so far, and the words
/// the other lines under the same item begin with.
struct Spot<'t> {
    under: Under,
    previous: Vec<&'t str>,
    typed: &'t str,
    said: Vec<&'t str>,
}

/// The line the cursor is on, if it is indented under a declaration.
fn spot<'t>(book: &Book, doc: &Document<'t>, text: &'t str, offset: u32) -> Option<Spot<'t>> {
    let line_start = text[..offset as usize].rfind('\n').map_or(0, |i| i + 1);
    let indent = text[line_start..].chars().take_while(|c| matches!(c, ' ' | '\t')).count() as u32;
    let parent = doc.lines.iter().rposition(|l| l.span.start < line_start as u32 && l.indent < indent)? as u32;
    let before = &text[line_start..offset as usize];
    let word_start = before.rfind(char::is_whitespace).map_or(0, |i| i + 1);
    // The line under the cursor is not yet said: it is the one being written.
    let said = doc.children(parent).filter(|(_, l)| !(l.span.start <= offset && offset <= l.span.end)).map(|(_, l)| doc.text(doc.tokens(l)[0].span)).collect();
    Some(Spot { under: under(book, doc, parent)?, previous: before[..word_start].split_whitespace().collect(), typed: &before[word_start..], said })
}

/// The items offered at a cursor: those that begin with what is typed.
pub(crate) struct Offer<'t> {
    typed: &'t str,
    pub items: Vec<Json>,
}

impl<'t> Offer<'t> {
    pub fn new(typed: &'t str) -> Offer<'t> {
        Offer { typed, items: Vec::new() }
    }

    fn add(&mut self, label: &str, kind: u32, detail: &str) {
        if label.starts_with(self.typed) {
            self.items.push(obj! {"label" => label, "kind" => kind, "detail" => detail});
        }
    }
}

/// The word being typed after `extend` at the start of a line: the kind to add laws to.
fn extended(text: &str, offset: u32) -> Option<&str> {
    let line_start = text[..offset as usize].rfind('\n').map_or(0, |i| i + 1);
    let before = &text[line_start..offset as usize];
    let rest = before.strip_prefix(Item::Extend.word())?.strip_prefix(' ')?;
    (!rest.contains(char::is_whitespace)).then_some(rest)
}

/// What may be written at the cursor of a line under a declaration; none if the line is under none, or is one the
/// journal's completions serve.
pub(crate) fn complete(r: &Reading<'_>, file: u32, offset: u32) -> Option<Vec<Json>> {
    let text = &r.book.sources[file as usize].1;
    let doc = Document::parse(text);
    if let Some(typed) = extended(text, offset) {
        let mut offer = Offer::new(typed);
        for (_, kind) in r.book.kinds.iter() {
            offer.add(&kind.name, item::CLASS, "a kind");
        }
        return Some(offer.items);
    }
    let spot = spot(r.book, &doc, text, offset)?;
    let mut offer = Offer::new(spot.typed);
    match spot.under {
        Under::Extension(_) => offer.add(KindLine::Law.word(), item::KEYWORD, KindLine::Law.detail()),
        Under::Place(place) => place_lines(&mut offer, r.book, place, &spot),
        Under::Kind(kind) => kind_lines(&mut offer, r.book, kind, &spot),
        Under::Law(subject) => return law_lines(r, subject, &spot),
        Under::Sync => sync_lines(&mut offer, r.declared, &spot),
    }
    Some(offer.items)
}

/// Under an entity, account or asset: its kind's slots and the lines of a place, and after a word, what it takes.
fn place_lines(offer: &mut Offer<'_>, book: &Book, place: Place, spot: &Spot<'_>) {
    let kind = book.kind_of(place);
    match (spot.previous.as_slice(), spot.previous.first().and_then(|word| PlaceLine::of(word))) {
        ([], _) => {
            slots(offer, book, kind, &spot.said);
            let entity = is_entity(book, place);
            for line in PlaceLine::ALL.iter().filter(|line| line.whose().admits(entity) && !(line.once() && spot.said.contains(&line.word()))) {
                offer.add(line.word(), item::KEYWORD, line.detail());
            }
        }
        ([_], Some(PlaceLine::Lives)) => book.systems().iter().for_each(|(_, system)| offer.add(&system.name, item::MODULE, "a system")),
        ([_], Some(PlaceLine::Owner | PlaceLine::Member)) => {
            for entity in (0..book.places.len() as u32).map(Place).filter(|&p| is_entity(book, p)) {
                offer.add(book.place_name(entity), item::VARIABLE, &kind_name(book, entity));
            }
        }
        ([_], Some(PlaceLine::Via)) => {
            for held in (0..book.places.len() as u32).map(Place).filter(|&p| book.owned(p)) {
                offer.add(book.place_name(held), item::VARIABLE, &kind_name(book, held));
            }
        }
        ([_], Some(PlaceLine::Purpose)) => purposes(offer, book),
        ([_], Some(PlaceLine::Select)) => selects(offer),
        ([_, rest @ ..], Some(PlaceLine::Holds)) => holds(offer, book, rest),
        ([key, rest @ ..], _) => {
            if let Some(slot) = kind.and_then(|k| slot_named(book, k, key)) {
                values(offer, book, &slot.ty, rest);
            }
        }
    }
}

/// Under a kind: the lines of a kind, its slots (a value for one is its default), and after a word, what it takes.
fn kind_lines(offer: &mut Offer<'_>, book: &Book, kind: Id<KindInfo>, spot: &Spot<'_>) {
    let kind = &book.kinds[kind];
    match (spot.previous.as_slice(), spot.previous.first().and_then(|word| KindLine::of(word))) {
        ([], _) => {
            slots(offer, book, Some(kind), &spot.said);
            for line in KindLine::ALL.iter().filter(|line| !(line.once() && spot.said.contains(&line.word()))) {
                offer.add(line.word(), item::KEYWORD, line.detail());
            }
        }
        ([_, _], Some(KindLine::Has)) => types(offer, book),
        ([_], Some(KindLine::Purpose | KindLine::Pays)) => purposes(offer, book),
        ([_], Some(KindLine::Select)) => selects(offer),
        ([key, rest @ ..], _) => {
            if let Some(slot) = slot_named(book, kind, key) {
                values(offer, book, &slot.ty, rest);
            }
        }
    }
}

/// Under a law: its steps, and after `on` its triggers; inside an expression, the slots of the subject and the tallies
/// the book counts. None for the rest of a step, which the journal's completions serve (a `#purpose`, a commodity).
fn law_lines(r: &Reading<'_>, subject: Option<Id<KindInfo>>, spot: &Spot<'_>) -> Option<Vec<Json>> {
    let book = r.book;
    let tally = format!("{}(", Function::Tally.word());
    if let Some(at) = spot.typed.rfind(&tally).filter(|&at| !spot.typed[at..].contains(')')) {
        let mut offer = Offer::new(&spot.typed[at + tally.len()..]);
        for tally in &r.laws.tallies {
            offer.add(tally, item::VARIABLE, "a tally");
        }
        return Some(offer.items);
    }
    if let Some((head, field)) = spot.typed.rsplit_once('.') {
        let kinds: Vec<Id<KindInfo>> = match head.rsplit(|c: char| !(c.is_alphanumeric() || c == '-')).next().and_then(Var::of) {
            Some(Var::Subject) => subject.map_or_else(|| book.kinds.iter().map(|(k, _)| k).collect(), |kind| vec![kind]),
            // Whoever owns what the law governs: the kinds its kind names, else any entity.
            Some(Var::Owner) => match subject.map(|kind| &book.kinds[kind].owners).filter(|owners| !owners.is_empty()) {
                Some(owners) => owners.clone(),
                None => book.known(Known::Entity).into_iter().flat_map(|entity| book.kinds.iter().map(|(k, _)| k).filter(move |&k| book.kinds.is_a(k, entity))).collect(),
            },
            _ => return None,
        };
        let mut offer = Offer::new(field);
        let mut offered = Vec::new();
        for slot in kinds.iter().flat_map(|&kind| &book.kinds[kind].slots) {
            if !offered.contains(&slot.name) {
                offered.push(slot.name);
                offer.add(book.word_name(slot.name), item::FIELD, &book.show_type(&slot.ty));
            }
        }
        return Some(offer.items);
    }
    let mut offer = Offer::new(spot.typed);
    match (spot.previous.as_slice(), spot.previous.first().and_then(|word| TriggerWord::of(word))) {
        ([], _) => StepWord::ALL.iter().for_each(|word| offer.add(word.word(), item::KEYWORD, "a step of a law")),
        ([_], Some(TriggerWord::On)) => Occasion::ALL.iter().for_each(|word| offer.add(word.word(), item::KEYWORD, "a trigger")),
        _ => return None,
    }
    Some(offer.items)
}

/// Under a `sync`: the lines it has not yet, and after `format`, the formats it can name.
fn sync_lines(offer: &mut Offer<'_>, declared: &Declared, spot: &Spot<'_>) {
    match (spot.previous.as_slice(), spot.previous.first().and_then(|word| SourceLine::of(word))) {
        ([], _) => {
            for line in SourceLine::ALL.iter().filter(|line| !spot.said.contains(&line.word())) {
                offer.add(line.word(), item::KEYWORD, line.detail());
            }
        }
        ([_], Some(SourceLine::Format)) => {
            for name in declared.formats.iter().map(|f| f.name.as_str()).chain(Builtin::words()) {
                offer.add(name, item::VALUE, "a format of the exports");
            }
        }
        _ => {}
    }
}

/// The slots of a kind, own and inherited, that the lines under the item do not set already.
fn slots(offer: &mut Offer<'_>, book: &Book, kind: Option<&KindInfo>, said: &[&str]) {
    for slot in kind.into_iter().flat_map(|k| &k.slots).filter(|slot| !said.contains(&book.word_name(slot.name))) {
        offer.add(book.word_name(slot.name), item::FIELD, &book.show_type(&slot.ty));
    }
}

fn slot_named<'k>(book: &Book, kind: &'k KindInfo, name: &str) -> Option<&'k Slot> {
    let word = book.word(name)?;
    kind.slots.iter().find(|slot| slot.name == word)
}

/// The kind of a place, for a detail.
fn kind_name(book: &Book, place: Place) -> String {
    book.kind_of(place).map(|kind| kind.name.clone()).unwrap_or_default()
}

/// What a slot of a type takes after its name: `rest` is what is written after the name already.
fn values(offer: &mut Offer<'_>, book: &Book, ty: &SlotType, rest: &[&str]) {
    let number = |words: &[&str]| matches!(words, [n] if n.starts_with(|c: char| c.is_ascii_digit() || c == '-'));
    match ty {
        SlotType::OneOf(options) if rest.is_empty() => options.iter().for_each(|&option| offer.add(book.word_name(option), item::ENUM_MEMBER, "an option")),
        SlotType::Bool if rest.is_empty() => Truth::words().for_each(|word| offer.add(word, item::ENUM_MEMBER, "a bool")),
        SlotType::Purpose if rest.is_empty() => purposes(offer, book),
        SlotType::Entity(kind) if rest.is_empty() => {
            for (place, info) in book.places.iter().enumerate().filter(|(_, info)| info.kind.is_some_and(|k| book.kinds.is_a(k, *kind))) {
                offer.add(&info.name, item::VARIABLE, &kind_name(book, Place(place as u32)));
            }
        }
        SlotType::System if rest.is_empty() => book.systems().iter().for_each(|(_, system)| offer.add(&system.name, item::MODULE, "a system")),
        SlotType::Measure(unit) if number(rest) => offer.add(book.unit_name(*unit), item::CONSTANT, "the measure"),
        SlotType::Amount if number(rest) => commodities(offer, book, &[]),
        _ => {}
    }
}

/// The commodities of the book, but those already `named`.
fn commodities(offer: &mut Offer<'_>, book: &Book, named: &[&str]) {
    for unit in book.units.iter().filter(|unit| !named.contains(&unit.name.as_str())) {
        offer.add(&unit.name, item::CONSTANT, &unit.kind.map(|k| book.kinds[k].name.clone()).unwrap_or_default());
    }
}

/// `holds EUR, USD`: any commodity first, and after a comma the rest.
fn holds(offer: &mut Offer<'_>, book: &Book, rest: &[&str]) {
    if rest.last().is_none_or(|word| word.ends_with(',')) {
        let named: Vec<&str> = rest.iter().flat_map(|word| word.split(',')).filter(|name| !name.is_empty()).collect();
        commodities(offer, book, &named);
    }
}

/// The purposes that begin as is typed: with their `#` if it is typed, since a purpose is written with or without it.
pub(crate) fn purposes(offer: &mut Offer<'_>, book: &Book) {
    let hash = if offer.typed.starts_with('#') { "#" } else { "" };
    let typed = offer.typed.trim_start_matches('#');
    for (id, purpose) in book.purposes.iter().filter(|(id, purpose)| id.raw() != 0 && purpose.name.starts_with(typed)) {
        let parent = book.purposes.parent(id).filter(|parent| parent.raw() != 0).map(|parent| format!("under #{}", book.purposes[parent].name)).unwrap_or_default();
        let label = format!("{hash}{}", purpose.name);
        offer.items.push(obj! {"label" => label.as_str(), "kind" => item::VALUE, "detail" => parent, "insertText" => label.as_str(), "filterText" => label.as_str()});
    }
}

fn selects(offer: &mut Offer<'_>) {
    Select::ALL.iter().for_each(|select| offer.add(select.word(), item::ENUM_MEMBER, "which lots to relieve"));
}

/// The types after `has NAME`: the plain ones, `one of`, the kinds (an entity of one) and the measures.
fn types(offer: &mut Offer<'_>, book: &Book) {
    for plain in Plain::words() {
        offer.add(plain, item::KEYWORD, "a type of value");
    }
    offer.add(ONE_OF, item::KEYWORD, "one of A | B, written out");
    for (_, kind) in book.kinds.iter() {
        offer.add(&kind.name, item::CLASS, "an entity of the kind");
    }
    for measure in (0..book.units.len() as u16).map(Unit).filter(|&u| book.is_measure(u)) {
        offer.add(book.unit_name(measure), item::CONSTANT, "an amount of the measure");
    }
}

/// A slot named at the cursor, with the value written for it where the cursor is, and the kind's default.
struct Named<'a> {
    slot: &'a Slot,
    own: Option<&'a Prop>,
    default: Option<&'a Prop>,
    span: Span,
}

/// The token the cursor is on: its line, and its place in the line.
fn token_at(doc: &Document<'_>, offset: u32) -> Option<(usize, usize)> {
    let line = doc.lines.iter().position(|l| l.span.start <= offset && offset <= l.span.end)?;
    let token = doc.tokens(&doc.lines[line]).iter().position(|t| t.span.start <= offset && offset <= t.span.end)?;
    Some((line, token))
}

/// The slot the cursor names: the first word of a line written under a place or a kind, or the name in a `has` line.
fn slot_at<'a>(book: &'a Book, doc: &Document<'_>, offset: u32) -> Option<Named<'a>> {
    let (line, at) = token_at(doc, offset)?;
    let tokens = doc.tokens(&doc.lines[line]);
    let (holder, kind) = match under(book, doc, doc.lines[line].parent?)? {
        Under::Place(place) => (Some(place), book.kind_of(place)?),
        Under::Kind(kind) => (None, &book.kinds[kind]),
        _ => return None,
    };
    let is_name = at == 0 || (at == 1 && holder.is_none() && KindLine::of(doc.text(tokens[0].span)) == Some(KindLine::Has));
    let token = tokens[at];
    let slot = slot_named(book, kind, doc.text(token.span)).filter(|_| is_name && token.kind == Tok::Word)?;
    let own = holder.and_then(|place| book.places[place.0 as usize].props.iter().find(|prop| prop.slot == slot.name));
    Some(Named { slot, own, default: kind.defaults.iter().find(|prop| prop.slot == slot.name), span: token.span })
}

/// What hovering a declaration says: a slot, a tally, or a law. The span is the word it is of.
pub(crate) fn hover(r: &Reading<'_>, file: u32, offset: u32) -> Option<(String, Span)> {
    let book = r.book;
    let doc = Document::parse(&book.sources[file as usize].1);
    if let Some(named) = slot_at(book, &doc, offset) {
        return Some((slot_text(book, &named), named.span));
    }
    if let Some((tally, span)) = tally_at(r.laws, &doc, offset) {
        return Some((tally_text(r, tally), span));
    }
    let (line, at) = token_at(&doc, offset)?;
    let tokens = doc.tokens(&doc.lines[line]);
    let name = tokens.get(1).filter(|_| at == 1 && Item::of(doc.text(tokens[0].span)) == Some(Item::Law))?;
    let law = r.laws.laws.iter().find(|law| law.at == At { file, span: name.span })?;
    let mut s = format!("**law** `{}` of `{}`", law.name, r.laws.system_name(law.system));
    if let Some(overridden) = &law.overrides {
        s.push_str(&format!(", wins over `{overridden}`"));
    }
    let trigger = doc.children(line as u32).map(|(_, child)| child).find(|child| doc.tokens(child)[0].kind != Tok::Doc);
    if let Some(trigger) = trigger {
        s.push_str(&format!("\n\n```axiom\n{}\n```", doc.text(trigger.span)));
    }
    if let Some(note) = law.doc.note() {
        s.push_str(&format!("\n\n{note}"));
    }
    Some((s, name.span))
}

/// Where the slot or the tally at the cursor is declared: its `has` line, or its `tally` line.
pub(crate) fn definition(r: &Reading<'_>, file: u32, offset: u32) -> Option<At> {
    let doc = Document::parse(&r.book.sources[file as usize].1);
    if let Some(named) = slot_at(r.book, &doc, offset) {
        return Some(named.slot.at);
    }
    let (tally, _) = tally_at(r.laws, &doc, offset)?;
    r.laws.declaration(tally).map(|declared| declared.at)
}

/// The tally the cursor names, if it is on the name of one: after `tally` on its own line, inside `tally(`, or after the
/// `as` of a `count`.
fn tally_at(laws: &Laws, doc: &Document<'_>, offset: u32) -> Option<(TallyId, Span)> {
    let (line, at) = token_at(doc, offset)?;
    let tokens = doc.tokens(&doc.lines[line]);
    let word = |i: usize| doc.text(tokens[i].span);
    let named = tokens[at].kind == Tok::Word
        && match at {
            0 => false,
            1 if Item::of(word(0)) == Some(Item::Tally) => true,
            _ => {
                let read = at >= 2 && word(at - 1) == "(" && word(at - 2) == Function::Tally.word();
                let counted = Keyword::of(word(at - 1)) == Some(Keyword::As) && (0..at).any(|i| StepWord::of(word(i)) == Some(StepWord::Count));
                read || counted
            }
        };
    let id = laws.tally_id(word(at)).filter(|_| named)?;
    Some((id, tokens[at].span))
}

/// A tally, what it holds, where it is declared and what its doc says.
fn tally_text(r: &Reading<'_>, id: TallyId) -> String {
    let laws = r.laws;
    let home = laws.tally_home[id.0 as usize];
    let mut s = format!("**tally** `{}` of `{}`, holds {}", laws.tally_name(id), laws.system_name(home), laws.quantity(id).noun());
    match laws.declaration(id) {
        Some(declared) => {
            s.push_str(&format!("\n\ndeclared at {}", written(r.book, declared.at)));
            for paragraph in declared.doc.text.split("\n\n").filter(|p| !p.is_empty()) {
                s.push_str(&format!("\n\n{paragraph}"));
            }
        }
        None => s.push_str("\n\nnot declared: a law counts it, and a `tally` line would say what it holds"),
    }
    s
}

/// A slot's type, where it is declared, and the value it holds.
fn slot_text(book: &Book, named: &Named<'_>) -> String {
    let slot = named.slot;
    let mut s = format!("**slot** `{}` : {}{}", book.word_name(slot.name), book.show_type(&slot.ty), if slot.optional { ", optional" } else { "" });
    s.push_str(&format!("\n\ndeclared at {}\n\n```axiom\n{}\n```", written(book, slot.at), book.text(slot.at)));
    let line = |prop: &Prop| book.text(line_at(book, prop.at));
    match (named.own, named.default) {
        (Some(prop), _) => s.push_str(&format!("\n\nholds\n\n```axiom\n{}\n```", line(prop))),
        (None, Some(prop)) => s.push_str(&format!("\n\nholds the default of its kind, written at {}\n\n```axiom\n{}\n```", written(book, prop.at), line(prop))),
        (None, None) => s.push_str("\n\nholds nothing: no value that types is written, and its kind gives no default"),
    }
    s
}

/// Where something is written: its file and line.
fn written(book: &Book, at: At) -> String {
    let (path, text) = &book.sources[at.file as usize];
    format!("`{path}` line {}", text[..at.span.start as usize].matches('\n').count() + 1)
}

/// What hovering the name of a kind says: where it sits, what its things are for, and what they have.
pub(crate) fn describe_kind(book: &Book, name: &str) -> Option<String> {
    let id = book.kind(name)?;
    let kind = &book.kinds[id];
    let mut s = match book.kinds.parent(id) {
        Some(parent) => format!("**kind** `{name}` under `{}`", book.kinds[parent].name),
        None => format!("**kind** `{name}`, one the language declares"),
    };
    let purposes: Vec<String> = [(KindLine::Purpose, kind.purpose), (KindLine::Pays, kind.pays)].into_iter().filter_map(|(word, p)| Some(format!("`{} #{}`", word.word(), book.purpose_name(p?)))).collect();
    if !purposes.is_empty() {
        s.push_str(&format!("\n\n{}", purposes.join(", ")));
    }
    for slot in &kind.slots {
        s.push_str(&format!("\n\n`{}` : {}{}", book.word_name(slot.name), book.show_type(&slot.ty), if slot.optional { ", optional" } else { "" }));
    }
    Some(s)
}
