# Cross-host statement input boundary and ownership

This is a separate iteration after the frozen correctness candidate. Main was read only; root's LSP, Session::replace_checked and browser interaction changes were not copied or overwritten. The isolated base retains its earlier source-cache core; root's later core/browser tests are a separate integration step.

The frozen correctness patch SHA-256 is `2f726206dbb216eda6d3f66a99a57a2214caba8b75f672e18e005ef597c23bc2`; its source/proof archive SHA-256 is `2a1bd394ef784c58841c247368e9d49298d3f092472d15202930cd8210d74d84`. The originals are preserved as `/workspace/axiom-input-correctness-frozen.patch` and `/workspace/axiom-input-correctness-frozen.tar.gz`. The boundary proof package is separate.

## Boundary

`axiom-input` contains format compilation, CSV/tagged parsing, typed observations, identity checks and compile preview. Its runtime dependencies are kernel (default parallel features disabled), syntax, csv, xmlparser, serde/JSON, time, blake3 and anyhow. Its WASM dependency graph contains no git2, globset, ignore or rayon. Filesystem reads, read-source declarations/globs and Git stay in host sync. Measurement and command-line proof executables also stay in host examples.

Exports:

- `StatementFormat`, `Statement<'a>`, `Record<'a>`, `Import`, `InputMetadata`.
- `read_statement(text, &format) -> Result<Statement<'a>>`.
- `preview_statements(&Snapshot, impl IntoIterator<Item = Statement<'a>>, account) -> Result<Import>`.
- `import_statement(&Snapshot, text, format_name, account) -> Result<Import>`.
- `Record::into_owned(self)` and `Statement::into_owned(self)`.
- `builtin_formats()` and borrowed `ImportOptions<'a> { accounts, formats }` / `import_options(&Snapshot)`.

Host sync re-exports these names and retains `import_csv(Read)` and `import_source`. The latter owns filesystem provenance; pure callers supplying text receive `InputMetadata.path = null`.

The WASM Ledger adds adjacent read-only `import_options()` and `import_preview(text, format, account)` methods returning JSON strings. Options use all declared canonical accounts, including empty ones, plus a deduplicated/sorted union of authored formats and the same builtin declaration table the parser uses. JavaScript does not parse declarations or maintain another builtin-format list. The preview method does not change the Ledger revision.

## Ownership

CSV uses the mature csv reader with a reused StringRecord buffer. The normalization plan receives borrowed cell views; only selected returned text crosses `Record::into_owned` before that buffer is reused. It no longer allocates one owned Cow for every CSV cell and then clones selected Strings again.

Preview consumes statements/records. Existing owned Strings and metadata move through `Cow::into_owned`; CSV rows are not cloned again. Descriptions borrow until enrichment is needed, quantities format directly into the journal line, and generated identity-code Strings move into the identity map after rendering. Tagged borrowed cells remain borrowed; owned decoded cells trim in place using truncate and a UTF-8 boundary drain. No custom CSV parser or general ownership framework was added.

Stable-ID rows no longer format unused date/amount strings before hashing. The existing seven length-prefixed fields, including empty fields, remain byte-for-byte the same encoding. No ID version change was made.

Returned rows and proposal text still own data. This does not claim zero allocations, zero copies or a peak-memory reduction; shared/escaped tagged field capture and kernel compilation still have costs.

## Actual 10,000-row measurements

The input is 587,819 bytes: 10,000 unique stable-ID CSV rows with date, party, exact amount, unit, account and memo. Input generation, format-declaration compilation and final JSON serialization are outside measured regions; column/path binding remains inside the read measurement. One full workload warms shared infrastructure; three recorded samples are identical in each version. Both versions run as the same host example with kernel parallel support enabled, CARGO_INCREMENTAL=0, CARGO_PROFILE_DEV_DEBUG=0 and CARGO_BUILD_JOBS=2. StatsAlloc counts the real System allocator calls; it is not a timing benchmark.

Preview measurements include constructing and compiling the full candidate snapshot. The return value stays alive while counters are read. Values below are allocation-operation counts and requested bytes, not live/peak memory.

| Phase | Before allocations | After allocations | Reduction | Reallocations before → after | Requested allocation bytes before → after |
| --- | ---: | ---: | ---: | ---: | ---: |
| read | 250,038 | 110,038 | 55.99% | 20,019 → 10,019 | 16,382,439 → 10,316,879 |
| preview | 161,475 | 61,474 | 61.93% | 60,101 → 50,101 | 20,902,612 → 19,795,939 |

The complete 3,405,717-byte preview JSON is byte-identical before/after, including all 10,000 generated IDs and normalized observations. BLAKE3: `10a85b2b9098aaf862e8d28dced95a7adf31dd051089063f5e30fa195c31d1b4`; SHA-256: `c94c4b419e08dad089a9540baf7fbadd65f253ebf2c9b91e0addc25fb4d51f4c`. Raw samples, input/output hashes, and workload harness source are in the boundary evidence package.

