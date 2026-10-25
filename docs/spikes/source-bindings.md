# Source bindings and borrowed runtime codes

`Book` now exposes the latest static flow touching a financial place, the latest flow with a different endpoint/payee key, and the first declared claim clause for a transaction and current place. Results borrow the existing event/part source; the indexes retain identities and structural endpoints, not monetary copies. Their sorted rows are immutable boxed slices behind a lazy `OnceLock`.

The first-clause index counts unique group/place bindings, reserves exactly and emits one flat array. A small reusable group buffer compacts repeated places before growing. This removes a tree entry per transaction/claim place without retaining excess vector capacity. Ordinary books do not build the index during compilation or execution.

## Source semantics

A plain kept occurrence expands runtime templates but declares no static flow. Only its actually written body clauses contribute to these indexes. `WrittenOccurrence::template_end` distinguishes those clauses from copied template parts. A loan origination is a declared debt-to-cash flow. Broad authored-source enumeration remains available for lifecycle classification and runtime metadata.

This distinction follows the actual reference's `index_flows` and `Book::claim_of`: the latter finds the first flow in the acquisition transaction addressing the current claim place, including a zero or unresolved clause. It does not choose whichever positive part happened to post first. Openings contribute static flows; ordinary bare keeps do not. The first-clause index is ready for the remaining claim-report/Available consumer work; those consumers are not claimed complete here.

An inherited template leg also needs its actual occurrence header's code. The law context previously tested only the event's local list. It now borrows the canonical source code view as well, without merging or allocating lists. The shared native/WASM fixture counts 100 USD under the inherited header's code; the unchanged source checks cleanly and counts 100 USD in the actual reference.

## Measured allocation costs

Paired release probes use independently built targets and exact source pins. The baseline is the earlier vector/tree source-index prototype applied to the same integrated kernel, not the Claude implementation.

| 10,000-row fixture | Index allocations before → after | Gross bytes before → after | Retained index heap |
|---|---:|---:|---:|
| Ordinary transfers | 2 → 2 | 1,504 → 1,504 | 128 bytes in both |
| Independent claims | 1,669 → 3 | 837,472 → 281,504 | 280,128 bytes in both |
| One compound claim | 4 → 3 | 1,852 → 1,532 | 156 bytes in both |

Compile and fold allocation/reallocation/byte counters are exactly equal on all three fixtures. Each fixture performs 100,000 initialized latest-source reads with zero allocations. These are allocator observations, not a CPU speedup claim.

Replacing vector headers with boxed slices reduces the prototype's native Book size 1,776 → 1,760 bytes. The index adds 40 fixed bytes relative to the preceding shipping Book without an index. Posting 172, Position 52, Claim 144 and SourceRef 8 bytes remain unchanged.

The 199 paired books retain identical complete Run state and all 3,184 query tables. Separate controls establish the corrected static-keep eligibility and inherited-code behavior; equality of those paired books does not establish every source-sensitive forecast or Available policy.

## Validation and proof

All 736 workspace/all-target tests and 614 serial-kernel tests pass, with strict Clippy and formatting. Tests include an independent 59,049-sequence latest-different oracle, future/same-day source ordering, fully carved headers, zero and unresolved first clauses, 32 distinct claim places across 256 legs, bare and written keeps, and loan origination.

Rebuilt release native/SIMD WASM pass 19 Node tests, 101 complete cross-host query tables, varying/identical forecasts, production Chromium editing/import/zoom and local smart-HTTP Git checks. Eight unchanged example projects check cleanly, including all seven reference-clean projects.

`source-bindings-proof.tar.gz` contains paired source snapshots, original and portable probe manifests, exact pins, all allocation counters, complete paired outputs, reference control source/results and validation logs. This is a completed source-index/API stage; historical watches, explicit unavailable basis, full claim terms and lazy/live forecast policy remain separate unfinished work.
