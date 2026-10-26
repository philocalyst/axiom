# Verification checkpoint

The complete cross-host checkpoint `1dc1680` adds compiler-authored lexical scopes, typed builtin contracts, parser-authored call targets, arena-ordered checking and contiguous local facts to the preceding financial, source, threading and LSP work. It also restores source context after rejected laws so locals cannot leak into sibling contracts. It was checked on 2026-10-26 with Rust 1.99.1, Node 24.19.0 and Chromium 154.0.8037.57. The optional threaded WASM artifact uses isolated nightly-2026-10-25 and matching rust-src. Dependencies are locked. Full Claude-branch parity remains incomplete.

The [checkpoint proof](spikes/checkpoint-1dc1680-proof.tar.gz) preserves 597 unchanged source inputs, actual native/serial/threaded artifacts, raw results, production bundles and the fair inventory; 27,210,866 bytes, SHA-256 `78fe5429c435e5a35a94cc831585c746a6a73e94ded6acc5a04c21901103920c`. All 912 manifest entries independently verify. Targets run sequentially with completed executable caches retired to bound disk usage. The preceding [370ba87 checkpoint](spikes/checkpoint-370ba87-proof.tar.gz) retains shared semantic contracts and checked source handles. The [45ef505 checkpoint](spikes/checkpoint-45ef505-proof.tar.gz) retains Luna's optimized-code audit; [b258ea1](spikes/checkpoint-b258ea1-proof.tar.gz), [d817212](spikes/checkpoint-d817212-proof.tar.gz) and earlier proofs retain their own sources and results.

| Check | Executed result |
|---|---|
| Workspace and all targets | 1,006 runtime tests and nine doctests passed across 110 commands |
| Serial kernel | 873 runtime tests and nine doctests passed across 97 commands |
| Strict workspace/all-target/all-feature Clippy | Passed |
| Rust and browser formatting | Passed |
| Release native host, stable serial SIMD-WASM and nightly threaded SIMD-WASM | Built and pinned |
| Actual WASM/Node tests | 22 passed; includes six complete pure/native/WASM import previews and date/history controls |
| Native/WASM comparison | 149 complete typed query tables, 17 varying forecast paths, 4,096 identical paths, four expected loan programs, 12 query-order workflows and two distinct full-width seeds matched |
| Production browser | Worker, draft formatting/editing, preview, zoom, register, recognition, forecast, statement review/apply/undo, typed Lens/source traversal, stale-date rejection and identity conflicts passed |
| Threaded browser and standalone embedding | Two/four-worker browser replay matches all 259 captured operations (207 values); direct serial/two-worker Ledger embedding matches the complete native forecast |
| Hosting and idle teardown | `/ledger/` selects five worker targets with isolation and one serial owner without; complete native results match and termination leaves zero targets |
| Production browser Git | Local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation passed |

The native suite includes real local Git operations and child/embedded LSP transports. Financial controls cover typed obligation places, shared parcel relief, source carriage, direct motion identity, exact exchange returns, claim restoration, unavailable-price quantity retention and genuine transactional faults. The budget integration tests distinguish retained shortfalls from rollback, and independently verify that incremental readers do not count a claim's issuance and posting twice.

The fresh checks corrected browser assertions for the new Available rows and calendar sampling policy. They also exposed a CLI bug: printed forecast errors still returned success. CLI completion now returns `ExitCode`; a future failed Check produces status one with the complete JSON result preserved. Query status comparisons separately include observed-run diagnostics, which need not appear in a query table's diagnostic list. No financial result was changed to satisfy these assertions.

The actual combined WASM contains two evaluator control forms. [Control normalization](spikes/control-normalization.md) retains its matched binary-size comparison, and [borrowed law invocations](spikes/rule-invocation.md) retain their independent financial/allocation and started-cancellation controls. The pinned native executable is 12,617,152 bytes; processed serial/threaded WASM modules are 5,297,134 / 5,471,598 bytes. The larger threaded module includes different compiler/standard-library/features. Luna's preceding `45ef505` audit confirms forwarding evaluator wrappers disappear while each Invocation still materializes a 40-byte ProgramView descriptor and resolves its source range. Luna's current audit also verifies stored call tags, index-based semantic traversal and guarded local-fact sorting in the actual artifacts. Descriptor scans remain in the standalone optimized arity helper; the inspected evaluator bodies do not directly call that symbol, so its size does not establish a per-call cost. These artifact sizes are not throughput or runtime-memory measurements.

The unchanged reference-example audit currently has eight clean projects in the rewrite and seven in the reference, with all seven reference-clean projects shared. The rewrite additionally resolves the household ATM unknown; multi-glob headers in the shared-book example now parse correctly. Equal check counts are not output parity. The reference itself rejects several exploratory books. [PARITY.md](PARITY.md) distinguishes these gaps and deliberate corrections.

Independent [settlement](spikes/settlement-state-sharing.md), [threaded WASM](spikes/threaded-wasm.md), [property atom](spikes/property-atoms.md) and [expression arena](spikes/expression-arena.md) proofs preserve their own acceptance and allocation boundaries. The full composition above uses the final Box-error layout; the original arena allocator comparison remains tied to its earlier frozen String-error source. Active threaded teardown latency of 3.43 seconds belongs to the separate Chromium spike; this checkpoint repeats idle teardown. No reliable speedup or universal memory reduction is claimed.

## Reproduce

