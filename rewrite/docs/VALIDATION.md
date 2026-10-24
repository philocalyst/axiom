# Verification checkpoint

Executed on 2026-10-24 (UTC) with Rust/Cargo 1.99.1, Node 24.19.0, npm 11.9.0 and system Chromium. Lockfiles pin dependencies. This is an intermediate rewrite checkpoint; it does not establish complete financial or language parity.

| Check | Result |
|---|---|
| Reference release workspace tests | 1,391 passed; 21 ignored; zero failed |
| Rewrite `cargo test --workspace --all-targets --locked` | 434 passed; zero failed |
| Serial kernel `cargo test -p axiom-kernel --no-default-features --locked` | 341 passed; zero failed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | Passed |
| Rust formatting | Passed |
| Release SIMD WASM, wasm-bindgen and Vite | Sampling checkpoint passed; combined sparse rebuild pending |
| JavaScript and actual WASM tests | 12 passed; six complete pure/native/WASM statement previews equal |
| Native/WASM comparison | 101 standard plus 22 addressed-family tables and forecasts; 118 dimension/loan/book cases with 590 tables, 118 forecasts and diagnostic sets equal |
| Chromium | WASM worker, read-only modules, editing, non-mutating current/draft financial preview and draft formatting, continuous zoom, register, recognition, forecasting, statement review/apply/undo, invalid destinations, reimports and identity conflicts exercised |
| Unchanged example checks | Rewrite **8 of 17 clean**; actual reference **7 of 17 clean**, all seven shared; this is not output parity |

The suites cover exact conservation, independent rational allocation oracles, temporal precedence, compiled parameter versions, literal versus occurrence-bound split amounts, owner/household attribution, dated governance, real closing days, dependency cycles, ordered legal instructions, conditional obligations, deferred derived flows, grant permission probes, statement windows, accepted gaps, market revaluation, per-lot holding periods and gains, past/future/partial wash-sale matches, pending settlement/inference, claim aliases/write-offs, economic holdings and residual histories, two-owner settlement, nearest due-day matching and joint deadline/grace discovery, annual/weekday landings, borrowed report ownership, loan reconstruction and forecast rollback. The continuation oracle repeatedly compares the full fold with reused branches, including histories, provenance, matched replacements, adjustments, pending state, claims and outputs. A branch adding an account cannot alias its parent's first claim-history row. Reused asset branches restore both component and parcel basis and repeat terminal disposal correctly.

Native integration uses a real local Git remote, quoted multiline CSV, compare-before-save, a child stdio LSP and an embedded memory transport. Protocol tests include independent and nested workspaces, root addition/removal, single-file root identity, negotiated and declined watcher registration, responsive cancellation during a 20,000-account analysis, captured-version rename, current-generation diagnostics and external file reload with open-buffer precedence. Unicode tests cover astral characters, CRLF and invalid UTF-16 boundaries. Virtual module definitions have an actual read-only content route. [Browser Git tests](spikes/browser-git.md) use real LightningFS, isomorphic-git, WASM and a temporary native smart-HTTP remote in both development and built bundles: clone, unsaved accepted edits, undo/redo preservation, commit/push, remote fast-forward and divergent pull/push rejection pass. Authenticated external remotes and every LSP capability have not been tested.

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

The [multi-root LSP iteration](spikes/lsp-multiroot.md) preserves independent snapshots and namespaces, routes nested roots, moves buffers on folder changes, retains unchanged project caches and clears removed diagnostics. Memory-transport tests also prove accepted/declined dynamic watcher registration, open-buffer precedence and the single-file-root regression; the existing child stdio tests pass. It adds 423 production lines and 482 protocol-test lines. The portable source/proof package excludes build outputs.

`measure-reference.json` uses actual raw reference and rewrite effects, avoiding report truncation. It proves exact equality of 147 freelancer expense effects and identifies the 18 additional measurement-law effects totaling 585.20 USD. Both parsers retain all 20 measures in the full project, but the reference fold does not schedule them. A minimal clean fixture independently checks 3 MI × 0.70 USD/MI = 2.10 USD of counted value without holdings or a claim. This agrees with the reference's documented measure semantics but changes its actual tax results; the difference is disclosed as such. The archived Rust probe and Decimal-based verifier reproduce the audit.

## Allocations and size

