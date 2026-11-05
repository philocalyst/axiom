//! The six mutable-ledger source cases omitted by the archived CLI bridge.
//! Original source constants and transition order, on the native fold phases.
use super::*;
const CLOSING: &str = include_str!("../../tests/fixtures/reference-protocol/closing.ax");
const INSURANCE: &str = include_str!("../../tests/fixtures/reference-protocol/insurance.ax");
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn book(source: &str) -> Book {
    let book = crate::compile(vec![Source::new("axiom.ax", source)]);
    assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
    book
}
fn fold(book: &Book, until: Day) -> Fold<'_> {
    let (fold, resolved) = prepare_controlled(
        book,
        Selection::all(book),
        until,
        &[],
        Some(until),
        false,
        axiom_syntax::Never,
    );
    assert!(resolved.is_none());
    fold
}
fn payment(book: &Book) -> Event {
    let mut event = book
        .events
        .iter()
        .find(|e| e.action == Action::Transfer)
        .unwrap()
        .clone();
    event.day = day("2026-01-15");
    event.quantity.as_mut().unwrap().value = Money::from(50);
    event
}
fn errors(fold: &Fold<'_>, code: Code) -> usize {
    fold.state
        .run
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error && d.code == code)
        .count()
}
fn open(fold: &mut Fold<'_>, day: Day) {
    fold.advance_open(fold.selected.iter(), day, false, true, None);
}

#[test]
fn a_flow_applied_on_a_day_whose_closings_are_still_to_come_is_counted_by_them() {
    let book = book(CLOSING);
    let day = day("2026-01-15");
    let mut ledger = fold(&book, day);
    open(&mut ledger, day);
    ledger.advance_open(std::iter::once(&payment(&book)), day, false, true, None);
    ledger.advance(std::iter::empty::<&Event>(), day, false, true);
    assert_eq!(errors(&ledger, Code::Law), 1);
}

#[test]
fn a_view_checkpoint_preserves_closings_after_same_day_flows() {
    let book = book(CLOSING);
    let day = day("2026-01-15");
    let mut before = fold(&book, day);
    open(&mut before, day);
    let mut resumed = before.clone();
    resumed.advance_open(std::iter::once(&payment(&book)), day, false, true, None);
    resumed.advance(std::iter::empty::<&Event>(), day, false, true);
    assert_eq!(errors(&resumed, Code::Law), 1);
    let closed = resumed.state.memory.agenda.next;
    resumed.advance(std::iter::empty::<&Event>(), day, false, true);
    assert_eq!(resumed.state.memory.agenda.next, closed);
    assert_eq!(errors(&resumed, Code::Law), 1, "the saved day closes once");
    assert_eq!(errors(&before, Code::Law), 0);
}

#[test]
fn advancing_to_an_earlier_day_keeps_the_checkpoint_boundary() {
    let book = book(CLOSING);
    let day = day("2026-01-15");
    let mut ledger = fold(&book, day);
    open(&mut ledger, day);
    let frontier = ledger.state.memory.agenda.next;
    ledger.advance(
        std::iter::empty::<&Event>(),
        day.add_days(-1).unwrap(),
        false,
        true,
    );
    assert_eq!(ledger.state.memory.agenda.next, frontier);
    let mut resumed = ledger.clone();
    resumed.advance_open(std::iter::once(&payment(&book)), day, false, true, None);
    resumed.advance(std::iter::empty::<&Event>(), day, false, true);
    assert_eq!(errors(&resumed, Code::Law), 1);
}

#[test]
fn resuming_after_an_applied_flow_keeps_its_cause_sequence() {
    let book = book(CLOSING);
    let day = day("2026-01-15");
    let payment = payment(&book);
    let mut ledger = fold(&book, day);
    open(&mut ledger, day);
    ledger.advance_open(std::iter::once(&payment), day, false, true, None);
    let posted = ledger.state.run.postings.len();
    let mut resumed = ledger.clone();
    resumed.advance_open(std::iter::once(&payment), day, false, true, None);
    resumed.advance(std::iter::empty::<&Event>(), day, false, true);
    assert_eq!(resumed.state.run.postings.len(), posted + 1);
    ledger.advance_open(std::iter::once(&payment), day, false, true, None);
    ledger.advance(std::iter::empty::<&Event>(), day, false, true);
    assert_eq!(
        continuation_tests::checked(&book, &resumed.state.run),
        continuation_tests::checked(&book, &ledger.state.run)
    );
    assert_eq!(
        resumed
            .state
            .run
            .counted(book.names.get("paid").unwrap(), 2025),
        Some(Money::from(200))
    );
}

