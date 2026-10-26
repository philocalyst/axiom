# Checked reference feature boundaries

An audit of actual v5 lowering, tests and both pinned CLIs narrows two broad compatibility labels. It compares complete outputs in each engine's own report schema and retains invalid exploratory probes separately.

Direct-owner contract-role projection and outside-leg omission already work in both engines. A household member filling a contract role exposes a real gap: the reference projects a 50 USD derived leg onto the household holding; source `1dc1680` omits it. An explicit holding leg succeeds in both and isolates endpoint projection from arithmetic. The dated membership correction is separate work.

Incoming credit flows settle a claim fully or partially in both tested engines. A full waiver relieves the remaining balance after partial payment. Those operations differ from itemized claim amendments and selective recovery-bearing waivers, which the actual v5 lowerer rejects despite older documentation. Both engines silently retain the old deadline for the documented `^code now due DATE` form. The reference additionally emits an overdue warning for an unrelated surviving claim where `1dc1680` does not.

The audit uses reference `fed4762467258d6f8be8957c4f4d894fd57c1b59` and rewrite `1dc1680`, with source and executable hashes. Ninety-six primary subprocess records cover twelve scenarios and four views. Equal financial facts do not imply identical report schemas or complete feature parity.

[The proof](../evidence.md#reference-feature-audit-proof-tar-gz), 8,018,241 bytes, SHA-256 `134ef3e4195702064cc8a809a9dc030c3a22b17d7170c72c0c1f4ca3b637e418`, verifies all 392 entries. It retains raw results, full parsed objects, fixtures, primary source excerpts, source manifests and both executed binaries. The detailed report labels duplicate-system test-harness translations and noncomparable register probes as excluded evidence.
