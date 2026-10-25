# Typed origins: canonical history/register iteration

**Review patch:** `typed-origin-history-register.patch`. Main was read only. The earlier candidate/report remain untouched at `/tmp/axiom-sol-register-spike/`; this iteration is separate. It is rebased onto f43a6ff plus the latest dense Contracts lookup changes, preserving the new dated loan agenda, Part/value-field work, posting signatures and RuleMachine/Context ownership.

## Changed design

`Step.anchor` is replaced by **HistoryOrigin::Source(Anchor) | Posting(usize)**. This is an explicit relation, not an inferred association.

`post_movement` closes pre-disposal rules first, then captures the next logical posting index once. The mover carries that identity to canonical cash changes, claim settlements and generated claims; the asset transition receives the same identity for physical quantity changes. The posting is appended at that index. Asset gain updates use indexed mutable access to that exact appended posting. Ordinary `post(event,cost)` and `post_movement(event,cost)` signatures remain unchanged.

Journal.get resolves indexes through its shared immutable prefix. The new internal get_mut deliberately returns None for prefix indexes and only permits changes to owned appended records. No metadata journal, new Book/model fields, duplicated VM, additional Movement fields or per-component Event copies are introduced. Non-posted openings, splits, gauge assertions, write-offs and reconstructions retain Source anchors and their authored/declaration provenance.

The query borrows a Posting directly by its stored index. **There is no amount/endpoint matching, sorted posting-index vector, duplicate-side usage array or date-reordering buffer.** Only visible Source origins build a small, narrowly filtered index of borrowed Book event/definition references. Gain display uses the already identified posting's source/object relationship; those fields never identify the posting.

The latest loan agenda removes the previous future-opening/backfill issue. Position history follows causal date order, verified at freeze in debug builds. The obsolete pre-loan test expecting a future loan to exist before its dated start was removed; its source/result remain preserved in `pre-loan-typed/register_history.rs` and the original candidate. The root's two lifecycle timing tests are retained and pass. All EOD CSR lookup, logical claim-series remapping, immutable prefix and move/return buffer behavior remains.

The two mover loan-kind checks now use the existing compiled loan_names set as requested. Book.is_debt centralization is left to root.

## Size and query complexity

| Layout | Bytes |
|---|---:|
| Previous untyped tape record |56 |
| HistoryOrigin enum |24 |
| New Step |48 |
| New typed tape record |**64** |
| Keep old anchor plus Option<usize> posting field |72 |
| Keep old anchor plus sentinel usize posting field |64 |
| Posting |136, unchanged |

The explicit enum costs **8 bytes per tape record** versus the rejected candidate. Keeping the anchor and adding an optional index is larger; a sentinel field ties the 64-byte size but retains redundant anchors for posted records and obscures the relation. No index narrowing or new u32 bounds are introduced.

Rejected register body:208 physical lines. New body:138, plus25 lines for the source-only borrowed reference helper: **163 total,45 fewer lines**. Across all six touched production source files the complete feature adds **268 physical lines** relative to the current main baseline, excluding #[cfg(test)] modules; comments/blank lines are included. This is not a claim that adding the register feature shrinks total production source. See source-line-comparison.json.

## Actual 10k-transfer allocations

Same source and warmed allocator probes. Current-main baseline is the incomplete register; rejected and typed candidates return equivalent complete quantities/balances.

| Stage | Main | Rejected anchor rejoin | Typed origins |
|---|---:|---:|---:|
| Compile allocated B |7,907,053 |7,907,053 |7,907,053 |
| Fold allocated B |3,775,605 |3,215,617 |**3,375,633** |
| Explicit checking register allocated B |4,653,208 |3,720,564 |**3,640,564** |
| Whole register allocated B |4,653,200 |7,360,556 |**7,280,556** |
| Fold alloc/realloc calls |19/0 |19/0 |19/0 |
| Explicit register alloc/realloc calls |4/26 |5/0 |**4/0** |
| Whole register alloc/realloc calls |3/26 |4/0 |**3/0** |

Typed origins allocate160,016 B more in the fold than the untyped tape, as predicted by its record layout. They eliminate80,000 B of posting-index allocation per register read and one heap allocation. Fold allocation remains399,972 B (10.6%) below main. Explicit-register allocation remains1,012,644 B (21.8%) below main despite adding the opening, both actual exchange sides, signs, running balances and columns.

**Frozen Run retention:** main2,810,597 B; rejected3,210,705 B; typed**3,370,721 B**. Thus typed origins retain **160,016 B more than the rejected candidate and560,124 B more than main**. This cost is explicit; intraday data stores more information than EOD-only history. No universal resident-memory reduction is claimed.

The whole register emits20,001 canonical account changes versus main's10,000 flow rows. Its output-size difference is structural and expected. The explicit account emits10,001 rows versus main's10,000, including the missing opening.

Sequential debug probes: explicit register was about8.5ms main,44.9ms rejected, and17.7ms typed; whole register about9.3ms,72.5ms and29.4ms. These are not controlled release benchmarks. The typed relation removes the rejected candidate's metadata-search cost; it does not establish latency parity with the incomplete baseline.

## Observed/future capacity evidence retained

For one observed opening plus10k future transfers, the immutable prefix holds only2 records; future capacity is reserved by the worker and returned to it after each read callback. The allocation is reused exactly across paths.

- Rejected suffix buffers:1,120,032 B.
- Typed suffix buffers:20,000 ×64 +4 daily indexes ×8 =**1,280,032 B**.
- Original main suffix buffers:1,680,096 B.

Typed origins therefore save **400,064 B /23.8%** of reusable suffix history storage versus main, while paying160,000 B versus the untyped tape. Prefix payload increases144→160 B in that probe. Object headers/unchanged offsets are excluded. No future-sized capacity is pinned in the parent.

## Verification

**201 kernel tests pass**, including the root's newer lifecycle/contracts tests, and all-target Clippy with -D warnings is clean. Exact reference register comparison still matches all12 rows across purchase/sale × broker/checking in date, quantity, unit, running balance and source line.

New direct-origin tests prove that equal-amount loan postings sharing one anchor have distinct Posting(1)/Posting(2) history relations, derived flows retain their own actual posting links, physical-asset changes use their cash posting, and indexed mutation cannot modify a shared Journal prefix. The continuation oracle compares raw before/after values, typed posting indexes, resolved anchors, claims and its existing full economic state through success and nested rollback.

No fixture edits or commits. The feature remains canonical account-register projection, not the entire legacy register language/layout. Existing target/glob resolution, entity/relationship views, payee/description formatting and basis-only asset events retain the prior report's limitations.

## Artifacts

- typed-origin-history-register.patch; reproduction-probes.patch.
- current-main-baseline-10k.jsonl; rejected-untyped-10k.jsonl; typed-origin-10k.jsonl.
- allocation-comparison.json; source-line-comparison.json; future-capacity.txt.
- final-kernel-tests.txt; final-clippy.txt; register-oracle-comparison.json.
- pre-loan-typed/: preserved intermediate code before rebasing the root's lifecycle/Contracts changes.

Builds use /tmp/axiom-sol-register-origin-target. Only this agent's redundant generated target directories were removed after ENOSPC; all source candidates, reports, raw measurements and earlier counterexamples remain. The old untyped profile executable is preserved at /tmp/axiom-sol-register-spike/binaries/untyped-register-profile.
