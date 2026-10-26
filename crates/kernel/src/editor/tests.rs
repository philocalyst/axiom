use super::*;
use crate::{Snapshot, Source};

fn snapshot(sources: &[(&str, &str)]) -> Snapshot {
    Snapshot::new(
        sources
            .iter()
            .map(|(path, text)| Source::new(*path, *text))
            .collect(),
        "2026-01-31".parse().unwrap(),
    )
}
fn cursor(book: &Book, path: &str, needle: &str) -> Location {
    let (file, source) = book
        .all_sources()
        .enumerate()
        .find(|(_, source)| source.path() == path)
        .unwrap();
    let offset = source.text().find(needle).unwrap() + needle.len();
    Location {
        file: file as u32,
        span: Span::new(offset, offset),
    }
}
fn declaration(book: &Book, at: Location) -> Location {
    let Some(Definition::Declaration(target)) = definition(book, at) else {
        panic!("expected declaration at {at:?}")
    };
    target
}

#[test]
fn definitions_preserve_shadow_origins_and_unicode_byte_spans() {
    let text = "use std\r\naccount cash : bank\r\n  law inspect\r\n    on in\r\n    let 𐐀 = 1 USD\r\n    let x = 𐐀 + 1 USD\r\n    let x = x + 1 USD\r\n    count x as observed\r\n";
    let snapshot = snapshot(&[("a.ax", text)]);
    let book = snapshot.book();
    let target = declaration(book, cursor(book, "a.ax", "let x = "));
    assert_eq!(target.span.start as usize, text.find("let 𐐀").unwrap() + 4);
    assert_eq!(&text[target.span.range()], "𐐀");
    for (needle, declaration_needle) in [("let x = x", "let x = 𐐀"), ("count x", "let x = x")] {
        let mut at = cursor(book, "a.ax", needle);
        at.span.start -= 1;
        let target = declaration(book, at);
        assert_eq!(
            target.span.start as usize,
            text.find(declaration_needle).unwrap() + 4
        );
    }
    let bad = Location {
        file: 0,
        span: Span::new(text.find("𐐀 +").unwrap() + 1, 0),
    };
    assert!(definition(book, bad).is_none());
}

#[test]
fn code_definitions_preserve_exact_multiple_targets_and_singleton_provenance() {
    let text = "base USD\nentity client\nlaw inspect\n  each year\n  count open(^invoice) as observed\n2026-01-01 client owes me 10 USD ^invoice\n2026-01-02 client owes me 20 USD ^invoice-other\n";
    let snapshot = snapshot(&[
        ("a.ax", text),
        ("b.ax", "2026-01-03 client owes me 30 USD ^invoice\n"),
    ]);
    let book = snapshot.book();
    let at = cursor(book, "a.ax", "open(^inv");
    let Some(Definition::CodeEvents(targets)) = definition(book, at) else {
        panic!("expected code targets")
    };
    assert_eq!(targets.len(), 2);
    assert_eq!(
        targets.iter().map(|target| target.file).collect::<Vec<_>>(),
        [0, 1]
    );
    assert!(targets.iter().all(|target| {
        !book.source(target.file).unwrap().text()[target.span.range()].contains("invoice-other")
    }));
    let mut single = cursor(book, "a.ax", "20 USD ^invoice-oth");
    single.span.end = single.span.start;
    assert!(
        matches!(definition(book, single), Some(Definition::CodeEvents(targets)) if targets.len() == 1)
    );
}

#[test]
fn signature_context_handles_incomplete_nested_strings_groups_and_variadics() {
    for (text, name, argument) in [
        ("count value(\"🦀, )\", ", Some("value"), Some(1)),
        ("count max(1 USD, (2 USD + ", Some("max"), Some(1)),
        ("count max(1 USD, 50% of (", Some("max"), Some(1)),
        ("count max(1 USD, min(2 USD, ", Some("min"), Some(1)),
        ("count max(1 USD, min(2 USD, 3 USD), ", Some("max"), Some(1)),
        ("count max(1 USD, unknown(2 USD, ", None, None),
        ("count max(1 USD, value[2026, ", None, None),
        ("count max(1 USD, 2 USD, 3 USD, ", Some("max"), Some(1)),
        ("require date(2026, 1, 2, ", Some("date"), None),
        ("count max(1 USD, // comment ", None, None),
        ("count max(1 USD,\r\n", None, None),
        ("count max(1 USD, value(2 USD], ", None, None),
    ] {
        let snapshot = snapshot(&[("a.ax", text)]);
        let help = signature_help(snapshot.book(), cursor(snapshot.book(), "a.ax", text));
        if let Some(name) = name {
            let help = help.unwrap();
            assert!(help.signatures[0].label.starts_with(name), "{text}");
            assert!(matches!(help.signatures[0].label, Cow::Borrowed(_)));
            assert!(matches!(help.signatures[0].documentation, Cow::Borrowed(_)));
            assert_eq!(help.active_parameter, argument, "{text}");
        } else {
            assert!(help.is_none(), "{text}");
        }
    }
}

#[test]
fn overload_selection_and_completion_expectations_share_the_call_scanner() {
    for (expression, signature, argument, expected) in [
        ("total(in, month, ", 1, 2, crate::expr::Expectation::Kind),
        ("total(month, ", 2, 1, crate::expr::Expectation::Recognition),
        (
            "total(self.direction, month, ",
            0,
            2,
            crate::expr::Expectation::Any,
        ),
        ("value(1 USD, ", 0, 1, crate::expr::Expectation::Unit),
    ] {
        let text = format!("count {expression}");
        let snapshot = snapshot(&[("a.ax", &text)]);
        let book = snapshot.book();
        let help = signature_help(book, cursor(book, "a.ax", &text)).unwrap();
        assert_eq!(help.active_signature, signature);
        assert_eq!(help.active_parameter, Some(argument));
        assert_eq!(
            argument_expectation(&book.source(0).unwrap().document(), text.len()),
            Some(expected)
        );
    }
}

