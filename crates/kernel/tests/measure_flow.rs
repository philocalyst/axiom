use axiom_kernel::{
    query::{Cell, Query, View},
    recognition::{Change, Recognition, Support},
    *,
};

const HEADER: &str = "base USD\nentity me\nentity jordan\nentity studio\n  owner me 50%, jordan 50%\naccount checking\n  owner me\npurpose zork : spending\n";

fn snapshot(lines: &str) -> Snapshot {
    let snapshot = Snapshot::new(
        vec![Source::new("measures.ax", format!("{HEADER}{lines}"))],
        "2026-04-10".parse().unwrap(),
    );
    assert!(
        !snapshot.run().has_errors(),
        "{:?}",
        snapshot.run().diagnostics
    );
    snapshot
}

fn rows(snapshot: &Snapshot, mut query: Query) -> Vec<Vec<String>> {
    query.view = View::Flow;
    let table = snapshot.query(&query);
    assert!(table.diagnostics.is_empty(), "{:?}", table.diagnostics);
    table
        .rows
        .iter()
        .map(|row| {
            table.cells[row.cells.start as usize..row.cells.end as usize]
                .iter()
                .map(ToString::to_string)
                .collect()
        })
        .collect()
}

#[test]
fn a_measure_retains_native_units_and_unknown_object_in_canonical_and_typed_results() {
    let snapshot = snapshot("2026-03-04 me worked 6 HR #zork of nowhere\n");
    let book = snapshot.book();
    let run = snapshot.run();
    let pieces: Vec<_> = run.purpose_pieces(book).collect::<Result<_, _>>().unwrap();
    assert_eq!(pieces.len(), 1);
    let piece = pieces[0];
    assert_eq!(piece.measure_action(run), Some(MeasureAction::Work));
    assert_eq!(book.text(piece.object), "nowhere");
    assert_eq!(book.text(piece.owner), "me");
    assert_eq!(
        piece.measure.quantity.known().unwrap().value,
        Money::from(6)
    );
    assert_eq!(
        piece.measure.support,
        Support::On("2026-03-04".parse().unwrap())
    );
    assert_eq!(piece.change, Change::Recognize);
    assert_eq!(piece.counted_direction(book, run), None);
    assert!(run.counted_pieces(book, |_| true).next().is_none());
    let table = snapshot.query(&Query {
        view: View::Flow,
        ..Query::default()
    });
    assert_eq!(
        rows(&snapshot, Query::default()),
        [["zork", "6 HR", "work", "me", "nowhere"]]
    );
    for index in [0, 3, 4] {
        assert!(matches!(&table.row(0).unwrap()[index], Cell::Name(_)));
    }
    assert_eq!(table.rows[0].cells.len(), table.columns.len());
}

#[test]
fn work_and_use_remain_separate_from_money_even_when_their_units_are_currency() {
    let snapshot = snapshot(
        "opening 2026-01-01\n  checking 100 USD\n2026-02-03 checking -> outside 10 USD #zork\n2026-03-04 me worked 6 HR #zork\n2026-03-04 me used 2 KWH\n2026-03-04 me worked 5 USD #zork\n",
    );
    let rows = rows(&snapshot, Query::default());
    assert!(rows.contains(&vec![
        "zork".into(),
        "-10 USD".into(),
        "".into(),
        "".into(),
        "".into()
    ]));
    assert!(rows.contains(&vec![
        "zork".into(),
        "6 HR".into(),
        "work".into(),
        "me".into(),
        "".into()
    ]));
    assert!(rows.contains(&vec![
        "zork".into(),
        "5 USD".into(),
        "work".into(),
        "me".into(),
        "".into()
    ]));
    assert!(rows.contains(&vec![
        "".into(),
        "2 KWH".into(),
        "use".into(),
        "me".into(),
        "".into()
    ]));
    let balances = snapshot.query(&Query::default());
    assert_eq!(balances.rows.len(), 1);
    assert_eq!(balances.row(0).unwrap()[1].to_string(), "90 USD");
}

#[test]
fn measures_select_terminal_owners_without_scaling_native_observations() {
    let snapshot = snapshot(
        "2026-03-04 studio worked 6 HR #zork\n2026-03-04 studio worked 6 HR #zork\n2026-04-01 studio used 2 HR #zork\n",
    );
    for owner in [None, Some("me"), Some("jordan")] {
        let rows = rows(
            &snapshot,
            Query {
                owner: owner.map(str::to_owned),
                ..Query::default()
            },
        );
        assert_eq!(
            rows,
            [
                ["zork", "12 HR", "work", "studio", ""],
                ["zork", "2 HR", "use", "studio", ""]
            ]
        );
    }
    assert!(
        rows(
            &snapshot,
            Query {
                owner: Some("studio".into()),
                ..Query::default()
            }
        )
        .is_empty()
    );
    assert_eq!(
        rows(
            &snapshot,
            Query {
                target: Some("purpose".into()),
                target_namespace: Some(Namespace::Kind),
                ..Query::default()
            }
        )
        .len(),
        2
    );
}

