# Verification checkpoint

The composed checkpoint uses production source `8f47bb0` and cross-host test source `3e5eb06`. It includes native Jiff dates, complete legacy import layouts, canonical purpose origins, dated transaction links and safe code rename, following the shared editor/draft work. Full Claude-branch parity and the half-size objective remain unfinished.

The [text evidence](evidence/jiff-against/checks.json) records source boundaries, exact artifact hashes, executed counts and the unchanged fair source counter. Logs and browser results sit beside it. The [shipping assembly audit](evidence/jiff-against/assembly-report.md), [Jiff report](spikes/jiff-calendar.md) and [transaction-link report](spikes/against.md) explain current changes and deliberate reference differences. Earlier evidence retains its original executable/source boundary. Historical binary proof bundles remain recoverable through the [evidence index](evidence.md).

| Check | Executed result |
|---|---|
| Full native workspace and targets | 1,310 tests and nine doctests passed across 144 commands |
| Full serial kernel | 1,160 tests and nine doctests passed across 131 commands |
| Final rename-only follow-up | 41 native and 40 serial tests passed; strict workspace Clippy passed again |
| Allocation contract (included in the suites) | One test passed in each configuration: cloning/seeking/consuming 3,652,059 daily dates and 9,999 annual dates allocated, reallocated and deallocated zero times |
| Strict workspace/all-target/all-feature Clippy | Passed |
| Rust/browser formatting | Passed |
| Release native, serial SIMD-WASM, threaded SIMD-WASM | Fresh artifacts built and pinned |
| Actual Node/WASM tests | All 35 tests passed; the npm script explicitly runs them in one process |
| Native/WASM comparison | 884 complete typed tables, 17 varying paths, 4,096 identical paths, four loan programs, 45 query-order workflows and two full-width seeds match |
| Real threaded replay | All 1,273 operations and 1,079 returned values replay exactly with both two- and four-worker pools |
| Direct embedding | Serial/two-worker results match native, including a seed above JavaScript's exact integer range |
| Production hosting | Both `/` and `/ledger/` pass: five worker targets with isolation, one without, and zero after idle termination |
| Browser production | Multi-file drafts, definitions, signatures, date-only refresh, typing during apply, stale-response races, imports, undo, zoom, recognition, forecast and Lens pass |
| Real browser Git | Development/production local smart-HTTP clone, dirty-edit protection, undo/redo, commit/push, fast-forward and divergence preservation pass |
| WASM exports | Serial/threaded lists retain the same 37/48 names |
| Evidence recovery | Four disposable-repository tests pass; the preceding independent audit verified all 145 historical archive blobs |

The [keyed-table/editor report](spikes/keyed-parameters-editor.md) records actual-reference table controls, shared cursor semantics and their source/storage costs. Ordinary nested-call expectation scanning allocates zero times across 2,000 measured requests in both configurations; a separate test exercises deeper stack spill.

The full matrix used the frozen link composition; the final small patch extends an existing dynamic enum spelling guard to code aliases. Its focused native/serial tests cover old-name and requested-new-name capture. The [origin record](evidence/jiff-against/origin.json) distinguishes these boundaries; the financial compiler and fold did not change in the follow-up. The isolated preservation probe retains all 128 cases and 2,176 complete financial tables, cold/prepared equality and compiled source projections against the exact frozen Jiff baseline.

Independent date contracts enumerate all 3,652,059 supported dates against Time and 432,000 financial durations. An unchanged reference layout algorithm with an explicit Day-constructor adapter matches 131,280 layout cases. Four thousand successful compiled date reads allocate zero times. Nine complete pure/native/WASM import cases match every normalized field, including 10,000 records and the percent, YY/M/D and ordinal formats. These are not a replay of the original Rust assertions.

