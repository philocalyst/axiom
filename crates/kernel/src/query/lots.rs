use super::*;

pub(super) fn table<'a, P: Projection>(
    snapshot: &'a Snapshot,
    run: &Run,
    projection: P,
    matches: impl Fn(Sym) -> bool,
) -> Table<'a> {
    let book = snapshot.book();
    let mut table = Table::new(
        snapshot,
        "Parcels",
        &[
            "Account",
            "Quantity",
            "Basis",
            "Acquired",
            "Held for",
            "Value",
            "Unrealized",
            "Held",
            "Term",
            "Note",
        ],
    );
    // Report order is semantic, independent of recycled storage slots.
    let parcels = &run.parcels;
    let mut lots: Vec<_> = run.lot_indices().collect();
    let position_key = |i: usize| {
        let p = &run.positions[parcels.position[i] as usize];
        (book.text(p.key.place.label()), book.text(p.key.unit))
    };
    lots.sort_unstable_by(|&a, &b| {
        position_key(a)
            .cmp(&position_key(b))
            .then_with(|| parcels.acquired[a].cmp(&parcels.acquired[b]))
            .then_with(|| parcels.origin[a].cmp(&parcels.origin[b]))
            .then_with(|| parcels.tie[a].cmp(&parcels.tie[b]))
            .then_with(|| parcels.held_since[a].cmp(&parcels.held_since[b]))
            .then_with(|| {
                parcels.metadata[a]
                    .status
                    .wash_matched()
                    .cmp(&parcels.metadata[b].status.wash_matched())
            })
            .then_with(|| {
                let (qa, ba) = (parcels.quantity[a], parcels.basis[a]);
                let (qb, bb) = (parcels.quantity[b], parcels.basis[b]);
                (qa, ba).cmp(&(qb, bb)).then_with(|| {
                    (
                        qa.scale(),
                        qa.is_sign_negative(),
                        ba.scale(),
                        ba.is_sign_negative(),
                    )
                        .cmp(&(
                            qb.scale(),
                            qb.is_sign_negative(),
                            bb.scale(),
                            bb.is_sign_negative(),
                        ))
                })
            })
    });
    for i in lots {
        let p = &run.positions[parcels.position[i] as usize];
        if !matches(p.key.place.label()) || !projection.owns(p.key.place) {
            continue;
        }
        let quantity = match projection
            .quantity(p.key.place, Quantity::new(parcels.quantity[i], p.key.unit))
        {
            Ok(quantity) => quantity,
            Err(code) => {
                table
                    .diagnostics
                    .push(report_error(code, Location::default()));
                continue;
            }
        };
        let basis = parcels
            .basis(i)
            .map(|basis| projection.quantity(p.key.place, Quantity::new(basis, book.base)))
            .transpose();
        let basis = match basis {
            Ok(basis) => basis,
            Err(code) => {
                table
                    .diagnostics
                    .push(report_error(code, Location::default()));
                None
            }
        };
        if quantity.value.is_zero() && basis.is_none_or(|basis| basis.value.is_zero()) {
            continue;
        }
        let value = crate::valuation::value(book, run, quantity, run.at);
        let gain = match value.zip(basis) {
            Some((value, basis)) => match value.checked_sub(basis.value) {
                Some(gain) => Some(gain),
                None => {
                    table
                        .diagnostics
                        .push(report_error(Code::Overflow, Location::default()));
                    None
                }
            },
            None => None,
        };
        let base = |value| amount(book, Quantity::new(value, book.base));
        table.push(
            [
                text(book, p.key.place.label()),
                amount(book, quantity),
                basis.map_or(Cell::Empty, |basis| amount(book, basis)),
                date(parcels.acquired[i]),
                text(book, parcels.tie[i]),
                value.map_or(Cell::Empty, base),
                gain.map_or(Cell::Empty, base),
                run.at
                    .since(parcels.acquired[i])
                    .map_or(Cell::Empty, Cell::Duration),
                term(book, p.key.unit, parcels.held_since[i], run.at),
                note(book, run, i),
            ],
            Some(parcels.origin[i]),
            None,
        );
    }
    table
}

// Use the carried holding date: replacements retain their purchase date but
// wash-sale tacking can make their legal holding period longer.
fn term(book: &Book, unit: Sym, since: Day, at: Day) -> Cell<'static> {
    if unit == book.base {
        return Cell::Empty;
    }
    at.since(since).map_or(Cell::Empty, |span| {
        if (span.months, span.days) > (12, 0) {
            "long"
        } else {
            "short"
        }
        .into()
    })
}
fn note<'a>(book: &'a Book, run: &Run, index: usize) -> Cell<'a> {
    let codes = run.parcel_codes(book, index);
    let washed = run.parcels.metadata[index].status.wash_matched();
    if codes.is_empty() {
        return if washed {
            "wash matched".into()
        } else {
            Cell::Empty
        };
    }
    let mut unique = codes
        .iter()
        .enumerate()
        .filter(|(n, code)| !codes.iter().take(*n).any(|earlier| earlier == *code))
        .map(|(_, code)| code);
    let first = unique.next().expect("nonempty codes");
    let second = unique.next();
    if second.is_none() && !washed {
        return book.text(*first).into();
    }
    let mut note = String::from(book.text(*first));
    for code in second.into_iter().chain(unique) {
        note.push_str(" · ");
        note.push_str(book.text(*code));
    }
    if washed {
        note.push_str(" · wash matched");
    }
    note.into()
}
