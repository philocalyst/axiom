use axiom_kernel::{
    query::{Cell, Query, View},
    *,
};
fn snapshot(source: impl Into<std::sync::Arc<str>>, at: &str) -> Snapshot {
    Snapshot::new(
        vec![Source::new("selectors.ax", source)],
        at.parse().unwrap(),
    )
}
fn clean(s: &Snapshot) {
    assert!(!s.run().has_errors(), "{:?}", s.run().diagnostics);
}
fn counted(s: &Snapshot, name: &str) -> Money {
    s.run()
        .counted(s.book().names().get(name).unwrap(), 2026)
        .unwrap_or(Money::ZERO)
}
fn source(name: &str, expression: &str, local: &str, noise: bool) -> String {
    let declaration = if name == "gain" {
        String::new()
    } else {
        format!("purpose {name} : income\n")
    };
    let noise = if noise {
        "2026-01-01 checking <- client 2 USD #other\n"
    } else {
        ""
    };
    format!(
        "use std\nbase USD\n{declaration}purpose other : income\naccount checking : bank\n  law inspect\n    on in\n{local}    count {expression} as observed\nentity client\n{noise}2026-01-05 checking <- client 1 USD #{name}\n"
    )
}
#[test]
fn accepted_direct_purpose_totals_keep_v5_namespace_semantics() {
    for name in ["meals", "in", "out", "month", "year"] {
        let s = snapshot(
            source(name, &format!("total(#{name}, month)"), "", false),
            "2026-01-31",
        );
        clean(&s);
        assert_eq!(counted(&s, "observed"), Money::ONE, "{name}");
    }
    let s = snapshot(source("in", "total(#in, month)", "", true), "2026-01-31");
    clean(&s);
    assert_eq!(counted(&s, "observed"), Money::ONE);
}
#[test]
fn current_alias_and_explicit_policy_extensions_keep_purpose_identity() {
    for name in ["meals", "in", "out", "month", "year", "gain"] {
        for alias in [false, true] {
            for policy in ["", ", cash"] {
                let first = if alias {
                    "chosen".to_owned()
                } else {
                    format!("#{name}")
                };
                let local = if alias {
                    format!("    let chosen = #{name}\n    let cash = 9 USD\n")
                } else {
                    "    let cash = 9 USD\n".into()
                };
                let s = snapshot(
                    source(
                        name,
                        &format!("total({first}, month{policy})"),
                        &local,
                        false,
                    ),
                    "2026-01-31",
                );
                clean(&s);
                assert_eq!(
                    counted(&s, "observed"),
                    if name == "gain" {
                        -Money::ONE
                    } else {
                        Money::ONE
                    },
                    "{name} {alias} {policy}"
                );
            }
        }
    }
}
#[test]
fn implicit_focus_and_no_argument_totals_keep_keyword_purpose_names() {
    for name in ["in", "out", "month", "year"] {
        let text = format!(
            "use std\nbase USD\npurpose {name} : income\n  law inspect\n    on flow\n    count total() as defaulted\n    count total(month) as windowed\npurpose other : income\naccount checking : bank\nentity client\n2026-01-01 checking <- client 2 USD #other\n2026-01-05 checking <- client 1 USD #{name}\n"
        );
        let s = snapshot(text, "2026-01-31");
        clean(&s);
        assert_eq!(counted(&s, "defaulted"), Money::ONE, "{name}");
        assert_eq!(counted(&s, "windowed"), Money::ONE, "{name}");
    }
}
#[test]
fn a_later_arithmetic_error_precedes_final_purpose_or_gain_arity() {
    for first in ["#in", "gain"] {
        let s = snapshot(
            source(
                "in",
                &format!("total({first}, month, cash, 1 / 0)"),
                "",
                false,
            ),
            "2026-01-31",
        );
        assert!(
            s.run().diagnostics.iter().any(|d| d
                .message
                .contains("arithmetic overflow or division by zero")),
            "{:?}",
            s.run().diagnostics
        );
        assert!(
            !s.run()
                .diagnostics
                .iter()
                .any(|d| d.message.contains("wrong number"))
        );
    }
}
#[test]
fn historical_alias_captures_preserve_typed_purposes() {
    let text = "use std\nbase USD\npurpose in : income\naccount checking : bank\n  law inspect\n    on in\n    let target = #in\n    let cash = 9 USD\n    count peak(if target == #in then total(target, month, cash) else empty, month) as observed\nentity client\n2026-01-05 checking <- client 1 USD #in\n2026-01-06 checking <- client 2 USD #in\n";
    let s = snapshot(text, "2026-01-31");
    clean(&s);
    assert_eq!(counted(&s, "observed"), Money::from(4));
}
#[test]
fn future_checks_use_the_implicit_tagged_purpose_without_replaying_counts() {
    let text = "use std\nbase USD\npurpose in : spending\n  law cap\n    on flow\n    count 1 USD as once\n    warn value(total(month), USD) <= 100 USD\naccount checking : bank\nentity vendor\nopening 2026-01-01\n  checking 1000 USD\n2026-01-05 checking -> vendor 180 USD #in for 2026-02\n";
    for (at, warnings) in [("2026-01-31", 0), ("2026-02-02", 1)] {
        let s = snapshot(text, at);
        clean(&s);
        assert_eq!(
            s.run()
                .diagnostics
                .iter()
                .filter(|d| d.code == Code::Law && d.severity == Severity::Warning)
                .count(),
            warnings
        );
        assert_eq!(counted(&s, "once"), Money::ONE);
    }
}
#[test]
fn computed_carry_allowances_use_the_same_tagged_total() {
    let text = "use std\nbase USD\npurpose month : income\npurpose meals : spending\n  budget (total(#month, month, cash)) monthly carries\naccount checking : bank\nentity client\nentity vendor\n2026-01-05 checking <- client 20 USD #month\n2026-01-06 checking -> vendor 1 USD #meals\n2026-02-05 checking -> vendor 2 USD #meals\n";
    for (at, expected) in [("2026-01-31", [1, 20, 19]), ("2026-02-28", [3, 20, 17])] {
        let s = snapshot(text, at);
        clean(&s);
        let query = Query {
            view: View::Budget,
            ..Query::default()
        };
        let table = s.query(&query);
        let amounts: Vec<_> = table
            .row(0)
            .unwrap()
            .iter()
            .filter_map(|c| {
                if let Cell::Amount { value, .. } = c {
                    Some(*value)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(amounts, expected.map(Money::from), "{at}");
        assert_eq!(
            serde_json::to_value(&table).unwrap(),
            serde_json::to_value(s.query(&query)).unwrap()
        );
    }
}
#[test]
fn known_keyword_purposes_and_fixed_gain_leave_unrelated_local_renames_exact() {
    for first in ["#in", "gain"] {
        let text = source(
            "in",
            &format!("total({first}, month, cash)"),
            "    let cash = 9 USD\n    count cash as ordinary\n",
            false,
        );
        let s = snapshot(text.clone(), "2026-01-31");
        clean(&s);
        let usage = text.find("month, cash").unwrap() + "month, ".len();
        assert!(matches!(
            s.book().reference_at(0, usage as u32).unwrap().target,
            ReferenceTarget::Literal
        ));
        let at = text.find("let cash").unwrap() + 4;
        assert_eq!(
            s.rename(
                Location {
                    file: 0,
                    span: Span::new(at, at)
                },
                "ordinary-cash"
            )
            .unwrap()
            .len(),
            2
        );
    }
}

#[test]
fn a_missing_input_still_wins_before_final_purpose_arity() {
    let text = "use std\nbase USD\npurpose in : income\npurpose auditfee : spending\naccount checking : bank\nentity vendor\nopening 2026-01-01\n  checking 1000 USD\ncontract auditplan with vendor\n  100 USD monthly on 2 from checking\n  input water USD\n  + (total(#in, month, cash, water)) #auditfee\n  from 2026-01-02\n2026-01-02 auditplan\n";
    let s = snapshot(text, "2026-01-31");
    clean(&s);
    assert_eq!(s.run().omitted_inputs.len(), 1);
    assert!(
        !s.run()
            .diagnostics
            .iter()
            .any(|d| d.message.contains("wrong number"))
    );
}

#[test]
fn tagged_gain_uses_capital_purpose_policy_not_the_gain_selector() {
    // Capital receipts use the same outgoing-positive convention for an
    // ordinary purpose and the keyword-named purpose.
    let plain = source("custom-capital", "total(#custom-capital, month)", "", false)
        .replace("custom-capital : income", "custom-capital : capital");
    let capital = snapshot(plain, "2026-01-31");
    let gain = snapshot(
        source("gain", "total(#gain, month)", "", false),
        "2026-01-31",
    );
    clean(&capital);
    clean(&gain);
    assert_eq!(counted(&gain, "observed"), -Money::ONE);
    assert_eq!(counted(&gain, "observed"), counted(&capital, "observed"));
}

#[test]
fn a_dated_selector_keeps_possible_local_reads_when_only_its_namespace_changes() {
    let text = "use std\nbase USD\npurpose in : income\npurpose other : income\nkind receiver : bank\n  has direction one of in | out\naccount checking : receiver\n  direction in\n  law inspect\n    on in\n    let bank = cash\n    let ready = 1 == 1\n    count peak(if ready then total(if date < date(2026,2,1) then self.direction else #in, month, bank) else empty, year) as observed\nentity client\n2026-01-05 checking <- client 1 USD #in\n2026-02-03 checking <- client 4 USD #other\n2026-02-05 checking <- client 2 USD #in\n";
    let manual = text.replace(
        "total(if date < date(2026,2,1) then self.direction else #in, month, bank)",
        "(if date < date(2026,2,1) then total(in, month, bank) else total(#in, month, bank))",
    );
    let dynamic = snapshot(text, "2026-02-28");
    let separate = snapshot(manual, "2026-02-28");
    clean(&dynamic);
    clean(&separate);
    assert_eq!(counted(&dynamic, "observed"), Money::from(4));
    assert_eq!(
        counted(&dynamic, "observed"),
        counted(&separate, "observed")
    );
}
