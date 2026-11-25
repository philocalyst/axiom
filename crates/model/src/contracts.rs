//! Contracts, as declared: what is promised, on what schedule, between whom.
//!
//! ```text
//! /// The landlord's rent, paid from checking each month.
//! contract apartment-rent with landlord
//!   2_850 USD monthly on 1 from checking
//! ```
//!
//! A term is an amount, a schedule and the place it is paid from (or into); its occurrences are the schedule's due
//! days, in closed form (`axiom_core::schedule`). What a dated line keeping one does, and what is planned and owed
//! when the books end, is `dues`.
//!
//! A term with no amount is a loan's payment (`loans`): the amount follows from the contract's `loan` line. The same
//! lines under an account of a lender (`mortgage : mortgage` with `loan …` and `monthly on 1 from checking` under it)
//! make the account the loan's own place, and the contract is named for it.
//!
//! Besides its terms a contract may say what part of them is another entity's (`area`, `share`, in `shares`), what
//! each occurrence is asked for and what it adds (`input`, `+`, in `inputs`), and that a term buys a commodity with its
//! cash (`buy`, in `standing`).

pub(crate) mod inputs;
pub(crate) mod shares;
pub(crate) mod standing;

use axiom_core::{Day, Every, Id, On, Qty, Span as Length, par};
use axiom_engine::{Place, Purpose, Unit};
use axiom_syntax::{Code, Diagnostic, Document, Edit, Kind as Tok, Line as Syntax, Span, Token, Vocabulary};

use crate::also::{self, Also};
use crate::declare::{add_place, not_yet};
use crate::deposit::{self, Deposit};
use crate::journal::Leg;
use crate::loans::{self, Loan, LoanLine};
use crate::reader::{Context, Reader, Shared};
use crate::{At, Cadence, Calendar, Class, Clause, Facts, Item, Known, Line, Lines, Particle, PlaceInfo, Said, UnreadClause, Weekday};

pub use inputs::{Add, Input};
pub use shares::{Area, Share};
pub use standing::Buy;

#[derive(Clone, Debug)]
pub struct Contract {
    pub name: String,
    pub party: Place,
    /// Where the party is written after `with`: a fix names another there.
    pub party_at: At,
    pub terms: Vec<Term>,
    /// `from 2026-02-13`: nothing is due before.
    pub from: Option<Day>,
    /// `until 2026-12-31`: nothing is due after.
    pub until: Option<Day>,
    /// `covers the year`: each occurrence pays for the days after it, and is spent over them.
    pub covers: Option<Every>,
    /// `grace 30d`: the days after a due day that a line may still keep it, and so that it is not yet owed.
    pub grace: Option<i32>,
    /// `loan …`: the payment of the contract's term follows from it.
    pub loan: Option<Loan>,
    /// `deposit …`: money held for the contract and owed back.
    pub deposit: Option<Deposit>,
    /// `area 1_000 SQFT`: the space the contract is about, which a share in a measure is a part of.
    pub area: Option<Area>,
    /// `share 60% for studio`: the parts of each term's amount that are other entities'.
    pub shares: Vec<Share>,
    /// `input water USD`: the values each occurrence may supply.
    pub inputs: Vec<Input>,
    /// The doc comment above it.
    pub said: String,
    pub declared: At,
}

#[derive(Clone, Debug)]
pub struct Term {
    pub amount: Qty,
    /// `about`: the amount is an estimate, and each occurrence says what it was.
    pub about: bool,
    pub unit: Unit,
    pub every: Every,
    pub on: [Option<On>; 2],
    /// Paid from `place` to the party (`from checking`), or by the party into `place` (`into me`).
    pub pays: bool,
    pub place: Place,
    pub purpose: Option<Purpose>,
    /// `#rent of house`: the asset each occurrence is about.
    pub of: Option<Place>,
    /// No amount was written: it is the payment of the contract's loan, and `amount` is the first of them.
    pub loan: bool,
    /// `buy VTI for 500 USD …`: the amount is the cash spent, and the commodity bought arrives in the party's account.
    pub buys: Option<Buy>,
    pub(crate) legs: Vec<Leg>,
    /// `also …`: flows added to every occurrence.
    pub also: Vec<Also>,
    /// `+ 12% of water`: shares of the inputs an occurrence gives, added to it.
    pub adds: Vec<Add>,
    pub at: At,
}

/// A term of a contract as declared: the first of `apartment-rent`'s.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TermId {
    pub contract: Id<Contract>,
    pub index: u32,
}

/// One due day of a term, and what became of it.
#[derive(Clone, Copy, Debug)]
pub struct Occurrence {
    pub contract: Id<Contract>,
    pub term: u32,
    pub due: Day,
    /// What became of it, as the books end.
    pub state: State,
}

