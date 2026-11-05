mod closing;
mod inventory;
use super::*;
use axiom_kernel::provenance::BankId;
use inventory::{Binding, Bound, Inventory, Plan};

#[derive(serde::Serialize)]
pub struct InputMetadata {
    pub path: Option<String>,
    pub records: std::ops::Range<usize>,
    pub format: String,
    pub account: Option<String>,
    pub unit: Option<String>,
}
#[derive(serde::Serialize)]
pub struct Import {
    pub added: usize,
    pub duplicates: usize,
    pub text: String,
    /// Normalized observations stay reviewable even when recognition is unknown.
    pub records: Records<'static>,
    pub inputs: Vec<InputMetadata>,
}
#[derive(Clone, Copy)]
struct MoneyBasics {
    from: axiom_kernel::Sym,
    to: axiom_kernel::Sym,
    amount: Money,
    received: Option<Money>,
    fee: Option<Money>,
    unit: axiom_kernel::Sym,
}
impl MoneyBasics {
    fn observation(account: axiom_kernel::Sym, amount: Money, unit: axiom_kernel::Sym) -> Self {
        let outside = axiom_kernel::Sym(0);
        let (from, to) = if amount.is_sign_negative() {
            (account, outside)
        } else {
            (outside, account)
        };
        Self {
            from,
            to,
            amount: amount.abs(),
            received: None,
            fee: None,
            unit,
        }
    }
    fn signed_at(self, account: axiom_kernel::Sym) -> Option<Money> {
        match (self.from == account, self.to == account) {
            (true, false) => Some(-self.amount),
            (false, true) => Some(self.received.unwrap_or(self.amount)),
            _ => None,
        }
    }
}
#[derive(Clone, Copy)]
enum Phase {
    Pending {
        day: Day,
    },
    Posted {
        day: Day,
        pending_since: Option<Day>,
    },
}
impl Phase {
    fn of(record: &Record<'_>) -> Self {
        if record.pending {
            Self::Pending { day: record.date }
        } else {
            Self::Posted {
                day: record.date,
                pending_since: None,
            }
        }
    }
    fn observe(&mut self, record: &Record<'_>) -> Result<Observation> {
        match (*self, record.pending) {
            (Phase::Pending { day }, true) => {
                ensure!(record.date == day, "pending identity changed its date")
            }
            (Phase::Pending { day }, false) => {
                ensure!(
                    record.date >= day,
                    "posted observation precedes its pending origin"
                );
                *self = Phase::Posted {
                    day: record.date,
                    pending_since: Some(day),
                };
                return Ok(Observation::Settle);
            }
            (Phase::Posted { day, .. }, false) => {
                ensure!(record.date == day, "posted identity changed its date")
            }
            (Phase::Posted { day, pending_since }, true) => ensure!(
                record.date < day || pending_since == Some(record.date),
                "posted identity cannot become pending; only a consistent historical pending observation is accepted"
            ),
        }
        Ok(Observation::Duplicate)
    }
}
#[derive(Clone, Copy)]
enum Identity {
    Observed { money: MoneyBasics, phase: Phase },
    Manual,
    Ambiguous,
}
enum Observation {
    Duplicate,
    Settle,
}
impl Identity {
    fn new(record: &Record<'_>, account: axiom_kernel::Sym, unit: axiom_kernel::Sym) -> Self {
        let phase = Phase::of(record);
        let mut money = MoneyBasics::observation(account, record.amount, unit);
        money.fee = record.fee.map(|fee| fee.abs());
        Self::Observed { money, phase }
    }
    fn observe_native(&mut self, record: &Record<'_>, row: Bound) -> Result<Observation> {
        let Self::Observed { money, .. } = self else {
            bail!(
                "native payment has an unsupported or ambiguous lifecycle; reconcile it explicitly"
            )
        };
        ensure!(
            row.candidates(record)
                .any(|q| money.signed_at(row.account) == Some(q.value) && money.unit == q.unit),
            "conflicting signed amount, unit or account for statement identity"
        );
        self.advance_native(record)
    }
    fn advance_native(&mut self, record: &Record<'_>) -> Result<Observation> {
        let Self::Observed { phase, .. } = self else {
            bail!("native payment is unresolved; reconcile it explicitly")
        };
        if matches!(phase, Phase::Pending { .. }) && !record.pending {
            phase.observe(record)
        } else {
            Ok(Observation::Duplicate)
        }
    }
    fn authored(book: &axiom_kernel::Book, event: &axiom_kernel::Event) -> Self {
        let Some(quantity) = event.quantity else {
            return Self::Manual;
        };
        if !matches!(event.action, Action::Transfer | Action::Compound(_))
            || !event.unknown.is_empty()
            || event.received.is_some()
            || quantity.value.is_sign_negative()
        {
            return Self::Manual;
        }
        let phase = match event.mode {
            Mode::Pending => Phase::Pending { day: event.day },
            Mode::Posted => Phase::Posted {
                day: event.day,
                pending_since: None,
            },
            _ => return Self::Manual,
        };
        let mut money = MoneyBasics {
            from: event.from,
            to: event.to,
            amount: quantity.value,
            received: None,
            fee: None,
            unit: quantity.unit,
        };
        if let Action::Compound(flow) = event.action {
            let Ok(parts) = book.flows()[flow as usize].bind(
                event,
                book,
                |_, _| {
                    Err(axiom_kernel::flow::Error::Inventory(
                        axiom_kernel::Code::Inference,
                    ))
                },
                |_| None,
                |_, _| {
                    Err(axiom_kernel::flow::Error::Inventory(
                        axiom_kernel::Code::Inference,
                    ))
                },
            ) else {
                return Self::Manual;
            };
            let net = |account| {
                parts.iter().try_fold(Money::ZERO, |value, part| {
                    if part.quantity.unit != quantity.unit || part.received.is_some() {
                        return None;
                    }
                    let value = if part.from == account {
                        value.checked_sub(part.quantity.value)?
                    } else {
                        value
                    };
                    if part.to == account {
                        value.checked_add(part.quantity.value)
                    } else {
                        Some(value)
                    }
                })
            };
            let (Some(from), Some(to)) = (net(event.from), net(event.to)) else {
                return Self::Manual;
            };
            if from > Money::ZERO || to < Money::ZERO {
                return Self::Manual;
            }
            money.amount = -from;
            money.received = Some(to);
            money.fee = parts
                .iter()
                .filter(|part| {
                    part.part
                        .is_some_and(|part| book.text(part.attribution.purpose) == "fees")
                })
                .try_fold(Money::ZERO, |fee, part| {
                    fee.checked_add(part.quantity.value)
                });
            if money.fee.is_none() {
                return Self::Manual;
            }
        }
        Self::Observed { money, phase }
    }
    fn settled(self, event: &axiom_kernel::Event) -> Option<Self> {
        if event.action == Action::Settle
            && matches!(
                self,
                Self::Observed {
                    phase: Phase::Posted {
                        pending_since: None,
                        ..
                    },
                    ..
                }
            )
        {
            return Some(self);
        }

        let Self::Observed {
            money,
            phase: Phase::Pending { day },
        } = self
        else {
            return None;
        };
        (event.action == Action::Settle
            && event.day >= day
            && event
                .quantity
                .is_none_or(|q| q.value == money.amount && q.unit == money.unit))
        .then_some(Self::Observed {
            money,
            phase: Phase::Posted {
                day: event.day,
                pending_since: Some(day),
            },
        })
    }
    fn observe(
        &mut self,
        record: &Record<'_>,
        account: axiom_kernel::Sym,
        unit: axiom_kernel::Sym,
    ) -> Result<Observation> {
        let (money, phase) = match self {
            Self::Observed { money, phase } => (money, phase),
            Self::Manual => bail!(
                "statement identity has a manual or unsupported lifecycle; reconcile it explicitly"
            ),
            Self::Ambiguous => bail!(
                "statement identity has ambiguous authored code ownership; reconcile it explicitly"
            ),
        };
        ensure!(
            money.signed_at(account) == Some(record.amount) && money.unit == unit,
            "conflicting signed amount, unit or account for statement identity"
        );
        if let Some(fee) = record.fee {
            ensure!(
                money.fee.unwrap_or_default() == fee.abs(),
                "conflicting fee for statement identity"
            );
        }
        phase.observe(record)
    }
}
#[derive(Clone, Copy, Eq, Ord, PartialEq, PartialOrd)]
struct Motion(std::num::NonZeroUsize);
impl Motion {
    fn at(index: usize) -> Self {
        Self(std::num::NonZeroUsize::new(index + 1).unwrap())
    }
    fn index(self) -> usize {
        self.0.get() - 1
    }
}
#[derive(Clone, Copy)]
enum Owner {
    Motion(Motion),
    Ambiguous,
}
#[derive(Clone, Copy)]
struct NativeId(std::num::NonZeroUsize);
impl NativeId {
    fn index(self) -> usize {
        self.0.get() - 1
    }
}
struct NativeObservation {
    account: axiom_kernel::Sym,
    unit: axiom_kernel::Sym,
    amount: Money,
    phase: Phase,
    original: bool,
}
struct BankAlias {
    owner: Owner,
    // A native receipt's bank day can differ from the authored motion's day.
    native: Option<NativeId>,
}
#[derive(Default)]
struct Identities {
    motions: Vec<Identity>,
    bank: BTreeMap<BankId, BankAlias>,
    authored: BTreeMap<axiom_kernel::Anchor, Motion>,
    observations: Vec<NativeObservation>,
}
impl Identities {
    fn bind(&mut self, id: BankId, motion: Motion) {
        use std::collections::btree_map::Entry;
        match self.bank.entry(id) {
            Entry::Vacant(entry) => {
                entry.insert(BankAlias {
                    owner: Owner::Motion(motion),
                    native: None,
                });
            }
            Entry::Occupied(mut entry) => {
                // Repeated bank IDs are explicit conflicts, even if one source
                // repeats the same spelling. Never silently choose an owner.
                if let Owner::Motion(previous) = entry.get().owner {
                    self.motions[previous.index()] = Identity::Ambiguous;
                }
                self.motions[motion.index()] = Identity::Ambiguous;
                entry.insert(BankAlias {
                    owner: Owner::Ambiguous,
                    native: None,
                });
            }
        }
    }
    fn insert(&mut self, id: BankId, identity: Identity, remaining: usize) -> Motion {
        self.motions.reserve(remaining);
        let motion = Motion::at(self.motions.len());
        self.motions.push(identity);
        self.bind(id, motion);
        motion
    }
    fn get(&self, id: &BankId) -> Result<Option<Motion>> {
        match self.bank.get(id).map(|alias| alias.owner) {
            None => Ok(None),
            Some(Owner::Motion(motion)) => Ok(Some(motion)),
            Some(Owner::Ambiguous) => bail!(
                "statement identity `{id}` has duplicate or ambiguous authored bank-code ownership"
            ),
        }
    }
    fn observe(&mut self, id: BankId, record: &Record<'_>, row: Bound) -> Result<Observation> {
        let motion = self.get(&id)?.unwrap();
        if let Some(native) = self.bank[&id].native {
            let observation = &mut self.observations[native.index()];
            ensure!(
                observation.account == row.account
                    && observation.unit == row.unit
                    && observation.amount == record.amount,
                "conflicting signed amount, unit or account for native statement identity"
            );
            observation.phase.observe(record)?;
            if observation.original
                && let Some(original) = row.original
            {
                let Identity::Observed { money, .. } = self.motions[motion.index()] else {
                    bail!("native payment is unresolved; reconcile it explicitly")
                };
                ensure!(
                    money.unit == original.unit
                        && money.signed_at(row.account) == Some(original.value),
                    "conflicting original amount or currency for native statement identity"
                );
            }
            self.motions[motion.index()].advance_native(record)
        } else {
            self.motions[motion.index()].observe(record, row.account, row.unit)
        }
    }
    fn bind_native(
        &mut self,
        id: BankId,
        motion: Motion,
        record: &Record<'_>,
        row: Bound,
        remaining: usize,
    ) {
        self.observations.reserve(remaining);
        let native = NativeId(std::num::NonZeroUsize::new(self.observations.len() + 1).unwrap());
        let original = matches!(self.motions[motion.index()],Identity::Observed{money,..} if money.unit!=row.unit||money.signed_at(row.account)!=Some(record.amount));
        self.observations.push(NativeObservation {
            account: row.account,
            unit: row.unit,
            amount: record.amount,
            phase: Phase::of(record),
            original,
        });
        self.bank.insert(
            id,
            BankAlias {
                owner: Owner::Motion(motion),
                native: Some(native),
            },
        );
    }
    fn authored(&mut self, anchor: axiom_kernel::Anchor, identity: Identity) -> Motion {
        if let Some(&motion) = self.authored.get(&anchor) {
            return motion;
        }
        let motion = Motion::at(self.motions.len());
        self.motions.push(identity);
        self.authored.insert(anchor, motion);
        motion
    }
}
fn identities(snapshot: &Snapshot) -> Identities {
    let book = snapshot.book();
    let mut controls: Vec<_> = book
        .events()
        .iter()
        .filter(|event| {
            matches!(
                event.action,
                Action::Settle | Action::Void | Action::Returned
            )
        })
        .collect();
    controls.sort_by_key(|event| event.day);
    let mut controlled: Vec<_> = controls.iter().map(|event| event.from).collect();
    controlled.sort_unstable();
    controlled.dedup();
    let mut identities = Identities::default();
    // Only controlled spellings need edges. Their untracked movement sources
    // need small state rows too: one invalid member invalidates the whole group.
    let mut aliases = Vec::new();
    for event in book.events() {
        let mut motion = None;
        for id in event
            .codes
            .iter()
            .filter_map(|code| book.text(*code).parse::<BankId>().ok())
        {
            let owner = *motion.get_or_insert_with(|| {
                let owner = Motion::at(identities.motions.len());
                identities.motions.push(Identity::authored(book, event));
                owner
            });
            identities.bind(id, owner);
        }
        // Claim/assertion metadata can share a payment code without owning its
        // cash lifecycle. Unsupported movement shapes still count as owners.
        if motion.is_none()
            && !matches!(
                event.action,
                Action::Transfer
                    | Action::Exchange
                    | Action::Compound(_)
                    | Action::Keep
                    | Action::Installment(_)
            )
        {
            continue;
        }
        for code in event
            .codes
            .iter()
            .filter(|code| controlled.binary_search(code).is_ok())
        {
            let owner = *motion.get_or_insert_with(|| {
                let owner = Motion::at(identities.motions.len());
                identities.motions.push(Identity::authored(book, event));
                owner
            });
            aliases.push((*code, owner));
        }
        if let Some(owner) = motion {
            identities.authored.insert(event.anchor, owner);
        }
    }
    aliases.sort_unstable();
    aliases.dedup();
    for event in controls {
        let start = aliases.partition_point(|(code, _)| *code < event.from);
        let end = aliases.partition_point(|(code, _)| *code <= event.from);
        let owners = &aliases[start..end];
        // Lifecycle codes may multicast. Prove the complete full-settlement
        // group before changing any row; authored posted members are skipped.
        // At least one pending target is required; invalid groups stay manual.
        let valid = owners
            .iter()
            .all(|(_, owner)| identities.motions[owner.index()].settled(event).is_some())
            && owners.iter().any(|(_, owner)| {
                matches!(
                    identities.motions[owner.index()],
                    Identity::Observed {
                        phase: Phase::Pending { .. },
                        ..
                    }
                )
            });
        for (_, owner) in owners {
            let state = &mut identities.motions[owner.index()];
            *state = if valid {
                state.settled(event).unwrap()
            } else if matches!(state, Identity::Ambiguous) {
                Identity::Ambiguous
            } else {
                Identity::Manual
            };
        }
    }
    identities
}
/// Preview is the only journal generator. All input syntax and declaration routes
/// converge here. The existing snapshot's run supplies committed motion evidence;
/// the complete proposal is compiled but is not executed or persisted.
pub fn preview_statements<'a>(
    snapshot: &Snapshot,
    statements: impl IntoIterator<Item = Statement<'a>>,
    account: Option<&str>,
) -> Result<Import> {
    let book = snapshot.book();
    let mut identities = identities(snapshot);
    let mut occurrences = BTreeMap::<[u8; 32], u32>::new();
    let mut out = Import {
        added: 0,
        duplicates: 0,
        text: String::new(),
        records: Records::default(),
        inputs: Vec::new(),
    };
    let mut rows = Vec::new();
    let recognizer = crate::recognize::Recognizer::new(book)?;
    let mut scratch = crate::recognize::Scratch::default();
    let mut readings = Vec::new();
    for statement in statements {
        rows.reserve(statement.records.len());
        let start = out.records.len();
        let layout = statement
            .date_layout
            .map(crate::format::DateLayout::compile)
            .transpose()?;
        readings.reserve(statement.records.len());
        for mut record in statement.records.iter() {
            let reading = recognizer.read(&record.memo, &mut scratch);
            crate::recognize::adopt_date(&mut record, &reading, layout.as_ref())?;
            let binding = Binding::new(book, &record, statement.unit.as_deref(), account)?;
            crate::recognize::adopt(book, &mut record, &reading, binding.unit)?;
            readings.push(crate::recognize::MemoReading::from(reading));
            out.records.push(record)?;
            let mut bound = Bound::new(
                book,
                &out.records.last().unwrap(),
                binding,
                &mut occurrences,
            )?;
            if let Some(category) = out.records.last().unwrap().category.as_deref()
                && let Some((_, purpose)) = statement
                    .categories
                    .iter()
                    .find(|(name, _)| name.eq_ignore_ascii_case(category.trim()))
            {
                bound.purpose = Some(
                    book.names()
                        .get_in(axiom_kernel::Namespace::Purpose, purpose)
                        .filter(|name| {
                            book.definitions()
                                .get(name)
                                .is_some_and(|definition| definition.sort == Sort::Purpose)
                        })
                        .context("category purpose is not declared")?,
                );
            }
            rows.push(bound);
        }
        out.inputs.push(InputMetadata {
            path: None,
            records: start..out.records.len(),
            format: statement.format,
            account: statement.account.map(Cow::into_owned),
            unit: statement.unit.map(Cow::into_owned),
        });
    }
    let mut inventory = Inventory::new(snapshot, &rows, &out.records, &mut identities);
    let matched = inventory.native(&rows, &out.records, &identities)?;
    let claims = std::cell::LazyCell::new(|| crate::recognize::claims(snapshot));
    for (index, (row, memo)) in rows.iter_mut().zip(readings).enumerate() {
        if matched[index].is_some() || identities.get(&row.code)?.is_some() {
            continue;
        }
        let other = recognizer.other(&out.records.at(index), memo, &claims, &mut scratch);
        let recognized = if out.records.at(index).amount.is_zero() {
            other.who.unwrap_or_default()
        } else {
            other.who.map_err(|tie| {
                anyhow::anyhow!(
                    "record {} has ambiguous known-as parties `{}` and `{}`",
                    out.records.at(index).row,
                    book.text(tie.first),
                    book.text(tie.second)
                )
            })?
        };
        if recognized.who != Some(row.account) {
            row.party = recognized.who;
            row.via = recognized.via;
        }
        if !out.records.at(index).amount.is_zero() {
            for code in other.codes {
                inventory.claim_code(index, code);
            }
        }
    }
    let mut plans = Vec::new();
    for (index, (row, record)) in rows.iter().copied().zip(out.records.iter()).enumerate() {
        let record = &record;
        let (motion, observation) = if let Some(motion) = identities.get(&row.code)? {
            (
                motion,
                identities
                    .observe(row.code, record, row)
                    .with_context(|| row.describe(record, book))?,
            )
        } else if let Some(matched) = matched[index] {
            let motion = matched.motion;
            let evidence = rows[matched.evidence];
            let observed = &out.records.at(matched.evidence);
            ensure!(
                row.account == evidence.account
                    && row.unit == evidence.unit
                    && record.amount == observed.amount,
                "conflicting signed amount, unit or account for native statement identity"
            );
            let observation = identities.motions[motion.index()]
                .observe_native(
                    record,
                    Bound {
                        original: row.original.or(evidence.original),
                        ..row
                    },
                )
                .with_context(|| row.describe(record, book))?;
            identities.bind_native(row.code, motion, record, row, rows.len() - index);
            (motion, observation)
        } else if let Some(motion) = inventory.coalesce(row, record, &out.records)? {
            let observation = identities.motions[motion.index()]
                .observe(record, row.account, row.unit)
                .with_context(|| row.describe(record, book))?;
            identities.bind(row.code, motion);
            (motion, observation)
        } else {
            let mut identity = Identity::new(record, row.account, row.unit);
            if let Identity::Observed { money, .. } = &mut identity {
                if record.amount.is_sign_negative() {
                    money.to = row.other();
                } else {
                    money.from = row.other();
                }
            }
            let motion = identities.insert(row.code, identity, rows.len() - index);
            inventory.propose(book, row, record, motion, index);
            plans.reserve(rows.len() - index);
            plans.push(Plan::Motion { row: index, motion });
            out.added += 1;
            continue;
        };
        match observation {
            Observation::Duplicate => out.duplicates += 1,
            Observation::Settle => {
                let target = if identities.bank[&row.code].native.is_some() {
                    inventory
                        .target(motion)
                        .with_context(|| row.describe(record, book))?
                } else {
                    if matches!(identities.motions[motion.index()], Identity::Observed { money, .. } if money.received.is_some())
                    {
                        inventory::Target::Itemized(row.code)
                    } else {
                        inventory::Target::Bank(row.code)
                    }
                };
                plans.reserve(rows.len() - index);
                plans.push(Plan::Settle { row: index, target });
                out.added += 1;
            }
        }
    }
    let assertions = closing::plan(book, &rows, &out.records, &out.inputs)?;
    out.added += assertions.len();
    plans.extend(assertions);
    out.text = inventory.render(book, &rows, &out.records, plans)?;
    let candidate = validation_candidate(snapshot, &out.text);
    if let Some(problem) = candidate
        .book()
        .diagnostics()
        .iter()
        .find(|d| d.severity == axiom_kernel::Severity::Error)
    {
        bail!("imported source did not compile: {}", problem.message);
    }
    Ok(out)
}
fn validation_candidate(snapshot: &Snapshot, text: &str) -> Snapshot {
    let mut path = Cow::Borrowed("__statement_import__.ax");
    let mut suffix = 1;
    while snapshot
        .book()
        .all_sources()
        .any(|source| source.path() == path.as_ref())
    {
        path = Cow::Owned(format!("__statement_import__-{suffix}.ax"));
        suffix += 1;
    }
    snapshot.preview(&path, text)
}
fn identity_hash(fields: [&str; 7]) -> blake3::Hasher {
    let mut hash = blake3::Hasher::new();
    for value in fields {
        hash.update(&(value.len() as u64).to_le_bytes());
        hash.update(value.as_bytes());
    }
    hash
}
fn valid_identifier(text: &str) -> bool {
    text.as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
        && text.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-' | b'/')
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bank_id_round_trips_the_existing_fixed_width_encoding() {
        for text in [
            "^bank/000000000000000000000000",
            "^bank/000000000000000000000001",
            "^bank/ffffffffffffffffffffffff",
        ] {
            assert_eq!(text.parse::<BankId>().unwrap().to_string(), text);
        }
        for text in [
            "^bank/00000000000000000000000",
            "^bank/0000000000000000000000000",
            "^bank/FFFFFFFFFFFFFFFFFFFFFFFF",
            "^BANK/000000000000000000000000",
            "^ordinary",
        ] {
            assert!(text.parse::<BankId>().is_err());
        }
        let hash = blake3::hash(b"independent fixed-prefix oracle");
        assert_eq!(
            BankId::from(hash).to_string(),
            format!("^bank/{}", &hash.to_hex()[..24])
        );
    }
    #[test]
    fn validation_keeps_colliding_authored_sources_and_their_declarations() {
        let sources = vec![
            axiom_kernel::Source::new(
                "__statement_import__.ax",
                "account checking : bank\ncommodity TOKEN\n",
            ),
            axiom_kernel::Source::new(
                "__statement_import__-1.ax",
                "account savings : bank\ncommodity COIN\n",
            ),
        ];
        let snapshot = Snapshot::new(sources.clone(), "2026-01-31".parse().unwrap());
        let candidate = validation_candidate(&snapshot, "2026-01-05 checking <- ? 1.25 TOKEN\n");
        assert_eq!(candidate.book().sources().len(), sources.len() + 1);
        for authored in &sources {
            let kept = candidate
                .book()
                .sources()
                .iter()
                .find(|source| source.path() == authored.path())
                .unwrap();
            assert_eq!(kept.text(), authored.text());
        }
        for name in ["checking", "savings"] {
            let id = candidate.book().names().get(name).unwrap();
            assert!(candidate.book().definitions().contains_key(&id));
        }
        for unit in ["TOKEN", "COIN"] {
            let id = candidate.book().names().get(unit).unwrap();
            assert!(candidate.book().commodities().contains_key(&id));
        }
        let paths: BTreeSet<_> = candidate
            .book()
            .sources()
            .iter()
            .map(|source| source.path())
            .collect();
        assert_eq!(paths.len(), candidate.book().sources().len());
    }
}
