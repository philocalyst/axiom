# Claim terms as a borrowed projection

A claim already carries acquisition provenance through its canonical parcel. `Claim::terms(book, run)` follows that identity to the first static clause addressing its **current place**. It returns payee, due date, counterparty and source location without another runtime journal, metadata ID, map or undo variant. Acquired day remains a separate parcel property. Original purpose metadata remains available independently.

Zero, unresolved and fully carved headers can govern later positive claim portions. A moved claim retains its acquisition day but has no terms when the acquisition transaction never addressed its new place. Runtime keeps without written flow declarations have no invented static clause. Generated contract claims keep their original scheduled due date. Debt openings resolve at the leaving endpoint.

Claims and Agenda share this read. Claims additionally applies the existing financial-title owner allocation and exposes Made, Age (days) and Status. These are query fields; generic overdue diagnostics remain unfinished. Actual reference controls cover fully carved headers, carried claims, debt openings, monitoring, new cash acquisition and 60/40 ownership with an excluded owner. Raw commands and outputs are retained in the proof. Reference human age formatting differs from the typed day count.

## Work and validation

Simple transactions read their header directly. The lazy index stores composite bindings only, whose row size falls from 28 to 24 bytes by removing a duplicate event identity. The native Book/Claim/Posting/Position/SourceRef layouts stay 1760/144/172/52/8 bytes.

Paired isolated release probes on 10,000 simple claims show index construction changing from 3 allocations / 281,504 requested bytes / 280,128 retained bytes to 2 / 1,504 / 128. Compile and fold allocator counters are exactly equal on ordinary, simple-claim and compound books. 100,000 initialized term reads allocate zero on simple and compound claims. This is a source-lookup measurement, not a whole-program speedup.

Across 199 frozen books, the complete Run debug representation and all fourteen other typed report tables are exact. All 199 Claims schemas change; 30 Agenda tables change their source-derived fields. Every Claims and Agenda amount cell is exact before/after. Raw changed tables are preserved without normalization.

The integrated checkpoint passes 746 workspace/all-target tests, 624 serial kernel tests, strict Clippy and formatting. Release native and SIMD WASM builds, 20 actual WASM/Node tests, full native/WASM comparison, production Chromium and local smart-HTTP browser Git pass. The first Node run caught an expected string scale of `0.60` versus the serializer's `0.6`; only the assertion changed.

Source pins: before `8076902a6ec5a4372ddff2ac7cb33184495390c7fd2bb4c55767adf7311c1cd9`; after `3e484da43c209bd29d8dca86ff2bb05bef767f5e3b6758bdc65eabbd2eaf06b7`. The source-only [proof archive](../evidence.md#claim-terms-proof-tar-gz) contains both crate trees, isolated allocation drivers, all inputs, reference outputs, comparisons and raw validation logs. Build the probe with `AXIOM_SPIKE_SOURCE=borrowed-claim-terms-direct cargo run --release --features source-index,claim-terms --manifest-path after-probe/Cargo.toml -- claims 10000`; use a separate Cargo target for each tree.
