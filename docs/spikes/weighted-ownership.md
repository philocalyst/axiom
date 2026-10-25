# Static weighted financial ownership

The candidate compiles one exact effective-share closure, then projects supported owner views from the original immutable ledger. `Book::owner` remains a primary legal/routing label. Dated household membership remains in governance. There is no second holdings journal, dated-title extension or floating-point ownership calculation.

Baseline: main HEAD `5e6feea8f80a063f83d46963a1948bdd5b571e74` **plus the frozen dirty computed stage**, full source checkpoint `4aebe9fdd76067df7ad34b2436014c96c2f0ef4dac618f4ab491fc7ed8e5f0d8`. `baseline-source.json` records all 244 original source files and dirty status. Isolated kernel checkpoints are `base:6953ca144db75701bd75304c0627f96bad1edda6351404ffb96402a0af36b990` and `candidate:3351d2b480eeef24bf76caf021ecdcb608e37bcd2aff8d58f4b55e8497cffbac`. No main source was modified.

Apply `01-ownership-index.patch`, then `02-owner-projections-cli.patch`. They replay exactly to all seven changed files; `patch-replay.json` pins the result. The independent complete-key/index-sort Lots changes are deliberately outside this baseline. Integration must keep their order/index iterator and adapt the small financial projection hunk around it.

## Actual reference boundary

Pinned reference CLI SHA256 `553f353fbf647fa5211886f47f3fcbceed5059cad991121f273a04a9f7aeaf45`. Final controls cover 15 books and 182 calls: 11 valid books, four intentionally invalid ownership declarations. All source, commands, exit codes, stdout/stderr and initial invalid fixture iterations are retained.

Reference `engine/src/owners.rs` composes static declaration edges, multiplying along paths and summing terminal owners. Reference `plan.rs:300` allocates rounded cumulative boundaries, with the final owner receiving the remainder. The candidate stores reduced `Ratio<i64>` shares, matching reference limits; checked arithmetic widens to i128 before reduction/narrowing. This avoids rejecting a representable sum merely because its unreduced LCM exceeds i64. Overflow and cycles leave dependent title empty with diagnostics. Concrete title properties are read separately from inherited kind-role constraints such as `owner taxpayer` on 401k.

Owner rows use lexical entity path, matching reference entity order rather than rewrite interner IDs. A nested two-path 100-unit holding splits 62.50/37.50. Three equal owners split two cents Jordan1/me0/pat1. The reference register assigns the first incoming shared cent to me, the second to Jordan; zero-valued owner rows remain visible. A query beginning at the second posting retains the original allocation boundary and source metadata.

`Scope` borrows the book, selected owner and report day. It allocates native units through existing `allocation::cut`, then conversion/recognition uses the ordinary projection. Register uses existing physical History before/after values. `MovementShares<K>` holds only report-local signed cumulative boundaries; `change_at(scope,title,key,delta)` separates financial title from position identity. Forecast/limits integration can distinguish Account from canonical Claim(owner,party,direction) without manufacturing a tab symbol or another ledger. Each caller must preserve the reference's eligible counted stream before applying display/range filters; bootstrap policy eligibility is distinct from display filtering.

Reference Lots allocates each tracked quantity/basis. Actual shared-security control leaves 8 shares/basis80 and reports me4.8/basis48, Jordan3.2/basis32. **Reference Gains only filters financial membership and displays the full disposal in both owners' reports** (2 shares/proceeds30/basis20/gain10); the candidate preserves that limitation. Physical debt/spending display signs and report schemas already differ between rewrite and reference; scoped controls explicitly map named financial columns and document those signs. They are numerical controls, never labelled raw reference table equality. Typed diagnostic codes/layout remain the rewrite's; identical diagnostic serialization or arbitrary invalid-source fallbacks are not claimed.

## Proof

- 468 workspace/all-target tests pass serially; strict workspace/all-target Clippy and formatting pass. Nine new integration tests plus one arithmetic boundary test cover exact closure, signed conservation, cumulative register rows/metadata/query ranges, native FX, static title, dated household membership, cycles and overflow.
- 77 existing books: **1,232 raw unscoped tables, complete Run Debug output and tracked inventories are byte-identical**. No fields or storage are excluded.
- 12 accepted new books: complete Runs and inventories are byte-identical; ownership projection does not change economic execution.
- 48 scoped numerical controls match actual reference financial values. Full original tables/metadata remain available. Seven real CLI calls verify `--for`, fractional Owner labels, register cents, native FX and explicit forecast refusal.
- A full 10,000-row Lots table also matches raw bytes exactly.

The CLI exposes global `--for` through existing supported Query owner views. Nonfinancial Check ignores scope. Forecast currently returns explicit Unsupported; the forecast policy stage is integrating `Spec.owner` through this Scope. Owner-scoped Budget remains an existing Unsupported boundary until the separately coordinated budget/limits usage adapter consumes the canonical counted stream. This patch alone does not claim full owner-scoped forecast/budget/claim-recognition parity.

Original failures remain: inherited kind-role misread as title; a query struct-literal parse mistake; an initial checker column map reversed Gains basis/proceeds; cost-probe input path and source-label Clippy mistakes. None were financially normalized into a pass.

## Cost of the feature

**+541 physical production lines / +526 nonblank lines**; not a line-count reduction. `Book` grows 1224→1272 bytes; Position and Run layouts are unchanged. The compiled index adds retained heap of 328B on ordinary 10k transfers, 424B on weighted/nested books, and 3,952B on the family book. Compile allocations ordinary112→124, weighted124→133, family2513→2585. `costs.json` includes all exact allocation/reallocation/allocated/deallocated bytes and final source checkpoints.

Folding allocations/bytes and all four unscoped query allocation/byte/hash records are exactly unchanged across all five allocation books. Ordinary 10k transfers stay **8 allocations / 2,685,612 allocated bytes** in the fold. Scoped Flow can allocate a temporary endpoint boundary map; this is additional projection work for the new financial scope and is not hidden as a storage saving.

One final idle CPU0 batch: six alternating pairs, seven samples per invocation, 96 invocations, 12.57 seconds. These are observations, not a speed claim. Compile weighted15.92→17.74µs (+11.4%), nested17.70→19.65µs (+11.1%), family2.772→2.775ms (+0.13%), ordinary10k9.617→10.135ms (+5.38%). Folds range −3.0% to +0.52%.

Unscoped complete-query costs are material: weighted Balance0.158→0.172µs (+8.7%), family Lots27.11→31.16µs (+14.9%), ordinary10k Register2.111→2.439ms (+15.5%), tracked10k Lots4.146→4.611ms (+11.2%). Original source/binaries/timings are frozen. Root authorized one separate identity-path follow-up; it must preserve this evidence and choose the identity/selected projection boundary once per query, keeping the complete-key/index-sort Lots iterator rather than adding an alternate query engine.
