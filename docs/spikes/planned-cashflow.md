# Plans use ordinary contracts and source overlays

The executable [fixture](../../crates/kernel/tests/fixtures/planned-cashflow.ax)
defines a complete monthly plan using existing parameters and contracts: salary,
consumption, an internal cash saving transfer and an externally funded employer
match. One parameter supplies both the spending contract and its budget allowance.
There is no new plan parser, monetary state or simulator.

`planned_sources.rs` checks three boundaries:

- The complete forecast bands equal those of the equivalent explicitly authored
  events. Starting with 1,000 USD, two months of 3,000 salary, 1,000 consumption and
  100 employer match produce owned worth of 3,100 and 5,200 USD.
- The same allowance without future contracts produces no consumption. A budget
  alone remains an allowance.
- Replacing a source through `Spec.scenarios` changes the forecast without changing
  the observed source, revision or Run. Increasing an internal saving transfer
  leaves the complete bands unchanged. Increasing monthly consumption by 1,000
  reduces final worth by 2,000; removing match reduces it by 200.

These are passing native integration controls, not a new browser feature or full
Spend/Keep implementation. The test explicitly disables inference because it
supplies a complete plan. It does not establish disjoint coverage for mixing a
new plan with historical bootstrap spending. All dates and cash flows are explicit;
there is no emergency redirect, automatic residual allocation, sampled investment
ledger, FI assertion or change to the existing growth convention.