impl Occurrence {
    /// What had become of it by `on`: a line dated after `on` had not kept it yet, and nothing is owed past `frontier`,
    /// for the books say nothing of what came after.
    pub fn as_of(&self, on: Day, frontier: Day) -> State {
        match self.state.keeper() {
            Some((day, _)) if day <= on => self.state,
            _ if self.due <= on.min(frontier) => State::Owed,
            _ => State::Planned,
        }
    }
}

/// What became of an occurrence.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// A line paid it on `day`; through the term's place it moved `moved` (always positive: the term says which way).
    Kept { day: Day, line: Id<Line>, moved: Qty },
    /// `(118.40 USD)`: a line wrote it on `day`, and the check is not cashed. It moved `moved` as a maybe.
    Pending { day: Day, line: Id<Line>, moved: Qty },
    /// A line forgave it on `day`: neither paid nor owed, and it moved nothing.
    Waived { day: Day, line: Id<Line> },
    /// Due on or before the day the books end, and no line has kept it.
    Owed,
    /// Due after the books end.
    Planned,
}

impl State {
    /// The day and the line that kept it, paid, pending or forgiven; none if it is owed, or yet to come.
    pub const fn keeper(self) -> Option<(Day, Id<Line>)> {
        match self {
            State::Kept { day, line, .. } | State::Pending { day, line, .. } | State::Waived { day, line } => Some((day, line)),
            State::Owed | State::Planned => None,
        }
    }
}

/// Where a contract's lines are written.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    /// Under `contract NAME with PARTY`: every line is the contract's.
    Contract,
    /// Under the account of a loan: the lines that are not the contract's are the account's properties.
    Account,
}

/// Whether the lines under line `index` make a place a loan: one of them is `loan …`.
pub(crate) fn has_loan(doc: &Document<'_>, index: u32) -> bool {
    doc.children(index).any(|(_, c)| Clause::of(doc.text(doc.tokens(c)[0].span)) == Some(Clause::Loan))
}

/// Whether a line under a loan's account is part of the loan, and not a property of the account.
pub(crate) fn is_loan_line(doc: &Document<'_>, tokens: &[Token]) -> bool {
    let word = doc.text(tokens[0].span);
    matches!(tokens[0].kind, Tok::To | Tok::From | Tok::Number) || Clause::of(word).is_some_and(Clause::of_loan) || Cadence::of(word).is_some()
}

/// A line of a file that something is declared from for the contracts.
enum Heading {
    /// `contract apartment-rent with landlord`, at line `index`, with the doc comment above it.
    Contract(u32, String),
    /// `entity rocket : lender`, whose accounts may be loans.
    Entity(u32),
    /// An `account` with a `loan` under it.
    Account(u32),
}

/// The lines of `doc` that declare contracts or may hold loans, in the order written. They are found from the document
/// alone, so the files are searched side by side: nearly every line of a large book is a dated one, which is neither.
fn headings(doc: &Document<'_>) -> Vec<Heading> {
    let mut said: Vec<String> = Vec::new();
    let mut found = Vec::new();
    for (index, line) in doc.items() {
        let first = doc.tokens(line)[0];
        if first.kind == Tok::Doc {
            said.push(doc.text(first.span).trim_start_matches('/').trim().to_owned());
            continue;
        }
        let words = std::mem::take(&mut said);
        if first.kind != Tok::Word {
            continue;
        }
        match Item::of(doc.text(first.span)) {
            Some(Item::Contract) => found.push(Heading::Contract(index, words.join(" "))),
            Some(Item::Entity) => found.push(Heading::Entity(index)),
            Some(Item::Account) if has_loan(doc, index) => found.push(Heading::Account(index)),
            _ => {}
        }
    }
    found
}

/// Every `contract` of the documents, and every loan written under an account. Contracts are read once every name is
/// declared, and before any dated line, so `01 apartment-rent` knows what it keeps wherever the contract is written.
///
/// The lines to read are found in each file on at most `workers` threads; reading a contract is in the order they are
/// written, one after another, for it may name a place an earlier contract's loan made, and it mints lines and ids.
pub(crate) fn declare(workers: usize, facts: &mut Facts, lines: &mut Lines, found: &mut Vec<Diagnostic>, docs: &[Document<'_>]) {
    let headings = par::map_on(workers.min(docs.len()), docs, headings);
    for (file, (doc, headings)) in docs.iter().zip(headings).enumerate() {
        let mut declaring = Declaring { facts: &mut *facts, lines: &mut *lines, found: &mut *found, file: file as u32, doc };
        for heading in headings {
            match heading {
                Heading::Contract(index, said) => contract(&mut declaring, index, &doc.lines[index as usize], doc.tokens(&doc.lines[index as usize]), said),
                Heading::Entity(index) => loan_accounts(&mut declaring, index),
                Heading::Account(index) => lender_wanted(&mut declaring.reader(), index, &doc.lines[index as usize]),
            }
        }
    }
}

/// The contracts of one file being declared: the facts they are added to, and what each is read into.
struct Declaring<'a, 'd> {
    facts: &'a mut Facts,
    lines: &'a mut Lines,
    found: &'a mut Vec<Diagnostic>,
    file: u32,
    doc: &'a Document<'d>,
}

impl<'d> Declaring<'_, 'd> {
    /// A reader of the file, against the facts as they are now.
    fn reader(&mut self) -> Reader<'_, 'd> {
        Reader { facts: self.facts, lines: self.lines, found: self.found, file: self.file, doc: self.doc, context: Context::default() }
    }
}

