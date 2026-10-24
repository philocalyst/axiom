# Loan terms port

The final representation implements the requested annuity slice in one existing `LoanSchedules` walk and `LoanState` transition. The exact baseline is **3ac1506575a45bcd194a341044ae5a000dfc9461**; its original 335-file fingerprint was verified unchanged. Main was never edited. The focused patch adds **340 formatted production lines** across seven production files, with eight source fixtures, eight integration regressions and one internal continuation regression. It excludes the separate Constant helper, calendar phase, generic flow binding and computed amount work.

Nested options are validated and unknown/duplicate forms diagnose. A loan's original term and validated cadence determine its finite payment count and nominal period rate: months/12, days/365 or 1/24 for twice monthly. Reset dates come from their original anchor, so month-end clamping does not drift. The one chronological input stream orders **Reset, explicit Rate, written amount, Pay, Prepay**. Cap and lifetime bounds apply before existing repricing; due-day principal prepayment follows that day's scheduled payment.

`Parameter::row_at(Day, keys)` is the shared lookup for law parameters and reset indexes. Years normalize to January 1; actual Date selectors retain the whole day. Same-day restatements keep source order, and exact name keys select a version run before latest-Day lookup. Existing ordinary caller-dependent parameter expressions retain their behavior. Reset indexes require the positive scalar values the reference accepts; arithmetic parameter rows are rejected by the actual reference as `not-constant`, so no new evaluator or arithmetic fallback was added to loans.

A missing/invalid reset index leaves the valid canonical prefix and a typed halt entry. A written installment requesting that unsupported payment reports the fault. An unrequested future halt adds no calendar error or invented payment; balances/openings retain known principal. The initially proposed eager Agenda halt was removed after the actual oracle showed reference checks remain clean without a requesting installment. `LoanState` remains 36 bytes and its existing annual-rate field keeps its meaning. The loan configuration is immutable and borrowed throughout folds and forecast branches. Rename validation additionally compares the new financial/reset bindings.

## Evidence

- **351 kernel tests** pass; strict all-target Clippy passes. The final eight loan integration tests include recast vs shorten, monthly/quarterly period counts, explicit rate changes, Day/year indexes, same-day Reset/Rate ordering, last-due reset, missing-index timing, option validation and caller-expression rejection. The internal regression reuses one continuation three times and verifies reset state/balances rewind.
- **22 actual reference CLI cases:** check cleanliness agrees. Cash/debt agree for every valid declaration, including cases whose written installment fails for missing/zero index. **161 reference `why contract:home-loan` amortization rows** match canonical due/interest/principal/owed values across 19 valid-declaration cases, preserving duplicates. Three invalid declaration cases retain raw outputs separately; reference can discard an invalid row and fall back to an older value, so error-source financial results are not asserted equal.
- The original recast counterexample now matches reference cash **999,368.67**, debt **101,072.84**; the August reset matches **994,399.62 / 98,361.18**; the quarterly case matches **997,996.80 / 101,458.78**. Weekly 365-day, twice-monthly, full-life cap/floor, intra-year index changes, same-day reset/rate/prepayment and the last payment are also exercised.
- A fresh extraction rebuilt the native proof from scratch and matched every frozen table, diagnostic, canonical schedule and forecast field, plus all 161 reference schedule rows.
- **242 complete native/SIMD-WASM tables**, all diagnostics and **22 three-path forecasts** match as parsed JSON, including revisions, anchors, spans, row membership and every financial field. No fields are normalized.
- The broader **29-case audit** was rerun against the grouped root release SHA256 `92b4c329dc370b01a8ec40a0971578882d6b145ce065c8197ad2effddbc085f4` and the candidate. **72/84 rewrite calls** retain byte-identical stdout/stderr/exit. Exactly five cases change: recast, resets with Day/year rows, quarterly loans, and rejection of the unsupported nested ACTUS property. All other 24 cases remain unchanged.

The reference checking register omits runtime loan installments in these fixtures even though its cash balance includes them. The rewrite retains complete payment rows and reconciled running balances. This row-membership difference is preserved in `oracle/comparison.json`; it is not normalized away or presented as report equality. Reference lender debt is displayed positive; rewrite contract debt remains negative. The amortization oracle compares owed magnitude explicitly. Cross-host equality tests the complete rewrite reports.

The reference itself rejects arithmetic parameter rows, duplicate reset options and unsupported nested day-count declarations. Those raw failures remain in the bundle. Earlier validation experiments that would remove existing rewrite high-rate/overflow test behavior were reverted; both original fixtures remain unchanged and passing. The separate Constant environment patch was delivered for root's implemented computed-amount work and is not a loan dependency.

## Storage tradeoff

Measured with the identical serial warm-compilation probe, pinned source and separate targets:

| Representation | Promise | Loan | 10k non-loan retained bytes | Allocation count |
|---|---:|---:|---:|---:|
| Baseline inline Loan | 200 B | 44 B | 17,030,792 | 71,816 |
| Frozen intermediate: boxed reset only | 216 B | 56 B | 17,292,936 | 71,816 |
| **Final: boxed Loan, inline reset** | **168 B** | **116 B** | **16,506,504** | **71,816** |

Book 1,200 B, Parameter 80 B, LoanEntry 96 B and LoanState 36 B stay unchanged. Day replaces i32 in parameter versions, so version-key width is unchanged. The final design saves **524,288 retained bytes** for the 10k non-loan source with no allocation/reallocation increase. One cold allocation is added per actual loan: 100 ordinary loans add 100 allocations and 7,504 retained bytes over baseline. For 100 resetting loans, the implemented schedule adds 100 allocations and 17,104 retained bytes, including canonical rate entries. The final resetting-loan case is 1,744 bytes smaller than the boxed-reset alternative at the same allocation count. There is no universal zero-allocation claim; forecast branches borrow this configuration.

The old alternative's source delta and all raw measurements are retained. This port adds source lines while reducing the common Promise representation; it does not claim a net source-size reduction.

## Scope and integration

Apply `loan-terms-3ac1506.patch` at the rewrite root, using a three-way merge against the pinned baseline when combined with later work. Root's newer `Flow::bind` callback/signature must remain in the unchanged authored-prepayment collector; this patch does not replace that collector or introduce a second binder. Parent's same-day phase and computed-amount changes remain separate.

Existing limitations remain for holdings-dependent/dynamic compound prepayments, shared-lender-tab policies, all extreme arithmetic/diagnostic combinations and broader query/forecast policy parity. This slice uses the reference's nominal annuity conventions and adds no full ACTUS or business-day calendar subsystem. Diagnostic wording/phase and report layouts are not claimed identical. The strict numbers above are the observed supported cases, not proof of every conceivable loan input.