#[test]
fn table_help_uses_scoped_dimensions_arities_keys_and_incomplete_calls() {
    let root = "use alpha\nuse beta\nlaw root\n  each month\n  count limit[year, ";
    let alpha = "system alpha\nuse beta\nparam limit USD\n  2026 5 USD\n  2026 single 10 USD\n  2026 joint 20 USD\nlaw alpha\n  each month\n  count limit[year, single] as indexed\n  count limit(year, single) as called\n  count limit[year, ";
    let beta = "system beta\nparam limit EUR\n  2026 single 30 EUR\nlaw beta\n  each month\n  count limit[year, single] as indexed\n";
    let snapshot = snapshot(&[
        ("a.ax", root),
        ("systems/alpha.ax", alpha),
        ("systems/beta.ax", beta),
    ]);
    let book = snapshot.book();
    for (path, needle, expected, count) in [
        (
            "systems/alpha.ax",
            "limit[year, ",
            "limit[year = year, key1] -> USD",
            2,
        ),
        (
            "systems/alpha.ax",
            "limit(year, ",
            "limit(year = year, key1) -> USD",
            2,
        ),
        (
            "systems/beta.ax",
            "limit[year, ",
            "limit[year = year, key1] -> EUR",
            1,
        ),
        (
            "systems/alpha.ax",
            alpha,
            "limit[year = year, key1] -> USD",
            2,
        ),
    ] {
        let help = signature_help(book, cursor(book, path, needle)).unwrap();
        assert_eq!(help.signatures.len(), count);
        let signature = &help.signatures[help.active_signature];
        assert_eq!(signature.label, expected);
        assert_eq!(help.active_parameter, Some(1));
        assert_eq!(
            signature.parameters[1].documentation.as_deref(),
            Some(if count == 2 {
                "Named key. Known values: joint, single"
            } else {
                "Named key. Known values: single"
            })
        );
    }
    assert!(signature_help(book, cursor(book, "a.ax", root)).is_none());
}

#[test]
fn shipped_sources_share_navigation_and_signature_projections() {
    let snapshot = snapshot(&[("a.ax", "use us\naccount checking : bank\n")]);
    let book = snapshot.book();
    let mut at = cursor(book, "a.ax", "account checking : ba");
    at.span.end = at.span.start;
    let target = declaration(book, at);
    assert!(
        book.source(target.file)
            .unwrap()
            .path()
            .starts_with("@systems/")
    );
    let at = cursor(book, "@systems/us.ax", "standard-deduction[year, ");
    let help = signature_help(book, at).unwrap();
    assert!(
        help.signatures[0]
            .label
            .starts_with("standard-deduction[year = year, key1]")
    );
}

#[test]
fn public_projections_reject_missing_files_and_invalid_byte_boundaries() {
    let text = "count value(\"🦀\", ";
    let snapshot = snapshot(&[("a.ax", text)]);
    let book = snapshot.book();
    for at in [
        Location {
            file: u32::MAX,
            span: Span::new(0, 0),
        },
        Location {
            file: 0,
            span: Span::new(text.len() + 1, 0),
        },
        Location {
            file: 0,
            span: Span::new(text.find('🦀').unwrap() + 1, 0),
        },
    ] {
        assert!(definition(book, at).is_none());
        assert!(signature_help(book, at).is_none());
    }
    let doc = book.source(0).unwrap().document();
    assert!(argument_expectation(&doc, usize::MAX).is_none());
    assert!(builtin_at(&doc, Span::new(0, text.len() + 1)).is_none());
}

#[test]
fn undated_table_help_has_only_the_actual_named_arguments() {
    let text = "param fee USD\n  retail 5 USD\n  wholesale 2 USD\n  retail domestic 7 USD\n  retail foreign 9 USD\nlaw inspect\n  each month\n  count fee[\"retail\", \"domestic\"] as indexed\n  count fee(\"retail\") as called\n";
    let snapshot = snapshot(&[("a.ax", text)]);
    let book = snapshot.book();
    for (needle, label, argument, known) in [
        ("fee[", "fee[key1] -> USD", 0, "retail, wholesale"),
        (
            "fee[\"retail\", ",
            "fee[key1, key2] -> USD",
            1,
            "domestic, foreign",
        ),
        ("fee(", "fee(key1) -> USD", 0, "retail, wholesale"),
    ] {
        let help = signature_help(book, cursor(book, "a.ax", needle)).unwrap();
        let signature = &help.signatures[help.active_signature];
        assert_eq!(signature.label, label);
        assert_eq!(help.active_parameter, Some(argument));
        assert_eq!(signature.parameters.len(), argument + 1);
        assert_eq!(
            signature.parameters[argument].documentation.as_deref(),
            Some(format!("Named key. Known values: {known}").as_str())
        );
        assert_eq!(
            signature.documentation,
            "Parameter fee. Selects an exact tuple of named keys."
        );
    }
}

#[test]
fn signature_scanning_spills_its_inline_stack_for_deep_calls() {
    let text = format!("count {}", "max(1 USD, ".repeat(24));
    let snapshot = snapshot(&[("a.ax", &text)]);
    let help = signature_help(snapshot.book(), cursor(snapshot.book(), "a.ax", &text)).unwrap();
    assert_eq!(help.active_parameter, Some(1));
    assert!(
        help.signatures[help.active_signature]
            .label
            .starts_with("max(")
    );
}
