# Verification checkpoint

The complete cross-host checkpoint `b258ea1` adds shared date views, state-owned carry matching, borrowed browser serialization, derived runtime leaf provenance, typed noun results/Lens and cached-token expression parsing to the preceding owned-execution, source, financial and LSP work. It was checked on 2026-10-25 with Rust 1.99.1, Node 24.19.0 and system Chromium. Dependencies are locked. Full Claude-branch parity remains incomplete.

The [checkpoint proof](spikes/checkpoint-b258ea1-proof.tar.gz) preserves source, actual release binaries/WASM, raw results, optimized function inventories and the fair inventory; SHA-256 `cc461b99fd6fecc4e1cb42bcd60ef8a4843bdc9d8664ca1f77878f5ff2535c68`. Source hashes were verified again after the matrix. Targets run sequentially with completed executable caches retired to bound disk usage. The preceding [d817212 checkpoint](spikes/checkpoint-d817212-proof.tar.gz), [cross-host checkpoint](spikes/cross-host-6c76f7c-proof.tar.gz) and [native checkpoint](spikes/native-checkpoint-97239fe-proof.tar.gz) retain their own sources and results.

| Check | Executed result |
|---|---|
| Workspace and all targets | 963 runtime tests and nine doctests passed across 105 commands |
| Serial kernel | 834 runtime tests and nine doctests passed across 92 commands |
| Strict workspace/all-target Clippy | Passed |
| Rust and browser formatting | Passed |
| Release native host and SIMD-enabled WASM | Built |
| Actual WASM/Node tests | 22 passed; includes six complete pure/native/WASM import previews and date/history controls |
| Native/WASM comparison | 149 complete typed query tables, 17 varying forecast paths, 4,096 identical paths, four expected loan programs, 12 query-order workflows and two distinct full-width seeds matched |
| Production browser | Worker, draft formatting/editing, preview, zoom, register, recognition, forecast, statement review/apply/undo, typed Lens/source traversal, stale-date rejection and identity conflicts passed |
| Production browser Git | Local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation passed |

The native suite includes real local Git operations and child/embedded LSP transports. Financial controls cover typed obligation places, shared parcel relief, source carriage, direct motion identity, exact exchange returns, claim restoration, unavailable-price quantity retention and genuine transactional faults. The budget integration tests distinguish retained shortfalls from rollback, and independently verify that incremental readers do not count a claim's issuance and posting twice.

The fresh checks corrected browser assertions for the new Available rows and calendar sampling policy. They also exposed a CLI bug: printed forecast errors still returned success. CLI completion now returns `ExitCode`; a future failed Check produces status one with the complete JSON result preserved. Query status comparisons separately include observed-run diagnostics, which need not appear in a query table's diagnostic list. No financial result was changed to satisfy these assertions.

The actual combined WASM contains two evaluator control forms. [Control normalization](spikes/control-normalization.md) retains its matched binary-size comparison, and [borrowed law invocations](spikes/rule-invocation.md) retain their independent financial/allocation and started-cancellation controls. The pinned checkpoint native executable is 12,546,920 bytes; the processed WASM module is 5,275,161 bytes. These artifact sizes are not throughput or runtime-memory measurements.

The unchanged reference-example audit currently has eight clean projects in the rewrite and seven in the reference, with all seven reference-clean projects shared. The rewrite additionally resolves the household ATM unknown; multi-glob headers in the shared-book example now parse correctly. Equal check counts are not output parity. The reference itself rejects several exploratory books. [PARITY.md](PARITY.md) distinguishes these gaps and deliberate corrections.

Following bounded changes have separate proofs: [state-owned settlement reversal](spikes/settlement-state-sharing.md) passes 275 focused tests, 884 exact WASM tables, 52 forecasts and 832 exact native commands; [optional threaded WASM](spikes/threaded-wasm.md) proves actual parallel sampling, complete output equivalence, production serial fallback and worker lifecycle. These results do not replace the full b258ea1 checkpoint above; a new complete composition checkpoint remains pending.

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

The half-size objective remains unmet: `b258ea1` has 51,066 physical / 50,498 nonblank shipping lines versus 71,765 / 65,756 in the reference (71.2% / 76.8%). The syntax-aware source inventory separates inline tests, examples, bundled language programs and browser glue on both sides. Its v2 parser adds coverage for a test-only `if` expression; replaying every previously pinned input leaves the original summary exactly unchanged. The unchanged counting script, both corpora, parser source/binary and regression are in the preceding native checkpoint proof; the new checkpoint retains its exact replay inputs and outputs. Moving source to another crate, generated table or macro does not count as a reduction. These integrations add functionality and source. The linked reports retain their scoped compile, serialization and provenance allocation measurements; no universal throughput improvement is claimed.

Earlier targeted measurements remain under [spikes/](spikes/): source-owned syntax, compact nodes/parts, loan arenas, sparse inference, shared journals, allocation arithmetic, forecast multiplicity and developer ra-jit experiments. Luna's optimized-assembly review found native division and SSE2 paths and checked the separate SIMD WASM build. The later [bounded occurrence hash](spikes/short-occurrence-hash.md) preserves the exact digest while removing unnecessary streaming hash state, verified in paired optimized assembly. Decimal financial arithmetic is not described as SIMD. Those measurements are scoped experiments, not a benchmark of the current complete product.

The [compiled-book API proof](spikes/compiled-book-api.md) records the public immutability guarantee, 578 exact preservation comparisons and its additive source cost. Its isolated test counts and the root integration checks are scoped separately from the full cross-host checkpoint above.

The [combined forecast checkpoint](spikes/forecast-policy.md) records 799 native workspace tests, strict Clippy and formatting. All 233 financial band sets match the isolated policy candidate; four complete results differ only in removed legacy law diagnostics. Those are separately scoped native comparisons; the current composition is verified above. [Causal read frames](spikes/read-frames.md), [captured temporal locals](spikes/temporal-watches.md) and [shared physical totals](spikes/physical-totals.md) retain their separate controls and measured limits.

[Shared date views](spikes/date-views.md), [carry ownership](spikes/carry-state-sharing.md), [borrowed browser results](spikes/borrowed-browser-results.md), [runtime source leaves](spikes/runtime-source-leaves.md), [typed nouns](spikes/typed-noun-results.md) and [cached-token parsing](spikes/borrowed-pratt.md) preserve their independent measurements and API changes. Forecast sampling remains serial in this committed checkpoint; threaded/native sampling prototypes are separate work.
