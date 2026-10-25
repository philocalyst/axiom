use super::*;
use axiom_syntax::Never;
use std::sync::atomic::{AtomicUsize, Ordering};

fn trace(result: Result<(Program, usize), Error>) -> String {
    match result {
        Ok((program, used)) => {
            let mut uses = Vec::new();
            program.view().visit_name_uses(|use_| {
                uses.push((use_.text().to_owned(), use_.span()));
            });
            format!("{program:?} {used} {uses:?}")
        }
        Err(error) => format!("{error:?}: {error}"),
    }
}

#[test]
fn source_windows_match_the_standalone_adapter_in_all_parse_modes() {
    let expressions = [
        "a.b.unit",
        "-12 USD",
        "12 USD - 2 USD",
        "in-service",
        "2026-01-31",
        "12 USD/year",
        "12 USD/m2",
        "\"a \\\"quote\\\"\"",
        "^bank*",
        "^bank * cash",
        "me/cash",
        "12 / 2",
        "if true then cash else bank",
        "50% of 12 USD up to 8 USD",
        "(12 USD",
        "[cash)",
        "\"unterminated",
        "\"bad\\q\"",
        "",
    ];
    for expression in expressions {
        let text = format!("skip\n  pad = {expression}");
        let doc = Document::parse(&text);
        let tokens = doc.words(1).slice(2..);
        for mode in [
            ParseMode::Expression,
            ParseMode::JournalAmount,
            ParseMode::Prefix,
        ] {
            assert_eq!(
                trace(Program::parse_source(&doc, tokens, mode, &Never)),
                trace(Program::parse(
                    Program::window_text(&doc, tokens),
                    mode,
                    &Never
                )),
                "{expression}",
            );
        }
    }
}

#[test]
fn prefix_spans_and_contiguous_pattern_tokens_use_the_window_origin() {
    let doc = Document::parse("skip\n  require amount > 1 USD \"message\"");
    let (program, used) =
        Program::expression_prefix_source(&doc, doc.words(1).slice(1..), &Never).unwrap();
    assert_eq!(program.source(), "amount > 1 USD");
    assert_eq!(used, 4);
    let mut uses = Vec::new();
    program
        .view()
        .visit_name_uses(|use_| uses.push((use_.text().to_owned(), use_.span())));
    assert_eq!(
        uses,
        [
            ("amount".into(), Span::new(0, 6)),
            ("USD".into(), Span::new(11, 14))
        ]
    );
    let doc = Document::parse("skip\n  require ^bank* \"message\"");
    let (program, used) =
        Program::expression_prefix_source(&doc, doc.words(1).slice(1..), &Never).unwrap();
    assert_eq!(program.source(), "^bank*");
    assert_eq!(used, 2);
    program
        .view()
        .visit_name_uses(|use_| assert_eq!(use_.span(), Span::new(0, 6)));
}

#[test]
fn cut_delimiters_multiline_and_issue_documents_keep_the_original_error_path() {
    for (text, start, end) in [
        ("( alpha )", 1, 3),
        ("( alpha )", 0, 2),
        ("alpha\n + beta", 0, 3),
        ("\talpha + beta", 0, 3),
        ("alpha + beta\n \"unterminated", 0, 3),
    ] {
        let doc = Document::parse(text);
        let tokens = doc.tokens().slice(start..end);
        assert!(
            !doc.issues.is_empty()
                || !clean_window(Program::window_text(&doc, tokens), tokens, &Never).unwrap()
        );
        for mode in [
            ParseMode::Expression,
            ParseMode::JournalAmount,
            ParseMode::Prefix,
        ] {
            assert_eq!(
                trace(Program::parse_source(&doc, tokens, mode, &Never)),
                trace(Program::parse(
                    Program::window_text(&doc, tokens),
                    mode,
                    &Never
                ))
            );
        }
    }
}

#[test]
fn checking_a_large_cached_window_remains_cooperatively_cancellable() {
    let text = format!("skip\n  pad = {}cash", "cash + ".repeat(2000));
    let doc = Document::parse(&text);
    let calls = AtomicUsize::new(0);
    let poll = || calls.fetch_add(1, Ordering::Relaxed) >= 16;
    let control = axiom_syntax::Cancellation::new(&poll);
    assert!(matches!(
        Program::parse_source(
            &doc,
            doc.words(1).slice(2..),
            ParseMode::Expression,
            &control
        ),
        Err(Error::Cancelled)
    ));
    assert!(calls.load(Ordering::Relaxed) <= 18);
}
