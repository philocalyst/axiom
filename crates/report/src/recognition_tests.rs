//! What the reports say a claim is worth to a purpose, in cash and in accrual books: LANGUAGE §7.
//!
//! The fold counts what a purpose is worth by `recognition`'s rule, and `flow`, `flow --by party` and `why #purpose` ask
//! the same rule of the run, so each of them says what a law or a limit of the purpose counted. A claim of 300.00 USD for
//! `#design` made in January, settled by 100.00 in February, and the rest forgiven in March, is in cash books January
//! nothing, February 100.00 and March nothing, and in accrual books January 300.00 of income and March 200.00 of
//! spending (the part that was forgiven, taken back).
#![allow(clippy::inconsistent_digit_grouping)]

use axiom_core::Day;
use axiom_model::Book;

use crate::source_tests::with_run;
use crate::tests::lines;
use crate::{FlowBy, Query};

fn day(y: i32, m: u32, d: u32) -> Day {
    Day::from_ymd(y, m, d).unwrap()
}

fn book(books: &str, lines: &str) -> String {
    format!(
        "\
base USD
commodity USD
  precision 2
kind receivable : asset
  claim
purpose design
purpose fees
purpose tax-collected : transfer
entity me
  books {books}
  checking : asset
entity ann
entity stripe
opening 2026-01-01
  checking 1_000 USD
{lines}"
    )
}

/// The rows of the `flow` report by month, from January to March.
fn flow<'s>(book: &'s Book<'_>, run: &axiom_engine::Run, by: FlowBy) -> crate::Report<'s> {
    crate::tests::report(book, run, &Query::Flow { by, from: Some(day(2026, 1, 1)), to: None }, None).unwrap()
}

fn rows(report: &crate::Report<'_>, direction: &str) -> Vec<String> {
    if direction == "Party" {
        return lines(&report.sections[0]);
    }
    let section = report
        .sections
        .iter()
        .find(|section| section.heading.as_ref().is_some_and(|heading| crate::tests::cell(heading) == direction));
    section.map_or_else(Vec::new, lines)
}

const CLAIM: &str = "\
2026-01-02 ann      owes   me  300 USD #design ^i1 due 2026-02-01
2026-02-10 checking <-     ann 100 USD ^i1
2026-03-15 ^i1      waived             \"not collected\"
";

#[test]
fn flow_counts_a_claim_when_it_is_settled_in_cash_books() {
    with_run(&book("cash", CLAIM), day(2026, 3, 31), |book, run| {
        let rows = rows(&flow(book, run, FlowBy::Period(axiom_model::Period::Month)), "Income");
        assert_eq!(rows, ["=design |  | 100.00 USD |  | 100.00 USD"], "{rows:#?}");
    });
}

#[test]
fn flow_counts_a_claim_when_it_is_made_in_accrual_books_and_takes_back_what_was_forgiven() {
    with_run(&book("accrual", CLAIM), day(2026, 3, 31), |book, run| {
        let report = flow(book, run, FlowBy::Period(axiom_model::Period::Month));
        let income = rows(&report, "Income");
        let spending = rows(&report, "Spending");
        assert_eq!(income, ["=design | 300.00 USD |  |  | 300.00 USD"], "{income:#?}");
        assert_eq!(spending, ["=design |  |  | 200.00 USD | 200.00 USD"], "{spending:#?}");
    });
}

/// A purpose that is money passing through counts as the volume of it, in either direction, but forgiving a claim of it
/// takes back what was counted and does not add more.
#[test]
fn flow_takes_back_what_a_forgiven_claim_counted_of_a_purpose_that_passes_through() {
    let lines = "\
2026-01-02 ann owes me due 2026-02-01 ^i1
  300 USD #design
  30 USD #tax-collected
2026-03-15 ^i1 waived \"not collected\"
";
    with_run(&book("accrual", lines), day(2026, 3, 31), |book, run| {
        let report = flow(book, run, FlowBy::Period(axiom_model::Period::Month));
        let transfer = rows(&report, "Transfer");
        assert_eq!(transfer, ["=  tax-collected | 30.00 USD |  | -30.00 USD |"], "{transfer:#?}");
    });
}

/// By party the claim is the party's: the 100.00 that settled it, and nobody else's.
#[test]
fn flow_by_party_counts_what_a_party_settled_as_the_claims_purpose() {
    with_run(&book("cash", CLAIM), day(2026, 3, 31), |book, run| {
        let rows = rows(&flow(book, run, FlowBy::Party), "Party");
        assert_eq!(
            rows,
            [
                "=Income |  | 100.00 USD |  | 100.00 USD",
                "  ann |  | 100.00 USD |  | 100.00 USD",
                "=Net | 0.00 USD | 100.00 USD | 0.00 USD | 100.00 USD",
            ]
        );
    });
}

