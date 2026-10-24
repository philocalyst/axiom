The CSV reader now keeps the mature csv parser's reusable record buffers and trims selected cell views by borrowing. Trim::All in csv 1.4 rebuilds both ByteRecord and StringRecord on every row; Trim::Headers plus str::trim keeps exactly the same selected values and header semantics. Unselected cells no longer incur trimming work. There is no API, identity algorithm, parser dependency, or ownership-model change.

This is a separate patch on the frozen pattern stage (axiom-pattern.patch SHA256 84986abf8b5fafc533593c4947e388fc1e39324022df04e126aa1bf24bb1b5fb). Main and the frozen stage were not changed. The patch changes two paths: +3 production physical lines (177→180), plus 95 test lines / three independent tests.

On identical 10,000-row input after warmup, all three samples agree:

| Read measurement | Frozen before | Trim candidate |
| --- | ---: | ---: |
| Allocations | 110,038 | 50,038 |
| Reallocations | 10,019 | 20 |
| Bytes allocated | 10,447,951 | 6,014,663 |
| Net reallocation growth in bytes | 6,152,624 | 5,634,896 |

Preview remains exactly 31,502 allocations, 40,119 reallocations, 20,847,109 allocated bytes, 8,273,463 net reallocation-growth bytes. These counters measure real global allocator calls, with one warmup before three same-input samples; they are not latency or peak-memory measurements. Returned rows still own selected strings. The probe is unchanged and included.

The complete 3,405,717-byte preview JSON is byte-identical, SHA256 c94c4b419e08dad089a9540baf7fbadd65f253ebf2c9b91e0addc25fb4d51f4c. Complete JSON for 10,000 native matches and 1,000 coalesced transfers is also byte-identical. This preserves generated IDs, record order, original data, proposals, and metadata. There are no intentional behavior differences.

Validation: 468 workspace tests; strict workspace/all-target Clippy; formatting; actual wasm32 build; 47 complete-project native/pure/WASM comparisons (the frozen 35 plus 12 independent CSV cases); six standard CSV/OFX-SGML/OFX-XML/CAMT/custom parser comparisons including 10k rows; 19 legacy identity/reconciliation cross-host cases. Native-only input-path metadata is explicitly checked and normalized for JSON equality. Full errors, successful proposals, execution diagnostics/balances/claims and read-only preview revision are checked where applicable. This delta reuses the frozen stage's actual-reference semantic oracle; it does not claim a new full-reference parity audit.

CSV coverage includes every selected field, custom numeric and named selectors, Unicode headers/values, duplicate trimmed headers, quoted numeric header names, escaped quotes, internal multiline content, unselected multiline fields, optional/unselected values, empty inputs/header-only input, stable-ID and ordinal identity, and original-currency capture data. Physical empty lines continue to skip in csv; whitespace-only records continue to fail when required selected fields are absent. Zero-width U+200B remains content. This does not silently drop malformed records.

Application proof is non-vacuous: from a temporary repository root, git apply --verbose --directory=rewrite --check checks both paths; applying actually changes precisely those two paths and their bytes match the exported source SHA256s. The patch is pure unified format, including /dev/null for the new test. Run evidence/verify-application.py from an extracted package. Base and final affected source, their pins, dependencies' exact source excerpts/hashes, full fixture inputs/outputs, logs and allocation JSON are retained. No targets, dependency trees, or whole workspace are archived.

A Statement text arena is deferred. The remaining 50k calls are five owned selected string fields per 10k rows, plus fixed setup. Removing them requires a genuinely different canonical representation: Statement-owned text storage, scalar/span rows, owner-backed record views and contextual serialization. Keeping the current owned records alongside it would duplicate data. That API/layout cost needs a separate decision and prototype; the source-backed design is in evidence/DESIGN.md. This small change removes the actual double-buffer rebuild first.

Import preview validates parsing and compilation of the generated source; execution success and persistence remain separate steps. The cross-host probes explicitly execute candidate programs for comparison rather than relying on preview to imply success.
