//! A contract covers a declared movement kind throughout its term, including
//! waived periods. Learning quantities and evaluating them are separate jobs.
use super::*;
use crate::{
    flow::Amount,
    ledger::{MotionRef, Place},
    provenance::{SourceTemplate, TemplateHeader},
};
#[derive(Clone, Copy, PartialEq)]
struct Kind {
    ends: (Place, Place),
    units: (Sym, Sym),
    owner: Sym,
    payee: Sym,
    purpose: Sym,
    object: Sym,
}
fn kind(book: &Book, ends: (Place, Place), units: (Sym, Sym), a: Attribution) -> Kind {
    Kind {
        ends,
        units,
        owner: if a.owner != Sym(0) {
            a.owner
        } else if ends.0.owned(book) {
            ends.0.owner(book)
        } else {
            ends.1.owner(book)
        },
        payee: a.payee,
        purpose: a.purpose,
        object: a.object,
    }
}
fn header_units(book: &Book, contract: &Contract, stream: &crate::model::Stream) -> (Sym, Sym) {
    let out = match stream.header.payment {
        Payment::Literal(quantity) => quantity.unit,
        Payment::Computed(_) => book.base,
        Payment::Loan => contract
            .loan
            .as_ref()
            .map_or(book.base, |loan| loan.principal.unit),
    };
    // Reference terms retain their declared amount unit on both sides; the
    // standing buy's solved arrival belongs to execution, not kind matching.
    (out, out)
}
fn part_unit(part: &crate::flow::Part, fallback: Sym) -> Sym {
    match part.amount {
        Amount::Exact(q) | Amount::Target(q) | Amount::Share { of: Some(q), .. } => q.unit,
        Amount::All(Some(unit)) => unit,
        _ => fallback,
    }
}
fn units(book: &Book, source: Option<SourceTemplate<'_>>, fallback: (Sym, Sym)) -> (Sym, Sym) {
    match source {
        Some(SourceTemplate::Event(event)) => {
            let out = event.quantity.map_or(book.base, |q| q.unit);
            if let Some(arrive) = event.received {
                (out, arrive.unit)
            } else if event.action == Action::Exchange {
                event.price.map_or(fallback, |price| {
                    if event.exchange == ExchangeKind::Buy {
                        (price.unit, out)
                    } else {
                        (out, price.unit)
                    }
                })
            } else {
                (out, out)
            }
        }
        Some(SourceTemplate::Part { header, part, .. }) => {
            let fallback = match header {
                TemplateHeader::Event(event) => {
                    units(book, Some(SourceTemplate::Event(event)), fallback).0
                }
                TemplateHeader::Stream { contract, stream } => {
                    header_units(book, contract, stream).0
                }
                _ => return fallback,
            };
            let unit = part_unit(part, fallback);
            (unit, unit)
        }
        Some(SourceTemplate::Stream { contract, stream }) => header_units(book, contract, stream),
        _ => fallback,
    }
}
fn motion_kind(book: &Book, motion: MotionRef<'_>) -> Kind {
    kind(
        book,
        (motion.posting.from, motion.posting.to),
        units(
            book,
            motion.template,
            (motion.outgoing().unit(), motion.incoming().unit()),
        ),
        motion.posting.attribution,
    )
}
fn covers(book: &Book, subject: Kind, day: Day) -> bool {
    book.promises
        .iter()
        .filter(|contract| contract.start <= day && day <= contract.end)
        .any(|contract| {
            book.promises.streams(contract).any(|(_, stream)| {
                let (from, to) = if stream.header.incoming {
                    (contract.party, stream.header.holding)
                } else {
                    (stream.header.holding, contract.party)
                };
                let (Ok(from), Ok(to)) = (book.custody(from), book.custody(to)) else {
                    return false;
                };
                let mut attribution = stream.header.attribution;
                attribution.owner = book.owner(stream.header.holding);
                if attribution.payee == Sym(0) {
                    attribution.payee = contract.party;
                }
                let header = kind(
                    book,
                    (Place::Account(from), Place::Account(to)),
                    header_units(book, contract, stream),
                    attribution,
                );
                if stream.kind == StreamKind::Regular
                    && let Some(_) = &contract.loan
                {
                    let purpose = |name| {
                        book.names
                            .get_in(Namespace::Purpose, name)
                            .unwrap_or(Sym(0))
                    };
                    let mut principal = header;
                    principal.ends.1 = Place::Account(contract.name);
                    principal.purpose = purpose("principal");
                    principal.object = stream.header.attribution.object;
                    let mut interest = header;
                    interest.purpose = purpose("interest");
                    interest.object = header.object;
                    if subject == principal || subject == interest {
                        return true;
                    }
                } else if subject == header {
                    return true;
                }
                stream.body.is_some_and(|id| {
                    book.parts[book.flows[id.index() as usize].parts.clone()]
                        .iter()
                        .any(|part| {
                            let from = if part.from == Sym(0) {
                                from
                            } else {
                                let Ok(from) = book.custody(part.from) else {
                                    return false;
                                };
                                from
                            };
                            let to = if part.to == Sym(0) {
                                to
                            } else {
                                let Ok(to) = book.custody(part.to) else {
                                    return false;
                                };
                                to
                            };
                            let mut a = part.attribution;
                            if a.owner == Sym(0) {
                                a.owner = header.owner;
                            }
                            if a.payee == Sym(0) {
                                a.payee = header.payee;
                            }
                            let unit = part_unit(part, header.units.0);
                            subject
                                == kind(
                                    book,
                                    (Place::Account(from), Place::Account(to)),
                                    (unit, unit),
                                    a,
                                )
                        })
                })
            })
        })
}
pub(super) fn habit(book: &Book, stream: &Stream, day: Day) -> bool {
    let source = match stream.template.source.reference() {
        crate::provenance::SourceRef::Compiled(site) => book.source_template(site),
        _ => None,
    };
    let out = stream.template.quantity.unwrap().unit;
    let arrive = stream.template.received.map_or(out, |q| q.unit);
    covers(
        book,
        kind(
            book,
            (stream.from, stream.to),
            units(book, source, (out, arrive)),
            stream.template.attribution,
        ),
        day,
    )
}
pub(super) fn piece(book: &Book, run: &Run, piece: crate::recognition::Piece) -> bool {
    use crate::recognition::Origin;
    let subject = match piece.origin {
        Origin::Posting(id) | Origin::Cash { post: id, .. } => {
            motion_kind(book, run.original_motion(book, id))
        }
        Origin::Claim(id) => {
            let claim = &run.claims[id.0];
            let Some(part) = claim.part(book, run) else {
                return false;
            };
            kind(
                book,
                claim.source_ends(run),
                units(
                    book,
                    run.source_template(book, claim.source.provenance),
                    (claim.source.amount.unit, claim.source.amount.unit),
                ),
                part.attribution,
            )
        }
        Origin::Off(index) => {
            let claim = run.written_off[index].claim(run);
            let Some(part) = claim.part(book, run) else {
                return false;
            };
            kind(
                book,
                claim.source_ends(run),
                (claim.source.amount.unit, claim.source.amount.unit),
                part.attribution,
            )
        }
    };
    covers(book, subject, piece.measure.occurred)
}
