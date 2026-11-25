//! What the owner bought an asset in, part by part, what the laws have taken from each part's basis, and its sale.
//!
//! An asset (`asset house : rental-home`) is bought once and improved after, and each of those is a part with its own
//! day and its own cost: the model reads them as the asset's acquisitions (`#purchase of house`,
//! `#improvement of house`). A law that `consume`s takes basis from one part at a time, and the book is never
//! changed for it: what has been taken is kept here, in the order the days came, so the basis a sale finds is the
//! cost of its parts less what had been taken by then.
//!
//! Each part is reported ([`Bought`], `Outcome::parts`) with the day it went into service, which the laws decide once, here:
//! the purchase goes into service on the day its asset says (`in-service`), else the day it was bought, and an
//! improvement on the day it was bought.
//!
//! An asset is sold by the receipts `of` it under `#sale`, less what it cost to sell, the payments `of` it under
//! `#selling-cost`. The sale is the day of the first receipt; a receipt or a cost after that day is said, not counted.

use axiom_core::{Day, Qty};
use axiom_engine::{Modality, Place};
use axiom_model::{Acquisition, At, Book, KnownSlot, Value};
use axiom_syntax::{Code, Diagnostic};

use crate::ir::LawId;

/// Whether a part is what was bought, or an improvement made to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PartKind {
    Acquisition,
    Improvement,
}

impl PartKind {
    /// The word the line that bought it tags it with: `#purchase of house`, `#improvement of house`.
    pub const fn word(self) -> &'static str {
        match self {
            PartKind::Acquisition => "purchase",
            PartKind::Improvement => "improvement",
        }
    }
}

/// One purchase of an asset, or one improvement to it.
#[derive(Clone, Copy, Debug)]
pub struct Part {
    pub kind: PartKind,
    /// The day it was bought, or billed if it was bought on credit.
    pub day: Day,
    /// The line that bought it.
    pub at: At,
    /// The day it went into service: an improvement's own day, and the purchase's, the day its asset says if it says.
    pub in_service: Day,
    /// What it cost, in the base currency.
    pub cost: Qty,
}

/// An asset's parts, in the order the laws count them: the first is the purchase.
#[derive(Clone, Debug)]
pub struct Bought {
    pub asset: Place,
    pub parts: Vec<Part>,
}

/// Basis a law took from a part of an asset on a day: the stream the adjusted basis is read from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Consumed {
    pub asset: Place,
    /// Which part, counting from the purchase as the first: its place in the asset's [`Bought`] parts.
    pub part: u32,
    pub day: Day,
    pub law: LawId,
    pub amount: Qty,
}

/// An asset sold, as its flows say: the day, what the buyer paid and what it cost to sell.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sale {
    pub asset: Place,
    pub day: Day,
    /// The first receipt of the sale, which the laws' counts of it point to.
    pub row: u32,
    pub price: Qty,
    pub costs: Qty,
}

impl Sale {
    /// What the sale fetched: the price less what it cost to sell.
    pub fn realized(&self) -> Qty {
        self.price - self.costs
    }
}

/// A sale once the laws have taken what they take from the asset's basis, so that its gain can be said.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Realization {
    pub sale: Sale,
    /// The day the asset was first bought: the holding period counts from it.
    pub acquired: Day,
    /// What the asset cost, less what the laws had consumed by the day of the sale.
    pub basis: Qty,
}

impl Realization {
    pub fn gain(&self) -> Qty {
        self.sale.realized() - self.basis
    }
}

/// An asset the owner holds, or held until it was sold.
#[derive(Clone)]
pub(crate) struct Asset {
    pub place: Place,
    /// In the order bought: the first is the purchase.
    pub parts: Vec<Part>,
    /// The basis each part has left.
    left: Vec<Qty>,
    pub sale: Option<Sale>,
}

/// Every asset with a part bought by the horizon, by place.
#[derive(Clone)]
pub(crate) struct Assets {
    pub held: Vec<Asset>,
}

impl Assets {
    /// The assets of the book as they stood on `through`, and what is wrong with their sales.
    pub fn new(book: &Book, through: Day) -> (Assets, Vec<Diagnostic>) {
        let mut assets = Assets::bought(book, through);
        let said = assets.sell(book, through);
        (assets, said)
    }

    /// The assets of the book with a part bought by `through`, each in its parts, and none sold.
    pub fn bought(book: &Book, through: Day) -> Assets {
        let mut bought: Vec<&Acquisition> = book.acquisitions.iter().filter(|a| a.day <= through && book.is_asset(a.place)).collect();
        bought.sort_by_key(|a| (a.place, a.day, a.at.file, a.at.span.start));
        let slot = book.known_slot(KnownSlot::InService);
        let held = bought
            .chunk_by(|a, b| a.place == b.place)
            .map(|group| {
                let place = group[0].place;
                let written = slot.and_then(|slot| book.slot(place, slot)).and_then(|prop| if let Value::Day(day) = prop.value { Some(day) } else { None });
                let kinds = std::iter::once(PartKind::Acquisition).chain(std::iter::repeat(PartKind::Improvement));
                let parts: Vec<Part> = group
                    .iter()
                    .zip(kinds)
                    .map(|(a, kind)| Part { kind, day: a.day, at: a.at, in_service: if kind == PartKind::Acquisition { written.unwrap_or(a.day) } else { a.day }, cost: a.basis })
                    .collect();
                Asset { place, left: parts.iter().map(|p| p.cost).collect(), parts, sale: None }
            })
            .collect();
        Assets { held }
    }

