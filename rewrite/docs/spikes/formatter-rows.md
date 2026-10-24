# Borrowed journal formatter spike

The candidate adds one pure `Document::format() -> String` boundary in
`axiom-syntax`. CLI, LSP and native embedders share it. It provides useful journal
columns without an owned AST, a second tokenizer, a formatting framework, new
production dependencies or new input limits. It is a conservative formatter;
reference formatting parity remains incomplete.

The original rewrite and reference were read-only. The baseline is the copied
rewrite snapshot supplied for this task, including the exact-scalar work already
present. `baseline-sha256.txt` identifies its bytes. The reference was supplied as
`fed4762467258d6f8be8957c4f4d894fd57c1b59`; `reference-sha256.txt` identifies the
actual evidence sources. All 544 archived reference files were compared with the
original after the experiment and matched exactly. No commit or push was made.

## Representation and behavior

The existing cached document supplies borrowed Winnow tokens and compact node
spans. A row consists of six token-index cells plus compact layout, grouping and
comment metadata. Columns are measured with fixed stack arrays. Rendering writes
tokens directly into the output string; rows own no words, strings or trees. One
vector is reused for the current consecutive block, so retained row storage is
bounded by the largest recognized block rather than the entire source. Comments,
blank lines, unknown rows and parent changes bound blocks.

Headers use date, subject, verb, object, amount and tail cells. Legs and items use
the same renderer with their own widths. Directionless legs and arrow-led legs
have separate widths so an empty arrow cell cannot become added indentation.
Literal leg numbers align on their right edge. Original indentation is retained,
including deliberately uneven item indentation.

Recognized forms include familiar dated headers, basic statement verbs, literal
amounts, holes, explicit open amounts and one-level journal/opening bodies. The
amount recognizer uses Winnow. Bracketed end selectors reuse the indexed tokens.
Unfamiliar expressions, nested bodies, carried pre-arrow amounts, compact forms
that the existing lexer does not recognize, and other unknown rows remain exact.
Declarations remain exact, matching the reference's documented formatter scope.

Within selected cells, existing whitespace gaps become one space; adjacent
tokens stay adjacent. The formatter retains every token spelling, quoted string,
clause order, indentation, comment byte and per-line newline choice. It preserves
mixed LF/CRLF and a missing final newline. Trailing layout whitespace on selected
rows is removed, but spaces within trailing comment text are retained. Empty
source remains empty. Unlike the old host helper, it does not add a final newline
or trim declarations/comments indiscriminately.

If `Document::issues` is nonempty, the whole source is returned unchanged. This
includes indentation tabs, unclosed quotes and bracket issues. Unknown rows are
also left alone. This pass does not perform calendar or semantic validation:
recognized but semantically invalid rows can have whitespace laid out, while
their invalid tokens remain unchanged. It does not silently repair source.

CLI `fmt` now loads sources and formats syntax before constructing a semantic
snapshot. LSP uses the document it already holds. `project::format(&str)` remains
a thin compatibility wrapper that parses once and calls the same method. Web and
WASM are deliberately outside this focused patch.

## Actual reference comparisons

The reference's `style.rs`, its formatter tests and CLI dispatch were inspected.
The probe calls the actual reference `File::format()` used by its CLI; the
reference CLI help was also inspected. Inputs and both exact outputs, diagnostic
counts, allocation logs and unified differences are retained under `fixtures/`
and `results/`. The house-style fixture is copied from the actual reference test.

| Fixture | Result against actual reference |
| --- | --- |
| `common.ax` | Exact output match for two transfers and an assertion in shared columns. |
| `compounds.ax` | Transfers and opening legs match; candidate preserves the author's four-space second item indent, while reference changes it to three spaces and moves its comment. |
| `expressions.ax` | Exact match: both preserve these unsupported/incomplete rows. This is fallback evidence, not expression-layout coverage. |
| `malformed.ax` | Candidate preserves the whole file because of its unclosed quote. Reference still formats the separate valid row. |
| `preservation.ax` | Layout matches except candidate retains two trailing spaces inside a comment; reference drops them. CRLF and missing final newline are preserved by both. |
| `reference-house.ax` | Explicit differences include retained tail order, retained item indentation, untouched compact `visa->...`, untouched promise-with-amount/asset-basis/child-assertion productions, narrower block scopes around those rows, and treating `monthly` as tail text. The complete diff is retained. |
| `scale-1000.ax` | Exact output match on 1,000 ordinary transfers. |
| `scale-10000.ax` | Exact output match on 10,000 ordinary transfers. |
| `scale-100000.ax` | Exact output match on 100,000 ordinary transfers. |
| `tails.ax` | Candidate retains author clause order. Reference reorders price/purpose/description/codes/for/due/against/via/basis/waive clauses into its house order. |

