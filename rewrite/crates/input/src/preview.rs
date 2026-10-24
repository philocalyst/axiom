use super::*;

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
    pub records: Vec<Record<'static>>,
    pub inputs: Vec<InputMetadata>,
}
/// The existing writer's 96-bit digest prefix, without a rendered map key.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
struct BankId(u128);
impl From<blake3::Hash> for BankId {
    fn from(hash: blake3::Hash) -> Self {
        let mut bytes = [0; 16];
        bytes[4..].copy_from_slice(&hash.as_bytes()[..12]);
        Self(u128::from_be_bytes(bytes))
    }
}
impl std::fmt::Display for BankId {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "^bank/{:024x}", self.0)
    }
}
impl std::str::FromStr for BankId {
    type Err = &'static str;
    fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
        let hex = text
            .strip_prefix("^bank/")
            .ok_or("not a generated bank ID")?;
        if hex.len() != 24 || !hex.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err("not a canonical 96-bit bank ID");
        }
        u128::from_str_radix(hex, 16)
            .map(Self)
            .map_err(|_| "invalid bank ID")
    }
}
#[derive(Clone, Copy)]
struct MoneyBasics {
    from: axiom_kernel::Sym,
    to: axiom_kernel::Sym,
    amount: Money,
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
            unit,
        }
    }
    fn signed_at(self, account: axiom_kernel::Sym) -> Option<Money> {
        match (self.from == account, self.to == account) {
            (true, false) => Some(-self.amount),
            (false, true) => Some(self.amount),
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
#[derive(Clone, Copy)]
enum Identity {
    Observed { money: MoneyBasics, phase: Phase },
    Manual,
}
enum Observation {
    Duplicate,
    Settle,
}
impl Identity {
    fn new(record: &Record<'_>, account: axiom_kernel::Sym, unit: axiom_kernel::Sym) -> Self {
        let phase = if record.pending {
            Phase::Pending { day: record.date }
        } else {
            Phase::Posted {
                day: record.date,
                pending_since: None,
            }
        };
        Self::Observed {
            money: MoneyBasics::observation(account, record.amount, unit),
            phase,
        }
    }
    fn authored(event: &axiom_kernel::Event) -> Self {
        let Some(quantity) = event.quantity else {
            return Self::Manual;
        };
        if event.action != Action::Transfer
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
        Self::Observed {
            money: MoneyBasics {
                from: event.from,
                to: event.to,
                amount: quantity.value,
                unit: quantity.unit,
            },
            phase,
        }
    }
    fn control(&mut self, event: &axiom_kernel::Event) {
        if let Self::Observed {
            money,
            phase: Phase::Pending { day },
        } = *self
            && event.action == Action::Settle
            && event.day >= day
            && event
                .quantity
                .is_none_or(|q| q.value == money.amount && q.unit == money.unit)
        {
            *self = Self::Observed {
                money,
                phase: Phase::Posted {
                    day: event.day,
                    pending_since: Some(day),
                },
            };
        } else {
            *self = Self::Manual;
        }
    }
    fn observe(
        &mut self,
        record: &Record<'_>,
        account: axiom_kernel::Sym,
        unit: axiom_kernel::Sym,
    ) -> Result<Observation> {
        let Self::Observed { money, phase } = self else {
            bail!(
                "statement identity has a manual or unsupported lifecycle; reconcile it explicitly"
            );
        };
        ensure!(
            money.signed_at(account) == Some(record.amount) && money.unit == unit,
            "conflicting signed amount, unit or account for statement identity"
        );
        match (*phase, record.pending) {
            (Phase::Pending { day }, true) => {
                ensure!(record.date == day, "pending identity changed its date")
            }
            (Phase::Pending { day }, false) => {
                ensure!(
                    record.date >= day,
                    "posted observation precedes its pending origin"
                );
                *phase = Phase::Posted {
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
fn identities(snapshot: &Snapshot) -> BTreeMap<BankId, Identity> {
    let book = snapshot.book();
    let mut identities = BTreeMap::new();
    for event in &book.events {
        for code in event
            .codes
            .iter()
            .filter_map(|code| book.text(*code).parse::<BankId>().ok())
        {
            identities
                .entry(code)
                .and_modify(|state| *state = Identity::Manual)
                .or_insert_with(|| Identity::authored(event));
        }
    }
    // Controls can be in a different source file from the original observation.
    let mut controls: Vec<_> = book
        .events
        .iter()
        .filter(|event| {
            matches!(
                event.action,
                Action::Settle | Action::Void | Action::Returned
            )
        })
        .collect();
    controls.sort_by_key(|event| event.day);
    for event in controls {
        if let Ok(code) = book.text(event.from).parse::<BankId>()
            && let Some(identity) = identities.get_mut(&code)
        {
            identity.control(event);
        }
    }
    identities
}
/// Preview is the only journal generator. All input syntax and declaration routes
/// converge here, then the complete candidate is compiled before returning.
/// This checks parsing/compilation, not successful execution or persistence.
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
        records: Vec::new(),
        inputs: Vec::new(),
    };
    let mut lines = Vec::new();
    for statement in statements {
        let range = out.records.len()..out.records.len() + statement.records.len();
        for record in statement.records {
            out.records.push(record.into_owned());
            let record = out.records.last().unwrap();
            let place = record
                .route
                .as_deref()
                .or(record.account.as_deref())
                .or(account)
                .context("statement needs an Axiom account; use --account or --source")?;
            let place_id = book
                .resolve_name(place, Some(record.date))
                .map_err(|code| anyhow::anyhow!("statement account `{place}`: {code:?}"))?
                .filter(|n| {
                    book.definitions
                        .get(n)
                        .is_some_and(|d| d.sort == Sort::Account)
                })
                .context("statement account is not declared")?;
            let place = book.text(place_id);
            let unit = record
                .unit
                .as_deref()
                .or(statement.unit.as_deref())
                .or_else(|| book.property(place_id, "unit"))
                .unwrap_or(book.text(book.base));
            let unit_id = book
                .names
                .get(unit)
                .filter(|n| book.commodities.contains_key(n))
                .with_context(|| format!("unknown statement unit `{unit}`"))?;
            let unit = book.text(unit_id);
            ensure!(
                [
                    Some(record.amount),
                    record.balance,
                    record.gross,
                    record.fee
                ]
                .into_iter()
                .flatten()
                .all(|amount| amount.normalize().scale() <= book.precision(unit_id)),
                "amount {} exceeds {unit} precision",
                record.amount
            );
            let party = record
                .party
                .as_deref()
                .and_then(|name| recognize(book, name, record.date));
            let via = record
                .via
                .as_deref()
                .and_then(|name| recognize(book, name, record.date));
            let counterparty = party.or(via).unwrap_or("?");
            let mut memo = Cow::Borrowed(record.memo.as_ref());
            if party.is_none()
                && let Some(name) = record.party.as_deref()
            {
                if memo.is_empty() {
                    memo = Cow::Borrowed(name);
                } else if !memo.contains(name) {
                    memo = Cow::Owned(format!("{name} {memo}"));
                }
            }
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
                    unit,
                    &record.memo,
                ])
            };
            if record.id.is_none() {
                let ordinal = occurrences.entry(*hash.finalize().as_bytes()).or_default();
                hash.update(&ordinal.to_le_bytes());
                *ordinal += 1;
            }
            let code = BankId::from(hash.finalize());
            if let Some(identity) = identities.get_mut(&code) {
                match identity
                    .observe(record, place_id, unit_id)
                    .with_context(|| {
                        format!(
                            "statement identity `{code}`, record {}: {} {} at {place}",
                            record.row, record.amount, unit
                        )
                    })? {
                    Observation::Duplicate => out.duplicates += 1,
                    Observation::Settle => {
                        lines.push((
                            record.date,
                            format!(
                                "{} {code} settled {} {unit}",
                                record.date,
                                record.amount.abs()
                            ),
                        ));
                        out.added += 1;
                    }
                }
                continue;
            }
            let arrow = if record.amount.is_sign_negative() {
                "->"
            } else {
                "<-"
            };
            let (open, close) = if record.pending { ("(", ")") } else { ("", "") };
            let mut line = format!(
                "{} {place} {arrow} {counterparty} {open}{} {unit}{close} {} {code}",
                record.date,
                record.amount.abs(),
                serde_json::to_string(&memo)?
            );
            if let (Some(party), Some(via)) = (party, via)
                && party != via
            {
                line.push_str(&format!(" via {via}"));
            }
            if let Some(code) = record.code.as_deref() {
                let code = code.trim().trim_start_matches('^').to_ascii_lowercase();
                if valid_identifier(&code) {
                    line.push_str(&format!(" ^{code}"));
                }
            }
            lines.push((record.date, line));
            identities.insert(code, Identity::new(record, place_id, unit_id));
            out.added += 1;
        }
        out.inputs.push(InputMetadata {
            path: None,
            records: range,
            format: statement.format,
            account: statement.account.map(Cow::into_owned),
            unit: statement.unit.map(Cow::into_owned),
        });
    }
    lines.sort_by_key(|(date, _)| *date);
    for (_, line) in lines {
        out.text.push_str(&line);
        out.text.push('\n');
    }
    let candidate = validation_candidate(snapshot, &out.text);
    if let Some(problem) = candidate
        .book()
        .diagnostics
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
fn recognize<'a>(book: &'a axiom_kernel::Book, text: &str, day: Day) -> Option<&'a str> {
    let name = text.to_lowercase().replace(' ', "-");
    book.resolve_name(&name, Some(day))
        .ok()
        .flatten()
        .filter(|n| {
            book.definitions
                .get(n)
                .is_some_and(|d| matches!(d.sort, Sort::Account | Sort::Entity))
        })
        .map(|n| book.text(n))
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
        assert_eq!(candidate.book().sources.len(), sources.len() + 1);
        for authored in &sources {
            let kept = candidate
                .book()
                .sources
                .iter()
                .find(|source| source.path() == authored.path())
                .unwrap();
            assert_eq!(kept.text(), authored.text());
        }
        for name in ["checking", "savings"] {
            let id = candidate.book().names.get(name).unwrap();
            assert!(candidate.book().definitions.contains_key(&id));
        }
        for unit in ["TOKEN", "COIN"] {
            let id = candidate.book().names.get(unit).unwrap();
            assert!(candidate.book().commodities.contains_key(&id));
        }
        let paths: BTreeSet<_> = candidate
            .book()
            .sources
            .iter()
            .map(|source| source.path())
            .collect();
        assert_eq!(paths.len(), candidate.book().sources.len());
    }
}
