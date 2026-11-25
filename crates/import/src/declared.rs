//! What a book declares for the importer, read from its documents: the formats, the sources, and how memos spell
//! the parties and the codes.
//!
//! ```text
//! entity trader-joes : grocer
//!   known-as "TRADER JOE"                 // the bank writes "TRADER JOE'S #552"
//!
//! code inv-*
//!   on client
//!   known-as "INV-" digit+ "-" digit+     // INV-2026-01 is ^inv-2026-01
//! ```
//!
//! A party with no `known-as` is known by its own name: its words (`trader-joes` is `trader joes`), at word
//! boundaries, ignoring case. A party with one is known by what it says. A code's `known-as` is the text of a memo
//! that is a code: in lower case it is the code, and it has to fit the shape of the rule it is under, or the rule
//! would be given codes it does not allow.

use axiom_core::{Bits, Cascade, Narrowed, Step};
use axiom_engine::{Place, Unit};
use axiom_model::{Book, Item, MARKET, OPENING, PlaceLine, UNKNOWN};
use axiom_syntax::{Code, Diagnostic, Document, Kind as Tok, Line, Span, Token, Vocabulary};

use crate::format::{self, Format};
use crate::spelling::Spelling;
use crate::sync::{self, Connector, Context};

/// Who a memo names.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Who {
    /// No party of the book is written in it.
    Nobody,
    /// Exactly one is.
    One(Place),
    /// Several are, equally well: the memo cannot tell them apart.
    Either(Vec<Place>),
}

/// Which code a memo carries.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Carried {
    None,
    One(String),
    /// Several different codes are written in it, equally long.
    Either(Vec<String>),
}

/// A party and how memos spell it.
struct Party {
    place: Place,
    /// The words of its name, lower case.
    words: Vec<String>,
    /// Its `known-as` patterns; none leaves it known by its name.
    spellings: Vec<Spelling>,
}

/// How well a memo names a party.
struct Named {
    place: Place,
    /// By a `known-as` pattern, rather than by the party's name.
    by_pattern: bool,
    /// The characters of the memo that said so.
    length: usize,
}

/// The formats, sources and spellings a book declares.
pub struct Declared {
    pub formats: Vec<Format>,
    pub connectors: Vec<Connector>,
    parties: Vec<Party>,
    codes: Vec<Spelling>,
    /// What is wrong with any of them, found while reading.
    pub diagnostics: Vec<Diagnostic>,
}

/// The words of `text`: its runs of letters and digits, lower case.
pub(crate) fn memo_words(text: &str) -> Vec<String> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect()
}

/// Whether the words of a name are, in order and side by side, words of the memo: `trader joes` in `trader joes 552`.
pub(crate) fn names_in(memo: &[String], name: &[String]) -> bool {
    !name.is_empty() && memo.windows(name.len()).any(|w| w == name)
}

/// The parties of the book: whom the owner deals with, which is every place outside the books except the built-in
/// ones and the issuers the commodities stand as.
fn parties(book: &Book) -> Vec<Party> {
    let issuers: Vec<Place> = (0..book.units.len() as u16).map(|u| book.issuer(Unit(u))).collect();
    (0..book.places.len() as u32)
        .map(Place)
        .filter(|place| !book.owned(*place) && ![UNKNOWN, MARKET, OPENING].contains(place) && !issuers.contains(place))
        .map(|place| Party { place, words: memo_words(book.place_name(place)), spellings: Vec::new() })
        .collect()
}

/// The name a `KEYWORD NAME` item gives.
fn name_of(doc: &Document<'_>, line: &Line, keyword: Item) -> Option<String> {
    let t = doc.tokens(line);
    (Item::of(doc.text(t[0].span)) == Some(keyword)).then(|| t.get(1)).flatten().map(|k| doc.text(k.span).to_owned())
}

