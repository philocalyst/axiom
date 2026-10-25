use axiom_kernel::{
    query::{Cell, Query, Table, View},
    *,
};
use std::borrow::Cow;

#[test]
fn reports_borrow_book_names_and_can_detach_without_changing_the_wire_format() {
    let table = {
        let snapshot = Snapshot::new(
            vec![Source::new(
                "book.ax",
                "account checking : bank
2026-01-02 checking <- client 100 USD
",
            )],
            "2026-01-31".parse().unwrap(),
        );
        let balances = snapshot.query(&Query::default());
        assert!(matches!(
            &balances.row(0).unwrap()[0],
            Cell::Name(name) if matches!(name.name, Cow::Borrowed("checking"))
        ));
        assert!(matches!(
            &balances.row(0).unwrap()[1],
            Cell::Amount {
                unit: Cow::Borrowed("USD"),
                ..
            }
        ));
        let register = snapshot.query(&Query {
            view: View::Register,
            ..Query::default()
        });
        assert!(
            matches!(&register.row(0).unwrap()[0], Cell::Date(day) if day.to_string() == "2026-01-02")
        );
        let encoded = serde_json::to_value(&register).unwrap();
        assert_eq!(
            encoded["cells"][0],
            serde_json::json!({"type":"date", "value":"2026-01-02"})
        );
        let decoded: Table<'static> = serde_json::from_value(encoded.clone()).unwrap();
        assert_eq!(serde_json::to_value(decoded).unwrap(), encoded);
        register.into_owned()
    };
    assert!(
        matches!(&table.row(0).unwrap()[2], Cell::Name(name) if matches!(&name.name, Cow::Owned(value) if value == "checking"))
    );
    assert_eq!(table.rows.len(), 1);
}
