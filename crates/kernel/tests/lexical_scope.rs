use axiom_kernel::{expr::NameRole, *};
#[global_allocator]
static GLOBAL: &stats_alloc::StatsAlloc<std::alloc::System> = &stats_alloc::INSTRUMENTED_SYSTEM;
fn at(text: &str, needle: &str) -> Location {
    let start = text.find(needle).unwrap() as u32;
    Location {
        file: 0,
        span: Span { start, end: start },
    }
}
fn local(book: &Book, text: &str, needle: &str, name: &str) -> Option<Binding> {
    book.scope_at(at(text, needle))?
        .lookup(name, NameRole::Expression)
        .map(|b| b.binding)
}
#[test]
fn scopes_preserve_order_identity_rejected_prefixes_and_zero_allocation_reads() {
    let text = "base USD\naccount checking : bank\n  law inspect\n    on in\n    let x = 1 USD\n    let x = x + 1 USD\n    let bank = 2 USD\n    count x as observed\n  law sibling\n    on in\n    count 1 USD as other\n2026-01-01 checking <- client 10 USD\n";
    let book = compile(vec![Source::new("book.ax", text)]);
    let first = local(&book, text, "x + 1", "x").unwrap();
    let second = local(&book, text, "x as observed", "x").unwrap();
    assert_ne!(first, second);
    assert_eq!(
        book.reference_at(0, at(text, "x + 1").span.start)
            .unwrap()
            .binding(),
        Some(first)
    );
    assert_eq!(
        book.reference_at(0, at(text, "x as observed").span.start)
            .unwrap()
            .binding(),
        Some(second)
    );
    assert!(
        local(&book, text, "1 USD\n", "x").is_none(),
        "not visible in its own initializer"
    );
    assert!(
        local(&book, text, "count 1 USD", "x").is_none(),
        "no sibling capture"
    );
    let scope = book.scope_at(at(text, "x as observed")).unwrap();
    assert_eq!(scope.declarations().filter(|b| b.name == "x").count(), 2);
    assert!(scope.lookup("bank", NameRole::Expression).is_some());
    assert!(scope.lookup("bank", NameRole::System).is_none());
    assert!(scope.lookup("bank", NameRole::Parameter).is_none());
    assert!(
        scope.lookup("bank", NameRole::Kind).is_none(),
        "known Kind has no lexical winner"
    );
    let incomplete = text.replace("count x as observed", "count x");
    let partial = compile(vec![Source::new("book.ax", incomplete.as_str())]);
    assert!(local(&partial, &incomplete, "count x", "x").is_some());
    let rejected = "base USD\naccount checking\n  law rejected\n    on flow\n    let saved = 2 USD\n    derive checking -> vendor 1 USD\n    count saved as observed\n";
    let invalid = compile(vec![Source::new("book.ax", rejected)]);
    assert!(invalid.rules().is_empty());
    assert!(local(&invalid, rejected, "count saved", "saved").is_some());
    let shared = "base USD\naccount checking\n  law inspect\n    on out\n    let water = 2 USD\n    count water as local-observed\nentity vendor\npurpose auditfee : spending\ncontract auditplan with vendor\n  (water) monthly on 1 from checking\n  input water USD\n  + 12% of water #auditfee\n  from 2026-01-01\nopening 2026-01-01\n  checking 10000 USD\n2026-01-01 auditplan\n  -> water = 155 USD\n";
    let snapshot = Snapshot::new(
        vec![Source::new("book.ax", shared)],
        "2026-01-31".parse().unwrap(),
    );
    let law = local(snapshot.book(), shared, "count water", "water").unwrap();
    let input = local(snapshot.book(), shared, "(water)", "water").unwrap();
    assert!(matches!(law, Binding::Local(_)));
    assert!(matches!(input, Binding::Input(_)));
    assert_eq!(
        local(snapshot.book(), shared, "-> water", "water"),
        Some(input)
    );
    let line = snapshot.book().names().get("local-observed").unwrap();
    assert_eq!(snapshot.run().counted(line, 2026), Some(Money::from(4)));
    let nested = shared.replace("  input water USD\n", "  input water USD\n  law private\n    on flow\n    let inside = 1 USD\n    count inside as nested\n");
    let nested_book = compile(vec![Source::new("book.ax", nested.as_str())]);
    assert!(local(&nested_book, &nested, "count inside", "water").is_none());
    assert!(local(&nested_book, &nested, "count inside", "inside").is_some());
    let malformed = shared.replace("(water) monthly on 1 from checking", "(wa");
    let malformed_book = compile(vec![Source::new("book.ax", malformed.as_str())]);
    assert!(matches!(
        local(&malformed_book, &malformed, "(wa", "water"),
        Some(Binding::Input(_))
    ));
    // Query construction, shadow filtering, lookup and iteration all borrow warmed source indexes.
    let point = at(text, "x as observed");
    let region = stats_alloc::Region::new(GLOBAL);
    for _ in 0..1000 {
        let view = book.scope_at(point).unwrap();
        assert_eq!(view.declarations().count(), 3);
        assert_eq!(
            view.lookup("x", NameRole::Expression).unwrap().binding,
            second
        );
    }
    let measured = region.change();
    assert_eq!(measured.allocations, 0);
    assert_eq!(measured.reallocations, 0);
}
