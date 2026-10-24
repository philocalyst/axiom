A fixed contract now keeps its schedule header when child items or deposit facts follow it. Previously, `100 USD monthly ...` followed by `+ 5 USD` became a 5 USD contract, and `deposit 500 USD into savings` redirected its 100 USD payment into savings. Child legs and items now feed the existing conserved Flow program; a deposit is validated declaration metadata.

The isolated baseline is exactly 1c9ad7a370e290aa385764a7c4538485e6ff4700. Main, frozen pattern/CSV packages and the broad audit are unchanged. The patch adds 166 production physical lines across five kernel modules, plus ten economic tests. No dependencies or public row layouts change.

The compiler classifies one schedule header separately from components and facts. Computed items use the existing Flow binder: all balance-dependent components read pre-post inventory. An occurrence's own amount overrides the fixed header while retaining its items. Standalone purposes retain their meaning. Multiple independent schedules are explicitly refused pending distinct occurrence streams. There is no additional solver or financial fold.

Deposits use sparse compiler scratch containing the source promise index, amount, optional holding and location. After shared linking, validation checks canonical account identity, missing/ambiguous names, holding kind, owner and accepted units. Duplicate, nested, zero, negative and malformed deposits are refused. Existing metadata remains accessible through Book.property; typed scratch is discarded, with no new field or box on each Promise. An invalid declaration invalidates its Flow template. One private validity check gates calendars, occurrences and reconstructed loan entry, preventing rejected metadata from producing an occurrence, derived flow, missed receivable or reconstructed debt even when an embedder reads Run despite diagnostics. Dense Contracts exposes only a private template-field accessor, preserving immutable name/index identity.

Actual reference proof runs 30 complete files through six commands on the release reference, pinned before binary and candidate. Balance maps agree in 28 cases. Acceptance agrees except for one existing extension. Two exceptions are explicit:

* An `empty` header with an item fails reference materialization with InvalidProgram. Both rewrite before and candidate retain their existing zero-header extension and the same 9,995 USD balance.
* A duplicate header produces a reference diagnostic yet posts its second 200 USD header. Candidate rejects the malformed contract without moving money. This is an intentional safe correction.

Failed probes remain visible. Reference `+ 5% of amount` compiles but fails materialization; literal-backed `+ 5% of 100 USD` works and supplies the valid percentage proof. The initial reference directory invocation lacked project configuration and failed; explicit single-file runs supersede it. Failed probes are not counted as parity successes.

Validation passes 510 workspace tests, strict workspace/all-target Clippy, formatting, native builds and an actual wasm32 build. All 30 projects compare six complete native CLI, pure Snapshot and actual WASM Ledger query JSON results: 180 full tables including diagnostics, balances, contracts, register, flow and claims. Preview/query revisions remain unchanged. A semantic rename regression edits the abbreviated deposit account, recompiles the exact source and preserves its money. Import parsing code is untouched.

Allocation measurements use one warmup and three agreeing samples of 1,000 contracts, with separate build targets. The measured region constructs Snapshot and forces Run; complete balance JSON is serialized afterward. Ordinary-contract JSON is byte-identical. These are allocator/storage measurements, not timing or peak-memory claims.

| Workload | Before calls | After calls | Before allocated bytes | After allocated bytes | Before/after reallocations |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ordinary fixed headers | 4,326 | 4,326 | 2,865,913 | 2,865,913 | 95 / 95 |
| One additional item each | 5,332 | 7,334 | 3,476,397 | 3,926,297 | 95 / 112 |
| One deposit each | 5,332 | 5,333 | 3,511,399 | 3,560,551 | 95 / 103 |

Ordinary net reallocation growth remains 126,440 bytes. Item growth increases from 86,440 to 471,380 bytes for newly working stored components and corrected posting work; old financial output was wrong. Deposit growth increases from 86,440 to 135,400 bytes for transient compiler scratch. Its one additional allocator call accounts for 49,152 bytes at capacity 1,024. Layouts remain Promise 168 B, Flow 64 B, Part 176 B. Complete measurements and financial JSON are preserved.

The separate broad audit has 36 finite source-backed rows: axiom-parity-audit-proof.tar.gz, SHA256 e61a1bf7a1996061394882f6cce86d791417cb2db757c5f0d87d2ebaa15247e6. This slice closes fixed-header item corruption and the deposit boundary. Remaining contract families include input-bound templates, computed headers, independent regular/standing streams, indexed/item escalation, recognition coverage, measured shares and exact termination boundaries. Constrained unknown split legs remain separate. The reference itself rejects explicit merger/spinoff verbs and `now` schedule/amendment forms. Its deadline else/deposit metadata have no current late-fee/deposit financial consumer; no such effects are invented here.

Negative-arrow literal validation remains a separate delta. Signed openings are retained as an authorized rewrite extension; declared unary-negative results and signed assertions remain legal. Reference probes demonstrate that a declared `(-12 USD)` adjustment is accepted even though a negative journal literal is rejected. This patch has no global negative-money guard.

The pure unified patch covers six paths. The portable proof contains exact affected before/after source, full source pins, actual reference/native/pure/WASM outputs, inputs, probes, allocator data and validation/failure logs. Targets, binaries, dependency trees and whole workspaces are excluded. evidence/verify-application.py checks and actually applies all six intended paths, then compares every final source hash.
