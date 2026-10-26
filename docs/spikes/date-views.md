# Shared compiled programs across date views

Date views share one compiled source revision

The isolated candidate is /workspace/axiom-sol-date-views-current, based on exact main d8172125b8c3a6b0a52717b7e4dbca8c2576d3d4. No main files were edited. Source-only patch: /workspace/axiom-date-views.patch, SHA256 ad1c79dabba59d551488e708d0bef3ef269c93b7d4092f1c5c479f6a86661a75. The Cargo/crates/web baseline source pin is 9dff7488da47fa3786cace03c008827722e15191307949fc8ce3e33616c00c24; candidate and clean patch-replay pin are both f2d0d51198a963377a0143055a387bc592b7e73ef1a91925faf6b3ae353f7daf. Per-file hashes and replay assertions are in source-pins.json.

Snapshot now owns an Arc to a private CompiledProgram containing Book and the source revision string. Its date and private OnceLock<CachedExecution> remain on the view. Snapshot::on(Day) returns a new owning value sharing that program and starting an independent cache. Session::set_date changes only the current date view, preserves both source-history stacks, and is a same-date no-op. Source undo/redo uses the current book date: a stored snapshot with that date retains its Arc/cache; a stored snapshot with another date produces a fresh dated view of its existing program. Old immutable readers retain their own source/date/cache.

Ledger::set_date exposes the operation to WASM. Ledger's duplicate date field is removed; a later load uses the session's current date. The browser date handler calls set_date and refresh instead of serializing sources, creating another Ledger, recompiling, and clearing edit history. Only session.rs, crates/web/src/lib.rs, and web/src/main.js change production code. No law, lookup, expression, source identity, financial policy, or generic Control signatures change.

Compatibility: Snapshot::book() loses const because Arc dereference is not const; Snapshot::at() remains const. Existing borrowed read APIs remain available. CompiledProgram is private, so no new public ownership wrapper is required. Standalone compile -> owned Book and evaluate(&Book, Day) remain unchanged and incur no Arc. Snapshot itself does not acquire Clone or Deref. Date changes perform no source revision hashing or string/source cloning.

Measured costs

Before and after kernels were copied to separate frozen roots and built in fresh, distinct native and WASM-library target directories. Instrumented kernel code embeds and returns its source identity plus CARGO_MANIFEST_DIR; the harness asserts the expected identity. Candidate kernel/Cargo manifests equal the final source exactly before instrumentation. Native release enables parallel kernel execution with two warmed Rayon workers; WASM builds without parallel. There are no timing claims. Full logs, source manifests, instrumenter, harness, commands, retained binaries and hashes are in /workspace/axiom-date-views-evidence.

| Measure | Native before -> after | WASM before -> after |
| --- | --- | --- |
| sizeof Snapshot | 2984 -> 1200 B | 1528 -> 608 B |
| sizeof Book / CachedExecution | 1768 / 1176 B, unchanged | 912 / 596 B, unchanged |
| CompiledProgram payload | absent -> 1792 B | absent -> 928 B |
| Ordinary Snapshot allocation count | 169 -> 170 | 169 -> 170 |
| Ordinary Snapshot additional retained heap | +1808 B | +936 B |
| Ordinary Snapshot combined value + heap overhead | +24 B | +16 B |
| Snapshot::on by value | cold compile -> 0 allocation/reallocation/bytes | cold compile -> 0 allocation/reallocation/bytes |
| Eight retained date views, 10k fixture, allocated bytes | 57,746,192 -> 9,600 | 53,265,360 -> 4,864 |
| Eight retained date views, 10k fixture, retained bytes | 26,744,488 -> 9,600 | 25,420,776 -> 4,864 |
| Eight retained date views, program builds | 8 -> 0 | 8 -> 0 |
| Eight Session date requests (seven date changes), allocated bytes | 57,746,320 -> 8,512 | 53,265,424 -> 4,312 |
| Same-date Session setter | cold compile -> 0 allocation/reallocation/bytes | cold compile -> 0 allocation/reallocation/bytes |

Ordinary Snapshot creation adds one Arc allocation and shifts Book+revision from the Snapshot value to its heap object. The whole heap shift is not overhead: combining the smaller value with the retained heap yields the 24/16-byte increase above. The allocator figures count requested bytes, not allocator metadata or RSS. The added Arc retain/release cost is not timed. Each Session date change still allocates one outer Arc<Snapshot> (1216 B native / 616 B WASM); eight requests include one same-date no-op and seven changes. A by-value on() requires none. Retaining many date views shares Book, sources and revision, but retains separate evaluation caches once read; it does not introduce a date-cache map or skip financial evaluation.