The [pure input iteration](spikes/bank-input-boundary.md) moves CSV/OFX/CAMT normalization and proposals out of native transport. Full JSON equality covers 10,000 CSV rows, OFX1/2, namespaced CAMT, repeated memo leaves and an authored adapter. Native path provenance is checked before explicitly normalizing that one field. Main also resolves imported account abbreviations with the dated kernel resolver, with canonical identity equality and ambiguity tests. Actual Chromium review applies a proposed source as one undo step and rejects malformed amounts, conflicting identities and escaping destinations. Its first run exposed missing register notes; retaining the effective description symbol corrected that report gap. The original failed assertion and the later passing log remain in the working environment.

The merged [address iteration](spikes/address-roles.md) passes **263 workspace tests, 241 serial kernel tests, strict Clippy and formatting** in main. Its repeated unchanged-input check records **7 of 17 clean projects**, six shared with the reference. The isolated financial proof matches all 13 family holdings and all 508 checking-register rows; its actual regenerated WASM additionally matches 22 complete addressed-family tables. The matching primitive is checked against 5,000 independent exhaustive small graphs and has no fixed word/slot mask limit. It adds functionality and retained name bindings; it is not a line-count or universal timing reduction. Its source/proof archive includes parameterized reproduction copies and preserves original measurement outputs.

The allocation artifact measures the current integrated kernel. This transfer fixture contains no contracts or laws; it does not measure schedules, progress state or rational expression evaluation. The fixture has 10,000 coded one-cent transfers, two accounts, two live cash parcels and 10,000 required postings. Timings include allocator instrumentation and are not production throughput.

| Stage | Allocations | Reallocations | Bytes allocated | Elapsed µs |
|---|---:|---:|---:|---:|
| parse | 3 | 0 | 1,240,560 | 8,745 |
| compile | 124 | 58 | 6,157,277 | 23,499 |
| fold | 19 | 0 | 3,415,637 | 22,108 |
| balance_query | 4 | 0 | 1,400 | 18 |

Raw measurements are in `allocations.jsonl`. Borrowing reduced this balance query from 11 allocations in the prior checkpoint to four while adding legal-owner and holding-kind columns. Its grouping and larger result consume more bytes, and no query-speed improvement is claimed. `semantic-allocations.jsonl` records **zero allocations and reallocations** for 100,000 temporal reads, rounded projections, three-way weighted allocations, multi-code clones, compiled schedule reads, conserved flow bindings, straight-line windows and economic-holdings valuations. Extreme BigInt paths, syntax arenas, outputs, diagnostics, edits and reports allocate. The 4,096-identical-path probe uses `examples/temporal.ax`; its required fold and outputs depend on that fixture.

Register notes increase each Posting from 136 to 140 bytes. The matched 10,000-transfer probe retains the same 19 fold allocation calls and zero reallocations, while requested bytes rise from 3,375,633 to 3,415,637; [the paired artifact](spikes/register-notes-allocations.json) records this information cost. Notes borrow the interned source text, including after settlement, rather than joining or reparsing events.

`source-size.json` measures production Rust at **24,317 physical / 23,697 nonblank, non-line-comment lines**, including CLI and LSP, plus 1,430 browser-source lines and 1,437 bundled-system source lines (657 nonblank/noncomment). Integration tests and fixture data are separate; inline unit tests are conservatively included in production. This smaller size does not establish the requested reduction at equal features.

The merged [payment lifecycle](spikes/payment-returns.md) preserves exact claim restoration and rejects malformed controls without suppressing valid sources. Its three budgeter withdrawals match the actual reference. The merged [scalar iteration](spikes/exact-scalars.md) preserves 24-byte Values, shares quantization and checks public rational construction. Independent numeric oracles and the merged 94-case native/WASM proof cover its boundary arithmetic. Luna confirms two divisions where the earlier path emitted four; repeated timing samples do not establish a speedup. The merged [closed dimensional algebra](spikes/dimensions.md) adds exact prices, period rates, Any receiver identity and typed parameters in the existing interpreter. It grows Value from 24 to 32 bytes and has measurable interpreter overhead; full compile-time contextual checking remains unfinished. The merged [envelope iteration](spikes/envelope-sources.md) matches all budgeter balance checkpoints and shares the fold for known-prefix inventory. Generic inference through an unknown earlier prefix remains unfinished.