impl Declared {
    /// Reads what `book` declares. The systems the language ships declare parties and formats of their own; a
    /// project's documents are the ones whose sources and spellings are read and judged.
    pub fn of(book: &Book) -> Declared {
        let docs: Vec<Document<'_>> = book.sources.iter().map(|(_, text)| Document::parse(text)).collect();
        let system = |file: usize| book.sources[file].0.starts_with('<');
        let mut declared = Declared { formats: Vec::new(), connectors: Vec::new(), parties: parties(book), codes: Vec::new(), diagnostics: Vec::new() };
        let mut std = Vec::new();
        for (file, doc) in docs.iter().enumerate() {
            if system(file) {
                std.extend(doc.items().filter_map(|(_, line)| name_of(doc, line, Item::Format)));
            } else {
                let (found, problems) = format::formats(doc, file as u32);
                declared.formats.extend(found);
                declared.diagnostics.extend(problems);
            }
        }
        let ctx = Context { book, formats: &declared.formats, std: &std };
        let mut connectors = Vec::new();
        let mut diagnostics = Vec::new();
        for (file, doc) in docs.iter().enumerate().filter(|(file, _)| !system(*file)) {
            connectors.extend(sync::read(&ctx, doc, file as u32, &mut diagnostics));
        }
        declared.connectors = connectors;
        declared.diagnostics.extend(diagnostics);
        for (file, doc) in docs.iter().enumerate().filter(|(file, _)| !system(*file)) {
            declared.spellings(book, doc, file as u32);
        }
        declared
    }

    /// The `known-as` lines of a document: those directly under an entity or a code rule are read, and those
    /// anywhere else are said.
    fn spellings(&mut self, book: &Book, doc: &Document<'_>, file: u32) {
        for (index, line) in doc.items() {
            let t = doc.tokens(line);
            let Some(keyword) = Item::of(doc.text(t[0].span)).filter(|item| t[0].kind == Tok::Word && matches!(item, Item::Entity | Item::Account | Item::Asset | Item::Code)) else {
                continue;
            };
            let below = doc.lines[index as usize + 1..].iter().take_while(|l| l.indent > line.indent);
            for known in below.filter(|l| doc.tokens(l)[0].kind == Tok::Word && PlaceLine::of(doc.text(doc.tokens(l)[0].span)) == Some(PlaceLine::KnownAs)) {
                let c = doc.tokens(known);
                let Some(spelling) = self.pattern(doc, file, c) else { continue };
                match (keyword, known.parent == Some(index)) {
                    (Item::Entity, true) => self.party(book, doc, file, t, c[0].span, spelling),
                    (Item::Code, true) => self.code(book, file, line, c, spelling),
                    _ => {
                        let d = Diagnostic::error(Code::KnownAs, "`known-as` is read directly under an entity or a code rule")
                            .at(file, c[0].span, "not under one")
                            .with(file, line.span, "this is the item it is under");
                        self.diagnostics.push(d.help("a party is spelled by its entity (`entity chase`, then `known-as \"CHASE\"` under it), a code by its rule"));
                    }
                }
            }
        }
    }

    /// The pattern a `known-as` line writes.
    fn pattern(&mut self, doc: &Document<'_>, file: u32, c: &[Token]) -> Option<Spelling> {
        if c.len() == 1 {
            let d = Diagnostic::error(Code::KnownAs, "`known-as` needs a pattern").at(file, c[0].span, "a pattern goes after this");
            self.diagnostics.push(d.help("a text in quotes and classes of characters: `known-as \"TRADER JOE\"`, `known-as \"INV-\" digit+`"));
            return None;
        }
        Spelling::parse(doc, file, &c[1..]).map_err(|problems| self.diagnostics.extend(problems)).ok()
    }

    /// A pattern for the party of an entity line (or each, in `entity aldi, kroger : grocer`).
    fn party(&mut self, book: &Book, doc: &Document<'_>, file: u32, t: &[Token], at: Span, spelling: Spelling) {
        let mut names = Vec::new();
        let mut i = 1;
        while let Some(k) = t.get(i).filter(|k| k.kind == Tok::Word) {
            names.push(doc.text(k.span));
            if t.get(i + 1).map(|k| doc.text(k.span)) != Some(",") {
                break;
            }
            i += 2;
        }
        for name in names {
            let Some(place) = book.place(name) else { continue };
            match self.parties.iter_mut().find(|p| p.place == place) {
                Some(party) => party.spellings.push(spelling.clone()),
                None => {
                    let d = Diagnostic::error(Code::KnownAs, format!("`{name}` is yours: `known-as` says how memos spell a party you deal with")).at(file, at, "not for an entity of yours");
                    self.diagnostics.push(d);
                }
            }
        }
    }

