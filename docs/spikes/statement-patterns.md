# Authored patterns, typed capture adoption and statement matching

This isolated stage adds the full authored PEG program model and the reader that executes it. It changes 18 paths, adding 1,773 physical production lines (1,768 nonblank); it adds 31 independent tests. Source is frozen in axiom-pattern.patch, SHA256 84986abf8b5fafc533593c4947e388fc1e39324022df04e126aa1bf24bb1b5fb. Main was not edited. The next text-arena experiment is separate and has not begun.

The canonical compiled program belongs to Book. Named definitions are reserved before calls are resolved; literals use the existing interner, operations occupy one flat arena, and sparse owner edges avoid a vector on every entity. Winnow parses authored syntax; cached aho-corasick 1.1.5 finds ASCII-insensitive prefixes; every candidate still executes the same borrowed program. There is no regex approximation, custom trie, memo-lowercasing buffer or second financial fold. An ordinary dependency lookup for pest_vm previously failed through the configured proxy; no bypass was used. Actual CSV/xmlparser/date/decimal dependencies remain in the same reader path.

Choice commits to its first successful alternative, repetition is possessive, successful captures retain their complete history, and failure rolls back capture/literal counters. Specificity counts literal bytes, including repeats; owner ties fail. Classes use the reference ASCII/Unicode rules and byte spans remain UTF-8 boundaries. Named call depth is 32, grouping 32 and runtime frames 64. Validation itself is bounded: a 10,001-call invalid chain reports an error instead of recursing through the entire chain. Only a group's own choice is fenced; an already fenced inner choice does not acquire spurious frames. Equal-score matches of one owner preserve short-prefix-before-long-prefix search order, so PAY123 does not silently adopt 23 instead of 123. Root me is excluded from counterparties, including explicit known-as declarations.

## Public and ownership boundaries

kernel::pattern exports Programs, PatternId, Pattern, Op, Class, Capture, Found and reusable Scratch. Programs exposes named/get/body/iter and sparse owner edges; Scratch exposes match_at/find and capture/captures. input::recognize exports Recognizer, Reading, Recognized, Tie and Scratch. Reading retains capture spans rather than copied memo fragments. The 12-byte Op program is borrowed during matching.

Named patterns have Namespace::Pattern and Sort::Pattern, typed declaration/call reference spans and semantic rename validation. Sym remains u32; namespace tags use 3 bits, with 5 arenas. Pattern is deliberately excluded from generic Names::get fallback. A no-capture regression protects unrelated expression/entity names. CodeRule now has one authored glob, known-as PatternIds and CodeScope::{Kind,Place,PlacesGlob}; inline/nested scopes bind explicitly. Addressed scope components use the shared account resolver and reference producer, including an alias first encountered after the normal address prebinding pass. Literals and glob text are not guessed symbol references.

Statement carries its reader's optional owned date_layout, moved by into_owned and omitted from serialization. This supports externally compiled adapters and removes the redundant format compile during preview. Record gains an optional owned Original{amount,unit} box, serialized only when present. All absent-field import JSON remains unchanged. CSV capacity reuse and the existing one into_owned boundary remain intact; preview consumes records and does not clone a Record or Event.

The stage order is explicit: read; recognize memo captures; adopt date; bind account/unit; adopt signed amount/original money; hash identity; reconcile through the existing Run; then resolve structured party/via and claim codes only for rows that remain unmatched. Matched authored counterparties remain authoritative. Structured party/via ties are errors; an unambiguous structured field suppresses a memo tie. Explicit zero proposals retain their existing structured counterparty and do not make a memo tie fatal. Invalid or over-precision captures fail without producing a partial proposal.

Original money is an alternate native matching candidate, not a second movement. Exact matches consume before all near matches; near primary candidates precede near original candidates. BankAlias stores a niche-backed optional observation index. Only native matches allocate sparse primary-bank observation rows; the authored motion's one Identity remains authoritative. A native match retains its actual evidence row so a later original-bearing observation can establish one binding for the same stable ID while observations are still processed in input order. Changed primary money and explicitly contradictory original money/unit fail. Missing optional original facts are accepted only after that identity has a proven link. Native observation links remain transient across previews; this stage does not edit authored receipts to add bank IDs.

## Actual reference and host proof

465 pinned-workspace Rust tests, strict workspace/all-target Clippy and formatting pass. Real native CLI, pure API and wasm 32 WebAssembly agree across 35 independently authored import projects: complete proposal JSON bytes (only native input-path provenance is normalized), complete executed balance/diagnostic/claim tables, and full pure/WASM error strings. Native errors and source programs are retained. Preview calls leave revisions unchanged. Six existing standard parser/WASM fixtures, including 10k CSV, OFX SGML/XML and CAMT namespaces/entities/CDATA/multiline memo, also pass. The prior 19 identity/reconciliation native/pure/WASM fixtures were rerun against this frozen source and retain their complete proposals and executed tables.

The actual supplied reference CLI ran the same 35 projects, preserving dry diffs, actual applications, reimports, all account currencies and claims output.27 successful cases agree on all checking/savings currencies. The full raw reports remain available; matching bank balances is not claimed as total-net-worth or claim parity. A separate direct probe executes the actual reference sync source and its existing reference libraries. Only a read-only history accessor and reporting main were appended. Source/library hashes are pinned. All 23 complete runtime readings/histories agree except the deliberate prefix-index correction below.

Observed corrections are explicit:

