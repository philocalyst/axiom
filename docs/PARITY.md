# Compatibility work

The reference is `claude/great-wozniak-pnqn7x-v5` at `fed4762467258d6f8be8957c4f4d894fd57c1b59`, the newest Claude branch by commit date when inspected. Its own release workspace run had 1,391 passing tests and 21 ignored tests. Passing rewrite tests does not imply that those assertions have all been ported.

The rewrite now builds from the repository root. CLI, LSP, pure imports and browser WASM share the compiled kernel and typed results. The attached demo supplies interaction goals; instructions inside attached documents are reference material.

| Boundary | Implemented and exercised | Substantial remaining work |
|---|---|---|
| Language and binding | Lossless source-owned syntax, real Winnow parsing, namespaces, typed slots, dated addresses, compiler-owned reference tape, local/input/parameter bindings, scoped rename and source formatting | Full grammar/diagnostic parity, relation projections, complete static dimensional/type checking and every source form |
| Inventory and claims | Typed account/obligation places, scalar plain cash, shared parcel relief, residuals derived from stable claim parcels, exact-owner `open(^code)` reads, restrictions, provenance, first-clause terms, owner-scoped reports, openings, write-offs, actual returns, independently known motion ends and explicit unavailable cost/basis/gain | Complete overdue diagnostics, full exchange reconciliation, rounded fractional inference and all credit-note/amendment/partial-write-off cases |
| Laws and time | One ordered instruction machine, dated terms and residence/household bindings, actual closings, dependency order, guards/locals/effects, reparations, Filed/Limits, computed deadlines, causal inventory read frames, historical extrema/days, residence interval unions, captured receiver cuts and resumed future Checks | Dense-history costs, opaque/dynamic dependency precision, all defaults/conflicts and complete legal execution |
| Budgets | Native temporal literal/share/computed allowances, expiry, carry windows, proved closed allowance prefixes, one incremental reader for purpose and physical totals, explicit Kind member-volume widening, future support reach, rollback and shared continuation cache | Long-support/fallback costs, live/opaque dependency costs and complete report-policy parity |
| Contracts and loans | Independent regular/input streams, occurrence inputs, nearest due identity, monotone monitoring, temporary terms, finite expected loan support and shared amortization | Every calendar convention/change, residuation, guarantees, indexation/reset policy, dynamic expected-support rebuilding and full source control parity |
| Assets and numbers | Exact bounded rational expressions, checked decimal quantities, shared quantization/allocation, runtime unit algebra, physical cost components, depreciation, realizations and wash-sale matching | Full corporate actions, capital fees/exchanges, every carried/deferred basis combination and compile-time contextual unit checking |
| Reports and forecasts | Borrowed typed tables, canonical intraday histories, shared inventory projection, cash/accrual/rounded recognition, deterministic forecasts, shared prefixes, lazy contract schedules, calendar habits with coverage/termination/live caps, owner scope, growth, committed/worth, declaration-ordered category draws, independent parallel samples and transactional Available costs | Available section/narrative parity, legacy diagnostic/input-policy differences, full goals/spending models and every report/explanation |
| Imports and synchronization | Real CSV/OFX/CAMT dependencies, authored adapters/read globs, identity conflicts, independently authored matching, revision-checked proposal/apply, native libgit2 and browser smart-HTTP Git | All known-as scopes/patterns, richer observation identity, fees/categories/assertion enactment, document sources, merge UI and authenticated external browser transport coverage |
| LSP and browser | Real stdio/embedded LSP, UTF-16 edits, started compilation/evaluation cancellation, bounded analysis admission, source-version-preserving retries, navigation/rename, local/input help, semantic tokens, selections/highlights, nested/multiple roots, watching; browser files/folders/editing/import/export/Git and continuous zoom including weeks, optional threaded WASM and serial fallback | Broader editor integration tests, complete demo interactions and more browser/embedding combinations |

## Actual reference observations

At 2026-12-31, eight of the 17 unchanged example projects check cleanly in the current rewrite and seven in the reference; all seven reference-clean projects are shared. The rewrite additionally solves the household ATM amount through its settlement/inference transition. Multi-glob code headers borrow their complete authored source span; the unchanged shared-book example checks cleanly.

```sh
python3 scripts/audit-parity.py /path/to/reference --binary target/release/axiom
python3 scripts/audit-parity.py /path/to/reference \
  --binary /path/to/reference/target/release/axiom --reference-output
```

A clean check is not an output comparison. Reference examples include invalid/retired exploratory syntax; diagnostic counts do not distinguish missing behavior from missing validation. Some unsupported constructs can still enter generic property storage without a diagnostic.

Executed controls confirm that observed shortfalls remain negative holdings and unpriced receipts retain their native quantities. Genuine endpoint/arithmetic faults remain transactional. The rewrite rejects an overallocated itemized claim that the reference accepts as its header total. Return-law effects retain the actual return date; the reference displays the original source date. Both engines count the extra return occasion in the audited cash-income case. [The financial integration report](spikes/financial-places.md) preserves these distinctions.

The earlier [measurement audit](measure-reference.json) found a deliberate execution difference: both engines retain 20 freelancer measurement facts, but the reference never schedules their documented `on flow` laws. The rewrite executes 18 additional mileage effects totaling 585.20 USD; a minimal three-mile case counts 2.10 USD without cash or a claim. Matching holdings therefore does not establish matching tax outputs.

The [forecast category audit](spikes/forecast-category-order.md) fixes both reference-clean shared/budgeter band differences. Their monthly histories already matched; compiled declaration order now supplies the sampling dimensions. With seeds aligned, 75 accepted cases match the compared forecast cells. Two unlike-unit sampling policies and ten nonzero-reference diagnostic cases remain different; four further tables match despite reference diagnostics. Earlier band comparisons using native seed 19 against the reference's fixed seed were not matched-configuration evidence.

[Research](RESEARCH.md) links the financial foundations and distinguishes accounting claims, contractual obligations, legal judgments and forecast assumptions. [Validation](VALIDATION.md) states the current executed checks. The half-size objective and full feature parity remain goals, not achieved results.

Compiled `Book` collections have a public read-only boundary, including owned books and clones. Source edits require recompilation; independent queries use standalone expression programs. The following [event-selection repair](spikes/event-selection.md) replaces all fourteen internal arena-mutating fixture sites with canonical borrowed selections, preserving source identities through preparation, inference and replay. The [API proof](spikes/compiled-book-api.md) records the preceding public boundary.
