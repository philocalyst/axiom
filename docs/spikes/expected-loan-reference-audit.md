# Reference loan planning and closure audit

This is an executed, read-only audit of `/workspace/axiom-reference/claude`. No main or reference production files were changed. The driver, 18 concrete source fixtures, raw results, rendered forecast reports and assertions are under `/tmp/axiom-sol-loan-audit`.

The earlier lifecycle spike's funding-law test confused raw liability sign with expression projection. Reference raw debt is negative while its debt balance projection expresses positive owed value. Root's corrected `value(from.balance, USD) == 300 USD` fixture is the appropriate projection check. This audit reads raw `Ledger::balance`/`Run.holdings` in cents, then converts to USD in the tables below.

## Forecasts do not generate an advance at inception

**No separate synthetic cash advance is generated from loan terms.** Both the engine planning API and the actual Forecast report generate scheduled installments only. This holds when inception precedes the first schedule date and when the cadence itself lands on inception.

Source chain:

- `engine/src/promising.rs:68` creates one `Ahead` residual per selected contract stream. Its only generated work is an `Occurrence { contract, schedule, ordinal, due }`, materialized by `post_occurrence`. It contains no origination generator.
- `model/src/promise.rs:299` starts loan payment due dates at **the day after inception**, then takes at most the term's number of payments. `promise/residual.rs:37` starts at the maximum of the requested schedule ordinal and this first loan-payment ordinal.
- A source advance is `journal::TxnKind::LoanOrigin` (`model/src/journal.rs:694`), lowered as one debt-to-cash flow (`lower/record.rs:992`). It reaches the ledger as a journal fact, not a generated occurrence.
- `report/src/forecast/trace.rs:82` delegates contracts to `ledger.promise`; history-based forecast candidates require `Origin::Written` (`forecast/expected.rs:86`), whereas a source loan advance has `Origin::Occurrence(contract)`.

The basic cases use a 300 USD, 0%, three-month loan and forecast from 2025-12-31 through 2026-06-30. An observed-book case begins with 1,000 cash on 2025-12-01. All four successful Forecast reports contain exactly three contract rows, dated February 1, March 1 and April 1, each 100 USD. None contains an inception advance row.

| Case | What occurs at inception | Generated installment ordinals | Final raw cash / debt |
|---|---|---|---|
| Origin Jan 15, schedule starts Feb 1, no advance | Nothing | 0, 1, 2 | 700 / **+300 credit** |
| Origin Jan 1, cadence starts Jan 1, no advance | Nothing; Jan 1 is skipped as an installment | 1, 2, 3 | 700 / **+300 credit** |
| Loan-only book, origin/cadence Jan 1, no advance | Debt-only inferred opening: cash 0, debt −300 | 1, 2, 3 | −300 / 0 |
| Origin Jan 15 explicitly written as a future source fact | Cash becomes 1,300 and debt −300 on Jan 15 | 0, 1, 2 | 1,000 / 0 |

The observed-book/no-advance cases expose a reference limitation: it still projects principal payments when the journal omitted funding. Payments create a positive lender-tab credit. It does **not** repair the omission by generating a cash advance. Rendered net worth remains 1,000, so an aggregate forecast value can conceal this cash/debt difference. The raw planned flows are all `checking -> Tab(lender)`, never debt-to-cash.

A fifth case mirrors the old rewrite fixture with no past fact and only an April installment in the journal. It is not a reliable reference forecast oracle. `Ledger::start` starts on the day before the first fact (`engine/ledger.rs:84`), hence March 31 rather than the requested December cutoff. The actual Forecast reporter hits its debug assertion at `report/forecast/trace.rs:78`: **“a forecast cannot rewind the checkpoint it goes on from.”** The driver captures that panic as data and continues. Its engine plan emits no earlier occurrences because its clock is already past them. This boundary cannot establish intended automatic-advance behavior.

## Settled monitoring comes from compiled schedule support

**The reference does not close the contract stream by checking its live debt balance.** It compiles amortization once from terms and known journal events, then both monitor and forecast walk the resulting supported payment ordinals.

