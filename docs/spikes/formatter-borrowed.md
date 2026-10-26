# Borrowed output API and lazy formatter rewrite

The final allocation/API spike succeeds. `Document::format()` now returns
`Cow<'s, str>` tied to the source lifetime. Unchanged output borrows the existing
source and allocates nothing. Changed output uses the same range/aggregate layout
and materializes one `String` at the first actual difference. Frozen formatting
bytes and checked semantics are unchanged.

I recommend this API before public integration. It adds 67 production lines over
the frozen range version and avoids most output ownership in the actual books.
The CPU tradeoff remains explicit: changed 100k-flow formatting is about 16%
slower in the paired probes, while actual-book formatting rises about 7% in total
(0.13 ms over 140 files). The row and range patch/report/archive sets remain
unchanged; their exported SHA-256 values were checked against the recorded ones.

## Mechanism and API boundary

The formatter-specific `Rewrite` stores the source, a matched-prefix position,
deferred capacity and an optional output string. Emitted borrowed pieces and
spaces are checked against the source prefix. Source slices at the same address
take a direct equality path. While those pieces match, no output buffer exists.
The first differing piece allocates a string, copies the already verified prefix
once, and appends subsequent output directly. If the only difference is deleting
a final whitespace gap, finishing materializes the shorter prefix correctly.

The existing aggregate's exact block byte count supplies deferred capacity, so
allocation can start with enough room for a large expanded block. This also
avoids the frozen range version's initial growth reallocation in that case.
Later blocks can still trigger normal geometric growth. There is no writer trait,
general framework, edit vector, per-gap allocation or owned syntax tree.

The primary signature is `Document::format(&self) -> Cow<'s, str>`, where `'s` is
the document's source lifetime. A borrowed result can outlive a temporary document
view while its source remains alive. New tests compile and exercise that boundary,
including dropping the temporary parsed document. A caller needing independent
ownership explicitly calls `into_owned()`; that moves changed output and copies
unchanged borrowed source. The existing `project::format(&str) -> String` wrapper
uses `into_owned()` for compatibility. Its parsing and owned return are not
claimed to be allocation-free.

CLI and LSP already call the document formatter directly in the frozen range
candidate, and now consume the `Cow` without forcing ownership. Canonical CLI
checks and unchanged LSP requests therefore avoid the formatter's output string.
Source loading, parsing, semantic analysis, JSON construction and transport have
their own costs; only formatting an already parsed document is measured here.
Web/WASM integration is outside this focused patch.

## Validation and unchanged behavior

The relocated relative-source package passes **50 affected tests**, strict Clippy
and formatting. The two added tests verify source-lifetime borrowing and the
EOF-only deletion case. Existing CLI check/write and real stdio LSP formatting
tests still pass. The focused delta passes against the frozen range source; the
complete patch passes against the original copied baseline and passed a read-only
apply check against main with `--directory=rewrite`.

All **25 paired inputs** match the frozen range output byte-for-byte. The thirteen
previously archived outputs are compared directly with those frozen bytes as well
as with the freshly built range formatter. Thirteen inputs are unchanged and
return `Borrowed` with zero allocation calls, reallocations, allocated bytes,
additional live heap and owned output capacity. All twelve changed inputs return
`Owned` and make exactly one string allocation; several later-growing multi-block
outputs still reallocate.

The probes independently check idempotence, every token and quoted-string spelling,
parent/indent tree, comments, blank lines and individual line endings. Nine
unchanged reference-book proofs retain the same 140 files, 26 layout changes,
3,831 compiled events, 2,980 postings and 72 existing diagnostics. Event and
definition anchors, reference names/source slices, and the complete evaluated
`Run` projection match as described in [range report](formatter-ranges.md) and [row report](formatter-rows.md).

No formatter grammar or canonicalization behavior changes in this iteration.
Declarations/unknown rows remain exact; any syntax issue preserves the document.
Clause order, comments, quotes, indentation, CRLF/LF and final-newline status remain
unchanged. Calendar and other semantic errors are not repaired or validated.
Reference clause sorting and broader grammar formatting remain documented parity
gaps. The Unicode stress input is not valid-reference grammar evidence: the
reference reports 1,900 diagnostics on its non-ASCII end names. It still tests
lossless reconstruction against frozen rewrite output.

## Allocation and runtime cost

Regions exclude loading and parsing; the document is already cached. Both probes
use the same allocator instrumentation and optimized Cargo profile. Synthetic
timings alternate five runs and report medians; book costs take three samples per
version. The machine was not isolated from other work. Logical peak means requested
live allocator bytes above the already parsed document, excluding allocator
metadata and hidden transient `realloc` storage. Borrowed output retains its
existing source owner; it does not independently own those bytes.

