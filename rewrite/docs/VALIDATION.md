# Verification checkpoint

Executed on 2026-10-24 (UTC) with Rust/Cargo 1.99.1, Node 24.19.0, npm 11.9.0 and system Chromium. Lockfiles pin dependencies. This is an intermediate rewrite checkpoint; it does not establish complete financial or language parity.

| Check | Result |
|---|---|
| Reference release workspace tests | 1,391 passed; 21 ignored; zero failed |
| Rewrite `cargo test --workspace --all-targets --locked` | 202 passed; zero failed |
| Serial kernel `cargo test -p axiom-kernel --no-default-features --locked` | 185 passed; zero failed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| Rust formatting | Passed |
| Release SIMD WASM, wasm-bindgen and Vite | Passed |
| JavaScript and actual WASM tests | 6 passed |
| Native/WASM comparison | 85 complete query tables, 17 varying forecast paths and 4,096 identical paths equal |
| Chromium | WASM worker, read-only modules, editing, continuous zoom, register, recognition and forecasting exercised |
| Unchanged reference example checks | **6 of 17 clean**; this is not output parity |

The suites cover exact conservation, independent rational allocation oracles, temporal precedence, compiled parameter versions, literal versus occurrence-bound split amounts, owner/household attribution, dated governance, real closing days, dependency cycles, ordered legal instructions, conditional obligations, deferred derived flows, grant permission probes, statement windows, accepted gaps, market revaluation, per-lot holding periods and gains, past/future/partial wash-sale matches, pending settlement/inference, claim aliases/write-offs, economic holdings and residual histories, two-owner settlement, nearest due-day matching and joint deadline/grace discovery, annual/weekday landings, borrowed report ownership, loan reconstruction and forecast rollback. The continuation oracle repeatedly compares the full fold with reused branches, including histories, provenance, matched replacements, adjustments, pending state, claims and outputs. A branch adding an account cannot alias its parent's first claim-history row. Reused asset branches restore both component and parcel basis and repeat terminal disposal correctly.

Native integration uses a real local Git remote, quoted multiline CSV, compare-before-save, a child stdio LSP and an embedded memory transport. Nine protocol tests include responsive cancellation during a 20,000-account analysis, captured-version rename, current-generation diagnostics and external file reload with open-buffer precedence. Unicode tests cover astral characters, CRLF and invalid UTF-16 boundaries. Virtual module definitions have an actual read-only content route. External authenticated browser clone/fetch/push and every LSP capability have not been tested.

`asset-reference.json` records identical-fixture CLI results: a 1,200 USD acquisition plus a separately serviced 120 USD improvement, sold for 1,500 USD, has 1,110 USD basis and 390 USD gain after terminal mid-month consumption. Additional numerical ports cover the 330-month cent sequence and partial service fractions.

`gain-reference.json` records actual reference output and a fixture hash for three disposed lots. Its proceeds are 3.33, 3.34 and 3.33 USD, with independently classified short/long gains. Wash-sale numerical ports preserve the reference expectations; one test moves the opening to Jan 2 so both recorded acquisition dates precede it.

`audit-examples.json` runs unchanged reference inputs. `reference-balances.json` separately records direct balance comparisons. Freelancer and shared-book receivables now match; raw debt display-sign differences remain. Legal `owe` results stay in effects rather than manufacturing extra liabilities. The household reference executable itself leaves an ATM amount unresolved and exits with an error; the rewrite resolves its 100 USD through known settlement constraints and meets the authored statements. Static checked-in example outputs can be stale: current reference family assets use units `house`/`crv`, rather than the HOME/CRV prices in those old outputs. A clean check is not a substitute for these comparisons.

## Reproduce

```sh
scripts/check.sh
cargo build --release --workspace --bins --examples --locked
scripts/build-web.sh
npm --prefix web test
npm --prefix web run test:parity
```

For browser smoke, start Vite, then run `npm --prefix web run test:browser`. `AXIOM_TEST_URL` selects its URL; `CHROMIUM_PATH` selects Chromium. The sandbox requires allowing local esbuild/listener/browser processes. No external publication is involved.

## Allocations and size

The allocation artifact measures the expression-handle, posting-context and LSP consolidation checkpoint. The fixture has 10,000 coded one-cent transfers, two accounts, two live cash parcels and 10,000 required postings. Timings include allocator instrumentation and are not production throughput.