- `promise/amortization.rs:103` collects prepayments from known, actual flows into the loan's debt tab, in the loan's own unit. Opening-mode flows and outgoing draws are excluded. Two loans sharing one lender/owner tab assign these inputs to the earlier loan.
- `amortization::walk` orders reset, rate, scheduled payment, then prepayment; a full prepayment stops later entries (`amortization.rs:199`). The payment recurrence still includes scheduled payments absent from the actual ledger: those are what the monitor must report missed.
- `Annuity::prepaid` clamps the **schedule** reduction to remaining principal (`annuity.rs:188`). Actual posted cash/debt is a separate ledger result.
- `Promises::amortize_with` stores how many Pay entries remain (`promise.rs:308`). `Annuity::pays(ordinal)` is a range test over the first payment ordinal and that count (`annuity.rs:281`).
- `Residual::at` checks that range (`residual.rs:44`). Monitor startup/advance and forecast startup/advance share it. Neither reads holdings to decide closure.

The following cases originate 300 USD on Jan 1, with 1,000 prior cash and installment dates Feb 1, Mar 1 and Apr 1. “Expected” is the compiled Pay-entry count; “missed” is the number of recorded unkept occurrences. Amounts are raw owned ledger balances, not display projections.

| Authored events | Final cash | Final raw debt | Expected / missed installments |
|---|---:|---:|---:|
| No installment kept | 1,300 | −300 | 3 / 3 |
| Direct principal payoff 300 on Jan 15 | 1,000 | 0 | 0 / 0 |
| Keep Feb 1, direct payoff 200 on Feb 15 | 1,000 | 0 | 1 / 0 |
| No Keep; direct payoff 300 on Feb 15 | 1,000 | 0 | **1 / 1** |
| No Keep; direct payoff 300 on Feb 1 itself | 1,000 | 0 | **1 / 1** |
| Partial direct prepayment 100 on Jan 15; no Keeps | 1,200 | −200 | **2 / 2**, Feb and Mar only |
| Direct overpayment 400 on Jan 15 | 900 | **+100 credit** | 0 / 0 |
| Pay off Jan 15, then draw another 100 on Feb 15 | 1,100 | **−100** | **0 / 0** |
| Pay off Jan 15, then author debt opening 100 on Feb 15 | 1,000 | **−100** | **0 / 0** |
| Keep all three installments | 1,000 | 0 | 3 / 0 |

An additional pair has a prior-origin loan, no advance, and a debt opening on Jan 1. A **zero authored debt opening** leaves raw debt zero but still produces three expected/missed installments; a 300 opening leaves raw debt −300 with the same three expected/missed dates. Opening is a statement of starting position, not a prepayment or contract-ending instruction.

Consequences:

1. A direct principal payoff can terminate future schedule support without any scheduled Keep.
2. Paying off later does not erase earlier missed dates. Same-day payoff follows that day's scheduled payment in the amortization walk, so it also preserves that day's unkept occurrence.
3. A stream can have no future supported dates while actual debt remains negative, as when all scheduled payments were missed. Conversely raw debt zero does not mean the contract stream is closed, as the zero-opening case demonstrates.
4. The reference does not reopen an exhausted schedule after an outgoing draw or a later authored opening. It retains the new actual debt but expects no new installments. Treating a draw as a new advance/recast would be a deliberate semantic extension, not recovered reference behavior.
5. Overpayment caps schedule principal, while the actual ledger can retain a credit. Neither `balance == 0` nor `balance <= 0` can reproduce this behavior.

## A further boundary: applied forecast payoffs do not amend the compiled schedule

The eighteenth case builds the ordinary funded loan, advances to Jan 14, then applies a full principal payoff through the public `Ledger::apply` API on Jan 15. Raw state becomes cash 1,000 / debt 0. Promising afterward still posts Feb/Mar/Apr installments, ending cash 700 / lender-tab **credit +300**.

The applied flow was not in `Book` when `Said::paid_into` compiled amortization. This proves that known authored prepayments and dynamically applied forecast payoffs are not interchangeable in the current reference. A replacement can support applied payoffs better, but doing so changes this reference boundary and needs an explicit schedule-event input, not an incidental holdings test.

## Recommended internal classification and invariants

Keep source starts distinct from generated occurrences through execution, rather than converting every intent to a generic Planned Keep:

```rust
struct PlannedOccurrence {
    contract: PromiseId,
    schedule: ScheduleId,
    due: Day,
    ordinal: u32,
}
// Source rows separately classify as LoanStart::Advance,
// LoanStart::Written, LoanStart::Reconstructed, or a written occurrence.
```

