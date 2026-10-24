# Loan starts as dated, staged transitions

This records the isolated spike. Its lifecycle implementation is now integrated with compact components and the shared endpoint linker. Main collects a borrowed opening iterator directly into the agenda, avoiding the spike's intermediate opening vector. Main also corrects the spike's funding-law test to use the reference's positive owed-value projection: `value(from.balance, USD) == 300 USD`; raw inventory remains −300. `../field-reference.json` records the identical reference fixture check. The measured isolated test counts below remain historical.

Reviewable isolated prototype: `/tmp/axiom-sol-loan-spike/loan-lifecycle.patch`. It applies to repository root at checkpoint `0c481e5`; main was not edited or committed. Four production files change, with one new integration test file. Public financial types/APIs are unchanged. This patch does not touch the history representation, record/freeze implementation, register renderer, expression projection, or LSP.

## The paradigm

A loan start and a scheduled occurrence are distinct typed inputs to the causal fold:

```rust
enum ContractAction<'a> { Start(LoanStart<'a>), Installment(Day) }
enum LoanStart<'a> { Reconstructed(Day), Written(&'a Event), Advance(&'a Event) }
```

`ContractAction::resolve` classifies a start before consulting an installment grace window. Only an `Installment` adjudicates a due day, advances the schedule frontier, or enters `Run.kept`. All starts pass through `begin_loan`, which computes/stages amortization state before applying the corresponding ordinary financial primitive.

| Start intent | Financial primitive | Cash | Debt | Scheduled occurrence |
|---|---|---|---|---|
| Actual advance marker | One balanced debt → holding transfer | Principal arrives | Principal owed | None kept |
| Reconstructed opening | Ordinary debt opening at the observation boundary | None | Terms imply the balance before that day | None kept |
| Authored opening | Ordinary debt opening with the stated lender balance | None | Authored amount | None kept |

This removes the manual cash-first/debt-later origin implementation. The existing mover installs both endpoints before evaluating movement laws. LoanState is staged before that movement, and the existing event checkpoint rolls it back with money/history if posting faults. A `require` law remains an audit diagnostic under existing semantics; it does not reject and rewind the factual movement. The rollback test uses a real missing-price posting fault.

Reconstruction is now immutable **agenda work**, ordered before other work and authored cash on the same day. Preparing a run does not install future loan balances or LoanState. The agenda installs each debt opening only when the fold reaches its date; continuation checkpoints rewind the agenda cursor, state, positions and opening history together. No future-dated record is appended ahead of older activity. The implementation calls existing `opening`/`post` primitives rather than writing history rows directly, so it can retain the upcoming canonical history tape.

Automatic openings follow reference eligibility: loan origin must be strictly before the first economic fact, or the book must have no economic fact. A written debt opening on any day, or a written origin marker, suppresses reconstruction. A loan first made during the journal needs its actual start written; terms alone do not manufacture debt or cash. For a loan-only book, the inferred opening also establishes when monitoring starts. This is an observation-window consequence of a real dated opening, not a paid-off-balance monitor exception.

The contextual endpoint resolver now treats loan names as debt places for authored openings and balance assertions, as it already did for incoming transfers. This prevents an unused Value-namespace alias from being opened/read instead of the Contract-namespace loan position. It does not change general expression receiver lookup; root's Context field-projection work remains separate.

## Current vs reference behavior

Executed archived reference source directly, including:

- `cargo test --offline -p axiom-engine loan_`: 20 passing tests, including the five opening fixtures and eleven loan fixtures.
- `cargo test --offline -p axiom-model --test loan_opening`: 17 passing tests.
- `cargo test --offline -p axiom-model --test loans`: 21 passing tests.

Reference `model/src/lower/record.rs:992` lowers an origin into `TxnKind::LoanOrigin` with one owned debt-to-cash flow; it does not use an installment occurrence. `model/src/lower/loan_opening.rs` lowers inferred debt openings in opening mode and requires strict `made < first_fact`, except for a factless book. Written debt openings take precedence. `engine/src/promising.rs` materializes/settles scheduled occurrences separately. `loan_balance.rs` additionally reconciles lender assertions against terms, beyond the tab's ordinary balance check.

The copied current implementation had these independently reproduced behaviors:

| Case | Original rewrite | Prototype/reference intent |
|---|---|---|
| Origin January 15, installments start February 1 | InvalidDate before origin branch; no funding/debt | Cash +300, debt −300, zero kept installments |
| Cash-law reads the source balance at an accepted origin | Source is outside lender with zero balance; debt not installed yet | Source is owned debt, −300 before cash law runs |
| Prepare/continuation prefix before future inferred opening | Future loan state already live | No live loan or position until opening day |
| Journal begins before/on inception, no origin marker | Terms silently create debt later | No automatic opening |
| Explicit `home-loan 280 USD` opening | Unresolved Value endpoint is rejected | Authored debt wins; 100 principal payment leaves 180 owed |
| Loan-only book | Opens debt, but monitor begins at today | Opens debt without cash; monitoring begins at loan opening |
| Invalid amount on an origin marker | Legacy branch can ignore/override it when date accepted | Rejected, without fallback reconstruction |

