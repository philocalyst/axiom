# Observational goals: isolated Stage 1 implementation

Status: implemented and verified in `/tmp/axiom-goal-stage1/candidate`; not applied to main. Base is exact commit `8f47bb0952ad58fce0d13ad4d4003e20622dbe09`. The patch adds source-backed intent to the existing forecast, without another financial fold or sampled account ledger. This is a demo extension, not reference-language parity. Stage 2 callers and Spend/Keep remain outstanding.

## Source and ownership contract

The optional bundled `planning` module defines an independent root kind, without inheriting `entity` financial laws:

```axiom
use std
use planning
base USD

entity goals/home : forecast-goal
  target 50000 USD
  due 2028-12-31
  metric liquid
```

The schema requires `target amount`, `due date`, `metric one of liquid | worth`; `active bool` is optional. Normal source declarations, the existing kind/slot compiler, expressions, dated amendments and inheritance own persistence. There is no new grammar, Book arena, JSON sidecar, browser goal registry, or money reservation. Books without `use planning` do not load its source/schema. User-defined compatible `forecast-goal` kinds also work.

Discovery reads active intent at the forecast origin using `Book::active_at`, then freezes effective target/due/metric for that forecast. An inactive record is excluded; a later reactivation affects forecasts whose origin reaches that date. It does not start a new intent episode during an already running forecast. Generic compiler schema errors remain ordinary source errors even for archived entities; only projection/domain checks skip inactive records.

Targets are signed base-currency thresholds, compared with `>=`. Negative floors are valid. Different units and due dates before the origin produce attributed Goal diagnostics. This adapter does not impose progress ratios or target nonnegativity. Existing optional `name` text metadata supplies a caption.

`Book::property_at_source` returns a small `PropertyView { value: PropertyRef, location: Location }`. It uses the SAME `property_run` winner as `property_at`/`property_segments`; there is no new temporal resolver, syntax scan or cache. The new view attributes an invalid dated target to its actual amendment, including its source file. Closed values evaluate existing ExprIds with `Constant` through the existing controlled expression environment.

Forecast results own each row's name, optional caption and resolved source path once. This is necessary because scenario compilation creates a local Book which is dropped before the result reaches a caller. Locations/anchors retain canonical source identity; no per-path label copies or public Forecast lifetime are introduced. Ordinary source inspection, definition and rename remain the existing pipeline; the earlier immutable persistence evidence covers that pipeline. This implementation does not introduce a dedicated Goal LSP service.

Names share the ordinary Value namespace. Exact collisions follow the compiler's existing diagnostics; suffixes also follow its existing ambiguity rules (`addresses.rs:334` considers all Value definitions). Four actual source-admission controls confirm this on both the frozen baseline and candidate: `assets/home` alone accepts either `home` or `assets/home` in a transaction; adding `goals/home` rejects the abbreviated transaction with `ambiguous_name`, while the full-path transaction remains admitted with exactly the same financial payload after excluding the source revision and new Goal field. `namespace-cases.json` and raw outputs preserve the exact sources. Sampling noninterference is established separately by the bootstrap controls below. Noninterference means no Goal financial behavior; it does not exempt declarations from source-name binding. Stage 2 generated records should use stable qualified machine names checked for source collisions, with friendly `name` captions, and validate the entire proposed source through Session preview before applying. User-authored names keep ordinary diagnostics.

## Observations and coverage

`Forecast.goals: GoalTable` contains typed rows and source-attributed diagnostics. Empty tables are omitted from JSON, preserving ordinary forecast payloads. Rows carry metric, target, deadline, last observed checkpoint/value, first observed committed crossing, terminal attainment, typed coverage, and optional sampled counts.

Liquid observes the SAME scoped free cash/debt selection and due-obligation subtraction as the existing committed Liquid band. Sampled Liquid values are the existing committed value minus each lane's existing cumulative bootstrap spending. The hook runs on the existing unsorted lane values before their existing percentile sort. It neither draws random values nor adds dates. Worth observes the SAME scoped committed Worth valuation; it has no sampled probability because the current model has no separate sampled Worth state.

`attained: Option<bool>` is present only if the exact deadline was observed. `first_observed` is the committed path's first observed crossing, which may precede a later terminal failure. `GoalSamples.attained/evaluated` counts threshold attainment at the row's last covered checkpoint; `ever_observed/evaluated` counts lanes crossing at any observed checkpoint up to that point. Consumers MUST use coverage and the observation day before labeling a ratio as a deadline probability. There are no per-lane first-crossing dates or first-passage distribution. Denominators are actual generated lanes (requested 17 becomes 24), include failures to attain, and are absent when no sampling history exists. A deterministic fallback is not presented as thousands of independent samples.

Coverage is `deadline`, `off_grid`, `horizon`, `cancelled`, or `unavailable(Code)`. A February 15 deadline on the unchanged month-end grid reports its last prior checkpoint and `off_grid`, with no terminal claim. A deadline beyond the horizon is `horizon`. First observed crossing is checkpoint evidence, not continuous first passage. Calendar/RNG draws are unchanged; weekly and continuous-zoom presentation remain future caller work and must not silently alter the sampled date grid.