The financial suites include local Git and child/embedded LSP transports, transactional faults, physical acquisition and depreciation, returns, unknown amounts, claim restoration, ownership, temporal budgets and continuation reuse. Typed lot rows are compared through native/WASM and real worker replay. Production DOM checks cover duration formatting, dated values/gains, unavailable prices, codes and filtering. The combined numerical fixture checks live basis 105.90 USD, realized gain 44.10 USD, cash 1,209 USD and covered recognition 51 USD independently in real WASM. Calendar controls compare actual reference dates and financial values; existing loan forecast policy differences remain explicit.

The native executable is 13,336,080 bytes; processed serial/threaded modules are 5,952,585 / 6,130,438 bytes. Binary sizes are not runtime memory or throughput measurements. Monetary arithmetic remains exact and scalar; SIMD serves statistical summaries, and independent sampling uses Rayon. The causal financial fold remains ordered. Luna verified that directional day bounds use one native date difference instead of two; the retained helper grows by six bytes. Earlier `aef4c28` driver timings include a calendar micro-loop regression and a monthly-scheduler improvement; they do not measure this later composition or establish a universal speedup.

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
VITE_AXIOM_THREADS=1 npm --prefix web run build
VITE_AXIOM_THREADS=1 npm --prefix web run test:browser -- --production
VITE_AXIOM_THREADS=1 npm --prefix web run test:date-browser -- --production
npm --prefix web run test:lens-browser
npm --prefix web run test:git-browser
npm --prefix web run test:git-browser -- --production
```

`CARGO_TARGET_DIR` and the helper variables select custom artifact paths. `CHROMIUM_PATH` selects Chromium. Browser checks start loopback servers; the portable threaded runner builds both production bases in temporary directories, compares fresh native results, refuses remote imports and removes its captures/builds afterwards. Local browser/socket checks required subprocess access outside the filesystem sandbox. Dependencies came from the populated locked cache. Tools were Rust 1.99.1, Node 24.19.0 and Chromium 154.0.8037.57; threaded WASM used isolated nightly-2026-10-25 with matching rust-src. [Threaded hosting instructions](THREADED-WASM.md) explain isolation, worker assets and fallback.

## Evidence and limits

The fair committed-source inventory at `8f47bb0` counts 55,939 physical / 55,291 nonblank shipping lines versus 71,765 / 65,756 reference lines: **77.9% / 84.1%**. It separates tests, example consumers, bundled language programs and browser glue on both sides. Deleted binary caches and historical proof archives do not count as code reductions. Subsequent tests/documentation add no shipping implementation. The half-size goal remains unmet.

The unchanged source-counter v3 replays the pinned reference inventory. [The summary](evidence/jiff-against/source-size-summary.json) records the measured totals; generated WASM/adapters are separate. [Artifact hashes and modes](evidence/jiff-against/complete-release-pins.json), source pins, logs and a checksum manifest remain bounded text evidence. Native, raw/processed WASM, adapters and production assets are frozen separately: 23 files total 56,248,903 bytes. The earlier [ownership checkpoint](evidence.md#checkpoint-ownership-core-proof-tar-gz) retains its independent boundaries.

The bounded original-source bridge extracts 130 statically resolvable Rust test books using syn. All 119 reference-clean inputs were replayed successfully through this checkpoint. In the earlier 952-invocation report comparison, 101 agree on every compared common financial projection. Eighteen retain differences in debt display polarity, payable-lot inclusion, third-party scope and pre-close report timing. This does not replay the original Rust assertions or establish complete report parity. The [Lots enrichment](lot-results.md) matches the compared Value, Unrealized, Held and Term fields across 34 reference parcel rows. Native signed payable inclusion, post-close readings and wash-tacked holding terms retain their documented policies; complete report parity is not claimed.

[PARITY](PARITY.md) distinguishes working reference features, shared omissions and deliberate corrections. Allocation and assembly observations apply only to their inspected operations; there is no universal zero-allocation or speed claim. Idle worker teardown was repeated; active teardown latency remains in its earlier separate browser experiment.
