use axiom_input::import_statement;
use axiom_kernel::*;
const BASE: &str = "use std\nbase USD\naccount checking : bank\nentity dentist\nopening 2026-01-01\n  checking 100 USD\nformat identified\n  date date\n  amount amount\n  id id\n  pending pending\n  memo memo\n  currency unit\n";
const CSV: &str = "date,amount,id,pending,memo,unit\n2026-01-05,-12,a,false,observed,USD\n";
fn snapshot(main: String, imported: String) -> Snapshot {
    Snapshot::new(
        vec![
            Source::new("book.ax", main),
            Source::new("import.ax", imported),
        ],
        "2026-01-31".parse().unwrap(),
    )
}
#[test]
fn imported_code_anchor_is_one_earlier_target_and_reimport_identity_stays_exact() {
    let seed = snapshot(BASE.to_owned(), String::new());
    let imported = import_statement(&seed, CSV, "identified", Some("checking")).unwrap();
    assert_eq!(imported.added, 1);
    let code = imported.text.split_whitespace().last().unwrap();
    assert!(code.starts_with("^bank/"));
    let before = snapshot(BASE.to_owned(), imported.text.clone());
    let target = before
        .book()
        .code_events(before.book().names().get(code).unwrap())
        .next()
        .unwrap();
    let anchor = target.anchor;
    let bank_reference = before
        .book()
        .references_to(Binding::Global(before.book().names().get(code).unwrap()))
        .next()
        .unwrap();
    assert!(before.prepare_rename(bank_reference.location).is_err());
    assert!(before.rename(bank_reference.location, "receipt").is_err());
    for (day, expected_balance, resolved) in [("2026-01-06", 86, true), ("2026-01-04", 88, false)] {
        let after = snapshot(
            format!("{BASE}{day} checking -> dentist 2 USD against {code} ^consumer\n"),
            imported.text.clone(),
        );
        let b = after.book();
        let aliases: Vec<_> = b.code_events(b.names().get(code).unwrap()).collect();
        assert_eq!(aliases.len(), 1);
        assert_eq!(aliases[0].anchor, anchor);
        assert_eq!(aliases[0].day, "2026-01-05".parse().unwrap());
        if resolved {
            assert!(
                b.diagnostics()
                    .iter()
                    .all(|d| d.severity != Severity::Error),
                "{:?}",
                b.diagnostics()
            );
            assert_eq!(b.against().len(), 1);
            assert_eq!(b.events()[b.against()[0].target.index()].anchor, anchor);
            let duplicate = import_statement(&after, CSV, "identified", Some("checking")).unwrap();
            assert_eq!((duplicate.added, duplicate.duplicates), (0, 1));
            assert!(duplicate.text.is_empty());
        } else {
            assert!(b.diagnostics().iter().any(|d| d.code == Code::UnknownName));
            assert!(b.against().is_empty());
            assert_eq!(
                b.code_events(b.names().get("^consumer").unwrap()).count(),
                0
            );
        }
        assert_eq!(
            after
                .run()
                .balance(b.names().get("checking").unwrap(), b.base(), after.at()),
            Money::from(expected_balance)
        );
    }
}
