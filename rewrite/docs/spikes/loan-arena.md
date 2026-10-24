# One authored pass and one immutable loan arena

The isolated implementation is ready in `loan-arena.patch`. Main was never written by this agent. Root has reviewed/applied the patch. The exact four-file patch baseline is retained in `integration-base/`, with SHA-256 values in `baseline-hashes.json`. The patch applies there cleanly. At packaging time all four baseline files matched main immediately before root applied it.

The concurrent root changes are preserved: private Snapshot getters, typed history origins, canonical Contracts lookup, bounded `entries_in`, bounded occurrence iteration, the Contracts next amount/next due report, and its two tests. The patch does not alter `query.rs` or root's `loan_expectations.rs` tests.

## What changed

`authored(Book)` makes one pass over published Book events. Keeps are routed by canonical Contracts row to typed Written inputs. Posted known direct/compound movements reuse orientation and the shared quantity decoder and route positive matching-unit arrived principal to typed Prepay inputs. Every eligible source compound invokes the existing Flow binder once for the whole book, before its bound movements are routed. Whole-compound knownness and existing Mode/unknown filters remain unchanged. In particular, the existing Keep collector's distinct Mode behavior is retained and tested.

A single global typed input vector is stably sorted by `(contract row, effective day, input rank)`. This retains the published source/part order within same-day input kinds, and the first qualifying Written amount per resolved due. The per-loan walk borrows each contract's input subrange and merges three heads: finite calendar Pay, published effective Rate, and authored Written/Prepay. Written is a non-row input placed before Pay; the Pay step still emits its excess principal immediately after its normative row and before same-day external Prepays. No per-loan synthetic input vector or row vector remains.

The private owner has one `Vec<LoanEntry>` and one CSR `Vec<usize>` of `Contracts.len()+1` offsets. Ordinary, duplicate and failed rows have empty ranges. A fault truncates the arena to that contract's start before its diagnostic, protecting both adjacent contracts. If there are no canonical loan contracts, both vectors keep zero capacity and the author collector is skipped entirely.

`Book::loan_schedule` performs dense canonical Contract lookup and returns a Copy `LoanSchedule<'book>` slice view. `entries`, `entries_in`, `payment` and `payments` explicitly return references/iterators for the backing Book lifetime. Temporary-view chaining through `snapshot.book()` is tested. There are no new dependencies, narrow arena indices, financial cache flags or mutable expected schedules.

`LoanEntry` remains **96 bytes**. The LoanState and prepay arithmetic bodies are byte-identical to the baseline (hash proofs in `unchanged-math.json`); the row fields and stored state are unchanged. No principal is reconstructed from remaining balances. Expected/observed debt, compile-from-authored limits, actual mover, opening classification, dynamic apply, monitoring, continuation rollback and the independent reference boundary all retain the previous behavior.

## Verification

- **241 workspace tests** pass, including root's latest two tests and nine added tests (seven integration cases and two internal storage/Mode cases).
- **224 serial-kernel tests** pass with `--no-default-features`.
- Workspace Clippy over all targets with `-D warnings`, and formatting, pass.
- The unchanged reference audit was executed again: all **18 results** exactly reproduce the preserved audit JSON and its independent `verify.py` assertions. Four raw forecast cases remain asserted; the unsupported pre-first-fact reference report panic remains a captured boundary, not a financial oracle.
- The unchanged 19-file landlord project passes all **nine raw debt/cash checkpoints and 22 principal/interest comparisons** against the actual reference. At 2026-12-31 both debts and rental-bank cash are zero. The same five unrelated assertion errors and paycheck/manager-fee warnings remain; no false paid-off home-loan warning appears. This is not a claim that the entire example is clean.
- Differential output for **30 books** is exact against both the previous correct candidate and the frozen main baseline: every LoanEntry field including state, **180 complete Run Debug snapshots** (six dates/book), agenda output, and four-path forecasts. Books are the 18 frozen audit cases, nine new edge fixtures, two rewrite examples and unchanged landlord.
- An actual SIMD WASM release build plus wasm-bindgen Node execution agrees with native Ledger for **56 cases**: **280 query tables**, 56 forecasts and 56 diagnostic outputs, across the 18 audit cases, nine edge fixtures and landlord at two checkpoints.

New edges cover same-day Rate/Pay/Written excess/multiple Prepays, first qualifying early/late Written amount, one compound paying two loans, mixed dynamic/constant compounds, arrived units, oriented/self transfers, unknown amounts, partial schedule failure between valid loans, first-declared non-loan duplicates, empty CSR ranges, and existing Mode behavior. Existing rate expiry, reconstruction, reference numerical/rational oracles and transactional forecast tests remain in the full suites.

## Production size

