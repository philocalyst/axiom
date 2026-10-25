use axiom_syntax::{Document, Edit, Span, apply};
#[test]
fn tokens_borrow_source_and_trivia_is_lossless() {
    let text = "// café\r\naccount checking : bank  // note\r\n  holds USD\r\n";
    let doc = Document::parse(text);
    assert!(doc.issues.is_empty());
    assert_eq!(doc.source, text);
    for token in doc.tokens().iter() {
        assert_eq!(&text[token.span.range()], token.text);
    }
    assert_eq!(doc.roots().count(), 1);
    assert_eq!(doc.children(0).count(), 1);
}
#[test]
fn edits_reject_overlaps_and_surrogate_like_byte_splits() {
    let text = "a🦀z";
    assert!(
        apply(
            text,
            &[Edit {
                span: Span::new(2, 3),
                text: String::new()
            }]
        )
        .is_err()
    );
    assert!(
        apply(
            text,
            &[
                Edit {
                    span: Span::new(0, 2),
                    text: String::new()
                },
                Edit {
                    span: Span::new(1, 3),
                    text: String::new()
                }
            ]
        )
        .is_err()
    );
    assert_eq!(
        apply(
            text,
            &[Edit {
                span: Span::new(1, 5),
                text: "b".into()
            }]
        )
        .unwrap(),
        "abz"
    );
}
#[test]
fn malformed_quotes_and_excessive_brackets_have_diagnostics() {
    for text in ["x \"oops", "x ]", "x ([)]"] {
        assert!(!Document::parse(text).issues.is_empty(), "{text}");
    }
    let text = "(".repeat(200);
    assert!(!Document::parse(&text).issues.is_empty());
}
