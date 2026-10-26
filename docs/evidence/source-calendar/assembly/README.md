# Calendar iterator optimized assembly audit

Read-only inspection of the existing optimized x86-64 Linux release executables. No build or runtime benchmark was run.

## Inputs

| Snapshot | Executable | SHA-256 | Bytes |
| --- | --- | --- | ---: |
| Before calendar rewrite | `/workspace/axiom-period-header-root-integration/release-artifacts/axiom` | `31e9e3e7f18ada15cf30d173548a4bc723ab65238693c58e0f6a3b92d298721d` | 12,856,280 |
| After calendar rewrite | `/workspace/axiom-scheduler-root-integration/release-artifacts/axiom` | `4060730609a4c31be7f3d5dd384aded3887fca7e1c2554aaecb7024cb8dd19c8` | 12,856,184 |

Calendar production patch SHA-256: `69da74a1b30a182e8c68a12a90462d1e70f2fa50f1ec741b4c019ccf22a7389e`. Build configuration/toolchain (releaseThinLTO, one codegen unit, default unwind, Rust 1.99.1) was supplied with the task. Executable file size differs by 96 bytes; this is not a performance measure.

## Findings

- The iterator `next` symbol remains in both binaries. `nm -S -C` reports 0x82e (2,094) bytes before and 0x1b4 (436) bytes after. The after binary adds a 0x145-byte closure symbol, `Cadence::seek` (0x446 bytes), and `Landing::land` (0x59e bytes). These symbol sizes do not imply a speedup; helper symbols may be shared by other code.
- Before, `Occurrences::next` contains the calendar search loop and date-conversion work. It has several back edges and indirect calls to linked scalar date routines. After, `next` scans the borrowed landing slice and calls its closure; the closure calls `Landing::land` and `Cadence::seek`, and `next` also directly calls `Cadence::seek` for an empty landing list. The new next-body has no integer divide instruction. The closure has no integer divide instruction.
- Integer division remains in the new calendar path: `Cadence::seek` contains `idiv` at 0x6527bc and 0x6527f1 and `div` at 0x65280b and 0x65286a. This helper handles both day and month cadence branches, so those instructions are conditional, not evidence that every yielded day executes all four divisions. Landing conversion is a separate 0x59e-byte helper; date arithmetic is still work on this path.
- No allocator call/reference appears in the disassembly of the iterator `next`, its generated closure, `Cadence::seek`, or `Landing::land`; `next` traverses its borrowed landing slice. This supports the bounded statement that these iterator/helper bodies do not allocate. It does not rule out allocations by surrounding consumers, other work performed while producing calendar rows, or an allocating caller that collects results.
- No SIMD claim is supported or needed here. The assembly is scalar integer/date arithmetic. No timing claim can be made from these disassemblies or the 96-byte executable-size change.
- I did not infer Rust struct field offsets from raw assembly.

## Reproduction commands

Commands were run against the files above, using GNU `nm` and `objdump`:

```sh
sha256sum /workspace/axiom-period-header-root-integration/release-artifacts/axiom \
  /workspace/axiom-scheduler-root-integration/release-artifacts/axiom
nm -S -C <executable> | rg 'Occurrences as core::iter::traits::iterator::Iterator>::next|Cadence>::seek|Landing>::land'
objdump -dC --disassemble='<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next' <executable>
objdump -dC --disassemble='<axiom_kernel::model::Occurrences as core::iter::traits::iterator::Iterator>::next::{closure#1}' <after-executable>
objdump -dC --disassemble='<axiom_kernel::model::Cadence>::seek' <after-executable>
objdump -dC --disassemble='<axiom_kernel::model::Landing>::land' <after-executable>
```

Raw symbol disassemblies are in [`asm/`](asm/). The before and after iterator `next` extracts, plus after closure/seek/land, are retained there; they are text-only and each can be independently reproduced with the commands above.
