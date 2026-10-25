use axiom_kernel::*;
fn snapshot(body: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", format!("use std\n{body}"))],
        "2026-03-01".parse().unwrap(),
    )
}
fn at(s: &Snapshot, needle: &str, occurrence: usize) -> Location {
    let text = s.book().sources()[0].text();
    let start = text.match_indices(needle).nth(occurrence).unwrap().0 as u32;
    Location {
        file: 0,
        span: Span { start, end: start },
    }
}
fn binding(s: &Snapshot, needle: &str, occurrence: usize) -> Binding {
    let at = at(s, needle, occurrence);
    s.book()
        .reference_at(at.file, at.span.start)
        .unwrap()
        .binding()
        .unwrap()
}
fn changed(s: &Snapshot, position: Location, name: &str) -> Snapshot {
    let edits = s.rename(position, name).unwrap();
    let source = &s.book().sources()[0];
    let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
    Snapshot::new(
        vec![source.with_text(axiom_syntax::apply(source.text(), &edits).unwrap())],
        s.at(),
    )
}
const ORDERED: &str = "account cash : bank
  law inspect
    on in
    let x = 1 USD
    count x as first
    let x = x + 1 USD
    count x as second
  law other
    on in
    let x = 3 USD
    count x as third
2026-01-01 cash <- client 10 USD
";
#[test]
fn local_origins_follow_ordered_initializers_and_reset_between_laws() {
    assert_eq!(std::mem::size_of::<Reference>(), 20);
    assert_eq!(std::mem::size_of::<ReferenceTarget>(), 8);
    let s = snapshot(ORDERED);
    assert!(
        s.book()
            .binding_declaration(Binding::Global(s.book().names().get("me").unwrap()))
            .is_none()
    );
    let first = binding(&s, "x =", 0);
    let second = binding(&s, "x =", 1);
    let other = binding(&s, "x =", 2);
    assert_ne!(first, second);
    assert_ne!(first, other);
    assert_eq!(binding(&s, "x as first", 0), first);
    assert_eq!(binding(&s, "x +", 0), first);
    assert_eq!(binding(&s, "x as second", 0), second);
    assert_eq!(binding(&s, "x as third", 0), other);
    let n = changed(&s, at(&s, "x as first", 0), "delta");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("let x = delta + 1 USD")
    );
    assert!(n.book().sources()[0].text().contains("count x as second"));
    for (line, expected) in [("first", 1), ("second", 2), ("third", 3)] {
        let a = s.book().names().get(line).unwrap();
        let b = n.book().names().get(line).unwrap();
        assert_eq!(s.run().counted(a, 2026), Some(Money::from(expected)));
        assert_eq!(n.run().counted(b, 2026), Some(Money::from(expected)));
    }
}
#[test]
fn local_rename_proves_capture_instead_of_banning_reused_spellings() {
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let x = 1 USD\n    let y = x + 1 USD\n    count y as observed\n2026-01-01 cash <- client 1 USD\n",
    );
    let n = changed(&s, at(&s, "x =", 0), "y");
    assert!(n.book().sources()[0].text().contains("let y = y + 1 USD"));
    assert_eq!(
        n.run()
            .counted(n.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(2))
    );
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let x = 1 USD\n    let y = 2 USD\n    count x as observed\n    require cash.balance != empty\n",
    );
    for name in ["y", "cash", "USD", "empty", "if", "a.b", "-x", "1", ""] {
        assert!(s.rename(at(&s, "x =", 0), name).is_err(), "{name}");
    }
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let x = 1 USD\n    count missing as observed\n",
    );
    assert!(s.rename(at(&s, "x =", 0), "missing").is_err());
}
#[test]
fn receiver_uses_have_local_identity_and_exact_identifier_spans() {
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let wallet = cash\n    require wallet.balance != empty\n2026-01-01 cash <- client 1 USD\n",
    );
    let cursor = at(&s, "wallet.balance", 0);
    let r = s.book().reference_at(0, cursor.span.start).unwrap();
    assert_eq!(
        &s.book().sources()[0].text()[r.location.span.range()],
        "wallet"
    );
    assert_eq!(r.binding(), Some(binding(&s, "wallet =", 0)));
    let n = changed(&s, cursor, "pocket");
    assert!(
        n.book().sources()[0]
            .text()
            .contains("require pocket.balance")
    );
    // The original fixture selects the shipped cash Kind before the account.
    assert!(n.run().has_errors());
    let s = snapshot(
        "account checking : bank\n  law inspect\n    on in\n    let wallet = self\n    require wallet.balance != empty\n2026-01-01 checking <- buyer 1 USD\n",
    );
    let n = changed(&s, at(&s, "wallet.balance", 0), "pocket");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert!(!n.run().has_errors(), "{:?}", n.run().diagnostics);
}
#[test]
fn caller_dependent_properties_parameters_and_context_names_block_unsafe_rename() {
    for property in ["  dynamic 0 USD + x\n", ""] {
        let param = if property.is_empty() {
            "param limit\n  2026 0 USD + x\n"
        } else {
            ""
        };
        let s = snapshot(&format!(
            "{param}account cash : bank\n{property}  law inspect\n    on in\n    let x = 1 USD\n    count x as observed\n"
        ));
        let error = s.rename(at(&s, "x =", 0), "other").unwrap_err().to_string();
        assert!(error.contains("caller-dependent"), "{error}");
    }
    let s = snapshot(
        "account cash : bank\n  dynamic 0 USD + amount\n  law inspect\n    on in\n    let x = 1 USD\n    count self.dynamic as observed\n",
    );
    assert!(
        s.rename(at(&s, "x =", 0), "amount")
            .unwrap_err()
            .to_string()
            .contains("caller-dependent")
    );
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let x = 1 USD\n    count x as observed\n2026-01-02 cash now dynamic 0 USD + x\n",
    );
    assert!(s.rename(at(&s, "x =", 0), "other").is_err());
}
#[test]
fn fixed_builtin_argument_roles_do_not_acquire_a_local_origin() {
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let observed = 1 USD\n    let in = 2 USD\n    count amount as observed\n    require tally(observed) == amount\n    require total(in, month) == amount\n2026-01-01 cash <- client 5 USD\n",
    );
    let n = changed(&s, at(&s, "observed =", 0), "alias");
    assert!(n.book().sources()[0].text().contains("tally(observed)"));
    let n = changed(&s, at(&s, "in =", 0), "incoming");
    assert!(n.book().sources()[0].text().contains("total(in, month)"));
    for snapshot in [&s, &n] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get("observed").unwrap(), 2026),
            Some(Money::from(5))
        );
        assert_eq!(snapshot.run().diagnostics.len(), 2);
        assert!(
            snapshot
                .run()
                .diagnostics
                .iter()
                .all(|d| d.message == "inspect: units differ; convert explicitly")
        );
    }
}
#[test]
fn empty_tally_labels_remain_literal_when_a_local_adopts_their_spelling() {
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let x = 1 USD\n    require tally(vacant) == empty\n2026-01-01 cash <- client 5 USD\n",
    );
    assert!(s.book().names().get("vacant").is_some());
    let n = changed(&s, at(&s, "x =", 0), "vacant");
    assert!(n.book().sources()[0].text().contains("tally(vacant)"));
    for snapshot in [&s, &n] {
        assert_eq!(
            snapshot
                .run()
                .counted(snapshot.book().names().get("vacant").unwrap(), 2026),
            Some(Money::ZERO)
        );
        assert!(
            snapshot
                .run()
                .diagnostics
                .iter()
                .all(|d| d.severity != Severity::Error)
        );
    }
}

#[test]
fn fixed_tally_and_total_arguments_ignore_same_spelled_locals_at_runtime() {
    let s = snapshot(
        "account cash : bank\n  law inspect\n    on in\n    let observed = 1 USD\n    let in = 2 USD\n    count amount as observed\n    require tally(observed) == 5 USD\n    require total(in, month) == 5 USD\n2026-01-01 cash <- client 5 USD\n",
    );
    for (needle, replacement) in [("observed =", "alias"), ("in =", "incoming")] {
        let n = changed(&s, at(&s, needle, 0), replacement);
        for snapshot in [&s, &n] {
            assert!(
                snapshot
                    .run()
                    .diagnostics
                    .iter()
                    .all(|d| d.severity != Severity::Error),
                "{:?}",
                snapshot.run().diagnostics
            );
            assert_eq!(
                snapshot
                    .run()
                    .counted(snapshot.book().names().get("observed").unwrap(), 2026),
                Some(Money::from(5))
            );
        }
    }
}
