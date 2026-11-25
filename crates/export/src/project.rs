//! The projection: the rows that moved money, grouped by the line that wrote them, as balanced postings.
//!
//! A row moves an amount of a commodity from one place to another, and a transaction is the rows of one written line
//! (they share `flows.source`), each as two postings: what left one place and what arrived at the other. The owner's
//! places are accounts; the party's end of a flow is named by what it was for. What a ledger counts differently is
//! projected as it counts it:
//!
//! - **a trade** through the market is a pair of rows, what went in and what came out, and is a pair of postings
//!   priced against each other. A lot bought is a posting at its cost; a lot sold is one posting a slice at its cost,
//!   and the gain it realized is what balances them. A move between the owner's places carries each lot at its cost
//!   and day, and a split takes each lot out and puts it back as more units at the same total cost;
//! - **a gap** booked `via market`, or the market's doing otherwise, is `Income:Market`;
//! - **what a ledger has no place for**, a line's purpose, the days it covers, whose money it was, is a note beside
//!   the transaction.

use std::collections::HashMap;

use axiom_core::{Day, Id, Qty, Ratio};
use axiom_engine::{Admit, Modality, Place, Positions, Row, Unit};
use axiom_model::{Acquisition, Assert, At, Book, Disposal, Gain, Line, Lines, MARKET, OPENING, Price, Shift, Taking, UNKNOWN};
use axiom_syntax::{Document, Kind, Span};

use crate::Error;
use crate::chart::{Account, Chart, Root};
use crate::ledger::{Check, Cost, Entry, Key, Ledger, LeftOut, Note, Per, Posting, Quote, Rate};
use crate::number::{Decimal, price_of};

/// A book's actual rows as a ledger, every transaction balanced.
pub fn project(book: &Book) -> Result<Ledger, Error> {
    let projector = Projector::new(book)?;
    let entries = groups(book).iter().map(|rows| projector.entry(rows)).collect::<Result<Vec<_>, _>>()?;
    Ok(Ledger { entries: entries.into_iter().flatten().collect(), checks: projector.checks(), quotes: projector.quotes()?, left_out: left_out(book) })
}

