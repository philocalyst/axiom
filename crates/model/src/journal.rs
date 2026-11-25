//! The second phase: what every dated line says, read against the facts into a typed journal.
//!
//! A dated line says one thing about one thing on a day. The word after the subject says what:
//!
//! | line                                        | is                                                   |
//! |---------------------------------------------|------------------------------------------------------|
//! | `05 checking -> plumber 350 USD`            | a flow: value moves from one place to another        |
//! | `05 checking -> plumber (350 USD) ^chk-41`  | a flow that may yet happen: a check in the mail      |
//! | `12 ^chk-41 settled`                        | what was pending clears (`void`, `returned`, `waived`) |
//! | `08 checking = 5_758.20 USD`                | what a statement says a place held at day's end      |
//! | `18 VTI = 291.35 USD`                       | a price                                              |
//! | `22 FAST split 2 for 1`                     | every unit held is two where there was one           |
//! | `10 checking -> cash ? USD`                 | a flow whose amount the statements around it give    |
//! | `01 apartment-rent`                         | a contract's occurrence kept: the flow its terms say |
//! | `01 me now blind true`                      | a slot of a place, or its `sales-tax`, from the day  |
//! | `01 ben owes me 1_050 USD ^rent due 08`     | a claim: what a party owes, before any money moves   |
//! | `12 checking -> jo 600 USD due 04-01`       | money lent: a flow, and a claim that it is owed back |
//!
//! Under an occurrence go the legs it restates (`  -> irs 498.00 USD`), which are its legs in place of the term's, and the
//! inputs it gives (`  -> water = 155.00 USD`). A place is written by name, or as the path to it (`fidelity/brokerage`).
//!
//! An amount sits by the end it belongs to: after the object it is what arrives (`checking -> brokerage 3 VTI @ 291.35
//! USD` buys three shares), after the subject what leaves (`brokerage 8 VTI -> checking @ 304.10 USD` sells eight).
//!
//! The journal is a set of columns, a list for each kind of line, and posts nothing: what a line means for the books
//! is the next phase's, which reads the lists in day order, so what a line names may be written in any file.
//!
//! A file is read against the [`Facts`] alone, so the files are read side by side, each into a fragment of its own: a
//! [`Journal`], the [`Lines`] it numbered from zero, and what it said. Two things a file does count across files, and
//! both are settled when the fragments join in the order of the files, which makes the journal what one reader reading
//! the files in turn would have made: a line is numbered after the lines of the files before it, and a `^code` is
//! interned in the order the files first carry it ([`Renumber`]).

use std::collections::HashMap;

use axiom_core::{Day, Id, Qty, Ratio, par};
use axiom_engine::{Modality, Place, Purpose, Unit};
use axiom_syntax::{Code, Diagnostic, Document, Edit, Kind as Tok, Line as Syntax, Severity, Span, Token, Vocabulary, nearest, vocabulary};

use crate::claims::{Claim, ClaimAssert, Waiver};
use crate::contracts::inputs::{self, Given};
use crate::changes::{Change, Changes, Levy};
use crate::declare::{self, Noun, unknown};
use crate::reader::{Amount, Context, Reader, Shared, context_of, days_between};
use crate::{Assert, At, Contract, Facts, Gap, Holding, Item, Line, Lines, MARKET, ME, Measure, Named, Particle, PlaceLine, Price, Source, Split};

/// A list kept as the runs it was made in, one after another: joining two moves the runs and copies no item. The flows of
/// a large book are most of what its journal weighs, and a join that copied them would be the longest step left of it.
pub(crate) struct Runs<T>(Vec<Vec<T>>);

impl<T> Default for Runs<T> {
    fn default() -> Runs<T> {
        Runs(Vec::new())
    }
}

impl<T> Runs<T> {
    fn push(&mut self, item: T) {
        match self.0.last_mut() {
            Some(run) => run.push(item),
            None => self.0.push(vec![item]),
        }
    }

    /// The runs of `other`, after these.
    fn append(&mut self, other: Runs<T>) {
        self.0.extend(other.0);
    }

    pub fn len(&self) -> usize {
        self.0.iter().map(Vec::len).sum()
    }

    /// The items as `parts` consecutive stretches of nearly equal size, each the pieces of the runs it covers, so that
    /// a run of any length is shared out and no item is copied.
    pub fn stretches(&self, parts: usize) -> Vec<Vec<&[T]>> {
        par::split(self.len(), parts)
            .into_iter()
            .map(|stretch| {
                let mut before = 0;
                self.0
                    .iter()
                    .filter_map(|run| {
                        let (start, end) = (before, before + run.len());
                        before = end;
                        let (from, until) = (stretch.start.max(start), stretch.end.min(end));
                        (from < until).then(|| &run[from - start..until - start])
                    })
                    .collect()
            })
            .collect()
    }

    fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.0.iter_mut().flatten()
    }
}

/// What the dated lines of the files say. The numbers a fragment makes for itself, lines and `^code`s, are in `flows` and
/// their legs, `openings`, `occurrences` and their legs, `events`, `claims`, `waivers` and `splits`, and nowhere else:
/// [`Journal::renumber`] changes exactly those.
#[derive(Default)]
pub(crate) struct Journal {
    pub flows: Runs<FlowLine>,
    pub openings: Vec<Opening>,
    pub costs: Vec<Cost>,
    pub statements: Vec<Assert>,
    pub occurrences: Vec<Kept>,
    pub claims: Vec<Claim>,
    pub claim_statements: Vec<ClaimAssert>,
    pub events: Vec<Event>,
    pub waivers: Vec<Waiver>,
    /// Lines that change how far a contract reaches: `ends`, `now until`.
    pub reaches: Vec<Reach>,
    /// Lines that change a loan's rate: `now at`.
    pub rates: Vec<RateChange>,
    /// Dated lines with an error, which so moved nothing: a statement they would have changed says so first.
    pub unread: Vec<(Day, At)>,
    /// Every `^code` a line carries, once: a line's `code` is a position here.
    pub codes: Vec<String>,
    /// `VTI = 220 USD`, sorted by commodity, quote and day, so a price on a day is a binary search.
    pub prices: Vec<Price>,
    pub splits: Vec<Split>,
    pub measures: Vec<Measure>,
    /// Lines that give a place a slot or a sales tax from a day: `me now blind true`.
    pub changes: Changes,
}

impl Journal {
    /// A `^code`: what its lines share (a check and its clearing, a claim and what pays it, a trip's costs).
    pub(crate) fn code(&mut self, written: &str) -> u32 {
        let code = written.trim_start_matches('^');
        match self.codes.iter().position(|known| known == code) {
            Some(existing) => existing as u32,
            None => self.intern(code),
        }
    }

    /// A code the journal has not seen yet, added to its table: its number.
    fn intern(&mut self, code: &str) -> u32 {
        self.codes.push(code.to_owned());
        self.codes.len() as u32 - 1
    }

    /// The numbers this fragment made for itself, as the join of the fragments numbers them.
    fn renumber(&mut self, by: &Renumber) {
        for flow in self.flows.iter_mut() {
            flow.line = by.line(flow.line);
            by.legs(&mut flow.legs);
        }
        for opening in &mut self.openings {
            opening.line = by.line(opening.line);
        }
        for kept in &mut self.occurrences {
            kept.line = by.line(kept.line);
            if let Some(legs) = &mut kept.legs {
                by.legs(legs);
            }
        }
        for event in &mut self.events {
            event.line = by.line(event.line);
            event.code = by.code(event.code);
        }
        for claim in &mut self.claims {
            claim.code = claim.code.map(|code| by.code(code));
        }
        for waiver in &mut self.waivers {
            waiver.code = by.code(waiver.code);
        }
        for split in &mut self.splits {
            split.line = by.line(split.line);
        }
    }

    /// What another fragment says, after what this one does. Its numbers are renumbered already, and its codes are in
    /// the table of the journal this is added to.
    fn append(&mut self, part: Journal) {
        let Journal { flows, openings, costs, statements, occurrences, claims, claim_statements, events, waivers, reaches, rates, unread, codes: _, prices, splits, measures, changes } = part;
        self.flows.append(flows);
        self.openings.extend(openings);
        self.costs.extend(costs);
        self.statements.extend(statements);
        self.occurrences.extend(occurrences);
        self.claims.extend(claims);
        self.claim_statements.extend(claim_statements);
        self.events.extend(events);
        self.waivers.extend(waivers);
        self.reaches.extend(reaches);
        self.rates.extend(rates);
        self.unread.extend(unread);
        self.prices.extend(prices);
        self.splits.extend(splits);
        self.measures.extend(measures);
        self.changes.append(changes);
    }

    /// The first day anything is dated: where the books begin. The flows, most of what is dated, are searched in
    /// stretches side by side, on at most `workers` threads.
    pub fn first_day(&self, workers: usize) -> Option<Day> {
        let workers = par::enough(workers, self.flows.len());
        let flows = par::map_on(workers, &self.flows.stretches(workers), |stretch| stretch.iter().copied().flatten().map(|f| f.day).min());
        let days = flows.into_iter().flatten().chain(self.openings.iter().map(|o| o.day)).chain(self.statements.iter().map(|s| s.day));
        days.chain(self.occurrences.iter().map(|k| k.day)).chain(self.claims.iter().map(|c| c.day)).min()
    }
}

