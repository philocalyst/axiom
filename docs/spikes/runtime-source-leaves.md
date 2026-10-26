# Derive runtime leaf provenance from primary parts

A compound invocation already owns its actual header, and the compiled Book already owns its parts. Runtime leaves now use a checked address of that header and primary part instead of appending full copies of their metadata. The immutable Book's part count supplies the affine stride. Arithmetic overflow, unproved membership/day/anchor or arbitrary code overrides retain the existing full-instance representation. Authored and erased local-code policies have distinct typed variants.

Leaf IDs belong to their originating Book and Run. Each actual posting keeps its own resource identity; repeated uses of the same clause may share provenance while retaining different quantities, postings and claims. The redundant stored instance group is derived through causal parents. Existing journals, truncation and rollback own the retained state.

| Measured layout | Native before → after | WASM before → after |
| --- | ---: | ---: |
| SourceRef | 8 → 8 B | 8 → 8 B |
| SourceInstance | 64 → 56 B | 52 → 44 B |
| Run and Checkpoint | unchanged | unchanged |

In the 1,024-leaf control, instance records fall from 1,025 to one and retained requested bytes fall by 130,848. Compile allocations are unchanged; measured read projections allocate nothing. There is no established speed improvement. The source change adds 134 production physical/nonblank lines. The public SourceInstance loses its derived `group` field; callers obtain that relationship through `Run::source_group`.

The isolated baseline is d817212. Twenty-two financial/source-reader controls agree on native and WASM, including sparse/repeated parts, written/inherited Keeps, code policies, return/relief and sealed rollback. Complete same-host Run comparisons replace only changed source IDs with their metadata keys and omit the replaced instance table; actual resource IDs and financial values remain exact. The report preserves the pre-existing cross-host usize sentinel difference and the unchanged implicit-remainder anchor checker failure.

The original 203 native checks and strict Clippy precede the final checker tightening. Six fresh controls then pass with the history extension restricted explicitly to virtual leaves; the implicit-remainder negative still fails its original posting-anchor assertion. Root independently passes 194 focused tests, then the six tightened controls and strict workspace/all-target Clippy. The composed query integration additionally passes all library tests and Clippy; its broader cross-host checkpoint is recorded separately.

The [canonical evidence capsule](../evidence.md#runtime-source-leaves-proof-tar-gz), SHA-256 `5400436295fcba2afa4c562649f60915e2eb428ae086af267d1e0cd9931390b7`, contains exact source/patches, final native/WASM probes, raw controls, allocator/layout results and checker witnesses. Its exclusion manifest identifies the superseded alternatives retained in the separate full research archive, SHA-256 `3b64f8ca9a5442f7bf6c01ea21d066467d70517a1f0b18e6475d702b64ec8533`. The capsule verifies each included file and preserves the limits of those comparisons.
