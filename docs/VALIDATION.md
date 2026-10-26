# Verification checkpoint

The complete cross-host checkpoint uses production source `f0d2916` and final test source `c07614c`. It composes runtime-selected overload roles, dated household members, shared physical totals, const builtin bounds, borrowed typed callees, nominal purpose roots, capital recognition, historical overdue claims and exact raw split counts with wide arithmetic and final component quantization. Full Claude-branch parity remains incomplete.

The [checkpoint proof](spikes/checkpoint-tagged-quantized-core-proof.tar.gz) preserves 663 source inputs, actual native/serial/threaded artifacts, raw results, production bundles and the fair inventory: 31,924,200 bytes, SHA-256 `6b33b99b49390b4117ca3066d3c088b19623afeface6cfc5a315937eba249670`. All 1,026 manifest entries independently verify. The original source snapshot remains unchanged; a separate overlay preserves the final JS assertion. The preceding [1dc1680 checkpoint](spikes/checkpoint-1dc1680-proof.tar.gz) retains its own sources and results.

| Check | Executed result |
|---|---|
| Native workspace and all targets | 1,113 runtime tests and nine doctests passed across 121 commands |
| Serial kernel | 979 runtime tests and nine doctests passed across 108 commands |
| Strict workspace/all-target/all-feature Clippy | Passed on the same final Rust sources |
| Rust/browser formatting and shell syntax | Passed |
| Release native host, serial SIMD-WASM and threaded SIMD-WASM | Fresh builds preserved and pinned |
| Actual WASM/Node tests | All 22 individual tests passed; the standard npm script also passed all three test files |
| Native/WASM comparison | 293 complete typed query tables, 17 varying forecast paths, 4,096 identical paths, four expected loan programs, 21 query-order workflows and two full-width seeds matched |
| Production browser | Editing, imports, undo, zoom, recognition, forecast, date retention and typed Lens/stale-response controls passed |
| Threaded replay and standalone embedding | Two/four-worker replay matches 484 operations and 390 values; direct serial/two-worker embedding matches the complete native forecast |
| Hosting and idle teardown | `/ledger/` uses five worker targets with isolation and one serial owner without; both match native results and termination leaves zero targets |
| Production browser Git | Local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation passed |
| Production WASM exports | Serial and threaded export lists exactly match the preceding complete checkpoint |

The original Node claim assertion expected no diagnostics. The final assertion checks the canonical overdue warning and its first-clause source span. That is the only change between `f0d2916` and `c07614c`; Rust sources and browser production sources are identical, so the native matrix remains applicable. Initial failed assertions and commands run from the wrong working directory are retained alongside their successful corrected invocations.

The native suite includes actual local Git operations and child/embedded LSP transports. Financial controls cover obligation places, shared parcel relief, exact exchange returns, claim restoration, missing prices, transactional faults, temporal budgets and continuation rollback. New split controls include full-width authored counts, midpoint-even quantization, cancellation before narrowing, unsupported disappearing components and dated claim history. Scoped [numeric](spikes/bounded-decimal.md), [split](spikes/stock-splits.md), [callee](spikes/callee-dispatch.md) and [capital](spikes/capital-recognition.md) proofs retain their independent allocation, assembly and reference boundaries.

The native executable is 12,684,984 bytes; processed serial/threaded WASM modules are 5,340,482 / 5,521,957 bytes. These sizes are not throughput or runtime-memory measurements. Threaded WASM uses different compiler/standard-library/features. Decimal monetary arithmetic is exact; SIMD is used for statistical summaries. Independent native sampling batches use Rayon, while the financial continuation remains sequential.

## Reproduce

