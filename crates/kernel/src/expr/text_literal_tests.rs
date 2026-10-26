use super::*;
use std::borrow::Cow;

struct Symbols(crate::Names);
impl Environment for Symbols {
    fn lookup(&self, _: &str, _: NameRole) -> Result<Option<Value>, Error> {
        Ok(None)
    }
    fn call(&self, _: Callee<'_>, _: &[Value]) -> Result<Value, Error> {
        panic!("literal evaluation must not call functions")
    }
    fn symbol(&self, text: &str) -> Option<Sym> {
        self.0.get(text)
    }
    fn is_a(&self, _: Sym, _: Sym) -> bool {
        false
    }
}

#[test]
fn dependency_decoder_borrows_utf8_and_owns_only_decoded_escapes() {
    for raw in [r#""""#, r#""Café α 🦀""#] {
        let decoded = axiom_syntax::decode_string(raw).unwrap();
        assert!(matches!(decoded, Cow::Borrowed(_)));
        assert_eq!(decoded, &raw[1..raw.len() - 1]);
        assert_eq!(decoded.as_ptr(), raw[1..].as_ptr());
    }
    for (raw, expected) in [
        (r#""Caf\u00e9\n\"α\"""#, "Café\n\"α\""),
        (r#""\uD834\uDD1E""#, "𝄞"),
        (r#""\/\\\t\b\f\r""#, "/\\\t\u{8}\u{c}\r"),
    ] {
        let decoded = axiom_syntax::decode_string(raw).unwrap();
        assert!(matches!(decoded, Cow::Owned(_)));
        assert_eq!(decoded, expected);
    }
    for invalid in [r#""\uD834""#, r#""\uDD1E""#, r#""\q""#, "\"a\nb\""] {
        assert!(Program::compile(invalid).is_err(), "{invalid}");
    }
}

#[test]
fn standalone_owners_and_clones_keep_exact_symbol_lookup_and_errors() {
    let mut symbols = Symbols(crate::Names::default());
    for (raw, expected, borrowed) in [
        (r#""""#, "", true),
        (r#""Café α 🦀""#, "Café α 🦀", true),
        (r#""Café\n\"α\"""#, "Café\n\"α\"", false),
        (r#""𝄞\tα""#, "𝄞\tα", false),
    ] {
        let program = {
            let temporary = raw.to_owned();
            Program::compile(&temporary).unwrap()
        };
        assert_eq!(program.view().source, raw);
        assert_eq!(
            matches!(program.nodes[0], Node::Text(TextLiteral::Source(_))),
            borrowed
        );
        let clone = program.clone();
        drop(program);
        assert_eq!(
            clone.evaluate(&symbols),
            symbols
                .0
                .get(expected)
                .map(Value::Text)
                .ok_or_else(|| Error::Unknown(expected.into()))
        );
        let name = symbols.0.intern(expected);
        assert_eq!(clone.evaluate(&symbols), Ok(Value::Text(name)));
        assert_eq!(
            Expression::compile(raw).evaluate(&symbols),
            Ok(Value::Text(name))
        );
    }
}

#[test]
fn source_windows_store_relative_utf8_ranges_in_every_parse_mode() {
    let symbols = Symbols(crate::Names::default());
    for raw in [r#""Café α 🦀""#, r#""Café\nα""#] {
        for lead in ["skip\n  pad = ", "skip \"unterminated\n  pad = "] {
            let input = format!("{lead}{raw}");
            let document = Document::parse(&input);
            let tokens = document.tokens().slice(3..);
            for mode in [
                ParseMode::Expression,
                ParseMode::Prefix,
                ParseMode::JournalAmount,
            ] {
                let (program, used) =
                    Program::parse_source(&document, tokens, mode, &Never).unwrap();
                assert_eq!(used, 1);
                assert_eq!(program.source(), raw);
                let expected = axiom_syntax::decode_string(raw).unwrap();
                assert_eq!(
                    program.evaluate(&symbols),
                    Err(Error::Unknown(expected.into_owned().into()))
                );
                if let Node::Text(TextLiteral::Source(span)) = program.nodes[0] {
                    assert_eq!(span.start, 1);
                    assert_eq!(span.end as usize, raw.len() - 1);
                    assert_eq!(&program.source()[span.range()], "Café α 🦀");
                }
            }
        }
    }
}

#[test]
fn arena_growth_rollback_and_binding_preserve_canonical_text_symbols() {
    let mut arena = Arena::default();
    let mut symbols = Symbols(crate::Names::default());
    let mut entries = Vec::new();
    for i in 0..300 {
        let text = format!("\"Café α {i}\"");
        let parsed = arena.parse(&text, ParseMode::Expression, &Never).unwrap().0;
        let source = arena.generated(&text);
        entries.push((parsed, source, format!("Café α {i}")));
    }
    let mark = arena.mark();
    assert!(
        arena
            .parse(r#""bad" +"#, ParseMode::Expression, &Never)
            .is_err()
    );
    assert_eq!(arena.mark(), mark);
    for (parsed, source, expected) in &entries {
        let ExpressionSource::Generated(range) = source else {
            unreachable!()
        };
        let text = arena.text(range).to_owned();
        assert_eq!(
            arena.program(parsed, &text).evaluate(&symbols),
            Err(Error::Unknown(expected.clone().into()))
        );
        arena.bind(parsed, &text, &mut symbols.0);
        arena.bind(parsed, &text, &mut symbols.0);
        let expected = symbols.0.get(expected).unwrap();
        assert!(
            arena.nodes[parsed.nodes.start as usize..parsed.nodes.end as usize]
                .iter()
                .all(|node| matches!(node, Node::Text(TextLiteral::Bound(_))))
        );
        assert_eq!(
            arena.program(parsed, "").evaluate(&symbols),
            Ok(Value::Text(expected))
        );
    }
    let raw = r#""Café α 0\n""#;
    let parsed = arena.parse(raw, ParseMode::Expression, &Never).unwrap().0;
    arena.bind(&parsed, raw, &mut symbols.0);
    assert_eq!(
        arena.program(&parsed, "").evaluate(&symbols),
        Ok(Value::Text(symbols.0.get("Café α 0\n").unwrap()))
    );
}
