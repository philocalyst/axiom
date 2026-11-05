//! A lender's statement observes both posted debt and the expected schedule.
//! An exact cause explains a disagreement; it never changes either balance.
use super::*;

#[derive(Debug)]
enum Cause {
    Missed(Vec<(Day, Money)>),
    Short(Vec<(Day, Money)>),
    Extra(Vec<(Day, Money)>),
}
impl Cause {
    fn name(&self) -> &'static str {
        match self {
            Self::Missed(_) => "a payment was missed",
            Self::Short(_) => "a payment was short",
            Self::Extra(_) => "an extra was counted as principal",
        }
    }
    fn lines(&self) -> &[(Day, Money)] {
        match self {
            Self::Missed(lines) | Self::Short(lines) | Self::Extra(lines) => lines,
        }
    }
}

fn sum(lines: &[(Day, Money)]) -> Result<Money, Fault> {
    lines.iter().try_fold(Money::ZERO, |sum, (_, amount)| {
        sum.checked_add(*amount).ok_or_else(Fault::overflow)
    })
}
fn fix(event: &Event, title: impl Into<String>, text: String) -> Fix {
    Fix {
        title: title.into(),
        edits: vec![FileEdit {
            file: event.location.file,
            edit: axiom_syntax::Edit {
                span: axiom_syntax::Span::new(
                    event.location.span.start as usize,
                    event.location.span.start as usize,
                ),
                text,
            },
        }],
    }
}

