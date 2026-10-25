use axiom_kernel::{
    Day, Money, Namespace, Snapshot, Source, compile,
    query::{self, Cell, Query, View},
};
use std::str::FromStr;

const SHARED: &str =
    "base USD\nentity me\nentity jordan\naccount shared\n  owner me 60%, jordan 40%\n";
fn day(s: &str) -> Day {
    s.parse().unwrap()
}
fn money(s: &str) -> Money {
    Money::from_str(s).unwrap()
}
fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(vec![Source::new("main.ax", text)], day("2026-01-04"))
}
fn amounts(snapshot: &Snapshot, view: View, owner: &str, target: &str) -> Vec<Vec<Money>> {
    let table = query::query(
        snapshot,
        &Query {
            view,
            owner: Some(owner.into()),
            target: Some(target.into()),
            ..Query::default()
        },
    );
    assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
    table
        .rows
        .iter()
        .map(|row| {
            table.cells[row.cells.start as usize..row.cells.end as usize]
                .iter()
                .filter_map(|cell| match cell {
                    Cell::Amount { value, .. } => Some(*value),
                    _ => None,
                })
                .collect()
        })
        .collect()
}
#[test]
fn register_allocates_absolute_boundaries_and_keeps_zero_delta_rows() {
    let snapshot = snapshot(&format!(
        "{SHARED}account fund\nopening 2026-01-01\n  fund 0.02 USD\n2026-01-02 fund -> shared 0.01 USD\n2026-01-03 fund -> shared 0.01 USD\n"
    ));
    let me = amounts(&snapshot, View::Register, "me", "shared");
    let jordan = amounts(&snapshot, View::Register, "jordan", "shared");
    assert_eq!(
        me.iter().map(|r| &r[..2]).collect::<Vec<_>>(),
        [
            &[money(".01"), money(".01")][..],
            &[money("0"), money(".01")][..]
        ]
    );
    assert_eq!(
        jordan.iter().map(|r| &r[..2]).collect::<Vec<_>>(),
        [
            &[money("0"), money("0")][..],
            &[money(".01"), money(".01")][..]
        ]
    );
}
#[test]
fn nested_paths_are_summed_once_before_balances_are_allocated() {
    let text = "base USD\nentity me\nentity jordan\nentity studio\n  owner me 50%, jordan 50%\naccount shared\n  owner me 25%, studio 75%\nopening 2026-01-01\n  shared 100 USD\n";
    let snapshot = snapshot(text);
    assert_eq!(
        amounts(&snapshot, View::Balance, "me", "shared"),
        [vec![money("62.50")]]
    );
    assert_eq!(
        amounts(&snapshot, View::Balance, "jordan", "shared"),
        [vec![money("37.50")]]
    );
}
#[test]
fn terminal_owner_order_matches_reference_and_signed_allocations_conserve() {
    let book = compile(vec![Source::new(
        "main.ax",
        "base USD\nentity me\nentity jordan\nentity pat\naccount shared\n  owner me, jordan, pat\n",
    )]);
    let shared = book.names().get_in(Namespace::Value, "shared").unwrap();
    let owners = book.ownership().owners_of(shared);
    assert_eq!(
        owners
            .iter()
            .map(|o| book.text(o.owner))
            .collect::<Vec<_>>(),
        ["jordan", "me", "pat"]
    );
    for units in -100..=100 {
        let total = Money::new(units, 2);
        let values: Vec<_> = owners
            .iter()
            .map(|o| {
                book.ownership()
                    .scoped(shared, total, 2, |name| name == o.owner)
                    .unwrap()
            })
            .collect();
        assert_eq!(values.iter().copied().sum::<Money>(), total);
        if units == 2 {
            assert_eq!(values, [money(".01"), money("0"), money(".01")]);
        }
    }
}
#[test]
fn flow_allocates_native_signed_boundaries_before_fx_and_target_filtering() {
    for (unit, quote, expected) in [
        ("USD", "", money("-.01")),
        (
            "EUR",
            "commodity EUR\n  precision 2\n2026-01-01 EUR = 2 USD\n",
            money("-.02"),
        ),
    ] {
        let text = format!(
            "{SHARED}entity vendor\npurpose ownership-spending : spending\n{quote}opening 2026-01-01\n  shared 1 {unit}\n2026-01-02 shared -> vendor 0.01 {unit} #ownership-spending\n2026-01-03 shared -> vendor 0.01 {unit} #ownership-spending\n"
        );
        let snapshot = snapshot(&text);
        for owner in ["me", "jordan"] {
            assert_eq!(
                amounts(&snapshot, View::Flow, owner, "ownership-spending"),
                [vec![expected]]
            );
        }
    }
}
#[test]
fn a_cycle_poisoning_financial_title_does_not_install_partial_ownership() {
    let book = compile(vec![Source::new(
        "main.ax",
        "base USD\nentity a\n  owner b\nentity b\n  owner a\nentity child\n  owner a\naccount shared\n  owner child\n",
    )]);
    assert!(
        book.diagnostics()
            .iter()
            .any(|d| d.code == axiom_kernel::Code::Cycle)
    );
    for name in ["a", "b", "child", "shared"] {
        let name = book.names().get_in(Namespace::Value, name).unwrap();
        assert!(book.ownership().owners_of(name).is_empty());
    }
}
#[test]
fn dated_title_does_not_rewrite_static_financial_declarations() {
    let snapshot = snapshot(
        "base USD\nentity me\nentity jordan\naccount shared\n  owner me\nopening 2026-01-01\n  shared 100 USD\n2026-01-03 shared now owner jordan\n",
    );
    assert_eq!(
        amounts(&snapshot, View::Balance, "me", "shared"),
        [vec![money("100")]]
    );
    assert!(amounts(&snapshot, View::Balance, "jordan", "shared").is_empty());
}
#[test]
fn financial_households_use_initial_members_while_legal_membership_stays_dated() {
    let text = "use std\nbase USD\nentity old-home : household\nentity new-home : household\nentity me : person\n  member old-home\nentity jordan : person\naccount shared\n  owner me 60%, jordan 40%\nopening 2026-01-01\n  shared 100 USD\n2026-01-03 me now member new-home\n";
    let snapshot = snapshot(text);
    for at in ["2026-01-02", "2026-01-04"] {
        let query = Query {
            view: View::Balance,
            owner: Some("old-home".into()),
            target: Some("shared".into()),
            at: Some(day(at)),
            ..Query::default()
        };
        let table = snapshot.query(&query);
        assert!(table.diagnostics.is_empty());
        assert_eq!(
            table.cells.iter().find_map(|c| match c {
                Cell::Amount { value, .. } => Some(*value),
                _ => None,
            }),
            Some(money("60"))
        );
        assert!(
            snapshot
                .query(&Query {
                    owner: Some("new-home".into()),
                    ..query
                })
                .rows
                .is_empty()
        );
    }
    let book = snapshot.book();
    let me = book.names().get_in(Namespace::Value, "me").unwrap();
    let shared = book.names().get_in(Namespace::Value, "shared").unwrap();
    let old = book.names().get_in(Namespace::Value, "old-home").unwrap();
    let new = book.names().get_in(Namespace::Value, "new-home").unwrap();
    assert_eq!(book.governance().member(me, day("2026-01-02")), Some(old));
    assert_eq!(book.governance().member(me, day("2026-01-04")), Some(new));
    assert!(book.contains(new, shared, day("2026-01-04")));
    assert!(!book.contains(old, shared, day("2026-01-04")));
}
#[test]
fn scoped_register_preserves_source_metadata_and_does_not_restart_at_query_from() {
    let snapshot = snapshot(&format!(
        "{SHARED}account fund\nopening 2026-01-01\n  fund 0.02 USD\n2026-01-02 fund -> shared 0.01 USD\n2026-01-03 fund -> shared 0.01 USD\n"
    ));
    let base = Query {
        view: View::Register,
        target: Some("shared".into()),
        ..Query::default()
    };
    let whole = snapshot.query(&base);
    let scoped = snapshot.query(&Query {
        owner: Some("jordan".into()),
        ..base.clone()
    });
    assert_eq!(
        serde_json::to_value(&whole.rows).unwrap(),
        serde_json::to_value(&scoped.rows).unwrap()
    );
    for index in 0..2 {
        for col in [0, 1, 2, 5, 6, 8] {
            assert_eq!(
                serde_json::to_value(&whole.row(index).unwrap()[col]).unwrap(),
                serde_json::to_value(&scoped.row(index).unwrap()[col]).unwrap()
            );
        }
    }
    let tail = snapshot.query(&Query {
        owner: Some("jordan".into()),
        from: Some(day("2026-01-03")),
        ..base
    });
    assert_eq!(tail.rows.len(), 1);
    assert!(matches!(&tail.row(0).unwrap()[3], Cell::Amount { value, .. } if *value==money(".01")));
    assert_eq!(tail.rows[0].anchor, scoped.rows[1].anchor);
    assert_eq!(tail.rows[0].location, scoped.rows[1].location);
}
#[test]
fn an_unrepresentable_nested_share_poisoning_is_reported_at_compilation() {
    let book = compile(vec![Source::new(
        "main.ax",
        "base USD\nentity me\nentity jordan\nentity a\n  owner me 0.00000001%, jordan 99.99999999%\nentity b\n  owner a 0.00000001%, jordan 99.99999999%\naccount shared\n  owner b\n",
    )]);
    assert!(
        book.diagnostics()
            .iter()
            .any(|d| d.code == axiom_kernel::Code::Overflow)
    );
    let shared = book.names().get_in(Namespace::Value, "shared").unwrap();
    assert!(book.ownership().owners_of(shared).is_empty());
}