Net **+72 physical production lines / +2,512 source bytes**, excluding `#[cfg(test)]` modules, new integration tests and fixtures. Breakdown: lifecycle/schedule module +68; model +2; ledger +2; compiler line-neutral. Exact counts/bytes are in `source-metrics.json`. The addition replaces repeated collection/owned schedules with the collector, scanner and arena; it does not introduce a general scheduling framework.

## Paired release measurements

Each process warms its source and reports the median of three full compilations. Three further paired process runs alternate baseline/arena order; the table uses the median of those three process medians. All raw individual process medians and counters are retained in `paired-{0,1,2}-{baseline,arena}.jsonl`, with the summary in `paired-summary.json`. Input source bytes, row counts, allocation counters and all Run allocation counts/bytes are identical across the three repetitions. Compilation includes source cloning, parsing, linking and ordinary Book work. Timings are observations on this shared machine, not an isolated scheduler-only speed claim. The no-loan timings show the measurement variation directly.

All compound fixtures have unrelated two-leg authored compounds and three zero-rate expected rows per loan; the direct control has unrelated direct movements. `C` means compounds, `D` means direct movements. Counter pairs below are **baseline → arena**.

| Loans | Authored events | Kind | Source bytes | Full compile, µs | Allocations | Reallocations |
|---:|---:|:---:|---:|---:|---:|---:|
| 0 | 1000 | C | 71,980 | 3,718 → 3,825 | 1,127 → 1,127 | 69 → 69 |
| 1 | 0 | C | 207 | 34 → 29 | 156 → 155 | 43 → 43 |
| 8 | 0 | C | 1,026 | 58 → 62 | 236 → 221 | 56 → 52 |
| 32 | 0 | C | 3,856 | 175 → 182 | 509 → 442 | 88 → 62 |
| 128 | 0 | C | 15,212 | 728 → 667 | 1,600 → 1,325 | 192 → 72 |
| 1 | 100 | C | 7,297 | 371 → 371 | 260 → 259 | 58 → 58 |
| 8 | 100 | C | 8,116 | 729 → 400 | 340 → 325 | 71 → 67 |
| 32 | 100 | C | 10,946 | 1,581 → 526 | 613 → 546 | 103 → 77 |
| 128 | 100 | C | 22,302 | 5,375 → 1,088 | 1,704 → 1,429 | 207 → 87 |
| 1 | 1000 | C | 72,097 | 3,865 → 3,815 | 1,163 → 1,162 | 70 → 70 |
| 8 | 1000 | C | 72,916 | 6,282 → 4,237 | 1,243 → 1,228 | 83 → 79 |
| 32 | 1000 | C | 75,746 | 14,522 → 4,166 | 1,516 → 1,449 | 115 → 89 |
| 128 | 1000 | C | 87,102 | 48,259 → 4,578 | 2,607 → 2,332 | 219 → 99 |
| 128 | 1000 | D | 59,102 | 4,138 → 2,168 | 1,605 → 1,330 | 202 → 82 |

| Loans | Authored events | Kind | Total allocated bytes | Retained bytes | Run allocations / bytes (unchanged) |
|---:|---:|:---:|---:|---:|---:|
| 0 | 1000 | C | 2,594,600 → 2,594,600 | 1,521,583 → 1,521,583 | 20 / 478,785 |
| 1 | 0 | C | 26,814 → 26,414 | 17,442 → 17,138 | 21 / 6,039 |
| 8 | 0 | C | 56,635 → 55,619 | 33,038 → 32,790 | 28 / 6,881 |
| 32 | 0 | C | 162,563 → 158,059 | 89,662 → 88,230 | 52 / 10,673 |
| 128 | 0 | C | 591,395 → 573,131 | 321,374 → 315,398 | 148 / 25,841 |
| 1 | 100 | C | 296,734 → 296,334 | 178,754 → 178,450 | 22 / 53,491 |
| 8 | 100 | C | 325,547 → 324,531 | 194,350 → 194,102 | 29 / 54,333 |
| 32 | 100 | C | 427,443 → 422,939 | 250,974 → 249,542 | 53 / 58,125 |
| 128 | 100 | C | 850,899 → 832,635 | 482,686 → 476,710 | 149 / 73,293 |
| 1 | 1000 | C | 2,602,206 → 2,601,806 | 1,525,154 → 1,524,850 | 23 / 479,207 |
| 8 | 1000 | C | 2,631,019 → 2,630,003 | 1,540,750 → 1,540,502 | 30 / 480,049 |
| 32 | 1000 | C | 2,732,915 → 2,728,411 | 1,597,374 → 1,595,942 | 54 / 483,841 |
| 128 | 1000 | C | 3,145,619 → 3,127,355 | 1,829,086 → 1,823,110 | 150 / 499,009 |
| 128 | 1000 | D | 1,368,627 → 1,350,363 | 751,102 → 745,126 | 150 / 362,873 |

