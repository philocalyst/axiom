# Range and aggregate formatter iteration

The requested second representation works: a formatter block now retains only
its source-node range and fixed aggregate statistics. Borrowed cells are
reconstructed from the same cached Winnow tokens during rendering. The row
buffer is gone. The public API and every tested output are unchanged.

I recommend this version for the embedding memory boundary, with an explicit CPU
and source-size tradeoff. Ordinary optimized formatting is about 12–15% slower
in these probes; many small blocks cost more. In return, formatter heap consists
only of the output string, independent of the number of rows in a block. A large
expanded block also reserves its measured output before rendering. The original
row version remains frozen, reviewable and available if its smaller implementation
and lower CPU cost better fit the intended deployment.

## What changed

`Block` holds a node range, parent group and `Stats`. There is no vector or other
formatter-owned heap structure. Rows exist briefly on the stack while reading or
rendering one line. Column maxima, maximum numeric width, final-column counts,
summed used widths, numeric counts and comment maxima are associative statistics.
They determine final columns, a shared comment column and exact block byte length.
UTF-8 byte excess is counted separately from character columns; copied gaps and
line endings retain their original bytes. A debug assertion checks each measured
block length against its actual rendered length.

This adds one classification pass over selected cached token ranges. It does not
parse an owned AST, retokenize source, compile a semantic book or add dependencies.
The measured `Block` type is 1,856 bytes on this 64-bit target, including 1,832 bytes
of statistics; `Plan` is 216 bytes and a transient `Row` is 72 bytes. These are
compiler type sizes, not a claim about the complete generated stack frame. The
compiler diagnostic and first measured aggregate source are retained under
`exploration/`.

An initial `reserve_exact` policy was rejected: 10,000 small blocks caused 2,166
output reallocations. Normal geometric `reserve`, supplied with the exact block
requirement, avoids that regression while reserving a very large block in one
operation. It deliberately does not promise exact whole-file output capacity.

## Behavior and validation

All thirteen paired inputs produce byte-identical output in the frozen row and
range versions. They include the ten original fixtures plus 10,000 short blocks,
5,200 mixed Unicode/comment/numeric nodes, and a 1,000-row block whose 10,000-character
subject expands the output to 10 MB. Both probes independently assert idempotence,
token/quote spellings, parent/indent tree, comments, blank lines and every line
ending. The range implementation also checks exact block byte measurement.

The relocated relative-source package passes all 48 affected tests, strict Clippy,
and nine unchanged-reference-book semantic proofs: 140 files, 26 layout changes,
3,831 compiled events, 2,980 postings and 72 unchanged existing rewrite diagnostics.
Event fields/anchors, definition identities/anchors, referenced source slices and
the complete evaluated `Run` projection are compared as described in
`ROWS-REPORT.md`. These books are not asserted to be clean. No original source,
shared target, main checkout or reference was changed; no commit or push was made.

The bounded formatter's parity gaps are unchanged. Declarations and unknown rows
remain exact. Any syntax issue preserves the entire document. Calendar and other
semantic errors are not repaired or validated. Clause order, comment bytes,
indentation, mixed CRLF/LF and missing final newline are retained. The old host
trim/newline helper is replaced by the shared syntax formatter; CLI formatting
avoids semantic compilation and LSP reuses its cached document. Web/WASM remain
outside the patch.

Actual reference equality still holds for ordinary flows, assertions, unsupported
expression fallback, and all scale inputs. The added short-block and wide-column
inputs also match the actual reference. The mixed stress fixture deliberately
uses non-ASCII end names: the reference reports 1,900 diagnostics and selects
fewer rows, which also changes block alignment. It checks lossless reconstruction,
not valid-reference grammar coverage. Comment spaces and item layout also differ.
Every fixture has all three actual outputs plus an explicit reference diff under
`results/`; the original fixture-by-fixture explanations remain in
`ROWS-REPORT.md`. This is not full canonical formatter parity.

## Paired optimized measurements