impl<C: axiom_syntax::Control + Copy> Fold<'_, C> {
    pub(super) fn loan_disagreement(
        &self,
        event: &Event,
        stated: Quantity,
    ) -> Result<Option<(Money, Diagnostic)>, Fault> {
        if event.gap != Gap::Refused {
            return Ok(None);
        }
        let Some(promise) = self.book.promises.get(event.from) else {
            return Ok(None);
        };
        let Some(loan) = promise
            .loan
            .as_ref()
            .filter(|loan| loan.principal.unit == stated.unit && loan.originated <= event.day)
        else {
            return Ok(None);
        };
        let Some(schedule) = self.book.loan_schedule(promise.name) else {
            return Ok(None);
        };
        // An unavailable index has already invalidated the expected support.
        if schedule.check(self.book, event.day).is_err() {
            return Ok(None);
        }
        let entries = schedule.entries_in(loan.originated..=event.day);
        let owed = entries
            .last()
            .map_or(loan.principal.value, |entry| entry.remaining);
        let gap = stated.value.checked_sub(owed).ok_or_else(Fault::overflow)?;
        if gap.is_zero() {
            return Ok(None);
        }
        let name = self.book.text(promise.name);
        let unit = self.book.text(stated.unit);
        let mut diagnostic = Diagnostic::error(
            Code::LoanBalance,
            event.location,
            format!(
                "`{name}` owes {owed} {unit} on {} by its schedule, and the statement says {} {unit}",
                event.day, stated.value
            ),
        );
        diagnostic.related.push(promise.location);
        // Show the last payment as well when an extra principal entry follows it.
        let from = match entries {
            [.., before, last]
                if matches!(last.kind, LoanEntryKind::Prepay)
                    && matches!(before.kind, LoanEntryKind::Pay(_)) =>
            {
                entries.len() - 2
            }
            _ => entries.len().saturating_sub(1),
        };
        for entry in &entries[from..] {
            match entry.kind {
                LoanEntryKind::Pay(_) => diagnostic.message.push_str(&format!(
                    "\nthe schedule's payment of {} paid {} {unit} of interest and {} {unit} of principal and left {} {unit} owed",
                    entry.day, entry.interest, entry.principal, entry.remaining)),
                LoanEntryKind::Prepay => diagnostic.message.push_str(&format!(
                    "\nthe schedule's prepayment of {} paid off {} {unit} of principal and left {} {unit} owed",
                    entry.day, entry.principal, entry.remaining)),
                _ => {}
            }
        }
        if gap < Money::ZERO {
            let amount = -gap;
            diagnostic.message.push_str(&format!(
                "\nlikely cause: a prepayment nobody wrote: {amount} {unit} is exactly what the schedule owes beyond the statement"));
            let stream = self
                .book
                .promises
                .regular(promise)
                .expect("loan regular stream")
                .1;
            diagnostic.fixes.push(fix(
                event,
                "Record the prepayment, from the account it was paid from",
                format!(
                    "{} {} -> {name} {amount} {unit}\n",
                    event.day,
                    self.book.text(stream.header.holding)
                ),
            ));
            return Ok(Some((gap, diagnostic)));
        }
        let begins = self.selected.observation_start().unwrap_or(Day::MIN);
        let mut lines: Vec<_> = self
            .selected
            .iter()
            .take_while(|_| !self.control.cancelled())
            .filter(|line| {
                line.day <= event.day && line.action == Action::Keep && line.from == promise.name
            })
            .filter_map(|line| {
                let Keeps::Occurrence { stream, due } = self.book.keeps(promise, line.day) else {
                    return None;
                };
                (self.book.stream(stream).kind == StreamKind::Regular).then_some((
                    due,
                    line.quantity
                        .filter(|quantity| quantity.unit == stated.unit)
                        .map(|quantity| quantity.value),
                ))
            })
            .collect();
        if self.control.cancelled() {
            return Ok(None);
        }
        lines.sort_by_key(|(due, _)| *due);
        lines.dedup_by_key(|(due, _)| *due);
        let (mut missed, mut short, mut extra) = (Vec::new(), Vec::new(), Vec::new());
        for payment in schedule
            .payments()
            .filter(|payment| (begins..=event.day).contains(&payment.day))
        {
            if self.control.cancelled() {
                return Ok(None);
            }
            let paid = payment
                .interest
                .checked_add(payment.principal)
                .ok_or_else(Fault::overflow)?;
            match lines
                .binary_search_by_key(&payment.day, |(due, _)| *due)
                .ok()
                .map(|at| lines[at].1)
            {
                None => missed.push((payment.day, payment.principal)),
                Some(Some(amount)) if amount < paid => {
                    let principal = amount
                        .checked_sub(payment.interest)
                        .ok_or_else(Fault::overflow)?
                        .clamp(Money::ZERO, payment.principal);
                    short.push((payment.day, payment.principal - principal));
                }
                Some(Some(amount)) if amount > paid => extra.push((payment.day, amount - paid)),
                _ => {}
            }
        }
        let one_extra = extra.iter().find(|(_, amount)| *amount == gap).copied();
        let mut causes = Vec::new();
        if !missed.is_empty() && sum(&missed)? == gap {
            causes.push(Cause::Missed(missed));
        }
        if !short.is_empty() && sum(&short)? == gap {
            causes.push(Cause::Short(short));
        }
        if let Some(line) = one_extra {
            causes.push(Cause::Extra(vec![line]));
        } else if !extra.is_empty() && sum(&extra)? == gap {
            causes.push(Cause::Extra(extra));
        }
        match causes.as_slice() {
            [] => diagnostic.message.push_str(&format!("\nno cause explains it: {gap} {unit} is not the principal of the payments no line keeps, of short payments, or of an extra")),
            [cause] => {
                diagnostic.message.push_str(&format!("\nlikely cause: {}: ", cause.name()));
                for (index, (due, amount)) in cause.lines().iter().enumerate() {
                    if index != 0 { diagnostic.message.push_str(", "); }
                    diagnostic.message.push_str(&format!("{due} ({amount} {unit})"));
                    if matches!(cause, Cause::Missed(_)) {
                        diagnostic.fixes.push(fix(event, format!("Write the payment of {due}, if it was made"), format!("{due} {name}\n")));
                        diagnostic.fixes.push(fix(event, format!("Or say the payment of {due} was not owed"), format!("{due} {name} waived\n")));
                    }
                }
                diagnostic.message.push_str(&format!(" explains exactly the {gap} {unit} difference"));
            }
            causes => {
                diagnostic.message.push_str("\nno cause is named: ");
                for (index, cause) in causes.iter().enumerate() {
                    if index != 0 { diagnostic.message.push_str(" and "); }
                    diagnostic.message.push_str(cause.name());
                }
                diagnostic.message.push_str(" explain the difference alike, so the statement alone cannot say which");
            }
        }
        Ok(Some((gap, diagnostic)))
    }
}
