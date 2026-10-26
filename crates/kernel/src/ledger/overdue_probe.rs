//! A source-pair experiment. It invokes the unchanged canonical provenance checker.
use super::*;

#[test]
fn overdue_financial_source_pair() {
    let cases = [
        (
            "invoice",
            include_str!("../../tests/fixtures/overdue/invoice.ax"),
        ),
        (
            "partial",
            include_str!("../../tests/fixtures/overdue/partial.ax"),
        ),
        (
            "settled",
            include_str!("../../tests/fixtures/overdue/settled.ax"),
        ),
        (
            "waived",
            include_str!("../../tests/fixtures/overdue/waived.ax"),
        ),
        (
            "partial-waived",
            include_str!("../../tests/fixtures/overdue/partial-waived.ax"),
        ),
        (
            "siblings",
            include_str!("../../tests/fixtures/overdue/siblings.ax"),
        ),
        (
            "no-due",
            include_str!("../../tests/fixtures/overdue/no-due.ax"),
        ),
        (
            "payable",
            include_str!("../../tests/fixtures/overdue/payable.ax"),
        ),
        (
            "transfer",
            include_str!("../../tests/fixtures/overdue/transfer.ax"),
        ),
        (
            "return",
            include_str!("../../tests/fixtures/overdue/return.ax"),
        ),
        (
            "clauses",
            include_str!("../../tests/fixtures/overdue/clauses.ax"),
        ),
        (
            "clauses-positive",
            include_str!("../../tests/fixtures/overdue/clauses-positive.ax"),
        ),
        (
            "clauses-codes",
            include_str!("../../tests/fixtures/overdue/clauses-codes.ax"),
        ),
        (
            "identical-invocations",
            include_str!("../../tests/fixtures/overdue/identical-invocations.ax"),
        ),
        (
            "generated",
            include_str!("../../tests/fixtures/overdue/generated.ax"),
        ),
        (
            "generated-kept",
            include_str!("../../tests/fixtures/overdue/generated-kept.ax"),
        ),
        (
            "generated-paid",
            include_str!("../../tests/fixtures/overdue/generated-paid.ax"),
        ),
        (
            "future-settlement",
            include_str!("../../tests/fixtures/overdue/future-settlement.ax"),
        ),
        ("law", include_str!("../../tests/fixtures/overdue/law.ax")),
        (
            "unknown-incoming",
            include_str!("../../tests/fixtures/unknown-components/arrival-hole-no-statement.ax"),
        ),
        (
            "unknown-outgoing",
            include_str!("../../tests/fixtures/unknown-components/incoming-canonical-hole.ax"),
        ),
        (
            "unknown-covered",
            include_str!("../../tests/fixtures/future-checks/unknown-covered-motion.ax"),
        ),
        (
            "budget-support",
            include_str!("../../tests/fixtures/budget-future-support.ax"),
        ),
    ];
    let mut rows = Vec::new();
    for (name, source) in cases {
        let book = crate::compile(vec![Source::new("probe.ax", source)]);
        assert!(
            book.diagnostics.is_empty(),
            "{name}: {:?}",
            book.diagnostics
        );
        for date in [
            "2026-01-16",
            "2026-01-17",
            "2026-01-31",
            "2026-02-01",
            "2026-02-02",
            "2026-02-10",
        ] {
            let run = evaluate(&book, date.parse().unwrap());
            let mut financial = continuation_tests::checked(&book, &run);
            financial.as_object_mut().unwrap().remove("diagnostics");
            rows.push(serde_json::json!({
                "case":name,"at":date,"financial":financial,"diagnostics":run.diagnostics,
                "lots":run.lots().collect::<Vec<_>>(),
                "terms":run.claims.iter().map(|claim| format!("{:?}",claim.terms(&book,&run))).collect::<Vec<_>>()
            }));
        }
    }
    if let Ok(path) = std::env::var("AXIOM_OVERDUE_OUTPUT") {
        std::fs::write(path, serde_json::to_vec_pretty(&rows).unwrap()).unwrap();
    }
    println!("FINANCIAL_SOURCE_ROWS {}", rows.len());
}
