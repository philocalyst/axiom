use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn record(code: &mut Arena, text: &str) -> Record {
    let parsed = code
        .parse(text, ParseMode::Record, &Never)
        .map(|(parsed, _, _)| parsed);
    Record {
        source: code.generated(text),
        code: parsed,
    }
}

#[test]
fn argument_roots_preserve_nested_commas_literals_and_authored_extents() {
    let mut code = Arena::default();
    let text = "alice 50%, bob 50%, \"a,b\", min(1 USD, 2 USD), ((true))";
    let record = record(&mut code, text);
    let args = record.arguments(&code, &[], &[]).unwrap();
    assert_eq!(
        args.iter().map(|arg| arg.text()).collect::<Vec<_>>(),
        [
            "alice",
            "50%",
            "bob",
            "50%",
            "\"a,b\"",
            "min(1 USD, 2 USD)",
            "((true))"
        ]
    );
    assert_eq!(
        args.comma_values()
            .map(|(text, _)| text)
            .collect::<Vec<_>>(),
        [
            "alice 50%",
            "bob 50%",
            "\"a,b\"",
            "min(1 USD, 2 USD)",
            "((true))"
        ]
    );
    for arg in args.iter() {
        assert_eq!(&text[arg.span().range()], arg.text());
    }
    let mut names = Vec::new();
    args.iter()
        .nth(5)
        .unwrap()
        .visit_name_uses(|name| names.push(name.text().to_owned()));
    assert_eq!(names, ["USD", "USD"]);
    assert_eq!(args.iter().last().unwrap().atom_name(), Some("true"));
    assert_eq!(
        record
            .view(&code, &[], &[])
            .program()
            .unwrap_err()
            .to_string(),
        Program::compile(text).unwrap_err().to_string()
    );
    assert_eq!(size_of::<Argument>(), 12);
    assert_eq!(align_of::<Argument>(), 4);
    assert_eq!(align_of::<Node>(), 8);
    #[cfg(target_pointer_width = "64")]
    assert_eq!(size_of::<Node>(), 40);
    #[cfg(target_pointer_width = "32")]
    assert_eq!(size_of::<Node>(), 32);
}

#[test]
fn ordinary_error_priority_and_single_roots_match_standalone_programs() {
    for text in [
        ",",
        "true",
        "+true",
        "--true",
        "((true))",
        "alice, bob",
        "alice, if true nope",
        "if true nope",
        "alice,",
        "alice,,bob",
        "alice, min(",
        "",
    ] {
        let mut code = Arena::default();
        let record = record(&mut code, text);
        let view = record.view(&code, &[], &[]);
        let ordinary = view.program();
        let standalone = Program::compile(text);
        assert_eq!(
            ordinary.as_ref().err().map(ToString::to_string),
            standalone.as_ref().err().map(ToString::to_string),
            "{text}"
        );
        if standalone.is_ok() {
            let args = record.arguments(&code, &[], &[]).unwrap();
            assert_eq!(args.iter().len(), 1, "{text}");
            assert!(
                !matches!(code.nodes.last(), Some(Node::Arguments(_))),
                "{text}"
            );
        }
    }
    for text in ["+true", "--true", "+active", "--active"] {
        let mut code = Arena::default();
        let record = record(&mut code, text);
        assert_eq!(
            record
                .arguments(&code, &[], &[])
                .unwrap()
                .comma_values()
                .next()
                .unwrap()
                .1,
            None
        );
    }
    let mut code = Arena::default();
    let record = record(&mut code, "alice, if true nope");
    assert_eq!(
        record.arguments(&code, &[], &[]).err().unwrap().to_string(),
        Error::Syntax("if needs then").to_string()
    );
    assert_eq!(code.nodes.len(), 1, "failed partial roots rolled back");
}

#[test]
fn cancellation_discards_every_appended_argument_node() {
    let text = (0..80)
        .map(|index| format!("name{index} 50%"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut cancelled = 0;
    let mut complete = 0;
    for after in [0, 1, 10, 100, 300, 500, 1000, 10000] {
        let calls = AtomicUsize::new(0);
        let stop = || calls.fetch_add(1, Ordering::Relaxed) >= after;
        let control = axiom_syntax::Cancellation::new(&stop);
        let mut code = Arena::default();
        let first = record(&mut code, "17");
        let mark = code.mark();
        match code.parse(&text, ParseMode::Record, &control) {
            Err(Error::Cancelled) => {
                cancelled += 1;
                assert_eq!(code.mark(), mark);
            }
            Ok(_) => complete += 1,
            other => panic!("{other:?}"),
        }
        assert_eq!(first.view(&code, &[], &[]).source(), "17");
    }
    assert!(cancelled > 0 && complete > 0);
}

#[test]
fn cached_document_windows_keep_argument_spans_relative_to_each_use() {
    let mut code = Arena::default();
    for text in ["field alice, bob", "unrelated\r\n  field alice, bob\r\n"] {
        let doc = Document::parse(text);
        let tokens = doc.words(doc.nodes.len() - 1).slice(1..);
        let (parsed, _, _) = code
            .parse_source(&doc, tokens, ParseMode::Record, &Never)
            .unwrap();
        let source = ExpressionSource::file(crate::Location {
            file: 0,
            span: Span {
                start: tokens.at(0).span.start,
                end: tokens.iter().last().unwrap().span.end,
            },
        })
        .unwrap();
        let record = Record {
            source,
            code: Ok(parsed),
        };
        let sources = [crate::Source::new("book.ax", text)];
        let args = record.arguments(&code, &sources, &[]).unwrap();
        assert_eq!(
            args.iter().map(|arg| arg.span()).collect::<Vec<_>>(),
            [Span::new(0, 5), Span::new(7, 10)]
        );
        assert_eq!(
            args.iter().map(|arg| arg.atom_name()).collect::<Vec<_>>(),
            [Some("alice"), Some("bob")]
        );
    }
}