```sh
scripts/check.sh
cargo build --release -p axiom --locked
cargo build --release -p axiom --example preview --locked
scripts/build-web.sh
AXIOM_NATIVE_BIN="$PWD/target/release/axiom" \
AXIOM_PURE_IMPORT_BIN="$PWD/target/release/examples/preview" npm --prefix web test
npm --prefix web run test:parity
npm --prefix web run test:browser -- --production
npm --prefix web run test:git-browser -- --production
npm --prefix web run test:date-browser -- --production
npm --prefix web run test:lens-browser
```

`CARGO_TARGET_DIR` selects a custom Cargo output directory; set the two native helper variables accordingly. `CHROMIUM_PATH` selects the installed browser. Browser tests start their own local servers. `AXIOM_TEST_URL` can select an existing application server for the smoke test. Cloud validation required subprocess/socket access outside the filesystem sandbox. The npm install used the populated workspace cache without network access.

## Evidence and limits

[Open claim reads](spikes/open-claims.md) records exact owner allocation, source-code navigation and 23 reference tax comparisons. [Lazy forecast schedules](spikes/lazy-forecast.md) records complete preservation of 1,443 forecast outputs and bounded planner storage. [Borrowed claim terms](spikes/claim-terms.md) records the shared source-derived report projection and removal of singleton binding rows. [Source bindings](spikes/source-bindings.md) records the static/runtime source distinction, direct header-code read and paired allocation proof. [Financial places](spikes/financial-places.md) records the integrated representation, changed assertions, reference controls and source proof. [Temporal budgets](spikes/temporal-budgets.md) records the separately frozen numeric/window proof and its measured costs. [Property bindings](spikes/property-source.md) records the removal of a second property-reference scan, including overwritten-property and residence controls. Their isolated counts and measurements belong to their pinned source versions.

The half-size objective remains unmet: `1dc1680` has 52,311 physical / 51,729 nonblank shipping lines versus 71,765 / 65,756 in the reference (72.9% / 78.7%). The syntax-aware source inventory separates inline tests, examples, bundled language programs and browser glue on both sides. Its v2 parser adds coverage for a test-only `if` expression; replaying every previously pinned input leaves the original summary exactly unchanged. The unchanged counting script, both corpora, parser source/binary and regression are in the preceding native checkpoint proof; the new checkpoint streams the complete authored git archive through the same counter and preserves exact inputs and outputs. Generated `web/public/pkg-threads` adapter output is preserved separately from authored source. Moving source to another crate, generated table or macro does not count as a reduction. These integrations add functionality and source. The linked reports retain their scoped compile, serialization and provenance allocation measurements; no universal throughput improvement is claimed.

Earlier targeted measurements remain under [spikes/](spikes/): source-owned syntax, compact nodes/parts, loan arenas, sparse inference, shared journals, allocation arithmetic, forecast multiplicity and developer ra-jit experiments. Luna's optimized-assembly review found native division and SSE2 paths and checked the separate SIMD WASM build. The later [bounded occurrence hash](spikes/short-occurrence-hash.md) preserves the exact digest while removing unnecessary streaming hash state, verified in paired optimized assembly. Decimal financial arithmetic is not described as SIMD. Those measurements are scoped experiments, not a benchmark of the current complete product.

The [compiled-book API proof](spikes/compiled-book-api.md) records the public immutability guarantee, 578 exact preservation comparisons and its additive source cost. Its isolated test counts and the root integration checks are scoped separately from the full cross-host checkpoint above.

The [combined forecast checkpoint](spikes/forecast-policy.md) records 799 native workspace tests, strict Clippy and formatting. All 233 financial band sets match the isolated policy candidate; four complete results differ only in removed legacy law diagnostics. Those are separately scoped native comparisons; the current composition is verified above. [Causal read frames](spikes/read-frames.md), [captured temporal locals](spikes/temporal-watches.md) and [shared physical totals](spikes/physical-totals.md) retain their separate controls and measured limits.

[Shared date views](spikes/date-views.md), [carry ownership](spikes/carry-state-sharing.md), [borrowed browser results](spikes/borrowed-browser-results.md), [runtime source leaves](spikes/runtime-source-leaves.md), [typed nouns](spikes/typed-noun-results.md) and [cached-token parsing](spikes/borrowed-pratt.md) preserve their independent measurements and API changes. Native hosts now parallelize sufficiently large independent sampling batches; ordinary browser builds remain serial and the optional threaded build initializes its pool before constructing Ledger. The financial continuation remains sequential. [Shared semantic contracts](spikes/semantic-contracts.md) and [checked source handles](spikes/source-handles.md) are integrated. Typed call metadata and borrowed lexical completion are included in this checkpoint. Full contextual checking remains incomplete. Runtime-selected overload roles and household-member projection are independently audited follow-up fixes; their results are not included here.

The first composed matrix found a compatibility assertion requiring a runtime law error for a generic amount/concrete-currency comparison. It now requires the compiler's earlier `WrongKind` error, and independently verifies that explicit conversion of both generic operands preserves the valid warning and holding. Successful unchanged-source commands before that assertion were retained; the failed and remaining commands were rerun. Initial browser invocations using the previous default dist and a Node invocation missing its default-path helper are labeled and excluded; fresh production reruns use the pinned modules and explicit helper paths.

[Borrowed lexical scopes](spikes/lexical-scopes.md), [typed builtin contracts](spikes/builtin-contracts.md), [parser-authored call targets](spikes/call-targets.md), [arena-ordered analysis](spikes/arena-ordered-analysis.md) and [contiguous local facts](spikes/local-facts.md) retain their isolated semantic, callback, cancellation, layout and allocation evidence. The complete composition is covered by the matrix above. Scope rows add retained metadata; vector growth adds reallocations on some workloads. These changes do not establish a whole-product memory or speed improvement.