fn contract(declaring: &mut Declaring<'_, '_>, index: u32, line: &Syntax, t: &[Token], said: String) {
    let mut r = declaring.reader();
    let Some(&name_token) = t.get(1) else {
        return r.error(Diagnostic::error(Code::Syntax, "a contract needs a name").at(r.file, line.span, "`contract apartment-rent with landlord`"));
    };
    let name = r.text(name_token).to_owned();
    if let Some(earlier) = r.facts.contract(&name) {
        let first = r.facts.contracts[earlier].declared;
        let d = Diagnostic::error(Code::Duplicate, format!("`{name}` is declared twice")).at(r.file, name_token.span, "declared again here").with(first.file, first.span, "first declared here").help("a name means one thing; rename one of them");
        return r.error(d);
    }
    let (party, party_at) = match (t.get(2).map(|k| Particle::of(r.text(*k))), t.get(3)) {
        (Some(Some(Particle::With)), Some(&p)) => match r.place(p) {
            Some(place) => (place, r.at(p.span)),
            None => return,
        },
        _ => {
            let end = name_token.span.end;
            let d = Diagnostic::error(Code::Syntax, format!("`{name}` is a contract with whom?")).at(r.file, line.span, "a contract names its other party").choice("name the party", vec![Edit { file: r.file, span: Span { start: end, end }, text: " with PARTY".into() }]);
            return r.error(d);
        }
    };
    let c = Contract::new(name, (party, party_at), said, r.at(name_token.span));
    read_contract(declaring, index, Form::Contract, c, None);
}

/// The accounts under an entity that are loans: each is the place a contract of the same name keeps what is owed in.
fn loan_accounts(declaring: &mut Declaring<'_, '_>, index: u32) {
    let doc = declaring.doc;
    for (child_index, child) in doc.children(index) {
        let t = doc.tokens(child);
        let [name, colon, kind, ..] = t else { continue };
        if name.kind != Tok::Word || doc.text(colon.span) != ":" || !has_loan(doc, child_index) {
            continue;
        }
        let mut r = declaring.reader();
        let account = r.text(*name).to_owned();
        let Some(place) = r.facts.place(&account) else { continue };
        let info = &r.facts.places[place.0 as usize];
        if info.class != Class::Debt {
            let of = info.kind.map_or("place", |k| r.facts.kinds[k].name.as_str()).to_owned();
            let d = Diagnostic::error(Code::Loan, format!("`{account}` is a {of}, and a loan is a debt")).at(r.file, kind.span, "this kind").help("declare the loan as a kind of debt: `mortgage`, `loan` or `card`");
            r.error(d);
            continue;
        }
        let lender = r.facts.places[place.0 as usize].at.filter(|&at| !r.facts.owned(at));
        let Some(lender) = lender else {
            lender_wanted(&mut r, child_index, child);
            continue;
        };
        if let Some(earlier) = r.facts.contract(&account) {
            let first = r.facts.contracts[earlier].declared;
            let d = Diagnostic::error(Code::Duplicate, format!("a contract named `{account}` is declared already")).at(r.file, name.span, "a loan account is a contract of its own name").with(first.file, first.span, "first declared here").help("a name means one thing; rename one of them");
            r.error(d);
            continue;
        }
        let c = Contract::new(account, (lender, r.at(name.span)), String::new(), r.at(name.span));
        read_contract(declaring, child_index, Form::Account, c, Some(place));
    }
}

/// A loan written under an account that is not an entity's: there is no lender to owe.
fn lender_wanted(r: &mut Reader<'_, '_>, index: u32, line: &Syntax) {
    let doc = r.doc;
    let at = doc.children(index).map(|(_, c)| c).find(|c| Clause::of(doc.text(doc.tokens(c)[0].span)) == Some(Clause::Loan)).map_or(line.span, |c| doc.tokens(c)[0].span);
    let d = Diagnostic::error(Code::Loan, "a loan is owed to a lender").at(r.file, at, "this account is held at no lender").help("declare the loan under the entity that lends: `entity rocket : lender`, then `  mortgage : mortgage` with the `loan` line under it; or write `contract mortgage with rocket`");
    r.error(d);
}

impl Contract {
    /// A contract with `party`, written at the place in the pair.
    fn new(name: String, (party, party_at): (Place, At), said: String, declared: At) -> Contract {
        Contract { name, party, party_at, terms: Vec::new(), from: None, until: None, covers: None, grace: None, loan: None, deposit: None, area: None, shares: Vec::new(), inputs: Vec::new(), said, declared }
    }
}

