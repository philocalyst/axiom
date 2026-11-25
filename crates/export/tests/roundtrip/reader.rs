//! A reader for the text the writers make, written apart from them: it knows each dialect only as its documentation
//! describes it. What it reads is what beancount, ledger or hledger would read, so the tests that hold it to the rules
//! of double entry hold the file to them.

use std::collections::BTreeMap;

use axiom_core::Day;
use axiom_export::Dialect;

/// A number as written, `-1234.56`: `mantissa` of ten to the minus `scale`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Number {
    pub mantissa: i128,
    pub scale: u32,
}

impl Number {
    pub fn parse(text: &str) -> Result<Number, String> {
        let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
        let mantissa = format!("{whole}{fraction}").parse::<i128>().map_err(|_| format!("`{text}` is not a number"))?;
        Ok(Number { mantissa: if whole == "-" { -mantissa } else { mantissa }, scale: fraction.len() as u32 })
    }

    /// The number at `scale` places, if that loses nothing.
    pub fn at(self, scale: u32) -> Option<i128> {
        let factor = 10i128.pow(self.scale.abs_diff(scale));
        if scale >= self.scale { Some(self.mantissa * factor) } else { (self.mantissa % factor == 0).then_some(self.mantissa / factor) }
    }

    /// Whether two numbers are one.
    pub fn is(self, other: Number) -> bool {
        let scale = self.scale.max(other.scale);
        self.at(scale) == other.at(scale)
    }
}

/// How many places a weight is counted to: more than any posting has.
const WEIGHT_PLACES: u32 = 24;

/// What a posting weighs, exactly, as beancount weighs it: its units at their cost, else at their price, else as they
/// are. A price or a cost is for each unit, or for all of them when it is a total.
pub fn weigh(posting: &Posting) -> (String, i128) {
    let places = |number: i128, scale: u32| number * 10i128.pow(WEIGHT_PLACES - scale);
    let units = posting.amount.number;
    match posting.cost.as_ref().map(|cost| &cost.rate).or(posting.price.as_ref()) {
        Some(rate) if rate.total => (rate.amount.commodity.clone(), places(units.mantissa.signum() * rate.amount.number.mantissa, rate.amount.number.scale)),
        Some(rate) => (rate.amount.commodity.clone(), places(units.mantissa * rate.amount.number.mantissa, units.scale + rate.amount.number.scale)),
        None => (posting.amount.commodity.clone(), places(units.mantissa, units.scale)),
    }
}

/// An amount of a commodity.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Amount {
    pub number: Number,
    pub commodity: String,
}

/// What units cost or were priced at: `285.70 USD` each, or `1499.99 USD` for all of them when `total`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rate {
    pub amount: Amount,
    pub total: bool,
}

/// What a lot cost, in braces, and the day it was bought if written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Cost {
    pub rate: Rate,
    pub bought: Option<Day>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Posting {
    pub account: String,
    pub amount: Amount,
    pub cost: Option<Cost>,
    pub price: Option<Rate>,
    /// `= 3115.80 USD`, ledger and hledger's balance assertion.
    pub asserted: Option<Amount>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Transaction {
    pub line: usize,
    pub day: Day,
    /// Everything on the header line after the day and its flag.
    pub header: String,
    pub notes: Vec<(String, String)>,
    pub postings: Vec<Posting>,
}

/// A beancount `balance` directive.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Balance {
    pub line: usize,
    pub day: Day,
    pub account: String,
    pub amount: Amount,
}

/// What a file says.
#[derive(Default, Debug)]
pub struct Read {
    pub transactions: Vec<Transaction>,
    pub balances: Vec<Balance>,
    pub opens: Vec<(Day, String)>,
    /// `price` and `P` lines: the day, what is priced, and its price.
    pub prices: Vec<(Day, String, Amount)>,
    /// Statements written as comments because the books disagree with them.
    pub disagreeing: usize,
}

/// A cursor over the rest of a line.
struct Cursor<'a>(&'a str);

impl<'a> Cursor<'a> {
    fn skip(&mut self) {
        self.0 = self.0.trim_start();
    }

    fn done(&mut self) -> bool {
        self.skip();
        self.0.is_empty()
    }

    /// The next piece of text up to `stop`, leaving the cursor at it.
    fn until(&mut self, stop: impl Fn(char) -> bool) -> &'a str {
        self.skip();
        let end = self.0.find(stop).unwrap_or(self.0.len());
        let (taken, rest) = self.0.split_at(end);
        self.0 = rest;
        taken
    }

    fn eat(&mut self, prefix: &str) -> bool {
        self.skip();
        match self.0.strip_prefix(prefix) {
            Some(rest) => {
                self.0 = rest;
                true
            }
            None => false,
        }
    }

    fn number(&mut self) -> Result<Number, String> {
        Number::parse(self.until(char::is_whitespace))
    }

    /// A commodity: letters and digits, or a name in quotes.
    fn commodity(&mut self) -> Result<String, String> {
        self.skip();
        if let Some(rest) = self.0.strip_prefix('"') {
            let (name, rest) = rest.split_once('"').ok_or("a commodity in quotes is never closed")?;
            self.0 = rest;
            return Ok(name.to_owned());
        }
        let name = self.until(|c| !(c.is_alphanumeric() || "'._-".contains(c)));
        if name.is_empty() { Err(format!("no commodity at `{}`", self.0)) } else { Ok(name.to_owned()) }
    }

    fn amount(&mut self) -> Result<Amount, String> {
        Ok(Amount { number: self.number()?, commodity: self.commodity()? })
    }
}

fn day(text: &str) -> Result<Day, String> {
    Day::parse(text.as_bytes()).ok_or_else(|| format!("`{text}` is not a day"))
}