/// How the numbers a file's fragment of the journal made for itself change when the fragments join in the order of the
/// files: its lines come after the lines before it, and each of its `^code`s is the book's number for that code.
struct Renumber {
    /// How many lines the book has before this fragment's first.
    lines: u32,
    /// The book's number of each code of the fragment, by the fragment's own.
    codes: Vec<u32>,
}

impl Renumber {
    fn line(&self, line: Id<Line>) -> Id<Line> {
        Id::new(line.raw() + self.lines)
    }

    fn code(&self, code: u32) -> u32 {
        self.codes[code as usize]
    }

    fn legs(&self, legs: &mut [Leg]) {
        for leg in legs {
            leg.line = self.line(leg.line);
        }
    }
}

/// A flow as written.
#[derive(Clone, Debug)]
pub(crate) struct FlowLine {
    pub day: Day,
    pub line: Id<Line>,
    pub from: Place,
    /// Where `from` is written, and the lots of it the line names.
    pub from_at: At,
    pub lots: Option<Vec<Named>>,
    pub to: Place,
    /// The envelope or grant the money is tied to.
    pub tie: Place,
    pub amount: Size,
    pub unit: Unit,
    pub modality: Modality,
    pub purpose: Purpose,
    pub trade: Option<Trade>,
    pub legs: Vec<Leg>,
    /// `us-checking -> 420 USD` with legs: the total leaves `from` in parts, with no one place it goes first.
    pub headless: bool,
}

/// How much a flow moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Size {
    Known(Qty),
    /// `?`, a hole the statements solve.
    Hole,
    /// `all VXUS`: what the place holds when the flow comes.
    All,
}

/// A flow that exchanges units for money: what changes hands, which way the units go, and what they are counted as
/// having cost.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Trade {
    pub cash: Cash,
    pub side: Side,
    /// `basis 14_115.91 USD`: what the units that arrive are counted as having cost, when that is not the cash.
    pub basis: Option<(Qty, Unit)>,
}

/// How a trade says what the units cost.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Cash {
    /// `@ 291.35 USD`: the price, and the cash is what it makes of the units.
    Quoted(Quote),
    /// `checking 1_000 USD -> brokerage 4 VTI`: the cash is stated.
    Stated(Paid),
    /// Both: the price is evidence, and the cash is what moves.
    Both(Paid, Quote),
}

/// `@ 291.35 USD`: what a unit is worth, and where the number is written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Quote {
    pub per: Ratio,
    pub unit: Unit,
    pub at: Span,
}

/// The cash a trade states, and where it is written.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Paid {
    pub amount: Qty,
    pub unit: Unit,
    pub at: Span,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Side {
    /// The price leaves, the units arrive: a lot.
    Buy,
    /// The units leave, the price arrives: a disposal.
    Sell,
    /// Units from a party at a stated price, no price paid: income in kind (a vest, a reinvested dividend).
    InKind,
    /// `coinbase -> 0.15 BTC @ 46.37788167 ETH`: the units leave a place and what they fetch arrives in it.
    Swap,
}

/// A part of a flow carried on from where it arrived (`-> irs 880 USD`) or gathered into where it left
/// (`<- savings 1_100 USD`); `amount` none takes the rest, and `exchange` takes it in another commodity.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Leg {
    pub target: Place,
    pub purpose: Option<Purpose>,
    /// `for espp`: the envelope or grant this part is tied to, when the leg says it; else the flow's tie.
    pub tie: Option<Place>,
    pub amount: Option<Qty>,
    /// `6%`: a share of the whole the leg is carved from, in place of an amount.
    pub share: Option<Ratio>,
    pub gather: bool,
    pub exchange: Option<(Qty, Unit)>,
    pub line: Id<Line>,
}

impl Leg {
    /// What the leg takes of `whole`: its amount, or its share of it. None for the leg that takes the rest.
    pub fn takes(&self, whole: Qty) -> Option<Qty> {
        self.amount.or_else(|| self.share.map(|share| whole.times(share).expect("a share of at most one of an amount is within it")))
    }

    /// Whether the leg takes what the others leave: no amount and no share, written `...` or in another commodity.
    pub fn rest(&self) -> bool {
        self.amount.is_none() && self.share.is_none()
    }
}

/// `opening 2025-12-31` with `college 8_500 USD basis 6_300 USD since 2019-01-01` under it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Opening {
    pub day: Day,
    pub place: Place,
    pub unit: Unit,
    pub amount: Qty,
    pub basis: Option<Qty>,
    /// The day it was bought, when that is not the opening's.
    pub since: Option<Day>,
    pub line: Id<Line>,
}

/// `house basis 540_000 USD since 2023-06-15` under an opening: what an asset cost, and the day it was bought.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cost {
    pub asset: Place,
    pub unit: Unit,
    pub basis: Qty,
    pub since: Day,
    pub at: At,
}

/// `16 utility-bill 118.40 USD`: a dated line keeping a contract's occurrence.
#[derive(Clone, Debug)]
pub(crate) struct Kept {
    pub contract: Id<Contract>,
    pub day: Day,
    pub amount: Option<(Qty, Unit)>,
    pub keeping: Keeping,
    pub line: Id<Line>,
    pub at: At,
    /// The contract's name on the line, and where its amount ends: where a fix edits.
    pub name: Span,
    pub end: u32,
    /// The legs written under the line, which are the occurrence's in place of the term's: none leaves the term's own.
    pub legs: Option<Vec<Leg>>,
    /// The inputs the lines under it give.
    pub given: Vec<Given>,
}

/// How an occurrence is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Keeping {
    /// The flows its terms say happened.
    Paid,
    /// `(118.40 USD)`: written, and not yet cashed.
    Pending,
    /// `03 figma waived "a month free"`: forgiven, so it is neither paid nor owed.
    Waived,
}

/// `10 netflix ends`, `28 gym-promotion now until 06-30`: the last day a contract's occurrences are due, said on `said`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Reach {
    pub contract: Id<Contract>,
    pub said: Day,
    pub until: Day,
    pub at: At,
}

/// `15 mortgage now at 6.25%`: from `day` the lender's yearly rate is `rate`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RateChange {
    pub contract: Id<Contract>,
    pub day: Day,
    pub rate: Ratio,
}

/// `12 ^check-1041 settled`, `void`, `returned`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Event {
    pub day: Day,
    pub code: u32,
    pub verb: Outcome,
    /// `^check-1041 settled 300 USD`: part of it.
    pub amount: Option<Qty>,
    pub line: Id<Line>,
    pub at: At,
}

/// What became of a pending line: it cleared, it was cancelled, or its money came back.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Outcome {
    Settled,
    Void,
    Returned,
}

vocabulary! {
    /// The verb a dated line says after its subject, when it is not an arrow: `=` for a statement or a price, and the
    /// words of a claim, a split, a use, an occurrence amended or a pending line settled.
    pub(crate) enum Verb {
        Is = "=",
        Owes = "owes",
        Split = "split",
        Used = "used",
        Now = "now",
        Waived = "waived",
        Ends = "ends",
        Settled = "settled",
        Void = "void",
        Returned = "returned",
    }
}

/// What reading one file makes: its fragment of the journal, the lines it numbered from zero, and what it said.
struct Part {
    journal: Journal,
    lines: Lines,
    found: Vec<Diagnostic>,
}

impl Part {
    /// The fragment as the join numbers it.
    fn renumber(&mut self, by: &Renumber) {
        self.journal.renumber(by);
        self.lines.recode(|code| by.code(code));
    }
}

/// The journal of `docs`, `sources` being their files. The files are read on at most `workers` threads, each into a
/// [`Part`], and joined in the order of the files: the lines of each added to `lines` after the lines before, the codes
/// interned in the order the files carry them, what each said added to `found`; then the renumbering of each fragment
/// (which touches every flow and every line, and no other fragment) is done by the same workers.
pub(crate) fn read(workers: usize, facts: &Facts, lines: &mut Lines, found: &mut Vec<Diagnostic>, sources: &[Source<'_>], docs: &[Document<'_>]) -> Journal {
    let files: Vec<u32> = (0..docs.len() as u32).collect();
    let mut parts = par::map_on(workers.min(files.len()), &files, |&file| read_part(facts, file, sources[file as usize].path, &docs[file as usize]));
    let mut journal = Journal::default();
    let mut interned: HashMap<String, u32> = HashMap::new();
    let mut first = lines.len() as u32;
    let renumbers: Vec<Renumber> = parts
        .iter()
        .map(|part| {
            let codes = part.journal.codes.iter().map(|code| *interned.entry(code.clone()).or_insert_with(|| journal.intern(code))).collect();
            let renumber = Renumber { lines: first, codes };
            first += part.lines.len() as u32;
            renumber
        })
        .collect();
    par::fill_on(workers, &mut parts, |i, part| part.renumber(&renumbers[i]));
    lines.reserve(parts.iter().map(|part| part.lines.len()).sum());
    for part in parts {
        journal.append(part.journal);
        lines.append(part.lines);
        found.extend(part.found);
    }
    journal.prices.sort_by_key(|p| (p.unit, p.quote, p.day, p.written));
    journal.measures.sort_by_key(|m| (m.day, m.at.file, m.at.span.start));
    journal.changes.settle(facts, found);
    journal
}

