use axiom_kernel::{expr::Value, *};
use std::sync::Arc;
const SOURCE: &str = include_str!("fixtures/date-views.ax");
fn day(text: &str) -> Day {
    text.parse().unwrap()
}
fn warnings(snapshot: &Snapshot) -> usize {
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
        .run()
        .diagnostics
        .iter()
        .filter(|d| d.code == Code::Law && d.severity == Severity::Warning)
        .count()
}
fn balance(snapshot: &Snapshot) -> Money {
    let book = snapshot.book();
    snapshot.run().balance(
        book.names().get("checking").unwrap(),
        book.base(),
        snapshot.at(),
    )
}
fn ceiling(snapshot: &Snapshot) -> Quantity {
    let book = snapshot.book();
    let value: Value = match book
        .property_at(
            book.names().get("checking").unwrap(),
            "ceiling",
            snapshot.at(),
        )
        .unwrap()
    {
        PropertyRef::Value(value) => value,
        PropertyRef::Expression(id) => book
            .expression(id)
            .evaluate(&axiom_kernel::expr::Constant(book))
            .unwrap(),
    };
    value.quantity(book.base(), 2).unwrap()
}
#[test]
fn date_views_share_one_revision_and_keep_old_financial_readers_independent() {
    let january = Snapshot::new(vec![Source::new("book.ax", SOURCE)], day("2026-01-31"));
    let old = format!("{:?}", january.run());
    let february = january.on(day("2026-02-15"));
    let march = january.on(day("2026-03-02"));
    assert!(std::ptr::eq(january.book(), february.book()));
    assert!(std::ptr::eq(january.book(), march.book()));
    assert_eq!(january.revision().as_ptr(), february.revision().as_ptr());
    assert_eq!(january.revision(), january.book().revision());
    assert_eq!((warnings(&january), warnings(&february)), (0, 1));
    assert_eq!(
        (ceiling(&january).value, ceiling(&february).value),
        (Money::from(200), Money::from(100))
    );
    assert_eq!(
        (balance(&january), balance(&march)),
        (Money::from(820), Money::from(800))
    );
    assert!(!std::ptr::eq(january.run(), february.run()));
    assert_eq!(format!("{:?}", january.run()), old);
    assert_eq!(january.at(), day("2026-01-31"));
    assert_eq!(
        february
            .run()
            .counted(february.book().names().get("once").unwrap(), 2026),
        Some(Money::ONE)
    );
}
#[test]
fn source_undo_redo_uses_the_current_date_without_losing_history_or_old_views() {
    let mut session = Session::new(vec![Source::new("book.ax", SOURCE)], day("2026-01-31"));
    let a = session.snapshot();
    let a_run = format!("{:?}", a.run());
    session.set_date(a.at());
    assert!(Arc::ptr_eq(&a, &session.snapshot()));
    let change = session.replace(
        "book.ax",
        SOURCE.replace("merchant 20 USD", "merchant 40 USD"),
    );
    let b = session.snapshot();
    assert_ne!(a.revision(), b.revision());
    assert!(session.undo());
    assert!(
        Arc::ptr_eq(&a, &session.snapshot()),
        "same-date history retains its existing cache"
    );
    assert!(session.redo());
    assert!(Arc::ptr_eq(&b, &session.snapshot()));
    session.set_date(day("2026-03-02"));
    let march = session.snapshot();
    assert_eq!(march.revision(), change.after);
    assert_eq!(balance(&march), Money::from(780));
    assert!(session.undo());
    let undone = session.snapshot();
    assert_eq!(undone.at(), day("2026-03-02"));
    assert_eq!(undone.revision(), a.revision());
    assert_eq!(balance(&undone), Money::from(800));
    assert!(std::ptr::eq(undone.book(), a.book()));
    session.set_date(day("2026-02-15"));
    assert!(session.redo(), "date changes retain the source redo stack");
    let redone = session.snapshot();
    assert_eq!(redone.at(), day("2026-02-15"));
    assert_eq!(redone.revision(), b.revision());
    assert_eq!(
        redone.book().sources()[0].text(),
        b.book().sources()[0].text()
    );
    assert_eq!(warnings(&redone), 1);
    assert!(std::ptr::eq(redone.book(), b.book()));
    assert_eq!(a.at(), day("2026-01-31"));
    assert_eq!(format!("{:?}", a.run()), a_run);
    assert_eq!(balance(&march), Money::from(780));
    let before = session.snapshot();
    session.set_date(before.at());
    assert!(Arc::ptr_eq(&before, &session.snapshot()));
}
