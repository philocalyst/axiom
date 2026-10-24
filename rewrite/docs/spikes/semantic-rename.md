# Semantic global rename spike

The current integration export is **semantic-rename-9a9c695.patch**, SHA256 **3259aba9297168b2f81f2b38d121b5b8f4ce006fc8c55ed3488b80fa5fe49263**. It clean-applies to main 354d136. The baseline is an exact git archive of 9a9c695:rewrite; exported baseline files were checked byte-for-byte against git show. Main was read only. Earlier semantic-rename.patch and its hashes are superseded prototypes, preserved as evidence.

Current source pin: /workspace/axiom-sol-rename-latest. Exact baseline: /workspace/axiom-sol-rename-latest-baseline. current-export.json lists every focused path and the source-line delta. current-baseline-sha256.json and current-candidate-sha256.json identify the inputs. No scalar, dimension, loan, ledger, storage, formatter, web, fixture or commit changes are included. The three-way integration preserved all dimension parameter declarations/rows and the rejection of commodity symbols as locals; only accepted expression uses gain source spans.

## Implementation

The existing 20-byte Reference tape now distinguishes Declaration, Use, Qualifier, ImplicitKind, Local, Literal, LateBound and Unresolved. It selects the actual name leaf and independently bound address qualifiers. Implicit-kind dependencies are cursor-hidden. Navigation and rename read this same tape through Book::reference_at; no parallel reference journal is retained.

Compiler expression consumers record exact (ExprId, source-span) uses in an inline SmallVec64. Ordinary property uses are registered by the ordinary declaration consumer; the separate contract consumer retains its structured scheduling data. The producer borrows existing Program nodes and those exact token windows. It does not search formula strings, clone programs, add an Environment hook or change evaluation.

Snapshot::prepare_rename and Snapshot::rename share eligibility. The planner edits bound components, preserves prefixes, and emits explicit old kinds when an account leaf rename would lose an omitted kind. Renaming a kind materializes its implicit account dependencies. It recompiles proposed edits and rejects diagnostic changes, captures, changed canonical references, changed declaration kinds/owners/roles/slots, and changes to compiled Events, Promises/schedules, Parts/flows, budgets, code rules, residences and rule bindings/triggers. The validation reads compiled data; it does not replay finances for reports.

Caller-dependent properties remain guarded. Validated single entity roles retain their lexical facts; unvalidated structural properties which still execute in caller contexts can reject. A regression demonstrates member-family evaluation under a caller local. Reserved me, shipped/builtin/unresolved targets and existing spelling-induced memberships are guarded. For example cash:bank and gifts:org cannot currently be renamed while preserving the engine's implicit same-spelling memberships.

## Proof boundary and results

- 396 workspace tests pass on the current integration pin; frozen-main-workspace.txt is the authoritative log. This includes 22 rename regressions and the host protocol component/range test, plus the existing multi-root/versioned-edit tests.
- The family sweep accepts 79 of 81 authored definitions. It covers family, both 401(k) accounts,529, riley, employers/custodians, assets, purposes, uppercase commodity renames and contracts. me and gifts reject.
- **869 of 869 edited tables pass**: eleven complete views for every accepted case, including all contract rows/endpoints and schedules. final-edited-table-comparison.json contains every exact inverse name map and result; raw tables, complete Runs and edits remain under complete-family-proofs/frozen-family (or /workspace/axiom-sol-rename-proof/frozen-family until packaging).
- The unchanged-ledger oracle compares all 17 projects and 544 complete query tables, full Run Debug and diagnostics against the exact integration baseline; final-current-oracle and latest-baseline-oracle retain the raw outputs. See final-unchanged-comparison.json when populated.
- Earlier actual SIMD-WASM validation passed 101 complete standard tables plus 22 addressed-family tables; JS tests and Chromium smoke passed. These predate the final consumer-only refinements; root's combined current-main WASM validation remains the integration authority.

