# Kind member totals and shared argument binding

`total(in|out, period, kind[, recognition])` counts the current primary owner's matching member receipts or disposals, including transfers between distinct members. It uses the existing canonical fact cursor, support clipping, exact/ordered sum and undo. Account and claim kinds share `Place::kind`.

One builtin call plan supplies argument roles to evaluation, source binding, dependency discovery and LSP signatures. Known Kind literals precede same-spelled locals/accounts in the Kind slot; actual aliases remain available when no such literal exists. Conditional result arms inherit the expected Kind while the condition keeps ordinary expression lookup. Residence captures retain their distinct role when composing these bindings.

The earlier native physical third-argument recognition form changes: use `total(in, month, empty, cash)` for the default consolidated boundary, or `total(in, month, bank, cash)` for member volume. Purpose recognition forms remain supported. Only written `empty` disables the Kind filter; missing historical or numeric knowledge cannot silently widen a total.

Root passes 131 scoped kernel checks, including 92 unit tests. The frozen feature proof separately passes 162 scoped kernel checks, 25 real host protocol tests and strict workspace Clippy/fmt. Five original accepted reference controls agree at 165/125/165/135/200 USD. Bare aliases and the fourth-argument policy are documented native extensions; the pre-existing default entity-boundary difference remains. Computed first-argument call families and complete static type inference remain outside this bounded binding change.

Shipping cost is +210 physical / +206 nonblank lines on the frozen base. Ordinary cash and default-total allocation controls are exact; explicit direct Kind adds 66 requested bytes in the measured 1,000-event Snapshot workload with unchanged allocation counts. The [frozen proof](../evidence.md#kind-totals-proof-tar-gz) retains source patches, actual reference executions, protocol checks, allocations and pins. SHA-256: `937f15670bf1dd83d88947d6f05bf50831758160b0ccbb85a137d6b2e4e7f211`.
