# One consuming suffix parser

The independent patch replaces `compound_tail`'s validation pass followed by `tail`'s second grammar pass with one consuming `Peekable` token iterator. `TailPolicy::Component` retains strict missing/unknown suffix rejection; `Ordinary` retains the existing leniency used by openings and non-arrow controls. Arrow flows already used the strict component policy; that policy is preserved.

The compiler now consumes party/object/date operands once. A party named `planned` cannot also change the event mode; a party named `basis` cannot overwrite an earlier basis clause. Basis quantities are parsed and their unit reference emitted once. No new AST, retained source journal, evaluator, dependency, runtime allocation, symbol namespace or text reparsing is introduced.

## Actual source-backed corrections

Reference source `crates/syntax/src/flow.rs::clauses` consumes each clause's operand via `then`, and `for_what` consumes `For::Whom(Name)` as one operand. The archived actual reference executable is pinned in `raw/manifest.json`; every original source and stdout/stderr is retained.

* `for planned`: reference posts a clean 1 USD checking balance. Old rewrite incorrectly changed the source to Planned and omitted it from history. Candidate posts 1 USD.
* `for since` / `for via`: reference is clean. Old rewrite revisited the party token and emitted a missing-date / missing-counterparty error. Candidate is clean.
* `#groceries of planned`: reference keeps the purpose object and posts 1 USD. Candidate preserves it without mode capture.
* The exact token-lot fixture is in `sources/after/crates/kernel/tests/fixtures/tails/basis.ax`: one TOKEN quoted 3 USD, with written basis 2 USD `for basis`. Actual reference lot cost is 2 USD; old rewrite reset it to 0 USD. Candidate retains 2 USD. Reference and candidate registers each show one 1 TOKEN movement and 1 TOKEN ending balance. The regression asserts the actual parcel cost plus typed register Amount/Balance cells, and unchanged source fixtures are included.
* Party spellings planned/basis/since/via/for can be renamed without creating or removing a financial movement. The kernel test recompiles those real edits and checks the balance.

Nine reference-clean controls now pass in the compiled candidate CLI. Two initial exploratory cases used `#gifts`, which this reference does not declare; their rejection outputs remain explicitly excluded from successful parity evidence. Initial reference register calls omitted required TARGET and produced usage errors; these are preserved but not counted. Successful `register wallet` / `register checking` calls are pinned separately.

## Validation and costs

* Exact formatted final source: **634 workspace/all-target tests passed, 0 failed** (80 target summaries), including 23 actual protocol cases; strict all-target Clippy and formatting passed.
* Across 17 original books, complete canonical tape, definitions, Run debug state,544 full typed tables and82 family-addresses rename outcomes compare exactly to the direct-known baseline. No symbol/span/cell/error/edit normalization is used. `raw/comparison.json` pins both observed files; the earlier source-only direct-known archive contains the identical full baseline output set. Working evidence retains both sets independently.
* Snapshot allocation, reallocation, allocated-byte and retained-byte counters are unchanged on all 17 books. No isolated CPU timing improvement is claimed. Structural removal of the second scan and duplicate basis parsing is independent of timing.
* **Production source grows 2 physical/nonblank lines** after formatting, because explicit policy and missing-operand/error handling offset deleting the second function. This is a correctness/work improvement, not a line-count win. Tests add 130 Rust lines plus 11 fixture lines. No source-size ratio improvement is claimed.
* No separate serial/release/WASM sweep is claimed for this source-only compiler change. Combined-parent validation may extend these checks.

## Scope and integration

Baseline is the frozen direct-known patch `09f16fb5318a512aef22e275b438d2758c43e5d66c2d53b3373c0d45963260bd`, now integrated by the parent. The delta changes only `compile.rs`, a new test and two new fixtures; existing fixture bytes are untouched. Main was never edited. `source-pin.json` holds exact before/after source hashes. No binary or Cargo cache is included.

Duplicate-clause policy, supported suffix vocabulary and reference-only clauses are not generalized in this patch. In particular, retaining ordinary leniency is a deliberate compatibility choice rather than a claim of complete reference grammar equivalence. The next separate compiler source reduction is to emit property uses at their actual declaration parse site, removing the semantic child/property rescan in items while preserving necessary forward declaration/precision staging.

## Integrated parent check

The parent merged the consuming parser with sparse observed operands, preserving their pending-parenthesis validation and unit bindings. On that combined source, all655 workspace/all-target tests pass, including23 LSP protocol tests, with strict workspace/all-target Clippy and formatting clean. The sole merge conflict retained the unknown-component validation and routed its suffix through the consuming parser. These checks do not broaden the archived allocation/cross-host claims.
