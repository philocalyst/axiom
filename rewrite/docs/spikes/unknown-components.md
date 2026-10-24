# Unknown split operands: frozen core

The conserved Flow program now retains observed split-leg holes and resolves them from independent statement evidence. A known budget alone never supplies an observed amount. Known siblings can post while a hole remains unresolved; a fully materialized budget mismatch rolls the whole group back. Solved zero retains its posting, source identity, control eligibility and register row.

The source is frozen at `/workspace/axiom-unknown-split-spike`. Its exact baseline is the 302-file root stream-integration checkpoint plus Cargo.toml and Cargo.lock (304 hashes in base-pin.json), including the frozen partial resolver and Stream stage. Main was never edited. The patch is pure unified format; new-file additions use /dev/null, avoiding the earlier git-header metadata problem.

## Representation and boundaries

- `Amount::Hole(unit)` retains the actual Part. `Part.mode: Option<Mode>` gives a genuine component override; None inherits the runtime header, including planned occurrences. Parentheses on computed items remain expressions.
- `Operand::Header(EventId, Main|Received)` and `Operand::Part(PartId)` address actual fields. EventId follows canonical event sort. The checked IDs are extracted identically from financial API04, not a competing source registry. Financial SourceSite lookup can map PartId through its contiguous source offset later.
- One sorted shared slice of `SolvedOperand { operand, quantity }` is the only persistent solution storage. ResolvedProgram returns ephemeral Cow<Event> compatibility views; Parts read the same sparse slice. No Book/Part copy or retained replacement Event duplicates the solved Quantity.
- The shared binder returns known motions, typed observed holes and an affine residual descriptor. The cold inference pass uses that descriptor's actual budget and endpoints with the existing linear solver. It does not run another financial fold. Per-place opaque knowledge blocks unsafe running-balance constraints; the existing stronger causal inventory guard remains in force across unresolved sources and possible law effects.
- Header unknown state distinguishes Main and Received and retains resolved-hole origin, allowing a proved zero to remain different from an authored zero or an unresolved placeholder. Source-compatible header quantity fields still carry the unit behind this explicit unknown state; unresolved placeholders never enter posting. Parts hold Hole(unit), without a numeric placeholder.
- `Book::authored_sources()` is one borrowed traversal of actual header/Part declarations, including written Keep bodies and excluding idle templates. Controls uses it for child-code classification and early returns. Financial provenance can reuse it. Its private early-source adapter does not pretend to bind an eventual exchange.
- Observed holes are accepted for arrow amounts and authored split legs. Reference-rejected pending unknowns, openings, assertions, ordinary items and contract/template inputs are diagnosed. Existing expression and signed-opening extensions remain intact.

## Verification

- 17 focused unknown-component tests pass.
- Final full kernel: 518 pass, 3 known baseline source-producer failures. Final full workspace: 639 pass, the same 3 failures. They are the buyer endpoint, local receiver rename, and parameter-key capture regressions already reproduced by root before this slice and fixed in its later producer integration. Exact failures are retained.
- Formatting passes. Strict workspace Clippy reports only the frozen visitor's three unused fields. Workspace/all-target Clippy with exactly `-D warnings -A dead_code` passes. This artifact does not claim an exception-free strict pass; the later producer consumes those fields.
- 39 complete projects produce 234 exactly equal native CLI / pure API / real WASM tables. Nothing, including source paths or revision metadata, is removed. Every host uses book.ax.
- Actual reference CLI output from 156 commands is retained for all 39 projects, including rejected syntax and failed missing-price probes. 31 have equal check success and retained exact balance facts. Report JSON formats and diagnostic wording differ and are not called equal.

The eight differing reference outcomes are explicitly classified: the required known-end partial-exchange gap; a stronger full-rank two-hole solution; correction of the reference's inferred-arrival-zero anomaly; two existing syntax extensions; two failed missing-price/valuation probes; and invalid-template error recovery (the reference still executes its valid header). Raw source, diagnostic and financial outputs remain available. This is not a claim of complete flow parity.

## Ownership and cost

Three warmed serial samples are identical for each ordinary case, before and after:

| Input | Allocations | Reallocations | Allocated bytes | Complete balance JSON |
|---|---:|---:|---:|---|
| 10,000 known transfers | 139 | 42 | 8,809,427 | byte-equal |
| 1,000 two-leg compounds | 1,141 | 60 | 2,527,887 | byte-equal |

The 100-hole feature case now succeeds; its old parser rejected the input. Its 498 allocations / 73 reallocations / 590,135 allocated bytes are recorded as feature cost, not an optimization comparison.

Actual native layouts: Event 256 bytes, Part 184, Amount 40, Flow 64, all unchanged. Typed header-hole state is 2 bytes instead of a bool and fits existing padding. EventId and PartId are 4 bytes; Operand is 8; SolvedOperand is 28; ResolvedProgram is 32; borrowed AuthoredSource is 32. A solved header retains a 28-byte monetary row instead of the former 264-byte index-plus-Event replacement. These are representation measurements, not a global allocation claim.

The patch changes 45 paths, with 590 net production lines (587 nonblank), plus 719 net test/fixture and inline test-adapter lines. It includes only a mechanical unknown-state check in input preview and its identity test; CSV/Record storage is untouched.

## Required next stage and integration

Unresolved direct exchanges currently remain conservative: a known outgoing amount with an unknown arrival, or a known arrival with an unknown outgoing amount, does not yet post its independently known side. Reference does post that side. This is required follow-up work, already authorized and coordinated with financial's primary Quantity plus sparse arrival handle. The next stage must retain typed unknown counterpart amounts, correct side-specific statement knowledge, laws, lifecycle and basis without a fake zero or another ledger. The exact two-hole solution is retained as a native extension/correction, not downgraded to the reference anomaly.

Financial integration should reuse the checked IDs and authored traversal, combine it with SourceSite/CodeOrigin, and derive Part-to-source lookup from the approved contiguous offset. It must migrate SourceTemplate::Contract to actual Stream header/body identity. The later compiler-owned reference producer should bind the newly explicit hole unit at the same typed grammar boundary as other monetary units. Apply focused hunks; do not replace the newer provenance or ledger files wholesale.

The source-only proof package contains changed before/after files, all baseline/final hashes, complete raw outcomes, probe source and logs. `verify_apply.py BASELINE_CHECKOUT NEW_DESTINATION` performs a non-vacuous application check from a fresh repository root, verifies all 45 changed paths, applies into rewrite/, and checks every final source hash. No targets or executable artifacts are packaged; measured binary and WASM hashes are retained.
