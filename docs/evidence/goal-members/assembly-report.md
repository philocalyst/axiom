# Goal observation release assembly audit

## Finding

The pinned candidate ELF contains the goal pipeline in the real shipping executable. The source-level `Observations::observe` and `sampling` methods do not survive as independent symbols: their optimized code is folded into the 37,399-byte `axiom_kernel::forecast::forecast` body. `Observations::finish` survives independently at 672 bytes. This is consistent with goal collection being part of the existing forecast loop; absence of a standalone `observe` symbol does not mean the work was eliminated.

The observed per-date goal work updates already-owned rows and, for liquid goals, walks lane values and updates a `Vec<bool>` hit range. The vector is provisioned in `sampling` after the path count is known. `Vec<bool>` is byte-per-entry storage here, not bit-packed storage. `values` and `floats` are also created with forecast-path capacity and reused in the date loop. The assembly inlines the goal observer into the forecast body; the inspected goal update itself has no separate call boundary or direct allocator call site. This is evidence about the examined path, not a whole-forecast zero-allocation guarantee. Discovery constructs goal rows and diagnostics, owns strings, and grows result vectors; forecast setup and other forecast operations also allocate.

`Observations::finish` has a retained symbol and a compact row loop that assigns coverage/attainment and returns the owned table. Its ordinary loop contains no direct allocator call site. The function transfers/drops owned vectors at the end as normal Rust ownership cleanup.

The new shared `schema::named_field` selector survives as an 874-byte symbol. The shipping `Context::field` implementations survive as 22,483 and 22,531 bytes for the two inspected generic forms. They branch on the runtime value/field, implement intrinsic fields, and retain calls to `Context::property` for applicable property lookups. The `Context::field` bodies contain no direct allocator call instruction; fallback property/helper paths remain out of line. Although source calls `named_field` from both `Context::field` and static-reference analysis, the optimized ELF has no direct call to the retained `named_field` symbol; the selector logic is inlined or otherwise specialized at call sites. I therefore do not treat the standalone helper size as a per-field call cost. `named_field` itself is newly retained in this candidate; it does not exist in the baseline symbol listing.

The existing forecast `moments` implementation has no independent symbol and is inlined into `forecast`. The candidate retains packed-double SSE2 operations (`subpd`, `addpd`, `mulpd`) in that region, with scalar remainder handling and reductions. This confirms SIMD in the floating-point summary path only; it says nothing about decimal money arithmetic.

## Exact artifact and symbol evidence

The candidate is the supplied ordinary release ELF at 13,388,360 bytes, SHA-256 `af85340315982e80b634cc0ca30f56e817f6ef667db63ccb73d431c805e1f743`, pinned to source commit `dd263fc79ecfead72bd7bb3765fd71c409984c0a`. The supplied 8f47 baseline is 13,336,080 bytes, SHA-256 `137386e1e12f8e99ade79b17b830ea4f056c941facb603d1ad4184bafed49408`. The candidate is 52,280 bytes larger (about 0.39%) as a whole ELF; this total cannot be attributed to goals alone.

| Candidate symbol | Address | Size |
|---|---:|---:|
| `axiom_kernel::forecast::forecast` | `0x7731b0` | 37,399 B |
| `<axiom_kernel::forecast::goals::Observations>::finish` | `0x675480` | 672 B |
| `axiom_kernel::schema::named_field` | `0x765730` | 874 B |
| `<axiom_kernel::ledger::laws::Context>::field` | `0x68c650` | 22,483 B |
| `<axiom_kernel::ledger::laws::Context<&Cancellation>>::field` | `0x67fe50` | 22,531 B |
| `Observer<Habits, forecast closure#8>::observe` | `0x7c6260` | 325 B |

Goal row construction appears within the forecast function; retained goal-specific helper closures include 1,355-byte and 703-byte bodies. Their work belongs to discovery/setup, not the repeated per-date sample update. `Observations::new`, `sampling`, and `observe` have no independent symbol. The baseline contains no `forecast::goals` or `schema::named_field` symbols, as expected for the older source.

## Limits

This was a read-only symbol/disassembly review of the exact supplied ELF files. No compilation, benchmark, source edit, or cache write was performed. The files in this directory preserve compact artifact/source pins and selected disassembly excerpts. These results do not establish whole-program allocation counts, an application speedup, or SIMD execution for money values.
