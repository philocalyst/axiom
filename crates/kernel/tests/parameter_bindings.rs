use axiom_kernel::{
    query::{self, Query, View},
    *,
};
fn snapshot(sources: Vec<Source>) -> Snapshot {
    Snapshot::new(sources, "2026-03-01".parse().unwrap())
}
fn simple(body: &str) -> Snapshot {
    snapshot(vec![Source::new("book.ax", format!("use std\n{body}"))])
}
fn at(s: &Snapshot, file: u32, needle: &str) -> Location {
    let start = s.book().source(file).unwrap().text().find(needle).unwrap() as u32;
    Location {
        file,
        span: Span { start, end: start },
    }
}
fn changed(s: &Snapshot, at: Location, name: &str) -> Snapshot {
    let edits = s.rename(at, name).unwrap();
    snapshot(
        s.book()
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
            .collect(),
    )
}
fn binding(s: &Snapshot, at: Location) -> Option<Binding> {
    s.book()
        .reference_at(at.file, at.span.start)
        .and_then(|r| r.binding())
}
// Compare complete typed cells, columns and row supports for every report.
// Source revision, authored offsets and event hashes intentionally relocate.
fn outputs(s: &Snapshot, account_rename: bool) -> Vec<serde_json::Value> {
    [View::Balance, View::Register, View::Flow, View::Available, View::Budget, View::Tax, View::Lots, View::Parts, View::Gains, View::Claims, View::Agenda, View::Contracts, View::Why, View::Diagnostics, View::Timeline, View::Streams].into_iter().map(|view| {
        let table = query::query(s, &Query { view, ..Query::default() });
        let mut cells = serde_json::to_value(&table.cells).unwrap();
        for cell in cells.as_array_mut().unwrap() {
            if cell["type"] != "text" { continue; }
            let text = cell["value"].as_str().unwrap();
            if let Some(index) = s.book().events().iter().position(|event| event.anchor.to_string() == text) {
                cell["value"] = format!("<source event {index}>").into();
            } else if account_rename && (text == "wallet" || text == "client → wallet") {
                cell["value"] = text.replace("wallet", "checking").into();
            }
        }
        serde_json::json!({"title":table.title,"columns":table.columns,"cells":cells,"rows":table.rows.iter().map(|row| &row.cells).collect::<Vec<_>>(),"diagnostics":table.diagnostics})
    }).collect()
}
const SHARED: &str = "param checking\n  2026 12 USD\naccount checking : bank\n  law inspect\n    on in\n    let checking = 2 USD\n    count checking[year] + checking as observed\n2026-01-02 checking <- client 10 USD\n";
#[test]
fn parameters_have_distinct_targets_without_growing_the_tape() {
    assert_eq!(size_of::<Reference>(), 20);
    assert_eq!(size_of::<ReferenceTarget>(), 8);
    assert_eq!(size_of::<Binding>(), 12);
    let s = simple(SHARED);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let global = s.book().names().get("checking").unwrap();
    assert_eq!(
        binding(&s, at(&s, 0, "checking : bank")),
        Some(Binding::Global(global))
    );
    assert_eq!(
        binding(&s, at(&s, 0, "checking[year]")),
        Some(Binding::Parameter(global))
    );
    assert!(matches!(
        binding(&s, at(&s, 0, "checking as observed")),
        Some(Binding::Local(_))
    ));
    assert_eq!(
        s.book().references_to(Binding::Parameter(global)).count(),
        2
    );
    for reference in s.book().references_to(Binding::Parameter(global)) {
        assert_eq!(reference.kind(), ReferenceKind::Parameter);
        assert!(!reference.kind().is_symbol());
        assert_eq!(reference.symbol(), None);
    }
    assert!(
        s.book()
            .declaration(Binding::Parameter(global))
            .unwrap()
            .is_authored()
    );
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(14))
    );
    let parameter = changed(&s, at(&s, 0, "checking[year]"), "fee");
    assert!(parameter.book().sources()[0].text().contains("param fee"));
    assert!(
        parameter.book().sources()[0]
            .text()
            .contains("count fee[year] + checking")
    );
    assert!(
        parameter.book().sources()[0]
            .text()
            .contains("account checking : bank")
    );
    assert_eq!(outputs(&s, false), outputs(&parameter, false));
    let global = changed(&s, at(&s, 0, "checking : bank"), "wallet");
    assert!(global.book().sources()[0].text().contains("param checking"));
    assert!(
        global.book().sources()[0]
            .text()
            .contains("count checking[year] + checking")
    );
    assert_eq!(outputs(&s, false), outputs(&global, true));
    let indexed_builtin_spelling = changed(&s, at(&s, 0, "checking[year]"), "value");
    assert_eq!(
        outputs(&s, false),
        outputs(&indexed_builtin_spelling, false)
    );
}
#[test]
fn scoped_tables_preserve_own_shadowing_and_ambiguity() {
    let s = snapshot(vec![
        Source::new(
            "book.ax",
            "use std\nuse a\nuse b\nparam charge\n  2026 9 USD\naccount checking : bank\n  law inspect\n    on in\n    count charge[year] as observed\n2026-01-02 checking <- client 10 USD\n",
        ),
        Source::new("systems/a.ax", "system a\nparam charge\n  2026 1 USD\n"),
        Source::new("systems/b.ax", "system b\nparam charge\n  2026 2 USD\n"),
    ]);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let own = changed(&s, at(&s, 0, "charge[year]"), "fee");
    assert_eq!(outputs(&s, false), outputs(&own, false));
    let imported = changed(&s, at(&s, 1, "charge"), "fee");
    assert_eq!(outputs(&s, false), outputs(&imported, false));
    assert!(imported.book().sources()[1].text().contains("param fee"));
    assert!(
        imported.book().sources()[0]
            .text()
            .contains("count charge[year]")
    );
    let ambiguous = snapshot(vec![
        s.book().sources()[0].with_text(
            s.book().sources()[0]
                .text()
                .replace("param charge\n  2026 9 USD\n", ""),
        ),
        s.book().sources()[1].clone(),
        s.book().sources()[2].clone(),
    ]);
    let use_at = at(&ambiguous, 0, "charge[year]");
    assert_eq!(binding(&ambiguous, use_at), None);
    assert!(
        ambiguous
            .book()
            .parameter_at(Location {
                span: Span {
                    start: use_at.span.start,
                    end: use_at.span.start + 6
                },
                ..use_at
            })
            .is_none()
    );
    assert!(ambiguous.prepare_rename(use_at).is_err());
    assert!(
        ambiguous
            .rename(at(&ambiguous, 1, "charge"), "fee")
            .is_err()
    );
}
#[test]
fn caller_dependent_terms_and_shipped_tables_remain_conservative() {
    let s = simple(
        "param charge\n  2026 3 USD\naccount checking : bank\n  dynamic charge[year]\n  law inspect\n    on in\n    count self.dynamic as observed\n2026-01-02 checking <- client 10 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert!(s.prepare_rename(at(&s, 0, "charge\n")).is_err());
    assert_eq!(binding(&s, at(&s, 0, "charge[year]")), None);
    let local = simple(
        "param charge\n  2026 3 USD\naccount checking : bank\n  dynamic charge[year]\n  law inspect\n    on in\n    let charge = 1 USD\n    count self.dynamic + charge as observed\n2026-01-02 checking <- client 10 USD\n",
    );
    let renamed_local = changed(&local, at(&local, 0, "charge = 1"), "local-fee");
    assert_eq!(outputs(&local, false), outputs(&renamed_local, false));
    let s = simple("use us\naccount checking : bank\n");
    let shipped = s
        .book()
        .parameters()
        .values()
        .find(|parameter| parameter.location.file as usize >= s.book().sources().len())
        .unwrap();
    let declaration = s
        .book()
        .declaration(Binding::Parameter(shipped.name))
        .unwrap();
    let at = declaration.identifier(s.book()).unwrap();
    assert!(matches!(binding(&s, at), Some(Binding::Parameter(_))));
    assert!(
        s.book()
            .binding_declaration(Binding::Parameter(shipped.name))
            .is_some()
    );
    assert!(s.prepare_rename(at).is_err());
}
#[test]
fn imported_calls_and_source_operands_resolve_the_same_canonical_table() {
    let s = snapshot(vec![
        Source::new(
            "book.ax",
            "use std\nuse fees\naccount checking : bank\n  law inspect\n    on in\n    count charge(year) as observed\n2026-01-02 checking <- client 10 USD\n2026-01-03 checking -> vendor charge[year]\n",
        ),
        Source::new(
            "systems/fees.ax",
            "system fees\nparam charge\n  2026 1 USD\n",
        ),
    ]);
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let parameter = s
        .book()
        .parameter_in(s.book().scopes()[0], "charge")
        .unwrap();
    let old_name = s.book().text(parameter.name);
    assert!(old_name.ends_with("::charge"));
    for name in ["charge(year)", "charge[year]"] {
        let at = at(&s, 0, name);
        assert_eq!(binding(&s, at), Some(Binding::Parameter(parameter.name)));
    }
    let n = changed(&s, at(&s, 1, "charge"), "fee");
    assert_eq!(outputs(&s, false), outputs(&n, false));
    assert!(
        n.book()
            .parameters()
            .values()
            .any(|p| n.book().text(p.name).ends_with("::fee"))
    );
    assert!(s.rename(at(&s, 1, "charge"), "value").is_err());
}

#[test]
fn parameter_row_keys_are_compared_by_identity_across_intern_order_changes() {
    let s = simple(
        "param charge\n  2026 a 1 USD\n  2026 b 2 USD\naccount river : bank\n  law inspect\n    on in\n    count charge[year, a] as first\n    count charge[year, b] as second\n2026-01-02 river <- client 10 USD\n",
    );
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert!(s.rename(at(&s, 0, "charge[year"), "b").is_err());
    // A table with no expression use can still change interning order safely.
    let s = simple(
        "param charge\n  2026 a 1 USD\n  2026 b 2 USD\naccount river : bank\n2026-01-02 river <- client 10 USD\n",
    );
    let n = changed(&s, at(&s, 0, "charge\n"), "b");
    assert_eq!(outputs(&s, false), outputs(&n, false));
    let rows = |s: &Snapshot| {
        s.book()
            .parameters()
            .values()
            .next()
            .unwrap()
            .variants
            .iter()
            .map(|(keys, rows)| {
                (
                    keys.iter()
                        .map(|&k| s.book().text(k).to_owned())
                        .collect::<Vec<_>>(),
                    rows.clone(),
                )
            })
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    assert_eq!(rows(&s), rows(&n));
}