Completeness is metric-specific at the shared valuation aggregation. An unpriced illiquid asset leaves Liquid known while Worth is unavailable. Canonical partial posting endpoints with unknown selected quantities mark the corresponding metric unavailable (`Inference`) rather than treating absence as zero. Missing nonzero conversions mark `MissingPrice`; original bands retain their old omit-unpriced behavior. The existing conversion Option does not distinguish missing quote from conversion-capacity failure, so this status is deliberately conservative. No new valuation engine or blanket “any diagnostic means unknown” rule is used. Existing arithmetic failures remain forecast failures. Hard `require` diagnostics do not censor sampled lanes.

Cancellation is checked before scenario/discovery work, per discovered definition, per ancestor and schema diagnostic, and at each existing expression node through `Environment::cancelled`. No partial discovery is presented as complete: published partial rows finish as cancelled and the existing overall cancelled flag is set. Pre-cancelled requests skip discovery. The unchanged scenario compilation phase is not newly made internally cancellable.

## Verification and sealed artifacts

Only private direct `rustc` builds were used, with one compiler at a time and two codegen units, against the exact pinned dependency closure. No Cargo target/cache writes, main edits, browser/WASM claim, allocation benchmark or timing comparison was made.

* New Goal integration suite: 12 parallel / 11 serial tests pass, including worker-count equality, terminal decline after crossing, signed floors, actual lane counts, unchanged financial bands/queries, explicit off-grid/horizon coverage, missing price/quantity distinctions, units/window errors, scope, scenario-local source ownership, temporal property API equivalence, actual amendment spans, and inactive/reactivated snapshots.
* Existing affected suites: forecast policy 6, calendar landings 10, property atoms 5, temporal budgets 14 pass.
* Strict direct Clippy (`-D warnings`) passes for the library and new integration suite. Rustfmt check passes on changed Rust source. Patch apply-check passes against a fresh exact-base archive.
* Fourteen complete forecast payload controls match the frozen baseline exactly after removing ONLY the new Goal field. Full candidate serial/parallel payloads, including goals, match exactly. Controls cover category bootstrap, growth, three contract cases, three loan cases, partial known FX, missing prices, owner scope, ordinary source intent, scenario-only intent, and dated amendments. This is bounded exact evidence, not a proof for all source programs or pre-cancelled response shape.
* A deterministic private harness imports the ACTUAL production Goal adapter and existing public APIs. Pre-cancel takes one checkpoint; started discovery cancels after 82 checks with 6/200 partial rows all cancelled; a 2,047-node caption expression cancels after 353 checks without a false schema error or published row. This checks administrative work directly, without timing assumptions.

Patch SHA256: `0c1efa68313157fa7a223fd0568518e8a17ff6d3305531fa6dea51d739d88846` (49,968 bytes). Frozen baseline rlib SHA256: `3e7a808f886029983847bbdee0c09780da6f21db5940c563bb831010878c1ca6`. Final candidate parallel/serial library hashes and all changed-source hashes are in `pins.json`; `evidence.tar.gz` carries the commands, fixtures, outputs and control harness source. Large private binaries remain under `/tmp/axiom-goal-stage1/artifacts` (some compressed after verification). The source tar contains only changed files; the patch is against the named base.

Reproduction using the retained private closure: `python3 /tmp/axiom-goal-stage1/compile.py`, then `python3 /tmp/axiom-goal-stage1/final-checks.py`. Rustfmt and apply-check commands are recorded in the evidence. Frozen manifest is `/workspace/axiom-against-root-integration/frozen-goal-baseline.json`.

## Actual budget and remaining work

Production net delta is **502 lines**, tests **431 lines**, with no dependency additions. Production: Goal adapter/result types 371; shared projection +44 (111 added/67 removed); forecast integration +61 (85/24); located property API +17 (25/8); module registry +1; optional schema +8. This exceeds the earlier 151–295 estimate; typed source diagnostics, located temporal selection, honest completeness and cancellation account for real necessary work. It is not a half-codebase claim.

Retained `Book` size is unchanged at 1,912 bytes on these builds. Forecast result header grows 104 to 152 bytes for the two GoalTable Vec headers. Loaded Goal records still cost ordinary source definitions/properties. Once discovered, each result owns row metadata and labels; each Liquid goal allocates one **byte** per actual lane in Rust's `Vec<bool>` (not bitpacked), in addition to vector capacity. There is no full sample-by-date ledger. Runtime reduction costs O(Liquid goals × actual lanes × observed checkpoints), plus committed row observations, and strict completeness scans selected posting endpoints only for metrics with valid goals. The existing per-date position buffer now also retains optional completeness metadata; there is no zero-allocation or throughput claim.

Stage 1 deliberately stops at a sealed core/source/result contract for review. Stage 2 still needs a small actual CLI/WASM/worker/browser consumer, existing Session source edit/preview/undo/Git integration, typed diagnostic display, and deadline markers/cards using the continuous timeline. CLI success handling must consider Goal diagnostics without confusing unmet thresholds with errors. No browser-only Goal state should be added. End-to-end line cost remains unmeasured until that work exists.

This does not implement planned consumption/Spend-Keep, arbitrary-account sampled goals, allocations/reserves, deadline-driven sampling grids, dynamic intent episodes, sampled Worth/FI models, or the demo's full interaction surface. Existing budget allowances remain separate. Those gaps need explicit future work; adding them to this small observation adapter would misrepresent the current financial path representation.