/// File `file`, at `path`, read into a fragment of its own.
fn read_part(facts: &Facts, file: u32, path: &str, doc: &Document<'_>) -> Part {
    let (mut journal, mut lines, mut found) = (Journal::default(), Lines::default(), Vec::new());
    let mut r = Reader { facts, lines: &mut lines, found: &mut found, file, doc, context: context_of(path) };
    read_file(&mut r, &mut journal);
    Part { journal, lines, found }
}

fn read_file(r: &mut Reader<'_, '_>, j: &mut Journal) {
    // What the lexer could not read is said first; the line around it is read as far as it goes.
    let doc = r.doc;
    for problem in &doc.problems {
        r.error(problem.diagnostic(r.file));
    }
    // The tokens and the text of a line are the document's, lent for the whole of the read: none is copied out of it.
    for (index, line) in doc.items() {
        let t = doc.tokens(line);
        let first = t[0];
        let text = r.text(first);
        // A heading, a line that is only `2026-03` or `2026`: the month the next short days belong to.
        if t.len() == 1 && (first.kind == Tok::Date && text.len() == 7 || first.kind == Tok::Number && text.len() == 4) {
            r.context = Context { year: text[..4].parse().ok(), month: text.get(5..7).and_then(|m| m.parse().ok()) };
            continue;
        }
        if let Some(d) = r.mistaken_day(first) {
            r.error(d);
            continue;
        }
        let item = if first.kind == Tok::Word { Item::of(text) } else { None };
        match (first.kind, item) {
            (Tok::Word, Some(Item::Opening)) => opening(r, j, index, line, &t[1..]),
            (Tok::Word, None) => not_a_keyword(r, first),
            (Tok::Date | Tok::Number, _) => {
                let errors = r.found.iter().filter(|d| d.severity == Severity::Error).count();
                // A range of days, `2025-11-03..2026-11-02`: the flow is on the first, and pays for all of them.
                let (day, covers) = match days_between(text) {
                    Some((a, b)) => match (r.day_text(a, first.span), r.day_text(b, first.span)) {
                        (Some(from), Some(until)) if from <= until => (from, Some((from, until))),
                        (Some(_), Some(_)) => {
                            r.error(Diagnostic::error(Code::Date, format!("`{text}` ends before it begins")).at(r.file, first.span, "these days"));
                            continue;
                        }
                        _ => continue,
                    },
                    None => match r.day(first) {
                        Some(day) => (day, None),
                        None => continue,
                    },
                };
                dated(r, j, index, line, day, covers, &t[1..]);
                if r.found.iter().filter(|d| d.severity == Severity::Error).count() > errors {
                    j.unread.push((day, r.at(line.span)));
                }
            }
            _ => {}
        }
    }
}

/// A line beginning with a word no line begins with: a misspelt keyword, or a dated line missing its day.
fn not_a_keyword(r: &mut Reader<'_, '_>, first: Token) {
    let word = r.text(first).to_owned();
    let mut d = Diagnostic::error(Code::Syntax, format!("no line begins with `{word}`")).at(r.file, first.span, "not a keyword");
    let near = Item::nearest(&word);
    for n in &near {
        d = d.fix(format!("did you mean `{}`?", n.word()), vec![Edit { file: r.file, span: first.span, text: n.word().to_owned() }]);
    }
    if near.is_empty() {
        let named = r.facts.place(&word).is_some() || r.facts.contract(&word).is_some();
        d = d.help(if named {
            format!("`{word}` is a name; a line about it begins with its day: `2026-03-15 {word} …`")
        } else {
            "a line declares something (`entity`, `kind`, `purpose`, `contract` …) or begins with its day".to_owned()
        });
    }
    r.error(d);
}

fn opening(r: &mut Reader<'_, '_>, j: &mut Journal, index: u32, line: &Syntax, t: &[Token]) {
    let Some(day) = t.first().and_then(|k| r.day(*k)) else {
        r.error(Diagnostic::error(Code::Syntax, "an opening says its day").at(r.file, line.span, "`opening 2025-12-31`"));
        return;
    };
    let doc = r.doc;
    for (_, child) in doc.children(index) {
        let c = doc.tokens(child);
        let Some(place) = r.place(c[0]) else { continue };
        if r.facts.is_asset(place) {
            cost(r, j, day, place, child, c);
            continue;
        }
        let Some(a) = r.amount(&c[1..], child) else { continue };
        let Some(amount) = a.value else {
            r.error(Diagnostic::error(Code::Amount, "an opening says what it held").at(r.file, child.span, "`?` here"));
            continue;
        };
        let Some(history) = history(r, child, &c[1 + a.used..]) else { continue };
        let line = r.line(Line::new(r.at(child.span)));
        j.openings.push(Opening { day, place, unit: a.unit, amount, basis: history.basis.map(|(basis, _)| basis), since: history.since, line });
    }
}

/// Where a holding came from, as an opening says: `basis 6_300 USD` (what it cost, when that is not its face value)
/// and `since 2019-01-01` (the day it was bought, when that is not the opening's).
struct History {
    basis: Option<(Qty, Unit)>,
    since: Option<Day>,
}

fn history(r: &mut Reader<'_, '_>, child: &Syntax, t: &[Token]) -> Option<History> {
    let find = |r: &Reader<'_, '_>, particle: Particle| t.iter().position(|k| r.is(*k, particle));
    let (basis_at, since_at) = (find(r, Particle::Basis), find(r, Particle::Since));
    let basis = match basis_at {
        Some(i) => {
            let a = r.amount(&t[i + 1..], child)?;
            match a.value {
                Some(basis) => Some((basis, a.unit)),
                None => {
                    r.error(Diagnostic::error(Code::Amount, "an opening says what it cost").at(r.file, t[i].span, "a `basis` that is `?`").help("a basis is what the holding cost, `basis 6_300 USD`"));
                    return None;
                }
            }
        }
        None => None,
    };
    let since = match since_at {
        Some(i) => match t.get(i + 1) {
            Some(&day) => Some(r.day(day)?),
            None => {
                r.error(Diagnostic::error(Code::Date, "since when?").at(r.file, t[i].span, "a day goes after this").help("`since 2019-01-01`: the day it was bought"));
                return None;
            }
        },
        None => None,
    };
    Some(History { basis, since })
}

/// `house basis 540_000 USD since 2023-06-15`: what an asset cost and the day it was bought. An asset holds no amount,
/// so this is all an opening says of one.
fn cost(r: &mut Reader<'_, '_>, j: &mut Journal, day: Day, asset: Place, child: &Syntax, c: &[Token]) {
    let Some(history) = history(r, child, &c[1..]) else { return };
    let Some((basis, unit)) = history.basis else {
        let name = r.text(c[0]).to_owned();
        let at = c.get(1).map_or(Span { start: child.span.end, end: child.span.end }, |k| k.span);
        let d = Diagnostic::error(Code::Opening, format!("`{name}` is an asset, and an opening says what it cost")).at(r.file, at, "no `basis`");
        let d = if r.starts_amount(&c[1..]) {
            d.fix("an asset holds no amount: this is what it cost", vec![Edit { file: r.file, span: Span { start: at.start, end: at.start }, text: "basis ".into() }])
        } else {
            d.help(format!("`{name} basis 540_000 USD since 2023-06-15`"))
        };
        return r.error(d);
    };
    j.costs.push(Cost { asset, unit, basis, since: history.since.unwrap_or(day), at: r.at(child.span) });
}

