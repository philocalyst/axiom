# Shared source-owned span syntax — completed isolated migration

Accepted ownership candidate: store span-only lexemes and share a private source/OnceLock owner across Source clones, including clones captured before first parsing. The complete compiler, modules, kernel editor, LSP and browser host have been migrated in this isolated tree. Main was read only throughout this work; root subsequently integrated the focused patch separately.

Scope is **Source/span caching only**. Node remains 56 native bytes in these measurements. Loan-arena, compact-Node, scalar and subsequent progress changes are outside this frozen comparison. Baseline HEAD was f43a6ff943c9c3b956b127fc4288dac55a3a0a28 plus the then-current uncommitted ExpectedLoanSchedule/Contracts/HistoryOrigins/Snapshot-getter state. source-pin.json records every baseline file; candidate-source-pin.json records the final candidate, verified unchanged after final validation and measurements.

## Outcome and API

- Lexeme {kind,span} stores 12 native bytes instead of Token's 32. Tokens<'arrays,'source> is a Copy source-aware slice view. get/at/iter return existing Token values on demand; slice/split/windows return views, never a token-reference Vec.
- Document::parse(&str) still borrows caller text without copying it. Document uses Cow slices for its lexemes/nodes/issues. The same private Parsed::parse implements both standalone and cached parsing; the Winnow quoted/lexeme grammar is unchanged.
- OwnedDocument owns Arc<str> plus OnceLock<Parsed>. Its immutable view borrows all arrays. Source owns Arc<OwnedDocument> and an Arc<str> path, both private; Source is 24 native bytes versus old 40. Source.clone allocates nothing, including before first parse.
- Source exposes path/text/document getters and set_text/with_text. Changing text starts a new owner; set_text keeps the existing owner for equal bytes. reuse_from(previous_sorted_sources) uses path binary search plus exact byte equality, avoiding maps and text cloning.
- Source wire remains {path,text}: OwnedDocument is serde transparent over its source, skips the cache, and Source renames its data field text. Custom Source Debug preserves the previous shape. No manual serializer or new dependency.
- Compiler uses one Vec<Document>, extending its user views with Library views. resolve's output strings borrow source, independently of the wrapper-vector lifetime. Compiler borrows &docs[file]. Libraries retain one Source-owned parse, replacing the duplicate Library.syntax cache.
- LSP uses Source.document. Its source vector remains path sorted; reload overlays open buffers and reuses identical old owners. Session.reload does the same exact-content reuse against sorted prior Book sources. The real server's cold-clone-before-worker, watched-file reload and changed-first/unchanged-second cases are tested.

No unsafe code, self-reference, custom indexing/Deref compatibility layer, parallel parser, per-words Vec<Token>, copied AST source text, bound-operand VM, JIT or arcstr dependency was introduced. Existing joined expression strings and evaluator semantics remain unchanged.

## Whole-book timing: final frozen source

Rust 1.99.1 native x86_64, serial kernel, release thin LTO/one codegen unit, uninstrumented System allocator. Three alternating baseline/candidate rounds, seven sub-samples per round, five complete operations per sub-sample: **21 samples / 105 operations per version and phase**, pinned to the same two allowed CPUs recorded in whole-book-cycles.json. Output destruction is included. Filesystem loading and edited-text preparation are outside timing. Cold compile creates fresh Source owners from already loaded text Arcs; builtin library initialization is warmed outside all samples. Warm compile clones the same Sources after initial compilation. Preview compiles the entire book after appending a comment to its largest user source, preserving other sources. Fold evaluates the complete existing Book.

