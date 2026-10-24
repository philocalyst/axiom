use super::*;
use axiom_kernel::{Anchor, Book, Sym};

#[derive(Clone, Copy)]
pub(super) struct Bound {
    pub account: Sym,
    pub unit: Sym,
    pub party: Option<Sym>,
    pub via: Option<Sym>,
    pub code: BankId,
}
impl Bound {
    pub fn new(
        book: &Book,
        record: &Record<'_>,
        statement_unit: Option<&str>,
        account: Option<&str>,
        occurrences: &mut BTreeMap<[u8; 32], u32>,
    ) -> Result<Self> {
        let place = record
            .route
            .as_deref()
            .or(record.account.as_deref())
            .or(account)
            .context("statement needs an Axiom account; use --account or --source")?;
        let account = book
            .resolve_name(place, Some(record.date))
            .map_err(|code| anyhow::anyhow!("statement account `{place}`: {code:?}"))?
            .filter(|name| is_account(book, *name))
            .context("statement account is not declared")?;
        let place = book.text(account);
        let unit = record
            .unit
            .as_deref()
            .or(statement_unit)
            .or_else(|| book.property(account, "unit"))
            .unwrap_or(book.text(book.base));
        let unit = book
            .names
            .get(unit)
            .filter(|name| book.commodities.contains_key(name))
            .with_context(|| format!("unknown statement unit `{unit}`"))?;
        ensure!(
            [
                Some(record.amount),
                record.balance,
                record.gross,
                record.fee
            ]
            .into_iter()
            .flatten()
            .all(|amount| amount.normalize().scale() <= book.precision(unit)),
            "amount {} exceeds {} precision",
            record.amount,
            book.text(unit)
        );
        let named = |text: &str| {
            recognize(book, text, record.date)
                .and_then(|name| book.names.get(name))
                .filter(|name| *name != account)
        };
        let party = record.party.as_deref().and_then(named);
        let via = record.via.as_deref().and_then(named);
        let mut hash = if let Some(id) = record.id.as_deref() {
            identity_hash(["id", place, id, "", "", "", ""])
        } else {
            let day = record.date.to_string();
            let value = record.amount.normalize().to_string();
            identity_hash([
                "row",
                place,
                &day,
                record.party.as_deref().unwrap_or(""),
                &value,
                book.text(unit),
                &record.memo,
            ])
        };
        if record.id.is_none() {
            let ordinal = occurrences.entry(*hash.finalize().as_bytes()).or_default();
            hash.update(&ordinal.to_le_bytes());
            *ordinal += 1;
        }
        Ok(Self {
            account,
            unit,
            party,
            via,
            code: BankId::from(hash.finalize()),
        })
    }
    pub fn describe(self, record: &Record<'_>, book: &Book) -> String {
        format!(
            "statement identity `{}`, record {}: {} {} at {}",
            self.code,
            record.row,
            record.amount,
            book.text(self.unit),
            book.text(self.account)
        )
    }
    pub fn other(self) -> Sym {
        self.party.or(self.via).unwrap_or(Sym(0))
    }
}
fn is_account(book: &Book, name: Sym) -> bool {
    book.definitions
        .get(&name)
        .is_some_and(|definition| definition.sort == Sort::Account)
}
#[derive(Clone, Copy)]
pub(super) enum Target {
    Bank(BankId),
    Authored(Sym),
}
pub(super) enum Plan {
    Motion { row: usize, motion: Motion },
    Settle { row: usize, target: Target },
}
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Key {
    account: Sym,
    unit: Sym,
    amount: Money,
    day: Day,
    motion: Motion,
}
#[derive(Clone, Copy)]
struct Slot {
    key: Key,
    side: u8,
    written: (u32, u32),
}
struct Wanted {
    keys: Vec<(Sym, Sym, Money)>,
    first: i32,
    last: i32,
}
impl Wanted {
    fn new(rows: &[Bound], records: &[Record<'_>]) -> Self {
        let mut keys: Vec<_> = rows
            .iter()
            .zip(records)
            .filter(|(_, r)| !r.amount.is_zero())
            .map(|(row, r)| (row.account, row.unit, r.amount))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        Self {
            keys,
            first: records
                .iter()
                .map(|r| r.date.epoch_days())
                .min()
                .unwrap_or(0)
                .saturating_sub(3),
            last: records
                .iter()
                .map(|r| r.date.epoch_days())
                .max()
                .unwrap_or(0)
                .saturating_add(3),
        }
    }
    fn wants(&self, account: Sym, unit: Sym, amount: Money, day: Day) -> bool {
        (self.first..=self.last).contains(&day.epoch_days())
            && self.keys.binary_search(&(account, unit, amount)).is_ok()
    }
}
pub(super) struct Inventory {
    slots: Vec<Slot>,
    authorities: Vec<(Motion, Option<Sym>)>,
    proposed: BTreeMap<Key, usize>,
    extra_codes: Vec<(Motion, BankId)>,
}
impl Inventory {
    pub fn new(
        snapshot: &Snapshot,
        rows: &[Bound],
        records: &[Record<'_>],
        identities: &mut Identities,
    ) -> Self {
        let book = snapshot.book();
        let wanted = Wanted::new(rows, records);
        let mut inventory = Self {
            slots: Vec::new(),
            authorities: Vec::new(),
            proposed: BTreeMap::new(),
            extra_codes: Vec::new(),
        };
        if wanted.keys.is_empty() {
            return inventory;
        }
        let run = snapshot.run();
        let mut order: Vec<_> = (0..book.events.len()).collect();
        order.sort_unstable_by_key(|&i| book.events[i].anchor);
        let source = |anchor: Anchor| {
            order
                .binary_search_by_key(&anchor, |&i| book.events[i].anchor)
                .ok()
                .map(|i| &book.events[order[i]])
        };
        for posted in &run.postings {
            let direct = source(posted.anchor);
            let event = match direct {
                Some(event) if matches!(event.action, Action::Settle | Action::Returned) => {
                    posted.cause.and_then(source)
                }
                other => other,
            };
            let Some(event) =
                event.filter(|e| e.action == Action::Transfer && e.received.is_none())
            else {
                continue;
            };
            let money = MoneyBasics {
                from: posted.from,
                to: posted.to,
                amount: posted.quantity.value,
                unit: posted.quantity.unit,
            };
            if !inventory.wanted(book, &wanted, money, event.day) {
                continue;
            }
            let identity = Identity::authored(event);
            let motion = identities.authored(event.anchor, identity);
            inventory.sides(book, &wanted, money, event, motion);
        }
        // A new settlement must name one eligible source, rather than silently
        // multicast to another pending source that the statement did not match.
        let mut aliases: Vec<_> = book
            .events
            .iter()
            .filter(|event| {
                event.mode == Mode::Pending
                    && matches!(
                        event.action,
                        Action::Transfer
                            | Action::Exchange
                            | Action::Compound(_)
                            | Action::Keep
                            | Action::Installment(_)
                    )
            })
            .flat_map(|event| event.codes.iter().map(move |code| (*code, event.anchor)))
            .collect();
        aliases.sort_unstable();
        aliases.dedup();
        for payment in &run.payments {
            let event = payment.event();
            if event.mode != Mode::Pending
                || event.action != Action::Transfer
                || event.received.is_some()
                || payment.voided()
            {
                continue;
            }
            let Some(quantity) = event.quantity else {
                continue;
            };
            let money = MoneyBasics {
                from: event.from,
                to: event.to,
                amount: quantity.value,
                unit: quantity.unit,
            };
            if !inventory.wanted(book, &wanted, money, event.day)
                && !inventory.wanted(
                    book,
                    &wanted,
                    MoneyBasics {
                        amount: payment.remaining(),
                        ..money
                    },
                    event.day,
                )
            {
                continue;
            }
            let identity = if payment.settled().is_zero() {
                Identity::authored(event)
            } else {
                Identity::Manual
            };
            let motion = identities.authored(event.anchor, identity);
            if payment.remaining() > Money::ZERO {
                inventory.sides(book, &wanted, money, event, motion);
                if payment.settled() > Money::ZERO {
                    inventory.sides(
                        book,
                        &wanted,
                        MoneyBasics {
                            amount: payment.remaining(),
                            ..money
                        },
                        event,
                        motion,
                    );
                }
                let code = event.codes.iter().copied().find(|code| {
                    let start = aliases.partition_point(|(known, _)| known < code);
                    let end = aliases.partition_point(|(known, _)| known <= code);
                    end - start == 1
                });
                inventory.authorities.push((motion, code));
            }
        }
        inventory.slots.sort_unstable_by_key(|slot| {
            (
                slot.key.account,
                slot.key.unit,
                slot.key.amount,
                slot.key.day,
                slot.written,
                slot.key.motion,
            )
        });
        inventory.slots.dedup_by_key(|slot| slot.key);
        inventory
            .authorities
            .sort_unstable_by_key(|(motion, _)| *motion);
        inventory
    }
    fn wanted(&self, book: &Book, wanted: &Wanted, money: MoneyBasics, day: Day) -> bool {
        !money.amount.is_zero()
            && money.from != money.to
            && [(money.from, -money.amount), (money.to, money.amount)]
                .iter()
                .any(|&(account, amount)| {
                    is_account(book, account) && wanted.wants(account, money.unit, amount, day)
                })
    }
    fn sides(
        &mut self,
        book: &Book,
        wanted: &Wanted,
        money: MoneyBasics,
        event: &axiom_kernel::Event,
        motion: Motion,
    ) {
        let day = event.day;
        for (account, amount, side) in [(money.from, -money.amount, 1), (money.to, money.amount, 2)]
        {
            if is_account(book, account) && wanted.wants(account, money.unit, amount, day) {
                self.slots.push(Slot {
                    key: Key {
                        account,
                        unit: money.unit,
                        amount,
                        day,
                        motion,
                    },
                    side,
                    written: (event.location.file, event.location.span.start),
                });
            }
        }
    }
    pub fn native(
        &mut self,
        rows: &[Bound],
        records: &[Record<'_>],
        identities: &Identities,
    ) -> Result<Vec<Option<Motion>>> {
        let mut matched = vec![None; rows.len()];
        if self.slots.is_empty() {
            return Ok(matched);
        }
        let mut by_id: Vec<_> = (0..rows.len()).collect();
        by_id.sort_unstable_by_key(|&i| (rows[i].code, i));
        let mut representative = vec![0; rows.len()];
        for group in by_id.chunk_by(|&a, &b| rows[a].code == rows[b].code) {
            for &row in group {
                representative[row] = group[0];
            }
        }
        let mut reserved = vec![0u8; identities.motions.len()];
        for row in rows {
            if let Some(motion) = identities.get(&row.code)?
                && let Identity::Observed { money, .. } = identities.motions[motion.index()]
            {
                reserved[motion.index()] |= if row.account == money.from {
                    1
                } else if row.account == money.to {
                    2
                } else {
                    0
                };
            }
        }
        let mut order: Vec<_> = (0..rows.len())
            .filter(|&i| representative[i] == i && !identities.bank.contains_key(&rows[i].code))
            .collect();
        order.sort_by_key(|&i| records[i].date);
        // Deleted slots point to their next live successor. Path compression
        // avoids rescanning thousands of already-consumed equal-price receipts.
        let mut next: Vec<_> = (0..=self.slots.len()).collect();
        for index in (0..self.slots.len()).rev() {
            let slot = self.slots[index];
            if reserved[slot.key.motion.index()] & slot.side != 0 {
                next[index] = next[index + 1];
            }
        }
        for offsets in [&[0][..], &[-1, 1, -2, 2, -3, 3][..]] {
            for &index in &order {
                if matched[index].is_some() {
                    continue;
                }
                let row = rows[index];
                let record = &records[index];
                for &offset in offsets {
                    let day = record.date.epoch_days().saturating_add(offset);
                    let start = self.slots.partition_point(|slot| {
                        (
                            slot.key.account,
                            slot.key.unit,
                            slot.key.amount,
                            slot.key.day.epoch_days(),
                        ) < (row.account, row.unit, record.amount, day)
                    });
                    let live = available(&mut next, start);
                    let Some(slot) = self.slots.get(live) else {
                        continue;
                    };
                    if (
                        slot.key.account,
                        slot.key.unit,
                        slot.key.amount,
                        slot.key.day.epoch_days(),
                    ) == (row.account, row.unit, record.amount, day)
                    {
                        matched[index] = Some(slot.key.motion);
                        next[live] = available(&mut next, live + 1);
                        break;
                    }
                }
            }
        }
        Ok(matched)
    }
    pub fn target(&self, motion: Motion) -> Result<Target> {
        self.authorities.binary_search_by_key(&motion,|(motion,_)|*motion).ok()
            .and_then(|i|self.authorities[i].1).map(Target::Authored)
            .context("native pending payment needs a settlement code unique to that source; reconcile it explicitly")
    }
    pub fn coalesce(
        &mut self,
        row: Bound,
        record: &Record<'_>,
        records: &[Record<'_>],
    ) -> Result<Option<Motion>> {
        let day = record.date.epoch_days();
        let from = Key {
            account: row.account,
            unit: row.unit,
            amount: record.amount,
            day: record.date.add_days(-3).unwrap_or(Day::MIN),
            motion: Motion::at(0),
        };
        let found = self
            .proposed
            .range(from..)
            .take_while(|(key, _)| {
                (key.account, key.unit, key.amount) == (row.account, row.unit, record.amount)
                    && key.day.epoch_days() <= day.saturating_add(3)
            })
            .min_by_key(|(key, _)| {
                (
                    (i64::from(key.day.epoch_days()) - i64::from(day)).abs(),
                    key.day,
                    key.motion,
                )
            })
            .map(|(key, first)| (*key, *first));
        if let Some((key, first)) = found {
            let origin = &records[first];
            let lifecycle_dates = (origin.pending && !record.pending && origin.date <= record.date)
                || (!origin.pending && record.pending && record.date <= origin.date);
            ensure!(
                key.day == record.date || lifecycle_dates,
                "opposite transfer observations have different bank dates; author the transfer explicitly before reconciling both identities"
            );
            self.proposed.remove(&key);
            self.extra_codes.push((key.motion, row.code));
            return Ok(Some(key.motion));
        }
        Ok(None)
    }
    pub fn propose(
        &mut self,
        book: &Book,
        row: Bound,
        record: &Record<'_>,
        motion: Motion,
        index: usize,
    ) {
        let other = row.other();
        if is_account(book, other) && !record.amount.is_zero() {
            self.proposed.insert(
                Key {
                    account: other,
                    unit: row.unit,
                    amount: -record.amount,
                    day: record.date,
                    motion,
                },
                index,
            );
        }
    }
    pub fn render(
        &mut self,
        book: &Book,
        rows: &[Bound],
        records: &[Record<'_>],
        plans: Vec<Plan>,
    ) -> Result<String> {
        self.extra_codes.sort_by_key(|(motion, _)| *motion);
        let mut lines = Vec::with_capacity(plans.len());
        for plan in plans {
            let (index, mut line) = match plan {
                Plan::Settle { row, target } => {
                    let record = &records[row];
                    let unit = book.text(rows[row].unit);
                    let line = match target {
                        Target::Bank(code) => format!(
                            "{} {code} settled {} {unit}",
                            record.date,
                            record.amount.abs()
                        ),
                        Target::Authored(code) => {
                            format!("{} {} settled", record.date, book.text(code))
                        }
                    };
                    (row, line)
                }
                Plan::Motion { row, motion } => {
                    let bound = rows[row];
                    let record = &records[row];
                    let other = bound
                        .party
                        .or(bound.via)
                        .map_or("?", |name| book.text(name));
                    let mut memo = Cow::Borrowed(record.memo.as_ref());
                    if bound.party.is_none()
                        && let Some(name) = record.party.as_deref()
                    {
                        if memo.is_empty() {
                            memo = Cow::Borrowed(name);
                        } else if !memo.contains(name) {
                            memo = Cow::Owned(format!("{name} {memo}"));
                        }
                    }
                    let arrow = if record.amount.is_sign_negative() {
                        "->"
                    } else {
                        "<-"
                    };
                    let (open, close) = if record.pending { ("(", ")") } else { ("", "") };
                    let mut line = format!(
                        "{} {} {arrow} {other} {open}{} {}{close} {} {}",
                        record.date,
                        book.text(bound.account),
                        record.amount.abs(),
                        book.text(bound.unit),
                        serde_json::to_string(&memo)?,
                        bound.code
                    );
                    if let (Some(party), Some(via)) = (bound.party, bound.via)
                        && party != via
                    {
                        line.push_str(&format!(" via {}", book.text(via)));
                    }
                    if let Some(code) = record.code.as_deref() {
                        let code = code.trim().trim_start_matches('^').to_ascii_lowercase();
                        if valid_identifier(&code) {
                            line.push_str(&format!(" ^{code}"));
                        }
                    }
                    let start = self
                        .extra_codes
                        .partition_point(|(known, _)| *known < motion);
                    for (_, code) in self.extra_codes[start..]
                        .iter()
                        .take_while(|(known, _)| *known == motion)
                    {
                        line.push_str(&format!(" {code}"));
                    }
                    (row, line)
                }
            };
            line.push('\n');
            lines.push((records[index].date, line));
        }
        lines.sort_by_key(|(day, _)| *day);
        Ok(lines.into_iter().map(|(_, line)| line).collect())
    }
}

fn available(next: &mut [usize], index: usize) -> usize {
    let mut root = index;
    while next[root] != root {
        root = next[root];
    }
    let mut at = index;
    while next[at] != at {
        let following = next[at];
        next[at] = root;
        at = following;
    }
    root
}
