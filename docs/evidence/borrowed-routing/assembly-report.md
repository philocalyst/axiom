# Law queue routing: shipping release assembly audit

## Result

The new shipping ELF emits the routing change as intended. The old `queue_binding` path scanned the entire existing `tasks` vector with `tasks.iter().any(...)` for each applicable project-level Post binding. That full-vector scan is gone from the candidate `queue_binding` body. The candidate tracks repeated keys within the current endpoint and uses `RuleTask::binary_search_by_key` against the completed, sorted endpoint prefix for cross-endpoint project-level duplicates.

The candidate still performs a linear duplicate pass over tasks added for the current endpoint: after sorting `tasks[start..]`, `extract_if(start..)` compares each task key with the previous one and removes adjacent duplicates. `start` is the vector length at the beginning of that endpoint, so this scan does not traverse the older accumulated prefix. The disassembly also retains the binary-search helper call. This is not a claim that all routing work is logarithmic; sorting and the current endpoint pass remain proportional to the endpoint's newly queued tasks.

## Symbols and binary size

The candidate is 13,391,224 bytes, SHA-256 `a027ba05c4e29cbc790a8658e6f724004a16181e163602110039f0bc650dadca`. The prior goal-axis release is 13,388,360 bytes, SHA-256 `af85340315982e80b634cc0ca30f56e817f6ef667db63ccb73d431c805e1f743`. The candidate executable is 2,864 bytes larger overall. Both artifacts use rustc 1.99.1 ordinary release settings with ThinLTO, one codegen unit, opt-level 3, and unwind.

| Symbol | Candidate | Prior release | Change |
|---|---:|---:|---:|
| `Fold::queue_trigger` | 4,109 B | 3,634 B | +475 B |
| `Fold<&Cancellation>::queue_trigger` | 4,109 B | 3,634 B | +475 B |
| `Fold::queue_trigger::{closure#1}` | 1,218 B | 792 B | +426 B |
| `Fold::queue_binding` | 1,263 B | 1,341 B | −78 B |
| `RuleTask::binary_search_by_key(task_order)` | 924 B | absent | new retained helper |

The closure now calls the retained binary-search helper. The queue functions and their call boundaries remain in the actual ELF. The full-vector `tasks.iter().any` was removed from `queue_binding`; the shorter `queue_binding` symbol is consistent with that removal, while the added cross-endpoint search and local de-duplication increase `queue_trigger` code. Whole-ELF growth cannot be assigned solely to these symbols.

## Allocation boundary

`queue_binding` still pushes each accepted `RuleTask` into the reusable vector. Its optimized body compares `len` with capacity; only when they are equal does it take an indirect growth path before copying the 200-byte task and incrementing length. That is the conditional `Vec::push` capacity-growth edge, not an allocation on every binding. The indirect target is not resolved by this bounded inspection, so I do not count allocator calls. The queue-trigger binary search, sort, and current-segment extraction introduce no explicit allocator call in the inspected bodies.

## Provenance and limits

The inspected candidate source is commit `afb4d62`, whose parent is `c8ecce7`. The prior shipping native ELF is pinned to Rust source commit `dd263fc` (with browser-only `ba0` changes). Its `crates/kernel/src/ledger/laws.rs` bytes match both `c8ecce7` and `8bed2b3` exactly: SHA-256 `1d223038e8f396aca707072bb407967b3462bd1d791714ff3f078d2db8e9b6e2`; the file was last changed at `8bed2b3`. The candidate file is 176,430 bytes, SHA-256 `bd4ad276595afb874276c06e320ebe3b08b55142a3d8f4f26bdec7c4b61a2934`. `pins.json` records the verified boundaries and exact ELF/symbol pins. `snippets.txt` contains only selected excerpts for the old full-vector scan, candidate binary-search call, conditional vector-growth edge, and current-range compaction.

This was a read-only audit. No builds, benchmarks, cache writes, or source edits were made. Assembly does not establish timing, an overall speedup, or a whole-program zero-allocation property.
