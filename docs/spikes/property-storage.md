# One canonical property store

Definitions now borrow ranges in one sorted property vector. This removes their separate property trees and the temporary declaration map while preserving raw records, expression IDs, locations and inheritance. `Book::properties(subject)` exposes a borrowed, reversible, exact-size iterator; `Book::own_property(subject, key)` reads an own record. These replace the public owned `Definition.properties` field. Inherited and dated property APIs retain their roles.

Declarations append records before one stable normalization boundary. Last writes win; a linear walk rebuilds definition ranges without allocating. Precision resolves after the complete declaration graph, before item lowering. Role inference then batches only its new records and normalizes once before address binding. There is no mutable/frozen wrapper, second property authority or repeated sorted insertion. Slots and the definition tree retain their existing representation.

This fixes an actual financial ordering defect. Opening three FOO with 30 USD basis, splitting one-for-two and selling one for 30 USD now leaves 0.5 FOO, 10 USD basis and 10 USD gain for either parent declaration order. Previously a later precision parent left one FOO and 15 USD basis/gain. Complete actual reference checks, balances, lots and gains agree with the corrected values. Missing/invalid own precision retains native defaults; the native bootstrap-redeclaration extension and changed diagnostic phase are explicitly scoped in the report.

Actual warmed compiler measurements exclude source payloads and shared caches:

| Book | Retained compilation allocations before → after | Retained requested bytes before → after |
|---|---:|---:|
| Household | 169 → 115 | 138,969 → 125,057 |
| Family | 408 → 305 | 784,605 → 760,109 |
| Budgeter | 333 → 242 | 380,383 → 359,551 |

These are complete compilation measurements, not estimates from cloning a graph. They are not source-inclusive memory or RSS. Native Definition shrinks 88 → 72 bytes, while Book gains a vector handle, 1,864 → 1,888 bytes. One thousand borrowed own/inherited/dated/segment API iterations allocate and reallocate zero times. Compilation still allocates for its primary vectors, sorting and new role output; this is not a zero-allocation compiler claim.

The [prototype proof](../evidence.md#property-storage-proof-tar-gz) is 40,348,447 bytes, SHA-256 `1629d0985b8c26ad81c6b805e1319358c1c5ef76fc624de764298059ea8fb26a`, with 699 verified entries. It preserves the exact patch `9d1c9c1fccfbe9087ebea225a4a047a28a0ff744beeef212f0579eae9fdad2b8`, source/API comparisons, executed consumers and allocation evidence. All 31 project/control comparisons preserve raw metadata, 423,153 inherited probes and temporal digests except the intended precision/financial correction. The retained regression file covers that correction, raw keys, root merging and duplicate inferred-owner precedence. The isolated source passes 180 units, 58 integration tests and 16 cancellation controls.

The [composed integration proof](../evidence.md#property-storage-integration-tar-gz) is 20,345 bytes, SHA-256 `db474d6ca074aae681067081bcafe6b27d202db0e3abb2022adf595b469b324a`, with 14 verified entries. The exact patch applies over `04fb245` without adaptation. Root passes 272 focused native tests, 30 actual LSP protocol tests, three serial property tests, strict workspace/all-target/all-feature Clippy, formatting and serial SIMD-WASM checking. Complete actual reference precision controls and their original sources are included. These checks are separate from the earlier full cross-host checkpoint.

Production source adds 69 physical lines; tests add 77. The compiler becomes line-neutral while the model gains borrowed accessors and range rebuilding. The improvement is fewer independently owned collections and a complete semantic phase, rather than a source-line reduction. The half-size goal remains unmet.