| Input | Frozen range median | Cow median | Frozen range peak | Cow peak | Cow result |
| --- | ---: | ---: | ---: | ---: | --- |
| Changed three-row flow block | 0.0052 ms | 0.0067 ms | 232 B | 126 B | Owned |
| Changed 100k flows | 36.289 ms | 41.999 ms | 4,589,000 B | 4,589,000 B | Owned |
| Changed 10k short blocks | 7.713 ms | 8.452 ms | 1,520,000 B | 1,520,000 B | Owned |
| Changed wide block, 10 MB output | 9.252 ms | 10.286 ms | 10,026,000 B | 10,026,000 B | Owned |
| Canonical small file | 0.0032 ms | 0.0031 ms | 34 B | 0 B | Borrowed |
| Canonical 100k flows, 4.5 MB | 36.944 ms | 38.234 ms | 4,500,000 B | 0 B | Borrowed |
| Canonical 10k short blocks | 8.303 ms | 7.579 ms | 970,000 B | 0 B | Borrowed |
| Canonical wide block, 10 MB | 9.418 ms | 3.664 ms | 10,026,000 B | 0 B | Borrowed |
| 100k declarations, 2.19 MB | 1.603 ms | 0.834 ms | 2,188,890 B | 0 B | Borrowed |
| Cached invalid file, 2.19 MB | 0.878 ms | <0.001 ms | 2,188,921 B | 0 B | Borrowed |
| Late change after 100k declarations | 1.711 ms | 1.415 ms | 2,188,915 B | 2,188,915 B | Owned |
| Only a final gap deleted | 0.0032 ms | 0.0035 ms | 25 B | 25 B | Owned |

The changed wide block uses one allocation and zero reallocations, compared with
one allocation plus one reallocation for frozen range. The changed small block
allocates its measured 126-byte capacity directly, rather than growing 116 bytes
to 232. Empty input is borrowed by Cow and allocation-free in both implementations.
No general speedup is claimed: matching output adds branches and comparisons to
changed files, while canonical files avoid writing an owned copy.

For the actual unchanged-book sources, **114 of 140 files borrow**:

| Metric | Frozen range | Cow |
| --- | ---: | ---: |
| Allocation calls | 140 | 26 |
| Reallocation calls | 0 | 0 |
| Allocated bytes | 341,369 | 53,567 |
| Largest single-file logical peak | 7,705 B | 4,341 B |
| Sum of per-book median formatting time | 1.917 ms | 2.051 ms |
| Output bytes | 339,350 | 339,350 |
| Extra owned output capacity | 341,369 B | 53,567 B |

That is about 84% fewer requested allocation bytes for these actual files. The
26 changed files each retain one owned string; the other results borrow existing
source. The invalid-document timing only measures the cached syntax-issue early
return, not parsing invalid input.

## Source cost and reproduction

The focused delta touches four files: the compatibility wrapper, syntax API,
formatter and syntax tests. It adds **67 production lines** (64 nonblank,
non-line-comment lines) and 32 test lines over frozen range. The formatter module
grows from 521 to 587 physical lines, and native production source from 22,713 to
22,780. Relative to the original copied rewrite, the complete formatter candidate
adds 589 production lines and 167 integration-test lines. Counts follow the prior
reports; no unrelated source is removed and no new input limit is introduced.

The archive contains original baseline, frozen range and Cow sources, actual
reference examples/crates, frozen outputs, probe sources, lockfiles, generated
inputs, all raw measurements, source hashes and the previous reports. No build
outputs are included. The original row/range artifacts remain unchanged.

```sh
CARGO_TARGET_DIR=/workspace/formatter-cow-review-target ./reproduce.sh
```

The script runs offline, uses the session activation when present, disables
incremental compilation and dev/test debug information, and uses two build jobs.
All source dependencies are relative; the archived package was actually executed
from these relocated paths. Another machine must first cache the Cargo dependencies.

`formatter-cow.patch` is the focused delta after frozen range.
`formatter-cow-full.patch` is the complete original-baseline candidate. Exported
copies are `/workspace/axiom-sol-formatter-cow.patch` and
`/workspace/axiom-sol-formatter-cow-full.patch`; the report and proof archive use
the same `axiom-sol-formatter-cow-` prefix. Nothing was applied to main, and no
commit or push was made.

## Main integration

The combined workspace passes 382 Rust tests, 307 serial kernel tests, strict Clippy and formatting. CLI and LSP consume the shared formatter. `Ledger::format(path,text)` reuses source syntax for unchanged text and parses only syntax for a changed draft; it rejects system/unknown paths and leaves session source/revision unchanged. The browser exposes Format draft separately from Apply edit and ignores stale formatting replies. Actual regenerated WASM and Chromium cover these boundaries. The [frozen source/proof archive](../evidence.md#formatter-borrowed-source-tar-gz) has SHA-256 `3c3fd30ade8379087d802e57a3f6cab620ae21ac197a33619c8422e430f667f8`; its original timing observations predate the later main integration.