/// The payment net of the fee: the invoice is income whole, and the fee the processor kept is the owner's cost.
#[test]
fn a_payment_net_of_a_fee_is_the_invoice_as_income_and_the_fee_as_spending() {
    let lines = "\
2026-01-02 ann owes me  3_100 USD #design ^i1 due 2026-02-01
2026-01-20 me  <-   ann 3_100 USD #design ^i1
  -> checking 3_009.80 USD
  -> stripe      90.20 USD #fees
";
    with_run(&book("cash", lines), day(2026, 1, 31), |book, run| {
        let report = flow(book, run, FlowBy::Period(axiom_model::Period::Month));
        assert_eq!(rows(&report, "Income"), ["=design | 3,100.00 USD"]);
        assert_eq!(rows(&report, "Spending"), ["=fees | 90.20 USD"]);
    });
}

/// `why #design` adds up what the purpose counted, by the same rule.
#[test]
fn why_a_purpose_says_what_it_counted_in_cash_books() {
    with_run(&book("cash", CLAIM), day(2026, 3, 31), |book, run| {
        let report = crate::tests::report(book, run, &Query::Why { target: "#design" }, None).unwrap();
        let said: String = report.sections.iter().flat_map(|section| lines(section)).collect::<Vec<_>>().join("\n");
        assert!(said.contains("100.00 USD"), "{said}");
        assert!(!said.contains("300.00 USD"), "the claim made counted nothing: {said}");
    });
}

// ─── What the owner owes counts as spending, the other way ──────────────────

/// A bill of 300.00 USD for `#fees`, 100.00 of it paid in February and the rest forgiven in March.
const BILL: &str = "\
2026-01-02 me owes stripe 300 USD due 2026-02-01 #fees ^b1
2026-02-10 checking -> stripe 100 USD ^b1
2026-03-15 ^b1 waived \"a credit\"
";

#[test]
fn flow_counts_a_bill_when_it_is_paid_in_cash_books() {
    with_run(&book("cash", BILL), day(2026, 3, 31), |book, run| {
        let spending = rows(&flow(book, run, FlowBy::Period(axiom_model::Period::Month)), "Spending");
        assert_eq!(spending, ["=fees |  | 100.00 USD |  | 100.00 USD"], "{spending:#?}");
    });
}

#[test]
fn flow_counts_a_bill_when_it_is_made_in_accrual_books_and_takes_back_what_was_forgiven() {
    with_run(&book("accrual", BILL), day(2026, 3, 31), |book, run| {
        let report = flow(book, run, FlowBy::Period(axiom_model::Period::Month));
        let spending = rows(&report, "Spending");
        let income = rows(&report, "Income");
        assert_eq!(spending, ["=fees | 300.00 USD |  |  | 300.00 USD"], "{spending:#?}");
        assert_eq!(income, ["=fees |  |  | 200.00 USD | 200.00 USD"], "{income:#?}");
    });
}

/// A purpose that is money passing through counts as the volume of it, whichever way the claim counted: a bill of it that is
/// settled is more of it, and one that is forgiven takes back what was counted and does not add more.
#[test]
fn flow_counts_a_bill_of_a_purpose_that_passes_through_as_volume_and_takes_back_what_was_forgiven() {
    let bill = "\
2026-01-02 me owes stripe due 2026-02-01 ^b1
  300 USD #fees
  30 USD #tax-collected
";
    let paid = format!("{bill}2026-02-10 checking -> stripe 330 USD ^b1\n");
    with_run(&book("cash", &paid), day(2026, 3, 31), |book, run| {
        let transfer = rows(&flow(book, run, FlowBy::Period(axiom_model::Period::Month)), "Transfer");
        assert_eq!(transfer, ["=  tax-collected |  | 30.00 USD |  | 30.00 USD"], "{transfer:#?}");
    });
    let forgiven = format!("{bill}2026-03-15 ^b1 waived \"a credit\"\n");
    with_run(&book("accrual", &forgiven), day(2026, 3, 31), |book, run| {
        let transfer = rows(&flow(book, run, FlowBy::Period(axiom_model::Period::Month)), "Transfer");
        assert_eq!(transfer, ["=  tax-collected | 30.00 USD |  | -30.00 USD |"], "{transfer:#?}");
    });
}