Expression handles remove runtime program-key lookup while retaining lazy invalid programs and caller-scoped nested property evaluation. Posting passes validated amounts directly to law selection; evaluator contexts borrow their invocation frame. Three complete retained Run dumps remain byte-identical after posting/context, lineage and component-occasion consolidation; `core-state-comparison.json` records input scope and hashes. A component attribution test checks that counts, obligations and consumption share distinct causes across service periods. These equivalence checks compare rewrite versions, not the Claude reference.

The [actual ra-jit developer experiment](spikes/ra-jit-developer.md) ran five real body edits with matching financial results and no warm Cargo fallbacks. Its 31.6 ms versus 180.8 ms median supports an optional warm probe loop; startup and the first edit were slower. Portable sources and original measurements are archived. It does not measure kernel-internal edits or production throughput.

The compact-component experiment records 304 → 176 byte Parts and 524,288 fewer compile allocation bytes on 4,000 components, with unchanged fold allocations; see `spikes/compact-parts.md`. Three identical source fixtures check cleanly against the reference for field chains, debt projection and funding laws (`field-reference.json`). The current native kernel also matches raw landlord cash/debt at nine dates and all 22 installment components (`loan-reference.json`). Finite expected support removes its former post-payoff warning. The five unrelated source assertions remain. The independent 18-case loan audit, source archive and expected-program boundaries are recorded in `spikes/expected-loan-reference-audit.md` and `spikes/expected-loans.md`.

The [typed history iteration](spikes/typed-history.md) removes register metadata joins by carrying exact posting identity on one canonical intraday tape. On its matched 10,000-transfer fixture, fold allocation drops 399,972 bytes, but the frozen Run retains 560,124 more bytes than the old end-of-day-only history. The report explicitly separates that information cost from temporary savings and changed register row counts. Register reference checks match twelve purchase/sale account rows in date, quantity, unit, balance and source line.

The [dense contract index](spikes/dense-contracts.md) replaces repeated source-order searches and the redundant loan-membership set. Its matched 1,000-contract/12,000-Keep experiment has identical complete Run hashes, one additional 4,096-byte compile allocation, unchanged fold allocation and about 5% lower median fold time on a shared machine.

The [bound-read expression spike](spikes/rejected-read-binding.md) was rejected. It added 144 production lines for mixed whole-book fold changes between −3.6% and +2.7%, despite passing its complete-state and cross-host comparisons. Those changes are absent from the shipping kernel; the sources and raw paired measurements are retained.

The [loan arena iteration](spikes/loan-arena.md) preserves all rows and amortization arithmetic while compiling authored principal inputs once. Three alternating release process pairs on the 128-loan/1,000-compound fixture measure 48.259 → 4.578 ms, 2,607 → 2,332 compile allocations and 1,829,086 → 1,823,110 retained bytes. No-loan allocation counts/bytes and all 14 cases' run counters are unchanged; small timing cases are mixed. The change adds 72 production lines. Its independent evidence includes 30 books with 180 complete Run comparisons, and 56 actual native/WASM cases with 280 tables, forecasts and diagnostics. This exceeds the root's separate 101-table smoke scope without claiming complete language parity.

The [source-owned syntax migration](spikes/span-source-cache.md) replaces 32-byte tokens with 12-byte span lexemes and shares one lazy parse across cold Source clones, snapshots, LSP work and unchanged reloads. Its frozen 56-byte-Node experiment has 22.6–23.6% lower warm multi-file compile medians and 17.8–20.2% lower preview medians, with cold regressions and tiny-book regressions explicitly reported. Nine retained snapshots and materialized Runs add 2.0–2.6% live allocator storage on the large multi-file books and 18.3% on the single 10k file. Caches retain more data; these are not RSS or peak-memory measurements. The full 174-line production migration, 1,008-file parser corpus, real cache lifecycle tests and source reproduction bundle are archived.

The separate [bounded-node iteration](spikes/compact-nodes.md) uses the existing source-byte limit to halve native Node storage, 56 → 28 bytes, without adding a format limit. On the 10,004-node fixture it saves another 280,112 parse/cold-compile allocation bytes; warm compilation's allocations are identical because it already reuses syntax. The combined root parse now allocates 1,240,560 bytes versus the original 3,121,312, a 60.3% reduction, still three allocations. Actual native/WASM assembly and all 1,008 normalized parser cases are retained. Wasm saves four bytes per Node; timing changes are noise-level.

