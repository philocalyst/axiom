# One expected loan program, separate from posted debt

Review patch: `/tmp/axiom-sol-loan-schedule-current/expected-loan-schedule.patch`. Tested prototype: this directory. Original audit and its executable/source cases remain unchanged at `/tmp/axiom-sol-loan-audit`.

Main was never edited. The prototype was refreshed from main, then rebased in /tmp onto Contracts and typed HistoryOrigin/register work. The patch preserves those changes. It excludes unrelated debt-predicate reversions. `integration-base/` retains the exact source context for applying the patch; application checks there pass. Root's subsequent `Book.is_loan/is_debt` cleanup and private Snapshot getter migration intentionally remain outside this patch. The two new-code legacy `loan_names` predicate calls should use the central predicates when integrating, and new Snapshot field reads should use getters. No further rebase was done, as requested.

## Implemented model

The compiler builds one immutable expected schedule per first-declared loan contract after name linking, temporal terms and governance. Its private rows are exposed through borrowed `Book::loan_schedule()`, `LoanSchedule::entries()` and `payments()` accessors. There is no promise-row mutation or public Vec escape. Contracts.get/index_of and first-declaration lookup semantics are preserved.

The pure walk merges typed `Rate`, finite `Pay`, and known-authored `Prepay` inputs in date/rank order. Pay dates are strictly after inception and bounded by the declared N installments. Direct actual principal transfers and exchanges use the shared quantity decoder; statically bindable compound principal uses the existing compound binder. Holdings/unknown-dependent components are not guessed. Written installment excess becomes a Prepay after the normative Pay on that due day; a short stated amount does not overwrite expected principal.

`LoanState.advance` remains the single normative payment recurrence. Rate/recast uses the existing annuity primitive. Shortening a loan finds its new finite limit by bounded lookahead through that same recurrence, not a second formula. Rate changes after shortening retain the shorter remaining term. Zero-principal rounded payments are supported within a finite term, and its last payment clears the remaining quantum.

Expected principal is independent of observed debt. Authored openings update the ordinary posted position; they do not seed or close the expected program. Reconstructed openings read the table before their causal day. Actual and projected money still goes through the one existing mover. A source Advance is still a balanced debt-to-cash movement, staged before its laws.

## Shared consumers and explicit generated intent

- `Book::occurrence_days` supplies finite loan support to forecast, agenda, promise adjudication and missed monitoring. Ordinary contracts keep their existing calendar iterator.
- `Book::promise_amount` obtains loan totals from the same expected Pay row, so Agenda no longer shows zero or unbounded dues for loans.
- Authored and generated loan payments use the expected interest/principal split. An explicit observed amount pays at most its total in interest and leaves nonnegative principal; it can disagree with the normative schedule without changing its ordinary Pay step.
- Generated contract work is `Action::Installment(due)`. It never passes through the source-advance classifier, even if a calendar cadence includes inception. The production planner is shared with raw-state tests.
- Generated occurrences follow same-day authored money and precede assertions, matching reference `Moment::after_flows`. A test includes same-day cash and an assertion that only succeeds with that ordering.
- Completed loan principal is covered by its contract when inferring spending habits, preventing a second learned payment stream after the finite contract ends.

No live `balance == 0` or `balance <= 0` close flag exists. The existing kept Journal and frontier/monitor mechanism remain; only their expected due set changed.

## Independent reference evidence

The original 18-case audit supplies 17 comparable financial cases and one unsupported reference-report boundary. The new tests assert the four raw forecast cases, all twelve observed/support cases, and the applied-prepayment boundary. The eighteenth case retains a typed-plan invariant test but is not misrepresented as a valid raw-report oracle: reference panics when forecasting before that future-first-fact checkpoint.

All zero-rate forecast cases below have principal300 and three payments100, due February/March/April. Raw balances are USD and are distinct from positive-owed expression projection.

| Case | Inception | Final cash / raw debt |
|---|---|---|
| Observed cash1000; no written advance; inception Jan15 | No funding | 700 / credit+300 |
| Same, inception/cadence Jan1 | Jan1 skipped as an installment; no funding | 700 / credit+300 |
| Loan-only book | Debt-only opening−300; cash0 | −300 / 0 |
| Future written Jan15 advance | Cash1300, debt−300 | 1000 / 0 |

The reference's omitted-advance credit behavior is preserved rather than silently repaired. Its dynamically applied payoff limitation is also explicit and tested: a payoff absent from Book compilation clears observed debt, but does not rewrite the compiled expected stream; subsequent installments can create a credit. No hidden dynamic policy was added.

The observed cases independently check:

- An unpaid loan remains owed300 but has exactly three expected/missed dates.
- Direct payoff before the first due produces no expected installment.
- Payoff after, or on, an unkept due preserves that earlier miss while eliminating later support.
- Partial principal100 shortens to two expected payments without pretending those payments occurred; observed debt stays200.
- Overpayment400 leaves raw credit100 and no future dates.
- A new draw or authored debt opening after payoff leaves actual debt100 but does not silently reopen the original schedule.
- A zero authored opening still has the original three expected/missed installments.

Additional archived-reference executions under `/tmp/axiom-sol-loan-schedule/reference-extra` check the shared compound binder, both rate/prepayment orders, and a one-cent principal. Reference values include:

| Case | February interest / principal | March interest / principal |
|---|---:|---:|
| Rate12% then prepay100 | 2.00 / 100.01 | 1.00 / 99.99 |
| Prepay100 then rate12% | 2.00 / 99.50 | 1.00 / 100.50 |

