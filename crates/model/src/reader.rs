//! Reading the parts a line is made of, against the book's facts: days, amounts, prices, names, legs. Every
//! part read wrong is said here, once, with what was meant when that is evident.

use axiom_core::{Day, Id, Qty, Ratio};
use axiom_engine::{Place, Purpose, Unit};
use axiom_syntax::{Code, Diagnostic, Document, Edit, Kind as Tok, Line as Syntax, Span, Token, Vocabulary, nearest};

use crate::declare::{Noun, unknown};
use crate::journal::{Journal, Leg};
use crate::{At, Facts, Holding, Line, Lines, Named, Particle};

/// The month a file's short days belong to, from its path: `journal/2026/03.ax`.
pub fn month_of(path: &str) -> Option<(i32, u32)> {
    match context_of(path) {
        Context { year: Some(y), month: Some(m) } => Some((y, m)),
        _ => None,
    }
}

/// `2025-11-03..2026-11-02` as the two days it is written between, split at the first `..`. A line is asked for every
/// day it begins with, and nearly none is a range, so this looks for the two dots in the bytes and sets up no search.
pub(crate) fn days_between(text: &str) -> Option<(&str, &str)> {
    let at = text.as_bytes().windows(2).position(|pair| pair == b"..")?;
    Some((&text[..at], &text[at + 2..]))
}

/// The year, and month, short days are of: from a file's path, or a heading line (`2026-03`).
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Context {
    pub year: Option<i32>,
    pub month: Option<u32>,
}

pub(crate) fn context_of(path: &str) -> Context {
    let path = path.trim_end_matches(".ax");
    let mut parts = path.rsplit('/');
    let (last, before) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    let digits = |s: &str, n: usize| s.len() == n && s.bytes().all(|b| b.is_ascii_digit());
    match (digits(before, 4), digits(last, 2), digits(last, 4)) {
        (true, true, _) => Context { year: before.parse().ok(), month: last.parse().ok() },
        (_, _, true) => Context { year: last.parse().ok(), month: None },
        _ => Context::default(),
    }
}

/// `120.40 USD`, `(80 USD)`, `? USD`, `empty`.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Amount {
    /// None: `?`, an amount the statements around it will say.
    pub value: Option<Qty>,
    pub unit: Unit,
    /// `( … )`: written and not yet cashed.
    pub maybe: bool,
    /// How many tokens it took.
    pub used: usize,
}

/// What a flow's legs are of the flow unless they say otherwise: its `^code`, and the days it pays for.
#[derive(Clone, Copy, Default, Debug)]
pub(crate) struct Shared {
    pub code: Option<u32>,
    pub covers: Option<(Day, Day)>,
}

/// What a leg says of itself after its amount, each word its own: the flow's `^code` and days stand where it says none.
struct LegWords {
    purpose: Option<Purpose>,
    of: Option<Place>,
    tie: Option<Place>,
    code: Option<u32>,
    covers: Option<(Day, Day)>,
}

/// The reading of one file: its lines against the facts, into the table of written lines, saying what is wrong to the
/// diagnostics it is handed.
pub(crate) struct Reader<'a, 'd> {
    pub facts: &'a Facts,
    pub lines: &'a mut Lines,
    pub found: &'a mut Vec<Diagnostic>,
    pub file: u32,
    pub doc: &'a Document<'d>,
    pub context: Context,
}

