# Verification checkpoint

The open-claim and lazy forecast integrations were checked on 2026-10-25 with Rust 1.99.1, Node 24.19.0 and system Chromium. Dependencies are locked. These checks validate the stated implementation; they do not establish complete Claude-branch parity.

| Check | Executed result |
|---|---|
| Workspace and all targets | 756 tests passed, no failures |
| Serial kernel | 633 tests passed, no failures |
| Strict workspace/all-target Clippy | Passed |
| Rust and browser formatting | Passed |
| Release native host and SIMD-enabled WASM | Built |
| Actual WASM/Node tests | 21 passed; includes six complete pure/native/WASM import previews |
| Native/WASM comparison | 101 complete typed query tables, 17 varying forecast paths, 4,096 identical paths and four expected loan programs matched |
| Production browser | Worker, draft formatting/editing, preview, zoom, register, recognition, forecast, statement review/apply/undo and identity conflicts passed |
| Production browser Git | Local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation passed |

The native suite includes real local Git operations and child/embedded LSP transports. Financial controls cover typed obligation places, shared parcel relief, source carriage, direct motion identity, exact exchange returns, claim restoration, unavailable-price quantity retention and genuine transactional faults. The budget integration tests distinguish retained shortfalls from rollback, and independently verify that incremental readers do not count a claim's issuance and posting twice.

The unchanged reference-example audit currently has eight clean projects in the rewrite and seven in the reference, with all seven reference-clean projects shared. The rewrite additionally resolves the household ATM unknown; multi-glob headers in the shared-book example now parse correctly. Equal check counts are not output parity. The reference itself rejects several exploratory books. [PARITY.md](PARITY.md) distinguishes these gaps and deliberate corrections.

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
```

`CARGO_TARGET_DIR` selects a custom Cargo output directory; set the two native helper variables accordingly. `CHROMIUM_PATH` selects the installed browser. Browser tests start their own local servers. `AXIOM_TEST_URL` can select an existing application server for the smoke test. Cloud validation required subprocess/socket access outside the filesystem sandbox. The npm install used the populated workspace cache without network access.

## Evidence and limits

[Open claim reads](spikes/open-claims.md) records exact owner allocation, source-code navigation and 23 reference tax comparisons. [Lazy forecast schedules](spikes/lazy-forecast.md) records complete preservation of 1,443 forecast outputs and bounded planner storage. [Borrowed claim terms](spikes/claim-terms.md) records the shared source-derived report projection and removal of singleton binding rows. [Source bindings](spikes/source-bindings.md) records the static/runtime source distinction, direct header-code read and paired allocation proof. [Financial places](spikes/financial-places.md) records the integrated representation, changed assertions, reference controls and source proof. [Temporal budgets](spikes/temporal-budgets.md) records the separately frozen numeric/window proof and its measured costs. [Property bindings](spikes/property-source.md) records the removal of a second property-reference scan, including overwritten-property and residence controls. Their isolated counts and measurements belong to their pinned source versions.

The half-size objective remains unmet: the later combined forecast checkpoint has 45,058 physical / 44,551 nonblank shipping lines versus 71,765 / 65,756 in the reference (62.8% / 67.8%). Use the syntax-aware source inventory, which separates inline tests, examples, bundled language programs and browser glue on both sides. Moving source to another crate, generated table or macro does not count as a reduction. The financial representation adds functionality and source; no whole-program speedup or allocation reduction is claimed for this integration.

Earlier targeted measurements remain under [spikes/](spikes/): source-owned syntax, compact nodes/parts, loan arenas, sparse inference, shared journals, allocation arithmetic, forecast multiplicity and developer ra-jit experiments. Luna's optimized-assembly review found native division and SSE2 paths and checked the separate SIMD WASM build. The later [bounded occurrence hash](spikes/short-occurrence-hash.md) preserves the exact digest while removing unnecessary streaming hash state, verified in paired optimized assembly. Decimal financial arithmetic is not described as SIMD. Those measurements are scoped experiments, not a benchmark of the current complete product.

The later [compiled-book API proof](spikes/compiled-book-api.md) records the public immutability guarantee, 578 exact preservation comparisons and its additive source cost. Its isolated test counts and the root integration checks are scoped separately from the full cross-host checkpoint above.

The later [combined forecast checkpoint](spikes/forecast-policy.md) passes 799 native workspace tests, strict Clippy and formatting. All 233 financial band sets match the isolated policy candidate; four complete results differ only in removed legacy law diagnostics. These native checks do not replace a fresh combined cross-host run. [Causal read frames](spikes/read-frames.md), [captured temporal locals](spikes/temporal-watches.md) and [shared physical totals](spikes/physical-totals.md) retain their separate controls and measured limits.
