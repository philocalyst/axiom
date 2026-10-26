//! Availability projects one captured prefix; each withdrawal uses the shared
//! fold's transactional branch, then rewinds. The report owns no ledger.
use super::*;
use crate::{
    ledger::{Continuation, Place, TrialError},
    valuation::{self, Liquidity},
};
type Owing = BTreeMap<(Sym, Sym, Sym, Day), Money>;
fn owing(
    book: &Book,
    run: &Run,
    scope: crate::ownership::Scope<'_>,
    today: Day,
) -> Result<Owing, Code> {
    let mut values = BTreeMap::new();
    for effect in run.effects.iter().filter(|effect| scope.owns(effect.owner)) {
        let Some((to, due)) = effect.owed() else {
            continue;
        };
        let Some(value) = run.convert(effect.quantity, book.base, today) else {
            continue;
        };
        let value = Quantity::new(value, book.base)
            .rounded(book.precision(book.base))
            .value;
        let previous = values
            .entry((effect.owner, effect.purpose, to, due))
            .or_insert(Money::ZERO);
        *previous = previous.checked_add(value).ok_or(Code::Overflow)?;
    }
    Ok(values)
}
fn drivers(baseline: &Owing, candidate: &Owing, owner: Sym) -> Result<Vec<(Sym, Money)>, Code> {
    let mut lines = BTreeMap::new();
    for (&key @ (effect_owner, line, _, _), &value) in candidate {
        if effect_owner != owner {
            continue;
        }
        let delta = value
            .checked_sub(baseline.get(&key).copied().unwrap_or_default())
            .ok_or(Code::Overflow)?;
        let previous = lines.entry(line).or_insert(Money::ZERO);
        *previous = previous.checked_add(delta).ok_or(Code::Overflow)?;
    }
    let mut lines: Vec<_> = lines
        .into_iter()
        .filter(|(_, value)| *value > Money::ZERO)
        .collect();
    lines.sort_by_key(|line| std::cmp::Reverse(line.1));
    Ok(lines)
}
fn value(book: &Book, run: &Run, quantity: Quantity, day: Day) -> Option<Money> {
    run.convert(quantity, book.base, day).map(|value| {
        Quantity::new(value, book.base)
            .rounded(book.precision(book.base))
            .value
    })
}
fn basket(
    book: &Book,
    run: &Run,
    quantities: &BTreeMap<Sym, Money>,
    day: Day,
) -> Result<Money, Code> {
    let mut total = Money::ZERO;
    for (&unit, &amount) in quantities {
        // Unpriced components are omitted, as in the reference subtotal.
        if let Some(value) = value(book, run, Quantity::new(amount, unit), day) {
            total = total.checked_add(value).ok_or(Code::Overflow)?;
        }
    }
    Ok(total)
}
fn add(basket: &mut BTreeMap<Sym, Money>, quantity: Quantity) -> Result<(), Code> {
    let previous = basket.entry(quantity.unit).or_default();
    *previous = previous.checked_add(quantity.value).ok_or(Code::Overflow)?;
    Ok(())
}
/// A reservation can make the spendable total unavailable without hiding
/// independently known cash, claims or withdrawal costs.
fn reserve(total: &mut Option<Money>, amount: Money) -> Result<(), Code> {
    if let Some(value) = total {
        *value = value.checked_sub(amount).ok_or(Code::Overflow)?;
    }
    Ok(())
}
fn line<'a>(
    table: &mut Table<'a>,
    label: impl Into<Cell<'a>>,
    value: Cell<'a>,
    net: Cell<'a>,
    source: Option<(Anchor, Location)>,
) {
    table.push(
        [
            label.into(),
            Cell::Empty,
            value,
            Cell::Empty,
            net,
            Cell::Empty,
        ],
        source.map(|s| s.0),
        source.map(|s| s.1),
    );
}
fn holding_label(book: &Book, place: Place, quantity: Quantity) -> Cell<'_> {
    if quantity.unit == book.base {
        text(book, place.label())
    } else {
        format!(
            "{} ({:.*} {})",
            book.text(place.label()),
            book.precision(quantity.unit) as usize,
            quantity.value,
            book.text(quantity.unit)
        )
        .into()
    }
}
fn hypothetical(
    book: &Book,
    source: crate::provenance::AuthoredSource<'_>,
    today: Day,
    (from, to): (Sym, Sym),
    quantity: Quantity,
    received: Quantity,
    owner: Sym,
) -> Option<Event> {
    let mut event = source
        .template()
        .projected_amounts(book, crate::ledger::Amounts::known(quantity, received))?;
    event.day = today;
    event.from = from;
    event.to = to;
    event.quantity = Some(quantity);
    event.action = if quantity.unit == received.unit {
        Action::Transfer
    } else {
        Action::Exchange
    };
    event.received = (!quantity.same_representation(received)).then_some(received);
    event.price = None;
    event.exchange = ExchangeKind::Direct;
    event.attribution = Attribution::default().with_owner(owner);
    event.basis = None;
    event.acquired = None;
    event.covers = None;
    event.due = None;
    event.tie = Sym(0);
    event.unknown = Unknown::default();
    event.waived = false;
    event.reversal = false;
    Some(event)
}
pub(super) fn table<'a>(
    snapshot: &'a Snapshot,
    observed: &Run,
    scope: crate::ownership::Scope<'a>,
    today: Day,
    matches: impl Fn(Sym) -> bool,
) -> Table<'a> {
    let book = scope.book;
    let mut table = Table::new(
        snapshot,
        "Available to spend",
        &["Holding", "Liquid in", "Value", "Cost", "Net", "Because"],
    );
    let money = |value: Option<Money>| {
        value.map_or(Cell::Empty, |value| {
            amount(book, Quantity::new(value, book.base))
        })
    };
    let result = (|| -> Result<(), Code> {
        let first = today.year_start();
        let last = Day::ymd(today.year(), 12, 31).ok_or(Code::InvalidDate)?;
        let horizon = book
            .governance
            .timed
            .iter()
            .filter(|binding| binding.overlaps(first, last))
            .filter_map(|binding| {
                let rule = &book.rules[binding.rule];
                (rule.trigger == Trigger::Year)
                    .then_some(rule.closing?)
                    .and_then(|closing| closing.after_year(today.year()))
            })
            .max()
            .unwrap_or(last);
        let mut branch = if today == snapshot.at() {
            snapshot.continuation(today, horizon, &[], false)
        } else {
            Continuation::open(book, today, horizon)
        };
        let prefix = branch.prefix();
        let mut to: Option<(Place, Money)> = None;
        let mut hands = BTreeMap::new();
        let mut tied = BTreeMap::<Sym, BTreeMap<Sym, Money>>::new();
        for position in &prefix.positions {
            let key = position.key;
            if !scope.owns(key.place.title())
                || valuation::liquidity(book, key.place, key.unit, today) != Some(Liquidity::Cash)
            {
                continue;
            }
            let quantity =
                scope.quantity(key.place.title(), Quantity::new(position.balance, key.unit))?;
            if quantity.value.is_zero() {
                continue;
            }
            if key.unit == book.base && to.is_none_or(|(_, largest)| quantity.value >= largest) {
                to = Some((key.place, quantity.value));
            }
            add(&mut hands, quantity)?;
            if matches(key.place.label()) {
                line(
                    &mut table,
                    holding_label(book, key.place, quantity),
                    money(value(book, prefix, quantity, today)),
                    Cell::Empty,
                    None,
                );
            }
        }
        let to = to.map(|(place, _)| place);
        for index in prefix
            .parcels
            .live()
            .filter(|&index| prefix.parcels.tie[index] != Sym(0))
        {
            let key = prefix.positions[prefix.parcels.position[index] as usize].key;
            if !scope.owns(key.place.title())
                || valuation::liquidity(book, key.place, key.unit, today) != Some(Liquidity::Cash)
            {
                continue;
            }
            let quantity = scope.quantity(
                key.place.title(),
                Quantity::new(prefix.parcels.quantity[index], key.unit),
            )?;
            add(tied.entry(prefix.parcels.tie[index]).or_default(), quantity)?;
        }
        let in_hand = basket(book, prefix, &hands, today)?;
        let mut available = Some(in_hand);
        line(
            &mut table,
            "Money in hand",
            money(Some(in_hand)),
            Cell::Empty,
            None,
        );
        for (entity, quantities) in tied {
            let amount = basket(book, prefix, &quantities, today)?;
            reserve(&mut available, amount)?;
            line(
                &mut table,
                format!("Held for {}", book.text(entity)),
                money(Some(-amount)),
                Cell::Empty,
                None,
            );
        }
        for payment in &prefix.payments {
            if payment.remaining() <= Money::ZERO {
                continue;
            }
            let event = payment.event();
            // The reserve follows the real outgoing operand after cumulative
            // allocation; its scalar payment budget can use the other unit.
            let from = Place::Account(book.custody(event.from)?);
            let outgoing = payment.pending_outgoing(|unit| book.precision(unit))?;
            if !scope.owns(from.title())
                || valuation::liquidity(book, from, outgoing.unit(), today) != Some(Liquidity::Cash)
            {
                continue;
            }
            let Some(quantity) = outgoing.known() else {
                available = None;
                table.diagnostics.push(Diagnostic::error(Code::Inference, event.location,
                    format!("pending outgoing {} amount is unknown; available total cannot be determined", book.text(outgoing.unit()))));
                continue;
            };
            let quantity = scope.quantity(from.title(), quantity)?;
            let Some(amount) = value(book, prefix, quantity, event.day) else {
                continue;
            };
            reserve(&mut available, amount)?;
            line(
                &mut table,
                format!("Pending {} to {}", event.day, book.text(event.to)),
                money(Some(-amount)),
                Cell::Empty,
                Some((event.anchor, event.location)),
            );
        }
        let soon = today.add_days(30).unwrap_or(Day::MAX);
        for effect in observed
            .effects
            .iter()
            .filter(|effect| effect.day <= today && scope.owns(effect.owner))
        {
            let Some((to, due)) = effect
                .owed()
                .filter(|(_, due)| *due >= today && *due <= soon)
            else {
                continue;
            };
            let Some(amount) = value(book, prefix, effect.quantity, today) else {
                continue;
            };
            reserve(&mut available, amount)?;
            line(
                &mut table,
                format!(
                    "{} to {} by {}",
                    book.text(effect.purpose),
                    book.text(to),
                    due
                ),
                money(Some(-amount)),
                Cell::Empty,
                Some((effect.anchor, effect.location)),
            );
        }
        for row in super::claim_rows::iter(scope, prefix) {
            let row = row.map_err(|(code, _)| code)?;
            let due = row.terms.and_then(|terms| terms.due);
            if row.place.is_debt(book) {
                if let Some(due) = due.filter(|due| *due >= today && *due <= soon)
                    && let Some(amount) = value(book, prefix, row.remaining, today)
                {
                    reserve(&mut available, amount)?;
                    line(
                        &mut table,
                        format!("{} by {}", book.text(row.party), due),
                        money(Some(-amount)),
                        Cell::Empty,
                        Some((
                            prefix.parcels.origin[row.claim.parcel.index()],
                            row.terms
                                .map_or(row.claim.source.location, |terms| terms.location),
                        )),
                    );
                }
            } else {
                line(
                    &mut table,
                    format!(
                        "Coming in: {}{}",
                        book.text(row.party),
                        due.map_or(String::new(), |due| format!(" by {due}"))
                    ),
                    amount(book, row.remaining),
                    Cell::Empty,
                    Some((
                        prefix.parcels.origin[row.claim.parcel.index()],
                        row.terms
                            .map_or(row.claim.source.location, |terms| terms.location),
                    )),
                );
            }
        }
        line(
            &mut table,
            "Available to spend",
            Cell::Empty,
            money(available),
            None,
        );
        let mut draws = Vec::new();
        for position in &prefix.positions {
            let key = position.key;
            let Some(Liquidity::Slow(span)) =
                valuation::liquidity(book, key.place, key.unit, today)
            else {
                continue;
            };
            if !matches(key.place.label()) {
                continue;
            }
            let owners = book.ownership.owners_of(key.place.title());
            let selected = owners
                .iter()
                .filter(|share| scope.includes(share.owner) && *share.share.numer() != 0)
                .count();
            for owner in owners.iter().filter(|share| scope.includes(share.owner)) {
                let amount = book.ownership.scoped(
                    key.place.title(),
                    position.balance,
                    book.precision(key.unit),
                    |name| name == owner.owner,
                )?;
                if amount.is_zero() {
                    continue;
                }
                let quantity = Quantity::new(amount, key.unit);
                draws.push((
                    key.place,
                    owner.owner,
                    quantity,
                    span,
                    value(book, prefix, quantity, today),
                    book.last_touching(key.place),
                    selected > 1,
                ));
            }
        }
        // Cash-only/no-destination/unpriced/no-source reports need no future
        // baseline suffix. Each priced concrete trial shares this same prefix.
        let baseline = if to.is_some()
            && draws
                .iter()
                .any(|(_, _, _, _, value, source, _)| value.is_some() && source.is_some())
        {
            match branch.with_movement(None, |future| owing(book, future, scope, today)) {
                Ok(owing) => Some(owing?),
                Err(TrialError::Unavailable(diagnostic)) => {
                    table.diagnostics.push(diagnostic);
                    None
                }
                Err(TrialError::Blocked(diagnostic)) => return Err(diagnostic.code),
            }
        } else {
            Some(Owing::new())
        };
        let any_draws = !draws.is_empty();
        let mut values = Money::ZERO;
        let mut costs = Some(Money::ZERO);
        for (place, owner, quantity, span, worth, source, shared) in draws {
            let mut cost = baseline.as_ref().map(|_| Money::ZERO);
            let mut because = if baseline.is_some() {
                String::new()
            } else {
                "future baseline obligations cannot be valued".into()
            };
            let mut blocked = false;
            if worth.is_none() {
                because = format!(
                    "no price for {} {}: a withdrawal cannot be valued",
                    quantity.value,
                    book.text(quantity.unit)
                );
            } else if let (Some(to), Some(source), Some(worth)) = (to, source, worth)
                && let Some(event) = hypothetical(
                    book,
                    source,
                    today,
                    (place.label(), to.label()),
                    quantity,
                    Quantity::new(worth, book.base),
                    owner,
                )
            {
                match branch.with_movement(Some(&event), |future| {
                    owing(book, future, scope, today).and_then(|candidate| {
                        baseline
                            .as_ref()
                            .map(|baseline| drivers(baseline, &candidate, owner))
                            .transpose()
                    })
                }) {
                    Err(TrialError::Blocked(diagnostic)) => {
                        blocked = true;
                        because = format!(
                            "blocked: {}",
                            diagnostic.message.lines().next().unwrap_or_default()
                        );
                    }
                    Err(TrialError::Unavailable(diagnostic)) => {
                        cost = None;
                        because = format!(
                            "withdrawal cost is unavailable: {}",
                            diagnostic.message.lines().next().unwrap_or_default()
                        );
                        table.diagnostics.push(diagnostic);
                    }
                    Ok(lines) => {
                        let lines = lines?;
                        cost = lines
                            .as_ref()
                            .map(|lines| {
                                lines.iter().try_fold(Money::ZERO, |total, (_, amount)| {
                                    total.checked_add(*amount).ok_or(Code::Overflow)
                                })
                            })
                            .transpose()?;
                        if let Some(lines) = lines.filter(|lines| !lines.is_empty()) {
                            because = format!(
                                "driven by {}",
                                lines
                                    .iter()
                                    .take(3)
                                    .map(|(name, amount)| format!(
                                        "{} {} {}",
                                        book.text(*name),
                                        amount,
                                        book.text(book.base)
                                    ))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            );
                        }
                    }
                }
            }
            let reachable = worth.filter(|_| to.is_some() && !blocked);
            if let Some(value) = reachable {
                values = values.checked_add(value).ok_or(Code::Overflow)?;
                costs = costs
                    .zip(cost)
                    .map(|(total, cost)| total.checked_add(cost).ok_or(Code::Overflow))
                    .transpose()?;
            }
            let label = if shared {
                format!(
                    "{} · {}",
                    holding_label(book, place, quantity),
                    book.text(owner)
                )
                .into()
            } else {
                holding_label(book, place, quantity)
            };
            let liquid = if span == crate::scalar::Span::default() {
                "now".to_owned()
            } else {
                span.to_string()
            };
            table.push(
                [
                    label,
                    Cell::from(liquid),
                    money(worth),
                    money(cost.filter(|cost| *cost != Money::ZERO)),
                    money(
                        reachable
                            .zip(cost)
                            .map(|(value, cost)| value.checked_sub(cost).ok_or(Code::Overflow))
                            .transpose()?,
                    ),
                    Cell::from(because),
                ],
                source.map(|source| source.header.anchor),
                source.map(|source| source.header.location),
            );
        }
        if any_draws {
            table.push(
                [
                    Cell::from("If everything were drawn today"),
                    Cell::Empty,
                    money(Some(values)),
                    money(costs),
                    money(
                        costs
                            .map(|costs| values.checked_sub(costs).ok_or(Code::Overflow))
                            .transpose()?,
                    ),
                    Cell::Empty,
                ],
                None,
                None,
            );
        }
        Ok(())
    })();
    if let Err(code) = result {
        table
            .diagnostics
            .push(report_error(code, Location::default()));
    }
    table
}
