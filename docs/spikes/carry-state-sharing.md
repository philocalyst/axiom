# Carry matching belongs to execution state

Carry matching reads a compiled Book and mutates the existing Run and undo journal. It never polls execution control. Keeping it on `Fold<C>` nevertheless emitted separate optimized matching and sorting algorithms for ordinary and cancellable execution. The Luna audit preserved in the proof identified this ownership boundary in the actual optimized artifacts.

`match_carry`, `match_acquisition`, pending matching and expiry now belong to `ExecutionState`. Their callers pass the borrowed Book where needed. The existing parcel, basis, adjustment and undo operations are unchanged; there is no additional wrapper, state copy, dynamic dispatch or allocation mechanism. Law entry remains on the Fold, and control polling stays at its original boundaries.

The exact baseline is `247acba58dd96263f1094e28f5109b66f96faa1a`. Both native and SIMD-WASM artifacts were rebuilt in the canonical checkout with incremental compilation disabled, preserving the actual before/after artifacts, source hashes and compiler logs. These are successive builds in the same target directories, not independent fresh-target timing experiments.

| Optimized artifact | Before | After |
| --- | ---: | ---: |
| Native `match_carry` bodies | 2 × 21,464 B | 1 × 21,190 B |
| WASM `match_carry` bodies | 2 × 22,506 B | 1 × 22,462 B |
| Complete native executable | 12,567,912 B | 12,533,696 B |
| Raw WASM module | 5,302,735 B | 5,269,369 B |
| WASM code section | 4,577,144 B | 4,545,196 B |

The native sort helpers and pending matching also lose duplicated instantiations. The portable proof retains complete symbol inventories and function-body hashes; equal body sizes alone are not treated as equality. No throughput, allocation or whole-program speed improvement is claimed.

Validation passes 184 focused native tests, including 127 units, carry conservation/capacity/expiry, realization, claim recognition and future Checks, plus strict workspace/all-target Clippy and Rust formatting. Actual before/after modules produce exactly identical JSON text for 272 complete WASM tables and 16 forecasts. The native CLIs produce identical output and exit status for 256 complete report/check commands. The controls include partial replacement, exhausted capacity, prior/future acquisitions, invalid windows and four observation dates.

The change removes two production physical lines and two nonblank lines across the three affected files. This is an ownership and generated-code reduction; it does not meet the broader half-source objective. `carry-state-sharing-proof.tar.gz` preserves the source patch, complete candidate Cargo/crate source, actual binaries/modules/glue, comparison harness and fixtures, pins, source counts and raw logs.
