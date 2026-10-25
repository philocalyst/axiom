//! Borrow current canonical parcels and their first clause at the current place.
//! Claims and availability share this projection; neither keeps another journal.
use super::*;
use crate::ledger::{Claim, ClaimTerms, Place};

pub(super) struct ClaimRow<'a> {
    pub claim: &'a Claim,
    pub place: Place,
    pub party: Sym,
    pub original: Quantity,
    pub remaining: Quantity,
    pub terms: Option<ClaimTerms>,
}
pub(super) fn iter<'a>(
    scope: crate::ownership::Scope<'a>,
    run: &'a Run,
) -> impl Iterator<Item = Result<ClaimRow<'a>, (Code, Location)>> + 'a {
    run.claims.iter().filter_map(move |claim| {
        let place = claim.place(run);
        if claim.remaining(run).is_zero() || !scope.owns(place.title()) {
            return None;
        }
        let read = || {
            let remaining = scope.quantity(place.title(), claim.quantity(run))?;
            let original = scope.quantity(place.title(), claim.source.amount)?;
            let terms = claim.terms(scope.book, run);
            Ok(ClaimRow {
                claim,
                place,
                party: terms.and_then(|terms| terms.payee).unwrap_or(place.label()),
                original,
                remaining,
                terms,
            })
        };
        match read() {
            Ok(row) if row.remaining.value.is_zero() => None,
            result => Some(result.map_err(|code| (code, claim.source.location))),
        }
    })
}
