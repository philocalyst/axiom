Negative arrow-payment literals are rejected with an InvalidAmount diagnostic before an event can post. A refund uses the opposite arrow and a positive quantity. The guard covers incoming/outgoing headers, an amount before the arrow, deferred literal payments and either explicit exchange side. It does not reject negative results globally.

This independent delta is based exactly on 1c9ad7a370e290aa385764a7c4538485e6ff4700, alongside the separately frozen promise/template patch. Only compile.rs, our rewrite economics proptest generator and a new four-test boundary suite change. The generator swaps source/destination for a negative sample and prints its absolute quantity, preserving identical signed economics, overdrafts and cash/inventory conservation. No reference fixture or assertion is edited.

Explicit accepted/rejected boundary:

* Negative literal quantity in an arrow payment: rejected, matching actual reference syntax. Reversing endpoints represents its direction.
* Signed opening fragments: retained as the explicitly authorized rewrite extension needed to seed overdrafts; the reference rejects them. Its existing economic test remains unchanged.
* Signed assertions, positive subtractive items and positive percentages: retained and reference-clean.
* Declared unary-negative expressions and computed adjustments: remain outside the literal guard. Existing computed parameter support exceeds reference journal syntax and remains an extension. The separate existing computed contract-header gap is exposed rather than hidden: reference `(-12 USD) monthly` posts a reverse adjustment; rewrite still accepts but ignores that computed header. This patch does not claim to repair it.
* Negative claims, negative items and negative rates already rejected before the patch; their existing behavior is retained. Negative opening and all non-arrow contexts use their existing grammar and validation.

Proof retains 17 complete authored programs with actual reference, pinned before and candidate check/balance/contracts/register/flow/claims results. No newly rejected program was reference-clean. Successful source forms and intentional extensions retain their complete before/candidate JSON. Actual WASM Ledger, native CLI and pure Snapshot API agree on all six full query results for every program (102 full tables), with revision unchanged.

Validation passes 504 workspace tests, including four new syntax/economic boundary tests and the original overdraft conservation property; strict workspace/all-target Clippy; formatting; native and actual wasm32 builds. Existing signed-opening tests are unchanged.

Allocation proof uses identical 10,000 positive authored payments, one warmup and three agreeing samples. Snapshot construction and forced Run produce exactly the same counters before/after: 137 allocations, 58 reallocations, 9,630,320 bytes allocated, and -336,340 bytes net reallocation change (shrinking). These are allocator counts, not timing or peak-memory measurements. The complete 5,224,686-byte register JSON is byte-identical, SHA256 7b42217e429ac2c1ebc38be5a3fa8a6d0dba3ae57bf02d163119a42c9902268d. Output serialization occurs outside the measured region.

There are no dependency, public API, row-layout, or parser framework changes. The portable pure unified patch has three paths. Its package contains exact affected before/after source, full baseline source pins, reference/before/candidate outputs, allocator probes/data/full register JSON, actual WASM comparisons and validation logs. Targets, dependency trees and binaries are excluded. Application verification checks and actually changes all three paths, then compares exact final source hashes. Main and all previous frozen stages remain untouched.
