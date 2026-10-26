# Cooperative compilation and source edits

Parsing, module resolution, compilation, expression nodes, inference/matrix work and rename validation share a borrowed cancellation control. Ordinary calls specialize to the zero-sized `Never`; controlled calls use sticky `Cancellation` and return administrative `Cancelled`. Source syntax is installed in its OnceLock only after parsing completes. Rename forwards the same control through candidate recompilation and semantic safety comparisons.

Root integrates the independent compiler/expression/inference/rename pieces with Kind binding, source ranges and closed carry dependencies. The carry proof polls recursive parameter rows too. Its new interruption test leaves the compiled budget intact and permits a subsequent ordinary proof. Root passes 171 focused checks plus that new regression, strict workspace/all-target Clippy and formatting.

The frozen LSP spike separately passes 147 checks, including 27 real transport tests; its host scheduler and illustrative Fold/Session scaffold are not part of this commit. The owned-state worker owns their subsequent composition. This keeps the existing main host behavior until the cancellation-safe Snapshot facades and scheduler land together.

Cancellation is cooperative: current allocations, sorts and remaining whole index operations can finish between polls. The isolated assembly check shows `Never` disappearing in the control seam, without claiming a whole-evaluator speedup. These additions increase source; larger structural reductions remain separate work.

The [integration proof](../evidence.md#cooperative-compilation-proof-tar-gz) retains the exact root patch/new control module, checks, frozen component patches and source/binary pins. Full frozen binaries remain in the original LSP proof directory.
