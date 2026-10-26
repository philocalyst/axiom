# Verification checkpoint

The composed checkpoint uses production source `419a58b` and test source `db6f486`. It includes whole-asset acquisition, checked source periods, incoming split headers and calendar interval seeking, following the earlier ownership/claim/property corrections. Full Claude-branch parity and the half-size objective remain unfinished. The isolated Lots enrichment work is outside this checkpoint.

The [text evidence](evidence/source-calendar/checks.json) records source boundaries, exact artifact hashes, executed counts and the unchanged fair source counter. Build/test logs, browser results and [optimized assembly observations](evidence/source-calendar/assembly/README.md) sit beside it. The [source/calendar report](spikes/source-calendar.md) explains the shared operations and deliberate reference differences. Historical binary proof bundles remain recoverable through the [evidence index](evidence.md).

| Check | Executed result |
|---|---|
| Full native workspace and targets | 1,225 tests and nine doctests passed across 136 commands |
| Full serial kernel | 1,091 tests and nine doctests passed across 123 commands |
| Subsequent allocation contract | One test passed in each configuration: cloning/seeking/consuming 3,652,059 daily dates and 9,999 annual dates allocated, reallocated and deallocated zero times |
| Strict workspace/all-target/all-feature Clippy | Passed; the later allocation test also passed strict Clippy |
| Rust/browser formatting and shell syntax | Passed |
| Release native, serial SIMD-WASM, threaded SIMD-WASM | Fresh artifacts built and pinned |
| Actual Node/WASM tests | All 24 tests passed; the npm script explicitly runs them in one process |
| Native/WASM comparison | 696 complete typed tables, 17 varying paths, 4,096 identical paths, four loan programs, 36 query-order workflows and two full-width seeds match |
| Real threaded replay | All 1,010 operations and 854 returned values replay exactly with both two- and four-worker pools |
| Direct embedding | Serial/two-worker results match native, including a seed above JavaScript's exact integer range |
| Production hosting | Both `/` and `/ledger/` pass: five worker targets with isolation, one without, and zero after idle termination |
| Browser production | Editing, imports, undo, continuous zoom, recognition, forecast, dated views and typed Lens/stale-response checks pass |
| Real browser Git | Development/production local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation pass |
| WASM exports | Serial/threaded lists remain unchanged at 28/39 exports |
| Evidence recovery | Four disposable-repository tests pass; all 145 historical archive blobs independently verify, and an actual removed archive exports with its original checksum |

The financial suites include local Git and child/embedded LSP transports, transactional faults, physical acquisition and depreciation, returns, unknown amounts, claim restoration, ownership, temporal budgets and continuation reuse. The combined numerical fixture checks live basis 105.90 USD, realized gain 44.10 USD, cash 1,209 USD and covered recognition 51 USD independently in real WASM. Calendar controls compare actual reference dates and financial values; existing loan forecast policy differences remain explicit.

The native executable is 12,856,184 bytes; processed serial/threaded modules are 5,485,134 / 5,671,857 bytes. Binary sizes are not runtime memory or throughput measurements. Monetary arithmetic remains exact and scalar; SIMD serves statistical summaries, and independent sampling uses Rayon. The causal financial fold remains ordered.

## Reproduce

```sh
scripts/check.sh
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --release -p axiom --bin axiom --example preview --locked
AXIOM_WEB_THREADS=1 scripts/build-web.sh
export AXIOM_NATIVE_BIN="$PWD/target/release/axiom"
export AXIOM_PURE_IMPORT_BIN="$PWD/target/release/examples/preview"
npm --prefix web test
npm --prefix web run test:parity
npm --prefix web run test:threads
AXIOM_WEB_THREADS=1 npm --prefix web run test:browser -- --production
AXIOM_WEB_THREADS=1 npm --prefix web run test:date-browser -- --production
npm --prefix web run test:lens-browser
npm --prefix web run test:git-browser
npm --prefix web run test:git-browser -- --production
```

`CARGO_TARGET_DIR` and the helper variables select custom artifact paths. `CHROMIUM_PATH` selects Chromium. Browser checks start loopback servers; the portable threaded runner builds both production bases in temporary directories, compares fresh native results, refuses remote imports and removes its captures/builds afterwards. Local browser/socket checks required subprocess access outside the filesystem sandbox. Dependencies came from the populated locked cache. Tools were Rust 1.99.1, Node 24.19.0 and Chromium 154.0.8037.57; threaded WASM used isolated nightly-2026-10-25 with matching rust-src. [Threaded hosting instructions](THREADED-WASM.md) explain isolation, worker assets and fallback.

## Evidence and limits

The fair committed-source inventory at `d52dcb7` counts 54,180 physical / 53,566 nonblank shipping lines versus 71,765 / 65,756 reference lines: **75.5% / 81.5%**. It separates test code, example consumers, bundled language programs and browser glue on both sides. The recovery script counts as shipping glue; removing 1.28 GB of archived evidence is not counted as a code reduction. Later portable test files and documentation add no shipping implementation. The half-size goal remains unmet.

The unchanged source-counter v3 replays the pinned reference inventory. [The summary](evidence/source-calendar/source-size-summary.json) records the measured totals; generated WASM/adapters are separate. The earlier [ownership checkpoint](evidence.md#checkpoint-ownership-core-proof-tar-gz) retains its independent source/artifact boundaries and measurements.

The bounded original-source bridge extracts 130 statically resolvable Rust test books using syn; 119 check cleanly in the actual reference and all of those check cleanly in the rewrite. Across 952 CLI invocations, 101 agree on every compared common financial projection. Eighteen retain differences in debt display polarity, payable-lot inclusion, third-party scope and pre-close report timing. This does not replay the original Rust assertions or establish complete report parity. New Lots details are being addressed separately.

[PARITY](PARITY.md) distinguishes working reference features, shared omissions and deliberate corrections. Allocation and assembly observations apply only to their inspected operations; there is no universal zero-allocation or speed claim. Idle worker teardown was repeated; active teardown latency remains in its earlier separate browser experiment.
