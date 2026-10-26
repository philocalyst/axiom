# Verification checkpoint

The complete cross-host checkpoint uses production source `a5cf1ac` and final test source `5f73fca`. It composes native-unit observations, actual derived returns, canonical property storage and inherited precision, recipient-scoped fulfillment, typed derived endpoints, self-transfer occasions, direct outside movements, bound activity attribution and completed static classifications. Full Claude-branch parity remains incomplete.

The [checkpoint proof](evidence.md#checkpoint-ownership-core-proof-tar-gz) preserves 684 authored inputs, 13 actual compiled artifacts, raw results, production bundles and the fair inventory: 26,444,866 bytes, SHA-256 `de880bf361d4debd7b5ea5700747c0fdff84b2a315d9480fba650d427366460a`. All 1,057 entries independently verify. The test follow-up changes only the cross-host JS harness and four .ax fixtures; all Rust sources are identical. The [preceding complete checkpoint](evidence.md#checkpoint-tagged-quantized-core-proof-tar-gz) retains its independent `f0d2916`/`c07614c` source boundaries and results.

| Check | Executed result |
|---|---|
| Native workspace and all targets | 1,186 tests and nine doctests passed across 132 commands |
| Serial kernel | 1,052 tests and nine doctests passed across 119 commands |
| Strict workspace/all-target/all-feature Clippy | Passed |
| Rust/browser formatting and shell syntax | Passed |
| Release native, serial SIMD-WASM, threaded SIMD-WASM | Fresh artifacts preserved and pinned |
| Actual WASM/Node tests | All 22 tests passed through the standard npm script with both native helpers supplied |
| Native/WASM comparison | 588 complete typed query tables, 17 varying paths, 4,096 identical paths, four loan programs, 30 query-order workflows and two full-width seeds match |
| Browser development and production | Editing, imports, undo, continuous zoom, recognition, forecast, date retention and typed Lens/stale-response controls pass |
| Threaded replay and standalone embedding | Two/four-worker pools match 854 operations and 722 returned values; direct serial/two-worker embedding matches native |
| Production hosting and idle teardown | `/ledger/` uses five worker targets with isolation and one without; both match native and terminate to zero targets |
| Real browser Git | Development/production local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation pass |
| Production WASM exports | Serial/threaded lists exactly match the preceding complete checkpoint |

The native suite includes actual local Git operations and child/embedded LSP transports. Financial controls exercise physical/obligation places, parcel relief, exchange/derived returns, claim restoration, native measures, missing prices, rollback, temporal budgets and continuation reuse. New cross-host cases include mixed owners before/after pending settlement, outside pending voids, returned rewards, late precision and self-derived movements. Initial missing helper configuration, mistaken harness flags, blocked child processes and a mismatched embedding horizon retain their failure evidence alongside corrected passing commands; no product assertion was relaxed.

The native executable is 12,825,592 bytes; processed serial/threaded WASM modules are 5,471,715 / 5,658,703 bytes. These sizes do not measure runtime memory or throughput. Threaded WASM uses its separate compiler, standard library and features. Exact monetary arithmetic remains scalar; SIMD serves statistical summaries. Independent sampling batches use Rayon while the causal financial continuation remains ordered.

## Reproduce

```sh
scripts/check.sh
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --release -p axiom --locked
cargo build --release -p axiom --example preview --locked
AXIOM_WEB_THREADS=1 scripts/build-web.sh
export AXIOM_NATIVE_BIN="$PWD/target/release/axiom"
export AXIOM_PURE_IMPORT_BIN="$PWD/target/release/examples/preview"
npm --prefix web test
npm --prefix web run test:parity
AXIOM_WEB_THREADS=1 npm --prefix web run test:browser -- --production
AXIOM_WEB_THREADS=1 npm --prefix web run test:date-browser -- --production
npm --prefix web run test:lens-browser
npm --prefix web run test:git-browser
```

`CARGO_TARGET_DIR` and the helper variables select custom artifact paths. `CHROMIUM_PATH` selects the browser. Browser tests start local servers. The proof retains exact Cargo commands, source/artifact pins, capture/replay adapters, threaded build logs and hosting checks. Local browser/socket checks required subprocess access outside the filesystem sandbox. Dependencies came from the populated locked cache. Tools were Rust 1.99.1, Node 24.19.0 and Chromium 154.0.8037.57; threaded WASM used isolated nightly-2026-10-25 with matching rust-src. [Threaded hosting instructions](THREADED-WASM.md) cover isolation, worker assets and fallback.

## Evidence and limits

The half-size objective remains unmet: 53,840 physical / 53,244 nonblank shipping lines versus 71,765 / 65,756 reference lines (75.0% / 81.0%). The inventory separates inline tests, example consumers, bundled language programs and browser glue on both sides. It counts the complete authored git archive; generated browser adapters are preserved separately. Moving implementation into a crate, table or macro does not count as a reduction.

The unchanged source-counter v3 and its inputs are preserved, and the current inventory replays the pinned reference. The preceding complete proof retains the Unicode/BOM/shebang regressions, original counterexample and four identical prior-corpus replays. Earlier frozen evidence remains unchanged.

[PARITY.md](PARITY.md) distinguishes working reference behavior from shared omissions and deliberate corrections. Original reference assertions have not all been ported or replayed; cataloging their source does not establish execution parity. Some unchanged exploratory examples are invalid in both engines, and equal clean-check counts do not establish equal outputs. Whole-asset acquisition and calendar work in isolated spikes is outside this checkpoint.

Scoped [observation](spikes/measure-projection.md), [derived-return](spikes/derived-returns.md), [property](spikes/property-storage.md), [fulfillment](spikes/claim-fulfillment.md), [source-semantics](spikes/source-semantics.md) and [classification](spikes/static-classification.md) proofs retain their original reference, allocation, timing and assembly boundaries. Their isolated measurements are not final-product speed claims. This checkpoint repeats idle worker teardown; active teardown latency remains in the earlier separate browser spike. No universal memory reduction or speedup is claimed.