At 128 loans/1,000 compounds this reduces median full compilation from **48.259 ms to 4.578 ms**, allocations **2,607 → 2,332**, reallocations **219 → 99**, and retained memory **1,829,086 → 1,823,110 bytes**. Source analysis now gives 1,000 binder calls rather than 128,000 for that fixture; these call counts are structural, not an instrumented counter. Input source is 87,102 bytes and row payload stays 384 × 96 = 36,864 bytes. Most retained memory in that fixture belongs to the rest of Book, explaining the modest retention reduction despite the time benefit.

The ordinary/no-loan cases have identical allocation counts/bytes; they allocate no arena index. Loan Run allocation counts, reallocation counts and bytes are identical for every paired multi-loan case. Long-term checks also retain the same Run counters:

| Case | Retained compile bytes | Total compile allocation bytes | Run allocations / bytes (unchanged) | Retained row payload |
|---|---:|---:|---:|---:|
| no-loan | 13,279 → 13,279 | 17,724 → 17,724 | 18 / 5,617 | 0 B |
| three-payments | 16,851 → 16,547 | 25,359 → 24,959 | 21 / 6,039 | 288 B |
| 360-prebook-payments | 51,127 → 50,823 | 94,967 → 73,735 | 24 / 6,751 | 34,560 B |
| 360-paid-off-early | 17,335 → 17,031 | 47,887 → 26,759 | 21 / 6,779 | 96 B |

Retained rows are exactly shrunk once for the whole arena. CSR offsets cost one usize per contract plus one sentinel, including ordinary contracts in a mixed book; no per-loan map nodes or row allocation remain. The owner has two global allocation families, not a promise of exactly two allocator calls: vector growth and final shrinking can reallocate. The accepted-authored buffer and stable sort can also allocate transient scratch. The existing bounded amortization lookahead after shortening Prepays remains a separate possible compilation cost. Further row packing/state segment sharing is deliberately excluded.

## Reproduction and archive

All commands source `/workspace/toolchains/activate`. Kernel/host/WASM and probe builds use `CARGO_TARGET_DIR=/tmp/axiom-sol-loan-schedule-target`; actual reference/landlord probes use `/tmp/axiom-sol-loan-reference-target`, with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0` for debug runs. The WASM release uses `RUSTFLAGS='-C target-feature=+simd128'` and `wasm-bindgen --target nodejs` before `web-oracle/run.cjs`. Probe manifests contain the exact isolated dependency paths used for the run; repoint their kernel/web paths to reproduce from an extracted baseline and patched workspace.

The source/proof archive contains this report, focused patch, four-file integration baseline and hashes, source-size/hash proofs, formatted Rust differential/profile/long-term/native/WASM/reference/landlord probe sources and manifests, both frozen input sets, raw interleaved measurements and final output/proof logs. It omits full candidate trees, target directories and generated WASM binaries. The original audit directory remains preserved separately at `/tmp/axiom-sol-loan-audit`.

Only this agent's obsolete LSP/lifecycle/baseline generated target caches were removed (about 2.8 GB); source/proof artifacts and active targets were retained.

## Separate possible boundary: compiled opening intent (not implemented)

`loans::openings` still iterates loans and scans `book.events.chain(additional)` for each one on every preparation. `Agenda::compile` calls it once per prepared Run/Continuation, so the work is still O(P×(E+A)) there even though expected-schedule compilation no longer has that multiplier. Compiling source start intent is a meaningful next boundary, especially for repeated runs, but it is not a reason to alter debt/advance economics or the current patch.

The natural constant data is a typed opening plan on each canonical Loan/contract: `ReconstructAt(Day)`, `WrittenOpening(source-event index)`, `SourceAdvance(source-event index)`, or no inferred opening. An event index is a witness/classification of an actual dated source fact, not a flag that posts money or closes a loan. Compute it once after source linking using the same author pass and the existing observation start. The actual event stream/mover remains responsible for source postings, laws, duplicate-start errors and causal history. A future authored opening currently suppresses reconstruction even before its day; changing that presence rule would be a separate semantic decision.

Additional events need an explicit overlay: generated Installment cannot be an advance, but an additional Opening or source inception Keep can still suppress a compiled reconstruction. One pass can collect only those exceptional additional start intents, sort/group them by canonical row, and merge against reconstruction candidates. A transient vector allocates only when such starts exist; folding them into existing Agenda scratch is an option if it remains simple. Avoid replacing source scanning with hidden per-run contract flags or mutating immutable Loan data. Ordinary forecast additional events produce no opening intents.

Before authorizing that work, preserve loan-only/inception/first-observation behavior, future written openings, additional source advances/openings, duplicate declarations, unknown/failed source starts, same-day causal history, and continuation rollback. None of this opening work, missed-summary caching, or the separate exact-dimensionless-number inquiry was implemented here.