fn dated(r: &mut Reader<'_, '_>, j: &mut Journal, index: u32, line: &Syntax, day: Day, covers: Option<(Day, Day)>, t: &[Token]) {
    let Some(&subject) = t.first() else {
        r.error(Diagnostic::error(Code::Syntax, "a day with nothing said").at(r.file, line.span, "what happened on this day?"));
        return;
    };
    let second = t.get(1).map(|k| r.text(*k));
    let (verb, particle) = (second.and_then(Verb::of), second.and_then(Particle::of));
    let arrow = t.iter().position(|k| matches!(k.kind, Tok::To | Tok::From));
    if subject.kind == Tok::Code {
        return event(r, j, line, day, t);
    }
    if let Some(d) = r.spelt_arrow(t) {
        return r.error(d);
    }
    if verb == Some(Verb::Split)
        && let Some(unit) = r.facts.unit(r.text(subject))
    {
        return split(r, j, line, day, unit, t);
    }
    match verb {
        Some(Verb::Owes) => return claim(r, j, index, line, day, t),
        Some(Verb::Is) => return statement(r, j, line, day, t),
        Some(Verb::Used) => return measure(r, j, line, day, t),
        _ => {}
    }
    // What a place has from a day on; a contract's `now` is its own.
    if verb == Some(Verb::Now) && r.facts.contract(r.text(subject)).is_none() && r.facts.place(r.text(subject)).is_some() {
        return place_now(r, j, line, day, t);
    }
    if arrow.is_none()
        && let Some(contract) = r.facts.contract(r.text(subject))
    {
        return occurrence(r, j, index, line, day, contract, t);
    }
    if let Some(arrow) = arrow
        && (arrow == 1 || r.starts_amount(&t[1..]) || second == Some("[") || particle == Some(Particle::All))
    {
        return flow(r, j, Dated { index, line, day, covers, tokens: t }, arrow);
    }
    if let Some(d) = r.missing_arrow(t) {
        return r.error(d);
    }
    let name = r.text(subject);
    let mut d = Diagnostic::error(Code::Syntax, format!("what happened to `{name}`?")).at(r.file, line.span, "a dated line needs `->`, `<-`, `=` or `owes` after its subject");
    let contracts: Vec<&str> = r.facts.contracts.iter().map(|(_, c)| c.name.as_str()).collect();
    if let Some(near) = nearest(name, contracts).first() {
        d = d.fix(format!("did you mean the contract `{near}`?"), vec![Edit { file: r.file, span: subject.span, text: (*near).to_owned() }]);
    }
    let verb = second.filter(|w| w.chars().all(|c| c.is_ascii_lowercase()));
    let d = match verb {
        Some(verb) => d.note_that(format!("`{verb}` is not a verb a line can use: a line moves value (`->`, `<-`), states a balance (`=`), or says what is owed (`owes`)")),
        None => d.help(format!("`{name} -> PLACE AMOUNT UNIT` moves value; `{name} = AMOUNT UNIT` says what a statement shows")),
    };
    r.error(d);
}

/// `SUBJECT = AMOUNT UNIT [!] [via market]`: a price when the subject is a commodity, else a statement of a place.
fn statement(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, t: &[Token]) {
    let name = r.text(t[0]).to_owned();
    if let Some(unit) = r.facts.unit(&name) {
        // A price is a rate, exact to as many places as it is written: `MI = 0.725 USD`.
        let Some((per, quote)) = r.price(&t[2..], line) else { return };
        j.prices.push(Price { day, unit, quote, per, written: true });
        return;
    }
    let Some(a) = r.amount(&t[2..], line) else { return };
    let Some(amount) = a.value else {
        r.error(Diagnostic::error(Code::Statement, "a statement says what was held").at(r.file, line.span, "`?` here").help("a statement is what the bank says: `checking = 1_234.56 USD`"));
        return;
    };
    let Some(place) = r.place(t[0]) else { return };
    if !r.facts.owned(place) {
        let d = Diagnostic::error(Code::Statement, format!("`{name}` is not the owner's, so nothing says what it holds")).at(r.file, t[0].span, "a party").help("a statement is of an account or a wallet of the owner's: `checking = 1_234.56 USD`");
        return r.error(d);
    }
    let tail: Vec<String> = t[2 + a.used..].iter().map(|k| r.text(*k).to_owned()).collect();
    let gap = match tail.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [] => Gap::None,
        ["!"] => Gap::Accepted,
        [via, market] if Particle::of(via) == Some(Particle::Via) && *market == r.facts.place_name(MARKET) => Gap::Market,
        _ => {
            let d = Diagnostic::error(Code::Syntax, format!("`{}` is not read after a statement", tail.join(" "))).at(r.file, line.span, "here").help("a statement may end with `!`, accepting a difference from `?`, or `via market`, booking it to the market");
            return r.error(d);
        }
    };
    j.statements.push(Assert { day, place, unit: a.unit, amount, gap, at: r.at(line.span) });
}

/// `ASSET used AMOUNT MEASURE [#purpose] [for PARTY]`: how much of a measure an asset was used for. Nothing moves; the
/// use is a fact of the book, valued when a law counts it (`MI = 0.70 USD`).
fn measure(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, t: &[Token]) {
    let Some(asset) = r.asset(t[0], "only an asset is used, and a use is `car used 34 MI`") else { return };
    let name = r.text(t[0]).to_owned();
    if !r.starts_amount(&t[2..]) {
        let at = t.get(2).map_or(Span { start: line.span.end, end: line.span.end }, |k| k.span);
        let example = r.facts.measure_names().first().copied().unwrap_or("MI").to_owned();
        let d = Diagnostic::error(Code::Measure, format!("`{name}` was used for how much?")).at(r.file, at, "expected an amount of a measure").help(format!("`{name} used 34 {example}`: the amount, then the measure it is counted in"));
        return r.error(d);
    }
    let Some(a) = r.amount(&t[2..], line) else { return };
    let Some(units) = a.value else {
        let d = Diagnostic::error(Code::Measure, "a use says how much").at(r.file, line.span, "`?` here").help(format!("a use is counted, not solved from statements: `{name} used 34 MI`"));
        return r.error(d);
    };
    if a.maybe {
        let d = Diagnostic::error(Code::Measure, "a use is not pending").at(r.file, t[2].span, "a `(` here").help("a use has happened, or it is not written: take the parentheses off");
        return r.error(d);
    }
    if !r.measure(t[3], a.unit, "only a measure is used") {
        return;
    }
    let tail = &t[4..];
    let (mut purpose, mut party) = (Purpose(0), None);
    let mut i = 0;
    while i < tail.len() {
        let k = tail[i];
        match (k.kind, Particle::of(r.text(k))) {
            (Tok::Purpose, _) => match r.purpose(k) {
                Some(p) => purpose = p,
                None => return,
            },
            (Tok::Word, Some(Particle::For)) => {
                let Some(&who) = tail.get(i + 1) else {
                    let d = Diagnostic::error(Code::Measure, "for whom?").at(r.file, k.span, "a party goes after this").help(format!("`{name} used 34 MI #business-mile for brightwave`"));
                    return r.error(d);
                };
                let Some(place) = r.place(who) else { return };
                party = Some(place);
                i += 1;
            }
            (Tok::Text, _) => {}
            _ => {
                let word = r.text(k).to_owned();
                let d = Diagnostic::error(Code::Syntax, format!("`{word}` is not read after a use")).at(r.file, k.span, "not read").help("a use may say `#purpose`, `for PARTY` and `\"what it was\"`");
                return r.error(d);
            }
        }
        i += 1;
    }
    j.measures.push(Measure { day, asset, units, unit: a.unit, purpose, party, at: r.at(line.span) });
}

/// `DAY PLACE now SLOT VALUE`: from the day, a slot of the place (or its `sales-tax`) has the value, read as the
/// declaration of the slot reads it. The value holds until a later line gives another: the declared one holds before.
fn place_now(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, t: &[Token]) {
    let facts = r.facts;
    let (name, place) = (r.text(t[0]).to_owned(), facts.place(r.text(t[0])).expect("the line names a place"));
    let kind = facts.kind_of(place);
    let entity = declare::is_entity(facts, place);
    let slots: Vec<&str> = kind.iter().flat_map(|k| &k.slots).map(|slot| facts.word_name(slot.name)).chain(entity.then(|| PlaceLine::SalesTax.word())).collect();
    let forms = format!("`{day} {name} now {} VALUE`", slots.first().copied().unwrap_or("SLOT"));
    let Some(&key) = t.get(2) else {
        let end = Span { start: line.span.end, end: line.span.end };
        let d = Diagnostic::error(Code::Slot, format!("`{name}` is now what?")).at(r.file, end, "a slot goes here");
        return r.error(d.help(if slots.is_empty() { format!("`{name}` has nothing that changes on a day; to give it a slot, declare it on the kind: `has blind bool`") } else { format!("{forms}; {name} has {}", slots.join(", ")) }));
    };
    let slot_name = r.text(key).to_owned();
    // The value is the rest of the line, bar a description in quotes.
    let value: Vec<&Token> = t[3..].iter().filter(|k| k.kind != Tok::Text).collect();
    let (Some(first), Some(last)) = (value.first(), value.last()) else {
        let d = Diagnostic::error(Code::Slot, format!("`{name} now {slot_name}` what?")).at(r.file, key.span, "a value goes after this");
        return r.error(d.help(format!("{forms}: the value is written as it is under the place")));
    };
    let span = Span { start: first.span.start, end: last.span.end };
    let (text, at) = (r.doc.text(span).to_owned(), At { file: r.file, span });
    if PlaceLine::of(&slot_name) == Some(PlaceLine::SalesTax) {
        if !entity {
            let kind = kind.map_or("place", |k| k.name.as_str());
            let d = Diagnostic::error(Code::Slot, format!("a {kind} has no `sales-tax`")).at(r.file, key.span, "not something it has");
            return r.error(d.help("`sales-tax` is the tax a party's price includes; it is a party's, and an account has none"));
        }
        if let Some(rate) = declare::sales_tax(&text, at, r.found) {
            j.changes.levy(Levy { place, day, rate, at: r.at(line.span) });
        }
        return;
    }
    let Some(slot) = kind.and_then(|k| declare::slot_of(facts, k, &slot_name)) else {
        let kind = kind.map_or("place", |k| k.name.as_str());
        let mut d = Diagnostic::error(Code::Slot, format!("a {kind} has no `{slot_name}`")).at(r.file, key.span, "not something it has");
        for near in nearest(&slot_name, slots.iter().copied()) {
            d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: r.file, span: key.span, text: near.to_owned() }]);
        }
        let has = if slots.is_empty() { format!("a {kind} has no slot that changes on a day") } else { format!("a {kind} has {}", slots.join(", ")) };
        return r.error(d.help(has));
    };
    match declare::typed(facts, &slot.ty, &text, at) {
        Ok(value) => j.changes.push(Change { place, slot: slot.name, day, value, at: r.at(line.span) }),
        Err(wrong) => r.error(wrong.said(facts, &slot_name, &text, at, &slot.ty).with(slot.at.file, slot.at.span, "declared here")),
    }
}