#[test]
fn measure_windows_are_impulses_and_filters_keep_the_same_native_projection() {
    let snapshot = snapshot(
        "2026-03-04 me worked 6 HR #zork of nowhere\n2026-04-01 me worked 2 HR #zork of elsewhere\n",
    );
    for recognition in [
        Recognition::Cash,
        Recognition::Accrual,
        Recognition::AccrualRounded,
    ] {
        let rows = rows(
            &snapshot,
            Query {
                from: Some("2026-04-01".parse().unwrap()),
                recognition,
                target: Some("zork".into()),
                target_namespace: Some(Namespace::Purpose),
                ..Query::default()
            },
        );
        assert_eq!(rows, [["zork", "2 HR", "work", "me", "elsewhere"]]);
    }
    assert_eq!(
        rows(
            &snapshot,
            Query {
                target: Some("zo*".into()),
                ..Query::default()
            }
        )
        .len(),
        2
    );
    assert!(
        rows(
            &snapshot,
            Query {
                target: Some("absent*".into()),
                ..Query::default()
            }
        )
        .is_empty()
    );
    assert!(
        rows(
            &snapshot,
            Query {
                from: Some("2026-05-01".parse().unwrap()),
                ..Query::default()
            }
        )
        .is_empty()
    );
}

#[test]
fn empty_books_produce_no_synthetic_measure_rows() {
    for lines in ["", "2026-03-04 checking -> outside 1 USD #zork\n"] {
        let snapshot = snapshot(lines);
        let table = snapshot.query(&Query {
            view: View::Flow,
            ..Query::default()
        });
        assert_eq!(table.columns, ["Purpose", "Amount"]);
        assert!(table.rows.iter().all(|row| row.cells.len() == 2));
        if lines.is_empty() {
            assert!(table.rows.is_empty());
        }
    }
}

#[test]
fn dated_title_changes_do_not_reassign_the_recorded_measure_owner() {
    let snapshot = snapshot(
        "2026-03-04 checking worked 6 HR #zork\n2026-04-01 checking now owner jordan\n2026-04-02 checking worked 2 HR #zork\n",
    );
    assert_eq!(
        rows(
            &snapshot,
            Query {
                owner: Some("me".into()),
                ..Query::default()
            }
        ),
        [["zork", "8 HR", "work", "me", ""]]
    );
    assert!(
        rows(
            &snapshot,
            Query {
                owner: Some("jordan".into()),
                ..Query::default()
            }
        )
        .is_empty()
    );
}

#[test]
fn observations_do_not_trigger_monetary_flow_laws_or_enter_monetary_totals() {
    let snapshot = snapshot(
        "purpose observed : spending\n  law count-money\n    on flow\n    count amount as receipts\n    count total(ever) as cumulative\nopening 2026-01-01\n  checking 100 USD\n2026-02-03 checking -> outside 10 USD #observed\n2026-03-04 me worked 6 HR #observed\n2026-04-02 checking -> outside 1 USD #observed\n",
    );
    for (line, expected) in [("receipts", 11), ("cumulative", 21)] {
        let total: Money = snapshot
            .run()
            .effects
            .iter()
            .filter(|effect| snapshot.book().text(effect.purpose) == line)
            .map(|effect| effect.quantity.value)
            .sum();
        assert_eq!(total, Money::from(expected), "{line}");
    }
}

#[test]
fn a_mixed_measure_stream_preserves_the_single_financial_missing_price_diagnostic() {
    let source = "use std\nbase USD\nentity me\n  books accrual\nentity client\npurpose zork : spending\n2026-01-02 client owes me 100 EUR #zork ^invoice\n";
    let mut diagnostics = Vec::new();
    for extra in ["", "2026-03-04 me worked 6 HR #zork\n"] {
        let snapshot = Snapshot::new(
            vec![Source::new("unpriced.ax", format!("{source}{extra}"))],
            "2026-04-10".parse().unwrap(),
        );
        let table = snapshot.query(&Query {
            view: View::Flow,
            ..Query::default()
        });
        assert_eq!(table.diagnostics.len(), 1, "{:?}", table.diagnostics);
        assert_eq!(table.diagnostics[0].code, Code::MissingPrice);
        diagnostics.push(serde_json::to_value(&table.diagnostics).unwrap());
    }
    assert_eq!(diagnostics[0], diagnostics[1]);
}
