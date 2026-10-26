use axiom_kernel::{
    query::{Cell, Query, View},
    *,
};
fn day(s: &str) -> Day {
    s.parse().unwrap()
}
fn money(s: &str) -> Money {
    scalar::decimal(s).unwrap()
}
const BASE: &str =
    "use std\nbase USD\nentity donor\naccount checking : bank\nasset house : property\n";
fn source(tail: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("acquisitions.ax", format!("{BASE}{tail}"))],
        day("2026-02-06"),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn house(s: &Snapshot) -> Sym {
    s.book().names().get("house").unwrap()
}
fn retained(s: &Snapshot) -> serde_json::Value {
    let r = s.run();
    serde_json::json!({
        "lots": r.lots().map(|lot| (lot, lot.basis())).collect::<Vec<_>>(),
        "parts": r.asset_parts,
        "consumptions": r.consumptions,
        "postings": r.postings,
        "history": format!("{:?}", r.histories),
        "effects": r.effects,
        "realizations": r.realizations,
    })
}
#[test]
fn opening_and_dated_basis_use_one_physical_quantity_and_the_actual_source() {
    for (statement, opening, basis) in [
        (
            "opening 2026-02-01\n  house basis 5 USD since 2020-01-01\n",
            true,
            "5",
        ),
        (
            "opening 2026-02-01\n  house basis 5% of 100 USD since 2020-01-01\n",
            true,
            "5",
        ),
        (
            "2026-02-01 house basis 5 USD since 2020-01-01\n",
            false,
            "5",
        ),
        (
            "2026-02-01 house basis 5% of 100 USD since 2020-01-01\n",
            false,
            "5",
        ),
        (
            "2026-02-01 house basis 5% of checking.balance since 2020-01-01\n",
            false,
            "5",
        ),
        (
            "opening 2026-02-01\n  house basis 5% of checking.balance since 2020-01-01\n",
            true,
            "5",
        ),
        (
            "param cost\n  2026 8 USD\n2026-02-01 house basis 100% of cost[year] since 2020-01-01\n",
            false,
            "8",
        ),
        (
            "2026-02-01 house basis 0 USD since 2020-01-01\n",
            false,
            "0",
        ),
        (
            "2026-02-01 house basis 0% of checking.balance since 2020-01-01\n",
            false,
            "0",
        ),
    ] {
        let s = source(&format!(
            "opening 2026-01-01\n  checking 100 USD\n{statement}"
        ));
        clean(&s);
        let r = s.run();
        let asset = house(&s);
        let event = s
            .book()
            .events()
            .iter()
            .find(|e| e.action == Action::Acquire)
            .unwrap();
        assert_eq!(event.to, asset);
        assert_eq!(
            event.mode,
            if opening { Mode::Opening } else { Mode::Posted }
        );
        assert_eq!(event.quantity, Some(Quantity::new(Money::ONE, asset)));
        let part = r.parts(asset).next().unwrap();
        assert_eq!(r.parts(asset).count(), 1);
        assert_eq!(
            (
                part.cost,
                part.basis,
                part.recorded,
                part.acquired,
                part.source
            ),
            (
                Some(money(basis)),
                Some(money(basis)),
                day("2026-02-01"),
                day("2020-01-01"),
                event.anchor
            )
        );
        let lot = r
            .lots()
            .find(|lot| r.positions[lot.position as usize].key.place.label() == asset)
            .unwrap();
        assert_eq!(
            (
                lot.quantity,
                lot.basis(),
                lot.acquired,
                lot.origin,
                lot.provenance
            ),
            (
                Money::ONE,
                Some(money(basis)),
                day("2020-01-01"),
                event.anchor,
                event.source.reference()
            )
        );
        assert_eq!(r.balance(asset, asset, s.at()), Money::ONE);
        assert!(r.postings.is_empty());
        assert!(r.payments.is_empty());
        assert!(r.effects.is_empty());
        let table = s.query(&Query {
            view: View::Register,
            target: Some("house".into()),
            ..Default::default()
        });
        assert_eq!(table.rows.len(), 1);
        assert_eq!(
            serde_json::to_value(&table.cells[1]).unwrap()["value"],
            if opening { "opening" } else { "?" }
        );
    }
}
#[test]
fn acquisition_expressions_read_the_ordered_state_and_their_own_year() {
    for (tail, basis) in [
        (
            "opening 2026-02-01\n  checking 100 USD\n  house basis 5% of checking.balance\n",
            "5",
        ),
        (
            "opening 2026-02-01\n  house basis 5% of checking.balance\n  checking 100 USD\n",
            "0",
        ),
        (
            "opening 2026-02-01\n  house basis 5% of checking.balance\nopening 2026-01-01\n  checking 100 USD\n",
            "5",
        ),
        (
            "opening 2026-01-01\n  checking 100 USD\n2026-02-01 house basis 5% of checking.balance\n2026-02-01 checking -> donor 20 USD #spending\n",
            "5",
        ),
        (
            "opening 2026-01-01\n  checking 100 USD\n2026-02-01 checking -> donor 20 USD #spending\n2026-02-01 house basis 5% of checking.balance\n",
            "4",
        ),
        (
            "param cost\n  2025 7 USD\n  2026 8 USD\n2025-12-31 house basis 100% of cost[year]\n",
            "7",
        ),
    ] {
        let s = source(tail);
        clean(&s);
        assert_eq!(
            s.run().parts(house(&s)).next().unwrap().cost,
            Some(money(basis)),
            "{tail}"
        );
    }
    let s = source("2026-02-07 house basis 5 USD\n");
    clean(&s);
    assert!(s.run().asset_parts.is_empty());
    assert!(
        s.on(day("2026-02-07"))
            .run()
            .parts(house(&s))
            .next()
            .is_some()
    );
}
#[test]
fn bad_basis_and_future_clocks_leave_no_acquisition_or_history() {
    for tail in [
        "2026-02-01 house basis 5 EUR\n",
        "2026-02-01 house basis 5% of 100 EUR\n",
        "2026-02-01 house basis 5% of missing.balance\n",
        "opening 2026-02-01\n  house basis 5% of missing.balance\n",
        "2026-02-01 house basis 5 USD since 2027-01-01\n",
        "opening 2026-02-01\n  house basis 5 USD since 2027-01-01\n",
        "opening 2026-01-01\n  checking 0 USD\n2026-01-02 checking -> donor 10 USD #spending\n2026-02-01 house basis 100% of checking.balance\n",
        "opening 2026-01-01\n  checking 0 USD\n2026-01-02 checking -> donor 10 USD #spending\nopening 2026-02-01\n  house basis 100% of checking.balance\n",
    ] {
        let s = source(tail);
        assert!(s.run().has_errors(), "{tail}");
        assert_eq!(s.run().balance(house(&s), house(&s), s.at()), Money::ZERO);
        assert!(s.run().asset_parts.is_empty());
        assert!(
            s.run()
                .lots()
                .all(|lot| s.run().positions[lot.position as usize].key.place.label() != house(&s))
        );
        assert!(
            s.query(&Query {
                view: View::Register,
                target: Some("house".into()),
                ..Default::default()
            })
            .rows
            .is_empty()
        );
    }
}
#[test]
fn duplicate_policy_retains_the_first_physical_acquisition() {
    for first in [
        "2026-02-01 house basis 5 USD\n",
        "opening 2026-02-01\n  house basis 5 USD\n",
    ] {
        let s = source(&format!("{first}2026-02-02 house basis 8 USD\n"));
        assert!(
            s.run()
                .diagnostics
                .iter()
                .any(|d| d.code == Code::Duplicate)
        );
        assert_eq!(s.run().parts(house(&s)).count(), 1);
        assert_eq!(
            s.run().parts(house(&s)).next().unwrap().basis,
            Some(money("5"))
        );
        assert_eq!(s.run().balance(house(&s), house(&s), s.at()), Money::ONE);
        assert_eq!(
            s.query(&Query {
                view: View::Register,
                target: Some("house".into()),
                ..Default::default()
            })
            .rows
            .len(),
            1
        );
    }
}
#[test]
fn a_dated_acquisition_enters_the_asset_calendar_and_later_disposal() {
    let s = source(
        "asset shed : property\n  law depreciation\n    each month\n    consume 10 USD\n2026-01-02 shed basis 1000 USD since 2024-01-01\n2026-02-03 donor -> checking 1500 USD #sale of shed\n",
    );
    clean(&s);
    let shed = s.book().names().get("shed").unwrap();
    assert_eq!(s.run().balance(shed, shed, s.at()), Money::ZERO);
    assert_eq!(s.run().consumptions.len(), 2);
    assert_eq!(s.run().realizations.len(), 1);
    assert_eq!(
        (s.run().realizations[0].basis, s.run().realizations[0].gain),
        (Some(money("980")), Some(money("520")))
    );
    assert_eq!(s.run().postings.len(), 1);
}
#[test]
fn acquisition_has_no_money_flow_occasion_and_rejects_nonasset_source_forms() {
    let s = source(
        "asset shed : property\n  law no-flow\n    on flow\n    require 1 == 0 \"ACQUISITION_FLOW_GUARD\"\n2026-02-01 shed basis 5 USD\n",
    );
    clean(&s);
    assert!(s.run().postings.is_empty());
    assert!(s.run().effects.is_empty());
    for tail in [
        "2026-02-01 checking basis 5 USD\n",
        "2026-02-01 house basis 5 USD #spending\n",
        "2026-02-01 house basis 5 USD\n  -> checking 1 USD\n",
    ] {
        let s = source(tail);
        assert!(s.run().has_errors());
        assert!(s.run().asset_parts.is_empty());
    }
}
#[test]
fn repeated_available_and_dated_queries_reuse_the_same_frozen_acquisition() {
    let s = source(
        "opening 2026-01-01\n  checking 100 USD\n2026-02-01 house basis 5% of checking.balance since 2020-01-01\n",
    );
    let before = retained(&s);
    for _ in 0..3 {
        let _ = s.query(&Query {
            view: View::Available,
            ..Default::default()
        });
        let past = s.on(day("2026-01-31"));
        clean(&past);
        assert!(past.run().asset_parts.is_empty());
        assert_eq!(retained(&s), before);
        let next = s.on(day("2026-02-06"));
        clean(&next);
        assert_eq!(retained(&next), before);
    }
    let q = s.query(&Query {
        view: View::Lots,
        ..Default::default()
    });
    assert!(
        q.cells
            .iter()
            .any(|c| matches!(c,Cell::Amount{value,..} if *value==money("5")))
    );
}