/// `DAY NAME [AMOUNT UNIT]`: an occurrence of a contract, kept on the day; or what else a line says of a contract:
/// that it was forgiven (`waived "why"`), that it ends (`ends`), or that something about it changes (`now until DAY`,
/// `now at RATE`).
fn occurrence(r: &mut Reader<'_, '_>, j: &mut Journal, index: u32, line: &Syntax, day: Day, contract: Id<Contract>, t: &[Token]) {
    let verb = t.get(1).and_then(|k| Verb::of(r.text(*k)));
    if let Some(verb @ (Verb::Waived | Verb::Ends | Verb::Now)) = verb
        && !bare(r, index, verb.word())
    {
        return;
    }
    match verb {
        Some(Verb::Waived) => waived(r, j, line, day, contract, t),
        Some(Verb::Ends) => {
            if only_text(r, "ends", &t[2..]) {
                reaches(r, j, line, day, contract, day);
            }
        }
        Some(Verb::Now) => now(r, j, line, day, contract, t),
        _ => kept(r, j, index, line, day, contract, t),
    }
}

/// Whether the line at `index` has nothing under it. A line that keeps no occurrence takes no legs and no inputs: what is
/// under it is said.
fn bare(r: &mut Reader<'_, '_>, index: u32, verb: &str) -> bool {
    let Some((_, child)) = r.doc.children(index).next() else { return true };
    let d = Diagnostic::error(Code::Syntax, format!("`{verb}` has nothing under it")).at(r.file, child.span, "not read")
        .help("legs and inputs go under an occurrence that is kept: `15 job`, with `  -> irs 498.00 USD` under it");
    r.error(d);
    false
}

/// `DAY NAME [AMOUNT UNIT]`: the occurrence the contract's terms say, with the amount that day if it varies; and the lines
/// under it, if any, which say more of it.
fn kept(r: &mut Reader<'_, '_>, j: &mut Journal, index: u32, line: &Syntax, day: Day, contract: Id<Contract>, t: &[Token]) {
    let (mut amount, mut keeping, mut used) = (None, Keeping::Paid, 0);
    if r.starts_amount(&t[1..]) {
        let Some(a) = r.amount(&t[1..], line) else { return };
        let Some(value) = a.value else {
            let d = Diagnostic::error(Code::Syntax, "an occurrence's `?` is written by leaving the amount out").at(r.file, line.span, "here");
            return r.error(d);
        };
        (amount, used) = (Some((value, a.unit)), a.used);
        if a.maybe {
            keeping = Keeping::Pending;
        }
    }
    if let Some(k) = t.get(1 + used) {
        let what = r.text(*k).to_owned();
        let d = Diagnostic::error(Code::Syntax, format!("`{what}` after a contract's occurrence")).at(r.file, k.span, "not read").help("an occurrence is the contract's name and, when it varies, its amount; what it is for is said in the contract");
        return r.error(d);
    }
    let Some((legs, given)) = under(r, j, index, contract) else { return };
    let name = t[0].span;
    let end = t[..1 + used].last().map_or(name.end, |k| k.span.end);
    let kept_line = r.line(Line::new(r.at(line.span)));
    j.occurrences.push(Kept { contract, day, amount, keeping, line: kept_line, at: r.at(line.span), name, end, legs, given });
}

/// The lines under a kept occurrence: the inputs it gives (`-> water = 155.00 USD`) and the legs it restates
/// (`-> irs 498.00 USD`), which are its legs in place of the term's. Anything else is said.
fn under(r: &mut Reader<'_, '_>, j: &mut Journal, index: u32, contract: Id<Contract>) -> Option<(Option<Vec<Leg>>, Vec<Given>)> {
    let doc = r.doc;
    let (mut written, mut given, mut ok) = (Vec::new(), Vec::<Given>::new(), true);
    for (_, child) in doc.children(index) {
        let c = doc.tokens(child);
        if inputs::gives(r, c) {
            let Some(new) = inputs::given(r, contract, child, c) else {
                ok = false;
                continue;
            };
            match given.iter().find(|earlier| earlier.input == new.input) {
                Some(first) => {
                    let name = &r.facts.contracts[contract].inputs[new.input].name;
                    let d = Diagnostic::error(Code::Input, format!("`{name}` is given twice")).at(new.at.file, new.at.span, "again here").with(first.at.file, first.at.span, "first given here").help("an occurrence gives each input once");
                    r.error(d);
                    ok = false;
                }
                None => given.push(new),
            }
        } else if matches!(c[0].kind, Tok::To | Tok::From) || r.text(c[0]) == "-" {
            written.push(child);
        } else {
            let d = Diagnostic::error(Code::Syntax, "a line under an occurrence is a leg or an input").at(r.file, child.span, "not read")
                .help("a leg restates the term's split, `-> irs 498.00 USD`; an input is given its value, `-> water = 155.00 USD`");
            r.error(d);
            ok = false;
        }
    }
    // A contract with no term is said already, and its lines are read as the base currency's.
    let unit = r.facts.contracts[contract].terms.first().map_or(r.facts.base, |term| term.unit);
    let legs = if written.is_empty() { None } else { Some(r.legs(Some(j), &written, unit, None, Shared::default())?) };
    ok.then_some((legs, given))
}

/// `DAY NAME waived "why"`: the occurrence due is forgiven. It is kept, so it is not late and not owed, and nothing moves.
fn waived(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, contract: Id<Contract>, t: &[Token]) {
    if r.starts_amount(&t[2..]) {
        let name = r.facts.contracts[contract].name.clone();
        let d = Diagnostic::error(Code::Syntax, "a waived occurrence moves nothing, so it has no amount").at(r.file, t[2].span, "an amount").help(format!("`{day} {name} waived \"why\"`: forgiven; or `{day} {name} AMOUNT UNIT` for what was paid"));
        return r.error(d);
    }
    if only_text(r, "waived", &t[2..]) {
        let kept_line = r.line(Line::new(r.at(line.span)));
        j.occurrences.push(Kept { contract, day, amount: None, keeping: Keeping::Waived, line: kept_line, at: r.at(line.span), name: t[0].span, end: t[1].span.end, legs: None, given: Vec::new() });
    }
}

/// `DAY NAME now until DAY`, or `now at RATE` for a loan.
fn now(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, contract: Id<Contract>, t: &[Token]) {
    let name = r.facts.contracts[contract].name.clone();
    let forms = format!("`{day} {name} now until 06-30` moves the day it ends; `{day} {name} now at 6.25%` is a loan's new rate");
    let [_, _, what, rest @ ..] = t else {
        let end = Span { start: line.span.end, end: line.span.end };
        return r.error(Diagnostic::error(Code::Syntax, format!("`{name}` is now what?")).at(r.file, end, "`until DAY` or `at RATE` goes here").help(forms));
    };
    let (value, what_text) = (rest.first().copied(), r.text(*what).to_owned());
    match (Particle::of(&what_text), value) {
        (Some(Particle::Until), Some(value)) if only_text(r, "now until DAY", &rest[1..]) => {
            if let Some(until) = r.day(value) {
                reaches(r, j, line, day, contract, until);
            }
        }
        (Some(Particle::At), Some(value)) if only_text(r, "now at RATE", &rest[1..]) => rate_change(r, j, line, day, contract, value),
        (Some(Particle::Until | Particle::At), None) => {
            r.error(Diagnostic::error(Code::Syntax, format!("`now {what_text}` what?")).at(r.file, what.span, "a value goes after this").help(forms));
        }
        (Some(Particle::Until | Particle::At), Some(_)) => {}
        _ => {
            let d = Diagnostic::error(Code::NotYet, format!("`now {what_text}` is not read by this version of Axiom")).at(r.file, what.span, "not read")
                .note_that("rather than leave it out of the books in silence, the check fails here: what it says is in none of the figures")
                .help(format!("{forms}; to change what a contract promises, end it, `{day} {name} ends`, and write a new one from the day after"));
            r.error(d);
        }
    }
}

/// `DAY NAME now at RATE`: the lender's yearly rate from the day.
fn rate_change(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, contract: Id<Contract>, value: Token) {
    let c = &r.facts.contracts[contract];
    if c.loan.is_none() {
        let d = Diagnostic::error(Code::Loan, format!("`{}` is no loan, so it has no rate to change", c.name)).at(r.file, line.span, "only a contract with a `loan` line has a rate")
            .help("write the rate on the loan: `loan AMOUNT UNIT on DAY at 6.25% over SPAN`");
        return r.error(d);
    }
    if let Some(rate) = crate::loans::rate(r, value) {
        j.rates.push(RateChange { contract, day, rate });
    }
}