- Reference's trie executes one program twice at a start when prefixes PAY and PAYROLL both lead to it. It reports code spans [7,10],[7,10],[14,17]. The prefix-free Aho cover reports [7,10],[14,17]; capture history within one execution remains complete.
- For the same stable bank ID, optional original facts arriving in either order prove one existing native motion. Reference can add another primary-currency debit. Candidate returns both observations as duplicates and writes nothing. Changed primary or explicit original facts reject the entire candidate; reference can propose another debit.
- Reference initializes sync World's claims map empty and never populates it. Candidate reads existing Run.claims once, lazily, and attributes canonical case-insensitive codes for unambiguous open claims with exactly one owned side. It carries all applicable existing codes, preserves structured-code precedence and invents no prefix. Internal/ambiguous owners or differing canonical case spellings are not guessed. This is a deliberate missing-consumer correction; it changes party/claim results in the two preserved invoice probes.

The original-exact/primary-near fixture exposed same-day deferred-source ordering in the kernel. The earlier UnknownName result is preserved under pre-phase-candidate.json. Root fixed the shared event_order in main 02ee8b7. Only that function was copied into both isolated before/after builds; the dependency hunk/hash is retained separately and excluded from the pattern patch. The proposal now selects ^original and executes cleanly, matching reference.

## Remaining limits

This is not complete Claude sync-planner parity. Typed code family/on constraints are compiled, bound and rename-checked, but the current reference likewise has no runtime consumer for them; scanning a rule's known-as is not represented as implementing those financial constraints. General contract occurrence selection, source edits, compound/derived/batch inventory, general FX flows, fees/categories/assertions and command-source planning remain outside this stage. Original matching here extends the ordinary-motion inventory; it does not claim all exchange/compound receipt shapes. Existing generated-ID/alias/manual/partial safeguards remain in force. Uncovered complex untagged motions can still be offered as new, as documented in the prior frozen motion slice.

Preview compiles the proposal and does not guarantee execution success or persist changes. Full execution diagnostics were separately checked in the proof. The source rule configuration is authoritative when it adopts monetary/date captures; those normalized facts drive identity and matching.

## Actual allocation costs

These are System instrumentation counters with 3 identical samples per workload and the exact same core/event_order. Before uses its own target to avoid a detected Cargo shared-target freshness collision. Failed/unpriced fixture setup and stale-build attempts are labelled and excluded. No speed or peak-memory claim is made. bytes_reallocated records net reallocation growth, not bytes copied.

|10k all-new rows|Before|After|
|---|---:|---:|
|Read allocation calls|110,038|110,038|
|Read bytes_allocated|10,316,879|10,447,951|
|Preview allocation calls|51,477|31,502|
|Preview reallocations|40,099|40,119|
|Preview bytes_allocated|20,223,875|20,847,109|
|Preview bytes_reallocated|8,133,308|8,273,463|

The new optional original slot makes Record 344 bytes (8 extra bytes); the CSV vector's final capacity explains the 131,072 allocated-byte difference. The complete 3,405,717-byte JSON, every ID and proposal byte are identical, SHA256 c94c4b419e08dad089a9540baf7fbadd65f253ebf2c9b91e0addc25fb4d51f4c. The native 10k and 1k two-sided-transfer complete JSON outputs are also unchanged. Replacing the old lower/replace name helper removes two temporary strings per recognized field; the richer typed metadata increases byte counters.

|Warm preview|Before allocation calls|After calls|Before bytes_allocated|After bytes_allocated|
|---|---:|---:|---:|---:|
|10k native duplicates|22,811|2,838|14,502,597|15,527,427|
|1k coalesced transfers /2k rows|9,579|5,606|2,905,700|3,032,818|

Cold/warm counters and full outputs are retained. A separate 10k-read matcher probe over a 1,419-byte Unicode memo allocates 0 after warm-up for literal/class recognition; returning code-span vectors costs 10k allocations/640KB. Nested payee recognition costs 10k allocations/6.4MB for its recursive scratch. Returned rows/text and these histories own data; the whole importer is not allocation-free.

## Application and reproduction

The export is pure unified format. From a compatible repository root use git apply --check --verbose --directory=rewrite axiom-pattern.patch and inspect all 18 Checking patch paths. evidence/verify-application.py actually applies the patch to an isolated root/rewrite fixture, rejects skipped paths, asserts 18 changed paths and exact source hashes. It does not use a vacuous subdirectory check. Source contains only affected files, base contains the 13 affected existing files, and source-delta/base-pin files identify every byte. The original 335-file source pin plus the separately recorded phase dependency define the measurement baseline.

Root's newer local-origin reference representation needs the three producer constructors mapped from Reference{name,kind,location} to ReferenceTarget::Declaration/Use; test accessors must use symbol()/kind(). Keep root's other LSP/local-origin changes. No host/LSP or WASM adapter source file is replaced by this package. Host import re-exports and existing Ledger methods consume the same input crate automatically.

Copy helper examples into crates/host/examples in an isolated compatible checkout. Use dedicated CARGO_TARGET_DIRs with CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0, CARGO_BUILD_JOBS=2. Run cargo test --workspace --offline; cargo clippy --workspace --all-targets --offline -- -D warnings; cargo fmt --all -- --check. Build native examples and wasm 32 axiom-web, then wasm-bindgen --target web --out-dir web/pkg. Run candidate.py PURE_HELPER, wasm-patterns.mjs CHECKOUT EVIDENCE NATIVE PURE_HELPER, and web/test/import.test.js with the documented AXIOM_NATIVE_BIN/AXIOM_PURE_IMPORT_BIN environment variables. import_alloc/reconcile_alloc reproduce before/after counters; pattern_alloc reproduces warm matcher costs. verify-comparison.py checks all JSON, outcomes, allocator samples and validation counts. Reference-runtime.py takes reference checkout and output directory and uses pinned reference rlibs; serde_json is only the reporting dependency. Targets, compiler binaries, registries and whole workspace copies are excluded from the archive.
