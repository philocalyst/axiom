# One motion, several code spellings

The importer now keeps one compact state per authored motion. Bank IDs index those rows; a temporary sorted edge vector connects only lifecycle-controlled code aliases. A shared alias can name several motions, while a bank ID must have one owner. Duplicate/ambiguous bank ownership rejects explicitly. Unresolved authored quantities are unsupported evidence, never their zero syntax placeholder; an explicitly known zero remains a valid duplicate.

Motion handles use `NonZeroUsize`. The standard zero niche reduces the owner enum from 16 to 8 bytes and optional handles to 8 bytes without limiting row count. Source events are not duplicated into this index. New rows reserve against the remaining input count only at insertion, so a wholly duplicate batch does not reserve speculative state.

Full settlement validation checks every relevant compact state before changing phases. Several bank aliases of one pending transfer emit one settlement. Several independently owned pending transfers with a shared lifecycle code all advance when their complete facts agree. Known authored-posted members are neutral when the group has an eligible pending member; their original observation dates remain unchanged. Unsupported, partial, unknown or repeated-deferred groups remain explicit reconciliation boundaries. This is compile-checked observation planning, not proof of successful inventory execution.

## Matching kernel eligibility

Actual reference programs exposed an additional kernel bug. A shared settlement code skips already-posted sources. A previously settled deferred member instead reports `repeated-event`, while other eligible members still settle. The kernel now uses that per-source eligibility in both numerical execution and inference. Validation diagnostics do not undo independent eligible sources; a genuine posting fault still rewinds financial motions, claims and states through the outer checkpoint.

Posted sources are retained as full Payments only for returns. A sparse code classification supplies wrong-kind diagnostics for other controls, and continuation reuse checks changes in additional-source membership. Invalid early returns cannot leave provisional future payment rows behind. Ordinary 10,000-transfer allocation remains unchanged. In the isolated 1,000 posted-source settlement fixture, retained Payments fall from 1,000 to zero and requested allocation falls by 299,008 bytes.

## Measured costs and checks

On the frozen 10,000-row input workload, shared states initially added 12 reallocations. Lazy remaining-row reservation removes those; the niche representation then reduces requested bytes by 106,960. Final isolated preview uses 51,475 allocations, 40,101 reallocations and 19,318,355 requested bytes, with byte-identical complete JSON. The later current-core mixed-posted relaxation has identical before/after JSON and counters (51,474 allocations and 40,099 reallocations in that configuration); those distinct runs are not combined into one measurement. The controlled-untracked workload pays for the additional source states needed to validate its groups, as recorded in the raw proof.

The final combined candidate passes 343 Rust tests, Clippy, formatting and actual cross-host comparisons. Main integration independently passes **343 workspace tests**, strict Clippy and formatting. New tests cover multiple aliases, opposite-account observations, duplicate ownership, untracked group members, unresolved zero placeholders, mixed posted/pending order, repetition, affine inference, continuation classification and real posting-failure rollback. Original snapshots, earlier conservative outcomes and intentional corrections remain separate.

The four source archives preserve each reviewable step: `bank-alias-ownership-source.tar.gz`, `bank-multicast-source.tar.gz`, `payment-eligibility-source.tar.gz` and `bank-mixed-import-source.tar.gz`. Their relative application/comparison tools were executed from extracted copies. The earlier BankId-only archive remains unchanged. Full reference matching/reconciliation, partial import settlement and unsupported movement shapes are still outside this importer.