/// A contract reaches until `until`, as said on `day`: not before it begins.
fn reaches(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, contract: Id<Contract>, until: Day) {
    let c = &r.facts.contracts[contract];
    if let Some(from) = c.from.filter(|&from| until < from) {
        let d = Diagnostic::error(Code::Contract, format!("`{}` would end {until}, before it begins {from}", c.name)).at(r.file, line.span, "this line").with(c.declared.file, c.declared.span, format!("from {from}")).help("a contract ends on or after the day it begins");
        return r.error(d);
    }
    j.reaches.push(Reach { contract, said: day, until, at: r.at(line.span) });
}

/// Whether the rest of a line, after `verb`, is only a description in quotes: said, with the first word that is not.
fn only_text(r: &mut Reader<'_, '_>, verb: &str, rest: &[Token]) -> bool {
    let Some(&k) = rest.iter().find(|k| k.kind != Tok::Text) else { return true };
    let word = r.text(k).to_owned();
    r.error(Diagnostic::error(Code::Syntax, format!("`{word}` is not read after `{verb}`")).at(r.file, k.span, "not read").help(format!("after `{verb}` a line may say why, in quotes: `{verb} \"why\"`")));
    false
}

/// `DEBTOR owes CREDITOR [AMOUNT UNIT] [#purpose] [^code] [due DAY | due 30d]`, with items under it
/// (`  3_200 USD #design`), or `DEBTOR owes CREDITOR = AMOUNT UNIT`: a statement of what is owed.
fn claim(r: &mut Reader<'_, '_>, j: &mut Journal, index: u32, line: &Syntax, day: Day, t: &[Token]) {
    let Some(&creditor_token) = t.get(2) else {
        return r.error(Diagnostic::error(Code::Syntax, "owes whom?").at(r.file, line.span, "`ben owes me 1_050 USD`"));
    };
    let (Some(debtor), Some(creditor)) = (r.place(t[0]), r.place(creditor_token)) else { return };
    // An entity the owner owns (a sole proprietorship) is the owner's side of a claim.
    if r.facts.owned(r.facts.pocket(debtor)) == r.facts.owned(r.facts.pocket(creditor)) {
        let (a, b) = (r.facts.place_name(debtor).to_owned(), r.facts.place_name(creditor).to_owned());
        let both = if r.facts.owned(debtor) { "the owner's" } else { "parties" };
        let d = Diagnostic::error(Code::Claim, format!("a claim is between the owner and a party: `{a}` and `{b}` are both {both}")).at(r.file, line.span, "this claim").help("`ben owes me …` when the owner is owed, `me owes ben …` when the owner owes");
        return r.error(d);
    }
    let rest = &t[3..];
    let at = r.at(line.span);
    if rest.first().is_some_and(|k| r.text(*k) == "=") {
        let Some(amount) = r.amount(&rest[1..], line).and_then(|a| a.value.map(|v| (v, a.unit))) else { return };
        j.claim_statements.push(ClaimAssert { day, debtor, creditor, unit: amount.1, amount: amount.0, at });
        return;
    }
    let mut items: Vec<Portion> = Vec::new();
    let mut i = 0;
    if r.starts_amount(rest) {
        let Some(a) = r.amount(rest, line) else { return };
        let Some(value) = a.value else {
            return r.error(Diagnostic::error(Code::Claim, "a claim says how much is owed").at(r.file, line.span, "`?` here"));
        };
        items.push(Portion { amount: value, unit: a.unit, purpose: None, of: None, at });
        i = a.used;
    }
    let (mut purpose, mut code, mut due, mut of) = (None, None, None, None);
    while i < rest.len() {
        let k = rest[i];
        match (k.kind, Particle::of(r.text(k))) {
            (Tok::Purpose, _) => purpose = Some(match r.purpose(k) {
                Some(p) => p,
                None => return,
            }),
            (Tok::Code, _) => code = Some(j.code(r.text(k))),
            (Tok::Word, Some(Particle::Of)) => {
                let Some(asset) = r.of(rest, i) else { return };
                of = Some(asset);
                i += 1;
            }
            (Tok::Word, Some(Particle::Due)) => {
                due = due_day(r, day, rest, i);
                if due.is_none() {
                    return;
                }
                i += 1;
            }
            (Tok::Text, _) => {}
            _ => {
                let word = r.text(k).to_owned();
                let d = Diagnostic::error(Code::Syntax, format!("`{word}` is not read in a claim")).at(r.file, k.span, "not read").help("a claim may say `#purpose`, `of ASSET`, `^code`, `due DAY` or `due 30d`, and `\"what it is for\"`");
                return r.error(d);
            }
        }
        i += 1;
    }
    let doc = r.doc;
    for (_, child) in doc.children(index) {
        let c = doc.tokens(child);
        let Some(a) = r.amount(c, child) else { continue };
        let Some(value) = a.value else { continue };
        let tail = &c[a.used..];
        let purpose = tail.iter().find(|k| k.kind == Tok::Purpose).and_then(|k| r.purpose(*k));
        let of = match tail.iter().position(|k| k.kind == Tok::Word && r.is(*k, Particle::Of)) {
            Some(at) => match r.of(tail, at) {
                Some(asset) => Some(asset),
                None => continue,
            },
            None => None,
        };
        items.push(Portion { amount: value, unit: a.unit, purpose, of, at: r.at(child.span) });
    }
    if items.is_empty() {
        let d = Diagnostic::error(Code::Claim, "a claim says how much").at(r.file, line.span, "no amount").help("write it on the line, `ben owes me 1_050 USD`, or as items under it, `  3_200 USD #design`");
        return r.error(d);
    }
    for item in items {
        let purpose = item.purpose.or(purpose).unwrap_or(Purpose(0));
        j.claims.push(Claim { day, debtor, creditor, unit: item.unit, amount: item.amount, purpose, of: item.of.or(of), code, due, held: None, at: item.at, settled: Vec::new(), waived: None });
    }
}

/// The day the `due` at `t[i]` names, for a line dated `day`: a day (`due 04-01`), or a length after the line's own day
/// (`due 30d`).
fn due_day(r: &mut Reader<'_, '_>, day: Day, t: &[Token], i: usize) -> Option<Day> {
    let Some(&when) = t.get(i + 1) else {
        r.error(Diagnostic::error(Code::Syntax, "due when?").at(r.file, t[i].span, "`due 2025-03-08`, or `due 30d` after the claim"));
        return None;
    };
    let text = r.text(when).to_owned();
    match axiom_core::Span::parse(text.as_bytes()) {
        Some(span) if text.ends_with(['d', 'w', 'm', 'y']) => day.checked_add(span),
        _ => r.day(when),
    }
}

/// One amount of a claim: the line's own, or one of the lines under it (`  14_200 USD #improvement of house`).
struct Portion {
    amount: Qty,
    unit: Unit,
    purpose: Option<Purpose>,
    of: Option<Place>,
    at: At,
}

/// `^code settled [AMOUNT UNIT]`, `void`, `returned`, `waived`.
fn event(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, t: &[Token]) {
    let code = j.code(r.text(t[0]));
    let at = r.at(line.span);
    let written = t.get(1).map(|k| r.text(*k).to_owned()).unwrap_or_default();
    let verb = match Verb::of(&written) {
        Some(Verb::Settled) => Outcome::Settled,
        Some(Verb::Void) => Outcome::Void,
        Some(Verb::Returned) => Outcome::Returned,
        Some(Verb::Waived) => {
            j.waivers.push(Waiver { code, day, at });
            return;
        }
        Some(Verb::Now) => {
            let name = j.codes[code as usize].clone();
            let d = Diagnostic::error(Code::Syntax, format!("`^{name}` names no contract, and only a contract is amended")).at(r.file, t[0].span, "a code, which names what a line carries");
            let named: Vec<String> = r.facts.contracts.iter().filter(|(_, c)| c.name.contains(&name)).map(|(_, c)| c.name.clone()).collect();
            let d = match named.as_slice() {
                [only] => d.fix(format!("did you mean the contract `{only}`?"), vec![Edit { file: r.file, span: t[0].span, text: only.clone() }]),
                _ => d.help(format!("a contract is amended by its name: `{day} CONTRACT now until 06-30`")),
            };
            return r.error(d);
        }
        _ => {
            let name = j.codes[code as usize].clone();
            let mut d = Diagnostic::error(Code::Syntax, format!("`^{name} {written}`: a code is `settled`, `void`, `returned` or `waived`")).at(r.file, line.span, "what became of it?");
            if let Some(&k) = t.get(1) {
                for n in nearest(&written, [Verb::Settled, Verb::Void, Verb::Returned, Verb::Waived].map(Verb::word)) {
                    d = d.fix(format!("did you mean `{n}`?"), vec![Edit { file: r.file, span: k.span, text: n.to_owned() }]);
                }
            }
            return r.error(d);
        }
    };
    let amount = if t.len() > 2 { r.amount(&t[2..], line).and_then(|a| a.value) } else { None };
    let event_line = r.line(Line { code: Some(code), ..Line::new(r.at(line.span)) });
    j.events.push(Event { day, code, verb, amount, line: event_line, at });
}