The reference's semantic parser identifies clause boundaries. Recreating that
grammar inside a syntax formatter would undermine this boundary. Also, the
current rewrite compiler hashes ordered tokens for source anchors: adopting
reference tail sorting would change those anchors. This spike deliberately
retains the order. Full canonical parity needs a shared syntax-level clause
representation and an explicit anchor compatibility decision; passing the
ordinary-flow fixtures does not establish it.

## Validation

The relocated package ran `reproduce.sh` successfully using only relative source
dependencies and the separate formatter target. `results/tests.log` records 48
passing tests: eight syntax tests, two host unit tests, five IO tests, thirteen
real protocol tests and twenty import/statement tests. New tests cover direct
reference output, idempotence, token/parent/indent invariance, quote/comment
preservation, mixed endings and absent final newline, malformed and unknown
source, block boundaries, CLI check/write behavior and real stdio LSP formatting
with UTF-16 ranges and no-op results. Strict Clippy passes for both affected
packages and all their targets. The focused patch passes `git apply --check`
against the copied baseline and against current main with `--directory=rewrite`.

The independent probe reads nine unchanged reference example books. Across 140
source files, 26 change layout. All 3,831 authored compiled events and 2,980
evaluated postings retain the checked semantics and anchors. The existing 72
rewrite diagnostics remain unchanged; these are not asserted to be clean books.
Per-book counts are in `results/books.json`.

For every source, the probe checks idempotence, exact ordered token spellings,
parent/indent tree, full comment and blank lines, trailing comment text and each
line ending. Before/after compilation compares every event field except source
coordinates; definition name/kind/sort/anchor; all references with resolved name,
declaration flag, source path and exact referenced source slice; and the complete
evaluated `Run` debug representation after replacing source coordinates. This
includes balances, parcels, posting provenance, claims, histories, reconciliation,
pending state, rates, laws and diagnostics. It is a stated semantic projection,
not a claim that every private `Book` byte is identical. Source byte offsets
naturally change and are intentionally reparsed.

## Source and allocation cost

The focused patch touches eight files. It adds 383 physical formatter lines,
ten syntax API/module lines and one net CLI line, while removing ten host helper
lines: **384 net native production lines**, plus 135 integration-test lines.
The baseline native Rust `src/**/*.rs` count is 22,191 and the candidate is
22,575; nonblank, non-line-comment counts are 21,679 and 22,022. Inline tests are
included conservatively; integration tests, generated output, dependencies, web
code and bundled `.ax` data are excluded from that native count. No claim about
meeting the complete product's half-reference goal follows from this bounded
spike. The reference layout module itself has 617 physical lines and covers more
grammar and clause canonicalization.

Allocation regions exclude document/reference parsing and include formatter
scratch plus returned output. Both implementations use debug builds, the same
system allocator instrumentation and exact matching outputs in these rows.
`stats_alloc` counts allocation calls separately from reallocations; allocated
bytes include positive reallocation growth. Timings are one illustrative run,
not a throughput benchmark or whole-book speed claim.

| Transfers | Output bytes | Candidate allocations / reallocations | Reference allocations / reallocations | Candidate allocated bytes | Reference allocated bytes |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 1,000 | 45,000 | 2 / 8 | 32,619 / 4,016 | 119,618 | 1,588,132 |
| 10,000 | 450,000 | 2 / 12 | 326,022 / 40,024 | 1,638,548 | 16,445,356 |
| 100,000 | 4,500,000 | 2 / 15 | 3,260,025 / 400,030 | 14,026,184 | 153,032,780 |

The final 100,000-row run took about 504 ms in the candidate and 894 ms in the
reference. Both returned a 4,589,000-byte-capacity string for the 4,500,000-byte
output. A long unbroken block still needs its row plan; the vector grows
geometrically and output can reallocate when alignment expands source. For the
three-row fixture, 116 input bytes become 126 output bytes with capacity 232;
candidate allocation is 520 bytes versus reference 4,199. Returning unchanged
source as `String` still requires one output copy. No per-cell owned strings or
temporary formatted-line strings are allocated.

## Reproduction and integration

`baseline/`, `candidate/`, the minimal actual reference crates, unchanged example
books, probe sources, lockfiles, hashes, inputs and original proof outputs are in
this archive. No build outputs are included. With cached dependencies available:

```sh
CARGO_TARGET_DIR=/workspace/formatter-review-target ./reproduce.sh
```

The script uses the session toolchain activation when available and sets
`CARGO_INCREMENTAL=0`, both debug-info overrides to zero, and two build jobs.
Dependencies in the probes are relative; the archive can be relocated. The script
runs offline, so another machine must first make its Cargo dependencies available.

To review the focused patch in the original checkout without writing:

```sh
git -C /workspace/axiom apply --check --directory=rewrite /workspace/axiom-sol-formatter.patch
```

`formatter.patch` uses paths relative to the rewrite root. The exported top-level
patch is identical. Nothing in this package requests applying it to main.
