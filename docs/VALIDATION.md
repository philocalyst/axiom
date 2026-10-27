# Verification checkpoint

The checkpoint uses source `afb4d62`. Project-law routing now borrows the queue's sorted endpoint slice instead of repeatedly scanning all pending tasks. It includes source-owned forecast goals, canonical member dimensions, atomic all-draft edits, one continuous date axis and preserved drafts after cancellation, following native Jiff dates and transaction links. Full Claude-branch parity, the half-size objective and complete demo interactions remain unfinished.

The [text evidence](evidence/borrowed-routing/checks.json) records source boundaries, exact artifact hashes, executed counts and the unchanged fair source counter. Logs and browser results sit beside it. The [routing report](spikes/borrowed-law-routing.md), [Jiff report](spikes/jiff-calendar.md) and [transaction-link report](spikes/against.md) explain current changes and deliberate reference differences. Earlier evidence retains its original executable/source boundary. Historical binary proof bundles remain recoverable through the [evidence index](evidence.md).

| Check | Executed result |
|---|---|
| Full native workspace and targets | 1,337 tests and nine doctests passed across 147 commands |
| Full serial kernel | 1,186 tests and nine doctests passed across 134 commands |
| Allocation contract (included in the suites) | One test passed in each configuration: cloning/seeking/consuming 3,652,059 daily dates and 9,999 annual dates allocated, reallocated and deallocated zero times |
| Strict workspace/all-target/all-feature Clippy | Passed |
| Rust/browser formatting | Passed |
| Release native, serial SIMD-WASM, threaded SIMD-WASM | Fresh artifacts built and pinned |
| Actual Node/WASM tests | All 42 tests passed; the npm script explicitly runs them in one process |
| Native/WASM comparison | 940 complete typed tables, 17 varying paths, 4,096 identical paths, four loan programs, 45 query-order workflows and two full-width seeds match |
| Real threaded replay | All 1,346 operations and 1,144 returned values replay exactly with both two- and four-worker pools |
| Direct embedding | Serial/two-worker results match native, including a seed above JavaScript's exact integer range |
| Production hosting | Both `/` and `/ledger/` pass: five worker targets with isolation, one without, and zero after idle termination |
| Browser production | Atomic multi-file Apply/Undo, newer text during Apply, source admission, unmet financial requirements, Goal add/inspect/archive, cancellation preserving drafts, actual date-axis pixel positions, definitions/signatures, imports, zoom, dates and Lens pass |
| Real browser Git | Development/production local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation pass |
| WASM exports | Serial/threaded lists retain the same 37/48 names |
| Evidence recovery | Four disposable-repository tests pass; the preceding independent audit verified all 145 historical archive blobs |

The [keyed-table/editor report](spikes/keyed-parameters-editor.md) records actual-reference table controls, shared cursor semantics and their source/storage costs. Ordinary nested-call expectation scanning allocates zero times across 2,000 measured requests in both configurations; a separate test exercises deeper stack spill.

The full matrix covers the composed routing/Goal/member source. All release binaries and WASM modules were rebuilt, followed by all 42 Node tests, full development/production browser flows, worker replay and both production bases. Date/Lens and both Git modes also pass on this release. Routing's isolated probe compares 128 complete raw financial/source results and 2,176 complete tables against the immediately preceding Rust source. Independent old-router controls compare complete task frames and execution order. The earlier member probe compares 128 cases and 2,176 tables against immutable `8f47bb0`; fourteen Goal controls remove only the new Goal field before comparing forecasts. These are finite controls, not universal admission equivalence: incompatible proven member arithmetic intentionally fails earlier static checking.

Three paired compile/evaluate measurements of 1,000 typed member reads have identical allocation/reallocation/deallocation counts and bytes. Public financial layouts and Book size are unchanged. Goals own result labels and allocate sample hit storage; no whole-forecast zero-allocation claim is made. Signed thresholds, terminal decline after crossing, off-grid deadlines, inactive records and cancellation have direct controls. Complete explicit-plan contracts match equivalent authored events without treating a bare budget as consumption. Actual sampled Goal comparisons include 24 and 4,096 lanes, preserving denominators and distinguishing committed Worth from sampled Liquid.

Independent date contracts enumerate all 3,652,059 supported dates against Time and 432,000 financial durations. An unchanged reference layout algorithm with an explicit Day-constructor adapter matches 131,280 layout cases. Four thousand successful compiled date reads allocate zero times. Nine complete pure/native/WASM import cases match every normalized field, including 10,000 records and the percent, YY/M/D and ordinal formats. These are not a replay of the original Rust assertions.

The financial suites include local Git and child/embedded LSP transports, transactional faults, physical acquisition and depreciation, returns, unknown amounts, claim restoration, ownership, temporal budgets and continuation reuse. Typed lot rows are compared through native/WASM and real worker replay. Production DOM checks cover duration formatting, dated values/gains, unavailable prices, codes and filtering. The combined numerical fixture checks live basis 105.90 USD, realized gain 44.10 USD, cash 1,209 USD and covered recognition 51 USD independently in real WASM. Calendar controls compare actual reference dates and financial values; existing loan forecast policy differences remain explicit.

