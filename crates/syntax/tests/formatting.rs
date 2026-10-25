use axiom_syntax::Document;
use std::borrow::Cow;

#[test]
fn unchanged_output_borrows_source_independently_of_the_document_view() {
    for source in [
        "",
        "\r\n",
        "account  cash : bank  // kept  \r\n",
        "2026-01-05 a -> b 5 USD",
        "2026-01-05   a -> b 5 USD \"oops",
    ] {
        let source = source.to_owned();
        let formatted = { Document::parse(&source).format() };
        let Cow::Borrowed(borrowed) = formatted else {
            panic!("unchanged source must borrow")
        };
        assert_eq!(borrowed, source);
        assert_eq!(borrowed.as_ptr(), source.as_ptr());
    }
}

#[test]
fn deleting_only_a_final_gap_materializes_the_matching_prefix() {
    let source = "2026-01-05 a -> b 5 USD  ";
    let output = Document::parse(source).format();
    assert!(matches!(output, Cow::Owned(_)));
    assert_eq!(output, "2026-01-05 a -> b 5 USD");
    assert!(matches!(
        Document::parse(&output).format(),
        Cow::Borrowed(_)
    ));
}

fn checked(source: &str) -> String {
    let before = Document::parse(source);
    let output = before.format().into_owned();
    let after = Document::parse(&output);
    assert_eq!(after.format(), output, "formatter must be idempotent");
    assert_eq!(
        before.tokens().iter().map(|t| t.text).collect::<Vec<_>>(),
        after.tokens().iter().map(|t| t.text).collect::<Vec<_>>()
    );
    assert_eq!(
        before
            .nodes
            .iter()
            .map(|n| (n.indent, n.parent_index()))
            .collect::<Vec<_>>(),
        after
            .nodes
            .iter()
            .map(|n| (n.indent, n.parent_index()))
            .collect::<Vec<_>>()
    );
    output
}

#[test]
fn canonical_journal_columns_match_reference_for_common_flows() {
    let source = "2026-01-05   checking ->   me 100 USD\n2026-01-06 visa -> trader-joes   84.20 USD\n2026-01-31 checking = 8_828.87 USD\n";
    let expected = "2026-01-05 checking -> me           100 USD\n2026-01-06 visa     -> trader-joes  84.20 USD\n2026-01-31 checking =  8_828.87 USD\n";
    assert_eq!(checked(source), expected);
}

#[test]
fn declarations_comments_quotes_line_endings_and_missing_newline_are_retained() {
    let source = "// café  \r\naccount  checking : bank   // exact declaration\n\n2026-01-05   café -> shop  5 USD   \"why  \\\"//\\\"\"  // keep  \r\n2026-01-06 a -> b 6 USD  // c\n2026-01-07  a -> b 7 USD";
    let output = checked(source);
    assert!(output.starts_with("// café  \r\naccount  checking : bank   // exact declaration\n\n"));
    assert!(output.contains("\"why  \\\"//\\\"\""));
    assert!(output.contains("// keep  \r\n"));
    assert!(!output.ends_with('\n'));
    assert_eq!(output.matches("\r\n").count(), 2);
}

#[test]
fn compound_rows_align_without_changing_indentation_or_tree() {
    let source = "2026-01-12 employer ->\n  -> checking  1234 USD #wages\n  -> savings 5 USD // small\n\n2026-01-13 client owes me\n  3000 USD   #design\n    800 USD #design // detail\n\nopening 2026-01-01\n  checking  5 USD\n  savings 1000 USD\n";
    let output = checked(source);
    assert!(output.contains("  -> savings     5 USD"));
    assert!(output.contains("    800 USD"));
    assert!(output.contains("  checking    5 USD"));
}

#[test]
fn unfamiliar_and_malformed_source_is_preserved() {
    for source in [
        "2026-01-05 a -> b 5\n",
        "2026-01-05 a -> b (5 + param) USD\n",
        "2026-01-05 a   weird   5 USD\n",
        "2026-01-05 a -> b 5 USD \"oops\n",
        "  stray\n",
        "",
        "\r\n",
    ] {
        assert_eq!(checked(source), source);
    }
    let source = "2026-01-05 a -> b 5 USD via c ^k #food\n";
    assert_eq!(checked(source), source, "clause order is author text");
}

#[test]
fn comments_blank_lines_and_different_compounds_bound_columns() {
    let source = "2026-01-05 a -> b 5 USD\n// boundary\n2026-01-06 longer -> b 6 USD\n\n2026-01-07 short ->\n  -> small 5 USD\n2026-01-08 long-name ->\n  -> much-longer 1 USD\n";
    assert_eq!(checked(source), source);
}