/// The actual rows, a group for each written line and day, in the order the lines come. The rows of a line share its
/// number, but a line may make several: a loan's payment is the interest and the principal, each its own.
fn groups(book: &Book) -> Vec<Vec<Row<Qty>>> {
    let flows = &book.flows;
    let mut index: HashMap<(At, Day), usize> = HashMap::new();
    let mut groups: Vec<Vec<Row<Qty>>> = Vec::new();
    for i in (0..flows.len()).filter(|&i| flows.modality[i] == Modality::Actual) {
        let row = Row { day: flows.day[i], from: flows.from[i], to: flows.to[i], unit: flows.unit[i], purpose: flows.purpose[i], modality: flows.modality[i], amount: flows.amount[i], tie: flows.tie[i], source: flows.source[i] };
        let group = *index.entry((book.lines[Lines::id(row.source)].at, row.day)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(row);
    }
    groups
}

fn left_out(book: &Book) -> LeftOut {
    let count = |modality| book.flows.modality.iter().filter(|&&m| m == modality).count();
    LeftOut { planned: count(Modality::Planned), maybe: count(Modality::Maybe), hypothetical: count(Modality::Hypothetical), measures: book.measures.len() }
}

/// Where a line is written, `journal/2026/01.ax:12`, to say which line cannot be projected.
fn spot(book: &Book, at: At) -> String {
    let line = book.sources[at.file as usize].1[..at.span.start as usize].matches('\n').count() + 1;
    format!("{}:{line}", book.path(at.file))
}

/// What a line says it was: the description it gives in quotes, else the line as written, less its date.
fn describe(book: &Book, at: At) -> String {
    let doc = Document::parse(book.text(at));
    let tokens = doc.lines.first().map(|line| doc.tokens(line)).unwrap_or_default();
    if let Some(text) = tokens.iter().find(|token| token.kind == Kind::Text) {
        return doc.text(text.span).trim_matches('"').to_owned();
    }
    let dated = tokens.first().is_some_and(|token| matches!(token.kind, Kind::Date | Kind::Number));
    match (tokens.get(usize::from(dated)), tokens.last()) {
        (Some(first), Some(last)) => doc.text(Span { start: first.span.start, end: last.span.end }).split_whitespace().collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

struct Projector<'b> {
    book: &'b Book,
    chart: Chart<'b>,
    /// What each sale relieved, slice by lot: by the sale's line, the place sold from and the commodity.
    relieved: HashMap<(Id<Line>, Place, Unit), Vec<&'b Gain>>,
    /// What each sale fetched, for a sale to a party that is no trade.
    sold: HashMap<(Id<Line>, Place, Unit), &'b Disposal>,
    /// The lots that arrived, by the line, the place and the commodity.
    bought: HashMap<(At, Place, Unit), Vec<&'b Acquisition>>,
    /// What moves and splits did to lots, by the line.
    shifts: HashMap<Id<Line>, Vec<&'b Shift>>,
}

impl<'b> Projector<'b> {
    fn new(book: &'b Book) -> Result<Projector<'b>, Error> {
        let mut relieved: HashMap<_, Vec<&Gain>> = HashMap::new();
        for gain in book.gains.iter().filter(|gain| gain.taking == Taking::Sale) {
            relieved.entry((gain.line, gain.place, gain.unit)).or_default().push(gain);
        }
        let mut bought: HashMap<_, Vec<&Acquisition>> = HashMap::new();
        for a in &book.acquisitions {
            bought.entry((a.at, a.place, a.unit)).or_default().push(a);
        }
        let mut shifts: HashMap<_, Vec<&Shift>> = HashMap::new();
        for shift in &book.shifts {
            shifts.entry(shift.line).or_default().push(shift);
        }
        let sold = book.disposals.iter().map(|d| ((d.line, d.from.place, d.unit), d)).collect();
        Ok(Projector { book, chart: Chart::new(book)?, relieved, sold, bought, shifts })
    }

    /// The transaction a line made on a day; none if what it moved cancels out.
    fn entry(&self, rows: &[Row<Qty>]) -> Result<Option<Entry>, Error> {
        let line = self.book.lines[Lines::id(rows[0].source)];
        let mut lines: Vec<Id<Line>> = rows.iter().map(|row| Lines::id(row.source)).collect();
        lines.sort();
        lines.dedup();
        let shifts: Vec<&Shift> = lines.iter().filter_map(|line| self.shifts.get(line)).flatten().copied().collect();
        let mut postings = Vec::new();
        postings.extend(shifts.iter().filter_map(|shift| self.shift(shift)));
        let rest: Vec<&Row<Qty>> = rows.iter().filter(|row| !row.amount.is_zero() && shifts.iter().all(|shift| shift.unit != row.unit)).collect();
        let mut remaining = rest.iter().copied().peekable();
        while let Some(row) = remaining.next() {
            // A trade is a row into the market and the row out of it that follows.
            match remaining.next_if(|next| row.to == MARKET && next.from == MARKET) {
                Some(get) => self.trade(&mut postings, row, get)?,
                None => self.single(&mut postings, row)?,
            }
        }
        let postings = net(postings);
        if postings.is_empty() {
            return Ok(None);
        }
        let entry = Entry {
            day: rows[0].day,
            payee: rest.iter().flat_map(|row| [row.from, row.to]).find(|&place| self.is_party(place)).map(|place| self.book.place_name(place).to_owned()),
            narration: describe(self.book, line.at),
            code: line.code.map(|code| self.book.codes[code as usize].clone()),
            notes: self.notes(rows, line.covers),
            postings,
        };
        let left = entry.residual(|unit| self.book.scale(unit));
        if left.is_empty() {
            return Ok(Some(entry));
        }
        Err(Error::Unbalanced { at: spot(self.book, line.at), left: left.iter().map(|&(unit, weight)| format!("{weight}e-18 {}", self.book.unit_name(unit))).collect() })
    }

    /// An outside place with a name, as opposed to the market, the opening, and the party nobody named.
    fn is_party(&self, place: Place) -> bool {
        !self.book.owned(place) && ![MARKET, OPENING, UNKNOWN].contains(&place)
    }

    /// What the rows of a line say that postings cannot: each purpose, whose money, and the days they cover.
    fn notes(&self, rows: &[Row<Qty>], covers: Option<(Day, Day)>) -> Vec<Note> {
        let mut purposes: Vec<&str> = Vec::new();
        let mut ties: Vec<&str> = Vec::new();
        for row in rows {
            let purpose = self.book.purpose_name(row.purpose);
            if row.purpose.0 != 0 && !purposes.contains(&purpose) {
                purposes.push(purpose);
            }
            if row.tie != Place::NONE && !ties.contains(&self.book.place_name(row.tie)) {
                ties.push(self.book.place_name(row.tie));
            }
        }
        let mut notes = Vec::new();
        for (key, values) in [(Key::Purpose, purposes), (Key::Tie, ties)] {
            if !values.is_empty() {
                notes.push(Note { key, value: values.join(", ") });
            }
        }
        notes.extend(covers.map(|(from, until)| Note { key: Key::Covers, value: format!("{from}..{until}") }));
        notes
    }

    /// The account at one end of a row: the owner's place, or the party's end named by what the money was for.
    fn account(&self, place: Place, row: &Row<Qty>) -> Result<Account, Error> {
        let root = if place == row.from { Root::Income } else { Root::Expenses };
        match place {
            OPENING => Ok(Account::opening()),
            MARKET => Ok(Account::market()),
            UNKNOWN => Ok(Account::unknown(root)),
            _ if self.book.owned(place) => Ok(self.chart.own(place).clone()),
            _ => self.chart.party(row.purpose, root),
        }
    }

    /// One row, as what left one place and what arrived at the other. A lot that arrives from outside the owner's places
    /// costs what it did, and a lot paid to a party is sold at what it fetched.
    fn single(&self, out: &mut Vec<Posting>, row: &Row<Qty>) -> Result<(), Error> {
        let (from, to) = (self.account(row.from, row)?, self.account(row.to, row)?);
        let base = self.book.base;
        let (arrives, leaves) = (self.book.owned(row.to) && !self.book.owned(row.from), self.book.owned(row.from) && !self.book.owned(row.to));
        if self.book.holds_lots(row.unit) {
            if arrives && let Some(lot) = self.acquisition(row) {
                out.push(self.lot(to, row, lot));
                out.push(Posting::plain(from, -lot.basis, base));
                return Ok(());
            }
            if leaves && let Some(sale) = self.sold.get(&(Lines::id(row.source), row.from, row.unit)) {
                match self.relieve(row, &from, sale.proceeds, base) {
                    Some(slices) => out.extend(slices),
                    None => out.push(Posting { price: Some(self.rate(sale.proceeds, row.amount, row.unit, base, row.day)), ..Posting::plain(from, -row.amount, row.unit) }),
                }
                out.push(Posting::plain(to, sale.proceeds, base));
                return Ok(());
            }
        }
        out.push(Posting::plain(from, -row.amount, row.unit));
        out.push(Posting::plain(to, row.amount, row.unit));
        Ok(())
    }

    /// What was given up for the market and what came out of it, as one exchange. When each side is money or a lot with
    /// a known cost, they are the lots, and the gain balances them; otherwise one side is priced against the other.
    fn trade(&self, out: &mut Vec<Posting>, give: &Row<Qty>, get: &Row<Qty>) -> Result<(), Error> {
        let base = self.book.base;
        let (seller, buyer) = (self.account(give.from, give)?, self.account(get.to, get)?);
        let relieved = if self.book.holds_lots(give.unit) { self.relieve(give, &seller, get.amount, get.unit) } else { None };
        let bought = if self.book.holds_lots(get.unit) { self.acquisition(get) } else { None };
        let in_base = |row: &Row<Qty>, lots: bool| lots || row.unit == base;
        if (relieved.is_some() || bought.is_some()) && in_base(give, relieved.is_some()) && in_base(get, bought.is_some()) {
            let sold = relieved.is_some();
            out.extend(relieved.unwrap_or_else(|| vec![Posting::plain(seller, -give.amount, give.unit)]));
            match bought {
                Some(lot) => {
                    out.push(self.lot(buyer, get, lot));
                    // A basis the line states beyond what was paid is the market's gift.
                    let premium = lot.basis - give.amount;
                    if !sold && !premium.is_zero() {
                        out.push(Posting::plain(Account::market(), -premium, base));
                    }
                }
                None => out.push(Posting::plain(buyer, get.amount, get.unit)),
            }
            return Ok(());
        }
        // The side that is not the base currency is priced in the other; of two such sides, the one given.
        let price_given = give.unit != base;
        let (priced, other) = if price_given { (give, get) } else { (get, give) };
        let rate = self.rate(other.amount, priced.amount, priced.unit, other.unit, give.day);
        out.push(Posting { price: price_given.then_some(rate), ..Posting::plain(seller, -give.amount, give.unit) });
        out.push(Posting { price: (!price_given).then_some(rate), ..Posting::plain(buyer, get.amount, get.unit) });
        Ok(())
    }

    /// The lot a row brings into the place it goes to, if the book recorded one.
    fn acquisition(&self, row: &Row<Qty>) -> Option<&'b Acquisition> {
        let at = self.book.lines[Lines::id(row.source)].at;
        self.bought.get(&(at, row.to, row.unit))?.iter().copied().find(|lot| lot.units == row.amount)
    }

    /// The units of a lot that arrived, at their cost a unit and the day they were bought.
    fn lot(&self, account: Account, row: &Row<Qty>, lot: &Acquisition) -> Posting {
        let rate = self.rate(lot.basis, lot.units, row.unit, self.book.base, lot.day);
        Posting { cost: Some(Cost { rate, day: lot.day }), ..Posting::plain(account, row.amount, row.unit) }
    }

    /// A sale as the book relieved it: one posting a slice of a lot, at its cost and the sale's price, and the gain each
    /// term realized, which is what balances them. None if the book relieved no lots, or not all of the units. A price
    /// is in the currency of the cost or none: a lot sold for another commodity is balanced by its costs and its gain.
    fn relieve(&self, row: &Row<Qty>, seller: &Account, got: Qty, quote: Unit) -> Option<Vec<Posting>> {
        let slices = self.relieved.get(&(Lines::id(row.source), row.from, row.unit))?;
        if slices.iter().map(|gain| gain.units).sum::<Qty>() != row.amount {
            return None;
        }
        let price = (quote == self.book.base).then(|| self.rate(got, row.amount, row.unit, quote, row.day));
        let mut postings = Vec::new();
        for gain in slices {
            let rate = self.rate(gain.basis, gain.units, row.unit, self.book.base, gain.acquired);
            postings.push(Posting { account: seller.clone(), amount: -gain.units, unit: row.unit, cost: Some(Cost { rate, day: gain.acquired }), price });
        }
        for long in [false, true] {
            let gain: Qty = slices.iter().filter(|gain| gain.long == long).map(|gain| gain.gain()).sum();
            if !gain.is_zero() {
                postings.push(Posting::plain(Account::gains(long), -gain, self.book.base));
            }
        }
        Some(postings)
    }

    /// A lot taken out of a place or put into it by a move or a split, at the cost it has left.
    fn shift(&self, shift: &Shift) -> Option<Posting> {
        let rate = self.rate(shift.basis, shift.units, shift.unit, self.book.base, shift.acquired);
        (!shift.units.is_zero()).then(|| Posting { cost: Some(Cost { rate, day: shift.acquired }), ..Posting::plain(self.chart.own(shift.place).clone(), shift.units, shift.unit) })
    }

    /// What `units` of `unit` are worth in `quote`, exactly `total`: a price a unit if there is a decimal one, preferring
    /// a price the book has for `day`, else the total.
    fn rate(&self, total: Qty, units: Qty, unit: Unit, quote: Unit, day: Day) -> Rate {
        let (total, units) = (Qty(total.0.abs()), Qty(units.0.abs()));
        match price_of(total, units, self.book.scale(unit), self.book.scale(quote), self.quoted(unit, quote, day)) {
            Some(number) => Rate { number, per: Per::Each, unit: quote },
            None => Rate { number: Decimal { quanta: total, scale: self.book.scale(quote) }, per: Per::Total, unit: quote },
        }
    }

    /// The prices the book has for `unit` in `quote` on `day`, a written one first.
    fn quoted(&self, unit: Unit, quote: Unit, day: Day) -> impl Iterator<Item = Ratio> + '_ {
        self.book.prices.iter().rev().filter(move |price| (price.unit, price.quote, price.day) == (unit, quote, day)).map(|price| price.per)
    }

    /// What every statement says, and whether the books agree.
    fn checks(&self) -> Vec<Check> {
        let positions = Positions::new(&self.book.flows, Admit::ACTUAL);
        let held = |a: &Assert| {
            let amount = Qty(a.amount.0 * self.book.places[a.place.0 as usize].class.sign());
            Check { day: a.day, account: self.chart.own(a.place).clone(), amount, unit: a.unit, holds: positions.balance(a.place, a.unit, a.day) == amount }
        };
        self.book.asserts.iter().map(held).collect()
    }

    /// The prices the book has, written or implied by a trade; of those on one day, the one the book goes by. A measure
    /// has a rate (a mile is worth 0.70 USD to a law) and no price.
    fn quotes(&self) -> Result<Vec<Quote>, Error> {
        let mut last: Vec<&Price> = Vec::new();
        for price in &self.book.prices {
            match last.last_mut() {
                Some(kept) if (kept.unit, kept.quote, kept.day) == (price.unit, price.quote, price.day) => *kept = price,
                _ => last.push(price),
            }
        }
        let mut quotes = last
            .into_iter()
            .filter(|price| !self.book.is_measure(price.unit))
            .map(|price| {
                let number = Decimal::of(price.per, self.book.scale(price.quote)).ok_or_else(|| Error::Price { at: format!("{} in {} on {}", self.book.unit_name(price.unit), self.book.unit_name(price.quote), price.day) })?;
                Ok(Quote { day: price.day, unit: price.unit, rate: Rate { number, per: Per::Each, unit: price.quote } })
            })
            .collect::<Result<Vec<_>, Error>>()?;
        quotes.sort_by_key(|quote| (quote.day, quote.unit, quote.rate.unit));
        Ok(quotes)
    }
}

/// The postings with those of one account and commodity added up, as a line's passing through an account is: money
/// that came in and went on is not in the transaction. A posting at a cost or a price stands alone.
fn net(postings: Vec<Posting>) -> Vec<Posting> {
    let plain = |posting: &Posting| posting.cost.is_none() && posting.price.is_none();
    let mut netted: Vec<Posting> = Vec::new();
    for posting in postings {
        let same = netted.iter_mut().find(|other| plain(&posting) && plain(other) && other.account == posting.account && other.unit == posting.unit);
        match same {
            Some(other) => other.amount += posting.amount,
            None => netted.push(posting),
        }
    }
    netted.retain(|posting| !posting.amount.is_zero());
    netted
}
