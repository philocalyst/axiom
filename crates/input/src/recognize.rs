//! One indexed reader executes the kernel's canonical authored programs.
use aho_corasick::{AhoCorasick, AhoCorasickBuilder};
use anyhow::Result;
use axiom_kernel::{
    Book, Sort, Sym,
    pattern::{Capture, Class, Found, Op, PatternId, Scratch as Run},
};
use std::{cmp::Reverse, num::NonZeroUsize, ops::Range};

type Parts = [Option<(usize, usize)>; 5];
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Recognized {
    pub who: Option<Sym>,
    pub via: Option<Sym>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Tie {
    pub first: Sym,
    pub second: Sym,
    pub first_pattern: Option<PatternId>,
    pub second_pattern: Option<PatternId>,
}
#[derive(Debug)]
pub struct Reading {
    pub who: std::result::Result<Recognized, Tie>,
    pub codes: Vec<Range<usize>>,
    pub amount: Option<Range<usize>>,
    pub original: Option<Range<usize>>,
    pub date: Option<Range<usize>>,
}
/// Monetary captures have been adopted; defer structured fields until a row
/// still needs a counterparty after native reconciliation.
pub(super) struct MemoReading {
    who: std::result::Result<Recognized, Tie>,
    codes: Vec<Range<usize>>,
}
impl From<Reading> for MemoReading {
    fn from(reading: Reading) -> Self {
        Self {
            who: reading.who,
            codes: reading.codes,
        }
    }
}
struct Entry<'a> {
    owner: Sym,
    pattern: Option<PatternId>,
    own: Option<&'a str>,
}
// Preserve the reference's search order when equal-score patterns of one
// owner capture different facts: short indexed prefixes precede floating ones.
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
enum Search {
    Prefix(NonZeroUsize),
    Floating,
}
#[derive(Clone, Copy)]
struct Hit {
    entry: usize,
    found: Found,
    parts: Parts,
    search: Search,
}
#[derive(Default)]
pub struct Scratch {
    run: Run,
    hits: Vec<Hit>,
}
pub struct Recognizer<'a> {
    book: &'a Book,
    entries: Vec<Entry<'a>>,
    prefixes: AhoCorasick,
    prefix_entries: Vec<usize>,
    floating: Vec<usize>,
    codes: Vec<PatternId>,
}
impl<'a> Recognizer<'a> {
    pub fn new(book: &'a Book) -> Result<Self> {
        let mut entries = Vec::new();
        let mut literals = Vec::new();
        let mut prefix_entries = Vec::new();
        let mut floating = Vec::new();
        for (&owner, id) in book
            .patterns()
            .owners
            .iter()
            .map(|(owner, id)| (owner, *id))
        {
            if book.text(owner) == "me" {
                continue;
            }
            let index = entries.len();
            entries.push(Entry {
                owner,
                pattern: Some(id),
                own: None,
            });
            if let Some(mut prefixes) = starts(book, book.patterns().body(id), 0) {
                prefixes.sort_unstable_by_key(|s| s.len());
                let mut cover: Vec<&str> = Vec::new();
                for prefix in prefixes {
                    if !cover.iter().any(|p| {
                        prefix
                            .get(..p.len())
                            .is_some_and(|s| s.eq_ignore_ascii_case(p))
                    }) {
                        cover.push(prefix);
                    }
                }
                for prefix in cover {
                    literals.push(prefix);
                    prefix_entries.push(index);
                }
            } else {
                floating.push(index);
            }
        }
        for definition in book
            .definitions()
            .values()
            .filter(|d| matches!(d.sort, Sort::Account | Sort::Entity) && book.text(d.name) != "me")
        {
            let name = book.text(definition.name);
            for own in
                std::iter::once(name).chain(name.match_indices('/').map(|(at, _)| &name[at + 1..]))
            {
                if own.is_empty() {
                    continue;
                }
                let index = entries.len();
                entries.push(Entry {
                    owner: definition.name,
                    pattern: None,
                    own: Some(own),
                });
                let first = own.split(['-', '/']).next().unwrap();
                if first.is_empty() {
                    floating.push(index);
                } else {
                    literals.push(first);
                    prefix_entries.push(index);
                }
            }
        }
        let prefixes = AhoCorasickBuilder::new()
            .ascii_case_insensitive(true)
            .build(literals)?;
        let codes = book
            .code_rules()
            .iter()
            .flat_map(|r| r.known_as.iter().copied())
            .collect();
        Ok(Self {
            book,
            entries,
            prefixes,
            prefix_entries,
            floating,
            codes,
        })
    }
    fn hit(
        &self,
        index: usize,
        memo: &str,
        at: usize,
        search: Search,
        run: &mut Run,
    ) -> Option<Hit> {
        let entry = &self.entries[index];
        let found = if let Some(id) = entry.pattern {
            run.match_at(self.book, id, memo, at)?
        } else {
            let own = entry.own?;
            let end = at.checked_add(own.len())?;
            let actual = memo.get(at..end)?;
            if !actual.bytes().zip(own.bytes()).all(|(a, b)| {
                if matches!(b, b'-' | b'/') {
                    matches!(a, b' ' | b'-' | b'/')
                } else {
                    a.eq_ignore_ascii_case(&b)
                }
            }) {
                return None;
            }
            let word = |at| {
                memo.as_bytes()
                    .get(at)
                    .is_some_and(u8::is_ascii_alphanumeric)
            };
            if at > 0 && word(at - 1) || word(end) {
                return None;
            }
            Found {
                start: at,
                end,
                literal: own.len(),
            }
        };
        if found.end == found.start {
            return None;
        }
        let mut parts = [None; 5];
        if entry.pattern.is_some() {
            for (slot, kind) in Capture::BUILTINS.into_iter().enumerate() {
                parts[slot] = run.capture(kind).map(|r| (r.start, r.end));
            }
        }
        Some(Hit {
            entry: index,
            found,
            parts,
            search,
        })
    }
    fn hits(&self, memo: &str, scratch: &mut Scratch) {
        scratch.hits.clear();
        for found in self.prefixes.find_overlapping_iter(memo) {
            if let Some(hit) = self.hit(
                self.prefix_entries[found.pattern().as_usize()],
                memo,
                found.start(),
                Search::Prefix(NonZeroUsize::new(found.len()).unwrap()),
                &mut scratch.run,
            ) {
                scratch.hits.push(hit);
            }
        }
        for at in memo.char_indices().map(|(at, _)| at) {
            for &index in &self.floating {
                if let Some(hit) = self.hit(index, memo, at, Search::Floating, &mut scratch.run) {
                    scratch.hits.push(hit);
                }
            }
        }
    }
    pub fn read(&self, memo: &str, scratch: &mut Scratch) -> Reading {
        self.hits(memo, scratch);
        scratch
            .hits
            .sort_unstable_by_key(|h| (h.found.start, h.search, h.entry));
        let mut codes = Vec::new();
        for &pattern in &self.codes {
            let mut from = 0;
            while let Some(found) = scratch.run.find(self.book, pattern, memo, from) {
                codes.push(
                    scratch
                        .run
                        .capture(Capture::Code)
                        .unwrap_or(found.start..found.end),
                );
                from = found.end.max(found.start + 1);
                if from > memo.len() {
                    break;
                }
            }
        }
        for hit in &scratch.hits {
            if let Some((start, end)) = hit.parts[1] {
                codes.push(start..end);
            }
        }
        let (who, parts) = match self.decide(memo, &mut scratch.hits, 0) {
            Ok((who, parts)) => (Ok(who), parts),
            Err(tie) => (Err(tie), [None; 5]),
        };
        let part = |slot: usize| parts[slot].map(|(a, b)| a..b);
        Reading {
            who,
            codes,
            amount: part(2),
            original: part(3),
            date: part(4),
        }
    }
    fn decide(
        &self,
        memo: &str,
        hits: &mut [Hit],
        depth: usize,
    ) -> std::result::Result<(Recognized, Parts), Tie> {
        if depth > 32 {
            return Ok((Recognized::default(), [None; 5]));
        }
        let owner = |hit: &Hit| self.entries[hit.entry].owner;
        hits.sort_unstable_by_key(|hit| {
            (
                owner(hit),
                Reverse(hit.found.literal),
                hit.found.start,
                hit.search,
                hit.entry,
            )
        });
        let payee = |hit: &Hit| {
            hit.parts[0].filter(|_| self.book.definitions()[&owner(hit)].sort != Sort::Account)
        };
        let inside = |hit: &Hit| {
            hits.iter().any(|other| {
                owner(other) != owner(hit)
                    && payee(other).is_some_and(|(a, b)| a <= hit.found.start && hit.found.end <= b)
            })
        };
        let (mut best, mut next, mut previous): (Option<&Hit>, Option<&Hit>, Option<Sym>) =
            (None, None, None);
        for hit in hits.iter().filter(|h| !inside(h)) {
            let who = owner(hit);
            if previous == Some(who) {
                continue;
            }
            previous = Some(who);
            match best {
                None => best = Some(hit),
                Some(current) if hit.found.literal > current.found.literal => {
                    next = best;
                    best = Some(hit);
                }
                _ if next.is_none_or(|n| hit.found.literal > n.found.literal) => next = Some(hit),
                _ => {}
            }
        }
        match (best, next) {
            (None, _) => Ok((Recognized::default(), [None; 5])),
            (Some(a), Some(b)) if a.found.literal == b.found.literal => Err(Tie {
                first: owner(a),
                second: owner(b),
                first_pattern: self.entries[a.entry].pattern,
                second_pattern: self.entries[b.entry].pattern,
            }),
            (Some(best), _) => {
                let outer = owner(best);
                let mut result = Recognized {
                    who: Some(outer),
                    via: None,
                };
                if let Some((start, end)) = payee(best) {
                    let mut scratch = Scratch::default();
                    let inner = &memo[start..end];
                    self.hits(inner, &mut scratch);
                    if let Some(inner) = self
                        .decide(inner, &mut scratch.hits, depth + 1)?
                        .0
                        .who
                        .filter(|&i| i != outer)
                    {
                        result = Recognized {
                            who: Some(inner),
                            via: Some(outer),
                        };
                    }
                }
                Ok((result, best.parts))
            }
        }
    }
}
fn starts<'a>(book: &'a Book, mut ops: &[Op], depth: usize) -> Option<Vec<&'a str>> {
    if depth > 64 {
        return None;
    }
    while let [Op::Class(Class::Start), tail @ ..] = ops {
        ops = tail;
    }
    let (first, rest) = ops.split_first()?;
    match *first {
        Op::Literal(sym) => {
            let text = book.text(sym);
            (!text.is_empty()).then(|| vec![text])
        }
        Op::Call(id) => starts(book, book.patterns().body(id), depth + 1),
        Op::Capture { len, .. } | Op::Repeat { min: 1, len, .. } => {
            starts(book, rest.get(..len as usize)?, depth + 1)
        }
        Op::Choice { len } => {
            let (mut len, mut rest, mut all) = (len as usize, rest, Vec::new());
            loop {
                let (way, others) = rest.split_at_checked(len)?;
                all.extend(starts(book, way, depth + 1)?);
                match others {
                    [Op::Choice { len: n }, tail @ ..] => {
                        len = *n as usize;
                        rest = tail;
                    }
                    last => {
                        all.extend(starts(book, last, depth + 1)?);
                        return Some(all);
                    }
                }
            }
        }
        _ => None,
    }
}