The [monotone missed-summary iteration](spikes/missed-progress.md) removes the per-contract scan of every kept occurrence. Its independently pinned 12,000-contract/12,000-Keep whole fold improves 104.930 → 40.944 ms, while the recurring case improves 27.518 → 22.218 ms and claim-heavy measurements are mixed. State costs another 16 bytes per contract per live Fold, with unchanged allocation-call counts, unchanged Undo size and unchanged returned Run retention. It adds 18 production lines. Two distinct observation-window counterexamples and reused rollback branches preserve existing claims and diagnostics; 110 complete artifact files match the baseline.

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

The shared [formatter](spikes/formatter-borrowed.md) returns borrowed canonical text and uses source ranges plus aggregate column statistics instead of a row vector. The frozen 140-file comparison has 114 allocation-free outputs and 26 owned outputs, with a measured CPU tradeoff. Main routes cached syntax through CLI/LSP and a browser draft-formatting API; actual WASM tests prove revision/source immutability and read-only guards. Chromium verifies formatting a changed draft before its ordinary explicit apply. Formatting does not construct a semantic Snapshot.

The browser preview now returns current and proposed typed balance tables with one captured base revision. It renders both through the existing table renderer and never computes money in JavaScript. Actual WASM verifies unchanged source/revision/query results after preview; Chromium verifies visibly different draft balances, hiding stale consequences on document switches and explicit Apply afterward. The [assembly review](spikes/envelope-assembly.md) confirms the larger dimension Value did not change the expression calling convention or observed stack frames; its isolated plain-parcel fast paths remain unintegrated pending the stronger cash invariant.

The [sampling-width fix](spikes/forecast-sampling.md) takes the random remainder before converting to pointer width. Three observed amounts expose the pre-existing wasm32 truncation: with seed 19 and 32 paths the wrong mean was 90.90625 instead of 90.65625, despite identical quantiles. A shared authored fixture and independent terminal counts pin the exact mean in both maintained native and actual WASM tests. The isolated complete 70-forecast cross-host proof passes after correction; sparse storage remains a separate change.

The merged [sparse inference view](spikes/sparse-inference.md) borrows unchanged events and Arc-shares only solved replacements. Its isolated one-hole/10,010-event continuation saves 2,562,296 retained bytes; 32 varying paths allocate 10,123,352→4,998,760 bytes with equal complete forecasts. Ordinary allocation/retention is unchanged. The source/proof bundle preserves 70 complete native before/after Runs/tables/forecasts and 1120 cross-host tables; the separately fixed sampling discrepancy remains visible in its baseline records. Main additionally moves owned diagnostic strings into Run.

The merged [motion inventory](spikes/motion-inventory.md) passes 402 workspace tests, strict Clippy and formatting. Its read-only committed motion evidence closes native reconciliation and same-day two-feed coalescing, while proposal compilation remains separate from execution/persistence. The report explicitly distinguishes amount/date matching from counterparty agreement and preserves the additional cold-Run/memory cost. Combined rebuilt-WASM checks follow the remaining kernel integrations.

The merged [global reference/rename checkpoint](spikes/semantic-rename.md) passes 425 workspace tests, strict Clippy and formatting. The isolated final sweep accepts 79 of 81 authored family declarations and compares 869 complete typed-cell tables under a finite inverse name map, preserving duplicate counts and numeric/date values. Source metadata/revisions are retained raw and excluded only from this stated financial comparison. The report records the narrower proof; current source inspection ruled out the earlier tally-availability hypothesis. Fixed-argument classification and local binding origins remain unfinished.

The merged [LSP service iteration](spikes/lsp-services.md) shares builtin names/signatures/docs with evaluation, adds multi-motion fact-code navigation, structural selections and global highlights, and preserves captured UTF-16 requests across edits/cancellation. Main has 428 workspace tests and 17 focused protocol cases. The nonfunctional empty-command CodeLens was removed; balance hover already covers all units. Local binding rename/navigation and scoped parameter help remain in progress.

The merged [adaptive cash storage](spikes/adaptive-cash.md) passes 434 workspace and 341 serial tests with strict Clippy/formatting. Its separate source-backed report/split prerequisites remove plain cash from Lots and preserve base-cash face basis. The isolated exact proof compares 77 books and 1,232 complete tables against that corrected baseline, retaining held-since/wash metadata and all non-storage Run fields. Pure cash avoids eleven allocation calls in the 10,000-transfer probe; the larger Position and ordinary decimal-representation compatibility byte are explicit costs. A combined main release/WASM check remains pending.
