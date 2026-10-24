# Claim recognition from canonical financial facts

The isolated candidate implements claim recognition through the existing conserved component binder and one borrowed projection of Claim, Posting, Settlement and WriteOff. It adds no recognition journal, invoice evaluator or retained amount cache. Main was not edited. The focused patch is `claim-recognition.patch`, against main `7da4234134a3170055057febd4253609bf1cd123`; the later input-preview consumer migration is a separate zero-net-line `input-inventory-accessor.patch`.

This is a financial feature port, not a source-size or performance optimization. Production changes add 1,088 and remove 230 physical lines, net **+858**, excluding cfg(test) modules, maintained tests and proof instrumentation. The additional shared input accessor has zero net lines. The compiler, inventory and rule integration costs are included; no file is hidden as consumer glue. `line-delta.json` gives the complete accounting.

## Canonical model and behavior

`ClaimOrigin` distinguishes Source (including covered support), Opening, and Generated { contract: Sym, recognized: Day }. `made` remains the actual recording/discovery date. A generated claim therefore retains its contract directly and can recognize on January 1 while discovered on January 17. `Claim::measure()` exposes that support without reconstructing source text, codes or hash anchors.

`PostingCause::{Source, Derived, Settled, Returned}` replaces the ambiguous optional anchor without growing Posting. `Posting::source()` supplies canonical lifecycle source identity; `cause.parent()` supplies a genuine causal parent. Settlement stores ClaimId, PostId and its signed amount once. WriteOff stores ClaimId and its existing change metadata. Accessors require Run context to obtain canonical rows, source identity and dates; removed duplicate anchor/day fields are not retained as compatibility aliases.

`recognition::project(book, run, Fact, &mut Pieces)` projects one canonical fact. `Run::purpose_pieces(book)` traverses the same projector with one reused SmallVec buffer. Piece carries purpose/object/owner, Measure, direction, physical boundary endpoints, take-back state and audit provenance. Four pieces fit on the stack; larger distinct-purpose fanout may spill. This transient buffer is not a stored ledger. Purpose laws, their totals, Flow, Budget and purpose explanations share this logic. Cash books recognize allocated payment shares; accrual books recognize claim creation and waiver take-backs. Both retain the payment's own residual. A purposeless claim does not overwrite an explicit payment purpose.

Physical account/owner/contract rules fire once per source motion, separately from projected purpose bindings. Claims themselves are physical obligation facts visible to owner rules; gross owner in/out totals include both claim and payment. A take-back updates totals without firing an additional positive purpose law. Opening claims seed reports but fire no opening laws. Settlement reopening occurs before return laws read state.

Nested claim amount rows are lowered to flat existing Parts and use Flow::bind. They preserve individual purposes, objects, codes, units, anchors and locations. A headerless exact-item invoice permits independent units without summing unlike amounts. Explicit headers retain the existing conservation checks. No second parser or summing invoice evaluator is introduced. Whole-payment matching uses a transient compound context, so a 3,100 receipt split into 3,009.80 bank plus 90.20 fee chooses the 3,100 claim over a competing 3,009.80 claim. It is scoped to the actual parent/source legs and restored after errors. Exchange receipts do not numerically settle claims denominated in another commodity.

## Independent reference evidence

The original frozen proposal's 46 sources and raw reference output are retained. The reference is documented as `fed4762467258d6f8be8957c4f4d894fd57c1b59`; this archive has no .git, so relevant source hashes and actual CLI binary SHA256 are included. All **44 accepted cases** match measured purpose-law effects and purpose Flow totals after two explicitly enumerated corrections. The two covered-owes cases are reference-rejected, not parity successes.

Deliberate corrections to measured reference anomalies:

* Returning a cash payment reverses recognized totals but does not fire a duplicate positive receipts effect. Original raw reference records +300 twice; candidate records the original +300 only.
* Generated accrual claims appear in Flow. Reference fires the claim's January/February laws but omits the corresponding report rows; candidate reports the same 2,000 recognized by those laws.

