use axiom_kernel::{
    pattern::{Capture, Scratch},
    *,
};
fn book(source: &str) -> Book {
    let b = compile(vec![Source::new("patterns.ax", source)]);
    assert!(
        !b.diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:#?}",
        b.diagnostics()
    );
    b
}
fn matched(source: &str, name: &str, memo: &str) -> Option<pattern::Found> {
    let b = book(source);
    let id = b
        .patterns()
        .named(b.names().get_in(Namespace::Pattern, name).unwrap())
        .unwrap();
    Scratch::default().match_at(&b, id, memo, 0)
}
#[test]
fn ordered_choice_commits_and_repeat_is_possessive() {
    assert!(matched("pattern p = (\"a\" / \"ab\") \"c\"\n", "p", "abc").is_none());
    assert!(matched("pattern p = (\"ab\" / \"a\") \"c\"\n", "p", "abc").is_some());
    for repeat in ["?", "*", "+"] {
        assert!(matched(&format!("pattern p = \"a\"{repeat} \"a\"\n"), "p", "a").is_none());
    }
}
#[test]
fn forward_calls_repeat_capture_history_and_literal_weight() {
    let b = book("pattern p = (code:leaf)+ end\npattern leaf = \"X\" digit\n");
    let id = b
        .patterns()
        .named(b.names().get_in(Namespace::Pattern, "p").unwrap())
        .unwrap();
    let mut scratch = Scratch::default();
    let found = scratch.match_at(&b, id, "x1X2x3", 0).unwrap();
    assert_eq!(found.literal, 3);
    assert_eq!(scratch.capture(Capture::Code), Some(4..6));
    assert_eq!(scratch.captures().count(), 3);
    assert!(scratch.match_at(&b, id, "x1z", 0).is_none());
    assert_eq!(scratch.captures().count(), 0);
}
#[test]
fn unicode_classes_anchors_and_empty_progress() {
    let b = book("pattern p = start code:letter+ digit any end\npattern q = (start*)+ \"a\"\n");
    let id = b
        .patterns()
        .named(b.names().get_in(Namespace::Pattern, "p").unwrap())
        .unwrap();
    let mut s = Scratch::default();
    assert_eq!(s.match_at(&b, id, "Éé2🙂", 0).unwrap().end, 9);
    assert_eq!(s.capture(Capture::Code), Some(0..4));
    assert!(s.match_at(&b, id, " Éé2🙂", 1).is_none());
    assert!(s.find(&b, id, "Éé2🙂", 1).is_none());
    assert!(matched("pattern q = (start*)+ \"a\"\n", "q", "a").is_some());
}
#[test]
fn cycles_bad_syntax_missing_calls_and_unsupported_owners_are_diagnostics() {
    for text in [
        "pattern a = b\npattern b = a\n",
        "pattern a = missing\n",
        "pattern a = (\"x\"\n",
        "pattern a \"x\"\n",
        "pattern a =\n",
        "pattern a = \"a\"\npattern b = \"b\"\npattern p = a/b\n",
        "commodity TOKEN\n  known-as \"TOKEN\"\n",
    ] {
        let b = compile(vec![Source::new("bad.ax", text)]);
        assert!(
            b.diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error),
            "{text}"
        );
    }
}
#[test]
fn pattern_namespace_never_captures_generic_names() {
    let b =
        book("pattern lone = \"lone\"\nentity foo\npattern foo = \"f\"\npattern usefoo = foo\n");
    assert!(
        b.names()
            .get("lone")
            .is_none_or(|s| s.namespace() != Namespace::Pattern)
    );
    let foo = b.names().get("foo").unwrap();
    assert_eq!(foo.namespace(), Namespace::Value);
    let p = b.names().get_in(Namespace::Pattern, "foo").unwrap();
    assert_ne!(foo, p);
    assert!(
        b.references()
            .iter()
            .any(|r| r.symbol() == Some(p) && r.kind() == ReferenceKind::Use)
    );
}
#[test]
fn repeated_known_as_and_comma_lists_compile_in_written_order() {
    let b = book("entity merchant\n  known-as \"a\", \"b\"\n  known-as \"c\"\n");
    assert_eq!(b.patterns().owners.len(), 3);
    let mut s = Scratch::default();
    for ((_, id), memo) in b.patterns().owners.iter().zip(["a", "b", "c"]) {
        assert!(s.match_at(&b, *id, memo, 0).is_some());
    }
}
#[test]
fn typed_inline_and_nested_code_filters_share_one_model() {
    let b = book(
        "account checking : bank\ncode invoice-* on checking\n  on bank\n  known-as code:(\"INV-\" digit+)\n",
    );
    let rule = &b.code_rules()[0];
    assert_eq!(rule.patterns(&b).collect::<Vec<_>>(), ["invoice-*"]);
    assert!(matches!(
        rule.on.as_slice(),
        [CodeScope::Place(_), CodeScope::Kind(_)]
    ));
    assert_eq!(rule.known_as.len(), 1);
}
#[test]
fn pattern_rename_changes_only_bound_calls_and_declaration() {
    let snapshot = Snapshot::new(
        vec![Source::new(
            "p.ax",
            "pattern token = \"TOKEN\"\npattern p = token\nentity token\n  known-as token, \"token\"\n",
        )],
        "2026-01-01".parse().unwrap(),
    );
    let edits = snapshot
        .rename(
            Location {
                file: 0,
                span: Span { start: 8, end: 8 },
            },
            "receipt",
        )
        .unwrap();
    let applied = axiom_syntax::apply(
        snapshot.book().sources()[0].text(),
        &edits.iter().map(|e| e.edit.clone()).collect::<Vec<_>>(),
    )
    .unwrap();
    assert!(applied.contains("pattern receipt = \"TOKEN\""));
    assert!(applied.contains("pattern p = receipt"));
    assert!(applied.contains("entity token\n  known-as receipt, \"token\""));
}
#[test]
fn scoped_named_calls_are_forward_bound_and_ambiguous_imports_fail() {
    let b = compile(vec![
        Source::new("book.ax", "use alpha\nuse beta\npattern p = token\n"),
        Source::new("alpha.ax", "system alpha\npattern token = \"A\"\n"),
        Source::new("beta.ax", "system beta\npattern token = \"B\"\n"),
    ]);
    assert!(
        b.diagnostics()
            .iter()
            .any(|d| d.code == Code::AmbiguousName),
        "{:?}",
        b.diagnostics()
    );
    let b = compile(vec![
        Source::new(
            "book.ax",
            "use alpha\nuse beta\npattern token = \"LOCAL\"\npattern p = token\n",
        ),
        Source::new("alpha.ax", "system alpha\npattern token = \"A\"\n"),
        Source::new("beta.ax", "system beta\npattern token = \"B\"\n"),
    ]);
    assert!(
        !b.diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        b.diagnostics()
    );
    let id = b
        .patterns()
        .named(b.names().get_in(Namespace::Pattern, "p").unwrap())
        .unwrap();
    assert!(Scratch::default().match_at(&b, id, "LOCAL", 0).is_some());
}

