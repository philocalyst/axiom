# Settlement reversal belongs to execution state

Returning a payment restores its settled claim parcels, updates balances, and appends undo and history records. Those operations read the compiled Book and mutate the existing execution state. They never poll control or execute laws. The optimized ordinary and cancellable Folds nevertheless contained separate reversal algorithms.

`reverse_settlements`, `restore_claim`, `save_position`, `record`, and `record_claim` now belong directly to `ExecutionState`. The two classification methods borrow Book. Fold callers access those state methods at their original statement positions; law execution and control polling retain their existing boundaries. No state, wrapper, callback, dispatch mechanism or allocation mechanism was added. The relocation preserves each method's tokens after ownership substitutions and formatting, including the order of parcel revival, undo, balance and history updates.

| Optimized artifact | Before | After |
| --- | ---: | ---: |
| Native reversal bodies | 2 × 18,372 B | 1 × 23,364 B |
| WASM reversal bodies | 2 × 21,505 B | 1 × 24,616 B |
| Complete native executable | 12,546,920 B | 12,528,032 B |
| Raw SIMD-WASM module | 5,266,456 B | 5,244,127 B |

The exact production baseline is `b258ea1a1490b6947157eac2e1a0314594f48b25`; its following checkpoint commit changes documentation only. Actual artifacts and complete symbol/function inventories are preserved. The shared body is larger than either former body, so counting the removed instantiation alone overstates the saving. These are successive builds in the canonical target directories with incremental compilation disabled. No timing, allocation-count or whole-program speed improvement is claimed.

Validation passes 275 focused tests, including all 137 kernel units, payment returns, ended-account rollback, claims, realization, partial motions, future Checks and forecast policy. Strict workspace/all-target Clippy and formatting pass. Before/after artifacts produce exactly identical text for 884 complete WASM query tables and 52 forecasts, plus identical status, stdout and stderr for 832 native commands. Thirteen books at four dates cover direct, split and payable returns, duplicate returns, failed later legs, law offspring, unknown components and currency conversion. Source hashes were checked unchanged after those builds and comparisons.

The fair source counter increases by 11 physical and 11 nonblank shipping lines. This is an ownership and generated-code improvement; the half-source goal remains unmet. The portable proof retains both actual executables/modules, generated glue, source patch and snapshot, complete observations, fixtures, commands, counts and hashes.

The independent Luna assembly review is included in [the proof](../evidence.md#settlement-state-sharing-proof-tar-gz). The archive is 20,394,041 bytes, SHA-256 `aa6df535a8bc9aea6a211206ebbe1324faa4c00e246113c3378152c2f1f5e951`; all 263 included manifest entries verify. Static allocation call-site counts in the merged body increase, which does not establish runtime allocation frequency.
