use axiom_kernel::{
    query::{Cell, Query, View},
    *,
};
use std::{
    borrow::Cow,
    mem::{align_of, size_of},
};

#[allow(dead_code)]
enum LegacyCell<'a> {
    Text(Cow<'a, str>),
    Amount { value: Money, unit: Cow<'a, str> },
    Date(Day),
    Number(i64),
    Empty,
}
fn snapshot() -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            "use std\naccount cash : bank\naccount pocket : cash\n2026-01-01 cash <- client 11 USD\n2026-01-02 pocket <- client 7 USD\n2026-01-03 cash -> merchant 1 USD \"pocket\"\n",
        )],
        "2026-01-31".parse().unwrap(),
    )
}
#[test]
fn linked_and_legacy_cells_round_trip_without_layout_growth() {
    assert_eq!(size_of::<Cell>(), size_of::<LegacyCell>());
    assert_eq!(align_of::<Cell>(), align_of::<LegacyCell>());
    eprintln!(
        "Cell layout: {} bytes, alignment {}",
        size_of::<Cell>(),
        align_of::<Cell>()
    );
    for wire in [
        serde_json::json!({"type":"text","value":"cash"}),
        serde_json::json!({"type":"amount","value":{"value":"1.00","unit":"USD"}}),
        serde_json::json!({"type":"date","value":"2026-01-31"}),
        serde_json::json!({"type":"number","value":7}),
        serde_json::json!({"type":"empty"}),
        serde_json::json!({"type":"text","value":"cash","link":"kind"}),
    ] {
        let cell: Cell<'static> = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(serde_json::to_value(&cell).unwrap(), wire);
        assert_eq!(matches!(cell, Cell::Name(_)), wire.get("link").is_some());
    }
    for wire in [
        serde_json::json!({"type":"text","value":"cash","extra":true}),
        serde_json::json!({"type":"text","value":"cash","link":"kind","extra":true}),
        serde_json::json!({"type":"wrong","value":"cash","link":"kind"}),
        serde_json::json!({"type":"amount","value":"cash","link":"kind"}),
        serde_json::json!({"type":"text","value":"cash","link":"wrong"}),
    ] {
        assert!(serde_json::from_value::<Cell<'static>>(wire).is_err());
    }
}
#[test]
fn noun_names_borrow_then_detach_and_memos_remain_plain_text() {
    let table = {
        let snapshot = snapshot();
        assert!(
            !snapshot.run().has_errors(),
            "{:?}",
            snapshot.run().diagnostics
        );
        let table = snapshot.query(&Query {
            view: View::Register,
            ..Default::default()
        });
        assert!(table.cells.iter().any(|cell| matches!(cell, Cell::Name(name) if name.namespace==Namespace::Value && matches!(name.name, Cow::Borrowed("cash")))));
        assert!(
            table
                .cells
                .iter()
                .any(|cell| matches!(cell, Cell::Text(text) if text=="pocket"))
        );
        let before = serde_json::to_value(&table).unwrap();
        let owned = table.into_owned();
        assert_eq!(serde_json::to_value(&owned).unwrap(), before);
        owned
    };
    assert!(table.cells.iter().any(|cell| matches!(cell, Cell::Name(name) if name.name=="cash" && matches!(name.name, Cow::Owned(_)))));
    serde_json::to_string(&table).unwrap();
}
#[test]
fn exact_namespace_selection_separates_kind_cash_from_value_cash_bank() {
    let snapshot = snapshot();
    for (namespace, expected, excluded) in
        [(Namespace::Value, "11", "7"), (Namespace::Kind, "7", "11")]
    {
        let table = snapshot.query(&Query {
            view: View::Why,
            target: Some("cash".into()),
            target_namespace: Some(namespace),
            ..Default::default()
        });
        assert!(table.diagnostics.is_empty());
        assert!(
            table
                .cells
                .iter()
                .any(|cell| matches!(cell, Cell::Amount{value,..} if value.to_string()==expected))
        );
        assert!(
            !table
                .cells
                .iter()
                .any(|cell| matches!(cell, Cell::Amount{value,..} if value.to_string()==excluded))
        );
        let row = table.row(0).unwrap();
        assert!(
            matches!(&row[1],Cell::Name(name) if name.namespace==namespace && name.name=="cash")
        );
        let location = table.rows[0].location.unwrap();
        let source = snapshot.book().source(location.file).unwrap();
        assert_eq!(&source.text()[location.span.range()], "cash");
        assert_eq!(
            location.file as usize >= snapshot.book().sources().len(),
            namespace == Namespace::Kind
        );
    }
    let table = snapshot.query(&Query {
        view: View::Why,
        target: Some("me".into()),
        target_namespace: Some(Namespace::Value),
        ..Default::default()
    });
    assert!(
        !table
            .rows
            .iter()
            .any(|row| row.location == Some(Location::default()))
    );
    assert!(
        snapshot
            .query(&Query {
                view: View::Why,
                target: Some("ca*".into()),
                target_namespace: Some(Namespace::Value),
                ..Default::default()
            })
            .diagnostics
            .iter()
            .any(|d| d.code == Code::UnknownName)
    );
}

#[test]
fn links_use_full_names_and_decorated_available_labels_stay_text() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "book.ax",
            "use std\ncommodity EUR : currency\naccount me/checking : bank\naccount euro : bank\nopening 2026-01-01\n  me/checking 3 USD\n  euro 2 EUR\n",
        )],
        "2026-01-31".parse().unwrap(),
    );
    let table = snapshot.query(&Query::default());
    assert!(table.cells.iter().any(|cell| matches!(cell,Cell::Name(name) if name.namespace==Namespace::Value && name.name=="me/checking")));
    let why = snapshot.query(&Query {
        view: View::Why,
        target: Some("me/checking".into()),
        target_namespace: Some(Namespace::Value),
        ..Default::default()
    });
    assert!(why.diagnostics.is_empty());
    assert!(matches!(&why.row(0).unwrap()[1],Cell::Name(name) if name.name=="me/checking"));
    let available = snapshot.query(&Query {
        view: View::Available,
        ..Default::default()
    });
    assert!(
        available
            .cells
            .iter()
            .any(|cell| matches!(cell,Cell::Text(text) if text=="euro (2.00 EUR)"))
    );
}
