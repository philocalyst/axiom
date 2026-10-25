use axiom_kernel::*;
fn sources(name: &str) -> Vec<Source> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/watch-subscriptions")
        .join(name);
    let mut files: Vec<_> = std::fs::read_dir(root)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|file| file.extension().is_some_and(|extension| extension == "ax"))
        .collect();
    files.sort();
    files
        .into_iter()
        .map(|file| {
            Source::new(
                file.file_name().unwrap().to_str().unwrap(),
                std::fs::read_to_string(&file).unwrap(),
            )
        })
        .collect()
}
fn snapshot(name: &str) -> Snapshot {
    Snapshot::new(sources(name), "2026-12-31".parse().unwrap())
}
#[test]
fn residence_predicates_use_existing_inclusive_interval_unions() {
    for (name, expected) in [
        ("residence-direct", 10),
        ("residence-alias", 10),
        ("residence-composite", 10),
        ("residence-overlap", 20),
        ("residence-alternatives", 15),
        ("residence-current", 1),
        ("residence-ever", 10),
        ("residence-future-facts", 10),
        ("residence-system-role", 10),
    ] {
        let s = snapshot(name);
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        let line = s.book().names().get("observed").unwrap();
        assert_eq!(
            s.run().counted(line, 2026),
            Some(Money::from(expected)),
            "{name}"
        );
    }
}
#[test]
fn residence_systems_and_receivers_are_validated_without_running_the_law() {
    for name in ["residence-invalid-receiver", "residence-unknown-system"] {
        let s = snapshot(name);
        assert!(
            s.book()
                .diagnostics()
                .iter()
                .any(|diagnostic| diagnostic.severity == Severity::Error),
            "{name}: {:?}",
            s.run().diagnostics
        );
    }
}

#[test]
fn captured_receivers_activate_their_actual_dated_dependencies() {
    for (name, expected) in [
        ("captured-receiver-balance", 240),
        ("captured-receiver-property", 400),
        ("captured-switch-property", 400),
    ] {
        let s = snapshot(name);
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        assert_eq!(
            s.run()
                .counted(s.book().names().get("observed").unwrap(), 2026),
            Some(Money::from(expected)),
            "{name}"
        );
        if name == "captured-switch-property" {
            let line = s.book().names().get("observed").unwrap();
            let values: Vec<_> = s
                .run()
                .effects
                .iter()
                .filter(|effect| effect.purpose == line)
                .map(|effect| effect.quantity.value)
                .collect();
            assert_eq!(values, vec![Money::from(100), Money::from(300)]);
        }
    }
}

#[test]
fn receiver_subscriptions_preserve_before_inventory_current_claims_and_indirect_locals() {
    for (name, expected) in [
        ("captured-before-inventory", 170),
        ("captured-before-claim", 940),
        ("captured-field-chain", 500),
        ("captured-property-local", 200),
    ] {
        let s = snapshot(name);
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        assert_eq!(
            s.run()
                .counted(s.book().names().get("observed").unwrap(), 2026),
            Some(Money::from(expected)),
            "{name}"
        );
    }
}
#[test]
fn residence_calendar_windows_and_meaningful_ever_bounds_are_distinct() {
    for (name, expected) in [
        ("residence-months", 22),
        ("residence-other-composite", 10),
        ("residence-timeless-ever", 1),
        ("residence-start-ever", 365),
        ("residence-finite-future-ever", 10),
    ] {
        let s = snapshot(name);
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        assert_eq!(
            s.run()
                .counted(s.book().names().get("observed").unwrap(), 2026),
            Some(Money::from(expected)),
            "{name}"
        );
    }
}

#[test]
fn direct_residence_ever_uses_selected_input_and_supports_an_empty_selection() {
    let mut input = sources("residence-timeless-ever");
    input.push(Source::new("events.ax", "use std\nentity client\naccount checking\n2024-01-01 EUR = 1 USD\n2025-01-01 client -> checking 10 USD\nopening 2026-01-01\n  checking 20 USD\n"));
    let book = compile(input);
    let ids: Vec<_> = ledger::EventSelection::all(&book)
        .indexed()
        .filter(|(_, event)| event.day.year() == 2026)
        .map(|(id, _)| id)
        .collect();
    for (selection, expected) in [
        (ledger::EventSelection::from_ids(&book, &ids), 365),
        (ledger::EventSelection::from_ids(&book, &[]), 1),
    ] {
        let run = selection.evaluate("2026-12-31".parse().unwrap());
        assert!(!run.has_errors(), "{:?}", run.diagnostics);
        assert_eq!(
            run.counted(book.names().get("observed").unwrap(), 2026),
            Some(Money::from(expected))
        );
    }
}

#[test]
fn derived_amounts_use_the_same_temporal_history_as_counted_values() {
    let s = snapshot("derive-watch");
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(
        s.run()
            .counted(s.book().names().get("observed").unwrap(), 2026),
        Some(Money::from(400))
    );
    assert_eq!(
        s.run().balance(
            s.book().names().get("savings").unwrap(),
            s.book().base(),
            s.at()
        ),
        Money::from(400)
    );
}
