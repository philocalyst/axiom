# Preserve the control type across runtime boundaries

Luna's optimized-code audit found five emitted `Fold`/`Context` forms: `Never`, `&Never`, `&&Never`, `&Cancellation` and `&&Cancellation`. Large financial methods were compiled for every form. Runtime helper signatures now accept a copyable control value and forward it unchanged. The public callback edge borrows the existing sticky cancellation token once; its atomic state is never copied.

Eight files change through 19 line replacements, with zero physical/nonblank line growth. Selection, financial state, polls and successful cache publication remain intact. Compiler/parser control APIs stay borrowed. No dynamic control dispatch or separate evaluator is added.

Matched fresh release builds on exact `722f35b` produce:

| Artifact | Before | After |
|---|---:|---:|
| Concrete runtime control forms | 5 | 2 |
| Native executable | 14,210,664 bytes | 12,657,552 bytes |
| Raw SIMD-WASM | 6,759,999 bytes | 5,338,627 bytes |
| WASM code section | 5,982,457 bytes | 4,612,436 bytes |
| Defined WASM functions | 3,759 | 3,514 |

Both variants match all 33 complete Available and 233 complete Forecast objects, including diagnostics, across actual native and SIMD-WASM execution. The rebased candidate preserves Invocation and passes 127 units, strict workspace/all-target Clippy and formatting. Root independently passes those 127 units, all 27 real protocol tests and strict workspace/all-target Clippy. These binary reductions belong to the pinned comparison; no timing, allocation or runtime-memory improvement is inferred.

The [report](/workspace/axiom-sol-control-normalization/CONTROL-NORMALIZATION-REPORT.md), [proof archive](/workspace/axiom-sol-control-normalization-proof.tar.gz) and [original assembly audit](/workspace/axiom-experiments/control-code-size-audit/proof.tar.gz) retain exact sources, linked symbols, code-body hashes and raw results. Final patch SHA256: `5eed54bf85243bc1545ae3f8eeeb320dcf43986dba122a0efa1a71383bf5113b`. Archive SHA256: `1faee6a2b3b00132293df16a7e1cc6ea5e8d37a8d00b98cdb57ce9ee8a71d6da`. Two financial method forms remain; factoring further shared work is a separate, unmeasured change.
