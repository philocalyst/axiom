# Finish audit

## U25 — solver writeback and read environments

U25's proposed shared writeback and `Env` were rejected after inspecting the live paths. The model's `balance::put` writes a
closed group's result into mutable `Book` flows during lowering. The engine's `solve_group` instead records day-specific
amounts in `Record::resolved`; the book flows stay unchanged so later posting, reversals, and reads can use the fold's result.
A common writer would need a sink abstraction spanning those different stores, or an intermediate allocation, without
removing either writeback path.

The two `Env` implementations already use the same solver interface, but their read contexts differ. Occurrence reads carry
template and written programs, scaling, and a materialized header/leg/item context; their `lands` resolves a target against
the occurrence's gap. Journal reads map solver lines to transaction offsets and resolve target, `all`, and unknown amounts
against current ledger state. Combining them would require an adapter for those distinct lifetimes and operations.

`FlowRef` does not carry a flow ID or transaction ordinal, which `amount_of` needs to set its cause and evaluation ordinal.
Exchange-cost reads also need group offsets and the fold's resolved map. Wrapping those in `FlowRef` would add conversions
without removing the underlying lookups. The exchange predicate remains derived from the two flow units; storing a duplicate
flag on every draw would not remove enough work to justify another source of state.

No abstraction was added for U25. The split (25), statement (11), loan-opening (8), engine loan (13), and model loan (22)
tests passed after integration.

## Delivered structures

| entry | finish disposition | evidence and limit |
|---|---|---|
| U24 | One borrowed `FlowRef`; motions read source metadata through it | The redundant reader aliases and nine copied metadata fields are removed. Amounts and posting context remain on the motion. |
| U26 | One owned `Records` value for append-only fold output | `Record`, borrowed `Recorded`, and finished `Run` share its lists; the five lengths provide checkpoint ranges. Mutable ledger state remains separate. |
| U27 | One stable heap for dated streams | `Streams<K>` serves monitor and promise cursors, with deterministic ties. The cursors remain distinct because an overdue occurrence and a future forecast have different progress. |
| U28 | Resolve written/template leg correspondence once | `OccurrenceGroup` stores aligned template indices, and materialization consumes them. This removes a second endpoint match, but adds approximately 30 production lines rather than deleting the estimated 180. |
| U29 | One recognized series per subject and purpose | A series owns rolling caches and optional sparse history; direction amounts use `[Qty; 2]`. A naive 900-day oracle checks boundaries, refunds, split recognition and overflow. |
| U31 | One bidirectional subject/place index | `Within` supplies subject membership and reverse watchers without four parallel inverse tables. |
| U32 | Typed loan disagreement evidence | The run records the assertion, contract and model disagreement; the independent oracle no longer parses diagnostic prose. Engine wording remains because check and session clients consume diagnostics directly. |
| U33 | Remove unused trail, diff and one-variant wrappers | `core::trail` and sync's `Change::diff` had no callers outside their own tests. Their seven unit tests, one ignored benchmark, and two diff tests leave with those unused APIs. `assets::shift` remains because wash-sale carry expiry calls it. |
| U36 | Habit estimates enter the ordinary fold as source flows | Recurring estimates and stochastic bands use the ledger's posting path. The habits remain distinct from contractual promises, whose obligation and due date are certain. |
| U40 | Shared labels and column construction where they remove duplication | `Book::place_label` chooses the shortest unique address, and column helpers centralize alignment. A new universal wording trait was not justified. |
| U47/U48 | One memo reader and owned memo groups | A reader policy preserves strict import errors and permissive memo discovery, including memo-before-date precedence. The CLI consumes sync groups directly. |

## Proposals retained after measurement or review

**U30: preserve temporal sampling.** The independent intraday oracle observes a peak of 200 and low of 100 on a day whose
final balance is 150. Reading only end-of-day position histories would lose the peak. Sampling also supports expressions
other than a single position balance. No temporal feature is deleted to meet the line estimate.

**U34: retain the two derive phases.** Occurrence derivation participates in pre-post group solving and item materialization.
Post derivation participates in lineage, reversal and cycle detection. Both already use `Derived::flow_from`; a common host
would retain their distinct contexts behind an extra adapter.

**C6 field writer and section shorthand: retain schema-specific construction.** JSON views have different schemas and field
orders. A generic writer would add an abstraction without removing those decisions. `Column` constructors already share the
useful part of the section lists; a second section language would be longer than those lists.

