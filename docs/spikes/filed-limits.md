# Filed provenance and Limits

The focused candidate is `/workspace/axiom-sol-records-limits`. Its exact baseline is main `5e6feea8f80a063f83d46963a1948bdd5b571e74` plus the captured uncommitted computed-amount work, recorded in `baseline.json` and `baseline-source-pins.json`. `baseline-dirty.patch` reconstructs that checkpoint; `filed-limits.patch` contains only this port. Before/after source pairs accompany the patch. Main was not edited.

## Behavior and shared data

Filed is an immutable compiled source record: day, system scope, reported year, legal owner, literal tally lines, source anchor and locations. The existing runtime Filed event and its Unsupported branch are removed. Header and tally notes/codes are accepted and ignored as in the actual reference consumer; they do not become tax effects or claim identities. A bad tally body creates no partial record. Literal `empty` uses the system currency fallback. Why explains the header with `filed: 2025 for us by me`, including source navigation. It follows the reference's source-provenance behavior: a written future filing can be explained, while its tally lines do not independently generate Why rows. Tax continues to consume law effects; the reference has no filed-return amendment comparison consumer, and none was invented.

Limits is one shared Query view (`limits`), CLI command `limits [YEAR]`, and browser report selection. It exposes existing budget arithmetic and the monetary comparisons actually read by law checks. The nested native form `purpose supplies : spending` with `budget 20 USD monthly` had been silently ignored; it now uses the existing Budget constructor. Top-level budget declarations keep their existing path. The budget calculation is extracted once and reused by Budget and Limits.

The reference distinguishes an observed purpose-budget reading from an untouched static account cap. A purpose budget keeps its last observed support/window; an untouched literal monthly/yearly account cap can receive a zero reading for the current applicable window. Dynamic checks, guarded checks and checks with reparations are not synthesized. The report keeps owner/year/window distinctions, sorts exceeded caps first and then by share used, and shows nonzero floors in their original direction. Empty zero floors remain checked but are not retained as unused Limits state; the reference Limits report also excludes them.

`Expression::check` returns the existing evaluator's boolean and an optional typed top-level ordering comparison. Operands are evaluated once, with the same error order, boolean laziness, locals and Context. It calls the existing arena nodes and numeric operators; there is no observer hook, second evaluator or financial replay. Read-period metadata belongs to `Instruction::Check`, compiled from its existing AST. Both that visitor and static-cap detection explicitly exclude indexed parameter calls.

`Run.limits` stores the latest actual comparison per `(rule, step, subject, window start)`. The value retains legal owner, observation day, support end and the two compared quantities. It stores no cloned posting, event or invoice. Existing transaction undo restores replaced entries or removes inserted entries; continuation workers clone ordinary owned state and rewind their branch writes. Failed compound and repeated-worker controls cover that relation.

Closed `on` validation accepts exactly `in`, `out`, `gain`, `spend`, and `flow`. An unknown token or a date after `on` diagnoses at that token and never creates a Post rule. Existing by/each/always behavior remains. Two maintained fixtures that intended dated laws now use the supported `by DATE` spelling (`claims.rs` and `loan_lifecycle.rs`); their assertions and all authored audit-project sources remain unchanged.

## Corrected currency arithmetic

A concrete accepted reference program compares a dynamic 1 EUR payment against a dynamic 1 USD ceiling at 2 USD/EUR. Its predicate correctly fails, but its Limits row prints Counted 1 EUR, Cap 1 USD, Room 0 USD and blank Used. The original prototype also incorrectly divided the raw quantities. Original raw failures are retained in `fx-control/results.json` and the reference captures.

The correction shares one normalization helper with ordinary numeric comparisons. It retains the same normalized pair actually used by the check: 2 USD against 1 USD, Room −1 USD, Used 200%. It performs one existing `value` conversion, not a second environment call or report-time repricing. The normal evaluator and Check path have explicit lookup/conversion-count tests; `up to` retains its original selected-value behavior.

The same-day quote control preserves existing pricing policy: prices are known by date and Price precedes ordinary movements, so the later-written same-day 3 USD quote is the comparison's rate. The retained reading is 3/1 USD, Room −2 USD, Used 300%. This is not source-line-time pricing. Full replay, shared-prefix workers, repeated branches and compound rollback are checked. These two corrected FX rows are deliberately different from reference arithmetic, not reported as reference equality.

## Actual validation

Final native validation: **475 workspace tests**, strict workspace/all-target Clippy and fmt. The actual Node/WASM suite has **8 passing tests**, including shared authored fixtures for Filed/Limits and the same-day currency comparison. The native/WASM driver compares **52 complete tables from 27 sources**, including revisions, row links and diagnostics.

