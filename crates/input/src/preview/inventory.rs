use super::*;
use axiom_kernel::{Book, Sym, ledger::Place, provenance::SourceTemplate};

#[derive(Clone, Copy)]
pub(super) struct Bound {
    pub account: Sym,
    pub unit: Sym,
    pub party: Option<Sym>,
    pub via: Option<Sym>,
    pub code: BankId,
    pub original: Option<axiom_kernel::Quantity>,
    pub purpose: Option<Sym>,
}
pub(super) struct Binding {
    pub account: Sym,
    pub unit: Sym,
}
impl Binding {
    pub fn new(
        book: &Book,
        record: &Record<'_>,
        statement_unit: Option<&str>,
        account: Option<&str>,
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
        let unit = record
            .unit
            .as_deref()
            .or(statement_unit)
            .or_else(|| book.property(account, "unit"))
            .unwrap_or(book.text(book.base()));
        let unit = book
            .names()
            .get(unit)
            .filter(|name| book.commodities().contains_key(name))
            .with_context(|| format!("unknown statement unit `{unit}`"))?;
        Ok(Self { account, unit })
    }
}
impl Bound {
    pub fn new(
        book: &Book,
        record: &Record<'_>,
        binding: Binding,
        occurrences: &mut BTreeMap<[u8; 32], u32>,
    ) -> Result<Self> {
        let Binding { account, unit } = binding;
        header(record)?;
        let place = book.text(account);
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
            party: None,
            via: None,
            code: BankId::from(hash.finalize()),
            purpose: None,
            original: record
                .original
                .as_ref()
                .map(|original| {
                    let unit = book
                        .names()
                        .get_in(axiom_kernel::Namespace::Value, &original.unit)
                        .filter(|name| book.commodities().contains_key(name))
                        .context("unknown original currency")?;
                    ensure!(
                        original.amount.is_zero()
                            || original.amount.is_sign_negative()
                                == record.amount.is_sign_negative(),
                        "original amount changed bank direction"
                    );
                    ensure!(
                        original.amount.normalize().scale() <= book.precision(unit),
                        "original amount exceeds currency precision"
                    );
                    Ok(axiom_kernel::Quantity {
                        value: original.amount,
                        unit,
                    })
                })
                .transpose()?,
        })
    }
    pub fn candidates(
        self,
        record: &Record<'_>,
    ) -> impl Iterator<Item = axiom_kernel::Quantity> + use<> {
        std::iter::once(axiom_kernel::Quantity {
            value: record.amount,
            unit: self.unit,
        })
        .chain(
            self.original
                .filter(|q| q.value != record.amount || q.unit != self.unit),
        )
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
    book.definitions()
        .get(&name)
        .is_some_and(|definition| definition.sort == Sort::Account)
}
#[derive(Clone, Copy)]
pub(super) enum Target {
    Bank(BankId),
    Itemized(BankId),
    Authored(Sym),
}
pub(super) enum Plan {
    Motion { row: usize, motion: Motion },
    Settle { row: usize, target: Target },
    Assert { row: usize, value: Money },
}
impl Plan {
    fn row(&self) -> usize {
        match *self {
            Self::Motion { row, .. } | Self::Settle { row, .. } | Self::Assert { row, .. } => row,
        }
    }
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
    fn new(rows: &[Bound], records: &Records<'_>) -> Self {
        let mut keys: Vec<_> = rows
            .iter()
            .zip(records.iter())
            .flat_map(|(row, r)| {
                row.candidates(&r)
                    .filter(|q| !q.value.is_zero())
                    .map(|q| (row.account, q.unit, q.value))
            })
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
#[derive(Clone, Copy)]
pub(super) struct NativeMatch {
    pub motion: Motion,
    pub evidence: usize,
}
pub(super) struct Inventory {
    slots: Vec<Slot>,
    authorities: Vec<(Motion, Option<Sym>)>,
    proposed: BTreeMap<Key, usize>,
    extra_codes: Vec<(Motion, BankId)>,
    claim_codes: Vec<(usize, Sym)>,
}
impl Inventory {
    pub fn new(
        snapshot: &Snapshot,
        rows: &[Bound],
        records: &Records<'_>,
        identities: &mut Identities,
    ) -> Self {
        let book = snapshot.book();
        let wanted = Wanted::new(rows, records);
        let mut inventory = Self {
            slots: Vec::new(),
            authorities: Vec::new(),
            proposed: BTreeMap::new(),
            extra_codes: Vec::new(),
            claim_codes: Vec::new(),
        };
        if wanted.keys.is_empty() {
            return inventory;
        }
        let run = snapshot.run();
        for motion in run.motions(book) {
            let posted = motion.posting;
            let Some(SourceTemplate::Event(event)) = motion.template else {
                continue;
            };
            let (Place::Account(from), Place::Account(to)) = (posted.from, posted.to) else {
                continue;
            };
            if motion.amounts().complete().is_none() {
                // The known side is already posted. Reserve only that actual
                // observed side, and require explicit reconciliation rather than
                // proposing another payment or inventing its counterpart.
                for (account, amount, side) in
                    [(from, motion.outgoing(), 1), (to, motion.incoming(), 2)]
                {
                    let Some(quantity) = amount.known() else {
                        continue;
                    };
                    let signed = if side == 1 {
                        -quantity.value
                    } else {
                        quantity.value
                    };
                    if is_account(book, account)
                        && wanted.wants(account, quantity.unit, signed, posted.day)
                    {
                        let motion = identities.authored(event.anchor, Identity::Manual);
                        inventory.slots.push(Slot {
                            key: Key {
                                account,
                                unit: quantity.unit,
                                amount: signed,
                                day: posted.day,
                                motion,
                            },
                            side,
                            written: (event.location.file, event.location.span.start),
                        });
                    }
                }
                continue;
            }
            if event.action != Action::Transfer || event.received.is_some() {
                continue;
            }
            let Some(quantity) = motion.outgoing().known() else {
                continue;
            };
            let money = MoneyBasics {
                from,
                to,
                amount: quantity.value,
                received: None,
                fee: None,
                unit: quantity.unit,
            };
            if !inventory.wanted(book, &wanted, money, event.day) {
                continue;
            }
            let identity = Identity::authored(book, event);
            let motion = identities.authored(event.anchor, identity);
            inventory.sides(book, &wanted, money, event, motion);
        }
        // A new settlement must name one eligible source, rather than silently
        // multicast to another pending source that the statement did not match.
        let mut aliases: Vec<_> = book
            .events()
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
                received: None,
                fee: None,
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
                Identity::authored(book, event)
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
        records: &Records<'_>,
        identities: &Identities,
    ) -> Result<Vec<Option<NativeMatch>>> {
        let mut matched = vec![None; rows.len()];
        if self.slots.is_empty() {
            return Ok(matched);
        }
        let mut by_id: Vec<_> = (0..rows.len()).collect();
        by_id.sort_unstable_by_key(|&i| (rows[i].code, i));
        let mut representative = vec![0; rows.len()];
        for group in by_id.chunk_by(|&a, &b| rows[a].code == rows[b].code) {
            let evidence = group
                .iter()
                .copied()
                .find(|&row| rows[row].original.is_some())
                .unwrap_or(group[0]);
            for &row in group {
                representative[row] = evidence;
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
        order.sort_by_key(|&i| records.at(i).date);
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
                let record = &records.at(index);
                'candidates: for candidate in row.candidates(record) {
                    for &offset in offsets {
                        let day = record.date.epoch_days().saturating_add(offset);
                        let start = self.slots.partition_point(|slot| {
                            (
                                slot.key.account,
                                slot.key.unit,
                                slot.key.amount,
                                slot.key.day.epoch_days(),
                            ) < (row.account, candidate.unit, candidate.value, day)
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
                        ) == (row.account, candidate.unit, candidate.value, day)
                        {
                            matched[index] = Some(NativeMatch {
                                motion: slot.key.motion,
                                evidence: index,
                            });
                            next[live] = available(&mut next, live + 1);
                            break 'candidates;
                        }
                    }
                }
            }
        }
        for index in 0..matched.len() {
            matched[index] = matched[representative[index]];
        }
        Ok(matched)
    }
    pub fn claim_code(&mut self, row: usize, code: Sym) {
        self.claim_codes.push((row, code));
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
        records: &Records<'_>,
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
            let origin = &records.at(first);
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
        records: &Records<'_>,
        mut plans: Vec<Plan>,
    ) -> Result<String> {
        use std::io::Write;
        self.extra_codes.sort_by_key(|(motion, _)| *motion);
        plans.sort_by_key(|plan| records.at(plan.row()).date);
        let mut output = Vec::new();
        for plan in plans {
            match plan {
                Plan::Assert { row, value } => write!(
                    output,
                    "{} {} = {value} {}",
                    records.at(row).date,
                    book.text(rows[row].account),
                    book.text(rows[row].unit)
                )?,
                Plan::Settle { row, target } => {
                    let record = records.at(row);
                    match target {
                        Target::Bank(code) => write!(
                            output,
                            "{} {code} settled {} {}",
                            record.date,
                            record.amount.abs(),
                            book.text(rows[row].unit)
                        )?,
                        Target::Itemized(code) => write!(output, "{} {code} settled", record.date)?,
                        Target::Authored(code) => {
                            write!(output, "{} {} settled", record.date, book.text(code))?;
                        }
                    }
                }
                Plan::Motion { row, motion } => {
                    let bound = rows[row];
                    let record = records.at(row);
                    let other = bound
                        .party
                        .or(bound.via)
                        .map_or("?", |name| book.text(name));
                    let arrow = if record.amount.is_sign_negative() {
                        "->"
                    } else {
                        "<-"
                    };
                    let (open, close) = if record.pending { ("(", ")") } else { ("", "") };
                    write!(
                        output,
                        "{} {} {arrow} {other} {open}{} {}{close} ",
                        record.date,
                        book.text(bound.account),
                        header(&record)?,
                        book.text(bound.unit)
                    )?;
                    if let Some(purpose) = bound.purpose {
                        write!(output, "#{} ", book.text(purpose))?;
                        if let Some(object) = record.object.as_deref() {
                            ensure!(
                                valid_identifier(object),
                                "category object needs an Axiom name"
                            );
                            write!(output, "of {object} ")?;
                        }
                    }
                    let memo = record.memo.as_ref();
                    let prefix = record
                        .party
                        .as_deref()
                        .filter(|name| bound.party.is_none() && !memo.contains(name));
                    let separator = if prefix.is_some() && !memo.is_empty() {
                        " "
                    } else {
                        ""
                    };
                    serde::Serializer::collect_str(
                        &mut serde_json::Serializer::new(&mut output),
                        &format_args!("{}{}{memo}", prefix.unwrap_or(""), separator),
                    )?;
                    write!(output, " {}", bound.code)?;
                    if let (Some(party), Some(via)) = (bound.party, bound.via)
                        && party != via
                    {
                        write!(output, " via {}", book.text(via))?;
                    }
                    let codes = &self.claim_codes
                        [self.claim_codes.partition_point(|(index, _)| *index < row)..];
                    let codes = &codes[..codes.partition_point(|(index, _)| *index == row)];
                    if let Some(code) = record.code.as_deref() {
                        let canonical =
                            codes
                                .iter()
                                .map(|(_, code)| book.text(*code))
                                .find(|known| {
                                    known
                                        .trim_start_matches('^')
                                        .eq_ignore_ascii_case(code.trim_start_matches('^'))
                                });
                        let normalized = canonical.map_or_else(
                            || Cow::Owned(code.trim().trim_start_matches('^').to_ascii_lowercase()),
                            |code| Cow::Borrowed(code.trim_start_matches('^')),
                        );
                        if valid_identifier(&normalized) {
                            write!(output, " ^{normalized}")?;
                        }
                    }
                    for (_, code) in codes {
                        if record.code.as_deref().is_none_or(|own| {
                            !own.trim_start_matches('^')
                                .eq_ignore_ascii_case(book.text(*code).trim_start_matches('^'))
                        }) {
                            write!(output, " {}", book.text(*code))?;
                        }
                    }
                    let start = self
                        .extra_codes
                        .partition_point(|(known, _)| *known < motion);
                    for (_, code) in self.extra_codes[start..]
                        .iter()
                        .take_while(|(known, _)| *known == motion)
                    {
                        write!(output, " {code}")?;
                    }
                    if let Some(fee) = record.fee.filter(|fee| !fee.is_zero()) {
                        let sign = if record.amount.is_sign_negative() {
                            '+'
                        } else {
                            '-'
                        };
                        write!(
                            output,
                            "\n  {sign} {} {} #fees",
                            fee.abs(),
                            book.text(bound.unit)
                        )?;
                    }
                }
            }
            output.push(b'\n');
        }
        Ok(String::from_utf8(output)?)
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

/// A fee is itemized under the gross source; the observation retains its net.
fn header(record: &Record<'_>) -> Result<Money> {
    let net = record.amount.abs();
    let Some(fee) = record.fee.filter(|fee| !fee.is_zero()).map(|fee| fee.abs()) else {
        return Ok(net);
    };
    let gross = if record.amount.is_sign_negative() {
        net.checked_sub(fee)
    } else {
        net.checked_add(fee)
    }
    .context("fee and net amount overflow")?;
    ensure!(gross >= Money::ZERO, "fee exceeds outgoing net amount");
    ensure!(
        record.gross.is_none_or(|written| written.abs() == gross),
        "gross, fee and net amounts disagree"
    );
    Ok(record.gross.map_or(gross, |written| written.abs()))
}