| Stage | Allocations | Reallocations | Bytes allocated | Elapsed µs |
|---|---:|---:|---:|---:|
| parse | 3 | 0 | 3,121,312 | 7,145 |
| compile | 127 | 60 | 8,038,125 | 15,836 |
| fold | 19 | 0 | 3,775,605 | 12,061 |
| balance_query | 4 | 0 | 1,400 | 11 |

Raw measurements are in `allocations.jsonl`. Borrowing reduced this balance query from 11 allocations in the prior checkpoint to four while adding legal-owner and holding-kind columns. Its grouping and larger result consume more bytes, and no query-speed improvement is claimed. `semantic-allocations.jsonl` records **zero allocations and reallocations** for 100,000 temporal reads, rounded projections, three-way weighted allocations, multi-code clones, compiled schedule reads, conserved flow bindings, straight-line windows and economic-holdings valuations. Extreme BigInt paths, syntax arenas, outputs, diagnostics, edits and reports allocate. The 4,096-identical-path probe uses `examples/temporal.ax`; its required fold and outputs depend on that fixture.

`source-size.json` measures production Rust at **16,852 physical / 16,504 nonblank, non-line-comment lines**, including CLI and LSP, plus 1,165 browser-source lines and 1,437 bundled-system source lines (657 nonblank/noncomment). Integration tests and fixture data are separate; inline unit tests are conservatively included in production. This smaller size does not establish the requested reduction at equal features.

Expression handles remove runtime program-key lookup while retaining lazy invalid programs and caller-scoped nested property evaluation. Posting passes validated amounts directly to law selection; evaluator contexts borrow their invocation frame. Three complete retained Run dumps remain byte-identical after posting/context, lineage and component-occasion consolidation; `core-state-comparison.json` records input scope and hashes. A component attribution test checks that counts, obligations and consumption share distinct causes across service periods. These equivalence checks compare rewrite versions, not the Claude reference.

The [actual ra-jit developer experiment](spikes/ra-jit-developer.md) ran five real body edits with matching financial results and no warm Cargo fallbacks. Its 31.6 ms versus 180.8 ms median supports an optional warm probe loop; startup and the first edit were slower. Portable sources and original measurements are archived. It does not measure kernel-internal edits or production throughput.

The compact-component experiment records 304 → 176 byte Parts and 524,288 fewer compile allocation bytes on 4,000 components, with unchanged fold allocations; see `spikes/compact-parts.md`. Three identical source fixtures check cleanly against the reference for field chains, debt projection and funding laws (`field-reference.json`). The current native kernel also matches raw landlord cash/debt at nine dates and all 22 installment components (`loan-reference.json`). It still has an extra post-payoff warning and retains five unrelated source assertions.

## Removing repeated forecast work

`continuation-performance.json` compares a retained earlier **rewrite**, before historical continuation reuse, against the allocator/carry checkpoint. It is not a Claude benchmark. Both use four workers and three repetitions; every complete serialized forecast must match. Times include process startup, loading, compilation and forecasting.

| Fixture | Paths | Previous median | Candidate median |
|---|---:|---:|---:|
| identical | 4,096 | 29.37 ms | 31.73 ms |
| varying | 17 | 3.64 ms | 3.80 ms |
| varying_large_history | 4,096 | 9915.72 ms | 102.64 ms |

The large-history fixture contains 10,000 historical transfers and four varying weekly observations. Its measured median improvement is about 96.6×. Tiny cases are slightly slower in this run; no general speedup is claimed. The earlier identical-path experiment remains in `semantic-performance.json` as historical evidence for multiplicity, not a current baseline. Reproduce continuation comparison with `python3 scripts/benchmark-forecast.py BEFORE_BINARY target/release/axiom`.

## Independent Luna assembly review

Luna compiled isolated release artifacts and inspected actual optimized code. Portable statistics use two SSE2 XMM vectors for four doubles; the default target does not assume AVX. The WASM build requests simd128. Decimal finance is not described as SIMD.

For weighted allocation, the first measured ordinary path used runtime i128 division helpers. The guarded i64-coefficient path now emits hardware idivq/divl; checked i128 helpers and the cold BigInt section remain. The 100,000 three-way probe measured 26,392 µs before, then 13,614 and 15,488 µs after, with zero allocations in each. That indicative comparison has only one baseline sample. The exact rational-oracle tests independently validate rounding and extreme fallback arithmetic.

Luna also checked carry grouping, partial splits and rollback. Equal-day groups now use stable date sorting; precise reference traversal-order parity for every same-day acquisition remains an edge to verify. The review is targeted evidence, not a complete financial audit.
