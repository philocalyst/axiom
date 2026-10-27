//! Contract identity and its independent occurrence streams. Calendar landings
//! and uncommon policies live in flat arenas; ordinary contracts own no lists.
use super::*;
use std::{
    num::NonZeroU32,
    ops::{Index, Range},
    slice,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct StreamId(pub(crate) u32);
impl StreamId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, Deserialize)]
pub struct InputId(pub(crate) u32);
impl InputId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}
#[derive(Clone, Copy, Debug)]
pub struct FlowId(NonZeroU32);
impl FlowId {
    pub(crate) fn new(index: u32) -> Self {
        Self(NonZeroU32::new(index.checked_add(1).expect("flow arena exhausted")).unwrap())
    }
    pub const fn index(self) -> u32 {
        self.0.get() - 1
    }
}
#[derive(Clone, Copy, Debug)]
pub struct PolicyId(NonZeroU32);
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct InputSchemaId(pub(crate) NonZeroU32);
#[derive(Clone, Copy, Debug)]
pub enum Payment {
    Literal(Quantity),
    Computed(ExprId),
    Loan,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StreamKind {
    Regular,
    Standing(Sym),
}
#[derive(Clone, Copy, Debug)]
pub struct PaymentHeader {
    pub payment: Payment,
    pub holding: Sym,
    pub incoming: bool,
    pub attribution: Attribution,
    pub purpose_from: crate::PurposeFrom,
}
#[derive(Clone, Debug)]
pub struct Stream {
    pub contract: Sym,
    pub kind: StreamKind,
    pub cadence: Cadence,
    pub(crate) on: Range<u32>,
    pub header: PaymentHeader,
    pub body: Option<FlowId>,
    pub policy: Option<PolicyId>,
}
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Recognition {
    #[default]
    OnTheDay,
    Last(crate::dimension::Period),
    Covers(crate::dimension::Period),
    Conflict,
}
#[derive(Clone, Copy, Debug, Default)]
pub enum Escalation {
    #[default]
    None,
    Rising(Money),
    Indexed(Sym),
}
#[derive(Clone, Copy, Debug, Default)]
pub struct StreamPolicy {
    pub grace: Option<CalendarSpan>,
    pub deadline: Option<CalendarSpan>,
    pub recognition: Recognition,
    pub prorated: bool,
    pub escalation: Escalation,
}
#[derive(Clone, Debug)]
pub struct Contract {
    pub name: Sym,
    pub party: Sym,
    pub start: Day,
    pub end: Day,
    pub location: Location,
    pub anchor: Anchor,
    pub(crate) streams: Range<u32>,
    pub inputs: Option<InputSchemaId>,
    pub loan: Option<Box<Loan>>,
}
#[derive(Clone, Copy, Debug)]
pub struct Input {
    pub name: Sym,
    pub unit: Option<Sym>,
    pub location: Location,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum InputAccess {
    Amount,
    Unit,
}
#[derive(Clone, Copy, Debug)]
pub struct InputBinding {
    pub node: u32,
    pub input: InputId,
    pub access: InputAccess,
}
#[derive(Clone, Debug)]
pub struct BoundProgram {
    pub expression: ExprId,
    pub bindings: Range<u32>,
}
#[derive(Clone, Debug)]
pub struct InputSchema {
    pub inputs: Range<u32>,
    pub programs: Range<u32>,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Keeps {
    Occurrence { stream: StreamId, due: Day },
    Outside,
    Ambiguous,
}

#[derive(Clone, Debug, Default)]
pub struct Contracts {
    rows: Vec<Contract>,
    by_symbol: Vec<Option<NonZeroU32>>,
    pub(crate) streams: Vec<Stream>,
    pub(crate) landings: Vec<Landing>,
    pub(crate) policies: Vec<StreamPolicy>,
    pub(crate) inputs: Vec<Input>,
    pub(crate) schemas: Vec<InputSchema>,
    pub(crate) programs: Vec<BoundProgram>,
    pub(crate) bindings: Vec<InputBinding>,
    pub(crate) written: Vec<WrittenOccurrence>,
    pub(crate) values: Vec<InputValue>,
}
impl Contracts {
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn iter(&self) -> slice::Iter<'_, Contract> {
        self.rows.iter()
    }
    pub fn index_of(&self, name: Sym) -> Option<usize> {
        if name.namespace() != Namespace::Contract {
            return None;
        }
        self.by_symbol
            .get(name.index())?
            .map(|row| (row.get() - 1) as usize)
    }
    pub fn get(&self, name: Sym) -> Option<&Contract> {
        self.index_of(name).map(|i| &self.rows[i])
    }
    pub fn stream(&self, id: StreamId) -> &Stream {
        &self.streams[id.index()]
    }
    pub fn streams(&self, contract: &Contract) -> impl Iterator<Item = (StreamId, &Stream)> {
        contract
            .streams
            .clone()
            .map(|i| (StreamId(i), &self.streams[i as usize]))
    }
    /// Loan semantics require the explicitly regular stream, never a first row.
    pub fn regular(&self, contract: &Contract) -> Option<(StreamId, &Stream)> {
        self.streams(contract)
            .find(|(_, s)| s.kind == StreamKind::Regular)
    }
    pub fn on(&self, stream: &Stream) -> &[Landing] {
        &self.landings[stream.on.start as usize..stream.on.end as usize]
    }
    pub fn policy(&self, stream: &Stream) -> StreamPolicy {
        stream.policy.map_or_else(StreamPolicy::default, |id| {
            self.policies[id.0.get() as usize - 1]
        })
    }
    pub fn input(&self, id: InputId) -> &Input {
        &self.inputs[id.index()]
    }
    pub fn inputs(&self, contract: &Contract) -> impl Iterator<Item = (InputId, &Input)> {
        let range = contract.inputs.map_or(0..0, |id| {
            self.schemas[id.0.get() as usize - 1].inputs.clone()
        });
        range.map(|i| (InputId(i), &self.inputs[i as usize]))
    }
    pub fn bindings(&self, contract: &Contract, expression: ExprId) -> &[InputBinding] {
        let Some(id) = contract.inputs else {
            return &[];
        };
        let schema = &self.schemas[id.0.get() as usize - 1];
        let programs = &self.programs[schema.programs.start as usize..schema.programs.end as usize];
        let Ok(i) = programs.binary_search_by_key(&expression, |p| p.expression) else {
            return &[];
        };
        let range = &programs[i].bindings;
        &self.bindings[range.start as usize..range.end as usize]
    }
    pub fn written(&self, anchor: Anchor) -> Option<&WrittenOccurrence> {
        self.written
            .binary_search_by_key(&anchor, |w| w.anchor)
            .ok()
            .map(|i| &self.written[i])
    }
    pub fn values(&self, written: Option<&WrittenOccurrence>) -> &[InputValue] {
        written.map_or(&[], |w| {
            &self.values[w.values.start as usize..w.values.end as usize]
        })
    }
    pub(crate) fn add_schema(&mut self, inputs: Range<u32>) -> InputSchemaId {
        self.schemas.push(InputSchema {
            inputs,
            programs: contract_offset(self.programs.len())..contract_offset(self.programs.len()),
        });
        InputSchemaId(NonZeroU32::new(contract_offset(self.schemas.len())).unwrap())
    }
    pub(crate) fn add_input(&mut self, schema: InputSchemaId, input: Input) {
        self.inputs.push(input);
        self.schemas[schema.0.get() as usize - 1].inputs.end = contract_offset(self.inputs.len());
    }
    pub(crate) fn push_stream(
        &mut self,
        mut stream: Stream,
        on: &[Landing],
        policy: Option<StreamPolicy>,
    ) -> StreamId {
        if self.landings.is_empty() {
            self.landings.push(Landing::Day(1));
        }
        stream.on = if on == [Landing::Day(1)] {
            0..1
        } else {
            let start = u32::try_from(self.landings.len()).expect("landing arena exhausted");
            self.landings.extend_from_slice(on);
            start..u32::try_from(self.landings.len()).expect("landing arena exhausted")
        };
        stream.policy = policy.map(|p| {
            self.policies.push(p);
            PolicyId(
                NonZeroU32::new(
                    u32::try_from(self.policies.len()).expect("policy arena exhausted"),
                )
                .unwrap(),
            )
        });
        let id = StreamId(u32::try_from(self.streams.len()).expect("stream arena exhausted"));
        self.streams.push(stream);
        id
    }
    pub(crate) fn body_mut(&mut self, id: StreamId) -> &mut Option<FlowId> {
        &mut self.streams[id.index()].body
    }
    pub(crate) fn headers_mut(&mut self) -> impl Iterator<Item = (&mut Sym, &mut Sym, Location)> {
        let rows = &self.rows;
        let symbols = &self.by_symbol;
        self.streams.iter_mut().map(|s| {
            let location = rows[symbols[s.contract.index()].unwrap().get() as usize - 1].location;
            (
                &mut s.header.holding,
                &mut s.header.attribution.object,
                location,
            )
        })
    }
    pub(crate) fn parties_mut(&mut self) -> impl Iterator<Item = (&mut Sym, Location)> {
        self.rows.iter_mut().map(|c| (&mut c.party, c.location))
    }
    pub(crate) fn reset_indexes_mut(&mut self) -> impl Iterator<Item = (&mut Sym, Location)> {
        self.rows
            .iter_mut()
            .filter_map(|c| Some((&mut c.loan.as_mut()?.reset.as_mut()?.index, c.location)))
    }
    pub(crate) fn push(&mut self, contract: Contract) {
        assert_eq!(contract.name.namespace(), Namespace::Contract);
        let row = u32::try_from(self.rows.len() + 1).expect("contract table exhausted");
        let index = contract.name.index();
        self.by_symbol
            .resize(self.by_symbol.len().max(index + 1), None);
        self.by_symbol[index].get_or_insert(NonZeroU32::new(row).unwrap());
        self.rows.push(contract);
    }
}
impl Index<usize> for Contracts {
    type Output = Contract;
    fn index(&self, index: usize) -> &Contract {
        &self.rows[index]
    }
}
impl<'a> IntoIterator for &'a Contracts {
    type Item = &'a Contract;
    type IntoIter = slice::Iter<'a, Contract>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

/// Only one forward calendar is active. A generic double-ended flatten would
/// retain front and back iterators at every nesting level, although schedules
/// are consumed in chronological order only.
#[derive(Clone)]
enum ContractDays<'a, I> {
    Loan(slice::Iter<'a, crate::ledger::LoanEntry>),
    Calendar(I),
}
impl<I: Iterator<Item = Day>> Iterator for ContractDays<'_, I> {
    type Item = Day;
    fn next(&mut self) -> Option<Day> {
        match self {
            Self::Loan(entries) => entries
                .find(|entry| matches!(entry.kind, crate::ledger::LoanEntryKind::Pay(_)))
                .map(|entry| entry.day),
            Self::Calendar(days) => days.next(),
        }
    }
}

impl Book {
    pub fn stream(&self, id: StreamId) -> &Stream {
        self.promises.stream(id)
    }
    pub fn stream_contract(&self, stream: &Stream) -> &Contract {
        self.promises
            .get(stream.contract)
            .expect("compiled stream contract")
    }
    pub fn stream_policy(&self, stream: &Stream) -> StreamPolicy {
        self.promises.policy(stream)
    }
    pub fn input(&self, id: InputId) -> &Input {
        self.promises.input(id)
    }
    pub(crate) fn valid_stream(&self, stream: &Stream) -> bool {
        stream
            .body
            .is_none_or(|id| self.flows[id.index() as usize].valid)
    }
    pub fn scheduled_days<'a>(
        &'a self,
        stream: &'a Stream,
        from: Day,
        until: Day,
    ) -> impl Iterator<Item = Day> + Clone + 'a {
        let contract = self.stream_contract(stream);
        let from = from.max(contract.start);
        let until = until.min(contract.end);
        let valid = self.valid_stream(stream);
        let mut segments = self
            .property_segments(contract.name, "active", from, until)
            .filter(move |(_, _, value)| valid && !value.is_some_and(|value| value.inactive(self)));
        let mut current: Option<Occurrences<'a>> = None;
        std::iter::from_fn(move || {
            loop {
                if let Some(day) = current.as_mut().and_then(Iterator::next) {
                    return Some(day);
                }
                let (from, until, _) = segments.next()?;
                current = Some(calendar_days(
                    stream.cadence,
                    self.promises.on(stream),
                    contract.start,
                    from,
                    until,
                ));
            }
        })
    }
    pub fn occurrence_days<'a>(
        &'a self,
        stream: &'a Stream,
        from: Day,
        until: Day,
    ) -> impl Iterator<Item = Day> + Clone + 'a {
        let schedule = (stream.kind == StreamKind::Regular)
            .then(|| self.loan_schedule(stream.contract))
            .flatten();
        match schedule {
            Some(schedule) => {
                let entries = if self.valid_stream(stream) {
                    schedule.entries_in(from..=until)
                } else {
                    &[]
                };
                ContractDays::Loan(entries.iter())
            }
            None => ContractDays::Calendar(self.scheduled_days(stream, from, until)),
        }
    }

    pub fn stream_reach(&self, stream: &Stream) -> i64 {
        self.stream_policy(stream).grace.map_or_else(
            || match stream.cadence {
                Cadence::Days(d) => i64::from(d) / 2,
                Cadence::Months(m) => i64::from(m) * 31 / 2,
                Cadence::TwiceMonthly => 15,
            },
            |s| (i64::from(s.months) * 31 + i64::from(s.days)).max(0),
        )
    }
    pub fn missed_on(&self, stream: &Stream, due: Day) -> Option<Day> {
        let reach = due.add_days(self.stream_reach(stream))?;
        let deadline = match self.stream_policy(stream).deadline {
            Some(s) => s.after(due)?,
            None => reach,
        };
        reach.max(deadline).add_days(1)
    }
    pub fn keeps(&self, contract: &Contract, day: Day) -> Keeps {
        if day < contract.start || day > contract.end || !self.active_at(contract.name, day) {
            return Keeps::Outside;
        }
        let mut nearest = None;
        let mut ambiguous = false;
        for (id, stream) in self.promises.streams(contract) {
            let reach = self.stream_reach(stream);
            let due = self
                .scheduled_days(
                    stream,
                    day.add_days(-reach).unwrap_or(Day::MIN),
                    day.add_days(reach).unwrap_or(Day::MAX),
                )
                .min_by_key(|d| (i64::from(d.days_since(day)).abs(), *d));
            if let Some(due) = due {
                let distance = i64::from(due.days_since(day)).abs();
                match nearest {
                    None => {
                        nearest = Some((distance, id, due));
                        ambiguous = false
                    }
                    Some((d, _, _)) if distance < d => {
                        nearest = Some((distance, id, due));
                        ambiguous = false
                    }
                    Some((d, _, _)) if distance == d => ambiguous = true,
                    _ => {}
                }
            }
        }
        if ambiguous {
            Keeps::Ambiguous
        } else {
            nearest.map_or(Keeps::Outside, |(_, stream, due)| Keeps::Occurrence {
                stream,
                due,
            })
        }
    }
    pub fn stream_amount(&self, stream: &Stream, day: Day) -> Result<Quantity, Code> {
        let contract = self.stream_contract(stream);
        if stream.kind == StreamKind::Regular
            && let Some(s) = self.loan_schedule(contract.name)
        {
            let e = s.payment(day).ok_or(Code::InvalidDate)?;
            return Ok(Quantity::new(
                e.interest.checked_add(e.principal).ok_or(Code::Overflow)?,
                contract.loan.as_ref().unwrap().principal.unit,
            ));
        }
        let amount = match self.property_at(contract.name, "amount", day) {
            Some(PropertyRef::Value(crate::expr::Value::Number(v, u, _))) => Quantity::new(v, u),
            _ => match stream.header.payment {
                Payment::Literal(q) => q,
                Payment::Computed(id) => self
                    .expression(id)
                    .evaluate(&crate::expr::Constant(self))
                    .and_then(|v| v.quantity(self.base, self.precision(self.base) as u8))
                    .map_err(|_| Code::Unsupported)?,
                Payment::Loan => return Err(Code::InvalidAmount),
            },
        };
        self.scale_stream(stream, amount, day)
    }
    pub fn recognized(&self, stream: &Stream, due: Day) -> Result<(Day, Day), Code> {
        use crate::dimension::Period;
        let (period, last) = match self.stream_policy(stream).recognition {
            Recognition::OnTheDay => return Ok((due, due)),
            Recognition::Last(p) => (p, true),
            Recognition::Covers(p) => (p, false),
            Recognition::Conflict => return Err(Code::InvalidDate),
        };
        let start = match period {
            Period::Month => due.month_start(),
            Period::Year => Day::ymd(due.year(), 1, 1).ok_or(Code::InvalidDate)?,
        };
        let months = if period == Period::Month { 1 } else { 12 };
        let start = if last {
            start.add_months(-months).ok_or(Code::InvalidDate)?
        } else {
            start
        };
        let end = start
            .add_months(months)
            .and_then(|d| d.add_days(-1))
            .ok_or(Code::InvalidDate)?;
        Ok((start, end))
    }
    pub fn stream_factor(&self, stream: &Stream, due: Day) -> Result<crate::expr::Scalar, Code> {
        use crate::expr::Scalar;
        let contract = self.stream_contract(stream);
        let policy = self.stream_policy(stream);
        let mut factor = Scalar::from_integer(1);
        let years = if contract.start == Day::MIN {
            0
        } else {
            (due.year()
                - contract.start.year()
                - i32::from(
                    (due.month(), due.day()) < (contract.start.month(), contract.start.day()),
                ))
            .max(0)
        };
        match policy.escalation {
            Escalation::None => {}
            Escalation::Rising(rate) => {
                let step = rate
                    .checked_add(Money::ONE)
                    .ok_or(Code::Overflow)?
                    .to_string()
                    .parse::<Scalar>()
                    .map_err(|_| Code::Overflow)?;
                for _ in 0..years {
                    factor = factor.checked_mul(step).ok_or(Code::Overflow)?;
                }
            }
            Escalation::Indexed(name) => {
                let p = self
                    .parameter_in(contract.name, self.text(name))
                    .map_err(|_| Code::UnknownName)?;
                let anniversary = contract
                    .start
                    .add_months(years * 12)
                    .ok_or(Code::InvalidDate)?;
                let value = |day| match p.row_at(day, &[]).map(|(_, v)| v) {
                    Some(ParameterValue::Scalar(Term::Value(crate::expr::Value::Scalar(v)))) => {
                        Ok(*v)
                    }
                    _ => Err(Code::InvalidAmount),
                };
                let base = value(contract.start)?;
                let current = value(anniversary)?;
                if base <= Scalar::from_integer(0) || current <= Scalar::from_integer(0) {
                    return Err(Code::InvalidAmount);
                }
                factor = current.checked_div(base).ok_or(Code::Overflow)?;
            }
        }
        if policy.prorated {
            let (a, b) = self.recognized(stream, due)?;
            if a == b {
                return Err(Code::InvalidDate);
            }
            let alive =
                (i64::from(b.min(contract.end).days_since(a.max(contract.start))) + 1).max(0);
            let whole = i64::from(b.days_since(a)) + 1;
            factor = factor
                .checked_mul(Scalar::new(alive, whole).ok_or(Code::Overflow)?)
                .ok_or(Code::Overflow)?;
        }
        Ok(factor)
    }
    pub fn scale_stream(
        &self,
        stream: &Stream,
        amount: Quantity,
        due: Day,
    ) -> Result<Quantity, Code> {
        let factor = self.stream_factor(stream, due)?;
        let value = crate::allocation::cut(
            amount.value,
            Money::from(*factor.numer()),
            Money::from(*factor.denom()),
            self.precision(amount.unit),
        )?;
        Ok(Quantity::new(value, amount.unit))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct InputValue {
    pub input: InputId,
    pub quantity: Quantity,
}
#[derive(Clone, Debug)]
pub struct WrittenOccurrence {
    pub anchor: Anchor,
    pub values: Range<u32>,
    pub body: Option<FlowId>,
    pub template_end: u32,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct InputOmission {
    pub occurrence: Anchor,
    pub input: InputId,
}

pub(crate) fn contract_offset(length: usize) -> u32 {
    u32::try_from(length).expect("compiled contract arena exhausted")
}