pub(super) fn adopt_date(
    record: &mut crate::Record<'_>,
    reading: &Reading,
    layout: Option<&crate::format::DateLayout>,
) -> Result<()> {
    use anyhow::Context;
    if let Some(span) = &reading.date {
        let text = record.memo[span.clone()].trim();
        record.date = match layout {
            Some(layout) => crate::format::read_date(text, Some(layout)),
            None if text.len() == 8 && text.bytes().all(|b| b.is_ascii_digit()) => {
                crate::format::read_date(text, Some(&crate::format::DateLayout::COMPACT))
            }
            None => text.parse().map_err(anyhow::Error::msg),
        }
        .context("invalid captured day")?;
    }
    Ok(())
}
pub(super) fn adopt(
    book: &Book,
    record: &mut crate::Record<'_>,
    reading: &Reading,
    unit: Sym,
) -> Result<()> {
    use anyhow::{Context, ensure};
    let negative = record.amount.is_sign_negative();
    let signed = |value: crate::Money| if negative { -value.abs() } else { value.abs() };
    if let Some(span) = &reading.amount {
        let text = &record.memo[span.clone()];
        let amount = crate::format::amount(&text.replace('_', ""))?;
        ensure!(
            !amount.is_zero() && amount.normalize().scale() <= book.precision(unit),
            "invalid captured amount `{text}`"
        );
        record.amount = signed(amount);
    }
    if let Some(span) = &reading.original {
        let text = record.memo[span.clone()].trim();
        let split = text
            .find(char::is_whitespace)
            .context("captured original needs currency and amount")?;
        let (unit, value) = text.split_at(split);
        let unit = book
            .commodities()
            .keys()
            .find(|&&sym| book.text(sym).eq_ignore_ascii_case(unit))
            .context("captured original has unknown currency")?;
        let amount = crate::format::amount(value.trim())?;
        ensure!(
            amount.normalize().scale() <= book.precision(*unit),
            "captured original exceeds currency precision"
        );
        record.original = Some(crate::Original {
            amount: signed(amount),
            unit: book.text(*unit).to_owned().into(),
        });
    }
    Ok(())
}
pub(super) struct Other {
    pub who: std::result::Result<Recognized, Tie>,
    pub codes: Vec<Sym>,
}
#[derive(Clone, Copy, Eq)]
pub(super) struct CodeKey<'a>(&'a str);
impl PartialEq for CodeKey<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0.eq_ignore_ascii_case(other.0)
    }
}
impl Ord for CodeKey<'_> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0
            .bytes()
            .map(|b| b.to_ascii_lowercase())
            .cmp(other.0.bytes().map(|b| b.to_ascii_lowercase()))
    }
}
impl PartialOrd for CodeKey<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
fn code_key(text: &str) -> CodeKey<'_> {
    CodeKey(text.strip_prefix('^').unwrap_or(text))
}
pub(super) fn claims(
    snapshot: &axiom_kernel::Snapshot,
) -> std::collections::BTreeMap<CodeKey<'_>, (Option<Sym>, Sym)> {
    let book = snapshot.book();
    let mut claims = std::collections::BTreeMap::new();
    for claim in snapshot
        .run()
        .claims
        .iter()
        .filter(|c| c.remaining(snapshot.run()) > crate::Money::ZERO)
    {
        let party = if claim.is_receivable(book, snapshot.run()) {
            claim.source.debtor
        } else {
            claim.source.creditor
        };
        for &code in claim.source.codes.iter() {
            let text = code_key(book.text(code));
            claims
                .entry(text)
                .and_modify(|owner: &mut (Option<Sym>, Sym)| {
                    if owner.0 != Some(party) || owner.1 != code {
                        owner.0 = None
                    }
                })
                .or_insert((Some(party), code));
        }
    }
    claims
}
impl Recognizer<'_> {
    pub(super) fn other(
        &self,
        record: &crate::Record<'_>,
        memo: MemoReading,
        claims: &std::collections::BTreeMap<CodeKey<'_>, (Option<Sym>, Sym)>,
        scratch: &mut Scratch,
    ) -> Other {
        let party = record.party.as_deref().map(|s| self.read(s, scratch));
        let via = record.via.as_deref().map(|s| self.read(s, scratch));
        let named = |reading: &Option<Reading>| {
            reading
                .as_ref()
                .and_then(|r| r.who.as_ref().ok())
                .and_then(|w| w.who)
        };
        let own = record
            .code
            .as_deref()
            .and_then(|c| claims.get(&code_key(c)))
            .and_then(|(party, _)| *party);
        let structured = own.or(named(&party)).or(named(&via));
        let mut who = party
            .as_ref()
            .and_then(|r| r.who.as_ref().err())
            .or_else(|| via.as_ref().and_then(|r| r.who.as_ref().err()))
            .copied()
            .map_or_else(
                || {
                    if let Some(who) = structured {
                        Ok(Recognized {
                            who: Some(who),
                            via: memo.who.as_ref().ok().and_then(|r| r.who).filter(|&via| {
                                via != who && self.book.definitions()[&via].sort != Sort::Account
                            }),
                        })
                    } else {
                        memo.who
                    }
                },
                Err,
            );
        let mut codes = Vec::new();
        for code in memo
            .codes
            .into_iter()
            .filter_map(|r| record.memo.get(r))
            .chain(record.code.as_deref())
        {
            let text = code_key(code);
            let Some(&(Some(party), code)) = claims.get(&text) else {
                continue;
            };
            if let Ok(who) = &mut who {
                match who.who {
                    None => who.who = Some(party),
                    Some(existing) if existing != party => continue,
                    _ => {}
                }
                if !codes.contains(&code) {
                    codes.push(code);
                }
            }
        }
        Other { who, codes }
    }
}
