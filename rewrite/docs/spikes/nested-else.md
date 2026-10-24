# Nested require reparations

The candidate `/workspace/axiom-sol-nested-else` adds nested `else` lowering on the frozen Filed/Limits source. Main was not edited. Its exact prerequisite is `filed-limits-proof.tar.gz`, SHA256 `9b428b239fd38cb2a1c121a2621a4f53c7930e8f8a60d70a1eaae03727b01a61`, reconstructed from commit 5e6feea8f80a063f83d46963a1948bdd5b571e74 and its captured dirty checkpoint. `baseline-source-pins.json` preserves that candidate's 218 source hashes. Changed before/after pairs and hashes make this compiler patch independently reviewable and suitable for a narrow three-way merge.

The real reference parser accepts `else EFFECT` child lines below `require`. Its evaluator intentionally takes `otherwise.first()`: multiple inline effects, multiple child effects and an inline effect followed by children execute only the first. This patch follows that behavior; it does not introduce a reparation chain.

Compiler `rule_step` now receives its existing Document/file/node rather than only header tokens. It selects the first inline effect or, if none, first child effect; both pass through the existing instruction reader, Owe penalty marking and `Instruction::Check.otherwise` range. Child instructions retain their actual child source location. A final child message is retained in the same Check metadata. No evaluator, transaction, financial-state, Check layout or allocation mechanism changes. Existing ordered locals and guards continue to apply; a true predicate skips the effect without evaluating its amount. Following ordinary law steps still execute. No per-rule child-token vector is materialized.

The structural validation rejects non-else children, child reparations under `warn`, and children after a message. Those forms are actual-reference failures, retained in raw controls. Existing inline effect parsing and its remaining grammar limitations are unchanged; this is a narrow lowering port, not a full law grammar rewrite.

## Proof

The frozen candidate passes 480 workspace tests, strict workspace/all-target Clippy and fmt. Nine actual Node/WASM tests pass, including the maintained shared `nested-else.ax` fixture. A separate driver compares 36 complete native/WASM tables, including revisions, source links and diagnostic metadata.

Twelve authored controls execute 36 actual reference CLI calls. Every exit status matches; 18 complete claims/tax economic row comparisons agree after normalizing the two existing report schemas and decimal formatting. The controls cover one and two child reparations, inline-plus-child and inline chains, ordered local amount 3 USD, false guards, a true predicate with an unevaluated valid division-by-zero amount, nested Count, trailing messages and three invalid child/message forms. This proves the bounded controls, not every law grammar form or complete report-schema identity.

The original baseline raw output is retained and exposes the ignored-child failure; its first lazy-amount probe used invalid reference grammar (`1 / 0 USD`). That rejected source and actual reference failure are preserved separately. The accepted lazy control uses `(1 USD / 0)` and is clean in reference; baseline raw data for the old spelling must not be read as an accepted-reference comparison. Candidate/reference captures and comparison results use the corrected spelling.

The actual reference source boundaries are `crates/syntax/src/law.rs:145` (require children) and `crates/engine/src/eval.rs:497` (`otherwise.first()`). `reference-source-pins.sha256` hashes the observed files and executable; the reference checkout has no Git metadata.

The production delta is +48 physical lines (57 added, 9 removed), all in compile.rs. Maintained Rust/WASM tests and one shared source fixture are additional. No runtime type changes or new stored rows exist, so there is no retained-data cost from this patch. Allocation or speed changes were not measured or claimed. Original failed test logs reflected test assumptions (Owe makes an Effect, not a Claim; syntax node spans include indentation), corrected before the final full validation.

## Reproduce

Reconstruct the prerequisite checkpoint in a scratch directory, then apply `nested-else.patch` relative to rewrite/. No main-source overwrite is required. Run the normal workspace tests/Clippy/fmt. The raw driver is portable:

```sh
AXIOM_BINARY=/path/to/reference AXIOM_VARIANT=reference python3 capture.py
AXIOM_BINARY=/path/to/candidate AXIOM_VARIANT=candidate python3 capture.py
python3 compare.py
```

Build candidate web WASM, generate a Node wasm-bindgen package as `wasm-pkg/axiom_web.js`, and run `node wasm-parity.cjs` for complete cross-host equality. The maintained web test uses the same Rust fixture. The compact archive includes source pairs, focused patch, raw controls, scripts, source hashes and original validation logs; generated binaries/targets/pkg/cache files are excluded.