## Cross-host proof and checks

A real wasm32-unknown-unknown build is processed by wasm-bindgen and loaded by Node's WebAssembly runtime. The new test compares every serialized field and normalized JSON byte from the pure API, native CLI and actual WASM for six cases: 10,000-row CSV, OFX1, OFX2, namespaced CAMT, repeated-memo CAMT, and an authored CSV adapter. Native filesystem path provenance is asserted first, then only that path is normalized to null; pure/WASM provenance remains null. The bulk-case SHA-256 also equals the frozen before/after allocation output. WASM options equal the pure API and include the empty declared account and authored adapter. Unknown adapters and unsupported multiple TxDtls fail without changing the Ledger revision.

The isolated workspace has 266 passing Rust tests, including the 20 correctness statement cases, two ownership/options embedding cases and one virtual-source collision regression. Workspace all-target Clippy with -D warnings, Rust formatting, changed-JS Prettier checks, native builds, actual WASM builds and all three Node test files pass. This is not a claim that root's separate browser interaction test was run by this spike.

## Validation semantics and integration

`preview_statements` checks parsing/compilation and supported identity consistency. It does not execute the book, promise successful economic execution or persist an edit. The temporary validation source always receives a path absent from all current sources/modules; it cannot replace a real `__statement_import__.ax`. The regression includes that real file and a colliding suffix, and checks that both exact source texts, required account/commodity declarations and unique source identities survive in the candidate.

Root owns browser interaction and revision-checked replacement/commit of the selected authored destination. The focused WASM hunk adds only options and import preview beside preview/forecast; it does not replace or modify root's new replace_checked method.

Account and party binding still use the existing Names/definition API. Root's upcoming `Book::resolve_name(text, Option<Day>)` should replace those two bindings during integration, to align abbreviated addressed accounts/parties with query semantics. This iteration deliberately does not depend on that unmerged API. Canonical option names and canonical account/unit identity hashing remain valid.

The full reference reconciliation/pattern/document-planning feature gaps from the frozen correctness report remain; this boundary/ownership move does not claim to close them.

## Reproduce

From a checkout containing this code, with Rust, wasm32 target and matching wasm-bindgen CLI installed:

```sh
export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 CARGO_BUILD_JOBS=2
cargo test --workspace --offline
cargo clippy --workspace --all-targets --offline -- -D warnings
cargo run -p axiom --example import_alloc --offline -- /tmp/axiom-input-after
cargo build -p axiom --bin axiom --examples --offline
cargo build -p axiom-web --target wasm32-unknown-unknown --offline
wasm-bindgen target/wasm32-unknown-unknown/debug/axiom_web.wasm --out-dir web/pkg --target web
node --test web/test/*.test.js
```

To reproduce the before measurement, use the preserved correctness patch on its compatible base, add StatsAlloc as a host dev dependency and use `before/harness.rs`. The workload and counter scopes are the same; only import path and borrowed-versus-consuming API calls differ. The evidence package excludes targets, registries, node_modules and full workspace copies.

## Application proof and corrected patch format

The first exported patch used git-style diff headers without new-file metadata. The earlier apply-check from the rewrite subdirectory was vacuous and is not application evidence. Corrected exports use pure unified diff, as root used for the actual integration. The exact frozen original patch/archive remain unchanged; use the separately named `axiom-input-correctness-unified.patch` when applying that historical version.

The replacement proof constructs isolated repository-root fixtures from committed base `f8cb76a`, including the parent's additive replace_checked method. It runs `git -C FIXTURE_ROOT apply --check --verbose --directory=rewrite PATCH`, rejects any skipped path, then actually applies each patch and verifies changed/added/deleted paths and SHA-256 hashes. It observes 16 correctness paths, 24 boundary paths, 25 cumulative paths and 3 focused WASM paths. Applying correctness then boundary produces exactly the same source hashes as cumulative application. The parent's replace_checked method remains present, and no rewrite/dev/null file is created. The portable `verify-application.py` and machine-readable path/hash proof are in the package.

## Main integration

Main now uses `Book::resolve_name(text, Some(record.date))` for imported accounts and recognized parties. The embedding test proves hierarchy/dated partial-address resolution, identical generated identities for canonical spellings, and explicit ambiguity rejection. This replaces the older binding boundary described in the frozen candidate report above.

The browser uses this crate's account/adapter options and previews. It reviews observations and proposed source, validates a relative authored destination, and applies against the reviewed revision as one undo step. Actual Chromium covers creation, undo/redo, identical reimport, conflicting monetary identity, malformed amounts and invalid destinations. The register retains a borrowed note from each effective posting. Main passes 288 Rust tests and nine JavaScript tests, including complete JSON equality for the six pure/native/WASM cases in `bank-input-cross-host.json`.

`bank-import-source.tar.gz` preserves the original correctness evidence; `bank-input-boundary-source.tar.gz` contains the ownership revision, corrected patches and non-vacuous application proof. The later typed BankId/alias-ownership experiment is separate and is not included in these measurements.