A scheduled forecast item should call the occurrence/ installment path with that identity. It must never be reclassified as an advance merely because its date equals inception. Existing future source origin markers or scenario facts already express a projected funding intent; they can retain the ordinary typed `LoanStart::Advance` path. No new public syntax is required to stop conflating those two internal inputs.

Concrete migration invariants:

- Generated loan installments have `due > originated`, even when the underlying cadence includes inception. Their exact ordinal identity must survive into posting and monitor settlement.
- Loan terms alone do not generate cash. Reconstructed/written openings remain debt-only; an actual or scenario-written advance is a separate funding source fact.
- Preserve the four successful forecast cases above as raw cash/debt checks. A terminal net-worth equality alone cannot detect the missing-advance/credit case.
- Keep actual debt state and scheduled obligation support distinct. A reference-compatible monitor consumes a bounded set of loan payment ordinals derived from terms and authored prepayments; it does not stop or restart by inspecting a current balance.
- Contract exhaustion must not suppress misses that became owed before exhaustion. Preserve payment-before-prepayment order on a due day.
- Reopening/extra borrowing needs an explicit new lifecycle event/contract or an explicit policy for amending the remaining schedule. Do not silently restart an exhausted original stream from a negative balance.
- If dynamically applied prepayments should change future plans, feed a typed principal-prepayment event into the same schedule transition machinery. Document this as an intentional extension over the reference's precompiled-only behavior.

### Minimal next design to review

Use one pure amortization walk with private expected principal and the existing `LoanState.advance` recurrence where its arithmetic agrees with the chosen policy. For example:

```rust
enum LoanInput {
    Pay { due: Day, ordinal: u32 },
    Prepay { day: Day, principal: Money },
    Rate { day: Day, annual: Money },
}
struct ExpectedLoan { principal: Money, recurrence: LoanState }
// Each Pay yields due/ordinal, interest, principal and expected remaining.
```

Generate at most the declared N scheduled Pay inputs, strictly after inception. Merge known authored Rate and direct-principal Prepay inputs in the reference order; walk once and stop generating supported payment entries when **expected principal** is exhausted. The resulting entries are the shared source for agenda, projected occurrences, and missed-occurrence support. Actual cash/debt still moves only through the existing mover when a factual or projected payment executes. An authored debt opening updates observed holdings; it must not overwrite expected principal or act as a Prepay.

For the first implementation, the compatibility boundary should be explicit: construct that expected schedule from the entire known authored program, including future-dated actual prepayments/rates, just as reference `Said::of` does. Do not derive its inputs from the live fold's current balances or only from rows already executed. Preserve earlier missed Pay identities after a later Prepay removes future support. Keep outgoing draws/opening adjustments out of the prepayment collector; automatic reopening would require a separately specified term amendment/new advance policy.

Existing `LoanState.advance` should not be reused blindly for every observed payment amount. Reference's expected walk schedules the normal payment and adds stated excess as a Prepay; a short stated payment can disagree with the normative schedule without changing that schedule. The current rewrite also rejects interest-only/under-interest payments that reference permits in actual posting. Reusing the shared recurrence for expected Pay steps while retaining separate observed-payment validation/splitting avoids silently equating those policies.

Only after the compile-from-authored version is reviewed should dynamically applied/scenario Prepay inputs be considered. Feeding those typed inputs into the same pure transition would intentionally improve on reference's `Ledger::apply` omission; it needs explicit path-local schedule state or a rebuilt remaining schedule, plus a test that previous misses remain. It is not the same operation as adding an observed balance-zero close flag.

No closure or balance-zero patch is proposed or applied here.



## Reproduction and artifacts

```sh
source /workspace/toolchains/activate
cd /tmp/axiom-sol-loan-audit
CARGO_TARGET_DIR=/tmp/axiom-sol-loan-target \
CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0 \
cargo run --offline > results.jsonl 2> build.log
python3 verify.py
```

Verification passes **18 executed cases**, including four successful actual Forecast reports and the one captured pre-first-fact report boundary panic. `build.log` retains the reference dead-code warning and captured panic message; the probe exits successfully. `verify.py` checks raw money, payment dates/ordinals, absence of synthetic funding, report occurrence rows, closure/missed-date behavior, reopening, overpayment, and the applied-payoff limitation. `cases/*.ax` are the actual source fixtures; the applied-payoff case additionally uses the `Ledger::apply` call shown in `src/main.rs`. `results.jsonl` contains all raw results and rendered report JSON.