The one-cent/three-payment reference produces principal0,0,0.01 and no error. These numbers are asserted in the prototype. The original audit sources/results have not been altered.

## Original landlord project

`probes/` loads all 19 original `07-landlord` files and actual reference systems unchanged. The final oracle asserts all nine raw debt/cash checkpoints and all 22 principal/interest components for eleven installments. `landlord-current.log` is the execution record.

On 2026-12-31, both engines have debt0 and rental-bank0. The former false warning about twelve home-loan misses after its 2025 payoff is gone. Both retain the paycheck and manager-fee warnings and the same five unrelated bill/deposit assertion errors. This is financial loan/support evidence, not a claim that the example is clean or that every loan/report behavior is equivalent.

## Intentional legacy change

The old regression had only a future April Keep, a December forecast cutoff before any observed fact, and expected terminal worth0. It implicitly relied on treating a generated inception-day Keep as funding. Reference's report cannot resume that pre-first-fact checkpoint, so that fixture cannot justify automatic cash generation.

It is replaced with the supported loan-only reference fixture: an inferred debt-only opening, no cash advance, three projected installments, terminal worth **−300**. The original future-first-fact shape also has its own test: it generates only typed February/March installments, excludes the authored April due, and generates no advance. No unsupported reference equality is claimed for its pre-start clock behavior.

Short observed payments now follow reference's interest-first, nonnegative-principal split instead of the old recurrence's “must cover interest” rejection. The expected schedule remains normative. Existing rate expiry, reconstruction-vs-authored economics, continuation rollback, payoff, loan consequence and field-projection tests all pass.

## Verification and size

On the rebased isolated prototype:

- `cargo test --offline --workspace`: **230 passing tests**.
- `cargo clippy --offline -p axiom-kernel --all-targets -- -D warnings`: passes.
- `cargo fmt --all -- --check`: passes.
- The actual unchanged-landlord raw oracle passes.
- The focused patch applies to `integration-base/`; it does not contain reversions of root's is_debt predicates, Contracts container or typed history/register work.

Commands use `/workspace/toolchains/activate`, `CARGO_TARGET_DIR=/tmp/axiom-sol-loan-schedule-target`, `CARGO_PROFILE_DEV_DEBUG=0` and `CARGO_INCREMENTAL=0`. Root's later Snapshot getter conversion is an integration adaptation, not part of the tested source checkpoint.

The patch adds **333 formatted production lines** net against the recorded integration base: ledger+12, lifecycle module+267, model+41, compiler−1, forecast+14; agenda/query substitutions are line-neutral. Tests and the 18 frozen source fixtures are excluded. There is no new production dependency or separate loan expression/flow interpreter.

## Allocation cost

`profile/` uses stats_alloc over warmed compilation and 100 evaluations. The candidate and captured root baseline include the Contracts/history changes; the timing numbers are debug-build observations, not a controlled optimized benchmark. The structural storage cost is the useful planning number: **96 bytes per immutable expected row**, plus map metadata. Rows are shared by every evaluation/forecast branch through the borrowed Book and are never cloned with Fold.

| Fixture | Expected rows / payload | Added retained compile bytes | Baseline → candidate run allocations |
|---|---:|---:|---:|
| No loan | 0 / 0 | 0 | 18 → 18 |
| Three payments | 3 / 288 | 608 | 21 → 21 |
| 360 payments, pre-book opening | 360 / 34,560 | 34,880 | 24 → 24 |
| 360-term loan paid off before its first due | 1 / 96 | 416 | 23 → 21 |

Measured run allocation bytes are unchanged for the normal 3/360 cases. The paid-off case drops diagnostic allocation with the false miss. Compilation performs one temporary input collection and retains the shrunk row vector. A full360 schedule measured about95 KB total compile allocation versus25 KB baseline, retaining about51 KB versus16 KB including the rest of Book. Run preparation replaces pre-book recurrence replay with a row lookup. Detailed counters and indicative timings are in `allocations-current.jsonl` and `allocations-current-baseline.jsonl`.

A shortening Prepay may run bounded recurrence lookahead up to the remaining term. This shares the arithmetic and allocates no additional table; many small prepayments can increase compilation time. A streaming input merge/compact row layout would be later optimizations, not additional state required for correctness.

## Boundaries and next work

- This targets the existing monthly Loan representation and published temporal rates, not the reference's entire reset/index/shared-lender-tab feature set or detailed loan-balance cause explanations.
- Actual/unknown-dependent compound effects are not injected into expected support. Statically known compounds use the existing binder; dynamic inputs retain the explicit compile-from-authored boundary.
- Source Keeps outside an exhausted expected range retain the rewrite's clean no-op behavior; generated events cannot produce them. This was preserved for existing fully-amortized opening regressions rather than inventing new errors.
- Root's static opening-plan refactor is separate; the expected table replaces reconstruction replay without adding startup cache flags.
- The proposed missed-summary/frontier simplification fits this model: support is immutable and finite, and monotone adjudication can carry count/first due with the existing frontier and undo it atomically. It is not bundled here and needs the duplicate/late/grace/claim/rollback proof requested by root. No new kept-row index was introduced.

Artifacts: `expected-loan-schedule.patch`, `integration-base/`, `workspace-tests.log`, `current-clippy.log`, `landlord-current.log`, `profile/`, allocation JSONL, and the preserved independent audit under `/tmp/axiom-sol-loan-audit`.
