use axiom_kernel::*;
fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("main.ax", text)],
        "2026-01-31".parse().unwrap(),
    )
}
#[test]
fn clause_word_party_names_are_consumed_as_operands() {
    for name in ["planned", "basis", "since", "via", "for"] {
        let s = snapshot(&format!(
            "use std\nentity {name} : person\naccount checking : bank\n  owner {name}\n2026-01-02 checking <- buyer 1 USD for {name}\n"
        ));
        assert!(!s.run().has_errors(), "{name}: {:?}", s.run().diagnostics);
        let account = s.book().names().get("checking").unwrap();
        assert_eq!(
            s.run().balance(account, s.book().base(), s.at()),
            Money::ONE,
            "{name}"
        );
        assert_eq!(
            s.book().events()[0].tie,
            s.book().names().get(name).unwrap()
        );
        assert_eq!(s.book().events()[0].mode, Mode::Posted);
        let start = s.book().sources()[0]
            .text()
            .find(&format!("entity {name}"))
            .unwrap() as u32
            + 7;
        let edits = s
            .rename(
                Location {
                    file: 0,
                    span: Span { start, end: start },
                },
                "sponsor",
            )
            .unwrap();
        let source = &s.book().sources()[0];
        let text = axiom_syntax::apply(
            source.text(),
            &edits.into_iter().map(|e| e.edit).collect::<Vec<_>>(),
        )
        .unwrap();
        let renamed = Snapshot::new(vec![source.with_text(text)], s.at());
        assert!(
            !renamed.run().has_errors(),
            "{:?}",
            renamed.run().diagnostics
        );
        assert_eq!(
            renamed.run().balance(
                renamed.book().names().get("checking").unwrap(),
                renamed.book().base(),
                renamed.at()
            ),
            Money::ONE
        );
    }
}
#[test]
fn purpose_object_names_do_not_change_the_source_mode() {
    let s = snapshot(include_str!("fixtures/tails/object.ax"));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let b = s.book();
    assert_eq!(
        b.events()[0].attribution.object,
        b.names().get("planned").unwrap()
    );
    assert_eq!(
        s.run()
            .balance(b.names().get("checking").unwrap(), b.base(), s.at()),
        Money::ONE
    );
}
#[test]
fn a_party_named_basis_preserves_the_written_lot_cost_and_register() {
    let s = snapshot(include_str!("fixtures/tails/basis.ax"));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    let lots: Vec<_> = s.run().lots().collect();
    assert_eq!(lots.len(), 1);
    assert_eq!(lots[0].basis().unwrap(), Money::from(2));
    assert_eq!(lots[0].quantity, Money::ONE);
    assert_eq!(s.run().postings.len(), 1);
    assert_eq!(s.run().postings[0].known_amount().value, Money::ONE);
    let register = s.query(&query::Query {
        view: query::View::Register,
        target: Some("wallet".into()),
        ..Default::default()
    });
    assert_eq!(register.rows.len(), 1);
    let row = register.row(0).unwrap();
    for label in ["Amount", "Balance"] {
        let column = register
            .columns
            .iter()
            .position(|name| name == label)
            .unwrap();
        assert!(
            matches!(&row[column],query::Cell::Amount{value,unit} if *value==Money::ONE && unit=="TOKEN")
        );
    }
}
#[test]
fn unknown_suffix_policy_stays_explicit_for_ordinary_and_compound_sources() {
    let ordinary =
        snapshot("account checking : bank\nopening 2026-01-02\n  checking 1 USD annotation\n");
    assert!(
        !ordinary.run().has_errors(),
        "{:?}",
        ordinary.run().diagnostics
    );
    assert_eq!(
        ordinary.run().balance(
            ordinary.book().names().get("checking").unwrap(),
            ordinary.book().base(),
            ordinary.at()
        ),
        Money::ONE
    );
    let component = snapshot(
        "account checking : bank\n2026-01-02 checking <- buyer 1 USD\n  1 USD annotation\n",
    );
    assert!(
        component
            .book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::Unsupported && d.message.contains("annotation"))
    );
    assert!(component.run().postings.is_empty());
}