| Book | Cold compile ms, old→new | Warm compile ms, old→new | Preview compile ms, old→new |
|---|---:|---:|---:|
| Freelancer, 21 files | 1.860→1.977 (+6.3%) | 1.785→1.382 (**−22.6%**) | 1.882→1.502 (**−20.2%**) |
| Expat, 19 files | 1.543→1.604 (+4.0%) | 1.552→1.185 (**−23.6%**) | 1.567→1.287 (**−17.8%**) |
| Employer, 5 files | .534→.543 (+1.6%) | .521→.524 (+.6%) | .521→.508 (−2.4%) |
| Assets, 1 small file | .170→.176 (+3.2%) | .161→.164 (+1.6%) | .158→.169 (+6.9%) |
| 10k transfers, 1 file | 14.353→15.034 (+4.7%) | 14.532→7.728 (**−46.8%**) | 14.714→14.887 (+1.2%) |

Caching benefits the actual unchanged/multi-file work. **Cold compilation regresses in these samples, and editing the single large file does not improve.** Tiny-book results are mixed. Fold changes range from −3.4% to −.1%; no fold-speed claim is justified because the evaluator was unchanged and these samples share a busy machine. These are observed medians, not a statistical guarantee or end-to-end UI measurement. Reconstructing token text performs ordinary UTF-8/bounds checks; the cold regressions are not hidden behind smaller token storage.

An initial exploratory measurement preceded the final wrapper-vector cleanup; initial-* files are retained locally only. The table and normal filenames use the final frozen source. Final probe binary hashes are recorded in artifact-hashes.txt, but binaries/targets are omitted from the source archive.

## Allocations and long-lived memory

Separately compiled stats_alloc 0.1.10 probes use the same input/backend. Allocation regions include complete Source creation/cloning and compile operation. Text file loading/initial Arc creation is excluded. bytes_allocated counts allocation and growth volume; live_bytes is allocated minus deallocated at the region end. These are allocator bytes, **not measured RSS or a measured peak**.

| Book | Cold allocated B, old→new | Warm allocated B, old→new | Preview allocated B, old→new |
|---|---:|---:|---:|
| Freelancer | 1,046,840→899,439 | 1,046,840→785,111 | 1,052,190→796,893 |
| Expat | 1,033,492→898,324 | 1,033,492→801,748 | 1,041,311→822,391 |
| Employer | 500,225→462,456 | 500,225→454,136 | 502,121→457,752 |
| Assets | 218,745→206,147 | 218,745→202,443 | 219,551→206,953 |
| 10k transfers | 8,037,869→6,437,333 | 8,037,869→4,916,517 | 8,586,965→6,986,429 |

For example warm freelancer allocation calls fall 2,125→2,040; cold calls rise 2,125→2,145 because fresh Sources allocate owners. One canonical wrapper Vec removes two extra allocation calls compared with the earlier three-vector prototype, but extending capacity adds one reallocation on books with libraries and can over-reserve a little wrapper storage. No claim that it lowers every allocated-byte count versus that intermediate prototype.

**Retention is the explicit cost.** Old syntax arrays were dropped after compile. New arrays remain alive with each distinct source-version owner. One 10k input parses with 3,121,312→1,520,672 allocated bytes (−51.3%), but then retains approximately **1,520,720 cache bytes** including lazy owner/header, excluding source text/path. Unchanged snapshots share them; edited versions retained by undo history each retain another cache. Existing builtin libraries already cached their syntax in the baseline; warm measurements exclude their global initialization.

The history probe constructs **nine complete Snapshots** (initial plus eight edits to the largest source), materializes and retains every Run, and measures actual whole-history live allocations:

| Book | Nine snapshots/Runs live B, old→new | Extra |
|---|---:|---:|
| Freelancer | 7,893,156→8,051,027 | 157,871 (+2.0%) |
| Expat | 7,330,253→7,522,221 | 191,968 (+2.6%) |
| Employer | 3,001,170→3,021,257 | 20,087 (+.7%) |
| Assets | 1,378,738→1,411,228 | 32,490 (+2.4%) |
| 10k transfers | 74,777,393→88,463,873 | 13,686,480 (+18.3%) |

Dropping the complete history is also recorded. The adapter's isolated last-owner test frees exactly 1,520,720 cache bytes after a retired 10k version loses its final owner. There is no global map retaining retired parses, but live snapshots deliberately retain their version's arrays. Consequently the smaller parse allocation **is not a lower resident Book-memory claim**. No eviction policy is added.