Both candidates use identical instrumented probe source, optimized Cargo builds
and alternating order over five runs. Parsing is outside the measured region.
Times below are medians for the pure formatter; they are not end-to-end application
benchmarks. The machine was not isolated from other work. Logical peak heap means
the maximum requested live allocator bytes above the already parsed document; it
does not include allocator metadata or hidden transient storage inside `realloc`.
Both implementations return exactly the same output bytes.

| Input | Rows median | Range median | Rows peak heap | Range peak heap | Rows reallocations | Range reallocations |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 ordinary flows | 0.303 ms | 0.344 ms | 119,618 B | 45,890 B | 8 | 0 |
| 10,000 ordinary flows | 3.249 ms | 3.632 ms | 1,638,548 B | 458,900 B | 12 | 0 |
| 100,000 ordinary flows | 32.553 ms | 37.568 ms | 14,026,184 B | 4,589,000 B | 15 | 0 |
| 10,000 two-line blocks | 5.258 ms | 8.186 ms | 1,520,288 B | 1,520,000 B | 1 | 1 |
| Mixed 5,200 nodes | 1.332 ms | 1.840 ms | 369,392 B | 368,816 B | 2 | 1 |
| Wide 1,000-row block | 8.904 ms | 8.624 ms | 19,017,216 B | 10,026,000 B | 17 | 1 |

Rows uses two allocation calls in these inputs; range uses one. On ordinary
100,000-flow output the saved 9,437,184 bytes are the former row-vector capacity.
Both retain the same 4,589,000-byte output capacity. On the wide-column fixture,
rows retains 18,943,488 output bytes of capacity for a 10,026,000-byte result;
range retains exactly 10,026,000. On small blocks, row-vector storage is already
small, so the aggregate version's heap savings are correspondingly small.

For all 140 unchanged-book files, three runs per book measure the formatter only:

| Metric | Frozen rows | Range/aggregate |
| --- | ---: | ---: |
| Allocation calls | 243 | 140 |
| Reallocation calls | 215 | 0 |
| Allocated bytes | 514,457 | 341,369 |
| Largest single-file logical peak | 23,784 B | 7,705 B |
| Sum of per-book median formatting time | 1.431 ms | 1.780 ms |
| Output bytes | 339,350 | 339,350 |
| Sum of output capacities | 341,369 | 341,369 |

The aggregate version therefore saves about a third of requested allocation
bytes on these actual files, at about 24% more formatter CPU time (0.35 ms total
over 140 files). It returns one string per file and makes no other allocations.
No timing improvement is claimed. The first exploratory debug implementation was
substantially slower; its measurements are retained separately and are not the
final optimized results in this table.

## Source cost and artifacts

The formatter module grows from 383 to 521 physical lines: **138 extra lines**
(126 nonblank, non-line-comment lines) over frozen rows. Native production source
grows from 22,575 to 22,713 lines. Compared with the original copied rewrite
baseline, the complete formatter patch adds 522 native production lines plus the
same 135 integration-test lines as the frozen patch. Counts use Rust
`src/**/*.rs`, include inline tests conservatively and exclude integration tests,
dependencies, generated output, web code and bundled `.ax` data. The source-size
cost is real; it is not offset by deleting unrelated code or by input limits.

The package contains the original baseline, frozen rows, range candidate, actual
reference crates/examples, identical paired peak-measurement harnesses, lockfiles,
fixtures, source hashes and all original results. It contains no build outputs.
Both full patches pass against the copied baseline, and `range-only.patch` passes
against the frozen rows. The range patch also passed a read-only apply check
against main with `--directory=rewrite`.

```sh
CARGO_TARGET_DIR=/workspace/formatter-range-review-target ./reproduce.sh
```

The script uses the session toolchain activation when available, two build jobs,
no incremental compilation, and zero dev/test debug information. It runs offline;
another machine must first make its Cargo dependencies available. All source
dependencies are relative, and the archived package was actually executed from
these relocated relative paths.

External artifacts are `axiom-sol-formatter-range.patch` (complete original-baseline
patch), `axiom-sol-formatter-range-only.patch` (only the representation change after
frozen rows), `axiom-sol-formatter-range-report.md`, and
`axiom-sol-formatter-range-proof.tar.gz`. The original
`axiom-sol-formatter.patch`, report and proof archive remain unchanged.