/// `UNIT split N for M`: from `day`, N units where there were M. Every lot of it, wherever held, grows by the ratio.
fn split(r: &mut Reader<'_, '_>, j: &mut Journal, line: &Syntax, day: Day, unit: Unit, t: &[Token]) {
    let name = r.text(t[0]).to_owned();
    let usage = format!("`{day} {name} split 2 for 1`: two units where there was one");
    let [_, _, new, word, old] = t else {
        let d = Diagnostic::error(Code::Split, format!("`{name}` splits how?")).at(r.file, line.span, "a split is `N for M`").help(usage);
        return r.error(d);
    };
    let whole = |r: &Reader<'_, '_>, k: &Token| r.text(*k).parse::<i64>().ok().filter(|n| *n > 0);
    let (Some(new), Some(old), "for") = (whole(r, new), whole(r, old), r.text(*word)) else {
        let d = Diagnostic::error(Code::Split, format!("`{}` is not a split", r.doc.text(Span { start: t[2].span.start, end: t[4].span.end }))).at(r.file, line.span, "two whole numbers around `for`").help(usage);
        return r.error(d);
    };
    if !r.facts.holds_lots(unit) {
        let d = Diagnostic::error(Code::Split, format!("`{name}` is not held as lots, and only lots split")).at(r.file, t[0].span, "the base currency and the currencies are spent at their face");
        return r.error(d);
    }
    let ratio = Ratio::new(new, old).expect("a whole number of units is more than none");
    let at = r.at(line.span);
    let line = r.line(Line::new(at));
    j.splits.push(Split { day, unit, ratio, line, at });
}

/// The span the tokens cover.
fn span_of(tokens: &[Token]) -> Span {
    Span { start: tokens[0].span.start, end: tokens[tokens.len() - 1].span.end }
}

/// `all VXUS`: every unit of a commodity a place holds. How many is the place's to say, so the amount has no value.
fn every(r: &mut Reader<'_, '_>, t: &[Token]) -> Option<Amount> {
    let Some(&word) = t.get(1).filter(|k| k.kind == Tok::Word) else {
        let d = Diagnostic::error(Code::All, "all of what?").at(r.file, t[0].span, "a commodity goes after this").help("`fidelity all VXUS -> schwab` moves every lot of VXUS");
        r.error(d);
        return None;
    };
    let name = r.text(word).to_owned();
    let Some(unit) = r.facts.unit(&name) else {
        let d = unknown(r.facts, Noun::Commodity, &name, r.at(word.span), r.facts.units.iter().map(|u| u.name.as_str()));
        r.error(d);
        return None;
    };
    Some(Amount { value: None, unit, maybe: false, used: 2 })
}

/// A dated line as it has been read so far: where it is in its document, its day, the days it covers, and its tokens
/// after the date.
struct Dated<'l> {
    index: u32,
    line: &'l Syntax,
    day: Day,
    covers: Option<(Day, Day)>,
    tokens: &'l [Token],
}