Independent additional captures cover claim-place opening/all, mixed-unit items, statement adjustments, partial item allocation, fee matching, ordinary outgoing due dates, exchange receipts and rejected forms. The family explicit-net invoice (header 2,950, first carved item 24,800 followed by deductions) is rejected by actual reference with split-imbalance. Candidate now rejects it atomically instead of silently ignoring its body and creating a 2,950 liability. An ordinary outgoing flow with a due date creates no reference claim; the old rewrite's invented receivable is removed. An exchange of 200 EUR for 240 USD does not settle an existing 120 USD claim in actual reference; the prior numerical cross-unit settlement is removed.

The reference parses code amount syntax but does not implement historical code amounts: bare ^invoice fails flow-amount, ^invoice[USD] fails end-of-line, a percentage of ^invoice fails type-mismatch, and a purpose-indexed code fails param-lookup. The actual `up to` numeric amount control succeeds. All five raw checks are retained under `code-amount`; no historical invoice lookup policy was invented.

Two-owned-party obligations expose further reference owner/direction anomalies; raw captures are retained and no exception flags emulate them. This implementation preserves the rewrite's consolidated-owner report boundary. Clean tests are not a claim that all source constructs or all original projects have reference parity. Unknown-before-all gaps, unsupported ranged owes, and unsupported amendment/formula constructs remain outside this feature.

## Complete output comparison

`book-comparison.json` covers **132** cases: the prior 70-case matrix (including every one of the 17 projects in docs/audit-examples.json), 46 proposal sources and 16 independent extras. Every case retains complete baseline/candidate Run Debug, normalized canonical rows, 16 complete query tables, diagnostics and forecast JSON. No original source was rewritten or its expected assertions relaxed.

Raw Run Debug necessarily changes with typed PostingCause, direct IDs and enriched claim origin. The separately documented canonical comparison normalizes only that representation migration: removed settlement/write-off metadata is derived from Run, PostingCause becomes its parent, and newly retained claim owner/object/origin are omitted. All other Run fields, their ordering and monetary data are compared. This normalization does not hide changed amounts, purpose effects, residuals, history or diagnostics.

Across the 17 projects, **9 normalized complete Runs and 8 complete table sets are identical**. The complete changed-row/provenance/diagnostic enumeration is `project-changes.json`:

| Project | Canonical/table change |
|---|---|
| 02-household, 05-family, 06-investor, 08-expat, 10-budgeter | Complete canonical Run and all tables identical |
| 04-freelancer | Nested claim slices change anchors/history/settlement identities; all economic balances and report cell values remain identical; balance/claims/agenda provenance changes, plus purpose explanation rows |
| 07-landlord | Canonical claims, settlements, purpose effects, postings/tallies/history; Flow/tax/why change; economic holdings unchanged |
| 09-shared | Complete canonical Run identical; Flow changes from applying canonical claim payment recognition and residual purposes |
| 11-sam and v4-sketch | Previously dropped nested 800 claim is retained: halcyon receivable 3,000 → 3,800; associated source effects, tax, claims and provenance change |
| explore-v5/01-agency | Nested amounts/opening claims and their effects/reporting retained; five opening Unsupported errors removed; six named receivable residuals increase by the exact previously lost items |
| explore-v5/02-family | Reference-invalid itemized 2,950 bill rejected atomically; its invented liability disappears and one conservation diagnostic appears |
| explore-v5/03-triplex | Shared purpose recognition changes effects/tallies and Flow/tax/why; economic holdings unchanged |
| explore-v5/04-nomad | Opening claims/settlement provenance and Flow change; two opening Unsupported errors removed; economic balances unchanged apart from an explicit zero claim row |
| explore-v5/05-budgeter, 06-family-addresses, 07-relators/employer | Complete canonical Run and all tables identical |

The project JSON preserves every changed amount and row, including explicit zero rows and anchor/location-only changes. The original project corpus still has pre-existing diagnostics. No claim of 17 clean checks or 17 unchanged complete Runs is made.

## Validation and actual costs