/// What a contract's lines said, to be carried out once all of them are read.
struct Written<'a> {
    /// The leg lines under each term, in order.
    legs: Vec<Vec<&'a Syntax>>,
    loan: Option<LoanLine>,
    /// The `share` lines, read once the area is.
    shares: Vec<&'a Syntax>,
    /// The `+` lines, each with the term it adds to, read once every input is declared.
    adds: Vec<(usize, &'a Syntax)>,
    /// Whether a line was a word this version does not read: the contract may promise more than its terms show.
    unread: bool,
}

/// Reads the lines under line `index` as the contract `c`, and declares it, with the place its loan keeps what is owed in
/// if the loan makes one. `account` is the loan's place when the lines are under one.
fn read_contract(declaring: &mut Declaring<'_, '_>, index: u32, form: Form, mut c: Contract, account: Option<Place>) {
    let id = Id::new(declaring.facts.contracts.len() as u32);
    let mut r = declaring.reader();
    let written = read_lines(&mut r, index, form, id, &mut c);
    shares::read(&mut r, &mut c, &written.shares);
    inputs::adds(&mut r, &mut c, &written.adds);
    carve(&mut r, &mut c, written.legs);
    let debt = link_loan(&mut r, &mut c, written.loan, account);
    check(&mut r, &mut c, written.unread);
    if let Some(debt) = debt {
        add_place(declaring.facts, debt);
    }
    declaring.facts.contract_ids.insert(c.name.clone(), id);
    declaring.facts.contracts.push(c);
}

fn read_lines<'a>(r: &mut Reader<'a, '_>, index: u32, form: Form, id: Id<Contract>, c: &mut Contract) -> Written<'a> {
    let mut lines = Written { legs: Vec::new(), loan: None, shares: Vec::new(), adds: Vec::new(), unread: false };
    let doc = r.doc;
    for (_, child) in doc.children(index) {
        let ct = doc.tokens(child);
        if form == Form::Account && !is_loan_line(doc, ct) {
            continue;
        }
        let first = ct[0];
        let word = r.text(first).to_owned();
        let clause = if first.kind == Tok::Word { Clause::of(&word) } else { None };
        match (first.kind, clause) {
            (Tok::Doc, _) => {}
            (Tok::To | Tok::From, _) => match lines.legs.last_mut() {
                Some(l) => l.push(child),
                None => r.error(Diagnostic::error(Code::Syntax, "a leg before any term").at(r.file, child.span, "carves what?").help("write the term first, `8_000 USD monthly on 13 into me`, then its legs")),
            },
            (Tok::Word, Some(bound @ (Clause::From | Clause::Until))) => {
                let Some(day) = ct.get(1).and_then(|k| r.day(*k)) else { continue };
                if bound == Clause::From { c.from = Some(day) } else { c.until = Some(day) }
            }
            (Tok::Word, Some(Clause::Covers)) => c.covers = cover(r, child, ct),
            (Tok::Word, Some(Clause::Grace)) => c.grace = grace(r, child, ct).or(c.grace),
            (Tok::Word, Some(Clause::Loan)) => match loans::read(r, child, ct) {
                Some(line) if lines.loan.is_none() => lines.loan = Some(line),
                Some(_) => r.error(Diagnostic::error(Code::Loan, format!("`{}` has a loan already", c.name)).at(r.file, first.span, "a second `loan`").help("a contract has one loan; write another contract for the other")),
                None => {}
            },
            (Tok::Word, Some(Clause::Deposit)) => match deposit::read(r, child, ct) {
                Some(deposit) if c.deposit.is_none() => c.deposit = Some(deposit),
                Some(_) => r.error(Diagnostic::error(Code::Deposit, format!("`{}` has a deposit already", c.name)).at(r.file, first.span, "a second `deposit`").help("a contract holds one deposit")),
                None => {}
            },
            (Tok::Word, Some(Clause::Also)) => match c.terms.len().checked_sub(1) {
                Some(index) => {
                    let term = &mut c.terms[index];
                    term.also.extend(also::read(r, child, ct, term.unit, TermId { contract: id, index: index as u32 }));
                }
                None => r.error(Diagnostic::error(Code::Syntax, "an `also` before any term").at(r.file, first.span, "adds to what?").help("write the term first, `2_850 USD monthly on 1 from checking`, then what it also moves")),
            },
            (Tok::Word, Some(Clause::Area)) => shares::area(r, c, child, ct),
            (Tok::Word, Some(Clause::Share)) => lines.shares.push(child),
            (Tok::Word, Some(Clause::Input)) => inputs::declare(r, c, child, ct),
            (Tok::Mark, _) if word == "+" => match c.terms.len().checked_sub(1) {
                Some(term) => lines.adds.push((term, child)),
                None => r.error(Diagnostic::error(Code::Syntax, "a `+` before any term").at(r.file, first.span, "adds to what?").help("write the term first, `2_850 USD monthly on 1 from checking`, then what it adds: `+ 12% of water`")),
            },
            (Tok::Number, _) | (Tok::Word, Some(Clause::About | Clause::Buy)) => push_term(r, c, &mut lines, child, ct),
            (Tok::Word, None) if Cadence::of(&word).is_some() => push_term(r, c, &mut lines, child, ct),
            (Tok::Word, None) if UnreadClause::of(&word).is_some() => {
                lines.unread = true;
                r.error(not_yet(r.file, first.span, &word));
            }
            _ => {
                let d = Diagnostic::error(Code::Syntax, format!("a contract's line does not begin `{word}`")).at(r.file, first.span, "not read")
                    .help("a contract's lines are its terms (`2_850 USD monthly on 1 from checking`, `buy VTI for 500 USD monthly on 20 from checking`), `loan …`, `from DAY`, `until DAY`, `covers the year`, `grace 30d`, `deposit …`, `also …`, `area …`, `share …`, `input …`, `+ …`, and legs `-> PLACE AMOUNT UNIT`");
                r.error(d);
            }
        }
    }
    lines
}

