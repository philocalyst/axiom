# Source-owned forecast goals

The optional `planning` module defines a normal `forecast-goal` kind. Its records
use existing source declarations, required slots, inheritance and dated property
amendments. There is no new syntax, financial inventory, browser registry or
persistence format.

```axiom
use std
use planning
base USD

entity goals/home : forecast-goal
  name "House deposit"
  target 50000 USD
  due 2028-12-31
  metric liquid
```

The adapter discovers active records at the forecast origin and freezes their
effective target, deadline and metric for that run. Signed base-currency floors
are valid. `Book::property_at_source` returns the same temporal winner as
`property_at`, with its actual declaration or amendment location for diagnostics.
Scenario results own resolved source paths and labels because the scenario-local
Book is dropped before returning them.

Goals observe the existing scoped Liquid and Worth projections. They do not
reserve money, post flows, change random draws or add forecast checkpoints.
Liquid sample counts inspect actual unsorted lanes before the existing quantile
sort; Worth remains a committed observation because the current model has no
sampled Worth ledger. A first observed crossing and attainment at the deadline
are separate facts. Counts retain the actual generated denominator, including
lanes below the target; requested sample counts are not evidence of sampling.

Typed coverage distinguishes an observed deadline, an off-grid deadline, a
shorter horizon, cancellation and unavailable valuation. Sample counts refer to
the reported last observation, which need not be the deadline. Missing selected
quantities and missing nonzero prices are unavailable observations, rather than
zero. Existing financial bands preserve their previous arithmetic and omission
policy. No first-passage distribution or continuous crossing time is claimed.

Cancellation uses the existing Control and expression Environment boundaries.
Pre-cancelled calls skip discovery. Interrupted discovery publishes only partial
rows with cancelled coverage and the overall cancelled flag. Scenario compilation
has not become internally cancellable through this change.

Source names retain ordinary namespace and suffix-ambiguity rules. Adding
`goals/home` can make an existing abbreviated `home` reference ambiguous; a
qualified financial reference remains unambiguous. A caller generating records
must validate the complete proposed source and use qualified machine names with
friendly captions. Arithmetic and sampling noninterference do not exempt new
declarations from normal binding rules.

## Validation and cost

The isolated patch is based on production `8f47bb0`, SHA256
`0c1efa68313157fa7a223fd0568518e8a17ff6d3305531fa6dea51d739d88846`.
Its report, source pins and compressed fixtures remain at
`/workspace/axiom-demo-intent-design/stage1`. Root applied that exact patch onto
`6e3e50d`, whose production Rust source was unchanged from that baseline.

Root checks pass: 47 affected native tests, 46 feature-disabled tests, Rustfmt and
strict workspace/all-target/all-feature Clippy. The isolated evidence additionally
contains 14 complete financial forecast comparisons against the immutable
baseline, complete serial/parallel Goal comparisons, four namespace controls and
deterministic cancellation probes importing the actual adapter. This is bounded
evidence; it is not a proof for every source program or a browser release claim.

Production grows by 502 physical lines; tests add 431. No dependency is added.
Book remains 1,912 bytes on the measured native build. Forecast grows from 104 to
152 bytes for the GoalTable vector headers. Result labels are owned once, and
each Liquid goal retains one byte per actual sample lane in Rust's Vec<bool>.
Observation work is proportional to goals, lanes and checkpoints. There is no
zero-allocation or throughput claim, and this feature is not a source-size win.

The following caller integration adds 239 production lines, making 741 for the
core and callers together. CLI failure status includes attributed Goal errors;
an unmet threshold itself is an ordinary result. The existing WASM method carries
the shared result without another transport or export. Browser cards and deadline
markers use the same continuous span, including weeks; out-of-span goals remain
discoverable. Machine names stay in source, with captions in normal cards.

Generic editor proposals stage ordinary source. Preview and Apply use the same
all-draft capture, and Apply submits one existing multi-file Session edit. One
undo restores the whole project change; newer text typed during the request is
rebased per submitted file. Worker cancellation invalidates analysis handles while
preserving unapplied drafts. Source diagnostics are borrowed separately from the
same compiled Book, so browser admission does not mistake an unmet financial
requirement for a source error. Invalid buffers remain editable. This strengthens
browser Apply admission; the underlying Session still supports semantic-invalid
source for tooling.

Root's composed native matrix passes 1,335 tests plus nine doctests; serial passes
1,184 plus nine. Strict workspace Clippy, formatting and four evidence-tool tests
pass. Fresh serial/threaded WASM builds and six direct Goal Node/WASM tests pass.
The first Node run caught an invalid `unit EUR` line in the new test
fixture; the corrected fixture uses EUR already declared by std. Production was
unchanged by that correction.

The final browser correction adds five shipping lines beyond the isolated caller
patch. Historical bucket-end points and Goal markers now share one date-position
function over the selected span; clipped history no longer stretches to a future
edge. Chromium checks actual screen coordinates for both endpoints. Full browser
development/production flows pass, as do all 42 Node tests, 940 complete
native/WASM query tables and exact two/four-worker replay of 1,346 operations and
1,144 returned values. The isolated Stage 2 report retains its earlier boundary
and explicitly excludes this subsequent axis correction.

Spend/Keep, sampled Worth, arbitrary-account sampled goals, allocations, dynamic
intent episodes and full demo parity remain unfinished.
