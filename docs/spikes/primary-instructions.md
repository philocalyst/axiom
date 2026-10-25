# One primary instruction arena

Rules now borrow their instruction ranges from `Book.steps()`. `RuleStepId` replaces repeated rule/local-step pairs in provenance, watches, captured locals, limits and future Checks. `Book.step(id)` resolves the rule and instruction; `Book.step_source(id)` derives source identity. Relative reparation offsets and serialized effect ordinals remain relative to the rule.

Compilation appends directly to the arena. Semantic rejection compacts surviving ranges before canonical IDs exist. Dependency sorting applies an in-place permutation rather than copying instruction values into another buffer. Empty rules, rejected rules and nonzero-range reparations have explicit controls.

The isolated `9ae154b` comparison passes 923 workspace runtime tests and nine docs, 797 serial kernel tests and nine docs, strict workspace/all-target Clippy and formatting. All 578 CLI results and 33 native/WASM source/full-run fingerprints match. On 1,000 one-step rules it removes 999 allocations and 176,000 retained native / 164,000 WASM bytes. Shipping source grows 93 lines; this is an identity and storage simplification, not a source reduction.

An owner field per instruction was rejected: it increases WASM instructions from 52 to 56 bytes and costs about 40 KB on a 10,000-step rule. Range lookup keeps instructions at their original size. Execution already carries its owning rule; inverse lookup is confined to consumers that need it.

The [report](/workspace/axiom-flat-rules-report.md) and [original proof](/workspace/axiom-flat-rules-proof.tar.gz) preserve the measured variants, actual kernel identities and limitations. The rebase onto owned execution, interning and carry handoff starts at `1e6eb68`: 216 affected tests, strict workspace/all-target Clippy and formatting pass. Its patch SHA256 is `f416538d65be1f7be18a416fac686630ef61fdcfb1cecd2559ed49e3e3307b44`; the crate-source digest is `fd627278abe9d11a4e9ea4a9f973352a45938cc11bfb3ac61f3643b4b2ca8566`. Root independently passes all 126 combined kernel units. Later combined and rebase equivalence evidence is recorded separately.

The final [rebase report](/workspace/axiom-flat-rules-state-report.md) also verifies 35 complete source/Run fingerprints and 54,711 individual financial history transitions, using distinct source-pinned kernels. Every transition retains its subject, date, value, origin, Before view and resolved source anchor. The rebase costs 89 shipping lines. The complete [cross-host checkpoint](cross-host-6c76f7c-proof.tar.gz) subsequently covers the composed implementation.
