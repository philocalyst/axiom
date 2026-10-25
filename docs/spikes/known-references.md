# Direct known references: optional follow-up

This narrow delta is relative to the frozen producer patch `fd2dade3f0bea24382160a69b7043986c2f3f0c3dec96963cc55762a69c501c9`, not main's earlier Stream base. It removes four deferred SourceKind cases and their broad captured Context: Bound, Qualifiers, ImplicitKind and ParameterDeclaration. The same canonical Reference tape receives the known facts directly. Address qualifiers are completed from existing declaration records once the address index is ready; omitted account-kind dependencies join the existing kind-inference loop. Duplicate parameter headers retain the original last-installed declaration / earlier Literal behavior.

**Actual formatted source delta: −4 production physical/nonblank lines; +18 test lines.** This is not a substantial line-count win. Compiler lines increase35 while reference linker lines decrease39. It removes unnecessary temporary records/context clones and a layer of resolution dispatch, but the direct emission still needs honest grammar and span handling.

Evidence supports adopting it as a small ownership-boundary cleanup if desired; it does not satisfy the larger architectural source-reduction objective. On the17 archived books, snapshot allocation counts and retained bytes are unchanged except landlord saves one reallocation and45,056 allocated transient bytes. No timing or synthetic20k omitted-kind improvement is claimed. The explicit20k protocol workload has authored kinds and should not be used to suggest a benefit from removing omitted-kind pending records.

Validation:

* Full629 workspace/all-target tests pass on the initial direct-emission source.
* Final source adds a real qualified-contract leaf control and corrects immediate Bound emission to preserve the prior exact leaf span. All5 producer tests and strict all-target Clippy pass on those exact final bytes; formatting passes.
* Complete17-book canonical reference tapes, definitions, Run debug state,544 full typed query tables and82 family-addresses rename outcomes (73 accepted /9 rejected) compare exactly against the frozen producer. There is no normalization/filtering of cells, symbols, spans, errors or edits. These comparisons preceded the final qualified-contract span correction; those books had no affected span difference, and the final focused control checks the missing shape. The629-suite log therefore must not be called a final630-suite run.
* Observer allocation counters exclude source loading and include the snapshot construction. Both runs use the same cached-source state (new process, each original project loaded once in manifest order). Retained-byte deltas are0 for every book. These are counters, not isolated CPU timings.

`raw/frozen-observations/` preserves one full identical output set; `observation-pins.json` pins both actual output sets. Working evidence retains both raw sets separately. `observer.rs` reproduces the recorded observations using a scratch crate with axiom-kernel, serde_json and stats_alloc. The audit manifest and exact external source-input hashes are included. No executables or target cache are included.

Frozen source/archive is unchanged. The next actual source/work cut under consideration is compiler tail parsing: compound_tail validates a suffix then invokes tail to scan it again, including parsing basis amounts twice. A single consuming clause parser could remove a real second grammar; it is separate from this delta and has not been implemented here.