#[test]
fn rename_preserves_the_basis_operand_and_its_asset_receiver() {
    for statement in [
        "2026-02-01 house basis 5% of checking.balance\n",
        "opening 2026-02-01\n  house basis 5% of checking.balance\n",
    ] {
        let s = source(&format!(
            "opening 2026-01-01\n  checking 100 USD\n{statement}"
        ));
        for (old, new) in [
            ("checking : bank", "savings"),
            ("house : property", "habitat"),
        ] {
            let at = s.book().sources()[0].text().find(old).unwrap() as u32;
            let edits = s
                .rename(
                    Location {
                        file: 0,
                        span: Span { start: at, end: at },
                    },
                    new,
                )
                .unwrap();
            let sources = s
                .book()
                .sources()
                .iter()
                .enumerate()
                .map(|(file, source)| {
                    let edits: Vec<_> = edits
                        .iter()
                        .filter(|edit| edit.file as usize == file)
                        .map(|edit| edit.edit.clone())
                        .collect();
                    source.with_text(axiom_syntax::apply(source.text(), &edits).unwrap())
                })
                .collect();
            let changed = Snapshot::new(sources, s.at());
            clean(&changed);
            assert_eq!(changed.run().asset_parts[0].cost, Some(money("5")));
            assert_eq!(changed.run().asset_parts.len(), 1);
        }
    }
}

