# One read constructor per law invocation

`Invocation<C>` fixes the immutable event/frame, motion, copied asset part, original inventory indices and temporal origin. Each instruction borrows live `ExecutionState` afresh. Seven context constructions and their long argument forwarding now use this one authority. There is no retained Run borrow, cloned ledger, extra state table, trait-erased control or macro.

This removes 85 physical and nonblank production lines. It also fixes a missed cancellation path: ordinary `When` previously constructed `Context<Never>` during controlled execution. Every invocation context now carries the same generic control. Resumed guards explicitly retain current inventory, the original visible captured locals and their narrower Check window.

The isolated `c0e8559` candidate passes 127 kernel units and 90 affected integration tests, strict kernel/all-target Clippy and formatting. A started-expression cancellation regression fails on the baseline and passes after the change. Eleven complete financial Runs and all measured allocation counts/bytes match, covering outgoing inventory, fresh tally reads, captured guards, asset consumption, supplied ranges and carrying budgets. Root independently passes all 127 composed kernel units and focused financial tests after application.

The [report](/workspace/axiom-sol-rule-invocation-evidence/REPORT.md) and [source proof](../evidence.md#rule-invocation-proof-tar-gz) retain exact sources, the red/green control and raw financial/allocation results. Archive SHA256: `9ed26ba18fa98fe1bfaea6173e0ba24493f1b99400c1a1c4ba17600adc59db2a`. This delta follows the complete cross-host checkpoint; no release, browser or assembly improvement is inferred from its source reduction.
