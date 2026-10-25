# Shared attribution checkpoint

`Attribution { owner, purpose, object, payee, description }` replaces the separate Event/Part metadata fields. All are `Sym`; the value is Copy and serializable. `with_owner` changes legal bearing while preserving the other metadata. Part now retains its own explicit owner. Bound.event inherits header owner/payee only when the corresponding part value is unspecified, preserving existing payee behavior. No Deref, new financial fold, Posting/Claim port, or contract stream changes are included.

Baseline c51a29b plus the exact shared-calendar prerequisite in evidence (identical before/after, excluded from patch). 574 workspace tests, strict Clippy, formatting pass. 47 complete projects ×6 queries compare byte-equivalent JSON before/after and native/pure Rust/real WASM. Ordinary, item, and deposit 1,000-contract workloads have identical three warmed allocation samples and complete balance JSON. Ordinary:4,338 allocations,96 reallocations,2,867,689 allocated bytes,126,536 net reallocated bytes. Event256, Part184, Promise168, Flow64 bytes on this native target, unchanged.

15 changed paths, +99 physical lines including56 new test lines. Production +33 net lines, existing test formatting +10. Pure unified patch must be applied from repository root with `git apply --directory=rewrite`; application proof checks all15 resulting files against exact exported source bytes, including the new test. The actual build/test/probe logs retain initial failed mechanical-edit attempts.

This checkpoint is a dependency for the separately authorized contract/stream/input model. It does not claim that model is complete.
