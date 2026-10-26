# Sparse immutable inference program

Recommend the focused storage change. An unresolved amount no longer causes a retained clone of every authored Event. `ResolvedProgram<'book>` borrows `Book.events` and owns an optional shared `Arc<[Replacement]>` containing only successfully solved events, ordered by original index. `iter/get/iter_range/solved` expose canonical immutable event references. Continuation clones share the sparse block across forecast workers. Ordinary evaluation keeps its existing slice iterator and allocates no overlay.

This is a storage-only prototype against the frozen envelope candidate, not current main. Main was never edited. In particular, it includes no root address/custody changes, no scalar or later preview changes, no recognition work, and no sampling correction. Apply only sparse-program.patch (two production files plus tests). Production line delta is +135: inference +100, ledger +35. The additional private continuation test is +21 lines; integration tests are 124 lines. Common ignored profiling instrumentation is excluded from the patch.

## Measured storage

Original measurements, Rust 1.99.1 release, four Rayon workers, exact allocation regions with stats_alloc. Source/build pins and raw records accompany this report. These are actual whole-book evaluations of synthetic authored books; the 10k figures are not a production-project benchmark.

| Case | Events / holes | Prepared retained bytes, before → after | Evaluation allocated bytes, before → after | Forecast allocated bytes, before → after |
|---|---:|---:|---:|---:|
| Ordinary | 10008 / 0 | 3379888 → 3379888 | 3380448 → 3380448 | 4986414 → 4986414 |
| One solved | 10010 / 1 | 5943418 → 3381122 | 5950034 → 3388018 | 10123352 → 4998760 |
| Mixed units | 10026 / 9 | 5952778 → 3388498 | 5981458 → 3421418 | 11454477 → 6327765 |
| Unresolved | 10011 / 3 | 5944297 → 3381465 | 5953103 → 3390287 | 10155469 → 5029821 |
| More holes | 1136 / 64 | 680128 → 406208 | 835344 → 578336 | 2762127 → 2214287 |

The one-hole prepared continuation retains 2,562,296 fewer bytes. Event is 256 bytes and indexed replacement is 264 bytes; Continuation grows from 1536 to 1552 bytes of stack metadata. One solved hole adds one allocation (evaluation 41 → 42) while removing the large clone. All-unresolved results allocate no retained replacement block. Run retained bytes are identical in every case: the overlay lives in Continuation or the explicit public view, not in Run/Book. Worker clone allocation counts and bytes are exactly unchanged; the old full array was already Arc-shared. No dense all-events-solved measurement was performed; index overhead is 8 bytes per solved event plus the Arc allocation.

## Original paired timings

One pinned CPU, six alternating pairs, seven samples of ten operations per version per pair; binaries were hashed before and after. Compilation uses shared warmed Source caches; folds are fresh full evaluations. Median compile/fold milliseconds:

| Case | Baseline | Candidate |
|---|---:|---:|
| Ordinary 10k | 8.201 / 37.804 | 8.036 / 38.112 |
| One hole 10k | 9.456 / 64.780 | 9.678 / 61.965 |
| Nine holes 10k | 7.695 / 52.497 | 7.833 / 48.639 |
| Three unresolved 10k | 7.451 / 52.232 | 7.541 / 48.524 |
| 64 holes / 1k | 1.015 / 5.210 | 0.992 / 4.988 |
| Actual Budgeter | 0.812 / 1.391 | 0.808 / 1.345 |

Treat the ordinary +0.8% fold difference as paired observed variation, not a speedup claim. The benefit is measured allocation/retention; inference folds are about 4–7% lower in these fixtures. Raw samples, exact inputs and scripts are preserved; archive verification does not rerun timings.

## Equivalence and limits

281 workspace tests pass, strict workspace/all-target Clippy and fmt pass. New tests cover multiple units, successful zero distinct from unresolved placeholders, partial solving, future/unresolved original references, preserved metadata/codes, Arc sharing, every range boundary, and continuation branch/full-replay equality.

All 70 actual input sets (17 original audit projects, 17 lifecycle fixtures, 31 reference envelope cases, five synthetic storage cases) have byte-identical complete Run Debug output and equal complete 16-view tables/diagnostics and 32-path native forecasts between baseline/candidate. The 17 project scope is storage-only against the already-changed envelope baseline. No claim of original pre-envelope Run equality is made. Native/WASM complete table parity covers 1120 tables and 70 diagnostic sets. All 70 baseline/candidate WASM forecasts are equal. Fourteen native/WASM forecast discrepancies existed in both versions because forecast.rs truncated the random u64 before modulo on wasm32; raw mismatches are retained. A separate sampling-width patch fixes that bug and restores all70 complete cross-host forecasts; it is deliberately absent here.

Inference arithmetic, order, diagnostics and control semantics are unchanged. Failed/future holes retain their authored unknown flag and original placeholder quantity; no inferred-zero substitution occurs. Historical unknown-before-all gaps remain gaps. Book cannot mutate while this view borrows it. No self-reference, unsafe, second canonical array or witness table is introduced. The existing owned `inference::resolve` API remains an explicit materializing adapter and costs O(n); internal evaluation uses `resolve_program`. Existing transient stack header clones in projection remain. LSP/CLI/browser can use `solved()` on a deliberately retained result; Snapshot does not retain a second resolution automatically or pretend such a call avoids recomputation.

## Reproduction

The source bundle contains pinned baseline/candidate workspaces, relative probe manifests, exact books/fixtures, profiling instrumentation and raw logs/data. No targets, binaries, cache or credentials are included. See README.md and verify.sh. Rust1.99.1, cached Cargo packages (or normal authorized package access), Node and matching wasm-bindgen CLI are required. Original reports retain machine paths as provenance; runnable portable scripts derive paths from the extracted root.

## Main integration

Main applies only the focused storage patch after sampling-width correction. It retains shared custody/address resolution and the dimension/payment changes. One small ownership refinement moves inference diagnostics into Run rather than cloning then discarding their strings. The combined workspace passes 388 tests, the serial kernel 313, strict Clippy and formatting. The measurements above remain the original isolated observations, not a new main measurement. The [portable source/proof archive](../evidence.md#sparse-inference-source-tar-gz), SHA-256 `6fd00bb4f0fae9ee31589fdfc94b9cf27c167430c7de89d1a77b10bedc4a1dc6`, verifies 605 archived file hashes, exact patch applicability and an ordinary Cargo run after extraction.