The edited-table comparison reverses only a finite exact map of changed source-name spellings derived from the actual edit spans, including qualified names and aliases. Text substitutions use identifier boundaries. Amount.unit uses only the exact inverse name map. Amount.value, numbers, dates and all other typed cell values are untouched. Complete rows are compared as multisets preserving duplicate counts; rows are never filtered, aggregated or collapsed. Columns and titles must match. Schedule text and endpoint cells are compared in full, allowing only those exact expected name substitutions. Revision and row anchor/location metadata are excluded from this financial-cell comparison and retained raw. Source-reference relocation and canonical compiled-event source matching are checked by the planner; this is not a claim that the table comparison independently proves all provenance hashes.

The checking/escrow counterexamples are preserved: a holdings-only check was green while a faulty producer lost contract rows. Exact consumer registration and full Promise/schedule invariants fixed them. Lowercase commodity renames which turn prices into assertions are also preserved and rejected by compiled-event comparison. Unchanged reference fixtures were never edited to obtain a pass.

Current parser limitation: code-header tail words are opaque patterns; only nested on KIND is consumed as a filter. The family's inline code PATTERN on ACCOUNT form is not implemented as an account filter. The tape follows the actual consumer and does not rewrite those opaque words as account references. This does not claim reference semantic parity for that existing syntax gap.

## Size and allocation tradeoff

The final patch adds **1,399 formatted production lines**, chiefly 806 in the planner and 535 in the source-reference producer. It is a feature and correctness candidate, **not a production-size reduction**. The alternative prototype that searched source text is retained, not recommended.

The frozen prototype measured Reference/Book/Snapshot layouts 20/1200/2200 bytes, unchanged from its baseline. Exact-source use spans are transient (64 inline 16-byte pairs; unusual cases spill). Shrinking the finished immutable reference tape removes the inherited reserve for every source token. Prototype 10k-transfer measurements retained about 609 KB less compiled heap, with one extra 2,048-byte transient allocation and the baseline compile realloc count. Fold allocation/retention was unchanged: 21 allocations, 0 reallocations, 3,377,393 allocated and 3,370,721 retained bytes. Current 9a9c695 allocator outputs are final-main-alloc.jsonl and final-baseline-alloc.jsonl; those take precedence over prototype numbers. The 10k-edit plan and layout probes are retained separately.

## Explicit limits

This operates on global declarations. Local, parameter, property-key, arbitrary text and opaque code-pattern rename are outside this export. Same-spelling implicit memberships and caller-dependent/ambiguous uses may reject useful-looking renames. Richer relation ontology and new compound-dimension name editing are not claimed complete.

Arbitrary dynamic-expression equivalence is not proved by recompilation alone. In particular the next local-origin spike is preserving a runtime lookup-literal counterexample: tally(foo) can change from unknown to zero when another rename interns foo, even though its Literal role stays unchanged. That needs a narrow lookup-literal proof; applying lookup-availability checks to all literals would incorrectly reject purely grammatical optional. Root received this limit explicitly. The new local-origin implementation must preserve these global regressions while replacing raw local Syms with authoritative declaration origins.

## Reproduction

Use PATH=/workspace/toolchains/cargo/bin:$PATH, CARGO_HOME=/workspace/toolchains/cargo, RUSTUP_HOME=/workspace/toolchains/rustup, CARGO_INCREMENTAL=0. Tests use CARGO_PROFILE_DEV_DEBUG=0; release probes use LTO=false and codegen-units 16. Use distinct target directories for baseline and candidate; copied workspaces sharing one target can reuse an incompatible fresh artifact by timestamp. login:false avoids the recovered shared exec-server issue. No transport error is counted as a test failure.

The portable package retains baseline/current sources, exact patches/manifests, proof scripts, raw reference outputs, edited/unchanged outputs, failures, allocator results and browser/WASM logs. Earlier exchange/item-basis, typed-history and monitor packages remain untouched in their original locations.

## Main integration checkpoint

The focused global patch applies after sparse inference and the motion inventory. Main passes 425 workspace tests, strict Clippy and formatting. The current cached syntax formatter and typed dimension paths remain intact. This is an intermediate global-navigation/rename checkpoint; the documented runtime lookup-literal counterexample remains under correction in the local-origin follow-up. No claim of complete rename safety is made until that guard is integrated.
