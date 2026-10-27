#[cfg(frontier_trial_probe)]
#[test]
fn frontier_trial_probe() {
    use std::sync::atomic::Ordering::SeqCst;
    fn counts() -> [usize; 3] {
        [crate::FRONTIER_SAMPLE_VISITS.swap(0, SeqCst),
         crate::FRONTIER_REBUILD_ROWS.swap(0, SeqCst),
         crate::FRONTIER_BRANCHES.swap(0, SeqCst)]
    }
    let start: Day = "2026-12-31".parse().unwrap();
    let next: Day = "2027-01-01".parse().unwrap();
    let until: Day = "2027-01-02".parse().unwrap();
    for n in [128_i64, 512, 2048] {
        let mut source = "base USD\nentity client\naccount checking\n  law inspect\n    on in\n    count value(peak(self.balance, ever), USD) as observed\nlaw annual\n  each year\n  count 5 USD as assessed\n  let closed = tally(assessed)\n  count peak(closed, ever) as closed-observed\n".to_string();
        source.push_str(&"2026-12-30 checking <- client 1 USD\n".repeat(n as usize));
        let book = crate::compile(vec![Source::new("trials.ax", source)]);
        assert!(book.diagnostics.is_empty(), "{:?}", book.diagnostics);
        let revision = book.revision();
        let observed = book.names.get("observed").unwrap();
        let checking = book.names.get("checking").unwrap();
        let client = book.names.get("client").unwrap();
        let event = |quantity| {
            let mut event = Event::at(next, client, Action::Transfer,
                Location::default(), Anchor([190 + quantity as u8; 16]));
            event.to = checking;
            event.quantity = Some(Quantity::new(Money::from(quantity), book.base));
            event
        };
        let mut cold_hashes = None;
        for mode in ["cold", "compatible-closed"] {
            counts();
            let mut setup = [0; 3];
            let mut branch = if mode == "cold" {
                Continuation::capture(Selection::all(&book), start, until, &[][..], true)
            } else {
                let completed = Completed::controlled(&book, start, &revision, axiom_syntax::Never).unwrap();
                setup = counts();
                CachedExecution::prepared(completed)
                    .continuation(&book, &revision, start, until, &[][..], true)
            };
            let rebased = counts();
            assert_eq!(rebased[2], usize::from(mode == "compatible-closed"));
            let prefix = continuation_tests::checked(&book, branch.prefix());
            assert_eq!(branch.prefix().counted(observed, 2026), Some(Money::from(n * (n + 1) / 2)));
            branch.with_events(&[event(1)], |_| ());
            counts();
            let mut raw = Vec::new();
            let mut canonical = Vec::new();
            for i in 0..16 {
                let quantity = [1, 7, 1, 3][i % 4];
                let (raw_hash, checked) = branch.with_events(&[event(quantity)], |run| {
                    assert!(run.diagnostics.is_empty(), "{:?}", run.diagnostics);
                    assert_eq!(run.counted(observed, 2026), Some(Money::from(n * (n + 1) / 2)));
                    assert_eq!(run.counted(observed, 2027), Some(Money::from(n + quantity)));
                    (blake3::hash(format!("{run:?}").as_bytes()).to_hex().to_string(),
                     continuation_tests::checked(&book, run))
                });
                raw.push(raw_hash);
                canonical.push(blake3::hash(serde_json::to_string(&checked).unwrap().as_bytes()).to_hex().to_string());
                assert_eq!(continuation_tests::checked(&book, branch.prefix()), prefix);
            }
            let trials = counts();
            #[cfg(frontier_candidate)]
            assert_eq!(trials, [0, 0, 0], "saved summaries must restore without historical traversal");
            #[cfg(not(frontier_candidate))]
            assert!(trials[0] >= 16 * n as usize, "old scan must traverse the actual prefix");
            if let Some(previous) = &cold_hashes { assert_eq!(previous, &canonical); }
            else { cold_hashes = Some(canonical.clone()); }
            println!("FRONTIER_TRIAL {}", serde_json::json!({"mode":mode,"n":n,"trials":16,
                "setup":setup,"rebase":rebased,"repeated":trials,"raw":raw,"canonical":canonical}));
        }
    }
}
