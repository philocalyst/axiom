//! Financial classification is shared by current-state valuation consumers.
use crate::{Book, Day, Money, Quantity, Run, Sym, ledger::Place, scalar::Span};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Liquidity {
    Cash,
    Slow(Span),
    Claim,
}

pub(crate) fn liquidity(book: &Book, place: Place, unit: Sym, day: Day) -> Option<Liquidity> {
    if place.is_debt(book) {
        return None;
    }
    if place.is_claim(book) {
        return Some(Liquidity::Claim);
    }
    if !book.owned(place.title()) {
        return None;
    }
    let span = |name| {
        book.property(name, "liquidity")
            .and_then(Span::parse)
            .unwrap_or_default()
    };
    let (by_place, by_unit) = (span(place.title()), span(unit));
    if (unit == book.base || book.is_a(unit, "currency"))
        && book.property(place.title(), "deferred") != Some("true")
        && by_place == Span::default()
        && by_unit == Span::default()
    {
        return Some(Liquidity::Cash);
    }
    Some(Liquidity::Slow(
        if by_place.after(day).unwrap_or(Day::MAX) >= by_unit.after(day).unwrap_or(Day::MAX) {
            by_place
        } else {
            by_unit
        },
    ))
}

// Run::convert returns None for an unavailable quote or conversion overflow.
pub(crate) fn value(book: &Book, run: &Run, quantity: Quantity, day: Day) -> Option<Money> {
    run.convert(quantity, book.base, day).map(|value| {
        Quantity::new(value, book.base)
            .rounded(book.precision(book.base))
            .value
    })
}