The native executable is 13,391,224 bytes; processed serial/threaded modules are 5,993,760 / 6,165,771 bytes. Binary sizes are not runtime memory or throughput measurements. Monetary arithmetic remains exact and scalar; SIMD serves statistical summaries, and independent sampling uses Rayon. The causal financial fold remains ordered. The [previous shipping assembly audit](evidence/goal-members/assembly-report.md) covers the preceding Goal/member ELF, including packed-double SSE2 and inlined Goal observation; it retains that exact boundary. Earlier Jiff assembly and driver timings also retain their original boundaries.

The actual current and previous Cargo-built CLIs were measured with one CPU, one Rayon thread, one warmup and six alternating pairs per fixture. At 8,000 project laws over 64 receipts, whole-process median time falls from 5.4421 to 0.30752 seconds (17.70×); 1,000 and 4,000 laws improve 2.52× and 7.34×. Complete Tax JSON bytes match across all 84 processes. Scoped-law controls stay within 1.001–1.050×. The separate matched core driver improves 21.03× in the fold and 5.10× overall at 8,000 laws; it formats a different output and is not the CLI measurement. Three plain/scoped/global evaluation allocation pairs and measured public layouts are identical. Root independently reran the complete raw 128-case preservation, allocation and layout drivers against its final compiled kernel and the frozen preceding results; every output matches. Small ordinary driver controls include noise and minor regressions; no universal speedup or whole-program zero-allocation claim follows.

Luna inspected the [actual current and preceding shipping assembly](evidence/borrowed-routing/assembly-report.md). The old 200-byte-stride task scan is absent from `queue_binding`; cross-endpoint checks call binary search. Sorting and suffix compaction remain. The reusable vector retains its conditional capacity-growth edge. The executable grows by 2,864 bytes, with no added financial fields or retained index.

## Reproduce

```sh
scripts/check.sh
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --release -p axiom -p axiom-input --bin axiom --example preview --locked
AXIOM_WEB_THREADS=1 scripts/build-web.sh
export AXIOM_NATIVE_BIN="$PWD/target/release/axiom"
export AXIOM_PURE_IMPORT_BIN="$PWD/target/release/examples/preview"
npm --prefix web test
npm --prefix web run test:parity
npm --prefix web run test:threads
VITE_AXIOM_THREADS=1 npm --prefix web run build
VITE_AXIOM_THREADS=1 npm --prefix web run test:browser -- --production
VITE_AXIOM_THREADS=1 npm --prefix web run test:date-browser -- --production
npm --prefix web run test:lens-browser
npm --prefix web run test:git-browser
npm --prefix web run test:git-browser -- --production
```

`CARGO_TARGET_DIR` and the helper variables select custom artifact paths. `CHROMIUM_PATH` selects Chromium. Browser checks start loopback servers; the portable threaded runner builds both production bases in temporary directories, compares fresh native results, refuses remote imports and removes its captures/builds afterwards. Local browser/socket checks required subprocess access outside the filesystem sandbox. Dependencies came from the populated locked cache. Tools were Rust 1.99.1, Node 24.19.0 and Chromium 154.0.8037.57; threaded WASM used isolated nightly-2026-10-25 with matching rust-src. [Threaded hosting instructions](THREADED-WASM.md) explain isolation, worker assets and fallback.

## Evidence and limits

The fair committed-source inventory at `afb4d62` counts 56,750 physical / 56,091 nonblank shipping lines versus 71,765 / 65,756 reference lines: **79.1% / 85.3%**. It separates tests, example consumers, bundled language programs and browser glue on both sides. Routing adds 14 shipping lines while removing quadratic work. Deleted binary caches and historical proof archives do not count as code reductions. Subsequent documentation adds no shipping implementation. The half-size goal remains unmet. A structural audit established no safe large deletion from rename’s graph validator: raw equality would discard necessary identity and preservation checks.

The unchanged source-counter v3 replays the pinned reference inventory. [The summary](evidence/borrowed-routing/source-size-summary.json) records the measured totals; generated WASM/adapters are separate. [Artifact hashes and modes](evidence/borrowed-routing/complete-release-pins.json), source pins, logs and a checksum manifest remain bounded text evidence. Native, raw/processed WASM, adapters and production assets are frozen separately: 23 files total 56,548,071 bytes. Previous immutable artifacts remain intact; equal files may share immutable hard links. The earlier [ownership checkpoint](evidence.md#checkpoint-ownership-core-proof-tar-gz) retains its independent boundaries.

The bounded original-source bridge extracts 130 statically resolvable Rust test books using syn. All 119 reference-clean inputs retain the same complete check tables and warnings as `8f47bb0` through this checkpoint. In the earlier 952-invocation report comparison, 101 agree on every compared common financial projection. Eighteen retain differences in debt display polarity, payable-lot inclusion, third-party scope and pre-close report timing. This does not replay the original Rust assertions or establish complete report parity. The [Lots enrichment](lot-results.md) matches the compared Value, Unrealized, Held and Term fields across 34 reference parcel rows. Native signed payable inclusion, post-close readings and wash-tacked holding terms retain their documented policies; complete report parity is not claimed.

[PARITY](PARITY.md) distinguishes working reference features, shared omissions and deliberate corrections. Allocation and assembly observations apply only to their inspected operations; there is no universal zero-allocation or speed claim. Idle worker teardown was repeated; active teardown latency remains in its earlier separate browser experiment.
