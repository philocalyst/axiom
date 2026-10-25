use axiom_kernel::{Day, Session, Snapshot, Source};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::{alloc::System, hint::black_box};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

#[test]
fn cold_worker_clones_share_syntax_and_edits_preserve_old_snapshots() {
    let at: Day = "2026-01-31".parse().unwrap();
    let server = vec![
        Source::new(
            "a.ax",
            "account checking : bank\nopening 2026-01-01\n  checking 100 USD\n",
        ),
        Source::new("b.ax", "account savings : bank\n"),
    ];
    // The server captures a cold clone before the worker initializes any parse.
    let worker = Snapshot::new(server.clone(), at);
    let original = &worker.book().sources()[0];
    assert_eq!(
        server[0].document().lexemes.as_ptr(),
        original.document().lexemes.as_ptr()
    );
    let next = worker.preview("b.ax", "account reserve : bank\n");
    assert_eq!(
        original.document().lexemes.as_ptr(),
        next.book().sources()[0].document().lexemes.as_ptr()
    );
    assert_ne!(
        worker.book().sources()[1].document().lexemes.as_ptr(),
        next.book().sources()[1].document().lexemes.as_ptr()
    );
    assert!(worker.book().sources()[1].text().contains("savings"));
    assert!(next.book().sources()[1].text().contains("reserve"));
    let mut session = Session::new(server.clone(), at);
    let old = session.snapshot();
    session.reload(
        server
            .iter()
            .map(|source| Source::new(source.path(), source.text()))
            .collect(),
    );
    let reloaded = session.snapshot();
    assert_eq!(
        old.book().sources()[0].document().lexemes.as_ptr(),
        reloaded.book().sources()[0].document().lexemes.as_ptr()
    );
    // A mutable returned view owns any arrays it edits; it cannot corrupt the cache.
    let mut view = server[0].document();
    view.lexemes.to_mut()[0].kind = axiom_syntax::Kind::String;
    view.nodes.to_mut()[0].indent = 999;
    view.issues.to_mut().push(axiom_syntax::Issue {
        span: axiom_syntax::Span::default(),
        message: "caller-only issue".into(),
    });
    view.source = "caller-only text";
    let canonical = server[0].document();
    assert_eq!(canonical.words(0).at(0).text, "account");
    assert_eq!(canonical.words(0).at(0).kind, axiom_syntax::Kind::Word);
    assert_eq!(canonical.nodes[0].indent, 0);
    assert!(canonical.issues.is_empty());
    assert!(server[0].text().starts_with("account"));
    // Native concurrent readers also share a cold Source's single initialization.
    let concurrent = Source::new("threads.ax", "account cash : bank\n".repeat(1000));
    let barrier = std::sync::Barrier::new(8);
    std::thread::scope(|scope| {
        let readers: Vec<_> = (0..8)
            .map(|_| {
                let source = concurrent.clone();
                let barrier = &barrier;
                scope.spawn(move || {
                    barrier.wait();
                    source.document().lexemes.as_ptr() as usize
                })
            })
            .collect();
        let arrays: Vec<_> = readers
            .into_iter()
            .map(|reader| reader.join().unwrap())
            .collect();
        assert!(arrays.windows(2).all(|pair| pair[0] == pair[1]));
    });
    let region = Region::new(GLOBAL);
    for _ in 0..1000 {
        let doc = server[0].document();
        black_box(doc.words(0).at(0));
        black_box(server[0].clone());
    }
    let stats = region.change();
    assert_eq!(stats.allocations, 0);
    assert_eq!(stats.reallocations, 0);
    assert_eq!(stats.bytes_allocated, 0);
}
