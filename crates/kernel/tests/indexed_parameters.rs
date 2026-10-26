use axiom_kernel::*;
fn snapshot(body: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new(
            "book.ax",
            format!("use std\nentity client : org\n{body}"),
        )],
        "2026-01-31".parse().unwrap(),
    )
}
fn counted(snapshot: &Snapshot, name: &str) -> Money {
    snapshot
        .run()
        .counted(snapshot.book().names().get(name).unwrap(), 2026)
        .unwrap()
}
#[test]
fn indexed_builtin_spellings_read_contextual_and_local_years() {
    for name in ["tally", "total"] {
        for local in [false, true] {
            let body = format!(
                "param {name}\n  2026 1 USD\n  2027 2 USD\naccount river : bank\n  law inspect\n    on in\n{}    count {name}[year] as observed\n2026-01-02 river <- client 10 USD\n",
                if local { "    let year = 2027\n" } else { "" }
            );
            let s = snapshot(&body);
            assert!(
                !s.run().has_errors(),
                "{name}/{local}: {:?}",
                s.run().diagnostics
            );
            assert_eq!(
                counted(&s, "observed"),
                Money::from(if local { 2 } else { 1 })
            );
            if local {
                let start = s.book().sources()[0].text().find("year = 2027").unwrap() as u32;
                let at = Location {
                    file: 0,
                    span: Span { start, end: start },
                };
                let edits = s.rename(at, "period").unwrap();
                assert_eq!(edits.len(), 2);
                let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
                let text = axiom_syntax::apply(s.book().sources()[0].text(), &edits).unwrap();
                assert!(text.contains(&format!("{name}[period]")));
                let n = Snapshot::new(vec![Source::new("book.ax", text)], s.at());
                assert!(!n.run().has_errors(), "{:?}", n.run().diagnostics);
                assert_eq!(counted(&n, "observed"), Money::from(2));
            }
        }
    }
}
#[test]
fn ordinary_builtin_calls_keep_fixed_arguments_beside_indexed_tables() {
    // Physical totals put recognition fourth; written empty keeps the original
    // subject boundary while the third slot is reserved for an optional Kind.
    let s = snapshot(
        "param total\n  2026 1 USD\n  2027 2 USD\naccount river : bank\n  law inspect\n    on in\n    let year = 2027\n    count 5 USD as observed\n    let observed = 99 USD\n    count tally(observed) as read-tally\n    count total(in, year, empty, cash) as read-total\n    count total[year] as read-table\n2026-01-02 river <- client 10 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(counted(&s, "read-tally"), Money::from(5));
    assert_eq!(counted(&s, "read-total"), Money::from(10));
    assert_eq!(counted(&s, "read-table"), Money::from(2));
}

#[test]
fn quoted_exact_keys_share_timed_and_untimed_parameter_selection() {
    for (text, expected) in [
        (include_str!("fixtures/keyed-parameters/named.ax"), 5),
        (
            include_str!("fixtures/keyed-parameters/undated-schedule.ax"),
            50,
        ),
        (include_str!("fixtures/keyed-parameters/two-names.ax"), 7),
        (include_str!("fixtures/keyed-parameters/dated-names.ax"), 4),
        (
            include_str!("fixtures/keyed-parameters/dated-before-change.ax"),
            3,
        ),
    ] {
        let s = Snapshot::new(
            vec![Source::new("book.ax", text)],
            "2026-01-31".parse().unwrap(),
        );
        assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
        assert_eq!(counted(&s, "fees"), Money::from(expected));
    }
}

#[test]
fn named_parameter_shape_preserves_expression_keys_and_native_multiple_arities() {
    let s = snapshot(
        "param fee USD\n  retail 5 USD\n  retail domestic 7 USD\naccount river : bank\n  law inspect\n    on in\n    let market = \"retail\"\n    count fee[market] as single\n    count fee[market, \"domestic\"] as double\n2026-01-02 river <- client 10 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(counted(&s, "single"), Money::from(5));
    assert_eq!(counted(&s, "double"), Money::from(7));
    let table = s.book().parameters().values().next().unwrap();
    assert_eq!(table.shape, ParameterShape::Undated);
    assert!(table.changes().next().is_none());
}

#[test]
fn a_parameter_cannot_mix_dated_and_timeless_rows() {
    for rows in [
        "  retail 5 USD\n  2026 retail 4 USD\n",
        "  2026 retail 4 USD\n  retail 5 USD\n",
    ] {
        let s = snapshot(&format!("param fee USD\n{rows}"));
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.message.contains("first key is a date"))
        );
    }
}

#[test]
fn named_parameter_keys_are_exact_and_missing_rows_remain_unavailable() {
    for expression in [
        "fee[\"unknown\"]",
        "fee[\"retail\", \"extra\"]",
        "fee[2026]",
    ] {
        let s = snapshot(&format!(
            "param fee USD\n  retail 5 USD\naccount river : bank\n  law inspect\n    on in\n    count {expression} as observed\n2026-01-02 river <- client 10 USD\n"
        ));
        assert!(s.run().has_errors(), "accepted {expression}");
    }
}

#[test]
fn bare_native_keys_use_the_scoped_tables_temporal_shape() {
    let s = snapshot(
        "param fee USD\n  retail 5 USD\nparam dated USD\n  2026 retail 3 USD\naccount river : bank\n  law inspect\n    on in\n    count fee[retail] as undated\n    count dated[year, retail] as dated\n2026-01-02 river <- client 10 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(counted(&s, "undated"), Money::from(5));
    assert_eq!(counted(&s, "dated"), Money::from(3));
}

#[test]
fn reference_rejected_zero_key_and_quoted_declaration_rows_stay_invalid() {
    for rows in ["  5 USD\n", "  \"retail\" 5 USD\n"] {
        let s = snapshot(&format!("param fee USD\n{rows}"));
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error)
        );
    }
}

#[test]
fn undated_tables_keep_their_actual_system_scope() {
    let s = Snapshot::new(
        vec![
            Source::new(
                "axiom.ax",
                "use std\nuse alpha\nuse beta\nentity me : person\n  lives alpha, beta\naccount checking : bank\nopening 2026-01-01\n  checking 10 USD\n2026-01-02 checking <- client 1 USD\n",
            ),
            Source::new(
                "systems/alpha.ax",
                "system alpha\nparam fee USD\n  retail 5 USD\nlaw read\n  each month\n  count fee[\"retail\"] as alpha-fees\n",
            ),
            Source::new(
                "systems/beta.ax",
                "system beta\nparam fee USD\n  retail 7 USD\nlaw read\n  each month\n  count fee[\"retail\"] as beta-fees\n",
            ),
        ],
        "2026-01-31".parse().unwrap(),
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(counted(&s, "alpha-fees"), Money::from(5));
    assert_eq!(counted(&s, "beta-fees"), Money::from(7));
}