The earlier C6 pass already delivered U35, U38, U39, U43 and U46. Its measured dispositions for U37, U41, U42, U44 and U45
remain in [`UC6-map.md`](../lanes/UC6-map.md#3-delivered): combining the two remaining posting rows grew them; measures have
different ordering from a postings pivot; unpriced counts refer to different objects; the amount writers intentionally emit
different formats; and write confinement has distinct existing-path and nearest-existing-ancestor cases. The symlink refusal
tests remain. U47 and U48 are now delivered, closing that map's unfinished memo work. U23 also remains separate: planned
occurrences and journal promises record different facts.

The second census closes C7 without a new framework. It removed unused APIs, shared labels and column alignment, and split
the remaining long lowering functions around their existing phases. The review found no further whole-feature deletion
compatible with the adopted feature decision. It does not claim the ledger's projected 1,900-line saving.

**K4c and K3e: retain existing storage.** The parcel lane measured identity comparison, rather than column scans, as its
cost. No present memory requirement justifies the flow-column migration. `FlowRef` leaves that future layout change behind
one reader surface.

## Decisions and language

The finish preserves the feature set rather than forcing the 27,000-line ceiling. The eleven recommendations in
[`L2L3-map.md` section 10](../lanes/L2L3-map.md#10-decisions-adopted-in-the-finish-pass-2026-10-09) are the adopted baseline: explicit parties, nested positions,
an optional counterparty, purposes with directional reporting, a gross owner junction, nested loan promises, shortest unique
addresses, scheduled maturity, and the remaining claim and fund semantics.

`fmt --upgrade` is retired. The reviewed one-off porter moves positions; it is not a general converter for every old book.
The examples and diagnostic corpus are migrated separately, preserving their original arithmetic assertions and intentional
mistakes. Source access to `fearless_simd` is available in the local Cargo registry and is no longer blocked.

Gross receipts retain their full purpose at the owner junction; the owner's subsequent legs carry their own purposes.
US payroll legs explicitly use `#pre-tax-deferral` when deductible. The investor example keeps its original tax results with
supported basis facts and timed wash-sale carry; its reported wash-sale tax add-back remains an explicit dated tax fact.
The bundled yearly-rate module contains the published 2024 and 2025 rows; later years require updating the module or
supplying a consistent published table in the book.


## Actual census

`quality.py` counts nonblank, noncomment Rust production lines, excluding fixture/test modules. Both columns use the
same script and formatting. The starting column is the fetched `fed4762` tree; earlier lane savings are already in it.

| crate | starting | finished | change |
|---|---:|---:|---:|
| cli | 2,320 | 2,172 | −148 |
| core | 3,448 | 3,307 | −141 |
| engine | 11,778 | 12,701 | +923 |
| model | 18,710 | 19,022 | +312 |
| report | 6,468 | 6,762 | +294 |
| session | 501 | 501 | 0 |
| sync | 4,339 | 4,291 | −48 |
| syntax | 6,438 | 6,249 | −189 |
| systems | 14 | 15 | +1 |
| **total** | **54,016** | **55,020** | **+1,004** |

The finish adds the specified language behavior, deposits, policy conversion, occurrence inference and report fixes as
well as delivering the useful unifications. Their combined result is a larger production tree. The projected 1,900-line
saving is retired; it is not reported as an actual saving.

`fnlen.py` finds 3,671 production functions, mean 12.0 lines, with none over 80 lines. The starting tree had one
301-line lowering function; the finished maximum is 80. The census scripts remain unchanged.

## Integration corrections

Repeated child names under different institutions resolve their own declaration properties and laws through a location
index, while an unqualified global name remains ambiguous. Kept contract rows in registers, flow reports and explanations
read materialized amounts; template-only flows have occurrence identities rather than fabricated journal IDs. Inference
uses the same occurrence materializer for static terms and keeps computed terms opaque. It skips this work when no real
unknown amount needs solving, and reuses one unposted scratch ledger when it does.

Opening holdings establish state and are excluded from purpose income/spending views. The strengthened recognition tests
assert complete sections, including the party report's net row. Gross US payroll keeps the wage whole and explicitly
classifies pre-tax deferrals; after-tax contributions retain their basis and taxable income.

Native budget warnings report the completed window total, including refunds, so October fun in `10-budgeter` is 323.02 USD
in both `check` and `budget`. Its trip explicitly allocates the current fund balance: 1,150 USD for flights and 350 USD for
the hotel, with the other 1,000 USD of hotel cost and 500 USD spending money from checking. The June forecast preserves the
3,000 USD total cost and 1,500 USD reduction in money not already held for a fund. It does not assume unwritten future fund
deposits.

The corpus migration preserves intended mistakes and original arithmetic. Old chart accounts are replaced with ordinary
purposes and real parties where they previously masked the actual error. The constraint probes now use current limits and
source locations. CRLF/BOM robustness inputs retain their byte-format probes. The position porter also preserves CRLF and
is idempotent; its output remains subject to review.

Measures are dated facts in the fold. Purpose laws can value recorded mileage without moving money, and their effects
retain a measure source location. This restores the freelancer's original mileage deduction and independent return
figures. Place-kind predicates preserve both the position's physical kind and the kind projected by its party or asset;
the US interest law excludes interest paid to lenders. Typed pre-tax payroll legs replace duplicate book-local exclusion
rules. The family verifier's federal and California return lines agree; the native total also includes the source's
39.29 USD of nonqualified 529 penalties, which that verifier's return table does not include.

Position overflow is diagnosed before a flow changes state, and aggregate totals retain wider sums until a checked read.
The original large-number robustness probe remains intact. Kept deposit movements without a journal-flow source retain
their runtime identity in history reports, including repeated sentinel ordinals; the forecast oracle now treats crashes,
nonzero exits and malformed or missing reports as failures. A genuinely empty contract horizon is checked separately.

Refundable deposit claims do not inherit a lease's rent purpose. A forfeiture retains its explicit purpose, and refunds
and later internal transfers do not become rent receipts. A capital improvement invoiced through a debt claim adds its
part on the invoice date; settlement does not add it again. Any explicitly classified surplus payment adds only the
unmatched share of its cost. Gain laws read the actual relieved asset as `from`, including a sale recorded as cash
received from a buyer. These fixes restore the landlord's original basis, depreciation, recapture and return figures.

## Corpus and measurements

All eight independent verifiers (`verify04.py` through `verify11.py`) pass. The native return lines for examples 04–10
match the verifiers, with the family penalty distinction described above. The golden runner captures 66 views, including
six new views for 11-sam. Its only error diagnostics are the seven intentional errors in 03-violations; the stale budget
and code explanation probes now address `#food` and `^check-1041`.

The mistake runner captures 138 cases and 25 robustness probes without a panic or timeout. The results are 112 error,
25 accepted or warning-only, and one missing-root usage exit among the main cases; the robustness probes have 13 error,
10 accepted or warning-only, and two invalid-byte usage exits. Acceptance is not asserted to be rejection: some probes
are valid under the adopted language, some exercise priced or warning-only violations, and historical diagnostic gaps
remain for lifecycle dates, `holds`/code constraints, self-flows, settlement ordering and file layout. Their current
outputs remain visible; the old v2 grades in `tests/mistakes/REPORT.md` are explicitly historical. All 16 constraint
probes run without unknown targets, panic or timeout; the intentional deferral-limit error remains visible.

The final native benchmark inputs all exit zero with laws and without laws. These are single end-to-end runs of the
normal release CLI, under concurrent compiler load; they verify current inputs and memory, not a speed comparison with
the old invalid benchmark. Darwin peak RSS is normalized to KiB by the repaired timer.

| input | wall seconds | peak RSS KiB | exit |
|---|---:|---:|---:|
| 10k | 0.252 | 20,720 | 0 |
| 10k, no laws | 0.100 | 18,704 | 0 |
| 100k | 0.700 | 97,712 | 0 |
| 100k, no laws | 0.479 | 87,760 | 0 |
| 1m | 8.751 | 794,992 | 0 |
| 1m, no laws | 3.966 | 703,824 | 0 |

The million-flow input contains 1,000,094 model flows and 1,014,718 native journal lines. Its measured peak is about
776 MiB on a 36 GiB host, supporting the decision to keep the current flow storage for this requirement.

The hardened forecast CLI and dump oracle pass the final seed-17 corpus: seven active comparisons and one explicitly
checked ended-contract horizon. The corpus covers 47 nonzero form keys across 249 instances, with 149 planned
occurrences, 728 holding snapshots, 52 effects, one violation and seven missed occurrences. Crashes and missing reports
are failures rather than empty-success cases.

The final claims oracle holds on 100 seed-17 projects across all generated families, with zero discrepancies. The stock
mutation harness first passes the unmutated oracle and the complete model/engine/report test gate, then kills mutant 47
with the write-off tests: one mutant tested, none surviving and no build failure. The old three-test failure allowlist is
removed. Fresh mutation snapshots include the overflow fixture required by the engine's source regression. Earlier
finish snapshots also killed mutants 27, 42, 71 and 83 by the oracle. The loan oracle's 100 current and 100 pre-book
projects had zero disagreements, and stock mutants 61 and 63 were killed by its typed oracle; their older test snapshot
had six fixture failures, so those verdicts are reported as oracle evidence, not a clean final test gate.

## Final gates

`cargo fmt --all --check` and `cargo clippy --workspace --release --all-targets -- -D warnings` pass. The final
`cargo test --workspace --release --no-fail-fast` run passes **1,412 tests**, with **zero failures and 20 ignored**, across
35 test targets. That final verification run uses `CARGO_PROFILE_RELEASE_LTO=false`,
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16` and two build jobs. The normal thin-LTO release CLI is built separately and
used for the golden, diagnostic, native-book, forecast and benchmark checks. The five nativeizer tests pass, and the
porter's grouped-agent, CRLF and idempotence smoke checks pass. Rust formatting and Python compilation checks pass.
The intentionally malformed byte and CRLF probes remain intact; whitespace review uses `core.whitespace=cr-at-eol`.
