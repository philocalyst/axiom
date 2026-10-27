# Selected candidate: borrowed law queue membership (V2)

**Selected patch:** `candidate.patch`, SHA-256 `64da14d571b52acf2710017f66015e1df8f95819b801e3e53e698c3cfebf2351`. Production changes are **+14 physical /+14 nonblank lines**; tests add458 physical lines plus two cfg-only module declaration lines. Main remains untouched and clean at c8ecce763e527b45f2b5cfc2dee09e34b50b0d2a. The isolated source is `/tmp/axiom-queue-candidate/crates/kernel`. This is a bounded asymptotic optimization with approximately equal source complexity, not a source reduction or a solution to the half-size target.

The old project-level Post router scans every pending task before inserting each distinct law. The candidate borrows only this event’s completed, sorted endpoint Law-task slice and binary-searches its existing reverse `(rule, subject, watched place)` order. Within an endpoint, sorted owner bindings make the last eligible `(rule, subject)` sufficient to retain the first eligible Post binding. Earlier ancestor, sibling and Flush/Post tasks stay outside the borrowed slice. A shared `task_order` defines sorting/searching. It adds no retained index, marker array, amount cache, framework or financial state.

The old manual compaction loop becomes standard Vec::extract_if over the newly sorted endpoint suffix. Selected V2 skips this work when that suffix has zero or one task: no duplicate is possible. V1 omitted this length guard and is preserved separately with its exact source, patch, optimized library/drivers and measured results.

## Measured optimized behavior

Both matched direct core drivers use the same compiler/flags/dependency closure. The baseline links root’s frozen current optimized library6e06e303…; candidate links the selected V2 library. Processes are pinned to CPU0, one Rayon thread, one warmup per fixture/variant and six alternating paired repetitions. No other compiler/agent work ran during timing. All84 large-workload runs match complete Run hashes, posting/effect counts and exact tallies.

| Project laws ×64 receipts | Baseline fold, s | V2 fold, s | Fold speedup | Whole-driver speedup |
| ---: | ---: | ---: | ---: | ---: |
| 1000 | 0.093171 | 0.033189 | 2.81× | 1.31× |
| 4000 | 1.126284 | 0.135574 | 8.31× | 2.44× |
| 8000 | 5.647908 | 0.268543 | 21.03× | 5.10× |

At8,000 laws, the fold improves21.03× and the matched direct process improves5.10×. The latter includes parsing/compiling and formatting/hashing the full512,000-effect Run. This is not an actual candidate CLI benchmark, a universal speedup or a100× result. V2 scoped-law controls have baseline/candidate fold ratios1.013×,1.046× and0.995× at1k/4k/8k laws. Earlier actual shipping-CLI baseline scaling remains separate in REPORT.md; no baseline-CLI/candidate-driver ratio is claimed.

The old scan’s source-derived count for the synthetic source is64×(R²+2R) task inspections. This is a mathematical derivation, not an instrumented production counter. Actual measured scaling corroborates the repeated-work hypothesis. A private integer binary-search illustration was removed from shipping tests because it would also pass the old production queue.

## Ordinary controls and memory

Eight alternating small-workload pairs use one internal warm evaluation and8192 plain1-motion evaluations,2048 plain64-motion evaluations, or1024 evaluations of each1-law×64-motion control per process. Complete final Run hashes and amounts match on every process. Timings below are medians of per-process batch means.

| Control | Baseline, µs/fold | V2, µs/fold | Candidate change |
| --- | ---: | ---: | ---: |
| plain-1 | 1.527 | 1.567 | +2.67% |
| plain-64 | 66.524 | 65.764 | -1.14% |
| global-1 | 156.119 | 146.873 | -5.92% |
| scoped-1 | 151.940 | 153.196 | +0.83% |

These small changes include scheduling/code-layout variance; zero ordinary-path regression is not claimed. The plain no-law path cannot execute queue routing, so its variation is not attributed to extract_if. V1’s two batches showed law-bearing small increases of0.7–5.6%; V2’s global/scoped small controls improve that bounded result without losing the large-workload gain. V1 and V2 data remain separately pinned.

