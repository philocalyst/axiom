# Compatibility is unfinished

Reference: `claude/great-wozniak-pnqn7x-v5`, commit `fed4762467258d6f8be8957c4f4d894fd57c1b59` (2026-10-04). Reference production size: 54,016 non-test code lines, as measured by its v5 status tooling. Running that branch's release workspace tests here produced 1,391 passes, zero failures and 21 ignored tests. That passing baseline does not validate this rewrite.

The rewritten workspace is deliberately separate. There is no migration, no replacement of the root CLI, and no claim that its smaller line count achieves the user's size goal at equal features.

| Area | Implemented and exercised | Remaining compatibility work |
|---|---|---|
| Syntax | Borrowed tokens, indentation tree, lossless bytes, spans, quotes, UTF-8 edits, date contexts | Full language grammar, all references and expression forms, canonical aligned formatter |
| Declarations | Tagged namespaces, kinds, inherited properties, taxonomy intervals, required typed slots | Full role cardinalities/relations, dated fractional ownership and every declaration diagnostic |
| Money and units | Checked stack decimals, commodity precision, exact inference and HIFO ordering | Arbitrary rational scalar arithmetic and full dimensional product units |
| Flows and parcels | Transfers, prices, exchanges, atomic compound programs, carved items, fees, discounts, fixed/percentage/remainder/target/`all` legs, lot relief, provenance, debt/overdraft accounting | Mixed-commodity compound fees/exchanges, unknown compound legs, compound pending lifecycle, general references and asset-related flows |
| Openings | Account/owner balances, reporting-currency basis, acquisition dates, no flow laws | Physical asset and claim openings, every legacy opening form |
| Statements | Reconciliation windows, carried discrepancies, unchecked unresolved amounts, explicit accepted/via gaps, market revaluation, same-day statements and valid-day prices | Computed statements and inference across every event type |
| Claims and pending | Shared settlement transition for posting/inference, partial direct exchanges, matching by aliases/party/owner, cash return reopening, whole claim write-offs, void state | Complete claim holdings/history/accrual recognition, credit notes, partial write-offs, amendments, compound lifecycle, direct returns of every flow kind |
| Promises | Monthly/day/twice-monthly iteration, templates, occurrences, rising amounts, nested temporary typed terms, occurrence waivers, ends, shared schedules and missed monitoring | Calendar changes, weekday conventions, amendment of named intervals, residuation, guarantees, indexation and full legacy termination semantics |
| Loans | Monthly nominal annuity, zero rate, temporary rate expiry, one amortization step for reconstruction and recorded payments, repayment stop | ACTUS schedules/day counts, all rate/reset/recast conventions, irregular payment calendars |
| Laws | Cached shipped/local module closure, module-scoped parameter resolution, indexed year/key lookup, compiled progressive integrals, typed calendar values, ordered instructions, conditional obligations, buffered derived flows, permission probes, dated jurisdiction/household bindings, actual closing dates and sparse dependency order | Asset-part consumption, full defaults/conflicts, per-stage firing parity, filing amendments and complete legal execution |
| Assets and tax | Per-parcel realization and holding periods, quantized proceeds, explicit flow basis, stock splits, attributed tallies, prior/future/partial wash-sale matching | Physical asset parts/depreciation, full deferred-basis and corporate-action combinations, complete tax parity |
| Queries | Flat typed linked tables, balance/register/flow/available/lots/gains/claims/budget/agenda/contracts/tax/timeline/streams/why; shared cash/accrual/rounded recognition for flow, budget and expression totals | Full query language, complete legacy recognition parity, legal draw-cost/what-if, owner filtering in every view, all explanations |
| Forecast | Shared compiled schedule, frozen historical prefix, shared append-only records, reusable transactional branches, exact multiplicity for identical paths, same fold for promises/scenarios/bootstraps, deterministic varying paths, parallel batches, SIMD summaries | Full goals/growth/spending models, calendar policies, general equivalence/merging between sampled futures |
| Editing | Owned snapshots, versioned byte edits, preview, bounded undo, indexed anchor remaps | Incremental compilation, persistent audit history, atomic filesystem commit across several files |
| LSP | stdio lifecycle, diagnostics/fixes, UTF-16 edits, hover, definitions, references, symbols, completion, rename, formatting, folding, semantic tokens, inlays, lenses, file reload | Multi-root workspaces, background request scheduling/cancellation, every protocol capability and editor integration test |
| Native sync | Real Git status/fetch/fast-forward, explicit push, dirty/divergence checks; CSV reader and import preview; compiled format/source declarations | Interpretation of declared bank adapters, OFX/CAMT ingestion, merge UI and broad remote/auth test coverage |
| Browser | Real WASM worker, typed tables, source edits, plain files/folders, ZIP export, continuous zoom including weeks, persistent real Git checkout | Full uploaded demo interaction parity, remote browser transport integration tests, multithreaded WASM |

Some unsupported constructs produce `Unsupported` diagnostics, including physical asset openings, asset-part consumption and filed-return tracking. Shipped system source parsing, dated governance, household tallies, deadlines and selected financial execution are tested; this does not establish complete legal execution. Compiling a format declaration does not implement its transport adapter. **The compiler does not reject every unsupported legacy construct yet.** In particular, generic property storage is not evidence that all dated property semantics or asset behaviors are implemented. Do not treat a clean check as full compatibility.

**Current result: four of the 17 reference projects have clean checks.** `audit-examples.json` records checks of unchanged reference example projects at 2026-12-31. Reproduce it with:

```sh
cargo build --release -p axiom --locked
python3 scripts/audit-parity.py /path/to/reference > docs/audit-examples.json
```

This audit only runs `check`; even a clean result would still require output-by-output comparisons and adaptation of the reference test suite. Compatibility completion means porting all relevant baseline assertions and demo workflows, not lowering diagnostic counts or editing fixtures to fit the rewrite.

Direct reference balance comparisons are recorded in `reference-balances.json`. They expose missing receivable holdings and debt display-sign differences; clean diagnostics are not report parity. The reference household example itself cannot infer its ATM amount at this date and exits with an error. The rewrite now solves that $100 amount through the shared known-settlement transition and meets its authored later statements; its resulting checking balance therefore differs from the unresolved reference run.