fn push_term(r: &mut Reader<'_, '_>, c: &mut Contract, lines: &mut Written<'_>, child: &Syntax, ct: &[Token]) {
    if let Some(mut term) = term(r, c, child, ct) {
        // A loan's payment is in the loan's commodity, and so is what it `also` moves.
        if let Some(loan) = lines.loan.as_ref().filter(|_| term.loan) {
            term.unit = loan.unit;
        }
        c.terms.push(term);
        lines.legs.push(Vec::new());
    }
}

/// Each term's leg lines, carved from the term's amount.
fn carve(r: &mut Reader<'_, '_>, c: &mut Contract, legs: Vec<Vec<&Syntax>>) {
    for (term, lines) in c.terms.iter_mut().zip(legs) {
        if term.loan {
            if let Some(leg) = lines.first() {
                let d = Diagnostic::error(Code::Loan, "a loan's payment is split by its terms").at(r.file, leg.span, "a leg of a payment that follows from the loan").with(term.at.file, term.at.span, "the payment").help("the interest and the principal need no legs; `also -> escrow 410 USD` adds a flow to every payment");
                r.error(d);
            }
            continue;
        }
        if term.buys.is_some() {
            if let Some(leg) = lines.first() {
                let d = Diagnostic::error(Code::Buy, "a standing order's purchase is not split").at(r.file, leg.span, "a leg of a purchase").with(term.at.file, term.at.span, "the purchase").help("the cash leaves the place the term names and the units arrive in the party's account; `also -> escrow 5 USD` adds a flow to every purchase");
                r.error(d);
            }
            continue;
        }
        let Some(carved) = r.legs(None, &lines, term.unit, None, Shared::default()) else { continue };
        let fixed: Qty = carved.iter().filter_map(|l| l.takes(term.amount)).sum();
        if fixed > term.amount {
            let d = Diagnostic::error(Code::Split, format!("the legs take {} of {}", r.facts.show(fixed, term.unit), r.facts.show(term.amount, term.unit))).at(term.at.file, term.at.span, "the whole").help("lower a leg, or raise the term");
            r.error(d);
            continue;
        }
        term.legs = carved;
    }
}

/// The loan a contract's `loan` line and its term make. A term with no amount is a loan's payment, so each of them is half
/// of one, and said where the other half is not. The place the loan keeps what is owed in, if it is made, is returned.
fn link_loan(r: &mut Reader<'_, '_>, c: &mut Contract, line: Option<LoanLine>, account: Option<Place>) -> Option<PlaceInfo> {
    let paying: Vec<usize> = (0..c.terms.len()).filter(|&t| c.terms[t].loan).collect();
    match (line, paying.as_slice()) {
        (None, terms) => {
            for &t in terms {
                let term = &c.terms[t];
                let d = Diagnostic::error(Code::Contract, "a term says how much").at(term.at.file, term.at.span, "no amount: that is a loan's payment, and this contract has no `loan`")
                    .help("write the amount, `2_850 USD monthly on 1 from checking`, or the loan it pays: `loan 320_000 USD on 2024-02-20 at 5.875% over 30y`");
                r.error(d);
            }
        }
        (Some(line), []) => {
            let d = Diagnostic::error(Code::Loan, format!("`{}` has a loan and nothing pays it", c.name)).at(line.at.file, line.at.span, "this loan").help("add its schedule, which has no amount: `monthly on 1 from checking`");
            r.error(d);
        }
        (Some(_), [_, second, ..]) => {
            let term = &c.terms[*second];
            r.error(Diagnostic::error(Code::Loan, "a loan has one schedule").at(term.at.file, term.at.span, "a second payment with no amount").help("the payment follows from the loan; a flow of another amount is a term of its own, in another contract"));
        }
        (Some(line), &[paying]) => return pay_loan(r, c, line, paying, account),
    }
    None
}