    /// A pattern for the codes of a rule: what it reads has to be a code, and has to fit the rule.
    fn code(&mut self, book: &Book, file: u32, line: &Line, c: &[Token], spelling: Spelling) {
        let shapes: Vec<&str> = book.code_rules.iter().filter(|rule| rule.at.file == file && rule.at.span == line.span).map(|rule| rule.pattern.as_str()).collect();
        let whole = Span { start: c[1].span.start, end: c[c.len() - 1].span.end };
        let before = self.diagnostics.len();
        if let Some(stray) = spelling.stray() {
            let d = Diagnostic::error(Code::KnownAs, "this can read a character a code is not made of").at(file, stray, "a code has no spaces or the like");
            self.diagnostics.push(d.help("a code is letters, digits and `-`, `_`, `.`, `/`, `%`: keep to those"));
        }
        if !shapes.is_empty() && !shapes.iter().any(|shape| spelling.fits(shape)) {
            let shown = shapes.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(" or ");
            let d = Diagnostic::error(Code::KnownAs, format!("this can read a code that {shown} does not fit")).at(file, whole, "in lower case, the text it matches is the code");
            self.diagnostics.push(d.with(file, line.span, "the rule").help("start it with the text the rule starts with, as `\"INV-\"` does for `inv-*`"));
        }
        if self.diagnostics.len() == before {
            self.codes.push(spelling);
        }
    }

    /// The places the memos can name.
    pub(crate) fn party_places(&self) -> impl Iterator<Item = Place> + '_ {
        self.parties.iter().map(|p| p.place)
    }

    /// Who `text` names: every party whose `known-as` is in it or, with none, whose name is. A `known-as` is
    /// preferred over a name, and then the longer match; if several remain they are said, not picked from.
    pub fn who(&self, text: &str) -> Who {
        let memo = memo_words(text);
        let named: Vec<Named> = self
            .parties
            .iter()
            .filter_map(|party| {
                let matched = if party.spellings.is_empty() {
                    names_in(&memo, &party.words).then(|| party.words.join(" ").chars().count())
                } else {
                    party.spellings.iter().filter_map(|s| s.find(text)).map(|m| m.chars().count()).max()
                };
                matched.map(|length| Named { place: party.place, by_pattern: !party.spellings.is_empty(), length })
            })
            .collect();
        let best = |by_pattern: bool| named.iter().filter(|n| n.by_pattern == by_pattern).map(|n| n.length).max();
        let (pattern_best, name_best) = (best(true), best(false));
        let by_pattern = Bits::from_fn(named.len(), |i| named[i].by_pattern);
        let longest = Bits::from_fn(named.len(), |i| Some(named[i].length) == if named[i].by_pattern { pattern_best } else { name_best });
        match Cascade::new(Bits::all(named.len())).run([Some(Step::Prefer(&by_pattern)), Some(Step::Prefer(&longest))]) {
            Narrowed::One { candidate, .. } => Who::One(named[candidate].place),
            Narrowed::None { .. } => Who::Nobody,
            Narrowed::Many(left) => Who::Either(left.iter().map(|i| named[i].place).collect()),
        }
    }

    /// The code the texts carry: what a code rule's `known-as` finds in them, in lower case.
    pub fn code_in(&self, texts: &[&str]) -> Carried {
        let mut found: Vec<String> = texts.iter().flat_map(|text| self.codes.iter().filter_map(|s| s.find(text))).map(|m| m.to_lowercase()).collect();
        found.sort();
        found.dedup();
        let most = found.iter().map(|c| c.chars().count()).max();
        let longest = Bits::from_fn(found.len(), |i| Some(found[i].chars().count()) == most);
        match Cascade::new(Bits::all(found.len())).run([Some(Step::Prefer(&longest))]) {
            Narrowed::One { candidate, .. } => Carried::One(found.swap_remove(candidate)),
            Narrowed::None { .. } => Carried::None,
            Narrowed::Many(left) => Carried::Either(left.iter().map(|i| found[i].clone()).collect()),
        }
    }
}