#[test]
fn a_flow_applied_on_a_day_already_closed_is_late_for_its_closings() {
    let book = book(CLOSING);
    let day = day("2026-01-15");
    let mut ledger = fold(&book, day);
    ledger.advance(ledger.selected.iter(), day, false, true);
    ledger.advance_open(std::iter::once(&payment(&book)), day, false, true, None);
    ledger.advance(
        std::iter::empty::<&Event>(),
        super::reference_protocol_tests::day("2026-12-31"),
        false,
        true,
    );
    assert_eq!(errors(&ledger, Code::Law), 0);
}

#[test]
fn a_planned_flow_reaches_the_months_ahead_as_its_ledger_advances() {
    let source = format!("{INSURANCE}2025-12-01 checking -> landlord 50 USD #rent\n");
    let book = book(&source);
    let mut ledger = fold(&book, day("2026-03-31"));
    ledger.advance(ledger.selected.iter(), day("2025-12-31"), false, true);
    let mut prepaid = book
        .events
        .iter()
        .find(|e| e.day == day("2025-12-01"))
        .unwrap()
        .clone();
    prepaid.day = day("2026-01-10");
    prepaid.covers = Some((prepaid.day, day("2026-03-31")));
    prepaid.quantity.as_mut().unwrap().value = Money::from(1200);
    let mut fork = ledger.clone();
    fork.advance_open(std::iter::once(&prepaid), prepaid.day, true, true, None);
    assert_eq!(
        fork.state
            .run
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::OverBudget)
            .count(),
        1,
        "January, where the flow lands: {:?}; limits {:?}",
        fork.state.run.diagnostics,
        fork.state.run.limits
    );
    fork.advance(std::iter::empty::<&Event>(), day("2026-03-31"), true, true);
    assert_eq!(
        fork.state
            .run
            .diagnostics
            .iter()
            .filter(|d| d.code == Code::OverBudget)
            .count(),
        3,
        "February and March as the fork reaches them"
    );
}

#[test]
fn an_itemized_paid_for_split_keeps_the_header_and_each_legs_due_override() {
    for text in [
        include_str!("../../tests/fixtures/reference-protocol/itemized-paid-for-0.ax"),
        include_str!("../../tests/fixtures/reference-protocol/itemized-paid-for-1.ax"),
    ] {
        let book = book(text);
        let header = book
            .events
            .iter()
            .find(|event| event.day == day("2025-03-01"))
            .unwrap();
        let Action::Compound(flow) = header.action else {
            panic!("one grouped split")
        };
        let flow = &book.flows[flow as usize];
        assert_eq!(book.text(header.from), "assets/checking");
        assert_eq!(
            header.quantity,
            Some(Quantity::new(Money::from(3150), book.base))
        );
        assert_eq!(flow.parts.len(), 3);
        let legs: Vec<_> = book.parts[flow.parts.clone()]
            .iter()
            .map(|part| {
                (
                    book.text(part.to),
                    if part.attribution.payee == Sym(0) {
                        book.text(part.to)
                    } else {
                        book.text(part.attribution.payee)
                    },
                    (part.tie != Sym(0)).then(|| book.text(part.tie)),
                    part.due.or(header.due),
                )
            })
            .collect();
        assert_eq!(
            legs,
            [
                ("landlord", "landlord", None, Some(day("2025-03-08"))),
                ("landlord", "landlord", Some("ben"), Some(day("2025-03-08"))),
                (
                    "landlord",
                    "landlord",
                    Some("cleo"),
                    Some(day("2025-03-15"))
                ),
            ]
        );
    }
}
