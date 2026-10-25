# Dense contract lookup and snapshot access

`Contracts` owns declaration rows and a dense symbol-to-row index. Contract symbols
already carry a namespace and a dense local index; using those invariants avoids
another hash table or a source-order search at every Keep. Rows remain in source
order, and duplicate declarations still resolve to the first row while retaining
their diagnostics. Only compilation can insert rows.

The separate `Book.loan_names` set is removed. A contract's canonical `loan` field
answers that question through the same index. `Book::is_debt` combines that fact
with the declared kind. There is no second classification collection to update.

The paired probe compares f43a6ff with the dense lookup candidate, before the later
typed-history and expected-schedule changes. It creates 1,000 contracts and 12,000
actual Keeps. Six alternating process pairs each perform seven folds on one CPU.
All complete Run Debug hashes equal
`da26c3b6f038678a5b2d7db5a273a8bc235b92087a08933e5c878a15076657ec`.

| Measurement | Baseline | Indexed |
|---|---:|---:|
| Median fold, µs | 49,694.5 | 47,170.5 |
| Compile allocations | 8,413 | 8,414 |
| Compile allocated bytes | 11,854,629 | 11,858,725 |
| Fold allocations | 21 | 21 |
| Fold allocated bytes | 4,302,213 | 4,302,213 |

The approximately 5% timing difference is fixture-specific on a shared machine.
The index costs one 4,096-byte compile allocation here. Raw samples are in
`dense-contracts-timings.json`; formatted reproduction and assembly probes are in
`dense-contracts-source.tar.gz`. Adjust the archived manifest's local kernel path
when reproducing against another checkout.

Luna inspected actual optimized Rust 1.99.1 assembly. `index_of` inlines into the
probe as a namespace comparison, low-30-bit mask, bounds check, one four-byte slot
load and nonzero-row decoding. It allocates nothing and performs no map lookup or
division. `get` remains an out-of-line call in this rlib wrapper artifact; this is
not a claim about every final linked build.

`Snapshot` now keeps its book, date and revision private. Read-only `book()`, `at()`
and `revision()` accessors prevent a caller from changing cached evaluation inputs.
Session edits construct a fresh snapshot. Optimized accessor probes reduce to
ordinary field loads; no extra allocation or reference-count operation appears.
