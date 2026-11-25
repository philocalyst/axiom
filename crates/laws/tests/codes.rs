//! A law may test the `^code` the line a flow was written on carries (`code is ^invoice-12`).


use axiom_syntax::Code;
use axiom_testkit::*;

const ROOT: &str = "base USD\nuse std\nuse us\n\nentity me : person\n  born 1988-04-12\n  filing single\n  lives us\n  checking : deposit\n\nentity client : org\n\n";

const JOURNAL: &str = "2026-01-05 checking <- client 100 USD ^inv-1\n2026-01-06 checking <- client 200 USD ^inv-2\n2026-01-07 checking <- client 400 USD ^inv-3\n\
    2026-01-08 checking <- client 800 USD\n2026-02-01 checking <- client 1_600 USD ^inv-1\n";

fn book(laws: &str) -> axiom_model::Book {
    inline(&[("book.ax", &format!("{ROOT}{laws}")), ("journal.ax", JOURNAL)])
}

#[test]
fn a_law_counts_the_flows_of_lines_that_carry_one_of_the_codes_it_names() {
    let laws = "law count-invoiced\n  on in\n  when code is ^inv-1 | ^inv-2\n  count amount as invoiced\n\n\
        law count-others\n  on in\n  unless code is ^inv-1 | ^inv-2\n  count amount as others\n";
    let book = book(laws);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "invoiced"), "1900.00", "100 + 200 + 1,600 of the three lines that carry ^inv-1 or ^inv-2");
    assert_eq!(tally(&book, &outcome, 2026, "others"), "1200.00", "400 of ^inv-3 and 800 of the line that carries no code");
}

#[test]
fn the_code_is_read_row_by_row_when_a_step_before_it_cannot_be_decided_from_the_columns() {
    // `amount > 150 USD` reads the amount, so the test of the code after it is made flow by flow, not from the columns.
    let laws = "law count-large-invoiced\n  on in\n  when amount > 150 USD\n  when code is ^inv-1 | ^inv-2\n  count amount as large-invoiced\n";
    let book = book(laws);
    let (_, outcome) = run(&book, "2026-12-31");
    assert_eq!(tally(&book, &outcome, 2026, "large-invoiced"), "1800.00", "200 and 1,600, but not the 100 of the same code");
}

#[test]
fn a_code_no_line_carries_is_said_with_the_nearest_ones() {
    let book = book("law count-invoiced\n  on in\n  when code is ^inv-4\n  count amount as invoiced\n");
    let (_, diagnostics) = axiom_laws::compile(&book);
    let errors = errors(&diagnostics);
    assert_eq!(errors.len(), 1, "{:?}", errors.iter().map(|d| &d.message).collect::<Vec<_>>());
    assert_eq!(errors[0].code, Code::UnknownName);
    assert_eq!(errors[0].message, "no line carries the code `^inv-4`");
    let fixes: Vec<&str> = errors[0].helps.iter().flat_map(|h| h.edits.iter()).map(|e| e.text.as_str()).collect();
    assert!(fixes.contains(&"^inv-1"), "{fixes:?}");
}