/// A posting: an account, an amount, and after it a cost, a lot's day, a price, an assertion.
fn posting(text: &str) -> Result<Posting, String> {
    let (account, rest) = text.trim().split_once(char::is_whitespace).ok_or_else(|| format!("`{text}` has no amount"))?;
    let mut cursor = Cursor(rest);
    let amount = cursor.amount()?;
    let (mut cost, mut price, mut asserted) = (None, None, None);
    while !cursor.done() {
        let total = cursor.0.trim_start().starts_with("{{");
        if cursor.eat("{") {
            cursor.eat("{");
            let mut inside = Cursor(cursor.until(|c| c == '}'));
            let amount = inside.amount()?;
            let bought = if inside.eat(",") { Some(day(inside.until(|_| false).trim())?) } else { None };
            cursor.eat(if total { "}}" } else { "}" });
            cost = Some(Cost { rate: Rate { amount, total }, bought });
        } else if cursor.eat("[") {
            let bought = day(cursor.until(|c| c == ']'))?;
            cursor.eat("]");
            cost = cost.map(|cost| Cost { bought: Some(bought), ..cost });
        } else if cursor.eat("@@") {
            price = Some(Rate { amount: cursor.amount()?, total: true });
        } else if cursor.eat("@") {
            price = Some(Rate { amount: cursor.amount()?, total: false });
        } else if cursor.eat("=") {
            asserted = Some(cursor.amount()?);
        } else {
            return Err(format!("`{}` is not read after an amount", cursor.0));
        }
    }
    Ok(Posting { account: account.to_owned(), amount, cost, price, asserted })
}

/// A `key: value` note: beancount's value is in quotes.
fn note(text: &str, dialect: Dialect) -> Option<(String, String)> {
    let (key, value) = text.trim().trim_start_matches("; ").split_once(": ")?;
    let value = if dialect == Dialect::Beancount { value.strip_prefix('"')?.strip_suffix('"')? } else { value };
    Some((key.to_owned(), value.to_owned()))
}

/// Whether an indented line is a posting: it begins with an account.
fn is_posting(text: &str) -> bool {
    ["Assets:", "Liabilities:", "Equity:", "Income:", "Expenses:"].iter().any(|root| text.trim_start().starts_with(root))
}

pub fn read(text: &str, dialect: Dialect) -> Result<Read, String> {
    let mut read = Read::default();
    for (index, line) in text.lines().enumerate() {
        let at = index + 1;
        let fail = |why: String| format!("line {at}: {why}");
        if line.starts_with("; the books disagree") {
            read.disagreeing += 1;
        }
        if line.trim().is_empty() || line.starts_with(';') || line.starts_with("option ") {
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            let current = read.transactions.last_mut().ok_or_else(|| fail("an indented line with no transaction".into()))?;
            if is_posting(line) {
                current.postings.push(posting(line).map_err(fail)?);
            } else {
                current.notes.push(note(line, dialect).ok_or_else(|| fail(format!("`{}` is neither a posting nor a note", line.trim())))?);
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("P ") {
            let mut cursor = Cursor(rest);
            let priced = day(cursor.until(char::is_whitespace)).map_err(fail)?;
            let unit = cursor.commodity().map_err(fail)?;
            read.prices.push((priced, unit, cursor.amount().map_err(fail)?));
            continue;
        }
        let (date, rest) = line.split_once(' ').ok_or_else(|| fail("a line with only a day".into()))?;
        let on = day(date).map_err(fail)?;
        match rest.split_once(' ') {
            Some(("open", account)) => read.opens.push((on, account.to_owned())),
            Some(("price", priced)) => {
                let mut cursor = Cursor(priced);
                let unit = cursor.commodity().map_err(fail)?;
                read.prices.push((on, unit, cursor.amount().map_err(fail)?));
            }
            Some(("balance", held)) => {
                let (account, amount) = held.split_once(' ').ok_or_else(|| fail("a balance with no amount".into()))?;
                read.balances.push(Balance { line: at, day: on, account: account.to_owned(), amount: Cursor(amount).amount().map_err(fail)? });
            }
            Some(("*", header)) => read.transactions.push(Transaction { line: at, day: on, header: header.to_owned(), notes: Vec::new(), postings: Vec::new() }),
            _ => return Err(fail(format!("`{line}` is not a directive or a transaction"))),
        }
    }
    Ok(read)
}

impl Read {
    /// What an account held of a commodity as `day` began (before the day's transactions), or ended.
    pub fn held(&self, account: &str, commodity: &str, day: Day, through: bool) -> Number {
        let scale = 12;
        let sum: i128 = self
            .transactions
            .iter()
            .filter(|t| if through { t.day <= day } else { t.day < day })
            .flat_map(|t| &t.postings)
            .filter(|p| p.account == account && p.amount.commodity == commodity)
            .map(|p| p.amount.number.at(scale).expect("an amount has fewer places than twelve"))
            .sum();
        Number { mantissa: sum, scale }
    }

    /// Every account's balance of every commodity once everything is in, with the empty ones left out.
    pub fn totals(&self) -> BTreeMap<(String, String), Number> {
        let mut totals: BTreeMap<(String, String), i128> = BTreeMap::new();
        for p in self.transactions.iter().flat_map(|t| &t.postings) {
            *totals.entry((p.account.clone(), p.amount.commodity.clone())).or_default() += p.amount.number.at(12).expect("an amount has fewer places than twelve");
        }
        totals.into_iter().filter(|&(_, sum)| sum != 0).map(|(key, sum)| (key, Number { mantissa: sum, scale: 12 })).collect()
    }
}