## Correctness and actual host checks

- Frozen baseline: 230 workspace tests. Candidate: **232 tests**, adding one real Snapshot/cache lifecycle test and one real Server/LSP lifecycle test. Whole-workspace strict Clippy and fmt passed.
- Source-cache test covers worker clones captured before parsing, real Snapshot preview/Session reload, cached arrays shared for unchanged files, old snapshots reading old bytes, eight concurrent cold readers, and 1,000 repeated Source.document/read/clone operations with **zero allocations/reallocations/bytes**. Source-vector/Snapshot creation itself still allocates required outputs.
- Caller mutations of returned Document.source and Cow lexeme/node/issue arrays cannot modify Source bytes or cached arrays; canonical later Source.document remains unchanged. Core compilation borrows canonical immutable views. Standard bounds checks protect manually inconsistent caller views; no unchecked string slicing.
- Server test captures the actual Arc<Server>, builds a worker Snapshot from its cold Sources, exercises document folding requests, overlays an unsaved buffer, processes didChangeWatchedFiles with real disk changes, and verifies first-file owner replacement while the unchanged second file retains identical array pointers. Server source ordering remains sorted.
- **All 1,008 archived .ax files** were examined: 1,006 valid UTF-8 files compare as-is. Two deliberate robustness fixtures (r21-binary-garbage.ax and r22-invalid-utf8.ax) fail the host's unchanged UTF-8 input contract; they are explicitly reported and additionally compared after identical lossy normalization. They are not claimed to parse as original UTF-8. Comparisons include exact token text/kind/byte spans/pointers, nodes/parents/subtree endpoints, issue order/messages/spans, roots/children/words, and token_at at every byte including UTF-8 interiors/EOF. Unsupported financial constructs still participate in this lexer/index comparison. The >4 GiB branch is unchanged but not exercised with a huge allocation.
- **15 complete Run Debug outputs match byte-for-byte**, including freelancer, expat, employer, assets, three exchange shapes, runtime template metadata, caller scopes/locals, lazy malformed errors, recursion depth and three current loan-reference books.
- **240 complete query tables and all diagnostics match native baseline/candidate**. Release candidate WASM was actually built, processed by wasm-bindgen and run in Node.js: the same 15 books, 240 full tables and 15 diagnostic sets equal native. No Chromium claim is made for this spike.

Only syntax ownership/consumer access changes were made. Decimal finance, name/property namespaces, dynamic caller locals, constant/lazy expression handling, call-error precedence and audit provenance remain governed by the existing evaluator/compiler; full outputs above provide regression evidence for the listed cases, not universal proof.

One inherited loan_expectations.rs test had a stale &snapshot.book() after the baseline's private getter migration; its Clippy-only cleanup is supplied separately as inherited-snapshot-test-clippy.patch and excluded from the focused migration patch. Root's later main already addresses that area.

## Review and reproduction

Focused **span-cache.patch adds 174 physical production lines**, including Source ownership/reload reuse, slice views, serde, compiler/modules/LSP/browser consumers and wrapper-vector glue. Tests and the terminal LSP cfg(test) module are excluded; production comments/blank lines are included. line-counts.json gives exact file deltas. This is a measured full migration, not the earlier +160–200 estimate. No Node or loan representation hunk is included.

The source reproduction bundle contains pinned baseline/candidate workspaces, all inputs, probes, relative manifests, hashes, raw final measurements, focused patch and verification scripts. No generated target, compiler binary, WASM artifact, cache or credential file is included. The two intentionally invalid-UTF8 corpus fixtures are source-test data. Main was not edited by this agent.

The per-handle Option prototype is archived as **rejected** because it misses pre-worker cold clones. The previous read-binding spike remains rejected (more hooks for mixed small fold changes); its prior source/evidence archive is preserved separately. Neither is a product dependency. arcstr stays out: transparent std Arc ownership is sufficient; later Program source-range/deduplication work is independent.