#[test]
fn known_zero_and_unstated_explicit_unit_basis_remain_distinct() {
    for (tail, basis) in [
        (
            "asset HOUSE : property\nopening 2026-02-01\n  HOUSE 1 HOUSE since 2020-01-01\n",
            None,
        ),
        (
            "asset HOUSE : property\nopening 2026-02-01\n  HOUSE 1 HOUSE basis 0 USD since 2020-01-01\n",
            Some(Money::ZERO),
        ),
    ] {
        let s = source(tail);
        if basis.is_some() {
            clean(&s);
        } else {
            assert!(
                s.run()
                    .diagnostics
                    .iter()
                    .any(|d| d.code == Code::MissingPrice)
            );
        }
        assert_eq!(s.run().asset_parts[0].cost, basis);
        assert_eq!(s.run().lots().next().unwrap().basis(), basis);
    }
}
#[test]
fn a_finished_or_failed_opening_acquisition_preserves_sibling_and_declaration_contexts() {
    for basis in ["5% of checking.balance", "? USD"] {
        let s = source(&format!(
            "opening 2026-02-01\n  house basis {basis}\n  checking 100 USD\naccount later : bank\n  law receiver\n    on in\n    require self == later\n2026-02-02 later <- donor 1 USD\n"
        ));
        let later = s.book().names().get("later").unwrap();
        assert_eq!(s.run().balance(later, s.book().base(), s.at()), Money::ONE);
        assert_eq!(
            s.run().balance(
                s.book().names().get("checking").unwrap(),
                s.book().base(),
                s.at()
            ),
            money("100")
        );
        assert!(!s.run().diagnostics.iter().any(|d| d.code == Code::Law));
        if basis == "? USD" {
            assert!(s.run().has_errors());
            assert!(s.run().asset_parts.is_empty());
        } else {
            clean(&s);
            assert_eq!(s.run().asset_parts[0].cost, Some(Money::ZERO));
        }
    }
}