The reference corpus executes **52 actual CLI calls**. All exit-status expectations match, including deliberate violations and five negative grammar/name controls. There are **23 complete semantic report comparisons equal to reference**, after formatting-only normalization of decimal money, floor text and percentages; **two additional FX report comparisons are the explicit arithmetic corrections above**. Reference section styling/percentage cell classes differ from the rewrite's existing flat Table schema. Raw output is retained rather than described as byte-identical.

Two initially invalid probe programs are preserved under `rejected-controls`: the reference does not accept a bare `false` name in this law context, and its dynamic tally comparison requires `value(tally(gross), USD)`. Corrected valid controls use `1 == 2` and the explicit conversion. The valid late-closing control agrees: its 2025 reading is visible when judged in April 2026. No calendar divergence is claimed from the rejected probes.

## Measured retained cost

These are actual compiled native and WASM layouts against the pinned checkpoint, not estimates for later combined main:

| Type | Native baseline → candidate | WASM baseline → candidate |
|---|---:|---:|
| Program | 48 → 48 | 24 → 24 |
| Instruction | 40 → 40 | 40 → 40 |
| RuleStep | 56 → 56 | 52 → 52 |
| Book | 1,224 → 1,248 | 632 → 648 |
| Run | 968 → 992 | 488 → 500 |
| Filed / FiledLine | 64 / 36 | 52 / 36 |
| LimitRead | 56 | 56 |

Native private Undo remains 152 bytes. Period metadata fits the existing instruction variant, so ordinary expressions and instructions do not grow. Empty collections do not allocate.

The paired serial allocation probes evaluate the same 1,000 posted transfers, with and without an applicable annual cap and across 25 observed years. Ordinary evaluation remains **10 allocations**, retaining **268,716 bytes native / 236,600 bytes WASM**, exactly equal to baseline. One real cap adds one BTreeMap leaf: **896 native / 800 WASM retained bytes**. Twenty-five annual readings add four allocations and **3,680 native / 3,248 WASM retained bytes**. Book/Run value-size growth above is separate from these returned-run heap measurements. No compile-time or speed improvement is claimed.

The first prototype's unused invariant witnesses cost an additional leaf; its original allocation log is retained. One shared-target Cargo invocation selected zero tests from a stale artifact; that log was rejected, retained and excluded. Final private probes use distinct variant/test names, explicit manifests, forced package timestamps and checked actual layouts. Public native/WASM probes independently confirm the allocation results.

## Integration

The production delta is **+780 physical lines** (847 added, 67 removed), including consumer glue and browser selection, excluding cfg(test) modules and proof instrumentation. This is a substantive feature port, not a source-reduction claim. `line-delta.json` gives every file.

Merge the focused patch into the newer tree rather than replacing whole files. Preserve root's indexed-parameter boundary fixes, shared ContextName availability/source policy, optional RuleFrame, claim Focus and normalized source-expression evaluator. The new Check call uses that same Context constructor. Preserve typed PostingCause, adaptive cash, loan and forecast changes; this port changes none of those layouts or transitions.

The frozen candidate uses its baseline's scalar ownership in the shared budget predicate. That initial integration recommendation was superseded by actual-reference budget controls: budgets consume full legal-owner purpose occasions, while financial Flow uses counted shares. The main integration uses `Run::purpose_occasions` and `Scope::owns`; cap thresholds and actual witness quantities remain unscaled. The complete dated budget model is a separate follow-on port, so this checkpoint does not establish dated/computed budget parity.

The compact bundle contains the checkpoint diff, changed source pairs, complete raw controls, proof sources, measurements and exact hashes. It excludes complete target trees, caches, compiler/probe binaries and credentials. The queued nested-else lowering is a separate follow-on patch.

## Integrated checkpoint

Integrated on top of c51a29b, preserving authored expression spans, typed Context values, indexed parameter boundaries, claim recognition and static financial membership. Budget and Limits share the legal purpose-occasion projector, including recognition support and propagated valuation diagnostics. Nested require reparations are integrated alongside this port. The complete workspace suite passes 593 tests. Strict Clippy and formatting are checked against the combined tree; the portable bundles retain the earlier isolated evidence and exact baselines.

The earlier integration attempt exhausted the shared build disk and failed at linking; it is not a test result. Completed proof caches were archived and hash-verified before removal, then the full suite was rerun. The complete temporal budget port and two known period-label corrections remain outstanding at this checkpoint.
