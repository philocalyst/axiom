# Monotone missed-count spike

Recommendation: coherent optional performance patch, with explicit state/line tradeoffs. Main was read only. `monotone-missed-progress.patch` modifies only kernel `ledger.rs` and passes `git apply --check` against current main (2026-10-24). The snapshot includes the integrated dense contracts, typed history origins, loan lifecycle/loan-arena work; none of those hooks change.

## Mechanism

Replace each `Option<Day>` frontier with Copy `PromiseProgress { through, missed, first }`. Adjudication extends the prefix once, excluding the kept due, and saves/restores the whole progress with the existing Undo entry. Final monitoring combines those counters with only the unresolved suffix whose `missed_on(due) <= run.at`. The kept journal remains unchanged for reports, provenance, and duplicate financial effects; monitoring no longer scans it for every contract.

This removes the P*K search without another index, journal, schedule vector, or mutable model field. Incoming/no-deadline/outgoing contracts retain suffix monitoring; Agenda is unchanged. `monitor()` takes its fixed horizon from `run.at`, avoiding a second freely varying horizon parameter.

## Why finalized misses cannot become kept

`Book::keeps` projects the chronological event date onto the immutable, active scheduled-day set, within a fixed reach, choosing the earlier due on ties. This projection is monotone. If a later event selected an earlier due than an earlier event, both selected dues would lie within both reach windows; nearest-distance ordering and the stable tie rule contradict the reversal. Waivers, ends, and temporal schedule changes remove/change members of the fixed set; they do not mutate it during evaluation. The event-date active check can reject a keep but cannot reverse accepted projections.

A missed work item matures strictly after due + reach (`max(reach, deadline) + 1`), so no subsequently accepted keep can select that due. Fixed calendar-span translation, max, and +1 preserve maturity ordering. A selected future due cannot hide another active due between the event date and selected due: that intermediate due would be closer. Thus advancing through a future nearest due does not count future misses beyond the current event/horizon.

Internal forecast `Installment(due)` is generated at `event.day == due`, including non-loans, and is chronological. Arbitrary fabricated private events with a different due/date relationship are outside this proof and are not an authored/API input. Exhausted loan payments return before progress. Existing duplicate guard (`through >= due`) prevents counting twice while preserving the current duplicated journal/post behavior.

Progress is staged on the stack until claim creation succeeds. Existing group/nested rollback undoes claims and the whole progress. Branch rewind restores the historical prefix; monitor itself never mutates progress. Existing continuation prepares with the final horizon, advances the prefix through its cutoff, and never reassigns `run.at`: it does not accumulate against a prefix-horizon window that subsequently changes.

## Two real observation-window traps

The original claim interval and diagnostic interval differ and must stay independent.

1. No authored observations, additional March 1 incoming rent keeps, monthly from January 1, grace 60d, due 1d, final March 2. Without a reconstructed loan, Agenda's observation start is None, so baseline monitor starts at March 2: no missed warning and no receivables. A naive unwindowed progress count reports January/February incorrectly.
2. Add an otherwise unobserved loan originated January 1. Its reconstructed opening makes Agenda's diagnostic window start January 1. Baseline now reports **2 missed occurrences since January 1**, but still creates **zero rent receivables**: the original first claim-resolution interval begins at the March 1 keep. Simply counting the old claim loop loses these diagnostics; simply extending that loop creates incorrect receivables.

The patch iterates the union of the initial diagnostic-prefix and original claim intervals, counts only within the diagnostic window, and creates claims only within the original claim interval. Subsequent extensions already share the frontier. No observation window, Agenda work, economic policy, or diagnostic policy is broadened.

The new regression exercises both cases at three final horizons, two historical cutoffs, and repeated duplicate/single/empty branches. A second regression rejects a first keep after adjudication using a missing foreign price, checks that rejection actually removed its kept entry, then retries and reuses branches. Existing long-grace, reach/deadline, late-receipt, same-day settlement/writeoff, waiver/end, and nested branch regressions also pass.

## Frozen behavior

`oracle-comparison.json`: **110 files, zero byte differences** between baseline and candidate:

- Full Run Debug for unchanged reference examples 04-freelancer, 07-landlord, 08-expat, 11-sam and physical asset-parts at March 2 / December 31.
- All 16 query views, whole-ledger and checking targets: 320 serialized tables.
- Ten fixed-seed forecasts (five projects, inference off/on, 8 requested paths).
- 72 full runs crossing grace 0/15/60 days, incoming/outgoing, explicit/no deadline, waiver/end controls, three observation dates, duplicate and out-of-window keeps.
- Six window counterexamples and two rejected-keep outputs, plus full economic/history equality against independent replay across reused branches.