```sh
scripts/check.sh
cargo build --release -p axiom --locked
cargo build --release -p axiom --example preview --locked
scripts/build-web.sh
AXIOM_NATIVE_BIN="$PWD/target/release/axiom" AXIOM_PURE_IMPORT_BIN="$PWD/target/release/examples/preview" npm --prefix web test
npm --prefix web run test:parity
npm --prefix web run test:browser -- --production
npm --prefix web run test:git-browser -- --production
npm --prefix web run test:date-browser -- --production
npm --prefix web run test:lens-browser -- --production
```

`CARGO_TARGET_DIR` selects a custom output directory; set native helper paths accordingly. `CHROMIUM_PATH` selects the browser. Browser tests start local servers. The capsule preserves exact sequential Cargo commands, source pins, cross-host capture/replay adapters, threaded build logs and hosting checks. Local browser/socket checks required subprocess access outside the filesystem sandbox. Locked dependencies used the populated workspace cache. Tools were Rust 1.99.1, Node 24.19.0 and Chromium 154.0.8037.57; threaded WASM used isolated nightly-2026-10-25 with matching rust-src.

## Evidence and limits

The half-size objective remains unmet: 52,914 physical / 52,325 nonblank shipping lines versus 71,765 / 65,756 reference lines (73.7% / 79.6%). The inventory separates inline tests, example consumers, bundled language programs and browser glue on both sides. It counts the complete authored git archive; generated browser adapter packages are preserved separately. Moving source to another crate, table or macro does not count as a reduction.

Source-counter v3 fixes a Unicode bug in v2: character columns were interpreted as UTF-8 byte offsets, leaving a closing brace after an inline test containing `é`. V3 uses byte ranges and accounts for stripped BOM/shebang prefixes. Three regression tests cover Unicode/emoji, adjacent live code, CRLF, conditional expressions and prefixes. The original counterexample, v2/v3 sources and binaries, regression executable and four prior exact corpus inputs are retained. Replaying all four inputs gives identical prior summaries; frozen older proofs are unchanged.

[PARITY.md](PARITY.md) distinguishes working reference behavior from shared omissions and deliberate corrections. Separate actual-reference audits exposed compound-payment recipient context, returns of derived effects, nonfinancial measure observations, shorthand derivations, some source openings, forward inherited precision and calendar syntax gaps. Follow-up changes are outside this checkpoint. The integrated [native-unit observation correction](spikes/measure-projection.md) has its own 216 focused tests, strict Clippy/format/WASM checks and actual-reference evidence; its source is not included in the complete cross-host matrix above.

The integrated [derived-return correction](spikes/derived-returns.md) has a separate 255 native / 225 serial focused matrix, strict Clippy/format/WASM checks and actual-reference evidence. It is also outside the earlier complete cross-host source pins.

The integrated [property-store and precision correction](spikes/property-storage.md) has 272 focused native tests, 30 LSP protocol tests, three serial property regressions, strict Clippy/format/WASM checks and independent allocation/reference evidence. Its source is also outside the complete cross-host checkpoint above.

The integrated [compound fulfillment correction](spikes/claim-fulfillment.md) has 301 focused native / 230 serial tests and strict Clippy/format/WASM checks. Its isolated actual-WASM/reference campaign and known synthetic-bridge limitation are recorded separately. This source is also outside the earlier complete cross-host checkpoint.

The unchanged example audit has eight clean projects here and seven in the reference, with all seven reference-clean projects shared. Equal check counts are not output parity. The broader source-only reference corpus catalogs original assertions without claiming to have replayed them. The actual CLI comparison preserves complete outputs and failures rather than treating accepted syntax as semantic parity.

Earlier proofs under [spikes/](spikes/) retain their own source versions and measurements: source-owned syntax, expression arenas, lexical scopes, typed contracts, borrowed rule invocations, contiguous facts, canonical financial places, temporal budgets, shared journals, lazy forecasts, threaded WASM and Luna's optimized-code audits. Their isolated allocations and timings are not measurements of this complete product. This checkpoint repeats idle worker teardown; earlier active-teardown latency belongs to its separate browser spike. No universal memory reduction or speedup is claimed.
