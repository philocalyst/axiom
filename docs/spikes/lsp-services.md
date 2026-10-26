# Focused LSP services

This patch adds builtin signature help and documentation, canonical document highlights, structural selection ranges, and navigation to every authored motion carrying an exact fact/code label. It preserves folding, formatting and rename policy. The supplied Claude checkout (fed4762467258d6f8be8957c4f4d894fd57c1b59) has no LSP server or protocol tests; REMAINING.md leaves LSP as an unassigned roadmap. These services extend the rewrite beyond that branch.

## Source and integration boundary

`evidence/lsp-services.patch` is the sole integration patch, SHA256 `f72a26569b6ef818862f6f709237405a0b12ac8e3a64258454e782440a99f3ba`. It compares the included exact `baseline/` with the tested candidate. The baseline was copied from main at 70fc95b with the then-pending importer/payment-eligibility changes, then adapted to the reference agent's pinned semantic API. Its complete hash inventory is `evidence/baseline-compatible-pin.json`; the candidate inventory is `evidence/candidate-pin.json`. It is not a pristine Git commit. The older reference dependency is included only as provenance in `evidence/reference-components.patch`; use the rename agent's current-main dependency for integration rather than applying that older patch again.

Run `python tools/build_variants.py /absolute/new/candidate` to reconstruct the candidate and verify every source byte. The reconstruction was executed successfully with patch fuzz disabled. The archive contains no build artifacts. Main remained read-only throughout this spike.

The agreed reference API is `Reference { name, kind, location }`, `ReferenceKind::{Declaration, Use, Qualifier, ImplicitKind, Local, Literal, LateBound, Unresolved}`, `is_symbol()`, `is_cursor()`, `is_declaration()`, and `Book::reference_at(file, offset)`. Cursor matching uses the shortest canonical semantic leaf, not whole-token equality. Hidden implicit-kind dependencies are not exposed as cursor highlights. The original reference producer's scalar-AST hint was mechanically adapted from its older optional-unit shape to `Node::Number(_, span)`; scalar literals do not acquire name hints.

The focused patch leaves the formatting, folding and rename handler bodies byte-identical to this compatible baseline, checked during packaging. Integration must preserve main's newer `Document::format()` routing, rename planner, dimensional arithmetic, Program::names(), and address/kind priority. In laws.rs, only builtin dispatch names change to the shared enum; the newer financial bodies must remain intact.

## Implementation

`expr::Builtin` is the authoritative name/signature/documentation catalog for all eleven implemented functions. Evaluator dispatch matches this enum; hover, completion and signature help read the same metadata. Unknown calls retain parameter lookup behavior. No arithmetic or evaluation policy changes are intended. Signature results are typed lsp-types values with plaintext documentation, so no unsupported Markdown capability is assumed.

The new host `lsp/services.rs` reads the captured source's cached lossless Document. It scans cached delimiters for nested and incomplete calls, quoted delimiter text, grouping and variadic arguments. Unknown calls and parameter indexing receive no invented signatures. Selection expands semantic leaves/tokens through delimiter pairs, line, indentation subtrees and document with strictly containing parents. No lexer, evaluator, symbol journal or general syntax framework is added.

Highlights group only canonical global symbol or code identities within the current file, with Write declarations and Read uses. Local, literal, late-bound and unresolved occurrences are excluded. `Book::code_events` exposes the existing event-code membership used by Why, and definition requests return every distinct matching event location, including cross-file motions. Matching uses exact full labels, never prefixes. No eager code index is introduced.

Read-only shipped modules use the same services. Results use captured immutable sources and Rope UTF-16 conversion. Pending responses keep their original source even after edits; diagnostics still suppress stale versions. New methods participate in the existing cancellation queue. Open-buffer Rope construction is reused lazily instead of creating an unused fallback Rope.

## Validation

All final checks completed successfully; logs are included. No truncated or transport-disconnected run is counted as validation.

| Check | Result |
| --- | --- |
| Workspace tests | 346 passed, 0 failed |
| Kernel without default parallel feature | 277 passed, 0 failed |
| Real stdio and memory protocol suite | 15 passed, 0 failed |
| Workspace/all-targets Clippy, warnings denied | passed |
| Workspace formatting check | passed |
| axiom-web wasm32-unknown-unknown check | passed |

Three added protocol tests exercise nested/incomplete signatures, all builtin docs, CRLF and non-BMP UTF-16, exact multi-motion code targets, global/qualifier highlights, local/string exclusions, strictly nested selection ranges, invalid surrogate positions, and read-only library inspection. A 20,000-account pending request case cancels one request, processes edits while work is pending, verifies old highlight/selection ranges against version 7 and new ranges against version 8, rejects an invalid version-9 surrogate edit, and confirms subsequent diagnostics retain version 8. Existing late-binding, read-only edits, versioned rename/code actions, watched files, shutdown and multi-root tests remain in the suite.

`tools/stdio_probe.py` independently launches the real server child, writes framed UTF-8 protocol messages and checks meaningful responses. Its captured `evidence/stdio-trace/` contains the original CRLF books, requests and nine responses: nested min argument 1, three exact-code motion targets, semantic highlights and selection, builtin hover/completion, read-only source, and shutdown. The replay was rerun successfully after freezing source; stderr is empty.

Reproduction environment: activate the workspace toolchain, set CARGO_PROFILE_DEV_DEBUG=0, CARGO_PROFILE_TEST_DEBUG=0, CARGO_INCREMENTAL=0, CARGO_BUILD_JOBS=2 and a separate CARGO_TARGET_DIR. Commands are cargo test --offline --workspace; cargo test --offline -p axiom-kernel --no-default-features; cargo clippy --offline --workspace --all-targets -- -D warnings; cargo fmt --all -- --check; and cargo check --offline -p axiom-web --target wasm32-unknown-unknown.

## Cost and limits

Net production physical source growth is **369 lines / 15,400 bytes**, excluding the reference dependency and excluding cfg(test) sections. `evidence/source-metrics.json` breaks this down: 197 host service lines, 109 host routing lines, 51 catalog lines and 12 net supporting kernel lines. There are no dependency additions, per-book caches or persistent indexes. Signature/selection scans and response assembly allocate ordinary request-local vectors; this package makes no allocation or timing benchmark claim. Code target lookup scans existing events.

This does not establish complete LSP or a complete compile-time type system. Local highlights require canonical binding-origin IDs; user parameter signatures are not inferred. Selection is structural, not a full expression-operand tree. Signature context is scoped to a cached physical row. Folding retains existing indentation regions without comment folding. The baseline CodeLens balance label still has an empty command and is not claimed as working navigation. No additional command or edit service is introduced.

## Main integration

Main merges the focused services after the final global reference tape and full borrowed formatter. It preserves canonical leaf hover spans, combines exact fact-code navigation, retains dimension arithmetic in Context, and includes both global-rename and service protocol regressions. The combined workspace passes 428 tests, strict Clippy and formatting. The focused protocol suite passes 17 cases after removing the old empty-command CodeLens advertisement/handler; balance hover remains. The [portable source/proof archive](../evidence.md#lsp-services-source-tar-gz) has SHA-256 `441ea1ea5775da9960264019fed35b6325222ee21557eb167f30102ff827d5d7`. Local origins and scoped parameter help remain a separate follow-up.