#[test]
fn grouping_does_not_add_runtime_frames_around_an_already_fenced_inner_choice() {
    let mut source = String::from("pattern p = code:n0\n");
    for i in 0..30 {
        source.push_str(&format!("pattern n{i} = n{}\n", i + 1));
    }
    source.push_str(&format!(
        "pattern n30 = {}code:(\"a\"+ / \"b\"){}\n",
        "(".repeat(30),
        ")".repeat(30)
    ));
    assert!(matched(&source, "p", "a").is_some());
}

#[test]
fn call_depth_validation_is_bounded_and_anonymous_wrappers_do_not_count_as_named_calls() {
    let mut source = String::new();
    for i in 0..31 {
        source.push_str(&format!("pattern p{i} = p{}\n", i + 1));
    }
    source.push_str("pattern p31 = \"X\"\nentity vendor\n  known-as p0\n");
    let _ = book(&source);
    let mut source = String::new();
    for i in 0..10000 {
        source.push_str(&format!("pattern p{i} = p{}\n", i + 1));
    }
    source.push_str("pattern p10000 = \"X\"\n");
    let b = compile(vec![Source::new("deep.ax", source)]);
    assert!(b.diagnostics().iter().any(|d| d.code == Code::Cycle));
}

#[test]
fn code_filter_whitespace_is_lexical_and_malformed_rules_do_not_silently_widen() {
    let b = book("account checking : bank\ncode receipt-* on\tchecking\n");
    assert!(matches!(
        b.code_rules()[0].on.as_slice(),
        [CodeScope::Place(_)]
    ));
    for source in [
        "code\n",
        "code on checking\n",
        "code receipt-*\n  on\n",
        "code receipt-* on , ,\n",
        "code receipt-*\n  mystery 1\n",
    ] {
        let b = compile(vec![Source::new("bad.ax", source)]);
        assert!(
            b.diagnostics()
                .iter()
                .any(|d| d.severity == Severity::Error),
            "{source}"
        );
    }
}

#[test]
fn multiple_code_globs_borrow_one_source_span_with_shared_scopes() {
    for header in [
        "code rent-* shared-* trip-* loan-* on\tchecking\n  on bank\n",
        "code rent-* shared-* trip-* loan-*\n  on checking bank\n",
    ] {
        let b = book(&format!("account checking : bank\n{header}"));
        let rule = &b.code_rules()[0];
        assert_eq!(
            rule.patterns(&b).collect::<Vec<_>>(),
            ["rent-*", "shared-*", "trip-*", "loan-*"]
        );
        assert!(matches!(
            rule.on.as_slice(),
            [CodeScope::Place(_), CodeScope::Kind(_)]
        ));
        let source = b.sources()[rule.location.file as usize].text();
        let mut end = rule.location.span.start as usize;
        for pattern in rule.patterns(&b) {
            let offset = source[end..].find(pattern).unwrap() + end;
            assert_eq!(pattern.as_ptr(), source[offset..].as_ptr());
            end = offset + pattern.len();
        }
    }
}

#[test]
fn code_scope_address_components_follow_the_shared_account_binding_when_renamed() {
    let text = "use std\nentity me : person\nentity acme : org\nkind pension : asset\n  has employer org\naccount me/acme/pension\naccount plan : pension\n  employer acme\ncode receipt-* on acme/plan\n";
    let s = Snapshot::new(
        vec![Source::new("book.ax", text)],
        "2026-01-01".parse().unwrap(),
    );
    assert!(
        !s.book()
            .diagnostics()
            .iter()
            .any(|d| d.severity == Severity::Error),
        "{:?}",
        s.book().diagnostics()
    );
    let start = text.find("acme : org").unwrap() as u32;
    let edits = s
        .rename(
            Location {
                file: 0,
                span: Span { start, end: start },
            },
            "company",
        )
        .unwrap();
    let result =
        axiom_syntax::apply(text, &edits.into_iter().map(|e| e.edit).collect::<Vec<_>>()).unwrap();
    assert!(result.contains("code receipt-* on company/plan"));
}
