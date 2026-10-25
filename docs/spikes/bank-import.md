# Bank statement normalization spike

Historical correctness-only candidate, frozen before the cross-host ownership move. See [bank-input-boundary.md](bank-input-boundary.md) for the current crate/API boundary and allocation measurements; the original correctness source/proof archive remains unchanged.

The isolated candidate is `/workspace/axiom-import-spike`. Main rewrite code was read and copied, never edited. The candidate was refreshed with the in-progress cached `Source::document()` / `Tokens::at()` migration and loan arena; the delivered patch contains host import changes only, plus the lockfile, fixtures, tests and this note.

This adds working CSV, OFX 1 SGML, OFX 2 XML and ISO 20022 CAMT input, through one normalization plan and one journal preview. It is a usable statement reader, not a claim of complete LANGUAGE §14 sync parity.

## Shape and actual dependencies

- `csv 1.4` owns CSV quoting, multiline cells, CRLF and record-length errors. CSV cells are necessarily owned at its record boundary.
- Cached `xmlparser 0.13.6` owns XML lexical parsing, source spans, CDATA and XML character references. The host keeps borrowed local names, a bounded element stack and cells only for the declared paths; there is no DOM, per-element map or rewritten OFX buffer. Unescaped tagged values stay `Cow::Borrowed`.
- The stack adds structural close/EOF/root checks. OFX 1 permits omitted **leaf** closures, while aggregates and records must close. Empty declared leaves work. XML closes are case-sensitive, prefixes must match, and path selection uses namespace-local names.
- `globset 0.4` compiles local source globs. No symlink traversal, parent-relative or absolute declared glob is allowed.
- `rust_decimal` and `time` handle exact amounts and calendar validation. No money passes through a float. Bank thousands separators, currency decorations, parentheses and scale are checked.
- Registry discovery/fetch for quick-xml/dedicated OFX crates failed through the inherited proxy. No proxy or certificate settings were bypassed. xmlparser and globset were already cached; the complete build works offline. No new transitive packages were added beyond zero-dependency xmlparser; globset was already present through ignore.

An authored adapter retains token quotedness until it compiles selectors to Index, Header or typed tagged paths. A quoted numeric header such as "2" cannot become a positional index. Optional default CSV headers are a compiled header property, not a runtime format-name guess. Authored fields take one selector, with typed date/amount/status modifiers; only memo accepts several selectors. Amount direction is parsed from one exact production, so a repeated or conflicting modifier cannot overwrite a prior direction. Standard CAMT schema alternatives are explicitly compiled choices, not generic authored comma fallbacks. CAMT paths are anchored to their entry so a nested transaction amount cannot replace the observed aggregate amount. The bound reader uses typed fields and column/path offsets once per input batch. CSV and tagged cells then enter the same `Plan::record`. `Record` retains day, signed decimal, memo, optional counterparty/intermediary, identity/code, currency/account, balance, pending flag, gross/fee, category/object and route. Missing facts stay optional. CAMT creditor/debtor selection follows its observed debit/credit direction.

`preview_statements` is the only journal generator. It resolves declared accounts and exact canonical parties, writes unknown parties as `?`, preserves unrecognized names in descriptions, preserves normalized observations plus per-input path/context/ranges in JSON, sorts additions by day, and compiles the candidate before returning it. Format-specific readers never generate journal text.

IDs are scoped to the resolved canonical Axiom account, hashing `book.text(place_id)` and canonical unit text rather than caller spelling. Repeated identical rows without IDs keep their multiplicity using occurrence ordinals. Equal external IDs deduplicate across a batch and reimports. One identity map retains monetary basics and typed Pending, Posted or Manual state for both authored and newly staged observations. Identical reimports are no-ops; memo/party enrichment remains visible in normalized records without changing money. Changed signed amount, unit, authored account or posted date is a conflict, including within one batch. The actual CLI tests prove those conflicts produce no stdout or journal change. The same external bank ID on two different canonical accounts remains two scoped identities; moving an authored account while retaining its prior generated code is rejected.