The fixture is tested both as a small book and with 10,000 extra postings. Ordinary creation has the same fixed overhead in both. Eight small views allocate 258,960 -> 9,600 B native / 202,320 -> 4,864 B WASM. All eight dated evaluation allocations are exactly unchanged between before/after for each host and fixture. Each of 16 full Run Debug hashes agrees before/after independently on native and WASM (32 matched comparisons). Debug hashes are not claimed to be portable across architectures; direct native and WASM date tests independently assert the same dated financial amounts and warnings.

The baseline adapter models Snapshot::new(existing_sources.to_vec(), date) and rebuilding Session once. It shares the already parsed Source storage and omits the old browser's JSON serialization/deserialization and extra empty-Ledger compile. Thus the measured removed compile work is a conservative core comparison, not a browser end-to-end timing claim. The small/10k allocation comparisons use equivalently warmed source parsing on both sides.

The first WASM probe accidentally selected the executable artifact whose main expected a native argv; it trapped during module startup before running the measurement. That invalid binary, stack, and logs are retained separately under invalid-wasm-bin-artifact and baseline-wasm-failure-full.log. Final WASM measurements use cargo build --lib in a new dedicated target for each kernel, and assert the embedded kernel identity. No failed-run measurements are included.

Validation

145 relevant native tests pass: 127 kernel units, three new date/allocator tests, editing, seven Available cases, six forecast-policy cases, and source-cache lifetime/editing. Strict cargo clippy --offline --workspace --all-targets -- -D warnings, workspace/all-target cargo check, Rust formatting, and selected browser JS formatting pass. A full workspace matrix was deliberately left for root integration.

The native date tests prove shared Book and revision identity, independent date caches, stable old Run values, a dated property changing 200 -> 100, a future warning changing zero -> one without double-counting prior law effects, January/March balances, and source edit/undo/redo across date changes. Same-date setter and same-date undo/redo retain the existing Arc/cache. A separate allocator test binary proves by-value on() allocates zero bytes.

The actual wasm-bindgen Ledger passes 15 direct Node tests, including the new dated-property/future-warning/edit/undo/redo flow, invalid-date transactional behavior, and load using the changed date. Use `node test/wasm.test.js`: this environment's `node --test` invocation reports the file as one test without enumerating its cases, so that count is not used as proof of 15 cases.

The real Chromium/Vite/browser-worker flow passes: import the fixture; change January -> February and retain revision while surfacing the future warning; apply a source edit; change to March and see 780; undo at March and see 800; change to February and redo; change to March and retain 780. Worker instrumentation asserts date changes never initialize another Ledger. Editor source text survives history navigation and page errors remain empty. Command: `node test/browser-date.mjs`. The app uses actual generated WASM. Binding the local test server required an approved sandbox escalation; this did not alter the app.

Fair source cost

The unchanged count.py and v2 Rust AST parser count both exact Cargo/crates/web roots, excluding generated WASM/JS and dependency caches and separating test code. Shipping implementation is 50,389 -> 50,423 physical lines and 49,833 -> 49,867 nonblank: +34/+34. Production delta: session +30, WASM boundary +3, browser handler +1. Including example consumers is 50,814 -> 50,848 physical / 50,258 -> 50,292 nonblank. Native test source grows net145 physical/nonblank (151 new test lines minus six old fixture-construction lines); JS tests grow165 physical/164 nonblank; the domain fixture adds13. Whole source patch: 401 insertions,44 deletions, net357 physical. Unchanged shipping tools outside these captured roots cancel from the delta and are not represented as a smaller whole-repository total. This spike adds source to remove repeated compilation; the whole-rewrite/half-size goal remains incomplete.

Artifacts: source-pins.json, fair-count-final/{reference,rewrite,summary}.json and exact compressed counter inputs, measurement-snapshots.json, measurement-comparison.json, measure-binaries.json, four raw native/WASM result files, all build/test/browser/format logs, toolchain.json, and discarded-run evidence. Original compiled-Book/selection/source-range/flat-rule proof files and patches remain unchanged.

Root integration adds a production mode to the Chromium regression and the `test:date-browser` package command. The composed tree passes 130 kernel unit/date tests plus editing, Available and source-cache checks, all 27 real LSP protocol tests, strict workspace/all-target Clippy, Rust and selected JavaScript formatting, 15 direct Node/WASM tests, and the production Chromium date/history flow. The initial Node run loaded stale bindings because root generated them into a nested directory; that failed run was excluded and the output path corrected before the successful checks. Native run hashes and allocation claims above remain those of the isolated measured candidate.

The [portable proof](../evidence.md#date-views-proof-tar-gz) has SHA-256 `324803f82b25123f127d0ad29a82d7d802d017bdf6593fba7d80a88d6c28906d`.