/// `SUBJECT [AMOUNT] -> OBJECT [AMOUNT] [@ PRICE UNIT] [basis AMOUNT UNIT] [#purpose] [^code] ["what"] [for ENTITY | for
/// PERIOD]`, and the legs under it. The subject may name the lots it gives (`fidelity[2024-09-05] 10 VTI`) and its
/// amount be `all VXUS`.
fn flow(r: &mut Reader<'_, '_>, j: &mut Journal, dated: Dated<'_>, arrow: usize) {
    let Dated { index, line, day, mut covers, tokens: t } = dated;
    let backwards = t[arrow].kind == Tok::From;
    let Some((subject, subject_len)) = r.holding(t) else { return };
    // `us-checking -> 420 USD`: a number right after the arrow, where a place goes (`?` is the unknown party).
    let headless = arrow == subject_len && t.get(arrow + 1).is_some_and(|k| k.kind == Tok::Number || r.text(*k) == "(");
    let (object, object_len) = if headless {
        (Holding { lots: None, ..subject.clone() }, 0)
    } else {
        if t.get(arrow + 1).is_none() {
            let d = Diagnostic::error(Code::Syntax, "an arrow points at nothing").at(r.file, t[arrow].span, "to where?").help("a flow is `FROM -> TO AMOUNT UNIT`");
            return r.error(d);
        }
        let Some(found) = r.holding(&t[arrow + 1..]) else { return };
        found
    };
    // The amount by the subject (what it gives), or by the object (what it gets).
    let by_subject = !headless && arrow > subject_len;
    let amount_at = if headless { arrow + 1 } else if by_subject { subject_len } else { arrow + 1 + object_len };
    let all = by_subject && r.is(t[amount_at], Particle::All);
    let Some(a) = (if all { every(r, &t[amount_at..]) } else { r.amount(&t[amount_at..], line) }) else { return };
    if by_subject && arrow != subject_len + a.used {
        let d = Diagnostic::error(Code::Syntax, "the arrow comes right after the subject's amount").at(r.file, line.span, "read as `SUBJECT AMOUNT -> OBJECT`");
        return r.error(d);
    }
    let mut tail = &t[if by_subject { arrow + 1 + object_len } else { amount_at + a.used }..];
    // A second amount, by the object: the flow states both sides of a trade, `checking 1_000 USD -> brokerage 4 VTI`.
    let mut other = None;
    if by_subject && !all && r.starts_amount(tail) {
        let Some(b) = r.amount(tail, line) else { return };
        other = Some((b, span_of(&tail[..b.used])));
        tail = &tail[b.used..];
    }
    let (source, target) = if backwards { (object, subject) } else { (subject, object) };
    let (mut from, to) = (source.place, target.place);
    // An envelope is paid from where its money sits, and the money is its; money from a grant stays the grant's.
    let mut tie = Place::NONE;
    if let Some(via) = r.facts.places[from.0 as usize].via {
        (tie, from) = (from, via);
    } else if !r.facts.owned(from) && r.facts.restricted(from) {
        tie = from;
    }
    let (mut purpose, mut code, mut quote, mut of, mut basis) = (None, None, None, None, None);
    let mut waived = false;
    let mut due = None;
    let mut i = 0;
    while i < tail.len() {
        let k = tail[i];
        match (k.kind, Particle::of(r.text(k))) {
            (Tok::Purpose, _) => match r.purpose(k) {
                Some(p) => purpose = Some(p),
                None => return,
            },
            (Tok::Code, _) => code = Some(j.code(r.text(k))),
            (Tok::Word, Some(Particle::Of)) => {
                let Some(asset) = r.of(tail, i) else { return };
                of = Some(asset);
                i += 1;
            }
            (Tok::Word, Some(Particle::Due)) => {
                let Some(when) = due_day(r, day, tail, i) else { return };
                due = Some((when, k.span));
                i += 1;
            }
            (Tok::Mark, _) if r.text(k) == "@" => {
                let Some((per, unit)) = r.price(&tail[i + 1..], line) else { return };
                quote = Some(Quote { per, unit, at: tail[i + 1].span });
                i += 2;
            }
            (Tok::Word, Some(Particle::Basis)) => {
                let Some(b) = r.amount(&tail[i + 1..], line) else { return };
                let Some(value) = b.value else {
                    let d = Diagnostic::error(Code::Basis, "a basis is what the units cost").at(r.file, k.span, "a `basis` that is `?`").help("`basis 14_115.91 USD`: what the units that arrive are counted as having cost");
                    return r.error(d);
                };
                basis = Some((value, b.unit, k.span));
                i += b.used;
            }
            (Tok::Word, Some(Particle::For)) if tail.get(i + 1).is_some_and(|k| matches!(k.kind, Tok::Number | Tok::Date)) => {
                // `for 2026`, `for 2026-03`, `for 2026-01-01..2026-06-30`: the days it pays for.
                let Some(days) = r.period(tail[i + 1]) else { return };
                covers = Some(days);
                i += 1;
            }
            (Tok::Word, Some(Particle::For)) => {
                let Some(entity) = tail.get(i + 1).and_then(|k| r.place(*k)) else { return };
                tie = entity;
                i += 1;
            }
            (Tok::Mark, _) if r.text(k) == "/" => i += 1, // `/ payee`: who it was really for, when the place is a go-between
            (Tok::Mark, _) if r.text(k) == "!" => waived = true,
            (Tok::Text, _) => {}
            _ => {
                let word = r.text(k).to_owned();
                let d = Diagnostic::error(Code::Syntax, format!("`{word}` is not read here")).at(r.file, k.span, "after a flow's amount").help("what may follow: `@ PRICE UNIT`, `basis AMOUNT UNIT`, `#purpose`, `^code`, `\"what it was\"`, `of ASSET`, `for ENTITY`, `for 2026`, `due DAY` for money lent, and `!` to waive a law it would break");
                return r.error(d);
            }
        }
        i += 1;
    }
    if let Some(v) = a.value
        && v.0 < 0
    {
        // A negative flow is the other way round: say so with the arrow, where it can be read.
        let number = t[amount_at + a.maybe as usize];
        let turned = if backwards { "->" } else { "<-" };
        let d = Diagnostic::error(Code::Amount, "a flow moves a positive amount; the arrow says which way").at(r.file, number.span, "negative").fix(
            format!("turn the arrow: `{turned}`"),
            vec![Edit { file: r.file, span: t[arrow].span, text: turned.into() }, Edit { file: r.file, span: Span { start: number.span.start, end: number.span.start + 1 }, text: String::new() }],
        );
        return r.error(d);
    }
    if let Some((b, span)) = other
        && b.value.is_some_and(|v| v.0 < 0)
    {
        return r.error(Diagnostic::error(Code::Amount, "a flow moves a positive amount; the arrow says which way").at(r.file, span, "negative"));
    }
    // Which side of a two-sided flow is the cash: the commodity of the price, else the base currency.
    let cash_unit = quote.map_or(r.facts.base, |q| q.unit);
    let own_span = span_of(&t[amount_at..amount_at + a.used]);
    let (maybe, a, paid, units_at_subject) = match other {
        None => (a.maybe, a, None, by_subject),
        Some((b, b_span)) => match (a.unit == cash_unit, b.unit == cash_unit) {
            (true, false) => (a.maybe, b, a.value.map(|amount| Paid { amount, unit: a.unit, at: own_span }), false),
            (false, true) => (a.maybe, a, b.value.map(|amount| Paid { amount, unit: b.unit, at: b_span }), true),
            _ => {
                let name = r.facts.unit_name(cash_unit).to_owned();
                let d = Diagnostic::error(Code::Price, "a trade states its cash on one side and its units on the other").at(r.file, line.span, format!("both sides, or neither, are {name}"))
                    .help(format!("the cash is {name}: `checking 1_000 {name} -> brokerage 4 VTI`"));
                return r.error(d);
            }
        },
    };
    let said = purpose.is_some();
    let purpose = purpose.unwrap_or_else(|| if headless { Purpose(0) } else { r.facts.inferred_purpose(from, to) });
    let modality = if maybe { Modality::Maybe } else { Modality::Actual };
    if !headless && !r.facts.owned(from) && !r.facts.owned(to) {
        let (x, y) = (r.facts.place_name(from).to_owned(), r.facts.place_name(to).to_owned());
        let d = Diagnostic::error(Code::Outside, format!("neither `{x}` nor `{y}` is the owner's")).at(r.file, line.span, "a flow between two others")
            .note_that("the books follow what moves to and from the owner's places; what parties do between themselves is not in them")
            .help("name the account it was paid from or into: `checking -> PARTY …`");
        return r.error(d);
    }
    let cash = match (quote, paid) {
        (Some(q), Some(p)) => Some(Cash::Both(p, q)),
        (Some(q), None) => Some(Cash::Quoted(q)),
        (None, Some(p)) => Some(Cash::Stated(p)),
        (None, None) => None,
    };
    let trade = cash.map(|cash| {
        let side = if headless {
            Side::Swap
        } else if !r.facts.owned(from) && r.facts.owned(to) && a.unit != cash_unit {
            Side::InKind
        } else if units_at_subject != backwards {
            Side::Sell
        } else {
            Side::Buy
        };
        Trade { cash, side, basis: basis.map(|(amount, unit, _)| (amount, unit)) }
    });
    if trade.is_some_and(|t| t.side == Side::Swap) && !r.facts.holds_lots(a.unit) {
        let name = r.facts.unit_name(a.unit).to_owned();
        let d = Diagnostic::error(Code::NotYet, format!("an exchange of {name} within a place is not read by this version of Axiom")).at(r.file, line.span, "not read")
            .note_that("rather than leave it out of the books in silence, the check fails here: what it says is in none of the figures")
            .help(format!("write it as two flows: the {name} out of the place, and what it bought into it"));
        return r.error(d);
    }
    let doc = r.doc;
    let children: Vec<&Syntax> = doc.children(index).map(|(_, l)| l).collect();
    if headless && children.is_empty() && trade.is_none() {
        let d = Diagnostic::error(Code::Syntax, "this flow goes nowhere").at(r.file, line.span, "an arrow, then an amount, and no place")
            .help("name where it goes, `checking -> landlord 420 USD`, carve it into legs under the line: `  -> student-loan 302.52 USD`, or exchange it where it is: `coinbase -> 0.15 BTC @ 46.37788167 ETH`");
        return r.error(d);
    }
    if headless && !children.is_empty() && let Some(q) = quote {
        let d = Diagnostic::error(Code::Price, "a flow with legs has no price").at(r.file, q.at, "a price here").help("an exchange within a place has no legs: `coinbase -> 0.15 BTC @ 46.37788167 ETH`");
        return r.error(d);
    }
    if let Some((_, _, word)) = basis
        && !matches!(trade.map(|t| t.side), Some(Side::Buy | Side::InKind))
    {
        let d = Diagnostic::error(Code::Basis, "a basis is what arriving units cost, and nothing arrives here").at(r.file, word, "this `basis`").help("write it on the line that buys or receives the units: `checking -> fidelity 4 VTI @ 285.70 USD basis 1_200.00 USD`");
        return r.error(d);
    }
    if all && (trade.is_some() || !children.is_empty() || !r.facts.holds_lots(a.unit) || !r.facts.owned(from) || !r.facts.owned(to)) {
        let d = Diagnostic::error(Code::All, "`all` moves every lot of a commodity from one of your places to another").at(r.file, line.span, "this line").help("`fidelity all VXUS -> schwab`: no price, no legs, and a commodity held as lots");
        return r.error(d);
    }
    let leaves = match trade.map(|t| t.side) {
        Some(Side::Sell | Side::Swap) => true,
        Some(_) => false,
        None => r.facts.holds_lots(a.unit) && r.facts.owned(from),
    };
    for (held, takes) in [(&source, leaves), (&target, false)] {
        if held.lots.is_some() && !takes {
            let name = r.facts.place_name(held.place).to_owned();
            let d = Diagnostic::error(Code::Lot, format!("`{name}` names lots, and this flow takes none from it")).at(held.at.file, held.at.span, "lots are named on the place units leave")
                .help(format!("name lots on a sale, a payment or a move of units out of a place: `{name}[2024-09-05] 5 VTI -> checking @ 300 USD`"));
            return r.error(d);
        }
    }
    // A part that comes off the whole goes back where the whole came from: a sale's costs to the buyer's side, a
    // discount back to the account that paid. Only a flow with a party has one.
    let back = (!headless && !(r.facts.owned(from) && r.facts.owned(to))).then_some(from);
    let Some(legs) = r.legs(Some(j), &children, a.unit, back, Shared { code, covers }) else { return };
    let size = if all { Size::All } else { a.value.map_or(Size::Hole, Size::Known) };
    if size == Size::Hole && !legs.is_empty() {
        return r.error(Diagnostic::error(Code::Amount, "a flow with legs says its whole").at(r.file, line.span, "`?` here").help("the legs are parts of a known whole; leave the one that is not known as `...`"));
    }
    let flow_line = r.line(Line { code, covers, said_purpose: said, of, waived, ..Line::new(r.at(line.span)) });
    let flow = FlowLine { day, line: flow_line, from, from_at: source.at, lots: source.lots, to, tie, amount: size, unit: a.unit, modality, purpose, trade, legs, headless };
    if let Some((when, word)) = due {
        let Some(claim) = lent(r, &flow, code, of, when, word, r.at(line.span)) else { return };
        j.claims.push(claim);
    }
    j.flows.push(flow);
}

/// What money lent owes the lender: the flow `f` with a `due` day is also a claim, the party owing the owner if the owner
/// paid it, and the owner owing the party if it was paid in. Only a plain flow between the owner and a party lends.
fn lent(r: &mut Reader<'_, '_>, f: &FlowLine, code: Option<u32>, of: Option<Place>, due: Day, word: Span, at: At) -> Option<Claim> {
    let plain = f.trade.is_none() && f.legs.is_empty() && !f.headless;
    let why = match f.amount {
        _ if f.modality != Modality::Actual => "a pending flow has not lent anything yet",
        _ if r.facts.owned(f.from) == r.facts.owned(f.to) => "money lent goes between the owner and a party",
        Size::Known(amount) if plain => {
            let (debtor, creditor) = if r.facts.owned(f.from) { (f.to, ME) } else { (ME, f.from) };
            return Some(Claim { day: f.day, debtor, creditor, unit: f.unit, amount, purpose: f.purpose, of, code, due: Some(due), held: None, at, settled: Vec::new(), waived: None });
        }
        _ => "only a plain flow, with its amount, is lent",
    };
    let d = Diagnostic::error(Code::Claim, "a `due` day is for money lent").at(r.file, word, why).help("the owner lends by paying a party: `12 checking -> jo 600 USD due 04-01` is a flow, and a claim that jo owes it back");
    r.error(d);
    None
}