An identified pending observation posts via the existing kernel's `settled` lifecycle exactly once. Its signed amount, account, currency and date order must agree. A consistent pending row read after a posted row is a harmless historical observation only when its date is strictly earlier, or it matches the recorded pending origin of an explicit validated settlement. This also makes same-day pending-plus-settled batches idempotent without accepting an unproven same-day posted-to-pending regression. Pending date changes and posted date changes require explicit reconciliation. Manual partial/void/return lifecycles and unsupported authored shapes remain explicit Manual states; they cannot silently swallow later observations.

Named `format` declarations and inline `sync NAME / read GLOB / format csv` declarations are live. Source lookup uses its cached source document; no second source declaration model is introduced. `run` and `into` document sources fail explicitly in this importer.

## Verified behavior

All 263 tests pass on the frozen isolated source-cache base: 243 existing tests plus 20 new statement integration tests. The host-only patch also passes apply-check against root checkpoint a864b28; its later compact-Node core is not part of this isolated test count. `cargo clippy --workspace --all-targets --offline -- -D warnings` passes. `cargo fmt --all` is clean.

The new cases cover typed quoted numeric headers versus positional indices, contradictory/repeated amount modifiers in both orders, authored field cardinality, independent complete OFX 1 / OFX 2 examples, namespace-prefixed CAMT, escaped named/numeric entities, CDATA split text, currency attributes, debtor/creditor direction, date layouts, numeric debit/credit columns, inline source globs with overlapping IDs, optional facts, exact amounts beyond 2^53, pending-to-posted idempotence and the actual CLI preview/write/reimport route. Malformed tags, mismatched closes, missing aggregates/records, missing roots, unknown/custom entities, DTDs, invalid calendar dates, wrong precision and mixed account contexts fail before any write.

An independent complete CAMT batch fixture contains a valid earlier entry and a later entry with two distinct transaction details. Both the API and actual CLI reject the whole document: no partial stdout, no appended earlier entry, and the existing journal remains byte-identical. Repeated singleton tag values fail explicitly instead of silently retaining the first value. Compiled multiplicity preserves repeated memo leaves in document order, joining them with one space; comment/CDATA splits within a leaf keep their original text adjacency. Capture identity includes multiplicity, so a shared memo/party path cannot weaken singleton validation. A separate complete CAMT fixture proves two Ustrd leaves inside one TxDtls retain every fragment, named/numeric entities, CDATA and comment splits. A single detail with its own nested amount still reads the entry amount and detail facts correctly.

CAMT's date/datetime choice and direct/nested pending status choices are tested too. The booking date remains the written local date, including when its timestamp has an offset.

The portable archive contains `proof/reference-test.rs`, test `spike_reference_same_standard_fixtures`, plus `proof/run-reference-proof.sh REFERENCE_CHECKOUT`. The script copies only the needed reference crates into a temporary directory, appends the proof test, runs it offline with bundled fixtures, and removes the copy. The reference checkout stays untouched. This portable script was actually run successfully. The original nonportable experiment remains at `/workspace/axiom-import-reference-check/crates/sync/src/format/tests.rs`. These are isolated reference copies; the original reference directory was not edited. It calls reference `sync::format::read` on the same fixture contents, with equivalent declared date/amount/memo/id paths.

Measured differences at reference `fed4762467258d6f8be8957c4f4d894fd57c1b59`:

| Input | Reference actual reader | Candidate |
| --- | --- | --- |
| OFX `20260105120000.000[-5:EST]` with declared `YYYYMMDD` | `bad-date` diagnostic | Validated 2026-01-05 |
| Namespace-prefixed CAMT `<c:Ntry>` | Zero records, no diagnostic | One observed -12.34 EUR record |
| Same OFX fixtures with timestamps replaced by date-only values | Two exact matching day / signed-cent / memo / ID tuples | Same tuples |
| One CAMT detail with two Ustrd memo leaves | Keeps first Ustrd only | Joins both ordered leaves |
| Same CAMT fixture with prefixes removed | Exact matching day / signed-cent / memo / ID tuple | Same tuple |