The reference pre-book fixture was ported numerically: 120,000 at 6% for 36 months, originated 2025-01-15 with first installment 2025-02-01, opens owing 85,591.44 on 2026-01-01. Keeping that day's twelfth installment posts **427.96 interest + 3,222.67 principal**, leaving **82,368.77 debt** and cash **896,349.37** from a 900,000 opening. Both original rewrite and prototype already match that numerical case; the work fixes lifecycle/ordering, not its annuity arithmetic. The reference fixture's prose says 428.96 in one place, but its executed assertion and actual amount are 427.96.

## Unmodified 07-landlord oracle

The probe loads all 19 source files from `/workspace/axiom-reference/claude/examples/07-landlord` unchanged, and the actual embedded reference systems. It compares raw owned debt/cash, not presentation signs. Reference `Plan::run` deliberately includes later authored facts beyond `Options.today`, so a dated oracle must use `Plan::start` followed by `Ledger::advance(day)`. An initial exploratory run using `run` was corrected before the evidence below was captured.

The verified probe asserts exact matching debt and rental-bank cash at nine checkpoints, including the dates below. It also compares all **22 principal/interest components of 11 installments** against actual reference runtime flows. Reference principal destinations have role `Tab(lender)` while interest destinations are `Outside(lender)`; their displayed path can both read `lender`, so the probe prints roles to avoid confusing them.

| Day | Raw debt, both engines | Rental-bank cash, both engines |
|---|---:|---:|
| 2024-12-17 | 0 | 0 |
| 2024-12-18, funded | −279,000.00 | 6,307.70 |
| 2025-02-01 | −278,759.79 | 2,938.11 |
| 2025-03-01 | −278,518.22 | 5,928.52 |
| 2025-06-01 | −277,785.33 | 1,908.75 |
| 2025-12-01 | −276,282.05 | 3,582.61 |
| 2025-12-29, paid off | 0 | 0 |
| 2025-12-31 | 0 | 0 |
| 2026-12-31 | 0 | 0 |

The original rewrite at inception instead has zero loan debt and rental-bank **−272,692.30**, with InvalidDate. At 2025-12-31 it has a spurious positive loan position **276,282.05**, rental-bank **−259,094.51**, and 40 errors (28 assertion, 11 inference, one invalid date). The prototype and reference both retain five unrelated bill/deposit assertion errors. Matching those counts is **not** a claim of complete loan equality: in 2026 the prototype still emits a false warning about twelve missed home-loan installments after payoff; reference has stopped waiting for that loan.

## Validation and size

- `cargo test --offline -p axiom-kernel`: **182 passing tests**, including 10 new integration cases and two new private continuation/staging cases. Unchanged forecast and historical-reconstruction regressions pass.
- `cargo clippy --offline -p axiom-kernel --all-targets -- -D warnings`: passes.
- `cargo fmt --all -- --check`: passes.
- The corresponding baseline has **six failing / four passing** new integration cases, plus **two failing** private staging cases. Logs are retained in `baseline/results.log` and `baseline/staging-results.log`.
- `cargo run --offline --manifest-path probes/Cargo.toml -- --verify`: exact raw oracle assertions pass.

Commands use `/workspace/toolchains/activate`, `CARGO_TARGET_DIR=/tmp/axiom-sol-loan-target`, `CARGO_PROFILE_DEV_DEBUG=0`, and `CARGO_INCREMENTAL=0`. Baseline/reference builds use separate targets. No dependency is added.

Formatted production delta: ledger −70 lines, calendar +42, compiler +5, new lifecycle module 162 lines: **+139 production lines** overall. The new module also contains 45 unit-test lines; the separate integration tests are excluded from that production count. The design replaces manual debt writes and preparation-time installation rather than adding one origin-date bypass.

## Compatibility questions deliberately left visible

1. **Planned intent.** The legacy forecast emits generic Planned Keep events. A Keep on the exact inception date is still classified as an advance, preserving current forecast economics/tests. Generated installments and a projected cash advance need distinct plan intents to close this ambiguity; changing a date filter silently would change existing economic outcomes.
2. **Loan closure/monitoring.** The paid-off loan continues producing missed-occurrence warnings in the rewrite. This needs an explicit settled lifecycle/stream rule, not a `balance == 0` exception bundled into startup. No such exception is added here.
3. **Full amortization/reconciliation parity.** Reference accepts a short payment that covers only part of interest with zero principal; current `LoanState::advance` rejects payments not covering interest. Detailed `loan-balance` explanations, resets, explicit lender-opening/recast policies, and all prepayment schedules were not made equivalent by this patch.
4. **Observation definition.** Existing `Book::observation_start` omits some reference fact categories (notably split). The patch retains that public definition rather than expanding journal semantics opportunistically.
5. **Expression receiver names.** Contextual transaction endpoints now resolve loan debt correctly. General named receiver/property projection remains root's separate task.

Artifacts: `loan-lifecycle.patch`, `tests-final.log`, `landlord-prototype-reference.log`, `landlord-baseline-reference.log`, executable `probes/`, and baseline reproduction in `/tmp/axiom-sol-loan-baseline`.
