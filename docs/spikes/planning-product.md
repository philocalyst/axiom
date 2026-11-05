# Source-owned Spend / Keep

The optional `planning` module now connects browser controls to ordinary source
contracts. `axiom planning --json`, the kernel `View::Planning` query and WASM's
existing query method return the same typed table: configured income, Spend,
Keep, externally funded match, routing caps, source locations and growth
assumptions. Money remains decimal text in JavaScript. Query totals use checked
kernel decimal arithmetic; they describe configured payments and caps, not a
second ledger.

Each amount belongs to an entity named `plans/p-<uuid>`. Its ordinary contract is
named `plans/p-<uuid>/payment` and reads the entity's `monthly` property. Distinct
names matter: the existing dated-change grammar prioritizes a same-text contract
over an entity. Editing an amount appends an ordinary dated property amendment.
Captions remain presentation text; source names remain qualified machine names.
A bare budget still creates no consumption.

The monthly planner uses explicit dates. Fixed payments run on days 1–26.
Emergency saving runs on day 27, transferring the minimum of the configured cap,
the remaining cash target and funding cash above its floor. Residual routing runs
on day 28 and transfers or buys with the remaining funding cash above its floor.
Adding a new fixed line after a residual declaration preserves this ordering.
Multiple authored routes retain ordinary deterministic contract/source ordering.
These conventions do not replace manually authored contract schedules.

`stock(account, commodity)` is a generic exact native-quantity read over the
existing inventory view. It observes the same before/current inventory phase as
ordinary law fields, rejects unknown selected quantities and performs no price
conversion. A valued account balance can contain previously purchased securities;
using it as remaining cash would spend those securities again. Both routing
expressions therefore select actual base-currency stock. Posting, basis, relief,
ownership, taxes and legal checks remain in the existing financial fold. A
standing purchase puts acquired securities in its owned saving destination.

`forecast-goal` additionally observes a selected asset account or selected
securities, optionally in one account. These reuse existing position aggregation,
owner allocation, strict quote completeness and authored growth conventions.
They report committed observations; they have no sampled investment probability.
They reserve nothing. `forecast-fi-goal` derives its base-currency threshold from
12 times configured monthly Spend divided by an authored withdrawal fraction.
It applies the same owner allocation to configured Spend and observed securities.
The source result includes the denominator and withdrawal fraction. This is an
explicit scenario assumption, not a safe-withdrawal result or an accounting law.

Growth controls edit the commodity's ordinary `grows` property. They preserve
the existing nominal annual-rate/12, completed-month convention; they do not
invent real returns or copy the demo's decorative fan. New fixed payments can
use the existing `rising ... yearly` contract policy. The browser offers explicit
source-plan forecasting and source-plus-history inference as separate choices;
the explicit-plan choice avoids layering inferred consumption over a complete
plan.

Controls stage source through the existing all-draft capture. The editor compares
current and captured-draft forecasts through the existing scenario-source API,
then applies all drafts in one revision-checked project edit. One Undo restores
the whole edit. Forecast results are discarded after source/date/caret changes;
cancellation replaces the worker while retaining unapplied drafts. Growth edits
use compiler source spans and conservatively rebase unrelated UTF-8 draft edits.
Exports, local saves and Git persist those same authored files. No browser plan,
balance, reservation or retirement calculator is persisted separately. Continuous
zoom and week spans remain unchanged.

The numerical fixture starts with 2,900 USD owned worth, including 1,000 USD of
existing securities. Two months of 3,000 income, 1,000 consumption, 500 internal
saving and 100 externally funded match produce worth 5,000 and 7,100 USD.
Emergency saving contributes only the final 100 USD to reach its 1,000 target;
residual purchases produce 4,900 USD total securities. Reducing monthly Spend by
100 produces final worth 7,300 and reduces the 4% FI threshold from 300,000 to
270,000. Appending a 25 USD day-26 Spend line after the residual declaration
produces 7,050 worth and a 307,500 threshold. Native controls also cover physical
read phase, owner allocation, quote unavailability and observational
noninterference. Browser checks exercise proposal, captured future preview,
atomic Apply/Undo, export and stale/cancelled projection handling.

This adds source and product functionality, not a source-size reduction. The
Monte Carlo component remains the existing aggregate unmodeled-spending sampler;
there is no pathwise investment/tax ledger, automatic stochastic rebalancer or
claim to reproduce the demo's simulated-return assumptions.
