use axiom_kernel::{
    query::{Cell, Query, Table, View},
    *,
};
fn day(s: &str) -> Day {
    s.parse().unwrap()
}
fn snapshot(text: &str, at: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("book.ax", text)], day(at))
}
fn query(s: &Snapshot) -> Table<'_> {
    s.query(&Query {
        view: View::Lots,
        ..Default::default()
    })
}
fn row(table: &Table<'_>, account: &str) -> usize {
    table
        .rows
        .iter()
        .enumerate()
        .find(|(i, _)| table.row(*i).unwrap()[0].to_string() == account)
        .unwrap()
        .0
}
fn values(table: &Table<'_>, account: &str) -> Vec<String> {
    table
        .row(row(table, account))
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect()
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
const SOURCE: &str = include_str!("fixtures/lots/valuation.ax");
#[test]
fn prices_unpriced_and_zero_basis_are_independent_typed_values() {
    let s = snapshot(SOURCE, "2026-01-31");
    clean(&s);
    let t = query(&s);
    assert!(t.diagnostics.is_empty());
    assert_eq!(
        t.columns.iter().map(|s| s.as_ref()).collect::<Vec<_>>(),
        [
            "Account",
            "Quantity",
            "Basis",
            "Acquired",
            "Held for",
            "Value",
            "Unrealized",
            "Held",
            "Term",
            "Note"
        ]
    );
    assert_eq!(
        values(&t, "broker"),
        [
            "broker",
            "2 ABC",
            "10 USD",
            "2025-01-01",
            "",
            "20 USD",
            "10 USD",
            "1y30d",
            "long",
            ""
        ]
    );
    assert_eq!(
        values(&t, "euro"),
        [
            "euro",
            "10 EUR",
            "11 USD",
            "2025-12-01",
            "",
            "20 USD",
            "9 USD",
            "1m30d",
            "short",
            ""
        ]
    );
    assert_eq!(values(&t, "zero")[5..7], ["10 USD", "10 USD"]);
    let unpriced = t.row(row(&t, "unpriced")).unwrap();
    assert!(matches!(unpriced[2], Cell::Amount { .. }));
    assert!(matches!(unpriced[5], Cell::Empty));
    assert!(matches!(unpriced[6], Cell::Empty));
    assert!(matches!(unpriced[9], Cell::Empty));
}
#[test]
fn a_known_price_does_not_invent_an_unknown_acquisition_basis() {
    let s = snapshot(
        "commodity RAW : security\naccount raw : brokerage\nopening 2026-01-01\n  raw 3 RAW\n2026-01-02 RAW = 3 USD\n",
        "2026-01-31",
    );
    assert!(
        s.run()
            .diagnostics
            .iter()
            .any(|d| d.code == Code::MissingPrice)
    );
    let t = query(&s);
    let r = t.row(row(&t, "raw")).unwrap();
    assert!(matches!(r[2], Cell::Empty));
    assert_eq!(r[5].to_string(), "9 USD");
    assert!(matches!(r[6], Cell::Empty));
}
#[test]
fn owner_projection_and_at_choose_the_quantity_and_quote_before_valuation() {
    let s = snapshot(SOURCE, "2026-02-28");
    clean(&s);
    let before = serde_json::to_value(s.run().lots().collect::<Vec<_>>()).unwrap();
    for (owner, quantity, basis, value, gain) in [
        ("me", "1.200 ABC", "6 USD", "12.00 USD", "6.00 USD"),
        ("jordan", "0.800 ABC", "4 USD", "8.00 USD", "4.00 USD"),
    ] {
        let t = s.query(&Query {
            view: View::Lots,
            target: Some("broker".into()),
            owner: Some(owner.into()),
            at: Some(day("2026-01-31")),
            until: Some(day("2026-02-28")),
            ..Default::default()
        });
        assert!(t.diagnostics.is_empty(), "{:?}", t.diagnostics);
        assert_eq!(t.rows.len(), 1);
        let r = t.row(0).unwrap();
        for (index, expected) in [(1, quantity), (2, basis), (5, value), (6, gain)] {
            let (expected, unit) = expected.split_once(' ').unwrap();
            assert!(
                matches!(&r[index], Cell::Amount{value,unit:actual} if *value==expected.parse::<Money>().unwrap() && actual==unit),
                "{:?}",
                r[index]
            );
        }
        assert_eq!(r[7].to_string(), "1y30d");
    }
    assert_eq!(values(&query(&s), "broker")[5], "24 USD");
    assert_eq!(
        serde_json::to_value(s.run().lots().collect::<Vec<_>>()).unwrap(),
        before
    );
    assert!(
        s.query(&Query {
            view: View::Lots,
            at: Some(day("2025-12-31")),
            ..Default::default()
        })
        .rows
        .is_empty()
    );
}
#[test]
fn codes_keep_header_local_order_and_ties_keep_the_existing_column() {
    let s = snapshot(
        "use std\naccount checking : bank\nentity client\npurpose work : income\npurpose garden : spending\nentity foundation : grant\n  grant-purpose garden\n2026-01-02 client owes me ^invoice\n  100 USD #work ^first\n  50 USD #work ^second\n2026-01-03 checking <- foundation 20 USD\n",
        "2026-01-31",
    );
    clean(&s);
    let t = query(&s);
    let mut notes: Vec<_> = t
        .rows
        .iter()
        .enumerate()
        .map(|(i, _)| t.row(i).unwrap())
        .filter(|r| r[0].to_string() == "client")
        .map(|r| r[9].to_string())
        .collect();
    notes.sort();
    assert_eq!(notes, ["^invoice · ^first", "^invoice · ^second"]);
    let r = t.row(row(&t, "checking")).unwrap();
    assert_eq!(r[4].to_string(), "foundation");
    assert!(matches!(r[8], Cell::Empty));
    assert!(matches!(r[9], Cell::Empty));
}
#[test]
fn term_crosses_twelve_calendar_months_and_wash_tacking_keeps_acquisition() {
    let source = "commodity ABC : security\naccount broker : brokerage\nopening 2025-01-01\n  broker 1 ABC basis 1 USD since 2024-02-29\n";
    let s = snapshot(source, "2025-02-28");
    clean(&s);
    assert_eq!(values(&query(&s), "broker")[8], "short");
    assert_eq!(
        values(&query(&s.on(day("2025-03-01"))), "broker")[8],
        "long"
    );
    let source = "commodity ABC : security\nkind broker : brokerage\n  select fifo\n  law wash\n    on gain\n    when gain < empty\n    carry -gain to amount.unit within 30d\naccount checking : bank\naccount broker : broker\nopening 2025-12-01\n  checking 100 USD\n  broker 1 ABC basis 20 USD since 2024-12-01\n2025-12-20 checking -> broker 1 ABC @ 10 USD\n2025-12-21 broker 1 ABC -> checking @ 10 USD\n";
    let s = snapshot(source, "2026-01-31");
    clean(&s);
    let t = query(&s);
    let r = t.row(row(&t, "broker")).unwrap();
    assert_eq!(r[3].to_string(), "2025-12-20");
    assert_eq!(r[7].to_string(), "1m11d");
    assert_eq!(r[8].to_string(), "long");
    assert_eq!(r[9].to_string(), "wash matched");
}
#[test]
fn component_adjustments_flow_into_the_same_parcel_basis() {
    let s = snapshot(include_str!("fixtures/asset-parts.ax"), "2025-02-28");
    clean(&s);
    let t = query(&s);
    assert_eq!(t.rows.len(), 1);
    assert_eq!(s.run().asset_parts.len(), 2);
    assert_eq!(values(&t, "condo")[2], "1165 USD");
    for (i, _) in t.rows.iter().enumerate() {
        let r = t.row(i).unwrap();
        let account = s.book().names().get(&r[0].to_string()).unwrap();
        let basis = s
            .run()
            .lots()
            .filter(|l| s.run().positions[l.position as usize].key.place.label() == account)
            .filter_map(|l| l.basis())
            .sum::<Money>();
        assert!(matches!(r[2],Cell::Amount{value,..} if value==basis));
    }
}

#[test]
fn inverse_fx_and_owner_cent_boundaries_use_shared_conversion_and_allocation() {
    let s = snapshot(
        &SOURCE.replace("EUR = 2 USD", "USD = 0.5 EUR"),
        "2026-01-31",
    );
    clean(&s);
    assert!(
        matches!(query(&s).row(row(&query(&s),"euro")).unwrap()[5],Cell::Amount{value,..} if value==Money::from(20))
    );
    let s = snapshot(
        "commodity ABC : security\n  precision 2\nentity me\nentity jordan\naccount shared : brokerage\n  owner me, jordan\nopening 2026-01-01\n  shared 0.01 ABC basis 0.01 USD\n2026-01-01 ABC = 1 USD\n",
        "2026-01-31",
    );
    clean(&s);
    let owned = |owner: &str| {
        s.query(&Query {
            view: View::Lots,
            owner: Some(owner.into()),
            ..Default::default()
        })
    };
    assert!(owned("jordan").rows.is_empty());
    let t = owned("me");
    let r = t.row(0).unwrap();
    for index in [1, 2, 5] {
        assert!(
            matches!(r[index],Cell::Amount{value,..} if value=="0.01".parse::<Money>().unwrap())
        );
    }
    assert!(matches!(r[6],Cell::Amount{value,..} if value==Money::ZERO));
}

#[test]
fn conversion_overflow_stays_unavailable_instead_of_zero_or_basis() {
    let s = snapshot(
        "commodity BIG : security\n  precision 0\naccount broker : brokerage\nopening 2026-01-01\n  broker 79228162514264337593543950335 BIG basis 0 USD\n2026-01-02 BIG = 2 USD\n",
        "2026-01-31",
    );
    clean(&s);
    let t = query(&s);
    let r = t.row(row(&t, "broker")).unwrap();
    assert!(matches!(r[2],Cell::Amount{value,..} if value==Money::ZERO));
    assert!(matches!(r[5], Cell::Empty));
    assert!(matches!(r[6], Cell::Empty));
    assert!(t.diagnostics.is_empty());
}

#[test]
fn an_owner_claim_projects_basis_by_legal_title_instead_of_the_outside_party() {
    let s = snapshot(SOURCE, "2026-01-31");
    clean(&s);
    let table = s.query(&Query {
        view: View::Lots,
        target: Some("client".into()),
        owner: Some("me".into()),
        ..Default::default()
    });
    assert_eq!(table.rows.len(), 1);
    let r = table.row(0).unwrap();
    for i in [1, 2, 5] {
        assert!(matches!(r[i],Cell::Amount{value,..} if value==Money::from(100)));
    }
    assert!(matches!(r[6],Cell::Amount{value,..} if value==Money::ZERO));
    assert!(matches!(
        r[7],
        Cell::Duration(scalar::Span {
            months: 0,
            days: 29
        })
    ));
    assert_eq!(
        serde_json::to_value(&r[7]).unwrap(),
        serde_json::json!({"type":"duration","value":{"months":0,"days":29}})
    );
    assert_eq!(
        table.clone().into_owned().row(0).unwrap()[7].to_string(),
        "29d"
    );
}

#[test]
fn duration_wire_round_trips_and_rejects_extension_or_wrong_typed_fields() {
    let wire = serde_json::json!({"type":"duration","value":{"months":13,"days":2}});
    let cell: Cell<'static> = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(cell.to_string(), "1y1m2d");
    assert_eq!(serde_json::to_value(&cell).unwrap(), wire);
    for invalid in [
        serde_json::json!({"type":"duration","value":{"months":13,"days":2,"hours":1}}),
        serde_json::json!({"type":"duration","value":{"months":"13","days":2}}),
        serde_json::json!({"type":"duration","value":{"months":13.5,"days":2}}),
        serde_json::json!({"type":"duration","value":{"months":13}}),
        serde_json::json!({"type":"duration","value":{"months":13,"days":2},"extra":1}),
    ] {
        assert!(serde_json::from_value::<Cell<'static>>(invalid).is_err());
    }
}