/// The loan paid by term `paying`, which is the contract's only term and is paid from the owner's account.
fn pay_loan(r: &mut Reader<'_, '_>, c: &mut Contract, line: LoanLine, paying: usize, account: Option<Place>) -> Option<PlaceInfo> {
    let term = &c.terms[paying];
    if c.terms.len() > 1 || !term.pays {
        let (message, label) = if c.terms.len() > 1 { ("a loan is one term", "another term in its contract") } else { ("a loan is paid from the owner's account, not received", "paid into an account") };
        let d = Diagnostic::error(Code::Loan, message).at(term.at.file, term.at.span, label).help("a loan's contract is its `loan` line and the one schedule that pays it: `monthly on 1 from checking`");
        r.error(d);
        return None;
    }
    let (debt, made) = match account {
        Some(place) => (place, None),
        None => debt_place(r, c)?,
    };
    if let Some(loan) = loans::make(r, line, term, debt) {
        let term = &mut c.terms[paying];
        (term.amount, term.unit) = (loan.payment, loan.unit);
        c.loan = Some(loan);
    }
    made
}

/// The place a loan contract keeps what is owed in: the debt named for the contract, which is made, once the contract is
/// read, if nothing is called that.
fn debt_place(r: &mut Reader<'_, '_>, c: &Contract) -> Option<(Place, Option<PlaceInfo>)> {
    let class = r.facts.place(&c.name).map(|p| r.facts.places[p.0 as usize].class);
    match (class, r.facts.unit(&c.name)) {
        (Some(Class::Debt), _) => r.facts.place(&c.name).map(|place| (place, None)),
        (None, None) => {
            let kind = r.facts.known(Known::Loan);
            let info = PlaceInfo { name: c.name.clone(), class: Class::Debt, kind, at: Some(c.party), via: None, purpose: None, select: None, props: Vec::new(), said: Said::default(), declared: c.declared };
            Some((Place(r.facts.places.len() as u32), Some(info)))
        }
        _ => {
            let d = Diagnostic::error(Code::Loan, format!("`{}` is a name that is taken, and a loan keeps what it owes in a place named for its contract", c.name)).at(c.declared.file, c.declared.span, "this contract")
                .help("rename the contract, or declare the loan's place under the lender: `  mortgage : mortgage`");
            r.error(d);
            None
        }
    }
}

/// What must hold of a contract once all its lines are read. `unread` is whether one was a word this version does not
/// read, which is said already: a contract with no term may be one whose terms are those lines.
fn check(r: &mut Reader<'_, '_>, c: &mut Contract, unread: bool) {
    if let (Some(from), Some(until)) = (c.from, c.until)
        && until < from
    {
        r.error(Diagnostic::error(Code::Contract, format!("`{}` ends before it begins", c.name)).at(c.declared.file, c.declared.span, format!("from {from} until {until}")));
    }
    if let Some(share) = c.shares.first().filter(|_| c.loan.is_some() || c.terms.iter().any(|t| t.buys.is_some())) {
        let what = if c.loan.is_some() { "a loan's payment" } else { "a standing order's purchase" };
        let d = Diagnostic::error(Code::Share, format!("`{}` shares {what}, and only a term's own amount is shared", c.name)).at(share.at.file, share.at.span, "this share").help("write the shared flow as a term of its own, in a contract of its own");
        r.error(d);
    }
    if c.terms.is_empty() && !unread {
        let d = Diagnostic::error(Code::Contract, format!("`{}` promises nothing", c.name)).at(c.declared.file, c.declared.span, "no term under it").help("a term says how much, how often and from where: `2_850 USD monthly on 1 from checking`");
        r.error(d);
    }
    if let Some(deposit) = c.deposit.filter(|d| d.owed_on(c.until).is_none()) {
        let d = Diagnostic::error(Code::Deposit, "a deposit is owed back when?").at(deposit.at.file, deposit.at.span, "no `due`, and the contract has no `until`").help("give the day, `deposit 2_400 USD due 2025-09-30`, or end the contract with `until 2025-08-31`");
        r.error(d);
        c.deposit = None;
    }
}

/// `grace 30d`: a number of days, or of weeks.
fn grace(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token]) -> Option<i32> {
    let Some(&k) = t.get(1) else {
        r.error(Diagnostic::error(Code::Contract, "grace how long?").at(r.file, line.span, "a length goes after this").help("`grace 30d`, `grace 2w`"));
        return None;
    };
    let text = r.text(k).to_owned();
    match Length::parse(text.as_bytes()) {
        Some(Length { months: 0, days }) if days > 0 && t.len() == 2 => Some(days),
        _ => {
            r.error(Diagnostic::error(Code::Contract, format!("`{text}` is not a grace of days")).at(r.file, k.span, "days or weeks").help("`grace 30d`, `grace 2w`"));
            None
        }
    }
}

