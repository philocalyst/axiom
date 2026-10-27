# Transaction links and canonical classification

`against ^code` names one earlier authored transaction. Resolution orders transactions by date and authored file/position, independently of financial execution phases. Header and part aliases identify the same transaction once; two earlier transactions make an alias ambiguous. Unknown, future, same-day-later and self-only references reject. Measures can use links but do not introduce transaction carriers.

Purpose classification now retains one `Purposed` fact with its object and `PurposeFrom` origin. Explicit, contract, entity, declared-party-kind, definition and derived origins remain distinguishable. Only canonical source headers/parts store the extra origin; financial Attribution, Posting, Claim and Realization rows do not duplicate it.

A sparse `Against` relation connects SourceSiteId to EventId and the authored token location. Its vector stays empty for ordinary books. Gain occasions borrow the linked transaction's unanimous full classification, skipping unpurposed flows. A disagreement preserves the current gain purpose. Balances, inventory, cost/proceeds, ordinary recognition and payment causes use their existing machinery. There is no HSA-specific money path, reimbursement cap, expense allocation or gain-purpose cache.

## Ownership and invalid source

Only dated headers and actual authored flow parts own clauses. Shared recurring-template parts do not acquire the date of a written occurrence. Their aliases can still identify actual transactions. Unsupported unanchored template links receive a diagnostic rather than silently attaching to an occurrence.

Late source errors reject the whole linked transaction before canonical source IDs, loan schedules and ownership are finalized. Compaction removes its owned bodies, parts and occurrence inputs, remaps retained arena boundaries and leaves shared templates intact. Header and child diagnostics both affect carrier eligibility. A rejected keep cannot suppress a future occurrence or missed-payment report.

Unknown, ambiguous, unpublished and discarded-owner references become unresolved in the existing reference tape. Definition therefore follows an accepted exact target or returns no target; it cannot fall through to future aliases. Native child links override a parent link, with header fallback when no child link is written.

## Rename and import identity

Code rename uses the canonical references and proves mapped membership for all events and parts, including future aliases. Existing spelling-collision guards reject ambiguous dynamic enum comparisons. Source errors, shipped edits, alias capture and unprovable selectors remain refusals.

The existing 96-bit `BankId` is now one public provenance primitive, reused by imports and rename. Its hash prefix and `^bank/` plus 24 lowercase hexadecimal digits are unchanged. Generated observation identities cannot be renamed or created through alias rename; ordinary aliases such as `^bank/human` remain eligible. This preserves duplicate reimport identity without a second parser or broad namespace ban.

## Reference boundaries

The linked HSA control retains basis 0, proceeds 620 and gain 620, while its qualified gain classification removes the distribution count. The unlinked control still counts 620. The mechanism is general source classification, not a complete tax-eligibility implementation.

The native implementation deliberately preserves its consistent named-header/item classification. The reference can change unanimity after adding only a child description or code. Native explicit child override also differs from the reference's discarded-child behavior. The reference accepts and ignores the audited unanchored template clause; native diagnoses it. These controls remain documented differences, not parity claims.

On the measured Jiff native target, Book grows 1888→1912 bytes, Event 264→272, Part 184→192 and PaymentHeader 52→60. Attribution remains 20 bytes, Posting 172, Realization 160 and Claim 144. Each sparse link is 20 bytes. These are measured layouts, not total-memory or throughput claims.

The composed kernel passes 1,310 native tests plus nine doctests and 1,160 serial tests plus nine doctests, strict workspace Clippy, formatting, evidence-recovery tests and a full SIMD-WASM check. The subsequent rename-only guard passes 41 focused native tests and strict workspace Clippy; it does not change compilation or financial execution. The isolated no-link preservation proof compares 128 cases and all 2,176 complete typed tables, including cold/prepared runs, against the exact frozen Jiff baseline. The final implementation adds 783 physical / 774 nonblank production lines. Full compatibility and the half-size objective remain unfinished.

The fresh release also passes 40 serial rename/link follow-up tests and all 35 Node tests. The linked HSA case participates in 884 complete native/WASM table comparisons and actual two-/four-worker replay. WASM draft analysis independently verifies exact earlier-target navigation and no target for a rejected owner. The default financial table schemas and 37/48 serial/threaded export names remain unchanged.