    /// Every asset's parts, by place.
    pub fn report(&self) -> Vec<Bought> {
        self.held.iter().map(|a| Bought { asset: a.place, parts: a.parts.clone() }).collect()
    }

    /// Finds the sale of each asset in the flows `of` it up to `through`.
    fn sell(&mut self, book: &Book, through: Day) -> Vec<Diagnostic> {
        let purposes = |name| book.purpose(name).map_or(0..0, |p| book.purpose_range(p));
        let (sale, selling_cost) = (purposes("sale"), purposes("selling-cost"));
        let f = &book.flows;
        let rows: Vec<(usize, usize)> = f
            .window(Day::MIN, through)
            .filter(|&i| f.modality[i] == Modality::Actual)
            .filter_map(|i| Some((i, self.held.binary_search_by_key(&book.line(i).of?, |a| a.place).ok()?)))
            .collect();
        let mut said = Vec::new();
        let receipt = |i: usize| !book.owned(f.from[i]) && book.owned(f.to[i]);
        let payment = |i: usize| book.owned(f.from[i]) && !book.owned(f.to[i]);
        for &(i, a) in rows.iter().filter(|&&(i, _)| sale.contains(&f.purpose[i].0) && receipt(i)) {
            let asset = &mut self.held[a];
            match (&mut asset.sale, base_value(book, i, "what the sale fetched")) {
                (_, Err(d)) => said.push(d),
                (None, Ok(price)) => asset.sale = Some(Sale { asset: asset.place, day: f.day[i], row: i as u32, price, costs: Qty::ZERO }),
                (Some(sold), Ok(price)) if sold.day == f.day[i] => sold.price += price,
                (Some(sold), Ok(_)) => said.push(after_the_sale(book, i, *sold, "receipt")),
            }
        }
        for &(i, a) in rows.iter().filter(|&&(i, _)| selling_cost.contains(&f.purpose[i].0) && payment(i)) {
            match (&mut self.held[a].sale, base_value(book, i, "what the sale cost")) {
                (_, Err(d)) => said.push(d),
                (Some(sold), Ok(cost)) if f.day[i] <= sold.day => sold.costs += cost,
                (Some(sold), Ok(_)) => said.push(after_the_sale(book, i, *sold, "cost of selling")),
                (None, Ok(_)) => {}
            }
        }
        said
    }

    /// Takes `amount` from the basis a part has left, as far as there is any, and says how much it took.
    pub fn consume(&mut self, asset: usize, part: usize, amount: Qty) -> Qty {
        let left = &mut self.held[asset].left[part];
        let taken = amount.min(*left);
        *left -= taken;
        taken
    }

    /// The basis the laws had taken from the parts bought by `day`: what the asset's depreciation came to.
    pub fn consumed(&self, asset: usize, day: Day) -> Qty {
        let asset = &self.held[asset];
        asset.parts.iter().zip(&asset.left).filter(|(part, _)| part.day <= day).map(|(part, &left)| part.cost - left).sum()
    }

    /// The basis the parts bought by `day` have left.
    pub fn basis(&self, asset: usize, day: Day) -> Qty {
        let asset = &self.held[asset];
        asset.parts.iter().zip(&asset.left).filter(|(part, _)| part.day <= day).map(|(_, &left)| left).sum()
    }
}

/// What a flow was worth in the base currency, or why that cannot be said.
fn base_value(book: &Book, row: usize, what: &str) -> Result<Qty, Diagnostic> {
    let f = &book.flows;
    let (unit, day) = (f.unit[row], f.day[row]);
    book.value(f.amount[row], unit, day).ok_or_else(|| {
        let (unit, base, at) = (book.unit_name(unit), book.unit_name(book.base), book.line(row).at);
        Diagnostic::error(Code::Price, format!("{unit} has no price in {base} by {day}, so {what} is unknown"))
            .at(at.file, at.span, format!("an amount in {unit}"))
            .help(format!("price it on or before {day}: `{day} {unit} = PRICE {base}`"))
    })
}

/// A receipt or a cost that falls after the asset left the owner's hands.
fn after_the_sale(book: &Book, row: usize, sale: Sale, what: &str) -> Diagnostic {
    let (at, sold_at) = (book.line(row).at, book.line(sale.row as usize).at);
    let name = book.place_name(sale.asset);
    Diagnostic::warning(Code::AfterSale, format!("{name} was sold on {}, so this {what} on {} is not counted in the sale", sale.day, book.flows.day[row]))
        .at(at.file, at.span, format!("after the sale of {name}"))
        .with(sold_at.file, sold_at.span, "sold here")
        .help("a sale is the receipts and costs of one day; write the later ones on the day of the sale")
}