/// `[about] AMOUNT UNIT CADENCE [on DAYS] (from | into) PLACE [#purpose]`, or, for the payment of a loan, which has no
/// amount of its own, `CADENCE [on DAYS] from PLACE`, or, for a standing order, `buy COMMODITY for AMOUNT UNIT CADENCE
/// [on DAYS] from PLACE`. `c` is the contract the term is in, whose party holds what a standing order buys.
fn term(r: &mut Reader<'_, '_>, c: &Contract, line: &Syntax, t: &[Token]) -> Option<Term> {
    let head = Clause::of(r.text(t[0]));
    let about = head == Some(Clause::About);
    let mut i = about as usize;
    let loan = !about && Cadence::of(r.text(t[0])).is_some();
    let mut buys = None;
    let (amount, unit) = if loan {
        (Qty::ZERO, r.facts.base)
    } else if head == Some(Clause::Buy) {
        let order = standing::order(r, c, line, t)?;
        (i, buys) = (order.used, Some(order.buy));
        (order.cash, order.unit)
    } else {
        let a = r.amount(&t[i..], line)?;
        let Some(amount) = a.value else {
            let d = Diagnostic::error(Code::Contract, "a term's amount is known, or estimated").at(r.file, t[i].span, "`?` here").help("write what it usually is with `about`: `about 120 USD monthly on 16 from checking`");
            r.error(d);
            return None;
        };
        i += a.used;
        (amount, a.unit)
    };
    let every = cadence(r, line, t, &mut i)?;
    let mut on = [None, None];
    if t.get(i).is_some_and(|k| r.is(*k, Particle::On)) {
        i += 1;
        let mut n = 0;
        while let Some(&k) = t.get(i) {
            let text = r.text(k).to_owned();
            if text == "," {
                i += 1;
                continue;
            }
            let Some(day) = on_day(&text) else { break };
            if n == 2 {
                r.error(Diagnostic::error(Code::Contract, "a term falls on at most two days a period").at(r.file, k.span, "a third").help("write another term for the rest"));
                return None;
            }
            match (day, every) {
                (On::YearDay(..), Every::Months(m)) if m % 12 != 0 => {
                    r.error(Diagnostic::error(Code::Contract, format!("`on {text}` is a day of the year, and this term is not yearly")).at(r.file, k.span, "a day of the year").help("a monthly term falls on a day of the month: `on 15`"));
                    return None;
                }
                (On::MonthDay(_) | On::Last | On::YearDay(..), Every::Days(_)) => {
                    r.error(Diagnostic::error(Code::Contract, format!("`on {text}` is a day of the month, and this term counts days")).at(r.file, k.span, "a day of the month").help("a weekly term falls on a weekday: `on friday`"));
                    return None;
                }
                _ => {}
            }
            on[n] = Some(day);
            n += 1;
            i += 1;
        }
        if n == 0 {
            let at = t.get(i).map_or(line.span, |k| k.span);
            r.error(Diagnostic::error(Code::Contract, "on which day?").at(r.file, at, "expected a day").help("`on 15` (of the month), `on last`, `on 04-15` (of the year), `on friday`"));
            return None;
        }
    }
    let pays = match t.get(i).and_then(|k| Particle::of(r.text(*k))) {
        Some(Particle::From) => true,
        Some(Particle::Into) => false,
        _ => {
            let at = t.get(i).map_or(Span { start: line.span.end, end: line.span.end }, |k| k.span);
            let d = Diagnostic::error(Code::Contract, "paid from where, or into where?").at(r.file, at, "expected `from PLACE` or `into PLACE`").help("`from checking` when the owner pays the party; `into me` when the party pays the owner");
            r.error(d);
            return None;
        }
    };
    if buys.is_some() && !pays {
        let d = Diagnostic::error(Code::Buy, "a standing order spends from a place").at(r.file, t[i].span, "`into`").choice("spend from the place", vec![Edit { file: r.file, span: t[i].span, text: "from".into() }]).help("the cash leaves the place the term names: `buy VTI for 500 USD monthly on 20 from checking`");
        r.error(d);
        return None;
    }
    let place = r.place(*t.get(i + 1)?)?;
    if !r.facts.owned(place) && r.facts.places[place.0 as usize].via.is_none() {
        let name = r.facts.place_name(place).to_owned();
        let d = Diagnostic::error(Code::Contract, format!("`{name}` is not the owner's")).at(r.file, t[i + 1].span, "a term moves money from or into a place of the owner's").help("the other side is the contract's party, named after `with`");
        r.error(d);
        return None;
    }
    let (mut purpose, mut of) = (None, None);
    let mut j = i + 2;
    while let Some(&k) = t.get(j) {
        match (k.kind, Particle::of(r.text(k))) {
            (Tok::Purpose, _) => purpose = Some(r.purpose(k)?),
            (Tok::Word, Some(Particle::Of)) => {
                of = Some(r.of(t, j)?);
                j += 1;
            }
            _ => {
                let word = r.text(k).to_owned();
                r.error(Diagnostic::error(Code::Syntax, format!("`{word}` is not read here")).at(r.file, k.span, "after a term").help("a term ends with its place and, if it is not the party's, its `#purpose`, and `of ASSET` for the asset it is about"));
                return None;
            }
        }
        j += 1;
    }
    Some(Term { amount, about, unit, every, on, pays, place, purpose, of, loan, buys, legs: Vec::new(), also: Vec::new(), adds: Vec::new(), at: r.at(line.span) })
}