impl<'d> Reader<'_, 'd> {
    pub fn at(&self, span: Span) -> At {
        At { file: self.file, span }
    }

    /// The text a token is, lent by the document and not by the reader: it outlives the reader's own borrows, so a line is
    /// read, and its errors said, with no word copied out of it.
    pub fn text(&self, token: Token) -> &'d str {
        self.doc.text(token.span)
    }

    /// Whether a token is the word `particle`.
    pub fn is(&self, token: Token, particle: Particle) -> bool {
        self.text(token) == particle.word()
    }

    pub fn error(&mut self, d: Diagnostic) {
        self.found.push(d);
    }

    /// A new written line, for the rows it will make.
    pub fn line(&mut self, line: Line) -> Id<Line> {
        self.lines.add(line)
    }

    pub fn day(&mut self, token: Token) -> Option<Day> {
        let text = self.doc.text(token.span);
        self.day_text(text, token.span)
    }

    /// A day in full (`2026-03-15`), as a month and day of the context's year (`03-15`), or a day of its month (`15`).
    pub fn day_text(&mut self, text: &str, span: Span) -> Option<Day> {
        let fail = |r: &mut Self, why: String| -> Option<Day> {
            r.error(Diagnostic::error(Code::Date, why).at(r.file, span, "this day"));
            None
        };
        let (year, month, day) = match text.len() {
            10 => (text[..4].parse().ok(), text[5..7].parse().ok(), text[8..].parse().ok()),
            _ => match text.split_once('-') {
                Some((m, d)) => (self.context.year, m.parse().ok(), d.parse().ok()),
                None => (self.context.year, self.context.month, text.parse().ok()),
            },
        };
        match (year, month, day) {
            (Some(y), Some(m), Some(d)) if (1..=12).contains(&m) => Day::from_ymd(y, m, d).or_else(|| {
                let last = axiom_core::day::days_in_month(y, m);
                fail(self, format!("`{text}` is not a day: {y}-{m:02} has {last}"))
            }),
            (Some(_), Some(m), Some(_)) => fail(self, format!("`{text}` is not a day: there is no month {m}")),
            _ => {
                let d = Diagnostic::error(Code::Date, format!("`{text}` is a day of which month?"))
                    .at(self.file, span, "a short day needs a month around it")
                    .help("put the line in a file named for its month (`journal/2026/03.ax`), under a heading line `2026-03`, or write the whole date `2026-03-15`");
                self.error(d);
                None
            }
        }
    }

    /// `2026` (the year), `2026-03` (the month), or `2026-01-01..2026-06-30`: the days something pays for.
    pub fn period(&mut self, k: Token) -> Option<(Day, Day)> {
        let text = self.text(k);
        if let Some((a, b)) = days_between(text) {
            return Some((self.day_text(a, k.span)?, self.day_text(b, k.span)?));
        }
        let year: Option<i32> = text.get(..4).and_then(|y| y.parse().ok());
        let month: Option<u32> = text.get(5..7).and_then(|m| m.parse().ok());
        match (text.len(), year, month) {
            (4, Some(y), _) => Some((Day::from_ymd(y, 1, 1)?, Day::from_ymd(y, 12, 31)?)),
            (7, Some(y), Some(m)) if (1..=12).contains(&m) => {
                let first = Day::from_ymd(y, m, 1)?;
                Some((first, first.month_end()))
            }
            _ => {
                let d = Diagnostic::error(Code::Date, format!("`for {text}`: for which days?")).at(self.file, k.span, "not a year, a month or a range of days").help("`for 2026`, `for 2026-03`, or `for 2026-01-01..2026-06-30`");
                self.error(d);
                None
            }
        }
    }

    /// A place by name; a commodity's name stands for its issuer, and a path (`fidelity/brokerage`) for the place held at
    /// the one before it.
    pub fn place(&mut self, token: Token) -> Option<Place> {
        let doc = self.doc;
        let name = doc.text(token.span);
        if name.contains('/') { self.path(token.span, name) } else { self.named(name, token.span) }
    }

    /// One name: a place, or the issuer of a commodity.
    fn named(&mut self, name: &str, span: Span) -> Option<Place> {
        if let Some(place) = self.facts.place(name) {
            return Some(place);
        }
        if let Some(unit) = self.facts.unit(name) {
            return Some(self.facts.issuer(unit));
        }
        let mut d = unknown(self.facts, Noun::Place, name, self.at(span), self.facts.place_names());
        if self.facts.contract(name).is_some() {
            d = d.note_that(format!("`{name}` is a contract: a line keeping it is `DAY {name}`, with nothing after but its amount"));
        }
        self.error(d);
        None
    }

    /// `fidelity/brokerage`, written at `span`: the place `brokerage`, held at `fidelity`. Each part after the first is
    /// held at the part before it, so a path of any depth names one place.
    fn path(&mut self, span: Span, text: &str) -> Option<Place> {
        let (mut held, mut at) = (None, span.start);
        for part in text.split('/') {
            let part_span = Span { start: at, end: at + part.len() as u32 };
            held = Some(match held {
                None => self.named(part, part_span)?,
                Some(holder) => self.holds(holder, part, Span { start: span.start, end: part_span.end })?,
            });
            at = part_span.end + 1;
        }
        held
    }

    /// The place `holder` holds that is called `name`, the last part of the path `written` so far; said, with what it does
    /// hold, if there is none.
    fn holds(&mut self, holder: Place, name: &str, written: Span) -> Option<Place> {
        let found = self.facts.place(name).filter(|&p| self.facts.places[p.0 as usize].at == Some(holder));
        if found.is_none() {
            let d = not_held(self.facts, self.file, holder, name, written);
            self.error(d);
        }
        found
    }

    /// A place as a line takes from it, with the lots it names: `fidelity`, or `fidelity[2024-09-05, 2024-10-05]`. Says
    /// how many tokens it took.
    pub fn holding(&mut self, t: &[Token]) -> Option<(Holding, usize)> {
        let name = *t.first()?;
        let place = self.place(name)?;
        let at = self.at(name.span);
        let held = |lots| Holding { place, at, lots };
        if t.get(1).is_none_or(|k| self.text(*k) != "[") {
            return Some((held(None), 1));
        }
        let Some(close) = t.iter().position(|k| self.text(*k) == "]") else {
            let d = Diagnostic::error(Code::Syntax, "the `[` of a lot is never closed").at(self.file, t[1].span, "opened here").help("name the days the lots were bought, in brackets: `fidelity[2024-09-05, 2024-10-05]`");
            self.error(d);
            return None;
        };
        let days = &t[2..close];
        let mut lots = Vec::new();
        let days: Vec<Token> = days.iter().filter(|k| self.text(**k) != ",").copied().collect();
        for k in &days {
            lots.push(Named { day: self.day(*k)?, at: self.at(k.span) });
        }
        if lots.is_empty() {
            let name = self.text(name).to_owned();
            let d = Diagnostic::error(Code::Syntax, "which lots?").at(self.file, t[1].span, "no day inside").help(format!("`{name}[2024-09-05]` takes the lot bought that day; without the brackets the place's policy chooses"));
            self.error(d);
            return None;
        }
        Some((held(Some(lots)), close + 1))
    }

    /// The asset a name stands for. `why` says what the line needs an asset for, when the name is a place that is not one.
    pub fn asset(&mut self, token: Token, why: &str) -> Option<Place> {
        let name = self.text(token).to_owned();
        let place = self.facts.place(&name);
        if place.is_some_and(|p| self.facts.is_asset(p)) {
            return place;
        }
        let known = self.facts.asset_names();
        let d = match place {
            None => unknown(self.facts, Noun::Asset, &name, self.at(token.span), known),
            Some(_) => {
                let mut d = Diagnostic::error(Code::Asset, format!("`{name}` is not an asset")).at(self.file, token.span, "not declared with `asset`").note_that(why);
                for near in nearest(&name, known.iter().copied()) {
                    d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: self.file, span: token.span, text: near.to_owned() }]);
                }
                if known.is_empty() {
                    d.help(format!("an asset is declared with its kind: `asset {name} : home`"))
                } else {
                    d.help(format!("the assets here are {}", known.iter().map(|k| format!("`{k}`")).collect::<Vec<_>>().join(", ")))
                }
            }
        };
        self.error(d);
        None
    }

    /// The asset after the `of` at `t[of]`: `#repair of house`.
    pub fn of(&mut self, t: &[Token], of: usize) -> Option<Place> {
        let Some(&name) = t.get(of + 1) else {
            let example = self.facts.asset_names().first().map_or("house".to_owned(), |a| (*a).to_owned());
            let d = Diagnostic::error(Code::Asset, "`of` what?").at(self.file, t[of].span, "an asset goes after this").help(format!("`of` names the asset a flow is about: `#repair of {example}`"));
            self.error(d);
            return None;
        };
        self.asset(name, "`of` names the asset a flow is about, one declared `asset NAME : KIND`")
    }

    pub fn purpose(&mut self, token: Token) -> Option<Purpose> {
        let name = self.text(token).trim_start_matches('#');
        let found = self.facts.purpose(name);
        if found.is_none() {
            let name = name.to_owned();
            let d = unknown(self.facts, Noun::Purpose, &name, self.at(token.span), self.facts.purpose_ids.keys().map(String::as_str));
            self.error(d);
        }
        found
    }

    /// Whether nothing but a description is left in `t`, what follows the end of `what`; said, at the first token that is
    /// not one, with the `form` the line is written in.
    pub fn ends(&mut self, what: &str, t: &[Token], form: &str) -> bool {
        let Some(&k) = t.iter().find(|k| k.kind != Tok::Text) else { return true };
        let word = self.text(k).to_owned();
        self.error(Diagnostic::error(Code::Syntax, format!("`{word}` is not read after {what}")).at(self.file, k.span, "not read").help(format!("`{form}`")));
        false
    }

    /// Whether the tokens start an amount: a number, `?`, `(`, or `empty`.
    pub fn starts_amount(&self, t: &[Token]) -> bool {
        t.first().is_some_and(|k| k.kind == Tok::Number || matches!(self.text(*k), "(" | "?") || self.is(*k, Particle::Empty))
    }

    pub fn amount(&mut self, t: &[Token], line: &Syntax) -> Option<Amount> {
        let paren = t.first().is_some_and(|k| self.text(*k) == "(");
        let at = paren as usize;
        if !paren && t.first().is_some_and(|k| self.is(*k, Particle::Empty)) {
            return Some(Amount { value: Some(Qty::ZERO), unit: self.facts.base, maybe: false, used: 1 });
        }
        if let Some(d) = self.misplaced_commodity(&t[at..]) {
            self.error(d);
            return None;
        }
        let (Some(&number), Some(&unit)) = (t.get(at), t.get(at + 1)) else {
            let d = self.missing_amount(&t[at..], line);
            self.error(d);
            return None;
        };
        let number_text = self.text(number);
        if number.kind != Tok::Number && number_text != "?" {
            let d = Diagnostic::error(Code::Amount, format!("`{number_text}` is not an amount")).at(self.file, number.span, "expected a number here").help("an amount is a number and then its commodity: `84.20 USD`");
            self.error(d);
            return None;
        }
        let unit_text = self.text(unit);
        if let Some(d) = self.comma_in(number, unit_text) {
            self.error(d);
            return None;
        }
        let Some(u) = self.facts.unit(unit_text) else {
            let d = unknown(self.facts, Noun::Commodity, unit_text, self.at(unit.span), self.facts.units.iter().map(|u| u.name.as_str()));
            self.error(d);
            return None;
        };
        if paren && t.get(at + 2).is_none_or(|k| self.text(*k) != ")") {
            let close = Edit { file: self.file, span: Span { start: unit.span.end, end: unit.span.end }, text: ")".into() };
            self.error(Diagnostic::error(Code::Syntax, "the `(` of a maybe-amount is never closed").at(self.file, t[0].span, "opened here").fix("close it after the commodity", vec![close]));
            return None;
        }
        let used = at + 2 + paren as usize;
        if number_text == "?" {
            return Some(Amount { value: None, unit: u, maybe: paren, used });
        }
        match Qty::parse(number_text, self.facts.scale(u)) {
            Ok(q) => Some(Amount { value: Some(q), unit: u, maybe: paren, used }),
            Err(e) => {
                let mut d = Diagnostic::error(Code::Amount, format!("`{number_text} {unit_text}` {e}")).at(self.file, number.span, "this amount");
                if let axiom_core::AmountError::FinerThanQuantum { scale } = e {
                    d = self.with_roundings(d.note_that(format!("{unit_text} counts {scale} decimal places")), number, scale, unit_text);
                }
                self.error(d);
                None
            }
        }
    }

    /// Whether the commodity `unit`, written at `k`, is a measure; said, with the measures there are, if not. `why`
    /// finishes the sentence "`USD` is not a measure, and …".
    pub fn measure(&mut self, k: Token, unit: Unit, why: &str) -> bool {
        if self.facts.is_measure(unit) {
            return true;
        }
        let name = self.text(k).to_owned();
        let measures = self.facts.measure_names();
        let mut d = Diagnostic::error(Code::Measure, format!("`{name}` is not a measure, and {why}")).at(self.file, k.span, "a commodity that is held, not used");
        for near in nearest(&name, measures.iter().copied()) {
            d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file: self.file, span: k.span, text: near.to_owned() }]);
        }
        let d = if measures.is_empty() {
            d.help("declare one under the kind `measure`: `commodity MI : measure`")
        } else {
            d.help(format!("the measures here are {}", measures.iter().map(|m| format!("`{m}`")).collect::<Vec<_>>().join(", ")))
        };
        self.error(d);
        false
    }

    /// A price: `291.35 USD`, `1.180283 USD`; a rate, exact as written, not an amount of its quote.
    pub fn price(&mut self, t: &[Token], line: &Syntax) -> Option<(Ratio, Unit)> {
        let (Some(&number), Some(&unit)) = (t.first(), t.get(1)) else {
            let span = t.first().map_or(Span { start: line.span.end, end: line.span.end }, |k| k.span);
            self.error(Diagnostic::error(Code::Amount, "a price is missing here").at(self.file, span, "expected a price, like `291.35 USD`"));
            return None;
        };
        let unit_text = self.text(unit);
        if let Some(d) = self.comma_in(number, unit_text) {
            self.error(d);
            return None;
        }
        let Some(quote) = self.facts.unit(unit_text) else {
            let d = unknown(self.facts, Noun::Commodity, unit_text, self.at(unit.span), self.facts.units.iter().map(|u| u.name.as_str()));
            self.error(d);
            return None;
        };
        let text = self.text(number).replace('_', "");
        match Ratio::parse(&text).filter(|r| r.num > 0 && !text.contains('/') && !text.ends_with('%')) {
            Some(per) => Some((per, quote)),
            None => {
                let d = Diagnostic::error(Code::Amount, format!("`{text} {unit_text}` is not a price")).at(self.file, number.span, "expected a positive number").help("a price is what one unit is worth, written `291.35 USD`");
                self.error(d);
                None
            }
        }
    }

    /// A share of a whole, written as a percentage: `6%`. More than nothing, and at most all.
    pub fn share(&mut self, k: Token) -> Option<Ratio> {
        let text = self.text(k).replace('_', "");
        let found = Ratio::parse(&text).filter(|share| text.ends_with('%') && 0 < share.num && share.num <= share.den);
        if found.is_none() {
            let d = Diagnostic::error(Code::Amount, format!("`{text}` is not a share")).at(self.file, k.span, "more than nothing, and at most all").help("a share is a percentage of the whole: `6%`");
            self.error(d);
        }
        found
    }

    /// The legs under a flow or a term: `-> PLACE AMOUNT UNIT [#purpose]` carves a part on, `<- PLACE AMOUNT UNIT`
    /// gathers a part in. A part is an amount (`880 USD`) or a share of the whole (`6%`); in each set one leg may take the
    /// rest, written `...`, or written in another commodity (it arrives exchanged).
    ///
    /// Under a flow with a party, a part may also come off the whole (`- 26_968.75 USD #selling-cost of house`): a less-item,
    /// which goes from where the whole arrives back to `back`, where it came from, so the whole stays what it was (the
    /// price of a sale) and what is left is what the place nets.
    ///
    /// After its amount a leg says what a flow does, in the same words (`#purpose`, `of ASSET`, `^code`, `for ENTITY`, `for
    /// 2026`), and what it says is its own: where it says no `^code` or days it is of its flow's, `shared`. A `^code` is a
    /// name in the journal's table, so the legs of a contract's term, which are in no journal (`j` none), carry none.
    pub fn legs(&mut self, mut j: Option<&mut Journal>, children: &[&Syntax], unit: Unit, back: Option<Place>, shared: Shared) -> Option<Vec<Leg>> {
        let mut legs: Vec<Leg> = Vec::new();
        let mut ok = true;
        let doc = self.doc;
        for leg in children {
            let c = doc.tokens(leg);
            let gather = c[0].kind == Tok::From;
            let less = c[0].kind == Tok::Mark && self.text(c[0]) == "-";
            if !gather && !less && c[0].kind != Tok::To {
                let d = Diagnostic::error(Code::Syntax, "a leg is written `-> PLACE AMOUNT UNIT` or `-> PLACE 6%`, `<- PLACE AMOUNT UNIT` for a part paid in, or `- AMOUNT UNIT #purpose` for a part that comes off the whole").at(self.file, leg.span, "this line, under a flow");
                self.error(d);
                ok = false;
                continue;
            }
            let target = match (less, back) {
                (true, Some(party)) => party,
                (true, None) => {
                    let d = Diagnostic::error(Code::Syntax, "a part that comes off the whole goes back where the whole came from, and this flow has no party").at(self.file, c[0].span, "a less-item")
                        .help("a less-item is written under a flow with a party, `rental-bank <- buyer 431_500 USD #sale`; elsewhere, carve the part to where it went: `-> title-co 26_968.75 USD`");
                    self.error(d);
                    ok = false;
                    continue;
                }
                (false, _) => {
                    let Some(target) = c.get(1).and_then(|k| self.place(*k)) else {
                        ok = false;
                        continue;
                    };
                    target
                }
            };
            // What the leg takes begins after its place, or right after the `-` of a less-item.
            let first = if less { 1 } else { 2 };
            let rest = c.get(first).is_some_and(|k| matches!(self.text(*k), "..." | ".."));
            let (amount, share, exchange, used) = if rest {
                (None, None, None, 1)
            } else if c.get(first).is_some_and(|k| k.kind == Tok::Number && self.text(*k).ends_with('%')) {
                let Some(share) = self.share(c[first]) else {
                    ok = false;
                    continue;
                };
                (None, Some(share), None, 1)
            } else {
                let Some(a) = self.amount(&c[first..], leg) else {
                    ok = false;
                    continue;
                };
                let Some(value) = a.value else {
                    self.error(Diagnostic::error(Code::Amount, "a leg's amount is known").at(self.file, leg.span, "`?` here").help("let the leg take the rest with `...`"));
                    ok = false;
                    continue;
                };
                if a.unit == unit { (Some(value), None, None, a.used) } else { (None, None, Some((value, a.unit)), a.used) }
            };
            if less && amount.is_none() && share.is_none() {
                let d = Diagnostic::error(Code::Syntax, "a part that comes off the whole says how much, in the whole's commodity").at(self.file, leg.span, "this less-item")
                    .help("`- 26_968.75 USD #selling-cost`, or a share: `- 6% #commission`");
                self.error(d);
                ok = false;
                continue;
            }
            if amount.is_none()
                && share.is_none()
                && let Some(other) = legs.iter().find(|l| l.rest() && l.gather == gather)
            {
                let other_at = self.lines[other.line].at;
                let d = Diagnostic::error(Code::Split, "two legs take the rest").at(self.file, leg.span, if exchange.is_some() { "this one, in another commodity, takes the rest exchanged" } else { "this one" }).with(other_at.file, other_at.span, "and this one").help("give one of them an amount in the flow's own commodity");
                self.error(d);
                return None;
            }
            let Some(said) = self.leg_words(j.as_deref_mut(), &c[first + used..], shared) else {
                ok = false;
                continue;
            };
            let line = self.line(Line { code: said.code, covers: said.covers, said_purpose: said.purpose.is_some(), of: said.of, ..Line::new(self.at(leg.span)) });
            legs.push(Leg { target, purpose: said.purpose, tie: said.tie, amount, share, gather, exchange, line });
        }
        ok.then_some(legs)
    }

    /// The words after a leg's amount, `t`, read as a flow reads them; said, with what may follow, if one is not.
    fn leg_words(&mut self, mut j: Option<&mut Journal>, t: &[Token], shared: Shared) -> Option<LegWords> {
        let mut said = LegWords { purpose: None, of: None, tie: None, code: shared.code, covers: shared.covers };
        let mut i = 0;
        while i < t.len() {
            let k = t[i];
            match (k.kind, Particle::of(self.text(k))) {
                (Tok::Purpose, _) => said.purpose = Some(self.purpose(k)?),
                (Tok::Code, _) => match j.as_deref_mut() {
                    Some(j) => said.code = Some(j.code(self.text(k))),
                    None => {
                        let d = Diagnostic::error(Code::Syntax, "a contract's leg carries no `^code`").at(self.file, k.span, "not read")
                            .help("a code names a line of the journal: write it on the flow, or on a leg under an occurrence kept in the journal");
                        self.error(d);
                        return None;
                    }
                },
                (Tok::Word, Some(Particle::Of)) => {
                    said.of = Some(self.of(t, i)?);
                    i += 1;
                }
                (Tok::Word, Some(Particle::For)) if t.get(i + 1).is_some_and(|k| matches!(k.kind, Tok::Number | Tok::Date)) => {
                    said.covers = Some(self.period(t[i + 1])?);
                    i += 1;
                }
                (Tok::Word, Some(Particle::For)) => {
                    let Some(&who) = t.get(i + 1) else {
                        let d = Diagnostic::error(Code::Syntax, "`for` whom?").at(self.file, k.span, "an entity or a period goes after this")
                            .help("`for studio` ties the part to an entity, `for 2026` says the days it pays for");
                        self.error(d);
                        return None;
                    };
                    said.tie = Some(self.place(who)?);
                    i += 1;
                }
                (Tok::Text, _) => {}
                _ => {
                    let word = self.text(k).to_owned();
                    let d = Diagnostic::error(Code::Syntax, format!("`{word}` is not read after a leg's amount")).at(self.file, k.span, "not read")
                        .help("what may follow: `#purpose`, `of ASSET`, `^code`, `for ENTITY`, `for 2026`, and `\"what it was\"`");
                    self.error(d);
                    return None;
                }
            }
            i += 1;
        }
        Some(said)
    }
}

