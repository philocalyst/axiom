//! A planned invocation borrows authored metadata and binds concrete operands.
use super::{SourceTemplate, TemplateHeader};
use crate::{
    Action, Book, Event, ExchangeKind, Mode, Quantity, Sym,
    flow::Bound,
    ledger::{Amount, Amounts, AuthoredMotion, MotionRef, Place},
};

impl SourceTemplate<'_> {
    /// Materialize authored metadata without evaluating its original operands.
    /// Callers choose the new day and their policy for codes, waiver and basis.
    pub fn projected_event(self, book: &Book, out: Quantity, received: Quantity) -> Option<Event> {
        self.projected_amounts(book, Amounts::known(out, received))
    }
    pub fn projected_amounts(self, book: &Book, amounts: Amounts) -> Option<Event> {
        let primary = amounts
            .outgoing
            .known()
            .or_else(|| amounts.incoming.known())?;
        let (mut event, claim) = match self {
            Self::Event(event) => (event.clone(), event.action == Action::Claim),
            Self::Part {
                header: TemplateHeader::Event(header),
                part,
                site,
            } => (
                Bound {
                    site,
                    part: Some(part),
                    quantity: primary,
                    received: None,
                    from: if part.from == Sym(0) {
                        header.from
                    } else {
                        part.from
                    },
                    to: if part.to == Sym(0) {
                        header.to
                    } else {
                        part.to
                    },
                }
                .event(header, book),
                matches!(header.action, Action::ClaimItems(_)),
            ),
            _ => return None,
        };
        event.source = self.projected_source()?;
        event.cause = Some(event.cause.unwrap_or(event.anchor));
        event.mode = Mode::Planned;
        event.unknown = Default::default();
        event.waived = false;
        match amounts.complete() {
            Some((out, received)) => {
                event.quantity = Some(out);
                if claim {
                    event.action = Action::Claim;
                    event.received = None;
                } else if event.action == Action::Exchange
                    || out.unit != received.unit
                    || out.value != received.value
                {
                    event.action = Action::Exchange;
                    event.received = Some(received);
                    event.price = None;
                    event.exchange = ExchangeKind::Direct;
                } else {
                    event.action = Action::Transfer;
                    event.received = (!out.same_representation(received)).then_some(received);
                }
            }
            None => {
                if claim {
                    return None;
                }
                event.action = Action::Exchange;
                event.set_amounts(amounts);
            }
        }
        Some(event)
    }
}

impl MotionRef<'_> {
    /// Bind one actual motion, including its solved exchange arrival. Native
    /// claim operands come from their direct claim source, never display labels.
    pub fn projected_event(self, book: &Book) -> Option<Event> {
        self.projected_operands(book, self.amounts())
    }
    fn projected_operands(self, book: &Book, amounts: Amounts) -> Option<Event> {
        let mut event = self.template?.projected_amounts(book, amounts)?;
        if event.action != Action::Claim
            && let (Place::Account(from), Place::Account(to)) = (self.posting.from, self.posting.to)
        {
            event.from = from;
            event.to = to;
        }
        event.day = self.authored_day;
        event.attribution = self.posting.attribution;
        event.covers = self.posting.covers;
        Some(event)
    }
}

impl AuthoredMotion<'_> {
    pub fn projected_event(self, book: &Book) -> Option<Event> {
        self.source.projected_operands(
            book,
            Amounts {
                outgoing: Amount::Known(self.quantity),
                incoming: self.received,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Money, Source, provenance::SourceUse};
    fn compiled(text: &str) -> Book {
        let book = crate::compile(vec![Source::new(
            "main.ax",
            format!("use std\nbase USD\n{text}"),
        )]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        book
    }
    #[test]
    fn scale_only_arrivals_remain_transfers_with_exact_operands() {
        let book = compiled(
            "account checking : bank\nentity vendor-z\n2026-01-02 checking -> vendor-z 1 USD\n",
        );
        let source = book
            .events
            .iter()
            .find(|e| e.action == Action::Transfer)
            .unwrap();
        let out = Quantity::new("1.0".parse().unwrap(), book.base);
        let received = Quantity::new("1.00".parse().unwrap(), book.base);
        let event = SourceTemplate::Event(source)
            .projected_event(&book, out, received)
            .unwrap();
        assert_eq!(event.action, Action::Transfer);
        assert!(event.quantity.unwrap().same_representation(out));
        assert!(event.received.unwrap().same_representation(received));
        assert!(matches!(event.source, SourceUse::Projected { .. }));
    }
    #[test]
    fn native_claim_projection_retains_original_debtor_and_creditor() {
        let book = compiled("entity me\nentity vendor-z\n2026-01-02 me owes vendor-z 10 USD\n");
        let run = crate::evaluate(&book, "2026-01-03".parse().unwrap());
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let motion = run.authored_motions(&book).next().unwrap().unwrap();
        let event = motion.projected_event(&book).unwrap();
        assert_eq!(event.action, Action::Claim);
        assert_eq!(event.from, book.names.get("me").unwrap());
        assert_eq!(event.to, book.names.get("vendor-z").unwrap());
    }
    #[test]
    fn direct_exchange_uses_both_actual_commodity_operands() {
        let book = compiled(
            "account checking : bank\naccount foreign : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking 10 USD -> foreign 3 EUR\n",
        );
        let run = crate::evaluate(&book, "2026-01-03".parse().unwrap());
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let motion = run.authored_motions(&book).next().unwrap().unwrap();
        let event = motion.projected_event(&book).unwrap();
        assert_eq!(event.action, Action::Exchange);
        assert!(event.quantity.unwrap().same_representation(motion.quantity));
        assert!(
            event
                .received
                .unwrap()
                .same_representation(motion.received.known().unwrap())
        );
        assert_eq!(event.quantity.unwrap().unit, book.base);
        assert_eq!(event.received.unwrap().unit, book.names.get("EUR").unwrap());
        assert!(event.price.is_none());
    }
    #[test]
    fn partial_settlements_materialize_one_full_authored_operand() {
        let book = compiled(
            "account checking : bank\nentity vendor-z\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> vendor-z (30 USD) ^payment\n2026-01-03 ^payment settled 10 USD\n2026-01-04 ^payment settled 20 USD\n",
        );
        let run = crate::evaluate(&book, "2026-01-05".parse().unwrap());
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        let motions: Vec<_> = run
            .authored_motions(&book)
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(motions.len(), 1);
        let event = motions[0].projected_event(&book).unwrap();
        assert_eq!(event.quantity.unwrap().value, Money::from(30));
        assert_eq!(event.day, "2026-01-02".parse().unwrap());
        assert_eq!(event.mode, Mode::Planned);
    }
    #[test]
    fn concrete_projection_does_not_rerun_an_authored_live_expression() {
        let book = compiled(
            "account checking : bank\naccount reserve : bank\nopening 2026-01-01\n  checking 100 USD\n2026-01-02 checking -> reserve 25% of checking.balance\n",
        );
        let source = book
            .events
            .iter()
            .find(|e| e.action == Action::Transfer)
            .unwrap();
        let quantity = Quantity::new(Money::from(10), book.base);
        let mut event = SourceTemplate::Event(source)
            .projected_event(&book, quantity, quantity)
            .unwrap();
        event.day = "2026-02-01".parse().unwrap();
        let run = crate::ledger::evaluate_events(&book, event.day, &[event], true);
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        assert_eq!(
            run.balance(book.names.get("checking").unwrap(), book.base, run.at),
            Money::from(65)
        );
    }
}