These are baseline semantic/effect/diagnostic preservation checks, not a claim that existing example checks are clean or that reference parity has improved. Existing diagnostics remain byte-identical. Raw state, queries, forecasts, failed benchmark counterexample, and all measurements are preserved here. The initial benchmark incorrectly put `^codes` after a keep; the parser rejected those forms. `rejected-coded-keep-bench.stderr` preserves that failure; the final benchmark uses the supported bare dated contract form and asserts 12,000 actual kept entries.

Final candidate: **227 kernel unit/integration tests pass**, strict kernel all-target Clippy passes. Full workspace/browser/WASM testing remains the integrator's check; main was never mutated.

## Release measurements and actual cost

Serial release, LTO disabled and 16 codegen units identically for both binaries, `--no-default-features`; `StatsAlloc` surrounds complete evaluation after compile/warmup. Pinned sequential order baseline/candidate/candidate/baseline, five evaluations per case per invocation (10 observations each). All cases have 12,000 actual non-loan Keeps. Times are whole-fold medians, not isolated monitor time; this shared machine is noisy.

| Case | Baseline ms | Candidate ms | Alloc/realloc calls, both | Total bytes baseline -> candidate | Retained Run bytes, both |
| --- | ---: | ---: | --- | --- | ---: |
| 12,000 contracts, one keep each | 104.930 | 40.944 | 12,022 / 24 | 6,528,033 -> 6,720,033 | 6,427,121 |
| 1,200 contracts, ten keeps each | 27.518 | 22.218 | 1,222 / 21 | 4,510,513 -> 4,529,713 | 4,496,001 |
| Incoming/deadline; same 1,200/12,000, 2,400 agenda claims | 156.296 | 176.964 | 2,421 / 7,618 | 15,443,849 -> 15,463,049 | 5,150,193 |

The first two improve 2.56x / 1.24x. The claim-heavy whole fold does not show a reliable gain: this pinned batch is 13% slower, whereas the initial concurrent batch was faster. Do not claim a general agenda/claim speedup. Raw batches and min/median are retained; `bench-summary.json` summarizes the pinned batch. The claim-heavy engine has other work outside this eliminated search.

Measured layout: old `Option<Day>` 8B, new progress 24B; **+16 bytes per contract** while Fold or continuation lives, including each cloned worker. Undo remains **152B** in both variants, so its existing vector does not grow per entry. Allocation/reallocation call counts do not regress; total allocated bytes rise exactly 16*C. Returned Run retention is identical because progress is Fold-only. This is not a total-byte reduction.

Formatted production `ledger.rs` grows **18 physical lines** (2674 -> 2692 before cfg(test)); monitor itself drops the kept-filter/peek/merge machinery, while safe window handling and the explicit state cost more than it removes. This is not a source-line reduction. The tradeoff buys the asymptotic fix and explicit immutable-prefix invariant. No schedule-storage file is touched.

## Reproduction / artifacts

- `monotone-missed-progress.patch`: focused integration patch including two regressions.
- `monitor_probe.rs`: release oracle/allocation executable source; snapshots have it under kernel/examples.
- `baseline-instrumented-ledger.rs` / `candidate-instrumented-ledger.rs`: original test-only raw-output hooks; excluded from integration patch.
- `baseline-layout.txt`, `candidate-layout.txt`: actual Rust type sizes.
- `baseline-oracle/`, `candidate-oracle/`, `oracle-comparison.json`: all raw outputs and SHA256 comparison.
- `*-bench.jsonl`, `*-pinned-*.jsonl`, `bench-summary.json`: initial and pinned raw measurement batches.
- `final-candidate-tests.txt`, `final-clippy.txt`: validation.
- Earlier exchange/item-basis and both register candidate reports/patches remain unchanged in their original directories.

Use separate target directories for baseline/candidate. Environment: PATH=/workspace/toolchains/cargo/bin:$PATH, CARGO_HOME=/workspace/toolchains/cargo, RUSTUP_HOME=/workspace/toolchains/rustup, CARGO_INCREMENTAL=0. Release: CARGO_PROFILE_RELEASE_LTO=false, CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16; cargo build -p axiom-kernel --no-default-features --release --example monitor_probe, then run `monitor_probe oracle OUTPUT_DIR` or `monitor_probe bench`. Debug tests: CARGO_PROFILE_DEV_DEBUG=0 cargo test -p axiom-kernel --lib --tests.