Currency attributes, account metadata, party recognition and the whole reconciliation/writing pipeline are not covered by that reference equality comparison. The harness asserts the differences as differences rather than rewriting the reference reader.

## Native examples actually run

The demo book at `/workspace/axiom-import-demo/book.ax` declares checking, client, EUR and a local OFX read source.

```sh
cd /workspace/axiom-import-spike
source /workspace/toolchains/activate
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
cargo test --workspace --offline
cargo clippy --workspace --all-targets --offline -- -D warnings

target/debug/axiom -C /workspace/axiom-import-demo --today 2026-01-31 import --source checking
# 2 additions, 0 duplicates; unknown B & C stays ?, declared client is recognized.

target/debug/axiom -C /workspace/axiom-import-demo --today 2026-01-31 import \
  crates/host/tests/fixtures/statements/camt053.xml --account checking
# 1 addition, 0 duplicates; -12.34 EUR and joined memo retained.
```

Use `--format NAME` to choose a named adapter, `--account NAME` for tagged files, or `--source NAME` to select the declared source account/adapter/glob. `.ofx`/`.qfx` infer OFX and `.xml` infers CAMT; explicit format selection handles OFX XML with a generic .xml extension. The actual integration test also uses `--json` and `--write` and proves a preview creates no journal file, an explicit write appends once, and another write leaves its bytes unchanged.

## Remaining feature gap and costs

This is not the full reference source planner. It does not yet implement PEG `known-as` matching/captures, amount-and-date reconciliation against authored flows/splits/derived flows, transfer coalescing across feeds, contract occurrence selection, claim/code settlement inference, multi-currency conversion grouping by shared IDs, day-end balance assertions, fee component emission, category/object-to-purpose mapping, document `run` / `into` / param sources, journal house-style insertion, or non-UTF-8 transcoding. The corresponding optional input facts stay visible as observations; their presence is not a claim that their economic implications have been enacted. Explicit `run`/`into` source requests fail.

Deduplication is identity based. It does not reconcile independently authored receipts. Without stable IDs, overlap between two separately supplied statement files can retain duplicate equal rows because multiplicity is preserved. A conflicting already-posted row with the same scoped external ID is rejected; memo enrichment remains a reviewable no-op. No automatic financial correction is emitted. Pending-to-posted matching requires the same identity; changed bank IDs require explicit reconciliation.

Entries with multiple CAMT TxDtls are explicitly unsupported until aggregate/detail reconciliation has a proper model; they fail before any preview or write. Repeated singleton facts are errors; ordered memo fragments concatenate with one separating space. This multiplicity is supplied by the compiled Plan, not inferred from field names in the tag reader.

Namespace-local path matching supports prefixed/default-namespace documents but is not an XSD validator or a complete namespace-URI policy. DTDs and custom entities are deliberately unsupported, and files must already be UTF-8 text. The implementation holds one UTF-8 buffer per imported file and the normalized batch in memory, uses bounded stack depth, and owns returned preview JSON records at the API boundary. No performance benchmark or allocation reduction is claimed.

## Review revision and portable evidence

The first candidate's patch, delta and report are preserved under `initial/` in the portable evidence archive. The revision also distinguishes singleton, ordered memo and consistent metadata captures. The tag reader receives that typed policy from the Plan. The revision fixes the three concrete review findings: multi-detail data loss, direction-modifier overwrite, and numeric-header quotedness loss. The source is regular formatted Rust, with a measured 1,664 lines across the five normalization modules (initial candidate: 1,315). The generated delta JSON gives complete changes against the current host baseline; no unrelated kernel, syntax or LSP files are in the patch. The archive contains changed source files, patches, fixture/proof source, test/Clippy logs and checksums. It excludes target directories and full workspace copies.

The memo-reviewed intermediate patch/report/delta are retained under `memo-reviewed/`, and its original portable archive is separately preserved as `/workspace/axiom-bank-import-proof-reviewed-memo.tar.gz`. The final identity revision removes the three scattered identity collections in favor of one typed map, with 20 statement tests and direct no-write proofs for both batch and existing-source conflicts. It changes no kernel lifecycle API.