Final candidate: **404 workspace tests**, strict workspace/all-target Clippy, fmt check; **6 actual Node/WASM maintained tests** including a shared authored fixture read by native Rust and JavaScript. Native/WASM comparisons agree on **2,112 complete tables, 132 complete diagnostic sets and 132 full forecasts**. Continuation proof compares complete observable Run/history/claims/settlements after a shared prefix and repeated worker branches. Invalid itemized claim rollback preserves the prior claim and its sole history change. These proofs are against this pinned baseline, not the later integrated adaptive-storage/computed-source tree.

Actual compiled layouts:

| Row | Native baseline → candidate | WASM baseline → candidate |
|---|---:|---:|
| Event | 256 → 256 | 240 → 240 |
| Posting | 140 → 140 | 140 → 140 |
| Claim | 112 → 128 | 96 → 116 |
| Settlement | 72 → 32 | 72 → 24 |
| WriteOff | 76 → 64 | 76 → 60 |
| Promise | not separately measured natively | 188 → 192 |

The typed generated contract identity fits the existing ClaimOrigin payload and adds no further Claim growth. `profile/native-allocations.json` and `profile/wasm-allocations.json` contain actual cold compile, warm compile, complete fold and 32-path forecast allocation/retention measurements. Native additionally measures prepared continuation and worker clone. Row layout is not used as a substitute for retained-byte measurements.

Ordinary 10k flow fold: native 21 allocations and 3,411,756 retained bytes unchanged; WASM 21 allocations and 3,091,540 retained bytes unchanged. Both allocate 96 extra fixed scratch bytes during the fold, released before the returned Run; there is no per-posting allocation. Prepared continuation retains that additional fixed scratch. Native 1,000 unpaid claims retain 16,384 extra bytes; 1,000 paid claims save 24,576 bytes; 250 paid-and-returned claims save 16,384 bytes. WASM equivalents are +20,480 / −28,672 / −19,456 bytes. Nested-item memory grows because 250 formerly truncated claims now retain 500 correct slices. All fixture counts and forecast costs are retained explicitly.

One original baseline allocation log was rejected after detecting shared Cargo artifact reuse (its alleged baseline Claim size was the candidate's). The rejected log is preserved. Final allocation runs use separately named tests, forced source timestamps, explicit manifests, separately retained runner hashes, variant tags and independently verified baseline/candidate layouts. No result from the rejected log is reported.

One coordinated idle window used single CPU 0, 3 alternating pairs, 7 samples per call and 3 iterations per sample. These are complete whole-book compile/fold measurements with warm shared parsed Sources, not a synthetic map benchmark. Original raw samples and binary hashes are `profile/timings.json`:

| Fixture | Fold ms baseline → candidate |
|---|---:|
| Ordinary 10k | 31.491 → 32.625 (+3.6%) |
| 1k purpose-law flows | 2.290 → 2.487 (+8.6%) |
| 1k unpaid claims | 0.056 → 0.358 |
| 1k paid claims | 0.388 → 0.640 |
| 250 paid/returned claims | 20.327 → 22.187 (+9.2%) |
| 250 nested invoices | 0.019 → 0.281; now twice the claims and correct law boundary |
| Actual freelancer | 1.712 → 2.031 (+18.7%) |
| Actual budgeter | 1.444 → 1.425 (−1.4%) |

These measurements show the cost of the new semantics, not a speed improvement. Claim creation now performs the required physical rule boundary; nested invoices retain and project facts the baseline dropped. Even the ordinary case has a small measured regression; this is an explicit integration tradeoff, and no further timing rounds were used to select favorable results.

## Integration boundaries

Root must merge focused changes into the newer tree, preserving adaptive cash relief/arrival/consume and deferred parcel columns. The claim slice does not replace those algorithms. Preserve the newer Flow::bind Book/evaluate callback API through the candidate's bind_flow wrapper. Optional RuleFrame source contexts need the existing source-event fallback for purpose/owner/covers; purpose Focus is only present for law bindings. Preserve current forecast grouping and use the same canonical projector for counted history. The later input inventory preview uses Posting::source(), not an optional-anchor compatibility field.

The portable source archive includes the two exact source workspaces, proof-only instrumentation, shared fixtures, all authored books/reference captures, probes, raw output and a root-relative reproduction script. It excludes targets, caches, compiler/probe binaries and credentials. Original measurements retain their provenance; reconstruction verification does not rerun timings.
