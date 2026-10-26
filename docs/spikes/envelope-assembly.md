# Envelope relief / dimension carrier review

Reviewed source snapshot: `/workspace/axiom` HEAD `b5269f83f017e04968f98a61f5c392391caaa8f0`; at packaging, main HEAD is `2675b4f9c2b98eaf04ac9530cf3fbefebeb5bc51`, with the same kernel source hashes listed in `source-pins.txt`. `ledger.rs` SHA-256 `de493cf9f96569819fcca017769a7cd2871c587208b300c8fbbfd6c9eead72ce`, `expr.rs` `f47484c008b67eaf8dbdbc96143b1098429307987f21b893b1128a0cd35dd07d`, `flow.rs` `4a75e5beee61a26ab89fb54160e6735e84df8bc2d4b4e662926c729486101342`.

## Dimension carrier

The pre-dimension exact-scalar source (`/tmp/axiom-luna-pre-dim`) reports `Value=24 B`, `(Sym,Value)=32 B`; current and `/tmp/axiom-sol-dim` report `Value=32 B`, `(Sym,Value)=40 B`. The increase is from the largest `Value::Per`/`Value::Rate` variants, which retain exact scalar plus unit/denominator or period metadata. Main direct storage is `RuleMachine.locals: Vec<(Sym, Value)>` (`crates/kernel/src/ledger/laws.rs:58`): +8 B per live local (25% tuple growth), but no evidence of extra allocations. `Value` is `Copy`; expression evaluation necessarily returns/stores the dimension payload. Assembly showed no increase in `expr::binary` (216 B frame) or `Expression::evaluate` (24 B frame) versus pre-dimension source and no changed indirect-call convention; values already passed indirectly. I see no justified packing/boxing rewrite.

## Plain cash relief

`Fold::relief` (`crates/kernel/src/ledger.rs:1714`) scans selected parcels and permission ties, sorts candidates, totals them, and computes shares. The standard-library sort is guarded by `len >= 2` (assembly `cmpq $2, %rsi; jae ...`), so a sole ordinary cash parcel does not pay a sort. The routine does unconditionally initialize `Shares::new(amount,total,precision)` although it only calls `take` for `Relief::ProRata`; an isolated lazy `Option<Shares>` formulation compiled to the same 1464 B relief frame and did not change the 10k ordinary-transfer probe (19 allocations / 3,415,637 bytes / 12,681 us in one run). It is not a worthwhile standalone change.

A guarded sole-plain-parcel shortcut removes work in the tested case, but its invariant is not cleared for integration: later reference split evidence exposed stale `plain` marker behavior, and this candidate has not been checked against that new counterexample. Its mathematical argument applies only when `Position.plain` still identifies the sole live parcel: positive amount, no spender, empty selector, plain parcel is position head and its next link is empty, and parcel quantity covers amount. The marker is structural, not a base-currency test; parcel basis equals quantity, and tie/wash are excluded by the `plain` construction invariant. The inline prototype passed `envelope_sources` (17 tests) and the 10k profile retained identical postings and final two live parcels. It reduced fold allocations 19 -> 18 and bytes 3,415,637 -> 3,415,621. These tests do not establish correctness against the newly found stale-marker case. Seven pinned candidate runs had median 10,183 us in the original paired set versus baseline 12,965 us; a separate non-inlined-helper run had median 9,407 us. Treat wall-time as suggestive rather than a stable guarantee; allocator delta is repeatable.

The first inline form increased `Fold::relief` stack reservation from 1464 B to 1720 B. The isolated `#[inline(never)] sole_plain_relief` form keeps the main relief frame at 1464 B but its own assembly frame is 632 B; because it is called from relief, these stack reservations coexist (about 2096 B across the two frames), greater than the inline version's 1720 B frame. The helper form preserves the measured allocation delta but is not a stack win. Both forms remain unintegrated pending a reproducer/fix for the stale `plain` marker behavior. Candidate patch files are provided for analysis only.

## Reproduction artifacts

Release asm used kernel-only `cargo rustc --release --offline -p axiom-kernel --lib -- --emit=asm`, `CARGO_INCREMENTAL=0`, `CARGO_BUILD_JOBS=2`, with isolated targets:

- Main: `/workspace/axiom-luna-envelope-target/release/deps/axiom_kernel-12d2877ad2599d2d.s`
- Dimension comparison: `/workspace/axiom-luna-pre-dim-target/...` and `/workspace/axiom-luna-dim-target/...`
- Inline fast path: `/workspace/axiom-luna-envelope-fast-target/...`
- Non-inlined helper candidate: `/workspace/axiom-luna-envelope-helper-target/...`
- Shares-only candidate: `/workspace/axiom-luna-lazy-target/...`

The two sole-plain patches and the lazy-Shares patch are isolated comparison artifacts, not production recommendations. Candidate code is in `/tmp/axiom-luna-envelope-helper`; it was tested with release `envelope_sources` (17/17). This review changed no main source.

The compact [review archive](../evidence.md#envelope-assembly-source-tar-gz), SHA-256 `08762d227f8b19ca26ac0d3cc6a2c809558929c425bced4e8ed672b461ec2f54`, preserves the actual excerpts, pins, probes and measurements. Source kernels are identified by their Git checkpoint and hashes; this compact review is not a full workspace source archive. The inactive target trees listed above were subsequently removed; no candidate patch is integrated.
