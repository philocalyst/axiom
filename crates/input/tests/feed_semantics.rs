use axiom_input::{StatementFormat, import_statement, preview_statements, read_statement};
use axiom_kernel::{
    Money, Namespace, Snapshot, Source,
    query::{Cell, Query, View},
};

const SOURCE: &str = "base USD\naccount checking : bank\nentity client\ncommodity EUR\n2026-01-01 EUR = 1 USD\npurpose sales : income\npurpose supplies : spending\nopening 2026-01-01\n  checking 100 USD\nformat processor\n  date date\n  amount net\n  gross gross\n  fee fee\n  category category\n  category \"Sales\" is #sales\n  category \"Supplies\" is #supplies\n  object object\n  party party\n  id id\n  balance balance\n  pending pending\n  currency unit\n";
const HEADER: &str = "date,net,gross,fee,category,object,party,id,balance,pending,unit\n";
fn book(source: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("book.ax", source)],
        "2026-01-31".parse().unwrap(),
    )
}
fn amount(snapshot: &Snapshot, account: &str) -> Money {
    let book = snapshot.book();
    snapshot.run().balance(
        book.names().get(account).unwrap(),
        book.base(),
        snapshot.at(),
    )
}
#[test]
fn gross_fee_and_category_execute_through_the_ordinary_itemized_source_once() {
    let snapshot = book(SOURCE);
    let csv =
        format!("{HEADER}2026-01-05,96.80,100,3.20,sAlEs,invoice,CLIENT,payout,196.80,false,USD\n");
    let imported = import_statement(&snapshot, &csv, "processor", Some("checking")).unwrap();
    assert_eq!((imported.added, imported.duplicates), (2, 0));
    assert!(
        imported
            .text
            .contains("checking <- client 100 USD #sales of invoice"),
        "{}",
        imported.text
    );
    assert!(imported.text.contains("\n  - 3.20 USD #fees\n"));
    assert!(
        imported
            .text
            .ends_with("2026-01-05 checking = 196.80 USD\n")
    );
    let after = snapshot.preview("import.ax", &imported.text);
    assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
    assert_eq!(amount(&after, "checking"), "196.80".parse().unwrap());
    let flow = after.query(&Query {
        view: View::Flow,
        ..Query::default()
    });
    let mut totals = std::collections::BTreeMap::new();
    for cells in flow
        .rows
        .iter()
        .map(|row| &flow.cells[row.cells.start as usize..row.cells.end as usize])
    {
        if let [name, Cell::Amount { value, .. }] = cells {
            totals.insert(name.to_string(), *value);
        }
    }
    assert_eq!(totals["sales"], Money::from(100));
    assert_eq!(totals["fees"], "-3.20".parse().unwrap());
    let again = import_statement(&after, &csv, "processor", Some("checking")).unwrap();
    assert_eq!((again.added, again.duplicates), (0, 1));
    assert!(again.text.is_empty());
    let conflicting = csv.replace(",100,3.20,", ",101,4.20,");
    let error = import_statement(&after, &conflicting, "processor", Some("checking"))
        .err()
        .unwrap();
    assert!(format!("{error:#}").contains("fee"));
    assert_eq!(
        snapshot
            .book()
            .formats()
            .values()
            .next()
            .unwrap()
            .categories
            .len(),
        2
    );
    let purpose = snapshot
        .book()
        .names()
        .get_in(Namespace::Purpose, "sales")
        .unwrap();
    assert!(
        snapshot
            .book()
            .references_to(axiom_kernel::Binding::Global(purpose))
            .count()
            > 0
    );
}
#[test]
fn outgoing_fees_and_signed_gross_preserve_the_observed_net() {
    let snapshot = book(SOURCE);
    for gross in ["10", "-10", ""] {
        let csv = format!(
            "{HEADER}2026-01-05,-10.50,{gross},-0.50,Supplies,paper,client,buy,89.50,false,USD\n"
        );
        let imported = import_statement(&snapshot, &csv, "processor", Some("checking")).unwrap();
        assert!(
            imported
                .text
                .contains("checking -> client 10.00 USD #supplies of paper")
                || imported
                    .text
                    .contains("checking -> client 10 USD #supplies of paper"),
            "{}",
            imported.text
        );
        assert!(imported.text.contains("+ 0.50 USD #fees"));
        let after = snapshot.preview("import.ax", &imported.text);
        assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
        assert_eq!(amount(&after, "checking"), "89.50".parse().unwrap());
        assert_eq!(
            import_statement(&after, &csv, "processor", Some("checking"))
                .unwrap()
                .duplicates,
            1
        );
    }
    let bad = format!("{HEADER}2026-01-05,96.80,101,3.20,Sales,,client,payout,,false,USD\n");
    assert!(
        import_statement(&snapshot, &bad, "processor", Some("checking"))
            .err()
            .unwrap()
            .to_string()
            .contains("gross, fee and net")
    );
}
#[test]
fn pending_itemized_observation_settles_its_complete_family_once() {
    let snapshot = book(SOURCE);
    let pending = format!("{HEADER}2026-01-05,96.80,100,3.20,Sales,,client,payout,,true,USD\n");
    let imported = import_statement(&snapshot, &pending, "processor", Some("checking")).unwrap();
    let waiting = snapshot.preview("pending.ax", &imported.text);
    assert!(
        !waiting.run().has_errors(),
        "{:?}",
        waiting.run().diagnostics
    );
    assert_eq!(amount(&waiting, "checking"), Money::from(100));
    let posted = pending
        .replace("2026-01-05", "2026-01-06")
        .replace(",true,", ",false,");
    let settled = import_statement(&waiting, &posted, "processor", Some("checking")).unwrap();
    assert_eq!(settled.added, 1);
    assert!(
        settled.text.trim_end().ends_with(" settled"),
        "{}",
        settled.text
    );
    let after = waiting.preview("posted.ax", &settled.text);
    assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
    assert_eq!(amount(&after, "checking"), "196.80".parse().unwrap());
    assert_eq!(
        import_statement(&after, &posted, "processor", Some("checking"))
            .unwrap()
            .duplicates,
        1
    );
}
#[test]
fn closing_is_order_independent_and_ignores_pending_foreign_and_inconsistent_rows() {
    let source = format!(
        "{SOURCE}format balances\n  date date\n  amount amount\n  balance balance\n  pending pending\n  currency unit\n  id id\n"
    );
    let snapshot = book(&source);
    let header = "date,amount,balance,pending,unit,id\n";
    let lines = [
        "2026-01-05,-10,90,false,USD,a\n",
        "2026-01-06,-5,85,false,USD,b\n",
        "2026-01-06,-1,84,false,USD,c\n",
        "2026-01-06,-30,54,true,USD,p\n",
        "2026-01-06,100,184,false,EUR,f\n",
    ];
    for csv in [
        format!("{header}{}", lines.concat()),
        format!("{header}{}", lines.into_iter().rev().collect::<String>()),
    ] {
        let imported = import_statement(&snapshot, &csv, "balances", Some("checking")).unwrap();
        assert!(
            imported.text.ends_with("2026-01-06 checking = 84 USD\n"),
            "{}",
            imported.text
        );
        assert_eq!(imported.text.matches(" = ").count(), 1);
        let after = snapshot.preview("import.ax", &imported.text);
        assert!(!after.run().has_errors(), "{:?}", after.run().diagnostics);
        assert_eq!(
            import_statement(&after, &csv, "balances", Some("checking"))
                .unwrap()
                .added,
            0
        );
    }
    let inconsistent =
        format!("{header}2026-01-06,-5,85,false,USD,a\n2026-01-06,-1,100,false,USD,b\n");
    assert!(
        !import_statement(&snapshot, &inconsistent, "balances", Some("checking"))
            .unwrap()
            .text
            .contains(" = ")
    );
    let format = StatementFormat::named(&snapshot, "balances").unwrap();
    let csv = format!("{header}2026-01-05,-10,90,false,USD,a\n");
    let imported = preview_statements(
        &snapshot,
        [
            read_statement(&csv, &format).unwrap(),
            read_statement(&csv, &format).unwrap(),
        ],
        Some("checking"),
    )
    .unwrap();
    assert_eq!((imported.added, imported.duplicates), (2, 1));
    assert_eq!(imported.text.matches(" = ").count(), 1);
}
