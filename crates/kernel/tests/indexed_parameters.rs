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
