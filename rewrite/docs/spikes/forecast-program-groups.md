# Final sampled-program grouping: storage-boundary follow-up

Use `sampled-program-groups-final.patch` as the cumulative production/test patch against main `7da4234134a3170055057febd4253609bf1cd123`. `followup-storage-boundary.patch` is the tiny delta against the original grouping patch. Main was not edited. The initial source, timings and portable archive remain frozen under `/workspace/axiom-sol-forecast-equivalence`; their exact archive/source hashes are in `initial-artifact-pin.json`.

The follow-up makes only the requested changes:

1. `paths > 1` guards grouping, so a single path cannot construct a needless group.
2. Grouped mode reserves and retains indexed optional representative rows. The fallback starts with `Vec::new()` and keeps successful totals only, preserving the original storage boundary for cancelled/unavailable paths.
3. Fallback summaries iterate `completed.len()`; grouped summaries continue to expand original-order membership. The existing decimal sort and SIMD moments remain unchanged.

The cumulative patch adds **80 production lines**, plus the original **67 focused test lines**. The follow-up is **net +3 production lines**. It introduces no new abstraction, numerical algorithm, second fold or broader optimization.

## Final checks

The final candidate has a fresh isolated source and target directory. Probes assert its embedded final source SHA-256, explicit `candidate-final-…-v3` tag, actual parallel feature and native/WASM layouts. The retained baseline binaries/modules keep their original asserted baseline source pins. Instrumented probe formatting is outside the clean production patches.

- **122 ordinary/pre-cancel complete before/after forecasts match exactly**, in native serial and four-worker parallel builds. Floating bits, decimal scales/text, revision, unit, path count, all bands, diagnostics and cancellation are checked.
- **119 actual-WASM complete forecasts** match baseline WASM, final candidate WASM and native. The browser API cannot supply cancellation, so the four native cancellation cases are excluded.
- The final native corpus has **123 cases**: the original 114 plus one-path varying/constant, zero-path clamping, no future draws, one-path no draws, one-path pre-cancel, fallback pre-cancel, partly unavailable grouped valuation and entirely unavailable fallback valuation.
- Final default kernel tests: **316 pass**; strict kernel library/test Clippy passes. The baseline's earlier 314 passing kernel tests and original feature checks remain retained; serial final behavior is independently compared through the full native corpus.
- The shared three-sample fixture still reports **mean 90.65625** at seed 19 / 32 paths.
- Clean cumulative patch application and the tiny follow-up application are checked against their respective frozen clean source files.

The controlled mid-flight cancellation case remains the original documented tradeoff: two completed group folds represent 2,727 original paths, whereas baseline reports two evaluated original paths; both report cancellation. This difference is expected and excluded from before/after exactness counts. It does not affect the restored storage boundary when grouping is off.

## Allocation boundary recheck

These are actual stats_alloc requested-byte regions from the final parallel probe. The same canonical probes and allocator counters are used for both variants. Returned Forecast retention is unchanged. Full raw records include allocation calls, realloc growth, retained output bytes, retained Money row capacities and group vector capacities.

| Case | Baseline bytes | Final bytes | Final group bytes |
|---|---:|---:|---:|
| Pre-cancel, 4,096 paths | 211,364 | 211,364 | 0 |
| One path, varying observed stream | 9,628 | 9,628 | 0 |
| One path, constant observed stream | 9,628 | 9,628 | 0 |
| Zero paths clamped to one | 9,628 | 9,628 | 0 |
| One path, no future draws | 7,759 | 7,759 | 0 |
| One path, pre-cancel | 2,187 | 2,187 | 0 |
| Eight-draw fallback, pre-cancel | 215,767 | 215,767 | 0 |
| Eight-draw fallback | 9,137,879 | 9,137,880 | 0 |
| Partly unavailable grouped values | 1,624,200 | 115,423 | 32,784 |
| Entirely unavailable fallback values | 8,720,211 | 8,720,212 | 0 |

The one-byte fallback difference is its representation-varying stream flag. The original 98,304-byte pre-cancel regression is removed. The unavailable-value cases use actual checked net-worth overflow: the grouped case returns the same 2,727 valid paths, and the fallback returns the same zero paths and unavailable-valuation diagnostic. Existing missing-price diagnostic cases also match exactly. No-future-draws / 4,096 paths returns an identical complete Forecast while evaluating one representative and allocating 406,807 → 138,760 bytes.

## Timing scope and portable evidence

**No new timing claim is made for this final source.** The initial 8.26× / 12.42× / 13.22× one/two/three-draw measurements and ~2.9% fallback regression belong only to the original candidate source SHA recorded in `initial-artifact-pin.json`. `INITIAL-REPORT.md` and `initial-timing-*.json` retain that context; do not relabel those measurements as final-source benchmarks.

The final portable bundle contains the pinned source-only baseline, small final candidate overrides, clean cumulative and delta patches, canonical probes, 123 source/spec cases, full final native and actual-WASM results, original logs/pins, source verification and replay scripts. It excludes targets, compiler and WASM binaries, dependency caches, node_modules and nested archives. Run `python3 reproduce.py` after extraction to verify the retained source pins/results, or add `--build` to rebuild native serial/parallel and real WASM with the normal pinned Rust 1.99.1, wasm-bindgen 0.2.129 and Node setup. Source compilation and timing remain separate; no main writes or commits were made.