/// `2 weeks`, `3 months`: a length in whole units.
fn length(n: &str, unit: &str) -> Option<Every> {
    let n: u16 = n.parse().ok().filter(|&n| n > 0)?;
    Calendar::of(unit.trim_end_matches('s'))?.times(n)
}

/// `monthly`, `twice monthly`, `every 2 weeks`, `every 14d`.
fn cadence(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token], i: &mut usize) -> Option<Every> {
    let Some(&k) = t.get(*i) else {
        r.error(Diagnostic::error(Code::Contract, "how often?").at(r.file, Span { start: line.span.end, end: line.span.end }, "expected `monthly`, `yearly`, `every 2 weeks` …"));
        return None;
    };
    let word = r.text(k).to_owned();
    *i += 1;
    let named = Cadence::of(&word);
    if let Some(every) = named.and_then(Cadence::every) {
        return Some(every);
    }
    if named == Some(Cadence::Twice) && t.get(*i).is_some_and(|k| Cadence::of(r.text(*k)) == Some(Cadence::Monthly)) {
        *i += 1;
        return Some(Every::Months(1));
    }
    if named == Some(Cadence::Every) {
        let n = t.get(*i).map(|k| r.text(*k).to_owned()).unwrap_or_default();
        if let Some(span) = Length::parse(n.as_bytes()) {
            let every = match (span.months, span.days) {
                (m, 0) if m > 0 => Some(Every::Months(m as u16)),
                (0, d) if d > 0 => Some(Every::Days(d as u16)),
                _ => None,
            };
            if every.is_some() {
                *i += 1;
                return every;
            }
        }
        if let Some(every) = t.get(*i + 1).and_then(|u| length(&n, r.text(*u))) {
            *i += 2;
            return Some(every);
        }
        r.error(Diagnostic::error(Code::Contract, "every how long?").at(r.file, k.span, "after `every`").help("`every 2 weeks`, `every 3 months`, `every 10 days`"));
        return None;
    }
    let mut d = Diagnostic::error(Code::Contract, format!("`{word}` is not how often")).at(r.file, k.span, "expected a cadence");
    for n in Cadence::nearest(&word) {
        d = d.fix(format!("did you mean `{}`?", n.word()), vec![Edit { file: r.file, span: k.span, text: n.word().to_owned() }]);
    }
    r.error(d.help("`daily`, `weekly`, `biweekly`, `monthly`, `twice monthly`, `quarterly`, `yearly`, `every 2 weeks`"));
    None
}

/// `15`, `last`, `04-15`, `friday`.
fn on_day(text: &str) -> Option<On> {
    if Particle::of(text) == Some(Particle::Last) {
        return Some(On::Last);
    }
    if let Some(day) = Weekday::read(text) {
        return Some(On::Weekday(day.index()));
    }
    if let Some((m, d)) = text.split_once('-') {
        let (m, d): (u8, u8) = (m.parse().ok()?, d.parse().ok()?);
        return ((1..=12).contains(&m) && (1..=31).contains(&d)).then_some(On::YearDay(m, d));
    }
    let d: u8 = text.parse().ok()?;
    (1..=31).contains(&d).then_some(On::MonthDay(d))
}

/// `covers the year`, `covers 6 months`.
fn cover(r: &mut Reader<'_, '_>, line: &Syntax, t: &[Token]) -> Option<Every> {
    let words: Vec<String> = t[1..].iter().map(|k| r.text(*k).to_owned()).collect();
    let every = match words.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        [the, unit] if Particle::of(the) == Some(Particle::The) && Calendar::of(unit).is_some() => Calendar::of(unit).map(Calendar::whole),
        [n, unit] => length(n, unit),
        _ => None,
    };
    if every.is_none() {
        r.error(Diagnostic::error(Code::Contract, "covers how long?").at(r.file, line.span, "not read").help("`covers the year`, `covers the month`, `covers 6 months`"));
    }
    every
}

/// The last day an occurrence on `due` pays for.
pub(crate) fn covered_until(due: Day, every: Every) -> Day {
    match every {
        Every::Months(m) => due.checked_add(Length::months(m as i32)).unwrap_or(Day::MAX).add_days(-1),
        Every::Days(d) => due.add_days(d as i32 - 1),
    }
}
