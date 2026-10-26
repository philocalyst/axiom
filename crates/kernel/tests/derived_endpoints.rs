use axiom_kernel::*;

fn snapshot(text: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("derived.ax", text)],
        "2026-02-06".parse().unwrap(),
    )
}
fn quantity(s: &Snapshot, account: &str, unit: &str) -> Money {
    s.run().balance(
        s.book().names().get(account).unwrap(),
        s.book().names().get(unit).unwrap(),
        s.at(),
    )
}
const BASE: &str = "use std\nbase USD\nentity me : person\nentity shop\naccount checking : bank\naccount savings : bank\npurpose fee : spending\n";
const OPEN: &str =
    "opening 2026-02-01\n  checking 1000 USD\n  savings 100 EUR\n2026-02-01 EUR = 2 USD\n";

#[test]
fn derived_endpoints_follow_the_parent_and_shorthand_sign_selects_direction() {
    for context in ["purpose", "asset", "asset_kind", "account_kind"] {
        for (parent, balances) in [
            ("checking -> shop 100 USD", [890, 910, 890, 890, 900]),
            ("shop -> checking 100 USD", [1110, 1090, 1100, 1100, 1110]),
            ("checking <- shop 100 USD", [1110, 1090, 1100, 1100, 1110]),
            (
                "checking 100 USD -> savings 50 EUR",
                [890, 910, 890, 890, 900],
            ),
        ] {
            for (effect, expected) in [
                "+ 10% of amount #fee",
                "- 10% of amount #fee",
                "-> savings 10% of amount #fee",
                "checking -> 10% of amount #fee",
                "checking <- 10% of amount #fee",
            ]
            .into_iter()
            .zip(balances)
            {
                let declaration = match context {
                    "purpose" => {
                        format!("purpose spending\n  law fee\n    on flow\n    derive {effect}\n")
                    }
                    "asset" => format!("asset house : property\n  also {effect}\n"),
                    "asset_kind" => format!(
                        "kind maintained : property\n  also {effect}\nasset house : maintained\n"
                    ),
                    _ => format!(
                        "kind charged : bank\n  also {effect}\naccount checking : charged\n"
                    ),
                };
                let base = if context == "account_kind" {
                    BASE.replace("account checking : bank\n", "")
                } else {
                    BASE.to_owned()
                };
                let object = if matches!(context, "asset" | "asset_kind") {
                    " of house"
                } else {
                    ""
                };
                let s = snapshot(&format!(
                    "{base}{declaration}{OPEN}2026-02-05 {parent} #repair{object}\n"
                ));
                assert!(
                    !s.run().has_errors(),
                    "{context}: {parent}: {effect}: {:?}",
                    s.run().diagnostics
                );
                assert_eq!(
                    quantity(&s, "checking", "USD"),
                    Money::from(expected),
                    "{context}: {parent}: {effect}"
                );
            }
        }
    }
}

#[test]
fn a_derived_exchange_uses_its_expression_unit_at_both_ends() {
    let s = snapshot(&format!(
        "{BASE}purpose spending\n  law fee\n    on flow\n    derive + 10% of amount #fee\n{OPEN}2026-02-05 checking 100 USD -> savings 50 EUR #repair\n"
    ));
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
    assert_eq!(quantity(&s, "checking", "USD"), Money::from(890));
    assert_eq!(quantity(&s, "savings", "USD"), Money::from(10));
    assert_eq!(quantity(&s, "savings", "EUR"), Money::from(150));
}

#[test]
fn shorthand_cannot_change_a_posted_header_without_a_distinct_purpose() {
    let s = snapshot(&format!(
        "{BASE}purpose spending\n  law fee\n    on flow\n    derive + 10% of amount\n{OPEN}2026-02-05 checking -> shop 100 USD #repair\n"
    ));
    assert!(
        s.book()
            .diagnostics()
            .iter()
            .any(|d| d.code == Code::Syntax)
    );
}

#[test]
fn rename_edits_authored_endpoints_and_keeps_inherited_ends_unwritten() {
    for (effect, renamed) in [
        ("+ 10% of amount #fee", "+ 10% of amount #fee"),
        (
            "-> savings 10% of amount #fee",
            "-> savings 10% of amount #fee",
        ),
        (
            "checking -> 10% of amount #fee",
            "reserve -> 10% of amount #fee",
        ),
    ] {
        let text = format!(
            "{BASE}purpose spending\n  law fee\n    on flow\n    derive {effect}\n{OPEN}2026-02-05 checking -> shop 100 USD #repair\n"
        );
        let s = snapshot(&text);
        let start = text.find("checking : bank").unwrap() as u32;
        let edits = s
            .rename(
                Location {
                    file: 0,
                    span: axiom_syntax::Span { start, end: start },
                },
                "reserve",
            )
            .unwrap();
        let edits: Vec<_> = edits.into_iter().map(|edit| edit.edit).collect();
        let changed = axiom_syntax::apply(&text, &edits).unwrap();
        assert!(changed.contains(&format!("derive {renamed}\n")));
        let next = snapshot(&changed);
        assert!(!next.run().has_errors(), "{:?}", next.run().diagnostics);
        assert_eq!(
            quantity(&s, "checking", "USD"),
            quantity(&next, "reserve", "USD")
        );
        let flow = next
            .book()
            .steps()
            .iter()
            .find_map(|step| match &step.kind {
                Instruction::Derive(flow) => Some(flow),
                _ => None,
            })
            .unwrap();
        assert_eq!(next.book().expression_text(flow.amount), "10% of amount");
    }
}