/// A place written as the path to it: `fidelity/brokerage`.
fn path_to(facts: &Facts, place: Place) -> String {
    match facts.places[place.0 as usize].at {
        Some(holder) => format!("{}/{}", path_to(facts, holder), facts.place_name(place)),
        None => facts.place_name(place).to_owned(),
    }
}

/// `name`, the last part of the path `written`, is not held at `holder`: where it is held if it is a place, else the
/// nearest of what `holder` does hold; and that list.
fn not_held(facts: &Facts, file: u32, holder: Place, name: &str, written: Span) -> Diagnostic {
    let part = Span { start: written.end - name.len() as u32, end: written.end };
    let holder_name = facts.place_name(holder);
    let held: Vec<&str> = (0..facts.places.len() as u32).map(Place).filter(|&p| facts.places[p.0 as usize].at == Some(holder)).map(|p| facts.place_name(p)).collect();
    let d = match facts.place(name) {
        Some(found) => {
            let whose = facts.places[found.0 as usize].at.map_or_else(|| "a place of its own".to_owned(), |at| format!("held at `{}`", facts.place_name(at)));
            let path = path_to(facts, found);
            Diagnostic::error(Code::Path, format!("`{name}` is not held at `{holder_name}`")).at(file, part, whose).fix(format!("write the path to it: `{path}`"), vec![Edit { file, span: written, text: path }])
        }
        None => {
            let mut d = Diagnostic::error(Code::Path, format!("`{holder_name}` holds no place called `{name}`")).at(file, part, "not held there");
            for near in nearest(name, held.iter().copied()) {
                d = d.fix(format!("did you mean `{near}`?"), vec![Edit { file, span: part, text: near.to_owned() }]);
            }
            d
        }
    };
    if held.is_empty() {
        d.help(format!("`{holder_name}` holds nothing: an account is declared under the entity that holds it, `  {name} : deposit`"))
    } else {
        d.help(format!("`{holder_name}` holds {}", held.iter().map(|h| format!("`{h}`")).collect::<Vec<_>>().join(", ")))
    }
}
