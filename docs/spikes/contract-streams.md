# Contract occurrence streams

This isolated slice replaces the single-schedule Promise row with contract identity plus independent regular/standing streams. A contract is 64 bytes and its ordinary stream 88 bytes (152 combined; old Promise 168). Existing Event 256, Part 184, Flow 64, Kept 12 and borrowed Declaration 16 byte layouts stay unchanged on this target. A payment header is 24 byte literal/computed/loan data; calendar landings and48 byte uncommon policies use flat arenas. Loans retain direct contract identity and a principal Quantity instead of borrowing a unit from a schedule.

Ordered InputIds bind numeric nodes in the shared parsed Program once per schema/expression. Written occurrences own sparse literal input bindings and, only when needed, a merged conserved Flow. Missing inputs remain omissions, not zero: an unknown item leaves known header money; an unknown header omits its group even with a written override. Named inputs `false`, `true`, `amount`, and `self` are supported; the actual reference rejects `input empty` and commodity names. The VM remains the existing interpreter. Bool source spans and the default-none numeric bound hook support scoped capture; no AST clone or runtime input-name lookup is introduced.

The same Flow evaluates template operands once against pre-post inventory, then posts the header, legs and items. Written items append once and remain unscaled. Rising/indexed anniversary scaling applies to template literals and computed results. Exact fraction/percent/measured shares retain bearing owner through Attribution. Month/year recognition and proration are independent;51.61 prorated January retains the full January 1–31 recognition interval. Standing buys accept bought-quantity or spend overrides and use the existing due-day quote lookup. The existing authored quote index now includes future positive literal source quotes; conversion still selects quotes no later than its requested read day, including a January 14 written / January 15 due payment observed on January 14.

Actual reference controls are independently authored complete projects. Forty-six occurrence controls produce 44 equal retained economic outcomes, one intentional reference anomaly correction, and one reference-rejected syntax accepted as a preexisting rewrite extension. Comparison retains raw engine results; signed computed refunds are normalized by endpoint reversal only for comparison. The reference accepts unpurposed +10 but drops it in occurrence::push_item; this implementation deliberately conserves the 10 movement (candidate 110 versus reference 100), as authorized by root. The unchanged raw source/output is included. The estimate-tail control is rejected by reference parsing; the prior rewrite already accepted it as an empty occurrence. These cases are not counted as supported reference features missing from the rewrite.

Validation: 590 workspace tests, including16 new focused tests; formatting; native and real WASM builds;76 complete projects × 6 queries = 456 complete native CLI/pure Rust/WASM JSON tables equal. Strict Clippy was run and its genuine failure log retained: only 3 unused hint fields from the separately pinned visitor prerequisite remain. Workspace/all-target Clippy passes with `-D warnings -A dead_code`; this is a declared dependency exception, not a strict-pass claim. No input-crate, Cargo, main-workspace or remote writes were made.

Three warmed allocation samples agree exactly in each 1,000 contract workload. Complete balance JSON is unchanged:

|Workload|Allocations before→after|Reallocations before→after|Allocated bytes before→after|Net reallocated bytes before→after|
|---|---:|---:|---:|---:|
|Ordinary|4338→4340|96→104|2867689→2851317|126536→110216|
|With items|7346→6348|113→121|3936265→3887893|479636→463316|
|With deposit metadata|5345→5347|104→112|3562327→3545955|135496→119176|

The composed patch has 72 changed paths:1,683 net production lines (1,677 nonblank), plus1,362 test/fixture lines. This includes the visitor prerequisite and mechanical consumer migrations. This is a substantial feature cost, not an allocation-only change.

## Dependencies and limits

Exact baseline: c51a29b5decc97ba27a0f08d8df65db79126571d plus the frozen shared-calendar extraction and frozen Attribution patch. Both prerequisite patches/hashes are included. The composed stream patch includes the pinned iterative visitor and numeric-hook/Bool-span additions; do not apply those extracted dependencies twice. The full source producer/partial lookup stage remains separate.

A required integration regression is included under dependency-controls/input-not-global. Merely interning an input spelling must not make an unrelated law's `water == water` resolve. Actual reference reports unknown-name; legacyContext in this isolated base accepts it. The pending partial-lookup stage must distinguish a real binding from an interned spelling; no Input global declaration or second resolver is added here.

The header-before-items warning control also retains a known read-frame timing difference: reference warns once; this c51-based candidate warns zero. The existing binder already orders simple header/items correctly; the separate inventory-before/Context stage owns that read-frame correction. Explicit contract legs now follow their implicit header, with an actual reference flow-order control.

Current Posting retains outgoing quantity, owner, purpose and recognition, but discards distinct received money and payee. The engine computes a bought 6 VTI quantity; the retained-outcome oracle does not reconstruct it and therefore does not claim complete arrived-money/payee equality. SourceSite/Posting integration must supply the honest retained consumer boundary. Raw reference flows preserve those fields.

Deadline else/reparations and generic noncontract derived item laws remain explicit existing gaps; they are not silently synthesized. Unknown split components constrained by statements remain the next separately authorized slice. Ordinary sources still use the same fold and solver; this patch adds no second financial simulator.

Apply the pure unified patch from the repository root using `git apply --directory=rewrite`. The portable application proof checks every changed path against its exported source hash, including all new files. Source snapshots are review evidence; do not replace whole current main files with historical snapshots. No target directories or full workspace copies are included.