Three warmed allocation samples for each of plain/scoped/global evaluation match the current frozen debug baseline exactly, including allocation/reallocation/deallocation counts and bytes. Plain16-motion evaluation uses8 allocations/0 reallocations and10,248 allocated bytes. Scoped/global1000-law×16-motion evaluation each uses12 allocations/25 reallocations and2,399,064 allocated bytes. This is equality, not a memory-reduction claim. No retained Run/Book/Continuation fields or financial row layouts change. Extra routing state is only a slice-start offset and optional key on the stack.

Measured public layouts match exactly: Book1912, Event272, Part192, PaymentHeader60, Attribution20, Posting172, Realization160, ClaimSource136 and Claim144 bytes, plus recorded Day/PurposeFrom/Purposed/Against/BankId sizes.

## Semantic validation and invariants

Selected V2 passes209 parallel kernel tests and209 serial kernel tests. Two new tests retain the old test-only routing algorithm and an independent exact copy of its old sorting closure and compare raw task frame fields/order across128 owner/date/covered-window combinations times five triggers, including same/distinct endpoints, household/distinct owners, scoped/global laws, first-inactive/later-active and multiply eligible temporal intervals, plus an unsorted ancestor/sibling/Flush/Post prefix. A second test compares complete queue_rules output through actual purpose projection. Existing cancellation, continuation, rollback, causal read-phase and subscription tests remain unchanged and pass.

Against root’s CURRENT frozen dd263 debug baseline (SHAcf6789…), all128 complete financial/source snapshots and2176 complete report tables match exactly, including full Debug Run state and source identities/metadata, compiler facts and diagnostic order. No financial or source normalization is performed. Cold/prepared table equality is checked inside each probe. Strict kernel Clippy with-D warnings and rustfmt--check pass. Root will run the complete workspace/native/WASM/browser gates once after reviewing and applying this patch; those complete gates were not rerun here.

The borrowed-slice proof relies on existing construction rules:

- governance.rs:257–317 handles global rules and continues; nontimed global bindings go only to the owners index with nonzero bound owner/household subjects. Scoped endpoint bindings are separate Rule IDs at347–383. Owner lists are sorted/merged at414–432.
- Each Rule has one Trigger, so earlier Always/Spend tasks cannot have the same Rule ID as Post. Purpose-piece and Spend direct queue_binding calls cannot route a project-level Post binding under this governance construction.
- fire assigns each new MachineEvent index from events.len at laws.rs:832–839, then queues rules once after successful posting at881–887. Ancestor/sibling event identities differ. The new lookup excludes all earlier stack tasks regardless.
- Each endpoint is sorted before visiting the next. At most two endpoints exist, so the completed first-endpoint range is sorted, Law-only and belongs to this event/trigger. Global Post frames use watched=None; scoped watched places remain distinct.
- First eligible temporal interval wins for project Post bindings. An inactive earlier run cannot suppress a later eligible one; binding.from/until enter subscription signatures (laws.rs:276,296–297). Internal-boundary and covers-overlap rejection stay before recording eligibility. Execution order, source anchors, owners, amounts, source-rule order, derived child/sibling order and cancellation checkpoints stay unchanged.

Deleting all endpoint compaction was rejected: global owners also route In/Out and other nontimed triggers (governance.rs:308–315). Disjoint temporal runs can both overlap one covered Event. The new first-eligible-key optimization intentionally matches the old Post-only scan, while non-Post rows retain the existing unstable-sort winner followed by dedup. Broadening that policy or dropping compaction could change interval/signature identity.

## Evidence and bounded scope

Source/binary pins, exact commands and raw observations are under final-source-pin.json, source-cost.json, build-evidence/, proof-evidence/ and release-evidence-v2/. The v1/ directory and release-evidence/ preserve the earlier +12-line variant separately. The original immutable shipping CLI SHAaf8534… and frozen baseline libraries remain untouched. No Cargo/shared-cache build or main edit ran. The candidate reuses pinned dependency closures in direct rustc builds, with at most one compiler and two codegen units (optimized kernel uses one).

Two development errors are retained: an ambiguous usize in the discarded private illustration, and a copied baseline driver missing executable mode. Copymode corrected the latter before any successful V2 timed run; artifact bytes stayed unchanged. Neither was a production semantic failure.

V1/V2 hash-verified private archives and cleanup records preserve unique proof bytes while freeing limited /tmp space. verification-summary.json and evidence-manifest.json describe the final selected boundary.
