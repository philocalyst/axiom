use axiom_kernel::{Binding, Location, Money, Snapshot, Source, Span};

fn book(lines: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!(
                "use std\naccount checking : bank\naccount savings : bank\nopening 2026-01-01\n  checking 100 USD\n{lines}"
            ),
        )],
        "2026-01-31".parse().unwrap(),
    )
}
fn location(snapshot: &Snapshot, text: &str) -> Location {
    let start = snapshot.book().sources()[0].text().find(text).unwrap() as u32;
    Location {
        file: 0,
        span: Span { start, end: start },
    }
}
fn balance(snapshot: &Snapshot, account: &str) -> Money {
    snapshot.run().balance(
        snapshot.book().names().get(account).unwrap(),
        snapshot.book().base(),
        snapshot.at(),
    )
}
fn renamed(snapshot: &Snapshot, at: Location, name: &str) -> Snapshot {
    let edits = snapshot.rename(at, name).unwrap();
    let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
    Snapshot::new(
        vec![
            snapshot.book().sources()[0].with_text(
                axiom_syntax::apply(snapshot.book().sources()[0].text(), &edits).unwrap(),
            ),
        ],
        snapshot.at(),
    )
}
#[test]
fn journal_flow_and_assertion_holding_have_distinct_receivers() {
    for source in [
        "checking -> savings 25% of from.balance",
        "savings 25% of from.balance <- checking",
    ] {
        let snapshot = book(&format!("2026-01-02 {source}\n"));
        assert!(
            !snapshot.run().has_errors(),
            "{source}: {:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(balance(&snapshot, "savings"), Money::from(25));
    }
    let assertion = book("2026-01-02 checking = 100% of self.balance\n");
    assert!(
        !assertion.run().has_errors(),
        "{:?}",
        assertion.run().diagnostics
    );
    for value in [
        "self.balance",
        "self.from",
        "self.amount",
        "self.owner",
        "self.date",
        "self.purpose",
        "self.unit",
        "self.kind",
        "self.year",
    ] {
        let snapshot = book(&format!("2026-01-02 checking -> savings 25% of {value}\n"));
        assert!(
            snapshot
                .run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("a flow has no fields")),
            "{value}: {:?}",
            snapshot.run().diagnostics
        );
        assert_eq!(balance(&snapshot, "checking"), Money::from(100));
        assert!(snapshot.run().postings.is_empty());
    }
}
#[test]
fn unavailable_context_names_cannot_fall_through_to_globals() {
    for value in ["balance", "gain", "basis", "proceeds", "held", "remaining"] {
        let snapshot = book(&format!(
            "account {value} : bank\n2026-01-02 checking -> savings 25% of {value}\n"
        ));
        assert!(
            snapshot
                .run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("is not available in this context")),
            "{value}: {:?}",
            snapshot.run().diagnostics
        );
        // Select the authored operand, rather than the declaration preceding it.
        let offset = snapshot.book().sources()[0].text().rfind(value).unwrap() as u32;
        assert!(
            snapshot
                .book()
                .reference_at(0, offset)
                .unwrap()
                .binding()
                .is_none()
        );
    }
    let snapshot = book("account river : bank\n2026-01-02 checking -> savings 25% of balance\n");
    let changed = renamed(&snapshot, location(&snapshot, "river : bank"), "harbor");
    assert!(
        changed.book().sources()[0]
            .text()
            .contains("25% of balance")
    );
    let assertion = book("2026-01-02 checking = 100% of balance\n");
    assert!(
        assertion
            .run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("is not available in this context"))
    );
    let recursive = book("2026-01-02 checking -> savings 25% of abs(amount)\n");
    assert!(
        recursive
            .run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("cannot read its own unresolved value")),
        "{:?}",
        recursive.run().diagnostics
    );
}
#[test]
fn dotted_local_identity_precedes_receiver_decomposition() {
    for name in ["river.balance", "other/river.balance"] {
        let snapshot = book(&format!(
            "account river : bank\n  law inspect\n    on in\n    let {name} = 1 USD\n    count {name} as observed\n2026-01-02 river <- client 10 USD\n"
        ));
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        let start = snapshot.book().sources()[0]
            .text()
            .find(&format!("{name} as observed"))
            .unwrap() as u32;
        let reference = snapshot.book().reference_at(0, start).unwrap();
        assert!(matches!(reference.binding(), Some(Binding::Local(_))));
        assert_eq!(
            &snapshot.book().sources()[0].text()[reference.location.span.range()],
            name
        );
        assert_eq!(
            snapshot
                .book()
                .references_to(reference.binding().unwrap())
                .count(),
            2
        );
        let global = renamed(&snapshot, location(&snapshot, "river : bank"), "harbor");
        assert!(
            global.book().sources()[0]
                .text()
                .contains(&format!("count {name} as observed"))
        );
        assert_eq!(
            global.run().tallies.values().copied().sum::<Money>(),
            Money::ONE
        );
        let local = renamed(&snapshot, reference.location, "seed");
        assert!(
            local.book().sources()[0]
                .text()
                .contains("let seed = 1 USD\n    count seed as observed")
        );
        assert_eq!(
            local.run().tallies.values().copied().sum::<Money>(),
            Money::ONE
        );
    }
}

#[test]
fn law_availability_keeps_local_shadowing_and_always_balance() {
    let available = book(
        "account river : bank\n  law inspect\n    always\n    count balance as observed\nopening 2026-01-01\n  river 7 USD\n",
    );
    assert!(
        !available.run().has_errors(),
        "{:?}",
        available.run().diagnostics
    );
    for value in ["gain", "basis", "proceeds", "held", "balance", "remaining"] {
        let unavailable = book(&format!(
            "account river : bank\n  law inspect\n    on in\n    count {value} as observed\n2026-01-02 river <- client 10 USD\n"
        ));
        assert!(
            unavailable
                .run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("is not available in this context")),
            "{value}: {:?}",
            unavailable.run().diagnostics
        );
        let local = book(&format!(
            "account river : bank\n  law inspect\n    on in\n    let {value} = 1 USD\n    count {value} as observed\n2026-01-02 river <- client 10 USD\n"
        ));
        assert!(
            !local.run().has_errors(),
            "{value}: {:?}",
            local.run().diagnostics
        );
        assert_eq!(
            local.run().tallies.values().copied().sum::<Money>(),
            Money::ONE
        );
    }
}
